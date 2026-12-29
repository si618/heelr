//! `heelr pause` and `heelr resume`: pause a space's agents, and resume them.
//!
//! A pause is one file, `paused.json` in the space's state folder, so it outlives a restart
//! of the Herdr app. `heelr pause` writes it, then presses the stop key of each agent that
//! reports `working`, so the agent ends its turn and keeps its session. An idle agent has
//! nothing to stop, and a blocked one waits on a question the stop key would dismiss, so
//! both are left. While the file is there, the watcher records news and nudges nobody, and
//! starts no review. Both are the engineer's commands, so an agent can't lift a pause.
//! `heelr resume` sends each agent the stop key stopped one line to carry on, except a worker
//! that has started a turn since. Then it removes the file, so the watcher nudges the drover
//! for what waited after that line. When the line can't be sent to one, the file stays with
//! that agent alone, so the space stays paused and the next `heelr resume` tries it again.

use std::fs;
use std::io;
use std::path::Path;
use std::process::ExitCode;

use serde::{Deserialize, Serialize};

use crate::error::Error;
use crate::hc::{
    AgentState, Detail, Hc, ROLE_LABEL, RUN_LABEL, Role, live_terminals, space_name, space_of,
    space_shown,
};
use crate::report::utc;
use crate::roles::{self, Command};
use crate::state::{Space, write_whole};
use crate::up;

/// The line `heelr resume` sends each agent it stopped. The worker's and the drover's
/// templates say what it means.
pub const RESUME_LINE: &str = "The engineer resumed this space with `heelr resume`. Carry on where the pause stopped you, and run again a command it cancelled, such as `heelr run deliver`.";

/// What `paused.json` holds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Paused {
    /// When the engineer paused the space, in milliseconds since the Unix epoch.
    pub at: u64,
    /// Each of the space's agents, with the status it had then, or when its stop key was last
    /// pressed.
    pub agents: Vec<Agent>,
    /// The address of each agent whose stop key `heelr pause` pressed, which `heelr resume`
    /// tells to carry on, except a worker that already has. `heelr pause` records each just
    /// before it presses the key, so the watcher finds it here when the turn ends, and a pause
    /// that stops partway still names the agents it stopped. An agent whose key failed, and the
    /// terminal that ran `heelr pause`, kept working, so neither is here. After a `heelr
    /// resume` that couldn't tell some of them to carry on, it names those alone.
    #[serde(default)]
    pub stopped: Vec<String>,
}

impl Paused {
    /// Whether the last of the `turns` that the agent in `address` has ended is the one
    /// `heelr pause` stopped. A turn it took after that, such as one the engineer started by
    /// hand, is its own.
    pub fn stopped_turn(&self, address: &str, turns: u64) -> bool {
        self.stopped.iter().any(|stopped| stopped == address)
            && self
                .agents
                .iter()
                .find(|agent| agent.address == address)
                .and_then(|agent| agent.turns)
                .is_none_or(|before| turns <= before + 1)
    }
}

/// One of the space's agents when it was paused.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Agent {
    pub address: String,
    /// Its `heelr.role`.
    pub role: String,
    /// The run of a worker.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub run: Option<String>,
    /// What it reported then, such as `working`. `None` for a terminal that reports nothing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    /// How many turns `hc` said it had ended then, so the turn the stop key ends is the next.
    /// `None` when the file doesn't say, and then a later turn can't be told from that one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turns: Option<u64>,
}

impl Agent {
    fn was_working(&self) -> bool {
        self.status.as_deref() == Some(AgentState::Working.as_str())
    }

    /// Whether the agent is a worker that has started a turn since the one the stop key
    /// ended, as its terminal `now` says. The end of that turn makes news, so the line to
    /// carry on would only start another. No news says so of another role.
    fn carried_on(&self, now: &Detail) -> bool {
        let Some(before) = self.turns.filter(|_| self.role == Role::Worker.as_str()) else {
            return false;
        };
        let works = now
            .status
            .as_ref()
            .is_some_and(|status| status.state == AgentState::Working);
        now.turn > before + 1 || now.turn == before + 1 && works
    }

    /// The agent as a person reads it: `worker fix-anchors in t3`.
    fn shown(&self) -> String {
        match &self.run {
            Some(run) => format!("{} {run} in {}", self.role, self.address),
            None => format!("{} in {}", self.role, self.address),
        }
    }
}

/// The pause of `folder`'s space, or `None` when it isn't paused.
///
/// # Errors
///
/// Returns [`Error::State`] when `paused.json` is there and can't be read, or doesn't hold a pause.
pub fn read(folder: &Space) -> anyhow::Result<Option<Paused>> {
    let path = folder.paused();
    let failed = |source| Error::State {
        path: path.clone(),
        source,
    };
    match fs::read_to_string(&path) {
        Ok(text) => Ok(serde_json::from_str(&text)
            .map(Some)
            .map_err(|source| failed(io::Error::new(io::ErrorKind::InvalidData, source)))?),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(source) => Err(failed(source).into()),
    }
}

