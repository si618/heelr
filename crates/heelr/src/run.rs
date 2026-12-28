//! `heelr run`: a drover starts workers, and each worker reports how far its run has got.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::checks;
use crate::demo;
use crate::error::Error;
use crate::git::held_back::listed;
use crate::git::{self, Frozen, HeldBack};
use crate::hc::{
    DEMO_LABEL, Hc, Launch, PROGRESS_LABEL, Parent, ROLE_LABEL, RUN_LABEL, Role, SESSION_LABEL,
    SPACE_LABEL, find_labelled, require_template, space_of, task_not_sent, terminal_name,
    worker_template,
};
use crate::profile::Runs;
use crate::session::Session;
use crate::settings::{self, Key};
use crate::state::{Space, write_whole};
use crate::text::for_terminal;

pub mod brief;
#[cfg(test)]
pub(crate) mod fixture;
pub(crate) mod included;
pub mod skills;
pub mod worktree;

use brief::Brief;
use worktree::Worktree;

/// Checks that `run` can be a label value, an `hc` terminal name, and a file name:
/// 1 to 32 lowercase letters, digits, `-`, and `_`.
///
/// # Errors
///
/// Returns [`Error::RunName`] when `run` is empty, longer than 32 characters, or holds another
/// character.
pub fn check_name(run: &str) -> anyhow::Result<()> {
    let allowed = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_';
    if run.is_empty() || run.len() > 32 || !run.chars().all(allowed) {
        return Err(Error::RunName {
            run: run.to_string(),
        }
        .into());
    }
    Ok(())
}

/// One line a worker reported about its run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Progress {
    pub run: String,
    /// When it was reported, in milliseconds since the Unix epoch.
    pub at: u64,
    pub text: String,
    /// How much of the run is done, from 0 to 100, when the worker gave a figure.
    pub done: Option<u8>,
    /// Whether `heelr run deliver` made this record, after the repository's checks passed.
    #[serde(default, skip_serializing_if = "is_false")]
    #[cfg_attr(test, ts(as = "Option<bool>", optional))]
    pub ready: bool,
    /// Whether `heelr run start` made this record. A worker's own status can say `started` too.
    #[serde(default, skip_serializing_if = "is_false")]
    #[cfg_attr(test, ts(as = "Option<bool>", optional))]
    pub starts: bool,
    /// The folder `heelr run deliver` ran in, which says where the run's work is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub folder: Option<PathBuf>,
    /// The git tree of the work in `folder` when `heelr run deliver` made this record,
    /// which says whether a later turn changed the work. `None` when `folder` isn't in a
    /// repository, or git failed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub tree: Option<String>,
    /// When `heelr run deliver` began, before its checks ran. Older records have none.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(skip))]
    pub began: Option<u64>,
}

impl Progress {
    /// When the delivery began, so it can hold the fix only of what the worker had by then.
    pub(crate) fn began_at(&self) -> u64 {
        self.began.unwrap_or(self.at)
    }
}

#[expect(
    clippy::trivially_copy_pass_by_ref,
    reason = "serde passes the field by reference"
)]
const fn is_false(value: &bool) -> bool {
    !*value
}

/// What `heelr run deliver` did.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Delivered {
    pub run: String,
    /// How many checks passed.
    pub checks: usize,
    /// The folder whose `.heelr.json` declares the checks, when one does.
    pub folder: Option<PathBuf>,
    /// The new files a review of the work holds back.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub held_back: Vec<HeldBack>,
}

impl Delivered {
    /// The result as a person reads it in a terminal.
    pub fn to_text(&self) -> String {
        let ready = match (&self.folder, self.checks) {
            (None, _) => format!(
                "run {} is ready: no `{}` declares checks for this folder",
                self.run,
                checks::FILE
            ),
            (Some(folder), 1) => format!(
                "run {} is ready: 1 check passed in {}",
                self.run,
                folder.display()
            ),
            (Some(folder), passed) => format!(
                "run {} is ready: {passed} checks passed in {}",
                self.run,
                folder.display()
            ),
        };
        if self.held_back.is_empty() {
            return ready;
        }
        for_terminal(&format!(
            "{ready}\nno reviewer reads these new files, because they're large or named like a secret: {}. If the work needs one that holds no secret, commit it and deliver again. If you can't commit one it needs, say so when you end your turn: only the engineer can add it, with `heelr review start --include <path> --read`",
            listed(&self.held_back)
        ))
    }
}

