//! `heelr status`: the terminals in a space, and what each one reports.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::clean;
use crate::demo::{self, Notice};
use crate::down::reflection::Outlook;
#[cfg(doc)]
use crate::error::Error;
use crate::findings::{Reviewer, role_title};
use crate::fixes;
use crate::hc::{
    AgentState, Hc, MODEL_LABEL, RUN_LABEL, Role, Seen, live_of, seen_in_space, space_of,
    space_shown,
};
use crate::inbox::{self, Item};
use crate::pause::{self, Paused, State};
use crate::report::kind_label;
use crate::review;
use crate::reviewing::{self, Live, Standing, WorksOn};
use crate::run::{Progress, last_deliveries, work_folders};
use crate::state::Space;
use crate::unsent::{self, Unsent};
use crate::up::{self, Revived};
use crate::waiting::{self, Waiting};
use crate::watch::{self, Kind, Logged, News};

pub mod all;

/// The version of the JSON this command prints. A mod checks it before it reads the rest.
pub const SCHEMA: u32 = 1;

/// How many pieces of news the report carries, the newest first.
pub const NEWS_SHOWN: usize = 5;

/// How many of the things the watcher wrote the report carries, the newest first.
pub const LOG_SHOWN: usize = 40;

/// A day, in milliseconds.
const DAY_MS: u64 = 24 * 60 * 60 * 1000;

#[derive(Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(rename = "StatusReport"))]
pub struct Report {
    pub schema: u32,
    pub space: String,
    /// The name the Herdr app shows for the space. `None` when no live terminal is in one of
    /// the app's tabs.
    pub space_name: Option<String>,
    pub terminals: Vec<Entry>,
    /// Why the space looks the way it does, while it runs a demo. `None` otherwise.
    pub demo: Option<Notice>,
    /// What waits on the engineer, the most urgent first.
    pub inbox: Vec<Item>,
    /// The latest news of the space's runs, the newest first.
    pub news: Vec<Told>,
    /// How many things `heelr clean` would list: the runs that are over, and the reviews
    /// whose worktree is gone.
    pub leftovers: usize,
    /// The last things the space's watcher wrote to its terminal, the newest first.
    pub log: Vec<Logged>,
    /// The watcher this command started, or failed to start, because the space's drover or
    /// herd is live and its watcher isn't. `None` when it started none.
    pub watcher: Option<Revived>,
    /// Whether the space is up, paused, or down.
    pub state: State,
    /// When `heelr pause` paused the space, in milliseconds since the Unix epoch. `None`
    /// unless it's paused.
    pub paused_since: Option<u64>,
    /// What `heelr down` would do about a reflection. `heelr status` fills it in from the
    /// engineer's settings, and it's `None` where no settings were read.
    pub reflect: Option<Outlook>,
    /// Why the space couldn't be read, in an entry of `heelr status --all`. `space_name` is
    /// then still given when a terminal has it, and `state` is `down` even for a live space.
    pub error: Option<String>,
}

/// A piece of news, with the words a panel shows for its kind. The CLI owns the wording,
/// so a mod doesn't keep a copy of it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Told {
    #[serde(flatten)]
    pub news: News,
    pub label: &'static str,
}

impl From<News> for Told {
    fn from(news: News) -> Self {
        Self {
            label: kind_label(news.kind),
            news,
        }
    }
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(rename = "Terminal"))]
pub struct Entry {
    pub address: String,
    /// The program in the terminal, as herdr-core names it: `claude-code`, or `bash`.
    pub agent: Option<String>,
    /// The model Heelr started the agent on. `None` is the agent's own default.
    pub model: Option<String>,
    /// What the agent reports: `working`, `blocked`, `idle`, or `done`. A shell reports nothing.
    pub status: Option<AgentState>,
    /// One line on the agent's current step, when it gives one.
    pub message: Option<String>,
    /// What a blocked agent waits for, as it names it: `permission`, or `question`.
    pub kind: Option<String>,
    pub cwd: Option<String>,
    /// What Heelr started the terminal for: `drover`, `worker`, `reviewer`, or `watch`.
    pub role: Option<Role>,
    /// Which reviewer it is, by name, such as `security`. Empty for any other role.
    pub reviewer: Option<Reviewer>,
    /// What a panel calls that reviewer, such as `security reviewer`.
    pub reviewer_title: Option<String>,
    /// The run a worker is doing.
    pub run: Option<String>,
    /// The run whose review a reviewer or a verifier works on. Only [`report`] sets it.
    pub reviews: Option<String>,
    #[serde(skip)]
    pub works_on: Option<WorksOn>,
    /// What the worker last reported about its run with `heelr run status`.
    pub progress: Option<Progress>,
    /// The run's latest news, or `changes-requested` until it's settled. It can be of an earlier
    /// terminal of the run, and an `approved` one then counts only while its delivery stands. `ready`
    /// is None while the worker has a change to make.
    pub review_news: Option<Told>,
    /// Where the review of a worker's run stands, as its pane's header says it. None without a
    /// review, or when it can't be read. Only [`report`] sets it.
    pub review_line: Option<String>,
    /// The run's last delivery, while it stands, as [`crate::run::last_delivery`] says. A
    /// worker that ended its turn is ready by it, as the watcher says.
    #[serde(skip)]
    pub delivery: Option<Progress>,
    /// Whether the command that made this report ran in this terminal. An agent that reads
    /// the report then knows which line is its own. Only [`report`] sets it.
    pub own: bool,
    /// How many turns the agent has ended. An agent that never had a task is at 0, and is
    /// idle without having ended anything.
    #[serde(skip)]
    pub turns: u64,
    /// The name the Herdr app shows for the terminal's space. A terminal the app shows in no
    /// tab, such as a watcher, has none.
    #[serde(skip)]
    pub space_name: Option<String>,
}

