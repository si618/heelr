//! `heelr review more`: one more round for a review that stopped because its rounds ran
//! out.

use std::collections::BTreeSet;
use std::path::Path;

use serde::Serialize;

use super::advance::ran_out;
use super::settings::rounds as rounds_allowed;
use crate::error::{Error, advice};
use crate::findings;
use crate::fixes::{self, Reached};
use crate::git;
use crate::handed::{self, Handed, Reach, Work};
use crate::hc::{Hc, live_terminals, task_not_sent};
use crate::review::{self, Round};
use crate::state::Space;
use crate::submit::{started_again, worker_shell};

/// What `heelr review more` did: the findings it sent, and the worker that got them.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct More {
    pub schema: u32,
    pub worktree: String,
    /// The round whose findings went.
    pub round: u32,
    pub run: String,
    /// The worker's terminal.
    pub address: String,
    /// The findings, by id.
    pub findings: Vec<String>,
    pub reached: Reached,
    /// Whether the line that names the findings reached the worker. When it didn't, the
    /// worker Heelr started is still running, and its screen says what it's waiting for.
    pub line_sent: bool,
    pub reason: Option<String>,
}

impl More {
    /// The result as a person reads it in a terminal.
    pub fn to_text(&self) -> String {
        let mut text = format!(
            "handed {} of round {} back to run `{}` in terminal {}{}, for one more round",
            self.findings.join(", "),
            self.round,
            self.run,
            self.address,
            started_again(self.reached)
        );
        if !self.line_sent {
            text.push('\n');
            text.push_str(&task_not_sent(&self.address, self.reason.as_deref()));
        }
        text
    }
}

/// The findings of `rounds` of the review of `worktree` that Heelr handed to the run's
/// worker to fix, by id: the ones each round's file holds. A round whose findings Heelr
/// kept for the engineer has a file too, and none of its findings went. `heelr review more`
/// hands those on later and records nothing, so they still count as kept.
pub(crate) fn handed_back(
    space: &Space,
    worktree: &str,
    rounds: &[Round],
) -> anyhow::Result<BTreeSet<String>> {
    let mut handed = BTreeSet::new();
    for round in rounds {
        if !ran_out(space, worktree, round.n, rounds_allowed(space, round)?) {
            handed.extend(fixes::written(space, worktree, round.n)?);
        }
    }
    Ok(handed)
}

/// Grants the review of the worktree `folder` is in one more round. Its rounds ran out, so
/// the latest round's findings were kept for the engineer, and this hands them to the run's
/// worker as the watcher would have. The worker's next delivery opens a round, and a round
/// after that with findings to fix stops the review again.
///
/// # Errors
///
/// Returns [`Error::NoMore`] when the latest round kept no findings for the engineer, or nobody can
/// take them. Returns [`Error::WorkerShell`] when the worker's terminal is a shell the engineer
/// must end. Also passes on [`Error::NotARepository`], [`Error::State`], and what `hc` reports when
/// it fails.
pub fn more(
    hc: &impl Hc,
    space: &Space,
    space_id: &str,
    folder: &Path,
    at: u64,
) -> anyhow::Result<More> {
    let root = git::root(folder)?;
    let worktree = review::worktree_name(&root);
    let rounds = review::rounds(space, &worktree, &root)?;
    let none = || {
        Error::NoMore {
            worktree: worktree.clone(),
        }
        .advise(advice::REVIEW_SHOW)
    };
    let round = rounds.last().ok_or_else(none)?;
    // Only a round whose findings Heelr kept has a file and no worker that was sent it.
    if !space.fixes(&worktree, round.n).exists()
        || !ran_out(space, &worktree, round.n, rounds_allowed(space, round)?)
    {
        return Err(none());
    }
    let (threads, _) = findings::threads(space, &worktree, round.n)?;
    let fixes = fixes::to_fix(&threads);
    if fixes.is_empty() {
        return Err(none());
    }
    // The drover hears of the findings once their line went, so the record goes first,
    // and a line that doesn't go takes it back. A round with no run has nobody to hand
    // them to, which `hand_back` says.
    let handed = match fixes::run_in(space, round)? {
        Some(run) => {
            // Where the worker is, so a watcher that wasn't following can tell that its
            // turn on the findings ended.
            let live = live_terminals(hc, space_id)?;
            Some(Handed {
                worktree: worktree.clone(),
                reach: Some(Reach::of(&live, &run)),
                run,
                work: Work::More {
                    round: round.n,
                    findings: fixes
                        .iter()
                        .map(|thread| thread.finding.id.clone())
                        .collect(),
                },
                at,
            })
        }
        None => None,
    };
    // The watcher leaves the work until the line's outcome is known. A round with no run
    // records nothing, so it takes no lock.
    let handing = match &handed {
        Some(handed) => {
            let handing = handed::handing(space)?;
            handed::keep(space, handed)?;
            Some(handing)
        }
        None => None,
    };
    // The watcher gives a shell a heartbeat's notice before it ends it. This command runs
    // once, and might run in that shell, so the engineer ends it.
    let back = fixes::hand_back(
        hc,
        space,
        space_id,
        &worktree,
        round,
        &fixes,
        &BTreeSet::new(),
    )
    .map_err(|error| match error {
        Error::WorkerLeft { run, address } => worker_shell(run, address, "heelr review more"),
        error @ Error::WorkerStarting { .. } => error.advise(advice::REVIEW_SHOW),
        other => anyhow::Error::from(other),
    });
    if let (Some(handed), Some(handing)) = (&handed, handing) {
        let went = matches!(&back, Ok(Some(back)) if back.line_sent);
        handed::sent(hc, space, space_id, handed, went, handing)?;
    }
    let back = back?.ok_or_else(none)?;
    Ok(More {
        schema: review::SCHEMA,
        worktree,
        round: round.n,
        run: back.run,
        address: back.address,
        findings: back.findings,
        reached: back.reached,
        line_sent: back.line_sent,
        reason: back.reason,
    })
}

