//! The `heelr` command. It parses arguments and prints; the library holds the behaviour.

#![warn(clippy::indexing_slicing, clippy::unwrap_used)]

use std::process::ExitCode;

use clap::{CommandFactory, Parser};
use clap_complete::CompleteEnv;
use heelr::commands;

mod args;
mod dispatch;
mod news;
mod pr;
mod reflect;
mod report;
mod review;
mod route;
mod run;
mod settings;
mod start;
mod support;
#[cfg(test)]
mod tests;

use args::Cli;
use support::{engineers_commands, render};

/// The environment variable a shell sets to ask for completions, as `just
/// install-completions` writes it.
const COMPLETE_VAR: &str = "HEELR_COMPLETE";

/// The manual `heelr --skill` prints for an agent, as `hc --skill` prints `hc`'s.
const SKILL: &str = include_str!("skill.md");

fn main() -> anyhow::Result<ExitCode> {
    // The variable is heelr's own. Under clap's default, `COMPLETE`, a variable that another
    // program's set-up exported would make every command print a script and do nothing.
    CompleteEnv::with_factory(Cli::command)
        .var(COMPLETE_VAR)
        .complete();
    let cli = Cli::parse();
    // Clap refuses a call with no command and neither `--skill` nor `--commands`, so no
    // command means one of the flags.
    let Some(command) = cli.command else {
        if cli.commands {
            println!(
                "{}",
                render(&engineers_commands(), cli.json, commands::Commands::to_text)
            );
        } else {
            print!("{SKILL}");
        }
        return Ok(ExitCode::SUCCESS);
    };

    // An error goes back to `std`, which prints it with each cause and exits with 1.
    Ok(match dispatch::run(command)? {
        Some((output, code)) => {
            println!("{output}");
            code
        }
        // The command printed its own output.
        None => ExitCode::SUCCESS,
    })
}
