//! `heelr pr`: opens a pull request, says where its review is, and removes it.

use std::env;

use heelr::hc::{CLI_LIMIT, HcCli};
use heelr::{pr, roles, run};

use crate::args::PrCommand;
use crate::support::render;

/// Runs a `heelr pr` command.
pub(crate) fn command(hc: &HcCli, command: PrCommand) -> anyhow::Result<String> {
    match command {
        PrCommand::List { json } => Ok(render(&pr::list()?, json, pr::Listed::to_text)),
        PrCommand::Review { pull, json } => {
            roles::check(hc, roles::Command::PrReview, None)?;
            // A removed folder stops no link. A number needs the folder's remotes, so it's refused.
            let folder = env::current_dir().ok();
            let limited = HcCli::from_env().within(CLI_LIMIT);
            let opened = pr::review(&limited, folder.as_deref(), &pull, run::now())?;
            Ok(render(&opened, json, pr::Opened::to_text))
        }
        PrCommand::Remove { pull, yes, json } => {
            roles::check(hc, roles::Command::PrRemove, None)?;
            let folder = env::current_dir().ok();
            let removal = pr::remove(folder.as_deref(), &pull, yes)?;
            Ok(render(&removal, json, pr::Removal::to_text))
        }
        PrCommand::Pushed { folder, now } => {
            roles::check(hc, roles::Command::PrPushed, None)?;
            let asks = if now {
                pr::Asks::AtOnce
            } else {
                pr::Asks::WhenDue
            };
            let checked = pr::pushed(&folder, asks, run::now)?;
            Ok(render(&checked, true, |_| String::new()))
        }
        PrCommand::Which { pull, folder } => {
            let which = pr::which(folder.as_deref(), pull.as_deref())?;
            Ok(render(&which, true, |_| String::new()))
        }
    }
}
