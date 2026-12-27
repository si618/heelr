//! A hand-back whose line a live worker's agent started no turn on. `hc send` waits 5
//! seconds for the turn, and an agent can be slower than that, so the watcher looks at the
//! worker again at each heartbeat for [`GRACE_MS`] before it says the findings weren't
//! taken. It never types the line again: the line might wait in the agent's prompt.

use std::fs;
use std::io;

use serde::{Deserialize, Serialize};

use crate::error::Error;
use crate::fixes::{HandedBack, NOT_STARTED, Reached, Undo};
use crate::hc::{AgentState, Detail, Hc, RUN_LABEL, Role, live_terminals, task_not_sent};
use crate::state::{Space, write_whole};

/// How long after the line the watcher waits for the worker to start a turn on it.
/// Heartbeats come every 15 seconds, so the news comes 30 to 45 seconds after the line.
pub(super) const GRACE_MS: u64 = 30_000;

/// The line a worker hasn't started a turn on, as `reviews/<worktree>.round-<n>.unstarted`
/// holds it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(super) struct Unstarted {
    pub run: String,
    /// The worker's terminal. Empty for a worker that Heelr was starting again.
    pub address: String,
    /// The findings the line names, by id.
    pub findings: Vec<String>,
    /// The worker's turn when the line was typed. A later turn means it took the line.
    pub turn: u64,
    /// When the line was typed, in milliseconds since the Unix epoch.
    pub at: u64,
}

impl Unstarted {
    /// Why the worker didn't take the findings.
    pub(super) fn why(&self) -> &'static str {
        if self.address.is_empty() {
            "the watcher ended as it started the worker again"
        } else {
            NOT_STARTED
        }
    }

    /// The line the watcher writes when the worker didn't take the findings.
    pub(super) fn not_taken(&self) -> String {
        let (run, ids) = (&self.run, self.findings.join(", "));
        if self.address.is_empty() {
            return format!("run `{run}` has no worker that took {ids}: {}", self.why());
        }
        format!(
            "run `{run}` in terminal {} started no turn on the line that handed {ids} back\n{}",
            self.address,
            task_not_sent(&self.address, Some(self.why()))
        )
    }
}

/// What came of a line a worker hadn't started a turn on.
#[derive(Debug, PartialEq, Eq)]
pub(super) enum Look {
    /// The grace hasn't passed, and the worker hasn't started a turn yet.
    Waiting,
    /// The worker works, or has ended a turn since the line.
    Taken(Unstarted),
    /// The grace passed with no turn, or the worker's terminal is gone.
    NotTaken(Unstarted),
}

/// Records that the worker didn't start a turn on the line that handed `back` to it, at
/// `at`, in place of what `was` holds. A line that still waited in the same terminal by then
/// keeps its time and turn, and gets the findings of this one as well.
pub(super) fn note(was: &Undo, back: &HandedBack, at: u64) -> anyhow::Result<()> {
    let waiting = was
        .before
        .as_ref()
        .and_then(|text| serde_json::from_str::<Unstarted>(text).ok())
        .filter(|waiting| waiting.address == back.address);
    let unstarted = match waiting {
        Some(mut waiting) => {
            for id in &back.findings {
                if !waiting.findings.contains(id) {
                    waiting.findings.push(id.clone());
                }
            }
            waiting
        }
        None => Unstarted {
            run: back.run.clone(),
            address: back.address.clone(),
            findings: back.findings.clone(),
            turn: back.turn,
            at,
        },
    };
    let text = serde_json::to_string(&unstarted).expect("a record should always serialise");
    Ok(write_whole(&was.path, &text)?)
}

/// Records, before findings `ids` of round `n` go to the worker of `run`, that they might not
/// reach it. The caller undoes it once it knows, so only a watcher that ends first leaves it.
pub(super) fn expect(
    hc: &impl Hc,
    space: &Space,
    space_id: &str,
    worktree: &str,
    n: u32,
    (run, ids): (String, Vec<String>),
    at: u64,
) -> anyhow::Result<Undo> {
    let worker = worker_of(hc, space_id, &run)?;
    let undo = Undo::of(space.unstarted(worktree, n));
    let going = HandedBack {
        run,
        findings: ids,
        reached: Reached::Live,
        line_sent: false,
        reason: None,
        turn: worker.as_ref().map_or(0, |worker| worker.turn),
        address: worker.map(|worker| worker.address).unwrap_or_default(),
    };
    note(&undo, &going, at)?;
    Ok(undo)
}

/// The live terminal in which an agent reports as the worker of `run`.
fn worker_of(hc: &impl Hc, space_id: &str, run: &str) -> anyhow::Result<Option<Detail>> {
    Ok(live_terminals(hc, space_id)?.into_iter().find(|terminal| {
        terminal.status.is_some()
            && terminal.has_role(&Role::Worker)
            && terminal.has_label(RUN_LABEL, run)
    }))
}

/// Looks at the worker that round `n` of the review of `worktree` handed findings to, when
/// it hadn't started a turn on the line. `None` when no such line waits. Once the worker
/// took it, or the grace passed, the record goes.
pub(super) fn look(
    hc: &impl Hc,
    space: &Space,
    space_id: &str,
    worktree: &str,
    n: u32,
    at: u64,
) -> anyhow::Result<Option<Look>> {
    let path = space.unstarted(worktree, n);
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(source) => return Err(Error::State { path, source }.into()),
    };
    // A record this can't read says nothing the watcher can act on.
    let Ok(unstarted) = serde_json::from_str::<Unstarted>(&text) else {
        let _ = fs::remove_file(&path);
        return Ok(None);
    };
    // A terminal `hc` no longer knows, or one whose program ended, took nothing.
    let live = if unstarted.address.is_empty() {
        worker_of(hc, space_id, &unstarted.run)?
    } else {
        hc.terminal(&unstarted.address).ok()
    };
    let live = live.filter(|detail| !detail.is_finished());
    let took = live.as_ref().is_some_and(|detail| {
        detail.turn > unstarted.turn
            || detail
                .status
                .as_ref()
                .is_some_and(|status| status.state == AgentState::Working)
    });
    let look = if took {
        Look::Taken(unstarted)
    } else if live.is_none() || at >= unstarted.at.saturating_add(GRACE_MS) {
        Look::NotTaken(unstarted)
    } else {
        return Ok(Some(Look::Waiting));
    };
    let _ = fs::remove_file(&path);
    Ok(Some(look))
}

