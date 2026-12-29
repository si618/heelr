//! What the engineer has said in a review and hasn't sent. The inbox lists it, so a review
//! whose tab is closed can't hide it. It's read from each review's threads log, so it's the
//! same whether or not a tab shows the review.

use std::path::PathBuf;

use crate::fixes;
use crate::review::Round;
use crate::reviewing;
use crate::state::Space;
use crate::threads::Thread;

/// What one review holds for the engineer to send.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Unsent {
    /// The run it goes to: the one last delivered in the review's worktree.
    pub run: String,
    /// The top folder of the worktree, which is where the review opens.
    pub folder: PathBuf,
    /// When the engineer said the earliest of it, in milliseconds since the Unix epoch.
    pub since: u64,
    /// How many threads it's in.
    pub count: usize,
    /// How many findings that a verifier couldn't tell on are still to decide, when what waits
    /// decides another of them.
    pub left_unsettled: Option<usize>,
}

impl Unsent {
    /// What a person reads for it: `2 decisions to send`.
    pub fn to_note(&self) -> String {
        match self.count {
            1 => "1 decision to send".to_string(),
            count => format!("{count} decisions to send"),
        }
    }
}

/// When the engineer said what waits to be sent in `thread`. None when nothing waits.
fn waits_since(thread: &Thread) -> Option<u64> {
    thread.sends_fix()?;
    let decided = thread.decision.as_ref().map(|made| made.made.at);
    decided.or_else(|| thread.comment.as_ref().map(|comment| comment.at))
}

/// What each of `reviews`, all of `space`'s, holds for its next submission, in the order of
/// the worktrees' names. A review whose worktree is gone is left out, because a review is
/// read in its worktree. So is one with no run delivered in its worktree: the engineer
/// started it by hand, and an inbox item names a run.
pub(crate) fn in_space(
    space: &Space,
    reviews: &[(String, Vec<Round>)],
) -> anyhow::Result<Vec<Unsent>> {
    let mut unsent = Vec::new();
    for (worktree, rounds) in reviews {
        let Some(root) = rounds.first().map(|first| first.root.clone()) else {
            continue;
        };
        if !root.is_dir() {
            continue;
        }
        let threads = reviewing::threads_of(space, worktree, rounds)?;
        let waits: Vec<u64> = threads.iter().filter_map(waits_since).collect();
        let decides_one = threads.iter().any(Thread::settles_when_sent);
        let left = threads.iter().filter(|it| it.is_unsettled()).count();
        let Some(since) = waits.iter().min().copied() else {
            continue;
        };
        let Some(run) = fixes::last_delivered(space, &root)? else {
            continue;
        };
        unsent.push(Unsent {
            run,
            folder: root,
            since,
            count: waits.len(),
            left_unsettled: decides_one.then_some(left),
        });
    }
    Ok(unsent)
}

#[cfg(test)]
mod tests;