/// What `heelr run start` did.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Started {
    pub run: String,
    pub space: String,
    pub address: String,
    /// The copy of the brief that the worker reads.
    pub brief: PathBuf,
    /// Whether the task reached the worker. When it didn't, the worker is still running,
    /// and its screen says what it's waiting for.
    pub task_sent: bool,
    pub reason: Option<String>,
    /// The worktree `--worktree` made, which the worker started in.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub worktree: Option<Worktree>,
    /// What to do when the brief names none of the playbook's skills that the worker can load, from
    /// [`skills::checked_from_env`].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub skills_warning: Option<String>,
}

impl Started {
    /// The result as a person reads it in a terminal.
    pub fn to_text(&self) -> String {
        let mut text = format!("started run {} in terminal {}", self.run, self.address);
        if let Some(worktree) = &self.worktree {
            text.push_str(&format!(
                ", in the worktree {} on the branch {}",
                worktree.folder.display(),
                worktree.branch
            ));
        }
        if !self.task_sent {
            text.push('\n');
            text.push_str(&task_not_sent(&self.address, self.reason.as_deref()));
            text.push_str(&format!("\nits brief is {}", self.brief.display()));
        }
        if let Some(warning) = &self.skills_warning {
            text.push_str(&format!("\nwarning: {warning}"));
        }
        text
    }
}

/// The milliseconds since the Unix epoch, for a progress record.
pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| {
            u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX)
        })
}

/// What `heelr run start` records as a run's progress before its worker starts.
const STARTED: &str = "started";

/// Starts a worker for `run` in `space`, or in this terminal's space, with a copy of `brief`.
/// With `worktree_from`, it works in one that [`worktree::make`] makes from that folder's repository.
///
/// # Errors
///
/// Returns [`Error::RunName`], [`Error::Paused`], [`Error::DemoRunning`], or [`Error::NoTemplate`]
/// when the run can't start in the space. Returns [`Error::RunExists`] when a live terminal already
/// does the run, and [`Error::Brief`] when the brief can't be read. Also passes on failures to make
/// the worktree, write the state folder, or start the worker with `hc`. Returns
/// [`Error::Settings`] before it makes anything when a settings file can't be read, or names a
/// model for workers that Heelr refuses.
#[expect(clippy::too_many_arguments, reason = "each is a part of the run")]
pub fn start(
    hc: &impl Hc,
    root: &Path,
    space: Option<&str>,
    run: &str,
    brief: Brief<'_>,
    worktree_from: Option<&Path>,
    at: u64,
    settings: Option<&Path>,
) -> anyhow::Result<Started> {
    let started = start_worker(hc, root, space, run, brief, worktree_from, at, settings);
    match (brief, started) {
        (Brief::Stdin(text), Err(error)) => Err(brief::keep(hc, root, space, run, text, at, error)),
        (_, started) => started,
    }
}

