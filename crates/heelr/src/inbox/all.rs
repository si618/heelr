//! `heelr inbox --all`: every space on this machine that has a live drover, herd, or
//! watcher, each with its state, its drover, how many of its agents work, and its inbox.
//! The `heelr` mod's signal reads it to colour the tab bar's button and to list each
//! space's drover.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::Path;

use serde::Serialize;

use super::{Item, of_gathered};
use crate::hc::{
    AgentState, Detail, Hc, Role, SPACE_LABEL, WATCHED_LABEL, is_not_found, seen_with, space_shown,
};
use crate::pause::State;
use crate::status;

/// The version of the JSON `heelr inbox --all --json` prints.
pub const SCHEMA: u32 = 1;

/// The roles whose live terminal puts a space in the list.
const ROLES: [Role; 6] = [
    Role::Drover,
    Role::Worker,
    Role::Reviewer,
    Role::Verifier,
    Role::Reflector,
    Role::Watch,
];

/// What `heelr inbox --all` prints.
#[derive(Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(rename = "AllSpaces"))]
pub struct All {
    pub schema: u32,
    /// Each space, by id.
    pub spaces: Vec<Summary>,
}

/// One space of [`All`].
#[derive(Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(rename = "SpaceSummary"))]
pub struct Summary {
    pub space: String,
    /// The name the Herdr app shows for the space. `None` when no live terminal is in one of
    /// the app's tabs.
    pub space_name: Option<String>,
    pub state: State,
    /// When `heelr pause` paused the space, in milliseconds since the Unix epoch.
    pub paused_since: Option<u64>,
    /// The space's live drover. `None` when it has none.
    pub drover: Option<Drover>,
    /// How many of the space's agents report `working`, the drover included.
    pub working: usize,
    /// What waits on the engineer, the most urgent first, as `heelr inbox` gives it.
    pub inbox: Vec<Item>,
    /// Why the space couldn't be read, when it couldn't. Its other fields are then empty.
    pub error: Option<String>,
}

/// A space's drover, in [`Summary`].
#[derive(Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(rename = "SpaceDrover"))]
pub struct Drover {
    pub address: String,
    pub status: Option<AgentState>,
}

impl All {
    /// The list as a person reads it in a terminal: one line for each space.
    pub fn to_text(&self) -> String {
        if self.spaces.is_empty() {
            return "no space has a live drover, herd, or watcher".to_string();
        }
        let mut lines = Vec::new();
        for summary in &self.spaces {
            let space = space_shown(&summary.space, summary.space_name.as_deref());
            let mut line = format!("space {space}");
            if let Some(error) = &summary.error {
                let _ = write!(line, ": {error:#}");
                lines.push(line);
                continue;
            }
            let _ = write!(line, ": {}", summary.state.as_str());
            match &summary.drover {
                Some(drover) => {
                    let status = drover.status.as_ref().map_or("-", AgentState::as_str);
                    let _ = write!(line, ", drover in {} {status}", drover.address);
                }
                None => line.push_str(", no drover"),
            }
            let _ = write!(
                line,
                ", {} working, {} waiting on you",
                summary.working,
                summary.inbox.len()
            );
            lines.push(line);
        }
        lines.join("\n")
    }
}

/// What `hc` says of the terminals of [`ROLES`].
#[derive(Default)]
struct Found {
    /// The ids of the spaces with a live one.
    spaces: BTreeSet<String>,
    /// Each one, by address.
    known: BTreeMap<String, Detail>,
}

/// The spaces with a live terminal of one of [`ROLES`]. A terminal that ended or that `hc rm`
/// removed after the listing doesn't count.
fn spaces_with_heelr(hc: &impl Hc) -> anyhow::Result<Found> {
    let mut found = Found::default();
    for role in &ROLES {
        for listed in hc.role_terminals(role)? {
            let detail = match hc.terminal(&listed.address) {
                Err(error) if is_not_found(&error) => continue,
                read => read?,
            };
            if detail.is_finished() {
                continue;
            }
            // The watcher carries `heelr.space` in place of `herdr.space`.
            let space = detail
                .labels
                .get(SPACE_LABEL)
                .or_else(|| detail.labels.get(WATCHED_LABEL));
            if let Some(space) = space {
                found.spaces.insert(space.clone());
            }
            found.known.insert(listed.address, detail);
        }
    }
    Ok(found)
}

