//! `heelr state`: what a space's state folder holds, grouped by what it's about, for the
//! debug dialog. It reads and never writes.

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::error::Error;
use crate::hc::{AgentState, Hc, Role, space_shown};
use crate::playbook;
use crate::review::{self, Round};
use crate::reviewers;
use crate::run::worktree::{self, Worktree};
use crate::run::{Progress, done_times, latest_progress, work_folders};
use crate::session::Session;
use crate::settings::{self, Set};
use crate::state::Space;
use crate::status::{self, Entry, Gathered};

/// The version of the JSON this command prints. A mod checks it before it reads the rest.
pub const SCHEMA: u32 = 1;

/// A space's state, as `heelr state` prints it.
#[derive(Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(rename = "SpaceState"))]
pub struct Shown {
    pub schema: u32,
    pub space: About,
    /// The space's lead agent. `None` when no drover is live and none was ever started.
    pub drover: Option<Seat>,
    /// The space's watcher. `None` when none is live.
    pub watcher: Option<Seat>,
    /// When the watcher last started, and last wrote to its log, live or not.
    pub watching: crate::watch::Seen,
    /// Each run the state names, by name.
    pub runs: Vec<RunState>,
    /// The live terminals that are neither the drover, the watcher, nor a run's worker,
    /// such as a round's reviewers.
    pub others: Vec<Seat>,
    pub cleaning: Cleaning,
}

/// The space itself.
#[derive(Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(rename = "SpaceAbout"))]
pub struct About {
    /// The id the `herdr.space` label holds.
    pub id: String,
    /// The name the Herdr app shows. `None` when no live terminal is in one of its tabs.
    pub name: Option<String>,
    /// The folder the drover last started in. `None` when no drover was recorded.
    pub folder: Option<PathBuf>,
    /// The space's folder in the state folder.
    pub state: PathBuf,
    /// The space's copy of its playbook. `None` when it has none.
    pub playbook: Option<PathBuf>,
    /// What the playbook says it's for.
    pub description: String,
    /// The reviewers a round starts, in the order it starts them.
    pub reviewers: Vec<String>,
    /// The folder of the demo the space runs. `None` when it runs none.
    pub demo: Option<PathBuf>,
}

/// A terminal Heelr started, live or as `sessions.jsonl` last recorded it.
#[derive(Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Seat {
    /// The `hc` address. `None` when the record names none.
    pub address: Option<String>,
    /// Whether `hc` lists the terminal now.
    pub live: bool,
    pub role: Option<Role>,
    /// The program in it, as herdr-core names it.
    pub agent: Option<String>,
    /// What it reports now. `None` for a terminal that isn't live, and for a shell.
    pub status: Option<AgentState>,
    /// The agent session it last started with or took up again.
    pub session: Option<String>,
    /// The folder it runs in, or started in when it isn't live.
    pub folder: Option<PathBuf>,
}

/// A run, and everything the state holds about it.
#[derive(Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct RunState {
    pub name: String,
    /// Its worker's terminal, live or last recorded.
    pub terminal: Option<Seat>,
    /// The worktree `heelr run start --worktree` made for it.
    pub worktree: Option<Worktree>,
    /// Where its work is: its last delivery's folder, else where its worker started.
    pub folder: Option<PathBuf>,
    /// What its worker last reported.
    pub progress: Option<Progress>,
    /// The brief it started with. `None` once `heelr clean` removed it.
    pub brief: Option<PathBuf>,
    /// When `heelr run done` recorded that it's over, in milliseconds since the Unix epoch.
    pub done: Option<u64>,
    /// The review of its work. `None` when none was opened.
    pub review: Option<ReviewState>,
}

/// A review's rounds.
#[derive(Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct ReviewState {
    /// The name the review goes by: the worktree's folder name.
    pub worktree: String,
    /// The rounds, the oldest first.
    pub rounds: Vec<RoundState>,
}

/// One round of a review.
#[derive(Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct RoundState {
    /// Counted from 1.
    pub n: u32,
    /// When it was opened, in milliseconds since the Unix epoch.
    pub at: u64,
    /// The commit the review compares with.
    pub base: String,
    /// The commit that holds the worktree as the round froze it.
    pub snapshot: String,
}

