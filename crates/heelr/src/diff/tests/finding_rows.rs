//! A round's diff with each finding on its row.

use std::assert_matches;

use std::collections::BTreeSet;

use super::*;
use crate::error::error_of;

/// A thread on lines `line` to `end_line` of `path`.
fn thread(space: &Space, repo: &TempDir, path: &str, line: u32, end_line: u32) -> Thread {
    let report = Report {
        file: path.to_string(),
        line,
        end_line: Some(end_line),
        ..a_finding()
    };
    findings::record(space, repo.path(), None, report, 2).unwrap();
    let entries = findings::entries(space, &name_of(repo)).unwrap();
    threads::all(&entries, &BTreeSet::new()).pop().unwrap()
}

#[test]
fn place_puts_a_finding_on_the_last_line_it_covers() {
    let (_state, repo, space) = reviewed();
    let on_both = thread(&space, &repo, "work.txt", 1, 2);
    let mut files = [file(
        "work.txt",
        vec![
            row(Kind::Added, None, Some(1), "alpha"),
            row(Kind::Added, None, Some(2), "beta"),
        ],
    )];

    let unplaced = place(&mut files, &[on_both], 1);

    assert_eq!(unplaced, Vec::<String>::new());
    assert_eq!(files[0].rows[0].threads, Vec::<String>::new());
    assert_eq!(files[0].rows[1].threads, ["F1"]);
}

#[test]
fn place_never_puts_a_finding_on_a_removed_line_or_in_another_file() {
    let (_state, repo, space) = reviewed();
    let on_two = thread(&space, &repo, "work.txt", 2, 2);
    let mut files = [
        file("other.txt", vec![row(Kind::Added, None, Some(2), "beta")]),
        file("work.txt", vec![row(Kind::Removed, Some(2), None, "gone")]),
    ];

    let unplaced = place(&mut files, &[on_two], 1);

    assert_eq!(unplaced, ["F1"]);
    assert_eq!(files[0].rows[0].threads, Vec::<String>::new());
    assert_eq!(files[1].rows[0].threads, Vec::<String>::new());
}

#[test]
fn of_round_reads_the_latest_round_as_it_was_frozen() {
    let (_state, repo, space) = reviewed();
    fs::write(repo.path().join("work.txt"), "changed after the round\n").unwrap();

    let diff = of_round(&space, "sp1", repo.path(), None, &[]).unwrap();

    assert_eq!((diff.schema, diff.round), (1, 1));
    assert_eq!(diff.worktree, name_of(&repo));
    assert_eq!(diff.files.len(), 1);
    assert_eq!(diff.files[0].change.path, "work.txt");
    let rows: Vec<(Kind, Option<u32>, &str)> = diff.files[0]
        .rows
        .iter()
        .map(|row| (row.kind, row.new, row.text.as_str()))
        .collect();
    assert_eq!(
        rows,
        [
            (Kind::Hunk, None, "@@ -0,0 +1,2 @@"),
            (Kind::Added, Some(1), "alpha"),
            (Kind::Added, Some(2), "beta"),
        ]
    );
}

#[test]
fn of_round_puts_the_rounds_findings_on_their_rows() {
    let (_state, repo, space) = reviewed();
    findings::record(&space, repo.path(), None, a_finding(), 2).unwrap();

    let diff = of_round(&space, "sp1", repo.path(), None, &[]).unwrap();

    assert_eq!(diff.threads.len(), 1);
    assert_eq!(diff.files[0].rows[2].threads, ["F1"]);
    assert_eq!(diff.unplaced, Vec::<String>::new());
}

#[test]
fn of_round_lists_a_finding_on_a_file_that_did_not_change_as_unplaced() {
    let (_state, repo, space) = reviewed();
    let elsewhere = Report {
        file: "kept.txt".to_string(),
        line: 1,
        ..a_finding()
    };
    findings::record(&space, repo.path(), None, elsewhere, 2).unwrap();

    let diff = of_round(&space, "sp1", repo.path(), None, &[]).unwrap();

    assert_eq!(diff.unplaced, ["F1"]);
}