/// Fails with [`Error::Paused`] when `folder`'s space is paused, so a command that starts
/// work refuses until `heelr resume`. `what` says what it can't do.
///
/// # Errors
///
/// Returns [`Error::Paused`] when the space is paused, and [`Error::State`] when its `paused.json`
/// can't be read.
pub fn refuse_while_paused(folder: &Space, space: &str, what: &'static str) -> anyhow::Result<()> {
    match read(folder)? {
        Some(paused) => Err(Error::Paused {
            what,
            space: space.to_string(),
            since: paused.at,
        }
        .advise("run `heelr resume` first")),
        None => Ok(()),
    }
}

/// A space's state, as `heelr status`, `heelr inbox`, and the mods name it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
#[cfg_attr(test, derive(ts_rs::TS))]
pub enum State {
    /// It has a live drover or watcher, and isn't paused.
    Up,
    /// `heelr pause` paused it, and no `heelr resume` has resumed it.
    Paused,
    /// It has no live drover or watcher, or `heelr down` ended its watcher.
    Down,
}

impl State {
    /// The state of a space: paused while `paused.json` is there, else up while it has a
    /// live drover or watcher and `heelr down` holds no watcher down.
    pub fn of(paused: bool, held_down: bool, drover_or_watcher: bool) -> Self {
        if paused {
            Self::Paused
        } else if drover_or_watcher && !held_down {
            Self::Up
        } else {
            Self::Down
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Up => "up",
            Self::Paused => "paused",
            Self::Down => "down",
        }
    }
}

/// What `heelr pause` did.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Pause {
    pub space: String,
    pub space_name: Option<String>,
    /// When the space was paused. An earlier pause keeps its time.
    pub since: u64,
    /// Whether the space was already paused, so it keeps the first pause's time. Each agent
    /// that worked was still stopped, and is in `interrupted` or `failed`, except the
    /// terminal that ran `heelr pause`, which is never stopped and is in no list. The agents
    /// that didn't work aren't listed in `left`.
    pub already: bool,
    /// The agents whose stop key was pressed.
    pub interrupted: Vec<String>,
    /// The agents left as they were, because they weren't working.
    pub left: Vec<String>,
    /// Each agent whose stop key couldn't be pressed, with why.
    pub failed: Vec<(String, String)>,
}

impl Pause {
    /// The result as a person reads it in a terminal.
    pub fn to_text(&self) -> String {
        let space = space_shown(&self.space, self.space_name.as_deref());
        let mut lines = vec![if self.already {
            format!(
                "space {space} is already paused, since {}: run `heelr resume` to resume it",
                utc(self.since)
            )
        } else {
            format!("paused space {space}: run `heelr resume` to resume it")
        }];
        if !self.interrupted.is_empty() {
            lines.push(format!(
                "stopped the turn of {}",
                self.interrupted.join(", ")
            ));
        }
        if !self.left.is_empty() {
            lines.push(format!(
                "left {}, which weren't working",
                self.left.join(", ")
            ));
        }
        for (agent, error) in &self.failed {
            lines.push(format!("warning: couldn't stop {agent}: {error:#}"));
        }
        lines.join("\n")
    }
}

/// What `heelr resume` did.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Resume {
    pub space: String,
    pub space_name: Option<String>,
    /// Whether the space was paused. When it wasn't, nothing was done.
    pub was_paused: bool,
    /// The agents the pause stopped, which got the line to carry on.
    pub resumed: Vec<String>,
    /// The agents the line was typed into that started no turn on it, so it might wait in
    /// their prompt. It isn't typed again, which would put it there twice.
    pub waiting: Vec<String>,
    /// The agents the pause stopped whose terminal has ended since.
    pub gone: Vec<String>,
    /// The workers the pause stopped that have started a turn since, which got no line.
    pub carried_on: Vec<String>,
    /// Each agent the line couldn't be sent to, with why.
    pub failed: Vec<(String, String)>,
    /// Whether the space is still paused, because the line couldn't be sent to an agent in
    /// `failed`. The next `heelr resume` tries those agents again.
    pub still_paused: bool,
}

impl Resume {
    /// 1 while the space is still paused, because the line couldn't reach an agent, so a
    /// script or the panel reads the resume as unfinished, and 0 otherwise.
    pub fn exit_code(&self) -> ExitCode {
        if self.still_paused {
            ExitCode::FAILURE
        } else {
            ExitCode::SUCCESS
        }
    }

