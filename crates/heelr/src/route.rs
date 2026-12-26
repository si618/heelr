//! `heelr route`: the drover route, a space's plan. [`file`] reads and writes `route.md`, and
//! [`journal`] keeps what changed and why.

use std::fmt::Write as _;
use std::fs;
use std::io;
use std::path::Path;

use serde::Serialize;

use crate::error::Error;
use crate::git;
use crate::hc::{Hc, Role, own_space_of, space_of};
use crate::roles::{self, Command};
use crate::run;
use crate::state::{Space, lock_file, write_whole};
use crate::text::for_terminal;

pub mod file;
pub mod journal;

use file::{Marker, NO_NEXT, Route, Step, check_base, check_id, check_text};
use journal::{Did, Entry};

/// The version of the JSON that the `heelr route` commands print.
pub const SCHEMA: u32 = 1;

/// Where a step goes among the others.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place<'a> {
    First,
    Last,
    /// After the step with this id.
    After(&'a str),
}

/// A change to the route. A text that's `None` stays as it is.
#[derive(Debug, Clone, Copy)]
pub enum Change<'a> {
    /// Makes the route, or changes its head.
    Set {
        title: Option<&'a str>,
        about: Option<&'a str>,
        base: Option<&'a str>,
    },
    Add {
        id: &'a str,
        title: &'a str,
        done_when: Option<&'a str>,
        place: Place<'a>,
    },
    Edit {
        id: &'a str,
        title: Option<&'a str>,
        done_when: Option<&'a str>,
    },
    Move {
        id: &'a str,
        place: Place<'a>,
    },
    Remove {
        id: &'a str,
    },
    /// Sets the step that's next, or that none is.
    Next {
        id: Option<&'a str>,
    },
    Done {
        id: &'a str,
    },
}

impl Change<'_> {
    const fn command(&self) -> Command {
        match self {
            Self::Set { .. } => Command::RouteSet,
            Self::Add { .. } => Command::RouteAdd,
            Self::Edit { .. } => Command::RouteEdit,
            Self::Move { .. } => Command::RouteMove,
            Self::Remove { .. } => Command::RouteRemove,
            Self::Next { .. } => Command::RouteNext,
            Self::Done { .. } => Command::RouteDone,
        }
    }
}

/// The route as `heelr route show` prints it, and each command that changes it.
#[derive(Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS), ts(rename = "Route"))]
pub struct Shown {
    pub schema: u32,
    pub space: String,
    pub title: String,
    /// What the space is for.
    pub about: String,
    /// The branch the space's work merges into.
    pub base: String,
    /// The id of the step that's next.
    pub next: Option<String>,
    /// How far the route has got, in plain English.
    pub position: String,
    pub steps: Vec<Step>,
    /// Branch health, which isn't built.
    pub health: (),
}

impl Shown {
    fn new(space: String, route: Route) -> Self {
        let position = position(&route);
        let Route {
            title,
            about,
            base,
            next,
            steps,
        } = route;
        Self {
            schema: SCHEMA,
            space,
            title,
            about,
            base,
            next,
            position,
            steps,
            health: (),
        }
    }

    /// The route as a person reads it in a terminal: its position, then its file.
    pub fn to_text(&self) -> String {
        let route = Route {
            title: self.title.clone(),
            about: self.about.clone(),
            base: self.base.clone(),
            next: self.next.clone(),
            steps: self.steps.clone(),
        };
        let mut text = format!("{}\n\n{route}", self.position);
        if route.next.is_none() && route.waiting_from(0).is_some() {
            text.push_str("\nsay what's next with `heelr route next <id>`");
        }
        for_terminal(text.trim_end())
    }
}

