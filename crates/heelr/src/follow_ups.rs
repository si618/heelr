//! What the engineer says next in a thread: a follow-up, on a comment the worker answered
//! or on a finding. It's tied to the comment's or the finding's id, so each is a thread in
//! the review's threads log: the comment or the finding, each answer, each mark, and each
//! follow-up, in the order they were recorded. `heelr review follow-up` adds one that
//! stays pending until the next `heelr review submit`, and with `--now` sends it at once,
//! as `heelr review ask` sends a question. The worker answers on the same id with
//! `heelr review reply`.

use std::fmt::Write as _;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::error::{Error, advice};
use crate::findings::{self, Entry};
use crate::marks::{self, On};
use crate::review;
use crate::state::{Moves, Space};
use crate::subjects::{self, Subject};

/// One line of the threads log: what the engineer says next in a thread.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FollowUp {
    /// The comment or the finding whose thread it's in, by id: `C1` or `F1`.
    pub on: String,
    pub at: u64,
    pub body: String,
    /// Whether `heelr review follow-up --now` sent the worker it at once. No submission
    /// sends one.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub asked: bool,
}

/// A follow-up with where it is in its thread, as `heelr review diff` and
/// `heelr review show` give it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(rename = "FollowUp"))]
pub struct Listed {
    /// The comment or the finding whose thread it's in, by id: `C1` or `F1`.
    pub on: String,
    pub at: u64,
    pub body: String,
    /// Whether it went to the worker at once.
    pub asked: bool,
    /// The submission that sent it to the worker, by id. None for one that went at
    /// once, and for one the next submission still has to send.
    pub sent: Option<String>,
    /// How many of the worker's answers in the thread came before it. The worker has
    /// answered it once the thread has more answers than that. A pending one counts every
    /// answer, because its submission puts it after them.
    pub after: u32,
}

impl Listed {
    /// Whether the next submission still has to send it.
    pub const fn pending(&self) -> bool {
        !self.asked && self.sent.is_none()
    }

    /// One line for a person: whether it's pending, and what it says.
    pub fn to_line(&self) -> String {
        let state = match (&self.sent, self.asked) {
            (Some(sent), _) => format!("sent in submission {sent}"),
            (None, true) => "asked".to_string(),
            (None, false) => "pending".to_string(),
        };
        format!("you followed up ({state}): {}", one_line(&self.body))
    }
}

/// A body with its lines joined, as a comment's line has it.
fn one_line(body: &str) -> String {
    body.lines().map(str::trim).collect::<Vec<_>>().join(" ")
}

/// The follow-ups in the thread of the comment or the finding `id`, the earliest first. A follow-up that isn't a
/// question is pending until a submission after it names its comment in `follow_ups`.
pub(crate) fn listed(entries: &[Entry], id: &str) -> Vec<Listed> {
    // A thread of findings is one thread, so a line on any id that names it counts, and
    // each follow-up is given under `id`.
    let names = subjects::names(entries, id);
    let mut found: Vec<Listed> = Vec::new();
    let mut answers = 0;
    for entry in entries {
        match entry {
            Entry::Reply(reply) if names.contains(&reply.on) => answers += 1,
            Entry::FollowUp(said) if names.contains(&said.on) => found.push(Listed {
                on: id.to_string(),
                at: said.at,
                body: said.body.clone(),
                asked: said.asked,
                sent: None,
                after: answers,
            }),
            Entry::Submission(submission)
                if submission.follow_ups.iter().any(|on| names.contains(on)) =>
            {
                for pending in found.iter_mut().filter(|one| one.pending()) {
                    pending.sent = Some(submission.id.clone());
                }
            }
            _ => {}
        }
    }
    // A pending one goes after every answer when it's submitted, so it waits on none.
    for pending in found.iter_mut().filter(|one| one.pending()) {
        pending.after = answers;
    }
    found
}

/// The comments and the findings in `entries` with a follow-up the next submission
/// sends, by id, in the order the log holds them.
pub(crate) fn to_send(entries: &[Entry]) -> Vec<String> {
    Subject::all(entries)
        .into_iter()
        .map(Subject::id)
        .filter(|id| listed(entries, id).iter().any(Listed::pending))
        .map(String::from)
        .collect()
}

