//! What the watcher does for a review, with no model turn: it opens a round and starts its
//! reviewer when a run is delivered, starts its verifiers when the reviewers finish, hands
//! the confirmed findings back to the run's worker when the verifiers finish, and ends
//! each reviewer's terminal once the reviewer's record says it's done. It also says when the
//! review has ended: a round has nothing for the worker to fix, the rounds ran out, or a
//! reviewer stopped before it said it was done.
//!
//! A reviewer records against the latest round, so no round opens while one reads. A
//! delivery that comes meanwhile is owed, and the round opens when the reviewer finishes.

use std::path::PathBuf;

mod advance;
mod agents;
mod debt;
mod delivery;
#[cfg(test)]
pub(crate) mod fixture;
mod late;
mod live;
mod resume;
mod retry;
mod settings;
mod standing;
mod stuck;
mod turn;
mod unstarted;
mod untasked;

pub(crate) use advance::{
    decided_since, earlier, handed_back, handed_back_within, read_clean, threads_of,
};
pub use agents::{Agents, Ended, ReviewRole};
pub(crate) use debt::claimed;
pub use delivery::{expected, of_run};
pub(crate) use late::{Late, confirmed_since, late_in};
pub use live::{Live, WorksOn};
pub use resume::{at_start, owed_at_start};
pub use retry::retry;
pub use settings::verifiers_in;
pub use standing::Standing;
pub(crate) use standing::{Worker, owed, owed_by, standing, standing_of_run};
#[cfg(test)]
pub use turn::turn_ended;
pub use turn::turn_ended_among;

/// The detail of the news that a run is ready without a review, because no file of its work
/// differs from the base.
pub const NO_CHANGE: &str = "it got no review: no file differs from the base";

/// How the news starts that says a review couldn't start. The watcher still tries, so a
/// review that then starts takes the run off the inbox again.
pub(crate) const NOT_STARTED: &str = "its review couldn't start";

/// What the watcher still has to do for a review. It tries again when a reviewer's turn
/// ends, and at each heartbeat.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Owed {
    pub worktree: String,
    /// The folder of a delivery that no round holds yet.
    pub delivered: Option<PathBuf>,
}

/// What came of a step of a review: the lines to write, which can be none, what the
/// watcher still owes the review, and how the review ended when the step ended it.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Said {
    pub line: String,
    pub owed: Option<Owed>,
    pub closed: Option<Closed>,
    /// The news that the review couldn't start, when the step failed and nobody reads the
    /// delivery. The watcher tells it once trying again hasn't helped.
    pub stuck: Option<Closed>,
    /// What verifiers confirmed after the engineer approved the latest round.
    pub(crate) late: Option<Late>,
    /// What waits for the engineer in the rounds whose other findings go back to the worker.
    pub(crate) unsettled: Option<Unsettled>,
}

/// The findings that a verifier couldn't tell on and the engineer hasn't decided, of each round
/// whose others go back to the run's worker.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Unsettled {
    /// The run last delivered in the review's worktree.
    pub run: String,
    pub worktree: String,
    /// Each finding's id, and when it was recorded.
    pub findings: Vec<(String, u64)>,
}

/// How a review ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Close {
    /// Nothing is left for the worker to fix, so the run is ready for the engineer.
    Ready,
    /// Findings are still open that nobody is fixing, so the engineer decides.
    Stopped,
}

/// A review that ended, for the news of the run it reviewed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Closed {
    /// The run last delivered in the review's worktree.
    pub run: String,
    pub close: Close,
    /// What the news says of it.
    pub detail: String,
}

fn heading(worktree: &str, round: u32) -> String {
    format!("review of {worktree}, round {round}")
}
