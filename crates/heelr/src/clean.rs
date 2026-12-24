//! `heelr clean`: removes what a space still holds about runs that are over. Nothing else
//! removes a run's news, progress, session, or brief, or the review of a worktree that's
//! gone, so a space that sat idle shows news from weeks ago.
//!
//! It lists what it would remove, and removes it only when told to. It never touches a run
//! with a live terminal, a run that waits on the engineer, or the review of a worktree that
//! is still there.
//!
//! A space that has closed leaves its whole state folder, and no watcher of its own to
//! clean it. So cleaning one space also finds the others on the machine that have closed,
//! and removes each one's folder.
//!
//! The watcher's log has a rule of its own, because its lines name no run: it keeps its
//! newest 500 lines, and the older ones go.
//!
//! A space's watcher runs the same removal on its own when `clean.auto` is on, and then it
//! also keeps whatever is as new as the news `heelr status` still shows.
//!
//! A closed space's learnings and reflections go with its folder, and a reflection is
//! written into that folder. So `heelr clean` names the learnings no reflection has read,
//! the suggestions the engineer hasn't been shown, and the reflections the space holds. The
//! watcher leaves a space with an unread learning or suggestion alone, and keeps one with a
//! reflection only while the reflection is as new as the news.
//!
//! What `heelr demo end` kept of a demo goes by the rules of a closed space. It stays while its
//! reflector reads.
//!
//! A run that `heelr run done` ended stays for [`DONE_KEPT_MS`] after its `done` news. The
//! `heelr` panel closes the run's review tab when it sees that news, and it can't once the
//! news is gone.
//!
//! The list gives each thing it names with its content, and a value that stands for all of
//! it. A removal that's given that value removes nothing when something changed since, so
//! the `heelr-clean` dialog removes only what it showed.

use std::collections::BTreeSet;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use serde::{Deserialize, Serialize};

use crate::demo::kept;
use crate::error::Error;
use crate::git;
use crate::hc::{Hc, live_terminals, space_of, space_shown};
use crate::inbox;
use crate::reflect;
use crate::reflect::reflector::{reading, show_kept_command};
use crate::report::utc;
use crate::review::{self, Round};
use crate::state::{Space, lock_reflectors, names, try_lock_reflectors};
use crate::status::{self, Entry, Gathered};
use crate::waiting::Waiting;
use crate::watch::{self, Kind, Logged, News};

use items::Items;
use under_way::{Removing, Taking, UnderWay};

pub mod items;
mod under_way;

/// The version of the JSON `heelr clean --json` prints.
pub const SCHEMA: u32 = 1;

const DAY_MS: u64 = 24 * 60 * 60 * 1000;

/// How long a run stays after `heelr run done` recorded its `done` news: an hour. The
/// `heelr` panel looks every 5 seconds while the app runs, and an hour also covers an app
/// that was closed and opened again.
pub const DONE_KEPT_MS: u64 = 60 * 60 * 1000;

/// What `heelr clean` found, and whether it removed it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Cleaned {
    pub schema: u32,
    pub space: String,
    /// The name the Herdr app shows for the space. `None` when no live terminal is in one of
    /// the app's tabs.
    pub space_name: Option<String>,
    /// Whether it was removed. `false` when the command only listed it.
    pub removed: bool,
    /// Whether nothing was removed because something changed since `--listed` was given
    /// out. What's here is then the new list.
    pub changed: bool,
    /// Whether a removal runs in the space now. Nothing is listed then, because part of it
    /// is gone, so every count is 0 and `items` is `None`.
    pub removing: bool,
    /// Why the last removal in the space failed, or that it was stopped. `None` once one
    /// succeeds, and when nothing that removal was to take is left.
    pub failed: Option<String>,
    /// The runs that are over: none has a live terminal, and none waits on the engineer.
    pub runs: Vec<String>,
    /// How many pieces of news those runs have.
    pub news: usize,
    /// How many lines of progress those runs reported.
    pub progress: usize,
    /// How many agent sessions those runs recorded.
    pub sessions: usize,
    /// How many of those runs have a brief.
    pub briefs: usize,
    /// The reviews whose worktree is gone, by the name each goes by.
    pub reviews: Vec<String>,
    /// How many refs those reviews' rounds still have in a repository that could be found.
    pub refs: usize,
    /// How many agent sessions those reviews' reviewers and verifiers recorded.
    pub review_sessions: usize,
    /// The other spaces on the machine that have closed: each has state, and no terminal
    /// carries its label. Everything such a space left goes.
    pub closed: Vec<String>,
    /// The demos that ended and were kept, by when each started. Everything kept of one goes.
    pub demos: Vec<u64>,
    /// What each of those spaces and demos holds of learnings, which goes with it. One with no
    /// unread learning, no reflection, and no unread suggestion isn't here.
    pub learnings: Vec<Learnings>,
    /// How many lines of the watcher's log are older than the newest it keeps.
    pub log: usize,
    /// The runs that are over but stay, because `heelr run done` recorded their `done` news
    /// less than an hour ago and the `heelr` panel might not have closed their review tabs.
    pub done: Vec<String>,
    /// Each thing the command would remove, with its content. `None` once it's removed, and
    /// while `removing`.
    pub items: Option<Items>,
}