    /// The result as a person reads it in a terminal.
    pub fn to_text(&self) -> String {
        let space = space_shown(&self.space, self.space_name.as_deref());
        if !self.was_paused {
            return format!("space {space} isn't paused");
        }
        let mut lines = Vec::new();
        if !self.still_paused {
            lines.push(format!("resumed space {space}"));
        }
        if !self.resumed.is_empty() {
            lines.push(format!("told {} to carry on", self.resumed.join(", ")));
        }
        if !self.waiting.is_empty() {
            lines.push(format!(
                "warning: typed the line to carry on into {}, which started no turn on it, so it might wait in the prompt: press Enter there",
                self.waiting.join(", ")
            ));
        }
        if !self.gone.is_empty() {
            lines.push(format!(
                "{} ended while the space was paused, so got nothing",
                self.gone.join(", ")
            ));
        }
        if !self.carried_on.is_empty() {
            lines.push(format!(
                "{} carried on while the space was paused, so got nothing",
                self.carried_on.join(", ")
            ));
        }
        for (agent, error) in &self.failed {
            lines.push(format!(
                "warning: couldn't tell {agent} to carry on: {error:#}"
            ));
        }
        // Last, as the line the panel shows, which sums up.
        if self.still_paused {
            lines.push(format!(
                "space {space} is still paused: run `heelr resume` again to resume it"
            ));
        }
        lines.join("\n")
    }
}

/// The space's agents: each live terminal with a `heelr.role` other than the watcher's.
fn agents(terminals: &[Detail]) -> Vec<Agent> {
    terminals
        .iter()
        .filter_map(|detail| {
            let role = detail.labels.get(ROLE_LABEL)?;
            (role != "watch").then(|| Agent {
                address: detail.address.clone(),
                role: role.clone(),
                run: detail.labels.get(RUN_LABEL).cloned(),
                status: detail
                    .status
                    .as_ref()
                    .map(|reported| reported.state.as_str().to_string()),
                turns: Some(detail.turn),
            })
        })
        .collect()
}

fn write_paused(folder: &Space, paused: &Paused) -> anyhow::Result<()> {
    let text = serde_json::to_string_pretty(paused)
        .expect("a pause should serialise, because it's plain data");
    Ok(write_whole(&folder.paused(), &text)?)
}

/// The space's folder, refusing a space with no state folder and no live terminal, so a
/// mistyped id gets no folder.
fn known(hc: &impl Hc, root: &Path, space: &str) -> anyhow::Result<Space> {
    let folder = Space::new(root, space)?;
    if !folder.dir().exists() && live_terminals(hc, space)?.is_empty() {
        return Err(Error::UnknownSpace {
            space: space.to_string(),
        }
        .advise("check the space's id"));
    }
    Ok(folder)
}

/// Pauses `space`, or the space this runs in, at `at`: records each agent's status in
/// `paused.json`, then presses the stop key of each that reports `working`. It holds the
/// watcher's lock while it does, as `heelr up` and `heelr down` do. The terminal this runs
/// in is never stopped. A space that's already paused keeps its time, and each of its agents
/// that works now is stopped and recorded, whatever the reason it works.
///
/// # Errors
///
/// Returns [`Error::NoSpace`] or [`Error::UnknownSpace`] when there's no space to pause, and a role
/// error such as [`Error::EngineersCommand`] when an agent runs it. Returns [`Error::State`] when
/// `paused.json` can't be read or written, and the error `hc` reports when it can't list the
/// space's terminals. A stop key that fails is reported in the result instead.
pub fn pause(hc: &impl Hc, root: &Path, space: Option<&str>, at: u64) -> anyhow::Result<Pause> {
    let space = space_of(hc, space)?;
    let folder = known(hc, root, &space)?;
    roles::check(hc, Command::Pause, folder.demo())?;
    let _lock = up::lock(&folder)?;
    let terminals = live_terminals(hc, &space)?;
    let space_name = space_name(&terminals);
    let agents = agents(&terminals);
    let earlier = read(&folder)?;
    let already = earlier.is_some();
    let mut paused = earlier.unwrap_or_else(|| Paused {
        at,
        agents: agents.clone(),
        stopped: Vec::new(),
    });
    // Written here too, because the file is what pauses a space where no agent works.
    if !already {
        write_paused(&folder, &paused)?;
    }
    let mut pausing = Pause {
        space,
        space_name,
        since: paused.at,
        already,
        interrupted: Vec::new(),
        left: Vec::new(),
        failed: Vec::new(),
    };
    for agent in &agents {
        if !agent.was_working() || hc.own_address() == Some(agent.address.as_str()) {
            // A paused space's idle agents were named when it was paused.
            if !already {
                pausing.left.push(agent.shown());
            }
            continue;
        }
        // In a space that's already paused, an agent works because a partial `heelr resume` told
        // it to carry on, the engineer started it by hand, or its stop key failed. It's stopped
        // and recorded, so the next `heelr resume` tells it to carry on.
        let before = paused.clone();
        match paused
            .agents
            .iter_mut()
            .find(|known| known.address == agent.address)
        {
            // Stopped again, in a later turn than the one recorded.
            Some(known) => *known = agent.clone(),
            None => paused.agents.push(agent.clone()),
        }
        if !paused.stopped.contains(&agent.address) {
            paused.stopped.push(agent.address.clone());
        }
        // Record the agent before its key, so the watcher recognises the stopped turn, and a
        // pause that ends partway still leaves `heelr resume` the agents it stopped.
        write_paused(&folder, &paused)?;
        match hc.interrupt(&agent.address) {
            Ok(()) => pausing.interrupted.push(agent.shown()),
            Err(error) => {
                pausing.failed.push((agent.shown(), format!("{error:#}")));
                paused = before;
                write_paused(&folder, &paused)?;
            }
        }
    }
    Ok(pausing)
}

