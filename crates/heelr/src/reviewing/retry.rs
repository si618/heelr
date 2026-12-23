//! Trying again what the watcher still owes a review.

use super::advance::{advance, said};
use super::{Owed, Said};
use crate::hc::Hc;
use crate::state::Space;

/// Tries again what the review `owed` still owes, and says what came of it.
pub fn retry(hc: &impl Hc, space: &Space, space_id: &str, owed: &Owed, at: u64) -> Said {
    let mut lines = Vec::new();
    let mut news = None;
    let advanced = advance(
        hc,
        space,
        space_id,
        &owed.worktree,
        owed.delivered.as_deref(),
        at,
        &mut lines,
        &mut news,
    );
    said(space, lines, news, advanced, owed.worktree.clone())
}

#[cfg(test)]
mod tests {
    use std::fs;

    use tempfile::TempDir;

    use super::super::fixture::*;
    use super::super::unstarted::GRACE_MS;
    use super::super::{Close, of_run, turn_ended};
    use super::*;
    use crate::findings::{self, Report, Reviewer};
    use crate::fixes::NOT_STARTED;
    use crate::hc::fake::{FakeHc, reported};
    use crate::hc::{REVIEW_LABEL, task_not_sent};
    use crate::reviewer::fixture::{a_finding, name_of, reviewed};
    use crate::state::write_whole;

    #[test]
    fn retry_starts_only_the_reviewer_that_did_not_start() {
        let (_state, repo, space) = delivered();
        let refusing = watcher();
        refusing.refuse_start.set(true);
        let owed = of_run(&refusing, &space, "sp1", "fix-anchors", 5)
            .owed
            .unwrap();
        write_whole(
            &space.reviewer_brief(&name_of(&repo), 1, Reviewer::Security),
            "brief",
        )
        .unwrap();
        let hc = watcher();

        retry(&hc, &space, "sp1", &owed, 6);

        assert_eq!(agents_of(&hc.launched.borrow()), ["adversary", "standards"]);
    }

    #[test]
    fn retry_stops_a_review_whose_security_reviewer_is_gone_and_never_said_it_finished() {
        let (_state, repo, space) = reviewer_done_first();

        let said = retry(&watcher(), &space, "sp1", &owed_of(&repo), 9);

        assert_eq!(
            said.closed,
            closed(
                Close::Stopped,
                "the security reviewer of round 1 of its review ended before it finished"
            )
        );
    }

    #[test]
    fn retry_starts_the_reviewer_of_a_round_whose_reviewer_did_not_start() {
        let (_state, repo, space) = delivered();
        let refusing = watcher();
        refusing.refuse_start.set(true);
        let owed = of_run(&refusing, &space, "sp1", "fix-anchors", 5)
            .owed
            .unwrap();
        let hc = watcher();

        let said = retry(&hc, &space, "sp1", &owed, 6);

        assert_eq!(rounds_of(&space, &repo).len(), 1);
        assert_eq!(
            agents_of(&hc.launched.borrow()),
            ["security", "adversary", "standards"]
        );
        assert_eq!(said.owed, None);
        assert_eq!(
            said.line,
            format!(
                "review of {name}, round 1: nothing changed since it opened\n\
                 review of {name}, round 1: started the security reviewer in terminal t99\n\
                 review of {name}, round 1: started the adversarial reviewer in terminal t99\n\
                 review of {name}, round 1: started the standards reviewer in terminal t99",
                name = name_of(&repo)
            )
        );
    }

    #[test]
    fn retry_starts_no_second_verifier_for_a_round_one_was_started_for() {
        let (_state, repo, space) = reviewed();
        findings::record(&space, repo.path(), None, a_finding(), 2).unwrap();
        findings::done(&space, repo.path(), None, Reviewer::Standards, None, 3).unwrap();
        turn_ended(&watcher(), &space, "sp1", &reviewer_of(&repo), None, 4);
        let hc = watcher();
        let owed = Owed {
            worktree: name_of(&repo),
            delivered: None,
        };

        let said = retry(&hc, &space, "sp1", &owed, 5);

        assert_eq!(hc.launched.borrow().len(), 0);
        assert_eq!(said.line, "");
        assert_eq!(said.owed, None);
    }

