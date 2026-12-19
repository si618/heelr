//! `heelr stay` and `heelr heel`: pause a space's agents, and resume them.
//!
//! A pause is one file, `paused.json` in the space's state folder, so it outlives a restart
//! of the Herdr app. `heelr stay` writes it, then presses the stop key of each agent that
//! reports `working`, so the agent ends its turn and keeps its session. An idle agent has
//! nothing to stop, and a blocked one waits on a question the stop key would dismiss, so
//! both are left. While the file is there, the watcher records news and sends none, and
//! starts no review. Both are the engineer's commands, so an agent can't lift a pause.
//! `heelr heel` sends each agent the stop key stopped one line to carry on, then
//! removes the file, so the watcher sends what waited after that line. When the line
//! can't be sent to one, the file stays with that agent alone, so the space stays paused
//! and the next `heelr heel` tries it again.

use std::fs;
use std::io;
use std::path::Path;
use std::process::ExitCode;

use serde::{Deserialize, Serialize};

use crate::error::Error;
use crate::hc::{
    AgentState, Detail, Hc, ROLE_LABEL, RUN_LABEL, live_terminals, space_name, space_of,
    space_shown,
};
use crate::report::utc;
use crate::roles::{self, Command};
use crate::state::{Space, write_whole};
use crate::up;

/// The line `heelr heel` sends each agent it stopped. The worker's and the drover's
/// templates say what it means.
pub const RESUME_LINE: &str = "The engineer resumed this space with `heelr heel`. Carry on where the pause stopped you, and run again a command it cancelled, such as `heelr run deliver`.";

/// What `paused.json` holds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Paused {
    /// When the engineer paused the space, in milliseconds since the Unix epoch.
    pub at: u64,
    /// Each of the space's agents, with the status it had then.
    pub agents: Vec<Agent>,
    /// The address of each agent whose stop key `heelr stay` pressed, which `heelr heel`
    /// tells to carry on. `heelr stay` records each as its key is pressed, so a pause that
    /// stops partway still names the agents it stopped. An agent whose key failed, and the
    /// terminal that ran `heelr stay`, kept working, so neither is here. After a
    /// `heelr heel` that couldn't tell some of them to carry on, it names those alone.
    #[serde(default)]
    pub stopped: Vec<String>,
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
}

impl Agent {
    fn was_working(&self) -> bool {
        self.status.as_deref() == Some(AgentState::Working.as_str())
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
pub fn read(folder: &Space) -> Result<Option<Paused>, Error> {
    let path = folder.paused();
    let failed = |source| Error::State {
        path: path.clone(),
        source,
    };
    match fs::read_to_string(&path) {
        Ok(text) => serde_json::from_str(&text)
            .map(Some)
            .map_err(|source| failed(io::Error::new(io::ErrorKind::InvalidData, source))),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(source) => Err(failed(source)),
    }
}

/// Fails with [`Error::Paused`] when `folder`'s space is paused, so a command that starts
/// work refuses until `heelr heel`. `what` says what it can't do.
pub fn refuse_while_paused(folder: &Space, space: &str, what: &'static str) -> Result<(), Error> {
    match read(folder)? {
        Some(paused) => Err(Error::Paused {
            what,
            space: space.to_string(),
            since: paused.at,
        }),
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
    /// `heelr stay` paused it, and no `heelr heel` has resumed it.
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

/// What `heelr stay` did.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Stayed {
    pub space: String,
    pub space_name: Option<String>,
    /// When the space was paused. An earlier pause keeps its time.
    pub since: u64,
    /// Whether the space was already paused, so it keeps the first pause's time. Each agent
    /// that worked was still stopped, and is in `interrupted` or `failed`, except the
    /// terminal that ran `heelr stay`, which is never stopped and is in no list. The agents
    /// that didn't work aren't listed in `left`.
    pub already: bool,
    /// The agents whose stop key was pressed.
    pub interrupted: Vec<String>,
    /// The agents left as they were, because they weren't working.
    pub left: Vec<String>,
    /// Each agent whose stop key couldn't be pressed, with why.
    pub failed: Vec<(String, String)>,
}

impl Stayed {
    /// The result as a person reads it in a terminal.
    pub fn to_text(&self) -> String {
        let space = space_shown(&self.space, self.space_name.as_deref());
        let mut lines = vec![if self.already {
            format!(
                "space {space} is already paused, since {}: run `heelr heel` to resume it",
                utc(self.since)
            )
        } else {
            format!("paused space {space}: run `heelr heel` to resume it")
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
            lines.push(format!("couldn't stop {agent}: {error}"));
        }
        lines.join("\n")
    }
}

/// What `heelr heel` did.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Heeled {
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
    /// Each agent the line couldn't be sent to, with why.
    pub failed: Vec<(String, String)>,
    /// Whether the space is still paused, because the line couldn't be sent to an agent in
    /// `failed`. The next `heelr heel` tries those agents again.
    pub still_paused: bool,
}

impl Heeled {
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
                "typed the line to carry on into {}, which started no turn on it, so it might wait in the prompt: press Enter there",
                self.waiting.join(", ")
            ));
        }
        if !self.gone.is_empty() {
            lines.push(format!(
                "{} ended while the space was paused, so got nothing",
                self.gone.join(", ")
            ));
        }
        for (agent, error) in &self.failed {
            lines.push(format!("couldn't tell {agent} to carry on: {error}"));
        }
        // Last, as the line the panel shows, which sums up.
        if self.still_paused {
            lines.push(format!(
                "space {space} is still paused: run `heelr heel` again to resume it"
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
            })
        })
        .collect()
}