/// What a space that has closed, or a demo that ended, holds of learnings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(rename = "ClosedLearnings"))]
pub struct Learnings {
    pub space: String,
    /// When the demo started. `None` for a space that has closed.
    pub demo: Option<u64>,
    /// The ids of the learnings no reflection has read, the oldest first.
    pub unread: Vec<String>,
    /// The files of the reflections `heelr reflect` wrote in the space, the first first.
    pub reflections: Vec<PathBuf>,
    /// The ids of the suggestions the engineer hasn't been shown, the oldest first.
    pub suggestions: Vec<String>,
}

impl Learnings {
    /// Whether there's nothing to name before the space goes. It takes the fields apart, so a
    /// new one can't be left out here.
    fn is_empty(&self) -> bool {
        let Self {
            space: _,
            demo: _,
            unread,
            reflections,
            suggestions,
        } = self;
        unread.is_empty() && reflections.is_empty() && suggestions.is_empty()
    }

    /// Whether it holds a learning no reflection has read, or a suggestion the engineer hasn't.
    fn is_unread(&self) -> bool {
        !(self.unread.is_empty() && self.suggestions.is_empty())
    }

    /// What it's called, and the commands that have its learnings and its suggestions read.
    fn named(&self) -> (String, String, String) {
        let Some(at) = self.demo else {
            return (
                format!("space {}", self.space),
                format!(
                    "`heelr reflect --space {}` writes them to a file in the space, so read it",
                    self.space
                ),
                format!("heelr reflect show --space {}", self.space),
            );
        };
        (
            format!("the demo of {}", utc(at)),
            format!("`heelr state --demo {at} --file learnings.jsonl` prints them, so read them"),
            show_kept_command(at),
        )
    }
}

impl Cleaned {
    /// Whether there's nothing to remove.
    pub fn is_empty(&self) -> bool {
        !self.left_by_others() && self.log == 0
    }

    /// Whether there's something to remove that isn't a line of the watcher's own log: a
    /// run that's over, a review of a worktree that's gone, a space that has closed, or a demo
    /// that ended.
    pub fn left_by_others(&self) -> bool {
        !(self.runs.is_empty()
            && self.reviews.is_empty()
            && self.closed.is_empty()
            && self.demos.is_empty())
    }

