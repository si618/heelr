//! `heelr route`.

use std::env;

use heelr::error::Error;
use heelr::hc::HcCli;
use heelr::route::{self, Change, Place, journal};
use heelr::{run, state};

use crate::args::{RouteCommand, RouteOf};
use crate::support::render;

/// Runs a `heelr route` command, and gives what it prints.
pub(crate) fn command(hc: &HcCli, command: RouteCommand) -> anyhow::Result<String> {
    let root = state::root_from_env()?;
    let make = |change: Change<'_>, of: &RouteOf| {
        let folder = || env::current_dir().map_err(|source| Error::NoFolder { source });
        let space = of.space.as_deref();
        let shown = route::change(hc, &root, space, folder, &change, run::now())?;
        Ok(render(&shown, of.json, route::Shown::to_text))
    };
    match &command {
        RouteCommand::Show { of } => {
            let shown = route::show(hc, &root, of.space.as_deref())?;
            Ok(render(&shown, of.json, route::Shown::to_text))
        }
        RouteCommand::Set {
            title,
            about,
            base,
            of,
        } => {
            let (title, about, base) = (title.as_deref(), about.as_deref(), base.as_deref());
            make(Change::Set { title, about, base }, of)
        }
        RouteCommand::Add {
            id,
            title,
            after,
            first,
            done_when,
            of,
        } => {
            let done_when = done_when.as_deref();
            let place = place(after.as_deref(), *first);
            make(
                Change::Add {
                    id,
                    title,
                    done_when,
                    place,
                },
                of,
            )
        }
        RouteCommand::Edit {
            id,
            title,
            done_when,
            of,
        } => {
            let (title, done_when) = (title.as_deref(), done_when.as_deref());
            make(
                Change::Edit {
                    id,
                    title,
                    done_when,
                },
                of,
            )
        }
        RouteCommand::Move {
            id,
            after,
            first,
            of,
        } => {
            let place = place(after.as_deref(), *first);
            make(Change::Move { id, place }, of)
        }
        RouteCommand::Remove { id, of } => make(Change::Remove { id }, of),
        RouteCommand::Next { id, none: _, of } => make(Change::Next { id: id.as_deref() }, of),
        RouteCommand::Done { id, of } => make(Change::Done { id }, of),
        RouteCommand::Note { text, step, of } => {
            let (space, step) = (of.space.as_deref(), step.as_deref());
            let noted = journal::note(hc, &root, space, text, step, run::now())?;
            Ok(render(&noted, of.json, journal::Noted::to_text))
        }
        RouteCommand::Journal { step, of } => {
            let read = journal::journal(hc, &root, of.space.as_deref(), step.as_deref())?;
            Ok(render(&read, of.json, journal::Journal::to_text))
        }
    }
}

/// Where a step goes. Clap refuses `--after` with `--first`, and `move` with neither.
fn place(after: Option<&str>, first: bool) -> Place<'_> {
    match after {
        Some(id) => Place::After(id),
        None if first => Place::First,
        None => Place::Last,
    }
}