/// How far `route` has got, such as "2 of 4 steps done. `move` is active, and `docs` is next."
fn position(route: &Route) -> String {
    let is_done = |step: &&Step| step.marker == Some(Marker::Done);
    let done = route.steps.iter().filter(is_done).count();
    let mut parts: Vec<String> = route
        .steps
        .iter()
        .filter_map(|step| {
            let is = match step.marker? {
                Marker::Active => "active",
                Marker::Ready => "ready for you",
                Marker::Blocked => "blocked",
                Marker::Done => return None,
            };
            Some(format!("`{}` is {is}", step.id))
        })
        .collect();
    parts.extend(route.next.iter().map(|next| format!("`{next}` is next")));

    let steps = match route.steps.len() {
        0 => return "No steps yet.".to_string(),
        1 => "1 step".to_string(),
        many => format!("{many} steps"),
    };
    let mut text = format!("{done} of {steps} done.");
    let last = parts.pop();
    let joined = match (parts.as_slice(), last) {
        (_, None) => return text,
        ([], Some(last)) => last,
        (rest, Some(last)) => format!("{}, and {last}", rest.join(", ")),
    };
    let _ = write!(text, " {joined}.");
    text
}

/// The drover route of the space `named`, or of the space this runs in.
///
/// # Errors
///
/// Returns [`Error::NoSpace`] when there's no space to read, and [`Error::NoRoute`] or
/// [`Error::NoSpaceState`] when it has no route. Returns [`Error::RouteUnreadable`] when `route.md`
/// isn't a route.
pub fn show(hc: &impl Hc, root: &Path, named: Option<&str>) -> anyhow::Result<Shown> {
    let id = space_of(hc, named)?;
    match read(&open(root, &id)?)? {
        Some((_, route)) => Ok(Shown::new(id, route)),
        None => Err(no_route(&id)),
    }
}

/// Makes `change` to the drover route of the space `named`, or of the space this runs in, and
/// records it in the journal at `at`. `folder` is where the command runs, whose repository
/// gives a new route its base branch. A change that leaves the route as it was writes nothing.
///
/// # Errors
///
/// Returns [`Error::EngineerOrRole`] in the terminal of any agent but a drover, and
/// [`Error::OtherSpace`] when a drover names another space. Returns [`Error::NoRoute`] when there's
/// no route to change, [`Error::NoRouteStep`] for a step it doesn't hold, and [`Error::RouteRun`] for
/// one whose run isn't done. Returns [`Error::RouteRefused`] for a change the route can't hold, and
/// [`Error::RouteUnreadable`] when `route.md` isn't a route, which stays as it was. Passes on errors
/// from `hc`, `git`, and the state folder.
pub fn change(
    hc: &impl Hc,
    root: &Path,
    named: Option<&str>,
    folder: &Path,
    change: &Change<'_>,
    at: u64,
) -> anyhow::Result<Shown> {
    let (role, id) = space_for(hc, named, change.command())?;
    let space = open(root, &id)?;
    // Held until the journal has the change, so two commands at once each keep the other's.
    let _held = lock_file(&space.route_lock())?;
    let before = read(&space)?;
    let earlier = before.as_ref().map(|(_, route)| route);

    let (route, mut entry) = match (change, earlier) {
        (&Change::Set { title, about, base }, _) => {
            let route = set(earlier, title, about, base, folder)?;
            let entry = Entry {
                title: changed(earlier.map(|it| &it.title), &route.title),
                about: changed(earlier.map(|it| &it.about), &route.about),
                base: changed(earlier.map(|it| &it.base), &route.base),
                ..Entry::new(at, role, Did::Set, None)
            };
            (route, entry)
        }
        (_, None) => return Err(no_route(&id)),
        (_, Some(earlier)) => {
            let mut route = earlier.clone();
            let is_open = |run: &str| run::is_open(hc, &space, &id, run);
            let entry = apply(
                &mut route,
                change,
                Entry::new(at, role, Did::Set, None),
                is_open,
            )?;
            (route, entry)
        }
    };
    if earlier == Some(&route) {
        return Ok(Shown::new(id, route));
    }
    if route.next.as_ref() != earlier.and_then(|earlier| earlier.next.as_ref()) {
        entry.next = Some(route.next.as_deref().unwrap_or(NO_NEXT).to_string());
    }

    write_whole(&space.route(), &route.to_string())?;
    if let Err(error) = space.journal().append(&entry) {
        // The route goes back, so no change to it is missing from the journal.
        match &before {
            Some((text, _)) => write_whole(&space.route(), text)?,
            None => fs::remove_file(space.route()).map_err(|source| Error::State {
                path: space.route(),
                source,
            })?,
        }
        return Err(error);
    }
    Ok(Shown::new(id, route))
}