impl Report {
    /// The report as a person reads it in a terminal.
    pub fn to_text(&self) -> String {
        let mut lines: Vec<String> = self.demo.iter().map(|demo| demo.line.clone()).collect();
        lines.extend(self.watcher.iter().map(|revived| revived.line.clone()));
        lines.push(format!(
            "space {}",
            space_shown(&self.space, self.space_name.as_deref())
        ));
        if let Some(since) = self.paused_since {
            lines.push(format!(
                "paused since {}: {}",
                crate::report::utc(since),
                inbox::PAUSED_DETAIL
            ));
        }
        if self.terminals.is_empty() {
            lines.push("no live terminals".to_string());
        }
        if self
            .inbox
            .iter()
            .any(|item| item.why == inbox::Why::NoDrover)
        {
            lines.push(format!("no drover: {}", inbox::NO_DROVER_DETAIL));
        }
        for entry in &self.terminals {
            let mut line = format!(
                "{:<6} {:<12} {:<8} {}",
                entry.address,
                entry.agent.as_deref().unwrap_or("-"),
                entry.status.as_ref().map_or("-", AgentState::as_str),
                entry
                    .role
                    .as_ref()
                    .map_or_else(String::new, |role| role_title(role, entry.reviewer)),
            );
            if let Some(model) = &entry.model {
                let _ = write!(line, " on {model}");
            }
            if let Some(run) = entry.run.as_ref().or(entry.reviews.as_ref()) {
                let _ = write!(line, " {run}");
            }
            if let Some(progress) = &entry.progress {
                if let Some(done) = progress.done {
                    let _ = write!(line, " {done}%");
                }
                let _ = write!(line, " {}", progress.text);
            }
            if entry.own {
                line = format!("{}  (this terminal)", line.trim_end());
            }
            lines.push(line.trim_end().to_string());
        }
        lines.join("\n").trim_end().to_string()
    }
}

/// The live terminals in the space with the id `space`, with no progress attached.
///
/// # Errors
///
/// Returns the error `hc` reports when it can't list the space's terminals or describe one of them.
pub fn live(hc: &impl Hc, space: &str) -> anyhow::Result<Vec<Entry>> {
    Ok(entries(seen_in_space(hc, space)?))
}

/// An entry for each terminal of `seen`, with no progress attached.
fn entries(seen: Vec<Seen>) -> Vec<Entry> {
    seen.into_iter()
        .map(|Seen { listed, mut detail }| {
            let reviewer = Reviewer::of(&detail.labels);
            Entry {
                role: Role::of(&detail.labels),
                reviewer,
                reviewer_title: reviewer.map(Reviewer::title),
                works_on: WorksOn::of(&detail.labels),
                reviews: None,
                run: detail.labels.remove(RUN_LABEL),
                model: detail.labels.remove(MODEL_LABEL),
                progress: None,
                review_news: None,
                review_line: None,
                delivery: None,
                own: false,
                turns: detail.turn,
                space_name: detail.space_name(),
                kind: detail
                    .status
                    .as_ref()
                    .and_then(|reported| reported.kind.clone()),
                // From the same `hc get` as the message and the kind, so an agent that
                // reports between the listing and the get isn't shown as still working
                // with its error's message. The listing's word stands in when it has none.
                status: detail
                    .status
                    .as_ref()
                    .map(|reported| reported.state.clone())
                    .or(listed.status),
                message: detail.status.and_then(|reported| reported.msg),
                address: listed.address,
                agent: listed.agent,
                cwd: listed.cwd,
            }
        })
        .collect()
}

/// What `heelr status` and `heelr inbox` both read about a space, so the two can't read it
/// differently.
pub(crate) struct Gathered {
    pub space: String,
    /// The name the Herdr app shows for the space, when a live terminal is in one of its tabs.
    pub space_name: Option<String>,
    /// The live terminals, each worker with its run's latest progress.
    pub terminals: Vec<Entry>,
    /// All the space's news, the oldest first.
    pub news: Vec<News>,
    /// The engineer's submissions that wait for a blocked worker.
    pub waiting: Vec<Waiting>,
    /// Where each run's work is, by run name, for a run whose folder is still there.
    pub places: BTreeMap<String, PathBuf>,
    /// The top folder of each worktree that has a review round.
    pub reviewed: Vec<PathBuf>,
    /// The space's state folder.
    pub folder: Space,
    /// What the engineer hasn't submitted in each of the space's reviews.
    pub unsent: Vec<Unsent>,
    /// The news that waits for the drover, which it hasn't taken, the oldest first.
    pub untold: Vec<News>,
    /// When a `heelr news wait` last said it was running for the drover.
    pub waited: Option<u64>,
    /// The last nudge the watcher typed into a drover's terminal.
    pub nudged: Option<watch::Nudged>,
    pub demo: Option<Notice>,
    /// The space's pause, while `heelr pause` has it paused.
    pub paused: Option<Paused>,
    /// Whether `heelr down` holds the space's watcher down.
    pub held_down: bool,
}

impl Gathered {
    /// Whether the space is up, paused, or down.
    pub fn state(&self) -> State {
        let lead = |role: &Role| matches!(role, Role::Drover | Role::Watch);
        let live = self
            .terminals
            .iter()
            .any(|entry| entry.role.as_ref().is_some_and(lead));
        State::of(self.paused.is_some(), self.held_down, live)
    }
}

/// Reads `space`, or the space of the terminal this runs in when `space` is `None`. Each
/// worker's progress and the space's news come from its folder under `root`.
pub(crate) fn gather(hc: &impl Hc, root: &Path, space: Option<&str>) -> anyhow::Result<Gathered> {
    let space = space_of(hc, space)?;
    let seen = seen_in_space(hc, &space)?;
    gather_from(hc, root, &space, seen)
}

/// The news that says how the review of the run in `entry` stands, from the run's start at
/// `started`. Only `changes-requested` outlasts turns, because one can end any other state.
fn review_news<'a>(news: &'a [News], entry: &Entry, started: u64) -> Option<&'a News> {
    let run = entry.run.as_deref()?;
    let mut told = news
        .iter()
        .rev()
        .filter(|told| told.run == run && told.at >= started && told.kind != Kind::Unsettled)
        .peekable();
    // A worker started again in a new terminal keeps an approval only while its delivery stands.
    let last = told.peek().copied().filter(|told| {
        told.kind != Kind::Approved || told.address == entry.address || inbox::outlives(told, entry)
    });
    told.find(|told| !told.kind.is_of_a_turn())
        .filter(|told| told.kind == Kind::ChangesRequested)
        .or(last)
}

