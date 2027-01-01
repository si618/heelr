//! Whether an opened pull request was pushed to since, or is over. `pushes.json` beside its
//! `pr.json` holds what GitHub last said and when to ask again. A check claims its turn there
//! before it asks, so any number of windows make one request between them.

use std::fs::File;
use std::path::{Path, PathBuf};

use reavr::{ErrorKind, Link, Over, Provider, PullRequest};
use serde::{Deserialize, Serialize};

use super::{Record, SCHEMA};
use crate::state;

/// How long after one check the next may ask, in milliseconds.
const WAIT: u64 = 2 * 60 * 1000;

/// The most a failure makes the next check wait, as a multiple of the usual wait: an hour.
const MOST: u64 = 30;

/// How long a check may take before it counts as unanswered, in milliseconds. The pane stops one
/// then, as `CHECK_MS` in its `logic.js`.
const ANSWERS_WITHIN: u64 = 60 * 1000;

/// What `heelr pr pushed` did.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Checked {
    pub schema: u32,
    /// Whether GitHub was asked, because it was time to.
    pub asked: bool,
}

/// What GitHub said of a pull request since its latest round, for the pane.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(rename = "PullPushes"))]
pub struct Pushes {
    /// When GitHub was last asked, in milliseconds since the Unix epoch.
    pub asked: u64,
    /// When to ask again. Null when nothing asks until the pull request is opened again.
    pub next: Option<u64>,
    /// How the pull request ended. Null while it's open.
    #[cfg_attr(test, ts(type = "\"merged\" | \"closed\" | null"))]
    pub over: Option<Over>,
    /// The push that the latest round lacks. Null when there's none.
    pub new: Option<Pushed>,
    /// Why the last check failed, or why there are no more. Null when it went well.
    pub why: Option<String>,
}

/// A push that no round holds yet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Pushed {
    /// How many commits it added. Null when only a fetch could tell.
    pub commits: Option<u32>,
    /// Whether it replaced commits, which a force-push does.
    pub forced: bool,
}

/// What GitHub said of a pull request's commits.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Said {
    head: String,
    /// The branch it merges into, because the count is of the commits that one lacks.
    base: String,
    commits: Option<u32>,
}

/// What `pushes.json` holds.
#[derive(Debug, Default, Serialize, Deserialize)]
struct Kept {
    asked: u64,
    next: Option<u64>,
    /// How many checks in a row gave no answer.
    failures: u32,
    /// Whether the check at `asked` has had no answer yet, or was stopped before it had one.
    unanswered: bool,
    over: Option<Over>,
    why: Option<String>,
    /// What GitHub said when the pull request was last opened.
    opened: Option<Said>,
    /// What it said last.
    said: Option<Said>,
}

impl Kept {
    /// What's kept in the folder `kept`. A review from before Heelr kept any is due at once, and
    /// so is one whose file can't be read, because the next check writes it again.
    fn read(kept: &Path) -> Self {
        let read = state::read_record(&file(kept)).ok().flatten();
        read.unwrap_or_else(|| Self {
            next: Some(0),
            ..Self::default()
        })
    }

    fn write(&self, kept: &Path) -> anyhow::Result<()> {
        let text = serde_json::to_string(self).expect("what GitHub said should serialise as JSON");
        Ok(state::write_whole(&file(kept), &text)?)
    }

    /// Whether to ask at `now`. A clock that was set back makes it due too.
    fn is_due(&self, now: u64) -> bool {
        self.next
            .is_some_and(|next| now >= next || now < self.asked)
    }

    /// Takes in what GitHub said at `self.asked`, and says when to ask next.
    fn hear(&mut self, said: &PullRequest, wait: u64) {
        self.failures = 0;
        self.unanswered = false;
        self.over = said.over;
        self.why = said.renamed.as_ref().map(|name| {
            let was = said.link.repository();
            format!("{was} is now {name}, so open the pull request there")
        });
        let ends = self.over.is_some() || self.why.is_some();
        self.next = (!ends).then_some(self.asked + wait);
    }

    /// Why there's no news at `now`. A check that's still running is no failure yet.
    fn why(&self, now: u64) -> Option<String> {
        let late = self.unanswered && now >= self.asked.saturating_add(ANSWERS_WITHIN);
        if late {
            Some("GitHub didn't answer in time".to_string())
        } else {
            self.why.clone()
        }
    }