fn paths(diff: &Diff) -> Vec<&str> {
    diff.files
        .iter()
        .map(|file| file.change.path.as_str())
        .collect()
}

#[test]
fn of_round_reads_the_round_it_is_given_against_the_reviews_base() {
    let (_state, repo, space) = two_rounds();

    let first = of_round(&space, "sp1", repo.path(), Some(1), &[]).unwrap();
    let latest = of_round(&space, "sp1", repo.path(), None, &[]).unwrap();

    assert_eq!((first.round, paths(&first)), (1, vec!["work.txt"]));
    assert_eq!(
        (latest.round, paths(&latest)),
        (2, vec!["more.txt", "work.txt"])
    );
    assert_eq!(first.base, latest.base);
    assert_ne!(first.snapshot, latest.snapshot);
}

#[test]
fn of_round_shows_only_the_findings_of_its_own_round() {
    let (_state, repo, space) = two_rounds();
    let later = Report {
        file: "more.txt".to_string(),
        line: 1,
        ..a_finding()
    };
    findings::record(&space, repo.path(), None, later, 4).unwrap();

    let first = of_round(&space, "sp1", repo.path(), Some(1), &[]).unwrap();
    let latest = of_round(&space, "sp1", repo.path(), None, &[]).unwrap();

    assert_eq!(first.threads.len(), 0);
    assert_eq!(latest.threads.len(), 1);
    assert_eq!(latest.files[0].rows[1].threads, ["F1"]);
}

#[test]
fn of_round_refuses_a_round_the_review_does_not_have() {
    let (_state, repo, space) = reviewed();

    let result = of_round(&space, "sp1", repo.path(), Some(7), &[]);

    assert_matches!(error_of(&result), Some(Error::NoRound { round: 7, .. }));
}

#[test]
fn of_round_refuses_a_worktree_with_no_round() {
    let (state, repo) = (TempDir::new().unwrap(), repository());
    let space = Space::own(state.path(), "sp1").unwrap();

    let result = of_round(&space, "sp1", repo.path(), Some(1), &[]);

    assert_matches!(error_of(&result), Some(Error::NoReview { .. }));
}

#[test]
fn of_round_gives_a_renamed_file_and_a_binary_one_no_rows() {
    let (state, repo) = (TempDir::new().unwrap(), repository());
    let space = Space::own(state.path(), "sp1").unwrap();
    run(repo.path(), &["mv", "kept.txt", "moved.txt"]);
    fs::write(repo.path().join("logo.bin"), [0_u8, 159, 146, 150, 0]).unwrap();
    fs::write(repo.path().join("work.txt"), "alpha\n").unwrap();
    review::start(&space, "sp1", repo.path(), None, 1).unwrap();

    let diff = of_round(&space, "sp1", repo.path(), None, &[]).unwrap();

    let shape: Vec<(&str, Option<&str>, bool, usize)> = diff
        .files
        .iter()
        .map(|file| {
            (
                file.change.path.as_str(),
                file.change.old_path.as_deref(),
                file.binary,
                file.rows.len(),
            )
        })
        .collect();
    assert_eq!(
        shape,
        [
            ("logo.bin", None, true, 0),
            ("moved.txt", Some("kept.txt"), false, 0),
            ("work.txt", None, false, 2),
        ]
    );
}

