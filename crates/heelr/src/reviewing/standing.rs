//! Where a review stands: what's done, what's left, and whose turn it is. The pane, the panel,
//! and `heelr review show` each print what this gives, so they say the same.

use std::fs;
use std::path::Path;
use std::time::UNIX_EPOCH;

use serde::Serialize;

use super::debt::{self, Debt};
use super::live::Live;
use super::unstarted::GRACE_MS;
use crate::findings::{self, Entry, Reviewer, joined};
use crate::finish::{self, Destination, List};
use crate::fixes;
use crate::git;
use crate::hc::{AgentState, Hc, Role, SPACE_LABEL};
use crate::review::{self, Round, after, worktree_name};
use crate::run;
use crate::state::Space;
use crate::threads::{self, Group, Thread};

/// The most threads the line names. It counts more than that.
const NAMED: usize = 3;

/// Where a review stands.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(rename = "ReviewStanding"))]
pub struct Standing {
    /// What's done, what's left, and whose turn it is, such as `3 fixed since round 6 · nothing
    /// for you to decide`.
    pub line: String,
    /// What a header has in place of `Finish review`, such as `Sent · waiting for round 5`. Null
    /// when finishing the review is what's next.
    pub status: Option<String>,
    /// Whether the worker is working on the changes it owes, as far as Heelr knows.
    pub fixing: bool,
    /// Whether it's working on the engineer's questions, one of which might have just gone.
    pub answering: bool,
    #[serde(skip)]
    #[cfg_attr(test, ts(skip))]
    facts: Facts,
}

/// What the line is worked out from.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Facts {
    worktree: String,
    round: u32,
    /// How many threads the worker fixed since the round.
    fixed: usize,
    /// How many of the engineer's decisions and comments wait to be sent.
    to_send: usize,
    /// How many findings the worker marked fixed with nobody asking.
    marked: usize,
    /// How many of those no verifier judged, which stop the review.
    marked_unverified: usize,
    undecided: Undecided,
    /// The latest round's own findings to decide. Nobody is asked for one until the round is judged.
    found: Undecided,
    /// Whether findings of the round still have no verdict.
    lacks_verdicts: bool,
    /// Whether a verifier has them to judge.
    is_judging: bool,
    /// When the latest agent that the round waits for was started, or the last reviewer finished.
    moved_at: Option<u64>,
    /// How many of the engineer's questions have no answer.
    asked: usize,
    /// The worker that has them to answer, while its run is open.
    asks: Option<Asks>,
    reading: Vec<Reviewer>,
    /// The reviewers whose terminal ended before they finished the round.
    ended: Vec<Reviewer>,
    is_approved: bool,
    owed: Option<Owed>,
    /// Whether the worker delivered work since the round, which the next round reads.
    is_delivered: bool,
}

/// How many findings and answers wait for the engineer.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Undecided {
    count: usize,
    /// How many wait because a verifier couldn't tell.
    unsettled: usize,
    /// How many wait because no verifier judged them. The marked ones are counted apart.
    unverified: usize,
}

impl Undecided {
    fn among<'a>(threads: impl Iterator<Item = &'a Thread> + Clone) -> Self {
        // One that no verifier judged stops the review while the engineer's question waits too.
        let is_unverified = |it: &Thread| it.group != Group::Marked && it.lacks_verdict();
        let count = |is: &dyn Fn(&Thread) -> bool| threads.clone().filter(|it| is(it)).count();
        Self {
            count: count(&|it| it.group == Group::Decide || is_unverified(it)),
            unsettled: count(&Thread::is_unsettled),
            unverified: count(&is_unverified),
        }
    }

    /// Why they wait, to go after how many do. It's empty when there's no more to say.
    fn why(&self, is_approved: bool) -> String {
        let mut reasons = Vec::new();
        if self.unsettled > 0 {
            let which = of_them(self.unsettled, self.count);
            reasons.push(format!("{which}because a verifier couldn't tell"));
        }
        // An approval takes them as they are.
        if self.unverified > 0 && !is_approved {
            let which = of_them(self.unverified, self.count);
            let it = if self.unverified == 1 { "it" } else { "them" };
            reasons.push(format!("{which}because no verifier judged {it}"));
        }
        if reasons.is_empty() {
            return String::new();
        }
        format!(", {}", reasons.join(" and "))
    }
}

/// What the worker of a run still has to do.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Owed {
    run: String,
    /// The threads it hasn't said it fixed, by id. With none, it has the fixes to deliver.
    to_fix: Vec<String>,
    /// Whether the engineer sent any of it. Heelr sent the rest by itself.
    is_given: bool,
    went_at: u64,
    pub(crate) worker: Worker,
}

/// The worker that has a question to answer.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Asks {
    run: String,
    went_at: u64,
    worker: Worker,
}

/// What `hc` says of the worker that was sent something.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Worker {
    /// It works, or `hc` wasn't asked.
    Works,
    Blocked,
    /// It ended its turn.
    Ended,
    /// Its agent failed, or it has no live terminal.
    Stopped,
}

impl Worker {
    const fn of(status: Option<&AgentState>) -> Self {
        match status {
            Some(AgentState::Working | AgentState::Other(_)) => Self::Works,
            Some(AgentState::Blocked) => Self::Blocked,
            Some(AgentState::Idle | AgentState::Done) => Self::Ended,
            Some(AgentState::Error) | None => Self::Stopped,
        }
    }