/// Does what [`start`] says, but for keeping the brief of a run that can't start.
#[expect(clippy::too_many_arguments, reason = "each is a part of the run")]
fn start_worker(
    hc: &impl Hc,
    root: &Path,
    space: Option<&str>,
    run: &str,
    brief: Brief<'_>,
    worktree_from: Option<&Path>,
    at: u64,
    settings: Option<&Path>,
) -> anyhow::Result<Started> {
    check_name(run)?;
    let space_id = space_of(hc, space)?;
    let space = Space::new(root, &space_id)?.with_settings(settings.map(Path::to_path_buf));
    // Held until the worker has started, as `heelr pause` holds it while it lists the space's
    // agents, so a pause either refuses this run or finds its worker and stops it.
    let _held = crate::up::lock(&space)?;
    crate::pause::refuse_while_paused(&space, &space_id, "start a run")?;
    // Only the demo's own drover starts runs in a space that runs a demo.
    if let Some(demo) = space.demo()
        && !brief::is_in_demo(hc)?
    {
        return Err(Error::DemoRunning {
            what: "start a run",
            line: demo::line(hc, demo)?,
        }
        .into());
    }
    let opening = if space.demo().is_some() {
        demo::OPENING
    } else {
        ""
    };
    require_template(hc, template_of(&space))?;
    if let Some(address) = find_labelled(hc, &space_id, RUN_LABEL, run)? {
        return Err(Error::RunExists {
            run: run.to_string(),
            address,
        }
        .into());
    }

    let text = brief.text()?;
    let levels = settings::levels_with_models(&space)?;
    let runs = match worktree_from {
        Some(folder) => settings::runs_at_head(&space, Key::ModelsWorker, folder, &levels)?,
        None => settings::runs_in(&space, Key::ModelsWorker, None, &levels)?,
    };
    let worktree = worktree_from
        .map(|folder| worktree::make(&space, folder, run, at))
        .transpose()?;
    let copy = space.brief(run);
    write_whole(&copy, &text)?;

    let task = format!(
        "{opening}Your run is `{run}`. Read your brief at {} before you start.",
        copy.display()
    );
    let cwd = worktree.as_ref().map(|worktree| worktree.folder.clone());
    let launch = launch(&space, &space_id, run, task, None, &runs, cwd);
    // A run that reuses a name starts with no figure from the last one. The record goes
    // in before the worker starts: `hc` comes back once the worker has its task, and a
    // worker that reports before then would have its report read as older than this.
    space.progress().append(&Progress {
        run: run.to_string(),
        at,
        text: STARTED.to_string(),
        done: None,
        ready: false,
        starts: true,
        folder: None,
        tree: None,
        began: None,
    })?;
    let started = match hc.start(&launch) {
        Ok(started) => started,
        Err(error) => {
            // The record that says the run started is already written, so one more says
            // it didn't, and the run isn't shown as started when no worker runs it.
            space.progress().append(&Progress {
                run: run.to_string(),
                at,
                text: format!("didn't start: {error:#}"),
                done: None,
                ready: false,
                starts: false,
                folder: None,
                tree: None,
                began: None,
            })?;
            return Err(error.into());
        }
    };

    let (address, task_sent, reason) = started.into_parts();
    Ok(Started {
        run: run.to_string(),
        space: space_id,
        task_sent,
        reason,
        address,
        brief: copy,
        worktree,
        skills_warning: None,
    })
}

/// The template the workers of `space` start from.
pub(crate) fn template_of(space: &Space) -> &'static str {
    worker_template(space.demo().is_some_and(|demo| demo.fake))
}

/// The launch of a worker for `run` in the folder `cwd`, with `task` as what it's told first.
/// `resume` names the session one that's started again takes up.
pub(crate) fn launch(
    space: &Space,
    space_id: &str,
    run: &str,
    task: String,
    resume: Option<&Session>,
    runs: &Runs,
    cwd: Option<PathBuf>,
) -> Launch {
    let fake = space.demo().is_some_and(|demo| demo.fake);
    let labels = [
        (SPACE_LABEL, space_id),
        (ROLE_LABEL, Role::Worker.as_str()),
        (RUN_LABEL, run),
    ];
    Launch {
        template: template_of(space).to_string(),
        task,
        labels: labels
            .into_iter()
            .chain(resume.map(|session| (SESSION_LABEL, session.session.as_str())))
            .map(|(key, value)| (key.to_string(), value.to_string()))
            .chain(runs.labels(fake))
            .chain(
                space
                    .demo()
                    .map(|demo| (DEMO_LABEL.to_string(), demo.label())),
            )
            .collect(),
        parent: Parent::Outliving,
        name: Some(terminal_name(Role::Worker.as_str(), run)),
        cwd,
    }
}

/// Records how far the run in this terminal has got. The run and its space come from the
/// labels that `heelr run start` put on the terminal. It then sets the terminal's
/// `heelr.progress` label, which tells the space's watcher that the log grew.
///
/// # Errors
///
/// Returns [`Error::NoRun`] when this terminal isn't doing a run, and [`Error::NoSpace`] when it
/// carries no space. Returns [`Error::State`] when the progress log can't be written, and the error
/// `hc` reports when it can't describe this terminal.
pub fn report_progress(
    hc: &impl Hc,
    root: &Path,
    text: &str,
    done: Option<u8>,
    at: u64,
) -> anyhow::Result<Progress> {
    let worker = Worker::own(hc)?;
    let space = Space::new(root, &worker.space)?;
    worker.record(hc, &space, text, done, None, at)
}