/// The follow-ups in the threads of the comments and the findings `ids`, in that order,
/// each thread's earliest first.
///
/// # Errors
///
/// Returns [`Error::State`] when the review's threads log can't be read.
pub fn of(space: &Space, worktree: &str, ids: &[&str]) -> anyhow::Result<Vec<Listed>> {
    let entries: Vec<Entry> = space.threads(worktree).read()?.records;
    Ok(ids.iter().flat_map(|id| listed(&entries, id)).collect())
}

/// The comment or the finding `id` in `entries`, when the engineer can follow up on it:
/// the review holds it, and it's a finding or a comment the worker has answered.
pub(crate) fn followable<'a>(
    entries: &'a [Entry],
    id: &str,
    worktree: &str,
) -> anyhow::Result<Subject<'a>> {
    let subject = Subject::find(entries, id, worktree)?;
    if !subject.opens_its_thread() && !subjects::answered(entries, id) {
        return Err(Error::NoAnswer {
            id: id.to_string(),
            nothing: "follow up on",
        }
        .advise(advice::NO_ANSWER));
    }
    Ok(subject)
}

/// A thread as its worker reads it, under a heading at `level`: the comment or the
/// finding with its code, then each answer, the mark on the latest thing said, and each
/// follow-up, in the order they were recorded. A mark on a finding the worker hasn't
/// answered comes straight after the finding. With `pending`, the engineer's pending
/// follow-ups are in it, as a submission that sends them needs. `submitted` is the
/// round the worker is told of, so a thread that began on another says which.
pub(crate) fn exchange(
    entries: &[Entry],
    subject: Subject,
    submitted: u32,
    level: &str,
    pending: bool,
) -> String {
    let id = subject.id();
    let names = subjects::names(entries, id);
    let mut text = subject.opening(submitted, level);
    let said = listed(entries, id);
    let mut follow_ups = said.iter();
    let mut turns: Vec<String> = Vec::new();
    // The mark is on the latest answer, so it goes straight after it. With no answer,
    // it's on the finding, and goes first.
    let mut marked_at = None;
    for entry in entries {
        match entry {
            Entry::Reply(reply) if names.contains(&reply.on) => {
                turns.push(format!(
                    "You proposed {}:\n\n{}\n",
                    reply.proposes.name(),
                    reply.note
                ));
                marked_at = Some(turns.len());
            }
            Entry::FollowUp(follow_up) if names.contains(&follow_up.on) => {
                let listed = follow_ups.next();
                if pending || listed.is_some_and(|listed| !listed.pending()) {
                    turns.push(format!("The engineer followed up:\n\n{}\n", follow_up.body));
                }
            }
            _ => {}
        }
    }
    if let Some(latest) = marks::latest(entries, id) {
        let (at, what, on) = match marked_at {
            Some(at) => (at, "that answer", On::Answer),
            None => (0, "the finding", On::Finding),
        };
        turns.insert(
            at,
            format!(
                "The engineer marked {what} {}: {}.\n",
                latest.mark.emoji(),
                latest.mark.says(on)
            ),
        );
    }
    for turn in turns {
        let _ = write!(text, "\n{turn}");
    }
    text
}

/// What `heelr review follow-up` did without `--now`.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Followed {
    pub schema: u32,
    /// Whether it took the place of a pending follow-up in the thread.
    pub replaced: bool,
    /// Whether the pending follow-up was removed. Otherwise it's pending.
    pub removed: bool,
    /// The follow-up as it's pending now, or as it was when it was removed.
    #[serde(flatten)]
    pub follow_up: FollowUp,
}

impl Followed {
    /// The result as the engineer sees it in a terminal.
    pub fn to_text(&self) -> String {
        let on = &self.follow_up.on;
        if self.removed {
            format!("removed your pending follow-up on {on}")
        } else if self.replaced {
            format!("changed your pending follow-up on {on}, which goes when you submit")
        } else {
            format!("your follow-up on {on} is pending, and goes when you submit")
        }
    }
}