    /// Takes in what it `reports` at `at`, when it was last sent something at `went_at`.
    const fn hear(&mut self, reports: Self, went_at: u64, at: u64) {
        // An agent takes a moment to start its turn on what it was just sent.
        // A submission that still waits is dated in the future, because it never went.
        let is_fresh = matches!(at.checked_sub(went_at), Some(since) if since < GRACE_MS);
        if matches!(reports, Self::Blocked) || !is_fresh {
            *self = reports;
        }
    }
}

/// The ids, or how many there are when naming each would make the line long.
fn named(ids: &[String]) -> String {
    if ids.len() > NAMED {
        format!("{} threads", ids.len())
    } else {
        joined(ids)
    }
}

/// `part` of the `whole` a line has just counted, such as `1 of them `. It's empty for all of it.
pub(super) fn of_them(part: usize, whole: usize) -> String {
    if part == whole {
        String::new()
    } else {
        format!("{part} of them ")
    }
}

/// The ones of `threads` that the worker hasn't said it fixed, by id.
fn to_fix<'a>(threads: impl IntoIterator<Item = &'a Thread>) -> Vec<String> {
    let left = threads.into_iter().filter(|thread| !thread.fixed);
    left.map(|thread| thread.id.clone()).collect()
}

/// Why an approval would leave the worker with a change to make, from its `debt` and all the
/// review's `threads`. An approval sends each `Leave it` that waits, so that thread isn't owed.
fn refusal(debt: &Debt, threads: &[Thread]) -> Option<String> {
    let owed: Vec<&Thread> = threads
        .iter()
        .filter(|thread| debt.holds(&thread.id) && thread.sends_fix() != Some(false))
        .collect();
    if owed.is_empty() {
        return None;
    }
    Some(match to_fix(owed).as_slice() {
        [] => "the worker hasn't delivered its fixes yet".to_string(),
        ids => format!("the worker still has {} to fix", named(ids)),
    })
}

/// What the worker of the latest round's run owes, with that run. `None` with no open run, which
/// has nobody to make a change.
fn debt_of(
    space: &Space,
    worktree: &str,
    rounds: &[Round],
    entries: Vec<Entry>,
) -> anyhow::Result<Option<(String, Debt)>> {
    let Some(last) = rounds.last() else {
        return Ok(None);
    };
    let Some(run) = fixes::open_run(space, last)? else {
        return Ok(None);
    };
    let debt = debt::at_a_glance(space, worktree, rounds, entries)?;
    Ok(Some((run, debt)))
}

impl Owed {
    /// What the worker of `run` owes, from its `debt` and all the review's `threads`.
    fn of(run: String, debt: &Debt, threads: &[Thread]) -> Option<Self> {
        debt.is_owed().then(|| Self {
            run,
            to_fix: to_fix(threads.iter().filter(|thread| debt.holds(&thread.id))),
            is_given: debt.is_given,
            went_at: debt.went_at,
            worker: Worker::Works,
        })
    }

    pub(crate) fn to_line(&self) -> String {
        let ids = named(&self.to_fix);
        match (self.worker, self.to_fix.is_empty()) {
            (Worker::Works, false) => format!("the worker is fixing {ids}"),
            (Worker::Works, true) => "the worker has its fixes to deliver".to_string(),
            (Worker::Blocked, false) => format!("the worker is blocked, with {ids} to fix"),
            (Worker::Blocked, true) => "the worker is blocked, with fixes to deliver".to_string(),
            (Worker::Ended, false) => format!("the worker ended its turn with {ids} not fixed"),
            (Worker::Ended, true) => "the worker ended its turn without delivering".to_string(),
            (Worker::Stopped, false) => format!("the worker stopped with {ids} not fixed"),
            (Worker::Stopped, true) => "the worker stopped without delivering".to_string(),
        }
    }
}

impl Facts {
    fn to_line(&self) -> String {
        let mut parts = Vec::new();
        if self.is_approved {
            parts.push(format!("you approved round {}", self.round));
        }
        if self.fixed > 0 {
            parts.push(format!("{} fixed since round {}", self.fixed, self.round));
        }
        if self.marked > 0 {
            let mut part = format!("{} marked fixed by the worker", self.marked);
            let unverified = self.marked_unverified;
            if unverified > 0 && !self.is_approved && !self.is_under_way() {
                let which = of_them(unverified, self.marked);
                let it = if unverified == 1 { "it" } else { "them" };
                part += &format!(", {which}for you to decide because no verifier judged {it}");
            }
            parts.push(part);
        }
        if let Some(owed) = &self.owed {
            parts.push(owed.to_line());
        } else if self.is_delivered {
            parts.push("the worker delivered its work".to_string());
        }
        match self.reading.as_slice() {
            [] => {}
            [one] => parts.push(format!("the {} is still reading", one.title())),
            many => parts.push(format!("{} reviewers are still reading", many.len())),
        }
        if let Some(ended) = self.ended_line() {
            parts.push(ended);
        }
        let found = self.not_judged();
        if found.count > 0 {
            parts.push(if self.reading.is_empty() {
                format!("{} found, being verified", found.count)
            } else {
                format!("{} found so far", found.count)
            });
        }
        match self.asked {
            0 => {}
            1 => parts.push("your question has no answer yet".to_string()),
            asked => parts.push(format!("{asked} of your questions have no answer yet")),
        }
        if self.to_send > 0 {
            parts.push(format!("{} for you to send", self.to_send));
        }
        let undecided = Undecided {
            count: self.undecided.count - found.count,
            unsettled: self.undecided.unsettled - found.unsettled,
            unverified: self.undecided.unverified - found.unverified,
        };
        let why = undecided.why(self.is_approved);
        match undecided.count {
            0 if self.is_approved || self.to_send > 0 => {}
            0 if found.count > 0 || self.marked_unverified > 0 => {}
            0 => parts.push("nothing for you to decide".to_string()),
            undecided if self.is_approved => parts.push(format!("{undecided} not decided{why}")),
            undecided => parts.push(format!("{undecided} for you to decide{why}")),
        }
        parts.join(" · ")
    }

