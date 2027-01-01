//! `heelr review show`, and a round left as the latest: the findings, comments, and
//! submissions they list.

use std::assert_matches;

use super::*;
use crate::decisions::Action;
use crate::error::error_of;
use crate::findings::Proposal;
use crate::fixes::fixture::with_worker;
use crate::threads::fixture::{answered, comment, decide};

fn a_finding() -> findings::Report {
    findings::Report {
        reviewer: findings::Reviewer::Adversary,
        file: "new.txt".to_string(),
        line: 1,
        end_line: None,
        severity: findings::Severity::Must,
        summary: "fresh is never stale".to_string(),
        failure_scenario: "a second write loses the first".to_string(),
        evidence: None,
        instances: Vec::new(),
        not_same: Vec::new(),
        marked: crate::replies::marked,
    }
}

#[test]
fn show_reads_the_last_round_as_it_was_frozen() {
    let (state, repo) = (TempDir::new().unwrap(), repository());
    let space = space(&state);
    fs::write(repo.path().join("new.txt"), "fresh\n").unwrap();
    let started = start(&space, "sp1", repo.path(), None, 7).unwrap();
    fs::write(repo.path().join("later.txt"), "after the round\n").unwrap();

    let shown = show(&space, "sp1", repo.path()).unwrap();

    assert_eq!(shown.round, started.round);
    assert_eq!(paths(&shown.files), ["new.txt"]);
    assert_eq!(shown.since_last, None);
}

#[test]
fn show_and_an_unchanged_round_list_the_findings_and_a_reviewer_that_could_not_read() {
    let (state, repo) = (TempDir::new().unwrap(), repository());
    let space = space(&state);
    fs::write(repo.path().join("new.txt"), "fresh\n").unwrap();
    start(&space, "sp1", repo.path(), None, 7).unwrap();
    findings::record(&space, repo.path(), None, a_finding(), 8).unwrap();
    let reviewer = findings::Reviewer::Security;
    findings::done(&space, repo.path(), None, reviewer, Some("no diff"), 9).unwrap();
    let (standards, adversary) = (findings::Reviewer::Standards, findings::Reviewer::Adversary);
    findings::done(&space, repo.path(), None, standards, None, 9).unwrap();
    findings::done(&space, repo.path(), None, adversary, None, 9).unwrap();

    let shown = show(&space, "sp1", repo.path()).unwrap();
    let unchanged = start(&space, "sp1", repo.path(), None, 10).unwrap();

    assert_eq!(shown.threads.len(), 1);
    assert_eq!(shown.threads[0].id, "F1");
    assert_eq!(shown.reviewers.len(), 3);
    // In the order a round starts them, and without the one that couldn't read it.
    assert_eq!(shown.read_by, [adversary, standards]);
    assert_eq!(unchanged.read_by, shown.read_by);
    assert_eq!(unchanged.outcome, Outcome::Unchanged);
    assert_eq!(unchanged.threads, shown.threads);
    assert_eq!(unchanged.reviewers, shown.reviewers);
    let text = shown.to_text();
    assert_eq!(
        text.lines().nth(1),
        Some("1 for you to decide, because no verifier judged it")
    );
    let tail: Vec<&str> = text.lines().skip(4).collect();
    assert_eq!(
        tail,
        [
            "read by `adversary` and `standards`",
            "1 thread",
            "  F1 must (not verified) at new.txt:1: fresh is never stale",
            "    not verified",
            "not reviewed by one reviewer: no diff"
        ]
    );
}

#[test]
fn show_refuses_a_worktree_with_no_round() {
    let (state, repo) = (TempDir::new().unwrap(), repository());

    let result = show(&space(&state), "sp1", repo.path());

    assert_matches!(error_of(&result), Some(Error::NoReview { .. }));
}

#[test]
fn show_says_a_submission_waits_for_its_blocked_worker() {
    let (_state, repo, space) = crate::waiting::fixture::kept();

    let shown = show(&space, "sp1", repo.path()).unwrap();
    let unchanged = start(&space, "sp1", repo.path(), None, 10).unwrap();

    assert_eq!(shown.waiting.len(), 1);
    assert_eq!(shown.waiting[0].submission, "S1");
    let text = shown.to_text();
    let tail: Vec<&str> = text.lines().skip(4).collect();
    assert_eq!(
        tail,
        [
            "1 thread",
            "  C1 at work.txt:2: name this",
            "    the worker has it to fix",
            "submission S1 asked for fixes on round 1, with C1",
            "  not sent yet: run `fix-anchors` was blocked, and the space's watcher sends it once the worker isn't"
        ]
    );
    assert_eq!(unchanged.waiting, shown.waiting);
}

