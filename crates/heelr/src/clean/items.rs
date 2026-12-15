//! What `heelr clean` would remove, item by item, for a person to read before it goes: each
//! run with its own lines, each review with its rounds, each space that has closed, and the
//! old lines of the watcher's log. [`Items::listed`] stands for all of it, so a removal can
//! refuse when something changed since it was shown.

use std::collections::BTreeSet;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use serde::Serialize;

use super::of_review;
use crate::error::Error;
use crate::hc::Role;
use crate::reflect;
use crate::review::Round;
use crate::run::Progress;
use crate::session::Session;
use crate::space_state::RoundState;
use crate::space_state::raw::{self, EntryKind};
use crate::state::Space;
use crate::status::Told;
use crate::watch::{self, Logged, News};

/// The most of the watcher's log a list carries, in bytes of JSON. The app keeps 8 MiB of
/// what a program prints, and a watcher that runs with `--debug` can write more than that.
const MOST_LOG_BYTES: usize = 1024 * 1024;

/// Everything `heelr clean --yes` would remove, with what a person reads to decide.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(rename = "CleanItems"))]
pub struct Items {
    /// What `--listed` takes, so that `--yes` removes only what's here. It's made from
    /// everything below, so it changes when any of it does.
    pub listed: String,
    pub runs: Vec<RunLeft>,
    pub reviews: Vec<ReviewLeft>,
    pub closed: Vec<SpaceLeft>,
    /// The lines of the watcher's log that would go, the newest first, up to 1 MiB of them.
    /// The `log` beside the items counts them all.
    pub log: Vec<Logged>,
}

/// A run that's over, and what it left.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(rename = "CleanRun"))]
pub struct RunLeft {
    pub run: String,
    /// Its news, the newest first.
    pub news: Vec<Told>,
    /// What its worker reported, the newest first.
    pub progress: Vec<Progress>,
    /// The agent sessions its worker had, the newest first.
    pub sessions: Vec<SessionLeft>,
    /// The brief it started with. `None` when it has none.
    pub brief: Option<FileLeft>,
}

/// A review whose worktree is gone, and what it left.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(rename = "CleanReview"))]
pub struct ReviewLeft {
    /// The name it goes by: the worktree's folder name.
    pub worktree: String,
    /// The folder the worktree was in.
    pub root: PathBuf,
    /// Its rounds, the oldest first.
    pub rounds: Vec<RoundState>,
    /// How many of those rounds still have a ref in a repository.
    pub refs: usize,
    /// The agent sessions its reviewers and verifiers had, the newest first.
    pub sessions: Vec<SessionLeft>,
    /// Its rounds, threads, briefs, submissions, and questions, as files.
    pub files: Vec<FileLeft>,
}

/// A space that has closed. Its whole state folder goes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(rename = "CleanSpace"))]
pub struct SpaceLeft {
    pub space: String,
    /// The name the space had when its watcher last started. `None` when the watcher's log
    /// doesn't say.
    pub name: Option<String>,
    /// The folder its drover last started in. `None` when no drover was recorded.
    pub folder: Option<PathBuf>,
    /// The learnings no reflection has read, the oldest first.
    pub unread: Vec<LearningLeft>,
    /// The reflections `heelr reflect` wrote, as paths in `files`, the first first.
    pub reflections: Vec<String>,
    /// The files it holds. The watcher's heartbeat and the locks hold nothing to read, so
    /// they aren't here.
    pub files: Vec<FileLeft>,
}

/// An agent session a terminal recorded.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(rename = "CleanSession"))]
pub struct SessionLeft {
    /// When it started or was taken up again, in milliseconds since the Unix epoch.
    pub at: u64,
    pub role: Role,
    /// The round of the review it was started for. `None` for a worker.
    pub round: Option<u32>,
    pub agent: Option<String>,
    pub session: String,
}

