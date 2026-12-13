//! Work the engineer hands a run's worker outside a submission, as news of the run: a
//! follow-up that `heelr review follow-up --now` sends, or the findings that
//! `heelr review more` hands back. The command records it in the space's `inbox.jsonl`
//! before the worker is sent its line, so a record that can't be written leaves nothing
//! sent. The record is tentative until the line went: the command then records that it
//! went, and the watcher tells only work whose line went. A line that doesn't go takes the
//! record back. Once the line went, the command sets the drover's `heelr.verdict` label, as
//! `heelr review submit` does, so the watcher hears of it at once. The watcher makes the
//! run's news of it, tells the drover, and records that it did.

use serde::{Deserialize, Serialize};

use crate::drover_label::tell_drover;
use crate::error::Error;
use crate::hc::{Detail, Hc, RUN_LABEL, Role};
use crate::state::Space;

/// Work the engineer handed the worker of a run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Handed {
    /// The name the review goes by.
    pub worktree: String,
    /// The run whose worker was sent the work.
    pub run: String,
    pub work: Work,
    /// When the engineer handed it, in milliseconds since the Unix epoch. With the review's
    /// name, it tells one piece of work from another.
    pub at: u64,
    /// Where the work found the run's worker, when it was live.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reach: Option<Reach>,
}

/// Where work the engineer sent found the run's worker: its terminal, and how many turns
/// `hc` said it had ended. A later listing of the terminal that counts more turns, or of
/// another terminal for the run, says the worker's turn on the work has ended, so a watcher
/// that wasn't following then still knows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reach {
    /// The worker's terminal. Empty when the run had no live worker, so Heelr started one
    /// for the work, and every terminal for the run is another.
    pub address: String,
    pub turn: u64,
}

impl Reach {
    /// Where the live worker of `run` is among `live`, as [`crate::hc::live_terminals`]
    /// lists them. A run with no live worker gets one Heelr starts for the work, so its
    /// reach names no terminal, and the first turn that worker ends is the turn on the work.
    pub fn of(live: &[Detail], run: &str) -> Self {
        live.iter()
            .find(|terminal| terminal.has_role(&Role::Worker) && terminal.has_label(RUN_LABEL, run))
            .map_or_else(
                || Self {
                    address: String::new(),
                    turn: 0,
                },
                |worker| Self {
                    address: worker.address.clone(),
                    turn: worker.turn,
                },
            )
    }
}

/// Records that the watcher told the drover of work that found the worker of `run` at
/// `reach`, so a watcher that starts again knows where the work the run waits on found it.
/// Work taken back, or told as no news, records nothing, so it can't hide that work.
pub fn reached(space: &Space, run: &str, reach: &Reach) -> Result<(), Error> {
    space.inbox().append(&Record::Reached {
        run: run.to_string(),
        reach: reach.clone(),
    })
}

/// A line of `inbox.jsonl`, with only what [`reaches`] reads of it. A verdict told as news
/// of its run says so in the same field as work told is.
#[derive(Deserialize)]
struct Line {
    kind: String,
    run: Option<String>,
    reach: Option<Reach>,
    news_of: Option<String>,
}

/// Where the latest work the watcher told the drover of found each run's worker, as
/// [`reached`] recorded it. Work told as news of a run since ends the run's earlier reach,
/// so a reach that couldn't be written leaves the run with none. A watcher that starts
/// reads it, because the news log doesn't hold it.
pub fn reaches(space: &Space) -> Result<std::collections::BTreeMap<String, Reach>, Error> {
    let mut reaches = std::collections::BTreeMap::new();
    for line in space.inbox().read::<Line>()?.records {
        match line {
            Line {
                kind,
                run: Some(run),
                reach: Some(reach),
                ..
            } if kind == "reached" => {
                reaches.insert(run, reach);
            }
            Line {
                news_of: Some(run), ..
            } => {
                reaches.remove(&run);
            }
            Line { .. } => {}
        }
    }
    Ok(reaches)
}

/// What the engineer handed the worker.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "what", rename_all = "kebab-case")]
pub enum Work {
    /// A follow-up on the comment or the finding `on`.
    FollowUp { on: String },
    /// The findings of round `round` that waited for the engineer, by id.
    More { round: u32, findings: Vec<String> },
}

impl Handed {
    /// What the news of it says.
    pub fn detail(&self) -> String {
        match &self.work {
            Work::FollowUp { on } => format!("the engineer sent its worker a follow-up on {on}"),
            Work::More { round, findings } => format!(
                "the engineer handed {} of round {round} back to its worker, for one more round",
                findings.join(", ")
            ),
        }
    }
}

/// A line of `inbox.jsonl`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
enum Record {
    /// The engineer handed a worker work.
    Handed(Handed),
    /// The watcher made its news of the work, or found it had none to make, or the command
    /// took it back because its line didn't go.
    /// The work's line went to the worker, so the watcher can tell it.
    HandedSent { worktree: String, at: u64 },
    HandedTold {
        worktree: String,
        at: u64,
        /// The run the watcher told the work as news of, whose earlier reach it ends.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        news_of: Option<String>,
    },
    /// The watcher told the drover of work that found the run's worker at `reach`.
    Reached { run: String, reach: Reach },
    /// A line that says something else, such as a verdict.
    #[serde(other)]
    Other,
}