    #[test]
    fn retry_hands_the_findings_back_once_the_worker_is_live() {
        let (_state, repo, space) = confirmed();
        let owed = turn_ended(&watcher(), &space, "sp1", &verifier_of(&repo), None, 9)
            .owed
            .unwrap();
        let hc = with_worker();

        let said = retry(&hc, &space, "sp1", &owed, 10);

        assert_eq!(said.owed, None);
        assert_eq!(hc.sent.borrow().len(), 1);
    }

    #[test]
    fn retry_hands_nothing_back_twice() {
        let (_state, repo, space) = confirmed();
        let hc = with_worker();
        turn_ended(&hc, &space, "sp1", &verifier_of(&repo), None, 9);
        let owed = Owed {
            worktree: name_of(&repo),
            delivered: None,
        };

        let said = retry(&hc, &space, "sp1", &owed, 10);

        assert_eq!(said.line, "");
        assert_eq!(hc.sent.borrow().len(), 1);
    }

    #[test]
    fn retry_hands_nothing_back_while_a_verifier_judges() {
        let (_state, repo, space) = confirmed();
        let mut hc = with_worker();
        let mut verifier = agent("t6", "verifier", Some("working"), 0);
        verifier
            .labels
            .insert(REVIEW_LABEL.to_string(), name_of(&repo));
        hc.terminals.push(verifier);
        let owed = Owed {
            worktree: name_of(&repo),
            delivered: None,
        };

        retry(&hc, &space, "sp1", &owed, 10);

        assert_eq!(hc.sent.borrow().len(), 0);
        assert!(!space.fixes(&name_of(&repo), 1).exists());
    }

    #[test]
    fn retry_starts_the_verifier_and_hands_nothing_back_until_it_judges() {
        let (_state, repo, space) = reviewed();
        deliver(&space, Some(repo.path()));
        findings::record(&space, repo.path(), None, a_finding(), 2).unwrap();
        let on_line_one = Report {
            line: 1,
            ..a_finding()
        };
        findings::record(&space, repo.path(), None, on_line_one, 3).unwrap();
        findings::vote(&space, repo.path(), "F1", true, "traced it", false, 4).unwrap();
        findings::done(&space, repo.path(), None, Reviewer::Standards, None, 5).unwrap();
        let hc = with_worker();
        let owed = Owed {
            worktree: name_of(&repo),
            delivered: None,
        };

        retry(&hc, &space, "sp1", &owed, 10);

        assert_eq!(hc.launched.borrow()[0].template, "heelr-verifier");
        assert_eq!(hc.sent.borrow().len(), 0);
    }

    #[test]
    fn retry_hands_nothing_back_from_a_round_whose_findings_wait_for_a_verifier() {
        let (_state, repo, space) = reviewed();
        deliver(&space, Some(repo.path()));
        findings::record(&space, repo.path(), None, a_finding(), 2).unwrap();
        let on_line_one = Report {
            line: 1,
            ..a_finding()
        };
        findings::record(&space, repo.path(), None, on_line_one, 3).unwrap();
        findings::vote(&space, repo.path(), "F1", true, "traced it", false, 4).unwrap();
        let hc = with_worker();
        let owed = Owed {
            worktree: name_of(&repo),
            delivered: None,
        };

        retry(&hc, &space, "sp1", &owed, 10);

        assert_eq!(hc.sent.borrow().len(), 0);
    }

    #[test]
    fn retry_hands_back_a_round_whose_only_finding_without_a_verdict_is_a_note() {
        let (_state, repo, space) = reviewed();
        deliver(&space, Some(repo.path()));
        findings::record(&space, repo.path(), None, a_finding(), 2).unwrap();
        let note = Report {
            line: 1,
            severity: findings::Severity::Note,
            ..a_finding()
        };
        findings::record(&space, repo.path(), None, note, 3).unwrap();
        findings::vote(&space, repo.path(), "F1", true, "traced it", false, 4).unwrap();
        let hc = with_worker();
        let owed = Owed {
            worktree: name_of(&repo),
            delivered: None,
        };

        retry(&hc, &space, "sp1", &owed, 10);

        assert_eq!(hc.sent.borrow().len(), 1);
        assert!(space.fixes(&name_of(&repo), 1).exists());
    }

