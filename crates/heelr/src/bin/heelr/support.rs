//! What several `heelr` commands share: how a result is printed, this program's path, the
//! config folder's playbooks and reviewers, and the engineer's list of commands.

use std::env;
use std::path::PathBuf;

use clap::CommandFactory;
use heelr::error::Error;
use heelr::{commands, playbook, reviewers, settings};
use serde::Serialize;

use crate::args::{self, Cli};

/// This program's full path, which the watcher it starts runs. herdr-core doesn't search
/// this terminal's `PATH`.
pub(crate) fn heelr_program() -> PathBuf {
    env::current_exe().unwrap_or_else(|_| PathBuf::from("heelr"))
}

/// The reviewers folder in Heelr's config folder.
pub(crate) fn reviewer_files() -> Result<PathBuf, Error> {
    reviewers::folder(settings::file_from_env().as_deref())
}

/// The playbooks folder in Heelr's config folder.
pub(crate) fn playbooks() -> Result<PathBuf, Error> {
    playbook::folder(settings::file_from_env().as_deref())
}

/// The engineer's commands, in the order `heelr --help` lists them, each with its `--help`
/// summary and the audience [`args::AUDIENCE`] gives it.
pub(crate) fn engineers_commands() -> commands::Commands {
    let cli = Cli::command();
    let about = |name: &str| {
        cli.find_subcommand(name)
            .and_then(clap::Command::get_about)
            .map(ToString::to_string)
            .unwrap_or_default()
    };
    let described: Vec<(&str, String, commands::Audience)> = args::AUDIENCE
        .iter()
        .map(|&(name, audience)| (name, about(name), audience))
        .collect();
    commands::Commands::of(
        described
            .iter()
            .map(|(name, about, audience)| (*name, about.as_str(), *audience)),
    )
}

pub(crate) fn render<T: Serialize>(
    value: &T,
    json: bool,
    to_text: impl Fn(&T) -> String,
) -> String {
    if json {
        serde_json::to_string(value).expect("a report should always serialise as JSON")
    } else {
        to_text(value)
    }
}
