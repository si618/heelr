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
use crate::findings::Reviewer;
use crate::hc::Role;
use crate::learn::About;
use crate::reflect;
use crate::review::Round;
use crate::run::Progress;
use crate::session::Session;
use crate::space_state::RoundState;
use crate::space_state::raw::{self, EntryKind};
use crate::state::Space;
use crate::status::Told;
use crate::watch::{self, Logged, News, OldLines};

/// The most `heelr clean --json` prints of a list, in bytes. The app keeps 8 MiB of what a
/// program prints, and drops the rest without an error. `hc exec` carries what one on
/// another machine prints as base64, which takes a third more.
pub(super) const MOST_BYTES: usize = 4 * 1024 * 1024;

/// Room for the names of [`Items`]' own fields, its counts, and each count's digits.
const KEYS: usize = 1024;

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
    /// How many runs go that aren't in `runs`, because the list would be too long. Each
    /// `more_` count here says the same of the items or lines it's named for.
    pub more_runs: usize,
    pub more_reviews: usize,
    pub more_closed: usize,
    /// How many lines of news, progress, and sessions those runs and reviews have.
    pub more_lines: usize,
    /// The lines of the watcher's log that would go, the newest first, up to a quarter of the
    /// list's size.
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
    pub more_news: usize,
    pub more_progress: usize,
    pub more_sessions: usize,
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
    pub more_rounds: usize,
    pub more_sessions: usize,
    pub more_files: usize,
}

/// A space that has closed, or what's kept of a demo that ended. Its whole folder goes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(rename = "CleanSpace"))]
pub struct SpaceLeft {
    pub space: String,
    /// When the demo started. `None` for a space that has closed.
    pub demo: Option<u64>,
    /// The name the space had when its watcher last started. `None` when the watcher's log
    /// doesn't say.
    pub name: Option<String>,
    /// The folder its drover last started in. `None` when no drover was recorded.
    pub folder: Option<PathBuf>,
    /// The learnings no reflection has read, the oldest first.
    pub unread: Vec<LearningLeft>,
    /// The suggestions the engineer hasn't been shown, the oldest first.
    pub suggestions: Vec<SuggestionLeft>,
    /// The reflections `heelr reflect` wrote, as paths in `files`, the first first.
    pub reflections: Vec<String>,
    /// The files it holds. The watcher's heartbeat and the locks hold nothing to read, so
    /// they aren't here.
    pub files: Vec<FileLeft>,
    pub more_unread: usize,
    pub more_suggestions: usize,
    pub more_files: usize,
}

