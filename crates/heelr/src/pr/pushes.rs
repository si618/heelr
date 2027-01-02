//! Whether an opened pull request was pushed to since, or is over, and how the checks of its
//! latest round stand. `pushes.json` beside its `pr.json` holds what GitHub last said and when to
//! ask again. A check claims its turn there before it asks, so however many windows there are,
//! one of them asks at a time.

use std::fs::File;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;

use reavr::{CheckState, ErrorKind, Link, Over, Provider, PullRequest};
use serde::{Deserialize, Serialize};

use super::{Record, SCHEMA};
use crate::review;
use crate::state::{self, Space};

/// How long after one check the next may ask, in milliseconds.
const WAIT: u64 = 2 * 60 * 1000;

/// The most a failure makes the next check wait, as a multiple of the usual wait: an hour.
const MOST: u64 = 30;

/// How long a check may take before it counts as unanswered, in milliseconds. The pane stops one
/// then, as `CHECK_MS` in its `logic.js`.
const ANSWERS_WITHIN: u64 = 60 * 1000;

/// How long after an answer about the checks asking at once asks nothing, in milliseconds.
const FRESH: u64 = 10 * 1000;

/// How often to look whether another window's check has its answer.
const LOOKS_EVERY: Duration = Duration::from_millis(100);

const LATE: &str = "GitHub didn't answer in time";

/// Who a check is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Asks {
    /// The pane, which asks only once it's time to.
    WhenDue,
    /// The engineer, who doesn't wait for that.
    AtOnce,
}

/// What `heelr pr pushed` did.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Checked {
    pub schema: u32,
    /// Whether this check asked GitHub.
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
    /// When the checks were last read. Null when they never were since the link was opened.
    pub read_at: Option<u64>,
    /// The checks of the latest round's commit. Null until they're read, and when they can't be.
    pub checks: Option<Checks>,
    /// Why the checks couldn't be read, when the pull request could.
    pub checks_why: Option<String>,
}

/// The checks of one commit, the failures first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Checks {
    pub list: Vec<Check>,
    /// Whether GitHub has more than the 100 that Heelr reads.
    pub more: bool,
}

/// The latest run of a check. Each text a stranger wrote is one plain line, but for the address.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Check {
    pub name: String,
    /// Its workflow and the event that started it, such as `CI (push)`.
    pub workflow: Option<String>,
    #[cfg_attr(
        test,
        ts(type = "\"failed\" | \"running\" | \"unknown\" | \"passed\" | \"skipped\"")
    )]
    pub state: CheckState,
    /// The state in words, or as GitHub names one that Heelr doesn't know.
    pub says: String,
    /// The address of its page, as a stranger gave it.
    pub url: Option<String>,
    /// The first step that failed, in a check that did.
    pub step: Option<String>,
    /// How many steps failed after that one.
    #[serde(default)]
    pub more_steps: usize,
    /// What the check says of itself, unless that's only an exit code.
    pub message: Option<String>,
}

impl From<reavr::Checks> for Checks {
    fn from(read: reavr::Checks) -> Self {
        let list = read.checks.into_iter().map(|check| Check {
            name: check.name,
            workflow: check.workflow,
            state: check.state,
            says: check.says,
            url: check.url,
            step: check.step,
            more_steps: check.more_steps,
            message: check.message,
        });
        Self {
            list: list.collect(),
            more: read.more,
        }
    }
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
#[serde(default)]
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
    /// When GitHub last answered about the checks, even with what can't be read.
    answered: Option<u64>,
    /// When the checks were last read, which an answer that can't be read leaves as it was.
    read_at: Option<u64>,
    /// The commit whose checks were last read, with them.
    checks: Option<(String, Checks)>,
    checks_why: Option<String>,
    /// Whether the checks asked for since `asked` have had no answer yet.
    checks_unanswered: bool,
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

    /// Whether another check is waiting for GitHub at `now`.
    fn is_asking(&self, now: u64) -> bool {
        let within = self.asked..self.asked.saturating_add(ANSWERS_WITHIN);
        (self.unanswered || self.checks_unanswered) && within.contains(&now)
    }

    /// Whether GitHub answered about the checks too recently to ask at once again at `now`.
    fn is_fresh(&self, now: u64) -> bool {
        let since = self.answered.and_then(|at| now.checked_sub(at));
        since.is_some_and(|since| since < FRESH)
    }

    /// Takes in what GitHub said of the pull request, and says when to ask next.
    fn hear(&mut self, said: &PullRequest, wait: u64) {
        self.failures = 0;
        self.unanswered = false;
        self.over = said.over;
        self.why = None;
        self.next = self.over.is_none().then_some(self.asked + wait);
    }

    /// Takes in the checks of the commit `head`, or why there are none, from a request that ended
    /// at `at`. Older ones go either way, and their time stays when these can't be read.
    fn hear_checks(&mut self, head: String, read: Result<reavr::Checks, reavr::Error>, at: u64) {
        self.checks_unanswered = false;
        if read.as_ref().map_or_else(reavr::Error::is_answer, |_| true) {
            self.answered = Some(at);
        }
        self.read_at = read.as_ref().map_or(self.read_at, |_| Some(at));
        (self.checks, self.checks_why) = match read {
            Ok(checks) => (Some((head, checks.into())), None),
            Err(error) => (None, Some(format!("{:#}", anyhow::Error::from(error)))),
        };
    }