    /// Whether a reviewer still reads the round, or a verifier judges it.
    const fn is_under_way(&self) -> bool {
        self.is_judging || !self.reading.is_empty()
    }

    /// The latest round's findings that aren't the engineer's to decide yet, because a reviewer
    /// still reads the round or a verifier judges it.
    fn not_judged(&self) -> Undecided {
        if self.is_under_way() && !self.is_approved {
            self.found
        } else {
            Undecided::default()
        }
    }

    /// Who ended before they finished the round, with how the review goes on while nothing else
    /// says so.
    fn ended_line(&self) -> Option<String> {
        let who = finish::ended_early(&self.ended)?;
        let is_moving = self.is_approved
            || self.is_delivered
            || self.owed.is_some()
            || self.to_send > 0
            || !self.reading.is_empty();
        Some(if is_moving {
            who
        } else {
            format!("{who}: send a fix or approve to go on")
        })
    }

    fn to_status(&self) -> Option<String> {
        if self.to_send > 0 {
            return None;
        }
        if self.is_approved {
            return Some("Approved".to_string());
        }
        let who = match &self.owed {
            Some(owed) => match owed.worker {
                Worker::Works if owed.is_given => "Sent",
                Worker::Works => "Worker fixing",
                Worker::Blocked => "Worker blocked",
                Worker::Ended | Worker::Stopped => return None,
            },
            None if self.is_delivered => "Delivered",
            None => return None,
        };
        Some(format!("{who} · waiting for round {}", self.round + 1))
    }
}

impl Standing {
    fn new(facts: Facts) -> Self {
        Self {
            line: facts.to_line(),
            status: facts.to_status(),
            fixing: matches!(&facts.owed, Some(owed) if owed.worker == Worker::Works),
            answering: matches!(&facts.asks, Some(asks) if asks.worker == Worker::Works),
            facts,
        }
    }

    /// Whether the worker still has a change to make.
    pub(crate) const fn is_owed(&self) -> bool {
        self.facts.owed.is_some()
    }

    /// Says what `hc` knows of the worker and the review's agents in the space with the id
    /// `space` at `at`. The standing stays as it is when `hc` can't answer.
    pub fn ask(&mut self, hc: &impl Hc, space: &str, at: u64) {
        self.ask_worker(hc, space, at);
        if self.awaits_agents()
            && let Ok(live) = Live::of_review(hc, space, &self.facts.worktree)
        {
            self.see_agents(&live, at);
        }
    }

    /// Whether the line rests on an agent of the review that might have ended.
    pub(crate) const fn awaits_agents(&self) -> bool {
        !self.facts.reading.is_empty() || self.facts.lacks_verdicts
    }

    /// Whether it's about round `n`, which is the latest.
    pub(crate) const fn is_of(&self, n: u32) -> bool {
        self.facts.round == n
    }

    /// Whether the round's next agent might have no terminal yet at `at`. Heelr writes an agent's
    /// brief first, and starts a verifier a moment after the last reviewer finishes.
    pub(crate) fn is_between_agents(&self, at: u64) -> bool {
        // A brief can be dated after `at`, because a command reads the time before it reads the round.
        let moved = self.facts.moved_at;
        moved.is_some_and(|moved| at.abs_diff(moved) < GRACE_MS)
    }

    /// Says which of the round's agents have ended by `at`, from the `live` ones.
    pub(crate) fn see_agents(&mut self, live: &Live, at: u64) {
        let is_between = self.is_between_agents(at);
        let mut facts = std::mem::take(&mut self.facts);
        let (worktree, n) = (&facts.worktree, facts.round);
        if is_between {
            facts.is_judging = facts.lacks_verdicts;
        } else {
            (facts.reading, facts.ended) = live.split(worktree, n, &facts.reading);
            facts.is_judging &= live.verifies(worktree, n);
        }
        *self = Self::new(facts);
    }

    /// The part of [`Standing::ask`] about the worker.
    pub(crate) fn ask_worker(&mut self, hc: &impl Hc, space: &str, at: u64) {
        let owes = self.facts.owed.as_ref().map(|owed| &owed.run);
        let Some(run) = owes.or_else(|| self.facts.asks.as_ref().map(|asks| &asks.run)) else {
            return;
        };
        // One listing of the run and not of the space, because a pane asks every few seconds.
        let Ok(listed) = hc.run_terminals(run) else {
            return;
        };
        let mut status = None;
        for listed in listed.iter().filter(|it| !it.is_finished()) {
            let Ok(detail) = hc.terminal(&listed.address) else {
                return;
            };
            if detail.has_role(&Role::Worker) && detail.has_label(SPACE_LABEL, space) {
                status = detail.status.map(|reported| reported.state);
            }
        }
        self.see(status.as_ref(), at);
    }

