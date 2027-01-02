//! Where Heelr keeps a space's state, and the append-only logs in it.
//!
//! This module owns two platform differences: the state folder, with who can open a private
//! folder in it, and file locking. Agents, the watcher, and mods all write through the CLI at
//! once, so a log is JSON lines that are only ever added under a lock, and the current view is
//! worked out on read.

use std::collections::BTreeMap;
use std::env;
use std::ffi::OsString;
use std::fs::{self, File, OpenOptions, TryLockError};
use std::io::{self, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use tempfile::TempDir;

use crate::error::Error;
use crate::findings::Reviewer;
use crate::hc::KEPT_DEMO_LABEL;

/// The variable that names the state folder, in place of the platform's own.
pub const STATE_VARIABLE: &str = "HEELR_STATE";

/// A space's news, in its state folder.
pub(crate) const NEWS: &str = "news.jsonl";

/// The file that says which demo a space runs, or a folder was kept from.
pub(crate) const DEMO: &str = "demo.json";

/// The platforms that keep state in different places.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Platform {
    /// Linux.
    Linux,
    MacOs,
    Windows,
}

impl Platform {
    /// The platform this program was built for.
    pub const fn current() -> Self {
        if cfg!(windows) {
            Self::Windows
        } else if cfg!(target_os = "macos") {
            Self::MacOs
        } else {
            Self::Linux
        }
    }
}

/// The state folder: the one `HEELR_STATE` names, else the platform's own. `var` reads an
/// environment variable. A variable set to nothing counts as unset.
///
/// # Errors
///
/// Returns [`Error::NoStateFolder`] when neither `HEELR_STATE` nor the platform's own variables
/// name a folder.
pub fn root(platform: Platform, var: impl Fn(&str) -> Option<OsString>) -> anyhow::Result<PathBuf> {
    if let Some(named) = var(STATE_VARIABLE).filter(|value| !value.is_empty()) {
        return Ok(named.into());
    }
    platform_folder(platform, var)
        .map(|parent| parent.join("heelr"))
        .ok_or_else(|| {
            Error::NoStateFolder.advise("set HEELR_STATE, or HOME (LOCALAPPDATA on Windows)")
        })
}

/// The folder `platform` keeps each program's state in. `None` when no variable names it.
pub(crate) fn platform_folder(
    platform: Platform,
    var: impl Fn(&str) -> Option<OsString>,
) -> Option<PathBuf> {
    let folder = |name: &str| {
        var(name)
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
    };
    match platform {
        Platform::Linux => folder("XDG_STATE_HOME")
            .or_else(|| folder("HOME").map(|home| home.join(".local").join("state"))),
        Platform::MacOs => {
            folder("HOME").map(|home| home.join("Library").join("Application Support"))
        }
        Platform::Windows => folder("LOCALAPPDATA"),
    }
}

/// The state folder for this process.
///
/// # Errors
///
/// Returns [`Error::NoStateFolder`] when no environment variable names a state folder.
pub fn root_from_env() -> anyhow::Result<PathBuf> {
    root(Platform::current(), |name| env::var_os(name))
}

/// A demo that a space's state points at, as the space's `demo.json` holds it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Demo {
    pub space: String,
    /// The demo's folder, for a person to read. Nothing is read or removed by this path.
    pub folder: PathBuf,
    /// When the demo started, in milliseconds since the Unix epoch.
    pub at: u64,
    /// Whether the demo's agents are fake agents, which need no model.
    #[serde(default)]
    pub fake: bool,
}

impl Demo {
    /// The value of the `heelr.demo` label on this demo's terminals: when it started. `hc`
    /// lists a finished terminal for a day, so a value that every demo shared would make an
    /// earlier demo's workers look like this one's.
    pub fn label(&self) -> String {
        self.at.to_string()
    }
}

/// A demo that `heelr demo end` ends, as it writes the demo's `demo.json` before it stops
/// anything, so an end that fails and runs again still knows which runs it stopped.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EndedDemo {
    #[serde(flatten)]
    pub demo: Demo,
    /// The runs that were still open.
    #[serde(default)]
    pub stopped: Vec<String>,
}

/// The demo that the `demo.json` at `path` holds. `None` when no file is there.
///
/// # Errors
///
/// Returns [`Error::State`] when the file can't be read, or doesn't hold a demo.
pub fn read_demo(path: &Path) -> Result<Option<Demo>, Error> {
    read_record(path)
}

/// What the JSON file at `path` holds. `None` when no file is there.
pub(crate) fn read_record<T: DeserializeOwned>(path: &Path) -> Result<Option<T>, Error> {
    let failed = |source| Error::State {
        path: path.to_path_buf(),
        source,
    };
    match fs::read_to_string(path) {
        Ok(text) => serde_json::from_str(&text)
            .map(Some)
            .map_err(|source| failed(io::Error::new(io::ErrorKind::InvalidData, source))),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(source) => Err(failed(source)),
    }
}

/// The one folder a demo keeps everything in: its repository, its page, and its state.
pub fn demo_folder(root: &Path) -> PathBuf {
    root.join("demo")
}

/// The folder that holds what each demo that ended learned, in a folder of its own.
pub fn kept_demos_folder(root: &Path) -> PathBuf {
    root.join("demos")
}

/// The file a command locks while it starts a reflector on any space or kept demo, or removes
/// one. It's outside each folder that moves or goes, because Windows does neither to an open file.
pub fn reflector_lock(root: &Path) -> PathBuf {
    root.join("reflector.lock")
}

/// Proof that this process holds the [`reflector_lock`], until it's dropped. Only
/// [`lock_reflectors`] and [`try_lock_reflectors`] make one, so no other file passes for it.
pub(crate) struct ReflectorLock {
    _file: File,
}

/// Locks the [`reflector_lock`], and waits while another command holds it.
pub(crate) fn lock_reflectors(root: &Path) -> Result<ReflectorLock, Error> {
    Ok(ReflectorLock {
        _file: lock_file(&reflector_lock(root))?,
    })
}

/// [`lock_reflectors`] without the wait: `None` when another command still holds the lock after
/// [`LOCK_TRIED`].
pub(crate) fn try_lock_reflectors(root: &Path) -> Result<Option<ReflectorLock>, Error> {
    let file = try_lock_file(&reflector_lock(root))?;
    Ok(file.map(|file| ReflectorLock { _file: file }))
}