/// Resumes `space`, or the space this runs in: sends [`RESUME_LINE`] to each agent whose
/// stop key `heelr pause` pressed and is still live, then removes `paused.json`, so the watcher
/// sends the news that waited after that line. An agent whose terminal ended gets nothing, and
/// neither does a worker that has started a turn since the pause stopped it.
/// When the line can't be sent to an agent, `paused.json` stays with that agent alone in
/// `stopped`, so the space stays paused and the next `heelr resume` tries it again.
///
/// # Errors
///
/// Returns [`Error::NoSpace`] or [`Error::UnknownSpace`] when there's no space to resume, and a
/// role error such as [`Error::EngineersCommand`] when an agent runs it. Returns [`Error::State`]
/// when `paused.json` can't be read, written, or removed, and the error `hc` reports when it can't
/// list the space's terminals. A line that can't be sent is reported in the result instead.
pub fn resume(hc: &impl Hc, root: &Path, space: Option<&str>) -> anyhow::Result<Resume> {
    let space = space_of(hc, space)?;
    let folder = known(hc, root, &space)?;
    roles::check(hc, Command::Resume, folder.demo())?;
    let _lock = up::lock(&folder)?;
    let terminals = live_terminals(hc, &space)?;
    let space_name = space_name(&terminals);
    let mut resuming = Resume {
        space,
        space_name,
        was_paused: false,
        resumed: Vec::new(),
        waiting: Vec::new(),
        gone: Vec::new(),
        carried_on: Vec::new(),
        failed: Vec::new(),
        still_paused: false,
    };
    let Some(mut paused) = read(&folder)? else {
        return Ok(resuming);
    };
    resuming.was_paused = true;
    let stopped = |agent: &&Agent| paused.stopped.contains(&agent.address);
    let mut unsent = Vec::new();
    for agent in paused.agents.iter().filter(stopped) {
        let Some(now) = terminals
            .iter()
            .find(|detail| detail.address == agent.address)
        else {
            resuming.gone.push(agent.shown());
            continue;
        };
        if agent.carried_on(now) {
            resuming.carried_on.push(agent.shown());
            continue;
        }
        match hc.send(&agent.address, RESUME_LINE) {
            Ok(typed) if typed.not_started() => resuming.waiting.push(agent.shown()),
            Ok(_) => resuming.resumed.push(agent.shown()),
            Err(error) => {
                resuming.failed.push((agent.shown(), format!("{error:#}")));
                unsent.push(agent.address.clone());
            }
        }
    }
    if !unsent.is_empty() {
        paused.stopped = unsent;
        write_paused(&folder, &paused)?;
        resuming.still_paused = true;
        return Ok(resuming);
    }
    let path = folder.paused();
    match fs::remove_file(&path) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => {
            return Err(Error::State {
                path,
                source: error,
            }
            .into());
        }
        _ => {}
    }
    Ok(resuming)
}

#[cfg(test)]
pub(crate) mod fixture;

#[cfg(test)]
mod tests {
    use std::assert_matches;

    use super::*;
    use crate::error::error_of;
    use crate::hc::fake::{FakeHc, reported, terminal};
    use crate::hc::{SPACE_LABEL, WATCHED_LABEL};

    /// Space `sp1` with a working drover, a working worker, an idle worker, a blocked
    /// reviewer, and its watcher.
    fn hc() -> FakeHc {
        let with = |address, labels: &[(&str, &str)], state| {
            let mut detail = terminal(address, labels);
            detail.status = Some(reported(state));
            detail
        };
        FakeHc {
            terminals: vec![
                with(
                    "t1",
                    &[(SPACE_LABEL, "sp1"), (ROLE_LABEL, "drover")],
                    "working",
                ),
                with(
                    "t2",
                    &[
                        (SPACE_LABEL, "sp1"),
                        (ROLE_LABEL, "worker"),
                        (RUN_LABEL, "fix"),
                    ],
                    "working",
                ),
                with(
                    "t3",
                    &[
                        (SPACE_LABEL, "sp1"),
                        (ROLE_LABEL, "worker"),
                        (RUN_LABEL, "idle"),
                    ],
                    "idle",
                ),
                with(
                    "t4",
                    &[(SPACE_LABEL, "sp1"), (ROLE_LABEL, "reviewer")],
                    "blocked",
                ),
                with(
                    "t5",
                    &[(WATCHED_LABEL, "sp1"), (ROLE_LABEL, "watch")],
                    "working",
                ),
            ],
            ..FakeHc::default()
        }
    }

