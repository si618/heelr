//! `heelr review finding`: what a reviewer's finding holds, and when it's refused or left out.

use std::assert_matches;

use super::*;
use crate::error::error_of;

#[test]
fn record_keeps_a_finding_with_the_code_the_snapshot_holds_at_its_lines() {
    let (_state, repo, space) = reviewed();
    let said = Report {
        end_line: Some(3),
        ..report(2)
    };

    let recorded = record(&space, repo.path(), None, said, 5).unwrap();

    let finding = recorded.finding.unwrap();
    assert_eq!(finding.id, "F1");
    assert_eq!(finding.round, 1);
    assert_eq!(finding.at, 5);
    assert_eq!((finding.line, finding.end_line), (2, 3));
    assert_eq!(finding.code, "  beta  gamma\ndelta");
    assert_eq!(finding.key, "work.txt\nbeta gamma delta");
    assert_eq!(finding.severity, Severity::Should);
    assert_eq!(finding.instances, ["kept.txt:1"]);
    assert_eq!(recorded.known, None);
}

#[test]
fn record_reads_the_snapshot_and_not_the_worktree_as_it_is_now() {
    let (_state, repo, space) = reviewed();
    fs::write(repo.path().join("work.txt"), "changed since\n").unwrap();

    let recorded = record(&space, repo.path(), None, report(3), 5).unwrap();

    assert_eq!(recorded.finding.unwrap().code, "delta");
}

#[test]
fn record_numbers_findings_in_the_order_they_arrive() {
    let (_state, repo, space) = reviewed();
    record(&space, repo.path(), None, report(1), 5).unwrap();

    let second = record(&space, repo.path(), None, report(2), 6).unwrap();

    assert_eq!(second.finding.unwrap().id, "F2");
}

#[test]
fn record_refuses_a_file_the_round_does_not_hold() {
    let (_state, repo, space) = reviewed();
    let said = Report {
        file: "missing.txt".to_string(),
        ..report(1)
    };

    let result = record(&space, repo.path(), None, said, 5);

    assert_matches!(error_of(&result), Some(Error::FindingPlace { file, .. }) if file == "missing.txt");
}

#[test]
fn record_refuses_a_line_past_the_end_of_the_file() {
    let (_state, repo, space) = reviewed();

    let past = record(&space, repo.path(), None, report(4), 5);
    let zero = record(&space, repo.path(), None, report(0), 5);
    let backwards = record(
        &space,
        repo.path(),
        None,
        Report {
            end_line: Some(1),
            ..report(2)
        },
        5,
    );

    for result in [past, zero, backwards] {
        assert_matches!(error_of(&result), Some(Error::FindingPlace { .. }));
    }
}

#[test]
fn record_refuses_a_finding_with_no_failure_scenario() {
    let (_state, repo, space) = reviewed();
    let said = Report {
        failure_scenario: "  ".to_string(),
        ..report(1)
    };

    let result = record(&space, repo.path(), None, said, 5);

    assert_matches!(
        error_of(&result),
        Some(Error::FindingIncomplete {
            what: "failure scenario"
        })
    );
}

#[test]
fn record_refuses_a_worktree_with_no_round() {
    let (state, repo) = (TempDir::new().unwrap(), repository());
    let space = Space::own(state.path(), "sp1").unwrap();

    let result = record(&space, repo.path(), None, report(1), 5);

    assert_matches!(error_of(&result), Some(Error::NoReview { .. }));
}

/// Opens round 2 after a change to a line the finding isn't about.
fn next_round(repo: &TempDir, space: &Space) {
    fs::write(
        repo.path().join("work.txt"),
        "first\nalpha\nbeta gamma\ndelta\n",
    )
    .unwrap();
    review::start(space, "sp1", repo.path(), None, 9).unwrap();
}

#[test]
fn record_leaves_out_a_finding_that_an_earlier_round_settled() {
    let (_state, repo, space) = reviewed();
    record(&space, repo.path(), None, report(2), 5).unwrap();
    vote(
        &space,
        repo.path(),
        "F1",
        false,
        "beta is read in main",
        false,
        6,
    )
    .unwrap();
    next_round(&repo, &space);

    // The same code is one line lower now, and spaced differently.
    let again = record(&space, repo.path(), None, report(3), 10).unwrap();

    assert_eq!(again.finding, None);
    assert_eq!(again.known, Some(("F1".to_string(), Verdict::Rejected)));
    let (threads, _) = threads(&space, &review_of(&space, repo.path()).unwrap().0, 2).unwrap();
    assert_eq!(threads, []);
}

