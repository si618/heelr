//! `heelr review show`, and a round left as the latest: the findings, comments, and
//! submissions they list.

use std::assert_matches;

use super::*;
use crate::error::error_of;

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

    assert_eq!(shown.findings.len(), 1);
    assert_eq!(shown.findings[0].finding.id, "F1");
    assert_eq!(shown.reviewers.len(), 3);
    // In the order a round starts them, and without the one that couldn't read it.
    assert_eq!(shown.read_by, [adversary, standards]);
    assert_eq!(unchanged.read_by, shown.read_by);
    assert_eq!(unchanged.outcome, Outcome::Unchanged);
    assert_eq!(unchanged.findings, shown.findings);
    assert_eq!(unchanged.reviewers, shown.reviewers);
    let text = shown.to_text();
    let tail: Vec<&str> = text.lines().skip(3).collect();
    assert_eq!(
        tail,
        [
            "read by `adversary` and `standards`",
            "1 finding",
            "  F1 must (not verified) new.txt:1 fresh is never stale",
            "not reviewed by one reviewer: no diff"
        ]
    );
}

#[test]
fn show_and_an_unchanged_round_list_the_comments_pending_on_the_round() {
    let (state, repo) = (TempDir::new().unwrap(), repository());
    let space = space(&state);
    fs::write(repo.path().join("new.txt"), "fresh\n").unwrap();
    start(&space, "sp1", repo.path(), None, 7).unwrap();
    let said = |line| comments::Said {
        file: Some("new.txt".to_string()),
        line,
        body: "say why".to_string(),
        ..comments::Said::default()
    };
    comments::add(&space, repo.path(), said(Some(1)), 8).unwrap();

    let one = show(&space, "sp1", repo.path()).unwrap();
    comments::add(&space, repo.path(), said(None), 9).unwrap();
    let unchanged = start(&space, "sp1", repo.path(), None, 10).unwrap();

    assert_eq!(one.comments.len(), 1);
    assert_eq!(
        one.to_text().lines().nth(3),
        Some("1 comment pending on the round")
    );
    assert_eq!(unchanged.outcome, Outcome::Unchanged);
    let text = unchanged.to_text();
    let tail: Vec<&str> = text.lines().skip(3).collect();
    assert_eq!(
        tail,
        [
            "2 comments pending on the round",
            "  C1 at new.txt:1: say why",
            "  C2 on new.txt: say why"
        ]
    );
}

#[test]
fn show_lists_a_submission_with_its_comments_apart_from_the_ones_still_pending() {
    let (state, repo) = (TempDir::new().unwrap(), repository());
    let space = space(&state);
    fs::write(repo.path().join("new.txt"), "fresh\n").unwrap();
    start(&space, "sp1", repo.path(), None, 7).unwrap();
    let said = |line| comments::Said {
        file: Some("new.txt".to_string()),
        line,
        body: "say why".to_string(),
        ..comments::Said::default()
    };
    comments::add(&space, repo.path(), said(Some(1)), 8).unwrap();
    let submitted = submit::Said {
        round: None,
        verdict: submit::Verdict::RequestChanges,
        body: Some("split it".to_string()),
    };
    let hc = crate::reviewer::fixture::shell();
    submit::submit(&hc, &space, "sp1", repo.path(), submitted, 9).unwrap();
    comments::add(&space, repo.path(), said(None), 10).unwrap();

    let shown = show(&space, "sp1", repo.path()).unwrap();

    assert_eq!(shown.submissions.len(), 1);
    let text = shown.to_text();
    let tail: Vec<&str> = text.lines().skip(3).collect();
    assert_eq!(
        tail,
        [
            "1 comment pending on the round",
            "  C2 on new.txt: say why",
            "submission S1 asked for changes on round 1, with C1: split it",
            "  C1 at new.txt:1: say why"
        ]
    );
}