fn write_paused(folder: &Space, paused: &Paused) -> Result<(), Error> {
    let text = serde_json::to_string_pretty(paused).expect("a pause is plain data");
    write_whole(&folder.paused(), &text)
}

/// The space's folder, refusing a space with no state folder and no live terminal, so a
/// mistyped id gets no folder.
fn known(hc: &impl Hc, root: &Path, space: &str) -> Result<Space, Error> {
    let folder = Space::new(root, space)?;
    if !folder.dir().exists() && live_terminals(hc, space)?.is_empty() {
        return Err(Error::UnknownSpace {
            space: space.to_string(),
        });
    }
    Ok(folder)
}

/// Pauses `space`, or the space this runs in, at `at`: records each agent's status in
/// `paused.json`, then presses the stop key of each that reports `working`. It holds the
/// watcher's lock while it does, as `heelr up` and `heelr down` do. The terminal this runs
/// in is never stopped. A space that's already paused keeps its time, and each of its agents
/// that works now is stopped and recorded, as after a `heelr heel` that couldn't reach
/// every agent.
pub fn stay(hc: &impl Hc, root: &Path, space: Option<&str>, at: u64) -> Result<Stayed, Error> {
    let space = space_of(hc, space)?;
    let folder = known(hc, root, &space)?;
    roles::check(hc, Command::Stay, folder.demo())?;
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
    // Written first, so the watcher holds the news of a turn the stop key ends.
    if !already {
        write_paused(&folder, &paused)?;
    }
    let mut stayed = Stayed {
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
                stayed.left.push(agent.shown());
            }
            continue;
        }
        // In a space that's already paused, an agent works because a `heelr heel` that
        // couldn't reach every agent told it to carry on, or because its stop key failed.
        // It's stopped again, and recorded, so the next `heelr heel` tells it to carry on.
        match hc.interrupt(&agent.address) {
            Ok(()) => {
                stayed.interrupted.push(agent.shown());
                if !paused
                    .agents
                    .iter()
                    .any(|known| known.address == agent.address)
                {
                    paused.agents.push(agent.clone());
                }
                if !paused.stopped.contains(&agent.address) {
                    paused.stopped.push(agent.address.clone());
                }
                // Written at each key, so a `heelr stay` that ends before the last still
                // leaves `heelr heel` each agent it stopped.
                write_paused(&folder, &paused)?;
            }
            Err(error) => stayed.failed.push((agent.shown(), error.to_string())),
        }
    }
    Ok(stayed)
}