#[test]
fn record_keeps_the_same_code_at_another_place_in_the_same_round() {
    let (state, repo) = (TempDir::new().unwrap(), repository());
    let space = Space::own(state.path(), "sp1").unwrap();
    fs::write(repo.path().join("work.txt"), "same\nother\nsame\n").unwrap();
    review::start(&space, "sp1", repo.path(), None, 1).unwrap();
    record(&space, repo.path(), None, report(1), 5).unwrap();
    vote(&space, repo.path(), "F1", false, "it's guarded", false, 6).unwrap();

    // Only an earlier round's verdict applies to a finding. Here it's a second place.
    let second = record(&space, repo.path(), None, report(3), 7).unwrap();

    let finding = second.finding.unwrap();
    assert_eq!(finding.id, "F2");
    assert_eq!(finding.key, "work.txt\nsame");
    assert_eq!(second.known, None);
}

#[test]
fn record_raises_a_finding_again_when_no_verifier_judged_it() {
    let (_state, repo, space) = reviewed();
    record(&space, repo.path(), None, report(2), 5).unwrap();
    next_round(&repo, &space);

    let again = record(&space, repo.path(), None, report(3), 10).unwrap();

    let finding = again.finding.unwrap();
    assert_eq!(finding.id, "F2");
    assert_eq!(finding.round, 2);
}

#[test]
fn record_leaves_out_a_note_that_an_earlier_round_noted() {
    let (_state, repo, space) = reviewed();
    let note = || Report {
        severity: Severity::Note,
        ..report(2)
    };
    record(&space, repo.path(), None, note(), 5).unwrap();
    next_round(&repo, &space);

    let again = record(&space, repo.path(), None, Report { line: 3, ..note() }, 10).unwrap();

    assert_eq!(again.finding, None);
    assert_eq!(again.known, Some(("F1".to_string(), Verdict::Unverified)));
    assert_eq!(
        again.to_text(),
        "not recorded: F1 is the same note from an earlier round, and it's kept for the engineer. If yours is a different defect in the same code, record it again with `--not-same F1`, and say in the evidence how the two differ"
    );
}

/// Round 2 of a review whose F1 of round 1, on the code of round 2's line 3, was confirmed.
fn settled_in_round_1() -> (TempDir, TempDir, Space) {
    let (state, repo, space) = reviewed();
    record(&space, repo.path(), None, report(2), 5).unwrap();
    vote(&space, repo.path(), "F1", true, "traced it", false, 6).unwrap();
    next_round(&repo, &space);
    (state, repo, space)
}

/// The finding on line 3 that says it's none of `ids`.
fn not_same(ids: &[&str]) -> Report {
    Report {
        not_same: ids.iter().map(ToString::to_string).collect(),
        ..report(3)
    }
}

/// Each thread of round `n`: the finding it shows, those merged into it, and whether it waits
/// for a verdict.
fn threads_of(space: &Space, repo: &TempDir, n: u32) -> Vec<(String, Vec<String>, bool)> {
    let name = review_of(space, repo.path()).unwrap().0;
    let (threads, _) = threads(space, &name, n).unwrap();
    threads
        .into_iter()
        .map(|it| {
            let waits = it.awaits_verdict();
            (it.finding.id, it.merged, waits)
        })
        .collect()
}

#[test]
fn record_sets_a_finding_apart_from_the_settled_one_it_names() {
    let (_state, repo, space) = settled_in_round_1();

    record(&space, repo.path(), None, not_same(&["F1"]), 8).unwrap();

    let first = threads_of(&space, &repo, 1);
    let second = threads_of(&space, &repo, 2);
    assert_eq!(first, [("F1".to_string(), vec![], false)]);
    assert_eq!(second, [("F2".to_string(), vec![], true)]);
}

#[test]
fn record_keeps_two_new_defects_in_the_code_of_a_settled_one_until_a_verifier_joins_them() {
    let (_state, repo, space) = settled_in_round_1();
    record(&space, repo.path(), None, not_same(&["F1"]), 8).unwrap();
    record(&space, repo.path(), None, not_same(&["F1"]), 9).unwrap();

    let before = threads_of(&space, &repo, 2);
    vote(&space, repo.path(), "F2", true, "traced it", false, 10).unwrap();
    vote_same(&space, &repo, "F3", "F2", true);
    let after = threads_of(&space, &repo, 2);

    let waits = |id: &str| (id.to_string(), vec![], true);
    assert_eq!(before, [waits("F2"), waits("F3")]);
    assert_eq!(after, [("F2".to_string(), vec!["F3".to_string()], false)]);
}

