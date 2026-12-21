//! The threads of a round: the findings on a line, the worker's replies, and what was
//! declined.

use std::assert_matches;

use super::*;
use crate::error::error_of;

#[test]
fn reply_records_what_the_worker_proposes_with_its_note() {
    let (_state, repo, space) = reviewed();
    let worktree = review_of(&space, repo.path()).unwrap().0;
    record(&space, repo.path(), None, report(2), 5).unwrap();

    let replied = reply(
        &space,
        repo.path(),
        "F1",
        Proposal::Wontfix,
        " main reads beta ",
        6,
    )
    .unwrap();

    let said = Reply {
        on: "F1".to_string(),
        at: 6,
        proposes: Proposal::Wontfix,
        note: "main reads beta".to_string(),
    };
    assert_eq!(replied.reply, said);
    let logged = fs::read_to_string(space.threads(&worktree).path()).unwrap();
    assert_eq!(
        logged.lines().last().unwrap(),
        r#"{"record":"reply","on":"F1","at":6,"proposes":"wontfix","note":"main reads beta"}"#
    );
    assert_eq!(threads(&space, &worktree, 1).unwrap().0[0].replies, [said]);
}

#[test]
fn a_reply_logged_before_comments_could_be_answered_is_still_read() {
    let line = r#"{"record":"reply","finding":"F1","at":6,"proposes":"fixed","note":"reads it"}"#;

    let entry: Entry = serde_json::from_str(line).unwrap();

    let reply = Reply {
        on: "F1".to_string(),
        at: 6,
        proposes: Proposal::Fixed,
        note: "reads it".to_string(),
    };
    assert_eq!(entry, Entry::Reply(reply));
}

#[test]
fn reply_refuses_a_finding_that_was_never_recorded() {
    let (_state, repo, space) = reviewed();

    let result = reply(&space, repo.path(), "F7", Proposal::Fixed, "reads it", 6);

    assert_matches!(error_of(&result), Some(Error::NoFinding { id, .. }) if id == "F7");
}

#[test]
fn reply_refuses_a_note_that_says_nothing() {
    let (_state, repo, space) = reviewed();
    let worktree = review_of(&space, repo.path()).unwrap().0;
    record(&space, repo.path(), None, report(2), 5).unwrap();

    let result = reply(&space, repo.path(), "F1", Proposal::Fixed, "  ", 6);

    assert_matches!(
        error_of(&result),
        Some(Error::FindingIncomplete { what: "note" })
    );
    assert_eq!(threads(&space, &worktree, 1).unwrap().0[0].replies, []);
}

#[test]
fn replied_to_text_says_the_engineer_decides_a_wontfix() {
    let replied = |proposes| Replied {
        schema: review::SCHEMA,
        reply: Reply {
            on: "F1".to_string(),
            at: 6,
            proposes,
            note: "main reads beta".to_string(),
        },
    };

    let texts = [
        replied(Proposal::Fixed).to_text(),
        replied(Proposal::Wontfix).to_text(),
        replied(Proposal::Answered).to_text(),
    ];

    assert_eq!(
        texts,
        [
            "recorded your reply on F1: you propose fixed",
            "recorded your reply on F1: you propose wontfix, and the engineer decides",
            "recorded your reply on F1: you propose answered"
        ]
    );
}

#[test]
fn threads_holds_the_replies_on_every_finding_of_a_line_and_the_latest_decides() {
    let (_state, repo, space) = reviewed();
    let worktree = review_of(&space, repo.path()).unwrap().0;
    record(&space, repo.path(), None, report(2), 5).unwrap();
    let graver = Report {
        severity: Severity::Must,
        ..report(2)
    };
    record(&space, repo.path(), None, graver, 5).unwrap();
    reply(
        &space,
        repo.path(),
        "F1",
        Proposal::Fixed,
        "reads it now",
        8,
    )
    .unwrap();
    reply(
        &space,
        repo.path(),
        "F2",
        Proposal::Wontfix,
        "main reads it",
        7,
    )
    .unwrap();

    let (threads, _) = threads(&space, &worktree, 1).unwrap();

    let notes: Vec<&str> = threads[0]
        .replies
        .iter()
        .map(|reply| reply.note.as_str())
        .collect();
    assert_eq!(notes, ["main reads it", "reads it now"]);
    assert!(!threads[0].declined());
    assert_eq!(
        threads[0].reply_line().as_deref(),
        Some("the worker proposes fixed: reads it now")
    );
}