/// Records `handed`, tentatively: the watcher tells it only once [`sent`] says its line
/// went. The caller sends the worker its line next, and calls [`sent`] with whether it went.
pub(crate) fn keep(space: &Space, handed: &Handed) -> Result<(), Error> {
    space.inbox().append(&Record::Handed(handed.clone()))
}

/// Finishes what [`keep`] started. Work whose line went is the drover's to hear of, so it's
/// recorded as sent, and the drover in `space_id` is labelled. The watcher reads the inbox
/// at its next heartbeat anyway, so a label that can't be set fails nothing. Work whose
/// line didn't go is taken back, so the watcher makes no news of it.
pub(crate) fn sent(
    hc: &impl Hc,
    space: &Space,
    space_id: &str,
    handed: &Handed,
    went: bool,
) -> Result<(), Error> {
    if !went {
        return told(space, handed, false);
    }
    went_to_worker(space, handed)?;
    let what = match handed.work {
        Work::FollowUp { .. } => "follow-up",
        Work::More { .. } => "more",
    };
    let value = format!("{}:{what}:{}", handed.worktree, handed.at);
    let _ = tell_drover(hc, space_id, None, &value);
    Ok(())
}

/// Records that the line of `handed` went to its worker, so the watcher can tell it.
pub(crate) fn went_to_worker(space: &Space, handed: &Handed) -> Result<(), Error> {
    space.inbox().append(&Record::HandedSent {
        worktree: handed.worktree.clone(),
        at: handed.at,
    })
}

/// The work in the space whose line went and that the watcher hasn't made news of, the
/// earliest first. Work whose line is still on its way waits, so a send that then fails
/// makes no news.
pub fn untold(space: &Space) -> Result<Vec<Handed>, Error> {
    let mut kept: Vec<Handed> = Vec::new();
    let mut untold: Vec<Handed> = Vec::new();
    for record in space.inbox().read::<Record>()?.records {
        match record {
            Record::Handed(new) => kept.push(new),
            Record::HandedSent { worktree, at } => {
                if let Some(place) = kept
                    .iter()
                    .position(|kept| kept.worktree == worktree && kept.at == at)
                {
                    untold.push(kept.remove(place));
                }
            }
            Record::HandedTold { worktree, at, .. } => {
                kept.retain(|kept| kept.worktree != worktree || kept.at != at);
                untold.retain(|kept| kept.worktree != worktree || kept.at != at);
            }
            Record::Reached { .. } | Record::Other => {}
        }
    }
    Ok(untold)
}