/// A learning no reflection has read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(rename = "CleanLearning"))]
pub struct LearningLeft {
    pub id: String,
    /// When it was recorded, in milliseconds since the Unix epoch.
    pub at: u64,
    pub run: Option<String>,
    pub happened: String,
    pub helped: String,
}

/// A file in a space's state folder.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(rename = "CleanFile"))]
pub struct FileLeft {
    /// The path `heelr state --file` takes for it, with `/` between its parts.
    pub path: String,
    /// Its size in bytes.
    pub size: u64,
    /// When it was last written, in milliseconds since the Unix epoch.
    pub written: u64,
}

/// The old lines of the watcher's log that were listed: how many, and when the newest was
/// written. The log grows while the list is open, so a line it made old since isn't one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct OldLines {
    pub count: usize,
    pub newest: u64,
}

impl Items {
    /// The items of `space` for the `runs` that are over, the reviews in `gone` with how
    /// many refs each still has, and the spaces that have `closed`.
    pub(super) fn of(
        space: &Space,
        runs: &BTreeSet<String>,
        gone: &[(String, Vec<Round>)],
        refs: &[usize],
        closed: &[(&str, &Space)],
    ) -> Result<Self, Error> {
        let files = files(space)?;
        let sessions = space.sessions().read::<Session>()?.records;
        let mut items = Self {
            listed: String::new(),
            runs: runs_left(space, runs, &sessions, &files)?,
            reviews: gone
                .iter()
                .zip(refs)
                .map(|((worktree, rounds), &refs)| ReviewLeft {
                    worktree: worktree.clone(),
                    root: rounds
                        .first()
                        .map(|round| round.root.clone())
                        .unwrap_or_default(),
                    rounds: rounds.iter().map(RoundState::from).collect(),
                    refs,
                    sessions: sessions_of(&sessions, |session| {
                        session.review.as_deref() == Some(worktree)
                    }),
                    files: files
                        .iter()
                        .filter(|file| {
                            file.path
                                .strip_prefix("reviews/")
                                .is_some_and(|name| of_review(name, worktree))
                        })
                        .cloned()
                        .collect(),
                })
                .collect(),
            closed: closed
                .iter()
                .map(|(name, space)| space_left(name, space))
                .collect::<Result<_, _>>()?,
            log: Vec::new(),
        };
        // The log's lines stay out of the digest: `OldLines` follows it instead.
        let mut hasher = DefaultHasher::new();
        format!("{items:?}").hash(&mut hasher);
        let mut old = watch::old_lines(space, None)?;
        old.reverse();
        items.listed = format!(
            "{:016x}-{}-{}",
            hasher.finish(),
            old.len(),
            old.first().map_or(0, |line| line.at)
        );
        items.log = first_of(old, MOST_LOG_BYTES);
        Ok(items)
    }

    /// The old lines of the watcher's log that `listed` named, when everything else it
    /// named is as it is here. `None` when something changed since, or when `listed` isn't
    /// what a list gave.
    pub(super) fn still(&self, listed: &str) -> Option<OldLines> {
        let mut parts = listed.split('-');
        let digest = parts.next()?;
        let count = parts.next()?.parse().ok()?;
        let newest = parts.next()?.parse().ok()?;
        let same = self.listed.split('-').next() == Some(digest) && parts.next().is_none();
        same.then_some(OldLines { count, newest })
    }
}

/// The first of `lines` that take at most `most` bytes as JSON. A line counts as it's
/// printed, because an escape can make a line of JSON twice as long.
fn first_of(lines: Vec<Logged>, most: usize) -> Vec<Logged> {
    let mut left = most;
    lines
        .into_iter()
        .map_while(|line| {
            let size = serde_json::to_vec(&line).map_or(usize::MAX, |json| json.len());
            left = left.checked_sub(size)?;
            Some(line)
        })
        .collect()
}

/// The sessions `picks` picks, the newest first.
fn sessions_of(sessions: &[Session], picks: impl Fn(&Session) -> bool) -> Vec<SessionLeft> {
    sessions
        .iter()
        .rev()
        .filter(|session| picks(session))
        .map(|session| SessionLeft {
            at: session.at,
            role: session.role.clone(),
            round: session.round,
            agent: session.agent.clone(),
            session: session.session.clone(),
        })
        .collect()
}