/// An agent session a terminal recorded.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(rename = "CleanSession"))]
pub struct SessionLeft {
    /// When it started or was taken up again, in milliseconds since the Unix epoch.
    pub at: u64,
    pub role: Role,
    /// Which reviewer it was, by name, such as `security`. `None` for any other role, and for
    /// a reviewer's session recorded before 2026-12-15.
    pub reviewer: Option<Reviewer>,
    /// What a panel calls that reviewer, such as `security reviewer`.
    pub reviewer_title: Option<String>,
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

/// A change a reflector suggested, which the engineer hasn't been shown.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(rename = "CleanSuggestion"))]
pub struct SuggestionLeft {
    pub id: String,
    /// When it was recorded, in milliseconds since the Unix epoch.
    pub at: u64,
    /// Where the fix would be written.
    pub target: About,
    /// The file or the command to change.
    #[serde(rename = "where")]
    pub place: String,
    /// What's wrong, in one sentence.
    pub summary: String,
    /// What to add or change.
    pub change: String,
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

impl Items {
    /// The items of `space` for the `runs` that are over, the reviews in `gone` with how
    /// many refs each still has, the spaces and the demos that have `closed`, and the `old` lines of the
    /// watcher's log, the oldest first.
    pub(super) fn of(
        space: &Space,
        runs: &BTreeSet<String>,
        gone: &[(String, Vec<Round>)],
        refs: &[usize],
        closed: &[(&str, &Space)],
        old: &[Logged],
    ) -> anyhow::Result<Self> {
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
                    more_rounds: 0,
                    more_sessions: 0,
                    more_files: 0,
                })
                .collect(),
            closed: closed
                .iter()
                .map(|(name, space)| space_left(name, space))
                .collect::<Result<_, _>>()?,
            more_runs: 0,
            more_reviews: 0,
            more_closed: 0,
            more_lines: 0,
            log: Vec::new(),
        };
        // The log's lines stay out of the digest: `OldLines` follows it instead. Both use
        // `DefaultHasher`, whose algorithm can change between Rust releases. Upgrading heelr
        // between a list and its removal can then make the removal report a change and remove
        // nothing, which is safe.
        let mut hasher = DefaultHasher::new();
        format!("{items:?}").hash(&mut hasher);
        let OldLines { count, digest } = OldLines::of(old);
        items.listed = format!("{:016x}-{count}-{digest:016x}", hasher.finish());
        items.log = old.iter().rev().cloned().collect();
        Ok(items)
    }

    /// Cuts the items to `most` bytes as they're printed, and counts what it leaves out. The
    /// items' names come before their lines, and the longest lists are cut first. `listed`
    /// still stands for everything.
    pub(super) fn fit(&mut self, most: usize) {
        self.log = first_of(std::mem::take(&mut self.log), most / 4);
        let used = self.log.iter().map(printed).sum::<usize>() + printed(&self.listed) + KEYS;
        let most = most.saturating_sub(used);

        let sizes = vec![
            shells(&mut self.runs),
            shells(&mut self.reviews),
            shells(&mut self.closed),
        ];
        let each = share(sizes, most / 2);
        let runs = cut_items(&mut self.runs, each);
        let reviews = cut_items(&mut self.reviews, each);
        self.more_runs = runs.len();
        self.more_reviews = reviews.len();
        self.more_closed = cut_items(&mut self.closed, each).len();
        self.more_lines = runs
            .iter()
            .map(|run| run.news.len() + run.progress.len() + run.sessions.len())
            .chain(reviews.iter().map(|review| review.sessions.len()))
            .sum();

        let used = shells(&mut self.runs) + shells(&mut self.reviews) + shells(&mut self.closed);
        let mut lists: Vec<_> = (self.runs.iter_mut().flat_map(Item::lists))
            .chain(self.reviews.iter_mut().flat_map(Item::lists))
            .chain(self.closed.iter_mut().flat_map(Item::lists))
            .collect();
        let sizes = lists.iter().map(|list| list.size()).collect();
        let each = share(sizes, most.saturating_sub(used));
        for list in &mut lists {
            list.cut(each);
        }
    }

    /// The lines of the watcher's log that `listed` named, when they're still the first of
    /// the `old` ones, and everything else it named is as it is here. `None` when something
    /// changed since, or when `listed` isn't what a list gave. The log grows while the list
    /// is open, so a line that became old since is no change, and isn't one of them.
    pub(super) fn still(&self, listed: &str, old: &[Logged]) -> Option<OldLines> {
        let mut parts = listed.split('-');
        let digest = parts.next()?;
        let count = parts.next()?.parse().ok()?;
        let lines = OldLines {
            count,
            digest: u64::from_str_radix(parts.next()?, 16).ok()?,
        };
        let same = self.listed.split('-').next() == Some(digest) && parts.next().is_none();
        (same && lines.start(old)).then_some(lines)
    }
}

/// How many bytes `value` takes in a list of JSON, with the comma after it. It counts as
/// it's printed, because an escape can make a line of JSON twice as long.
pub(super) fn printed(value: &impl Serialize) -> usize {
    serde_json::to_vec(value).map_or(usize::MAX, |json| json.len() + 1)
}

/// The first of `lines` that take at most `most` bytes as JSON.
fn first_of<T: Serialize>(lines: impl IntoIterator<Item = T>, most: usize) -> Vec<T> {
    let mut left = most;
    lines
        .into_iter()
        .map_while(|line| {
            left = left.checked_sub(printed(&line))?;
            Some(line)
        })
        .collect()
}

/// The size each list can be, so that lists of `sizes` take at most `most` together. A list
/// that's smaller stays whole and leaves its room to the others, so one long history
/// doesn't hide the rest.
fn share(mut sizes: Vec<usize>, most: usize) -> usize {
    sizes.sort_unstable();
    let mut left = most;
    for (place, size) in sizes.iter().enumerate() {
        let share = left / (sizes.len() - place);
        if *size > share {
            return share;
        }
        left -= size;
    }
    usize::MAX
}

/// A list that can be cut to a size, and the count of what that left out.
trait Cut {
    fn size(&self) -> usize;
    fn cut(&mut self, most: usize);
}

impl<T: Serialize> Cut for (&mut Vec<T>, &mut usize) {
    fn size(&self) -> usize {
        self.0.iter().map(printed).sum()
    }

    fn cut(&mut self, most: usize) {
        let all = std::mem::take(self.0);
        let before = all.len();
        *self.0 = first_of(all, most);
        *self.1 += before - self.0.len();
    }
}

/// An item, with the lists it holds.
trait Item: Serialize + Sized {
    fn lists(&mut self) -> Vec<Box<dyn Cut + '_>>;