/// Resumes `space`, or the space this runs in: sends [`RESUME_LINE`] to each agent whose
/// stop key `heelr stay` pressed and is still live, then removes `paused.json`, so the watcher
/// sends the news that waited after that line. An agent whose terminal ended gets nothing.
/// When the line can't be sent to an agent, `paused.json` stays with that agent alone in
/// `stopped`, so the space stays paused and the next `heelr heel` tries it again.
pub fn heel(hc: &impl Hc, root: &Path, space: Option<&str>) -> Result<Heeled, Error> {
    let space = space_of(hc, space)?;
    let folder = known(hc, root, &space)?;
    roles::check(hc, Command::Heel, folder.demo())?;
    let _lock = up::lock(&folder)?;
    let terminals = live_terminals(hc, &space)?;
    let space_name = space_name(&terminals);
    let mut heeled = Heeled {
        space,
        space_name,
        was_paused: false,
        resumed: Vec::new(),
        waiting: Vec::new(),
        gone: Vec::new(),
        failed: Vec::new(),
        still_paused: false,
    };
    let Some(mut paused) = read(&folder)? else {
        return Ok(heeled);
    };
    heeled.was_paused = true;
    let live = |address: &str| terminals.iter().any(|detail| detail.address == address);
    let stopped = |agent: &&Agent| paused.stopped.contains(&agent.address);
    let mut unsent = Vec::new();
    for agent in paused.agents.iter().filter(stopped) {
        if !live(&agent.address) {
            heeled.gone.push(agent.shown());
            continue;
        }
        match hc.send(&agent.address, RESUME_LINE) {
            Ok(typed) if typed.not_started() => heeled.waiting.push(agent.shown()),
            Ok(_) => heeled.resumed.push(agent.shown()),
            Err(error) => {
                heeled.failed.push((agent.shown(), error.to_string()));
                unsent.push(agent.address.clone());
            }
        }
    }
    if !unsent.is_empty() {
        paused.stopped = unsent;
        write_paused(&folder, &paused)?;
        heeled.still_paused = true;
        return Ok(heeled);
    }
    let path = folder.paused();
    match fs::remove_file(&path) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => {
            return Err(Error::State {
                path,
                source: error,
            });
        }
        _ => {}
    }
    Ok(heeled)
}

#[cfg(test)]
pub(crate) mod fixture;

#[cfg(test)]
mod tests {
    use super::*;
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
    fn stay_interrupts_each_working_agent_and_leaves_the_rest() {
        let state = tempfile::tempdir().unwrap();
        let hc = hc();

        let stayed = stay(&hc, state.path(), Some("sp1"), 7).unwrap();

        assert_eq!(*hc.interrupted.borrow(), ["t1", "t2"]);
        assert_eq!(stayed.interrupted, ["drover in t1", "worker fix in t2"]);
        assert_eq!(stayed.left, ["worker idle in t3", "reviewer in t4"]);
    }