#[cfg(test)]
mod tests {
    use std::assert_matches;
    use std::fs;

    use super::super::fixture::*;
    use super::super::turn_ended;
    use super::*;
    use crate::error::error_of;
    use crate::hc::WORKER_TEMPLATE;
    use crate::reviewer::fixture::name_of;

    #[test]
    fn handed_back_gives_what_went_to_the_worker_and_nothing_kept_for_the_engineer() {
        let (_state, repo, space) = stopped_with_one_kept();
        let rounds = rounds_of(&space, &repo);

        let handed = handed_back(&space, &name_of(&repo), &rounds).unwrap();

        // Round 3 has a file that holds F2, which waits for the engineer.
        assert!(space.fixes(&name_of(&repo), 3).exists());
        assert_eq!(handed, BTreeSet::from(["F1".to_string()]));
    }

    #[test]
    fn more_hands_the_findings_kept_for_the_engineer_to_the_runs_worker() {
        let (_state, repo, space) = stopped_with_one_kept();
        let hc = with_worker();

        let more = more(&hc, &space, "sp1", repo.path(), 9).unwrap();

        let expected = More {
            schema: review::SCHEMA,
            worktree: name_of(&repo),
            round: 3,
            run: "fix-anchors".to_string(),
            address: "t3".to_string(),
            findings: vec!["F2".to_string()],
            reached: Reached::Live,
            line_sent: true,
            reason: None,
        };
        assert_eq!(more, expected);
        let sent = hc.sent.borrow();
        assert_eq!(sent.len(), 1);
        assert_eq!(sent[0].0, "t3");
        assert!(
            sent[0]
                .1
                .contains("confirmed 1 finding for you to fix. Run `heelr review read --round 3`"),
            "{}",
            sent[0].1
        );
    }

    #[test]
    fn more_refuses_a_review_whose_rounds_did_not_run_out() {
        let (_state, repo, space) = confirmed();
        let hc = with_worker();
        turn_ended(&hc, &space, "sp1", &verifier_of(&repo), None, 9);

        let result = more(&hc, &space, "sp1", repo.path(), 9);

        assert_matches!(error_of(&result), Some(Error::NoMore { .. }));
        assert_eq!(hc.sent.borrow().len(), 1, "only the watcher's line went");
    }