    /// The result as a person reads it in a terminal.
    pub fn to_text(&self) -> String {
        let space = space_shown(&self.space, self.space_name.as_deref());
        if self.removing {
            return format!(
                "space {space}: another `heelr clean --yes` is removing now. Run `heelr clean` again once it ends"
            );
        }
        let count = |n: usize, one: &str, many: &str| match n {
            1 => format!("1 {one}"),
            n => format!("{n} {many}"),
        };
        let done = (!self.done.is_empty()).then(|| {
            let (runs, tabs) = match self.done.len() {
                1 => ("1 run that is done stays".to_string(), "its review tab"),
                n => (format!("{n} runs that are done stay"), "their review tabs"),
            };
            format!(
                "  {runs} an hour after `heelr run done`, so the `heelr` panel can close {tabs}: {}",
                self.done.join(", ")
            )
        });
        if self.is_empty() {
            let nothing = format!("nothing to clean up in space {space}");
            return match done {
                Some(done) => format!("{nothing}\n{done}"),
                None => nothing,
            };
        }
        let mut lines = vec![format!(
            "space {space}: {}",
            if self.removed {
                "removed"
            } else if self.changed {
                "something changed since you listed it, so nothing was removed. `heelr clean --yes` removes"
            } else {
                "`heelr clean --yes` removes"
            }
        )];
        if let Some(failed) = &self.failed {
            lines.push(format!(
                "  this is what's left, because the last removal failed: {failed:#}"
            ));
        }
        if !self.runs.is_empty() {
            lines.push(format!(
                "  {} that {} over: {}",
                count(self.runs.len(), "run", "runs"),
                if self.runs.len() == 1 { "is" } else { "are" },
                self.runs.join(", ")
            ));
            lines.push(format!(
                "    {}, {}, {}, {}",
                count(self.news, "piece of news", "pieces of news"),
                count(self.progress, "line of progress", "lines of progress"),
                count(self.sessions, "session", "sessions"),
                count(self.briefs, "brief", "briefs"),
            ));
        }
        if !self.reviews.is_empty() {
            lines.push(format!(
                "  {} of a worktree that's gone: {}",
                count(self.reviews.len(), "review", "reviews"),
                self.reviews.join(", ")
            ));
            lines.push(format!(
                "    {}, {}",
                count(self.refs, "round's ref", "rounds' refs"),
                count(self.review_sessions, "session", "sessions"),
            ));
        }
        if !self.closed.is_empty() {
            lines.push(format!(
                "  everything left by {}: {}",
                match self.closed.len() {
                    1 => "1 space that has closed".to_string(),
                    n => format!("{n} spaces that have closed"),
                },
                self.closed.join(", ")
            ));
        }
        if !self.demos.is_empty() {
            let started: Vec<String> = self.demos.iter().map(|&at| utc(at)).collect();
            lines.push(format!(
                "  everything kept of {} that ended, by when it started: {}",
                count(self.demos.len(), "demo", "demos"),
                started.join(", ")
            ));
        }
        for held in &self.learnings {
            let (name, read, show) = held.named();
            if !held.unread.is_empty() {
                lines.push(format!(
                    "    {name} has {} no reflection has read: {}. {read} before `heelr clean --yes`",
                    count(held.unread.len(), "learning", "learnings"),
                    held.unread.join(", "),
                ));
            }
            if !held.suggestions.is_empty() {
                lines.push(format!(
                    "    {name} has {} you haven't read: {}. `{show}` prints them",
                    count(held.suggestions.len(), "suggestion", "suggestions"),
                    held.suggestions.join(", "),
                ));
            }
            if !held.reflections.is_empty() {
                let paths: Vec<String> = held
                    .reflections
                    .iter()
                    .map(|path| path.display().to_string())
                    .collect();
                lines.push(format!(
                    "    {name} has {}, which {} with it: {}",
                    count(held.reflections.len(), "reflection", "reflections"),
                    if held.reflections.len() == 1 {
                        "goes"
                    } else {
                        "go"
                    },
                    paths.join(", ")
                ));
            }
        }
        if self.log > 0 {
            lines.push(format!(
                "  {} of the watcher's log, which keeps its newest {}",
                count(self.log, "line", "lines"),
                watch::LINES_KEPT
            ));
        }
        lines.extend(done);
        lines.join("\n")
    }
}

/// When the newest file under `folder` was written, in milliseconds since the Unix epoch.
/// 0 for a folder that holds no file.
fn newest(folder: &Path) -> io::Result<u64> {
    let mut newest = 0;
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        let written = if entry.file_type()?.is_dir() {
            self::newest(&entry.path())?
        } else {
            let age = entry.metadata()?.modified()?.duration_since(UNIX_EPOCH);
            // A file from before 1970 is as old as a file gets.
            age.map_or(0, |age| u64::try_from(age.as_millis()).unwrap_or(u64::MAX))
        };
        newest = newest.max(written);
    }
    Ok(newest)
}

/// The spaces with state under `root` that have closed: no
/// terminal carries the label of one, live or just finished. The app makes a space's id at
/// random, so a closed space doesn't come back. With `since`, a space that wrote a file
/// at that time or later isn't listed, and neither is one whose files can't be read: a
/// reboot ends every terminal too, and the engineer might open the space again. With
/// `since`, a space with a learning no reflection has read isn't listed either, whatever
/// its age. A reflection keeps the space only by the age rule, because it's a file in the
/// space's folder. A space that runs a demo is `heelr demo end`'s to remove. Each comes with what it holds of
/// learnings.
fn closed_spaces(
    hc: &impl Hc,
    root: &Path,
    since: Option<u64>,
) -> anyhow::Result<Vec<(String, Space, Learnings)>> {
    let mut closed = Vec::new();
    for name in names(&root.join("spaces"))? {
        // A folder that Heelr wouldn't name a space's isn't one.
        let Ok(space) = Space::own(root, &name) else {
            continue;
        };
        if !space.dir().is_dir() || space.demo_pointer().exists() {
            continue;
        }
        // A watcher carries no `herdr.space`, so one that's left doesn't keep the space open.
        if !hc.app_terminals(&name)?.is_empty() {
            continue;
        }
        if let Some(held) = held_in(&space, &name, since)? {
            closed.push((name, space, held));
        }
    }
    Ok(closed)
}