    /// [`Standing::ask_worker`], for a caller that has the worker's `status`.
    pub(crate) fn see(&mut self, status: Option<&AgentState>, at: u64) {
        let reports = Worker::of(status);
        if let Some(owed) = &mut self.facts.owed {
            owed.worker.hear(reports, owed.went_at, at);
        }
        if let Some(asks) = &mut self.facts.asks {
            asks.worker.hear(reports, asks.went_at, at);
        }
        let facts = std::mem::take(&mut self.facts);
        *self = Self::new(facts);
    }
}

/// What the worker of `run`, which reports `status` at `at`, still has to do. It reads less than
/// [`standing_of_run`], because it doesn't compare the live work.
pub(crate) fn owed_by(
    space: &Space,
    run: &str,
    status: Option<&AgentState>,
    at: u64,
) -> anyhow::Result<Option<Owed>> {
    let Some(root) = fixes::delivered_at(space, run)? else {
        return Ok(None);
    };
    let worktree = worktree_name(&root);
    let rounds = review::rounds(space, &worktree, &root)?;
    let entries = findings::entries(space, &worktree)?;
    // `threads_of` starts git for each round, to say what this doesn't ask.
    let threads = threads::all(&entries, &Default::default());
    let debt = debt_of(space, &worktree, &rounds, entries)?;
    let mut standing = Standing::new(Facts {
        owed: debt.and_then(|(run, debt)| Owed::of(run, &debt, &threads)),
        ..Facts::default()
    });
    standing.see(status, at);
    Ok(standing.facts.owed)
}

/// When the file at `path` was written. None when it isn't there, or its time can't be read.
fn written_at(path: &Path) -> Option<u64> {
    let written = fs::metadata(path).and_then(|file| file.modified()).ok()?;
    let since = written.duration_since(UNIX_EPOCH).ok()?;
    u64::try_from(since.as_millis()).ok()
}

/// Where the review of `worktree` stands, whose `reading` still read its latest round. It also marks
/// the button of `list`, its finish list, when an approval now would leave a change unmade.
///
/// # Errors
///
/// Returns [`crate::error::Error::State`] when a log or a file of the review can't be read, and
/// the error `git` reports when it can't compare the work.
pub(crate) fn standing(
    space: &Space,
    worktree: &str,
    rounds: &[Round],
    entries: Vec<Entry>,
    threads: &[Thread],
    list: &mut List,
    reading: Vec<Reviewer>,
) -> anyhow::Result<Standing> {
    let Some(last) = rounds.last() else {
        return Ok(Standing::new(Facts::default()));
    };
    let is_approved = finish::approved(&entries, last.n).is_some();
    let debt = debt_of(space, worktree, rounds, entries)?;
    if let Some(button) = &mut list.button
        && button.approves
    {
        button.owed = debt.as_ref().and_then(|(_, debt)| refusal(debt, threads));
    }
    let asked = threads.iter().filter(|it| it.asking);
    let asked_at = asked.filter_map(|it| it.asked_at).max();
    let asks = debt.as_ref().zip(asked_at).map(|((run, _), went_at)| Asks {
        run: run.clone(),
        went_at,
        worker: Worker::Works,
    });
    let owed = debt.and_then(|(run, debt)| Owed::of(run, &debt, threads));
    let (judged, done) = findings::threads(space, worktree, last.n)?;
    let lacks_verdicts = judged.iter().any(findings::Judged::awaits_verdict);
    let verifier = space.verifier_brief(worktree, last.n);
    let moved_at = if reading.is_empty() {
        let finished = done.iter().map(|done| done.at);
        finished.chain(written_at(&verifier)).max()
    } else {
        let briefs = reading
            .iter()
            .map(|it| space.reviewer_brief(worktree, last.n, *it));
        briefs.filter_map(|brief| written_at(&brief)).max()
    };
    let of_round = |it: &&Thread| it.round == last.n && it.finding.is_some();
    let count = |is: fn(&Thread) -> bool| threads.iter().filter(|thread| is(thread)).count();
    Ok(Standing::new(Facts {
        worktree: worktree.to_string(),
        round: last.n,
        fixed: after::fixed_since(last, threads)
            .filter(|thread| thread.group != Group::Marked)
            .count(),
        to_send: list
            .groups
            .iter()
            .filter(|group| group.to == Destination::Author)
            .map(|group| group.items.len())
            .sum(),
        marked: count(|it| it.group == Group::Marked),
        marked_unverified: count(|it| it.group == Group::Marked && it.lacks_verdict()),
        undecided: Undecided::among(threads.iter()),
        found: Undecided::among(threads.iter().filter(of_round)),
        lacks_verdicts,
        is_judging: lacks_verdicts && verifier.exists(),
        moved_at,
        asked: count(|it| it.asking),
        asks,
        reading,
        ended: Vec::new(),
        is_approved,
        is_delivered: owed.is_none() && has_unread_delivery(space, last)?,
        owed,
    }))
}

/// Where the review of the work that `run` last delivered stands, while its worker reports
/// `status`. `None` when it has no review.
///
/// # Errors
///
/// Returns what [`standing`] does.
pub(crate) fn standing_of_run(
    space: &Space,
    run: &str,
    status: Option<&AgentState>,
    at: u64,
) -> anyhow::Result<Option<Standing>> {
    let Some(root) = fixes::delivered_at(space, run)? else {
        return Ok(None);
    };
    let worktree = worktree_name(&root);
    let rounds = review::rounds(space, &worktree, &root)?;
    if rounds.is_empty() {
        return Ok(None);
    }
    let (_, mut standing) = finish::read(space, &worktree, &rounds)?;
    standing.see(status, at);
    Ok(Some(standing))
}