/// One space's folder in the state folder, the folder a demo that ended was kept in, or a pull
/// request's folder in Reavr's state folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Space {
    dir: PathBuf,
    demo: Option<Demo>,
    /// The runs a demo's end stopped, when this is what's kept of that demo.
    stopped: Option<Vec<String>>,
    /// Whether the space reads both settings levels. A demo's doesn't.
    reads_settings: bool,
    /// The engineer's settings file, which a demo keeps for [`Self::settings_file`].
    user_settings: Option<PathBuf>,
    /// Whether reading the settings leaves the space's last-seen copies of them alone.
    only_views: bool,
}

impl Space {
    /// The folder for `space` under `root`. `space` is the id the `herdr.space` label
    /// holds, without a machine in front. It becomes a folder name, so anything but
    /// letters, digits, `-`, and `_` is refused. While the space runs a demo, this is the
    /// demo's state, so every command shows the demo and the space's own logs stay as
    /// they were.
    ///
    /// # Errors
    ///
    /// Returns [`Error::SpaceName`] when `space` can't be a folder name, and [`Error::State`] when
    /// the space's `demo.json` can't be read.
    pub fn new(root: &Path, space: &str) -> Result<Self, Error> {
        let own = Self::own(root, space)?;
        let Some(demo) = read_demo(&own.demo_pointer())? else {
            return Ok(own);
        };
        Ok(Self {
            demo: Some(demo),
            ..Self::of_demo(root)
        })
    }

    /// The state of the demo in `demo/`, whether or not a space still points at it.
    pub(crate) fn of_demo(root: &Path) -> Self {
        Self {
            dir: demo_folder(root).join("state"),
            demo: None,
            stopped: None,
            reads_settings: false,
            user_settings: None,
            only_views: false,
        }
    }

    /// The state of a pull request's review, in `dir`, its folder in Reavr's state folder. It
    /// belongs to no space, so it has no demo.
    pub(crate) fn of_pull(dir: PathBuf) -> Self {
        Self {
            dir,
            demo: None,
            stopped: None,
            reads_settings: false,
            user_settings: None,
            only_views: false,
        }
    }

    /// What's kept of the demo that started at `at`. No space's id leads here. `None` when
    /// nothing is.
    ///
    /// # Errors
    ///
    /// Returns [`Error::State`] when the demo's record in the folder can't be read.
    pub fn of_kept_demo(root: &Path, at: u64) -> Result<Option<Self>, Error> {
        let dir = kept_demos_folder(root).join(at.to_string());
        let ended: Option<EndedDemo> = read_record(&dir.join(DEMO))?;
        Ok(ended.map(|EndedDemo { demo, stopped }| Self {
            dir,
            demo: Some(demo),
            stopped: Some(stopped),
            reads_settings: false,
            user_settings: None,
            only_views: false,
        }))
    }

    /// The state that a terminal of `space` with `labels` reads and writes: the kept demo's for
    /// a reflector `heelr demo end` started, and [`Self::new`]'s for any other.
    ///
    /// # Errors
    ///
    /// Returns the errors of [`Self::new`] and [`Self::of_kept_demo`], and
    /// [`Error::NoKeptDemo`] when the demo the labels name isn't kept.
    pub fn of_terminal(
        root: &Path,
        space: &str,
        labels: &BTreeMap<String, String>,
    ) -> Result<Self, Error> {
        let Some(label) = labels.get(KEPT_DEMO_LABEL) else {
            return Self::new(root, space);
        };
        let at = label.parse().map_err(|_| Error::NoKeptDemo)?;
        Self::of_kept_demo(root, at)?.ok_or(Error::NoKeptDemo)
    }

    /// The space's own folder under `root`, whether or not it runs a demo.
    ///
    /// # Errors
    ///
    /// Returns [`Error::SpaceName`] when `space` is empty or holds anything but letters, digits,
    /// `-`, and `_`.
    pub fn own(root: &Path, space: &str) -> Result<Self, Error> {
        let plain = |c: char| c.is_ascii_alphanumeric() || c == '-' || c == '_';
        if space.is_empty() || !space.chars().all(plain) {
            return Err(Error::SpaceName {
                space: space.to_string(),
            });
        }
        Ok(Self {
            dir: root.join("spaces").join(space),
            demo: None,
            stopped: None,
            reads_settings: false,
            user_settings: None,
            only_views: false,
        })
    }

    /// The space, reading its own settings level and the engineer's, from `file`. Without
    /// this, a space reads neither. A demo starts from Heelr's own values, so of the
    /// engineer's level it reads only what [`Self::settings_file`] says.
    #[must_use]
    pub fn with_settings(mut self, file: Option<PathBuf>) -> Self {
        self.reads_settings = self.demo.is_none();
        self.user_settings = file;
        self
    }

    /// The space, for a command that only shows it: a setting that changed is no news, and nothing
    /// is written.
    #[must_use]
    pub(crate) fn only_viewed(mut self) -> Self {
        self.only_views = true;
        self
    }

    pub(crate) fn is_only_viewed(&self) -> bool {
        self.only_views
    }

    /// Whether the space reads both settings levels.
    pub fn reads_settings(&self) -> bool {
        self.reads_settings
    }

    /// The engineer's settings file, which the space reads as the user level.
    /// `None` in a demo: see [`Self::settings_file`].
    pub fn user_settings(&self) -> Option<&Path> {
        self.settings_file().filter(|_| self.reads_settings)
    }

    /// The engineer's settings file, in a demo as well. A demo with real agents reads its
    /// `models`, `review.layout`, and `review.colours`, and nothing else of it.
    pub(crate) fn settings_file(&self) -> Option<&Path> {
        self.user_settings.as_deref()
    }

    /// The demo the space runs, or that this was kept from. `None` for a space that runs none,
    /// and from [`Self::own`].
    pub fn demo(&self) -> Option<&Demo> {
        self.demo.as_ref()
    }

    /// The demo that ended and left this. `None` for a space, whether or not it runs a demo.
    pub fn kept_demo(&self) -> Option<&Demo> {
        self.demo.as_ref().filter(|_| self.stopped.is_some())
    }

    /// The runs that were open when `heelr demo end` stopped them. Empty for a space.
    pub fn stopped_runs(&self) -> &[String] {
        self.stopped.as_deref().unwrap_or_default()
    }

    /// The file that points the space at a demo, in the space's own folder.
    pub fn demo_pointer(&self) -> PathBuf {
        self.dir.join(DEMO)
    }

    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// The drover route, the space's plan. In a demo, it's the script the drover follows.
    pub fn route(&self) -> PathBuf {
        self.dir.join("route.md")
    }