    #[test]
    fn stay_records_each_agent_with_its_status_and_leaves_out_the_watcher() {
        let state = tempfile::tempdir().unwrap();

        stay(&hc(), state.path(), Some("sp1"), 7).unwrap();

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
    fn stay_twice_keeps_the_first_pause_and_stops_nothing_more() {
        let state = tempfile::tempdir().unwrap();
        stay(&hc(), state.path(), Some("sp1"), 7).unwrap();
        // The stop keys ended both turns.
        let mut hc = hc();
        for detail in &mut hc.terminals {
            detail.status = Some(reported("idle"));
        }

        let stayed = stay(&hc, state.path(), Some("sp1"), 9).unwrap();

        assert!(stayed.already);
        assert_eq!(stayed.since, 7);
        assert!(hc.interrupted.borrow().is_empty());
        assert!(stayed.left.is_empty(), "{:?}", stayed.left);
    }

    #[test]
    fn stay_records_a_stop_key_that_fails_and_keeps_the_pause() {
        let state = tempfile::tempdir().unwrap();
        let hc = hc();
        hc.refuse_interrupt.set(true);

        let stayed = stay(&hc, state.path(), Some("sp1"), 7).unwrap();

        assert_eq!(stayed.failed.len(), 2);
        let folder = Space::new(state.path(), "sp1").unwrap();
        assert!(read(&folder).unwrap().is_some());
    }

    #[test]
    fn stay_refuses_a_space_with_no_terminal_and_no_state() {
        let state = tempfile::tempdir().unwrap();

        let result = stay(&hc(), state.path(), Some("sp9"), 7);

        assert!(
            matches!(result, Err(Error::UnknownSpace { .. })),
            "{result:?}"
        );
    }

    #[test]
    fn heel_tells_each_agent_that_was_working_and_removes_the_pause() {
        let state = tempfile::tempdir().unwrap();
        stay(&hc(), state.path(), Some("sp1"), 7).unwrap();
        let hc = hc();

        let heeled = heel(&hc, state.path(), Some("sp1")).unwrap();

        let sent = hc.sent.borrow().clone();
        let line = RESUME_LINE.to_string();
        assert_eq!(
            sent,
            [("t1".to_string(), line.clone()), ("t2".to_string(), line)]
        );
        assert_eq!(heeled.resumed, ["drover in t1", "worker fix in t2"]);
        let folder = Space::new(state.path(), "sp1").unwrap();
        assert_eq!(read(&folder).unwrap(), None);
    }

    #[test]
    fn heel_names_an_agent_that_ended_while_paused_and_sends_it_nothing() {
        let state = tempfile::tempdir().unwrap();
        stay(&hc(), state.path(), Some("sp1"), 7).unwrap();
        let mut hc = hc();
        hc.terminals.retain(|detail| detail.address != "t2");

        let heeled = heel(&hc, state.path(), Some("sp1")).unwrap();

        assert_eq!(heeled.gone, ["worker fix in t2"]);
        assert_eq!(hc.sent.borrow().len(), 1);
    }

    #[test]
    fn heel_sends_nothing_to_an_agent_whose_stop_key_failed() {
        let state = tempfile::tempdir().unwrap();
        let stopping = hc();
        stopping.refuse_interrupt.set(true);
        stay(&stopping, state.path(), Some("sp1"), 7).unwrap();
        let hc = hc();

        let heeled = heel(&hc, state.path(), Some("sp1")).unwrap();

        assert!(hc.sent.borrow().is_empty());
        assert!(heeled.resumed.is_empty());
    }

    #[test]
    fn heel_keeps_the_pause_for_an_agent_the_line_could_not_reach() {
        let state = tempfile::tempdir().unwrap();
        stay(&hc(), state.path(), Some("sp1"), 7).unwrap();
        let hc = hc();
        hc.refuse_sends.set(1);

        let heeled = heel(&hc, state.path(), Some("sp1")).unwrap();

        assert!(heeled.still_paused);
        assert_eq!(heeled.resumed, ["worker fix in t2"]);
        let folder = Space::new(state.path(), "sp1").unwrap();
        let paused = read(&folder).unwrap().unwrap();
        assert_eq!(paused.stopped, ["t1"]);
        assert_eq!(paused.at, 7);
    }

    #[test]
    fn heel_again_tells_only_the_agent_the_last_one_could_not_reach() {
        let state = tempfile::tempdir().unwrap();
        stay(&hc(), state.path(), Some("sp1"), 7).unwrap();
        let refusing = hc();
        refusing.refuse_sends.set(1);
        heel(&refusing, state.path(), Some("sp1")).unwrap();
        let hc = hc();

        let heeled = heel(&hc, state.path(), Some("sp1")).unwrap();

        let sent: Vec<String> = hc.sent.borrow().iter().map(|(to, _)| to.clone()).collect();
        assert_eq!(sent, ["t1"]);
        assert!(!heeled.still_paused);
        let folder = Space::new(state.path(), "sp1").unwrap();
        assert_eq!(read(&folder).unwrap(), None);
    }

    #[test]
    fn heel_names_an_agent_that_started_no_turn_on_the_line_and_resumes_the_space() {
        let state = tempfile::tempdir().unwrap();
        stay(&hc(), state.path(), Some("sp1"), 7).unwrap();
        let hc = hc();
        hc.not_started.set(true);

        let heeled = heel(&hc, state.path(), Some("sp1")).unwrap();

        assert_eq!(heeled.waiting, ["drover in t1", "worker fix in t2"]);
        assert!(heeled.resumed.is_empty());
        let folder = Space::new(state.path(), "sp1").unwrap();
        assert_eq!(read(&folder).unwrap(), None);
    }

    #[test]
    fn heeled_to_text_says_the_space_is_still_paused_and_names_a_line_that_waits() {
        let heeled = Heeled {
            space: "sp1".to_string(),
            space_name: None,
            was_paused: true,
            resumed: Vec::new(),
            waiting: vec!["worker fix in t2".to_string()],
            gone: Vec::new(),
            failed: vec![("drover in t1".to_string(), "blocked".to_string())],
            still_paused: true,
        };

        let text = heeled.to_text();

        assert_eq!(
            text,
            "typed the line to carry on into worker fix in t2, which started no turn on it, so it might wait in the prompt: press Enter there\n\
             couldn't tell drover in t1 to carry on: blocked\n\
             space sp1 is still paused: run `heelr heel` again to resume it"
        );
    }

    #[test]
    fn stayed_to_text_in_a_paused_space_names_the_agents_it_stopped_again() {
        let stayed = Stayed {
            space: "sp1".to_string(),
            space_name: None,
            since: 7,
            already: true,
            interrupted: vec!["worker fix in t2".to_string()],
            left: Vec::new(),
            failed: Vec::new(),
        };

        let text = stayed.to_text();

        assert_eq!(
            text,
            "space sp1 is already paused, since 1970-01-01 00:00 UTC: run `heelr heel` to resume it\n\
             stopped the turn of worker fix in t2"
        );
    }

    #[test]
    fn heeled_exit_code_fails_while_the_space_is_still_paused() {
        let heeled = |still_paused| Heeled {
            space: "sp1".to_string(),
            space_name: None,
            was_paused: true,
            resumed: Vec::new(),
            waiting: Vec::new(),
            gone: Vec::new(),
            failed: Vec::new(),
            still_paused,
        };

        let paused = heeled(true).exit_code();
        let resumed = heeled(false).exit_code();

        assert_eq!(format!("{paused:?}"), format!("{:?}", ExitCode::FAILURE));
        assert_eq!(format!("{resumed:?}"), format!("{:?}", ExitCode::SUCCESS));
    }

    #[test]
    fn stay_after_a_heel_that_could_not_reach_every_agent_stops_the_ones_it_reached() {
        let state = tempfile::tempdir().unwrap();
        stay(&hc(), state.path(), Some("sp1"), 7).unwrap();
        let refusing = hc();
        refusing.refuse_sends.set(1);
        heel(&refusing, state.path(), Some("sp1")).unwrap();
        // The worker took the line and works; the drover never got it and is idle.
        let mut hc = hc();
        hc.terminals[0].status = Some(reported("idle"));

        let stayed = stay(&hc, state.path(), Some("sp1"), 9).unwrap();

        assert!(stayed.already);
        assert_eq!(*hc.interrupted.borrow(), ["t2"]);
        let folder = Space::new(state.path(), "sp1").unwrap();
        let paused = read(&folder).unwrap().unwrap();
        assert_eq!(paused.at, 7);
        assert_eq!(paused.stopped, ["t1", "t2"]);
    }

    #[test]
    fn stay_in_a_paused_space_records_an_agent_it_stopped_before_only_once() {
        let state = tempfile::tempdir().unwrap();
        stay(&hc(), state.path(), Some("sp1"), 7).unwrap();
        let refusing = hc();
        refusing.refuse_sends.set(1);
        heel(&refusing, state.path(), Some("sp1")).unwrap();
        // The engineer typed to the drover the line didn't reach, so both work.
        let hc = hc();

        stay(&hc, state.path(), Some("sp1"), 9).unwrap();

        let folder = Space::new(state.path(), "sp1").unwrap();
        assert_eq!(read(&folder).unwrap().unwrap().stopped, ["t1", "t2"]);
    }

    #[test]
    fn stay_in_a_paused_space_records_an_agent_that_started_after_the_pause() {
        let state = tempfile::tempdir().unwrap();
        crate::pause::fixture::pause(state.path(), "sp1", 7);
        let hc = hc();

        stay(&hc, state.path(), Some("sp1"), 9).unwrap();

        let folder = Space::new(state.path(), "sp1").unwrap();
        let paused = read(&folder).unwrap().unwrap();
        let known: Vec<&str> = paused.agents.iter().map(|a| a.address.as_str()).collect();
        assert_eq!(known, ["t1", "t2"]);
        assert_eq!(paused.stopped, ["t1", "t2"]);
    }

    #[test]
    fn stay_records_each_stopped_agent_before_it_presses_the_next_key() {
        let state = tempfile::tempdir().unwrap();
        let folder = Space::new(state.path(), "sp1").unwrap();
        let hc = FakeHc {
            read_on_interrupt: Some(folder.paused()),
            ..hc()
        };

        stay(&hc, state.path(), Some("sp1"), 7).unwrap();

        let seen = hc.read_at_interrupt.borrow();
        let at_second: Paused = serde_json::from_str(seen[1].as_deref().unwrap()).unwrap();
        assert_eq!(at_second.stopped, ["t1"]);
    }

    #[test]
    fn stay_records_only_the_agents_whose_stop_key_it_pressed() {
        let state = tempfile::tempdir().unwrap();

        stay(&hc(), state.path(), Some("sp1"), 7).unwrap();

        let folder = Space::new(state.path(), "sp1").unwrap();
        assert_eq!(read(&folder).unwrap().unwrap().stopped, ["t1", "t2"]);
    }

    #[test]
    fn stay_and_heel_refuse_an_agents_terminal_and_leave_the_pause() {
        let state = tempfile::tempdir().unwrap();
        stay(&hc(), state.path(), Some("sp1"), 7).unwrap();
        let mut hc = hc();
        hc.own_address = Some("t2".to_string());

        let stayed = stay(&hc, state.path(), Some("sp1"), 9);
        let heeled = heel(&hc, state.path(), Some("sp1"));

        assert!(
            matches!(
                stayed,
                Err(Error::EngineersCommand {
                    command: "heelr stay",
                    ..
                })
            ),
            "{stayed:?}"
        );
        assert!(
            matches!(
                heeled,
                Err(Error::EngineersCommand {
                    command: "heelr heel",
                    ..
                })
            ),
            "{heeled:?}"
        );
        assert!(hc.sent.borrow().is_empty());
        let folder = Space::new(state.path(), "sp1").unwrap();
        assert_eq!(read(&folder).unwrap().unwrap().at, 7);
    }

    #[test]
    fn heel_in_a_space_that_is_not_paused_sends_nothing() {
        let state = tempfile::tempdir().unwrap();
        let hc = hc();

        let heeled = heel(&hc, state.path(), Some("sp1")).unwrap();

        assert!(!heeled.was_paused);
        assert!(hc.sent.borrow().is_empty());
        assert_eq!(heeled.to_text(), "space sp1 isn't paused");
    }

    #[test]
    fn refuse_while_paused_names_heel_once_the_space_is_paused() {
        let state = tempfile::tempdir().unwrap();
        let folder = Space::new(state.path(), "sp1").unwrap();
        refuse_while_paused(&folder, "sp1", "start a run").unwrap();
        stay(&hc(), state.path(), Some("sp1"), 7).unwrap();

        let refused = refuse_while_paused(&folder, "sp1", "start a run").unwrap_err();

        assert_eq!(
            refused.to_string(),
            "can't start a run: space sp1 is paused since 1970-01-01 00:00 UTC, so run `heelr heel` to resume it first"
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
