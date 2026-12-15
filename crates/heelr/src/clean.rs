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
//! written into that folder. So `heelr clean` names the learnings no reflection has read
//! and the reflections the space holds. The watcher leaves a space with an unread learning
//! alone, and keeps one with a reflection only while the reflection is as new as the news.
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

use crate::error::Error;
use crate::git;
use crate::hc::{Hc, live_terminals, space_of, space_shown};
use crate::inbox;
use crate::reflect;
use crate::review::{self, Round};
use crate::state::{Space, names};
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
    /// What each of those spaces holds of learnings, which goes with it. A space with no
    /// unread learning and no reflection isn't here.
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

/// What a space that has closed holds of learnings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(rename = "ClosedLearnings"))]
pub struct Learnings {
    pub space: String,
    /// The ids of the learnings no reflection has read, the oldest first.
    pub unread: Vec<String>,
    /// The files of the reflections `heelr reflect` wrote in the space, the first first.
    pub reflections: Vec<PathBuf>,
}

impl Cleaned {
    /// Whether there's nothing to remove.
    pub fn is_empty(&self) -> bool {
        !self.left_by_others() && self.log == 0
    }

    /// Whether there's something to remove that isn't a line of the watcher's own log: a
    /// run that's over, a review of a worktree that's gone, or a space that has closed.
    pub fn left_by_others(&self) -> bool {
        !(self.runs.is_empty() && self.reviews.is_empty() && self.closed.is_empty())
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
                "  this is what's left, because the last removal failed: {failed}"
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
        for held in &self.learnings {
            if !held.unread.is_empty() {
                lines.push(format!(
                    "    space {} has {} no reflection has read: {}. `heelr reflect --space {}` writes them to a file in the space, so read it before `heelr clean --yes`",
                    held.space,
                    count(held.unread.len(), "learning", "learnings"),
                    held.unread.join(", "),
                    held.space,
                ));
            }
            if !held.reflections.is_empty() {
                let paths: Vec<String> = held
                    .reflections
                    .iter()
                    .map(|path| path.display().to_string())
                    .collect();
                lines.push(format!(
                    "    space {} has {}, which {} with it: {}",
                    held.space,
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
) -> Result<Vec<(String, Space, Learnings)>, Error> {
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
        let hidden =
            since.is_none_or(|since| newest(space.dir()).is_ok_and(|written| written < since));
        if !hidden {
            continue;
        }
        let held = reflect::unread(&space).and_then(|unread| {
            Ok(Learnings {
                space: name.clone(),
                unread: unread.into_iter().map(|learning| learning.id).collect(),
                reflections: reflect::written(&space)?,
            })
        });
        let held = match held {
            Ok(held) => held,
            // A learning that might be unread keeps the space from the watcher.
            Err(_) if since.is_some() => continue,
            Err(error) => return Err(error),
        };
        if since.is_some() && !held.unread.is_empty() {
            continue;
        }
        closed.push((name, space, held));
    }
    Ok(closed)
}

/// Removes everything the closed `space` left: its rounds' refs, where a repository can
/// still be found, and then its folder.
fn remove_space(space: &Space) -> Result<(), Error> {
    for name in names(&space.reviews())? {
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
        Err(error) => Err(failed(space.dir(), error)),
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
fn runs_in(log: &crate::state::Log) -> Result<Vec<String>, Error> {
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
fn gone_reviews(space: &Space) -> Result<Vec<(String, Vec<Round>)>, Error> {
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
fn find(space: &Space, kept: &BTreeSet<String>) -> Result<Found, Error> {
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
pub(crate) fn leftovers(space: &Space, kept: &BTreeSet<String>) -> Result<usize, Error> {
    let found = find(space, kept)?;
    Ok(found.runs.len() + found.gone.len())
}

/// The runs in `space` that left something at `since` or later: a piece of news, a line of
/// progress, a session, or a brief written then. A brief whose time can't be read counts
/// as new, so it's kept.
fn recent(space: &Space, since: u64) -> Result<BTreeSet<String>, Error> {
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
pub fn clean_hidden(
    hc: &impl Hc,
    root: &Path,
    space: &str,
    days: u32,
    at: u64,
) -> Result<Cleaned, Error> {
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
pub fn clean(
    hc: &impl Hc,
    root: &Path,
    space: Option<&str>,
    remove: bool,
    at: u64,
) -> Result<Cleaned, Error> {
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
pub fn clean_listed(
    hc: &impl Hc,
    root: &Path,
    space: Option<&str>,
    listed: &str,
    at: u64,
) -> Result<Cleaned, Error> {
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
) -> Result<Cleaned, Error> {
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
    let mut waits = inbox::items(&terminals, &news, &places, at);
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
    let closed = closed_spaces(hc, root, since)?;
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
        closed: closed.iter().map(|(name, _, _)| name.clone()).collect(),
        learnings: closed
            .iter()
            .filter(|(_, _, held)| !(held.unread.is_empty() && held.reflections.is_empty()))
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
        log: old[..lines.map_or(old.len(), |lines| lines.count)]
            .last()
            .map(Logged::digest),
    };
    let remove = || -> Result<usize, Error> {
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
            for name in files.iter().filter(|name| of_review(name, worktree)) {
                remove_file(&reviews.join(name))?;
            }
        }
        for (name, closed, _) in &closed {
            // A watcher that hasn't ended itself yet would write to the folder again.
            for watcher in live_terminals(hc, name)? {
                hc.kill(&watcher.address)?;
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
fn forget_runs(space: &Space, runs: &[String], briefs: &[String], at: u64) -> Result<(), Error> {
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
fn remove_file(path: &Path) -> Result<(), Error> {
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(failed(path, error)),
    }
}

#[cfg(test)]
mod tests {
    use tempfile::TempDir;

    use super::*;
    use crate::git::fixture::{repository, run as git_run};
    use crate::hc::Role;
    use crate::hc::fake::{FakeHc, reporting};
    use crate::hc::{ROLE_LABEL, RUN_LABEL, SPACE_LABEL, WATCHED_LABEL, WHERE_LABEL};
    use crate::learn::Learning;
    use crate::review::{BaseFrom, reference};
    use crate::run::Progress;
    use crate::session::{AGENT, Session};
    use crate::waiting;
    use crate::watch::fixture::logged;
    use crate::watch::{Kind, News};

    /// A line of the watcher's log, read for its time alone.
    #[derive(Deserialize)]
    struct OfLog {
        at: u64,
    }

    const DAY: u64 = inbox::FAILED_KEPT_MS;
    /// The time every test cleans at, long after the news the tests record.
    const NOW: u64 = 10 * DAY;

    /// Space `sp1` with a live worker on the run `live`.
    fn hc() -> FakeHc {
        FakeHc {
            terminals: vec![reporting(
                "t2",
                "working",
                None,
                &[
                    (SPACE_LABEL, "sp1"),
                    (ROLE_LABEL, "worker"),
                    (RUN_LABEL, "live"),
                ],
            )],
            ..FakeHc::default()
        }
    }

    /// Records everything a run leaves: a piece of news, two lines of progress, a session,
    /// and a brief.
    fn left(space: &Space, run: &str, kind: Kind, at: u64) {
        space
            .news()
            .append(&News {
                at,
                kind,
                run: run.to_string(),
                address: "t9".to_string(),
                detail: None,
            })
            .unwrap();
        for text in ["started", "moved an anchor"] {
            space
                .progress()
                .append(&Progress {
                    run: run.to_string(),
                    at,
                    text: text.to_string(),
                    done: None,
                    ready: false,
                    folder: None,
                    tree: None,
                })
                .unwrap();
        }
        space
            .sessions()
            .append(&Session {
                role: Role::Worker,
                run: Some(run.to_string()),
                review: None,
                round: None,
                address: Some("t9".to_string()),
                agent: Some(AGENT.to_string()),
                session: "0b9f6a52-7c1e-4d38-9a41-5e2c8f7d3b60".to_string(),
                folder: PathBuf::from("/work"),
                at,
            })
            .unwrap();
        fs::create_dir_all(space.briefs()).unwrap();
        fs::write(space.brief(run), "do it").unwrap();
    }

    /// A space with the run `live`, which has a terminal, and the runs `old` and `older`,
    /// which have none.
    fn space() -> (TempDir, Space) {
        let state = tempfile::tempdir().unwrap();
        let space = Space::new(state.path(), "sp1").unwrap();
        left(&space, "old", Kind::Ready, 5);
        left(&space, "live", Kind::WorkingAgain, 6);
        left(&space, "older", Kind::Failed, 4);
        (state, space)
    }

    fn runs_of(log: &crate::state::Log) -> Vec<String> {
        runs_in(log).unwrap()
    }

    /// Records a review of one round for a worktree named `worktree` at `root`, with the
    /// round's ref naming `named` in the repository at `repository`.
    fn reviewed(
        space: &Space,
        repository: &Path,
        root: &Path,
        worktree: &str,
        named: &str,
    ) -> Round {
        let round = Round {
            n: 1,
            at: 3,
            root: root.to_path_buf(),
            base: named.to_string(),
            base_from: BaseFrom::Head,
            snapshot: named.to_string(),
            reference: reference("sp1", worktree, 1),
            head: None,
        };
        git::name(repository, &round.reference, named).unwrap();
        space.review(worktree).append(&round).unwrap();
        fs::write(
            space.reviews().join(format!("{worktree}.threads.jsonl")),
            "",
        )
        .unwrap();
        fs::write(space.standards_brief(worktree, 1), "read it").unwrap();
        fs::write(space.submission(worktree, "S1"), "sent").unwrap();
        fs::write(space.question(worktree, "C1"), "asked").unwrap();
        round
    }

    fn head_of(repository: &Path) -> String {
        git::head(repository).unwrap().unwrap()
    }

    #[test]
    fn clean_lists_what_the_runs_that_are_over_left_and_removes_nothing_until_told() {
        let (state, space) = space();

        let cleaned = clean(&hc(), state.path(), Some("sp1"), false, NOW).unwrap();

        assert_eq!(
            cleaned,
            Cleaned {
                schema: 1,
                space: "sp1".to_string(),
                space_name: None,
                removed: false,
                changed: false,
                removing: false,
                failed: None,
                runs: vec!["old".to_string(), "older".to_string()],
                news: 2,
                progress: 4,
                sessions: 2,
                briefs: 2,
                reviews: vec![],
                refs: 0,
                review_sessions: 0,
                closed: vec![],
                learnings: vec![],
                log: 0,
                done: vec![],
                items: cleaned.items.clone(),
            }
        );
        assert_eq!(runs_of(&space.news()), ["old", "live", "older"]);
        assert_eq!(runs_of(&space.progress()).len(), 6);
        assert_eq!(runs_of(&space.sessions()).len(), 3);
        assert!(space.brief("old").exists());
    }

    /// What `clean` lists for `sp1` now, item by item.
    fn items_of(state: &TempDir) -> Items {
        let listed = clean(&hc(), state.path(), Some("sp1"), false, NOW).unwrap();
        listed.items.unwrap()
    }

    /// Removes what was listed as `listed`.
    fn remove_listed(state: &TempDir, listed: &str) -> Cleaned {
        clean_listed(&hc(), state.path(), Some("sp1"), listed, NOW).unwrap()
    }

    #[test]
    fn clean_gives_each_run_its_own_lines_the_newest_first_and_its_brief() {
        let (state, space) = space();
        left(&space, "old", Kind::Failed, 7);

        let items = items_of(&state);

        let runs: Vec<&str> = items.runs.iter().map(|run| run.run.as_str()).collect();
        assert_eq!(runs, ["old", "older"]);
        let old = &items.runs[0];
        let news: Vec<_> = old
            .news
            .iter()
            .map(|told| (told.news.at, told.label))
            .collect();
        assert_eq!(news, [(7, "failed"), (5, "ready")]);
        let progress: Vec<_> = old
            .progress
            .iter()
            .map(|line| (line.at, line.text.as_str()))
            .collect();
        assert_eq!(
            progress,
            [
                (7, "moved an anchor"),
                (7, "started"),
                (5, "moved an anchor"),
                (5, "started"),
            ]
        );
        let sessions: Vec<u64> = old.sessions.iter().map(|session| session.at).collect();
        assert_eq!(sessions, [7, 5]);
        let brief = old.brief.as_ref().unwrap();
        assert_eq!((brief.path.as_str(), brief.size), ("briefs/old.md", 5));
        assert!(brief.written > 0);
    }

    #[test]
    fn clean_gives_no_brief_for_a_run_that_has_none() {
        let (state, space) = space();
        fs::remove_file(space.brief("old")).unwrap();

        let items = items_of(&state);

        assert_eq!(items.runs[0].brief, None);
        assert!(items.runs[1].brief.is_some());
    }

    #[test]
    fn clean_gives_a_gone_reviews_rounds_sessions_and_files_and_no_other_reviews() {
        let state = tempfile::tempdir().unwrap();
        let space = Space::new(state.path(), "sp1").unwrap();
        let repository = repository();
        let head = head_of(repository.path());
        let gone = repository.path().join("gone");
        reviewed(&space, repository.path(), &gone, "gone", &head);
        reviewed(&space, repository.path(), repository.path(), "here", &head);
        session_of(&space, Role::Reviewer, Some("gone"), 3);
        session_of(&space, Role::Verifier, Some("gone"), 4);
        session_of(&space, Role::Reviewer, Some("here"), 5);

        let items = items_of(&state);

        let [review] = items.reviews.as_slice() else {
            panic!("{:?}", items.reviews);
        };
        assert_eq!(review.worktree, "gone");
        assert_eq!(review.root, gone);
        assert_eq!((review.rounds.len(), review.refs), (1, 1));
        assert_eq!(review.rounds[0].snapshot, head);
        let sessions: Vec<_> = review
            .sessions
            .iter()
            .map(|session| (session.role.clone(), session.round))
            .collect();
        assert_eq!(
            sessions,
            [(Role::Verifier, Some(1)), (Role::Reviewer, Some(1))]
        );
        let files: Vec<&str> = review.files.iter().map(|file| file.path.as_str()).collect();
        assert_eq!(files.len(), 5, "{files:?}");
        assert!(
            files.iter().all(|path| path.starts_with("reviews/gone.")),
            "{files:?}"
        );
    }

    #[test]
    fn clean_gives_a_closed_spaces_name_folder_learnings_and_files() {
        let (state, _space) = space();
        let gone = closed(&state, "sp2");
        reflected(&gone);
        learned(&gone, "L2");
        session_of(&gone, Role::Drover, None, 2);
        fs::write(
            gone.watch_log().path(),
            "{\"at\":1,\"text\":\"watching space Old name (sp2)\"}\n\
             {\"at\":2,\"text\":\"watching space Notes (sp2)\"}\n\
             {\"at\":3,\"text\":\"watching space sp2\"}\n",
        )
        .unwrap();
        fs::write(gone.watcher_heartbeat(), "1").unwrap();
        fs::write(gone.watcher_lock(), "").unwrap();

        let items = items_of(&state);

        let [space] = items.closed.as_slice() else {
            panic!("{:?}", items.closed);
        };
        assert_eq!(space.space, "sp2");
        assert_eq!(space.name.as_deref(), Some("Notes"));
        assert_eq!(space.folder.as_deref(), Some(Path::new("/work")));
        let unread: Vec<_> = space
            .unread
            .iter()
            .map(|left| {
                (
                    left.id.as_str(),
                    left.happened.as_str(),
                    left.helped.as_str(),
                )
            })
            .collect();
        assert_eq!(unread, [("L2", "h", "w")]);
        assert_eq!(space.reflections, ["reflections/1.md"]);
        let files: Vec<&str> = space.files.iter().map(|file| file.path.as_str()).collect();
        assert_eq!(
            files,
            [
                "briefs/done.md",
                "reflections/1.md",
                "learnings.jsonl",
                "news.jsonl",
                "progress.jsonl",
                "reflections.jsonl",
                "sessions.jsonl",
                "watch.jsonl",
            ]
        );
    }

    #[test]
    fn clean_gives_no_name_for_a_closed_space_whose_log_names_none() {
        let (state, _space) = space();
        closed(&state, "sp2");

        let items = items_of(&state);

        assert_eq!(items.closed[0].name, None);
        assert_eq!(items.closed[0].folder, None);
    }

    #[test]
    fn clean_gives_the_old_lines_of_the_watchers_log_the_newest_first() {
        let state = tempfile::tempdir().unwrap();
        let space = Space::new(state.path(), "sp1").unwrap();
        logged(&space, 1..=watch::LINES_KEPT as u64 + 2);

        let items = items_of(&state);

        let lines: Vec<&str> = items.log.iter().map(|line| line.text.as_str()).collect();
        assert_eq!(lines, ["line 2", "line 1"]);
    }

    #[test]
    fn clean_gives_the_newest_old_lines_of_a_long_log_and_still_counts_and_removes_them_all() {
        let state = tempfile::tempdir().unwrap();
        let space = Space::new(state.path(), "sp1").unwrap();
        logged(&space, (1..=watch::LINES_KEPT as u64).map(|n| NOW + n));
        let newer = fs::read_to_string(space.watch_log().path()).unwrap();
        let long = "x".repeat(300 * 1024);
        let old: String = (1..=30)
            .map(|at| format!("{{\"at\":{at},\"text\":\"{long}\"}}\n"))
            .collect();
        fs::write(space.watch_log().path(), old + &newer).unwrap();

        let listed = clean(&hc(), state.path(), Some("sp1"), false, NOW).unwrap();
        let printed = serde_json::to_string(&listed).unwrap().len();
        let items = listed.items.unwrap();
        let cleaned = remove_listed(&state, &items.listed);

        let times: Vec<u64> = items.log.iter().map(|line| line.at).collect();
        assert_eq!(times, [30, 29, 28]);
        assert_eq!(listed.log, 30);
        assert!(printed < 2 * 1024 * 1024, "{printed}");
        assert_eq!(cleaned.log, 30);
        let kept = space.watch_log().read::<OfLog>().unwrap().records;
        assert_eq!(kept.len(), watch::LINES_KEPT);
    }

    #[test]
    fn clean_bounds_a_long_history_and_still_removes_all_of_it() {
        let (state, space) = space();
        let long = "x".repeat(4096);
        let lines: String = (0..3_000)
            .map(|at| format!("{{\"run\":\"old\",\"at\":{at},\"text\":\"{long}\"}}\n"))
            .collect();
        fs::write(space.progress().path(), lines).unwrap();

        let listed = clean(&hc(), state.path(), Some("sp1"), false, NOW).unwrap();
        let printed = serde_json::to_string(&listed).unwrap().len();
        let cleaned = remove_listed(&state, &listed.items.as_ref().unwrap().listed);

        assert!(printed <= items::MOST_BYTES, "{printed}");
        assert_eq!(listed.progress, 3_000);
        assert!(cleaned.removed);
        assert_eq!(runs_of(&space.progress()), Vec::<String>::new());
    }

    #[test]
    fn clean_listed_removes_what_was_listed_when_nothing_changed() {
        let (state, space) = space();
        let gone = closed(&state, "sp2");
        let listed = items_of(&state).listed;

        let cleaned = remove_listed(&state, &listed);

        assert!(cleaned.removed);
        assert!(!cleaned.changed);
        assert_eq!(cleaned.items, None);
        assert_eq!(cleaned.runs, ["old", "older"]);
        assert_eq!(runs_of(&space.news()), ["live"]);
        assert!(!gone.dir().exists());
    }

    /// Asserts that a removal of what was listed before `change` removes nothing, and gives
    /// the list as it is after.
    fn refused_after(change: impl FnOnce(&TempDir, &Space)) {
        let (state, space) = space();
        let gone = closed(&state, "sp2");
        let listed = items_of(&state).listed;
        change(&state, &space);
        let now = items_of(&state);

        let cleaned = remove_listed(&state, &listed);

        assert!(cleaned.changed, "the change wasn't seen");
        assert!(!cleaned.removed);
        assert_ne!(now.listed, listed);
        assert_eq!(cleaned.items, Some(now));
        assert!(space.brief("old").exists());
        assert!(runs_of(&space.news()).contains(&"old".to_string()));
        assert!(gone.dir().is_dir());
    }

    #[test]
    fn clean_lists_nothing_while_a_removal_runs_and_everything_once_it_ends() {
        let (state, space) = space();
        let removing = Removing::hold(&space).unwrap();

        let during = clean(&hc(), state.path(), Some("sp1"), false, NOW).unwrap();
        drop(removing);
        let after = clean(&hc(), state.path(), Some("sp1"), false, NOW).unwrap();

        assert!(during.removing);
        assert_eq!((during.runs.len(), during.items.clone()), (0, None));
        assert!(
            during.to_text().contains("is removing now"),
            "{}",
            during.to_text()
        );
        assert!(!after.removing);
        assert_eq!(after.runs, ["old", "older"]);
        assert_eq!(after.failed, None);
    }

    #[test]
    fn clean_holds_the_space_while_it_removes() {
        let (_state, space) = space();

        let found = Removing::hold(&space)
            .unwrap()
            .run(taking(&[]), || under_way::find(&space));

        assert!(matches!(found.unwrap(), UnderWay::Running));
    }

    #[test]
    fn clean_says_why_the_last_removal_failed_until_one_succeeds() {
        let (state, space) = space();
        let list = || clean(&hc(), state.path(), Some("sp1"), false, NOW).unwrap();
        // A folder where the brief was can't be removed as a file.
        fs::remove_file(space.brief("old")).unwrap();
        fs::create_dir(space.brief("old")).unwrap();

        let error = clean(&hc(), state.path(), Some("sp1"), true, NOW).unwrap_err();
        let after = list();
        let refused = remove_listed(&state, "0-0-0");
        let still = list();
        fs::remove_dir(space.brief("old")).unwrap();
        fs::write(space.brief("old"), "brief").unwrap();
        let removed = clean(&hc(), state.path(), Some("sp1"), true, NOW).unwrap();
        left(&space, "later", Kind::Ready, 8);
        let next = list();

        assert_eq!(after.failed, Some(error.to_string()));
        assert!(after.to_text().contains(&error.to_string()));
        assert!(refused.changed);
        assert_eq!(still.failed, after.failed);
        assert!(removed.removed);
        assert_eq!(fs::read_to_string(space.clean_lock()).unwrap(), "");
        assert_eq!(next.runs, ["later"]);
        assert_eq!(next.failed, None);
    }

    /// What a removal at `NOW` was to take, when that was `runs`, which had no brief.
    fn taking(runs: &[&str]) -> Taking {
        Taking {
            at: NOW,
            runs: runs.iter().map(|run| (run.to_string(), None)).collect(),
            reviews: Vec::new(),
            closed: Vec::new(),
            log: None,
        }
    }

    /// Leaves `space` as a removal of `taking` does when it's killed before it removes
    /// anything.
    fn stopped(space: &Space, taking: Taking) {
        let run = std::panic::AssertUnwindSafe(|| {
            Removing::hold(space)
                .unwrap()
                .run(taking, || -> Result<(), Error> { panic!("stopped") })
        });
        std::panic::catch_unwind(run).unwrap_err();
    }

    /// Why the last removal in `sp1` failed, as a list says it after `NOW`.
    fn failed_of(state: &TempDir) -> Option<String> {
        let later = NOW + 2 * DAY;
        clean(&hc(), state.path(), Some("sp1"), false, later)
            .unwrap()
            .failed
    }

    const STOPPED: &str = "it was stopped before it finished";

    #[test]
    fn clean_says_that_the_last_removal_was_stopped_until_what_it_was_to_take_is_gone() {
        let (state, space) = space();
        stopped(&space, taking(&["old"]));

        let before = failed_of(&state);
        // The watcher's own removal takes what's left, and a run of the same name ends later.
        clean_hidden(&hc(), state.path(), "sp1", 0, u64::MAX).unwrap();
        left(&space, "old", Kind::Ready, NOW);
        let after = clean(&hc(), state.path(), Some("sp1"), false, NOW + 2 * DAY).unwrap();

        assert_eq!(before.as_deref(), Some(STOPPED));
        assert_eq!(after.runs, ["old"]);
        assert_eq!(after.failed, None);
    }

    #[test]
    fn clean_knows_what_a_stopped_removal_left_by_a_brief_a_space_or_a_log_line() {
        let (state, space) = space();
        for log in [space.news(), space.progress(), space.sessions()] {
            fs::remove_file(log.path()).unwrap();
        }
        closed(&state, "sp2");
        logged(&space, 1..=watch::LINES_KEPT as u64 + 5);
        let written = brief_time(&space, "old");
        let said = |taking| {
            stopped(&space, taking);
            failed_of(&state).is_some()
        };
        let brief = |written| Taking {
            runs: vec![("old".to_string(), written)],
            ..taking(&[])
        };
        let space_closed = |name: &str| Taking {
            closed: vec![name.to_string()],
            ..taking(&[])
        };
        let line = |at: u64| Logged {
            at,
            text: format!("line {at}"),
        };
        let log = |line: Option<Logged>| Taking {
            log: line.as_ref().map(Logged::digest),
            ..taking(&[])
        };

        assert!(said(brief(written)));
        assert!(!said(brief(written.map(|at| at - 1))), "another brief");
        assert!(!said(brief(None)), "a brief written since");
        let other = Taking {
            runs: vec![("another".to_string(), written)],
            ..taking(&[])
        };
        assert!(!said(other), "the brief of a run with another name");
        assert!(said(space_closed("sp2")));
        assert!(!said(space_closed("sp3")));
        assert!(said(log(Some(line(5)))));
        assert!(!said(log(Some(line(6)))), "a line that stays");
        assert!(!said(log(None)));
    }

    #[test]
    fn clean_knows_a_review_a_stopped_removal_left_from_a_later_one_of_its_name() {
        let state = tempfile::tempdir().unwrap();
        let space = Space::new(state.path(), "sp1").unwrap();
        let repository = repository();
        let head = head_of(repository.path());
        let gone = repository.path().join("gone");
        reviewed(&space, repository.path(), &gone, "gone", &head);
        let round = items_of(&state).reviews[0].rounds[0].at;
        let said = |at, name: &str| {
            let reviews = vec![name.to_string()];
            stopped(
                &space,
                Taking {
                    at,
                    reviews,
                    ..taking(&[])
                },
            );
            failed_of(&state).is_some()
        };

        assert!(said(round + 1, "gone"));
        assert!(!said(round, "gone"), "a round frozen since");
        assert!(!said(round + 1, "other"));
    }

    #[test]
    fn a_failed_removal_of_a_list_records_the_old_lines_that_were_listed() {
        let (state, space) = space();
        logged(&space, 1..=watch::LINES_KEPT as u64 + 5);
        fs::remove_file(space.brief("old")).unwrap();
        fs::create_dir(space.brief("old")).unwrap();
        let fifth = watch::old_lines(&space, None).unwrap()[4].clone();
        let listed = items_of(&state).listed;
        logged(&space, 1..=watch::LINES_KEPT as u64 + 8);

        clean_listed(&hc(), state.path(), Some("sp1"), &listed, NOW).unwrap_err();

        let said = fs::read_to_string(space.clean_lock()).unwrap();
        let said: serde_json::Value = serde_json::from_str(&said).unwrap();
        assert_eq!(said["taking"]["log"], fifth.digest());
    }

    #[test]
    fn a_failed_removal_records_everything_it_was_to_take() {
        let (state, space) = space();
        let repository = repository();
        let head = head_of(repository.path());
        let gone = repository.path().join("gone");
        reviewed(&space, repository.path(), &gone, "gone", &head);
        closed(&state, "sp2");
        logged(&space, 1..=watch::LINES_KEPT as u64 + 5);
        let fifth = watch::old_lines(&space, None).unwrap()[4].clone();
        let written = brief_time(&space, "older");
        fs::remove_file(space.brief("old")).unwrap();
        fs::create_dir(space.brief("old")).unwrap();

        clean(&hc(), state.path(), Some("sp1"), true, NOW).unwrap_err();

        let said = fs::read_to_string(space.clean_lock()).unwrap();
        let said: serde_json::Value = serde_json::from_str(&said).unwrap();
        let taking = &said["taking"];
        assert_eq!(taking["at"], NOW);
        assert_eq!(taking["runs"][1], serde_json::json!(["older", written]));
        assert_eq!(taking["reviews"], serde_json::json!(["gone"]));
        assert_eq!(taking["closed"], serde_json::json!(["sp2"]));
        assert_eq!(taking["log"], fifth.digest());
    }

    #[test]
    fn clean_listed_removes_nothing_when_another_run_is_over() {
        refused_after(|_, space| left(space, "later", Kind::Ready, 8));
    }

    #[test]
    fn clean_listed_removes_nothing_when_a_listed_run_has_a_new_line() {
        refused_after(|_, space| {
            space
                .progress()
                .append(&Progress {
                    run: "old".to_string(),
                    at: 8,
                    text: "one more".to_string(),
                    done: None,
                    ready: false,
                    folder: None,
                    tree: None,
                })
                .unwrap();
        });
    }

    #[test]
    fn clean_listed_removes_nothing_when_a_brief_was_written_again() {
        refused_after(|_, space| fs::write(space.brief("old"), "do it all").unwrap());
    }

    #[test]
    fn clean_listed_removes_nothing_when_a_brief_changed_and_kept_its_size() {
        refused_after(|_, space| brief_written(space, "old", 1));
    }

    #[test]
    fn clean_listed_removes_nothing_when_another_space_has_closed() {
        refused_after(|state, _| {
            closed(state, "sp3");
        });
    }

    #[test]
    fn clean_listed_removes_nothing_when_a_closed_space_has_a_new_learning() {
        refused_after(|state, _| learned(&Space::new(state.path(), "sp2").unwrap(), "L1"));
    }

    #[test]
    fn clean_listed_removes_nothing_for_a_value_no_list_gave() {
        let (state, space) = space();
        let listed = items_of(&state).listed;

        for wrong in ["", "1", "0-0-0", &format!("{listed}-1"), "a-b-c"] {
            let cleaned = remove_listed(&state, wrong);

            assert!(cleaned.changed && !cleaned.removed, "{wrong}");
        }
        assert!(space.brief("old").exists());
    }

    #[test]
    fn clean_listed_takes_a_closed_spaces_heartbeat_for_no_change() {
        let (state, _space) = space();
        let gone = closed(&state, "sp2");
        fs::write(gone.watcher_heartbeat(), "1").unwrap();
        let listed = items_of(&state).listed;
        fs::write(gone.watcher_heartbeat(), "1000").unwrap();

        let cleaned = remove_listed(&state, &listed);

        assert!(cleaned.removed);
        assert!(!gone.dir().exists());
    }

    #[test]
    fn clean_listed_keeps_a_line_of_the_watchers_log_that_became_old_since() {
        let state = tempfile::tempdir().unwrap();
        let space = Space::new(state.path(), "sp1").unwrap();
        let last = watch::LINES_KEPT as u64 + 2;
        logged(&space, 1..=last);
        let listed = items_of(&state).listed;
        logged(&space, 1..=last + 3);

        let cleaned = remove_listed(&state, &listed);

        let kept = space.watch_log().read::<OfLog>().unwrap().records;
        assert!(cleaned.removed);
        assert_eq!(cleaned.log, 2);
        assert_eq!(kept[0].at, 3);
    }

    #[test]
    fn clean_listed_removes_nothing_once_another_clean_up_removed_the_listed_lines() {
        let state = tempfile::tempdir().unwrap();
        let space = Space::new(state.path(), "sp1").unwrap();
        let last = watch::LINES_KEPT as u64 + 2;
        logged(&space, 1..=last);
        let listed = items_of(&state).listed;
        logged(&space, 3..=last + 3);

        let cleaned = remove_listed(&state, &listed);

        assert!(cleaned.changed);
        assert_eq!(cleaned.log, 3);
        let kept = space.watch_log().read::<OfLog>().unwrap().records;
        assert_eq!(kept[0].at, 3);
    }

    #[test]
    fn clean_listed_keeps_a_line_that_became_old_since_and_is_as_old_as_a_listed_one() {
        let state = tempfile::tempdir().unwrap();
        let space = Space::new(state.path(), "sp1").unwrap();
        logged(&space, vec![5; watch::LINES_KEPT + 2]);
        let listed = items_of(&state).listed;
        logged(&space, vec![5; watch::LINES_KEPT + 3]);

        let cleaned = remove_listed(&state, &listed);

        let kept = space.watch_log().read::<OfLog>().unwrap().records;
        assert_eq!(cleaned.log, 2);
        assert_eq!(kept.len(), watch::LINES_KEPT + 1);
    }

    /// Writes the watcher's log of `space` as lines of one event, so they share a time.
    fn logged_at_once(space: &Space, names: impl IntoIterator<Item = usize>) {
        let lines: String = names
            .into_iter()
            .map(|name| format!("{{\"at\":5,\"text\":\"line {name}\"}}\n"))
            .collect();
        fs::create_dir_all(space.dir()).unwrap();
        fs::write(space.watch_log().path(), lines).unwrap();
    }

    #[test]
    fn clean_listed_removes_nothing_when_another_removal_took_the_listed_old_line() {
        let state = tempfile::tempdir().unwrap();
        let space = Space::new(state.path(), "sp1").unwrap();
        logged_at_once(&space, 0..=watch::LINES_KEPT);
        let listed = items_of(&state).listed;
        // Line 0 was listed. It went, and a new line made line 1 old, which wasn't listed.
        logged_at_once(&space, 1..=watch::LINES_KEPT + 1);

        let cleaned = remove_listed(&state, &listed);

        let kept = space.watch_log().read::<OfLog>().unwrap().records;
        assert_eq!(kept.len(), watch::LINES_KEPT + 1);
        assert!(cleaned.changed);
    }

    #[test]
    fn clean_ties_no_failure_to_a_line_as_old_as_one_the_failed_removal_was_to_take() {
        let state = tempfile::tempdir().unwrap();
        let space = Space::new(state.path(), "sp1").unwrap();
        logged_at_once(&space, 0..watch::LINES_KEPT + 2);
        // A folder where a brief would be can't be removed as a file.
        fs::create_dir_all(space.brief("old")).unwrap();
        clean(&hc(), state.path(), Some("sp1"), true, NOW).unwrap_err();
        fs::remove_dir(space.brief("old")).unwrap();

        let both_left = failed_of(&state);
        logged_at_once(&space, 1..watch::LINES_KEPT + 3);
        let one_left = failed_of(&state);
        logged_at_once(&space, 2..watch::LINES_KEPT + 4);
        let none_left = failed_of(&state);

        assert!(both_left.is_some());
        assert!(one_left.is_some());
        assert_eq!(none_left, None);
    }

    #[test]
    fn to_text_says_nothing_was_removed_when_the_list_changed() {
        let (state, _space) = space();

        let text = remove_listed(&state, "0-0-0").to_text();

        assert!(
            text.starts_with(
                "space sp1: something changed since you listed it, so nothing was removed. \
                 `heelr clean --yes` removes\n  2 runs that are over: old, older"
            ),
            "{text}"
        );
    }

    #[test]
    fn clean_lists_no_run_for_the_drovers_end_and_keeps_its_news() {
        let (state, space) = space();
        let ended = News::drover_ended(1, "t1", "exited with code 0".to_string());
        space.news().append(&ended).unwrap();

        let cleaned = clean(&hc(), state.path(), Some("sp1"), true, NOW).unwrap();

        assert_eq!(cleaned.runs, ["old", "older"]);
        assert_eq!(cleaned.news, 2);
        let kept = space.news().read::<News>().unwrap().records;
        assert_eq!(kept.last(), Some(&ended));
        assert_eq!(runs_of(&space.news()), ["live"]);
    }

    #[test]
    fn clean_removes_what_the_runs_that_are_over_left_and_keeps_the_live_runs() {
        let (state, space) = space();

        let cleaned = clean(&hc(), state.path(), Some("sp1"), true, NOW).unwrap();

        assert!(cleaned.removed);
        assert_eq!(cleaned.runs, ["old", "older"]);
        assert_eq!(runs_of(&space.news()), ["live"]);
        assert_eq!(runs_of(&space.progress()), ["live", "live"]);
        assert_eq!(runs_of(&space.sessions()), ["live"]);
        assert_eq!(names(&space.briefs()).unwrap(), ["live.md"]);
    }

    #[test]
    fn clean_leaves_the_learnings_of_the_runs_that_are_over_alone() {
        let (state, space) = space();
        let learned = Learning {
            id: "L1".to_string(),
            at: 5,
            role: Some(Role::Worker),
            run: Some("old".to_string()),
            review: None,
            round: None,
            reviewer: None,
            address: Some("t9".to_string()),
            session: None,
            folder: PathBuf::from("/work"),
            about: None,
            happened: "the brief named a file that isn't there".to_string(),
            helped: "a brief that names the folder".to_string(),
        };
        space.learnings().append(&learned).unwrap();

        let cleaned = clean(&hc(), state.path(), Some("sp1"), true, NOW).unwrap();

        assert_eq!(cleaned.runs, ["old", "older"]);
        let kept = space.learnings().read::<Learning>().unwrap().records;
        assert_eq!(kept, [learned]);
    }

    #[test]
    fn forget_runs_leaves_the_lines_of_a_run_it_was_not_given() {
        let (_state, space) = space();
        left(&space, "started-since", Kind::WorkingAgain, 7);

        forget_runs(&space, &["old".to_string(), "older".to_string()], &[], NOW).unwrap();

        assert_eq!(runs_of(&space.news()), ["live", "started-since"]);
        assert_eq!(
            runs_of(&space.progress()),
            ["live", "live", "started-since", "started-since"]
        );
        assert_eq!(runs_of(&space.sessions()), ["live", "started-since"]);
    }

    #[test]
    fn forget_runs_keeps_what_a_run_started_again_wrote_since_the_sweep_began() {
        let (_state, space) = space();
        left(&space, "old", Kind::WorkingAgain, NOW);

        let runs = ["old".to_string(), "older".to_string()];

        forget_runs(&space, &runs, &runs, NOW).unwrap();

        assert_eq!(names(&space.briefs()).unwrap(), ["live.md", "old.md"]);
        assert_eq!(runs_of(&space.news()), ["live", "old"]);
        assert_eq!(runs_of(&space.progress()), ["live", "live", "old", "old"]);
        assert_eq!(runs_of(&space.sessions()), ["live", "old"]);
    }

    #[test]
    fn clean_finds_nothing_once_it_has_removed_everything() {
        let (state, _space) = space();
        clean(&hc(), state.path(), Some("sp1"), true, NOW).unwrap();

        let again = clean(&hc(), state.path(), Some("sp1"), true, NOW).unwrap();

        assert!(again.is_empty(), "{again:?}");
        assert_eq!(
            (again.news, again.progress, again.sessions, again.briefs),
            (0, 0, 0, 0)
        );
    }

    #[test]
    fn clean_keeps_a_run_that_waits_on_the_engineer() {
        let (state, space) = space();
        // A run that failed in the last day is still in the inbox.
        left(&space, "failed", Kind::Failed, NOW - 1);

        let cleaned = clean(&hc(), state.path(), Some("sp1"), true, NOW).unwrap();

        assert_eq!(cleaned.runs, ["old", "older"]);
        assert_eq!(runs_of(&space.news()), ["live", "failed"]);
        assert!(space.brief("failed").exists());
    }

    #[test]
    fn clean_keeps_a_run_whose_worker_a_submission_waits_for() {
        let (state, space) = space();
        waiting::keep(
            &space,
            &Waiting {
                worktree: "old".to_string(),
                root: PathBuf::from("/work/old"),
                submission: "S1".to_string(),
                round: 1,
                run: "old".to_string(),
                pointer: "read it".to_string(),
                at: 7,
            },
        )
        .unwrap();

        let cleaned = clean(&hc(), state.path(), Some("sp1"), true, NOW).unwrap();

        assert_eq!(cleaned.runs, ["older"]);
        assert_eq!(runs_of(&space.news()), ["old", "live"]);
    }

    #[test]
    fn clean_keeps_a_run_the_engineer_has_something_to_submit_to() {
        let (state, repo, space) = crate::reviewer::fixture::reviewed();
        left(&space, "old", Kind::Approved, 5);
        left(&space, "older", Kind::Approved, 4);
        crate::fixes::fixture::deliver(&space, "old", repo.path(), 6);
        let said = crate::comments::Said {
            body: "name this".to_string(),
            ..crate::comments::Said::default()
        };
        crate::comments::add(&space, repo.path(), said, 7).unwrap();

        let cleaned = clean(&hc(), state.path(), Some("sp1"), true, NOW).unwrap();

        assert_eq!(cleaned.runs, ["older"]);
        assert_eq!(runs_of(&space.news()), ["old"]);
        assert!(space.brief("old").exists());
    }

    #[test]
    fn clean_removes_a_brief_that_no_log_names_a_run_for() {
        let (state, space) = space();
        fs::write(space.brief("never-started"), "do it").unwrap();
        fs::write(space.briefs().join("notes.txt"), "kept").unwrap();

        let cleaned = clean(&hc(), state.path(), Some("sp1"), true, NOW).unwrap();

        assert_eq!(cleaned.runs, ["never-started", "old", "older"]);
        assert_eq!(cleaned.briefs, 3);
        assert_eq!(names(&space.briefs()).unwrap(), ["live.md", "notes.txt"]);
    }

    #[test]
    fn clean_removes_the_review_of_a_worktree_that_is_gone_with_its_rounds_refs() {
        let (state, space) = space();
        let repository = repository();
        let head = head_of(repository.path());
        let gone = repository.path().join("gone");
        let round = reviewed(&space, repository.path(), &gone, "gone", &head);
        let here = reviewed(&space, repository.path(), repository.path(), "here", &head);

        let listed = clean(&hc(), state.path(), Some("sp1"), false, NOW).unwrap();
        let kept_files = names(&space.reviews()).unwrap();
        let cleaned = clean(&hc(), state.path(), Some("sp1"), true, NOW).unwrap();

        assert_eq!(listed.reviews, ["gone"]);
        assert_eq!(listed.refs, 1);
        assert_eq!(kept_files.len(), 10, "{kept_files:?}");
        assert_eq!(cleaned.reviews, ["gone"]);
        assert_eq!(cleaned.refs, 1);
        assert_eq!(
            names(&space.reviews()).unwrap(),
            [
                "here.ask-C1.md",
                "here.jsonl",
                "here.round-1.standards.md",
                "here.submission-S1.md",
                "here.threads.jsonl",
            ]
        );
        assert_eq!(
            git::commit(repository.path(), &round.reference).unwrap(),
            None
        );
        assert_eq!(
            git::commit(repository.path(), &here.reference).unwrap(),
            Some(head)
        );
    }

    /// Records a session of `role` in `space`, of the review of `review` when it's given.
    fn session_of(space: &Space, role: Role, review: Option<&str>, at: u64) {
        space
            .sessions()
            .append(&Session {
                role,
                run: None,
                review: review.map(str::to_string),
                round: review.map(|_| 1),
                address: Some("t5".to_string()),
                agent: Some(AGENT.to_string()),
                session: "7d3b605e-2c8f-4a41-9d38-7c1e0b9f6a52".to_string(),
                folder: PathBuf::from("/work"),
                at,
            })
            .unwrap();
    }

    #[test]
    fn clean_removes_the_sessions_of_a_gone_reviews_reviewers_and_verifier() {
        let (state, space) = space();
        let repository = repository();
        let head = head_of(repository.path());
        let gone = repository.path().join("gone");
        reviewed(&space, repository.path(), &gone, "gone", &head);
        reviewed(&space, repository.path(), repository.path(), "here", &head);
        session_of(&space, Role::Drover, None, 2);
        session_of(&space, Role::Reviewer, Some("gone"), 3);
        session_of(&space, Role::Verifier, Some("gone"), 3);
        session_of(&space, Role::Reviewer, Some("here"), 3);

        let listed = clean(&hc(), state.path(), Some("sp1"), false, NOW).unwrap();
        clean(&hc(), state.path(), Some("sp1"), true, NOW).unwrap();

        let left: Vec<(Role, Option<String>)> = space
            .sessions()
            .read::<Session>()
            .unwrap()
            .records
            .into_iter()
            .map(|line| (line.role, line.review))
            .collect();
        assert_eq!(listed.review_sessions, 2);
        assert_eq!(
            left,
            [
                (Role::Worker, None),
                (Role::Drover, None),
                (Role::Reviewer, Some("here".to_string())),
            ]
        );
    }

    #[test]
    fn clean_leaves_a_ref_that_names_another_commit_than_its_round_froze() {
        let (state, space) = space();
        let repository = repository();
        let first = head_of(repository.path());
        fs::write(repository.path().join("more.txt"), "more\n").unwrap();
        git_run(repository.path(), &["add", "more.txt"]);
        git_run(
            repository.path(),
            &["commit", "--quiet", "--message", "second"],
        );
        let gone = repository.path().join("gone");
        let round = reviewed(&space, repository.path(), &gone, "gone", &first);
        // A later worktree of the same name opened its own round 1.
        git::name(
            repository.path(),
            &round.reference,
            &head_of(repository.path()),
        )
        .unwrap();

        let cleaned = clean(&hc(), state.path(), Some("sp1"), true, NOW).unwrap();

        assert_eq!(cleaned.reviews, ["gone"]);
        assert_eq!(cleaned.refs, 0);
        assert_eq!(
            git::commit(repository.path(), &round.reference).unwrap(),
            Some(head_of(repository.path()))
        );
        assert_eq!(names(&space.reviews()).unwrap(), Vec::<String>::new());
    }

    #[test]
    fn clean_removes_a_gone_review_whose_folder_was_in_no_repository() {
        let (state, space) = space();
        let repository = repository();
        let head = head_of(repository.path());
        let elsewhere = tempfile::tempdir().unwrap();
        let gone = elsewhere.path().join("gone");
        let round = reviewed(&space, repository.path(), &gone, "gone", &head);

        let cleaned = clean(&hc(), state.path(), Some("sp1"), true, NOW).unwrap();

        assert_eq!(cleaned.reviews, ["gone"]);
        assert_eq!(cleaned.refs, 0);
        assert_eq!(names(&space.reviews()).unwrap(), Vec::<String>::new());
        assert_eq!(
            git::commit(repository.path(), &round.reference).unwrap(),
            Some(head)
        );
    }

    /// Makes the brief of `run` as old as `at`.
    fn brief_written(space: &Space, run: &str, at: u64) {
        let brief = fs::File::options()
            .write(true)
            .open(space.brief(run))
            .unwrap();
        brief
            .set_modified(UNIX_EPOCH + std::time::Duration::from_millis(at))
            .unwrap();
    }

    /// The space of [`space`], with each brief as old as its run's news.
    fn aged_space() -> (TempDir, Space) {
        let (state, space) = space();
        for (run, at) in [("old", 5), ("live", 6), ("older", 4)] {
            brief_written(&space, run, at);
        }
        (state, space)
    }

    #[test]
    fn clean_hidden_removes_what_is_older_than_its_days_without_being_told_twice() {
        let (state, space) = aged_space();

        let cleaned = clean_hidden(&hc(), state.path(), "sp1", 7, NOW).unwrap();

        assert!(cleaned.removed);
        assert_eq!(cleaned.runs, ["old", "older"]);
        assert_eq!(runs_of(&space.news()), ["live"]);
        assert_eq!(names(&space.briefs()).unwrap(), ["live.md"]);
    }

    #[test]
    fn clean_hidden_keeps_a_run_with_news_as_new_as_its_days() {
        let (state, space) = aged_space();
        let since = NOW - 7 * DAY;
        left(&space, "shown", Kind::Approved, since);
        brief_written(&space, "shown", 1);
        left(&space, "hidden", Kind::Approved, since - 1);
        brief_written(&space, "hidden", 1);

        let cleaned = clean_hidden(&hc(), state.path(), "sp1", 7, NOW).unwrap();

        assert_eq!(cleaned.runs, ["hidden", "old", "older"]);
        assert_eq!(runs_of(&space.news()), ["live", "shown"]);
        assert_eq!(runs_of(&space.progress()).len(), 4);
        assert_eq!(runs_of(&space.sessions()), ["live", "shown"]);
        assert!(space.brief("shown").exists());
    }

    #[test]
    fn clean_hidden_keeps_every_line_of_a_run_whose_newest_is_new() {
        let (state, space) = aged_space();
        left(&space, "old", Kind::Approved, NOW - 1);

        let cleaned = clean_hidden(&hc(), state.path(), "sp1", 7, NOW).unwrap();

        assert_eq!(cleaned.runs, ["older"]);
        assert_eq!(runs_of(&space.news()), ["old", "live", "old"]);
    }

    #[test]
    fn clean_hidden_keeps_a_brief_written_within_its_days_that_no_log_names_a_run_for() {
        let (state, space) = aged_space();
        fs::write(space.brief("starting"), "do it").unwrap();
        brief_written(&space, "starting", NOW - 1);
        fs::write(space.brief("never-started"), "do it").unwrap();
        brief_written(&space, "never-started", 1);

        let cleaned = clean_hidden(&hc(), state.path(), "sp1", 7, NOW).unwrap();

        assert_eq!(cleaned.runs, ["never-started", "old", "older"]);
        assert_eq!(names(&space.briefs()).unwrap(), ["live.md", "starting.md"]);
    }

    #[test]
    fn clean_hidden_keeps_a_gone_review_with_a_round_as_new_as_its_days() {
        let (state, space) = aged_space();
        let repository = repository();
        let head = head_of(repository.path());
        let old = repository.path().join("old-work");
        let new = repository.path().join("new-work");
        reviewed(&space, repository.path(), &old, "old-work", &head);
        let mut round = reviewed(&space, repository.path(), &new, "new-work", &head);
        round.n = 2;
        round.at = NOW - 7 * DAY;
        round.reference = reference("sp1", "new-work", 2);
        space.review("new-work").append(&round).unwrap();

        let cleaned = clean_hidden(&hc(), state.path(), "sp1", 7, NOW).unwrap();

        assert_eq!(cleaned.reviews, ["old-work"]);
        assert!(space.reviews().join("new-work.jsonl").exists());
        assert!(!space.reviews().join("old-work.jsonl").exists());
    }

    /// Makes every file under `folder` as old as `at`.
    fn all_written(folder: &Path, at: u64) {
        for entry in fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                all_written(&path, at);
                continue;
            }
            let file = fs::File::options().write(true).open(&path).unwrap();
            file.set_modified(UNIX_EPOCH + std::time::Duration::from_millis(at))
                .unwrap();
        }
    }

    /// Gives the space `name` in `state` what a run left, with no terminal in `hc`.
    fn closed(state: &TempDir, name: &str) -> Space {
        let space = Space::new(state.path(), name).unwrap();
        left(&space, "done", Kind::Approved, 3);
        space
    }

    #[test]
    fn clean_lists_a_space_that_has_closed_and_removes_its_folder_when_told() {
        let (state, space) = space();
        let gone = closed(&state, "sp2");

        let listed = clean(&hc(), state.path(), Some("sp1"), false, NOW).unwrap();
        let kept = gone.dir().is_dir();
        let cleaned = clean(&hc(), state.path(), Some("sp1"), true, NOW).unwrap();

        assert_eq!(listed.closed, ["sp2"]);
        assert!(kept);
        assert_eq!(cleaned.closed, ["sp2"]);
        assert!(!gone.dir().exists());
        assert!(space.dir().is_dir());
        assert_eq!(runs_of(&space.news()), ["live"]);
    }

    #[test]
    fn clean_ends_the_watcher_a_closed_space_left_when_it_removes_the_space() {
        let (state, _space) = space();
        let gone = closed(&state, "sp2");
        let mut hc = hc();
        let watching = [(WATCHED_LABEL, "sp2"), (ROLE_LABEL, "watch")];
        hc.terminals.push(reporting("t7", "idle", None, &watching));

        let listed = clean(&hc, state.path(), Some("sp1"), false, NOW).unwrap();
        let before = hc.killed.borrow().clone();
        clean(&hc, state.path(), Some("sp1"), true, NOW).unwrap();

        assert_eq!(listed.closed, ["sp2"], "a watcher keeps no space open");
        assert_eq!(before, Vec::<String>::new());
        assert_eq!(*hc.killed.borrow(), ["t7"]);
        assert!(!gone.dir().exists());
    }

    #[test]
    fn clean_keeps_a_space_that_still_has_a_terminal_or_runs_a_demo() {
        let (state, _space) = space();
        let open = closed(&state, "sp2");
        let demo = closed(&state, "sp3");
        fs::write(demo.demo_pointer(), "{}").unwrap();
        fs::create_dir_all(state.path().join("spaces").join("not a space")).unwrap();
        fs::write(state.path().join("spaces").join("notes"), "kept").unwrap();
        let mut hc = hc();
        hc.terminals
            .push(reporting("t7", "idle", None, &[(SPACE_LABEL, "sp2")]));

        let cleaned = clean(&hc, state.path(), Some("sp1"), true, NOW).unwrap();

        assert_eq!(cleaned.closed, Vec::<String>::new());
        assert!(open.dir().is_dir());
        assert!(demo.dir().is_dir());
        assert!(state.path().join("spaces").join("not a space").is_dir());
        assert!(state.path().join("spaces").join("notes").is_file());
    }

    /// Records learning `id` in `space`.
    fn learned(space: &Space, id: &str) {
        space
            .learnings()
            .append(&serde_json::json!({
                "id": id, "at": 1, "folder": "/work", "happened": "h", "helped": "w",
            }))
            .unwrap();
    }

    #[test]
    fn clean_names_a_closed_spaces_unread_learnings_before_it_removes_the_folder() {
        let (state, _space) = space();
        let gone = closed(&state, "sp2");
        for id in ["L1", "L2", "L3"] {
            learned(&gone, id);
        }
        gone.reflections()
            .append(&reflect::Reflection {
                n: 1,
                at: 2,
                learnings: vec!["L1".to_string()],
            })
            .unwrap();
        fs::create_dir_all(gone.reflections_folder()).unwrap();
        fs::write(gone.reflection(1), "# Reflection 1").unwrap();
        closed(&state, "sp3");

        let listed = clean(&hc(), state.path(), Some("sp1"), false, NOW).unwrap();
        let kept = gone.dir().is_dir();
        let cleaned = clean(&hc(), state.path(), Some("sp1"), true, NOW).unwrap();

        let named = [Learnings {
            space: "sp2".to_string(),
            unread: vec!["L2".to_string(), "L3".to_string()],
            reflections: vec![gone.reflection(1)],
        }];
        assert_eq!(listed.learnings, named);
        assert!(kept);
        assert_eq!(cleaned.learnings, named);
        assert_eq!(cleaned.closed, ["sp2", "sp3"]);
        assert!(!gone.dir().exists());
    }

    /// Records in `space` a reflection that covered learning `L1`, with its file.
    fn reflected(space: &Space) {
        learned(space, "L1");
        space
            .reflections()
            .append(&reflect::Reflection {
                n: 1,
                at: 2,
                learnings: vec!["L1".to_string()],
            })
            .unwrap();
        fs::create_dir_all(space.reflections_folder()).unwrap();
        fs::write(space.reflection(1), "# Reflection 1").unwrap();
    }

    #[test]
    fn clean_hidden_leaves_a_closed_space_with_unread_learnings_alone_whatever_its_age() {
        let (state, _space) = aged_space();
        let since = NOW - 7 * DAY;
        let unread = closed(&state, "sp2");
        learned(&unread, "L1");
        all_written(unread.dir(), since - 1);
        let plain = closed(&state, "sp3");
        all_written(plain.dir(), since - 1);

        let cleaned = clean_hidden(&hc(), state.path(), "sp1", 7, NOW).unwrap();

        assert_eq!(cleaned.closed, ["sp3"]);
        assert_eq!(cleaned.learnings, []);
        assert!(unread.dir().is_dir());
        assert!(!plain.dir().exists());
    }

    #[test]
    fn clean_hidden_removes_a_closed_space_whose_reflection_covers_every_learning_once_hidden() {
        let (state, _space) = aged_space();
        let since = NOW - 7 * DAY;
        let old = closed(&state, "sp2");
        reflected(&old);
        all_written(old.dir(), since - 1);
        let new = closed(&state, "sp3");
        reflected(&new);
        all_written(new.dir(), since - 1);
        all_written(&new.reflections_folder(), since);

        let cleaned = clean_hidden(&hc(), state.path(), "sp1", 7, NOW).unwrap();

        assert_eq!(cleaned.closed, ["sp2"]);
        assert_eq!(
            cleaned.learnings,
            [Learnings {
                space: "sp2".to_string(),
                unread: vec![],
                reflections: vec![old.reflection(1)],
            }]
        );
        assert!(!old.dir().exists());
        assert!(new.reflection(1).is_file());
    }

    #[test]
    fn clean_names_a_closed_spaces_reflections_before_it_removes_the_folder() {
        let (state, _space) = space();
        let gone = closed(&state, "sp2");
        reflected(&gone);

        let listed = clean(&hc(), state.path(), Some("sp1"), false, NOW).unwrap();

        assert_eq!(
            listed.learnings,
            [Learnings {
                space: "sp2".to_string(),
                unread: vec![],
                reflections: vec![gone.reflection(1)],
            }]
        );
    }

    #[test]
    fn clean_removes_the_refs_of_a_closed_spaces_rounds() {
        let (state, _space) = space();
        let gone = closed(&state, "sp2");
        let repository = repository();
        let head = head_of(repository.path());
        let round = reviewed(&gone, repository.path(), repository.path(), "work", &head);

        clean(&hc(), state.path(), Some("sp1"), true, NOW).unwrap();

        assert_eq!(
            git::commit(repository.path(), &round.reference).unwrap(),
            None
        );
        assert!(!gone.dir().exists());
    }

    #[test]
    fn clean_hidden_removes_a_closed_space_only_once_its_newest_file_is_older_than_its_days() {
        let (state, _space) = aged_space();
        let since = NOW - 7 * DAY;
        let hidden = closed(&state, "sp2");
        all_written(hidden.dir(), since - 1);
        let shown = closed(&state, "sp3");
        all_written(shown.dir(), 1);
        brief_written(&shown, "done", since);

        let cleaned = clean_hidden(&hc(), state.path(), "sp1", 7, NOW).unwrap();

        assert_eq!(cleaned.closed, ["sp2"]);
        assert!(!hidden.dir().exists());
        assert!(shown.dir().is_dir());
    }

    #[test]
    fn clean_lists_the_old_lines_of_the_watchers_log_and_removes_them_when_told() {
        let state = tempfile::tempdir().unwrap();
        let space = Space::new(state.path(), "sp1").unwrap();
        let last = watch::LINES_KEPT as u64 + 3;
        logged(&space, 1..=last);
        let lines = || space.watch_log().read::<OfLog>().unwrap().records.len();

        let listed = clean(&hc(), state.path(), Some("sp1"), false, NOW).unwrap();
        let untouched = lines();
        let cleaned = clean(&hc(), state.path(), Some("sp1"), true, NOW).unwrap();
        let again = clean(&hc(), state.path(), Some("sp1"), true, NOW).unwrap();

        assert_eq!(listed.log, 3);
        assert!(!listed.is_empty());
        assert!(!listed.left_by_others());
        assert_eq!(untouched, watch::LINES_KEPT + 3);
        assert_eq!(cleaned.log, 3);
        assert_eq!(lines(), watch::LINES_KEPT);
        assert!(again.is_empty(), "{again:?}");
    }

    #[test]
    fn clean_hidden_keeps_a_line_of_the_watchers_log_from_its_days() {
        let state = tempfile::tempdir().unwrap();
        let space = Space::new(state.path(), "sp1").unwrap();
        let since = NOW - 7 * DAY;
        let newer = (0..watch::LINES_KEPT as u64).map(|n| NOW + n);
        logged(
            &space,
            [since - 2, since - 1, since].into_iter().chain(newer),
        );

        let cleaned = clean_hidden(&hc(), state.path(), "sp1", 7, NOW).unwrap();

        let kept = space.watch_log().read::<OfLog>().unwrap().records;
        assert_eq!(cleaned.log, 2);
        assert_eq!(kept.len(), watch::LINES_KEPT + 1);
        assert_eq!(kept[0].at, since);
    }

    #[test]
    fn clean_removes_a_closed_spaces_watcher_log() {
        let (state, _space) = space();
        let gone = closed(&state, "sp2");
        logged(&gone, [1, 2]);

        clean(&hc(), state.path(), Some("sp1"), true, NOW).unwrap();

        assert!(!gone.watch_log().path().exists());
        assert!(!gone.dir().exists());
    }

    #[test]
    fn to_text_counts_the_old_lines_of_the_watchers_log() {
        let state = tempfile::tempdir().unwrap();
        let space = Space::new(state.path(), "sp1").unwrap();
        logged(&space, 1..=watch::LINES_KEPT as u64 + 1);

        let listed = clean(&hc(), state.path(), Some("sp1"), false, NOW).unwrap();
        logged(&space, 1..=watch::LINES_KEPT as u64 + 2);
        let cleaned = clean(&hc(), state.path(), Some("sp1"), true, NOW).unwrap();

        assert_eq!(
            listed.to_text(),
            "space sp1: `heelr clean --yes` removes\n  \
             1 line of the watcher's log, which keeps its newest 500"
        );
        assert_eq!(
            cleaned.to_text(),
            "space sp1: removed\n  2 lines of the watcher's log, which keeps its newest 500"
        );
    }

    #[test]
    fn to_text_names_the_space_by_its_name_and_its_id() {
        let state = tempfile::tempdir().unwrap();
        Space::new(state.path(), "sp1").unwrap();
        let mut hc = hc();
        hc.terminals[0]
            .labels
            .insert(WHERE_LABEL.to_string(), "Heelr / live".to_string());

        let none = clean(&hc, state.path(), Some("sp1"), false, NOW).unwrap();

        assert_eq!(none.to_text(), "nothing to clean up in space Heelr (sp1)");
    }

    #[test]
    fn to_text_names_the_spaces_that_have_closed() {
        let state = tempfile::tempdir().unwrap();
        Space::new(state.path(), "sp1").unwrap();
        closed(&state, "sp2");
        closed(&state, "sp3");

        let listed = clean(&hc(), state.path(), Some("sp1"), false, NOW).unwrap();
        let cleaned = clean(&hc(), state.path(), Some("sp1"), true, NOW).unwrap();
        let none = clean(&hc(), state.path(), Some("sp1"), true, NOW).unwrap();

        assert_eq!(
            listed.to_text(),
            "space sp1: `heelr clean --yes` removes\n  \
             everything left by 2 spaces that have closed: sp2, sp3"
        );
        assert_eq!(
            cleaned.to_text(),
            "space sp1: removed\n  everything left by 2 spaces that have closed: sp2, sp3"
        );
        assert_eq!(none.to_text(), "nothing to clean up in space sp1");
    }

    #[test]
    fn to_text_names_a_closed_spaces_unread_learnings() {
        let state = tempfile::tempdir().unwrap();
        Space::new(state.path(), "sp1").unwrap();
        let gone = closed(&state, "sp2");
        learned(&gone, "L1");

        let listed = clean(&hc(), state.path(), Some("sp1"), false, NOW).unwrap();

        assert_eq!(
            listed.to_text(),
            "space sp1: `heelr clean --yes` removes\n  \
             everything left by 1 space that has closed: sp2\n    \
             space sp2 has 1 learning no reflection has read: L1. \
             `heelr reflect --space sp2` writes them to a file in the space, so read it before `heelr clean --yes`"
        );
    }

    #[test]
    fn to_text_names_a_closed_spaces_reflections() {
        let state = tempfile::tempdir().unwrap();
        Space::new(state.path(), "sp1").unwrap();
        let gone = closed(&state, "sp2");
        reflected(&gone);

        let listed = clean(&hc(), state.path(), Some("sp1"), false, NOW).unwrap();

        assert_eq!(
            listed.to_text(),
            format!(
                "space sp1: `heelr clean --yes` removes\n  \
                 everything left by 1 space that has closed: sp2\n    \
                 space sp2 has 1 reflection, which goes with it: {}",
                gone.reflection(1).display()
            )
        );
    }

    #[test]
    fn of_review_takes_a_reviews_own_files_and_no_other_reviews() {
        let own = [
            "fix.jsonl",
            "fix.threads.jsonl",
            "fix.round-2.fixes.md",
            "fix.submission-S1.md",
            "fix.ask-C1.md",
            "fix.follow-up-C1.md",
        ];
        let others = [
            "fix-anchors.jsonl",
            "fix.other",
            "fixes.jsonl",
            "a-fix.jsonl",
        ];

        let taken: Vec<_> = own.iter().filter(|name| of_review(name, "fix")).collect();
        let refused: Vec<_> = others
            .iter()
            .filter(|name| of_review(name, "fix"))
            .collect();

        assert_eq!(taken.len(), own.len(), "{taken:?}");
        assert_eq!(refused, Vec::<&&str>::new());
    }

    #[test]
    fn to_text_says_what_would_go_and_how_to_remove_it() {
        let (state, space) = space();
        let repository = repository();
        let gone = repository.path().join("gone");
        reviewed(
            &space,
            repository.path(),
            &gone,
            "gone",
            &head_of(repository.path()),
        );

        let listed = clean(&hc(), state.path(), Some("sp1"), false, NOW).unwrap();
        let cleaned = clean(&hc(), state.path(), Some("sp1"), true, NOW).unwrap();

        assert_eq!(
            listed.to_text(),
            "space sp1: `heelr clean --yes` removes\n  \
             2 runs that are over: old, older\n    \
             2 pieces of news, 4 lines of progress, 2 sessions, 2 briefs\n  \
             1 review of a worktree that's gone: gone\n    \
             1 round's ref, 0 sessions"
        );
        assert!(cleaned.to_text().starts_with("space sp1: removed\n"));
    }

    #[test]
    fn to_text_counts_one_of_each_in_the_singular_and_says_when_nothing_is_left() {
        let state = tempfile::tempdir().unwrap();
        let space = Space::new(state.path(), "sp1").unwrap();
        space
            .news()
            .append(&News {
                at: 1,
                kind: Kind::Ready,
                run: "old".to_string(),
                address: "t9".to_string(),
                detail: None,
            })
            .unwrap();

        let one = clean(&hc(), state.path(), Some("sp1"), true, NOW).unwrap();
        let none = clean(&hc(), state.path(), Some("sp1"), true, NOW).unwrap();

        assert_eq!(
            one.to_text(),
            "space sp1: removed\n  1 run that is over: old\n    \
             1 piece of news, 0 lines of progress, 0 sessions, 0 briefs"
        );
        assert_eq!(none.to_text(), "nothing to clean up in space sp1");
    }

    /// A space with the run `live`, and the run `finished`, which `heelr run done` ended at
    /// `at`.
    fn done_at(at: u64) -> (TempDir, Space) {
        let state = tempfile::tempdir().unwrap();
        let space = Space::new(state.path(), "sp1").unwrap();
        left(&space, "live", Kind::WorkingAgain, 6);
        left(&space, "finished", Kind::Ready, at - 1);
        space
            .news()
            .append(&News {
                at,
                kind: Kind::Done,
                run: "finished".to_string(),
                address: "t9".to_string(),
                detail: None,
            })
            .unwrap();
        (state, space)
    }

    #[test]
    fn clean_keeps_the_done_news_of_a_run_done_less_than_an_hour_ago() {
        let (state, space) = done_at(NOW - 1);

        let cleaned = clean(&hc(), state.path(), Some("sp1"), true, NOW).unwrap();

        assert_eq!(cleaned.runs, [] as [&str; 0]);
        assert_eq!(cleaned.done, ["finished"]);
        let news = space.news().read::<News>().unwrap().records;
        let last = news.iter().rfind(|told| told.run == "finished");
        assert_eq!(last.map(|told| told.kind), Some(Kind::Done));
    }

    #[test]
    fn clean_removes_a_done_run_once_its_done_news_is_an_hour_old() {
        let (state, space) = done_at(NOW - DONE_KEPT_MS);

        let cleaned = clean(&hc(), state.path(), Some("sp1"), true, NOW).unwrap();

        assert_eq!(cleaned.runs, ["finished"]);
        assert_eq!(cleaned.done, [] as [&str; 0]);
        assert_eq!(runs_of(&space.news()), ["live"]);
    }

    #[test]
    fn clean_hidden_keeps_a_run_done_less_than_an_hour_ago_whatever_its_days() {
        let (state, space) = done_at(NOW);

        let cleaned = clean_hidden(&hc(), state.path(), "sp1", 0, NOW).unwrap();

        assert_eq!(cleaned.done, ["finished"]);
        assert_eq!(runs_of(&space.news()), ["live", "finished", "finished"]);
    }

    #[test]
    fn clean_hidden_removes_a_done_run_once_its_news_is_older_than_its_days() {
        let (state, space) = done_at(NOW - DAY - 1);
        brief_written(&space, "finished", NOW - DAY - 1);

        let cleaned = clean_hidden(&hc(), state.path(), "sp1", 1, NOW).unwrap();

        assert_eq!(cleaned.runs, ["finished"]);
        assert_eq!(runs_of(&space.news()), ["live"]);
    }

    #[test]
    fn lately_done_leaves_a_run_whose_newest_news_is_not_done() {
        let told = |at, kind| News {
            at,
            kind,
            run: "reused".to_string(),
            address: "t9".to_string(),
            detail: None,
        };
        let news = [told(NOW - 2, Kind::Done), told(NOW - 1, Kind::Failed)];

        let done = lately_done(&news, NOW);

        assert_eq!(done, BTreeSet::new());
    }

    #[test]
    fn leftovers_leaves_out_a_run_done_less_than_an_hour_ago() {
        let (_state, space) = done_at(NOW);
        let news = space.news().read::<News>().unwrap().records;

        let count = leftovers(&space, &kept(&[], &[], &[], &news, NOW)).unwrap();

        // `live` has no terminal here, so it's the one leftover.
        assert_eq!(count, 1);
    }

    #[test]
    fn to_text_says_which_done_runs_stay_and_why() {
        let (state, _space) = done_at(NOW);
        let (others, _other) = done_at(NOW);
        let other = Space::new(others.path(), "sp1").unwrap();
        left(&other, "merged", Kind::Done, NOW);

        let one = clean(&hc(), state.path(), Some("sp1"), true, NOW).unwrap();
        let two = clean(&hc(), others.path(), Some("sp1"), true, NOW).unwrap();

        assert_eq!(
            one.to_text(),
            "nothing to clean up in space sp1\n  \
             1 run that is done stays an hour after `heelr run done`, \
             so the `heelr` panel can close its review tab: finished"
        );
        assert_eq!(
            two.to_text(),
            "nothing to clean up in space sp1\n  \
             2 runs that are done stay an hour after `heelr run done`, \
             so the `heelr` panel can close their review tabs: finished, merged"
        );
    }

    #[test]
    fn to_text_ends_with_the_done_runs_that_stay_after_what_goes() {
        let (state, space) = done_at(NOW);
        left(&space, "old", Kind::Ready, 5);

        let cleaned = clean(&hc(), state.path(), Some("sp1"), false, NOW).unwrap();

        assert_eq!(
            cleaned.to_text(),
            "space sp1: `heelr clean --yes` removes\n  \
             1 run that is over: old\n    \
             1 piece of news, 2 lines of progress, 1 session, 1 brief\n  \
             1 run that is done stays an hour after `heelr run done`, \
             so the `heelr` panel can close its review tab: finished"
        );
    }
}
