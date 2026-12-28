//! `heelr review vote`, and the verdict the votes on a finding come to.

use std::assert_matches;

use super::*;
use crate::error::error_of;
use crate::reviewer::fixture::name_of;

#[test]
fn vote_gives_the_verdict_the_votes_come_to() {
    let (_state, repo, space) = reviewed();
    record(&space, repo.path(), None, report(2), 5).unwrap();

    let voted = vote(&space, repo.path(), "F1", true, "traced it", false, 6).unwrap();

    assert_eq!(voted.finding, "F1");
    assert_eq!(voted.verdict, Verdict::Confirmed);
    assert_eq!(voted.votes, 1);
}

#[test]
fn cast_joins_a_finding_only_to_one_a_verifier_judges_before_it_on_its_line() {
    let (_state, repo, space) = reviewed();
    let note = Report {
        severity: Severity::Note,
        ..report(2)
    };
    for on in [note, report(1), report(2), report(2)] {
        record(&space, repo.path(), None, on, 5).unwrap();
    }

    let refused = ["F1", "F2", "F3", "F4"].map(|other| {
        let vote = Vote {
            finding: "F3".to_string(),
            same_as: Some(other.to_string()),
            ..a_vote(true, false)
        };
        let error = cast(&space, repo.path(), vote).unwrap_err();
        error.root_cause().to_string()
    });
    vote_same(&space, &repo, "F4", "F3", true);

    assert_eq!(
        refused,
        ["F1", "F2", "F3", "F4"].map(|other| format!(
            "{other} isn't a finding recorded before F3 on the line F3 starts on"
        ))
    );
}

#[test]
fn vote_refuses_a_finding_that_was_never_recorded() {
    let (_state, repo, space) = reviewed();

    let result = vote(&space, repo.path(), "F7", true, "traced it", false, 6);

    assert_matches!(error_of(&result), Some(Error::NoFinding { id, .. }) if id == "F7");
}

#[test]
fn verdict_needs_more_than_half_of_the_verifiers_asked() {
    let (yes, no, before) = (
        a_vote(true, false),
        a_vote(false, false),
        a_vote(true, true),
    );

    let verdicts = [
        verdict(&[], 1),
        verdict(std::slice::from_ref(&yes), 1),
        verdict(std::slice::from_ref(&no), 1),
        verdict(std::slice::from_ref(&yes), 3),
        verdict(&[yes.clone(), yes.clone(), no.clone()], 3),
        verdict(&[yes.clone(), no.clone(), no.clone()], 3),
        verdict(&[yes.clone(), no.clone()], 1),
        verdict(std::slice::from_ref(&before), 1),
        verdict(&[before.clone(), yes.clone(), no], 3),
        verdict(&[before.clone(), before, yes], 3),
    ];

    assert_eq!(
        verdicts,
        [
            Verdict::Unverified,
            Verdict::Confirmed,
            Verdict::Rejected,
            Verdict::Unverified,
            Verdict::Confirmed,
            Verdict::Rejected,
            Verdict::Unverified,
            Verdict::PreExisting,
            Verdict::Confirmed,
            Verdict::PreExisting,
        ]
    );
}

#[test]
fn vote_counts_against_the_verifiers_asked_for_the_findings_round() {
    let (_state, repo, space) = reviewed();
    record(&space, repo.path(), None, report(2), 5).unwrap();
    ask(&space, &name_of(&repo), 1, 3).unwrap();

    let first = vote(&space, repo.path(), "F1", true, "traced it", false, 6).unwrap();
    let second = vote(&space, repo.path(), "F1", true, "traced it too", false, 7).unwrap();

    assert_eq!(first.verdict, Verdict::Unverified);
    assert_eq!(second.verdict, Verdict::Confirmed);
    assert_eq!(second.votes, 2);
}

#[test]
fn threads_judge_a_round_by_the_verifiers_asked_for_it_and_no_other_rounds() {
    let (_state, repo, space) = reviewed();
    record(&space, repo.path(), None, report(2), 5).unwrap();
    vote(&space, repo.path(), "F1", true, "traced it", false, 6).unwrap();
    let name = name_of(&repo);

    ask(&space, &name, 2, 3).unwrap();
    let another_rounds = threads(&space, &name, 1).unwrap().0[0].verdict;
    ask(&space, &name, 1, 3).unwrap();
    let its_own = threads(&space, &name, 1).unwrap().0[0].verdict;

    assert_eq!(another_rounds, Verdict::Confirmed);
    assert_eq!(its_own, Verdict::Unverified);
}