#[test]
fn an_unchanged_round_lists_a_submission_as_show_does() {
    let (state, repo) = (TempDir::new().unwrap(), repository());
    let space = space(&state);
    fs::write(repo.path().join("new.txt"), "fresh\n").unwrap();
    start(&space, "sp1", repo.path(), None, 7).unwrap();
    let said = comments::Said {
        file: Some("new.txt".to_string()),
        line: Some(1),
        body: "say why".to_string(),
        ..comments::Said::default()
    };
    comments::add(&space, repo.path(), said, 8).unwrap();
    let submitted = submit::Said {
        round: None,
        verdict: submit::Verdict::Comment,
        body: None,
    };
    let hc = crate::reviewer::fixture::shell();
    submit::submit(&hc, &space, "sp1", repo.path(), submitted, 9).unwrap();

    let shown = show(&space, "sp1", repo.path()).unwrap();
    let unchanged = start(&space, "sp1", repo.path(), None, 10).unwrap();

    assert_eq!(unchanged.outcome, Outcome::Unchanged);
    assert_eq!(unchanged.submissions, shown.submissions);
    let text = unchanged.to_text();
    let tail: Vec<&str> = text.lines().skip(3).collect();
    assert_eq!(
        tail,
        [
            "submission S1 commented on round 1, with C1",
            "  C1 at new.txt:1: say why"
        ]
    );
}

#[test]
fn show_and_an_unchanged_round_list_a_comment_still_pending_on_an_earlier_round() {
    let (state, repo) = (TempDir::new().unwrap(), repository());
    let space = space(&state);
    fs::write(repo.path().join("new.txt"), "fresh\n").unwrap();
    start(&space, "sp1", repo.path(), None, 7).unwrap();
    let said = comments::Said {
        file: Some("new.txt".to_string()),
        line: Some(1),
        body: "say why".to_string(),
        ..comments::Said::default()
    };
    comments::add(&space, repo.path(), said, 8).unwrap();
    fs::write(repo.path().join("more.txt"), "later\n").unwrap();
    start(&space, "sp1", repo.path(), None, 9).unwrap();

    let shown = show(&space, "sp1", repo.path()).unwrap();
    let unchanged = start(&space, "sp1", repo.path(), None, 10).unwrap();

    assert_eq!(shown.comments, []);
    assert_eq!(shown.pending_before.len(), 1);
    assert_eq!(unchanged.pending_before, shown.pending_before);
    let text = shown.to_text();
    let tail: Vec<&str> = text.lines().skip(4).collect();
    assert_eq!(
        tail,
        [
            "1 comment pending from an earlier round, to go with the next submission",
            "  C1 at new.txt:1: say why, as round 1 froze it"
        ]
    );
}

#[test]
fn show_lists_the_workers_latest_answer_under_its_comment() {
    let (state, repo) = (TempDir::new().unwrap(), repository());
    let space = space(&state);
    fs::write(repo.path().join("new.txt"), "fresh\n").unwrap();
    start(&space, "sp1", repo.path(), None, 7).unwrap();
    let said = |line| comments::Said {
        file: Some("new.txt".to_string()),
        line,
        body: "say why".to_string(),
        ..comments::Said::default()
    };
    comments::add(&space, repo.path(), said(Some(1)), 8).unwrap();
    let submitted = submit::Said {
        round: None,
        verdict: submit::Verdict::Comment,
        body: None,
    };
    let hc = crate::reviewer::fixture::shell();
    submit::submit(&hc, &space, "sp1", repo.path(), submitted, 9).unwrap();
    comments::add(&space, repo.path(), said(None), 10).unwrap();
    let answer = |id: &str, proposes, note: &str, at| {
        findings::reply(&space, repo.path(), id, proposes, note, at).unwrap();
    };
    answer("C1", findings::Proposal::Fixed, "said why", 11);
    answer("C1", findings::Proposal::Wontfix, "the name says why", 12);

    let shown = show(&space, "sp1", repo.path()).unwrap();

    assert_eq!(shown.replies.len(), 2);
    let text = shown.to_text();
    let tail: Vec<&str> = text.lines().skip(3).collect();
    assert_eq!(
        tail,
        [
            "1 comment pending on the round",
            "  C2 on new.txt: say why",
            "submission S1 commented on round 1, with C1",
            "  C1 at new.txt:1: say why",
            "    the worker proposes wontfix: the name says why"
        ]
    );
}