    /// The file a command locks while it reads and writes [`Space::route`].
    pub fn route_lock(&self) -> PathBuf {
        self.dir.join("route.lock")
    }

    /// Each change to the route, and the drover's reasons.
    pub fn journal(&self) -> Log {
        Log::new(self.dir.join("journal.jsonl"))
    }

    /// The space's copy of the playbook its drover was started with.
    pub fn playbook(&self) -> PathBuf {
        self.dir.join("playbook.md")
    }

    /// The space's copy of what the reviewer `name` reads for, which `heelr up --playbook`
    /// makes for each reviewer the playbook names. A round reads the copy, so an edit to
    /// the file in the config folder doesn't change a review that's under way.
    pub fn reviewer_file(&self, name: &str) -> PathBuf {
        self.reviewers_folder().join(format!("{name}.md"))
    }

    /// The folder of the space's copies of its reviewers' files.
    pub fn reviewers_folder(&self) -> PathBuf {
        self.dir.join("reviewers")
    }

    /// Everything in the space that is waiting on the engineer.
    pub fn inbox(&self) -> Log {
        Log::new(self.dir.join("inbox.jsonl"))
    }

    /// The status changes the watcher recorded.
    pub fn news(&self) -> Log {
        Log::new(self.dir.join(NEWS))
    }

    /// The hold: while it's there, no command starts the watcher on its own. `heelr down` and a
    /// demo that ends or fails to start write it, and `heelr up` or a failed end removes it.
    pub fn watcher_down(&self) -> PathBuf {
        self.dir.join("watcher-down")
    }

    /// The file `heelr pause` writes when it pauses the space, and `heelr resume` removes. It
    /// records when, and each of the space's agents with the status it had then.
    pub fn paused(&self) -> PathBuf {
        self.dir.join("paused.json")
    }

    /// When the space's watcher last read a heartbeat from `hc events`, in milliseconds
    /// since the Unix epoch. A command that finds it old ends the watcher as stuck and
    /// starts another.
    pub fn watcher_heartbeat(&self) -> PathBuf {
        self.dir.join("watcher-heartbeat")
    }

    /// The file `heelr up --debug` writes, and `heelr up` without it removes. While it's
    /// there, a command that starts the watcher again starts it with `--debug`.
    pub fn watcher_debug(&self) -> PathBuf {
        self.dir.join("watcher-debug")
    }

    /// The build of the space's last watcher, as its `heelr.build` label had it. A build with no
    /// stamp reads it before it starts a watcher on its own.
    pub fn watcher_build(&self) -> PathBuf {
        self.dir.join("watcher-build")
    }

    /// The file `heelr clean --yes` locks while it removes, and that says why the last
    /// removal failed, when it did.
    pub fn clean_lock(&self) -> PathBuf {
        self.dir.join("clean.lock")
    }

    /// Where each command that compares a review with the live work keeps a folder while it does.
    pub(crate) fn compare(&self) -> PathBuf {
        self.dir.join("compare")
    }

    /// The file a command locks while it decides whether to start or end the space's watcher, so
    /// one that starts it takes turns with `heelr down` and with a demo that ends.
    pub fn watcher_lock(&self) -> PathBuf {
        self.dir.join("watcher.lock")
    }

    /// The last piece of news the space's drover took from the watcher, which a watcher
    /// that starts reads to send the drover what it hadn't taken.
    pub fn drover_taken(&self) -> PathBuf {
        self.dir.join("drover-taken.json")
    }

    /// The file the watcher and `heelr news wait` lock while they read and write
    /// [`Space::drover_taken`], so one piece of news reaches the drover one way.
    pub fn drover_taken_lock(&self) -> PathBuf {
        self.dir.join("drover-taken.lock")
    }

    /// Each line the space's watcher wrote to its terminal.
    pub fn watch_log(&self) -> Log {
        Log::new(self.dir.join("watch.jsonl"))
    }

    /// What each worker reported about its run with `heelr run status`.
    pub fn progress(&self) -> Log {
        Log::new(self.dir.join("progress.jsonl"))
    }

    /// The agent session each terminal Heelr started began with, which `heelr start` records.
    pub fn sessions(&self) -> Log {
        Log::new(self.dir.join("sessions.jsonl"))
    }

    /// The surprises and corrections that agents and the engineer recorded with `heelr learn`.
    pub fn learnings(&self) -> Log {
        Log::new(self.dir.join("learnings.jsonl"))
    }

    /// Each reflection `heelr reflect` wrote, with the learnings it covered. Its lock also
    /// decides each reflection's number.
    pub fn reflections(&self) -> Log {
        Log::new(self.dir.join("reflections.jsonl"))
    }

    /// The folder of the reflections `heelr reflect` writes.
    pub fn reflections_folder(&self) -> PathBuf {
        self.dir.join("reflections")
    }

    /// The file of reflection `n`, which `heelr reflect` writes.
    pub fn reflection(&self, n: u32) -> PathBuf {
        self.reflections_folder().join(format!("{n}.md"))
    }

    /// What the reflectors recorded: each suggestion, and each reflector's word that it's
    /// done. It also holds which suggestions the engineer has been shown.
    pub fn suggestions(&self) -> Log {
        Log::new(self.dir.join("suggestions.jsonl"))
    }

    /// Each worktree `heelr run start --worktree` made, with its repository and its run.
    pub fn worktrees(&self) -> Log {
        Log::new(self.dir.join("worktrees.jsonl"))
    }

    /// The progress report's page, which `heelr report render` writes.
    pub fn report(&self) -> PathBuf {
        self.dir.join("report.html")
    }

    /// Each time `heelr report on` or `heelr report off` ran. The last one holds.
    pub fn report_switch(&self) -> Log {
        Log::new(self.dir.join("report.jsonl"))
    }

    /// Each place `heelr report file` set for a copy of the page. The last one holds.
    pub fn report_file(&self) -> Log {
        Log::new(self.dir.join("report-file.jsonl"))
    }

    /// Each change to the report's `artifact` publisher. The last one holds.
    pub fn report_artifact(&self) -> Log {
        Log::new(self.dir.join("report-artifact.jsonl"))
    }

    /// The folder that holds each worktree's review log.
    pub fn reviews(&self) -> PathBuf {
        self.dir.join("reviews")
    }

