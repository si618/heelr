//! What `hc events` prints: one line for each change to a terminal in a space.

use std::collections::BTreeMap;

use serde::Deserialize;

use super::{Detail, Reported};

/// What `hc events` reports, in order.
pub type Events = Box<dyn Iterator<Item = Line>>;

/// One line of `hc events --json`, as `hc` printed it and as Heelr reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    pub raw: String,
    pub event: Event,
}

/// One line of `hc events --json`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Event {
    /// Every matching terminal. `hc` prints one first, and another after it drops events
    /// for a reader that fell behind.
    Snapshot(Vec<Detail>),
    /// A new terminal.
    Created(Detail),
    /// A terminal's program reported a status, or stopped reporting one.
    Status {
        address: String,
        status: Option<Reported>,
    },
    /// A terminal's program ended.
    Finished {
        address: String,
        exit_code: Option<i32>,
        /// Why it ended, such as `exited` or `killed`.
        reason: Option<String>,
    },
    /// A finished terminal was removed.
    Removed { address: String },
    /// A terminal's new labels put it in another space. `hc` doesn't print this: the
    /// watcher makes it from a `Labels` event, because it knows which space it follows.
    Left { address: String },
    /// A terminal's labels changed. `labels` is all of them now.
    Labels {
        address: String,
        labels: BTreeMap<String, String>,
    },
    /// `hc` prints one every 15 seconds while nothing changes.
    Heartbeat,
    /// A line Heelr doesn't act on, such as a new title or the end of a turn.
    Other,
    /// A line this version of Heelr can't read, which means `hc` changed what it prints.
    Unreadable,
    /// No line came for [`SILENCE`], heartbeats included. `hc` doesn't print this: the
    /// stream makes it, and ends after it.
    Silent,
}

/// How long a stream of `hc events` can say nothing before it's taken as dead. `hc` sends a
/// heartbeat every 15 seconds, so a working stream has sent two by then.
pub const SILENCE: std::time::Duration = std::time::Duration::from_secs(45);

impl Event {
    /// The terminal the event is about. A snapshot is about all of them.
    pub fn address(&self) -> Option<&str> {
        match self {
            Self::Created(detail) => Some(&detail.address),
            Self::Status { address, .. }
            | Self::Finished { address, .. }
            | Self::Removed { address }
            | Self::Left { address }
            | Self::Labels { address, .. } => Some(address),
            Self::Snapshot(_) | Self::Heartbeat | Self::Other | Self::Unreadable | Self::Silent => {
                None
            }
        }
    }
}

#[derive(Deserialize)]
struct Wire {
    #[serde(default)]
    terminals: Option<Vec<Detail>>,
    #[serde(default)]
    method: Option<String>,
    #[serde(default)]
    params: Option<EventParams>,
}

#[derive(Deserialize)]
struct EventParams {
    #[serde(default)]
    terminals: Option<Vec<Detail>>,
    #[serde(default)]
    terminal: Option<String>,
    #[serde(default, rename = "type")]
    kind: Option<String>,
    #[serde(default)]
    data: serde_json::Value,
}

#[derive(Deserialize)]
struct StatusData {
    #[serde(default)]
    status: Option<Reported>,
}

#[derive(Deserialize)]
struct FinishedData {
    #[serde(default)]
    exit_code: Option<i32>,
    #[serde(default)]
    reason: Option<String>,
}

#[derive(Deserialize)]
struct LabelsData {
    labels: BTreeMap<String, String>,
    /// The whole terminal, when the new labels are what put it in the space.
    #[serde(default)]
    record: Option<Detail>,
}

