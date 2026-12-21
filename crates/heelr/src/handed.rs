//! Work the engineer hands a run's worker outside a submission, as news of the run: a
//! follow-up that `heelr review follow-up --now` sends, or the findings that
//! `heelr review more` hands back. The command records it in the space's `inbox.jsonl`
//! before the worker is sent its line, so a record that can't be written leaves nothing
//! sent. Once it knows the line's outcome, it records that the line went, or takes the
//! record back. It holds the space's handing lock from the record until then. The watcher
//! tries that lock briefly before it reads the work, and while a command holds it, leaves
//! the work for the drover's label or its next heartbeat. So work it reads with no outcome
//! is work whose command ended without one: it was stopped, or its last write failed. The
//! watcher makes no news of it, because nothing shows whether its line went. A line that
//! went still makes news when the worker's turn on it changes the work. Once the line
//! went, the command releases the lock and sets the drover's `heelr.verdict` label, as
//! `heelr review submit` does, so the watcher hears of it at once. The watcher makes the
//! run's news of it, tells the drover, and records that it did.

use std::fs::{File, TryLockError};
use std::time::{Duration, Instant};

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
///
/// # Errors
///
/// Returns [`Error::State`] when the space's `inbox.jsonl` can't be written.
pub fn reached(space: &Space, run: &str, reach: &Reach) -> anyhow::Result<()> {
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
///
/// # Errors
///
/// Returns [`Error::State`] when the space's `inbox.jsonl` can't be read.
pub fn reaches(space: &Space) -> anyhow::Result<std::collections::BTreeMap<String, Reach>> {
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
    /// The work's line went to the worker.
    HandedSent { worktree: String, at: u64 },
    /// The watcher made its news of the work, or found it had none to make, or the command
    /// took it back because its line didn't go.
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

/// Records `handed` for the watcher. The caller takes [`handing`] before this, sends the
/// worker its line, and calls [`sent`] with whether it went and the lock.
pub(crate) fn keep(space: &Space, handed: &Handed) -> anyhow::Result<()> {
    space.inbox().append(&Record::Handed(handed.clone()))
}

/// Finishes what [`keep`] started, and releases `handing` once the outcome is recorded.
/// Work whose line didn't go is taken back, so the watcher makes no news of it. Work whose
/// line went is recorded as sent, and a write that fails is ignored, because the line
/// already went. The drover in `space_id` is then labelled, after the lock is released, so
/// the watcher that wakes for the label can read the work. The watcher reads the inbox at
/// its next heartbeat anyway, so a label that can't be set fails nothing.
pub(crate) fn sent(
    hc: &impl Hc,
    space: &Space,
    space_id: &str,
    handed: &Handed,
    went: bool,
    handing: File,
) -> anyhow::Result<()> {
    if !went {
        return told(space, handed, false);
    }
    // The line went, so the command doesn't fail now, which would lead the engineer to
    // send it again. Work left with no outcome is no news, and the worker's turn on it still
    // makes news when it changes the work.
    let _ = space.inbox().append(&Record::HandedSent {
        worktree: handed.worktree.clone(),
        at: handed.at,
    });
    drop(handing);
    let what = match handed.work {
        Work::FollowUp { .. } => "follow-up",
        Work::More { .. } => "more",
    };
    let value = format!("{}:{what}:{}", handed.worktree, handed.at);
    let _ = tell_drover(hc, space_id, None, &value);
    Ok(())
}

/// The space's handing lock, held while a command hands a worker work, until the returned
/// file is dropped. It waits while another command holds it, and creates the space's
/// folder when it has none.
pub(crate) fn handing(space: &Space) -> anyhow::Result<File> {
    let file = handing_file(space)?;
    file.lock()
        .map_err(|source| handing_failed(space, source))?;
    Ok(file)
}

fn handing_file(space: &Space) -> anyhow::Result<File> {
    std::fs::create_dir_all(space.dir()).map_err(|source| handing_failed(space, source))?;
    Ok(File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(space.handing_lock())
        .map_err(|source| handing_failed(space, source))?)
}

fn handing_failed(space: &Space, source: std::io::Error) -> Error {
    Error::State {
        path: space.handing_lock(),
        source,
    }
}

/// Work the watcher hasn't made news of.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Untold {
    pub handed: Handed,
    /// Whether its command recorded that its line went. `false` when the command recorded
    /// no outcome: it was stopped before it knew, or the line went and that record couldn't
    /// be written. The watcher takes such work back as no news, and doesn't ask the worker.
    pub went: bool,
}

/// How long [`untold`] tries for the handing lock. A process another one starts holds a
/// copy of its open files, and so its locks, until the program it runs starts, which takes
/// far less. A command that sends a worker its line holds the lock for as long as `hc`
/// takes to start the worker, up to a minute or more.
const HANDING_TRIED: Duration = Duration::from_millis(250);

/// The work in the space that the watcher hasn't made news of, the earliest first. `None`
/// while a command holds [`handing`], because the outcome of the work it's handing isn't
/// known yet. The watcher doesn't wait for it: the command labels the drover once it
/// knows, and the watcher reads again then, or at its next heartbeat.
///
/// # Errors
///
/// Returns [`Error::State`] when the handing lock can't be opened or taken, or the space's
/// `inbox.jsonl` can't be read.
pub fn untold(space: &Space) -> anyhow::Result<Option<Vec<Untold>>> {
    let lock = handing_file(space)?;
    let tried = Instant::now();
    loop {
        match lock.try_lock_shared() {
            Ok(()) => break,
            Err(TryLockError::WouldBlock) if tried.elapsed() < HANDING_TRIED => {
                std::thread::sleep(Duration::from_millis(5));
            }
            Err(TryLockError::WouldBlock) => return Ok(None),
            Err(TryLockError::Error(source)) => return Err(handing_failed(space, source).into()),
        }
    }
    let records = space.inbox().read::<Record>()?.records;
    drop(lock);
    let mut untold: Vec<Untold> = Vec::new();
    let named = |kept: &Untold, worktree: &str, at: u64| {
        kept.handed.worktree == worktree && kept.handed.at == at
    };
    for record in records {
        match record {
            Record::Handed(handed) => untold.push(Untold {
                handed,
                went: false,
            }),
            Record::HandedSent { worktree, at } => {
                for kept in &mut untold {
                    if named(kept, &worktree, at) {
                        kept.went = true;
                    }
                }
            }
            Record::HandedTold { worktree, at, .. } => {
                untold.retain(|kept| !named(kept, &worktree, at));
            }
            Record::Reached { .. } | Record::Other => {}
        }
    }
    Ok(Some(untold))
}

/// The untold work whose command recorded that its line went.
#[cfg(test)]
pub(crate) fn went(space: &Space) -> Vec<Handed> {
    untold(space)
        .unwrap()
        .unwrap()
        .into_iter()
        .filter(|untold| untold.went)
        .map(|untold| untold.handed)
        .collect()
}

/// Records that `handed` needs no more news, so it's news once. Work told as `news` of its
/// run ends the run's earlier reach, in the same line, so a reach that [`reached`] can't
/// write next leaves the run with none rather than a stale one.
pub(crate) fn told(space: &Space, handed: &Handed, news: bool) -> anyhow::Result<()> {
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

    /// The untold work, whatever its outcome.
    fn listed(space: &Space) -> Vec<Handed> {
        untold(space)
            .unwrap()
            .unwrap()
            .into_iter()
            .map(|untold| untold.handed)
            .collect()
    }

    #[test]
    fn untold_says_which_work_its_command_said_went() {
        let (_state, space) = space();
        keep(&space, &follow_up(9)).unwrap();
        keep(&space, &follow_up(10)).unwrap();

        sent(
            &FakeHc::default(),
            &space,
            "sp1",
            &follow_up(10),
            true,
            handing(&space).unwrap(),
        )
        .unwrap();

        let went: Vec<(u64, bool)> = untold(&space)
            .unwrap()
            .unwrap()
            .into_iter()
            .map(|untold| (untold.handed.at, untold.went))
            .collect();
        assert_eq!(went, [(9, false), (10, true)]);
    }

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

    #[test]
    fn untold_leaves_work_for_later_while_a_command_hands_it() {
        let (_state, space) = space();
        keep(&space, &follow_up(9)).unwrap();
        let held = handing(&space).unwrap();
        let started = Instant::now();

        let untold = untold(&space).unwrap();

        let waited = started.elapsed();
        drop(held);
        assert_eq!(untold, None);
        assert!(
            waited < Duration::from_secs(2),
            "waited {waited:?} for the command"
        );
    }

    #[test]
    fn sent_fails_nothing_when_the_line_went_and_its_record_cannot_be_written() {
        let (_state, space) = space();
        let hc = with_drover();
        // A folder where the log should be can't be appended to.
        std::fs::create_dir_all(space.inbox().path()).unwrap();

        let sent = sent(
            &hc,
            &space,
            "sp1",
            &follow_up(9),
            true,
            handing(&space).unwrap(),
        );

        assert_eq!(
            sent.ok(),
            Some(()),
            "the line went, so the command doesn't fail"
        );
        assert_eq!(hc.labelled.borrow().len(), 1);
    }

    #[test]
    fn untold_lists_work_until_it_was_told() {
        let (_state, space) = space();
        keep(&space, &follow_up(9)).unwrap();
        keep(&space, &follow_up(10)).unwrap();

        told(&space, &follow_up(9), false).unwrap();

        assert_eq!(listed(&space), [follow_up(10)]);
    }

    #[test]
    fn untold_passes_over_a_verdict_in_the_same_log() {
        let (_state, space) = space();
        let verdict = r#"{"kind":"decided","worktree":"w","submission":"S1","round":1,"run":"r","verdict":"approve","at":3}"#;
        std::fs::create_dir_all(space.dir()).unwrap();
        std::fs::write(space.inbox().path(), format!("{verdict}\n")).unwrap();
        keep(&space, &follow_up(9)).unwrap();

        let untold = listed(&space);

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

        sent(
            &hc,
            &space,
            "sp1",
            &follow_up(9),
            false,
            handing(&space).unwrap(),
        )
        .unwrap();

        assert_eq!(listed(&space), []);
        assert_eq!(hc.labelled.borrow().len(), 0);
    }

    #[test]
    fn sent_labels_the_drover_for_work_whose_line_went() {
        let (_state, space) = space();
        let hc = with_drover();
        keep(&space, &follow_up(9)).unwrap();

        sent(
            &hc,
            &space,
            "sp1",
            &follow_up(9),
            true,
            handing(&space).unwrap(),
        )
        .unwrap();

        assert_eq!(listed(&space), [follow_up(9)]);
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