    /// The push that a round at `head` lacks. A push adds to the count, so a count that didn't
    /// grow on the same base branch means that commits were replaced.
    fn push_since(&self, head: &str) -> Option<Pushed> {
        let said = self.said.as_ref().filter(|said| said.head != head)?;
        let opened = self.opened.as_ref();
        let counts = opened
            .filter(|opened| opened.head == head && opened.base == said.base)
            .and_then(|opened| opened.commits.zip(said.commits));
        let commits = counts
            .and_then(|(then, now)| now.checked_sub(then))
            .filter(|added| *added > 0);
        Some(Pushed {
            commits,
            forced: counts.is_some() && commits.is_none(),
        })
    }
}

fn file(kept: &Path) -> PathBuf {
    kept.join("pushes.json")
}

/// Held while `pushes.json` is read and written, and never while GitHub is asked.
fn lock(kept: &Path) -> anyhow::Result<File> {
    Ok(state::lock_file(&kept.join("pushes.lock"))?)
}

/// How long after one check `provider` may be asked again. Only a stand-in can shorten it.
pub(super) fn wait(provider: &Provider) -> u64 {
    provider.trial_wait().unwrap_or(WAIT)
}

/// Keeps what GitHub said as the pull request was opened at `now`, which counts as a check.
/// `head` is the commit that was fetched, which might be newer than what GitHub said.
pub(super) fn opened(
    kept: &Path,
    provider: &Provider,
    said: &PullRequest,
    head: String,
    now: u64,
) -> anyhow::Result<()> {
    let commits = said
        .commits
        .filter(|_| said.head_commit.as_ref() == Some(&head));
    let latest = Some(Said {
        head,
        base: said.base.clone(),
        commits,
    });
    let mut record = Kept {
        asked: now,
        opened: latest.clone(),
        said: latest,
        ..Kept::default()
    };
    record.hear(said, wait(provider));
    let _lock = lock(kept)?;
    record.write(kept)
}

/// What GitHub said since of the pull request checked out at `root`, whose latest round is at
/// `head`, as it stands at `now`.
pub(crate) fn pushes(root: &Path, head: &str, now: u64) -> Pushes {
    let kept = Kept::read(root.parent().unwrap_or(root));
    Pushes {
        new: kept.push_since(head),
        asked: kept.asked,
        next: kept.next,
        over: kept.over,
        why: kept.why(now),
    }
}

/// Takes the turn to ask, when it's due, and gives its time. It counts as a failure until GitHub
/// answers, so a check that's stopped midway makes the next one wait longer too.
fn claim(kept: &Path, wait: u64, clock: impl FnOnce() -> u64) -> anyhow::Result<Option<u64>> {
    let _lock = lock(kept)?;
    // A time from before the lock could be older than another check's, as if the clock went back.
    let now = clock();
    let mut record = Kept::read(kept);
    if !record.is_due(now) {
        return Ok(None);
    }
    // What the last check came to still shows while this one runs.
    record.why = record.why(now);
    record.unanswered = true;
    record.failures = record.failures.saturating_add(1);
    let times = 2_u64.saturating_pow(record.failures).min(MOST);
    record.asked = now;
    record.next = Some(now.saturating_add(wait.saturating_mul(times)));
    record.write(kept)?;
    Ok(Some(now))
}

/// Asks about the pull request kept in the folder `kept` with `ask`, when it's due by `clock`.
pub(super) fn check(
    kept: &Path,
    wait: u64,
    clock: impl FnOnce() -> u64,
    ask: impl FnOnce(&Link) -> Result<PullRequest, reavr::Error>,
) -> anyhow::Result<Checked> {
    let pull = kept.join("pr.json");
    let record = state::read_record::<Record>(&pull)?;
    let claimed = record.as_ref().map(|_| claim(kept, wait, clock));
    let asks = claimed.transpose()?.flatten();
    let checked = Checked {
        schema: SCHEMA,
        asked: asks.is_some(),
    };
    let Some((record, now)) = record.zip(asks) else {
        return Ok(checked);
    };
    let link: Link = record.pull.url.parse()?;
    let answer = ask(&link);
    // The pull request might have been removed while GitHub was asked.
    if !pull.exists() {
        return Ok(checked);
    }
    let _lock = lock(kept)?;
    let mut latest = Kept::read(kept);
    // It was opened again since, and what that read is newer.
    if latest.asked != now {
        return Ok(checked);
    }
    match answer {
        Ok(said) => {
            latest.hear(&said, wait);
            latest.said = said.head_commit.map(|head| Said {
                head,
                base: said.base,
                commits: said.commits,
            });
        }
        Err(error) => {
            latest.unanswered = false;
            if matches!(error.kind(), ErrorKind::Gone | ErrorKind::Private) {
                latest.next = None;
            }
            latest.why = Some(format!("{:#}", anyhow::Error::from(error)));
        }
    }
    latest.write(kept)?;
    Ok(checked)
}