/// Says the run in this terminal is ready, once the checks that the repository declares
/// for `folder` pass. `run_check` runs one check in a folder and returns its exit code. A
/// check that fails refuses the run, and nothing is recorded. A repository that declares no
/// checks refuses nothing. `text` is the worker's one line on what the run did. `now` gives
/// the time, and is asked before the checks run and once they've passed.
///
/// # Errors
///
/// Returns [`Error::NoRun`] when this terminal isn't doing a run, and [`Error::Checks`],
/// [`Error::CheckFailed`], or [`Error::CheckNotStarted`] when the checks refuse the run. Returns
/// [`Error::State`] when the progress log can't be written, and the error `hc` reports when it
/// can't set the terminal's progress label.
pub fn deliver(
    hc: &impl Hc,
    root: &Path,
    folder: &Path,
    text: Option<&str>,
    now: impl Fn() -> u64,
    run_check: impl FnMut(&Path, &[String]) -> io::Result<Option<i32>>,
) -> anyhow::Result<Delivered> {
    let began = now();
    // A terminal without a run is refused before anything runs.
    let worker = Worker::own(hc)?;
    let declared = checks::find(folder)?;
    let passed = match &declared {
        Some(declared) => checks::run_all(declared, run_check)?,
        None => 0,
    };

    // The run is ready from when its checks passed, and they can take minutes. The watcher
    // sets the record's time against the news it made of the run meanwhile.
    let at = now();
    let space = Space::new(root, &worker.space)?;
    let (tree, held_back) = freeze_work(&space, folder)
        .map_or((None, Vec::new()), |work| (Some(work.id), work.held_back));
    let work = Work {
        folder,
        tree,
        began,
    };
    let progress = worker.record(
        hc,
        &space,
        text.unwrap_or("ready"),
        Some(100),
        Some(work),
        at,
    )?;

    Ok(Delivered {
        run: progress.run,
        checks: passed,
        folder: declared.map(|declared| declared.folder),
        held_back,
    })
}

/// What a delivery records of its work.
struct Work<'a> {
    folder: &'a Path,
    tree: Option<String>,
    began: u64,
}

/// The worker in the terminal a command runs in.
struct Worker<'a> {
    address: &'a str,
    run: String,
    space: String,
}

/// [`Error::NoRun`], with the terminals that can report on a run.
fn no_run() -> anyhow::Error {
    Error::NoRun.advise("run this in a worker that `heelr run start` started")
}

impl<'a> Worker<'a> {
    fn own(hc: &'a impl Hc) -> anyhow::Result<Self> {
        let address = hc.own_address().ok_or_else(no_run)?;
        let mut labels = hc.terminal(address)?.labels;
        let run = labels.remove(RUN_LABEL).ok_or_else(no_run)?;
        let space = labels.remove(SPACE_LABEL).ok_or(Error::NoSpace)?;
        Ok(Self {
            address,
            run,
            space,
        })
    }

    fn record(
        self,
        hc: &impl Hc,
        space: &Space,
        text: &str,
        done: Option<u8>,
        delivered: Option<Work<'_>>,
        at: u64,
    ) -> anyhow::Result<Progress> {
        let ready = delivered.is_some();
        let progress = Progress {
            run: self.run,
            at,
            text: text.to_string(),
            done,
            ready,
            starts: false,
            folder: delivered.as_ref().map(|work| work.folder.to_path_buf()),
            began: delivered.as_ref().map(|work| work.began),
            tree: delivered.and_then(|work| work.tree),
        };

        space.progress().append(&progress)?;
        // The record is already kept, so a progress report loses nothing when the label
        // can't be set. A ready run does: the watcher calls a turn ready only when it
        // heard of the report, so the command fails and the worker runs it again.
        let labelled = hc.label(self.address, PROGRESS_LABEL, &at.to_string());
        if ready {
            labelled?;
        }

        Ok(progress)
    }
}