#[test]
fn record_matches_a_third_defect_in_a_later_round_to_both_settled_ones() {
    let (_state, repo, space) = settled_in_round_1();
    record(&space, repo.path(), None, not_same(&["F1"]), 8).unwrap();
    record(&space, repo.path(), None, not_same(&["F1"]), 9).unwrap();
    vote(&space, repo.path(), "F2", false, "it's guarded", false, 10).unwrap();
    fs::write(repo.path().join("more.txt"), "more\n").unwrap();
    review::start(&space, "sp1", repo.path(), None, 11).unwrap();

    let with_none = record(&space, repo.path(), None, report(3), 12).unwrap();
    let with_one = record(&space, repo.path(), None, not_same(&["F1"]), 13).unwrap();
    record(&space, repo.path(), None, not_same(&["F1", "F2"]), 14).unwrap();

    // No verifier judged F3, so it settles nothing.
    assert_eq!(
        with_none.known,
        Some(("F1".to_string(), Verdict::Confirmed))
    );
    assert_eq!(with_none.matched, ["F1", "F2"]);
    assert_eq!(
        with_one.to_text(),
        "not recorded: F2 is the same finding from an earlier round, and it was rejected. If yours is a different defect in the same code, record it again with `--not-same F1 --not-same F2`, and say in the evidence how the two differ"
    );
    let third = threads_of(&space, &repo, 3);
    assert_eq!(third, [("F4".to_string(), vec![], true)]);
}

#[test]
fn record_refuses_to_set_a_finding_apart_from_one_it_did_not_match() {
    let (_state, repo, space) = settled_in_round_1();
    record(&space, repo.path(), None, report(1), 7).unwrap();
    let said = |report| {
        let error = record(&space, repo.path(), None, report, 8).unwrap_err();
        error.root_cause().to_string()
    };

    let matched_another = said(not_same(&["F1", "F2"]));
    let matched_none = said(Report {
        line: 1,
        ..not_same(&["F1"])
    });

    assert_eq!(
        matched_another,
        "this finding wasn't matched to F2: it matched F1"
    );
    assert_eq!(
        matched_none,
        "this finding matched no earlier one, so it wasn't matched to F1"
    );
}

#[test]
fn record_asks_how_a_finding_differs_from_the_one_it_matched() {
    let (_state, repo, space) = settled_in_round_1();
    let silent = Report {
        evidence: Some(" ".to_string()),
        ..not_same(&["F1"])
    };

    let result = record(&space, repo.path(), None, silent, 8);

    assert_matches!(
        error_of(&result),
        Some(Error::FindingIncomplete { what: "evidence" })
    );
}

#[test]
fn record_keeps_a_finding_on_the_code_of_an_earlier_note() {
    let (_state, repo, space) = reviewed();
    let note = Report {
        severity: Severity::Note,
        ..report(2)
    };
    record(&space, repo.path(), None, note, 5).unwrap();
    next_round(&repo, &space);

    let raised = record(&space, repo.path(), None, report(3), 10).unwrap();

    assert_eq!(raised.finding.unwrap().id, "F2");
    assert_eq!(raised.known, None);
}

#[test]
fn record_gives_findings_recorded_at_once_an_id_each() {
    let (_state, repo, space) = reviewed();
    let worktree = review_of(&space, repo.path()).unwrap().0;
    let log = space.threads(&worktree);
    fs::write(log.path(), "").unwrap();
    // Holding the log's lock lines the reviewers up at it, so they all reach the log
    // together when it's let go. A record that reads the count and appends under two
    // locks then hands out one id more than once.
    let holder = fs::File::open(log.path()).unwrap();
    holder.lock().unwrap();
    let reviewers: Vec<_> = (1..=3)
        .flat_map(|line| [line; 4])
        .map(|line| {
            let (space, folder) = (space.clone(), repo.path().to_path_buf());
            std::thread::spawn(move || {
                record(&space, &folder, None, report(line), 5).unwrap();
            })
        })
        .collect();
    // No event says a thread is waiting on the lock, so give each time to reach it. A thread
    // that comes later still records, and the test still checks the ids.
    std::thread::sleep(std::time::Duration::from_millis(500));
    holder.unlock().unwrap();

    for reviewer in reviewers {
        reviewer.join().unwrap();
    }

    let entries = entries(&space, &worktree).unwrap();
    let mut ids: Vec<&str> = findings_of(&entries)
        .iter()
        .map(|finding| finding.id.as_str())
        .collect();
    ids.sort_unstable();
    ids.dedup();
    assert_eq!(ids.len(), 12, "{ids:?}");
}

