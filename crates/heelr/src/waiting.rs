//! A round the engineer submitted while its run's worker was blocked. `hc` refuses to type
//! into a blocked program, so `heelr review send` records the submission in the space's
//! `inbox.jsonl` and sends nothing. The space's watcher sends the worker its line once the
//! worker isn't blocked, and records that it went.

use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::clock::Clock;
use crate::error::Error;
use crate::findings::Entry;
use crate::fixes::{self, Parcel, Sent};
use crate::hc::{AgentState, Detail, Hc, RUN_LABEL, Role, live_terminals, task_not_sent};
use crate::review;
use crate::state::Space;
use crate::submit::started_again;

/// A submission that waits for its run's worker.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Waiting {
    /// The name the review goes by.
    pub worktree: String,
    /// The worktree's top folder, which finds the review's rounds.
    pub root: PathBuf,
    /// The submission's id, such as `S1`.
    pub submission: String,
    /// The round the verdict is on.
    pub round: u32,
    /// The run whose worker was blocked.
    pub run: String,
    /// The line the worker is sent.
    pub pointer: String,
    /// When the engineer submitted it, in milliseconds since the Unix epoch.
    pub at: u64,
}

/// A line of `inbox.jsonl`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
enum Record {
    /// A submission started to wait.
    Waiting(Waiting),
    /// The watcher sent a submission that waited.
    Sent {
        worktree: String,
        submission: String,
        at: u64,
        /// The worker it went to, and whether its line reached it. A log written before
        /// the watcher recorded them has none.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        to: Option<Sent>,
    },
    /// `heelr run done` ended the run a submission waited for, so it waits no longer.
    Ended {
        worktree: String,
        submission: String,
        run: String,
        at: u64,
    },
    /// A line that says something else, such as a verdict the watcher makes news of.
    #[serde(other)]
    Other,
}

/// Records that a submission waits for its run's worker.
pub(crate) fn keep(space: &Space, waiting: &Waiting) -> anyhow::Result<()> {
    space.inbox().append(&Record::Waiting(waiting.clone()))
}

/// The submissions in the space that still wait for a worker, the earliest first. One
/// that was sent, or whose run `heelr run done` ended, waits no longer.
///
/// # Errors
///
/// Returns [`Error::State`] when the space's inbox log can't be read.
pub fn waiting(space: &Space) -> anyhow::Result<Vec<Waiting>> {
    let mut waiting: Vec<Waiting> = Vec::new();
    for record in space.inbox().read::<Record>()?.records {
        match record {
            Record::Waiting(new) => waiting.push(new),
            Record::Sent {
                worktree,
                submission,
                ..
            }
            | Record::Ended {
                worktree,
                submission,
                ..
            } => waiting.retain(|kept| kept.worktree != worktree || kept.submission != submission),
            Record::Other => {}
        }
    }
    Ok(waiting)
}

/// Records that each submission waiting for the worker of `run` waits no longer, because
/// `heelr run done` ended the run at `at`. A new run that takes the name doesn't get them.
/// Returns their ids.
pub(crate) fn end(space: &Space, run: &str, at: u64) -> anyhow::Result<Vec<String>> {
    let mut ended = Vec::new();
    for kept in waiting(space)? {
        if kept.run != run {
            continue;
        }
        space.inbox().append(&Record::Ended {
            worktree: kept.worktree,
            submission: kept.submission.clone(),
            run: kept.run,
            at,
        })?;
        ended.push(kept.submission);
    }
    Ok(ended)
}

/// What became of a submission that waited for a blocked worker, and waits no longer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Waited {
    /// The submission's id, such as `S1`.
    pub submission: String,
    /// The worker the watcher sent it to, and whether its line reached it. `None` when
    /// its run ended first, and in a log written before the watcher recorded the worker.
    pub sent: Option<Sent>,
    /// The run that `heelr run done` ended while the submission waited, so nobody was
    /// sent it.
    pub ended: Option<String>,
}