#[test]
fn show_says_an_earlier_finding_the_engineer_decided_is_to_send_and_not_unanswered() {
    let (_state, repo, space) = crate::threads::fixture::found(findings::Severity::Must);
    crate::threads::fixture::reply(&space, &repo, "F1", Proposal::Wontfix);
    fs::write(repo.path().join("more.txt"), "gamma\n").unwrap();
    start(&space, "sp1", repo.path(), None, 8).unwrap();
    decide(&space, &repo, "F1", Action::Leave);

    let shown = show(&space, "sp1", repo.path()).unwrap();

    assert_eq!(shown.earlier.as_deref(), Some("round 1: 1 to send"));
}

#[test]
fn show_gives_an_earlier_thread_that_is_not_over_apart_and_each_submission_on_the_round() {
    let (_state, repo, space) = answered(Proposal::Wontfix);
    fs::write(repo.path().join("more.txt"), "gamma\n").unwrap();
    start(&space, "sp1", repo.path(), None, 8).unwrap();
    comment(&space, &repo, "and this");
    submit::fixture::send(&with_worker(), &space, repo.path(), 9).unwrap();

    let shown = show(&space, "sp1", repo.path()).unwrap();

    let ids: Vec<&str> = shown.threads.iter().map(|it| it.id.as_str()).collect();
    assert_eq!(ids, ["C1", "C2"]);
    let sent: Vec<&str> = shown.submissions.iter().map(|it| it.id.as_str()).collect();
    assert_eq!(sent, ["S2"]);
    let text = shown.to_text();
    let tail: Vec<&str> = text.lines().skip(5).collect();
    assert_eq!(
        tail,
        [
            "earlier rounds: round 1: not read in full, 1 comment",
            "1 thread",
            "  C2 at work.txt:2: and this",
            "    the worker has it to fix",
            "1 thread still open from an earlier round",
            "  C1 at work.txt:2: name this",
            "    the worker left it as it is",
            "    the worker replied `wontfix`: call it `total`",
            "submission S2 asked for fixes on round 2, with C2",
        ]
    );
}

#[test]
fn show_gives_a_later_submission_that_sent_something_in_a_thread_of_the_round() {
    let (_state, repo, space) = answered(Proposal::WillChange);
    decide(&space, &repo, "C1", Action::Fix);
    fs::write(repo.path().join("more.txt"), "gamma\n").unwrap();
    start(&space, "sp1", repo.path(), None, 8).unwrap();
    submit::fixture::send(&with_worker(), &space, repo.path(), 9).unwrap();
    let entries = findings::entries(&space, &worktree_name(repo.path())).unwrap();
    let threads = threads::all(&entries, &std::collections::BTreeSet::new());

    let of_one = submit::of_round(&entries, &threads, 1);

    let ids: Vec<&str> = of_one.iter().map(|it| it.id.as_str()).collect();
    assert_eq!(ids, ["S1", "S2"]);
}

#[test]
fn show_and_diff_list_an_earlier_mark_apart_from_what_is_still_open() {
    use crate::threads::fixture::{found, reply};
    let (_state, repo, space) = found(findings::Severity::Must);
    reply(&space, &repo, "F1", findings::Proposal::Fixed);
    std::fs::write(repo.path().join("more.txt"), "more\n").unwrap();
    start(&space, "sp1", repo.path(), None, 20).unwrap();

    let texts = [
        show(&space, "sp1", repo.path()).unwrap().to_text(),
        crate::diff::of_round(&space, "sp1", repo.path(), None, &[])
            .unwrap()
            .to_text(),
    ];

    for text in texts {
        assert!(
            text.contains("marked fixed by the worker, from an earlier round\n  F1 "),
            "{text}"
        );
        assert!(!text.contains("still open"), "{text}");
    }
}

#[test]
fn show_and_diff_list_an_earlier_settled_thread_apart_from_what_is_still_open() {
    let (_state, repo, space) = answered(Proposal::Fixed);
    std::fs::write(repo.path().join("more.txt"), "more\n").unwrap();
    start(&space, "sp1", repo.path(), None, 20).unwrap();

    let texts = [
        show(&space, "sp1", repo.path()).unwrap().to_text(),
        crate::diff::of_round(&space, "sp1", repo.path(), None, &[])
            .unwrap()
            .to_text(),
    ];

    for text in texts {
        assert!(
            text.contains("settled, from an earlier round\n  C1 "),
            "{text}"
        );
        assert!(!text.contains("still open"), "{text}");
    }
}