/// The git tree of the work in `folder`, as [`git::tree`] gives it. `None` when `folder`
/// isn't in a repository, or git fails.
#[cfg(test)]
pub(crate) fn work_tree(space: &Space, folder: &Path) -> Option<String> {
    freeze_work(space, folder).map(|work| work.id)
}

/// [`work_tree`] with the new files it holds back. Its index file goes in the space's folder.
fn freeze_work(space: &Space, folder: &Path) -> Option<Frozen> {
    let root = git::root(folder).ok()?;
    freeze_with(space, &root, &included::by(space, &root, None))
}

/// The work in the worktree at `root`, with the files at `included` in it.
fn freeze_with(space: &Space, root: &Path, included: &[String]) -> Option<Frozen> {
    fs::create_dir_all(space.dir()).ok()?;
    let index = space
        .dir()
        .join(format!("work.index.{}", std::process::id()));
    git::tree(root, &index, included).ok()
}

/// Whether the work that `delivered` records is still as it was when `heelr run deliver`
/// ran. `None` when the record has no tree to compare with, or git can't give one now.
pub(crate) fn unchanged(space: &Space, delivered: &Progress) -> Option<bool> {
    let (folder, tree) = delivered.folder.as_ref().zip(delivered.tree.as_ref())?;
    let root = git::root(folder).ok()?;
    let then = included::by(space, &root, Some(delivered.at));
    // A pane that refreshes asks this every few seconds, so git reads only what changed.
    if git::quick_tree(&root, &space.compare(), &then).ok()?.id != *tree {
        return Some(false);
    }
    // The delivery's tree lacks a file that was included after it. The first round that has the
    // file says what it held, because a later round might hold an edit nobody delivered.
    let since = included::since(space, &root, &then);
    if since.is_empty() {
        return Some(true);
    }
    let now = freeze_with(space, &root, &included::by(space, &root, None))?;
    holds_as_included(&root, &since, &now.id)
}

/// Whether `tree` holds each file in `since` as the first round that included it does.
fn holds_as_included(root: &Path, since: &[included::Since], tree: &str) -> Option<bool> {
    for first in since {
        let changes = git::changes(root, &first.snapshot, tree).ok()?;
        if changes.iter().any(|change| first.included(change)) {
            return Some(false);
        }
    }
    Some(true)
}

/// Whether `after` delivers for the same run what `before` did, in the worktree at `root`. Files
/// that the review included between the two aren't the worker's change.
pub(crate) fn delivers_again(
    space: &Space,
    root: &Path,
    before: &Progress,
    after: &Progress,
) -> bool {
    let (Some(then), Some(now)) = (&before.tree, &after.tree) else {
        return false;
    };
    if before.run != after.run {
        return false;
    }
    let since = included::since(space, root, &included::by(space, root, Some(before.at)));
    let is_included = |change: &git::Change| since.iter().any(|first| first.included(change));
    then == now
        || !since.is_empty()
            && git::changes(root, then, now).is_ok_and(|changes| changes.iter().all(is_included))
            && holds_as_included(root, &since, now) == Some(true)
}

/// A line of `news.jsonl`, with only what [`done_times`] and [`last_delivery`] read of it. The watcher's own type
/// for it is in a module that depends on this one.
#[derive(Deserialize)]
struct Told {
    run: String,
    at: u64,
    kind: String,
}

/// When `heelr run done` recorded that `run` is over: the time of the run's last news in
/// `space` when that news is `done` and the run reported no progress after it. `None`
/// otherwise. `heelr run start` records progress before a worker starts, so a run that
/// reuses the name isn't done. The watcher, a review that would hand findings back, and a
/// submission that waits for a worker each ask it, so none of them starts a run that's
/// over again.
pub(crate) fn done_at(space: &Space, run: &str) -> Result<Option<u64>, Error> {
    // Only this run's news decides whether `progress.jsonl` is read, so a log that can't be
    // read fails only a run that might be done.
    let Some(last) = last_news(space)?.remove(run) else {
        return Ok(None);
    };
    if last.kind != "done" {
        return Ok(None);
    }
    let reported_since = latest_progress(space)?
        .get(run)
        .is_some_and(|progress| progress.at > last.at);
    Ok((!reported_since).then_some(last.at))
}

