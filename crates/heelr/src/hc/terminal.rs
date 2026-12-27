//! A terminal as `hc` describes it: its labels, its role, and what its agent reports.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{ROLE_LABEL, WHERE_LABEL};

/// The `heelr.role` values that a `heelr` built before 2026-12-15 gave its reviewers, before
/// every reviewer had the role `reviewer` and a `heelr.reviewer` label to say which it is.
/// Each is also the reviewer's name. A watcher of an older build still starts reviewers with
/// them.
pub const OLDER_REVIEWER_ROLES: [&str; 2] = ["security", "adversary"];

/// What Heelr started a terminal for, which its `heelr.role` label says. A terminal can
/// carry any value there, and one Heelr doesn't set is kept as it came.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(from = "String", into = "String")]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(type = "string"))]
pub enum Role {
    /// The space's lead agent, which `heelr up` starts.
    Drover,
    /// The agent on a run, which `heelr run start` starts.
    Worker,
    /// A reviewer of a review round. The terminal's `heelr.reviewer` label says which.
    Reviewer,
    /// The agent that judges a round's findings.
    Verifier,
    /// The agent that reads a reflection and suggests changes.
    Reflector,
    /// The space's watcher.
    Watch,
    Other(String),
}

impl Role {
    /// The value of the `heelr.role` label for it.
    pub fn as_str(&self) -> &str {
        match self {
            Self::Drover => "drover",
            Self::Worker => "worker",
            Self::Reviewer => "reviewer",
            Self::Verifier => "verifier",
            Self::Reflector => "reflector",
            Self::Watch => "watch",
            Self::Other(value) => value,
        }
    }

    /// Whether it's one of the herd: an agent the drover's work started, such as a worker
    /// or a reviewer, which goes on without the drover. A reflector isn't: it makes no news,
    /// and its suggestions reach the engineer with no drover. A role Heelr doesn't know
    /// counts, because only Heelr sets `heelr.role`.
    pub const fn is_herd(&self) -> bool {
        !matches!(self, Self::Drover | Self::Watch | Self::Reflector)
    }

    /// Whether an older `heelr` gave its reviewers this role, which this one doesn't.
    pub fn is_older_reviewer(&self) -> bool {
        matches!(self, Self::Other(value) if OLDER_REVIEWER_ROLES.contains(&value.as_str()))
    }

    /// The role that `labels` name, when they name one.
    pub fn of(labels: &BTreeMap<String, String>) -> Option<Self> {
        labels
            .get(ROLE_LABEL)
            .map(|value| Self::from(value.as_str()))
    }
}

impl From<&str> for Role {
    fn from(value: &str) -> Self {
        match value {
            "drover" => Self::Drover,
            "worker" => Self::Worker,
            "reviewer" => Self::Reviewer,
            "verifier" => Self::Verifier,
            "reflector" => Self::Reflector,
            "watch" => Self::Watch,
            other => Self::Other(other.to_string()),
        }
    }
}

impl From<String> for Role {
    fn from(value: String) -> Self {
        Self::from(value.as_str())
    }
}

impl From<Role> for String {
    fn from(role: Role) -> Self {
        role.as_str().to_string()
    }
}

/// What an agent reports it's doing. `hc` reads five words. One it adds later is kept as
/// it came, so Heelr still shows it, and acts on it as it does on a word it doesn't know.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "String", into = "String")]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(type = "string"))]
pub enum AgentState {
    Working,
    /// It waits on a permission, a question, or a sign-in.
    Blocked,
    /// It has no task, or it ended a turn.
    Idle,
    /// It ended a turn.
    Done,
    Error,
    Other(String),
}

impl AgentState {
    /// The word `hc` reports for it.
    pub fn as_str(&self) -> &str {
        match self {
            Self::Working => "working",
            Self::Blocked => "blocked",
            Self::Idle => "idle",
            Self::Done => "done",
            Self::Error => "error",
            Self::Other(word) => word,
        }
    }
}

impl From<&str> for AgentState {
    fn from(word: &str) -> Self {
        match word {
            "working" => Self::Working,
            "blocked" => Self::Blocked,
            "idle" => Self::Idle,
            "done" => Self::Done,
            "error" => Self::Error,
            other => Self::Other(other.to_string()),
        }
    }
}

impl From<String> for AgentState {
    fn from(word: String) -> Self {
        Self::from(word.as_str())
    }
}

impl From<AgentState> for String {
    fn from(state: AgentState) -> Self {
        state.as_str().to_string()
    }
}

/// A terminal as `hc ls --json` describes it. `hc ls` prints no labels, and gives the
/// status as one word.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Listed {
    pub address: String,
    #[serde(default)]
    pub agent: Option<String>,
    #[serde(default)]
    pub status: Option<AgentState>,
    #[serde(default)]
    pub cwd: Option<String>,
    /// `live`, or `finished` once its program has ended.
    #[serde(default)]
    pub state: Option<String>,
}

impl Listed {
    /// Whether the terminal's program has ended.
    pub fn is_finished(&self) -> bool {
        self.state.as_deref() == Some("finished")
    }
}