    #[test]
    fn pause_interrupts_each_working_agent_and_leaves_the_rest() {
        let state = tempfile::tempdir().unwrap();
        let hc = hc();

        let pausing = pause(&hc, state.path(), Some("sp1"), 7).unwrap();

        assert_eq!(*hc.interrupted.borrow(), ["t1", "t2"]);
        assert_eq!(pausing.interrupted, ["drover in t1", "worker fix in t2"]);
        assert_eq!(pausing.left, ["worker idle in t3", "reviewer in t4"]);
    }

    #[test]
    fn pause_records_each_agent_with_its_status_and_leaves_out_the_watcher() {
        let state = tempfile::tempdir().unwrap();

        pause(&hc(), state.path(), Some("sp1"), 7).unwrap();

        let folder = Space::new(state.path(), "sp1").unwrap();
        let paused = read(&folder).unwrap().unwrap();
        assert_eq!(paused.at, 7);
        let recorded: Vec<(&str, Option<&str>)> = paused
            .agents
            .iter()
            .map(|agent| (agent.address.as_str(), agent.status.as_deref()))
            .collect();
        assert_eq!(
            recorded,
            [
                ("t1", Some("working")),
                ("t2", Some("working")),
                ("t3", Some("idle")),
                ("t4", Some("blocked")),
            ]
        );
    }

    #[test]
    fn pause_twice_keeps_the_first_pause_and_stops_nothing_more() {
        let state = tempfile::tempdir().unwrap();
        pause(&hc(), state.path(), Some("sp1"), 7).unwrap();
        // The stop keys ended both turns.
        let mut hc = hc();
        for detail in &mut hc.terminals {
            detail.status = Some(reported("idle"));
        }

        let pausing = pause(&hc, state.path(), Some("sp1"), 9).unwrap();

        assert!(pausing.already);
        assert_eq!(pausing.since, 7);
        assert!(hc.interrupted.borrow().is_empty());
        assert!(pausing.left.is_empty(), "{:?}", pausing.left);
    }

    #[test]
    fn pause_records_a_stop_key_that_fails_and_keeps_the_pause() {
        let state = tempfile::tempdir().unwrap();
        let hc = hc();
        hc.refuse_interrupt.set(true);

        let pausing = pause(&hc, state.path(), Some("sp1"), 7).unwrap();

        assert_eq!(pausing.failed.len(), 2);
        let folder = Space::new(state.path(), "sp1").unwrap();
        assert_eq!(
            read(&folder).unwrap().map(|paused| paused.stopped),
            Some(Vec::new())
        );
    }

    #[test]
    fn pause_refuses_a_space_with_no_terminal_and_no_state() {
        let state = tempfile::tempdir().unwrap();

        let result = pause(&hc(), state.path(), Some("sp9"), 7);

        assert_matches!(error_of(&result), Some(Error::UnknownSpace { .. }));
    }

    #[test]
    fn the_fake_agent_knows_the_line_that_resumes_a_space() {
        assert!(RESUME_LINE.starts_with(heelr_fake_agent::RESUMED));
    }

    #[test]
    fn resume_tells_each_agent_that_was_working_and_removes_the_pause() {
        let state = tempfile::tempdir().unwrap();
        pause(&hc(), state.path(), Some("sp1"), 7).unwrap();
        let hc = hc();

        let resuming = resume(&hc, state.path(), Some("sp1")).unwrap();

        let sent = hc.sent.borrow().clone();
        let line = RESUME_LINE.to_string();
        assert_eq!(
            sent,
            [("t1".to_string(), line.clone()), ("t2".to_string(), line)]
        );
        assert_eq!(resuming.resumed, ["drover in t1", "worker fix in t2"]);
        let folder = Space::new(state.path(), "sp1").unwrap();
        assert_eq!(read(&folder).unwrap(), None);
    }

    #[test]
    fn resume_sends_nothing_to_a_worker_that_started_a_turn_after_the_stopped_one() {
        // The pause found the worker with no turn ended, so the stopped turn is its first.
        for (state, turn, sent) in [
            ("working", 0, true),
            ("idle", 1, true),
            ("blocked", 1, true),
            ("working", 1, false),
            ("idle", 2, false),
            ("blocked", 2, false),
        ] {
            let folder = tempfile::tempdir().unwrap();
            pause(&hc(), folder.path(), Some("sp1"), 7).unwrap();
            let mut hc = hc();
            hc.terminals[1].status = Some(reported(state));
            hc.terminals[1].turn = turn;

            let resuming = resume(&hc, folder.path(), Some("sp1")).unwrap();

            let told = hc.sent.borrow().iter().any(|(to, _)| to == "t2");
            assert_eq!(told, sent, "{state} at {turn}");
            let carried_on: &[&str] = if sent { &[] } else { &["worker fix in t2"] };
            assert_eq!(resuming.carried_on, carried_on, "{state} at {turn}");
            assert!(!resuming.still_paused);
        }
    }