#[cfg(test)]
mod tests {
    use std::assert_matches;

    use super::*;
    use crate::fixes::fixture::with_worker;
    use crate::reviewer::fixture::reviewed;

    #[test]
    fn look_finds_nothing_when_no_line_waits() {
        let (_state, _repo, space) = reviewed();

        let look = look(&with_worker(), &space, "sp1", "work", 1, 5).unwrap();

        assert_eq!(look, None);
    }

    #[test]
    fn look_drops_a_record_it_cannot_read() {
        let (_state, _repo, space) = reviewed();
        write_whole(&space.unstarted("work", 1), "not json").unwrap();

        let look = look(&with_worker(), &space, "sp1", "work", 1, 5).unwrap();

        assert_eq!(look, None);
        assert!(!space.unstarted("work", 1).exists());
    }

    /// What the record of round 1 holds.
    fn was(space: &Space) -> Undo {
        Undo::of(space.unstarted("work", 1))
    }

    /// Findings `ids` handed back to the worker in `t3`, whose turn was `turn` when the
    /// line was typed.
    fn handed(ids: &[&str], turn: u64) -> HandedBack {
        HandedBack {
            run: "fix-anchors".to_string(),
            address: "t3".to_string(),
            findings: ids.iter().map(ToString::to_string).collect(),
            reached: crate::fixes::Reached::Live,
            line_sent: false,
            reason: None,
            turn,
        }
    }

    #[test]
    fn note_keeps_the_turn_the_worker_had_before_its_line() {
        let (_state, _repo, space) = reviewed();
        // The worker started and ended a turn between `hc send` and the note.
        let mut hc = with_worker();
        hc.terminals[1].turn = 2;

        note(&was(&space), &handed(&["F1"], 1), 7).unwrap();
        let look = look(&hc, &space, "sp1", "work", 1, 7 + GRACE_MS).unwrap();

        assert_matches!(look, Some(Look::Taken(_)));
    }

    #[test]
    fn note_replaces_what_was_expected_and_keeps_a_line_that_waited_before_it() {
        let replaced = |waits: bool| {
            let (_state, _repo, space) = reviewed();
            if waits {
                note(&was(&space), &handed(&["F1"], 1), 7).unwrap();
            }
            let going = ("fix-anchors".to_string(), vec!["F2".to_string()]);
            let expected = expect(&with_worker(), &space, "sp1", "work", 1, going, 20).unwrap();
            note(&expected, &handed(&["F2"], 3), 25).unwrap();
            let text = fs::read_to_string(space.unstarted("work", 1)).unwrap();
            let left: Unstarted = serde_json::from_str(&text).unwrap();
            (left.address, left.turn, left.at, left.findings.join(" "))
        };

        let records = [false, true].map(replaced);

        let t3 = || "t3".to_string();
        assert_eq!(records[0], (t3(), 3, 25, "F2".to_string()));
        assert_eq!(records[1], (t3(), 1, 7, "F1 F2".to_string()));
    }

    #[test]
    fn note_adds_a_later_line_to_the_one_that_waits() {
        let (_state, _repo, space) = reviewed();
        let hc = with_worker();
        note(&was(&space), &handed(&["F1"], 1), 7).unwrap();

        note(&was(&space), &handed(&["F2"], 1), 20).unwrap();
        let look = look(&hc, &space, "sp1", "work", 1, 7 + GRACE_MS).unwrap();

        let expected = Unstarted {
            run: "fix-anchors".to_string(),
            address: "t3".to_string(),
            findings: vec!["F1".to_string(), "F2".to_string()],
            turn: 1,
            at: 7,
        };
        assert_eq!(look, Some(Look::NotTaken(expected)));
    }

    #[test]
    fn note_replaces_a_line_that_waits_in_another_terminal() {
        let (_state, _repo, space) = reviewed();
        let hc = with_worker();
        let elsewhere = HandedBack {
            address: "t2".to_string(),
            ..handed(&["F1"], 4)
        };
        note(&was(&space), &elsewhere, 7).unwrap();

        note(&was(&space), &handed(&["F2"], 1), 20).unwrap();
        let look = look(&hc, &space, "sp1", "work", 1, 20 + GRACE_MS).unwrap();

        let expected = Unstarted {
            run: "fix-anchors".to_string(),
            address: "t3".to_string(),
            findings: vec!["F2".to_string()],
            turn: 1,
            at: 20,
        };
        assert_eq!(look, Some(Look::NotTaken(expected)));
    }

    #[test]
    fn note_records_the_workers_turn_and_look_reads_it_back() {
        let (_state, _repo, space) = reviewed();
        let hc = with_worker();

        note(&was(&space), &handed(&["F1"], 1), 7).unwrap();
        let look = look(&hc, &space, "sp1", "work", 1, 7 + GRACE_MS).unwrap();

        let expected = Unstarted {
            run: "fix-anchors".to_string(),
            address: "t3".to_string(),
            findings: vec!["F1".to_string()],
            turn: 1,
            at: 7,
        };
        assert_eq!(look, Some(Look::NotTaken(expected)));
    }
}
