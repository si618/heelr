//! `heelr review vote`, and the verdict the votes on a finding come to.

use super::*;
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
fn vote_refuses_a_finding_that_was_never_recorded() {
    let (_state, repo, space) = reviewed();

    let result = vote(&space, repo.path(), "F7", true, "traced it", false, 6);

    assert!(
        matches!(&result, Err(Error::NoFinding { id, .. }) if id == "F7"),
        "{result:?}"
    );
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
fn vote_counts_a_real_fault_in_a_file_from_the_base_branch_as_pre_existing() {
    let (_state, _repo, fix, space) = reviewed_after_a_merge();
    let fault = Report {
        file: "merged.txt".to_string(),
        ..report(1)
    };
    record(&space, &fix, None, fault, 5).unwrap();

    let voted = vote(&space, &fix, "F1", true, "traced it", false, 6).unwrap();

    assert_eq!(voted.verdict, Verdict::PreExisting);
}

#[test]
fn vote_leaves_a_real_fault_in_the_runs_own_file_confirmed() {
    let (_state, _repo, fix, space) = reviewed_after_a_merge();
    let fault = Report {
        file: "own.txt".to_string(),
        ..report(1)
    };
    record(&space, &fix, None, fault, 5).unwrap();

    let voted = vote(&space, &fix, "F1", true, "traced it", false, 6).unwrap();

    assert_eq!(voted.verdict, Verdict::Confirmed);
}