#[test]
fn declined_is_so_only_while_the_latest_reply_proposes_wontfix() {
    let (_state, repo, space) = reviewed();
    let worktree = review_of(&space, repo.path()).unwrap().0;
    record(&space, repo.path(), None, report(2), 5).unwrap();
    let of_thread = || threads(&space, &worktree, 1).unwrap().0.remove(0);

    let unanswered = of_thread().declined();
    reply(
        &space,
        repo.path(),
        "F1",
        Proposal::Fixed,
        "reads it now",
        6,
    )
    .unwrap();
    let fixed = of_thread().declined();
    reply(
        &space,
        repo.path(),
        "F1",
        Proposal::Wontfix,
        "main reads it",
        7,
    )
    .unwrap();
    let declined = of_thread().declined();

    assert_eq!((unanswered, fixed, declined), (false, false, true));
    assert_eq!(
        of_thread().reply_line().as_deref(),
        Some("the worker proposes wontfix: main reads it")
    );
}

#[test]
fn declined_lists_the_threads_of_every_round_that_the_worker_declined() {
    let (_state, repo, space) = reviewed();
    let worktree = review_of(&space, repo.path()).unwrap().0;
    record(&space, repo.path(), None, report(1), 5).unwrap();
    record(&space, repo.path(), None, report(2), 5).unwrap();
    fs::write(repo.path().join("more.txt"), "epsilon\n").unwrap();
    review::start(&space, "sp1", repo.path(), None, 6).unwrap();
    let later = Report {
        file: "more.txt".to_string(),
        ..report(1)
    };
    record(&space, repo.path(), None, later, 7).unwrap();
    reply(
        &space,
        repo.path(),
        "F1",
        Proposal::Wontfix,
        "alpha stays",
        8,
    )
    .unwrap();
    reply(
        &space,
        repo.path(),
        "F2",
        Proposal::Fixed,
        "reads it now",
        8,
    )
    .unwrap();
    reply(
        &space,
        repo.path(),
        "F3",
        Proposal::Wontfix,
        "epsilon stays",
        9,
    )
    .unwrap();

    let declined = declined(&space, &worktree).unwrap();

    let ids: Vec<&str> = declined
        .iter()
        .map(|thread| thread.finding.id.as_str())
        .collect();
    assert_eq!(ids, ["F1", "F3"]);
}

#[test]
fn threads_makes_one_thread_of_the_findings_on_a_line_and_shows_the_most_serious() {
    let (_state, repo, space) = reviewed();
    let worktree = review_of(&space, repo.path()).unwrap().0;
    record(&space, repo.path(), None, report(2), 5).unwrap();
    let graver = Report {
        reviewer: Reviewer::Security,
        severity: Severity::Must,
        ..report(2)
    };
    record(&space, repo.path(), None, graver, 6).unwrap();
    record(&space, repo.path(), None, report(3), 7).unwrap();
    vote(&space, repo.path(), "F1", true, "traced it", false, 8).unwrap();
    vote(&space, repo.path(), "F2", true, "traced it too", false, 9).unwrap();

    let (threads, done) = threads(&space, &worktree, 1).unwrap();

    assert_eq!(threads.len(), 2);
    assert_eq!(threads[0].finding.id, "F2");
    assert_eq!(threads[0].finding.severity, Severity::Must);
    assert_eq!(threads[0].merged, ["F1"]);
    assert_eq!(threads[0].verdict, Verdict::Confirmed);
    let voted: Vec<&str> = threads[0]
        .votes
        .iter()
        .map(|vote| vote.finding.as_str())
        .collect();
    assert_eq!(voted, ["F1", "F2"]);
    assert_eq!(threads[1].finding.id, "F3");
    assert_eq!(threads[1].verdict, Verdict::Unverified);
    assert_eq!(done, []);
}

#[test]
fn threads_waits_for_a_verdict_on_a_more_serious_finding_that_joins_a_judged_line() {
    let (_state, repo, space) = reviewed();
    let worktree = review_of(&space, repo.path()).unwrap().0;
    let note = Report {
        severity: Severity::Note,
        ..report(2)
    };
    record(&space, repo.path(), None, note, 2).unwrap();
    vote(&space, repo.path(), "F1", false, "it's read", false, 3).unwrap();
    let must = Report {
        reviewer: Reviewer::Security,
        severity: Severity::Must,
        ..report(2)
    };
    record(&space, repo.path(), None, must, 4).unwrap();

    let (threads, _) = threads(&space, &worktree, 1).unwrap();

    assert_eq!(threads.len(), 1);
    assert_eq!(threads[0].finding.id, "F2");
    assert_eq!(threads[0].verdict, Verdict::Unverified);
    assert_eq!(
        threads[0].votes.len(),
        1,
        "the thread still holds F1's vote"
    );
}