/// A terminal as `hc get <address> --json` describes it. It prints more fields than these.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct Detail {
    pub address: String,
    #[serde(default)]
    pub labels: BTreeMap<String, String>,
    /// What the program in the terminal reports. A shell reports nothing.
    #[serde(default)]
    pub status: Option<Reported>,
    /// How many times the program has stopped working. An agent that has never had a
    /// task is at 0.
    #[serde(default)]
    pub turn: u64,
    /// `live`, or `finished` once its program has ended. `hc` keeps a finished terminal
    /// for a day, and `hc events` still lists it.
    #[serde(default)]
    pub state: Option<String>,
    /// The code a finished terminal's program ended with.
    #[serde(default)]
    pub exit_code: Option<i32>,
    /// Why a finished terminal ended, such as `exited` or `killed`.
    #[serde(default)]
    pub reason: Option<String>,
    /// The name `hc run --name` gave the terminal, which `hc` takes in place of its address.
    #[serde(default)]
    pub name: Option<String>,
    /// When `hc` started the terminal, in milliseconds since the Unix epoch.
    #[serde(default)]
    pub created_ms: Option<u64>,
}

impl Detail {
    /// Whether the terminal's program has ended.
    pub fn is_finished(&self) -> bool {
        self.state.as_deref() == Some("finished")
    }

    /// Whether Heelr started the terminal as `role`.
    pub fn has_role(&self, role: &Role) -> bool {
        self.has_label(ROLE_LABEL, role.as_str())
    }

    /// Whether the terminal carries the label `key=value`.
    pub fn has_label(&self, key: &str, value: &str) -> bool {
        self.labels.get(key).is_some_and(|label| label == value)
    }

    /// The name the Herdr app shows for the terminal's space, from its `where` label, which
    /// reads `<space> / <tab>`. A tab's name is more often free text than a space's, so the
    /// first ` / ` is taken as the split. A terminal the app shows in no tab, such as a
    /// watcher, has none.
    pub fn space_name(&self) -> Option<String> {
        let (space, _tab) = self.labels.get(WHERE_LABEL)?.split_once(" / ")?;
        let space = space.trim();
        (!space.is_empty()).then(|| space.to_string())
    }
}

/// An agent's own report of what it's doing.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Reported {
    pub state: AgentState,
    #[serde(default)]
    pub app: Option<String>,
    /// One line on the current step, when the agent gives one.
    #[serde(default)]
    pub msg: Option<String>,
    /// What a blocked agent waits for, when it says: `permission`, `question`, or `auth`.
    #[serde(default)]
    pub kind: Option<String>,
}

#[derive(Deserialize)]
struct Listing {
    terminals: Vec<Listed>,
}

/// Reads the output of `hc ls --json`.
///
/// # Errors
///
/// Returns the [`serde_json::Error`] that says why `json` isn't a listing `hc ls --json` prints.
pub fn parse_listing(json: &str) -> Result<Vec<Listed>, serde_json::Error> {
    serde_json::from_str::<Listing>(json).map(|listing| listing.terminals)
}

