//! Turns a space's events into news. It holds what each worker last did, so a status
//! that repeats makes no news.

use std::collections::{BTreeMap, BTreeSet};

use super::news::{Kind, News};
use crate::hc::{
    AgentState, DONE_LABEL, Detail, Event, PROGRESS_LABEL, RUN_LABEL, Reported, Role, VERDICT_LABEL,
};
use crate::reach::Reach;
use crate::reviewing::{Late, NOT_STARTED, Unsettled};
use crate::run::{Delivery, Progress};

/// How far a run has got, as the watcher last saw it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    Working,
    /// The worker ended its turn after `heelr run deliver`.
    Ready,
    /// The worker ended its turn without `heelr run deliver`. A run that only reads
    /// is finished then, and any other isn't.
    TurnEnded,
    NeedsYou,
    Failed,
    /// `heelr run done` recorded that the run is over.
    Done,
}

impl Phase {
    /// Whether the worker has work in hand, so a status that stops coming means trouble.
    const fn is_busy(self) -> bool {
        matches!(self, Self::Working | Self::NeedsYou)
    }

    /// Whether the run has ended, so its terminal going is no news.
    const fn is_over(self) -> bool {
        matches!(self, Self::Ready | Self::Failed | Self::Done)
    }
}

impl From<Kind> for Phase {
    fn from(kind: Kind) -> Self {
        match kind {
            // A review reads what the worker delivered, and the engineer's verdict is on a
            // round of it, so the run's own phase stays. Work the engineer sent is the
            // worker's until its status says it took it.
            Kind::Ready
            | Kind::Reviewing
            | Kind::ReviewStopped
            | Kind::Approved
            | Kind::ConfirmedLate
            | Kind::Unsettled
            | Kind::ChangesRequested
            | Kind::WorkSent => Self::Ready,
            Kind::TurnEnded => Self::TurnEnded,
            Kind::NeedsYou => Self::NeedsYou,
            Kind::Failed => Self::Failed,
            Kind::WorkingAgain => Self::Working,
            // The drover's end is recorded under an empty run, which no worker has, and a
            // setting's news is no run's.
            Kind::Done | Kind::DroverEnded | Kind::Setting => Self::Done,
        }
    }
}

/// Whether a worker reported progress since its run's last news. `heelr run status` and
/// `heelr run deliver` both set the `heelr.progress` label, so the events say so in order.
/// The order matters: a worker's clock and the watcher's can't be compared, because the
/// watcher stamps news when it handles an event, which can be late.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Progressed {
    /// The watcher wasn't following when the run last made news, so only the two logs'
    /// times can say.
    Unknown,
    No,
    Yes,
}

struct Tracked {
    run: String,
    /// `None` until the worker reports something that counts.
    phase: Option<Phase>,
    /// The worker's `heelr.progress` label, which changes with each report.
    progress: Option<String>,
    progressed: Progressed,
    /// A turn on a ready run, while no news says so yet. A turn that leaves the work as
    /// it was delivered, such as one that answers the engineer, keeps the run ready and
    /// makes no news.
    held: Option<Held>,
    /// How many turns `hc` counts the worker has ended: what its last listing said, and
    /// one more for each status since that took it from working, as `hc` counts them.
    /// `None` until a listing says.
    turns: Option<u64>,
    /// Whether the worker's last status said it was working.
    working: bool,
}

/// A turn on a ready run whose news waits for the turn to end.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Held {
    /// When the turn started, for its `working-again` news. `None` for a worker's first
    /// turn, which is its start and makes none.
    working_again: Option<u64>,
}

/// What the tracker knows of a terminal before it takes it.
enum Known {
    /// The tracker already followed it.
    Followed(Tracked),
    /// It has just started, so nothing in the log is about it.
    New,
    /// It was live before this watcher followed it, so the log says how far its run got.
    Logged,
}

/// The last news of a run.
#[derive(Debug, Clone)]
struct Recorded {
    kind: Kind,
    phase: Phase,
    at: u64,
    /// The worker's terminal.
    address: String,
    detail: Option<String>,
}

impl Recorded {
    fn of(news: &News) -> Self {
        Self {
            kind: news.kind,
            phase: news.kind.into(),
            at: news.at,
            address: news.address.clone(),
            detail: news.detail.clone(),
        }
    }

    /// Whether it says that the run's review couldn't start.
    fn could_not_start(&self) -> bool {
        let detail = self.detail.as_deref().unwrap_or_default();
        self.kind == Kind::ReviewStopped && detail.starts_with(NOT_STARTED)
    }
}

/// What the tracker asks about a space's runs: at a snapshot, when a turn, a terminal, or a
/// review ends, when a ready run's worker starts a turn, and at a heartbeat while a paused
/// turn waits. An answer can read whole logs and start git.
pub trait Runs {
    /// The last delivery of `run`, while it stands, as [`crate::run::last_delivery`] says.
    /// Finding it reads the progress log, and when a status follows the delivery, the news
    /// log and the work too.
    fn delivery(&mut self, run: &str) -> Option<Delivery>;

    /// Whether the work that `delivered` records is still as `heelr run deliver` left it.
    /// `None` when nothing can say.
    fn unchanged(&mut self, delivered: &Progress) -> Option<bool>;

    /// When `heelr run done` recorded that `run` is over, if its last news is that record
    /// and its worker reported nothing after it. A run that reuses the name starts with a
    /// progress record, so an earlier run's `done` doesn't count for it.
    fn done(&mut self, run: &str) -> Option<u64>;

    /// Why the review of `run` stops, when its worker says it fixed something and the work is
    /// as it was delivered.
    fn claimed(&mut self, run: &str) -> Option<String>;

    /// What the worker of `run` was given to change and left, as it ends its turn.
    fn owes(&mut self, run: &str) -> Option<String>;

    /// Whether the space is paused, and the last of the `turns` that the agent in `address`
    /// has ended is the one `heelr pause` stopped.
    fn stopped(&mut self, address: &str, turns: u64) -> bool;
}

/// The runs a tracker asks about.
pub type Latest<'a> = &'a mut dyn Runs;