impl From<&Round> for RoundState {
    fn from(round: &Round) -> Self {
        Self {
            n: round.n,
            at: round.at,
            base: round.base.clone(),
            snapshot: round.snapshot.clone(),
        }
    }
}

/// What decides cleaning up.
#[derive(Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Cleaning {
    /// `clean.auto`: whether the watcher removes what `news.days` hides.
    pub auto: bool,
    /// The briefs the space still holds, by run name.
    pub briefs: Vec<String>,
}

impl Shown {
    /// The state as a person reads it in a terminal.
    pub fn to_text(&self) -> String {
        let about = &self.space;
        let shown = |path: Option<&PathBuf>| {
            path.map_or_else(|| "-".to_string(), |path| path.display().to_string())
        };
        let mut lines = vec![
            format!("space {}", space_shown(&about.id, about.name.as_deref())),
            format!("  folder {}", shown(about.folder.as_ref())),
            format!("  state {}", about.state.display()),
            format!("  playbook {}", shown(about.playbook.as_ref())),
            format!("  reviewers {}", about.reviewers.join(", ")),
        ];
        for (name, seat) in [("drover", &self.drover), ("watcher", &self.watcher)] {
            lines.push(format!("{name} {}", seat_text(seat.as_ref())));
        }
        for run in &self.runs {
            let mut line = format!("run {} {}", run.name, seat_text(run.terminal.as_ref()));
            if let Some(progress) = &run.progress {
                let _ = write!(line, " \"{}\"", progress.text);
            }
            if run.done.is_some() {
                line.push_str(" done");
            }
            if let Some(review) = &run.review {
                let _ = write!(line, " review {} rounds", review.rounds.len());
            }
            lines.push(line);
        }
        for seat in &self.others {
            lines.push(format!("other {}", seat_text(Some(seat))));
        }
        lines.push(format!(
            "clean.auto {}",
            if self.cleaning.auto { "on" } else { "off" }
        ));
        lines.join("\n")
    }
}

fn seat_text(seat: Option<&Seat>) -> String {
    let Some(seat) = seat else {
        return "none".to_string();
    };
    let status = if seat.live {
        seat.status.as_ref().map_or("live", AgentState::as_str)
    } else {
        "gone"
    };
    format!("{} {status}", seat.address.as_deref().unwrap_or("-"))
}

/// A live terminal as a seat, with the session `sessions.jsonl` last recorded for it.
fn live_seat(entry: &Entry, sessions: &[Session]) -> Seat {
    let session = sessions
        .iter()
        .rfind(|session| session.address.as_deref() == Some(entry.address.as_str()));
    Seat {
        address: Some(entry.address.clone()),
        live: true,
        role: entry.role.clone(),
        agent: entry.agent.clone(),
        status: entry.status.clone(),
        session: session.map(|session| session.session.clone()),
        folder: entry
            .cwd
            .as_ref()
            .map(PathBuf::from)
            .or_else(|| session.map(|session| session.folder.clone())),
    }
}

/// A terminal that isn't live, as `sessions.jsonl` last recorded it.
fn recorded_seat(session: &Session) -> Seat {
    Seat {
        address: session.address.clone(),
        live: false,
        role: Some(session.role.clone()),
        agent: session.agent.clone(),
        status: None,
        session: Some(session.session.clone()),
        folder: Some(session.folder.clone()),
    }
}

/// The run names in the briefs folder, sorted.
fn briefs(space: &Space) -> Result<Vec<String>, Error> {
    let folder = space.briefs();
    let entries = match fs::read_dir(&folder) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(source) => {
            return Err(Error::State {
                path: folder,
                source,
            });
        }
    };
    let mut names = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|source| Error::State {
            path: folder.clone(),
            source,
        })?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if let Some(run) = name.strip_suffix(".md") {
            names.push(run.to_string());
        }
    }
    names.sort();
    Ok(names)
}

