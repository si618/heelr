//! `heelr start`: the agent that a terminal Heelr started runs. It's the command of each
//! template that starts a real agent.

use std::path::Path;

use crate::error::Error;
use crate::hc::Hc;
use crate::roles::{self, Command};
use crate::session;
use crate::state::Space;

/// A program to run in place of `heelr start`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Agent {
    pub program: &'static str,
    pub arguments: Vec<String>,
}

/// The agent this terminal runs, from the profile its `heelr.agent` label names: the arguments
/// that [`session::start`] gives for its session, which it records, then the profile's limits
/// for the terminal's role. The parameters are [`session::start`]'s.
///
/// # Errors
///
/// Returns [`Error::WrongRole`] or [`Error::OlderRole`] when this terminal's role runs no agent,
/// and then records nothing. Returns the errors of [`session::start`].
pub fn agent(
    hc: &impl Hc,
    root: &Path,
    folder: &Path,
    new_id: impl FnOnce() -> String,
    at: u64,
    delivered: impl FnOnce(&Space, &Path) -> Option<String>,
) -> anyhow::Result<Agent> {
    let role = roles::check(hc, Command::Start, None)?.ok_or(Error::NoRole)?;
    let started = session::start(hc, root, folder, new_id, at, delivered)?;
    let limits = started.profile.limits.of(&role).ok_or(Error::NoRole)?;
    let mut arguments = started.arguments;
    arguments.extend(limits.iter().map(ToString::to_string));
    Ok(Agent {
        program: started.profile.program,
        arguments,
    })
}

/// The error for a `program` that didn't start, which this terminal shows before it ends.
pub fn not_started(program: &'static str, source: std::io::Error) -> anyhow::Error {
    Error::AgentNotStarted { program, source }.advise(format!(
        "install `{program}` in a folder on the `PATH` herdr-core starts a terminal with, which on Windows means `{program}.exe`, because Heelr runs no `.cmd`. `heelr doctor` checks it"
    ))
}

#[cfg(test)]
mod tests;