/// Turns the space's events into news. It holds what each worker last did, so a status
/// that repeats makes no news.
#[derive(Default)]
pub struct Tracker {
    /// The workers, by terminal address.
    workers: BTreeMap<String, Tracked>,
    /// The last news of each run, from the log and from this tracker.
    recorded: BTreeMap<String, Recorded>,
    /// The news each run had when the engineer sent its worker work, while its last news
    /// says so. The turn that leaves the work as it was delivered makes that news again.
    sent_over: BTreeMap<String, Recorded>,
    /// Where the latest work the engineer sent each run found its worker, while the run's
    /// last news says it was sent work.
    reaches: BTreeMap<String, Reach>,
    /// What each run's news has said was confirmed since its last approval, so it's news once.
    late: BTreeMap<String, BTreeSet<String>>,
    drover: Option<String>,
    /// The last drover the space had, which stays when that drover ends.
    last_drover: Option<String>,
    /// When the news last said the drover in each terminal ended, so a snapshot that still
    /// lists a finished drover makes no second piece of news.
    drovers_ended: BTreeMap<String, u64>,
    /// Whether the drover is one the tracker hasn't told its caller about.
    new_drover: bool,
    /// Whether the drover has its task. A request typed before then would arrive ahead
    /// of the task, or in a dialogue the agent shows as it starts.
    drover_settled: bool,
    /// The workers whose status went while they had work in hand, with how many
    /// heartbeats have passed since.
    cleared: BTreeMap<String, u8>,
    /// The workers whose turn `heelr pause` ended, by terminal address, until they report
    /// something else or [`Tracker::settle`] takes the end of that turn as their own.
    stopped: BTreeMap<String, Stopped>,
    /// The last `heelr.verdict` label of each terminal that carries one.
    verdicts: BTreeMap<String, String>,
    /// Whether a terminal's `heelr.verdict` label changed since this was last asked.
    new_verdict: bool,
}

/// The end of a turn that `heelr pause` stopped, which makes no news while the worker waits
/// for `heelr resume`.
struct Stopped {
    status: Reported,
    /// How many turns the worker had ended, as [`report`] takes them.
    turns: u64,
    /// How many turns `hc` counted with the stopped one, as [`Tracked::turns`] does, so a
    /// later turn's end isn't taken for a repeat of this one.
    counted: Option<u64>,
    /// How many heartbeats have passed since the worker stopped waiting for the resume.
    beats: u8,
}

/// Whether a terminal's `heelr.verdict` label says `heelr review send` recorded a verdict
/// since the label was `last`. A `labels` event carries every label the terminal has, and
/// the Herdr app sets its own often, so only a new value of this one counts.
fn verdict_changed(last: Option<&String>, now: Option<&String>) -> bool {
    now.is_some() && now != last
}

/// How the news starts that a turn on a ready run left a change the worker was given undone.
const LEFT_UNDONE: &str = "the worker ended its turn with";

/// What a failed run's news says when its agent stopped reporting and its terminal lives
/// on. On Linux and macOS, `hc` clears a status when the shell comes back to the front.
const STOPPED_REPORTING: &str = "its agent stopped reporting";

/// What the news of a turn that ended says when the turn changed the work of a run that
/// was ready.
const WORK_CHANGED: &str = "its work changed since it was delivered";

/// What the news says when the turn on work the engineer sent left the run as it was.
const AS_DELIVERED: &str = "its worker's turn left the work as it was delivered";

/// What a failed run's news says when its terminal went while the watcher wasn't told.
const TERMINAL_GONE: &str = "its terminal is gone";

/// How many heartbeats a cleared status waits for the event that explains it. `hc` clears
/// a status just before a terminal ends, and a heartbeat's timer can fire between the
/// two, so one heartbeat isn't enough. Two are 15 to 30 seconds.
const CLEARED_HEARTBEATS: u8 = 2;

/// How many heartbeats after `heelr resume` a stopped worker has to start a turn, before the
/// end of its last one is news. Its status can arrive after the first, so one isn't enough.
const RESUMED_HEARTBEATS: u8 = 2;

/// How a terminal's program ended, for a failed run's news.
fn ended(exit_code: Option<i32>, reason: Option<String>) -> String {
    match (exit_code, reason) {
        (Some(code), _) => format!("exited with code {code}"),
        (None, Some(reason)) => reason,
        (None, None) => "ended".to_string(),
    }
}

/// Whether a status says its agent is working.
fn is_working(status: Option<&Reported>) -> bool {
    status.is_some_and(|status| status.state == AgentState::Working)
}

/// Counts the turn `status` ends for `tracked`, as `hc` does: one each time a status takes
/// it from working, whatever it says next.
fn count_turn(tracked: &mut Tracked, status: Option<&Reported>) {
    let working = is_working(status);
    if tracked.working
        && !working
        && let Some(turns) = &mut tracked.turns
    {
        *turns += 1;
    }
    tracked.working = working;
}

/// Whether a status says its agent has a task: it works, or it has ended a turn.
fn has_a_task(status: Option<&Reported>, turns: u64) -> bool {
    turns > 0
        || status
            .is_some_and(|status| matches!(status.state, AgentState::Working | AgentState::Done))
}

/// Whether the work that `delivered` records is still as `heelr run deliver` left it. It's
/// compared only when finding the delivery didn't compare it already.
fn unchanged_since(latest: Latest<'_>, delivered: &Delivery) -> Option<bool> {
    if delivered.unchanged {
        Some(true)
    } else {
        latest.unchanged(&delivered.progress)
    }
}

/// Whether the worker on `run` said the run is ready and hasn't worked since: its last
/// delivery stands, and it came after the run's last news.
/// News that the worker went back to work makes an earlier record out of date.
/// `last_news` is when the run last made news, for a worker the events don't place.
fn declared_ready(
    run: &str,
    progressed: Progressed,
    last_news: Option<u64>,
    latest: Latest<'_>,
) -> bool {
    match progressed {
        Progressed::No => false,
        Progressed::Yes => latest.delivery(run).is_some(),
        Progressed::Unknown => latest
            .delivery(run)
            .is_some_and(|delivered| last_news.is_none_or(|last| last <= delivered.progress.at)),
    }
}

impl Tracker {
    /// A tracker that knows the news already in the log, so a watcher that restarts
    /// doesn't repeat it.
    pub fn new(recorded: &[News]) -> Self {
        let mut tracker = Self::default();
        for news in recorded {
            tracker.record(news);
        }
        tracker
    }

    /// The runs whose last news says their review started, or that it couldn't, and nothing
    /// since says it ended.
    pub fn reviewing_runs(&self) -> Vec<String> {
        self.recorded
            .iter()
            .filter(|(_, last)| last.kind == Kind::Reviewing || last.could_not_start())
            .map(|(run, _)| run.clone())
            .collect()
    }

    /// Whether the last news of `run` says that its review couldn't start.
    pub fn could_not_start(&self, run: &str) -> bool {
        self.recorded
            .get(run)
            .is_some_and(Recorded::could_not_start)
    }

    /// The news that the review of `run` starts after all, when its last news says that it
    /// couldn't.
    pub fn started_after_all(&mut self, run: &str, at: u64) -> Option<News> {
        if !self.could_not_start(run) {
            return None;
        }
        let news = News {
            at,
            kind: Kind::Reviewing,
            run: run.to_string(),
            address: self.address_of(run)?,
            detail: None,
        };
        self.record(&news);
        Some(news)
    }

