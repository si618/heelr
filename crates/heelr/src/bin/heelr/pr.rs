//! `heelr pr`: opens a pull request, and says where its review is.

use std::env;

use heelr::error::Error;
use heelr::hc::{CLI_LIMIT, HcCli};
use heelr::{pr, roles, run};

use crate::args::PrCommand;
use crate::support::render;

/// Runs a `heelr pr` command.
pub(crate) fn command(hc: &HcCli, command: PrCommand) -> anyhow::Result<String> {
    match command {
        PrCommand::List { json } => Ok(render(&pr::list()?, json, pr::Listed::to_text)),
        PrCommand::Review { url, json } => {
            roles::check(hc, roles::Command::PrReview, None)?;
            let folder = env::current_dir().map_err(|source| Error::NoFolder { source })?;
            let limited = HcCli::from_env().within(CLI_LIMIT);
            let opened = pr::review(&limited, &folder, &url, run::now())?;
            Ok(render(&opened, json, pr::Opened::to_text))
        }
    }
}
