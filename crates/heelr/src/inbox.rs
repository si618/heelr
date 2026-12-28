//! `heelr inbox`: everything in a space that waits on the engineer. Nothing stores it. It's
//! read from what each live terminal reports and from the news the watcher recorded, so it
//! can't fall out of step with either. What a terminal reports comes first: a space with no
//! watcher still has an inbox, with no times in it.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::demo::Notice;
#[cfg(doc)]
use crate::error::Error;
use crate::git;
use crate::hc::{AgentState, Hc, Role, space_shown};
use crate::pause::State;
use crate::report::utc;
use crate::reviewing::{self, Worker};
use crate::state::Space;
use crate::status::{self, Entry, Gathered};
use crate::unsent::Unsent;
use crate::waiting::Waiting;
use crate::watch::{self, Kind, News};

pub mod all;
mod unopened;

pub(crate) use unopened::Unopened;
use unopened::{Awaits, NOT_STARTED};

/// The version of the JSON `heelr inbox --json` prints.
pub const SCHEMA: u32 = 1;

/// What the `no drover` item says to do.
pub const NO_DROVER_DETAIL: &str = "run `heelr up`";

/// How long news waits for the drover before the inbox says it hasn't been told. An idle
/// drover takes the watcher's nudge in under a second, and the watcher tries again at each
/// heartbeat, every 15 seconds.
pub const UNTOLD_AFTER_MS: u64 = 60 * 1000;

/// [`UNTOLD_AFTER_MS`] for a drover that runs `heelr news wait`. A wait with `--held 60`
/// takes news the drover didn't read within about 62 seconds: the minute, and the wait's
/// next look. So news that waits 2 minutes reached the drover neither way.
pub const UNTOLD_WITH_WAIT_MS: u64 = 2 * 60 * 1000;

/// How recently a wait must have said it runs for the inbox to count the drover as running
/// one. A wait says so every [`crate::news_wait::NOTED_EVERY`].
pub const WAIT_SEEN_MS: u64 = 60 * 1000;

/// How long a failed run stays in the inbox once its terminal is gone: a day, which is how
/// long `hc` lists a finished terminal.
pub const FAILED_KEPT_MS: u64 = 24 * 60 * 60 * 1000;

/// Why something waits on the engineer. The order is the inbox's: the most urgent first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub enum Why {
    /// The herd lives and the space has no drover, so nothing brings its work in until
    /// `heelr up` starts one.
    NoDrover,
    /// The engineer paused the space with `heelr pause`, so nothing moves until `heelr resume`.
    Paused,
    /// News has waited for the drover for a minute or more, because `hc` hasn't sent it.
    Untold,
    /// An agent is blocked on a permission, a question, or a sign-in, or a run's review
    /// stopped with findings nobody is fixing.
    NeedsYou,
    /// A run failed, or its worker ended before the run was ready.
    Failed,
    /// A worker ended its turn without `heelr run deliver`.
    TurnEnded,
    /// A run was delivered, and nothing opens its review until `heelr up` starts a watcher.
    NotReviewed,
    /// A run is ready for the engineer: its review ended, or it gets none.
    Ready,
    /// The engineer said something in a run's review and hasn't submitted it.
    NotSubmitted,
}

impl Why {
    /// The words a person reads for it.
    pub const fn label(self) -> &'static str {
        match self {
            Self::NoDrover => "no drover",
            Self::Paused => "paused",
            Self::Untold => "not told",
            Self::NeedsYou => "needs you",
            Self::Failed => "failed",
            Self::TurnEnded => "ended its turn",
            Self::NotReviewed => "not reviewed",
            Self::Ready => "ready",
            Self::NotSubmitted => "not sent",
        }
    }
}

/// One thing that waits on the engineer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(rename = "InboxItem"))]
pub struct Item {
    pub why: Why,
    /// The words for `why`, which a panel shows as they are.
    pub label: &'static str,
    /// The terminal to look at. The terminal of a run that failed, or whose review ended,
    /// might be gone. It's empty for a run with no live terminal that no news names, and
    /// for a space with no drover.
    pub address: String,
    /// What Heelr started the terminal for, when it's live: `drover` or `worker`.
    pub role: Option<Role>,
    pub run: Option<String>,
    /// When the watcher recorded it, in milliseconds since the Unix epoch. `None` when no
    /// news says: a drover makes no news, and a watcher might not be running. For what the
    /// engineer hasn't submitted, it's when they said the earliest of it. For a review that
    /// hasn't started, it's when the run was delivered.
    pub since: Option<u64>,
    /// What a blocked agent waits for, how a failed run ended, or what the engineer has
    /// still to submit.
    pub detail: Option<String>,
    /// Where the run's work is, which is the folder its review is opened in: the one Heelr
    /// recorded, or the folder its live terminal is in when Heelr recorded none. `None`
    /// when nothing says, and for a terminal with no run.
    pub folder: Option<PathBuf>,
    /// Whether the run's worktree has no review round, so there's no review to open.
    pub no_review: bool,
}

impl Item {
    /// An item for a live terminal.
    fn of(entry: &Entry, why: Why, since: Option<u64>, detail: Option<String>) -> Self {
        Self {
            why,
            label: why.label(),
            address: entry.address.clone(),
            role: entry.role.clone(),
            run: entry.run.clone(),
            since,
            detail,
            folder: entry
                .run
                .as_ref()
                .and_then(|_| entry.cwd.as_ref().map(PathBuf::from)),
            no_review: false,
        }
    }

    /// An item for a run whose terminal is gone, from the last news of it.
    fn gone(told: &News, why: Why, folder: Option<&PathBuf>) -> Self {
        Self {
            why,
            label: why.label(),
            address: told.address.clone(),
            role: None,
            run: Some(told.run.clone()),
            since: Some(told.at),
            detail: told.detail.clone(),
            folder: folder.cloned(),
            no_review: false,
        }
    }
}

/// What the `paused` item says to do.
pub const PAUSED_DETAIL: &str = "run `heelr resume`";

/// What `heelr inbox` prints.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Inbox {
    pub schema: u32,
    pub space: String,
    /// The name the Herdr app shows for the space. `None` when no live terminal is in one of
    /// the app's tabs.
    pub space_name: Option<String>,
    /// Whether the space is up, paused, or down.
    pub state: State,
    /// When `heelr pause` paused the space, in milliseconds since the Unix epoch. `None`
    /// unless it's paused.
    pub paused_since: Option<u64>,
    /// Why the space looks the way it does, while it runs a demo. `None` otherwise.
    pub demo: Option<Notice>,
    pub items: Vec<Item>,
}

impl Inbox {
    /// The inbox as a person reads it in a terminal.
    pub fn to_text(&self) -> String {
        let space = space_shown(&self.space, self.space_name.as_deref());
        if self.items.is_empty() {
            return format!("nothing to do in space {space}");
        }
        let mut lines = vec![format!("space {space}")];
        for item in &self.items {
            let who = match (&item.run, &item.role) {
                (Some(run), _) => format!("run {run}"),
                (None, Some(role)) => role.as_str().to_string(),
                (None, None) if matches!(item.why, Why::NoDrover | Why::Paused) => {
                    "space".to_string()
                }
                (None, None) => "terminal".to_string(),
            };
            let mut line = format!("{:<6} {:<14} {who}", item.address, item.why.label());
            if let Some(since) = item.since {
                let _ = write!(line, ", since {}", utc(since));
            }
            if let Some(detail) = &item.detail {
                let _ = write!(line, ": {detail}");
            }
            lines.push(line);
        }
        lines.join("\n")
    }
}

/// What a blocked agent waits for, from what it reports.
fn waits_for(entry: &Entry) -> Option<String> {
    match (&entry.kind, &entry.message) {
        (Some(kind), Some(message)) => Some(format!("{kind}: {message}")),
        (kind, message) => kind.clone().or_else(|| message.clone()),
    }
}

/// Why a live worker that isn't blocked or working waits, from the status it reports alone.
/// `None` when it doesn't wait: an agent that never had a task is idle without having ended
/// a turn.
fn reported(entry: &Entry) -> Option<Why> {
    match entry.status {
        Some(AgentState::Error) => Some(Why::Failed),
        Some(AgentState::Done) => Some(ended(entry)),
        Some(AgentState::Idle) if entry.turns > 0 => Some(ended(entry)),
        Some(
            AgentState::Idle | AgentState::Working | AgentState::Blocked | AgentState::Other(_),
        )
        | None => None,
    }
}

/// Why a worker whose turn ended waits, from what it reported alone. [`Unopened`] says
/// what a run it calls ready waits for, because its review might not have opened.
fn ended(entry: &Entry) -> Why {
    if entry.delivery.is_some() {
        Why::Ready
    } else {
        Why::TurnEnded
    }
}

/// Whether `news` of an earlier terminal still says how the run in `entry` stands: Heelr
/// started its worker again, and nothing it did since changed what it delivered before.
pub(crate) fn outlives(news: &News, entry: &Entry) -> bool {
    let delivery = entry.delivery.as_ref();
    news.kind.outlasts_a_quiet_turn() && delivery.is_some_and(|it| it.at <= news.at)
}

/// Whether the run in `entry` was delivered after `news`, and that delivery stands.
fn delivered_since(entry: &Entry, news: &News) -> bool {
    let delivery = entry.delivery.as_ref();
    delivery.is_some_and(|it| it.at > news.at)
}