/// What became of each submission of the review of `worktree` that waited for a worker
/// and waits no longer, the earliest first.
///
/// # Errors
///
/// Returns [`Error::State`] when the space's inbox log can't be read.
pub fn waited(space: &Space, worktree: &str) -> anyhow::Result<Vec<Waited>> {
    // A new review under the same name counts its submissions from S1 again, so a
    // submission that starts to wait forgets what became of an earlier one with its id.
    let mut waited: Vec<Waited> = Vec::new();
    for record in space.inbox().read::<Record>()?.records {
        match record {
            Record::Waiting(new) if new.worktree == worktree => {
                waited.retain(|each| each.submission != new.submission);
            }
            Record::Sent {
                worktree: of,
                submission,
                to,
                ..
            } if of == worktree => waited.push(Waited {
                submission,
                sent: to,
                ended: None,
            }),
            Record::Ended {
                worktree: of,
                submission,
                run,
                ..
            } if of == worktree => waited.push(Waited {
                submission,
                sent: None,
                ended: Some(run),
            }),
            _ => {}
        }
    }
    Ok(waited)
}

/// `entries`, the threads log of the review of `worktree`, with each submission that waited for a
/// blocked worker at the time it went. One that still waits is after everything.
pub(crate) fn as_sent(
    space: &Space,
    worktree: &str,
    mut entries: Vec<Entry>,
) -> anyhow::Result<Vec<Entry>> {
    let mut went = BTreeMap::new();
    for record in space.inbox().read::<Record>()?.records {
        match record {
            Record::Waiting(new) if new.worktree == worktree => {
                went.insert(new.submission, (new.at, u64::MAX));
            }
            Record::Sent {
                worktree: of,
                submission,
                at,
                ..
            } if of == worktree => {
                went.entry(submission).and_modify(|(_, went)| *went = at);
            }
            // Nobody was sent it, so any later delivery ends it, as for one with no worker.
            Record::Ended {
                worktree: of,
                submission,
                ..
            } if of == worktree => {
                went.remove(&submission);
            }
            _ => {}
        }
    }
    for entry in &mut entries {
        // A new review under the same name uses the ids again, so the time has to match too.
        if let Entry::Submission(sent) = entry
            && let Some((made, went)) = went.get(&sent.id)
            && *made == sent.at
        {
            sent.at = *went;
        }
    }
    Ok(entries)
}

/// The submissions of the review of `worktree` that still wait for a worker.
///
/// # Errors
///
/// Returns [`Error::State`] when the space's inbox log can't be read.
pub fn of_worktree(space: &Space, worktree: &str) -> anyhow::Result<Vec<Waiting>> {
    let mut waiting = waiting(space)?;
    waiting.retain(|kept| kept.worktree == worktree);
    Ok(waiting)
}

/// The live worker of `run` among `live`, when it reports `blocked`.
pub(crate) fn blocked<'a>(live: &'a [Detail], run: &str) -> Option<&'a Detail> {
    live.iter().find(|terminal| {
        terminal.has_role(&Role::Worker)
            && terminal.has_label(RUN_LABEL, run)
            && terminal
                .status
                .as_ref()
                .is_some_and(|reported| reported.state == AgentState::Blocked)
    })
}

/// What the watcher did about one submission that waited.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Tried {
    /// Names the submission, so the watcher says the same trouble once.
    pub key: String,
    /// The line that says the submission went, or the trouble that kept it.
    pub line: Result<String, String>,
}