#[test]
fn show_lists_your_mark_under_the_answer_it_is_on() {
    let (state, repo) = (TempDir::new().unwrap(), repository());
    let space = space(&state);
    fs::write(repo.path().join("new.txt"), "fresh\n").unwrap();
    start(&space, "sp1", repo.path(), None, 7).unwrap();
    for body in ["say why", "name this"] {
        let said = comments::Said {
            file: Some("new.txt".to_string()),
            body: body.to_string(),
            ..comments::Said::default()
        };
        comments::add(&space, repo.path(), said, 8).unwrap();
        let answered = findings::Proposal::Answered;
        let id = if body == "say why" { "C1" } else { "C2" };
        findings::reply(&space, repo.path(), id, answered, "it's new", 9).unwrap();
    }
    let down = Some(crate::marks::Mark::Down);
    crate::marks::give(&space, repo.path(), "C2", down, 10).unwrap();

    let shown = show(&space, "sp1", repo.path()).unwrap();

    let text = shown.to_text();
    let tail: Vec<&str> = text.lines().skip(4).collect();
    assert_eq!(
        tail,
        [
            "  C1 on new.txt: say why",
            "    the worker proposes answered: it's new",
            "  C2 on new.txt: name this",
            "    the worker proposes answered: it's new",
            "    you marked it 👎"
        ]
    );
}

#[test]
fn show_gives_each_reply_and_the_findings_declined_in_an_earlier_round() {
    let (state, repo) = (TempDir::new().unwrap(), repository());
    let space = space(&state);
    fs::write(repo.path().join("new.txt"), "fresh\n").unwrap();
    start(&space, "sp1", repo.path(), None, 7).unwrap();
    findings::record(&space, repo.path(), None, a_finding(), 8).unwrap();
    let wontfix = findings::Proposal::Wontfix;
    findings::reply(&space, repo.path(), "F1", wontfix, "one writer", 9).unwrap();
    fs::write(repo.path().join("more.txt"), "later\n").unwrap();
    start(&space, "sp1", repo.path(), None, 10).unwrap();
    let later = findings::Report {
        file: "more.txt".to_string(),
        ..a_finding()
    };
    findings::record(&space, repo.path(), None, later, 11).unwrap();
    let fixed = findings::Proposal::Fixed;
    findings::reply(&space, repo.path(), "F2", fixed, "locks it", 12).unwrap();

    let shown = show(&space, "sp1", repo.path()).unwrap();
    let unchanged = start(&space, "sp1", repo.path(), None, 13).unwrap();

    assert_eq!(shown.declined.len(), 1);
    assert_eq!(shown.declined[0].finding.id, "F1");
    assert_eq!(unchanged.declined, shown.declined);
    let text = shown.to_text();
    let tail: Vec<&str> = text.lines().skip(4).collect();
    assert_eq!(
        tail,
        [
            "1 finding",
            "  F2 must (not verified) more.txt:1 fresh is never stale",
            "    the worker proposes fixed: locks it",
            "1 finding declined by the worker in an earlier round",
            "  F1 must (not verified) new.txt:1 fresh is never stale",
            "    the worker proposes wontfix: one writer"
        ]
    );
}

