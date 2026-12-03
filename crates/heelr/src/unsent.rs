//! What the engineer has said in a review and hasn't submitted: each pending comment, each
//! pending follow-up, and each mark the next submission sends. The inbox lists it, so a
//! review whose tab is closed can't hide it. It's read from each review's threads log, so
//! it's the same whether or not a tab shows the review.

use std::collections::BTreeSet;
use std::path::PathBuf;

use crate::error::Error;
use crate::findings::Entry;
use crate::fixes;
use crate::follow_ups::{self, Listed};
use crate::marks::{self, Mark};
use crate::review;
use crate::reviewing;
use crate::state::Space;
use crate::submit;

/// What one review holds for its next submission.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unsent {
    /// The run a submission goes to: the one last delivered in the review's worktree.
    pub run: String,
    /// The top folder of the worktree, which is where the review opens.
    pub folder: PathBuf,
    pub drafts: Drafts,
}

/// The things in one threads log that the next submission sends.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Drafts {
    /// When the engineer made the earliest of them, in milliseconds since the Unix epoch.
    pub since: u64,
    /// How many comments are pending.
    pub comments: usize,
    /// How many threads have a pending follow-up. A thread has one at a time.
    pub follow_ups: usize,
    /// Each mark that goes to the worker, in the order the log holds their threads.
    pub marks: Vec<Mark>,
}

impl Drafts {
    /// What a person reads for them: `2 comments, 1 follow-up, 1 👎 to send`.
    pub fn to_note(&self) -> String {
        let counted = |count: usize, one: &str| match count {
            0 => None,
            1 => Some(format!("1 {one}")),
            more => Some(format!("{more} {one}s")),
        };
        let marked = [Mark::Up, Mark::Down, Mark::Question].map(|kind| {
            let count = self.marks.iter().filter(|mark| **mark == kind).count();
            (count > 0).then(|| format!("{count} {}", kind.emoji()))
        });
        let parts: Vec<String> = [
            counted(self.comments, "comment"),
            counted(self.follow_ups, "follow-up"),
        ]
        .into_iter()
        .chain(marked)
        .flatten()
        .collect();
        format!("{} to send", parts.join(", "))
    }
}

/// Whether `entries` hold anything the engineer said. A log with none has nothing to
/// send, so nothing more is read for its review.
fn engineer_spoke(entries: &[Entry]) -> bool {
    entries.iter().any(|entry| {
        matches!(
            entry,
            Entry::Comment(_) | Entry::Mark(_) | Entry::FollowUp(_)
        )
    })
}

/// What the next submission sends from `entries`, by the rules `heelr review submit`
/// uses. `handed` are the findings Heelr handed to the worker to fix. `None` when it
/// sends nothing.
pub(crate) fn drafts(entries: &[Entry], handed: &BTreeSet<String>) -> Option<Drafts> {
    // A submission of the latest round sends the comments pending on every round.
    let comments = submit::pending(entries, u32::MAX);
    let marks = marks::to_send(entries, handed);
    let follow_ups = follow_ups::to_send(entries);
    let followed = follow_ups.iter().flat_map(|id| {
        follow_ups::listed(entries, id)
            .into_iter()
            .filter(Listed::pending)
            .map(|pending| pending.at)
    });
    let since = comments
        .iter()
        .map(|comment| comment.at)
        .chain(marks.iter().map(|mark| mark.at))
        .chain(followed)
        .min()?;
    Some(Drafts {
        since,
        comments: comments.len(),
        follow_ups: follow_ups.len(),
        marks: marks.into_iter().map(|mark| mark.mark).collect(),
    })
}

/// What each review in `space` holds for its next submission, in the order of the
/// worktrees' names. A review whose worktree is gone is left out, because a review is
/// read in its worktree. So is one with no run delivered in its worktree: the engineer
/// started it by hand, and an inbox item names a run.
pub(crate) fn in_space(space: &Space) -> Result<Vec<Unsent>, Error> {
    let mut unsent = Vec::new();
    for (worktree, rounds) in review::all(space)? {
        let Some(root) = rounds.first().map(|first| first.root.clone()) else {
            continue;
        };
        if !root.is_dir() {
            continue;
        }
        let entries: Vec<Entry> = space.threads(&worktree).read()?.records;
        if !engineer_spoke(&entries) {
            continue;
        }
        let handed = reviewing::handed_back(space, &worktree, &rounds)?;
        let Some(drafts) = drafts(&entries, &handed) else {
            continue;
        };
        let Some(run) = fixes::last_delivered(space, &root)? else {
            continue;
        };
        unsent.push(Unsent {
            run,
            folder: root,
            drafts,
        });
    }
    Ok(unsent)
}

#[cfg(test)]
mod tests;
