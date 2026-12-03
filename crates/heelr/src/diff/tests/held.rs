//! `heelr review diff --json` on a large round, which leaves the largest files' rows out.

use super::*;

/// `count` lines that each read `text`.
fn lines(text: &str, count: usize) -> String {
    format!("{text}\n").repeat(count)
}

/// A review whose round 1 adds `big.txt` of 30 lines, `mid.txt` of 20, and `small.txt`
/// of 10, each line 10 characters long.
fn three_sizes() -> (TempDir, TempDir, Space) {
    let (state, repo) = (TempDir::new().unwrap(), repository());
    let space = Space::own(state.path(), "sp1").unwrap();
    fs::write(repo.path().join("big.txt"), lines("bbbbbbbbbb", 30)).unwrap();
    fs::write(repo.path().join("mid.txt"), lines("mmmmmmmmmm", 20)).unwrap();
    fs::write(repo.path().join("small.txt"), lines("ssssssssss", 10)).unwrap();
    review::start(&space, "sp1", repo.path(), None, 1).unwrap();
    (state, repo, space)
}

/// What an added file of `count` lines of 10 characters weighs, with its hunk's heading.
fn weight_of(count: usize) -> usize {
    let heading = format!("@@ -0,0 +1,{count} @@").len() + ROW_OVERHEAD;
    heading + count * (10 + ROW_OVERHEAD)
}

fn held(space: &Space, repo: &TempDir, rows: &[&str], hold_over: usize) -> Diff {
    let rows: Vec<String> = rows.iter().map(ToString::to_string).collect();
    of_round_held(space, "sp1", repo.path(), None, &[], &rows, hold_over).unwrap()
}

/// Each file's path, whether it's held, and how many rows it has.
fn shape(diff: &Diff) -> Vec<(&str, bool, usize)> {
    diff.files
        .iter()
        .map(|file| (file.change.path.as_str(), file.held, file.rows.len()))
        .collect()
}

#[test]
fn weight_counts_each_row_of_a_file_with_its_text() {
    let (_state, repo, space) = three_sizes();

    let diff = of_round(&space, "sp1", repo.path(), None, &[]).unwrap();

    let weights: Vec<usize> = diff.files.iter().map(weight).collect();
    assert_eq!(weights, [weight_of(30), weight_of(20), weight_of(10)]);
}

#[test]
fn of_round_held_holds_nothing_of_a_diff_that_weighs_what_it_may() {
    let (_state, repo, space) = three_sizes();
    let all = weight_of(30) + weight_of(20) + weight_of(10);

    let diff = held(&space, &repo, &[], all);

    assert_eq!(
        shape(&diff),
        [
            ("big.txt", false, 31),
            ("mid.txt", false, 21),
            ("small.txt", false, 11)
        ]
    );
}

#[test]
fn of_round_held_holds_the_largest_file_alone_when_the_rest_fit() {
    let (_state, repo, space) = three_sizes();
    let all = weight_of(30) + weight_of(20) + weight_of(10);

    let diff = held(&space, &repo, &[], all - 1);

    assert_eq!(
        shape(&diff),
        [
            ("big.txt", true, 0),
            ("mid.txt", false, 21),
            ("small.txt", false, 11)
        ]
    );
}

#[test]
fn of_round_held_holds_the_next_largest_until_the_rest_fit() {
    let (_state, repo, space) = three_sizes();

    let diff = held(&space, &repo, &[], weight_of(10));

    assert_eq!(
        shape(&diff),
        [
            ("big.txt", true, 0),
            ("mid.txt", true, 0),
            ("small.txt", false, 11)
        ]
    );
}

#[test]
fn of_round_held_keeps_the_rows_of_a_file_it_is_asked_for() {
    let (_state, repo, space) = three_sizes();

    let diff = held(&space, &repo, &["./big.txt"], weight_of(30));

    assert_eq!(
        shape(&diff),
        [
            ("big.txt", false, 31),
            ("mid.txt", true, 0),
            ("small.txt", false, 11)
        ]
    );
}

#[test]
fn of_round_held_holds_the_same_other_files_when_it_is_asked_for_one() {
    let (_state, repo, space) = three_sizes();
    let rest = weight_of(20) + weight_of(10);

    let without = held(&space, &repo, &[], rest);
    let with = held(&space, &repo, &["big.txt"], rest);

    assert_eq!(
        shape(&without),
        [
            ("big.txt", true, 0),
            ("mid.txt", false, 21),
            ("small.txt", false, 11)
        ]
    );
    assert_eq!(
        shape(&with),
        [
            ("big.txt", false, 31),
            ("mid.txt", false, 21),
            ("small.txt", false, 11)
        ]
    );
}

#[test]
fn of_round_held_keeps_the_rows_of_a_file_it_is_asked_to_expand() {
    let (_state, repo, space) = three_sizes();
    let expand = ["big.txt".to_string()];

    let diff = of_round_held(
        &space,
        "sp1",
        repo.path(),
        None,
        &expand,
        &[],
        weight_of(30),
    )
    .unwrap();

    assert_eq!(
        shape(&diff),
        [
            ("big.txt", false, 31),
            ("mid.txt", true, 0),
            ("small.txt", false, 11)
        ]
    );
    assert!(diff.files[0].whole);
}