    /// The rounds of the review of `worktree`, which must already be a name that
    /// [`worktree_name`] made.
    pub fn review(&self, worktree: &str) -> Log {
        Log::new(self.reviews().join(format!("{worktree}.jsonl")))
    }

    /// What the reviewers of the review of `worktree` recorded: findings, votes, and each
    /// reviewer's word that it's done.
    pub fn threads(&self, worktree: &str) -> Log {
        Log::new(self.reviews().join(format!("{worktree}.threads.jsonl")))
    }

    /// The brief the standards reviewer of round `n` of the review of `worktree` reads.
    pub fn standards_brief(&self, worktree: &str, n: u32) -> PathBuf {
        self.reviewer_brief(worktree, n, Reviewer::Standards)
    }

    /// The brief that `reviewer` reads for round `n` of the review of `worktree`. Heelr
    /// writes it when it starts the reviewer, so it also says the reviewer was started.
    pub fn reviewer_brief(&self, worktree: &str, n: u32, reviewer: Reviewer) -> PathBuf {
        self.reviews()
            .join(format!("{worktree}.round-{n}.{}.md", reviewer.name()))
    }

    /// Whether Heelr started `reviewer` for round `n` of the review of `worktree`: whether
    /// its brief is there. The standards reviewer's brief was named `reviewer` and then
    /// `rules` before 2026-12-06, so a round opened before then counts under either name.
    pub fn started(&self, worktree: &str, n: u32, reviewer: Reviewer) -> bool {
        let was: &[&str] = if reviewer == Reviewer::Standards {
            &Reviewer::WAS
        } else {
            &[]
        };
        self.reviewer_brief(worktree, n, reviewer).exists()
            || was.iter().any(|name| {
                self.reviews()
                    .join(format!("{worktree}.round-{n}.{name}.md"))
                    .exists()
            })
    }

    /// The reviewers that round `n` of the review of `worktree` started with, one name to a
    /// line. Heelr writes it before it starts the first, so a playbook that changes while
    /// the round is read changes only the rounds after it.
    pub fn reviewers(&self, worktree: &str, n: u32) -> PathBuf {
        self.reviews()
            .join(format!("{worktree}.round-{n}.reviewers"))
    }

    /// The brief the verifier of round `n` of the review of `worktree` reads.
    pub fn verifier_brief(&self, worktree: &str, n: u32) -> PathBuf {
        self.reviews()
            .join(format!("{worktree}.round-{n}.verifier.md"))
    }

    /// The findings of round `n` of the review of `worktree` that its run's worker must
    /// fix. Heelr writes it when it hands them back, so it also says they were handed back.
    pub fn fixes(&self, worktree: &str, n: u32) -> PathBuf {
        self.reviews()
            .join(format!("{worktree}.round-{n}.fixes.md"))
    }

    /// Round as the engineer submitted it, with the id `id`, for the worker of the run that
    /// the review of `worktree` reads. `id` must be one the review's threads log holds.
    pub fn submission(&self, worktree: &str, id: &str) -> PathBuf {
        self.reviews()
            .join(format!("{worktree}.submission-{id}.md"))
    }

    /// The question with the comment id `id` that the engineer asked the worker of the run
    /// that the review of `worktree` reads. `id` must be one the review's threads log
    /// holds.
    pub fn question(&self, worktree: &str, id: &str) -> PathBuf {
        self.reviews().join(format!("{worktree}.ask-{id}.md"))
    }

    /// The terminal that the worker's agent had left for a shell when round `n` of the
    /// review of `worktree` first had findings for it. Heelr ends that terminal only when
    /// it finds the same shell there a second time.
    pub fn left(&self, worktree: &str, n: u32) -> PathBuf {
        self.reviews().join(format!("{worktree}.round-{n}.left"))
    }

    /// The reviewers and verifiers of round `n` of the review of `worktree` whose task `hc`
    /// didn't send. The watcher types each again until it goes.
    pub fn untasked(&self, worktree: &str, n: u32) -> PathBuf {
        self.reviews()
            .join(format!("{worktree}.round-{n}.untasked"))
    }

    /// The line that handed round `n` of the review of `worktree` back to a live worker,
    /// when its agent hadn't started a turn on it. The watcher looks at the worker again
    /// until it does, or the grace passes.
    pub fn unstarted(&self, worktree: &str, n: u32) -> PathBuf {
        self.reviews()
            .join(format!("{worktree}.round-{n}.unstarted"))
    }

    /// When each finding of round `n` of the review of `worktree` went to the worker, in
    /// milliseconds since the Unix epoch. Only a delivery that began later can fix them.
    pub fn handed(&self, worktree: &str, n: u32) -> PathBuf {
        self.reviews().join(format!("{worktree}.round-{n}.handed"))
    }

    /// The new files held back by each start since round `n` of the review of `worktree` that
    /// opened no round. The last line holds.
    pub fn held_back(&self, worktree: &str, n: u32) -> Log {
        Log::new(
            self.reviews()
                .join(format!("{worktree}.round-{n}.held-back")),
        )
    }

    /// The files the review of `worktree` includes, by each `--include` since round `n` that
    /// opened no round. The last line holds.
    pub fn included(&self, worktree: &str, n: u32) -> Log {
        Log::new(
            self.reviews()
                .join(format!("{worktree}.round-{n}.included")),
        )
    }

    /// The folder that holds the brief each run started with.
    pub fn briefs(&self) -> PathBuf {
        self.dir.join("briefs")
    }

    /// The brief a run started with. `run` must already be a valid run name.
    pub fn brief(&self, run: &str) -> PathBuf {
        self.briefs().join(format!("{run}.md"))
    }
}

/// What [`Log::amend`] does with a record.
#[derive(Debug)]
pub enum Amend<T> {
    Keep,
    Replace(T),
    Remove,
}

/// What [`Log::move_then`] does to a log: the records it takes out, by their place among
/// the log's records counted from 0, and the ones it appends.
#[derive(Debug)]
pub struct Moves<T> {
    pub remove: Vec<usize>,
    pub append: Vec<T>,
}

/// A file of JSON lines. It grows by a line at a time, and only [`Log::retain`] and
/// [`Log::amend`] change a line that's there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Log {
    path: PathBuf,
}

/// How much of a log [`Log::back`] reads at a time, from its end, in bytes.
const BACK_BYTES: u64 = 8 * 1024;

/// How much of a log's end [`Log::tail`] reads, in bytes.
pub const TAIL_BYTES: u64 = 64 * 1024;