    /// The news that `late` was confirmed after the engineer approved its run, once for each
    /// approval. `None` for a run that's done, as `latest` says, or that made no news, and
    /// for one delivered again, whose new review says how it ends. `worker` is the terminal of
    /// its live worker, which might have started since the last event.
    pub(crate) fn confirmed_late(
        &mut self,
        late: Late,
        worker: Option<String>,
        at: u64,
        latest: Latest<'_>,
    ) -> Option<News> {
        let Late { run, detail } = late;
        let known = self.address_of(&run)?;
        let address = worker.unwrap_or(known);
        let told = self.late.get(&run).is_some_and(|it| it.contains(&detail));
        let again = self
            .recorded
            .get(&run)
            .is_some_and(|last| last.kind == Kind::Reviewing);
        if told || again || self.takes_done(&run, &address, latest) {
            return None;
        }
        let news = News {
            at,
            kind: Kind::ConfirmedLate,
            run,
            address,
            detail: Some(detail),
        };
        self.record(&news);
        Some(news)
    }

    /// The news that `waiting` waits for the engineer, once for each finding. `log`, the space's
    /// news, says which were told since they were recorded. `None` for a run that's done.
    pub(crate) fn unsettled(&self, waiting: Unsettled, log: &[News], at: u64) -> Option<News> {
        let (run, worktree, mut findings) = (waiting.run, waiting.worktree, waiting.findings);
        let of_run = || log.iter().rev().filter(|told| told.run == run);
        if of_run().next().is_some_and(|last| last.kind == Kind::Done) {
            return None;
        }
        // Another review of the run has ids of its own, so the news names the review.
        let why = format!(
            " for the engineer in the review of {worktree}, because a verifier couldn't tell: "
        );
        for told in of_run().filter(|told| told.kind == Kind::Unsettled) {
            let detail = told.detail.as_deref().unwrap_or_default();
            let (_, ids) = detail.split_once(&why).unwrap_or_default();
            findings.retain(|(id, since)| told.at < *since || !ids.split(", ").any(|it| it == id));
        }
        let waits = match findings.len() {
            0 => return None,
            1 => "1 finding waits".to_string(),
            count => format!("{count} findings wait"),
        };
        let ids: Vec<String> = findings.into_iter().map(|(id, _)| id).collect();
        Some(News {
            at,
            kind: Kind::Unsettled,
            address: self.address_of(&run)?,
            run,
            detail: Some(format!("{waits}{why}{}", ids.join(", "))),
        })
    }

    /// The drover's terminal, while it's live.
    pub fn drover(&self) -> Option<&str> {
        self.drover.as_deref()
    }

    /// The drover's terminal, once the drover has its task.
    pub fn settled_drover(&self) -> Option<&str> {
        self.drover().filter(|_| self.drover_settled)
    }

    /// Whether the space got a drover in a terminal other than its last drover's, since
    /// this was last asked.
    pub const fn take_new_drover(&mut self) -> bool {
        std::mem::replace(&mut self.new_drover, false)
    }

    /// Whether a terminal's `heelr.verdict` label changed since this was last asked, so the
    /// engineer has given a verdict the watcher hasn't read.
    pub const fn take_new_verdict(&mut self) -> bool {
        std::mem::replace(&mut self.new_verdict, false)
    }

    /// Notes each terminal's `heelr.verdict` label. A snapshot or a new terminal only sets
    /// what the labels were, because the watcher reads the verdicts at a snapshot anyway.
    fn note_verdicts(&mut self, event: &Event) {
        match event {
            Event::Snapshot(terminals) => {
                self.verdicts = terminals
                    .iter()
                    .filter_map(|detail| {
                        let verdict = detail.labels.get(VERDICT_LABEL)?;
                        Some((detail.address.clone(), verdict.clone()))
                    })
                    .collect();
            }
            Event::Created(detail) => {
                if let Some(verdict) = detail.labels.get(VERDICT_LABEL) {
                    self.verdicts
                        .insert(detail.address.clone(), verdict.clone());
                }
            }
            Event::Labels { address, labels } => {
                let now = labels.get(VERDICT_LABEL);
                self.new_verdict |= verdict_changed(self.verdicts.get(address), now);
                match now {
                    Some(verdict) => {
                        self.verdicts.insert(address.clone(), verdict.clone());
                    }
                    None => {
                        self.verdicts.remove(address);
                    }
                }
            }
            Event::Removed { address } | Event::Left { address } => {
                self.verdicts.remove(address);
            }
            _ => {}
        }
    }

    /// Takes one event, and returns the news it makes. `latest` looks up a run's last
    /// progress record, which says whether a turn that ended followed `heelr run deliver`,
    /// and whether the work is still as that delivery left it.
    pub fn apply(&mut self, event: Event, at: u64, latest: Latest<'_>) -> Vec<News> {
        self.note_verdicts(&event);
        let news = self.take(event, at, latest);
        for item in &news {
            self.record(item);
            if let Some(tracked) = self.workers.get_mut(&item.address) {
                tracked.progressed = Progressed::No;
            }
        }
        news
    }

    /// Notes `item` as its run's last news, and what the run had when work was sent.
    fn record(&mut self, item: &News) {
        match item.kind {
            // A setting's news is no run's, and says nothing of the herd. A finding a
            // verifier couldn't tell on leaves the run where its other news put it.
            Kind::Setting | Kind::Unsettled => return,
            Kind::DroverEnded => {
                self.drovers_ended.insert(item.address.clone(), item.at);
            }
            // A second piece of work keeps what the run had before the first.
            Kind::WorkSent => {
                let before = self.recorded.get(&item.run);
                if let Some(before) = before.filter(|before| before.kind != Kind::WorkSent) {
                    self.sent_over.insert(item.run.clone(), before.clone());
                }
            }
            _ => {
                if item.kind == Kind::Approved {
                    self.late.remove(&item.run);
                }
                if let (Kind::ConfirmedLate, Some(detail)) = (item.kind, &item.detail) {
                    let told = self.late.entry(item.run.clone()).or_default();
                    told.insert(detail.clone());
                }
                self.sent_over.remove(&item.run);
                self.reaches.remove(&item.run);
            }
        }
        self.recorded.insert(item.run.clone(), Recorded::of(item));
    }

    /// Makes the news that a run is ready the news that its review starts. The watcher
    /// says so for a run whose delivery a review can read.
    pub fn reviewing(&mut self, item: &mut News) {
        item.kind = Kind::Reviewing;
        self.record(item);
    }

    /// The news that the review of `run` ended, as `kind` and `detail` say. It's news only
    /// while the run's last news says its review started: a worker that went back to work
    /// since, or a round nobody delivered, makes none. A review that stopped and was then
    /// carried on is news again when it ends another way, or stops for another reason. It
    /// names the run's live worker, or the terminal the run's last news named when the
    /// worker has stopped. A run whose last news in the log is `done`, as `latest` says, is
    /// over, so its review's end is no news: `heelr run done` ends a run whose worker has
    /// already stopped without any event that tells this tracker.
    pub fn reviewed(
        &mut self,
        run: &str,
        kind: Kind,
        detail: String,
        at: u64,
        latest: Latest<'_>,
    ) -> Option<News> {
        let address = self.recorded.get(run)?.address.clone();
        if self.takes_done(run, &address, latest) {
            return None;
        }
        let last = self.recorded.get(run)?;
        let ends_anew = match last.kind {
            Kind::Reviewing => true,
            Kind::ReviewStopped => {
                kind != Kind::ReviewStopped || last.detail.as_deref() != Some(detail.as_str())
            }
            // The engineer has decided, which the end of the reviewers' review doesn't undo.
            // A run that's done is over. A late finding waits for what `settles_late` names.
            Kind::Done
            | Kind::Ready
            | Kind::TurnEnded
            | Kind::NeedsYou
            | Kind::Failed
            | Kind::WorkingAgain
            | Kind::Approved
            | Kind::ConfirmedLate
            | Kind::Unsettled
            | Kind::ChangesRequested
            | Kind::WorkSent
            | Kind::DroverEnded
            | Kind::Setting => false,
        };
        if !ends_anew {
            return None;
        }
        let address = self.address_of(run)?;
        let news = News {
            at,
            kind,
            run: run.to_string(),
            address,
            detail: Some(detail),
        };
        self.record(&news);
        Some(news)
    }

