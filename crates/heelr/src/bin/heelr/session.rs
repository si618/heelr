//! `heelr session` and `heelr run session`.

use std::env;
use std::process::ExitCode;

use heelr::error::Error;
use heelr::hc::HcCli;
use heelr::{fixes, run, session, state};

/// Prints the arguments that give this terminal's agent its session, and records it.
pub(crate) fn command(hc: &HcCli) -> anyhow::Result<(String, ExitCode)> {
    let root = state::root_from_env()?;
    let folder = env::current_dir().map_err(|source| Error::NoFolder { source })?;
    let new_id = || uuid::Uuid::new_v4().to_string();
    let arguments = session::start(
        hc,
        &root,
        &folder,
        new_id,
        run::now(),
        fixes::last_delivered_from,
    )?;
    Ok((arguments, ExitCode::SUCCESS))
}