/// What waits on the engineer at `at`, from the terminals in `live`, the space's `news`, and
/// `places`, the folder of each run's work. docs/drover.md gives the rules, under Inbox.
pub(crate) fn items(
    live: &[Entry],
    news: &[News],
    places: &BTreeMap<String, PathBuf>,
    unopened: &Unopened<'_>,
    at: u64,
) -> Vec<Item> {
    let mut last: BTreeMap<&str, &News> = BTreeMap::new();
    // Each worker whose run got a review, by its run and its terminal.
    let mut reviewed: BTreeSet<(&str, &str)> = BTreeSet::new();
    // When the engineer last approved each run.
    let mut approved: BTreeMap<&str, u64> = BTreeMap::new();
    // The finding confirmed after each run's approval, until it's settled.
    let mut late: BTreeMap<&str, &News> = BTreeMap::new();
    // News of a finding a verifier couldn't tell on doesn't say how the run stands.
    for item in news.iter().filter(|item| item.kind != Kind::Unsettled) {
        last.insert(&item.run, item);
        if item.kind == Kind::Reviewing {
            reviewed.insert((&item.run, &item.address));
        }
        match item.kind {
            Kind::Approved => {
                approved.insert(&item.run, item.at);
            }
            // The engineer approved without it, so the approval doesn't keep the run out.
            Kind::ConfirmedLate => {
                approved.remove(item.run.as_str());
                late.insert(&item.run, item);
            }
            _ => {}
        }
        if item.settles_late() {
            late.remove(item.run.as_str());
        }
    }

    let mut items = Vec::new();
    for entry in live {
        let told = entry
            .run
            .as_deref()
            .and_then(|run| last.remove(run))
            .filter(|news| news.address == entry.address || outlives(news, entry))
            // News from before the delivery doesn't say how the delivery's review went.
            .filter(|news| !delivered_since(entry, news));
        // Whatever terminal its worker has now, unless another run took the name since.
        let late = entry
            .run
            .as_deref()
            .and_then(|run| late.remove(run))
            .filter(|news| !delivered_since(entry, news))
            .filter(|news| news.address == entry.address || !unopened.started_since(news));
        let is_ours = entry.run.is_some() || entry.role == Some(Role::Drover);
        if !is_ours {
            continue;
        }
        let status = entry.status.as_ref();
        if status == Some(&AgentState::Blocked) {
            let since = told
                .filter(|news| news.kind == Kind::NeedsYou)
                .map(|news| news.at);
            items.push(Item::of(entry, Why::NeedsYou, since, waits_for(entry)));
            continue;
        }
        // An agent that works waits on nobody, whatever the news last said. The exception is
        // a finding confirmed after an approval, which stays until its fix is delivered.
        let working = status == Some(&AgentState::Working);
        if entry.run.is_none() || (working && late.is_none()) {
            continue;
        }
        let failed = told.filter(|news| news.kind == Kind::Failed && !working);
        let told = failed.or(late).or(told);
        // The approval counts while the delivery it's of stands, whatever terminal the worker
        // has now. docs/drover.md says why, under Inbox.
        let approved = entry
            .run
            .as_deref()
            .and_then(|run| approved.get(run))
            .zip(entry.delivery.as_ref())
            .is_some_and(|(at, delivered)| delivered.at <= *at);
        // A run under review waits on its reviewers, and is ready when they finish. One
        // the engineer approved waits on nobody, and so does one that's done. One they
        // asked for changes on, or sent work, waits on its worker.
        let elsewhere = approved
            || told.is_some_and(|news| {
                matches!(
                    news.kind,
                    Kind::Reviewing
                        | Kind::Approved
                        | Kind::ChangesRequested
                        | Kind::WorkSent
                        | Kind::Done
                )
            });
        let reviewing = told.is_some_and(|news| news.kind == Kind::Reviewing);
        let told = told.and_then(|news| {
            let why = match news.kind {
                // The run stays approved until its worker delivers again.
                Kind::Ready | Kind::ReviewStopped | Kind::TurnEnded if approved => return None,
                Kind::Ready => Why::Ready,
                Kind::ReviewStopped | Kind::ConfirmedLate => Why::NeedsYou,
                Kind::TurnEnded => Why::TurnEnded,
                Kind::Failed => Why::Failed,
                // The agent isn't blocked now, so the news is out of date.
                Kind::NeedsYou | Kind::WorkingAgain => return None,
                // What the run waits on isn't the engineer. The drover's end names no run.
                Kind::Reviewing
                | Kind::Approved
                | Kind::ChangesRequested
                | Kind::WorkSent
                | Kind::Done
                | Kind::Unsettled
                | Kind::DroverEnded
                | Kind::Setting => {
                    return None;
                }
            };
            Some((why, news))
        });
        match (told, reported(entry)) {
            // No news says how the delivery's review went, so the run isn't called ready yet.
            (None, Some(Why::Ready)) if !elsewhere || (reviewing && !approved) => {
                let run = entry.run.as_deref().unwrap_or_default();
                let delivered = entry.delivery.as_ref().map(|delivery| delivery.at);
                match unopened.awaits(run, reviewing) {
                    Awaits::Watcher | Awaits::Worker => {}
                    Awaits::Up => {
                        let detail = Some(NOT_STARTED.to_string());
                        items.push(Item::of(entry, Why::NotReviewed, delivered, detail));
                    }
                    Awaits::Engineer => items.push(Item::of(entry, Why::Ready, None, None)),
                }
            }
            // A worker that reports an error failed, whatever its review does.
            (None, Some(why)) if elsewhere && why != Why::Failed => {}
            // The worker failed after the news was made, and nothing recorded it.
            (Some((why, _)), Some(Why::Failed)) if why != Why::Failed => {
                items.push(Item::of(entry, Why::Failed, None, entry.message.clone()));
            }
            (Some((why, news)), _) => {
                items.push(Item::of(entry, why, Some(news.at), news.detail.clone()));
            }
            (None, Some(why)) => {
                let detail = (why == Why::Failed)
                    .then(|| entry.message.clone())
                    .flatten();
                items.push(Item::of(entry, why, None, detail));
            }
            (None, None) => {}
        }
    }
    // A worker's terminal stays in the folder it started in, so where Heelr recorded the
    // run's work comes first.
    for item in &mut items {
        if let Some(place) = item.run.as_ref().and_then(|run| places.get(run)) {
            item.folder = Some(place.clone());
        }
    }
    // What's left is the news of runs with no live terminal.
    let since = at.saturating_sub(FAILED_KEPT_MS);
    for told in last.into_values() {
        let folder = places.get(&told.run);
        let reviewing = told.kind == Kind::Reviewing;
        let delivered = unopened.delivered_after(told);
        // Its review has still to open, whatever the news before the delivery said.
        if folder.is_some() && (reviewing || delivered.is_some()) {
            let (why, since, detail) = match unopened.awaits(&told.run, reviewing) {
                Awaits::Watcher | Awaits::Worker => continue,
                Awaits::Engineer => (Why::Ready, delivered, None),
                Awaits::Up => (
                    Why::NotReviewed,
                    unopened.delivered_at(&told.run),
                    Some(NOT_STARTED.to_string()),
                ),
            };
            items.push(Item {
                since: since.or(Some(told.at)),
                detail,
                ..Item::gone(told, why, folder)
            });
            continue;
        }
        let failed = told.kind == Kind::Failed && told.at >= since;
        let late = late
            .remove(told.run.as_str())
            .filter(|news| !unopened.started_since(news));
        let told = match late {
            Some(late) if !failed => late,
            // It's of an earlier run that had this name, or `late` would hold it.
            None if told.kind == Kind::ConfirmedLate => continue,
            _ => told,
        };
        let why = match told.kind {
            Kind::Failed if told.at >= since => Why::Failed,
            Kind::Ready
                if folder.is_some()
                    && reviewed.contains(&(told.run.as_str(), told.address.as_str())) =>
            {
                Why::Ready
            }
            Kind::ReviewStopped | Kind::ConfirmedLate if folder.is_some() => Why::NeedsYou,
            _ => continue,
        };
        items.push(Item::gone(told, why, folder));
    }
    // The most urgent first, and the longest wait first among equals. `sort_by_key` is
    // stable, so items with no time keep the order `hc` listed their terminals in.
    items.sort_by_key(|item| (item.why, item.since.unwrap_or(0)));
    items
}

/// Puts `paused` first in `items` while `heelr pause` has the space paused, since `paused`,
/// so a paused space waits on the engineer. [`note_no_drover`] goes before it.
pub fn note_paused(items: &mut Vec<Item>, paused: Option<u64>) {
    let Some(since) = paused else {
        return;
    };
    let why = Why::Paused;
    items.insert(
        0,
        Item {
            why,
            label: why.label(),
            address: String::new(),
            role: None,
            run: None,
            since: Some(since),
            detail: Some(PAUSED_DETAIL.to_string()),
            folder: None,
            no_review: false,
        },
    );
}

/// Whether `item`, of a run called ready, waits on the engineer. One whose worker has a change to
/// make waits on the worker, until it stops short of the change, which the item then says.
fn waits_unfixed(item: &mut Item, space: &Space, live: &[Entry], at: u64) -> bool {
    let run = item.run.as_deref().unwrap_or_default();
    let worker = live
        .iter()
        .find(|it| it.address == item.address && it.run == item.run);
    let status = worker.and_then(|it| it.status.as_ref());
    // A review that can't be read leaves the item as the news has it.
    let Ok(Some(owed)) = reviewing::owed_by(space, run, status, at) else {
        return true;
    };
    item.why = match owed.worker {
        Worker::Works | Worker::Blocked => return false,
        Worker::Ended => Why::TurnEnded,
        Worker::Stopped => Why::NeedsYou,
    };
    (item.label, item.since) = (item.why.label(), None);
    item.detail = Some(owed.to_line());
    true
}

/// The inbox of what `gathered` holds, at the time `at`, for `heelr inbox` and `heelr
/// status` alike. While the space is paused, news waits for the drover on purpose, so no
/// item says it hasn't been told, and a worker whose last turn the pause ended waits on
/// `heelr resume`, so it isn't listed as having ended its turn.
pub(crate) fn of_gathered(gathered: &Gathered, at: u64) -> Vec<Item> {
    let Gathered {
        terminals,
        news,
        waiting,
        places,
        unsent,
        untold,
        waited,
        nudged,
        paused,
        folder,
        reviewed,
        ..
    } = gathered;
    let mut items = items(
        terminals,
        news,
        places,
        &Unopened::of(folder, terminals),
        at,
    );
    items.retain_mut(|item| item.why != Why::Ready || waits_unfixed(item, folder, terminals, at));
    if let Some(paused) = paused {
        // `heelr up` refuses a paused space, and `heelr resume` starts no watcher.
        for item in items.iter_mut().filter(|it| it.why == Why::NotReviewed) {
            item.detail = Some(unopened::NOT_STARTED_PAUSED.to_string());
        }
        items.retain(|item| {
            item.why != Why::TurnEnded
                || !terminals.iter().any(|entry| {
                    entry.address == item.address
                        && paused.stopped_turn(&entry.address, entry.turns)
                })
        });
    }
    note_waiting(&mut items, waiting);
    note_unsent(&mut items, unsent, terminals, news);
    note_no_review(&mut items, reviewed);
    if paused.is_none() {
        note_untold(&mut items, untold, *waited, nudged.as_ref(), terminals, at);
    }
    note_paused(&mut items, paused.as_ref().map(|paused| paused.at));
    note_no_drover(&mut items, terminals);
    items
}

/// Says on each run's item whether its worktree has a round to open, whatever put the run in
/// the inbox. `reviewed` holds the top folder of each worktree with one.
fn note_no_review(items: &mut [Item], reviewed: &[PathBuf]) {
    // The same folder can be reached by a link, so what's compared is where each one is.
    let real = |path: &Path| path.canonicalize().ok();
    let reviewed: BTreeSet<PathBuf> = reviewed.iter().filter_map(|root| real(root)).collect();
    for item in items.iter_mut().filter(|item| item.run.is_some()) {
        let top = item.folder.as_deref().and_then(git::top_on_disk);
        item.no_review = !top
            .and_then(real)
            .is_some_and(|top| reviewed.contains(&top));
    }
}

/// Puts `no drover` first in `items` while one of the herd in `live` lives and no drover
/// does. Nothing brings the herd's work in until `heelr up` starts a drover.
pub fn note_no_drover(items: &mut Vec<Item>, live: &[Entry]) {
    let has = |wanted: fn(&Role) -> bool| {
        live.iter()
            .any(|entry| entry.role.as_ref().is_some_and(wanted))
    };
    if has(|role| *role == Role::Drover) || !has(Role::is_herd) {
        return;
    }
    let why = Why::NoDrover;
    items.insert(
        0,
        Item {
            why,
            label: why.label(),
            address: String::new(),
            role: None,
            run: None,
            since: None,
            detail: Some(NO_DROVER_DETAIL.to_string()),
            folder: None,
            no_review: false,
        },
    );
}

