//! `heelr pr`: opens a pull request, and says where its review is.

use std::env;

use heelr::error::Error;
use heelr::hc::HcCli;
use heelr::{pr, roles, run, state};

use crate::args::PrCommand;
use crate::support::render;

/// Runs a `heelr pr` command.
pub(crate) fn command(hc: &HcCli, command: PrCommand) -> anyhow::Result<String> {
    match command {
        PrCommand::List { json } => Ok(render(&pr::list()?, json, pr::Listed::to_text)),
        PrCommand::Review { url, space, json } => {
            roles::check(hc, roles::Command::PrReview, None)?;
            let folder = env::current_dir().map_err(|source| Error::NoFolder { source })?;
            let root = state::root_from_env()?;
            let opened = pr::review(hc, &root, space.as_deref(), &folder, &url, run::now())?;
            Ok(render(&opened, json, pr::Opened::to_text))
        }
    }
}