    /// Makes a request that had no answer by `now` a failure. One that's still running is none.
    fn settle(&mut self, now: u64) {
        if now < self.asked.saturating_add(ANSWERS_WITHIN) {
            return;
        }
        if self.unanswered {
            self.why = Some(LATE.to_string());
        }
        if self.checks_unanswered {
            self.checks = None;
            self.checks_why = Some(LATE.to_string());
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

/// Keeps what GitHub said as the pull request was opened at `now`, and `checks`, whose request
/// ended at `ended`. They're of `head`, the commit fetched, which might be newer than `said`.
pub(super) fn opened(
    kept: &Path,
    provider: &Provider,
    said: &PullRequest,
    head: String,
    (checks, ended): (Result<reavr::Checks, reavr::Error>, u64),
    now: u64,
) -> anyhow::Result<()> {
    let commits = said
        .commits
        .filter(|_| said.head_commit.as_ref() == Some(&head));
    let latest = Some(Said {
        head: head.clone(),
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
    record.hear_checks(head, checks, ended);
    let _lock = lock(kept)?;
    record.write(kept)
}

/// What GitHub said since of the pull request checked out at `root`, whose latest round is at
/// `head`, as it stands at `now`.
pub(crate) fn pushes(root: &Path, head: &str, now: u64) -> Pushes {
    let mut kept = Kept::read(root.parent().unwrap_or(root));
    kept.settle(now);
    let checks = kept.checks.take().filter(|(commit, _)| commit == head);
    Pushes {
        new: kept.push_since(head),
        asked: kept.asked,
        next: kept.next,
        over: kept.over,
        why: kept.why,
        read_at: kept.read_at,
        checks: checks.map(|(_, checks)| checks),
        checks_why: kept.checks_why,
    }
}

/// What a check may do.
enum Turn {
    /// Ask GitHub. It holds the time it was given.
    Ask(u64),
    /// Wait for the check that began at this time, and take what it comes to.
    Wait(u64),
    /// Nothing, because it's not due, or GitHub just answered about the checks.
    Rest,
}

/// Takes the turn to ask, when `asks` may have it. It counts as a failure until GitHub answers,
/// so a check that's stopped midway makes the next one wait longer too.
fn claim(kept: &Path, wait: u64, asks: Asks, clock: impl Fn() -> u64) -> anyhow::Result<Turn> {
    let _lock = lock(kept)?;
    // A time from before the lock could be older than another check's, as if the clock went back.
    let now = clock();
    let mut record = Kept::read(kept);
    match asks {
        Asks::WhenDue if !record.is_due(now) => return Ok(Turn::Rest),
        Asks::WhenDue => {}
        Asks::AtOnce if record.is_asking(now) => return Ok(Turn::Wait(record.asked)),
        Asks::AtOnce if record.is_fresh(now) => return Ok(Turn::Rest),
        // The waits between checks start again from the shortest.
        Asks::AtOnce => record.failures = 0,
    }
    // What the last check came to still shows while this one runs.
    record.settle(now);
    record.unanswered = true;
    record.checks_unanswered = false;
    record.failures = record.failures.saturating_add(1);
    let times = 2_u64.saturating_pow(record.failures).min(MOST);
    record.asked = now;
    // Only an answer starts the checks of one that's over or gone again.
    let again = now.saturating_add(wait.saturating_mul(times));
    record.next = record.next.map(|_| again);
    record.write(kept)?;
    Ok(Turn::Ask(now))
}

/// Writes what `hear` makes of an answer to the check at `asked`, and says whether it did. What
/// was read since is newer, and a pull request that was removed meanwhile keeps nothing.
fn keep(kept: &Path, asked: u64, hear: impl FnOnce(&mut Kept)) -> anyhow::Result<bool> {
    if !kept.join("pr.json").exists() {
        return Ok(false);
    }
    let _lock = lock(kept)?;
    let mut latest = Kept::read(kept);
    if latest.asked != asked {
        return Ok(false);
    }
    hear(&mut latest);
    latest.write(kept)?;
    Ok(true)
}

/// Asks about the pull request kept in the folder `kept` with `ask`, then about the checks of its
/// latest round with `ask_checks`, when `asks` may by `clock`.
pub(super) fn check(
    kept: &Path,
    wait: u64,
    asks: Asks,
    clock: impl Fn() -> u64,
    ask: impl FnOnce(&Link) -> Result<PullRequest, reavr::Error>,
    ask_checks: impl FnOnce(&Link, &str) -> Result<reavr::Checks, reavr::Error>,
) -> anyhow::Result<Checked> {
    let checked = |asked| Checked {
        schema: SCHEMA,
        asked,
    };
    // The lock would make the folder of one that was removed again.
    let Some(record) = state::read_record::<Record>(&kept.join("pr.json"))? else {
        return Ok(checked(false));
    };
    let now = match claim(kept, wait, asks, &clock)? {
        Turn::Ask(now) => now,
        Turn::Wait(asked) => {
            let goes_on = |latest: Kept| latest.asked == asked && latest.is_asking(clock());
            while goes_on(Kept::read(kept)) {
                thread::sleep(LOOKS_EVERY);
            }
            return Ok(checked(false));
        }
        Turn::Rest => return Ok(checked(false)),
    };
    let link: Link = record.pull.url.parse()?;
    let rounds = review::rounds(
        &Space::of_pull(kept.to_path_buf()),
        &record.key,
        &record.folder,
    )?;
    let head = rounds.last().map(|round| round.snapshot.clone());
    let answer = ask(&link);
    let head = head.filter(|_| answer.is_ok());
    let goes_on = keep(kept, now, |latest| match answer {
        Ok(said) => {
            latest.hear(&said, wait);
            latest.checks_unanswered = head.is_some();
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
    })?;
    if let Some(head) = head.filter(|_| goes_on) {
        let read = ask_checks(&link, &head);
        let ended = clock();
        keep(kept, now, |latest| latest.hear_checks(head, read, ended))?;
    }
    Ok(checked(true))
}