    /// How many bytes it prints with its lists empty, and its three counts at their longest.
    fn shell(&mut self) -> usize {
        let whole = printed(self);
        let lists: usize = self.lists().iter().map(|list| list.size()).sum();
        whole.saturating_sub(lists) + 3 * 20
    }
}

impl Item for RunLeft {
    fn lists(&mut self) -> Vec<Box<dyn Cut + '_>> {
        vec![
            Box::new((&mut self.news, &mut self.more_news)),
            Box::new((&mut self.progress, &mut self.more_progress)),
            Box::new((&mut self.sessions, &mut self.more_sessions)),
        ]
    }
}

impl Item for ReviewLeft {
    fn lists(&mut self) -> Vec<Box<dyn Cut + '_>> {
        vec![
            Box::new((&mut self.rounds, &mut self.more_rounds)),
            Box::new((&mut self.sessions, &mut self.more_sessions)),
            Box::new((&mut self.files, &mut self.more_files)),
        ]
    }
}

impl Item for SpaceLeft {
    fn lists(&mut self) -> Vec<Box<dyn Cut + '_>> {
        vec![
            Box::new((&mut self.unread, &mut self.more_unread)),
            Box::new((&mut self.suggestions, &mut self.more_suggestions)),
            Box::new((&mut self.files, &mut self.more_files)),
        ]
    }
}

/// Takes out the items of `all` after the first whose shells take at most `most` bytes.
fn cut_items<T: Item>(all: &mut Vec<T>, most: usize) -> Vec<T> {
    let mut left = most;
    let kept = all
        .iter_mut()
        .map_while(|item| {
            left = left.checked_sub(item.shell())?;
            Some(())
        })
        .count();
    all.split_off(kept)
}

/// How many bytes the items of `all` print with their lists empty.
fn shells<T: Item>(all: &mut [T]) -> usize {
    all.iter_mut().map(Item::shell).sum()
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
            reviewer: session.reviewer,
            reviewer_title: session.reviewer.map(Reviewer::title),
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
) -> anyhow::Result<Vec<RunLeft>> {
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
            more_news: 0,
            more_progress: 0,
            more_sessions: 0,
        })
        .collect())
}

/// What the closed `space`, whose id is `id`, left.
fn space_left(id: &str, space: &Space) -> anyhow::Result<SpaceLeft> {
    let reflections = reflect::written(space)?
        .iter()
        .filter_map(|path| path.file_name())
        .map(|name| format!("reflections/{}", name.to_string_lossy()))
        .collect();
    Ok(SpaceLeft {
        space: id.to_string(),
        demo: space.kept_demo().map(|demo| demo.at),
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
        suggestions: reflect::suggestions::waiting(space)?
            .into_iter()
            .map(|suggestion| SuggestionLeft {
                id: suggestion.id,
                at: suggestion.at,
                target: suggestion.target,
                place: suggestion.place,
                summary: suggestion.summary,
                change: suggestion.change,
            })
            .collect(),
        reflections,
        files: files(space)?,
        more_unread: 0,
        more_suggestions: 0,
        more_files: 0,
    })
}

/// Whether the file at `path` in a space's state folder holds nothing to read: a lock, a
/// watcher's build, or the time it writes over and over. Some change while nothing else does.
fn is_signal(path: &str) -> bool {
    matches!(path, "watcher-heartbeat" | "watcher-down" | "watcher-build")
        || Path::new(path)
            .extension()
            .is_some_and(|extension| extension == "lock")
}

