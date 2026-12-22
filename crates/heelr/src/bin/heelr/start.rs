//! `heelr start`, and `heelr session` and `heelr run session`, for a template that
//! starts its agent itself.

use std::env;
use std::path::PathBuf;
use std::process::{Command, ExitCode};

use heelr::error::Error;
use heelr::hc::HcCli;
use heelr::limits::Folders;
use heelr::{fixes, process, run, session, start, state};

/// Records this terminal's session, and runs its agent in place of this program. It returns
/// only when the agent didn't start.
pub(crate) fn command(hc: &HcCli) -> anyhow::Result<(String, ExitCode)> {
    let (root, folder) = places()?;
    let agent = start::agent(
        hc,
        &root,
        &folder,
        &Folders::from_env(),
        new_id,
        run::now(),
        fixes::last_delivered_from,
    )?;
    if let Some(reason) = &agent.compare_error {
        eprintln!("heelr: couldn't compare the profile files with this space's copy: {reason}");
    }
    let source = process::replace_with(Command::new(agent.program).args(&agent.arguments));
    Err(start::not_started(agent.program, source))
}

/// Prints the arguments that give this terminal's agent its session, and records it.
pub(crate) fn session(hc: &HcCli) -> anyhow::Result<(String, ExitCode)> {
    let (root, folder) = places()?;
    let started = session::start(
        hc,
        &root,
        &folder,
        new_id,
        run::now(),
        fixes::last_delivered_from,
    )?;
    Ok((started.to_line(), ExitCode::SUCCESS))
}

/// The state folder, and the folder the agent starts in.
fn places() -> anyhow::Result<(PathBuf, PathBuf)> {
    let root = state::root_from_env()?;
    let folder = env::current_dir().map_err(|source| Error::NoFolder { source })?;
    Ok((root, folder))
}

fn new_id() -> String {
    uuid::Uuid::new_v4().to_string()
}