    /// The news that the engineer gave a verdict on the review of `run`, as `kind` and
    /// `detail` say. It's the run's last news whatever came before, because the engineer
    /// decided after it. The worker's own phase stays, so a worker that then works makes
    /// news that it's working again. `None` for a run the watcher never heard of, which
    /// has no terminal to name.
    pub fn decided(&mut self, run: &str, kind: Kind, detail: String, at: u64) -> Option<News> {
        let news = News {
            at,
            kind,
            run: run.to_string(),
            address: self.address_of(run)?,
            detail: Some(detail),
        };
        self.record(&news);
        Some(news)
    }

    /// The news that the engineer sent the worker of `run` work, as `detail` says, and
    /// `reach` says where it found the worker. It's news only while the run's last news
    /// says it waits on the engineer: it's ready, approved, its review stopped, or it was
    /// sent work already. The turn the worker then takes makes news when it ends, whatever
    /// it did, so the drover hears that the run is ready again. A worker whose listing says
    /// that turn already ended, while no watcher followed it, makes that news now. Empty
    /// for a run whose last news says otherwise, or that the watcher never heard of.
    pub fn handed(
        &mut self,
        run: &str,
        detail: String,
        at: u64,
        reach: Option<Reach>,
        latest: Latest<'_>,
    ) -> Vec<News> {
        let Some(last) = self.recorded.get(run) else {
            return Vec::new();
        };
        if !matches!(
            last.kind,
            Kind::Ready
                | Kind::ReviewStopped
                | Kind::Approved
                | Kind::ConfirmedLate
                | Kind::WorkSent
        ) {
            return Vec::new();
        }
        let Some(address) = self.address_of(run) else {
            return Vec::new();
        };
        let news = News {
            at,
            kind: Kind::WorkSent,
            run: run.to_string(),
            address: address.clone(),
            detail: Some(detail),
        };
        self.record(&news);
        if let Some(reach) = reach {
            self.reaches.insert(run.to_string(), reach);
        }
        let mut made = vec![news];
        let before = self.sent_over.get(run).cloned();
        let reach = self.reaches.get(run);
        if let Some(tracked) = self.workers.get_mut(&address)
            && tracked.phase == Some(Phase::Ready)
            && !self.stopped.contains_key(&address)
            && ended_unseen(tracked, &address, reach)
        {
            let ended = turn_ended_unseen(tracked, &address, before.as_ref(), at, latest);
            self.record(&ended);
            made.push(ended);
        }
        made
    }

    /// Notes where the latest work the engineer sent `run` found its worker, for a tracker
    /// that starts again: the news log doesn't hold it. It counts only while the run's last
    /// news says it was sent work.
    pub fn reached(&mut self, run: &str, reach: Reach) {
        if self
            .recorded
            .get(run)
            .is_some_and(|last| last.kind == Kind::WorkSent)
        {
            self.reaches.insert(run.to_string(), reach);
        }
    }

    /// The terminal of the live worker of `run`, or the one the run's last news named
    /// when the worker has stopped.
    fn address_of(&self, run: &str) -> Option<String> {
        self.workers
            .iter()
            .find(|(_, tracked)| tracked.run == run)
            .map(|(address, _)| address.clone())
            .or_else(|| self.recorded.get(run).map(|last| last.address.clone()))
    }

    /// Counts a heartbeat for each worker whose status went, and fails those that have
    /// waited [`CLEARED_HEARTBEATS`]. A terminal that ends says so in a `finished` event
    /// straight after its status goes, and an agent that's still there reports again.
    /// When neither comes, the agent left its terminal for the shell, which no event
    /// reports.
    ///
    /// It also counts one for each worker that `heelr pause` stopped, once `heelr resume` has
    /// told it to carry on. One that has started no turn after [`RESUMED_HEARTBEATS`] makes
    /// the news its stopped turn didn't, so it isn't lost.
    fn settle(&mut self, at: u64, latest: Latest<'_>) -> Vec<News> {
        for beats in self.cleared.values_mut() {
            *beats = beats.saturating_add(1);
        }
        let waited: Vec<String> = self
            .cleared
            .iter()
            .filter(|(_, beats)| **beats >= CLEARED_HEARTBEATS)
            .map(|(address, _)| address.clone())
            .collect();
        let mut news: Vec<News> = waited
            .into_iter()
            .filter_map(|address| {
                self.cleared.remove(&address);
                let tracked = self.workers.get_mut(&address)?;
                tracked.phase = Some(Phase::Failed);
                Some(News {
                    at,
                    kind: Kind::Failed,
                    run: tracked.run.clone(),
                    address,
                    detail: Some(STOPPED_REPORTING.to_string()),
                })
            })
            .collect();
        for (address, mut stopped) in std::mem::take(&mut self.stopped) {
            let waits = stopped
                .counted
                .is_some_and(|turns| latest.stopped(&address, turns));
            stopped.beats = if waits {
                0
            } else {
                stopped.beats.saturating_add(1)
            };
            if stopped.beats < RESUMED_HEARTBEATS {
                self.stopped.insert(address, stopped);
            } else {
                news.extend(self.hear_status(
                    &address,
                    Some(&stopped.status),
                    stopped.turns,
                    at,
                    &mut *latest,
                ));
            }
        }
        news
    }