/// Where the pending follow-ups in the thread of `id` are among `entries`, counted from
/// 0. A thread has one at a time.
pub(crate) fn pending_places(entries: &[Entry], id: &str) -> Vec<usize> {
    let names = subjects::names(entries, id);
    let pending: Vec<bool> = listed(entries, id).iter().map(Listed::pending).collect();
    entries
        .iter()
        .enumerate()
        .filter(|(_, entry)| matches!(entry, Entry::FollowUp(said) if names.contains(&said.on)))
        .zip(pending)
        .filter_map(|((at, _), pending)| pending.then_some(at))
        .collect()
}

/// The follow-up at the first of `places` in `entries`, if any.
fn pending_one<'a>(entries: &'a [Entry], places: &[usize]) -> Option<&'a FollowUp> {
    places.first().and_then(|at| match &entries[*at] {
        Entry::FollowUp(said) => Some(said),
        _ => None,
    })
}

/// Adds a pending follow-up in the thread of the comment or the finding `id` of the
/// review of the worktree `folder` is in, for the next submission to send. A thread has
/// one pending follow-up at a time, so a second takes the place of the first. Either way
/// it goes last in the log, after every answer the worker has given. A comment the worker
/// hasn't answered is refused, and a finding isn't.
///
/// # Errors
///
/// Returns [`Error::NoReview`] when `folder` isn't in a worktree under review, and
/// [`Error::CommentEmpty`] when `body` is blank. Returns [`Error::NoComment`] or
/// [`Error::NoFinding`] when the review has no `id`, and [`Error::NoAnswer`] for a comment the
/// worker hasn't answered. Returns [`Error::State`] when the log can't be read or written.
pub fn add(
    space: &Space,
    folder: &Path,
    id: &str,
    body: &str,
    at: u64,
) -> anyhow::Result<Followed> {
    let (worktree, _) = findings::review_of(space, folder)?;
    let body = body.trim();
    if body.is_empty() {
        return Err(Error::CommentEmpty.advise(advice::COMMENT_EMPTY));
    }
    // The check, taking the pending one out, and adding this one are one step, so two
    // follow-ups added at once leave one pending.
    space.threads(&worktree).move_then(
        |entries: &[Entry]| {
            // It's on the thread, under the id of the finding the thread shows.
            let follow_up = FollowUp {
                on: followable(entries, id, &worktree)?.id().to_string(),
                at,
                body: body.to_string(),
                asked: false,
            };
            let remove = pending_places(entries, id);
            let replaced = !remove.is_empty();
            let moves = Moves {
                remove,
                append: vec![Entry::FollowUp(follow_up.clone())],
            };
            Ok((moves, (replaced, follow_up)))
        },
        |(replaced, follow_up)| {
            Ok(Followed {
                schema: review::SCHEMA,
                replaced,
                removed: false,
                follow_up,
            })
        },
    )
}

/// Removes the pending follow-up in the thread of the comment or the finding `id` of the
/// review of the worktree `folder` is in. One that went to the worker stays, because the worker has
/// read it.
///
/// # Errors
///
/// Returns [`Error::NoReview`] when `folder` isn't in a worktree under review, and
/// [`Error::NoFollowUpPending`] when the thread `id` has no pending follow-up. Returns
/// [`Error::State`] when the log can't be read or written.
pub fn remove(space: &Space, folder: &Path, id: &str) -> anyhow::Result<Followed> {
    let (worktree, _) = findings::review_of(space, folder)?;
    space.threads(&worktree).move_then(
        |entries: &[Entry]| {
            let remove = pending_places(entries, id);
            let follow_up = pending_one(entries, &remove)
                .cloned()
                .ok_or_else(|| Error::NoFollowUpPending { id: id.to_string() })?;
            let moves = Moves {
                remove,
                append: Vec::new(),
            };
            Ok((moves, follow_up))
        },
        |follow_up| {
            Ok(Followed {
                schema: review::SCHEMA,
                replaced: false,
                removed: true,
                follow_up,
            })
        },
    )
}

#[cfg(test)]
mod tests;