/// Reads one line of `hc events --json`. A line this version of Heelr can't read is
/// `Event::Unreadable`, so a change in `hc` loses one event and the stream goes on.
pub fn parse_event(line: &str) -> Event {
    if line.trim().is_empty() {
        return Event::Other;
    }
    let Ok(line) = serde_json::from_str::<Wire>(line) else {
        return Event::Unreadable;
    };
    if let Some(terminals) = line.terminals {
        return Event::Snapshot(terminals);
    }
    if line.method.as_deref() == Some("heartbeat") {
        return Event::Heartbeat;
    }
    let Some(params) = line.params else {
        return Event::Other;
    };
    if let Some(terminals) = params.terminals {
        return Event::Snapshot(terminals);
    }
    let (Some(address), Some(kind)) = (params.terminal, params.kind) else {
        return Event::Other;
    };
    let event = match kind.as_str() {
        "created" => serde_json::from_value(params.data).map(Event::Created),
        "status" => serde_json::from_value(params.data)
            .map(|StatusData { status }| Event::Status { address, status }),
        "finished" => {
            serde_json::from_value(params.data).map(|FinishedData { exit_code, reason }| {
                Event::Finished {
                    address,
                    exit_code,
                    reason,
                }
            })
        }
        "removed" => Ok(Event::Removed { address }),
        "labels" => serde_json::from_value(params.data).map(|LabelsData { labels, record }| {
            // A terminal that was labelled into the space is new to whoever follows it.
            record.map_or(Event::Labels { address, labels }, Event::Created)
        }),
        _ => Ok(Event::Other),
    };
    event.unwrap_or(Event::Unreadable)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hc::{AgentState, ROLE_LABEL, RUN_LABEL, SPACE_LABEL};

    #[test]
    fn parse_event_reads_the_first_line_as_a_snapshot() {
        let line = r#"{"channel":null,"seq":2946,"terminals":[{"address":"t7","argv":["claude"],
            "labels":{"heelr.run":"fix-anchors"},"state":"live",
            "status":{"app":"claude-code","state":"idle"},"turn":3}]}"#;

        let event = parse_event(line);

        let Event::Snapshot(terminals) = event else {
            panic!("{event:?}");
        };
        assert_eq!(terminals.len(), 1);
        assert_eq!(terminals[0].address, "t7");
        assert_eq!(terminals[0].labels[RUN_LABEL], "fix-anchors");
        assert_eq!(terminals[0].turn, 3);
    }

    #[test]
    fn parse_event_reads_a_new_terminal_with_its_labels() {
        let line = r#"{"jsonrpc":"2.0","method":"event","params":{"data":{"address":"t27",
            "argv":["claude"],"labels":{"herdr.space":"sp1","heelr.role":"drover"},
            "state":"live","status":null,"turn":0},"seq":2947,"terminal":"t27","type":"created"}}"#;

        let event = parse_event(line);

        let Event::Created(detail) = event else {
            panic!("{event:?}");
        };
        assert_eq!(detail.address, "t27");
        assert_eq!(detail.labels[ROLE_LABEL], "drover");
        assert_eq!(detail.status, None);
    }

    #[test]
    fn parse_event_reads_a_status_with_what_a_blocked_agent_waits_for() {
        let line = r#"{"jsonrpc":"2.0","method":"event","params":{"data":{"records":{},
            "reported":true,"status":{"state":"blocked","kind":"permission","msg":"Run cargo"}},
            "seq":2949,"terminal":"t27","type":"status"}}"#;

        let event = parse_event(line);

        assert_eq!(
            event,
            Event::Status {
                address: "t27".to_string(),
                status: Some(Reported {
                    state: AgentState::Blocked,
                    app: None,
                    msg: Some("Run cargo".to_string()),
                    kind: Some("permission".to_string()),
                }),
            }
        );
    }

    #[test]
    fn parse_event_reads_a_status_that_was_cleared() {
        let line = r#"{"jsonrpc":"2.0","method":"event","params":{"data":{"records":{},
            "reported":true,"status":null},"seq":2953,"terminal":"t27","type":"status"}}"#;

        let event = parse_event(line);

        assert_eq!(
            event,
            Event::Status {
                address: "t27".to_string(),
                status: None,
            }
        );
    }

    #[test]
    fn parse_event_reads_how_a_program_ended() {
        let line = r#"{"jsonrpc":"2.0","method":"event","params":{"data":{"exit_code":3,
            "finished_ms":1794550406652,"reason":"exited","signal":null},"seq":2954,
            "terminal":"t27","type":"finished"}}"#;

        let event = parse_event(line);

        assert_eq!(
            event,
            Event::Finished {
                address: "t27".to_string(),
                exit_code: Some(3),
                reason: Some("exited".to_string()),
            }
        );
    }

    #[test]
    fn parse_event_reads_a_removed_terminal() {
        let line = r#"{"jsonrpc":"2.0","method":"event","params":{"data":{},"seq":9,
            "terminal":"t27","type":"removed"}}"#;

        let event = parse_event(line);

        assert_eq!(
            event,
            Event::Removed {
                address: "t27".to_string(),
            }
        );
    }

    #[test]
    fn parse_event_reads_a_terminals_new_labels() {
        let line = r#"{"jsonrpc":"2.0","method":"event","params":{"data":{"labels":
            {"heelr.probe":"1","heelr.progress":"123"}},"seq":530,"terminal":"t2m",
            "type":"labels"}}"#;

        let event = parse_event(line);

        assert_eq!(
            event,
            Event::Labels {
                address: "t2m".to_string(),
                labels: BTreeMap::from([
                    ("heelr.probe".to_string(), "1".to_string()),
                    ("heelr.progress".to_string(), "123".to_string()),
                ]),
            }
        );
        assert_eq!(event.address(), Some("t2m"));
    }

    #[test]
    fn parse_event_reads_a_terminal_labelled_into_the_space_as_a_new_one() {
        let line = r#"{"jsonrpc":"2.0","method":"event","params":{"data":{"labels":
            {"herdr.space":"sp1"},"record":{"address":"t2m","labels":{"herdr.space":"sp1"},
            "state":"live","status":null,"turn":0}},"seq":530,"terminal":"t2m",
            "type":"labels"}}"#;

        let event = parse_event(line);

        let Event::Created(detail) = event else {
            panic!("{event:?}");
        };
        assert_eq!(detail.address, "t2m");
        assert_eq!(
            detail.labels.get(SPACE_LABEL).map(String::as_str),
            Some("sp1")
        );
    }

    #[test]
    fn parse_event_marks_labels_it_cannot_read() {
        let line = r#"{"jsonrpc":"2.0","method":"event","params":{"data":{"labels":7},
            "seq":530,"terminal":"t2m","type":"labels"}}"#;

        assert_eq!(parse_event(line), Event::Unreadable);
    }

    #[test]
    fn parse_event_passes_over_what_it_does_not_act_on() {
        let lines = [
            r#"{"jsonrpc":"2.0","method":"event","params":{"data":{"state":"done","turn":1},"seq":2951,"terminal":"t27","type":"turn"}}"#,
            r#"{"jsonrpc":"2.0","method":"event","params":{"data":{"title":"x"},"seq":2,"terminal":"t27","type":"title"}}"#,
            r#"{"jsonrpc":"2.0","method":"something-new"}"#,
            "",
            "  ",
        ];

        for line in lines {
            assert_eq!(parse_event(line), Event::Other, "{line}");
        }
    }

    #[test]
    fn parse_event_reads_a_heartbeat() {
        let line = r#"{"jsonrpc":"2.0","method":"heartbeat","params":{"seq":3083}}"#;

        let event = parse_event(line);

        assert_eq!(event, Event::Heartbeat);
    }

    #[test]
    fn parse_event_marks_what_it_cannot_read() {
        let lines = [
            r#"{"jsonrpc":"2.0","method":"event","params":{"data":"not a terminal","seq":1,"terminal":"t27","type":"created"}}"#,
            r#"{"jsonrpc":"2.0","method":"event","params":{"data":{"status":"working"},"seq":1,"terminal":"t27","type":"status"}}"#,
            r#"{"jsonrpc":"2.0","method":"event","params":{"data":{"exit_code":"three"},"seq":1,"terminal":"t27","type":"finished"}}"#,
            "not json",
        ];

        for line in lines {
            assert_eq!(parse_event(line), Event::Unreadable, "{line}");
        }
    }
}