#[test]
fn ask_records_a_rounds_count_once_and_the_latest_decides() {
    let (_state, repo, space) = reviewed();
    record(&space, repo.path(), None, report(2), 5).unwrap();
    vote(&space, repo.path(), "F1", true, "traced it", false, 6).unwrap();
    let name = name_of(&repo);
    let records = || {
        let log: Vec<Entry> = space.threads(&name).read().unwrap().records;
        log.into_iter()
            .filter_map(|entry| match entry {
                Entry::Verifiers(asked) => Some((asked.round, asked.verifiers)),
                _ => None,
            })
            .collect::<Vec<_>>()
    };

    ask(&space, &name, 1, 1).unwrap();
    let unchanged = records();
    ask(&space, &name, 1, 3).unwrap();
    ask(&space, &name, 1, 3).unwrap();
    let raised = threads(&space, &name, 1).unwrap().0[0].verdict;
    ask(&space, &name, 1, 1).unwrap();
    let lowered = threads(&space, &name, 1).unwrap().0[0].verdict;

    assert_eq!(unchanged, []);
    assert_eq!(records(), [(1, 3), (1, 1)]);
    assert_eq!(raised, Verdict::Unverified);
    assert_eq!(lowered, Verdict::Confirmed);
}

#[test]
fn verdict_is_cant_tell_only_once_the_missing_votes_can_make_no_majority() {
    let unsure = || Vote {
        unsure: true,
        ..a_vote(false, false)
    };
    let (yes, no) = (|| a_vote(true, false), || a_vote(false, false));
    let cases = [
        // Every vote is in.
        (vec![unsure()], 1, Verdict::CantTell),
        (vec![yes(), no(), unsure()], 3, Verdict::CantTell),
        (vec![unsure(), unsure(), no()], 3, Verdict::CantTell),
        (vec![yes(), unsure(), yes()], 3, Verdict::Confirmed),
        (vec![no(), unsure(), no()], 3, Verdict::Rejected),
        // The missing votes could decide.
        (vec![unsure()], 3, Verdict::Unverified),
        (vec![yes(), unsure()], 3, Verdict::Unverified),
        (vec![no(), unsure()], 3, Verdict::Unverified),
        (vec![yes(), no()], 3, Verdict::Unverified),
        // The missing votes couldn't.
        (vec![unsure()], 2, Verdict::CantTell),
        (vec![unsure(), unsure()], 3, Verdict::CantTell),
        // More voted than were asked.
        (vec![unsure(), yes()], 1, Verdict::Confirmed),
        (vec![unsure(), unsure()], 1, Verdict::CantTell),
        (vec![yes(), no(), unsure()], 1, Verdict::CantTell),
    ];

    for (votes, asked, expected) in cases {
        assert_eq!(verdict(&votes, asked), expected, "{asked} asked: {votes:?}");
    }
}

#[test]
fn a_vote_that_cant_tell_settles_the_finding_for_verifiers_and_later_rounds() {
    let (_state, repo, space) = reviewed();
    record(&space, repo.path(), None, report(2), 5).unwrap();

    let voted = cant_tell(&space, repo.path(), "F1", "run it in fish", 6);
    let waits = threads_waiting(&space, &repo);
    fs::write(repo.path().join("more.txt"), "more\n").unwrap();
    review::start(&space, "sp1", repo.path(), None, 7).unwrap();
    let again = record(&space, repo.path(), None, report(2), 8).unwrap();

    assert_eq!(
        voted.to_text(),
        "recorded a vote on F1: it's can't tell after 1 vote"
    );
    assert_eq!(waits, 0);
    assert_eq!(again.known, Some(("F1".to_string(), Verdict::CantTell)));
    assert!(
        again.to_text().starts_with(
            "not recorded: F1 is the same finding from an earlier round, and it waits for the engineer because a verifier couldn't tell. "
        ),
        "{}",
        again.to_text()
    );
}

#[test]
fn a_finding_whose_missing_vote_could_decide_is_asked_about_again_in_the_next_round() {
    let (_state, repo, space) = reviewed();
    record(&space, repo.path(), None, report(2), 5).unwrap();
    ask(&space, &name_of(&repo), 1, 3).unwrap();

    vote(&space, repo.path(), "F1", true, "traced it", false, 6).unwrap();
    let voted = cant_tell(&space, repo.path(), "F1", "run it in fish", 6);
    let waits = threads_waiting(&space, &repo);
    fs::write(repo.path().join("more.txt"), "more\n").unwrap();
    review::start(&space, "sp1", repo.path(), None, 7).unwrap();
    let again = record(&space, repo.path(), None, report(2), 8).unwrap();

    let line = "recorded a vote on F1: it's not verified after 2 votes";
    assert_eq!(voted.to_text(), line);
    assert_eq!(waits, 1);
    assert_eq!(
        again.finding.map(|finding| finding.id),
        Some("F2".to_string())
    );
}

/// How many threads of round 1 still wait for a verifier.
fn threads_waiting(space: &Space, repo: &TempDir) -> usize {
    let (threads, _) = super::super::threads(space, &name_of(repo), 1).unwrap();
    threads.iter().filter(|it| it.awaits_verdict()).count()
}

#[test]
fn a_vote_written_before_a_verifier_could_say_it_cant_tell_reads_as_it_did() {
    let line =
        r#"{"record":"vote","finding":"F1","at":2,"real":false,"reason":"r","pre_existing":false}"#;

    let vote = match serde_json::from_str(line).unwrap() {
        Entry::Vote(vote) => vote,
        other => panic!("{other:?}"),
    };

    assert_eq!(verdict(&[vote], 1), Verdict::Rejected);
}