/// The state of `space`, or of the space of the terminal this runs in when `space` is
/// `None`. `engineer` is what the engineer's settings file sets.
pub fn show(
    hc: &impl Hc,
    root: &Path,
    space: Option<&str>,
    engineer: &Set,
) -> Result<Shown, Error> {
    let Gathered {
        space: id,
        space_name,
        terminals,
        ..
    } = status::gather(hc, root, space)?;
    let folder = Space::new(root, &id)?;
    let sessions = folder.sessions().read::<Session>()?.records;
    let mut progress = latest_progress(&folder)?;
    let mut places = work_folders(&folder)?;
    let worktrees = worktree::recorded(&folder)?;
    let reviews = review::all(&folder)?;
    let briefs = briefs(&folder)?;
    let done = done_times(&folder)?;

    let live_of = |role: &Role| {
        terminals
            .iter()
            .find(|entry| entry.role.as_ref() == Some(role))
    };
    let last_of = |role: &Role| sessions.iter().rfind(|session| session.role == *role);
    let drover = live_of(&Role::Drover)
        .map(|entry| live_seat(entry, &sessions))
        .or_else(|| last_of(&Role::Drover).map(recorded_seat));
    let watcher = live_of(&Role::Watch).map(|entry| live_seat(entry, &sessions));

    let mut names = BTreeSet::new();
    names.extend(worktrees.iter().map(|worktree| worktree.run.clone()));
    names.extend(sessions.iter().filter_map(|session| session.run.clone()));
    names.extend(progress.keys().cloned());
    names.extend(briefs.iter().cloned());
    names.extend(terminals.iter().filter_map(|entry| entry.run.clone()));

    let mut runs = Vec::new();
    for name in names {
        let terminal = terminals
            .iter()
            .find(|entry| entry.run.as_deref() == Some(name.as_str()))
            .map(|entry| live_seat(entry, &sessions))
            .or_else(|| {
                sessions
                    .iter()
                    .rfind(|session| session.run.as_deref() == Some(name.as_str()))
                    .map(recorded_seat)
            });
        let folder_of_run = places.remove(&name);
        let review = folder_of_run.as_deref().and_then(|place| {
            let worktree = review::worktree_name(place);
            reviews
                .iter()
                .find(|(name, _)| *name == worktree)
                .map(|(worktree, rounds)| ReviewState {
                    worktree: worktree.clone(),
                    rounds: rounds.iter().map(RoundState::from).collect(),
                })
        });
        runs.push(RunState {
            terminal,
            worktree: worktrees
                .iter()
                .rfind(|worktree| worktree.run == name)
                .cloned(),
            folder: folder_of_run,
            progress: progress.remove(&name),
            brief: briefs.contains(&name).then(|| folder.brief(&name)),
            done: done.get(&name).copied(),
            review,
            name,
        });
    }

    let others = terminals
        .iter()
        .filter(|entry| {
            !matches!(entry.role, Some(Role::Drover | Role::Watch)) && entry.run.is_none()
        })
        .map(|entry| live_seat(entry, &sessions))
        .collect();

    let playbook_path = folder.playbook();
    let playbook_text = match fs::read_to_string(&playbook_path) {
        Ok(text) => Some(text),
        Err(error) if error.kind() == io::ErrorKind::NotFound => None,
        Err(source) => {
            return Err(Error::State {
                path: playbook_path,
                source,
            });
        }
    };

    Ok(Shown {
        schema: SCHEMA,
        space: About {
            id,
            name: space_name,
            folder: last_of(&Role::Drover).map(|session| session.folder.clone()),
            state: folder.dir().to_path_buf(),
            description: playbook_text
                .as_deref()
                .map(|text| playbook::front(text, playbook::DESCRIPTION))
                .unwrap_or_default(),
            playbook: playbook_text.map(|_| playbook_path),
            reviewers: reviewers::of_space(&folder)?
                .into_iter()
                .map(|reviewer| reviewer.name().to_string())
                .collect(),
            demo: folder.demo().map(|demo| demo.folder.clone()),
        },
        drover,
        watcher,
        watching: crate::watch::seen(&folder)?,
        runs,
        others,
        cleaning: Cleaning {
            auto: settings::clean_auto(engineer),
            briefs,
        },
    })
}

#[cfg(test)]
pub(crate) mod fixture;
pub mod raw;
pub mod search;

#[cfg(test)]
mod tests;
