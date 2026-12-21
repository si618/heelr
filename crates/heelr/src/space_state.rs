//! `heelr state`: what a space's state folder holds, grouped by what it's about, for the
//! debug dialog. It reads and never writes.

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::error::Error;
use crate::findings::Reviewer;
use crate::hc::{AgentState, Hc, Role, space_shown};
use crate::playbook;
use crate::review::{self, Round};
use crate::reviewers;
use crate::run::worktree::{self, Worktree};
use crate::run::{Progress, done_times, latest_progress, work_folders};
use crate::session::Session;
use crate::settings::{self, Key, Set};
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
    /// Which reviewer it is, by name, such as `security`. Empty for any other role.
    pub reviewer: Option<Reviewer>,
    /// What a panel calls that reviewer, such as `security reviewer`.
    pub reviewer_title: Option<String>,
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
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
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
        reviewer: entry.reviewer,
        reviewer_title: entry.reviewer_title.clone(),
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
        reviewer: session.reviewer,
        reviewer_title: session.reviewer.map(Reviewer::title),
        agent: session.agent.clone(),
        status: None,
        session: Some(session.session.clone()),
        folder: Some(session.folder.clone()),
    }
}

/// The run names in the briefs folder, sorted.
fn briefs(space: &Space) -> anyhow::Result<Vec<String>> {
    let folder = space.briefs();
    let entries = match fs::read_dir(&folder) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(source) => {
            return Err(Error::State {
                path: folder,
                source,
            }
            .into());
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
/// `None`. `user_settings` is the engineer's settings file, which the space reads as its
/// user level under its own.
///
/// # Errors
///
/// Returns [`Error::NoSpace`] when no space is named and this runs in no space's terminal. Returns
/// [`Error::State`] when the space's state folder can't be read, and [`Error::Settings`] when a
/// settings file can't be read. Passes on the error `hc` reports when it can't list the space's
/// terminals.
pub fn show(
    hc: &impl Hc,
    root: &Path,
    space: Option<&str>,
    user_settings: Option<&Path>,
) -> anyhow::Result<Shown> {
    let Gathered {
        space: id,
        space_name,
        terminals,
        ..
    } = status::gather(hc, root, space)?;
    let folder = Space::new(root, &id)?.with_settings(user_settings.map(Path::to_path_buf));
    let levels = settings::levels(&folder, crate::run::now())?;
    let sessions = folder.sessions().read::<Session>()?.records;
    let mut progress = latest_progress(&folder)?;
    let mut places = work_folders(&folder)?;
    let worktrees = worktree::recorded(&folder)?;
    let reviews = review::all(&folder)?;
    let briefs = briefs(&folder)?;
    let done = done_times(&folder, &progress)?;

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
            }
            .into());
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
            auto: settings::switch(Key::CleanAuto, &Set::default(), &levels),
            briefs,
        },
    })
}