/// Whether `run` has started in the space `id` and isn't done. One that no live terminal, news,
/// or progress names isn't open: `heelr clean` removed what was left of it, or it never started.
pub(crate) fn is_open(hc: &impl Hc, space: &Space, id: &str, run: &str) -> anyhow::Result<bool> {
    if done_at(space, run)?.is_some() {
        return Ok(false);
    }
    Ok(find_labelled(hc, id, RUN_LABEL, run)?.is_some()
        || last_news(space)?.contains_key(run)
        || latest_progress(space)?.contains_key(run))
}

/// The last news of each run in `space`, by run name, from one read of `news.jsonl`.
fn last_news(space: &Space) -> Result<BTreeMap<String, Told>, Error> {
    let mut last = BTreeMap::new();
    for told in space.news().read::<Told>()?.records {
        last.insert(told.run.clone(), told);
    }
    Ok(last)
}

/// When `heelr run done` recorded that each run in `space` is over, by run name, as
/// [`done_at`] gives it for one, from `progress`, the last progress of each run as
/// [`latest_progress`] gives it. It reads `news.jsonl` once, so `heelr state` asks it once
/// for every run, with the progress it read already.
pub(crate) fn done_times(
    space: &Space,
    progress: &BTreeMap<String, Progress>,
) -> anyhow::Result<BTreeMap<String, u64>> {
    let mut last = last_news(space)?;
    last.retain(|_, told| told.kind == "done");
    Ok(last
        .into_iter()
        .filter(|(run, told)| {
            !progress
                .get(run)
                .is_some_and(|reported| reported.at > told.at)
        })
        .map(|(run, told)| (run, told.at))
        .collect())
}

/// The last progress each run in the space reported, by run name.
///
/// # Errors
///
/// Returns [`Error::State`] when the space's progress log can't be read.
pub fn latest_progress(space: &Space) -> Result<BTreeMap<String, Progress>, Error> {
    let records = space.progress().read::<Progress>()?.records;
    Ok(records
        .into_iter()
        .map(|progress| (progress.run.clone(), progress))
        .collect())
}

/// The copy of a run's brief that its space holds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct RunBrief {
    pub run: String,
    /// The path `heelr state --file` takes for it.
    pub path: String,
    /// When the run last started, in milliseconds since the Unix epoch, which is when the
    /// brief was copied. Null when the space no longer holds the record of it.
    pub started: Option<u64>,
}

/// The brief of the work `run` delivered at `delivered`, or `None` when the space holds
/// none, or when the run has started since then, which wrote over it.
pub(crate) fn brief_of(
    space: &Space,
    run: &str,
    delivered: u64,
) -> Result<Option<RunBrief>, Error> {
    if !space.brief(run).is_file() {
        return Ok(None);
    }
    let records = space.progress().read::<Progress>()?.records;
    let started = records
        .iter()
        .rfind(|record| record.starts && record.run == run)
        .map(|record| record.at);
    // A worker that Heelr starts again records no start, so its rounds keep their brief.
    if started.is_some_and(|started| started > delivered) {
        return Ok(None);
    }
    Ok(Some(RunBrief {
        run: run.to_string(),
        path: format!("briefs/{run}.md"),
        started,
    }))
}

/// The last time `heelr run deliver` ran for `run` in `space`, while that delivery stands.
/// It stands when it's the run's last progress record. A status the worker reports after it
/// leaves it standing when the work's tree is still the one the delivery recorded, and no
/// news of the run came between the delivery and the last status, such as `changes-requested`.
/// A delivery that recorded no tree can't say, so a status after it ends it.
pub(crate) fn last_delivery(space: &Space, run: &str) -> anyhow::Result<Option<Progress>> {
    Ok(last_delivery_compared(space, run)?.map(|delivery| delivery.progress))
}

/// A delivery that stands, and whether finding it compared the work.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Delivery {
    pub progress: Progress,
    /// Whether the work was compared with the delivery's tree and found unchanged, which
    /// happens when a status follows the delivery. A caller that needs the comparison
    /// then doesn't make it again.
    pub unchanged: bool,
}