/// A second round, opened after `work.txt` gained a fourth line.
fn second_round(space: &Space, repo: &TempDir) {
    fs::write(
        repo.path().join("work.txt"),
        "alpha\n  beta  gamma\ndelta\nepsilon\n",
    )
    .unwrap();
    review::start(space, "sp1", repo.path(), None, 3).unwrap();
}

#[test]
fn record_and_done_use_the_round_the_reviewer_was_started_for() {
    let (_state, repo, space) = reviewed();
    let worktree = review_of(&space, repo.path()).unwrap().0;
    second_round(&space, &repo);
    let assigned = Assigned {
        reviewer: Reviewer::Standards,
        review: worktree.clone(),
        round: 1,
    };

    let recorded = record(&space, repo.path(), Some(&assigned), report(1), 4).unwrap();
    let finished = done(
        &space,
        repo.path(),
        Some(&assigned),
        Reviewer::Standards,
        None,
        5,
    )
    .unwrap();

    assert_eq!(recorded.finding.unwrap().round, 1);
    assert_eq!(finished.done.round, 1);
}

#[test]
fn record_and_done_use_the_latest_round_for_a_reviewer_of_another_review() {
    let (_state, repo, space) = reviewed();
    second_round(&space, &repo);
    let elsewhere = Assigned {
        reviewer: Reviewer::Standards,
        review: "another".to_string(),
        round: 1,
    };

    let recorded = record(&space, repo.path(), Some(&elsewhere), report(4), 4).unwrap();
    let finished = done(
        &space,
        repo.path(),
        Some(&elsewhere),
        Reviewer::Standards,
        None,
        5,
    )
    .unwrap();

    assert_eq!(recorded.finding.unwrap().round, 2);
    assert_eq!(finished.done.round, 2);
}

#[test]
fn record_takes_a_path_with_a_dot_or_a_backslash_as_the_same_file() {
    let (_state, repo, space) = reviewed();
    fs::create_dir_all(repo.path().join("src")).unwrap();
    fs::write(repo.path().join("src/lib.rs"), "fn main() {}\n").unwrap();
    review::start(&space, "sp1", repo.path(), None, 2).unwrap();
    let at = |file: &str| Report {
        file: file.to_string(),
        ..report(1)
    };

    let dotted = record(&space, repo.path(), None, at("./src/lib.rs"), 3).unwrap();
    let backslashed = record(&space, repo.path(), None, at("src\\lib.rs"), 4).unwrap();

    let (dotted, backslashed) = (dotted.finding.unwrap(), backslashed.finding.unwrap());
    assert_eq!(dotted.file, "src/lib.rs");
    assert_eq!(backslashed.file, "src/lib.rs");
    assert_eq!(dotted.key, backslashed.key);
}

#[test]
fn record_refuses_a_note_on_a_file_from_the_base_branch() {
    let (_state, _repo, fix, space) = reviewed_after_a_merge();
    let note = Report {
        file: "merged.txt".to_string(),
        severity: Severity::Note,
        ..report(1)
    };

    let result = record(&space, &fix, None, note, 5);

    assert_matches!(error_of(&result), Some(Error::NoteFromBase { file, branch })
            if file == "merged.txt" && branch == "main");
}

#[test]
fn record_keeps_a_note_on_the_runs_own_file_and_a_fault_from_the_base_branch() {
    let (_state, _repo, fix, space) = reviewed_after_a_merge();
    let note = Report {
        file: "own.txt".to_string(),
        severity: Severity::Note,
        ..report(1)
    };
    let fault = Report {
        file: "merged.txt".to_string(),
        ..report(1)
    };

    let noted = record(&space, &fix, None, note, 5).unwrap();
    let found = record(&space, &fix, None, fault, 6).unwrap();

    assert_eq!(
        noted.finding.map(|finding| finding.file).as_deref(),
        Some("own.txt")
    );
    assert_eq!(
        found.finding.map(|finding| finding.file).as_deref(),
        Some("merged.txt")
    );
}