/// [`gather`] for the space with the id `space`, whose terminals are `seen`.
pub(crate) fn gather_from(
    hc: &impl Hc,
    root: &Path,
    space: &str,
    seen: Vec<Seen>,
) -> anyhow::Result<Gathered> {
    let space = space.to_string();
    let folder = Space::new(root, &space)?;
    // Each log is read once, for every run.
    let records = folder.progress().read::<Progress>()?.records;
    let news = folder.news().read::<News>()?.records;
    let waiting = waiting::waiting(&folder)?;
    // A worktree that was removed has no review to open.
    let mut places = work_folders(&folder)?;
    places.retain(|_, place| place.is_dir());

    let mut terminals = entries(seen);
    let told: Vec<(&str, u64)> = news
        .iter()
        .map(|item| (item.run.as_str(), item.at))
        .collect();
    let runs = terminals.iter().filter_map(|entry| entry.run.as_deref());
    let mut deliveries = last_deliveries(&folder, runs, &records, &told);
    // A run that reuses a name starts with none of the last one's news.
    let started: BTreeMap<String, u64> = records
        .iter()
        .filter(|record| record.starts)
        .map(|record| (record.run.clone(), record.at))
        .collect();
    let mut progress: BTreeMap<String, Progress> = records
        .into_iter()
        .map(|progress| (progress.run.clone(), progress))
        .collect();
    for entry in &mut terminals {
        if let Some(run) = &entry.run {
            entry.delivery = deliveries.remove(run);
            entry.progress = progress.remove(run);
            let started = started.get(run).copied().unwrap_or_default();
            entry.review_news = review_news(&news, entry, started).cloned().map(Told::from);
        }
    }

    // A record of what the drover took that can't be read costs the line that says it wasn't
    // told, and no more: the watcher says why in its log.
    let untold = watch::untold(&folder, &news)
        .map(Vec::from)
        .unwrap_or_default();
    let reviews = review::all(&folder)?;
    for entry in &mut terminals {
        let Some(works_on) = &entry.works_on else {
            continue;
        };
        let mut all = reviews.iter();
        if let Some((_, rounds)) = all.find(|(worktree, _)| *worktree == works_on.worktree)
            && let Some(first) = rounds.first()
        {
            // A later run can be delivered in the worktree while the agent still reads this one's.
            let read = rounds.iter().find(|round| Some(round.n) == works_on.round);
            entry.reviews = match read {
                Some(round) => fixes::delivery_of(&folder, round)?.map(|made| made.run),
                None => fixes::last_delivered(&folder, &first.root)?,
            };
        }
    }
    Ok(Gathered {
        paused: pause::read(&folder)?,
        held_down: folder.watcher_down().exists(),
        untold,
        waited: watch::last_wait(&folder),
        nudged: watch::last_nudge(&folder),
        demo: demo::notice(hc, root, Some(&space))?,
        space_name: terminals.iter().find_map(|entry| entry.space_name.clone()),
        space,
        terminals,
        news,
        waiting,
        places,
        unsent: unsent::in_space(&folder, &reviews)?,
        reviewed: reviews
            .into_iter()
            .filter_map(|(_, rounds)| rounds.into_iter().next())
            .map(|first| first.root)
            .collect(),
        folder,
    })
}

/// Reports on `space`, or on the space of the terminal this runs in when `space` is `None`.
/// `at` is the time now, which decides how long a failed run stays in the inbox. A piece of
/// news stays in the report for `news_days` days, which `news.days` sets. Older news is
/// still in the log, and still decides the inbox, until `heelr clean` removes it.
///
/// # Errors
///
/// Returns [`Error::NoSpace`] when no space is named and this terminal carries no space label.
/// Returns the error `hc` reports when it can't list the space's terminals, and [`Error::State`]
/// when the space's state folder can't be read.
pub fn report(
    hc: &impl Hc,
    root: &Path,
    space: Option<&str>,
    news_days: u32,
    at: u64,
) -> anyhow::Result<Report> {
    let gathered = gather(hc, root, space)?;
    report_of(hc, root, gathered, None, news_days, at)
}

/// [`report`], after it starts the space's watcher when the space needs one, as
/// [`up::revive`] says, and with what that did. `heelr` is the program the watcher runs, and
/// `settings` the engineer's settings file, which can set a review's rounds.
/// The check and the report share one listing of the space, which is read again only when
/// the check changed the space.
///
/// # Errors
///
/// Returns [`Error::NoSpace`] when no space is named and this terminal carries no space label.
/// Returns the error `hc` reports when it can't list the space's terminals, and [`Error::State`]
/// when the space's state folder can't be read.
pub fn report_reviving(
    hc: &impl Hc,
    root: &Path,
    space: Option<&str>,
    heelr: &Path,
    settings: Option<&Path>,
    news_days: u32,
    at: u64,
) -> anyhow::Result<Report> {
    let space = space_of(hc, space)?;
    let mut seen = seen_in_space(hc, &space)?;
    let revival = up::revive_from(hc, root, &space, &live_of(&seen), heelr, at);
    // The watcher starts before the report, so the report lists it.
    if revival.changed {
        seen = seen_in_space(hc, &space)?;
    }
    let gathered = gather_from(hc, root, &space, seen)?;
    let mut report = report_of(hc, root, gathered, settings, news_days, at)?;
    report.watcher = revival.revived;
    Ok(report)
}

/// The report on what `gathered` holds.
fn report_of(
    hc: &impl Hc,
    root: &Path,
    gathered: Gathered,
    settings: Option<&Path>,
    news_days: u32,
    at: u64,
) -> anyhow::Result<Report> {
    let inbox = inbox::of_gathered(&gathered, at);
    let state = gathered.state();
    let Gathered {
        space,
        space_name,
        mut terminals,
        news,
        waiting,
        demo,
        paused,
        ..
    } = gathered;
    for entry in &mut terminals {
        entry.own = hc.own_address() == Some(entry.address.as_str());
    }

    let folder = Space::new(root, &space)?.only_viewed();
    let folder = folder.with_settings(settings.map(Path::to_path_buf));
    let agents = terminals.iter().filter_map(|it| it.works_on.clone());
    let agents: Live = agents.collect();
    for entry in &mut terminals {
        if entry.role == Some(Role::Worker)
            && let Some(run) = &entry.run
        {
            // A review that can't be read costs the line that says where it stands, and no more.
            let mut standing =
                reviewing::standing_of_run(&folder, run, entry.status.as_ref(), at).unwrap_or(None);
            if let Some(standing) = &mut standing {
                standing.see_agents(&agents, at);
            }
            if standing.as_ref().is_some_and(Standing::is_owed) {
                let news = &mut entry.review_news;
                news.take_if(|told| told.news.kind == Kind::Ready);
            }
            entry.review_line = standing.map(|standing| standing.line);
        }
    }
    let leftovers = clean::leftovers(
        &folder,
        &clean::kept(&terminals, &inbox, &waiting, &news, at),
    )?;
    let log = watch::latest(&folder, LOG_SHOWN)?;
    let since = at.saturating_sub(u64::from(news_days) * DAY_MS);
    let news = news
        .into_iter()
        .rev()
        .filter(|news| news.at >= since)
        .take(NEWS_SHOWN)
        .map(Told::from)
        .collect();

    Ok(Report {
        schema: SCHEMA,
        demo,
        space,
        space_name,
        terminals,
        inbox,
        news,
        leftovers,
        log,
        watcher: None,
        state,
        paused_since: paused.map(|paused| paused.at),
        reflect: None,
        error: None,
    })
}