    /// Takes what the followed worker in `address` reports, and returns the news it makes.
    /// `turns` is how many turns it has ended, when the caller knows. The end of a turn that
    /// `heelr pause` stopped is held for [`Tracker::settle`], unless it follows a delivery.
    fn hear_status(
        &mut self,
        address: &str,
        status: Option<&Reported>,
        turns: u64,
        at: u64,
        latest: Latest<'_>,
    ) -> Vec<News> {
        let noted = self.stopped.remove(address);
        let Some(tracked) = self.workers.get_mut(address) else {
            return Vec::new();
        };
        let counted = tracked.turns;
        let noted = noted.filter(|noted| noted.counted == counted);
        let (status, turns) = match &noted {
            Some(noted) if status.is_some_and(|status| status.state == AgentState::Idle) => {
                (Some(&noted.status), noted.turns.max(turns))
            }
            _ => (status, turns),
        };
        let last = self
            .recorded
            .get(&tracked.run)
            .map(|last| (last.kind, last.at));
        let told = self.recorded.get(&tracked.run);
        if let Some(reported) = status
            && matches!(reported.state, AgentState::Done | AgentState::Idle)
            && (noted.is_some() || counted.is_some_and(|turns| latest.stopped(address, turns)))
            && !declared_ready(
                &tracked.run,
                tracked.progressed,
                last.map(|(_, at)| at),
                &mut *latest,
            )
        {
            let stopped = Stopped {
                status: reported.clone(),
                turns,
                counted,
                beats: noted.as_ref().map_or(0, |noted| noted.beats),
            };
            self.stopped.insert(address.to_string(), stopped);
            return Vec::new();
        }
        let runs = Before {
            last,
            detail: told.and_then(|told| told.detail.as_deref()),
            before: self.sent_over.get(&tracked.run),
            reach: self.reaches.get(&tracked.run),
        };
        report(tracked, address, status, turns, at, runs, latest)
    }

    fn take(&mut self, event: Event, at: u64, latest: Latest<'_>) -> Vec<News> {
        match event {
            Event::Snapshot(terminals) => self.take_snapshot(terminals, at, latest),
            // A terminal that had already ended when it was labelled into the space is
            // neither the drover nor a worker to follow.
            Event::Created(detail) if detail.is_finished() => Vec::new(),
            Event::Created(detail) => self.see(detail, Known::New, at, latest),
            Event::Status { address, status } => {
                if self.drover.as_deref() == Some(&address) && has_a_task(status.as_ref(), 0) {
                    self.drover_settled = true;
                }
                let Some(tracked) = self.workers.get_mut(&address) else {
                    return Vec::new();
                };
                count_turn(tracked, status.as_ref());
                if status.is_none() {
                    self.stopped.remove(&address);
                    if tracked.phase.is_some_and(Phase::is_busy) {
                        self.cleared.entry(address).or_insert(0);
                    }
                    return Vec::new();
                }
                self.cleared.remove(&address);
                self.hear_status(&address, status.as_ref(), 0, at, latest)
            }
            Event::Finished {
                address,
                exit_code,
                reason,
            } if self.is_drover(&address) => {
                self.forget(&address);
                vec![News::drover_ended(at, &address, ended(exit_code, reason))]
            }
            Event::Removed { address } if self.is_drover(&address) => {
                self.forget(&address);
                vec![News::drover_ended(at, &address, TERMINAL_GONE.to_string())]
            }
            Event::Finished {
                address,
                exit_code,
                reason,
            } => self
                .forget(&address)
                .and_then(|tracked| {
                    self.end(
                        tracked.run,
                        tracked.phase,
                        address,
                        ended(exit_code, reason),
                        at,
                        latest,
                    )
                })
                .into_iter()
                .collect(),
            // `hc` removes a terminal after its program ended, and that end was news
            // already. A worker that's still followed lost its `finished` event.
            Event::Removed { address } => self
                .forget(&address)
                .and_then(|tracked| {
                    self.end(
                        tracked.run,
                        tracked.phase,
                        address,
                        TERMINAL_GONE.to_string(),
                        at,
                        latest,
                    )
                })
                .into_iter()
                .collect(),
            // The terminal lives on in another space, whose watcher follows it.
            Event::Left { address } => {
                self.forget(&address);
                Vec::new()
            }
            Event::Labels { address, labels } => {
                self.relabel(address, &labels);
                Vec::new()
            }
            Event::Heartbeat => self.settle(at, latest),
            Event::Other | Event::Unreadable | Event::Silent => Vec::new(),
        }
    }

    /// Takes every terminal in the space. `hc` sends them when the watcher starts to
    /// follow, and again after it dropped events.
    fn take_snapshot(&mut self, terminals: Vec<Detail>, at: u64, latest: Latest<'_>) -> Vec<News> {
        let mut before = std::mem::take(&mut self.workers);
        let waiting = std::mem::take(&mut self.cleared);
        // A worker that's still listed on its run keeps the end of its stopped turn.
        self.stopped.retain(|address, _| {
            let run = before.get(address).map(|tracked| &tracked.run);
            terminals
                .iter()
                .any(|detail| detail.address == *address && detail.labels.get(RUN_LABEL) == run)
        });
        let drover_before = self.drover.take();
        // How the drover's program ended, when the snapshot lists its terminal as finished.
        let drover_ended = drover_before.as_ref().and_then(|drover| {
            terminals
                .iter()
                .find(|detail| detail.address == *drover && detail.is_finished())
                .map(|detail| ended(detail.exit_code, detail.reason.clone()))
        });
        // A terminal that lost its drover label lives on, and is no news.
        let drover_lives = drover_before.as_ref().is_some_and(|drover| {
            terminals
                .iter()
                .any(|detail| detail.address == *drover && !detail.is_finished())
        });
        // A drover that ended while no watcher followed the space, such as before this
        // one started.
        let unsaid: Vec<News> = terminals
            .iter()
            .filter(|detail| detail.is_finished() && detail.has_role(&Role::Drover))
            // `heelr down --drover` labels the drover it ends, and that end isn't news.
            .filter(|detail| !detail.labels.contains_key(DONE_LABEL))
            .filter(|detail| drover_before.as_deref() != Some(detail.address.as_str()))
            .filter(|detail| !self.said_drover_ended(detail))
            .map(|detail| {
                let how = ended(detail.exit_code, detail.reason.clone());
                News::drover_ended(at, &detail.address, how)
            })
            .collect();
        // A finished terminal can share its run's name with the live one that
        // replaced it, and then it says nothing about the run.
        let live_runs: Vec<String> = terminals
            .iter()
            .filter(|detail| !detail.is_finished())
            .filter_map(|detail| detail.labels.get(RUN_LABEL).cloned())
            .collect();
        let silent: Vec<String> = terminals
            .iter()
            .filter(|detail| !detail.is_finished() && detail.status.is_none())
            .map(|detail| detail.address.clone())
            .collect();
        let mut news: Vec<News> = terminals
            .into_iter()
            .flat_map(|detail| {
                let followed = before.remove(&detail.address);
                if detail.is_finished() {
                    let known = followed.map(|tracked| tracked.phase);
                    self.see_finished(detail, known, &live_runs, at, &mut *latest)
                        .into_iter()
                        .collect()
                } else {
                    let known = followed.map_or(Known::Logged, Known::Followed);
                    self.see(detail, known, at, &mut *latest)
                }
            })
            .collect();
        news.extend(unsaid);
        // `hc` dropped events, and the drover's end was among them.
        let gone = drover_before.filter(|drover| !drover_lives && !self.is_drover(drover));
        if let Some(drover) = gone {
            let detail = drover_ended.unwrap_or_else(|| TERMINAL_GONE.to_string());
            news.push(News::drover_ended(at, &drover, detail));
        }
        // `hc` dropped events, and a worker's end was among them.
        for (address, tracked) in before {
            news.extend(self.end(
                tracked.run,
                tracked.phase,
                address,
                TERMINAL_GONE.to_string(),
                at,
                &mut *latest,
            ));
        }
        news.extend(self.unseen_deliveries(&news, &live_runs, at, &mut *latest));
        // A worker with work in hand that reports nothing waits for the heartbeats, as
        // it does when its status goes. One that already waited keeps its count.
        for address in silent {
            let busy = self
                .workers
                .get(&address)
                .and_then(|tracked| tracked.phase)
                .is_some_and(Phase::is_busy);
            if busy {
                let beats = waiting.get(&address).copied().unwrap_or(0);
                self.cleared.insert(address, beats);
            }
        }
        news
    }

