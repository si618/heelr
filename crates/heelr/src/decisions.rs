//! What the engineer decides in a thread. `heelr review decide` records `Fix it` or
//! `Leave it`, which waits for the engineer to finish the review, and takes back one that
//! hasn't gone. In the drover's terminal it records what the engineer said there: [`relay`].
//! `heelr review open` records that they read the latest answer. A question on
//! a thread is recorded by `heelr review ask`.

use std::path::Path;

use serde::Serialize;

use crate::error::{Error, advice};
use crate::findings::{self, Entry};
pub use crate::record::Action;
use crate::record::{Decision, Opened};
use crate::review;
use crate::state::{Moves, Space};
use crate::threads::{self, Group, Thread};

mod relay;

pub use relay::{Relay, Relays, relay};

/// A thread the engineer acts on, by id.
#[derive(Debug, Clone, Copy)]
pub struct On<'a> {
    pub id: &'a str,
    /// When the latest answer they read in it was made, or 0 when they read none. With none
    /// named, it's whichever the thread holds.
    pub read: Option<u64>,
}

impl<'a> From<&'a str> for On<'a> {
    fn from(id: &'a str) -> Self {
        Self { id, read: None }
    }
}

/// What `heelr review decide` and `heelr review open` did.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Decided {
    pub schema: u32,
    pub on: String,
    /// The decision that waits to be sent. None once it's taken back.
    pub decision: Option<Decision>,
    #[serde(skip)]
    did: String,
}

impl Decided {
    /// The result as the engineer sees it in a terminal.
    pub fn to_text(&self) -> String {
        format!("{} {}", self.on, self.did)
    }
}

/// Text with its spaces trimmed, or none when that leaves nothing.
pub(crate) fn said(text: Option<String>) -> Option<String> {
    text.map(|text| text.trim().to_string())
        .filter(|text| !text.is_empty())
}

/// Where the decisions on the thread `names` that no submission has sent are in `entries`.
fn waiting(entries: &[Entry], names: &[String]) -> Vec<usize> {
    let sent = entries
        .iter()
        .rposition(|entry| {
            matches!(entry, Entry::Submission(sent) if sent.decisions.iter().any(|on| names.contains(on)))
        })
        .map_or(0, |at| at + 1);
    entries
        .iter()
        .enumerate()
        .skip(sent)
        .filter(|(_, entry)| {
            matches!(entry, Entry::Decision(made) if names.contains(&made.on) && !made.is_passed_on())
        })
        .map(|(at, _)| at)
        .collect()
}

/// The thread `id`, when the engineer can decide it or ask in it. A comment that hasn't gone
/// already says what they want.
pub(crate) fn open_to(entries: &[Entry], id: &str, worktree: &str) -> anyhow::Result<Thread> {
    takes_a_decision(threads::find(entries, id, worktree)?)
}

/// `thread`, unless it's a comment that hasn't gone.
fn takes_a_decision(thread: Thread) -> anyhow::Result<Thread> {
    if thread.comment.is_some() && thread.group == Group::Sending && thread.decision.is_none() {
        return Err(Error::CommentWaits { id: thread.id }.advise(advice::COMMENT_WAITS));
    }
    Ok(thread)
}

/// Records what the engineer decides in the thread `on`, in place of a decision there that
/// hasn't gone. With no `choice`, it takes that decision back. An answer that came after the
/// one the engineer read stays unopened.
///
/// # Errors
///
/// Returns [`Error::NoReview`], [`Error::NoComment`], or [`Error::NoFinding`] when there's no such
/// thread, [`Error::CommentWaits`] for a comment that hasn't gone, and [`Error::NotDecided`] when
/// there's nothing to take back. Returns [`Error::State`] when the log can't be read or written.
pub fn decide<'a>(
    space: &Space,
    folder: &Path,
    on: impl Into<On<'a>>,
    choice: Option<(Action, Option<String>, Option<String>)>,
    at: u64,
) -> anyhow::Result<Decided> {
    let On { id, read } = on.into();
    let (worktree, _) = findings::review_of(space, folder)?;
    space.threads(&worktree).move_then(
        |entries: &[Entry]| {
            let thread = open_to(entries, id, &worktree)?;
            let remove = waiting(entries, &thread.ids);
            let decision = choice.map(|(action, note, kind)| Decision {
                on: thread.id.clone(),
                at,
                action,
                note: said(note),
                kind: said(kind).filter(|_| action == Action::Leave),
                read,
                relayed: None,
            });
            if decision.is_none() && remove.is_empty() {
                return Err(Error::NotDecided { id: thread.id }.advise(advice::NOT_DECIDED));
            }
            let did = decision.as_ref().map_or_else(
                || "has no decision to send".to_string(),
                |made| format!("is `{}`, and goes when you finish", made.action.name()),
            );
            let append = decision.clone().map(Entry::Decision).into_iter().collect();
            let decided = Decided {
                schema: review::SCHEMA,
                on: thread.id,
                decision,
                did,
            };
            Ok((Moves { remove, append }, decided))
        },
        Ok,
    )
}

/// Records that the engineer read the latest answer in the thread `on`. One they've read
/// already records nothing, and neither does one that isn't the thread's latest.
///
/// # Errors
///
/// Returns [`Error::NoReview`], [`Error::NoComment`], or [`Error::NoFinding`] when there's no such
/// thread, and [`Error::State`] when the log can't be read or written.
pub fn open<'a>(
    space: &Space,
    folder: &Path,
    on: impl Into<On<'a>>,
    at: u64,
) -> anyhow::Result<Decided> {
    let On { id, read } = on.into();
    let (worktree, _) = findings::review_of(space, folder)?;
    space
        .threads(&worktree)
        .append_after(|entries: Vec<Entry>| {
            let thread = threads::find(&entries, id, &worktree)?;
            let latest = thread.has_read(read);
            let opened = Opened {
                on: thread.id.clone(),
                at,
            };
            let decided = Decided {
                schema: review::SCHEMA,
                on: thread.id,
                decision: thread
                    .decision
                    .filter(threads::Made::waits)
                    .map(|made| made.made),
                did: if latest {
                    "is read"
                } else {
                    "has a newer answer, so it isn't read"
                }
                .to_string(),
            };
            Ok((
                (thread.unopened && latest).then_some(Entry::Opened(opened)),
                decided,
            ))
        })
}

#[cfg(test)]
mod tests;