/// Records that `handed` needs no more news, so it's news once. Work told as `news` of its
/// run ends the run's earlier reach, in the same line, so a reach that [`reached`] can't
/// write next leaves the run with none rather than a stale one.
pub(crate) fn told(space: &Space, handed: &Handed, news: bool) -> Result<(), Error> {
    space.inbox().append(&Record::HandedTold {
        worktree: handed.worktree.clone(),
        at: handed.at,
        news_of: news.then(|| handed.run.clone()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hc::fake::FakeHc;
    use crate::hc::{ROLE_LABEL, Role, SPACE_LABEL, VERDICT_LABEL};

    fn space() -> (tempfile::TempDir, Space) {
        let state = tempfile::tempdir().unwrap();
        let space = Space::new(state.path(), "sp1").unwrap();
        (state, space)
    }

    fn follow_up(at: u64) -> Handed {
        Handed {
            worktree: "fix-anchors".to_string(),
            run: "fix-anchors".to_string(),
            work: Work::FollowUp {
                on: "F3".to_string(),
            },
            at,
            reach: None,
        }
    }

    #[test]
    fn keep_writes_the_work_as_a_line_of_the_inbox_log() {
        let (_state, space) = space();

        keep(&space, &follow_up(9)).unwrap();

        let log = std::fs::read_to_string(space.inbox().path()).unwrap();
        assert_eq!(
            log.trim_end(),
            r#"{"kind":"handed","worktree":"fix-anchors","run":"fix-anchors","work":{"what":"follow-up","on":"F3"},"at":9}"#
        );
    }

    /// Keeps `handed` and records that its line went.
    fn kept_and_sent(space: &Space, handed: &Handed) {
        keep(space, handed).unwrap();
        went_to_worker(space, handed).unwrap();
    }

    #[test]
    fn untold_waits_for_the_line_of_work_still_on_its_way() {
        let (_state, space) = space();
        keep(&space, &follow_up(9)).unwrap();
        kept_and_sent(&space, &follow_up(10));

        let untold = untold(&space).unwrap();

        assert_eq!(untold, [follow_up(10)]);
    }

    #[test]
    fn untold_lists_work_until_it_was_told() {
        let (_state, space) = space();
        kept_and_sent(&space, &follow_up(9));
        kept_and_sent(&space, &follow_up(10));

        told(&space, &follow_up(9), false).unwrap();

        assert_eq!(untold(&space).unwrap(), [follow_up(10)]);
    }

    #[test]
    fn untold_passes_over_a_verdict_in_the_same_log() {
        let (_state, space) = space();
        let verdict = r#"{"kind":"decided","worktree":"w","submission":"S1","round":1,"run":"r","verdict":"approve","at":3}"#;
        std::fs::create_dir_all(space.dir()).unwrap();
        std::fs::write(space.inbox().path(), format!("{verdict}\n")).unwrap();
        kept_and_sent(&space, &follow_up(9));

        let untold = untold(&space).unwrap();

        assert_eq!(untold, [follow_up(9)]);
    }

    #[test]
    fn reaches_gives_where_the_latest_work_told_found_each_runs_worker() {
        let (_state, space) = space();
        let at = |address: &str, turn| Reach {
            address: address.to_string(),
            turn,
        };
        reached(&space, "fix-anchors", &at("t2", 1)).unwrap();
        reached(&space, "fix-anchors", &at("t2", 4)).unwrap();
        // Work kept with a reach, but taken back, says nothing of where the worker is.
        let taken_back = Handed {
            reach: Some(at("t2", 9)),
            ..follow_up(9)
        };
        keep(&space, &taken_back).unwrap();
        told(&space, &taken_back, false).unwrap();

        let reaches = reaches(&space).unwrap();

        assert_eq!(
            reaches.into_iter().collect::<Vec<_>>(),
            [("fix-anchors".to_string(), at("t2", 4))]
        );
    }

    #[test]
    fn reaches_ends_a_runs_reach_at_later_work_told_as_its_news() {
        let (_state, space) = space();
        let stale = Reach {
            address: "t2".to_string(),
            turn: 1,
        };
        reached(&space, "fix-anchors", &stale).unwrap();
        reached(&space, "other", &stale).unwrap();
        keep(&space, &follow_up(9)).unwrap();

        told(&space, &follow_up(9), true).unwrap();

        let runs: Vec<String> = reaches(&space).unwrap().into_keys().collect();
        assert_eq!(runs, ["other"]);
    }

    #[test]
    fn reach_of_finds_the_live_worker_of_the_run_or_names_no_terminal() {
        let live = [
            crate::hc::fake::terminal("t2", &[(ROLE_LABEL, "worker"), (RUN_LABEL, "other")]),
            Detail {
                turn: 3,
                ..crate::hc::fake::terminal(
                    "t3",
                    &[(ROLE_LABEL, "worker"), (RUN_LABEL, "fix-anchors")],
                )
            },
        ];

        let found = [Reach::of(&live, "fix-anchors"), Reach::of(&live, "gone")];

        assert_eq!(
            found,
            [
                Reach {
                    address: "t3".to_string(),
                    turn: 3
                },
                Reach {
                    address: String::new(),
                    turn: 0
                }
            ]
        );
    }

    /// An `hc` whose space `sp1` has a drover in `t1`.
    fn with_drover() -> FakeHc {
        let drover = crate::hc::fake::terminal(
            "t1",
            &[(SPACE_LABEL, "sp1"), (ROLE_LABEL, Role::Drover.as_str())],
        );
        FakeHc {
            terminals: vec![drover],
            ..FakeHc::default()
        }
    }

    #[test]
    fn sent_takes_back_work_whose_line_did_not_go_and_labels_no_drover() {
        let (_state, space) = space();
        let hc = with_drover();
        keep(&space, &follow_up(9)).unwrap();

        sent(&hc, &space, "sp1", &follow_up(9), false).unwrap();

        assert_eq!(untold(&space).unwrap(), []);
        assert_eq!(hc.labelled.borrow().len(), 0);
    }

    #[test]
    fn sent_labels_the_drover_for_work_whose_line_went() {
        let (_state, space) = space();
        let hc = with_drover();
        keep(&space, &follow_up(9)).unwrap();

        sent(&hc, &space, "sp1", &follow_up(9), true).unwrap();

        assert_eq!(untold(&space).unwrap(), [follow_up(9)]);
        assert_eq!(
            hc.labelled.borrow().as_slice(),
            [(
                "t1".to_string(),
                VERDICT_LABEL.to_string(),
                "fix-anchors:follow-up:9".to_string()
            )]
        );
    }

    #[test]
    fn detail_says_what_the_worker_was_handed() {
        let more = Handed {
            work: Work::More {
                round: 3,
                findings: vec!["F1".to_string(), "F2".to_string()],
            },
            ..follow_up(9)
        };

        let said = [follow_up(9).detail(), more.detail()];

        assert_eq!(
            said,
            [
                "the engineer sent its worker a follow-up on F3",
                "the engineer handed F1, F2 of round 3 back to its worker, for one more round"
            ]
        );
    }
}