    /// The news of each run delivered after its last news, whose worker's terminal ended
    /// while no watcher followed it. `made` is what the snapshot already says, and `live` the
    /// runs that a live worker does. `hc` might no longer list the terminal.
    fn unseen_deliveries(
        &mut self,
        made: &[News],
        live: &[String],
        at: u64,
        latest: Latest<'_>,
    ) -> Vec<News> {
        let gone: Vec<(String, String, u64)> = self
            .recorded
            .iter()
            .filter(|(run, last)| last.kind != Kind::Done && !live.contains(run))
            .filter(|(run, _)| !made.iter().any(|news| news.run == **run))
            .map(|(run, last)| (run.clone(), last.address.clone(), last.at))
            .collect();
        gone.into_iter()
            .filter(|(run, address, last)| {
                let delivery = latest.delivery(run);
                delivery.is_some_and(|it| it.progress.at > *last)
                    && !self.takes_done(run, address, &mut *latest)
            })
            .map(|(run, address, _)| News {
                at,
                kind: Kind::Ready,
                run,
                address,
                detail: None,
            })
            .collect()
    }

    /// Whether the news said that the drover in `detail`'s terminal ended, after the
    /// terminal started. `hc` can give a new terminal the address of one it removed.
    fn said_drover_ended(&self, detail: &Detail) -> bool {
        self.drovers_ended
            .get(&detail.address)
            .is_some_and(|&said| detail.created_ms.is_none_or(|created| said >= created))
    }

    /// Whether `address` is the drover's terminal.
    fn is_drover(&self, address: &str) -> bool {
        self.drover.as_deref() == Some(address)
    }

    /// Stops following a terminal, and returns the worker it held.
    fn forget(&mut self, address: &str) -> Option<Tracked> {
        if self.drover.as_deref() == Some(address) {
            self.drover = None;
        }
        self.cleared.remove(address);
        self.stopped.remove(address);
        self.workers.remove(address)
    }

    /// Notes that `address` holds the drover, and whether it's a new one.
    fn set_drover(&mut self, address: &str, settled: bool) {
        if self.last_drover.as_deref() != Some(address) {
            self.last_drover = Some(address.to_string());
            self.new_drover = true;
            self.drover_settled = false;
        }
        self.drover = Some(address.to_string());
        self.drover_settled |= settled;
    }

    /// Takes a live terminal's new labels, which can make it the drover or a worker, or
    /// stop it being one. A worker's new `heelr.progress` label means it reported
    /// progress, and its `heelr.done` label that its run is over. New labels are never news.
    fn relabel(&mut self, address: String, labels: &BTreeMap<String, String>) {
        if Role::of(labels) == Some(Role::Drover) {
            self.set_drover(&address, false);
        } else if self.drover.as_deref() == Some(&address) {
            self.drover = None;
        }
        let progress = labels.get(PROGRESS_LABEL);
        // `heelr run done` labels the worker it ends, and one that had already ended. The
        // run is over, so the terminal isn't followed, and its removal later is no news.
        let run = labels
            .get(RUN_LABEL)
            .filter(|_| !labels.contains_key(DONE_LABEL));
        let Some(run) = run else {
            self.cleared.remove(&address);
            self.stopped.remove(&address);
            self.workers.remove(&address);
            return;
        };
        match self.workers.get_mut(&address) {
            Some(tracked) if tracked.run == *run => {
                if tracked.progress.as_ref() != progress {
                    tracked.progress = progress.cloned();
                    tracked.progressed = Progressed::Yes;
                }
            }
            _ => {
                self.cleared.remove(&address);
                self.stopped.remove(&address);
                self.workers.insert(
                    address,
                    Tracked {
                        run: run.clone(),
                        phase: None,
                        progress: progress.cloned(),
                        progressed: Progressed::No,
                        held: None,
                        turns: None,
                        working: false,
                    },
                );
            }
        }
    }

    /// The news that a run failed, unless it was already ready, failed, or done when its
    /// terminal went. A worker that ended its turn without `heelr run deliver` hadn't
    /// said its run was ready, so its end is news.
    ///
    /// `heelr run done` records `done` news before it ends the worker's terminal, and this
    /// tracker didn't make that news, so it asks `latest` whether the run's last news is
    /// `done`. When it is, the terminal's end is no news, whatever phase the worker was in,
    /// and the run's last news here becomes `done`, so a review that ends later makes none.
    fn end(
        &mut self,
        run: String,
        phase: Option<Phase>,
        address: String,
        detail: String,
        at: u64,
        latest: Latest<'_>,
    ) -> Option<News> {
        if self.takes_done(&run, &address, latest) || phase.is_some_and(Phase::is_over) {
            return None;
        }
        Some(News {
            at,
            kind: Kind::Failed,
            run,
            address,
            detail: Some(detail),
        })
    }

    /// Whether `heelr run done` recorded that `run` is over, as `latest` says. When it did,
    /// the run's last news here becomes `done`, so a review that ends later makes none. It's
    /// asked before the worker's own phase, because a delivered run under review is already
    /// over by its phase, and its last news here would stay `reviewing`.
    fn takes_done(&mut self, run: &str, address: &str, latest: Latest<'_>) -> bool {
        let Some(done) = latest.done(run) else {
            return false;
        };
        self.sent_over.remove(run);
        self.reaches.remove(run);
        self.recorded.insert(
            run.to_string(),
            Recorded {
                kind: Kind::Done,
                phase: Phase::Done,
                at: done,
                address: address.to_string(),
                detail: None,
            },
        );
        true
    }