/// What a log holds.
#[derive(Debug, PartialEq, Eq)]
pub struct Records<T> {
    /// The records, oldest first.
    pub records: Vec<T>,
    /// How many lines weren't a record. A write that a crash cut short leaves one.
    pub skipped: usize,
}

impl Log {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Adds one record as the last line, and creates the file and its folder when they
    /// don't exist. It waits while another process reads or writes the log.
    ///
    /// # Errors
    ///
    /// Returns [`Error::State`] when the log or its folder can't be created, locked, or written.
    pub fn append<T: Serialize>(&self, record: &T) -> anyhow::Result<()> {
        Ok(self
            .try_append(record)
            .map_err(|source| self.failed(source))?)
    }

    /// Reads every record, then appends the one `next` makes from them, under one lock, so
    /// no other process adds a line in between. `next` gives the record to append, or
    /// `None` to append nothing, and a result for the caller. An error from `next` appends
    /// nothing.
    ///
    /// # Errors
    ///
    /// Returns [`Error::State`] when the log can't be opened, locked, read, or written. Passes on
    /// any error from `next`.
    pub fn append_after<T, R>(
        &self,
        next: impl FnOnce(Vec<T>) -> anyhow::Result<(Option<T>, R)>,
    ) -> anyhow::Result<R>
    where
        T: Serialize + DeserializeOwned,
    {
        self.append_after_or_undo(next, |_| {})
    }

    /// Does what [`Log::append_after`] does, for a `next` that also writes elsewhere before
    /// the record goes in, such as the file the record names. When the record can't be
    /// appended, `undo` runs before the lock ends, with the result `next` gave, so it can
    /// take that write back. An error from `next` appends nothing and skips `undo`.
    ///
    /// # Errors
    ///
    /// Returns [`Error::State`] when the log can't be opened, locked, read, or written. Passes on
    /// any error from `next`.
    pub fn append_after_or_undo<T, R, E>(
        &self,
        next: impl FnOnce(Vec<T>) -> Result<(Option<T>, R), E>,
        undo: impl FnOnce(&R),
    ) -> Result<R, E>
    where
        T: Serialize + DeserializeOwned,
        E: From<Error>,
    {
        self.append_all_after_or_undo(
            |records| next(records).map(|(record, result)| (record.into_iter().collect(), result)),
            undo,
        )
    }