/// Says that the live drover in `live` hasn't taken the news in `untold`, once the oldest
/// has waited [`UNTOLD_AFTER_MS`] at `at`, or [`UNTOLD_WITH_WAIT_MS`] when `waited` says a
/// `heelr news wait` ran in the last [`WAIT_SEEN_MS`]. When `nudged` says `hc` typed this
/// drover a nudge since the oldest piece, the drover might still be in a turn, so it gets
/// [`watch::AGAIN_MS`], after which the watcher nudges it again. The drover's instructions
/// tell it to wait for the news and not to look, so nothing else would show it. A drover
/// that's blocked already has an item, which gets the note.
pub fn note_untold(
    items: &mut Vec<Item>,
    untold: &[News],
    waited: Option<u64>,
    nudged: Option<&watch::Nudged>,
    live: &[Entry],
    at: u64,
) {
    let Some(oldest) = untold.first() else {
        return;
    };
    let Some(drover) = live
        .iter()
        .find(|entry| entry.role.as_ref() == Some(&Role::Drover))
    else {
        return;
    };
    let waits = waited.is_some_and(|waited| at.saturating_sub(waited) <= WAIT_SEEN_MS);
    let nudged =
        nudged.is_some_and(|nudged| nudged.address == drover.address && nudged.at >= oldest.at);
    let after = match (nudged, waits) {
        (true, _) => watch::AGAIN_MS,
        (false, true) => UNTOLD_WITH_WAIT_MS,
        (false, false) => UNTOLD_AFTER_MS,
    };
    if at.saturating_sub(oldest.at) < after {
        return;
    }
    let pieces = match untold.len() {
        1 => "1 piece of news".to_string(),
        more => format!("{more} pieces of news"),
    };
    let caught = if waits {
        ", and its `heelr news wait` didn't take it"
    } else {
        ""
    };
    let note = if nudged {
        format!(
            "the drover was nudged and hasn't read {pieces}{caught}: ask it to run `heelr news read`"
        )
    } else {
        format!(
            "`hc` hasn't sent the drover its nudge for {pieces}{caught}: anything in its prompt holds a send, even a key that answered a dialog, so send or clear it, and the watcher's log says why"
        )
    };
    if let Some(item) = items
        .iter_mut()
        .find(|item| item.address == drover.address && item.why == Why::NeedsYou)
    {
        item.detail = Some(match item.detail.take() {
            Some(detail) => format!("{detail}; {note}"),
            None => note,
        });
        return;
    }
    let why = Why::Untold;
    items.push(Item {
        why,
        label: why.label(),
        address: drover.address.clone(),
        role: drover.role.clone(),
        run: None,
        since: Some(oldest.at),
        detail: Some(note),
        folder: None,
        no_review: false,
    });
    items.sort_by_key(|item| (item.why, item.since.unwrap_or(0)));
}

/// Says on each blocked worker's item which submissions of the engineer's wait for it, from
/// `waiting`. The watcher sends them once the worker isn't blocked.
pub fn note_waiting(items: &mut [Item], waiting: &[Waiting]) {
    for item in items.iter_mut().filter(|item| item.why == Why::NeedsYou) {
        let ids: Vec<&str> = waiting
            .iter()
            .filter(|kept| item.run.as_ref() == Some(&kept.run))
            .map(|kept| kept.submission.as_str())
            .collect();
        if ids.is_empty() {
            continue;
        }
        let note = format!(
            "your submission {} {} for it",
            ids.join(", "),
            if ids.len() == 1 { "waits" } else { "wait" }
        );
        item.detail = Some(match item.detail.take() {
            Some(detail) => format!("{detail}; {note}"),
            None => note,
        });
    }
}

/// Says what the engineer hasn't submitted in each review of `unsent`, so a review whose
/// tab is closed still shows what it holds. A run that's already in `items` gets the count
/// on its item, and no second one. Any other run gets an item of its own, after everything
/// that's more urgent, with the longest wait first. It names the run's live terminal in
/// `live`, or the terminal the run's last news in `news` names once that's gone. A run
/// whose last news is `done` gets no item: its drafts stay in its review.
pub fn note_unsent(items: &mut Vec<Item>, unsent: &[Unsent], live: &[Entry], news: &[News]) {
    for review in unsent {
        let told = news.iter().rfind(|told| told.run == review.run);
        // A run that's done waits on nobody. Its drafts stay in its review.
        if told.is_some_and(|told| told.kind == Kind::Done) {
            continue;
        }
        let note = review.to_note();
        let run = Some(&review.run);
        if let Some(item) = items.iter_mut().find(|item| item.run.as_ref() == run) {
            // The news is older than what the engineer decided since.
            if let (Some(detail), Some(left)) = (&mut item.detail, review.left_unsettled) {
                *detail = reviewing::decided_since(detail, left);
            }
            item.detail = Some(match item.detail.take() {
                Some(detail) => format!("{detail}; {note}"),
                None => note,
            });
            continue;
        }
        let terminal = live.iter().find(|entry| entry.run.as_ref() == run);
        let why = Why::NotSubmitted;
        items.push(Item {
            why,
            label: why.label(),
            address: terminal
                .map(|entry| entry.address.clone())
                .or_else(|| told.map(|told| told.address.clone()))
                .unwrap_or_default(),
            role: terminal.and_then(|entry| entry.role.clone()),
            run: Some(review.run.clone()),
            since: Some(review.since),
            detail: Some(note),
            folder: Some(review.folder.clone()),
            no_review: false,
        });
    }
    items.sort_by_key(|item| (item.why, item.since.unwrap_or(0)));
}