/// Reads the output of `hc get <address> --json`.
///
/// # Errors
///
/// Returns the [`serde_json::Error`] that says why `json` isn't what `hc get --json` prints.
pub fn parse_detail(json: &str) -> Result<Detail, serde_json::Error> {
    serde_json::from_str(json)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hc::{RUN_LABEL, SPACE_LABEL, fake};

    #[test]
    fn parse_listing_reads_terminals_and_ignores_unknown_fields() {
        let json = r#"{"hidden_finished":0,"terminals":[
            {"address":"t1v","agent":"claude-code","cwd":"/work","state":"live","status":"working","turn":20,"where":"Heelr / 1"},
            {"address":"t1w","agent":"bash","cwd":"/work","state":"live","turn":0}]}"#;

        let terminals = parse_listing(json).unwrap();

        assert_eq!(terminals.len(), 2);
        assert_eq!(terminals[0].address, "t1v");
        assert_eq!(terminals[0].status, Some(AgentState::Working));
        assert_eq!(terminals[1].status, None);
    }

    #[test]
    fn parse_detail_reads_labels_and_the_agents_report() {
        let json = r#"{"address":"t1v","argv":["/bin/bash"],"cwd":"/work","exit_code":null,
            "foreground":{"argv":["claude"],"name":"claude","pid":110917},
            "labels":{"herdr.space":"sp8f","heelr.role":"drover"},"state":"live",
            "status":{"app":"claude-code","msg":"Reading the plan","state":"working"}}"#;

        let detail = parse_detail(json).unwrap();

        assert_eq!(
            detail.labels.get(SPACE_LABEL).map(String::as_str),
            Some("sp8f")
        );
        assert_eq!(
            detail.labels.get(ROLE_LABEL).map(String::as_str),
            Some("drover")
        );
        let reported = detail.status.unwrap();
        assert_eq!(reported.state, AgentState::Working);
        assert_eq!(reported.msg.as_deref(), Some("Reading the plan"));
    }

    #[test]
    fn parse_detail_reads_how_a_finished_terminal_ended() {
        let json = r#"{"address":"t2p","labels":{},"state":"finished","status":null,
            "exit_code":3,"reason":"exited"}"#;

        let detail = parse_detail(json).unwrap();

        assert!(detail.is_finished());
        assert_eq!(detail.exit_code, Some(3));
        assert_eq!(detail.reason.as_deref(), Some("exited"));
    }

    #[test]
    fn parse_detail_reads_a_live_terminal_as_not_finished() {
        let json = r#"{"address":"t1w","labels":{},"state":"live","status":null}"#;

        let detail = parse_detail(json).unwrap();

        assert!(!detail.is_finished());
        assert_eq!(detail.exit_code, None);
    }

    #[test]
    fn parse_detail_accepts_a_shell_that_reports_nothing() {
        let json = r#"{"address":"t1w","labels":{},"state":"live","status":null}"#;

        let detail = parse_detail(json).unwrap();

        assert_eq!(detail.status, None);
    }

    #[test]
    fn parse_listing_rejects_output_without_terminals() {
        let result = parse_listing(r#"{"machines":[]}"#);

        assert!(result.is_err());
    }

    #[test]
    fn has_label_is_so_only_for_the_value_the_terminal_carries() {
        let detail = fake::terminal("t2", &[(ROLE_LABEL, "worker")]);

        let sent = [
            detail.has_label(ROLE_LABEL, "worker"),
            detail.has_label(ROLE_LABEL, "work"),
            detail.has_label(RUN_LABEL, "worker"),
        ];

        assert_eq!(sent, [true, false, false]);
    }

    #[test]
    fn agent_state_reads_each_word_hc_reports_and_keeps_one_it_does_not_know() {
        let words = ["working", "blocked", "idle", "done", "error", "paused"];

        let states: Vec<AgentState> = words.into_iter().map(AgentState::from).collect();

        let expected = [
            AgentState::Working,
            AgentState::Blocked,
            AgentState::Idle,
            AgentState::Done,
            AgentState::Error,
            AgentState::Other("paused".to_string()),
        ];
        assert_eq!(states, expected);
    }

    #[test]
    fn agent_state_is_written_as_the_word_it_was_read_from() {
        let words = ["working", "blocked", "idle", "done", "error", "paused"];

        let written: Vec<String> = words
            .into_iter()
            .map(|word| serde_json::to_string(&AgentState::from(word)).unwrap())
            .collect();

        let quoted: Vec<String> = words.iter().map(|word| format!("\"{word}\"")).collect();
        assert_eq!(written, quoted);
    }

    #[test]
    fn agent_state_is_read_from_a_json_string() {
        let read: Vec<AgentState> = serde_json::from_str(r#"["done", "paused"]"#).unwrap();

        assert_eq!(
            read,
            [AgentState::Done, AgentState::Other("paused".to_string())]
        );
    }

    #[test]
    fn role_reads_each_value_heelr_sets_and_keeps_one_it_does_not() {
        let values = [
            "drover",
            "worker",
            "reviewer",
            "verifier",
            "reflector",
            "watch",
            "scribe",
        ];

        let roles: Vec<Role> = values.into_iter().map(Role::from).collect();

        let expected = [
            Role::Drover,
            Role::Worker,
            Role::Reviewer,
            Role::Verifier,
            Role::Reflector,
            Role::Watch,
            Role::Other("scribe".to_string()),
        ];
        assert_eq!(roles, expected);
    }

    #[test]
    fn role_is_written_as_the_label_value_it_was_read_from() {
        let values = [
            "drover",
            "worker",
            "reviewer",
            "verifier",
            "reflector",
            "watch",
            "scribe",
        ];

        let written: Vec<String> = values
            .into_iter()
            .map(|value| serde_json::to_string(&Role::from(value)).unwrap())
            .collect();

        let quoted: Vec<String> = values.iter().map(|value| format!("\"{value}\"")).collect();
        assert_eq!(written, quoted);
    }

    #[test]
    fn is_herd_leaves_out_the_drover_the_watcher_and_the_reflector() {
        let values = [
            "worker",
            "verifier",
            "scribe",
            "drover",
            "watch",
            "reflector",
        ];

        let herd = values.map(|value| Role::from(value).is_herd());

        assert_eq!(herd, [true, true, true, false, false, false]);
    }

    #[test]
    fn role_of_reads_the_role_label_and_is_none_without_one() {
        let worker = fake::terminal("t2", &[(ROLE_LABEL, "worker"), (RUN_LABEL, "drover")]);
        let shell = fake::terminal("t1", &[(RUN_LABEL, "drover")]);

        let roles = [Role::of(&worker.labels), Role::of(&shell.labels)];

        assert_eq!(roles, [Some(Role::Worker), None]);
    }

    #[test]
    fn has_role_is_so_only_for_the_role_the_terminal_carries() {
        let worker = fake::terminal("t2", &[(ROLE_LABEL, "worker")]);
        let shell = fake::terminal("t1", &[]);

        let sent = [
            worker.has_role(&Role::Worker),
            worker.has_role(&Role::Drover),
            shell.has_role(&Role::Worker),
        ];

        assert_eq!(sent, [true, false, false]);
    }
}