/// Sends each submission that waits in the space to its run's worker, unless the worker is
/// still blocked or still starting. A worker that has stopped is started again, as
/// `heelr review send` starts one. A submission that went is recorded, so it goes once.
/// One that didn't go still waits, and the next call tries again. One whose run
/// `heelr run done` ended is recorded as ended, and goes nowhere.
pub(crate) fn deliver(
    hc: &impl Hc,
    space: &Space,
    space_id: &str,
    clock: impl Clock,
) -> anyhow::Result<Vec<Tried>> {
    let waiting = waiting(space)?;
    if waiting.is_empty() {
        return Ok(Vec::new());
    }
    let live = live_terminals(hc, space_id)?;
    let mut tried = Vec::new();
    for kept in waiting {
        // A submission kept after `heelr run done` ended its run, which its `end` missed,
        // ends here instead, so nothing starts the run's worker again to take it.
        if crate::run::done_at(space, &kept.run)?.is_some() {
            space.inbox().append(&Record::Ended {
                worktree: kept.worktree,
                submission: kept.submission,
                run: kept.run,
                at: clock.now(),
            })?;
            continue;
        }
        if blocked(&live, &kept.run).is_some() {
            continue;
        }
        let id = &kept.submission;
        let line = match send(hc, space, space_id, &kept, &clock) {
            Ok((sent, at)) => {
                space.inbox().append(&Record::Sent {
                    worktree: kept.worktree.clone(),
                    submission: id.clone(),
                    at,
                    to: Some(sent.clone()),
                })?;
                let mut line = format!(
                    "sent submission {id}, which waited while run `{}` was blocked, to terminal {}{}",
                    sent.run,
                    sent.address,
                    started_again(sent.reached)
                );
                if !sent.line_sent {
                    line.push('\n');
                    line.push_str(&task_not_sent(&sent.address, sent.reason.as_deref()));
                }
                Ok(line)
            }
            Err(Error::WorkerStarting { .. }) => continue,
            Err(Error::WorkerLeft { run, address }) => Err(format!(
                "the agent of run `{run}` left terminal {address} for a shell: unless an agent reports there first, Heelr ends that terminal at the next heartbeat and starts the worker again to take submission {id}"
            )),
            Err(error) => Err(format!(
                "couldn't send submission {id} to run `{}` yet: {error:#}",
                kept.run
            )),
        };
        tried.push(Tried {
            key: format!("{} {id}", kept.worktree),
            line,
        });
    }
    Ok(tried)
}

/// Sends the worker of the run that `kept` waits for the file `heelr review send` wrote, and says
/// when, as `clock` gave it just before the line.
fn send(
    hc: &impl Hc,
    space: &Space,
    space_id: &str,
    kept: &Waiting,
    clock: &impl Clock,
) -> Result<(Sent, u64), Error> {
    let rounds = review::rounds(space, &kept.worktree, &kept.root)?;
    let round = rounds
        .iter()
        .find(|round| round.n == kept.round)
        .ok_or_else(|| Error::NoRound {
            worktree: kept.worktree.clone(),
            round: kept.round,
        })?;
    let path = space.submission(&kept.worktree, &kept.submission);
    let text = fs::read_to_string(&path).map_err(|source| Error::State {
        path: path.clone(),
        source,
    })?;
    let parcel = Parcel {
        path: &path,
        text: &text,
        pointer: &kept.pointer,
    };
    // Each send lists the space again, because one before it might have started a worker.
    let live = live_terminals(hc, space_id)?;
    let at = clock.now();
    fixes::send(
        hc,
        space,
        space_id,
        live,
        &kept.worktree,
        round,
        kept.run.clone(),
        &parcel,
    )
    .map(|sent| (sent, at))
}

#[cfg(test)]
pub(crate) mod fixture;

#[cfg(test)]
mod tests {
    use tempfile::TempDir;

    use super::fixture::*;
    use super::*;
    use crate::fixes::fixture::{stopped, with_worker, without_worker, worker};
    use crate::hc::fake::reported;
    use crate::reviewer::fixture::{name_of, shell};

    fn ids(space: &Space) -> Vec<String> {
        waiting(space)
            .unwrap()
            .into_iter()
            .map(|kept| kept.submission)
            .collect()
    }

