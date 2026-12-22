//! What the engineer decides in a thread. `heelr review decide` records `Fix it` or
//! `Leave it`, which waits for the engineer to finish the review, and takes back one that
//! hasn't gone. `heelr review open` records that they read the latest answer. A question on
//! a thread is recorded by `heelr review ask`.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::error::{Error, advice};
use crate::findings::{self, Entry};
use crate::review;
use crate::state::{Moves, Space};
use crate::threads::{self, Group, Thread};

/// What the engineer wants done about a thread.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub enum Action {
    /// Make the change, as the latest suggestion in the thread has it.
    #[default]
    Fix,
    /// Leave the code as it is.
    Leave,
}

impl Action {
    /// Whether it asks for a change, as a comment does unless it says otherwise.
    #[expect(
        clippy::trivially_copy_pass_by_ref,
        reason = "serde passes a field by reference"
    )]
    pub(crate) const fn is_fix(&self) -> bool {
        matches!(self, Self::Fix)
    }

    pub(crate) const fn name(self) -> &'static str {
        match self {
            Self::Fix => "Fix it",
            Self::Leave => "Leave it",
        }
    }
}

/// One line of the threads log: what the engineer decided in a thread. It stands until they
/// change it, whatever is said in the thread after it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Decision {
    /// The thread, by id: `C1` or `F1`.
    pub on: String,
    pub at: u64,
    pub action: Action,
    /// What the engineer adds.
    pub note: Option<String>,
    /// What to stop raising in this run, in the engineer's words.
    pub kind: Option<String>,
}

/// One line of the threads log: a question the engineer asked in a thread. Its record is
/// named `follow-up`, as it was when the engineer could also keep one for a submission.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Question {
    pub on: String,
    pub at: u64,
    pub body: String,
    /// False for one from before 2026-12-22 that waited for a submission.
    #[serde(default)]
    pub asked: bool,
}

/// One line of the threads log: the engineer read the latest answer in a thread.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Opened {
    pub on: String,
    pub at: u64,
}

/// A mark from before 2026-12-22, when the engineer marked what was said last in a thread.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Mark {
    Up,
    Down,
    Question,
}

impl Mark {
    pub(crate) const fn emoji(self) -> &'static str {
        match self {
            Self::Up => "👍",
            Self::Down => "👎",
            Self::Question => "❓",
        }
    }
}

/// One line of a threads log from before 2026-12-22: a mark, or none where it was taken off.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Marking {
    pub on: String,
    pub at: u64,
    pub mark: Option<Mark>,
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
        .filter(|(_, entry)| matches!(entry, Entry::Decision(made) if names.contains(&made.on)))
        .map(|(at, _)| at)
        .collect()
}

/// The thread `id`, when the engineer can decide it or ask in it. A comment that hasn't gone
/// already says what they want.
pub(crate) fn open_to(entries: &[Entry], id: &str, worktree: &str) -> anyhow::Result<Thread> {
    let thread = threads::find(entries, id, worktree)?;
    if thread.comment.is_some() && thread.group == Group::Sending && thread.decision.is_none() {
        return Err(Error::CommentWaits { id: thread.id }.advise(advice::COMMENT_WAITS));
    }
    Ok(thread)
}

/// Records what the engineer decides in the thread `id`, in place of a decision there that
/// hasn't gone. With no `choice`, it takes that decision back.
///
/// # Errors
///
/// Returns [`Error::NoReview`], [`Error::NoComment`], or [`Error::NoFinding`] when there's no such
/// thread, [`Error::CommentWaits`] for a comment that hasn't gone, and [`Error::NotDecided`] when
/// there's nothing to take back. Returns [`Error::State`] when the log can't be read or written.
pub fn decide(
    space: &Space,
    folder: &Path,
    id: &str,
    choice: Option<(Action, Option<String>, Option<String>)>,
    at: u64,
) -> anyhow::Result<Decided> {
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

/// Records that the engineer read the latest answer in the thread `id`. One they've read
/// already records nothing.
///
/// # Errors
///
/// Returns [`Error::NoReview`], [`Error::NoComment`], or [`Error::NoFinding`] when there's no such
/// thread, and [`Error::State`] when the log can't be read or written.
pub fn open(space: &Space, folder: &Path, id: &str, at: u64) -> anyhow::Result<Decided> {
    let (worktree, _) = findings::review_of(space, folder)?;
    space
        .threads(&worktree)
        .append_after(|entries: Vec<Entry>| {
            let thread = threads::find(&entries, id, &worktree)?;
            let opened = Opened {
                on: thread.id.clone(),
                at,
            };
            let decided = Decided {
                schema: review::SCHEMA,
                on: thread.id,
                decision: thread
                    .decision
                    .filter(|made| made.sent.is_none())
                    .map(|made| made.made),
                did: "is read".to_string(),
            };
            Ok((thread.unopened.then_some(Entry::Opened(opened)), decided))
        })
}

#[cfg(test)]
mod tests;
