//! The kind of change a review reads. It says who can change the code, who answers a
//! question, what a round holds, and what finishing the review does. Nothing else asks which
//! kind it is.

use std::path::Path;

use crate::finish::Destination;
use crate::pr::{self, Pull, Pushes};
use crate::record::Action;
use crate::review::BaseFrom;
use crate::threads::{Group, Thread};

/// A change under review.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Change {
    /// The work of a run, which its worker can change.
    Run,
    /// A pull request, which nobody here changes, and where nothing is posted.
    Pull,
}

impl Change {
    /// The kind whose rounds compare with a base from `from`.
    pub(crate) const fn of(from: BaseFrom) -> Self {
        match from {
            BaseFrom::PullRequest => Self::Pull,
            BaseFrom::Given | BaseFrom::BranchPoint | BaseFrom::Head | BaseFrom::Empty => Self::Run,
        }
    }

    /// The kind the worktree at `root` is for, whichever space reads it.
    pub(crate) fn checked_out_at(root: &Path) -> anyhow::Result<Self> {
        Ok(pr::at(root)?.map_or(Self::Run, |_| Self::Pull))
    }

    /// Whether a round can freeze the files of its worktree. A pull request's worktree holds
    /// its base branch.
    pub(crate) const fn freezes_files(self) -> bool {
        match self {
            Self::Run => true,
            Self::Pull => false,
        }
    }

    /// Whether a round tells apart what its branch merged in. A pull request's base moves past
    /// that.
    pub(crate) const fn sorts_merges(self) -> bool {
        matches!(self, Self::Run)
    }

    /// Where what the engineer said goes when they finish, and the heading over it.
    pub(crate) const fn destination(self) -> (Destination, &'static str) {
        match self {
            Self::Run => (Destination::Author, "For the worker"),
            Self::Pull => (Destination::You, "Your comments"),
        }
    }

    /// Whether finishing the review sends what the engineer said.
    pub(crate) const fn sends(self) -> bool {
        matches!(self, Self::Run)
    }

    /// What becomes of something the engineer said, where the list names it.
    pub(crate) const fn does(self, action: Action) -> &'static str {
        match self {
            Self::Run => action.name(),
            Self::Pull => "Only you see it",
        }
    }

    /// What `heelr review comment` says it did with a comment.
    pub(crate) fn kept(self, action: Action) -> String {
        match self {
            Self::Run => format!("`{}`, and goes when you finish", action.name()),
            Self::Pull => "kept, and only you see it".to_string(),
        }
    }

    /// Words the state of each of `threads` that waits to be sent for this kind of change.
    pub(crate) fn word(self, mut threads: Vec<Thread>) -> Vec<Thread> {
        let waits = |thread: &&mut Thread| thread.group == Group::Sending;
        if !self.sends() {
            for thread in threads.iter_mut().filter(waits) {
                thread.state = "only you see it".to_string();
            }
        }
        threads
    }

    /// The pull request that's checked out at `root`, for the header. A run has none.
    pub(crate) fn pull(self, root: &Path) -> anyhow::Result<Option<Pull>> {
        match self {
            Self::Run => Ok(None),
            Self::Pull => pr::at(root),
        }
    }

    /// The description of the pull request at `root` as of round `n`. A run has none.
    pub(crate) fn description(self, root: &Path, n: u32) -> anyhow::Result<Option<String>> {
        match self {
            Self::Run => Ok(None),
            Self::Pull => pr::description(root, n),
        }
    }

    /// What GitHub said since of the pull request at `root`, whose latest round is at `head`, as
    /// it stands at `now`. A run has none.
    pub(crate) fn pushes(self, root: &Path, head: &str, now: u64) -> Option<Pushes> {
        match self {
            Self::Run => None,
            Self::Pull => Some(pr::pushes(root, head, now)),
        }
    }

    /// What the button that finishes round `n` says, with `fixes` to send. A change that
    /// finishing does nothing to has none.
    pub(crate) fn button(self, fixes: usize, n: u32) -> Option<String> {
        match (self, fixes) {
            (Self::Pull, _) => None,
            (Self::Run, 0) => Some(format!("Approve round {n}")),
            (Self::Run, 1) => Some("Send 1 fix".to_string()),
            (Self::Run, fixes) => Some(format!("Send {fixes} fixes")),
        }
    }

    /// What finishing round `n` leads to, with `fixes` to send.
    pub(crate) fn outcome(self, fixes: usize, n: u32) -> String {
        match (self, fixes) {
            (Self::Pull, _) => "Nothing is posted yet".to_string(),
            (Self::Run, 0) => "Approves the run, and pushes and merges nothing".to_string(),
            (Self::Run, _) => format!("The worker makes the fixes and delivers round {}", n + 1),
        }
    }
}