/// The value `now` when it isn't what it `was`.
fn changed(was: Option<&String>, now: &String) -> Option<String> {
    (was != Some(now)).then(|| now.clone())
}

/// The route with a new head, or a new route when there's none `earlier`.
fn set(
    earlier: Option<&Route>,
    title: Option<&str>,
    about: Option<&str>,
    base: Option<&str>,
    folder: &Path,
) -> anyhow::Result<Route> {
    for text in [title, about].into_iter().flatten() {
        check_text(text).map_err(refuse)?;
    }
    if let Some(base) = base {
        check_base(base).map_err(refuse)?;
    }
    if let Some(earlier) = earlier {
        let text = |new: Option<&str>, old: &String| new.map_or_else(|| old.clone(), String::from);
        return Ok(Route {
            title: text(title, &earlier.title),
            about: text(about, &earlier.about),
            base: text(base, &earlier.base),
            ..earlier.clone()
        });
    }
    let (Some(title), Some(about)) = (title, about) else {
        return Err(refuse("a new route needs `--title` and `--about`"));
    };
    let base = match base {
        Some(base) => base.to_string(),
        None => git::default_branch(folder)?.ok_or_else(|| {
            refuse("no `origin/HEAD` here gives the base branch, so name it with `--base`")
        })?,
    };
    Ok(Route {
        title: title.to_string(),
        about: about.to_string(),
        base,
        next: None,
        steps: Vec::new(),
    })
}

/// Makes `change`, which isn't [`Change::Set`], to `route`, and fills in the journal's `entry`.
/// `is_open` says whether a run isn't done.
fn apply(
    route: &mut Route,
    change: &Change<'_>,
    entry: Entry,
    is_open: impl Fn(&str) -> anyhow::Result<bool>,
) -> anyhow::Result<Entry> {
    let entry = |did, id: Option<&str>| Entry {
        did,
        step: id.map(str::to_string),
        ..entry
    };
    match *change {
        Change::Set { .. } => unreachable!("`change` should make or set the route itself"),
        Change::Add {
            id,
            title,
            done_when,
            place,
        } => {
            check_id(id).map_err(refuse)?;
            if route.place(id).is_some() {
                return Err(refuse(format!("`{id}` is already a step of the route")));
            }
            for text in [Some(title), done_when].into_iter().flatten() {
                check_text(text).map_err(refuse)?;
            }
            let step = Step {
                done_when: done_when.map(str::to_string),
                ..Step::new(id, title)
            };
            Ok(Entry {
                title: Some(title.to_string()),
                done_when: step.done_when.clone(),
                place: Some(put(route, step, place)?),
                ..entry(Did::Add, Some(id))
            })
        }
        Change::Edit {
            id,
            title,
            done_when,
        } => {
            for text in [title, done_when].into_iter().flatten() {
                check_text(text).map_err(refuse)?;
            }
            let (_, step) = step_of(route, id)?;
            let mut edited = entry(Did::Edit, Some(id));
            if let Some(title) = title {
                edited.title = changed(Some(&step.title), &title.to_string());
                step.title = title.to_string();
            }
            if let Some(done_when) = done_when {
                edited.done_when = changed(step.done_when.as_ref(), &done_when.to_string());
                step.done_when = Some(done_when.to_string());
            }
            Ok(edited)
        }
        Change::Move { id, place } => {
            if place == Place::After(id) {
                return Err(refuse(format!("`{id}` can't go after itself")));
            }
            let (index, _) = step_of(route, id)?;
            let step = route.steps.remove(index);
            Ok(Entry {
                place: Some(put(route, step, place)?),
                ..entry(Did::Move, Some(id))
            })
        }
        Change::Remove { id } => {
            let (index, step) = step_of(route, id)?;
            refuse_open(step, is_open)?;
            let step = route.steps.remove(index);
            move_next_on(route, id, index);
            Ok(Entry {
                title: Some(step.title),
                ..entry(Did::Remove, Some(id))
            })
        }
        Change::Next { id } => {
            if let Some(id) = id {
                let (_, step) = step_of(route, id)?;
                if step.marker.is_some() {
                    return Err(refuse(format!(
                        "`{id}` has a marker, and only a step that hasn't started can be next"
                    )));
                }
            }
            route.next = id.map(str::to_string);
            Ok(entry(Did::Next, None))
        }
        Change::Done { id } => {
            let (index, step) = step_of(route, id)?;
            if step.marker != Some(Marker::Done) {
                refuse_open(step, is_open)?;
                step.marker = Some(Marker::Done);
                move_next_on(route, id, index + 1);
            }
            Ok(entry(Did::Done, Some(id)))
        }
    }
}