    /// Does what [`Log::append_after_or_undo`] does, for a `next` that gives any number of
    /// records, which go in together as one write.
    ///
    /// # Errors
    ///
    /// Returns [`Error::State`] when the log can't be opened, locked, read, or written. Passes on
    /// any error from `next`.
    pub fn append_all_after_or_undo<T, R, E>(
        &self,
        next: impl FnOnce(Vec<T>) -> Result<(Vec<T>, R), E>,
        undo: impl FnOnce(&R),
    ) -> Result<R, E>
    where
        T: Serialize + DeserializeOwned,
        E: From<Error>,
    {
        if let Some(folder) = self.path.parent() {
            fs::create_dir_all(folder).map_err(|source| self.failed(source))?;
        }
        let mut file = OpenOptions::new()
            .read(true)
            .append(true)
            .create(true)
            .open(&self.path)
            .map_err(|source| self.failed(source))?;
        // The lock ends when `file` closes.
        file.lock().map_err(|source| self.failed(source))?;
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes)
            .map_err(|source| self.failed(source))?;
        let (records, result) = next(parse_lines(&bytes).records)?;
        if !records.is_empty() {
            let mut line = Vec::new();
            if bytes.last().is_some_and(|last| *last != b'\n') {
                line.push(b'\n');
            }
            let appended = records
                .iter()
                .try_for_each(|record| {
                    serde_json::to_writer(&mut line, record)?;
                    line.push(b'\n');
                    Ok(())
                })
                .map_err(|source: serde_json::Error| self.failed(source.into()))
                .and_then(|()| file.write_all(&line).map_err(|source| self.failed(source)));
            if let Err(error) = appended {
                undo(&result);
                return Err(error.into());
            }
        }
        Ok(result)
    }

    /// Reads every record and appends the one `next` makes from them, then runs `then`,
    /// all under one lock. The record is in the log before `then` starts, so whoever
    /// `then` tells about the record finds it there. When `then` fails, the record is
    /// taken out again, and the log is as it was. An error from `next` appends nothing.
    /// `next` passes `then` what it needs as the second value.
    ///
    /// # Errors
    ///
    /// Returns [`Error::State`] when the log can't be opened, locked, read, or written. Passes on
    /// any error from `next` or `then`.
    pub fn append_then<T, P, R>(
        &self,
        next: impl FnOnce(Vec<T>) -> anyhow::Result<(T, P)>,
        then: impl FnOnce(P) -> anyhow::Result<R>,
    ) -> anyhow::Result<R>
    where
        T: Serialize + DeserializeOwned,
    {
        if let Some(folder) = self.path.parent() {
            fs::create_dir_all(folder).map_err(|source| self.failed(source))?;
        }
        // Windows refuses to shorten a file that was opened to append, so the file is
        // opened to write, and the lock keeps every other writer out.
        let mut file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(&self.path)
            .map_err(|source| self.failed(source))?;
        // The lock ends when `file` closes.
        file.lock().map_err(|source| self.failed(source))?;
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes)
            .map_err(|source| self.failed(source))?;
        let (record, passed) = next(parse_lines(&bytes).records)?;
        let mut line = Vec::new();
        if bytes.last().is_some_and(|last| *last != b'\n') {
            line.push(b'\n');
        }
        serde_json::to_writer(&mut line, &record).map_err(|source| self.failed(source.into()))?;
        line.push(b'\n');
        file.seek(SeekFrom::End(0))
            .and_then(|_| file.write_all(&line))
            .map_err(|source| self.failed(source))?;
        then(passed).inspect_err(|_| {
            // When this fails too, the record stays, and the caller still hears why
            // `then` failed.
            let _ = file.set_len(bytes.len() as u64);
        })
    }

    /// Takes out every record that `keep` refuses, under one lock, and says how many went.
    /// Each line that stays is left byte for byte as it was, and so is a line that isn't a
    /// record. A log that doesn't exist yet stays that way.
    ///
    /// # Errors
    ///
    /// Returns [`Error::State`] when the log is there and can't be opened, locked, read, or
    /// written.
    pub fn retain<T: DeserializeOwned>(
        &self,
        mut keep: impl FnMut(&T) -> bool,
    ) -> anyhow::Result<usize> {
        // The file is opened to write and not to append, as in `append_then`, because
        // Windows refuses to shorten a file that was opened to append.
        let mut file = match OpenOptions::new().read(true).write(true).open(&self.path) {
            Ok(file) => file,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(0),
            Err(error) => return Err(self.failed(error).into()),
        };
        // The lock ends when `file` closes.
        file.lock().map_err(|source| self.failed(source))?;
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes)
            .map_err(|source| self.failed(source))?;
        let mut kept = Vec::with_capacity(bytes.len());
        let mut removed = 0;
        for line in bytes.split(|byte| *byte == b'\n') {
            if line.iter().all(u8::is_ascii_whitespace) {
                continue;
            }
            if serde_json::from_slice(line).is_ok_and(|record| !keep(&record)) {
                removed += 1;
                continue;
            }
            kept.extend_from_slice(line);
            kept.push(b'\n');
        }
        if removed > 0 {
            file.seek(SeekFrom::Start(0))
                .and_then(|_| file.write_all(&kept))
                .and_then(|()| file.set_len(kept.len() as u64))
                .map_err(|source| self.failed(source))?;
        }
        Ok(removed)
    }

    /// Changes records in place, under one lock. `plan` reads every record first and
    /// refuses the change with an error, which leaves the log as it was. `each` then says
    /// what becomes of each record. A line that stays is left byte for byte as it was, and
    /// so is a line that isn't a record.
    ///
    /// # Errors
    ///
    /// Returns [`Error::State`] when the log is there and can't be opened, locked, read, or
    /// written. Passes on any error from `plan`.
    pub fn amend<T, R>(
        &self,
        plan: impl FnOnce(&[T]) -> anyhow::Result<R>,
        each: impl FnMut(&T) -> Amend<T>,
    ) -> anyhow::Result<R>
    where
        T: Serialize + DeserializeOwned,
    {
        // Opened to write and not to append, as in `retain`.
        let mut file = match OpenOptions::new().read(true).write(true).open(&self.path) {
            Ok(file) => file,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return plan(&[]),
            Err(error) => return Err(self.failed(error).into()),
        };
        // The lock ends when `file` closes.
        file.lock().map_err(|source| self.failed(source))?;
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes)
            .map_err(|source| self.failed(source))?;
        let planned = plan(&parse_lines(&bytes).records)?;
        let kept = self.rewrite(&bytes, each, &[])?;
        if kept != bytes {
            self.overwrite(&mut file, &kept)?;
        }
        Ok(planned)
    }

    /// Takes out the records `plan` names by place and appends the ones it gives, then runs
    /// `then`, all under one lock, so no other process reads or writes the log between the
    /// three. `plan` reads every record first, and refuses the change with an error, which
    /// leaves the log as it was. It passes `then` what it needs as the second value. When
    /// `then` fails, the log is written back as it was. A line that stays is left byte for
    /// byte as it was, and so is a line that isn't a record.
    ///
    /// # Errors
    ///
    /// Returns [`Error::State`] when the log can't be opened, locked, read, or written. Passes on
    /// any error from `plan` or `then`.
    pub fn move_then<T, P, R>(
        &self,
        plan: impl FnOnce(&[T]) -> anyhow::Result<(Moves<T>, P)>,
        then: impl FnOnce(P) -> anyhow::Result<R>,
    ) -> anyhow::Result<R>
    where
        T: Serialize + DeserializeOwned,
    {
        if let Some(folder) = self.path.parent() {
            fs::create_dir_all(folder).map_err(|source| self.failed(source))?;
        }
        // Opened to write and not to append, as in `retain`.
        let mut file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(&self.path)
            .map_err(|source| self.failed(source))?;
        // The lock ends when `file` closes.
        file.lock().map_err(|source| self.failed(source))?;
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes)
            .map_err(|source| self.failed(source))?;
        let (moves, passed) = plan(&parse_lines(&bytes).records)?;
        let mut at = 0;
        let kept = self.rewrite(
            &bytes,
            |_: &T| {
                let place = at;
                at += 1;
                if moves.remove.contains(&place) {
                    Amend::Remove
                } else {
                    Amend::Keep
                }
            },
            &moves.append,
        )?;
        let changed = kept != bytes;
        if changed {
            self.overwrite(&mut file, &kept)?;
        }
        then(passed).inspect_err(|_| {
            // When this fails too, the change stays, and the caller still hears why
            // `then` failed.
            if changed {
                let _ = self.overwrite(&mut file, &bytes);
            }
        })
    }

    /// The log's `bytes` with what `each` says becomes of each record, and `added` as the
    /// last lines. A line that stays is left byte for byte as it was, and so is a line that
    /// isn't a record.
    fn rewrite<T>(
        &self,
        bytes: &[u8],
        mut each: impl FnMut(&T) -> Amend<T>,
        added: &[T],
    ) -> anyhow::Result<Vec<u8>>
    where
        T: Serialize + DeserializeOwned,
    {
        let mut kept = Vec::with_capacity(bytes.len());
        for line in bytes.split(|byte| *byte == b'\n') {
            if line.iter().all(u8::is_ascii_whitespace) {
                continue;
            }
            match serde_json::from_slice(line).map(|record| each(&record)) {
                Ok(Amend::Remove) => continue,
                Ok(Amend::Replace(record)) => serde_json::to_writer(&mut kept, &record)
                    .map_err(|source| self.failed(source.into()))?,
                Ok(Amend::Keep) | Err(_) => kept.extend_from_slice(line),
            }
            kept.push(b'\n');
        }
        for record in added {
            serde_json::to_writer(&mut kept, record)
                .map_err(|source| self.failed(source.into()))?;
            kept.push(b'\n');
        }
        Ok(kept)
    }

    /// Writes `bytes` over the whole of `file`, which is this log opened to write.
    fn overwrite(&self, file: &mut File, bytes: &[u8]) -> anyhow::Result<()> {
        Ok(file
            .seek(SeekFrom::Start(0))
            .and_then(|_| file.write_all(bytes))
            .and_then(|()| file.set_len(bytes.len() as u64))
            .map_err(|source| self.failed(source))?)
    }

    /// Every record in the log. A log that doesn't exist yet holds none.
    ///
    /// # Errors
    ///
    /// Returns [`Error::State`] when the log is there and can't be opened, locked, or read.
    pub fn read<T: DeserializeOwned>(&self) -> Result<Records<T>, Error> {
        self.try_read().map_err(|source| self.failed(source))
    }

    /// The last `most` records, oldest first, read from the log's last [`TAIL_BYTES`]
    /// bytes alone, so a long log costs no more to read than a short one. Fewer come back
    /// when those bytes hold fewer. A log that doesn't exist yet holds none.
    ///
    /// # Errors
    ///
    /// Returns [`Error::State`] when the log is there and can't be opened, locked, or read.
    pub fn tail<T: DeserializeOwned>(&self, most: usize) -> anyhow::Result<Vec<T>> {
        Ok(self.try_tail(most).map_err(|source| self.failed(source))?)
    }

    /// Gives `each` the log's records, the newest first, until it returns `false`. It reads
    /// the log from its end, [`BACK_BYTES`] at a time, so a caller that stops early reads no
    /// more of a long log than of a short one. A line that isn't a record is skipped, and a
    /// log that doesn't exist yet holds none.
    ///
    /// # Errors
    ///
    /// Returns [`Error::State`] when the log is there and can't be opened, locked, or read.
    pub fn back<T: DeserializeOwned>(&self, mut each: impl FnMut(T) -> bool) -> anyhow::Result<()> {
        Ok(self
            .try_back(BACK_BYTES, &mut each)
            .map_err(|source| self.failed(source))?)
    }

    fn try_back<T: DeserializeOwned>(
        &self,
        chunk: u64,
        each: &mut dyn FnMut(T) -> bool,
    ) -> io::Result<()> {
        let mut file = match File::open(&self.path) {
            Ok(file) => file,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
            Err(error) => return Err(error),
        };
        file.lock_shared()?;
        let mut end = file.metadata()?.len();
        // The start of the oldest line read so far, whose beginning is still to be read.
        let mut cut = Vec::new();
        while end > 0 {
            let from = end.saturating_sub(chunk);
            let mut bytes = vec![0; usize::try_from(end - from).unwrap_or(usize::MAX)];
            file.seek(SeekFrom::Start(from))?;
            file.read_exact(&mut bytes)?;
            bytes.append(&mut cut);
            end = from;
            // Until the read reaches the log's start, its first line might begin earlier.
            let whole = if from == 0 {
                0
            } else {
                match bytes.iter().position(|byte| *byte == b'\n') {
                    Some(newline) => newline + 1,
                    None => {
                        cut = bytes;
                        continue;
                    }
                }
            };
            #[expect(
                clippy::indexing_slicing,
                reason = "`whole` is 0, or one past a newline that `bytes` holds"
            )]
            let (head, lines) = (&bytes[..whole], &bytes[whole..]);
            cut = head.to_vec();
            for line in lines.rsplit(|byte| *byte == b'\n') {
                if line.iter().all(u8::is_ascii_whitespace) {
                    continue;
                }
                if let Ok(record) = serde_json::from_slice(line)
                    && !each(record)
                {
                    return Ok(());
                }
            }
        }
        Ok(())
    }

    fn failed(&self, source: io::Error) -> Error {
        Error::State {
            path: self.path.clone(),
            source,
        }
    }

    fn try_append<T: Serialize>(&self, record: &T) -> io::Result<()> {
        if let Some(folder) = self.path.parent() {
            fs::create_dir_all(folder)?;
        }
        let mut file = OpenOptions::new()
            .read(true)
            .append(true)
            .create(true)
            .open(&self.path)?;
        // The lock ends when `file` closes.
        file.lock()?;

        let mut line = Vec::new();
        // A write that a crash cut short leaves no line ending. Start a new line, so the
        // cut record is the only one lost.
        if !ends_with_newline(&mut file)? {
            line.push(b'\n');
        }
        serde_json::to_writer(&mut line, record)?;
        line.push(b'\n');
        // One write, so a reader on a platform that ignores the lock still sees whole lines.
        file.write_all(&line)
    }

    fn try_read<T: DeserializeOwned>(&self) -> io::Result<Records<T>> {
        let mut file = match File::open(&self.path) {
            Ok(file) => file,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                return Ok(Records {
                    records: Vec::new(),
                    skipped: 0,
                });
            }
            Err(error) => return Err(error),
        };
        file.lock_shared()?;
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes)?;
        // Closing the file ends the lock, so a writer doesn't wait while the lines are read.
        drop(file);
        Ok(parse_lines(&bytes))
    }

    fn try_tail<T: DeserializeOwned>(&self, most: usize) -> io::Result<Vec<T>> {
        let mut file = match File::open(&self.path) {
            Ok(file) => file,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(error) => return Err(error),
        };
        file.lock_shared()?;
        let from = file.metadata()?.len().saturating_sub(TAIL_BYTES);
        file.seek(SeekFrom::Start(from))?;
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes)?;
        drop(file);
        // A read that starts inside a line gets the line's end, which isn't a record.
        let mut records = parse_lines(&bytes).records;
        Ok(records.split_off(records.len().saturating_sub(most)))
    }
}