#[test]
fn to_text_prints_both_numbers_and_each_finding_under_its_line() {
    let (_state, repo, space) = reviewed();
    findings::record(&space, repo.path(), None, a_finding(), 2).unwrap();
    let elsewhere = Report {
        file: "kept.txt".to_string(),
        line: 1,
        ..a_finding()
    };
    findings::record(&space, repo.path(), None, elsewhere, 3).unwrap();

    let text = of_round(&space, "sp1", repo.path(), None, &[])
        .unwrap()
        .to_text();

    assert_eq!(
        text,
        format!(
            "round 1 of the review of {}\n\
             work.txt +2 -0\n\
             @@ -0,0 +1,2 @@\n\
             \x20 1 + alpha\n\
             \x20 2 + beta\n\
             \x20   ^ F1 must (not verified) at work.txt:2: beta is never read\n    not verified\n\
             on a line the diff doesn't show\n\
             \x20 F2 must (not verified) at kept.txt:1: beta is never read\n    not verified",
            name_of(&repo)
        )
    );
}

/// Says Heelr started `reviewer` for round 1, as the brief it writes does.
fn started(space: &Space, repo: &TempDir, reviewer: Reviewer) {
    let brief = space.reviewer_brief(&name_of(repo), 1, reviewer);
    crate::state::write_whole(&brief, "brief").unwrap();
}

#[test]
fn of_round_lists_each_reviewer_that_was_started_and_has_not_finished() {
    let (_state, repo, space) = reviewed();
    started(&space, &repo, Reviewer::Standards);
    started(&space, &repo, Reviewer::Adversary);
    let reading = || {
        let diff = of_round(&space, "sp1", repo.path(), None, &[]).unwrap();
        diff.reading
    };
    let read_by = || {
        let diff = of_round(&space, "sp1", repo.path(), None, &[]).unwrap();
        diff.read_by
    };

    let both = reading();
    findings::done(&space, repo.path(), None, Reviewer::Adversary, None, 3).unwrap();
    let (one, first) = (reading(), read_by());
    findings::done(&space, repo.path(), None, Reviewer::Standards, None, 4).unwrap();
    let (none, all) = (reading(), read_by());

    assert_eq!(both, [Reviewer::Adversary, Reviewer::Standards]);
    assert_eq!(one, [Reviewer::Standards]);
    assert_eq!(none, []);
    assert_eq!(first, [Reviewer::Adversary]);
    assert_eq!(all, [Reviewer::Adversary, Reviewer::Standards]);
}

#[test]
fn of_round_lists_no_reviewer_for_a_round_that_was_started_by_hand() {
    let (_state, repo, space) = reviewed();

    let diff = of_round(&space, "sp1", repo.path(), None, &[]).unwrap();

    assert_eq!(diff.reading, []);
}

#[test]
fn of_round_takes_a_reviewers_word_for_the_round_it_finished_alone() {
    let (_state, repo, space) = two_rounds();
    let brief = space.reviewer_brief(&name_of(&repo), 2, Reviewer::Standards);
    crate::state::write_whole(&brief, "brief").unwrap();
    started(&space, &repo, Reviewer::Standards);
    let earlier = findings::Assigned {
        review: name_of(&repo),
        round: 1,
        reviewer: Reviewer::Standards,
    };
    findings::done(
        &space,
        repo.path(),
        Some(&earlier),
        Reviewer::Standards,
        None,
        4,
    )
    .unwrap();

    let first = of_round(&space, "sp1", repo.path(), Some(1), &[]).unwrap();
    let second = of_round(&space, "sp1", repo.path(), None, &[]).unwrap();

    assert_eq!(first.reading, []);
    assert_eq!(second.reading, [Reviewer::Standards]);
}

#[test]
fn of_round_lists_a_reviewer_for_the_round_it_was_started_on_alone() {
    let (_state, repo, space) = two_rounds();
    let brief = space.reviewer_brief(&name_of(&repo), 2, Reviewer::Security);
    crate::state::write_whole(&brief, "brief").unwrap();

    let first = of_round(&space, "sp1", repo.path(), Some(1), &[]).unwrap();
    let second = of_round(&space, "sp1", repo.path(), None, &[]).unwrap();

    assert_eq!(first.reading, []);
    assert_eq!(second.reading, [Reviewer::Security]);
}