/// What `heelr demo end` kept of each demo under `root`, as [`closed_spaces`] lists spaces. A
/// demo whose reflector still reads isn't listed.
fn kept_demos(
    hc: &impl Hc,
    root: &Path,
    since: Option<u64>,
) -> anyhow::Result<Vec<(String, Space, Learnings)>> {
    let all = match kept::all(root) {
        Ok(all) => all,
        Err(_) if since.is_some() => return Ok(Vec::new()),
        Err(error) => return Err(error.into()),
    };
    let mut demos = Vec::new();
    for space in all {
        let Some(demo) = space.demo().cloned() else {
            continue;
        };
        match reading(&space, &live_terminals(hc, &demo.space)?) {
            Ok(None) => {}
            Ok(Some(_)) => continue,
            // One whose suggestions can't be read keeps only itself from the watcher.
            Err(_) if since.is_some() => continue,
            Err(error) => return Err(error.into()),
        }
        if let Some(held) = held_in(&space, &demo.space, since)? {
            demos.push((demo.space, space, held));
        }
    }
    Ok(demos)
}

/// What `space`, a closed space or a kept demo named `name`, holds of learnings. `None` when it
/// stays: with `since`, when it's as new as that, or something in it is or might be unread.
fn held_in(space: &Space, name: &str, since: Option<u64>) -> anyhow::Result<Option<Learnings>> {
    let is_new =
        since.is_some_and(|since| !newest(space.dir()).is_ok_and(|written| written < since));
    if is_new {
        return Ok(None);
    }
    let held = reflect::unread(space).and_then(|unread| {
        Ok(Learnings {
            space: name.to_string(),
            demo: space.kept_demo().map(|demo| demo.at),
            unread: unread.into_iter().map(|learning| learning.id).collect(),
            reflections: reflect::written(space)?,
            suggestions: reflect::suggestions::waiting(space)?
                .into_iter()
                .map(|suggestion| suggestion.id)
                .collect(),
        })
    });
    match held {
        Ok(held) if since.is_some() && held.is_unread() => Ok(None),
        Ok(held) => Ok(Some(held)),
        // A learning or a suggestion that might be unread keeps it from the watcher.
        Err(_) if since.is_some() => Ok(None),
        Err(error) => Err(error),
    }
}

/// Removes everything the closed `space` left: its rounds' refs, where a repository can
/// still be found, and then its folder. A kept demo's refs went with the demo's repository.
fn remove_space(space: &Space) -> anyhow::Result<()> {
    let reviews = match space.kept_demo() {
        Some(_) => Vec::new(),
        None => names(&space.reviews())?,
    };
    for name in reviews {
        let Some(worktree) = name.strip_suffix(".jsonl") else {
            continue;
        };
        // A log this can't read as rounds is another of the review's logs.
        let Ok(read) = space.review(worktree).read::<Round>() else {
            continue;
        };
        for (repository, reference) in refs_of(&read.records) {
            git::forget(&repository, &reference)?;
        }
    }
    match fs::remove_dir_all(space.dir()) {
        Ok(()) => Ok(()),
        // Another space's watcher removed it first.
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(failed(space.dir(), error).into()),
    }
}

/// A line of a log that names a run: news, progress, or a session.
#[derive(Deserialize)]
struct OfRun {
    run: String,
    /// When it was recorded, in milliseconds since the Unix epoch.
    #[serde(default)]
    at: u64,
}

/// A line of `sessions.jsonl` that a reviewer or a verifier wrote.
#[derive(Deserialize)]
struct OfReview {
    review: String,
}

/// What a space still holds about runs that are over.
struct Found {
    /// The run each piece of news, line of progress, and session names, when it's over.
    told: usize,
    reported: usize,
    started: usize,
    /// The runs that are over and have a brief.
    briefs: Vec<String>,
    /// Every run that is over.
    runs: BTreeSet<String>,
    /// Each review whose worktree is gone, with its rounds.
    gone: Vec<(String, Vec<Round>)>,
}

fn failed(path: &Path, source: io::Error) -> Error {
    Error::State {
        path: path.to_path_buf(),
        source,
    }
}

/// The runs each line of `log` names. A line that names no run, such as the news that the
/// drover ended, is no run's, so nothing here removes it.
fn runs_in(log: &crate::state::Log) -> anyhow::Result<Vec<String>> {
    Ok(log
        .read::<OfRun>()?
        .records
        .into_iter()
        .map(|line| line.run)
        .filter(|run| !run.is_empty())
        .collect())
}

