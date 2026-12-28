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
        commit: None,
        unasked: false,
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
        commit: None,
        unasked: false,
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
            commit: None,
            unasked: false,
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
    vote(&space, repo.path(), "F1", true, "traced it", false, 6).unwrap();
    vote_same(&space, &repo, "F2", "F1", true);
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
}

/// Round 1 with two findings on line 2, `F1` and the more serious `F2`.
fn two_on_a_line() -> (TempDir, TempDir, Space) {
    let (state, repo, space) = reviewed();
    record(&space, repo.path(), None, report(2), 5).unwrap();
    let graver = Report {
        reviewer: Reviewer::Security,
        severity: Severity::Must,
        ..report(2)
    };
    record(&space, repo.path(), None, graver, 6).unwrap();
    (state, repo, space)
}

/// Each thread of round 1: the finding it shows, those it stands for, and its verdict.
fn shown(space: &Space, repo: &TempDir) -> Vec<(String, String, Verdict)> {
    let worktree = review_of(space, repo.path()).unwrap().0;
    let (threads, _) = threads(space, &worktree, 1).unwrap();
    threads
        .into_iter()
        .map(|it| (it.finding.id, it.merged.join(" "), it.verdict))
        .collect()
}

fn alone(id: &str, verdict: Verdict) -> (String, String, Verdict) {
    (id.to_string(), String::new(), verdict)
}

#[test]
fn threads_judges_each_of_two_findings_on_a_line_apart() {
    let (_state, repo, space) = two_on_a_line();

    let before = shown(&space, &repo);
    vote(&space, repo.path(), "F1", true, "traced it", false, 7).unwrap();
    vote(&space, repo.path(), "F2", false, "it's guarded", false, 8).unwrap();
    let after = shown(&space, &repo);

    let waits = Verdict::Unverified;
    assert_eq!(before, [alone("F1", waits), alone("F2", waits)]);
    assert_eq!(
        after,
        [
            alone("F1", Verdict::Confirmed),
            alone("F2", Verdict::Rejected)
        ]
    );
}

#[test]
fn threads_makes_one_thread_of_two_findings_the_verifier_says_are_one_defect() {
    let (_state, repo, space) = two_on_a_line();
    let worktree = review_of(&space, repo.path()).unwrap().0;
    vote(&space, repo.path(), "F1", true, "traced it", false, 7).unwrap();

    vote_same(&space, &repo, "F2", "F1", true);

    let one = ("F2".to_string(), "F1".to_string(), Verdict::Confirmed);
    assert_eq!(shown(&space, &repo), [one]);
    assert_eq!(threads(&space, &worktree, 1).unwrap().0[0].votes.len(), 2);
}

#[test]
fn threads_joins_a_third_finding_to_one_that_another_already_stands_for() {
    let (_state, repo, space) = two_on_a_line();
    record(&space, repo.path(), None, report(2), 7).unwrap();
    vote(&space, repo.path(), "F1", true, "traced it", false, 8).unwrap();
    vote_same(&space, &repo, "F2", "F1", true);

    vote_same(&space, &repo, "F3", "F1", true);

    let one = ("F2".to_string(), "F1 F3".to_string(), Verdict::Confirmed);
    assert_eq!(shown(&space, &repo), [one]);
}

#[test]
fn threads_joins_two_findings_only_when_both_were_judged_and_alike() {
    // The two votes that give each verdict, as real and there before the change.
    let verdicts = [
        [(true, false), (true, false)],
        [(true, true), (true, true)],
        [(false, false), (false, false)],
        [(true, false), (false, false)],
    ];
    let threads_with = |first: [(bool, bool); 2], second: [(bool, bool); 2]| {
        let (_state, repo, space) = two_on_a_line();
        let worktree = review_of(&space, repo.path()).unwrap().0;
        ask(&space, &worktree, 1, 2).unwrap();
        for (id, same_as, votes) in [("F1", None, first), ("F2", Some("F1"), second)] {
            for (real, before) in votes {
                let vote = Vote {
                    finding: id.to_string(),
                    same_as: same_as.map(str::to_string),
                    ..a_vote(real, before)
                };
                cast(&space, repo.path(), vote).unwrap();
            }
        }
        shown(&space, &repo).len()
    };

    let counts = verdicts.map(|first| verdicts.map(|second| threads_with(first, second)));

    // Confirmed, pre-existing, rejected, and not verified, each way.
    assert_eq!(
        counts,
        [[1, 2, 2, 2], [2, 1, 2, 2], [2, 2, 1, 2], [2, 2, 2, 2]]
    );
}

#[test]
fn threads_joins_two_findings_only_when_most_verifiers_say_they_are_one_defect() {
    let (_state, repo, space) = two_on_a_line();
    let worktree = review_of(&space, repo.path()).unwrap().0;
    ask(&space, &worktree, 1, 3).unwrap();
    for id in ["F1", "F1", "F1", "F2"] {
        vote(&space, repo.path(), id, true, "traced it", false, 7).unwrap();
    }

    vote_same(&space, &repo, "F2", "F1", true);
    let by_one = shown(&space, &repo).len();
    vote_same(&space, &repo, "F2", "F1", true);
    let by_two = shown(&space, &repo).len();

    assert_eq!((by_one, by_two), (2, 1));
}

#[test]
fn is_in_holds_when_any_finding_of_a_joined_thread_was_known() {
    let (_state, repo, space) = two_on_a_line();
    let worktree = review_of(&space, repo.path()).unwrap().0;
    vote(&space, repo.path(), "F1", true, "traced it", false, 7).unwrap();
    vote_same(&space, &repo, "F2", "F1", true);
    let thread = threads(&space, &worktree, 1).unwrap().0.remove(0);
    let mut older = thread.clone();
    older.finding.apart = false;
    let known = |ids: &[&str]| ids.iter().map(ToString::to_string).collect();

    let is_in = |thread: &Judged| {
        [["F2"].as_slice(), &["F1"], &["F3"], &[]].map(|ids| thread.is_in(&known(ids)))
    };

    assert_eq!(thread.finding.id, "F2");
    assert_eq!(is_in(&thread), [true, true, false, false]);
    assert_eq!(is_in(&older), [true, false, false, false]);
}

#[test]
fn threads_of_an_older_log_still_makes_one_thread_of_the_findings_on_a_line() {
    let (_state, repo, space) = two_on_a_line();
    let worktree = review_of(&space, repo.path()).unwrap().0;
    let path = space.threads(&worktree).path().to_path_buf();
    let log = fs::read_to_string(&path).unwrap();
    fs::write(&path, log.replace(r#","apart":true"#, "")).unwrap();

    let one = ("F2".to_string(), "F1".to_string(), Verdict::Unverified);
    assert_eq!(shown(&space, &repo), [one]);
}