    /// Takes a terminal whose program has ended, which a snapshot lists for a day. It's
    /// never the drover, and it isn't followed. A worker that ended before its run was
    /// ready is news, because the watcher wasn't following when it ended. A terminal that
    /// carries `heelr.done` is no news: `heelr run done` set it before it ended the
    /// terminal, and the label stays after `heelr clean` removes the run's news. One that ran
    /// `heelr run deliver` first is ready. `known` is the phase this tracker already holds
    /// for it. Without one, the phase comes from the log, which then holds how the run
    /// ended, so a later snapshot that still lists the terminal makes no second piece of
    /// news.
    fn see_finished(
        &mut self,
        detail: Detail,
        known: Option<Option<Phase>>,
        live_runs: &[String],
        at: u64,
        latest: Latest<'_>,
    ) -> Option<News> {
        let Detail {
            address,
            mut labels,
            exit_code,
            reason,
            ..
        } = detail;
        let run = labels.remove(RUN_LABEL)?;
        if live_runs.contains(&run) {
            return None;
        }
        if self.takes_done(&run, &address, &mut *latest) {
            return None;
        }
        // `heelr run done` ended it, and `heelr clean` might have removed that news since.
        if labels.contains_key(DONE_LABEL) {
            return None;
        }
        let last = self.recorded.get(&run);
        let phase = known.unwrap_or_else(|| last.map(|last| last.phase));
        if phase.is_some_and(Phase::is_over) {
            return None;
        }
        let last_news = last.map(|last| last.at);
        if declared_ready(&run, Progressed::Unknown, last_news, &mut *latest) {
            return Some(News {
                at,
                kind: Kind::Ready,
                run,
                address,
                detail: None,
            });
        }
        self.end(run, phase, address, ended(exit_code, reason), at, latest)
    }

    /// Takes a live terminal with its labels. `known` says where its phase comes from:
    /// what this tracker already holds, nothing for a terminal that has just started, or
    /// the log.
    fn see(&mut self, detail: Detail, known: Known, at: u64, latest: Latest<'_>) -> Vec<News> {
        let Detail {
            address,
            mut labels,
            status,
            turn,
            ..
        } = detail;
        let run = labels.remove(RUN_LABEL);
        if Role::of(&labels) == Some(Role::Drover) {
            self.set_drover(&address, has_a_task(status.as_ref(), turn));
        }
        let Some(run) = run else {
            return Vec::new();
        };
        let progress = labels.remove(PROGRESS_LABEL);
        let last = self.recorded.get(&run);
        let tracked = match known {
            Known::Followed(tracked) if tracked.run == run => Tracked {
                // Events were dropped, and the label says whether a report was among
                // them.
                progressed: if tracked.progress == progress {
                    tracked.progressed
                } else {
                    Progressed::Yes
                },
                progress,
                turns: Some(turn),
                working: is_working(status.as_ref()),
                ..tracked
            },
            Known::Followed(_) | Known::New => Tracked {
                run,
                phase: None,
                progress,
                progressed: Progressed::No,
                held: None,
                turns: Some(turn),
                working: is_working(status.as_ref()),
            },
            Known::Logged => Tracked {
                run,
                phase: last.map(|last| last.phase),
                progress,
                progressed: Progressed::Unknown,
                held: None,
                turns: Some(turn),
                working: is_working(status.as_ref()),
            },
        };
        self.workers.entry(address.clone()).or_insert(tracked);
        self.hear_status(&address, status.as_ref(), turn, at, latest)
    }
}

/// What a worker's run last made news of, as [`report`] reads it.
struct Before<'a> {
    /// The kind of the run's last news, and when it was made.
    last: Option<(Kind, u64)>,
    /// What that news said.
    detail: Option<&'a str>,
    /// The news the run had when the engineer sent its worker work, while its last news
    /// says so.
    before: Option<&'a Recorded>,
    /// Where that work found the run's worker.
    reach: Option<&'a Reach>,
}

/// Whether the worker's turn on work the engineer sent ended before the watcher told the
/// work: `hc` counts more turns for the worker than `reach` did, or it's another terminal
/// for the run, which Heelr started for the work and which has ended a turn. A watcher that
/// wasn't following, or that couldn't tell the work in time, still knows it.
fn ended_unseen(tracked: &Tracked, address: &str, reach: Option<&Reach>) -> bool {
    let (Some(reach), Some(listed)) = (reach, tracked.turns) else {
        return false;
    };
    if reach.address == address {
        listed > reach.turn
    } else {
        listed > 0
    }
}

/// The news that the turn on work the engineer sent, which no watcher followed, has ended:
/// the run's news from before the work when the turn left the work as it was delivered,
/// and `turn-ended` otherwise. The count of turns stays, because a second piece of work
/// told in the same pass might have ended in the same turns.
fn turn_ended_unseen(
    tracked: &mut Tracked,
    address: &str,
    before: Option<&Recorded>,
    at: u64,
    latest: Latest<'_>,
) -> News {
    let unchanged = latest
        .delivery(&tracked.run)
        .and_then(|delivered| unchanged_since(latest, &delivered));
    let was_ready = before.is_none_or(|before| before.kind == Kind::Ready);
    let undone = was_ready.then(|| latest.owes(&tracked.run)).flatten();
    let changed = (unchanged == Some(false)).then(|| WORK_CHANGED.to_string());
    if unchanged == Some(true) && undone.is_none() {
        tracked.phase = Some(Phase::Ready);
        return restored(&tracked.run, address, before, at);
    }
    tracked.phase = Some(Phase::TurnEnded);
    News {
        at,
        kind: Kind::TurnEnded,
        run: tracked.run.clone(),
        address: address.to_string(),
        detail: changed.or(undone),
    }
}

/// The news `before` the engineer sent the worker of `run` work, made again at `at`
/// because the turn on it left the work as it was delivered. A run with no such news is
/// ready.
fn restored(run: &str, address: &str, before: Option<&Recorded>, at: u64) -> News {
    let (kind, said) = before.map_or((Kind::Ready, None), |before| {
        (before.kind, before.detail.as_deref())
    });
    // News made again already says so, and says it once.
    let detail = match said {
        Some(said) if said.starts_with(AS_DELIVERED) => said.to_string(),
        Some(said) => format!("{AS_DELIVERED}; {said}"),
        None => AS_DELIVERED.to_string(),
    };
    News {
        at,
        kind,
        run: run.to_string(),
        address: address.to_string(),
        detail: Some(detail),
    }
}

