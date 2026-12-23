//! Whether `heelr clean --yes` runs in a space now, and how the last one that failed there
//! ended. A removal can outlive whatever started it: the `heelr-clean` dialog can close
//! while one runs, and the next dialog has only the CLI to ask.
//!
//! A removal locks the space's `clean.lock` from before it looks until it ends. The file
//! holds nothing unless the last removal failed or was stopped, and then it says why, and
//! what that removal was to take. Something else can take what it left, such as the
//! watcher's `clean.auto`, so a list says why only while some of that is still there.

use std::fs::{self, File, TryLockError};
use std::io::{self, Read, Seek, Write};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use super::items::Items;
use crate::error::Error;
use crate::state::Space;
use crate::watch::Logged;

/// What the file says while a removal runs, so it's what's left when one is stopped.
const STOPPED: &str = "it was stopped before it finished";

/// How long [`find`] tries for the lock before it says a removal runs. A process another
/// one starts holds a copy of its open files, and so its locks, until the program it runs
/// starts, which takes far less.
const TRIED: Duration = Duration::from_millis(250);

/// What a removal was to take, to tell what it left from what came later.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(super) struct Taking {
    /// When it began. A line recorded since isn't one of those it was to take.
    pub(super) at: u64,
    /// Each run, and when its brief was written.
    pub(super) runs: Vec<(String, Option<u64>)>,
    pub(super) reviews: Vec<String>,
    /// The spaces that had closed. The app makes an id at random, so none comes back.
    pub(super) closed: Vec<String>,
    /// The kept demos, by when each started.
    #[serde(default)]
    pub(super) demos: Vec<u64>,
    /// The newest old line of the watcher's log, as [`Logged::digest`] tells it, if it had
    /// any. The oldest go first, so it's the last of them to go.
    pub(super) log: Option<u64>,
}

impl Taking {
    /// Whether any of it is among `items`. `old` holds the lines of the
    /// watcher's log that would go. A run or a worktree can have the name of one
    /// that went, so a name alone doesn't count.
    fn is_left(&self, items: &Items, old: &[Logged]) -> bool {
        let before = |at: u64| at < self.at;
        items.runs.iter().any(|run| {
            self.runs.iter().any(|(name, brief)| {
                *name == run.run
                    && (run.news.iter().any(|told| before(told.news.at))
                        || run.progress.iter().any(|line| before(line.at))
                        || run.sessions.iter().any(|session| before(session.at))
                        || brief.is_some_and(|written| {
                            run.brief.as_ref().is_some_and(|now| now.written == written)
                        }))
            })
        }) || items.reviews.iter().any(|review| {
            self.reviews.contains(&review.worktree)
                && review.rounds.iter().any(|round| before(round.at))
        }) || items.closed.iter().any(|space| match space.demo {
            Some(at) => self.demos.contains(&at),
            None => self.closed.contains(&space.space),
        }) || old.iter().any(|line| Some(line.digest()) == self.log)
    }
}

/// How the last removal failed, as `clean.lock` holds it.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub(super) struct Failure {
    why: String,
    taking: Taking,
}

impl Failure {
    /// Why the removal failed, while anything it was to take is among `items`.
    pub(super) fn why(self, items: &Items, old: &[Logged]) -> Option<String> {
        self.taking.is_left(items, old).then_some(self.why)
    }
}

/// A removal's hold on its space, which ends when this is dropped.
pub(super) struct Removing<'a> {
    space: &'a Space,
    file: File,
}

impl<'a> Removing<'a> {
    /// Waits until no other removal and no list runs in `space`, and keeps them out.
    pub(super) fn hold(space: &'a Space) -> anyhow::Result<Self> {
        let held = || -> io::Result<File> {
            fs::create_dir_all(space.dir())?;
            let file = File::options()
                .create(true)
                .truncate(false)
                .read(true)
                .write(true)
                .open(space.clean_lock())?;
            file.lock()?;
            Ok(file)
        };
        let file = held().map_err(|source| failed(space, source))?;
        Ok(Self { space, file })
    }

    /// Runs `remove`, and records how it ended when it fails or is stopped.
    pub(super) fn run<T>(
        mut self,
        taking: Taking,
        remove: impl FnOnce() -> anyhow::Result<T>,
    ) -> anyhow::Result<T> {
        let mut failure = Failure {
            why: STOPPED.to_string(),
            taking,
        };
        self.say(Some(&failure))?;
        let result = remove();
        let said = match &result {
            Ok(_) => self.say(None),
            Err(error) => {
                failure.why = format!("{error:#}");
                self.say(Some(&failure))
            }
        };
        // The removal's own error says more than one about its record.
        let value = result?;
        said?;
        Ok(value)
    }

    fn say(&mut self, failure: Option<&Failure>) -> anyhow::Result<()> {
        let file = &mut self.file;
        let mut write = || -> io::Result<()> {
            let text = failure.map(serde_json::to_vec).transpose()?;
            file.set_len(0)?;
            file.rewind()?;
            file.write_all(&text.unwrap_or_default())
        };
        Ok(write().map_err(|source| failed(self.space, source))?)
    }
}

/// What a list finds of the removals in its space.
#[derive(Debug)]
pub(super) enum UnderWay {
    /// One runs now.
    Running,
    /// None runs, and none starts until this is dropped.
    Ended {
        /// How the last one failed, when it did.
        failed: Option<Failure>,
        /// Holds removals off while the list is made. `None` in a space that never had one.
        _hold: Option<File>,
    },
}

/// Looks for a removal in `space`, without waiting for one to end.
pub(super) fn find(space: &Space) -> anyhow::Result<UnderWay> {
    let mut file = match File::open(space.clean_lock()) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Ok(UnderWay::Ended {
                failed: None,
                _hold: None,
            });
        }
        Err(source) => return Err(failed(space, source).into()),
    };
    let tried = Instant::now();
    loop {
        match file.try_lock_shared() {
            Ok(()) => break,
            Err(TryLockError::WouldBlock) if tried.elapsed() < TRIED => {
                std::thread::sleep(Duration::from_millis(5));
            }
            Err(TryLockError::WouldBlock) => return Ok(UnderWay::Running),
            Err(TryLockError::Error(source)) => return Err(failed(space, source).into()),
        }
    }
    let mut text = String::new();
    file.read_to_string(&mut text)
        .map_err(|source| failed(space, source))?;
    Ok(UnderWay::Ended {
        // Empty, or cut short by a removal that was killed as it wrote, says nothing.
        failed: serde_json::from_str(&text).ok(),
        _hold: Some(file),
    })
}

fn failed(space: &Space, source: io::Error) -> Error {
    Error::State {
        path: space.clean_lock(),
        source,
    }
}