/// Whether the file `name` in the reviews folder belongs to the review of `worktree`: its
/// rounds, its threads, or a file of one of its rounds, submissions, questions, or follow-ups.
fn of_review(name: &str, worktree: &str) -> bool {
    name.strip_prefix(worktree).is_some_and(|rest| {
        rest == ".jsonl"
            || rest == ".threads.jsonl"
            || [".round-", ".submission-", ".ask-", ".follow-up-"]
                .iter()
                .any(|part| rest.starts_with(part))
    })
}

/// The nearest folder above `root` that is still there. A worktree that was removed leaves
/// its repository, and git finds the repository from a folder beside the worktree.
fn nearest(root: &Path) -> Option<&Path> {
    root.ancestors().find(|folder| folder.is_dir())
}

/// The reviews in `space` whose worktree is gone, each with its rounds.
fn gone_reviews(space: &Space) -> anyhow::Result<Vec<(String, Vec<Round>)>> {
    Ok(review::all(space)?
        .into_iter()
        .filter(|(_, rounds)| rounds.first().is_some_and(|first| !first.root.is_dir()))
        .collect())
}

/// Each ref of `rounds` that's still there, with the repository it's in. A ref counts only
/// while it names the commit its round froze, so one that another worktree of the same
/// name made since is left alone.
fn refs_of(rounds: &[Round]) -> Vec<(PathBuf, String)> {
    let Some(beside) = rounds.first().and_then(|first| nearest(&first.root)) else {
        return Vec::new();
    };
    rounds
        .iter()
        .filter(|round| {
            // A folder that's in no repository names no commit, and neither does a
            // machine without git.
            let named = git::commit(beside, &round.reference).ok().flatten();
            named.as_deref() == Some(round.snapshot.as_str())
        })
        .map(|round| (beside.to_path_buf(), round.reference.clone()))
        .collect()
}

/// The runs in a space that aren't over: each has a live terminal, is in the inbox, or
/// has a submission that waits for its worker. With `news`, the space's news, and `at`,
/// the time now, a run that's [`lately_done`] counts too.
pub(crate) fn kept(
    terminals: &[Entry],
    inbox: &[inbox::Item],
    waiting: &[Waiting],
    news: &[News],
    at: u64,
) -> BTreeSet<String> {
    terminals
        .iter()
        .filter_map(|entry| entry.run.clone())
        .chain(inbox.iter().filter_map(|item| item.run.clone()))
        .chain(waiting.iter().map(|waits| waits.run.clone()))
        .chain(lately_done(news, at))
        .collect()
}

/// The runs whose newest news is `done` news recorded less than [`DONE_KEPT_MS`] before
/// `at`. `news` is the space's news, the oldest first. The `heelr` panel closes the review
/// tab of a run whose newest news is `done`, so a run with later news needs no wait.
pub(crate) fn lately_done(news: &[News], at: u64) -> BTreeSet<String> {
    let mut newest = std::collections::BTreeMap::new();
    for told in news {
        newest.insert(told.run.as_str(), told);
    }
    newest
        .into_values()
        .filter(|told| told.kind == Kind::Done && at < told.at.saturating_add(DONE_KEPT_MS))
        .map(|told| told.run.clone())
        .collect()
}

/// What `space` holds about every run that isn't in `kept`, and each review whose
/// worktree is gone. It reads the logs and the folders, and asks git nothing.
fn find(space: &Space, kept: &BTreeSet<String>) -> anyhow::Result<Found> {
    let over = |run: &String| !kept.contains(run);
    let told = runs_in(&space.news())?;
    let reported = runs_in(&space.progress())?;
    let started = runs_in(&space.sessions())?;
    let briefs: Vec<String> = names(&space.briefs())?
        .into_iter()
        .filter_map(|name| name.strip_suffix(".md").map(str::to_string))
        .filter(over)
        .collect();
    let count = |runs: &[String]| runs.iter().filter(|run| over(run)).count();
    Ok(Found {
        told: count(&told),
        reported: count(&reported),
        started: count(&started),
        runs: [&told, &reported, &started, &briefs]
            .into_iter()
            .flatten()
            .filter(|run| over(run))
            .cloned()
            .collect(),
        briefs,
        gone: gone_reviews(space)?,
    })
}

/// How many things `heelr clean` would list for `space`: the runs that are over, and the
/// reviews whose worktree is gone. `heelr status` carries it, so a panel offers to clean
/// up only when there's something to remove.
pub(crate) fn leftovers(space: &Space, kept: &BTreeSet<String>) -> anyhow::Result<usize> {
    let found = find(space, kept)?;
    Ok(found.runs.len() + found.gone.len())
}