/// Moves a worker to the phase its status names, and returns the news when the phase
/// changed. `turns` is how many turns the worker has ended, when the caller knows.
/// `runs` says what the worker's run last made news of.
fn report(
    tracked: &mut Tracked,
    address: &str,
    status: Option<&Reported>,
    turns: u64,
    at: u64,
    runs: Before<'_>,
    latest: Latest<'_>,
) -> Vec<News> {
    let Some(reported) = status else {
        return Vec::new();
    };
    let Before {
        last,
        detail,
        before,
        reach,
    } = runs;
    let last_news = last.map(|(_, at)| at);
    // Whether the run's last news says it's ready, so a turn that changes nothing keeps it.
    // Work the engineer sent counts, so its turn waits to end before it makes news.
    let short = detail.is_some_and(|it| it.starts_with(LEFT_UNDONE));
    let ready = short || last.is_some_and(|(kind, _)| kind.outlasts_a_quiet_turn());
    // Whether the drover was told the run's worker has work, so it hears how the turn ends.
    let sent = matches!(last, Some((Kind::WorkSent, _)));
    // Whether the work changed since the run was ready, when a quiet turn ends.
    let mut changed = false;
    // What the worker was given to change and left, when its turn ends.
    let mut undone = None;
    let next = match reported.state {
        AgentState::Working => Phase::Working,
        // An agent is idle before its first task, which isn't the end of a run.
        AgentState::Idle if tracked.phase.is_none() && turns == 0 => return Vec::new(),
        AgentState::Done | AgentState::Idle => {
            let settled = matches!(tracked.phase, Some(Phase::Ready | Phase::TurnEnded));
            let mut unwatched = false;
            // A tracker that started again takes a ready run's phase from the log, and
            // misses a turn that ended while no watcher ran. The work says whether one
            // changed it, and it's compared once.
            if settled && tracked.progressed == Progressed::Unknown && ready {
                tracked.progressed = Progressed::No;
                unwatched = !sent;
                let delivered = latest.delivery(&tracked.run);
                // It delivered again while no watcher ran, which no news says yet.
                if let (Some(delivered), Some(last)) = (&delivered, last_news)
                    && delivered.progress.at > last
                {
                    return vec![News {
                        at,
                        kind: Kind::Ready,
                        run: tracked.run.clone(),
                        address: address.to_string(),
                        detail: None,
                    }];
                }
                changed = delivered.and_then(|delivered| unchanged_since(latest, &delivered))
                    == Some(false);
            }
            // A worker that says it fixed something, with nothing changed or delivered, leaves
            // the review waiting for a delivery that isn't coming.
            if last.is_some_and(|(kind, _)| kind.is_open_to_the_worker())
                && let Some(why) = latest.claimed(&tracked.run)
                && detail != Some(why.as_str())
                && !declared_ready(&tracked.run, tracked.progressed, last_news, &mut *latest)
            {
                tracked.phase = Some(Phase::Ready);
                tracked.held = None;
                return vec![News {
                    at,
                    kind: Kind::ReviewStopped,
                    run: tracked.run.clone(),
                    address: address.to_string(),
                    detail: Some(why),
                }];
            }
            let was = before.map_or(last.map(|it| it.0), |it| Some(it.kind));
            if (unwatched || !settled)
                && (short || was == Some(Kind::Ready))
                && latest.claimed(&tracked.run).is_none()
            {
                undone = latest.owes(&tracked.run);
            }
            // A turn that left the same change undone again isn't news.
            let told = short && undone.is_some() && undone.as_deref() == detail;
            // The turn ended once, however often the agent says so. A turn on work the
            // engineer sent that ended while no watcher followed it makes its news now.
            if !changed && settled && (told || undone.is_none() && !(unwatched && short)) {
                if sent
                    && tracked.phase == Some(Phase::Ready)
                    && ended_unseen(tracked, address, reach)
                {
                    return vec![turn_ended_unseen(tracked, address, before, at, latest)];
                }
                return Vec::new();
            }
            // A turn on a ready run that reported nothing, and left the work as it was
            // delivered, leaves the run as it was. That's news only when the engineer sent
            // the work, and the news is what the run was before. Changes the engineer asked
            // for after the turn started are work, so the turn's end is news.
            if (tracked.held.is_some() || unwatched)
                && tracked.progressed != Progressed::Yes
                && let Some(delivered) = latest.delivery(&tracked.run)
            {
                match unchanged_since(latest, &delivered) {
                    Some(true) if told => {
                        (tracked.phase, tracked.held) = (Some(Phase::TurnEnded), None);
                        return Vec::new();
                    }
                    Some(true) if undone.is_some() => {}
                    // The change is settled, so the run is ready as it was.
                    Some(true) if short => {
                        (tracked.phase, tracked.held) = (Some(Phase::Ready), None);
                        return vec![restored(&tracked.run, address, None, at)];
                    }
                    Some(true) if sent => {
                        tracked.phase = Some(Phase::Ready);
                        let since = tracked.held.take().and_then(|held| held.working_again);
                        let mut made: Vec<News> = since
                            .map(|since| News {
                                at: since,
                                kind: Kind::WorkingAgain,
                                run: tracked.run.clone(),
                                address: address.to_string(),
                                detail: None,
                            })
                            .into_iter()
                            .collect();
                        made.push(restored(&tracked.run, address, before, at));
                        return made;
                    }
                    Some(true) if ready => {
                        tracked.phase = Some(Phase::Ready);
                        tracked.held = None;
                        return Vec::new();
                    }
                    Some(false) => changed = true,
                    Some(true) | None => {}
                }
            }
            // A status doesn't say why a turn ended, so the run is ready only when
            // `heelr run deliver` said so.
            if declared_ready(&tracked.run, tracked.progressed, last_news, latest) {
                Phase::Ready
            } else {
                Phase::TurnEnded
            }
        }
        AgentState::Blocked => Phase::NeedsYou,
        AgentState::Error => Phase::Failed,
        AgentState::Other(_) => return Vec::new(),
    };
    let previous = tracked.phase.replace(next);
    if previous == Some(next) {
        return Vec::new();
    }
    // A worker on a ready run that goes back to work might only answer a question, so
    // the news waits for the end of its turn. Changes the engineer asked for are work. A
    // question to a worker that stopped starts it again in a new terminal, with the
    // run's delivery standing.
    if next == Phase::Working
        && ready
        && (matches!(previous, Some(Phase::Ready | Phase::TurnEnded))
            || previous.is_none() && latest.delivery(&tracked.run).is_some())
    {
        tracked.held = Some(Held {
            working_again: previous.map(|_| at),
        });
        return Vec::new();
    }
    let news = |kind, at, detail| News {
        at,
        kind,
        run: tracked.run.clone(),
        address: address.to_string(),
        detail,
    };
    let mut made: Vec<News> = tracked
        .held
        .take()
        .and_then(|held| held.working_again)
        .map(|since| news(Kind::WorkingAgain, since, None))
        .into_iter()
        .collect();
    let kind = match next {
        // A worker's first turn is its start, which `heelr run start` already recorded.
        Phase::Working => match previous {
            Some(_) => Kind::WorkingAgain,
            None => return made,
        },
        Phase::Ready => Kind::Ready,
        Phase::TurnEnded => Kind::TurnEnded,
        Phase::NeedsYou => Kind::NeedsYou,
        Phase::Failed => Kind::Failed,
        // No status moves a worker to it: only `heelr run done` records it.
        Phase::Done => Kind::Done,
    };
    let detail = match kind {
        Kind::NeedsYou => match (&reported.kind, &reported.msg) {
            (Some(kind), Some(msg)) => Some(format!("{kind}: {msg}")),
            (kind, msg) => kind.clone().or_else(|| msg.clone()),
        },
        Kind::Failed => reported.msg.clone(),
        Kind::TurnEnded if changed => Some(WORK_CHANGED.to_string()),
        Kind::TurnEnded => undone,
        Kind::Ready
        | Kind::WorkingAgain
        | Kind::Reviewing
        | Kind::ReviewStopped
        | Kind::Approved
        | Kind::ConfirmedLate
        | Kind::Unsettled
        | Kind::ChangesRequested
        | Kind::WorkSent
        | Kind::Done
        | Kind::DroverEnded
        | Kind::Setting => None,
    };
    made.push(news(kind, at, detail));
    made
}

#[cfg(test)]
mod tests;