    #[test]
    fn more_grants_a_round_to_a_review_that_the_engineers_settings_stopped_after_one() {
        let (state, repo, space) = confirmed();
        let file = state.path().join("settings.json");
        crate::settings::fixture::recorded(&file, r#"{"review": {"rounds": 1}}"#);
        let space = space.with_settings(Some(file));
        let hc = with_worker();
        turn_ended(&hc, &space, "sp1", &verifier_of(&repo), None, 9);

        let more = more(&hc, &space, "sp1", repo.path(), 9).unwrap();

        assert_eq!((more.round, more.findings), (1, vec!["F1".to_string()]));
        assert_eq!(hc.sent.borrow().len(), 1, "only this command's line went");
    }

    #[test]
    fn more_refuses_a_round_whose_findings_heelr_has_not_kept() {
        let (_state, repo, space) = third_round_confirmed();
        let hc = with_worker();

        let result = more(&hc, &space, "sp1", repo.path(), 9);

        assert_matches!(error_of(&result), Some(Error::NoMore { .. }));
        assert_eq!(hc.sent.borrow().len(), 0);
    }

    #[test]
    fn more_refuses_a_round_whose_kept_findings_are_no_longer_confirmed() {
        let (_state, repo, space) = stopped_with_one_kept();
        findings::vote(
            &space,
            repo.path(),
            "F2",
            false,
            "it can't happen",
            false,
            10,
        )
        .unwrap();
        findings::vote(&space, repo.path(), "F2", false, "nor here", false, 11).unwrap();
        let hc = with_worker();

        let result = more(&hc, &space, "sp1", repo.path(), 9);

        assert_matches!(error_of(&result), Some(Error::NoMore { .. }));
        assert_eq!(hc.sent.borrow().len(), 0);
    }

    #[test]
    fn more_says_to_end_the_shell_a_stopped_worker_left() {
        let (_state, repo, space) = stopped_with_one_kept();
        let mut hc = watcher();
        hc.templates.push(WORKER_TEMPLATE.to_string());
        hc.terminals
            .push(fixes::fixture::stopped("t3", "fix-anchors"));

        let result = more(&hc, &space, "sp1", repo.path(), 9);

        assert_matches!(error_of(&result), Some(Error::WorkerShell { address, .. }) if address == "t3");
        assert_eq!(hc.killed.borrow().len(), 0);
    }

    #[test]
    fn more_leaves_the_kept_findings_when_the_line_is_not_sent() {
        let (_state, repo, space) = stopped_with_one_kept();
        let before = fs::read_to_string(space.fixes(&name_of(&repo), 3)).unwrap();
        let hc = with_worker();
        hc.refuse_send.set(true);

        let result = more(&hc, &space, "sp1", repo.path(), 9);

        let after = fs::read_to_string(space.fixes(&name_of(&repo), 3)).unwrap();
        assert_matches!(error_of(&result), Some(Error::HcFailed { .. }));
        assert_eq!(after, before);
    }

    #[test]
    fn more_records_the_findings_it_handed_back_for_the_watcher() {
        let (_state, repo, space) = stopped_with_one_kept();

        more(&with_worker(), &space, "sp1", repo.path(), 9).unwrap();

        let untold = handed::went(&space);
        assert_eq!(
            untold,
            [Handed {
                worktree: name_of(&repo),
                run: "fix-anchors".to_string(),
                work: Work::More {
                    round: 3,
                    findings: vec!["F2".to_string()]
                },
                at: 9,
                reach: Some(Reach {
                    address: "t3".to_string(),
                    turn: 1,
                }),
            }]
        );
    }

    #[test]
    fn more_leaves_no_work_for_the_watcher_when_the_line_is_not_sent() {
        let (_state, repo, space) = stopped_with_one_kept();
        let hc = with_worker();
        hc.refuse_send.set(true);

        let result = more(&hc, &space, "sp1", repo.path(), 9);

        assert!(result.is_err(), "{result:?}");
        assert_eq!(
            handed::untold(&space).unwrap().unwrap(),
            [],
            "the record was taken back"
        );
    }

    #[test]
    fn more_takes_no_handing_lock_for_a_round_with_no_run() {
        let (_state, repo, space) = stopped_with_one_kept();
        // No delivery records a run in the worktree.
        fs::remove_file(space.progress().path()).unwrap();

        let result = more(&with_worker(), &space, "sp1", repo.path(), 9);

        assert_matches!(error_of(&result), Some(Error::NoMore { .. }));
        assert!(
            !space.handing_lock().exists(),
            "the watcher would leave handed work for a lock that guards none"
        );
    }

    #[test]
    fn more_to_text_names_the_findings_the_run_and_the_terminal() {
        let (_state, repo, space) = stopped_with_one_kept();
        let more = more(&with_worker(), &space, "sp1", repo.path(), 9).unwrap();

        let text = more.to_text();

        assert_eq!(
            text,
            "handed F2 of round 3 back to run `fix-anchors` in terminal t3, for one more round"
        );
    }

    #[test]
    fn more_to_text_says_when_the_workers_line_was_not_sent() {
        let more = More {
            schema: review::SCHEMA,
            worktree: "work".to_string(),
            round: 3,
            run: "fix-anchors".to_string(),
            address: "t9".to_string(),
            findings: vec!["F2".to_string()],
            reached: Reached::Fresh,
            line_sent: false,
            reason: Some("a dialogue is open".to_string()),
        };

        let text = more.to_text();

        assert_eq!(
            text,
            format!(
                "handed F2 of round 3 back to run `fix-anchors` in terminal t9, which Heelr started again with a new session, for one more round\n{}",
                task_not_sent("t9", Some("a dialogue is open"))
            )
        );
    }
}
