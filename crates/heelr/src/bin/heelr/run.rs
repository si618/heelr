//! `heelr run`.

use std::env;
use std::io::{self, IsTerminal};
use std::path::Path;
use std::process::ExitCode;

use heelr::error::Error;
use heelr::hc::{CLI_LIMIT, HcCli, space_of};
use heelr::roles::Command as Checked;
use heelr::run::brief::{self, Brief};
use heelr::{checks, demo, review, roles, run, run_done, settings, state, up};

use crate::args::RunCommand;
use crate::support::{heelr_program, render};

/// Runs a `heelr run` command.
pub(crate) fn command(hc: &HcCli, command: RunCommand) -> anyhow::Result<(String, ExitCode)> {
    let agent = match &command {
        RunCommand::Status { .. } => Some(Checked::RunStatus),
        RunCommand::Deliver { .. } => Some(Checked::RunDeliver),
        RunCommand::Done { .. } => Some(Checked::RunDone),
        RunCommand::Start { .. } | RunCommand::Session => None,
    };
    if let Some(agent) = agent {
        roles::check(hc, agent, None)?;
    }
    let root = state::root_from_env()?;
    match command {
        RunCommand::Start {
            name,
            brief,
            worktree,
            space,
            json,
        } => {
            // A worktree is made from the repository the drover's folder is in.
            let worktree_from = worktree
                .then(env::current_dir)
                .transpose()
                .map_err(|source| Error::NoFolder { source })?;
            let text = (brief.as_os_str() == "-")
                .then(|| brief::from_stdin(io::stdin().lock(), io::stdin().is_terminal()))
                .transpose()?;
            let started = run::start(
                hc,
                &root,
                space.as_deref(),
                &name,
                text.as_deref().map_or(Brief::File(&brief), Brief::Stdin),
                worktree_from.as_deref(),
                run::now(),
                settings::file_from_env().as_deref(),
            )?;
            Ok((
                demo::with_notice(
                    hc,
                    &root,
                    space.as_deref(),
                    json,
                    render(&started, json, run::Started::to_text),
                ),
                ExitCode::SUCCESS,
            ))
        }
        RunCommand::Session => crate::start::session(hc),
        RunCommand::Status { text, done } => {
            let progress = run::report_progress(hc, &root, &text, done, run::now())?;
            let recorded = format!("recorded for run {}", progress.run);
            Ok((with_revived(&root, recorded), ExitCode::SUCCESS))
        }
        RunCommand::Deliver { text, json } => {
            let folder = env::current_dir().map_err(|source| Error::NoFolder { source })?;
            let mut ready = run::deliver(
                hc,
                &root,
                &folder,
                text.as_deref(),
                run::now,
                checks::run_one,
            )?;
            if !ready.held_back.is_empty()
                && let Ok(space) = space_of(hc, None)
                && let Ok(space) = state::Space::new(&root, &space)
            {
                review::drop_included(&space, &folder, &mut ready.held_back);
            }
            let text = render(&ready, json, run::Delivered::to_text);
            let revived = with_revived(&root, text.clone());
            // A program reads the JSON, so it stays as it is, and the watcher starts anyway.
            Ok((if json { text } else { revived }, ExitCode::SUCCESS))
        }
        RunCommand::Done {
            name,
            space,
            worktree,
            json,
        } => {
            let done = run_done::done(hc, &root, space.as_deref(), &name, worktree, run::now())?;
            Ok((
                render(&done, json, run_done::Done::to_text),
                ExitCode::SUCCESS,
            ))
        }
    }
}

/// `output`, with a line after it when the space this runs in has a live drover or herd
/// and no watcher, and this started one or failed to.
fn with_revived(root: &Path, output: String) -> String {
    let limited = HcCli::from_env().within(CLI_LIMIT);
    up::with_revived(&limited, root, &heelr_program(), run::now(), output)
}