/// The records in a log's bytes, one to a line. A line that isn't a record is skipped.
fn parse_lines<T: DeserializeOwned>(bytes: &[u8]) -> Records<T> {
    let mut records = Vec::new();
    let mut skipped = 0;
    for line in bytes.split(|byte| *byte == b'\n') {
        if line.iter().all(u8::is_ascii_whitespace) {
            continue;
        }
        match serde_json::from_slice(line) {
            Ok(record) => records.push(record),
            Err(_) => skipped += 1,
        }
    }
    Records { records, skipped }
}

/// The name a worktree's review goes by, which is also part of a ref and a file name: the
/// folder's name, with anything but letters, digits, `.`, `-`, and `_` as `-`. A name git
/// refuses in a ref, such as one that starts with a dot, gets `worktree-` in front.
pub fn worktree_name(root: &Path) -> String {
    let plain = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_');
    let name: String = root
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
        .chars()
        .map(|c| if plain(c) { c } else { '-' })
        .collect();
    let refused = name.is_empty()
        || name.starts_with('.')
        || name.ends_with('.')
        || name.ends_with(".lock")
        || name.contains("..");
    if refused {
        format!("worktree-{}", name.trim_matches('.').replace('.', "-"))
    } else {
        name
    }
}

/// The names of the files in `folder`, sorted. A folder that doesn't exist holds none.
pub(crate) fn names(folder: &Path) -> Result<Vec<String>, Error> {
    let failed = |source| Error::State {
        path: folder.to_path_buf(),
        source,
    };
    let entries = match fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(failed(error)),
    };
    let mut names = Vec::new();
    for entry in entries {
        names.push(
            entry
                .map_err(failed)?
                .file_name()
                .to_string_lossy()
                .into_owned(),
        );
    }
    names.sort();
    Ok(names)
}