    #[test]
    fn resume_tells_a_drover_to_carry_on_whatever_turns_it_took_while_paused() {
        let state = tempfile::tempdir().unwrap();
        pause(&hc(), state.path(), Some("sp1"), 7).unwrap();
        let mut hc = hc();
        hc.terminals[0].turn = 2;

        let resuming = resume(&hc, state.path(), Some("sp1")).unwrap();

        assert_eq!(resuming.resumed, ["drover in t1", "worker fix in t2"]);
    }

    #[test]
    fn resume_names_an_agent_that_ended_while_paused_and_sends_it_nothing() {
        let state = tempfile::tempdir().unwrap();
        pause(&hc(), state.path(), Some("sp1"), 7).unwrap();
        let mut hc = hc();
        hc.terminals.retain(|detail| detail.address != "t2");

        let resuming = resume(&hc, state.path(), Some("sp1")).unwrap();

        assert_eq!(resuming.gone, ["worker fix in t2"]);
        assert_eq!(hc.sent.borrow().len(), 1);
    }

    #[test]
    fn resume_sends_nothing_to_an_agent_whose_stop_key_failed() {
        let state = tempfile::tempdir().unwrap();
        let stopping = hc();
        stopping.refuse_interrupt.set(true);
        pause(&stopping, state.path(), Some("sp1"), 7).unwrap();
        let hc = hc();

        let resuming = resume(&hc, state.path(), Some("sp1")).unwrap();

        assert!(hc.sent.borrow().is_empty());
        assert!(resuming.resumed.is_empty());
    }

    #[test]
    fn resume_keeps_the_pause_for_an_agent_the_line_could_not_reach() {
        let state = tempfile::tempdir().unwrap();
        pause(&hc(), state.path(), Some("sp1"), 7).unwrap();
        let hc = hc();
        hc.refuse_sends.set(1);

        let resuming = resume(&hc, state.path(), Some("sp1")).unwrap();

        assert!(resuming.still_paused);
        assert_eq!(resuming.resumed, ["worker fix in t2"]);
        let folder = Space::new(state.path(), "sp1").unwrap();
        let paused = read(&folder).unwrap().unwrap();
        assert_eq!(paused.stopped, ["t1"]);
        assert_eq!(paused.at, 7);
    }

    #[test]
    fn resume_again_tells_only_the_agent_the_last_one_could_not_reach() {
        let state = tempfile::tempdir().unwrap();
        pause(&hc(), state.path(), Some("sp1"), 7).unwrap();
        let refusing = hc();
        refusing.refuse_sends.set(1);
        resume(&refusing, state.path(), Some("sp1")).unwrap();
        let hc = hc();

        let resuming = resume(&hc, state.path(), Some("sp1")).unwrap();

        let sent: Vec<String> = hc.sent.borrow().iter().map(|(to, _)| to.clone()).collect();
        assert_eq!(sent, ["t1"]);
        assert!(!resuming.still_paused);
        let folder = Space::new(state.path(), "sp1").unwrap();
        assert_eq!(read(&folder).unwrap(), None);
    }

    #[test]
    fn resume_names_an_agent_that_started_no_turn_on_the_line_and_resumes_the_space() {
        let state = tempfile::tempdir().unwrap();
        pause(&hc(), state.path(), Some("sp1"), 7).unwrap();
        let hc = hc();
        hc.not_started.set(true);

        let resuming = resume(&hc, state.path(), Some("sp1")).unwrap();

        assert_eq!(resuming.waiting, ["drover in t1", "worker fix in t2"]);
        assert!(resuming.resumed.is_empty());
        let folder = Space::new(state.path(), "sp1").unwrap();
        assert_eq!(read(&folder).unwrap(), None);
    }

    #[test]
    fn resume_to_text_says_the_space_is_still_paused_and_names_a_line_that_waits() {
        let resuming = Resume {
            space: "sp1".to_string(),
            space_name: None,
            was_paused: true,
            resumed: Vec::new(),
            waiting: vec!["worker fix in t2".to_string()],
            gone: Vec::new(),
            carried_on: Vec::new(),
            failed: vec![("drover in t1".to_string(), "blocked".to_string())],
            still_paused: true,
        };

        let text = resuming.to_text();

        assert_eq!(
            text,
            "warning: typed the line to carry on into worker fix in t2, which started no turn on it, so it might wait in the prompt: press Enter there\n\
             warning: couldn't tell drover in t1 to carry on: blocked\n\
             space sp1 is still paused: run `heelr resume` again to resume it"
        );
    }