/// Every space on this machine with a live drover, herd, or watcher, at the time `at`. A
/// space that can't be read is listed with why, so one space's fault hides no other.
///
/// # Errors
///
/// Returns the error `hc` reports when it can't list the terminals of a role or describe one. A
/// space whose state can't be read is listed with why, not returned as an error.
pub fn all(hc: &impl Hc, root: &Path, at: u64) -> anyhow::Result<All> {
    let Found { spaces, known } = spaces_with_heelr(hc)?;
    let spaces = spaces
        .into_iter()
        .map(|space| summary(hc, root, &space, &known, at))
        .collect();
    Ok(All {
        schema: SCHEMA,
        spaces,
    })
}

/// The entry of `space`. Its terminals come from `known`, and from `hc` when `known` lacks them.
fn summary(
    hc: &impl Hc,
    root: &Path,
    space: &str,
    known: &BTreeMap<String, Detail>,
    at: u64,
) -> Summary {
    let read = seen_with(hc, space, known)
        .map_err(anyhow::Error::from)
        .and_then(|seen| status::gather_from(hc, root, space, seen));
    let gathered = match read {
        Ok(gathered) => gathered,
        Err(error) => {
            return Summary {
                space: space.to_string(),
                space_name: None,
                state: State::Down,
                paused_since: None,
                drover: None,
                working: 0,
                inbox: Vec::new(),
                error: Some(format!("{error:#}")),
            };
        }
    };
    let inbox = of_gathered(&gathered, at);
    let drover = gathered
        .terminals
        .iter()
        .find(|entry| entry.role == Some(Role::Drover))
        .map(|entry| Drover {
            address: entry.address.clone(),
            status: entry.status.clone(),
        });
    let working = gathered
        .terminals
        .iter()
        .filter(|entry| entry.role.as_ref().is_some_and(|role| *role != Role::Watch))
        .filter(|entry| entry.status == Some(AgentState::Working))
        .count();
    Summary {
        state: gathered.state(),
        paused_since: gathered.paused.as_ref().map(|paused| paused.at),
        space: gathered.space,
        space_name: gathered.space_name,
        drover,
        working,
        inbox,
        error: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hc::fake::{FakeHc, reported, terminal};
    use crate::hc::{ROLE_LABEL, RUN_LABEL, WHERE_LABEL};
    use crate::inbox::Why;

    /// Space `sp1` with a working drover, a working worker, and its watcher; space `sp2`
    /// with a blocked worker and no drover; and space `sp3` with a terminal Heelr didn't
    /// start.
    fn three_spaces() -> FakeHc {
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
                        (RUN_LABEL, "a"),
                    ],
                    "working",
                ),
                with(
                    "t3",
                    &[(WATCHED_LABEL, "sp1"), (ROLE_LABEL, "watch")],
                    "working",
                ),
                with(
                    "t4",
                    &[
                        (SPACE_LABEL, "sp2"),
                        (ROLE_LABEL, "worker"),
                        (RUN_LABEL, "b"),
                    ],
                    "blocked",
                ),
                with("t5", &[(SPACE_LABEL, "sp3")], "working"),
            ],
            ..FakeHc::default()
        }
    }

    #[test]
    fn all_lists_each_space_with_a_live_drover_herd_or_watcher_and_no_other() {
        let state = tempfile::tempdir().unwrap();

        let all = all(&three_spaces(), state.path(), 9).unwrap();

        let spaces: Vec<&str> = all.spaces.iter().map(|one| one.space.as_str()).collect();
        assert_eq!(spaces, ["sp1", "sp2"]);
    }

    #[test]
    fn all_lists_a_space_with_only_its_watcher_and_not_one_whose_drover_ended() {
        let state = tempfile::tempdir().unwrap();
        let mut ended = terminal("t7", &[(SPACE_LABEL, "sp5"), (ROLE_LABEL, "drover")]);
        ended.state = Some("finished".to_string());
        let hc = FakeHc {
            terminals: vec![
                terminal("t6", &[(WATCHED_LABEL, "sp4"), (ROLE_LABEL, "watch")]),
                ended,
            ],
            ..FakeHc::default()
        };

        let all = all(&hc, state.path(), 9).unwrap();

        let spaces: Vec<&str> = all.spaces.iter().map(|one| one.space.as_str()).collect();
        assert_eq!(spaces, ["sp4"]);
    }

    #[test]
    fn all_gives_each_space_its_state_drover_working_count_and_inbox() {
        let state = tempfile::tempdir().unwrap();

        let all = all(&three_spaces(), state.path(), 9).unwrap();

        let [sp1, sp2] = all.spaces.as_slice() else {
            panic!("{all:?}");
        };
        assert_eq!(sp1.state, State::Up);
        assert_eq!(
            sp1.drover,
            Some(Drover {
                address: "t1".to_string(),
                status: Some(AgentState::Working)
            })
        );
        assert_eq!(sp1.working, 2);
        assert!(sp1.inbox.is_empty());
        assert_eq!(sp2.state, State::Down);
        assert_eq!(sp2.drover, None);
        let whys: Vec<Why> = sp2.inbox.iter().map(|item| item.why).collect();
        assert_eq!(whys, [Why::NoDrover, Why::NeedsYou]);
    }

    /// [`three_spaces`], with a terminal in `sp1` that Heelr didn't start, which names the space.
    fn with_a_shell() -> FakeHc {
        let mut hc = three_spaces();
        let shell = &[(SPACE_LABEL, "sp1"), (WHERE_LABEL, "anchors / shell")];
        hc.terminals.push(terminal("t6", shell));
        hc
    }

    #[test]
    fn all_describes_each_terminal_of_its_spaces_once_and_no_other() {
        let state = tempfile::tempdir().unwrap();
        let hc = with_a_shell();

        let all = all(&hc, state.path(), 9).unwrap();

        let mut got = hc.got.borrow().clone();
        got.sort();
        assert_eq!(got, ["t1", "t2", "t3", "t4", "t6"]);
        assert_eq!(all.spaces[0].space_name.as_deref(), Some("anchors"));
    }

    #[test]
    fn all_lists_a_space_that_cannot_be_read_with_why_beside_the_others() {
        let state = tempfile::tempdir().unwrap();
        let mut hc = with_a_shell();
        hc.removed_after_listing.push("t6".to_string());

        let all = all(&hc, state.path(), 9).unwrap();

        let error = all.spaces[0].error.as_deref().unwrap();
        assert!(error.contains("no terminal t6"), "{error}");
        assert_eq!(all.spaces[1].space, "sp2");
        assert_eq!(all.spaces[1].error, None);
    }

    #[test]
    fn all_fails_when_hc_cannot_list_a_role() {
        let state = tempfile::tempdir().unwrap();
        let hc = three_spaces();
        hc.refuse_list.set(true);

        let error = all(&hc, state.path(), 9).unwrap_err();

        assert!(error.to_string().contains("no answer"), "{error}");
    }

    #[test]
    fn all_says_a_paused_space_is_paused() {
        let state = tempfile::tempdir().unwrap();
        let hc = three_spaces();
        crate::pause::fixture::pause(state.path(), "sp1", 7);

        let all = all(&hc, state.path(), 9).unwrap();

        assert_eq!(all.spaces[0].state, State::Paused);
        assert_eq!(all.spaces[0].paused_since, Some(7));
    }

    #[test]
    fn to_text_gives_each_space_a_line() {
        let state = tempfile::tempdir().unwrap();

        let text = all(&three_spaces(), state.path(), 9).unwrap().to_text();

        assert_eq!(
            text,
            "space sp1: up, drover in t1 working, 2 working, 0 waiting on you\n\
             space sp2: down, no drover, 0 working, 2 waiting on you"
        );
    }
}