#[cfg(test)]
mod tests {
    use std::assert_matches;

    use super::*;
    use crate::error::Error;
    use crate::error::error_of;
    use crate::hc::fake::{FakeHc, reporting, terminal};
    use crate::hc::{
        REVIEW_LABEL, REVIEWER_LABEL, ROLE_LABEL, SPACE_LABEL, WATCHED_LABEL, WHERE_LABEL,
    };
    use crate::reviewer::fixture::name_of;
    use crate::state::write_whole;

    /// A state folder with nothing in it. No test writes to it.
    fn root() -> std::path::PathBuf {
        std::env::temp_dir().join("heelr-status-tests-empty")
    }

    fn two_spaces() -> FakeHc {
        FakeHc {
            own_address: Some("t2".to_string()),
            terminals: vec![
                reporting(
                    "t1",
                    "idle",
                    None,
                    &[(SPACE_LABEL, "sp1"), (ROLE_LABEL, "drover")],
                ),
                reporting(
                    "t2",
                    "working",
                    Some("Moving the anchors"),
                    &[
                        (SPACE_LABEL, "sp1"),
                        (ROLE_LABEL, "worker"),
                        (RUN_LABEL, "fix-anchors"),
                    ],
                ),
                reporting("t3", "blocked", None, &[(SPACE_LABEL, "sp2")]),
            ],
            ..FakeHc::default()
        }
    }

    #[test]
    fn report_says_since_when_the_space_is_paused_and_carries_its_state() {
        let state = tempfile::tempdir().unwrap();
        let hc = two_spaces();
        crate::pause::fixture::pause(state.path(), "sp1", 7);

        let report = report(&hc, state.path(), Some("sp1"), 7, 9).unwrap();

        assert_eq!(report.state, State::Paused);
        assert_eq!(
            report.to_text().lines().nth(1),
            Some("paused since 1970-01-01 00:00 UTC: run `heelr resume`")
        );
        assert_eq!(
            serde_json::to_value(&report).unwrap()["state"],
            serde_json::json!("paused")
        );
    }

    #[test]
    fn report_says_which_reviewer_each_of_a_rounds_reviewers_is() {
        let names = ["security", "adversary", "standards", "spec"];
        let reviewers = names.map(|name| {
            reporting(
                &format!("t-{name}"),
                "blocked",
                None,
                &[
                    (SPACE_LABEL, "sp1"),
                    (ROLE_LABEL, "reviewer"),
                    (REVIEWER_LABEL, name),
                ],
            )
        });
        let hc = FakeHc {
            terminals: reviewers.to_vec(),
            ..FakeHc::default()
        };

        let report = report(&hc, &root(), Some("sp1"), 7, 9).unwrap();

        let titles = [
            "security reviewer",
            "adversarial reviewer",
            "standards reviewer",
            "`spec` reviewer",
        ];
        let json = serde_json::to_value(&report).unwrap();
        for (at, (name, title)) in names.into_iter().zip(titles).enumerate() {
            let terminal = &json["terminals"][at];
            assert_eq!(terminal["role"], "reviewer");
            assert_eq!(terminal["reviewer"], name);
            assert_eq!(terminal["reviewer_title"], title);
        }
        let text = report.to_text();
        for title in titles {
            assert!(
                text.lines()
                    .any(|line| line.ends_with(&format!(" {title}"))),
                "{title}: {text}"
            );
        }
    }

    #[test]
    fn report_lists_only_the_terminals_in_the_space() {
        let hc = two_spaces();

        let report = report(&hc, &root(), Some("sp1"), 7, 9).unwrap();

        let addresses: Vec<_> = report
            .terminals
            .iter()
            .map(|entry| entry.address.as_str())
            .collect();
        assert_eq!(addresses, ["t1", "t2"]);
        assert_eq!(report.space, "sp1");
    }

    #[test]
    fn entries_take_the_state_from_the_same_read_as_the_message() {
        // The listing came before the agent's error, and the `hc get` after it.
        let mut detail = terminal("t3", &[(SPACE_LABEL, "sp1"), (RUN_LABEL, "broken")]);
        detail.status = Some(crate::hc::fake::reported("error"));
        detail.status.as_mut().unwrap().msg = Some("`git` failed".to_string());
        let seen = Seen {
            listed: crate::hc::Listed {
                address: "t3".to_string(),
                agent: Some("fake-agent".to_string()),
                status: Some(AgentState::Working),
                cwd: None,
                state: None,
            },
            detail,
        };

        let entries = entries(vec![seen]);

        assert_eq!(entries[0].status, Some(AgentState::Error));
        assert_eq!(entries[0].message.as_deref(), Some("`git` failed"));
    }

    #[test]
    fn entries_take_the_listings_state_when_the_detail_reports_none() {
        let seen = Seen {
            listed: crate::hc::Listed {
                address: "t3".to_string(),
                agent: None,
                status: Some(AgentState::Idle),
                cwd: None,
                state: None,
            },
            detail: terminal("t3", &[(SPACE_LABEL, "sp1")]),
        };

        let entries = entries(vec![seen]);

        assert_eq!(entries[0].status, Some(AgentState::Idle));
    }