#[test]
fn show_lists_an_earlier_rounds_note_that_a_later_round_did_not_record_again() {
    let (state, repo) = (TempDir::new().unwrap(), repository());
    let space = space(&state);
    fs::write(repo.path().join("new.txt"), "fresh\n").unwrap();
    start(&space, "sp1", repo.path(), None, 7).unwrap();
    let note = || findings::Report {
        severity: findings::Severity::Note,
        summary: "nobody checked fresh's version".to_string(),
        ..a_finding()
    };
    findings::record(&space, repo.path(), None, note(), 8).unwrap();
    let answered = findings::Proposal::Answered;
    findings::reply(&space, repo.path(), "F1", answered, "2.3 is current", 8).unwrap();
    fs::write(repo.path().join("more.txt"), "later\n").unwrap();
    start(&space, "sp1", repo.path(), None, 9).unwrap();
    let again = findings::record(&space, repo.path(), None, note(), 10).unwrap();

    let shown = show(&space, "sp1", repo.path()).unwrap();
    let unchanged = start(&space, "sp1", repo.path(), None, 11).unwrap();

    assert_eq!(again.finding, None);
    assert_eq!(shown.findings, []);
    assert_eq!(shown.notes_before.len(), 1);
    assert_eq!(shown.notes_before[0].finding.id, "F1");
    assert_eq!(unchanged.notes_before, shown.notes_before);
    let text = shown.to_text();
    let tail: Vec<&str> = text.lines().skip(4).collect();
    assert_eq!(
        tail,
        [
            "1 note from an earlier round, which no verifier judges",
            "  F1 note (not verified) new.txt:1 nobody checked fresh's version, as round 1 froze it",
            "    the worker proposes answered: 2.3 is current",
        ]
    );
}

#[test]
fn show_lists_a_finding_declined_in_the_latest_round_once() {
    let (state, repo) = (TempDir::new().unwrap(), repository());
    let space = space(&state);
    fs::write(repo.path().join("new.txt"), "fresh\n").unwrap();
    start(&space, "sp1", repo.path(), None, 7).unwrap();
    findings::record(&space, repo.path(), None, a_finding(), 8).unwrap();
    let wontfix = findings::Proposal::Wontfix;
    findings::reply(&space, repo.path(), "F1", wontfix, "one writer", 9).unwrap();

    let shown = show(&space, "sp1", repo.path()).unwrap();

    assert_eq!(shown.findings.len(), 1);
    assert_eq!(shown.declined, []);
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
    let tail: Vec<&str> = text.lines().skip(3).collect();
    assert_eq!(
        tail,
        [
            "submission S1 asked for changes on round 1, with C1",
            "  not sent yet: run `fix-anchors` was blocked, and the space's watcher sends it once the worker isn't",
            "  C1 at work.txt:2: name this"
        ]
    );
    assert_eq!(unchanged.waiting, shown.waiting);
}

#[test]
fn show_lists_the_whole_thread_of_a_comment_you_followed_up_on() {
    let (state, repo) = (TempDir::new().unwrap(), repository());
    let space = space(&state);
    fs::write(repo.path().join("new.txt"), "fresh\n").unwrap();
    start(&space, "sp1", repo.path(), None, 7).unwrap();
    for body in ["say why", "name this"] {
        let said = comments::Said {
            file: Some("new.txt".to_string()),
            body: body.to_string(),
            ..comments::Said::default()
        };
        comments::add(&space, repo.path(), said, 8).unwrap();
    }
    let reply = |id: &str, note: &str| {
        let answered = findings::Proposal::Answered;
        findings::reply(&space, repo.path(), id, answered, note, 9).unwrap();
    };
    reply("C1", "first");
    reply("C1", "second");
    reply("C2", "it's new");
    crate::follow_ups::add(&space, repo.path(), "C2", "new since\nwhen?", 10).unwrap();
    reply("C2", "since round 1");
    let down = Some(crate::marks::Mark::Down);
    crate::marks::give(&space, repo.path(), "C2", down, 11).unwrap();

    let shown = show(&space, "sp1", repo.path()).unwrap();

    let text = shown.to_text();
    let tail: Vec<&str> = text.lines().skip(4).collect();
    assert_eq!(
        tail,
        [
            "  C1 on new.txt: say why",
            "    the worker proposes answered: second",
            "  C2 on new.txt: name this",
            "    the worker proposes answered: it's new",
            "    the worker proposes answered: since round 1",
            "    you marked it 👎",
            "    you followed up (pending): new since when?"
        ]
    );
    let json = serde_json::to_value(&shown).unwrap();
    assert_eq!(json["follow_ups"][0]["on"], "C2");
}