    #[test]
    fn pause_to_text_in_a_paused_space_names_the_agents_it_stopped_again() {
        let pausing = Pause {
            space: "sp1".to_string(),
            space_name: None,
            since: 7,
            already: true,
            interrupted: vec!["worker fix in t2".to_string()],
            left: Vec::new(),
            failed: Vec::new(),
        };

        let text = pausing.to_text();

        assert_eq!(
            text,
            "space sp1 is already paused, since 1970-01-01 00:00 UTC: run `heelr resume` to resume it\n\
             stopped the turn of worker fix in t2"
        );
    }

    #[test]
    fn pause_to_text_marks_only_an_agent_it_could_not_stop_as_a_warning() {
        let pausing = Pause {
            space: "sp1".to_string(),
            space_name: None,
            since: 7,
            already: false,
            interrupted: vec!["worker fix in t2".to_string()],
            left: vec!["worker docs in t4".to_string()],
            failed: vec![("worker lint in t3".to_string(), "gone".to_string())],
        };

        let text = pausing.to_text();

        // The panel shows a later line that starts with `warning: `, so only a line the
        // engineer has to act on carries it.
        assert_eq!(
            text,
            "paused space sp1: run `heelr resume` to resume it\n\
             stopped the turn of worker fix in t2\n\
             left worker docs in t4, which weren't working\n\
             warning: couldn't stop worker lint in t3: gone"
        );
    }

    #[test]
    fn resume_to_text_marks_no_line_when_each_agent_was_told_or_needed_no_line() {
        let resuming = Resume {
            space: "sp1".to_string(),
            space_name: None,
            was_paused: true,
            resumed: vec!["worker fix in t2".to_string()],
            waiting: Vec::new(),
            gone: vec!["worker lint in t3".to_string()],
            carried_on: vec!["worker docs in t4".to_string()],
            failed: Vec::new(),
            still_paused: false,
        };

        let text = resuming.to_text();

        assert_eq!(
            text,
            "resumed space sp1\n\
             told worker fix in t2 to carry on\n\
             worker lint in t3 ended while the space was paused, so got nothing\n\
             worker docs in t4 carried on while the space was paused, so got nothing"
        );
    }

    #[test]
    fn resume_exit_code_fails_while_the_space_is_still_paused() {
        let resuming = |still_paused| Resume {
            space: "sp1".to_string(),
            space_name: None,
            was_paused: true,
            resumed: Vec::new(),
            waiting: Vec::new(),
            gone: Vec::new(),
            carried_on: Vec::new(),
            failed: Vec::new(),
            still_paused,
        };

        let paused = resuming(true).exit_code();
        let resumed = resuming(false).exit_code();

        assert_eq!(format!("{paused:?}"), format!("{:?}", ExitCode::FAILURE));
        assert_eq!(format!("{resumed:?}"), format!("{:?}", ExitCode::SUCCESS));
    }

    #[test]
    fn pause_after_a_resume_that_could_not_reach_every_agent_stops_the_ones_it_reached() {
        let state = tempfile::tempdir().unwrap();
        pause(&hc(), state.path(), Some("sp1"), 7).unwrap();
        let refusing = hc();
        refusing.refuse_sends.set(1);
        resume(&refusing, state.path(), Some("sp1")).unwrap();
        // The worker took the line and works; the drover never got it and is idle.
        let mut hc = hc();
        hc.terminals[0].status = Some(reported("idle"));

        let pausing = pause(&hc, state.path(), Some("sp1"), 9).unwrap();

        assert!(pausing.already);
        assert_eq!(*hc.interrupted.borrow(), ["t2"]);
        let folder = Space::new(state.path(), "sp1").unwrap();
        let paused = read(&folder).unwrap().unwrap();
        assert_eq!(paused.at, 7);
        assert_eq!(paused.stopped, ["t1", "t2"]);
    }

    #[test]
    fn pause_in_a_paused_space_records_an_agent_it_stopped_before_only_once() {
        let state = tempfile::tempdir().unwrap();
        pause(&hc(), state.path(), Some("sp1"), 7).unwrap();
        let refusing = hc();
        refusing.refuse_sends.set(1);
        resume(&refusing, state.path(), Some("sp1")).unwrap();
        // The engineer typed to the drover the line didn't reach, so both work.
        let hc = hc();

        pause(&hc, state.path(), Some("sp1"), 9).unwrap();

        let folder = Space::new(state.path(), "sp1").unwrap();
        assert_eq!(read(&folder).unwrap().unwrap().stopped, ["t1", "t2"]);
    }

    #[test]
    fn pause_in_a_paused_space_records_the_later_turn_it_stopped() {
        let state = tempfile::tempdir().unwrap();
        pause(&hc(), state.path(), Some("sp1"), 7).unwrap();
        let folder = Space::new(state.path(), "sp1").unwrap();
        let first = read(&folder).unwrap().unwrap();
        // The engineer carried the worker on by hand, so it works on its second turn.
        let mut hc = hc();
        hc.terminals[1].turn = 1;

        pause(&hc, state.path(), Some("sp1"), 9).unwrap();

        let second = read(&folder).unwrap().unwrap();
        let stopped = |paused: &Paused| [1, 2, 3].map(|turns| paused.stopped_turn("t2", turns));
        assert_eq!(stopped(&first), [true, false, false]);
        assert_eq!(stopped(&second), [true, true, false]);
    }