    #[test]
    fn report_gives_a_worker_the_line_of_its_review_by_what_it_reports() {
        let (state, repo, space) = crate::threads::fixture::delivered();
        crate::threads::fixture::comment(&space, &repo, "name this");
        let hc = crate::fixes::fixture::with_worker();
        crate::submit::fixture::send(&hc, &space, repo.path(), 9).unwrap();
        let line = |at| {
            let report = report(&hc, state.path(), Some("sp1"), 7, at).unwrap();
            let mut terminals = report.terminals.into_iter();
            let worker = terminals.find(|it| it.address == "t3").unwrap();
            worker.review_line.unwrap()
        };

        let [just_sent, later] = [10, 99_999].map(line);

        assert_eq!(
            just_sent,
            "the worker is fixing C1 · nothing for you to decide"
        );
        assert_eq!(
            later,
            "the worker ended its turn with C1 not fixed · nothing for you to decide"
        );
    }

    #[test]
    fn report_names_the_run_of_a_reviewer_and_says_when_the_only_one_ended() {
        let (state, repo, space) = crate::threads::fixture::delivered();
        write_whole(
            &space.reviewer_brief(&name_of(&repo), 1, Reviewer::Security),
            "",
        )
        .unwrap();
        let reviewer = |worktree: &str| {
            let labels = [
                (SPACE_LABEL, "sp1"),
                (ROLE_LABEL, "reviewer"),
                (REVIEWER_LABEL, "security"),
                (REVIEW_LABEL, worktree),
            ];
            terminal("t7", &labels)
        };
        let seen = |worktree: &str| {
            let mut hc = crate::fixes::fixture::with_worker();
            hc.terminals.push(reviewer(worktree));
            let report = report(&hc, state.path(), Some("sp1"), 7, 9).unwrap();
            let entry = |address: &str| report.terminals.iter().find(|it| it.address == address);
            let line = entry("t3").unwrap().review_line.clone().unwrap();
            (entry("t7").unwrap().reviews.clone(), line)
        };

        let (run, reads) = seen(&name_of(&repo));
        let (other, ended) = seen("other");

        assert_eq!(run.as_deref(), Some("fix-anchors"));
        assert_eq!(other, None);
        assert!(reads.contains("is still reading"), "{reads}");
        assert!(ended.contains("ended before it finished"), "{ended}");
    }

    #[test]
    fn report_names_the_run_whose_round_a_reviewer_reads() {
        let (state, repo, space) = crate::threads::fixture::delivered();
        crate::fixes::fixture::deliver(&space, "later", repo.path(), 5);
        let run_of = |round: Option<&str>| {
            let name = name_of(&repo);
            let mut labels = vec![
                (SPACE_LABEL, "sp1"),
                (ROLE_LABEL, "reviewer"),
                (REVIEWER_LABEL, "security"),
                (REVIEW_LABEL, name.as_str()),
            ];
            labels.extend(round.map(|n| (crate::hc::ROUND_LABEL, n)));
            let hc = FakeHc {
                terminals: vec![terminal("t7", &labels)],
                ..FakeHc::default()
            };
            let report = report(&hc, state.path(), Some("sp1"), 7, 9).unwrap();
            report.terminals[0].reviews.clone()
        };

        assert_eq!(run_of(Some("1")).as_deref(), Some("fix-anchors"));
        assert_eq!(run_of(None).as_deref(), Some("later"));
    }