/// The last delivery of `run`, as [`last_delivery`] gives it, with whether finding it
/// compared the work.
pub(crate) fn last_delivery_compared(space: &Space, run: &str) -> anyhow::Result<Option<Delivery>> {
    let records = space.progress().read::<Progress>()?.records;
    let reported: Vec<&Progress> = records
        .iter()
        .filter(|progress| progress.run == run)
        .collect();
    standing(space, &reported, |after, before| {
        Ok(space
            .news()
            .read::<Told>()?
            .records
            .iter()
            .any(|told| told.run == run && told.at > after && told.at < before))
    })
}

/// The last delivery of each of `runs`, while it stands, as [`last_delivery`] gives it for
/// one, by run name. `records` is every record of the space's `progress.jsonl`, and `told`
/// the run and time of each piece of its news, so a caller that asks for every run reads
/// each log once. A run with no delivery that stands isn't in it.
pub(crate) fn last_deliveries<'a>(
    space: &Space,
    runs: impl IntoIterator<Item = &'a str>,
    records: &[Progress],
    told: &[(&str, u64)],
) -> BTreeMap<String, Progress> {
    let mut reported: BTreeMap<&str, Vec<&Progress>> =
        runs.into_iter().map(|run| (run, Vec::new())).collect();
    for progress in records {
        if let Some(of_run) = reported.get_mut(progress.run.as_str()) {
            of_run.push(progress);
        }
    }
    reported
        .into_iter()
        .filter_map(|(run, of_run)| {
            let told_between = |after: u64, before: u64| {
                Ok(told
                    .iter()
                    .any(|&(news_run, at)| news_run == run && at > after && at < before))
            };
            // The news is read already, so asking whether any came between can't fail.
            standing(space, &of_run, told_between)
                .ok()
                .flatten()
                .map(|delivered| (run.to_string(), delivered.progress))
        })
        .collect()
}

/// The delivery that stands among `reported`, one run's records with the oldest first, as
/// [`last_delivery`] says. `told_between` says whether news of the run came after the first
/// time and before the second, and is asked only when a status follows the delivery.
fn standing(
    space: &Space,
    reported: &[&Progress],
    told_between: impl FnOnce(u64, u64) -> anyhow::Result<bool>,
) -> anyhow::Result<Option<Delivery>> {
    let Some((&delivered, since)) = reported
        .iter()
        .rposition(|progress| progress.ready)
        .and_then(|at| reported.get(at..)?.split_first())
    else {
        return Ok(None);
    };
    let delivered = delivered.clone();
    let Some(last) = since.last() else {
        return Ok(Some(Delivery {
            progress: delivered,
            unchanged: false,
        }));
    };
    if told_between(delivered.at, last.at)? || unchanged(space, &delivered) != Some(true) {
        return Ok(None);
    }
    Ok(Some(Delivery {
        progress: delivered,
        unchanged: true,
    }))
}

/// Where the work of each run in the space is, by run name: the folder of the run's last
/// delivery, or the folder its last worker started in when it never delivered. A run
/// started with `--worktree` has its worktree from the start, and what was recorded of the
/// run before Heelr made the worktree belongs to an earlier run of that name. A terminal
/// that has ended says none of this, so this is what finds a run's review then.
pub(crate) fn work_folders(space: &Space) -> Result<BTreeMap<String, PathBuf>, Error> {
    let mut folders = BTreeMap::new();
    let mut made = BTreeMap::new();
    for worktree in worktree::recorded(space)? {
        made.insert(worktree.run.clone(), worktree.at);
        folders.insert(worktree.run, worktree.folder);
    }
    let since = |run: &str, at: u64| made.get(run).is_none_or(|&made| at >= made);
    for session in space.sessions().read::<Session>()?.records {
        if let Some(run) = session.run
            && since(&run, session.at)
        {
            folders.insert(run, session.folder);
        }
    }
    for progress in space.progress().read::<Progress>()?.records {
        if let Some(folder) = progress.folder
            && since(&progress.run, progress.at)
        {
            folders.insert(progress.run, folder);
        }
    }
    Ok(folders)
}

#[cfg(test)]
mod tests;
