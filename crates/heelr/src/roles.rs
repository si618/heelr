//! The commands only an agent Heelr started runs, and the `heelr.role` of the terminal each
//! runs in. Each refuses a terminal of any other role, such as the engineer's own, which
//! carries none.

use crate::error::Error;
use crate::hc::{Hc, Role};

/// A command that only an agent Heelr started runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentCommand {
    /// `heelr run status`, which a worker runs after each step.
    RunStatus,
    /// `heelr run deliver`, which a worker runs when its run is done.
    RunDeliver,
    /// `heelr review reply`, which a worker runs to answer a finding or a comment.
    ReviewReply,
    /// `heelr review finding`, which a round's reviewer runs for each defect.
    ReviewFinding,
    /// `heelr review done`, which a round's reviewer runs when it has read the round.
    ReviewDone,
    /// `heelr review vote`, which a verifier runs for each finding it judges.
    ReviewVote,
    /// `heelr watch`, which `heelr up` starts as the space's watcher.
    Watch,
}

const WORKER: &[Role] = &[Role::Worker];
const REVIEWER: &[Role] = &[Role::Reviewer, Role::Security, Role::Adversary];
const VERIFIER: &[Role] = &[Role::Verifier];
const WATCH: &[Role] = &[Role::Watch];

impl AgentCommand {
    /// Every command, in the order `heelr --help` lists them.
    pub const ALL: [Self; 7] = [
        Self::RunStatus,
        Self::RunDeliver,
        Self::ReviewFinding,
        Self::ReviewVote,
        Self::ReviewDone,
        Self::ReviewReply,
        Self::Watch,
    ];

    /// The command as a person types it.
    pub fn name(self) -> &'static str {
        match self {
            Self::RunStatus => "heelr run status",
            Self::RunDeliver => "heelr run deliver",
            Self::ReviewReply => "heelr review reply",
            Self::ReviewFinding => "heelr review finding",
            Self::ReviewDone => "heelr review done",
            Self::ReviewVote => "heelr review vote",
            Self::Watch => "heelr watch",
        }
    }

    /// The roles of the terminals it runs in.
    pub fn roles(self) -> &'static [Role] {
        match self {
            Self::RunStatus | Self::RunDeliver | Self::ReviewReply => WORKER,
            Self::ReviewFinding | Self::ReviewDone => REVIEWER,
            Self::ReviewVote => VERIFIER,
            Self::Watch => WATCH,
        }
    }
}

/// The role of the terminal this runs in, when it's one that `command` runs in. A terminal
/// with no `heelr.role`, such as the engineer's own, or with another role, is refused with
/// an error that names the roles `command` needs and the one it found.
pub fn check(hc: &impl Hc, command: AgentCommand) -> Result<Role, Error> {
    let found = match hc.own_address() {
        Some(address) => Role::of(&hc.terminal(address)?.labels),
        None => None,
    };
    match found {
        Some(role) if command.roles().contains(&role) => Ok(role),
        found => Err(Error::WrongRole {
            command: command.name(),
            needs: command.roles(),
            found,
        }),
    }
}

#[cfg(test)]
mod tests;