#[cfg(test)]
pub(crate) mod fixture;
pub mod raw;
pub mod search;

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::hc::fake::{FakeHc, reporting};
    use crate::hc::{REVIEWER_LABEL, ROLE_LABEL, RUN_LABEL, SPACE_LABEL};

    const SPACE: &str = "sp1";

    /// A space with a drover, a watcher, a worker on `fix-anchors`, and a reviewer.
    fn herd() -> FakeHc {
        FakeHc {
            terminals: vec![
                reporting(
                    "t1",
                    "idle",
                    None,
                    &[(SPACE_LABEL, SPACE), (ROLE_LABEL, "drover")],
                ),
                reporting(
                    "t2",
                    "working",
                    None,
                    &[
                        (SPACE_LABEL, SPACE),
                        (ROLE_LABEL, "worker"),
                        (RUN_LABEL, "fix-anchors"),
                    ],
                ),
                reporting(
                    "t3",
                    "working",
                    None,
                    &[(SPACE_LABEL, SPACE), (ROLE_LABEL, "watch")],
                ),
                reporting(
                    "t4",
                    "working",
                    None,
                    &[
                        (SPACE_LABEL, SPACE),
                        (ROLE_LABEL, "reviewer"),
                        (REVIEWER_LABEL, "security"),
                    ],
                ),
            ],
            ..FakeHc::default()
        }
    }

    fn session(role: &str, run: Option<&str>, address: &str, at: u64) -> serde_json::Value {
        let mut session = json!({
            "role": role,
            "address": address,
            "session": format!("session-{address}-{at}"),
            "folder": format!("/work/{}", run.unwrap_or("main")),
            "at": at,
        });
        if let Some(run) = run {
            session["run"] = json!(run);
        }
        session
    }

    fn show_in(root: &Path, hc: &FakeHc) -> Shown {
        show(hc, root, Some(SPACE), None).unwrap()
    }

    fn run<'a>(shown: &'a Shown, name: &str) -> &'a RunState {
        shown
            .runs
            .iter()
            .find(|run| run.name == name)
            .unwrap_or_else(|| panic!("no run {name} in {:?}", shown.runs))
    }

    #[test]
    fn show_gives_a_run_its_live_terminal_with_the_session_it_started() {
        let root = tempfile::tempdir().unwrap();
        let space = Space::new(root.path(), SPACE).unwrap();
        space
            .sessions()
            .append(&session("worker", Some("fix-anchors"), "t2", 5))
            .unwrap();

        let shown = show_in(root.path(), &herd());

        let terminal = run(&shown, "fix-anchors").terminal.as_ref().unwrap();
        assert_eq!(terminal.address.as_deref(), Some("t2"));
        assert!(terminal.live);
        assert_eq!(terminal.session.as_deref(), Some("session-t2-5"));
        assert_eq!(
            terminal.status.as_ref().map(AgentState::as_str),
            Some("working")
        );
    }

    #[test]
    fn show_gives_a_run_whose_terminal_is_gone_the_one_its_session_recorded() {
        let root = tempfile::tempdir().unwrap();
        let space = Space::new(root.path(), SPACE).unwrap();
        space
            .sessions()
            .append(&session("worker", Some("gone"), "t9", 1))
            .unwrap();
        space
            .sessions()
            .append(&session("worker", Some("gone"), "t8", 2))
            .unwrap();

        let shown = show_in(root.path(), &herd());

        let terminal = run(&shown, "gone").terminal.as_ref().unwrap();
        assert_eq!(terminal.address.as_deref(), Some("t8"));
        assert!(!terminal.live);
        assert_eq!(terminal.status, None);
        assert_eq!(terminal.folder, Some(PathBuf::from("/work/gone")));
    }

    #[test]
    fn show_gives_a_run_its_worktree_progress_brief_and_review() {
        let root = tempfile::tempdir().unwrap();
        let work = tempfile::tempdir().unwrap();
        let folder = work.path().join("fix-anchors");
        let space = Space::new(root.path(), SPACE).unwrap();
        space
            .worktrees()
            .append(&json!({
                "run": "fix-anchors", "at": 1, "repository": "/repo", "folder": folder,
                "branch": "fix-anchors", "commit": "abc",
            }))
            .unwrap();
        space
            .progress()
            .append(&json!({ "run": "fix-anchors", "at": 3, "text": "half way", "done": 50 }))
            .unwrap();
        state_file(&space.brief("fix-anchors"), "the brief");
        space
            .review("fix-anchors")
            .append(&json!({
                "n": 1, "at": 4, "root": folder, "base": "b1", "base_from": "branch-point",
                "snapshot": "s1", "reference": "refs/heelr/sp1/fix-anchors/round-1", "head": null,
            }))
            .unwrap();

        let shown = show_in(root.path(), &herd());

        let fixing = run(&shown, "fix-anchors");
        assert_eq!(
            fixing.worktree.as_ref().map(|w| w.branch.as_str()),
            Some("fix-anchors")
        );
        assert_eq!(fixing.folder.as_ref(), Some(&folder));
        assert_eq!(
            fixing.progress.as_ref().map(|p| p.text.as_str()),
            Some("half way")
        );
        assert_eq!(fixing.brief, Some(space.brief("fix-anchors")));
        assert_eq!(fixing.done, None);
        let review = fixing.review.as_ref().unwrap();
        assert_eq!(review.worktree, "fix-anchors");
        assert_eq!(
            review.rounds,
            [RoundState {
                n: 1,
                at: 4,
                base: "b1".to_string(),
                snapshot: "s1".to_string(),
            }]
        );
        assert_eq!(shown.cleaning.briefs, ["fix-anchors"]);
    }

    #[test]
    fn show_gives_no_run_the_review_of_another_folder() {
        let root = tempfile::tempdir().unwrap();
        let space = Space::new(root.path(), SPACE).unwrap();
        space
            .worktrees()
            .append(&json!({
                "run": "fix-anchors", "at": 1, "repository": "/repo", "folder": "/work/fix-anchors",
                "branch": "fix-anchors", "commit": "abc",
            }))
            .unwrap();
        space
            .review("other")
            .append(&json!({
                "n": 1, "at": 4, "root": "/work/other", "base": "b1", "base_from": "branch-point",
                "snapshot": "s1", "reference": "refs/heelr/sp1/other/round-1", "head": null,
            }))
            .unwrap();

        let shown = show_in(root.path(), &herd());

        assert_eq!(run(&shown, "fix-anchors").review, None);
    }

    #[test]
    fn show_lists_a_run_that_only_its_brief_names() {
        let root = tempfile::tempdir().unwrap();
        let space = Space::new(root.path(), SPACE).unwrap();
        state_file(&space.brief("planned"), "the brief");

        let shown = show_in(root.path(), &FakeHc::default());

        let names: Vec<_> = shown.runs.iter().map(|run| run.name.as_str()).collect();
        assert_eq!(names, ["planned"]);
    }

    #[test]
    fn show_says_when_a_run_is_done() {
        let root = tempfile::tempdir().unwrap();
        let space = Space::new(root.path(), SPACE).unwrap();
        space
            .progress()
            .append(&json!({ "run": "over", "at": 3, "text": "delivered", "done": 100 }))
            .unwrap();
        space
            .news()
            .append(&json!({ "at": 7, "kind": "done", "run": "over", "address": "t5" }))
            .unwrap();

        let shown = show_in(root.path(), &herd());

        assert_eq!(run(&shown, "over").done, Some(7));
    }

    #[test]
    fn show_seats_the_drover_and_watcher_apart_from_the_other_terminals() {
        let root = tempfile::tempdir().unwrap();

        let shown = show_in(root.path(), &herd());

        assert_eq!(
            shown
                .drover
                .as_ref()
                .and_then(|seat| seat.address.as_deref()),
            Some("t1")
        );
        assert_eq!(
            shown
                .watcher
                .as_ref()
                .and_then(|seat| seat.address.as_deref()),
            Some("t3")
        );
        let others: Vec<_> = shown
            .others
            .iter()
            .map(|seat| {
                (
                    seat.address.as_deref(),
                    seat.reviewer,
                    seat.reviewer_title.as_deref(),
                )
            })
            .collect();
        assert_eq!(
            others,
            [(
                Some("t4"),
                Some(Reviewer::Security),
                Some("security reviewer")
            )]
        );
    }

    #[test]
    fn show_seats_a_drover_that_is_gone_from_its_session_and_takes_its_folder() {
        let root = tempfile::tempdir().unwrap();
        let space = Space::new(root.path(), SPACE).unwrap();
        space
            .sessions()
            .append(&session("drover", None, "t0", 1))
            .unwrap();

        let shown = show_in(root.path(), &FakeHc::default());

        let drover = shown.drover.as_ref().unwrap();
        assert_eq!(drover.address.as_deref(), Some("t0"));
        assert!(!drover.live);
        assert_eq!(shown.space.folder, Some(PathBuf::from("/work/main")));
        assert_eq!(shown.watcher, None);
    }

    #[test]
    fn show_reads_the_playbook_and_the_reviewers_it_names() {
        let root = tempfile::tempdir().unwrap();
        let space = Space::new(root.path(), SPACE).unwrap();
        state_file(
            &space.playbook(),
            "---\ndescription: Two reviewers.\nreviewers: security, standards\n---\n",
        );

        let shown = show_in(root.path(), &herd());

        assert_eq!(shown.space.playbook, Some(space.playbook()));
        assert_eq!(shown.space.description, "Two reviewers.");
        assert_eq!(shown.space.reviewers, ["security", "standards"]);
        assert_eq!(shown.space.state, space.dir());
    }

    #[test]
    fn show_has_no_playbook_for_a_space_without_one() {
        let root = tempfile::tempdir().unwrap();

        let shown = show_in(root.path(), &herd());

        assert_eq!(shown.space.playbook, None);
        assert_eq!(shown.space.description, "");
    }

    #[test]
    fn show_reads_clean_auto_from_the_engineers_settings() {
        let root = tempfile::tempdir().unwrap();
        let file = root.path().join("config").join("settings.json");
        let on = [(Key::CleanAuto, Some(settings::Value::Switch(true)))];
        settings::write(
            &FakeHc::default(),
            crate::roles::Command::SettingsSet,
            &settings::Place::user(&file),
            &on,
            1,
        )
        .unwrap();

        let on = show(&herd(), root.path(), Some(SPACE), Some(&file)).unwrap();
        let off = show_in(root.path(), &herd());

        assert!(on.cleaning.auto);
        assert!(!off.cleaning.auto);
    }

    #[test]
    fn to_text_names_each_part_of_the_state() {
        let root = tempfile::tempdir().unwrap();
        let space = Space::new(root.path(), SPACE).unwrap();
        space
            .sessions()
            .append(&session("worker", Some("gone"), "t9", 1))
            .unwrap();

        let text = show_in(root.path(), &herd()).to_text();

        assert!(text.contains("drover t1 idle"), "{text}");
        assert!(text.contains("watcher t3 working"), "{text}");
        assert!(text.contains("run fix-anchors t2 working"), "{text}");
        assert!(text.contains("run gone t9 gone"), "{text}");
        assert!(text.contains("other t4 working"), "{text}");
        assert!(text.ends_with("clean.auto off"), "{text}");
    }

    /// Writes `text` to `path` in a space's folder, making the folders it needs.
    fn state_file(path: &Path, text: &str) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
}