    #[test]
    fn retry_hands_back_a_finding_confirmed_after_its_rounds_others_went_back() {
        let (_state, repo, space, hc) = handed_back_with_one_not_judged();
        findings::vote(&space, repo.path(), "F2", true, "traced it", false, 10).unwrap();

        let said = retry(&hc, &space, "sp1", &owed_of(&repo), 11);

        assert_eq!(
            said.line,
            format!(
                "review of {}, round 1: handed F2 back to run `fix-anchors` in terminal t3",
                name_of(&repo)
            )
        );
        assert_eq!(hc.sent.borrow().len(), 2);
        assert_eq!(said.closed, None);
    }

    #[test]
    fn retry_hands_a_finding_confirmed_later_back_once() {
        let (_state, repo, space, hc) = handed_back_with_one_not_judged();
        findings::vote(&space, repo.path(), "F2", true, "traced it", false, 10).unwrap();
        retry(&hc, &space, "sp1", &owed_of(&repo), 11);

        let said = retry(&hc, &space, "sp1", &owed_of(&repo), 12);

        assert_eq!(said.line, "");
        assert_eq!(hc.sent.borrow().len(), 2);
    }

    #[test]
    fn retry_keeps_for_the_engineer_a_finding_confirmed_after_the_rounds_ran_out() {
        let (_state, repo, space) = third_round_confirmed();
        let in_another_file = Report {
            file: "more.txt".to_string(),
            ..on_line(1)
        };
        findings::record(&space, repo.path(), None, in_another_file, 8).unwrap();
        let hc = with_worker();
        turn_ended(&hc, &space, "sp1", &verifier_of(&repo), None, 9);
        findings::vote(&space, repo.path(), "F3", true, "traced it", false, 10).unwrap();

        let said = retry(&hc, &space, "sp1", &owed_of(&repo), 11);

        let kept = fs::read_to_string(space.fixes(&name_of(&repo), 3)).unwrap();
        assert_eq!(
            said.line,
            format!(
                "review of {}, round 3: kept F3 for the engineer, because run `fix-anchors` has had 3 rounds",
                name_of(&repo)
            )
        );
        assert_eq!(hc.sent.borrow().len(), 0);
        assert!(kept.contains("### F2: must"), "{kept}");
        assert!(kept.contains("### F3: must"), "{kept}");
    }