/// The files in the state folder of `space`, at any depth, folders first.
fn files(space: &Space) -> anyhow::Result<Vec<FileLeft>> {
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
        // `{"at":1,"text":"\"\""},` is 23 bytes, with each quote escaped.
        let lines = vec![line(1), line(2), line(3)];

        let two = first_of(lines.clone(), 46);
        let one = first_of(lines.clone(), 45);
        let none = first_of(lines, 22);

        assert_eq!(two, [line(1), line(2)]);
        assert_eq!(one, [line(1)]);
        assert_eq!(none, []);
    }

    #[test]
    fn share_leaves_small_lists_whole_and_gives_the_rest_their_room() {
        assert_eq!(share(vec![10, 20, 30], 60), usize::MAX);
        assert_eq!(share(vec![900, 10, 500], 210), 100);
        assert_eq!(share(vec![900, 800], 100), 50);
        assert_eq!(share(Vec::new(), 0), usize::MAX);
    }

    fn file(path: &str) -> FileLeft {
        FileLeft {
            path: path.to_string(),
            size: 1,
            written: 1,
        }
    }

    fn run(name: &str, progress: usize) -> RunLeft {
        let line = |at| Progress {
            run: name.to_string(),
            at,
            text: "x".repeat(90),
            done: None,
            ready: false,
            starts: false,
            folder: None,
            tree: None,
            began: None,
        };
        RunLeft {
            run: name.to_string(),
            news: Vec::new(),
            progress: (0..progress as u64).map(line).collect(),
            sessions: Vec::new(),
            brief: None,
            more_news: 0,
            more_progress: 0,
            more_sessions: 0,
        }
    }

    fn items(runs: Vec<RunLeft>) -> Items {
        let session = SessionLeft {
            at: 1,
            role: Role::Reviewer,
            reviewer: None,
            reviewer_title: None,
            round: None,
            agent: None,
            session: "s".repeat(90),
        };
        let learning = LearningLeft {
            id: "L1".to_string(),
            at: 1,
            run: None,
            happened: "h".repeat(90),
            helped: String::new(),
        };
        let suggestion = SuggestionLeft {
            id: "1.1".to_string(),
            at: 1,
            target: About::Repository,
            place: "AGENTS.md".to_string(),
            summary: "s".repeat(90),
            change: String::new(),
        };
        let round = RoundState {
            n: 1,
            at: 1,
            base: "b".repeat(40),
            snapshot: "c".repeat(40),
        };
        Items {
            listed: "all".to_string(),
            runs,
            reviews: vec![ReviewLeft {
                worktree: "gone".to_string(),
                root: PathBuf::from("/gone"),
                rounds: vec![round; 200],
                refs: 0,
                sessions: vec![session; 200],
                files: vec![file("reviews/gone.jsonl"); 200],
                more_rounds: 0,
                more_sessions: 0,
                more_files: 0,
            }],
            closed: vec![SpaceLeft {
                space: "sp2".to_string(),
                demo: None,
                name: None,
                folder: None,
                unread: vec![learning; 200],
                suggestions: vec![suggestion; 200],
                reflections: Vec::new(),
                files: vec![file("news.jsonl"); 200],
                more_unread: 0,
                more_suggestions: 0,
                more_files: 0,
            }],
            more_runs: 0,
            more_reviews: 0,
            more_closed: 0,
            more_lines: 0,
            log: (0..200)
                .map(|at| Logged {
                    at,
                    text: "l".repeat(90),
                })
                .collect(),
        }
    }

    #[test]
    fn fit_changes_nothing_that_fits() {
        let mut fitted = items(vec![run("a", 200)]);
        let before = fitted.clone();

        fitted.fit(MOST_BYTES);

        assert_eq!(fitted, before);
    }

    #[test]
    fn fit_cuts_every_kind_of_list_to_the_size_and_counts_what_it_left_out() {
        let mut fitted = items(vec![run("long", 500), run("short", 2)]);

        fitted.fit(30_000);

        let size = serde_json::to_vec(&fitted).unwrap().len();
        assert!((20_000..=30_000).contains(&size), "{size}");
        assert_eq!((fitted.more_runs, fitted.more_lines), (0, 0));
        let [long, short] = fitted.runs.as_slice() else {
            panic!("{:?}", fitted.runs);
        };
        assert_eq!((short.progress.len(), short.more_progress), (2, 0));
        let (review, space) = (&fitted.reviews[0], &fitted.closed[0]);
        for (kept, more, all) in [
            (long.progress.len(), long.more_progress, 500),
            (review.rounds.len(), review.more_rounds, 200),
            (review.sessions.len(), review.more_sessions, 200),
            (review.files.len(), review.more_files, 200),
            (space.unread.len(), space.more_unread, 200),
            (space.suggestions.len(), space.more_suggestions, 200),
            (space.files.len(), space.more_files, 200),
        ] {
            assert_eq!(kept + more, all);
            assert!(kept > 0 && more > 0, "{kept} and {more}");
        }
        assert!(!fitted.log.is_empty() && fitted.log.len() < 200);
        assert_eq!(
            long.progress[0].at, 0,
            "the first lines are the ones that stay"
        );
    }

    #[test]
    fn fit_leaves_out_whole_items_only_when_their_names_alone_are_too_long() {
        let runs = (0..1_000).map(|n| run(&format!("run-{n}"), 1)).collect();
        let mut fitted = items(runs);

        fitted.fit(30_000);

        let size = serde_json::to_vec(&fitted).unwrap().len();
        assert!(size <= 30_000, "{size}");
        assert!(fitted.more_runs > 0 && !fitted.runs.is_empty());
        assert_eq!(fitted.runs.len() + fitted.more_runs, 1_000);
        assert_eq!(fitted.more_lines, fitted.more_runs);
        assert_eq!((fitted.reviews.len(), fitted.closed.len()), (1, 1));
    }
}