/// Why an approval of the latest of `rounds` would leave its worker with a change to make.
/// `None` when it wouldn't. `entries` and `threads` are all the review's.
///
/// # Errors
///
/// Returns what [`standing`] does.
pub(crate) fn owed(
    space: &Space,
    worktree: &str,
    rounds: &[Round],
    entries: Vec<Entry>,
    threads: &[Thread],
) -> anyhow::Result<Option<String>> {
    let debt = debt_of(space, worktree, rounds, entries)?;
    Ok(debt.and_then(|(_, debt)| refusal(&debt, threads)))
}

/// Whether the next round opens for the last delivery once its worker ends its turn: it came after
/// `round`, its run is open and reviewed, and it and the live work differ from the round's.
fn has_unread_delivery(space: &Space, round: &Round) -> anyhow::Result<bool> {
    let delivered = fixes::delivered_in(space, &round.root)?;
    let last = delivered.first().filter(|last| last.at > round.at);
    let Some((last, tree)) = last.and_then(|last| last.tree.as_ref().map(|tree| (last, tree)))
    else {
        return Ok(false);
    };
    // Git might have pruned the tree, and the review is there to read without it.
    let changes = git::changes(&round.root, &round.snapshot, tree);
    Ok(round.change().sends()
        && changes.is_ok_and(|changes| !changes.is_empty())
        && run::done_at(space, &last.run)?.is_none()
        && super::expected(space, &last.run)
        && after::is_live_changed(space, round).unwrap_or(false))
}

#[cfg(test)]
mod tests {
    use std::assert_matches;
    use std::fs;

    use tempfile::TempDir;

    use super::super::fixture::{
        commit_settings, confirmed, deliver_a_fix, deliver_as, next_round, progress_at,
        reviewer_done_first, rounds_of, verifier_of, watcher, with_worker,
    };
    use super::super::{of_run, turn_ended};
    use super::*;
    use crate::decisions::{Relay, relay};
    use crate::error::{Error, error_of};
    use crate::findings::Proposal;
    use crate::findings::fixture::reply_as_asked;
    use crate::fixes::fixture::worker;
    use crate::git::fixture::run;
    use crate::hc::fake::{FakeHc, reported};
    use crate::record::Action;
    use crate::reviewer::fixture::{name_of, reviewed};
    use crate::run::Progress;
    use crate::submit::fixture::{approve, approve_anyway, send};
    use crate::threads::fixture::{answered, comment, decide, delivered, log};

    const FIXING: &str = "the worker is fixing F1 · nothing for you to decide";

    fn standing_in(space: &Space, repo: &TempDir) -> Standing {
        let rounds = rounds_of(space, repo);
        finish::read(space, &name_of(repo), &rounds).unwrap().1
    }

    fn stands(space: &Space, repo: &TempDir) -> (String, Option<String>) {
        let standing = standing_in(space, repo);
        (standing.line, standing.status)
    }

    fn says(line: &str, status: Option<&str>) -> (String, Option<String>) {
        (line.to_string(), status.map(str::to_string))
    }

    /// A review whose round 1 Heelr handed back to the worker by itself, at 9.
    fn handed_back() -> (TempDir, TempDir, Space) {
        let (state, repo, space) = confirmed();
        turn_ended(&with_worker(), &space, "sp1", &verifier_of(&repo), None, 9);
        (state, repo, space)
    }

    #[test]
    fn findings_heelr_sent_are_the_workers_turn_and_no_approval_takes_them() {
        let (_state, repo, space) = handed_back();

        let fixing = stands(&space, &repo);
        let refused = approve(&with_worker(), &space, repo.path(), 10);
        let list = finish::of(&space, repo.path()).unwrap();

        assert_eq!(
            fixing,
            says(FIXING, Some("Worker fixing · waiting for round 2"))
        );
        assert_matches!(
            error_of(&refused),
            Some(Error::StillOwed { owed }) if owed == "the worker still has F1 to fix"
        );
        assert!(
            list.to_text().contains(&format!(
                "\nthe worker still has F1 to fix\nApprove round 1: `heelr review approve --anyway --seen {}`",
                list.stamp
            )),
            "{}",
            list.to_text()
        );
        assert_eq!(
            finish::approved(&findings::entries(&space, &name_of(&repo)).unwrap(), 1),
            None
        );
    }

    #[test]
    fn an_approval_all_the_same_says_what_the_worker_still_has() {
        let (_state, repo, space) = handed_back();

        approve_anyway(&with_worker(), &space, repo.path(), 10).unwrap();

        assert_eq!(
            stands(&space, &repo),
            says(
                "you approved round 1 · the worker is fixing F1",
                Some("Approved")
            )
        );
    }

    #[test]
    fn a_submission_waits_for_the_next_round_until_there_is_more_to_send() {
        let (_state, repo, space) = delivered();
        comment(&space, &repo, "name this");
        let before = stands(&space, &repo);

        send(&with_worker(), &space, repo.path(), 9).unwrap();
        let sent = stands(&space, &repo);
        comment(&space, &repo, "and this");
        let more = stands(&space, &repo);

        assert_eq!(before, says("1 for you to send", None));
        assert_eq!(
            sent,
            says(
                "the worker is fixing C1 · nothing for you to decide",
                Some("Sent · waiting for round 2")
            )
        );
        assert_eq!(
            more,
            says("the worker is fixing C1 · 1 for you to send", None)
        );
    }