/// What each of `runs` left in `space`, by the run's name.
fn runs_left(
    space: &Space,
    runs: &BTreeSet<String>,
    sessions: &[Session],
    files: &[FileLeft],
) -> Result<Vec<RunLeft>, Error> {
    let news = space.news().read::<News>()?.records;
    let progress = space.progress().read::<Progress>()?.records;
    Ok(runs
        .iter()
        .map(|run| RunLeft {
            news: news
                .iter()
                .rev()
                .filter(|told| told.run == *run)
                .map(|told| Told::from(told.clone()))
                .collect(),
            progress: progress
                .iter()
                .rev()
                .filter(|line| line.run == *run)
                .cloned()
                .collect(),
            sessions: sessions_of(sessions, |session| session.run.as_ref() == Some(run)),
            brief: files
                .iter()
                .find(|file| file.path == format!("briefs/{run}.md"))
                .cloned(),
            run: run.clone(),
        })
        .collect())
}

/// What the closed `space`, whose id is `id`, left.
fn space_left(id: &str, space: &Space) -> Result<SpaceLeft, Error> {
    let reflections = reflect::written(space)?
        .iter()
        .filter_map(|path| path.file_name())
        .map(|name| format!("reflections/{}", name.to_string_lossy()))
        .collect();
    Ok(SpaceLeft {
        space: id.to_string(),
        name: watch::space_called(space, id)?,
        folder: space
            .sessions()
            .read::<Session>()?
            .records
            .into_iter()
            .rfind(|session| session.role == Role::Drover)
            .map(|session| session.folder),
        unread: reflect::unread(space)?
            .into_iter()
            .map(|learning| LearningLeft {
                id: learning.id,
                at: learning.at,
                run: learning.run,
                happened: learning.happened,
                helped: learning.helped,
            })
            .collect(),
        reflections,
        files: files(space)?,
    })
}

/// Whether the file at `path` in a space's state folder holds nothing to read: a lock, or
/// the time a watcher writes over and over. One of these changes while nothing else does.
fn is_signal(path: &str) -> bool {
    matches!(path, "watcher-heartbeat" | "watcher-down")
        || Path::new(path)
            .extension()
            .is_some_and(|extension| extension == "lock")
}

/// The files in the state folder of `space`, at any depth, folders first.
fn files(space: &Space) -> Result<Vec<FileLeft>, Error> {
    fn walk(root: &Path, entries: Vec<raw::Entry>, out: &mut Vec<FileLeft>) {
        for entry in entries {
            if entry.kind == EntryKind::Folder {
                walk(root, entry.children, out);
            } else if !is_signal(&entry.path) {
                // A file whose time can't be read is listed all the same.
                let written = std::fs::symlink_metadata(root.join(&entry.path))
                    .and_then(|file| file.modified())
                    .ok()
                    .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
                    .and_then(|age| u64::try_from(age.as_millis()).ok())
                    .unwrap_or(0);
                out.push(FileLeft {
                    path: entry.path,
                    size: entry.size,
                    written,
                });
            }
        }
    }
    let mut out = Vec::new();
    walk(space.dir(), raw::entries(space.dir(), "")?, &mut out);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn first_of_counts_a_lines_bytes_as_they_are_printed() {
        let line = |at| Logged {
            at,
            text: "\"\"".to_string(),
        };
        // `{"at":1,"text":"\"\""}` is 22 bytes, with each quote escaped.
        let lines = vec![line(1), line(2), line(3)];

        let two = first_of(lines.clone(), 44);
        let one = first_of(lines.clone(), 43);
        let none = first_of(lines, 21);

        assert_eq!(two, [line(1), line(2)]);
        assert_eq!(one, [line(1)]);
        assert_eq!(none, []);
    }
}