#[test]
fn show_lists_your_mark_and_your_follow_up_under_a_finding() {
    let (state, repo) = (TempDir::new().unwrap(), repository());
    let space = space(&state);
    fs::write(repo.path().join("new.txt"), "fresh\nstale\n").unwrap();
    start(&space, "sp1", repo.path(), None, 7).unwrap();
    for line in [1, 2] {
        let report = findings::Report {
            reviewer: findings::Reviewer::Standards,
            file: "new.txt".to_string(),
            line,
            end_line: None,
            severity: findings::Severity::Should,
            summary: "never read".to_string(),
            failure_scenario: "a caller gets nothing".to_string(),
            evidence: None,
            instances: Vec::new(),
        };
        findings::record(&space, repo.path(), None, report, 8).unwrap();
    }
    let fixed = findings::Proposal::Fixed;
    findings::reply(&space, repo.path(), "F2", fixed, "read it", 9).unwrap();
    for id in ["F1", "F2"] {
        let down = Some(crate::marks::Mark::Down);
        crate::marks::give(&space, repo.path(), id, down, 10).unwrap();
    }
    crate::follow_ups::add(&space, repo.path(), "F1", "main reads it", 11).unwrap();

    let shown = show(&space, "sp1", repo.path()).unwrap();

    let text = shown.to_text();
    let tail: Vec<&str> = text.lines().skip(4).collect();
    assert_eq!(
        tail,
        [
            "  F1 should (not verified) new.txt:1 never read",
            "    you marked the finding 👎: you dispute it, so the worker is told not to fix it",
            "    you followed up (pending): main reads it",
            "  F2 should (not verified) new.txt:2 never read",
            "    the worker proposes fixed: read it",
            "    you marked it 👎"
        ]
    );
}

#[test]
fn show_says_a_thumb_up_tells_the_worker_to_fix_a_finding_it_was_not_handed() {
    let (state, repo) = (TempDir::new().unwrap(), repository());
    let space = space(&state);
    fs::write(repo.path().join("new.txt"), "fresh\n").unwrap();
    start(&space, "sp1", repo.path(), None, 7).unwrap();
    findings::record(&space, repo.path(), None, a_finding(), 8).unwrap();
    let up = Some(crate::marks::Mark::Up);
    crate::marks::give(&space, repo.path(), "F1", up, 9).unwrap();
    let worktree = worktree_name(&crate::git::root(repo.path()).unwrap());

    let not_handed = show(&space, "sp1", repo.path()).unwrap().to_text();
    crate::state::write_whole(&space.fixes(&worktree, 1), "### F1: must\n").unwrap();
    let handed = show(&space, "sp1", repo.path()).unwrap().to_text();

    assert_eq!(
        not_handed.lines().last().unwrap(),
        "    you marked the finding 👍: the worker is told to fix it"
    );
    assert_eq!(
        handed.lines().last().unwrap(),
        "    you marked the finding 👍"
    );
}

#[test]
fn show_names_the_submission_that_sent_your_mark() {
    let (state, repo) = (TempDir::new().unwrap(), repository());
    let space = space(&state);
    fs::write(repo.path().join("new.txt"), "fresh\n").unwrap();
    start(&space, "sp1", repo.path(), None, 7).unwrap();
    findings::record(&space, repo.path(), None, a_finding(), 8).unwrap();
    let down = Some(crate::marks::Mark::Down);
    crate::marks::give(&space, repo.path(), "F1", down, 9).unwrap();
    let submitted = submit::Said {
        round: None,
        verdict: submit::Verdict::Comment,
        body: None,
    };
    let hc = crate::reviewer::fixture::shell();
    submit::submit(&hc, &space, "sp1", repo.path(), submitted, 10).unwrap();

    let shown = show(&space, "sp1", repo.path()).unwrap().to_text();

    assert_eq!(
        shown.lines().find(|line| line.contains("you marked")),
        Some(
            "    you marked the finding 👎: you dispute it, so the worker is told not to fix it, sent in submission S1"
        )
    );
}
