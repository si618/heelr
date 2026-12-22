//! `heelr start`: the agent that a terminal Heelr started runs. It's the command of each
//! template that starts a real agent.

use std::path::Path;

use crate::error::Error;
use crate::hc::Hc;
use crate::limits::{self, Folders};
use crate::roles::{self, Command};
use crate::session;
use crate::settings;
use crate::state::Space;

/// A program to run in place of `heelr start`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Agent {
    pub program: &'static str,
    pub arguments: Vec<String>,
    /// Why the profile files weren't compared with the space's copy of them. The agent
    /// starts all the same.
    pub compare_error: Option<String>,
}

/// The agent this terminal runs, from the profile its `heelr.agent` label names: the arguments
/// that [`session::start`] gives for its session, which it records, then the limits of the
/// terminal's role, with `folders` where this machine has them. A profile file that changed
/// since the space's last-seen copy is news in the space. The other parameters are
/// [`session::start`]'s.
///
/// # Errors
///
/// Returns [`Error::WrongRole`] or [`Error::OlderRole`] when this terminal's role runs no agent,
/// and then records nothing. Returns the errors of [`session::start`].
pub fn agent(
    hc: &impl Hc,
    root: &Path,
    folder: &Path,
    folders: &Folders,
    new_id: impl FnOnce() -> String,
    at: u64,
    delivered: impl FnOnce(&Space, &Path) -> Option<String>,
) -> anyhow::Result<Agent> {
    let role = roles::check(hc, Command::Start, None)?.ok_or(Error::NoRole)?;
    let limits = limits::of(&role, folders).ok_or(Error::NoRole)?;
    let started = session::start(hc, root, folder, new_id, at, delivered)?;
    let settings = folders
        .heelr_config()
        .map(|config| config.join(settings::FILE));
    let compared = settings::compare_profiles(&started.space.with_settings(settings), at);
    let mut arguments = started.arguments;
    arguments.extend(started.profile.syntax.arguments(&limits));
    Ok(Agent {
        program: started.profile.program,
        arguments,
        compare_error: match compared {
            Ok(compared) => compared.trouble(),
            Err(error) => Some(format!("{error:#}")),
        },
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
