//! `heelr report`.

use std::process::ExitCode;

use heelr::error::Error;
use heelr::hc::HcCli;
use heelr::publish_artifact::{self, Change};
use heelr::{demo, publish_file, report, run, state};

use crate::args::ReportCommand;
use crate::support::render;

/// Runs a `heelr report` command.
pub(crate) fn command(hc: &HcCli, command: ReportCommand) -> Result<(String, ExitCode), Error> {
    let root = state::root_from_env()?;
    let at = run::now();
    let mut exit = ExitCode::SUCCESS;
    let (space, json, output) = match command {
        ReportCommand::Render { space, json } => {
            let rendered = report::render(hc, &root, space.as_deref(), at)?;
            if rendered.copy_failed() {
                exit = ExitCode::FAILURE;
            }
            let output = render(&rendered, json, report::Rendered::to_text);
            (space, json, output)
        }
        ReportCommand::On { space, json } => {
            let switched = report::turn_on(hc, &root, space.as_deref(), at)?;
            if switched.copy_failed() {
                exit = ExitCode::FAILURE;
            }
            let output = render(&switched, json, report::Switched::to_text);
            (space, json, output)
        }
        ReportCommand::Off { space, json } => {
            let switched = report::turn_off(hc, &root, space.as_deref(), at)?;
            let output = render(&switched, json, report::Switched::to_text);
            (space, json, output)
        }
        ReportCommand::File {
            path,
            off: _,
            space,
            json,
        } => {
            let set = match path {
                Some(path) => publish_file::set(hc, &root, space.as_deref(), &path, at)?,
                None => publish_file::clear(hc, &root, space.as_deref(), at)?,
            };
            let output = render(&set, json, publish_file::Set::to_text);
            (space, json, output)
        }
        ReportCommand::Artifact {
            url,
            off,
            space,
            json,
        } => {
            let change = match url {
                Some(url) => Change::Url(url),
                None if off => Change::Off,
                None => Change::On,
            };
            let changed = publish_artifact::change(hc, &root, space.as_deref(), change, at)?;
            let output = render(&changed, json, publish_artifact::Changed::to_text);
            (space, json, output)
        }
    };
    // Every report command says first that the space runs a demo, so none can leave it out.
    Ok((
        demo::with_notice(hc, &root, space.as_deref(), json, output),
        exit,
    ))
}