/// The step `id` of `route`, and its place among the steps.
fn step_of<'a>(route: &'a mut Route, id: &str) -> Result<(usize, &'a mut Step), Error> {
    route
        .steps
        .iter_mut()
        .enumerate()
        .find(|(_, step)| step.id == id)
        .ok_or_else(|| Error::NoRouteStep {
            step: id.to_string(),
        })
}

/// Puts `step` at `place`, and gives where that is, counted from 1.
fn put(route: &mut Route, step: Step, place: Place<'_>) -> Result<usize, Error> {
    let index = match place {
        Place::First => 0,
        Place::Last => route.steps.len(),
        Place::After(id) => step_of(route, id)?.0 + 1,
    };
    route.steps.insert(index, step);
    Ok(index + 1)
}

/// Moves `next` on when it names `id`: to the first step that waits from the place `from` on,
/// and then from the route's start, so it never names a step that's done or gone.
fn move_next_on(route: &mut Route, id: &str, from: usize) {
    if route.next.as_deref() == Some(id) {
        route.next = route.waiting_from(from).map(str::to_string);
    }
}

/// Refuses `step` while its run isn't done.
fn refuse_open(step: &Step, is_open: impl Fn(&str) -> anyhow::Result<bool>) -> anyhow::Result<()> {
    match &step.run {
        Some(run) if is_open(run)? => Err(Error::RouteRun {
            step: step.id.clone(),
            run: run.clone(),
        }
        .into()),
        _ => Ok(()),
    }
}

/// The role of the terminal this runs in, and the space `command` writes to. A drover writes
/// to its own space alone.
fn space_for(
    hc: &impl Hc,
    named: Option<&str>,
    command: Command,
) -> anyhow::Result<(Option<Role>, String)> {
    let role = roles::check(hc, command, None)?;
    let id = if role.is_some() {
        own_space_of(hc, named, command.name())?
    } else {
        space_of(hc, named)?
    };
    Ok((role, id))
}

/// The space `id`, refused when it has no state folder, so a mistyped `--space` makes none.
fn open(root: &Path, id: &str) -> Result<Space, Error> {
    let space = Space::new(root, id)?;
    if !space.dir().exists() {
        return Err(Error::NoSpaceState {
            space: id.to_string(),
        });
    }
    Ok(space)
}

/// The text of the space's route and what it says. `None` when there's no route.
fn read(space: &Space) -> Result<Option<(String, Route)>, Error> {
    let path = space.route();
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(source) => return Err(Error::State { path, source }),
    };
    match file::parse(&text) {
        Ok(route) => Ok(Some((text, route))),
        Err(file::Fault { line, why }) => Err(Error::RouteUnreadable { path, line, why }),
    }
}

fn refuse(why: impl Into<String>) -> anyhow::Error {
    Error::RouteRefused { why: why.into() }.into()
}

fn no_route(space: &str) -> anyhow::Error {
    Error::NoRoute {
        space: space.to_string(),
    }
    .advise("make one with `heelr route set --title '<title>' --about '<what the space is for>'`")
}

#[cfg(test)]
mod tests;