    #[test]
    fn a_fix_is_the_workers_to_deliver_and_then_waits_for_its_round() {
        let (_state, repo, space) = handed_back();

        reply_as_asked(&space, repo.path(), "F1", Proposal::Fixed, "done", 10).unwrap();
        let fixed = stands(&space, &repo);
        let refused = approve(&with_worker(), &space, repo.path(), 10);
        deliver_a_fix(&space, &repo, 11);
        let unread = stands(&space, &repo);
        next_round(&space, &repo, 12);
        let read = stands(&space, &repo);

        assert_eq!(
            fixed,
            says(
                "1 fixed since round 1 · the worker has its fixes to deliver · nothing for you to decide",
                Some("Worker fixing · waiting for round 2")
            )
        );
        assert_matches!(
            error_of(&refused),
            Some(Error::StillOwed { owed }) if owed == "the worker hasn't delivered its fixes yet"
        );
        assert_eq!(
            unread,
            says(
                "1 fixed since round 1 · the worker delivered its work · nothing for you to decide",
                Some("Delivered · waiting for round 2")
            )
        );
        assert_eq!(read, says("nothing for you to decide", None));
    }

    /// Whether the review says a delivery waits for round 2, and whether the watcher opens it.
    /// The base's `.heelr.json` holds `settings`, and `later` runs after the delivery of `work`.
    fn waits_and_opens(
        settings: &str,
        work: impl Fn(&TempDir),
        later: impl Fn(&TempDir),
    ) -> (bool, bool) {
        let (_state, repo, space) = super::super::fixture::delivered();
        commit_settings(&repo, settings);
        next_round(&space, &repo, 5);
        work(&repo);
        deliver_as("fix-anchors", &space, &repo, 9);
        later(&repo);
        let status = stands(&space, &repo).1;
        of_run(&watcher(), &space, "sp1", "fix-anchors", 10);
        let waits = status.as_deref() == Some("Delivered · waiting for round 2");
        assert_eq!(status.is_some(), waits, "{status:?}");
        (waits, rounds_of(&space, &repo).len() == 2)
    }

    #[test]
    fn a_delivery_waits_for_a_round_exactly_when_the_watcher_opens_one() {
        let edit = |repo: &TempDir| fs::write(repo.path().join("work.txt"), "alpha\n").unwrap();
        let undo = |repo: &TempDir| {
            run(repo.path(), &["checkout", "--quiet", "--", "."]);
            run(repo.path(), &["clean", "--quiet", "--force", "-d"]);
        };
        let commit = |repo: &TempDir| {
            run(repo.path(), &["add", "--all"]);
            run(repo.path(), &["commit", "--quiet", "--message", "work"]);
        };
        let off = r#"{"review": false}"#;

        let put_back = |repo: &TempDir| {
            fs::write(repo.path().join("work.txt"), "alpha\nbeta\n").unwrap();
        };
        let nothing = |_: &TempDir| {};
        let on =
            |work: &dyn Fn(&TempDir), later: &dyn Fn(&TempDir)| waits_and_opens("{}", work, later);

        assert_eq!(on(&edit, &nothing), (true, true), "changed");
        assert_eq!(on(&undo, &nothing), (true, true), "undone");
        assert_eq!(on(&nothing, &nothing), (false, false), "the same");
        assert_eq!(on(&commit, &nothing), (false, false), "committed");
        assert_eq!(on(&edit, &commit), (true, true), "committed later");
        assert_eq!(on(&edit, &put_back), (false, false), "put back later");
        assert_eq!(
            waits_and_opens(off, edit, nothing),
            (false, false),
            "reviews off"
        );
    }

    fn end_run(space: &Space) {
        let done = crate::watch::News {
            at: 10,
            kind: crate::watch::Kind::Done,
            run: "fix-anchors".to_string(),
            address: "t3".to_string(),
            detail: None,
        };
        space.news().append(&done).unwrap();
    }

    #[test]
    fn a_delivery_of_a_run_that_is_done_waits_for_no_round() {
        let (_state, repo, space) = delivered();
        deliver_a_fix(&space, &repo, 9);
        end_run(&space);

        assert_eq!(
            stands(&space, &repo),
            says("nothing for you to decide", None)
        );
    }

    #[test]
    fn a_delivery_whose_tree_git_pruned_leaves_the_review_readable() {
        let (_state, repo, space) = delivered();
        let pruned = Progress {
            tree: Some("0123456789012345678901234567890123456789".to_string()),
            ..progress_at(repo.path(), 9)
        };
        space.progress().append(&pruned).unwrap();

        let shown = review::show(&space, "sp1", repo.path()).unwrap();

        assert_eq!(shown.standing.unwrap().line, "nothing for you to decide");
        assert!(finish::of(&space, repo.path()).unwrap().button.is_some());
    }

