//! `heelr reflect`.

use std::io;

use heelr::error::Error;
use heelr::hc::HcCli;
use heelr::reflect::{self, reflector, show, suggestions};
use heelr::{run, state};

use crate::args::ReflectCommand;
use crate::support::render;

/// Writes a reflection, and starts a reflector on it when `read` is set.
pub(crate) fn write(
    hc: &HcCli,
    space: Option<&str>,
    read: bool,
    json: bool,
) -> anyhow::Result<String> {
    let root = state::root_from_env()?;
    let installed = reflect::Installed::from_env();
    let at = run::now();
    if read {
        let read =
            reflector::read(hc, &root, space, &installed, at).map_err(|error| match error {
                Error::ReflectorRunning { .. } => {
                    error.advise("close the reflector's tab, or wait for it to finish")
                }
                other => other.into(),
            })?;
        return Ok(render(&read, json, reflector::Read::to_text));
    }
    let reflected = reflect::reflect(hc, &root, space, &installed, at)?;
    Ok(render(&reflected, json, reflect::Reflected::to_text))
}

/// Runs a command on a reflection a reflector reads. `None` is a command that has printed its
/// own output, because what it records depends on the output being written.
pub(crate) fn command(hc: &HcCli, command: ReflectCommand) -> anyhow::Result<Option<String>> {
    let root = state::root_from_env()?;
    let at = run::now();
    match command {
        ReflectCommand::Show {
            n,
            space,
            demo,
            json,
        } => {
            let of = demo.map_or(show::Of::Space(space.as_deref()), show::Of::Demo);
            if !json {
                show::print(hc, &root, of, n, at, &mut io::stdout())?;
                return Ok(None);
            }
            let shown = show::show(hc, &root, of, n)?;
            Ok(Some(render(&shown, json, show::Shown::to_text)))
        }
        ReflectCommand::Suggest {
            target,
            place,
            summary,
            change,
            learnings,
            digest,
            json,
        } => {
            let note = suggestions::Note {
                target: target.parse().expect("clap should have checked the name"),
                place: &place,
                summary: &summary,
                change: &change,
                learnings: &learnings,
                digest: &digest,
            };
            let suggested = suggestions::suggest(hc, &root, note, at)?;
            Ok(Some(render(
                &suggested,
                json,
                suggestions::Suggested::to_text,
            )))
        }
        ReflectCommand::Done { json } => {
            let finished = suggestions::done(hc, &root, at)?;
            Ok(Some(render(
                &finished,
                json,
                suggestions::Finished::to_text,
            )))
        }
    }
}