/// The runs in `space` that left something at `since` or later: a piece of news, a line of
/// progress, a session, or a brief written then. A brief whose time can't be read counts
/// as new, so it's kept.
fn recent(space: &Space, since: u64) -> anyhow::Result<BTreeSet<String>> {
    let mut runs = BTreeSet::new();
    for log in [space.news(), space.progress(), space.sessions()] {
        let lines = log.read::<OfRun>()?.records;
        runs.extend(
            lines
                .into_iter()
                .filter(|line| line.at >= since)
                .map(|line| line.run),
        );
    }
    for name in names(&space.briefs())? {
        let Some(run) = name.strip_suffix(".md") else {
            continue;
        };
        if brief_time(space, run).is_none_or(|written| written >= since) {
            runs.insert(run.to_string());
        }
    }
    Ok(runs)
}

/// When the brief of `run` was written, in milliseconds since the Unix epoch. `None` when it
/// has none, or its time can't be read.
fn brief_time(space: &Space, run: &str) -> Option<u64> {
    fs::metadata(space.brief(run))
        .and_then(|brief| brief.modified())
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .and_then(|age| u64::try_from(age.as_millis()).ok())
}

/// Removes from `space` what `heelr clean --yes` removes, except what is as new as the news
/// `heelr status` shows: a run with news, progress, a session, or a brief from the last
/// `days` days stays, and so does a review with a round that new, and a closed space that
/// wrote a file in those days, and a line of the watcher's log from them. A space's watcher runs
/// this when `clean.auto` is on, so nothing goes that the engineer can still see.
///
/// # Errors
///
/// Returns [`Error::SpaceName`] when `space` can't be a folder name, and [`Error::State`] when a
/// state file can't be read or removed. Passes on the error `hc` reports when it can't list the
/// terminals, and [`Error::Git`] when a round's ref can't be removed.
pub fn clean_hidden(
    hc: &impl Hc,
    root: &Path,
    space: &str,
    days: u32,
    at: u64,
) -> anyhow::Result<Cleaned> {
    let since = at.saturating_sub(u64::from(days) * DAY_MS);
    sweep(hc, root, Some(space), Removal::Hidden { since }, at)
}

/// Lists what `space`, or the space this runs in, still holds about runs that are over, and
/// removes it when `remove` is set. `at` is the time now, which decides whether a failed
/// run still waits on the engineer.
///
/// A run is over when it has no live terminal, isn't in the inbox, and has no submission
/// that waits for its worker. Its news, progress, sessions, and brief go. A review goes
/// when its worktree's folder is gone, with its rounds' refs. The review of a worktree
/// that's still there stays, whatever became of its run. The watcher's log keeps its newest
/// [`watch::LINES_KEPT`] lines. Every other space on the machine that has closed goes whole.
///
/// # Errors
///
/// Returns [`Error::NoSpace`] when no space is named and this doesn't run in one, and
/// [`Error::SpaceName`] for a space id that can't be a folder name. Returns [`Error::State`] when a
/// state file can't be read or removed, and passes on what `hc` and git report when they fail.
pub fn clean(
    hc: &impl Hc,
    root: &Path,
    space: Option<&str>,
    remove: bool,
    at: u64,
) -> anyhow::Result<Cleaned> {
    let removal = if remove {
        Removal::All
    } else {
        Removal::Nothing
    };
    sweep(hc, root, space, removal, at)
}

/// Removes what [`clean`] listed when it gave out `listed`, which is [`Items::listed`].
/// When something changed since, it removes nothing, and gives the new list with `changed`
/// set. A line of the watcher's log that became old since stays, and is no such change.
///
/// # Errors
///
/// Returns [`Error::NoSpace`] when no space is named and this doesn't run in one, and
/// [`Error::SpaceName`] for a space id that can't be a folder name. Returns [`Error::State`] when a
/// state file can't be read or removed, and passes on what `hc` and git report when they fail.
pub fn clean_listed(
    hc: &impl Hc,
    root: &Path,
    space: Option<&str>,
    listed: &str,
    at: u64,
) -> anyhow::Result<Cleaned> {
    sweep(hc, root, space, Removal::Listed(listed), at)
}

/// What a sweep removes.
#[derive(Clone, Copy)]
enum Removal<'a> {
    /// Nothing: it only lists.
    Nothing,
    /// Everything it finds.
    All,
    /// Everything it finds, when that's still what `heelr clean` listed.
    Listed(&'a str),
    /// What nothing was recorded about at `since` or later.
    Hidden { since: u64 },
}