    #[test]
    fn a_fix_the_drover_passed_on_is_the_workers_turn() {
        let (_state, repo, space) = answered(Proposal::WillChange);
        let before = stands(&space, &repo);

        let words = Relay {
            action: Action::Fix,
            words: "y, fix C1".to_string(),
            passed_on: true,
        };
        relay(&space, repo.path(), "C1", &words, 9).unwrap();

        assert_eq!(before, says("1 for you to decide", None));
        assert_eq!(
            stands(&space, &repo),
            says(
                "the worker is fixing C1 · nothing for you to decide",
                Some("Sent · waiting for round 2")
            )
        );
    }

    #[test]
    fn a_leave_it_that_waits_settles_what_an_approval_would_leave() {
        let (_state, repo, space) = handed_back();
        decide(&space, &repo, "F1", Action::Leave);

        approve(&with_worker(), &space, repo.path(), 10).unwrap();

        let status = stands(&space, &repo).1;
        assert_eq!(status.as_deref(), Some("Approved"));
    }

    #[test]
    fn a_review_with_no_open_run_has_nobody_to_wait_for() {
        let (_state, repo, space) = reviewed();
        comment(&space, &repo, "name this");
        send(&with_worker(), &space, repo.path(), 9).unwrap();

        let stands = stands(&space, &repo);
        let approved = approve(&with_worker(), &space, repo.path(), 10);

        assert_eq!(stands, says("nothing for you to decide", None));
        assert!(approved.is_ok(), "{approved:?}");
    }

    #[test]
    fn a_round_that_is_still_read_says_who_reads_it() {
        let (_state, repo, space) = reviewer_done_first();

        assert_eq!(
            stands(&space, &repo),
            says(
                "the security reviewer is still reading · 1 found so far",
                None
            )
        );
    }

    /// What the review says once its worker, given F1 at 9, reports `state` at `at`.
    fn seen(state: Option<&str>, at: u64) -> (String, Option<String>) {
        let (_state, repo, space) = handed_back();
        let mut standing = standing_in(&space, &repo);
        let state = state.map(|state| reported(state).state);
        standing.see(state.as_ref(), at);
        (standing.line, standing.status)
    }

    /// When a worker that got its work at 9 has had time to start.
    const LATER: u64 = 9 + GRACE_MS;

    #[test]
    fn a_worker_that_stopped_gives_the_engineer_the_next_step_and_says_so() {
        let line = |how: &str| {
            says(
                &format!("the worker {how} with F1 not fixed · nothing for you to decide"),
                None,
            )
        };

        assert_eq!(seen(Some("done"), LATER), line("ended its turn"));
        assert_eq!(seen(Some("idle"), LATER), line("ended its turn"));
        assert_eq!(seen(Some("error"), LATER), line("stopped"));
        assert_eq!(seen(None, LATER), line("stopped"));
    }

    #[test]
    fn a_worker_that_works_or_was_just_sent_its_work_keeps_its_turn() {
        let fixing = says(FIXING, Some("Worker fixing · waiting for round 2"));

        assert_eq!(seen(Some("working"), LATER), fixing);
        assert_eq!(seen(Some("done"), LATER - 1), fixing);
        assert_eq!(
            seen(Some("blocked"), 10),
            says(
                "the worker is blocked, with F1 to fix · nothing for you to decide",
                Some("Worker blocked · waiting for round 2")
            )
        );
    }

    #[test]
    fn a_submission_that_never_went_leaves_an_ended_worker_no_turn() {
        let (_state, repo, space) = delivered();
        comment(&space, &repo, "name this");
        let mut hc = with_worker();
        hc.terminals.last_mut().unwrap().status = Some(reported("blocked"));
        send(&hc, &space, repo.path(), 9).unwrap();
        let line = |state: Option<&str>| {
            let mut standing = standing_in(&space, &repo);
            standing.see(state.map(|state| reported(state).state).as_ref(), 10);
            (standing.line, standing.status)
        };
        let over = |how: &str| {
            says(
                &format!("the worker {how} with C1 not fixed · nothing for you to decide"),
                None,
            )
        };

        assert_eq!(line(Some("done")), over("ended its turn"));
        assert_eq!(line(None), over("stopped"));
        assert_eq!(
            line(Some("blocked")).1.as_deref(),
            Some("Worker blocked · waiting for round 2")
        );
    }

    /// Asks the worker about `on` at [`LATER`].
    fn question(space: &Space, repo: &TempDir, on: &str) {
        let asked = r#"{"record":"follow-up","on":"ID","at":AT,"body":"why?","asked":true}"#;
        let asked = asked.replace("ID", on).replace("AT", &LATER.to_string());
        log(space, repo, &[&asked]);
    }

    /// Whether the worker is fixing and answering, once it reports `state` at `at`.
    fn works(space: &Space, repo: &TempDir, state: Option<&str>, at: u64) -> (bool, bool) {
        let mut standing = standing_in(space, repo);
        standing.see(state.map(|state| reported(state).state).as_ref(), at);
        (standing.fixing, standing.answering)
    }

    #[test]
    fn a_worker_is_fixing_and_answering_only_while_it_works_or_was_just_sent_each() {
        let (_state, repo, space) = handed_back();
        question(&space, &repo, "F1");

        for (state, at, on) in [
            (Some("idle"), LATER - 1, (true, false)),
            (Some("idle"), LATER, (false, true)),
            (Some("working"), LATER, (true, true)),
            (Some("blocked"), LATER, (false, false)),
            (Some("done"), LATER + GRACE_MS, (false, false)),
            (None, LATER + GRACE_MS, (false, false)),
        ] {
            assert_eq!(works(&space, &repo, state, at), on, "{state:?} at {at}");
        }
        end_run(&space);
        assert_eq!(works(&space, &repo, Some("working"), LATER), (false, false));
    }