/// Locks the file at `path` until the returned file is dropped, and waits while another
/// command holds it. It creates the file, and the folder it's in, when they aren't there.
pub(crate) fn lock_file(path: &Path) -> Result<File, Error> {
    let locked = || {
        let file = to_lock(path)?;
        file.lock()?;
        Ok(file)
    };
    locked().map_err(|source| Error::State {
        path: path.to_path_buf(),
        source,
    })
}

/// How long to try for a lock before another command counts as holding it. A process that one
/// starts has a copy of its locks until the program it runs starts, which takes far less.
pub(crate) const LOCK_TRIED: Duration = Duration::from_millis(250);

/// [`lock_file`] without the wait: `None` when another command still holds it after
/// [`LOCK_TRIED`].
pub(crate) fn try_lock_file(path: &Path) -> Result<Option<File>, Error> {
    let locked = || {
        let file = to_lock(path)?;
        let tried = Instant::now();
        loop {
            match file.try_lock() {
                Ok(()) => return Ok(Some(file)),
                Err(TryLockError::WouldBlock) if tried.elapsed() < LOCK_TRIED => {
                    std::thread::sleep(Duration::from_millis(5));
                }
                Err(TryLockError::WouldBlock) => return Ok(None),
                Err(TryLockError::Error(source)) => return Err(source),
            }
        }
    };
    locked().map_err(|source| Error::State {
        path: path.to_path_buf(),
        source,
    })
}

fn to_lock(path: &Path) -> io::Result<File> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(path)
}

/// A folder that only this user can open, which goes when this is dropped.
pub(crate) struct PrivateFolder {
    folder: TempDir,
    /// Each one in use shares it, and the system frees a killed command's.
    _lock: File,
}

impl PrivateFolder {
    /// Makes one in `parent`, under a lock on the `.lock` file beside it. When no other is in use
    /// there, it first removes what a killed command left.
    ///
    /// # Errors
    ///
    /// Returns [`Error::State`] when the lock can't be taken or the folder can't be made.
    pub(crate) fn new_in(parent: &Path) -> Result<Self, Error> {
        let made = || {
            let lock = to_lock(&parent.with_extension("lock"))?;
            if lock.try_lock().is_ok() {
                let _ = fs::remove_dir_all(parent);
                lock.unlock()?;
            }
            lock.lock_shared()?;
            fs::create_dir_all(parent)?;
            let folder = TempDir::new_in(parent)?;
            #[cfg(unix)]
            fs::set_permissions(
                folder.path(),
                std::os::unix::fs::PermissionsExt::from_mode(0o700),
            )?;
            Ok(Self {
                folder,
                _lock: lock,
            })
        };
        made().map_err(|source| Error::State {
            path: parent.to_path_buf(),
            source,
        })
    }

    pub(crate) fn path(&self) -> &Path {
        self.folder.path()
    }
}

/// How long [`move_folder`] tries before it fails.
const MOVE_TRIED: Duration = Duration::from_secs(1);

/// Renames the folder `from` to `to`. Windows refuses while any file in it is open, which a
/// command that reads the state has for a moment, so this tries again for [`MOVE_TRIED`].
pub(crate) fn move_folder(from: &Path, to: &Path) -> io::Result<()> {
    try_again(|| fs::rename(from, to))
}

/// Runs `attempt` until it works, finds nothing there, or has failed for [`MOVE_TRIED`].
fn try_again(mut attempt: impl FnMut() -> io::Result<()>) -> io::Result<()> {
    let tried = Instant::now();
    loop {
        match attempt() {
            Err(error)
                if error.kind() != io::ErrorKind::NotFound && tried.elapsed() < MOVE_TRIED =>
            {
                std::thread::sleep(Duration::from_millis(10));
            }
            result => return result,
        }
    }
}

/// Deletes the file or the folder at `path`, with all that's in it. It follows no link: one is
/// deleted itself, and what it leads to stays. Nothing there is no failure.
pub(crate) fn remove_all(path: &Path) -> Result<(), Error> {
    let removed = try_again(|| {
        let kind = fs::symlink_metadata(path)?.file_type();
        if kind.is_dir() {
            fs::remove_dir_all(path)
        } else {
            // Windows deletes a link to a folder as it does a folder.
            fs::remove_file(path).or_else(|error| fs::remove_dir(path).map_err(|_| error))
        }
    });
    match removed {
        Err(source) if source.kind() != io::ErrorKind::NotFound => Err(Error::State {
            path: path.to_path_buf(),
            source,
        }),
        _ => Ok(()),
    }
}

/// Writes `text` to a file beside `path`, then moves it there, and creates the folder
/// when it doesn't exist. Nothing that reads the file while it's written again gets half
/// of it. The file beside it carries this process's id, so two programs that write the
/// same file at once don't share one.
///
/// # Errors
///
/// Returns [`Error::State`] when the folder can't be created, or the file can't be written or moved
/// into place.
pub fn write_whole(path: &Path, text: &str) -> Result<(), Error> {
    try_write_whole(path, text).map_err(|source| Error::State {
        path: path.to_path_buf(),
        source,
    })
}

/// [`write_whole`] for a file outside the state folder, so the caller names the failure.
///
/// # Errors
///
/// Returns the I/O error when the folder can't be created, or the file can't be written or moved
/// into place.
pub fn try_write_whole(path: &Path, text: &str) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(format!(".{}.partial", std::process::id()));
    let partial = path.with_file_name(name);
    fs::write(&partial, text)?;
    fs::rename(&partial, path).inspect_err(|_| {
        // The move failed, so the half that was written is of no use to anyone.
        let _ = fs::remove_file(&partial);
    })
}

/// Whether the file is empty or its last byte ends a line.
fn ends_with_newline(file: &mut File) -> io::Result<bool> {
    if file.metadata()?.len() == 0 {
        return Ok(true);
    }
    file.seek(SeekFrom::End(-1))?;
    let mut last = [0];
    file.read_exact(&mut last)?;
    Ok(last[0] == b'\n')
}

#[cfg(test)]
mod tests;