    #[test]
    fn report_counts_the_rounds_that_the_settings_allow() {
        let (state, repo, space) = crate::reviewing::fixture::confirmed();
        let file = state.path().join("settings.json");
        std::fs::write(&file, r#"{"review": {"rounds": 1}}"#).unwrap();
        let own = space.with_settings(Some(file.clone()));
        let hc = crate::fixes::fixture::with_worker();
        let ended = crate::reviewing::fixture::verifier_of(&repo);
        reviewing::turn_ended(&hc, &own, "sp1", &ended, None, 5);
        let copies = ["settings.seen.json", "user-settings.seen.json"].map(|it| own.dir().join(it));
        copies
            .iter()
            .for_each(|copy| std::fs::remove_file(copy).unwrap());

        let gathered = gather(&hc, state.path(), Some("sp1")).unwrap();
        let report = report_of(&hc, state.path(), gathered, Some(&file), 7, 9).unwrap();
        let all = all::all(&hc, state.path(), Some(&file), 7, 9).unwrap();

        assert!(!copies.iter().any(|copy| copy.exists()));
        let shown = crate::review::show(&own, "sp1", repo.path()).unwrap();
        for terminals in [&report.terminals, &all.spaces[0].terminals] {
            let worker = terminals.iter().find(|it| it.address == "t3").unwrap();
            assert_eq!(worker.review_line.as_deref(), Some("1 for you to decide"));
        }
        assert_eq!(shown.standing.unwrap().line, "1 for you to decide");
    }

    #[test]
    fn report_reviving_lists_the_space_once_and_gets_each_terminal_once() {
        let state = tempfile::tempdir().unwrap();
        let hc = FakeHc {
            terminals: vec![
                terminal("t1", &[(SPACE_LABEL, "sp1"), (ROLE_LABEL, "drover")]),
                terminal("t2", &[(WATCHED_LABEL, "sp1"), (ROLE_LABEL, "watch")]),
                terminal("t3", &[(SPACE_LABEL, "sp1"), (RUN_LABEL, "fix-anchors")]),
            ],
            ..FakeHc::default()
        };

        let report = report_reviving(
            &hc,
            state.path(),
            Some("sp1"),
            Path::new("/bin/heelr"),
            None,
            7,
            9,
        )
        .unwrap();

        assert_eq!(hc.listings.get(), 1);
        assert_eq!(*hc.got.borrow(), ["t1", "t2", "t3"]);
        assert_eq!(report.terminals.len(), 3);
        assert_eq!(report.watcher, None);
    }

    #[test]
    fn report_reviving_lists_the_watcher_it_starts() {
        let state = tempfile::tempdir().unwrap();
        let hc = FakeHc {
            terminals: vec![terminal(
                "t1",
                &[(SPACE_LABEL, "sp1"), (ROLE_LABEL, "drover")],
            )],
            launched_terminals: vec![terminal(
                "t98",
                &[(WATCHED_LABEL, "sp1"), (ROLE_LABEL, "watch")],
            )],
            ..FakeHc::default()
        };

        let report = report_reviving(
            &hc,
            state.path(),
            Some("sp1"),
            Path::new("/bin/heelr"),
            None,
            7,
            9,
        )
        .unwrap();

        let addresses: Vec<_> = report
            .terminals
            .iter()
            .map(|entry| entry.address.as_str())
            .collect();
        assert_eq!(addresses, ["t1", "t98"]);
        assert_eq!(
            report
                .watcher
                .and_then(|revived| revived.address)
                .as_deref(),
            Some("t98")
        );
    }

    fn news(at: u64, kind: crate::watch::Kind, run: &str, address: &str) -> News {
        News {
            at,
            kind,
            run: run.to_string(),
            address: address.to_string(),
            detail: None,
        }
    }

    #[test]
    fn report_carries_the_latest_news_with_the_newest_first() {
        let folder = tempfile::tempdir().unwrap();
        let log = Space::new(folder.path(), "sp1").unwrap().news();
        for at in 1..=7 {
            log.append(&news(
                at,
                crate::watch::Kind::WorkingAgain,
                "fix-anchors",
                "t2",
            ))
            .unwrap();
        }

        let report = report(&two_spaces(), folder.path(), Some("sp1"), 7, 9).unwrap();

        let times: Vec<_> = report.news.iter().map(|told| told.news.at).collect();
        assert_eq!(times, [7, 6, 5, 4, 3]);
    }

    #[test]
    fn report_carries_the_inbox_from_news_older_than_the_news_it_shows() {
        let folder = tempfile::tempdir().unwrap();
        let log = Space::new(folder.path(), "sp1").unwrap().news();
        log.append(&news(1, crate::watch::Kind::Ready, "fix-anchors", "t2"))
            .unwrap();
        for at in 2..=7 {
            log.append(&news(at, crate::watch::Kind::WorkingAgain, "other", "t8"))
                .unwrap();
        }

        let mut hc = two_spaces();
        hc.terminals[1].status.as_mut().unwrap().state = AgentState::Done;

        let report = report(&hc, folder.path(), Some("sp1"), 7, 9).unwrap();

        assert_eq!(report.inbox.len(), 1, "{:?}", report.inbox);
        assert_eq!(report.inbox[0].why, crate::inbox::Why::Ready);
        assert_eq!(report.inbox[0].address, "t2");
        assert_eq!(report.inbox[0].since, Some(1));
    }

    #[test]
    fn report_carries_what_the_engineer_has_not_submitted_in_a_review() {
        let (state, repo, space) = crate::reviewer::fixture::reviewed();
        crate::fixes::fixture::deliver(&space, "fix-anchors", repo.path(), 0);
        let said = crate::comments::Said {
            body: "name this".to_string(),
            ..crate::comments::Said::default()
        };
        crate::comments::add(&space, repo.path(), said, 5).unwrap();

        let report = report(&two_spaces(), state.path(), Some("sp1"), 7, 9).unwrap();

        let json = serde_json::to_value(&report).unwrap();
        assert_eq!(json["inbox"][0]["why"], "not-submitted");
        assert_eq!(json["inbox"][0]["label"], "not sent");
        assert_eq!(json["inbox"][0]["run"], "fix-anchors");
        assert_eq!(json["inbox"][0]["detail"], "1 decision to send");
        assert_eq!(report.inbox.len(), 1, "{:?}", report.inbox);
    }

    #[test]
    fn report_shows_no_news_older_than_its_days_and_still_reads_the_inbox_from_it() {
        let folder = tempfile::tempdir().unwrap();
        let log = Space::new(folder.path(), "sp1").unwrap().news();
        let now = 2 * DAY_MS + 100;
        log.append(&news(99, crate::watch::Kind::Ready, "fix-anchors", "t2"))
            .unwrap();
        log.append(&news(100, crate::watch::Kind::Ready, "other", "t8"))
            .unwrap();
        log.append(&news(now, crate::watch::Kind::Failed, "newest", "t9"))
            .unwrap();
        let mut hc = two_spaces();
        hc.terminals[1].status.as_mut().unwrap().state = AgentState::Done;

        let report = report(&hc, folder.path(), Some("sp1"), 2, now).unwrap();

        let shown: Vec<_> = report.news.iter().map(|told| told.news.at).collect();
        assert_eq!(shown, [now, 100]);
        let waits: Vec<_> = report.inbox.iter().map(|item| item.since).collect();
        assert!(waits.contains(&Some(99)), "{:?}", report.inbox);
    }

    #[test]
    fn report_carries_the_last_things_the_watcher_wrote_with_the_newest_first() {
        let folder = tempfile::tempdir().unwrap();
        let space = Space::new(folder.path(), "sp1").unwrap();
        let last = LOG_SHOWN as u64 + 2;
        crate::watch::fixture::logged(&space, 1..=last);

        let report = report(&two_spaces(), folder.path(), Some("sp1"), 7, 9).unwrap();
        let empty = super::report(&two_spaces(), &root(), Some("sp1"), 7, 9).unwrap();

        let times: Vec<_> = report.log.iter().map(|line| line.at).collect();
        assert_eq!(times, (3..=last).rev().collect::<Vec<_>>());
        let json = serde_json::to_value(&report).unwrap();
        assert_eq!(
            json["log"][0],
            serde_json::json!({ "at": last, "text": format!("line {last}") })
        );
        assert_eq!(empty.log, []);
    }

    #[test]
    fn report_lists_a_watcher_that_names_the_space_with_its_own_label() {
        let mut hc = two_spaces();
        let watching = [(crate::hc::WATCHED_LABEL, "sp1"), (ROLE_LABEL, "watch")];
        hc.terminals.push(reporting("t7", "idle", None, &watching));

        let report = report(&hc, &root(), Some("sp1"), 7, 9).unwrap();

        let roles: Vec<_> = report
            .terminals
            .iter()
            .map(|entry| (entry.address.as_str(), entry.role.clone()))
            .collect();
        assert_eq!(roles.len(), 3, "{roles:?}");
        assert_eq!(roles[2], ("t7", Some(Role::Watch)));
    }

    #[test]
    fn report_counts_what_heelr_clean_would_list() {
        let folder = tempfile::tempdir().unwrap();
        let space = Space::new(folder.path(), "sp1").unwrap();
        // `fix-anchors` has a live terminal. `old` and `older` have none.
        for (run, address) in [("fix-anchors", "t2"), ("old", "t7"), ("older", "t8")] {
            space
                .news()
                .append(&news(1, crate::watch::Kind::Ready, run, address))
                .unwrap();
        }

        let report = report(&two_spaces(), folder.path(), Some("sp1"), 7, 9).unwrap();
        let empty = super::report(&two_spaces(), &root(), Some("sp1"), 7, 9).unwrap();

        assert_eq!(report.leftovers, 2);
        assert_eq!(empty.leftovers, 0);
        assert_eq!(serde_json::to_value(&report).unwrap()["leftovers"], 2);
    }

    #[test]
    fn report_gives_each_piece_of_news_and_each_inbox_item_the_words_for_its_kind() {
        let folder = tempfile::tempdir().unwrap();
        let log = Space::new(folder.path(), "sp1").unwrap().news();
        log.append(&news(1, crate::watch::Kind::TurnEnded, "fix-anchors", "t2"))
            .unwrap();
        let mut hc = two_spaces();
        hc.terminals[1].status.as_mut().unwrap().state = AgentState::Done;

        let report = report(&hc, folder.path(), Some("sp1"), 7, 9).unwrap();

        let json = serde_json::to_value(&report).unwrap();
        assert_eq!(json["news"][0]["label"], "ended its turn");
        assert_eq!(json["news"][0]["kind"], "turn-ended");
        assert_eq!(json["inbox"][0]["label"], "ended its turn");
    }

    #[test]
    fn report_says_what_a_blocked_agent_waits_for() {
        let mut hc = two_spaces();
        hc.terminals[2].status.as_mut().unwrap().kind = Some("permission".to_string());

        let report = report(&hc, &root(), Some("sp2"), 7, 9).unwrap();

        assert_eq!(report.terminals[0].kind.as_deref(), Some("permission"));
    }

    #[test]
    fn report_marks_the_terminal_it_runs_in() {
        let hc = two_spaces();

        let report = report(&hc, &root(), Some("sp1"), 7, 9).unwrap();
        let text = report.to_text();

        let own: Vec<_> = report.terminals.iter().map(|entry| entry.own).collect();
        assert_eq!(own, [false, true]);
        let marked: Vec<_> = text
            .lines()
            .filter(|line| line.ends_with("  (this terminal)"))
            .collect();
        assert_eq!(marked.len(), 1, "{text}");
        assert!(marked[0].starts_with("t2 "), "{text}");
    }

    #[test]
    fn report_marks_no_terminal_when_it_runs_outside_the_space() {
        let hc = FakeHc {
            own_address: Some("t3".to_string()),
            ..two_spaces()
        };

        let report = report(&hc, &root(), Some("sp1"), 7, 9).unwrap();

        assert!(report.terminals.iter().all(|entry| !entry.own));
        assert!(!report.to_text().contains("this terminal"));
    }

    const DEMO_LINE: &str = "space sp1 has a demo left behind, with none of its terminals live, since 1970-01-01 00:01 UTC: `heelr demo end` removes it";

    /// A state folder in which space `sp1` points at a demo that started at one minute.
    fn state_with_a_demo() -> tempfile::TempDir {
        let folder = tempfile::tempdir().unwrap();
        let demo = crate::state::Demo {
            space: "sp1".to_string(),
            folder: folder.path().join("demo"),
            at: 60_000,
            fake: false,
        };
        let pointer = Space::own(folder.path(), "sp1").unwrap().demo_pointer();
        crate::state::write_whole(&pointer, &serde_json::to_string(&demo).unwrap()).unwrap();
        folder
    }

    #[test]
    fn report_says_that_the_space_runs_a_demo() {
        let folder = state_with_a_demo();

        let report = report(&two_spaces(), folder.path(), Some("sp1"), 7, 9).unwrap();

        assert_eq!(
            report.demo,
            Some(Notice {
                at: 60_000,
                folder: folder.path().join("demo"),
                left_behind: true,
                line: DEMO_LINE.to_string(),
            })
        );
    }

    #[test]
    fn to_text_puts_the_demos_line_first() {
        let folder = state_with_a_demo();

        let text = report(&two_spaces(), folder.path(), Some("sp1"), 7, 9)
            .unwrap()
            .to_text();

        assert_eq!(text.lines().next(), Some(DEMO_LINE));
        assert_eq!(text.lines().nth(1), Some("space sp1"));
    }

    #[test]
    fn report_serialises_the_demos_line() {
        let folder = state_with_a_demo();

        let report = report(&two_spaces(), folder.path(), Some("sp1"), 7, 9).unwrap();

        let json = serde_json::to_value(&report).unwrap();
        assert_eq!(json["demo"]["line"], DEMO_LINE);
    }

    #[test]
    fn report_says_nothing_of_a_demo_in_another_space() {
        let folder = state_with_a_demo();

        let elsewhere = report(&two_spaces(), folder.path(), Some("sp2"), 7, 9).unwrap();

        assert_eq!(elsewhere.demo, None);
        assert_eq!(elsewhere.to_text().lines().next(), Some("space sp2"));
        assert!(serde_json::to_value(&elsewhere).unwrap()["demo"].is_null());
    }

    #[test]
    fn report_reads_role_and_run_from_labels() {
        let hc = two_spaces();

        let report = report(&hc, &root(), Some("sp1"), 7, 9).unwrap();

        assert_eq!(report.terminals[0].role, Some(Role::Drover));
        assert_eq!(report.terminals[0].run, None);
        assert_eq!(report.terminals[1].role, Some(Role::Worker));
        assert_eq!(report.terminals[1].run.as_deref(), Some("fix-anchors"));
    }

    #[test]
    fn live_reads_the_spaces_name_from_the_apps_where_label() {
        let mut hc = two_spaces();
        hc.terminals[0]
            .labels
            .insert(WHERE_LABEL.to_string(), "Heelr / fix / anchors".to_string());
        hc.terminals[1]
            .labels
            .insert(WHERE_LABEL.to_string(), "no tab".to_string());

        let live = live(&hc, "sp1").unwrap();

        assert_eq!(live[0].space_name.as_deref(), Some("Heelr"));
        assert_eq!(live[1].space_name, None);
    }

    #[test]
    fn report_names_the_space_by_its_name_with_its_id_beside_it() {
        let mut hc = two_spaces();
        hc.terminals[1]
            .labels
            .insert(WHERE_LABEL.to_string(), "Heelr / fix".to_string());

        let report = report(&hc, &root(), Some("sp1"), 7, 9).unwrap();

        assert_eq!(report.space_name.as_deref(), Some("Heelr"));
        assert_eq!(report.to_text().lines().next(), Some("space Heelr (sp1)"));
        assert_eq!(
            serde_json::to_value(&report).unwrap()["space_name"],
            "Heelr"
        );
    }

    #[test]
    fn report_names_the_space_by_its_id_when_no_terminal_has_its_name() {
        let report = report(&two_spaces(), &root(), Some("sp1"), 7, 9).unwrap();

        assert_eq!(report.space_name, None);
        assert_eq!(report.to_text().lines().next(), Some("space sp1"));
    }

    #[test]
    fn report_carries_the_status_word_and_the_agents_message() {
        let hc = two_spaces();

        let report = report(&hc, &root(), Some("sp1"), 7, 9).unwrap();

        assert_eq!(report.terminals[0].status, Some(AgentState::Idle));
        assert_eq!(report.terminals[0].message, None);
        assert_eq!(report.terminals[1].status, Some(AgentState::Working));
        assert_eq!(
            report.terminals[1].message.as_deref(),
            Some("Moving the anchors")
        );
    }

    #[test]
    fn report_drops_the_machine_from_a_space_id() {
        let hc = two_spaces();

        let report = report(&hc, &root(), Some("linux/sp2"), 7, 9).unwrap();

        assert_eq!(report.space, "sp2");
        assert_eq!(report.terminals[0].address, "t3");
    }

    #[test]
    fn report_uses_the_space_of_its_own_terminal_when_none_is_given() {
        let hc = two_spaces();

        let report = report(&hc, &root(), None, 7, 9).unwrap();

        assert_eq!(report.space, "sp1");
    }

    #[test]
    fn report_fails_outside_a_terminal_when_no_space_is_given() {
        let hc = FakeHc {
            own_address: None,
            ..two_spaces()
        };

        let result = report(&hc, &root(), None, 7, 9);

        assert_matches!(error_of(&result), Some(Error::NoSpace));
    }

    #[test]
    fn report_serialises_the_schema_version_first() {
        let hc = two_spaces();

        let json =
            serde_json::to_string(&report(&hc, &root(), Some("sp2"), 7, 9).unwrap()).unwrap();

        assert!(
            json.starts_with(
                r#"{"schema":1,"space":"sp2","space_name":null,"terminals":[{"address":"t3""#
            ),
            "{json}"
        );
    }

    #[test]
    fn report_attaches_each_runs_latest_progress_to_its_worker() {
        let hc = two_spaces();
        let folder = tempfile::tempdir().unwrap();
        let log = Space::new(folder.path(), "sp1").unwrap().progress();
        let record = |run: &str, text: &str, done| Progress {
            run: run.to_string(),
            at: 1,
            text: text.to_string(),
            done,
            ready: false,
            starts: false,
            folder: None,
            tree: None,
            began: None,
        };
        log.append(&record("fix-anchors", "Reading", Some(10)))
            .unwrap();
        log.append(&record("other-run", "Elsewhere", None)).unwrap();
        log.append(&record("fix-anchors", "Moved two anchors", Some(40)))
            .unwrap();

        let report = report(&hc, folder.path(), Some("sp1"), 7, 9).unwrap();

        assert_eq!(report.terminals[0].progress, None, "the drover has no run");
        assert_eq!(
            report.terminals[1].progress,
            Some(record("fix-anchors", "Moved two anchors", Some(40)))
        );
        assert_eq!(
            report.to_text().lines().nth(2).unwrap(),
            "t2     claude-code  working  worker fix-anchors 40% Moved two anchors  (this terminal)"
        );
    }

    #[test]
    fn report_says_when_the_herd_lives_and_the_drover_does_not() {
        let mut hc = two_spaces();
        hc.terminals.remove(0);

        let report = report(&hc, &root(), Some("sp1"), 7, 9).unwrap();

        assert_eq!(report.inbox[0].why, inbox::Why::NoDrover);
        assert_eq!(
            report.to_text().lines().nth(1),
            Some("no drover: run `heelr up`")
        );
    }

    #[test]
    fn report_takes_a_kept_drover_that_herdr_core_recovers_as_the_drover() {
        let mut hc = two_spaces();
        hc.terminals[0] = crate::hc::fake::recovering(hc.terminals[0].clone(), "server_stop");

        let report = report(&hc, &root(), Some("sp1"), 7, 9).unwrap();

        assert!(
            report
                .inbox
                .iter()
                .all(|item| item.why != inbox::Why::NoDrover),
            "{:?}",
            report.inbox
        );
    }

    #[test]
    fn to_text_says_nothing_of_the_drover_while_it_lives() {
        let hc = two_spaces();

        let text = report(&hc, &root(), Some("sp1"), 7, 9).unwrap().to_text();

        assert!(!text.contains("no drover"), "{text}");
    }

    #[test]
    fn report_gives_a_terminals_model_from_its_label() {
        let hc = FakeHc {
            terminals: vec![
                terminal("t3", &[(SPACE_LABEL, "sp1"), (ROLE_LABEL, "drover")]),
                terminal(
                    "t4",
                    &[
                        (SPACE_LABEL, "sp1"),
                        (ROLE_LABEL, "worker"),
                        (RUN_LABEL, "fix"),
                        (MODEL_LABEL, "sonnet"),
                    ],
                ),
            ],
            ..FakeHc::default()
        };

        let report = report(&hc, &root(), Some("sp1"), 7, 9).unwrap();

        let models: Vec<_> = report
            .terminals
            .iter()
            .map(|entry| entry.model.as_deref())
            .collect();
        assert_eq!(models, [None, Some("sonnet")]);
        let text = report.to_text();
        assert!(text.contains("drover\n"), "{text}");
        assert!(text.ends_with("worker on sonnet fix"), "{text}");
    }

    #[test]
    fn to_text_says_when_a_space_has_no_terminals() {
        let hc = two_spaces();

        let text = report(&hc, &root(), Some("sp9"), 7, 9).unwrap().to_text();

        assert_eq!(text, "space sp9\nno live terminals");
    }
}