    #[test]
    fn stopped_turn_takes_any_turn_when_the_file_says_no_count() {
        let paused: Paused = serde_json::from_str(
            r#"{"at": 1, "agents": [{"address": "t2", "role": "worker"}], "stopped": ["t2"]}"#,
        )
        .unwrap();

        assert!(paused.stopped_turn("t2", 9));
        assert!(!paused.stopped_turn("t3", 9));
    }

    #[test]
    fn pause_in_a_paused_space_records_an_agent_that_started_after_the_pause() {
        let state = tempfile::tempdir().unwrap();
        crate::pause::fixture::pause(state.path(), "sp1", 7);
        let hc = hc();

        pause(&hc, state.path(), Some("sp1"), 9).unwrap();

        let folder = Space::new(state.path(), "sp1").unwrap();
        let paused = read(&folder).unwrap().unwrap();
        let known: Vec<&str> = paused.agents.iter().map(|a| a.address.as_str()).collect();
        assert_eq!(known, ["t1", "t2"]);
        assert_eq!(paused.stopped, ["t1", "t2"]);
    }

    #[test]
    fn pause_records_each_agent_before_it_presses_its_key() {
        let state = tempfile::tempdir().unwrap();
        let folder = Space::new(state.path(), "sp1").unwrap();
        let hc = FakeHc {
            read_on_interrupt: Some(folder.paused()),
            ..hc()
        };

        pause(&hc, state.path(), Some("sp1"), 7).unwrap();

        let seen = hc.read_at_interrupt.borrow();
        let stopped_at = |key: usize| {
            let paused: Paused = serde_json::from_str(seen[key].as_deref().unwrap()).unwrap();
            paused.stopped
        };
        assert_eq!(stopped_at(0), ["t1"]);
        assert_eq!(stopped_at(1), ["t1", "t2"]);
    }

    #[test]
    fn pause_records_only_the_agents_whose_stop_key_it_pressed() {
        let state = tempfile::tempdir().unwrap();

        pause(&hc(), state.path(), Some("sp1"), 7).unwrap();

        let folder = Space::new(state.path(), "sp1").unwrap();
        assert_eq!(read(&folder).unwrap().unwrap().stopped, ["t1", "t2"]);
    }

    #[test]
    fn pause_and_resume_refuse_an_agents_terminal_and_leave_the_pause() {
        let state = tempfile::tempdir().unwrap();
        pause(&hc(), state.path(), Some("sp1"), 7).unwrap();
        let mut hc = hc();
        hc.own_address = Some("t2".to_string());

        let pausing = pause(&hc, state.path(), Some("sp1"), 9);
        let resuming = resume(&hc, state.path(), Some("sp1"));

        assert_matches!(
            error_of(&pausing),
            Some(Error::EngineersCommand {
                command: "heelr pause",
                ..
            })
        );
        assert_matches!(
            error_of(&resuming),
            Some(Error::EngineersCommand {
                command: "heelr resume",
                ..
            })
        );
        assert!(hc.sent.borrow().is_empty());
        let folder = Space::new(state.path(), "sp1").unwrap();
        assert_eq!(read(&folder).unwrap().unwrap().at, 7);
    }

    #[test]
    fn resume_in_a_space_that_is_not_paused_sends_nothing() {
        let state = tempfile::tempdir().unwrap();
        let hc = hc();

        let resuming = resume(&hc, state.path(), Some("sp1")).unwrap();

        assert!(!resuming.was_paused);
        assert!(hc.sent.borrow().is_empty());
        assert_eq!(resuming.to_text(), "space sp1 isn't paused");
    }

    #[test]
    fn refuse_while_paused_names_resume_once_the_space_is_paused() {
        let state = tempfile::tempdir().unwrap();
        let folder = Space::new(state.path(), "sp1").unwrap();
        refuse_while_paused(&folder, "sp1", "start a run").unwrap();
        pause(&hc(), state.path(), Some("sp1"), 7).unwrap();

        let refused = refuse_while_paused(&folder, "sp1", "start a run").unwrap_err();

        assert_eq!(
            format!("{refused:#}"),
            "run `heelr resume` first: can't start a run: space sp1 has been paused since 1970-01-01 00:00 UTC"
        );
    }

    #[test]
    fn state_of_puts_paused_before_up_and_a_hold_before_a_live_drover() {
        let states = [
            State::of(true, false, true),
            State::of(false, false, true),
            State::of(false, true, true),
            State::of(false, false, false),
        ];

        assert_eq!(states, [State::Paused, State::Up, State::Down, State::Down]);
    }
}