/// The inbox of `space`, or of the space this runs in, at the time `at`.
///
/// # Errors
///
/// Returns [`Error::NoSpace`] when no space is named and this runs in no space's terminal. Returns
/// [`Error::State`] when a log in the space's state folder can't be read, and the error `hc`
/// reports when it can't list the space's terminals.
pub fn inbox(hc: &impl Hc, root: &Path, space: Option<&str>, at: u64) -> anyhow::Result<Inbox> {
    let gathered = status::gather(hc, root, space)?;
    let items = of_gathered(&gathered, at);
    Ok(Inbox {
        schema: SCHEMA,
        state: gathered.state(),
        paused_since: gathered.paused.as_ref().map(|paused| paused.at),
        items,
        space: gathered.space,
        space_name: gathered.space_name,
        demo: gathered.demo,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hc::fake::FakeHc;
    use crate::hc::{Detail, ROLE_LABEL, RUN_LABEL, Reported, SPACE_LABEL};
    use crate::run::Progress;
    use crate::state::Space;
    use std::time::Duration;

    const DAY: u64 = FAILED_KEPT_MS;

    fn entry(address: &str, status: Option<&str>, role: Option<&str>, run: Option<&str>) -> Entry {
        Entry {
            review_news: None,
            review_line: None,
            address: address.to_string(),
            agent: Some("claude-code".to_string()),
            model: None,
            status: status.map(AgentState::from),
            message: None,
            kind: None,
            cwd: None,
            role: role.map(Role::from),
            reviewer: None,
            reviewer_title: None,
            run: run.map(str::to_string),
            reviews: None,
            works_on: None,
            progress: None,
            delivery: None,
            own: false,
            turns: 0,
            space_name: None,
        }
    }

    /// The inbox of a space whose watcher is gone, where no run's delivery is recorded.
    fn items(
        live: &[Entry],
        news: &[News],
        places: &BTreeMap<String, PathBuf>,
        at: u64,
    ) -> Vec<Item> {
        let state = tempfile::tempdir().unwrap();
        let space = Space::own(state.path(), "sp1").unwrap();
        super::items(live, news, places, &Unopened::of(&space, live), at)
    }

    fn worker(address: &str, status: &str, run: &str) -> Entry {
        entry(address, Some(status), Some("worker"), Some(run))
    }

    fn news(at: u64, kind: Kind, run: &str, address: &str, detail: Option<&str>) -> News {
        News {
            at,
            kind,
            run: run.to_string(),
            address: address.to_string(),
            detail: detail.map(str::to_string),
        }
    }

    /// No run's work is anywhere Heelr recorded.
    fn nowhere() -> BTreeMap<String, PathBuf> {
        BTreeMap::new()
    }

    /// The work of `run` is in `folder`.
    fn place(run: &str, folder: &str) -> BTreeMap<String, PathBuf> {
        BTreeMap::from([(run.to_string(), PathBuf::from(folder))])
    }

    fn whys(items: &[Item]) -> Vec<(Why, &str)> {
        items
            .iter()
            .map(|item| (item.why, item.address.as_str()))
            .collect()
    }

    #[test]
    fn items_lists_a_blocked_worker_with_what_it_waits_for_and_since_when() {
        let mut blocked = worker("t2", "blocked", "fix-anchors");
        blocked.kind = Some("permission".to_string());
        blocked.message = Some("Run cargo test?".to_string());
        let log = [news(7, Kind::NeedsYou, "fix-anchors", "t2", Some("old"))];

        let items = items(&[blocked], &log, &nowhere(), 9);

        assert_eq!(
            items,
            [Item {
                why: Why::NeedsYou,
                label: "needs you",
                address: "t2".to_string(),
                role: Some(Role::Worker),
                run: Some("fix-anchors".to_string()),
                since: Some(7),
                detail: Some("permission: Run cargo test?".to_string()),
                folder: None,
                no_review: false,
            }]
        );
    }

    #[test]
    fn items_lists_a_blocked_worker_that_no_watcher_made_news_of() {
        let items = items(
            &[worker("t2", "blocked", "fix-anchors")],
            &[],
            &nowhere(),
            9,
        );

        assert_eq!(whys(&items), [(Why::NeedsYou, "t2")]);
        assert_eq!(items[0].since, None);
    }

    #[test]
    fn items_gives_a_blocked_worker_no_time_from_news_of_something_else() {
        let log = [news(7, Kind::Ready, "fix-anchors", "t2", None)];

        let items = items(
            &[worker("t2", "blocked", "fix-anchors")],
            &log,
            &nowhere(),
            9,
        );

        assert_eq!(whys(&items), [(Why::NeedsYou, "t2")]);
        assert_eq!(items[0].since, None, "the news at 7 says it was ready");
    }

    #[test]
    fn items_lists_a_blocked_drover_and_no_other_terminal_without_a_run() {
        let live = [
            entry("t1", Some("blocked"), Some("drover"), None),
            entry("t5", Some("blocked"), None, None),
            entry("t6", Some("blocked"), Some("watch"), None),
        ];

        let items = items(&live, &[], &nowhere(), 9);

        assert_eq!(whys(&items), [(Why::NeedsYou, "t1")]);
        assert_eq!(items[0].role, Some(Role::Drover));
    }

    #[test]
    fn items_lists_a_live_worker_by_the_last_news_of_its_run() {
        let live = [
            worker("t2", "done", "ready-run"),
            worker("t3", "done", "asking-run"),
            worker("t4", "error", "failed-run"),
            worker("t5", "working", "busy-run"),
        ];
        let log = [
            news(1, Kind::TurnEnded, "ready-run", "t2", None),
            news(2, Kind::WorkingAgain, "ready-run", "t2", None),
            news(3, Kind::Ready, "ready-run", "t2", None),
            news(4, Kind::TurnEnded, "asking-run", "t3", None),
            news(
                5,
                Kind::Failed,
                "failed-run",
                "t4",
                Some("exited with code 3"),
            ),
            news(6, Kind::Ready, "busy-run", "t5", None),
            news(7, Kind::WorkingAgain, "busy-run", "t5", None),
        ];

        let items = items(&live, &log, &nowhere(), 9);

        assert_eq!(
            whys(&items),
            [
                (Why::Failed, "t4"),
                (Why::TurnEnded, "t3"),
                (Why::Ready, "t2")
            ]
        );
        assert_eq!(items[0].detail.as_deref(), Some("exited with code 3"));
        assert_eq!(items[2].since, Some(3));
    }

    #[test]
    fn items_lists_a_worker_that_reports_an_error_that_no_watcher_made_news_of() {
        let mut failed = worker("t2", "error", "fix-anchors");
        failed.message = Some("API error".to_string());

        let items = items(&[failed], &[], &nowhere(), 9);

        assert_eq!(whys(&items), [(Why::Failed, "t2")]);
        assert_eq!(items[0].since, None);
        assert_eq!(items[0].detail.as_deref(), Some("API error"));
    }

    #[test]
    fn items_lists_a_worker_that_failed_after_the_last_news_of_its_run() {
        let log = [news(3, Kind::Ready, "fix-anchors", "t2", None)];

        let items = items(&[worker("t2", "error", "fix-anchors")], &log, &nowhere(), 9);

        assert_eq!(whys(&items), [(Why::Failed, "t2")]);
        assert_eq!(items[0].since, None, "the news at 3 says it was ready");
    }

    #[test]
    fn items_lists_a_worker_whose_turn_ended_that_no_watcher_made_news_of() {
        let items = items(&[worker("t2", "done", "fix-anchors")], &[], &nowhere(), 9);

        assert_eq!(whys(&items), [(Why::TurnEnded, "t2")]);
        assert_eq!(items[0].since, None);
    }

    #[test]
    fn items_lists_an_idle_worker_without_news_once_it_has_ended_a_turn() {
        let mut ended = worker("t2", "idle", "fix-anchors");
        ended.turns = 1;

        let items = items(&[ended], &[], &nowhere(), 9);

        assert_eq!(whys(&items), [(Why::TurnEnded, "t2")]);
    }

    #[test]
    fn items_leaves_out_an_idle_worker_that_never_had_a_task() {
        let items = items(&[worker("t2", "idle", "fix-anchors")], &[], &nowhere(), 9);

        assert_eq!(items, []);
    }

    #[test]
    fn items_leaves_out_a_working_worker_whose_last_news_says_it_was_ready() {
        let log = [news(3, Kind::Ready, "fix-anchors", "t2", None)];

        let items = items(
            &[worker("t2", "working", "fix-anchors")],
            &log,
            &nowhere(),
            9,
        );

        assert_eq!(items, []);
    }

    #[test]
    fn items_takes_what_a_worker_reports_when_the_news_that_it_needed_the_engineer_is_old() {
        let log = [news(1, Kind::NeedsYou, "fix-anchors", "t2", None)];

        let items = items(&[worker("t2", "done", "fix-anchors")], &log, &nowhere(), 9);

        assert_eq!(whys(&items), [(Why::TurnEnded, "t2")]);
        assert_eq!(items[0].since, None);
    }

    #[test]
    fn items_lists_no_drover_that_ended_a_turn() {
        let items = items(
            &[entry("t1", Some("done"), Some("drover"), None)],
            &[],
            &nowhere(),
            9,
        );

        assert_eq!(items, []);
    }

    #[test]
    fn items_drops_news_that_a_worker_needed_the_engineer_once_it_is_not_blocked() {
        let log = [news(1, Kind::NeedsYou, "fix-anchors", "t2", None)];

        let items = items(
            &[worker("t2", "working", "fix-anchors")],
            &log,
            &nowhere(),
            9,
        );

        assert_eq!(items, []);
    }

    #[test]
    fn items_takes_no_news_from_an_earlier_run_of_the_same_name() {
        let log = [news(1, Kind::Failed, "fix-anchors", "t2", None)];

        let items = items(
            &[worker("t9", "working", "fix-anchors")],
            &log,
            &nowhere(),
            9,
        );

        assert_eq!(items, []);
    }

    #[test]
    fn items_leaves_out_a_failed_run_once_it_is_done() {
        let log = [
            news(
                1,
                Kind::Failed,
                "fix-anchors",
                "t2",
                Some("its terminal is gone"),
            ),
            news(2, Kind::Done, "fix-anchors", "t2", None),
        ];

        let items = items(&[], &log, &nowhere(), 3);

        assert_eq!(items, []);
    }

    #[test]
    fn items_leaves_out_a_reviewed_run_with_no_terminal_once_it_is_done() {
        let log = [
            news(1, Kind::Reviewing, "fix-anchors", "t2", None),
            news(2, Kind::Ready, "fix-anchors", "t2", None),
            news(3, Kind::Done, "fix-anchors", "t2", None),
        ];

        let items = items(&[], &log, &place("fix-anchors", "/work"), 4);

        assert_eq!(items, []);
    }

    #[test]
    fn items_leaves_out_a_live_worker_whose_run_is_done_when_its_turn_ended() {
        let log = [news(2, Kind::Done, "fix-anchors", "t2", None)];

        let items = items(&[worker("t2", "done", "fix-anchors")], &log, &nowhere(), 3);

        assert_eq!(items, []);
    }

    #[test]
    fn items_keeps_a_failed_run_whose_terminal_is_gone_for_a_day() {
        let log = [
            news(1_000, Kind::Failed, "fresh", "t2", Some("killed")),
            news(999, Kind::Failed, "stale", "t3", None),
            news(1_000, Kind::Ready, "delivered", "t4", None),
        ];

        let items = items(&[], &log, &nowhere(), 1_000 + DAY);

        assert_eq!(
            items,
            [Item {
                why: Why::Failed,
                label: "failed",
                address: "t2".to_string(),
                role: None,
                run: Some("fresh".to_string()),
                since: Some(1_000),
                detail: Some("killed".to_string()),
                folder: None,
                no_review: false,
            }]
        );
    }

    #[test]
    fn items_puts_the_most_urgent_first_and_then_the_longest_wait() {
        let live = [
            worker("t2", "done", "b"),
            worker("t3", "done", "a"),
            worker("t4", "blocked", "c"),
        ];
        let log = [
            news(5, Kind::Ready, "b", "t2", None),
            news(3, Kind::Ready, "a", "t3", None),
            news(8, Kind::NeedsYou, "c", "t4", None),
        ];

        let items = items(&live, &log, &nowhere(), 9);

        assert_eq!(
            whys(&items),
            [
                (Why::NeedsYou, "t4"),
                (Why::Ready, "t3"),
                (Why::Ready, "t2")
            ]
        );
    }

    #[test]
    fn inbox_reads_the_spaces_terminals_and_its_news() {
        let folder = tempfile::tempdir().unwrap();
        let labels = [
            (SPACE_LABEL.to_string(), "sp1".to_string()),
            (ROLE_LABEL.to_string(), "worker".to_string()),
            (RUN_LABEL.to_string(), "fix-anchors".to_string()),
        ];
        let hc = FakeHc {
            terminals: vec![Detail {
                address: "t2".to_string(),
                labels: labels.into(),
                status: Some(Reported {
                    state: AgentState::Blocked,
                    app: Some("claude-code".to_string()),
                    msg: Some("Which anchor?".to_string()),
                    kind: Some("question".to_string()),
                }),
                ..Detail::default()
            }],
            ..FakeHc::default()
        };
        let log = Space::new(folder.path(), "sp1").unwrap().news();
        log.append(&news(7, Kind::NeedsYou, "fix-anchors", "t2", None))
            .unwrap();

        let inbox = inbox(&hc, folder.path(), Some("sp1"), 9).unwrap();

        assert_eq!(inbox.schema, SCHEMA);
        assert_eq!(inbox.space, "sp1");
        // The worker's drover isn't live.
        assert_eq!(
            whys(&inbox.items),
            [(Why::NoDrover, ""), (Why::NeedsYou, "t2")]
        );
        assert_eq!(inbox.items[1].since, Some(7));
        assert_eq!(
            inbox.items[1].detail.as_deref(),
            Some("question: Which anchor?")
        );
    }

    /// Space `sp1` with a drover in `t1` that's working, and its watcher in `t2`.
    fn a_space_that_is_up() -> FakeHc {
        let mut drover =
            crate::hc::fake::terminal("t1", &[(SPACE_LABEL, "sp1"), (ROLE_LABEL, "drover")]);
        drover.status = Some(crate::hc::fake::reported("working"));
        let watcher = crate::hc::fake::terminal(
            "t2",
            &[(crate::hc::WATCHED_LABEL, "sp1"), (ROLE_LABEL, "watch")],
        );
        FakeHc {
            terminals: vec![drover, watcher],
            ..FakeHc::default()
        }
    }

    #[test]
    fn inbox_puts_paused_first_and_says_the_space_is_paused() {
        let folder = tempfile::tempdir().unwrap();
        let hc = a_space_that_is_up();
        crate::pause::fixture::pause(folder.path(), "sp1", 7);

        let inbox = inbox(&hc, folder.path(), Some("sp1"), 9).unwrap();

        assert_eq!(inbox.state, State::Paused);
        assert_eq!(inbox.paused_since, Some(7));
        assert_eq!(whys(&inbox.items), [(Why::Paused, "")]);
        assert_eq!(inbox.items[0].detail.as_deref(), Some(PAUSED_DETAIL));
        assert_eq!(
            inbox.to_text(),
            "space sp1\n       paused         space, since 1970-01-01 00:00 UTC: run `heelr resume`"
        );
    }

    #[test]
    fn inbox_leaves_out_only_the_turns_the_pause_ended() {
        let folder = tempfile::tempdir().unwrap();
        let mut hc = a_space_that_is_up();
        for (address, run, turns) in [
            ("t3", "stopped", 1),
            ("t4", "asked", 1),
            ("t5", "told", 1),
            ("t6", "carried-on", 2),
        ] {
            let mut worker = crate::hc::fake::terminal(
                address,
                &[
                    (SPACE_LABEL, "sp1"),
                    (ROLE_LABEL, "worker"),
                    (RUN_LABEL, run),
                ],
            );
            worker.status = Some(crate::hc::fake::reported("idle"));
            worker.turn = turns;
            hc.terminals.push(worker);
        }
        let space = Space::new(folder.path(), "sp1").unwrap();
        space
            .news()
            .append(&news(5, Kind::TurnEnded, "told", "t5", None))
            .unwrap();
        crate::pause::fixture::pause_stopping(
            folder.path(),
            "sp1",
            7,
            &[("t3", 0), ("t5", 0), ("t6", 0)],
        );

        let paused = inbox(&hc, folder.path(), Some("sp1"), 9).unwrap();
        std::fs::remove_file(space.paused()).unwrap();
        let resumed = inbox(&hc, folder.path(), Some("sp1"), 9).unwrap();

        assert_eq!(
            whys(&paused.items),
            [
                (Why::Paused, ""),
                (Why::TurnEnded, "t4"),
                (Why::TurnEnded, "t6")
            ]
        );
        assert_eq!(
            whys(&resumed.items),
            [
                (Why::TurnEnded, "t3"),
                (Why::TurnEnded, "t4"),
                (Why::TurnEnded, "t6"),
                (Why::TurnEnded, "t5")
            ]
        );
    }

    #[test]
    fn inbox_says_a_space_is_up_and_then_down_once_down_holds_its_watcher() {
        let folder = tempfile::tempdir().unwrap();
        let hc = a_space_that_is_up();

        let before = inbox(&hc, folder.path(), Some("sp1"), 9).unwrap().state;
        let space = Space::new(folder.path(), "sp1").unwrap();
        crate::state::write_whole(&space.watcher_down(), "8").unwrap();
        let after = inbox(&hc, folder.path(), Some("sp1"), 9).unwrap().state;

        assert_eq!((before, after), (State::Up, State::Down));
    }

    #[test]
    fn inbox_says_nothing_untold_while_paused() {
        let folder = tempfile::tempdir().unwrap();
        let hc = a_space_that_is_up();
        let space = Space::new(folder.path(), "sp1").unwrap();
        space
            .news()
            .append(&news(1, Kind::Ready, "fix-anchors", "t3", None))
            .unwrap();
        crate::state::write_whole(&space.drover_taken(), r#"{"at":1,"news":null}"#).unwrap();
        let untold = inbox(&hc, folder.path(), Some("sp1"), UNTOLD_AFTER_MS + 5).unwrap();
        crate::pause::fixture::pause(folder.path(), "sp1", 7);

        let paused = inbox(&hc, folder.path(), Some("sp1"), UNTOLD_AFTER_MS + 5).unwrap();

        assert!(
            whys(&untold.items)
                .iter()
                .any(|(why, _)| *why == Why::Untold)
        );
        assert_eq!(whys(&paused.items), [(Why::Paused, "")]);
    }

    #[test]
    fn inbox_reads_each_workers_latest_progress() {
        let folder = tempfile::tempdir().unwrap();
        let labels = [
            (SPACE_LABEL.to_string(), "sp1".to_string()),
            (RUN_LABEL.to_string(), "fix-anchors".to_string()),
        ];
        let hc = FakeHc {
            terminals: vec![Detail {
                address: "t2".to_string(),
                labels: labels.into(),
                status: Some(Reported {
                    state: AgentState::Done,
                    app: None,
                    msg: None,
                    kind: None,
                }),
                turn: 1,
                ..Detail::default()
            }],
            ..FakeHc::default()
        };
        let log = Space::new(folder.path(), "sp1").unwrap().progress();
        log.append(&Progress {
            run: "fix-anchors".to_string(),
            at: 5,
            text: "ready".to_string(),
            done: Some(100),
            ready: true,
            starts: false,
            folder: None,
            tree: None,
            began: None,
        })
        .unwrap();

        let inbox = inbox(&hc, folder.path(), Some("sp1"), 9).unwrap();

        assert_eq!(whys(&inbox.items), [(Why::Ready, "t2")]);
    }

    /// A space `sp1` under `folder` whose worker in `t2` on `fix-anchors` ended its turn
    /// after it delivered the work in `work` at 5 and reported a status at 6, with the work
    /// unchanged since.
    fn status_after_an_unchanged_delivery(folder: &Path, work: &Path) -> FakeHc {
        let labels = [
            (SPACE_LABEL.to_string(), "sp1".to_string()),
            (RUN_LABEL.to_string(), "fix-anchors".to_string()),
        ];
        let space = Space::new(folder, "sp1").unwrap();
        let delivery = Progress {
            run: "fix-anchors".to_string(),
            at: 5,
            text: "ready".to_string(),
            done: Some(100),
            ready: true,
            starts: false,
            folder: Some(work.to_path_buf()),
            tree: crate::run::work_tree(&space, work),
            began: None,
        };
        let status = Progress {
            at: 6,
            text: "Delivered: checks pass".to_string(),
            ready: false,
            starts: false,
            folder: None,
            tree: None,
            ..delivery.clone()
        };
        space.progress().append(&delivery).unwrap();
        space.progress().append(&status).unwrap();
        FakeHc {
            terminals: vec![Detail {
                address: "t2".to_string(),
                labels: labels.into(),
                status: Some(Reported {
                    state: AgentState::Done,
                    app: None,
                    msg: None,
                    kind: None,
                }),
                turn: 1,
                ..Detail::default()
            }],
            ..FakeHc::default()
        }
    }

    #[test]
    fn inbox_still_lists_a_delivery_whose_worker_reported_a_status_after_it() {
        let folder = tempfile::tempdir().unwrap();
        let work = crate::git::fixture::repository();
        let hc = status_after_an_unchanged_delivery(folder.path(), work.path());

        let inbox = inbox(&hc, folder.path(), Some("sp1"), 9).unwrap();

        assert_eq!(whys(&inbox.items), [(Why::NotReviewed, "t2")]);
    }

    #[test]
    fn inbox_leaves_out_an_approved_run_whose_worker_reported_a_status_after_delivering() {
        let folder = tempfile::tempdir().unwrap();
        let work = crate::git::fixture::repository();
        let hc = status_after_an_unchanged_delivery(folder.path(), work.path());
        let log = Space::new(folder.path(), "sp1").unwrap().news();
        let approved = news(
            7,
            Kind::Approved,
            "fix-anchors",
            "t2",
            Some("in submission S1"),
        );
        let ready = news(
            8,
            Kind::Ready,
            "fix-anchors",
            "t2",
            Some("its worker's turn left the work as it was delivered"),
        );
        log.append(&approved).unwrap();
        log.append(&ready).unwrap();

        let inbox = inbox(&hc, folder.path(), Some("sp1"), 9).unwrap();

        assert_eq!(inbox.items, []);
    }

    #[test]
    fn inbox_opens_an_undelivered_worktree_run_in_its_worktree_and_not_its_terminals_folder() {
        let state = tempfile::tempdir().unwrap();
        let worktree = tempfile::tempdir().unwrap();
        let labels = [
            (SPACE_LABEL.to_string(), "sp1".to_string()),
            (RUN_LABEL.to_string(), "fix-anchors".to_string()),
        ];
        let hc = FakeHc {
            terminals: vec![Detail {
                address: "t2".to_string(),
                labels: labels.into(),
                status: Some(Reported {
                    state: AgentState::Done,
                    app: None,
                    msg: None,
                    kind: None,
                }),
                turn: 1,
                ..Detail::default()
            }],
            ..FakeHc::default()
        };
        let space = Space::new(state.path(), "sp1").unwrap();
        space
            .worktrees()
            .append(&crate::run::worktree::Worktree {
                run: "fix-anchors".to_string(),
                at: 1,
                repository: PathBuf::from("/work/.bare"),
                folder: worktree.path().to_path_buf(),
                branch: "fix-anchors".to_string(),
                commit: "abc".to_string(),
                from_branch: None,
            })
            .unwrap();
        space
            .news()
            .append(&news(5, Kind::TurnEnded, "fix-anchors", "t2", None))
            .unwrap();

        let inbox = inbox(&hc, state.path(), Some("sp1"), 9).unwrap();

        assert_eq!(whys(&inbox.items), [(Why::TurnEnded, "t2")]);
        assert_eq!(inbox.items[0].folder.as_deref(), Some(worktree.path()));
    }

    #[test]
    fn inbox_says_that_the_space_runs_a_demo() {
        let folder = tempfile::tempdir().unwrap();
        let demo = crate::state::Demo {
            space: "sp1".to_string(),
            folder: folder.path().join("demo"),
            at: 60_000,
            fake: false,
        };
        let pointer = Space::own(folder.path(), "sp1").unwrap().demo_pointer();
        crate::state::write_whole(&pointer, &serde_json::to_string(&demo).unwrap()).unwrap();

        let inbox = inbox(&FakeHc::default(), folder.path(), Some("sp1"), 9).unwrap();

        let json = serde_json::to_value(&inbox).unwrap();
        assert_eq!(json["demo"]["at"], 60_000);
    }

    #[test]
    fn to_text_gives_each_item_a_line() {
        let inbox = Inbox {
            schema: SCHEMA,
            state: State::Up,
            paused_since: None,
            space: "sp1".to_string(),
            space_name: None,
            demo: None,
            items: vec![
                Item {
                    why: Why::NeedsYou,
                    label: "needs you",
                    address: "t1".to_string(),
                    role: Some(Role::Drover),
                    run: None,
                    since: None,
                    detail: Some("question".to_string()),
                    folder: None,
                    no_review: false,
                },
                Item {
                    why: Why::Ready,
                    label: "ready",
                    address: "t2".to_string(),
                    role: Some(Role::Worker),
                    run: Some("fix-anchors".to_string()),
                    since: Some(1_795_000_320_000),
                    detail: None,
                    folder: None,
                    no_review: false,
                },
            ],
        };

        let text = inbox.to_text();

        assert_eq!(
            text,
            "space sp1\n\
             t1     needs you      drover: question\n\
             t2     ready          run fix-anchors, since 2026-11-18 11:12 UTC"
        );
    }

    #[test]
    fn untold_with_a_wait_leaves_a_wait_held_a_minute_time_to_take_the_news() {
        let caught_by = crate::news_wait::HELD + Duration::from_secs(15) + crate::news_wait::POLL;

        let after = Duration::from_millis(UNTOLD_WITH_WAIT_MS);

        assert_eq!(after, Duration::from_secs(120));
        assert!(after > caught_by, "{after:?} isn't after {caught_by:?}");
    }

    #[test]
    fn wait_seen_outlasts_the_time_between_a_waits_records() {
        let seen = Duration::from_millis(WAIT_SEEN_MS);

        assert!(seen > crate::news_wait::NOTED_EVERY, "{seen:?}");
    }

    #[test]
    fn note_untold_gives_a_drover_that_runs_a_wait_two_minutes() {
        let live = [entry("t1", Some("idle"), Some("drover"), None)];
        let untold = [news(5, Kind::Ready, "a", "t3", None)];
        let at = 4 + UNTOLD_WITH_WAIT_MS;
        let mut early = Vec::new();
        let mut late = Vec::new();

        note_untold(&mut early, &untold, Some(at), None, &live, at);
        note_untold(&mut late, &untold, Some(at), None, &live, at + 1);

        assert_eq!(early, []);
        assert_eq!(whys(&late), [(Why::Untold, "t1")]);
        assert_eq!(
            late[0].detail.as_deref(),
            Some(
                "`hc` hasn't sent the drover its nudge for 1 piece of news, and its `heelr news wait` didn't take it: anything in its prompt holds a send, even a key that answered a dialog, so send or clear it, and the watcher's log says why"
            )
        );
    }

    #[test]
    fn note_untold_gives_a_drover_whose_wait_stopped_a_minute() {
        let live = [entry("t1", Some("idle"), Some("drover"), None)];
        let untold = [news(5, Kind::Ready, "a", "t3", None)];
        let at = 5 + UNTOLD_AFTER_MS;
        let stale = at - WAIT_SEEN_MS - 1;
        let mut items = Vec::new();

        note_untold(&mut items, &untold, Some(stale), None, &live, at);

        assert_eq!(whys(&items), [(Why::Untold, "t1")]);
        assert!(
            !items[0]
                .detail
                .as_deref()
                .unwrap()
                .contains("heelr news wait"),
            "{items:?}"
        );
    }

    #[test]
    fn note_untold_counts_a_wait_seen_exactly_wait_seen_ago() {
        let live = [entry("t1", Some("idle"), Some("drover"), None)];
        let untold = [news(5, Kind::Ready, "a", "t3", None)];
        let at = 5 + UNTOLD_AFTER_MS;
        let mut items = Vec::new();

        note_untold(
            &mut items,
            &untold,
            Some(at - WAIT_SEEN_MS),
            None,
            &live,
            at,
        );

        assert_eq!(items, []);
    }

    #[test]
    fn inbox_reads_from_the_record_whether_the_drover_runs_a_wait() {
        let at = 5 + UNTOLD_AFTER_MS;
        let inbox_with = |record: &str| {
            let folder = tempfile::tempdir().unwrap();
            let hc = FakeHc {
                terminals: vec![Detail {
                    address: "t1".to_string(),
                    labels: [
                        (SPACE_LABEL.to_string(), "sp1".to_string()),
                        (ROLE_LABEL.to_string(), "drover".to_string()),
                    ]
                    .into(),
                    ..Detail::default()
                }],
                ..FakeHc::default()
            };
            let space = Space::new(folder.path(), "sp1").unwrap();
            space
                .news()
                .append(&news(5, Kind::Ready, "a", "t3", None))
                .unwrap();
            crate::state::write_whole(&space.drover_taken(), record).unwrap();
            whys(&inbox(&hc, folder.path(), Some("sp1"), at).unwrap().items)
                .into_iter()
                .map(|(why, address)| (why, address.to_string()))
                .collect::<Vec<_>>()
        };

        let without = inbox_with(r#"{"at":1,"news":null}"#);
        let with = inbox_with(&format!(r#"{{"at":1,"news":null,"waited":{at}}}"#));

        assert_eq!(without, [(Why::Untold, "t1".to_string())]);
        assert_eq!(with, []);
    }

    #[test]
    fn note_untold_says_the_drover_was_not_told_news_that_waited_a_minute() {
        let live = [
            worker("t2", "blocked", "fix-anchors"),
            entry("t1", Some("idle"), Some("drover"), None),
        ];
        let untold = [
            news(5, Kind::Ready, "a", "t3", None),
            news(6, Kind::Failed, "b", "t4", None),
        ];
        let mut items = items(&live, &[], &nowhere(), 9);

        note_untold(&mut items, &untold, None, None, &live, 5 + UNTOLD_AFTER_MS);

        assert_eq!(whys(&items), [(Why::Untold, "t1"), (Why::NeedsYou, "t2")]);
        assert_eq!(items[0].label, "not told");
        assert_eq!(items[0].role, Some(Role::Drover));
        assert_eq!(items[0].since, Some(5));
        assert_eq!(
            items[0].detail.as_deref(),
            Some(
                "`hc` hasn't sent the drover its nudge for 2 pieces of news: anything in its prompt holds a send, even a key that answered a dialog, so send or clear it, and the watcher's log says why"
            )
        );
    }

    #[test]
    fn note_untold_gives_a_nudged_drover_until_the_watcher_nudges_again() {
        let live = [entry("t1", Some("working"), Some("drover"), None)];
        let untold = [news(5, Kind::Ready, "a", "t3", None)];
        let nudged = watch::Nudged {
            at: 5,
            address: "t1".to_string(),
        };
        let at = 4 + watch::AGAIN_MS;
        let mut early = Vec::new();
        let mut late = Vec::new();

        note_untold(&mut early, &untold, None, Some(&nudged), &live, at);
        note_untold(&mut late, &untold, None, Some(&nudged), &live, at + 1);

        assert_eq!(early, []);
        assert_eq!(whys(&late), [(Why::Untold, "t1")]);
        assert_eq!(
            late[0].detail.as_deref(),
            Some(
                "the drover was nudged and hasn't read 1 piece of news: ask it to run `heelr news read`"
            )
        );
    }

    #[test]
    fn note_untold_counts_no_nudge_from_before_the_news_or_to_another_drover() {
        let live = [entry("t1", Some("idle"), Some("drover"), None)];
        let untold = [news(5, Kind::Ready, "a", "t3", None)];
        let nudges = [
            watch::Nudged {
                at: 4,
                address: "t1".to_string(),
            },
            watch::Nudged {
                at: 5,
                address: "t9".to_string(),
            },
        ];

        let noted = nudges.map(|nudged| {
            let mut items = Vec::new();
            note_untold(
                &mut items,
                &untold,
                None,
                Some(&nudged),
                &live,
                5 + UNTOLD_AFTER_MS,
            );
            whys(&items).len()
        });

        assert_eq!(noted, [1, 1]);
    }

    #[test]
    fn note_untold_says_nothing_of_news_younger_than_a_minute() {
        let live = [entry("t1", Some("idle"), Some("drover"), None)];
        let untold = [news(5, Kind::Ready, "a", "t3", None)];
        let mut items = Vec::new();

        note_untold(&mut items, &untold, None, None, &live, 4 + UNTOLD_AFTER_MS);

        assert_eq!(items, []);
    }

    #[test]
    fn note_untold_says_nothing_without_a_live_drover() {
        let live = [worker("t2", "working", "a")];
        let untold = [news(5, Kind::Ready, "a", "t3", None)];
        let mut items = Vec::new();

        note_untold(&mut items, &untold, None, None, &live, 5 + UNTOLD_AFTER_MS);

        assert_eq!(items, []);
    }

    #[test]
    fn note_untold_adds_its_note_to_a_blocked_drover() {
        let live = [entry("t1", Some("blocked"), Some("drover"), None)];
        let untold = [news(5, Kind::Ready, "a", "t3", None)];
        let mut items = items(&live, &[], &nowhere(), 9);

        note_untold(&mut items, &untold, None, None, &live, 5 + UNTOLD_AFTER_MS);

        assert_eq!(whys(&items), [(Why::NeedsYou, "t1")]);
        assert!(
            items[0]
                .detail
                .as_deref()
                .is_some_and(|detail| detail
                    .contains("hasn't sent the drover its nudge for 1 piece of news")),
            "{items:?}"
        );
    }

    #[test]
    fn note_no_drover_puts_it_first_while_a_worker_lives_without_a_drover() {
        let live = [worker("t2", "blocked", "fix-anchors")];
        let mut items = items(&live, &[], &nowhere(), 9);

        note_no_drover(&mut items, &live);

        assert_eq!(whys(&items), [(Why::NoDrover, ""), (Why::NeedsYou, "t2")]);
        assert_eq!(items[0].label, "no drover");
        assert_eq!(items[0].detail.as_deref(), Some("run `heelr up`"));
        assert_eq!((&items[0].run, &items[0].role), (&None, &None));
    }

    #[test]
    fn note_no_drover_counts_a_reviewer_as_the_herd() {
        let live = [entry("t4", Some("working"), Some("reviewer"), None)];
        let mut items = Vec::new();

        note_no_drover(&mut items, &live);

        assert_eq!(whys(&items), [(Why::NoDrover, "")]);
    }

    #[test]
    fn note_no_drover_adds_nothing_beside_a_drover_or_without_a_herd() {
        let led = [
            entry("t1", Some("idle"), Some("drover"), None),
            worker("t2", "working", "fix-anchors"),
        ];
        let no_herd = [
            entry("t5", None, Some("watch"), None),
            entry("t6", None, None, None),
        ];
        let mut beside_a_drover = Vec::new();
        let mut without_a_herd = Vec::new();

        note_no_drover(&mut beside_a_drover, &led);
        note_no_drover(&mut without_a_herd, &no_herd);

        assert_eq!(beside_a_drover, []);
        assert_eq!(without_a_herd, []);
    }

    #[test]
    fn to_text_names_the_space_on_its_no_drover_line() {
        let live = [worker("t2", "working", "fix-anchors")];
        let mut items = Vec::new();
        note_no_drover(&mut items, &live);
        let inbox = Inbox {
            schema: SCHEMA,
            state: State::Up,
            paused_since: None,
            space: "sp1".to_string(),
            space_name: None,
            demo: None,
            items,
        };

        let text = inbox.to_text();

        assert_eq!(
            text,
            "space sp1\n       no drover      space: run `heelr up`"
        );
    }

    #[test]
    fn to_text_says_when_nothing_waits() {
        let inbox = Inbox {
            schema: SCHEMA,
            state: State::Up,
            paused_since: None,
            space: "sp1".to_string(),
            space_name: None,
            demo: None,
            items: Vec::new(),
        };

        assert_eq!(inbox.to_text(), "nothing to do in space sp1");
    }

    #[test]
    fn to_text_names_the_space_by_its_name_with_its_id_beside_it() {
        let inbox = Inbox {
            schema: SCHEMA,
            state: State::Up,
            paused_since: None,
            space: "sp1".to_string(),
            space_name: Some("Heelr".to_string()),
            demo: None,
            items: Vec::new(),
        };

        assert_eq!(inbox.to_text(), "nothing to do in space Heelr (sp1)");
    }

    #[test]
    fn why_serialises_in_kebab_case() {
        let json =
            serde_json::to_string(&[Why::NeedsYou, Why::TurnEnded, Why::NotSubmitted]).unwrap();

        assert_eq!(json, r#"["needs-you","turn-ended","not-submitted"]"#);
    }

    /// A worker that ended its turn after `heelr run deliver`.
    fn delivered(address: &str, run: &str) -> Entry {
        let mut entry = worker(address, "done", run);
        entry.progress = Some(crate::run::Progress {
            run: run.to_string(),
            at: 1,
            text: "ready".to_string(),
            done: Some(100),
            ready: true,
            starts: false,
            folder: None,
            tree: None,
            began: None,
        });
        entry.delivery.clone_from(&entry.progress);
        entry
    }

    #[test]
    fn items_lists_a_delivered_run_as_ready_when_no_news_says_its_review_started() {
        let items = items(&[delivered("t2", "fix-anchors")], &[], &nowhere(), 9);

        assert_eq!(whys(&items), [(Why::Ready, "t2")]);
    }

    #[test]
    fn items_leaves_out_a_delivered_run_while_its_review_goes_on() {
        let log = [news(3, Kind::Reviewing, "fix-anchors", "t2", None)];
        let mut watcher = worker("t9", "running", "fix-anchors");
        (watcher.role, watcher.run) = (Some(Role::Watch), None);
        let live = [delivered("t2", "fix-anchors"), watcher];

        let items = items(&live, &log, &nowhere(), 9);

        assert_eq!(items, []);
    }

    #[test]
    fn items_lists_a_run_with_a_finding_confirmed_after_its_approval_while_its_worker_works() {
        let late = Some("F2 was confirmed");
        let mut log = vec![
            news(3, Kind::Approved, "fix-anchors", "t2", None),
            news(4, Kind::ConfirmedLate, "fix-anchors", "t2", late),
        ];
        let places = BTreeMap::from([("fix-anchors".to_string(), PathBuf::from("/repos/fix"))]);

        let working = items(&[worker("t2", "working", "fix-anchors")], &log, &places, 9);
        let gone = items(&[], &log, &places, 9);
        log.push(news(5, Kind::Approved, "fix-anchors", "t2", None));
        let approved = items(&[delivered("t2", "fix-anchors")], &log, &places, 9);
        log.insert(2, news(5, Kind::WorkingAgain, "fix-anchors", "t2", None));
        let fixing = items(
            &[worker("t2", "working", "fix-anchors")],
            &log[..3],
            &places,
            9,
        );
        log[2] = news(5, Kind::Ready, "fix-anchors", "t2", Some("round 1 ended"));
        let ended = items(&[delivered("t2", "fix-anchors")], &log[..3], &places, 9);
        log[2] = news(5, Kind::Ready, "fix-anchors", "t2", None);
        let ready = items(&[delivered("t2", "fix-anchors")], &log[..3], &places, 9);

        assert_eq!(whys(&ready), [(Why::Ready, "t2")]);
        for items in [working, gone, fixing, ended] {
            assert_eq!(whys(&items), [(Why::NeedsYou, "t2")]);
            assert_eq!(items[0].detail.as_deref(), late);
        }
        assert_eq!(approved, []);
    }

    #[test]
    fn items_lists_a_worker_that_reports_an_error_while_its_review_goes_on() {
        let log = [news(3, Kind::Reviewing, "fix-anchors", "t2", None)];

        let items = items(&[worker("t2", "error", "fix-anchors")], &log, &nowhere(), 9);

        assert_eq!(whys(&items), [(Why::Failed, "t2")]);
    }

    #[test]
    fn items_leaves_out_a_run_once_the_engineer_gave_a_verdict_on_it() {
        let listed: Vec<Vec<Item>> = [Kind::Approved, Kind::ChangesRequested, Kind::WorkSent]
            .into_iter()
            .map(|verdict| {
                let log = [
                    news(3, Kind::ReviewStopped, "fix-anchors", "t2", Some("out")),
                    news(4, verdict, "fix-anchors", "t2", Some("in submission S1")),
                ];
                items(&[delivered("t2", "fix-anchors")], &log, &nowhere(), 9)
            })
            .collect();

        assert_eq!(listed, [vec![], vec![], vec![]]);
    }

    /// A worker in `address` whose last report is a delivery made at `at`.
    fn delivered_at(address: &str, run: &str, at: u64) -> Entry {
        let mut entry = delivered(address, run);
        entry.progress.as_mut().unwrap().at = at;
        entry.delivery.as_mut().unwrap().at = at;
        entry
    }

    #[test]
    fn items_leaves_out_an_approved_run_whose_worker_was_started_again_in_another_terminal() {
        let log = [
            news(3, Kind::Ready, "fix-anchors", "t2", Some("nothing to fix")),
            news(
                4,
                Kind::Approved,
                "fix-anchors",
                "t2",
                Some("in submission S1"),
            ),
        ];

        let items = items(&[delivered_at("t9", "fix-anchors", 2)], &log, &nowhere(), 9);

        assert_eq!(items, []);
    }

    #[test]
    fn items_leaves_out_an_approved_run_whose_worker_then_ended_a_turn_without_delivering() {
        let log = [
            news(
                4,
                Kind::Approved,
                "fix-anchors",
                "t2",
                Some("in submission S1"),
            ),
            news(5, Kind::WorkingAgain, "fix-anchors", "t9", None),
            news(6, Kind::TurnEnded, "fix-anchors", "t9", None),
        ];

        let items = items(&[delivered_at("t9", "fix-anchors", 2)], &log, &nowhere(), 9);

        assert_eq!(items, []);
    }

    #[test]
    fn items_lists_an_approved_run_again_once_its_worker_delivers_again() {
        let log = [
            news(
                4,
                Kind::Approved,
                "fix-anchors",
                "t2",
                Some("in submission S1"),
            ),
            news(7, Kind::Ready, "fix-anchors", "t9", Some("nothing to fix")),
        ];

        let items = items(&[delivered_at("t9", "fix-anchors", 6)], &log, &nowhere(), 9);

        assert_eq!(whys(&items), [(Why::Ready, "t9")]);
        assert_eq!(items[0].since, Some(7));
    }

    #[test]
    fn items_lists_an_approved_run_whose_worker_reported_progress_since_and_ended_its_turn() {
        let log = [
            news(
                4,
                Kind::Approved,
                "fix-anchors",
                "t2",
                Some("in submission S1"),
            ),
            news(6, Kind::TurnEnded, "fix-anchors", "t9", None),
        ];
        let mut entry = delivered_at("t9", "fix-anchors", 5);
        entry.progress.as_mut().unwrap().ready = false;
        entry.delivery = None;

        let items = items(&[entry], &log, &nowhere(), 9);

        assert_eq!(whys(&items), [(Why::TurnEnded, "t9")]);
    }

    #[test]
    fn items_takes_no_approval_from_an_earlier_run_of_the_same_name() {
        let log = [news(
            4,
            Kind::Approved,
            "fix-anchors",
            "t2",
            Some("in submission S1"),
        )];
        let mut started = worker("t9", "done", "fix-anchors");
        started.turns = 1;
        started.progress = Some(crate::run::Progress {
            run: "fix-anchors".to_string(),
            at: 3,
            text: "started".to_string(),
            done: None,
            ready: false,
            starts: true,
            folder: None,
            tree: None,
            began: None,
        });

        let items = items(&[started], &log, &nowhere(), 9);

        assert_eq!(whys(&items), [(Why::TurnEnded, "t9")]);
    }

    #[test]
    fn items_lists_an_approved_run_whose_restarted_worker_is_blocked_or_failed() {
        let log = [news(
            4,
            Kind::Approved,
            "fix-anchors",
            "t2",
            Some("in submission S1"),
        )];
        let reporting = |status: &str| {
            let mut entry = delivered_at("t9", "fix-anchors", 2);
            entry.status = Some(AgentState::from(status));
            entry
        };

        let blocked = items(&[reporting("blocked")], &log, &nowhere(), 9);
        let failed = items(&[reporting("error")], &log, &nowhere(), 9);

        assert_eq!(whys(&blocked), [(Why::NeedsYou, "t9")]);
        assert_eq!(whys(&failed), [(Why::Failed, "t9")]);
    }

    #[test]
    fn items_lists_a_worker_that_reports_an_error_after_the_engineer_approved_its_run() {
        let log = [news(
            4,
            Kind::Approved,
            "fix-anchors",
            "t2",
            Some("in submission S1"),
        )];

        let items = items(&[worker("t2", "error", "fix-anchors")], &log, &nowhere(), 9);

        assert_eq!(whys(&items), [(Why::Failed, "t2")]);
    }

    #[test]
    fn items_lists_a_run_whose_review_stopped_as_needing_the_engineer_with_the_reason() {
        let log = [news(
            4,
            Kind::ReviewStopped,
            "fix-anchors",
            "t2",
            Some("its rounds ran out"),
        )];

        let items = items(&[delivered("t2", "fix-anchors")], &log, &nowhere(), 9);

        assert_eq!(whys(&items), [(Why::NeedsYou, "t2")]);
        assert_eq!(items[0].since, Some(4));
        assert_eq!(items[0].detail.as_deref(), Some("its rounds ran out"));
    }

    #[test]
    fn items_lists_a_run_as_ready_with_what_its_review_found() {
        let log = [
            news(3, Kind::Reviewing, "fix-anchors", "t2", None),
            news(4, Kind::Ready, "fix-anchors", "t2", Some("nothing to fix")),
        ];

        let items = items(&[delivered("t2", "fix-anchors")], &log, &nowhere(), 9);

        assert_eq!(whys(&items), [(Why::Ready, "t2")]);
        assert_eq!(items[0].detail.as_deref(), Some("nothing to fix"));
    }

    #[test]
    fn note_waiting_names_each_submission_on_its_blocked_worker() {
        let kept = |run: &str, submission: &str| Waiting {
            worktree: "heelr".to_string(),
            root: std::path::PathBuf::from("work"),
            submission: submission.to_string(),
            round: 1,
            run: run.to_string(),
            pointer: "read it".to_string(),
            at: 9,
        };
        let mut asking = worker("t2", "blocked", "fix-anchors");
        asking.kind = Some("permission".to_string());
        let live = [
            asking,
            worker("t3", "blocked", "add-tests"),
            worker("t4", "blocked", "fix-docs"),
            worker("t5", "error", "fix-shell"),
            entry("t1", Some("blocked"), Some("drover"), None),
        ];
        let mut items = items(&live, &[], &nowhere(), 9);
        let waiting = [
            kept("fix-anchors", "S1"),
            kept("add-tests", "S1"),
            kept("add-tests", "S2"),
            kept("fix-shell", "S3"),
        ];

        note_waiting(&mut items, &waiting);

        let details: Vec<(&str, Option<&str>)> = items
            .iter()
            .map(|item| (item.address.as_str(), item.detail.as_deref()))
            .collect();
        assert_eq!(
            details,
            [
                ("t2", Some("permission; your submission S1 waits for it")),
                ("t3", Some("your submission S1, S2 wait for it")),
                ("t4", None),
                ("t1", None),
                ("t5", None),
            ]
        );
    }

    #[test]
    fn items_gives_a_live_run_the_folder_it_was_delivered_in_and_not_its_terminals() {
        let mut ready = delivered("t2", "fix-anchors");
        ready.cwd = Some("/work/main".to_string());
        let mut drover = entry("t1", Some("blocked"), Some("drover"), None);
        drover.cwd = Some("/work".to_string());

        let items = items(
            &[drover, ready],
            &[],
            &place("fix-anchors", "/work/fix-anchors"),
            9,
        );

        let folders: Vec<_> = items.iter().map(|item| item.folder.clone()).collect();
        assert_eq!(folders, [None, Some(PathBuf::from("/work/fix-anchors"))]);
    }

    #[test]
    fn items_gives_a_live_run_the_folder_its_terminal_is_in_when_none_is_recorded() {
        let mut ready = delivered("t2", "fix-anchors");
        ready.cwd = Some("/work/fix-anchors".to_string());

        let items = items(&[ready], &[], &place("move-labels", "/work/move-labels"), 9);

        assert_eq!(items[0].folder, Some(PathBuf::from("/work/fix-anchors")));
    }

    #[test]
    fn items_lists_a_reviewed_run_whose_terminal_is_gone_as_ready_with_its_folder() {
        let log = [
            news(3, Kind::Reviewing, "fix-anchors", "t2", None),
            news(5, Kind::Ready, "fix-anchors", "t2", Some("nothing to fix")),
        ];

        let items = items(
            &[],
            &log,
            &place("fix-anchors", "/work/fix-anchors"),
            9 + DAY,
        );

        assert_eq!(
            items,
            [Item {
                why: Why::Ready,
                label: "ready",
                address: "t2".to_string(),
                role: None,
                run: Some("fix-anchors".to_string()),
                since: Some(5),
                detail: Some("nothing to fix".to_string()),
                folder: Some(PathBuf::from("/work/fix-anchors")),
                no_review: false,
            }]
        );
    }

    #[test]
    fn items_lists_a_run_whose_review_stopped_after_its_terminal_went() {
        let log = [news(
            5,
            Kind::ReviewStopped,
            "fix-anchors",
            "t2",
            Some("3 rounds"),
        )];

        let items = items(&[], &log, &place("fix-anchors", "/work/fix-anchors"), 9);

        assert_eq!(whys(&items), [(Why::NeedsYou, "t2")]);
        assert_eq!(items[0].folder, Some(PathBuf::from("/work/fix-anchors")));
        assert_eq!(items[0].detail.as_deref(), Some("3 rounds"));
    }

    #[test]
    fn items_leaves_out_a_gone_run_that_was_ready_with_no_review() {
        let log = [news(5, Kind::Ready, "fix-anchors", "t2", None)];

        let items = items(&[], &log, &place("fix-anchors", "/work/fix-anchors"), 9);

        assert_eq!(items, []);
    }

    #[test]
    fn items_leaves_out_a_gone_run_whose_review_ended_when_nothing_says_where_its_work_is() {
        let log = [
            news(3, Kind::Reviewing, "fix-anchors", "t2", None),
            news(5, Kind::Ready, "fix-anchors", "t2", None),
            news(5, Kind::ReviewStopped, "move-labels", "t3", None),
        ];

        let items = items(&[], &log, &place("another", "/work/another"), 9);

        assert_eq!(items, []);
    }

    #[test]
    fn items_counts_no_review_of_an_earlier_worker_for_a_gone_run() {
        let log = [
            news(3, Kind::Reviewing, "fix-anchors", "t2", None),
            news(5, Kind::Ready, "fix-anchors", "t7", None),
        ];

        let items = items(&[], &log, &place("fix-anchors", "/work/fix-anchors"), 9);

        assert_eq!(items, []);
    }

    #[test]
    fn items_leaves_out_a_gone_run_once_the_engineer_gave_a_verdict_on_it() {
        for verdict in [Kind::Approved, Kind::ChangesRequested] {
            let log = [
                news(3, Kind::Reviewing, "fix-anchors", "t2", None),
                news(5, Kind::Ready, "fix-anchors", "t2", None),
                news(7, verdict, "fix-anchors", "t2", None),
            ];

            let items = items(&[], &log, &place("fix-anchors", "/work/fix-anchors"), 9);

            assert_eq!(items, [], "{verdict:?}");
        }
    }

    #[test]
    fn items_gives_a_failed_run_whose_terminal_is_gone_its_folder() {
        let log = [news(5, Kind::Failed, "fix-anchors", "t2", None)];

        let items = items(&[], &log, &place("fix-anchors", "/work/fix-anchors"), 9);

        assert_eq!(whys(&items), [(Why::Failed, "t2")]);
        assert_eq!(items[0].folder, Some(PathBuf::from("/work/fix-anchors")));
    }

    #[test]
    fn inbox_lists_a_gone_run_only_while_its_folder_is_still_there() {
        let state = tempfile::tempdir().unwrap();
        let work = tempfile::tempdir().unwrap();
        let space = Space::new(state.path(), "sp1").unwrap();
        for (run, address, folder) in [
            ("fix-anchors", "t2", work.path().to_path_buf()),
            ("move-labels", "t3", work.path().join("removed")),
        ] {
            space
                .progress()
                .append(&Progress {
                    run: run.to_string(),
                    at: 2,
                    text: "ready".to_string(),
                    done: Some(100),
                    ready: true,
                    starts: false,
                    folder: Some(folder),
                    tree: None,
                    began: None,
                })
                .unwrap();
            space
                .news()
                .append(&news(5, Kind::ReviewStopped, run, address, None))
                .unwrap();
        }

        let inbox = inbox(&FakeHc::default(), state.path(), Some("sp1"), 9).unwrap();

        assert_eq!(whys(&inbox.items), [(Why::NeedsYou, "t2")]);
        assert_eq!(inbox.items[0].folder.as_deref(), Some(work.path()));
    }

    /// What the engineer hasn't sent to `run`: `count` decisions, the earliest made at
    /// `since`.
    fn unsent(run: &str, count: usize, since: u64) -> Unsent {
        Unsent {
            run: run.to_string(),
            folder: PathBuf::from("/work").join(run),
            since,
            count,
            left_unsettled: None,
        }
    }

    #[test]
    fn note_unsent_lists_a_run_with_something_to_submit_that_waits_for_nothing_else() {
        let live = [worker("t7", "working", "fix-anchors")];
        let mut items = items(&live, &[], &nowhere(), 9);

        note_unsent(&mut items, &[unsent("fix-anchors", 2, 6)], &live, &[]);

        assert_eq!(
            items,
            [Item {
                why: Why::NotSubmitted,
                label: "not sent",
                address: "t7".to_string(),
                role: Some(Role::Worker),
                run: Some("fix-anchors".to_string()),
                since: Some(6),
                detail: Some("2 decisions to send".to_string()),
                folder: Some(PathBuf::from("/work/fix-anchors")),
                no_review: false,
            }]
        );
    }

    #[test]
    fn note_unsent_leaves_out_a_run_whose_last_news_is_done() {
        let log = [
            news(1, Kind::Approved, "fix-anchors", "t2", None),
            news(2, Kind::Done, "fix-anchors", "t2", None),
        ];
        let mut items = items(&[], &log, &nowhere(), 9);

        note_unsent(&mut items, &[unsent("fix-anchors", 2, 6)], &[], &log);

        assert_eq!(items, []);
    }

    #[test]
    fn note_unsent_lists_a_run_whose_done_news_was_followed_by_other_news() {
        let log = [
            news(2, Kind::Done, "fix-anchors", "t2", None),
            news(3, Kind::WorkingAgain, "fix-anchors", "t5", None),
        ];
        let mut items = items(&[], &log, &nowhere(), 9);

        note_unsent(&mut items, &[unsent("fix-anchors", 2, 6)], &[], &log);

        assert_eq!(items.len(), 1, "{items:?}");
    }

    #[test]
    fn note_unsent_puts_the_count_on_the_item_a_run_already_has() {
        let live = [
            delivered("t2", "fix-anchors"),
            delivered("t3", "move-labels"),
        ];
        let log = [news(
            4,
            Kind::Ready,
            "fix-anchors",
            "t2",
            Some("nothing to fix"),
        )];
        let mut items = items(&live, &log, &nowhere(), 9);
        let unsent = [unsent("fix-anchors", 1, 6), unsent("move-labels", 2, 7)];

        note_unsent(&mut items, &unsent, &live, &log);

        let listed: Vec<_> = items
            .iter()
            .map(|item| (item.why, item.address.as_str(), item.detail.as_deref()))
            .collect();
        assert_eq!(
            listed,
            [
                (Why::Ready, "t3", Some("2 decisions to send")),
                (Why::Ready, "t2", Some("nothing to fix; 1 decision to send")),
            ]
        );
        assert_eq!(items[1].since, Some(4), "the item keeps its own time");
    }

    #[test]
    fn note_unsent_takes_out_of_the_news_what_the_engineer_has_decided_since() {
        let live = [delivered("t2", "fix-anchors")];
        let detail = "round 2 found nothing to fix, 1 finding still open, for the engineer to decide because a verifier couldn't tell";
        let log = [news(4, Kind::Ready, "fix-anchors", "t2", Some(detail))];
        let mut items = items(&live, &log, &nowhere(), 9);
        let decided = Unsent {
            left_unsettled: Some(0),
            ..unsent("fix-anchors", 1, 6)
        };

        note_unsent(&mut items, &[decided], &live, &log);

        assert_eq!(
            items[0].detail.as_deref(),
            Some("round 2 found nothing to fix, 1 finding still open; 1 decision to send")
        );
    }

    #[test]
    fn note_unsent_names_the_terminal_of_the_last_news_of_a_run_with_no_live_terminal() {
        let log = [
            news(3, Kind::Ready, "fix-anchors", "t2", None),
            news(4, Kind::Approved, "fix-anchors", "t5", None),
            news(5, Kind::Approved, "another", "t8", None),
        ];
        let mut items = items(&[], &log, &nowhere(), 9);
        let unsent = [unsent("fix-anchors", 1, 6), unsent("no-news", 1, 7)];

        note_unsent(&mut items, &unsent, &[], &log);

        assert_eq!(
            whys(&items),
            [(Why::NotSubmitted, "t5"), (Why::NotSubmitted, "")]
        );
        assert_eq!(items[0].role, None);
    }

    #[test]
    fn note_unsent_puts_its_items_last_with_the_longest_wait_first() {
        let live = [delivered("t2", "ready-run")];
        let log = [news(8, Kind::Ready, "ready-run", "t2", None)];
        let mut items = items(&live, &log, &nowhere(), 9);
        let unsent = [unsent("later", 1, 5), unsent("earlier", 1, 3)];

        note_unsent(&mut items, &unsent, &live, &log);

        let runs: Vec<_> = items.iter().map(|item| item.run.as_deref()).collect();
        assert_eq!(runs, [Some("ready-run"), Some("earlier"), Some("later")]);
    }

    #[test]
    fn inbox_lists_a_review_the_engineer_commented_on_and_did_not_submit() {
        let (state, repo, space) = crate::reviewer::fixture::reviewed();
        crate::fixes::fixture::deliver(&space, "fix-anchors", repo.path(), 0);
        let said = crate::comments::Said {
            body: "name this".to_string(),
            ..crate::comments::Said::default()
        };
        crate::comments::add(&space, repo.path(), said, 5).unwrap();

        let inbox = inbox(&FakeHc::default(), state.path(), Some("sp1"), 9).unwrap();

        assert_eq!(whys(&inbox.items), [(Why::NotSubmitted, "")]);
        assert_eq!(inbox.items[0].run.as_deref(), Some("fix-anchors"));
        assert_eq!(inbox.items[0].since, Some(5));
        assert_eq!(inbox.items[0].detail.as_deref(), Some("1 decision to send"));
        assert_eq!(
            inbox.items[0].folder,
            Some(crate::git::root(repo.path()).unwrap())
        );
        assert_eq!(
            inbox.to_text(),
            "space sp1\n       not sent       run fix-anchors, since 1970-01-01 00:00 UTC: 1 decision to send"
        );
    }
}