    #[test]
    fn retry_keeps_the_first_rounds_findings_when_the_engineers_settings_allow_one_round() {
        let (state, repo, space) = confirmed();
        let file = state.path().join("settings.json");
        crate::settings::fixture::recorded(&file, r#"{"review": {"rounds": 1}}"#);
        let space = space.with_settings(Some(file));
        let hc = with_worker();

        let said = retry(&hc, &space, "sp1", &owed_of(&repo), 11);

        assert_eq!(
            said.line,
            format!(
                "review of {}, round 1: kept F1 for the engineer, because run `fix-anchors` has had 1 round",
                name_of(&repo)
            )
        );
        assert_eq!(hc.sent.borrow().len(), 0);
        assert_eq!(
            said.closed,
            closed(
                Close::Stopped,
                "round 1 of its review still has F1 to fix, and a review stops after 1 round: `heelr review read --round 1` prints them, and choosing `Fix it` on them and sending the review gives its worker another"
            )
        );
    }

    #[test]
    fn retry_keeps_a_review_open_while_its_worker_has_the_rounds_findings() {
        let (_state, repo, space) = confirmed();
        let hc = with_worker();
        turn_ended(&hc, &space, "sp1", &verifier_of(&repo), None, 9);

        let said = retry(&hc, &space, "sp1", &owed_of(&repo), 10);

        assert_eq!(said.closed, None);
        assert_eq!(said.owed, None);
    }

    #[test]
    fn retry_keeps_a_review_open_while_a_verifier_judges() {
        let (_state, repo, space) = reviewed();
        deliver(&space, Some(repo.path()));
        findings::done(&space, repo.path(), None, Reviewer::Standards, None, 3).unwrap();
        let mut hc = watcher();
        let mut verifier = agent("t6", "verifier", Some("working"), 0);
        verifier
            .labels
            .insert(REVIEW_LABEL.to_string(), name_of(&repo));
        hc.terminals.push(verifier);

        let said = retry(&hc, &space, "sp1", &owed_of(&repo), 10);

        assert_eq!(said.closed, None);
    }

    #[test]
    fn retry_stops_a_review_again_whose_rounds_ran_out() {
        let (_state, repo, space) = third_round_confirmed();
        let hc = with_worker();
        turn_ended(&hc, &space, "sp1", &verifier_of(&repo), None, 9);

        let said = retry(&hc, &space, "sp1", &owed_of(&repo), 10);

        assert_eq!(said.line, "");
        assert_eq!(said.closed.map(|closed| closed.close), Some(Close::Stopped));
    }

    #[test]
    fn retry_stops_a_review_whose_reviewer_is_gone_and_never_said_it_finished() {
        let (_state, repo, space) = reviewed();
        deliver(&space, Some(repo.path()));
        write_whole(&space.standards_brief(&name_of(&repo), 1), "brief").unwrap();

        let said = retry(&watcher(), &space, "sp1", &owed_of(&repo), 10);

        assert_eq!(
            said.closed,
            closed(
                Close::Stopped,
                "the standards reviewer of round 1 of its review ended before it finished"
            )
        );
    }
    #[test]
    fn retry_waits_for_the_reviewers_a_round_started_with_after_the_playbook_changes() {
        let (_state, repo, space) = delivered();
        let naming = |names: &str| format!("---\nreviewers: {names}\n---\n");
        write_whole(&space.playbook(), &naming("spec")).unwrap();
        write_whole(
            &space.reviewer_file("spec"),
            "Judge it by what was asked.\n",
        )
        .unwrap();
        of_run(&watcher(), &space, "sp1", "fix-anchors", 5);
        write_whole(&space.playbook(), &naming("standards")).unwrap();
        let spec = Reviewer::named("spec").unwrap();
        let name = name_of(&repo);
        findings::done(&space, repo.path(), None, Reviewer::Standards, None, 6).unwrap();

        let still = crate::reviewers::named_in(&space, Some((&name, 1)), "spec");
        let said = retry(&watcher(), &space, "sp1", &owed_of(&repo), 7);

        assert_eq!(still.ok(), Some(spec));
        assert_eq!(
            said.closed,
            closed(
                Close::Stopped,
                "the `spec` reviewer of round 1 of its review ended before it finished"
            )
        );
    }
    #[test]
    fn retry_waits_for_the_security_reviewer_of_a_round_from_before_rounds_kept_their_reviewers() {
        let (_state, repo, space) = reviewed();
        deliver(&space, Some(repo.path()));
        let name = name_of(&repo);
        write_whole(&space.reviewer_brief(&name, 1, Reviewer::Security), "brief").unwrap();
        write_whole(&space.standards_brief(&name, 1), "brief").unwrap();
        write_whole(&space.playbook(), "---\nreviewers: standards\n---\n").unwrap();
        findings::done(&space, repo.path(), None, Reviewer::Standards, None, 6).unwrap();

        let said = retry(&watcher(), &space, "sp1", &owed_of(&repo), 7);

        assert!(!space.reviewers(&name, 1).exists());
        assert_eq!(
            said.closed,
            closed(
                Close::Stopped,
                "the security reviewer of round 1 of its review ended before it finished"
            )
        );
    }

    #[test]
    fn retry_counts_a_brief_under_a_name_standards_had_as_the_reviewer_started() {
        for was in Reviewer::WAS {
            let (_state, repo, space) = reviewed();
            deliver(&space, Some(repo.path()));
            let name = name_of(&repo);
            let brief = space.standards_brief(&name, 1);
            let old = brief.with_file_name(format!("{name}.round-1.{was}.md"));
            write_whole(&old, "brief").unwrap();
            write_whole(&space.playbook(), "---\nreviewers: standards\n---\n").unwrap();

            let said = retry(&watcher(), &space, "sp1", &owed_of(&repo), 7);

            assert!(space.started(&name, 1, Reviewer::Standards), "{was}");
            assert!(!space.started(&name, 1, Reviewer::Security), "{was}");
            // It isn't started again under its new name.
            assert!(!brief.exists(), "{was}");
            assert_eq!(
                said.closed,
                closed(
                    Close::Stopped,
                    "the standards reviewer of round 1 of its review ended before it finished"
                ),
                "{was}"
            );
        }
    }

    /// A review whose round 1 handed F1 back at 9 to the worker in `t3`, whose agent
    /// started no turn on the line.
    fn handed_to_a_worker_that_started_no_turn() -> (TempDir, TempDir, Space, FakeHc) {
        let (state, repo, space) = confirmed();
        let hc = with_worker();
        hc.not_started.set(true);
        turn_ended(&hc, &space, "sp1", &verifier_of(&repo), None, 9);
        (state, repo, space, hc)
    }

    #[test]
    fn retry_waits_for_a_worker_that_has_not_started_a_turn_within_the_grace() {
        let (_state, repo, space, hc) = handed_to_a_worker_that_started_no_turn();

        let said = retry(&hc, &space, "sp1", &owed_of(&repo), 9 + GRACE_MS - 1);

        assert_eq!(said.line, "");
        assert_eq!(said.closed, None);
        assert_eq!(said.owed, Some(owed_of(&repo)));
        assert!(space.unstarted(&name_of(&repo), 1).exists());
    }

    #[test]
    fn retry_makes_news_once_the_grace_passes_with_no_turn() {
        let (_state, repo, space, hc) = handed_to_a_worker_that_started_no_turn();

        let said = retry(&hc, &space, "sp1", &owed_of(&repo), 9 + GRACE_MS);

        assert_eq!(
            said.line,
            format!(
                "review of {}, round 1: run `fix-anchors` in terminal t3 started no turn on the line that handed F1 back\n{}",
                name_of(&repo),
                task_not_sent("t3", Some(NOT_STARTED))
            )
        );
        let detail = format!("its worker didn't take F1 from round 1 of its review: {NOT_STARTED}");
        assert_eq!(said.closed, closed(Close::Stopped, &detail));
        assert_eq!(said.owed, None);
        assert!(!space.unstarted(&name_of(&repo), 1).exists());
        assert_eq!(hc.sent.borrow().len(), 1, "the line isn't typed again");
    }

    #[test]
    fn retry_makes_news_at_once_when_the_workers_terminal_is_gone() {
        let (_state, repo, space, mut hc) = handed_to_a_worker_that_started_no_turn();
        hc.terminals.retain(|terminal| terminal.address != "t3");

        let said = retry(&hc, &space, "sp1", &owed_of(&repo), 10);

        assert_eq!(said.closed.map(|closed| closed.close), Some(Close::Stopped));
        assert!(!space.unstarted(&name_of(&repo), 1).exists());
    }

    #[test]
    fn retry_says_a_worker_that_now_works_took_its_line() {
        let (_state, repo, space, mut hc) = handed_to_a_worker_that_started_no_turn();
        let worker = hc.terminals.iter_mut().find(|t| t.address == "t3").unwrap();
        worker.status = Some(reported("working"));

        let said = retry(&hc, &space, "sp1", &owed_of(&repo), 10);

        assert_eq!(
            said.line,
            format!(
                "review of {}, round 1: run `fix-anchors` in terminal t3 started a turn on the line that handed F1 back",
                name_of(&repo)
            )
        );
        assert_eq!(said.closed, None);
        assert_eq!(said.owed, None);
        assert!(!space.unstarted(&name_of(&repo), 1).exists());
    }

    #[test]
    fn retry_says_a_worker_that_ended_a_turn_since_its_line_took_it() {
        let (_state, repo, space, mut hc) = handed_to_a_worker_that_started_no_turn();
        let worker = hc.terminals.iter_mut().find(|t| t.address == "t3").unwrap();
        worker.turn = 2;

        let said = retry(&hc, &space, "sp1", &owed_of(&repo), 9 + GRACE_MS);

        assert_eq!(said.closed, None);
        assert_eq!(said.owed, None);
        assert!(!space.unstarted(&name_of(&repo), 1).exists());
    }

    #[test]
    fn retry_makes_news_when_the_grace_passes_while_a_reviewer_reads() {
        let (_state, repo, space, mut hc) = handed_to_a_worker_that_started_no_turn();
        hc.terminals.extend(reading_in(&repo).terminals);

        let said = retry(&hc, &space, "sp1", &owed_of(&repo), 9 + GRACE_MS);

        let detail = format!("its worker didn't take F1 from round 1 of its review: {NOT_STARTED}");
        assert_eq!(said.closed, closed(Close::Stopped, &detail));
        assert!(!space.unstarted(&name_of(&repo), 1).exists());
    }
}
