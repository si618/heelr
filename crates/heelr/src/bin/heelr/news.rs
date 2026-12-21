//! `heelr news`.

use std::process::ExitCode;
use std::thread;
use std::time::Duration;

use heelr::error::Error;
use heelr::hc::HcCli;
use heelr::roles::Command as Checked;
use heelr::{news_wait, roles, run, state};

use crate::args::NewsCommand;
use crate::support::render;

/// Runs a `heelr news` command.
pub(crate) fn command(hc: &HcCli, command: NewsCommand) -> Result<(String, ExitCode), Error> {
    let (caught, json) = match command {
        NewsCommand::Read { space, json } => {
            roles::check(hc, Checked::NewsRead, None)?;
            let root = state::root_from_env()?;
            (
                news_wait::read(hc, &root, space.as_deref(), run::now())?,
                json,
            )
        }
        NewsCommand::Wait { held, space, json } => {
            roles::check(hc, Checked::NewsWait, None)?;
            let root = state::root_from_env()?;
            let caught = news_wait::wait(
                hc,
                &root,
                space.as_deref(),
                Duration::from_secs(held),
                run::now,
                thread::sleep,
            )?;
            (caught, json)
        }
    };
    Ok((
        render(&caught, json, news_wait::Caught::to_text),
        ExitCode::SUCCESS,
    ))
}