    #[test]
    fn ask_reads_the_worker_for_a_question_alone() {
        let (_state, repo, space) = answered(Proposal::Wontfix);
        let before = works(&space, &repo, Some("working"), LATER);
        question(&space, &repo, "C1");
        let mut hc = with_worker();
        hc.terminals.last_mut().unwrap().status = Some(reported("done"));
        let mut standing = standing_in(&space, &repo);

        assert_eq!((before, standing.answering), ((false, false), true));
        standing.ask(&hc, "sp1", LATER + GRACE_MS);
        assert!(!standing.answering);
    }

    /// The header's status once `hc`, which has `terminals`, is asked about the worker.
    fn asked(change: impl Fn(&mut FakeHc)) -> Option<String> {
        let (_state, repo, space) = handed_back();
        let mut hc = with_worker();
        hc.terminals.last_mut().unwrap().status = Some(reported("working"));
        change(&mut hc);
        let mut standing = standing_in(&space, &repo);
        standing.ask(&hc, "sp1", LATER);
        standing.status
    }

    #[test]
    fn ask_reads_the_live_worker_of_this_space_alone() {
        let waits = Some("Worker fixing · waiting for round 2".to_string());

        let works = asked(|_| {});
        let ended = asked(|hc| hc.terminals.last_mut().unwrap().status = Some(reported("done")));
        let finished = asked(|hc| {
            hc.terminals.last_mut().unwrap().state = Some("finished".to_string());
        });
        let elsewhere = asked(|hc| {
            let worker = hc.terminals.last_mut().unwrap();
            worker.labels.insert(SPACE_LABEL.into(), "sp2".into());
        });
        let beside_an_old_one = asked(|hc| {
            let mut old = worker("t2", "fix-anchors");
            old.state = Some("finished".to_string());
            hc.terminals.push(old);
        });
        let unanswered = asked(|hc| hc.refuse_get.set(true));

        assert_eq!(
            [works, beside_an_old_one, unanswered],
            [(); 3].map(|()| waits.clone())
        );
        assert_eq!([ended, finished, elsewhere], [None, None, None]);
    }

    #[test]
    fn standing_of_run_gives_the_line_of_the_runs_own_review() {
        let (_state, _repo, space) = handed_back();

        let line = |run: &str| {
            let state = reported("working").state;
            let standing = standing_of_run(&space, run, Some(&state), LATER).unwrap();
            standing.map(|standing| standing.line)
        };

        assert_eq!(line("fix-anchors").as_deref(), Some(FIXING));
        assert_eq!(line("other-work"), None);
    }

    #[test]
    fn the_line_says_which_marks_no_verifier_judged_unless_the_round_is_under_way_or_approved() {
        let facts = Facts {
            round: 2,
            marked: 3,
            marked_unverified: 2,
            ..Facts::default()
        };
        let reading = Facts {
            reading: vec![Reviewer::Security],
            ..facts.clone()
        };
        let approved = Facts {
            is_approved: true,
            ..facts.clone()
        };

        assert_eq!(
            facts.to_line(),
            "3 marked fixed by the worker, 2 of them for you to decide because no verifier judged them"
        );
        assert_eq!(
            reading.to_line(),
            "3 marked fixed by the worker · the security reviewer is still reading"
        );
        assert_eq!(
            approved.to_line(),
            "you approved round 2 · 3 marked fixed by the worker"
        );
    }

    #[test]
    fn the_line_says_why_each_finding_waits_until_the_engineer_approves() {
        let waits = |unsettled, is_approved| {
            let undecided = Undecided {
                count: 4,
                unsettled,
                unverified: 2,
            };
            let facts = Facts {
                undecided,
                is_approved,
                ..Facts::default()
            };
            facts.to_line()
        };

        assert_eq!(
            waits(1, false),
            "4 for you to decide, 1 of them because a verifier couldn't tell and 2 of them because no verifier judged them"
        );
        assert_eq!(
            waits(0, false),
            "4 for you to decide, 2 of them because no verifier judged them"
        );
        assert_eq!(waits(0, true), "you approved round 0 · 4 not decided");
    }

    #[test]
    fn the_line_counts_the_threads_when_there_are_many_and_the_readers_and_questions() {
        let ids = |n: u32| (1..=n).map(|n| format!("F{n}")).collect::<Vec<_>>();
        let facts = |facts: Facts| facts.to_line();

        assert_eq!(named(&ids(3)), "F1, F2, and F3");
        assert_eq!(named(&ids(4)), "4 threads");
        assert_eq!(
            facts(Facts {
                reading: vec![Reviewer::Security, Reviewer::Standards],
                asked: 1,
                undecided: Undecided {
                    count: 2,
                    unsettled: 0,
                    unverified: 0,
                },
                ..Facts::default()
            }),
            "2 reviewers are still reading · your question has no answer yet · 2 for you to decide"
        );
        assert_eq!(
            facts(Facts {
                round: 4,
                asked: 2,
                undecided: Undecided {
                    count: 1,
                    unsettled: 0,
                    unverified: 0,
                },
                is_approved: true,
                marked: 1,
                ..Facts::default()
            }),
            "you approved round 4 · 1 marked fixed by the worker · 2 of your questions have no answer yet · 1 not decided"
        );
    }
}