    #[test]
    fn waiting_lists_a_submission_until_it_was_sent() {
        let state = TempDir::new().unwrap();
        let space = Space::own(state.path(), "sp1").unwrap();
        let kept = |worktree: &str, submission: &str| Waiting {
            worktree: worktree.to_string(),
            root: PathBuf::from("work"),
            submission: submission.to_string(),
            round: 1,
            run: "fix-anchors".to_string(),
            pointer: "read it".to_string(),
            at: 9,
        };
        keep(&space, &kept("heelr", "S1")).unwrap();
        keep(&space, &kept("heelr", "S2")).unwrap();
        keep(&space, &kept("herdr", "S1")).unwrap();

        let sent = Record::Sent {
            worktree: "heelr".to_string(),
            submission: "S1".to_string(),
            at: 10,
            to: None,
        };
        space.inbox().append(&sent).unwrap();

        let log = fs::read_to_string(space.inbox().path()).unwrap();
        assert_eq!(
            log.lines().next(),
            Some(
                r#"{"kind":"waiting","worktree":"heelr","root":"work","submission":"S1","round":1,"run":"fix-anchors","pointer":"read it","at":9}"#
            )
        );
        assert_eq!(
            log.lines().last(),
            Some(r#"{"kind":"sent","worktree":"heelr","submission":"S1","at":10}"#)
        );
        assert_eq!(
            waiting(&space).unwrap(),
            [kept("heelr", "S2"), kept("herdr", "S1")]
        );
        assert_eq!(of_worktree(&space, "herdr").unwrap(), [kept("herdr", "S1")]);
    }

    /// The time [`as_sent`] gives submission `S1`, made at `made`, after `records`.
    fn sent_at(made: u64, records: &[&str]) -> u64 {
        let state = tempfile::tempdir().unwrap();
        let space = Space::new(state.path(), "sp1").unwrap();
        fs::create_dir_all(space.dir()).unwrap();
        fs::write(space.inbox().path(), records.join("\n") + "\n").unwrap();
        let line = format!(
            r#"{{"record":"submission","id":"S1","round":1,"at":{made},"verdict":"request-changes","comments":[]}}"#
        );
        let entries = vec![serde_json::from_str(&line).unwrap()];

        match &as_sent(&space, "heelr", entries).unwrap()[..] {
            [Entry::Submission(sent)] => sent.at,
            other => panic!("{other:?}"),
        }
    }

    const WAITS_AT_9: &str = r#"{"kind":"waiting","worktree":"heelr","root":"work","submission":"S1","round":1,"run":"fix-anchors","pointer":"read it","at":9}"#;
    const SENT_AT_12: &str = r#"{"kind":"sent","worktree":"heelr","submission":"S1","at":12}"#;

    #[test]
    fn as_sent_gives_a_submission_that_waited_the_time_it_went() {
        assert_eq!(sent_at(9, &[WAITS_AT_9]), u64::MAX);
        assert_eq!(sent_at(9, &[WAITS_AT_9, SENT_AT_12]), 12);
    }

    #[test]
    fn as_sent_leaves_a_submission_whose_id_an_earlier_review_used() {
        assert_eq!(sent_at(600, &[WAITS_AT_9, SENT_AT_12]), 600);
    }

    #[test]
    fn as_sent_gives_a_submission_whose_run_ended_the_time_it_was_made() {
        let ended =
            r#"{"kind":"ended","worktree":"heelr","submission":"S1","run":"fix-anchors","at":12}"#;

        assert_eq!(sent_at(9, &[WAITS_AT_9, ended]), 9);
    }

    #[test]
    fn blocked_finds_only_the_runs_own_worker_while_it_reports_blocked() {
        let block = |mut terminal: Detail| {
            terminal.status = Some(reported("blocked"));
            terminal
        };
        let mut reviewer = block(worker("t4", "fix-anchors"));
        reviewer
            .labels
            .insert(crate::hc::ROLE_LABEL.to_string(), "reviewer".to_string());
        let live = [
            reviewer,
            block(worker("t5", "add-tests")),
            worker("t6", "fix-docs"),
            stopped("t7", "fix-shell"),
            block(worker("t8", "fix-anchors")),
        ];

        let found = |run: &str| blocked(&live, run).map(|terminal| terminal.address.as_str());

        assert_eq!(found("fix-anchors"), Some("t8"));
        assert_eq!(found("add-tests"), Some("t5"));
        assert_eq!(found("fix-docs"), None);
        assert_eq!(found("fix-shell"), None);
    }

    #[test]
    fn deliver_leaves_a_submission_whose_worker_is_still_blocked() {
        let (_state, _repo, space) = kept();
        let hc = with_blocked_worker();

        let tried = deliver(&hc, &space, "sp1", 12).unwrap();

        assert_eq!(tried, []);
        assert_eq!(*hc.sent.borrow(), []);
        assert_eq!(ids(&space), ["S1"]);
    }

    #[test]
    fn deliver_sends_a_worker_that_is_no_longer_blocked_its_line_once() {
        let (_state, repo, space) = kept();
        let hc = with_worker();

        let first = deliver(&hc, &space, "sp1", 12).unwrap();
        let second = deliver(&hc, &space, "sp1", 13).unwrap();

        assert_eq!(
            first,
            [Tried {
                key: format!("{} S1", name_of(&repo)),
                line: Ok(
                    "sent submission S1, which waited while run `fix-anchors` was blocked, to terminal t3"
                        .to_string()
                ),
            }]
        );
        assert_eq!(second, []);
        assert_eq!(*hc.sent.borrow(), [("t3".to_string(), pointer(&repo))]);
        assert_eq!(ids(&space), Vec::<String>::new());
        let file = fs::read_to_string(space.submission(&name_of(&repo), "S1")).unwrap();
        assert!(file.contains("### C1: `work.txt:2`"), "{file}");
    }

    #[test]
    fn deliver_asks_the_time_as_the_line_goes() {
        let (_state, _repo, space) = kept();
        let hc = with_worker();

        // The time is how often the space was listed, which each send does before its line.
        deliver(&hc, &space, "sp1", || u64::from(hc.listings.get())).unwrap();

        let log = fs::read_to_string(space.inbox().path()).unwrap();
        assert!(log.contains(r#""kind":"sent""#), "{log}");
        assert!(log.lines().last().unwrap().contains(r#""at":2"#), "{log}");
    }

    #[test]
    fn end_stops_a_runs_submissions_waiting_and_deliver_starts_no_worker_for_them() {
        let (_state, repo, space) = kept();
        let hc = without_worker();

        let ended = end(&space, "fix-anchors", 11).unwrap();
        let tried = deliver(&hc, &space, "sp1", 12).unwrap();

        assert_eq!(ended, ["S1"]);
        assert_eq!(tried, []);
        assert_eq!(
            hc.launched.borrow().len(),
            0,
            "a run that's done started again"
        );
        assert_eq!(ids(&space), Vec::<String>::new());
        assert!(of_worktree(&space, &name_of(&repo)).unwrap().is_empty());
    }

    #[test]
    fn deliver_ends_a_submission_kept_after_its_run_was_done_and_starts_no_worker() {
        let (_state, _repo, space) = kept();
        let hc = without_worker();
        // `heelr run done` ran before the submission was kept, so its `end` missed it.
        space
            .news()
            .append(&crate::watch::News {
                at: 8,
                kind: crate::watch::Kind::Done,
                run: "fix-anchors".to_string(),
                address: "t3".to_string(),
                detail: None,
            })
            .unwrap();

        let tried = deliver(&hc, &space, "sp1", 12).unwrap();

        assert_eq!(tried, []);
        assert_eq!(
            hc.launched.borrow().len(),
            0,
            "a run that's done started again"
        );
        assert_eq!(hc.sent.borrow().len(), 0);
        assert_eq!(ids(&space), Vec::<String>::new());
    }

    #[test]
    fn a_new_run_that_takes_a_done_runs_name_gets_none_of_its_submissions() {
        let (_state, _repo, space) = kept();
        end(&space, "fix-anchors", 11).unwrap();
        // `heelr run start` records progress for the new run, after the old one's `done`.
        crate::fixes::fixture::deliver(&space, "fix-anchors", std::path::Path::new("/new"), 12);

        assert_eq!(ids(&space), Vec::<String>::new());
    }

    #[test]
    fn end_leaves_the_submissions_of_other_runs_waiting() {
        let (_state, _repo, space) = kept();

        let ended = end(&space, "other-work", 11).unwrap();

        assert_eq!(ended, Vec::<String>::new());
        assert_eq!(ids(&space), ["S1"]);
    }

    #[test]
    fn deliver_starts_a_worker_again_that_stopped_while_its_submission_waited() {
        let (_state, repo, space) = kept();
        let hc = without_worker();

        let tried = deliver(&hc, &space, "sp1", 12).unwrap();

        assert_eq!(
            tried[0].line.as_deref(),
            Ok(
                "sent submission S1, which waited while run `fix-anchors` was blocked, to terminal t99, which Heelr started again with a new session"
            )
        );
        let launched = hc.launched.borrow();
        assert_eq!(launched.len(), 1);
        assert!(launched[0].task.ends_with(&pointer(&repo)), "{launched:?}");
        assert_eq!(ids(&space), Vec::<String>::new());
    }

    #[test]
    fn deliver_keeps_a_submission_that_hc_refuses_and_says_why() {
        let (_state, repo, space) = kept();
        let hc = with_worker();
        hc.refuse_send.set(true);

        let tried = deliver(&hc, &space, "sp1", 12).unwrap();

        assert_eq!(
            tried,
            [Tried {
                key: format!("{} S1", name_of(&repo)),
                line: Err(
                    "couldn't send submission S1 to run `fix-anchors` yet: `hc send t3` failed: blocked"
                        .to_string()
                ),
            }]
        );
        assert_eq!(ids(&space), ["S1"]);
        assert!(space.submission(&name_of(&repo), "S1").exists());
    }

    #[test]
    fn deliver_waits_for_a_worker_that_is_still_starting() {
        let (_state, _repo, space) = kept();
        let mut hc = shell();
        hc.terminals.push(Detail {
            turn: 0,
            ..stopped("t3", "fix-anchors")
        });

        let tried = deliver(&hc, &space, "sp1", 12).unwrap();

        assert_eq!(tried, []);
        assert_eq!(ids(&space), ["S1"]);
    }

    #[test]
    fn deliver_gives_a_shell_one_notice_before_it_starts_the_worker_again() {
        let (_state, repo, space) = kept();
        let mut hc = without_worker();
        hc.terminals.push(stopped("t3", "fix-anchors"));

        let first = deliver(&hc, &space, "sp1", 12).unwrap();
        let waited = ids(&space);
        let second = deliver(&hc, &space, "sp1", 13).unwrap();

        assert_eq!(
            first[0].line.as_ref().unwrap_err(),
            "the agent of run `fix-anchors` left terminal t3 for a shell: unless an agent reports there first, Heelr ends that terminal at the next heartbeat and starts the worker again to take submission S1"
        );
        assert_eq!(waited, ["S1"]);
        assert!(second[0].line.is_ok(), "{second:?}");
        assert_eq!(*hc.killed.borrow(), ["t3"]);
        assert_eq!(first[0].key, format!("{} S1", name_of(&repo)));
        assert_eq!(ids(&space), Vec::<String>::new());
    }

    #[test]
    fn waited_says_which_worker_the_watcher_sent_a_submission_and_whether_its_line_went() {
        let (_state, repo, space) = kept();
        let hc = with_worker();
        deliver(&hc, &space, "sp1", 12).unwrap();

        let waited = waited(&space, &name_of(&repo)).unwrap();

        assert_eq!(waited.len(), 1, "{waited:?}");
        assert_eq!(waited[0].submission, "S1");
        assert_eq!(waited[0].ended, None);
        let sent = waited[0]
            .sent
            .as_ref()
            .expect("the watcher should have recorded the worker");
        assert_eq!(sent.run, "fix-anchors");
        assert_eq!(sent.address, "t3");
        assert_eq!(sent.reached, crate::fixes::Reached::Live);
        assert!(sent.line_sent);
        assert_eq!(sent.reason, None);
    }

    #[test]
    fn waited_names_the_worker_started_again_to_take_a_submission() {
        let (_state, repo, space) = kept();
        let hc = without_worker();
        deliver(&hc, &space, "sp1", 12).unwrap();

        let waited = waited(&space, &name_of(&repo)).unwrap();

        let sent = waited[0]
            .sent
            .as_ref()
            .expect("the watcher should have recorded the worker");
        assert_eq!(sent.address, "t99");
        assert_eq!(sent.reached, crate::fixes::Reached::Fresh);
    }

    #[test]
    fn waited_names_the_run_that_ended_while_a_submission_waited() {
        let (_state, repo, space) = kept();

        end(&space, "fix-anchors", 11).unwrap();
        let waited = waited(&space, &name_of(&repo)).unwrap();

        assert_eq!(
            waited,
            [Waited {
                submission: "S1".to_string(),
                sent: None,
                ended: Some("fix-anchors".to_string()),
            }]
        );
    }

    #[test]
    fn waited_lists_neither_a_submission_that_still_waits_nor_another_reviews() {
        let (_state, repo, space) = kept();
        space
            .inbox()
            .append(&Record::Ended {
                worktree: "other".to_string(),
                submission: "S1".to_string(),
                run: "fix-anchors".to_string(),
                at: 11,
            })
            .unwrap();

        let waited = waited(&space, &name_of(&repo)).unwrap();

        assert_eq!(waited, []);
    }

    #[test]
    fn waited_has_no_worker_for_a_send_logged_before_the_watcher_recorded_one() {
        let (_state, repo, space) = kept();
        // A record with no worker is written as the watcher wrote it before.
        space
            .inbox()
            .append(&Record::Sent {
                worktree: name_of(&repo),
                submission: "S1".to_string(),
                at: 10,
                to: None,
            })
            .unwrap();

        let waited = waited(&space, &name_of(&repo)).unwrap();

        assert_eq!(
            waited,
            [Waited {
                submission: "S1".to_string(),
                sent: None,
                ended: None,
            }]
        );
    }

    #[test]
    fn waited_forgets_a_submission_whose_id_a_new_review_reuses_while_it_waits() {
        let (_state, repo, space) = kept();
        deliver(&with_worker(), &space, "sp1", 12).unwrap();
        end(&space, "fix-anchors", 13).unwrap();
        // `heelr clean` removed the review, and a new one under the same name counts its
        // submissions from S1 again. `inbox.jsonl` keeps the old records.
        let again = Waiting {
            worktree: name_of(&repo),
            root: PathBuf::from("work"),
            submission: "S1".to_string(),
            round: 1,
            run: "fix-anchors".to_string(),
            pointer: "read it".to_string(),
            at: 20,
        };
        keep(&space, &again).unwrap();

        let still = waited(&space, &name_of(&repo)).unwrap();
        end(&space, "fix-anchors", 21).unwrap();
        let ended = waited(&space, &name_of(&repo)).unwrap();

        assert_eq!(still, [], "the new S1 still waits");
        assert_eq!(
            ended,
            [Waited {
                submission: "S1".to_string(),
                sent: None,
                ended: Some("fix-anchors".to_string()),
            }],
            "only the new S1's end"
        );
    }
}