#[test]
fn of_round_held_holds_a_file_it_is_asked_for_that_weighs_more_than_it_may() {
    let (_state, repo, space) = three_sizes();

    let diff = held(&space, &repo, &["big.txt"], weight_of(30) - 1);

    assert_eq!(
        shape(&diff),
        [
            ("big.txt", true, 0),
            ("mid.txt", true, 0),
            ("small.txt", false, 11)
        ]
    );
    let too_large: Vec<bool> = diff.files.iter().map(|file| file.too_large).collect();
    assert_eq!(too_large, [true, false, false]);
}

#[test]
fn of_round_held_marks_no_file_too_large_that_it_was_not_asked_for() {
    let (_state, repo, space) = three_sizes();

    let diff = held(&space, &repo, &[], 0);

    assert!(diff.files.iter().all(|file| file.held));
    let too_large: Vec<bool> = diff.files.iter().map(|file| file.too_large).collect();
    assert_eq!(too_large, [false, false, false]);
}

#[test]
fn of_round_held_holds_the_largest_of_two_files_it_is_asked_for_until_they_fit() {
    let (_state, repo, space) = three_sizes();

    let diff = held(&space, &repo, &["big.txt", "small.txt"], weight_of(20));

    assert_eq!(
        shape(&diff),
        [
            ("big.txt", true, 0),
            ("mid.txt", false, 21),
            ("small.txt", false, 11)
        ]
    );
    assert!(diff.files[0].too_large);
    assert!(!diff.files[2].too_large);
}

#[test]
fn of_round_held_says_an_expanded_file_it_holds_is_not_whole() {
    let (_state, repo, space) = three_sizes();
    let expand = ["big.txt".to_string()];
    let all = weight_of(30) + weight_of(20) + weight_of(10);

    let fits = of_round_held(&space, "sp1", repo.path(), None, &expand, &[], all).unwrap();
    let diff = of_round_held(
        &space,
        "sp1",
        repo.path(),
        None,
        &expand,
        &[],
        weight_of(30) - 1,
    )
    .unwrap();

    assert!(fits.files[0].whole);
    assert!(diff.files[0].too_large);
    assert!(!diff.files[0].whole);
}

#[test]
fn of_round_holds_nothing_whatever_the_diff_weighs() {
    let (_state, repo, space) = three_sizes();

    let diff = of_round(&space, "sp1", repo.path(), None, &[]).unwrap();

    assert!(diff.files.iter().all(|file| !file.held));
}

#[test]
fn hold_largest_holds_the_earlier_of_two_files_of_one_weight() {
    let rows = || vec![row(Kind::Added, None, Some(1), "alpha")];
    let mut files = [file("a.txt", rows()), file("b.txt", rows())];
    let one = weight(&files[0]);

    hold_largest(&mut files, &[], one);

    assert!(files[0].held);
    assert!(!files[1].held);
}

#[test]
fn a_finding_on_a_held_file_is_not_listed_as_unplaced() {
    let (_state, repo, space) = three_sizes();
    let report = Report {
        file: "big.txt".to_string(),
        line: 2,
        ..a_finding()
    };
    findings::record(&space, repo.path(), None, report, 2).unwrap();

    let diff = held(&space, &repo, &[], 0);

    assert!(diff.files[0].held);
    assert_eq!(diff.unplaced, Vec::<String>::new());
    assert_eq!(diff.threads.len(), 1);
}

#[test]
fn digest_is_the_same_for_a_file_whether_its_rows_are_held_or_not() {
    let (_state, repo, space) = three_sizes();

    let without = held(&space, &repo, &[], weight_of(30));
    let with = held(&space, &repo, &["big.txt"], weight_of(30));

    assert!(without.files[0].held);
    assert!(!with.files[0].held);
    assert_eq!(without.files[0].digest, with.files[0].digest);
    assert_ne!(without.files[0].digest, without.files[1].digest);
}

#[test]
fn digest_reads_the_added_and_the_removed_lines_and_no_other() {
    let changed = [
        row(Kind::Hunk, None, None, "@@ -1,2 +1,2 @@"),
        row(Kind::Context, Some(1), Some(1), "kept"),
        row(Kind::Removed, Some(2), None, "old"),
        row(Kind::Added, None, Some(2), "new"),
    ];
    let more_context = [
        row(Kind::Context, Some(1), Some(1), "another"),
        row(Kind::Removed, Some(2), None, "old"),
        row(Kind::Added, None, Some(2), "new"),
        row(Kind::Note, None, None, "No newline at end of file"),
    ];
    let other_side = [
        row(Kind::Added, None, Some(2), "old"),
        row(Kind::Removed, Some(2), None, "new"),
    ];

    assert_eq!(digest(&changed), digest(&more_context));
    assert_ne!(digest(&changed), digest(&other_side));
    assert_eq!(digest(&[]), "cbf29ce484222325");
    // One added line that reads `a`: FNV-1a of the bytes `+a\n`.
    assert_eq!(
        digest(&[row(Kind::Added, None, Some(1), "a")]),
        "11a9b517fadddd61"
    );
}