/// What [`clean`], [`clean_listed`], and [`clean_hidden`] do.
fn sweep(
    hc: &impl Hc,
    root: &Path,
    space: Option<&str>,
    removal: Removal,
    at: u64,
) -> anyhow::Result<Cleaned> {
    let since = match removal {
        Removal::Hidden { since } => Some(since),
        Removal::Nothing | Removal::All | Removal::Listed(_) => None,
    };
    // What's under way is settled first, so nothing is read while another removal takes it.
    let own = Space::new(root, &space_of(hc, space)?)?;
    let mut removing = None;
    let mut under_way = UnderWay::Ended {
        failed: None,
        _hold: None,
    };
    match removal {
        Removal::Nothing => under_way = under_way::find(&own)?,
        Removal::All | Removal::Listed(_) => removing = Some(Removing::hold(&own)?),
        // The watcher doesn't wait for the engineer's removal.
        Removal::Hidden { .. } => {}
    }
    let Gathered {
        space: space_id,
        space_name,
        terminals,
        news,
        waiting,
        places,
        unsent,
        ..
    } = status::gather(hc, root, space)?;
    let failed = match &under_way {
        UnderWay::Running => {
            return Ok(Cleaned {
                schema: SCHEMA,
                space: space_id,
                space_name,
                removed: false,
                changed: false,
                removing: true,
                failed: None,
                runs: Vec::new(),
                news: 0,
                progress: 0,
                sessions: 0,
                briefs: 0,
                reviews: Vec::new(),
                refs: 0,
                review_sessions: 0,
                closed: Vec::new(),
                demos: Vec::new(),
                learnings: Vec::new(),
                log: 0,
                done: Vec::new(),
                items: None,
            });
        }
        UnderWay::Ended { failed, .. } => failed.clone(),
    };
    let space = Space::new(root, &space_id)?;
    // A run the engineer has something to submit to is in the inbox, so it isn't over.
    let mut waits = inbox::items(
        &terminals,
        &news,
        &places,
        &inbox::Unopened::of(&space, &terminals),
        at,
    );
    inbox::note_unsent(&mut waits, &unsent, &terminals, &news);
    let others = kept(&terminals, &waits, &waiting, &[], at);
    let done: Vec<String> = lately_done(&news, at)
        .into_iter()
        .filter(|run| !others.contains(run))
        .collect();
    let mut kept = others;
    kept.extend(done.iter().cloned());
    if let Some(since) = since {
        kept.extend(recent(&space, since)?);
    }
    let mut found = find(&space, &kept)?;
    if let Some(since) = since {
        found
            .gone
            .retain(|(_, rounds)| rounds.iter().all(|round| round.at < since));
    }
    let refs: Vec<Vec<(PathBuf, String)>> = found
        .gone
        .iter()
        .map(|(_, rounds)| refs_of(rounds))
        .collect();
    // Held from before it looks for a live reflector until the removal ends, so none that's
    // being started loses what it's to read. The watcher doesn't wait: it looks again later.
    let (_held, is_starting) = match removal {
        Removal::Nothing => (None, false),
        Removal::All | Removal::Listed(_) => (Some(lock_reflectors(root)?), false),
        Removal::Hidden { .. } => {
            let held = try_lock_reflectors(root)?;
            let is_starting = held.is_none();
            (held, is_starting)
        }
    };
    let mut closed = Vec::new();
    if !is_starting {
        closed = closed_spaces(hc, root, since)?;
        closed.extend(kept_demos(hc, root, since)?);
    }
    let gone: BTreeSet<&str> = found
        .gone
        .iter()
        .map(|(worktree, _)| worktree.as_str())
        .collect();
    let review_sessions = space
        .sessions()
        .read::<OfReview>()?
        .records
        .iter()
        .filter(|line| gone.contains(line.review.as_str()))
        .count();

    let old = watch::old_lines(&space, since)?;
    // The items are for a person to read, so a sweep that only removes makes none.
    let items = match removal {
        Removal::Nothing | Removal::Listed(_) => {
            let counts: Vec<usize> = refs.iter().map(Vec::len).collect();
            let spaces: Vec<(&str, &Space)> = closed
                .iter()
                .map(|(name, space, _)| (name.as_str(), space))
                .collect();
            Some(Items::of(
                &space,
                &found.runs,
                &found.gone,
                &counts,
                &spaces,
                &old,
            )?)
        }
        Removal::All | Removal::Hidden { .. } => None,
    };
    // The lines of the watcher's log to remove: the ones that were listed, or all the old ones.
    let (remove, lines) = match (removal, &items) {
        (Removal::Listed(listed), Some(items)) => {
            let lines = items.still(listed, &old);
            (lines.is_some(), lines)
        }
        (Removal::Nothing, _) => (false, None),
        _ => (true, None),
    };

    let failed = failed
        .zip(items.as_ref())
        .and_then(|(failure, items)| failure.why(items, &old));
    let mut cleaned = Cleaned {
        schema: SCHEMA,
        space: space_id,
        space_name,
        removed: remove,
        changed: !remove && matches!(removal, Removal::Listed(_)),
        removing: false,
        failed,
        news: found.told,
        progress: found.reported,
        sessions: found.started,
        briefs: found.briefs.len(),
        runs: found.runs.into_iter().collect(),
        reviews: found
            .gone
            .iter()
            .map(|(worktree, _)| worktree.clone())
            .collect(),
        refs: refs.iter().map(Vec::len).sum(),
        review_sessions,
        closed: closed
            .iter()
            .filter(|(_, space, _)| space.kept_demo().is_none())
            .map(|(name, _, _)| name.clone())
            .collect(),
        demos: closed
            .iter()
            .filter_map(|(_, space, _)| Some(space.kept_demo()?.at))
            .collect(),
        learnings: closed
            .iter()
            .filter(|(_, _, held)| !held.is_empty())
            .map(|(_, _, held)| held.clone())
            .collect(),
        log: old.len(),
        done,
        items: items.filter(|_| !remove),
    };
    if !remove {
        // The names and counts beside the items are printed whole, so they go first.
        if let Some(mut items) = cleaned.items.take() {
            items.fit(items::MOST_BYTES.saturating_sub(items::printed(&cleaned)));
            cleaned.items = Some(items);
        }
        return Ok(cleaned);
    }

    let taking = Taking {
        at,
        runs: cleaned
            .runs
            .iter()
            .map(|run| (run.clone(), brief_time(&space, run)))
            .collect(),
        reviews: cleaned.reviews.clone(),
        closed: cleaned.closed.clone(),
        demos: cleaned.demos.clone(),
        log: old
            .iter()
            .take(lines.map_or(old.len(), |lines| lines.count))
            .next_back()
            .map(Logged::digest),
    };
    let remove = || -> anyhow::Result<usize> {
        forget_runs(&space, &cleaned.runs, &found.briefs, at)?;
        space
            .sessions()
            .retain(|line: &OfReview| !gone.contains(line.review.as_str()))?;
        let reviews = space.reviews();
        let files = names(&reviews)?;
        for ((worktree, _), refs) in found.gone.iter().zip(&refs) {
            for (repository, reference) in refs {
                git::forget(repository, reference)?;
            }
            // The rounds log is how a list finds the review, so it goes last: a removal
            // that fails before then leaves the review listed, and a later one takes it.
            let rounds = format!("{worktree}.jsonl");
            let (last, first): (Vec<&String>, Vec<&String>) = files
                .iter()
                .filter(|name| of_review(name, worktree))
                .partition(|name| **name == rounds);
            for name in first.into_iter().chain(last) {
                remove_file(&reviews.join(name))?;
            }
        }
        for (name, closed, _) in &closed {
            // A watcher that hasn't ended itself yet would write to the folder again.
            // What's live in a kept demo's space is a later demo's, or its reflector's open tab.
            if closed.kept_demo().is_none() {
                for watcher in live_terminals(hc, name)? {
                    hc.kill(&watcher.address)?;
                }
            }
            remove_space(closed)?;
        }
        watch::trim(&space, since, lines)
    };
    cleaned.log = match removing {
        Some(removing) => removing.run(taking, remove),
        None => remove(),
    }?;
    Ok(cleaned)
}

/// Removes the news, the progress, and the sessions of `runs` from `space`, and the briefs
/// of the runs in `briefs`. `at` is when the sweep began. Only
/// the runs the sweep found go: a run started since it listed them keeps its lines,
/// though it isn't among the runs the sweep keeps. A run started since under the name of
/// one that's over keeps the lines it wrote from `at` on, and its brief, which is new.
fn forget_runs(space: &Space, runs: &[String], briefs: &[String], at: u64) -> anyhow::Result<()> {
    let mut restarted = BTreeSet::new();
    for log in [space.news(), space.progress(), space.sessions()] {
        log.retain(|line: &OfRun| {
            let since = runs.contains(&line.run) && line.at >= at;
            if since {
                restarted.insert(line.run.clone());
            }
            since || !runs.contains(&line.run)
        })?;
    }
    for run in briefs.iter().filter(|run| !restarted.contains(*run)) {
        remove_file(&space.brief(run))?;
    }
    Ok(())
}

/// Removes a file. One that's already gone is no error.
fn remove_file(path: &Path) -> anyhow::Result<()> {
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(failed(path, error).into()),
    }
}

#[cfg(test)]
mod tests;
