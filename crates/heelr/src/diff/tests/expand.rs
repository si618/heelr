//! `heelr review diff --expand`, which prints every line of a changed file.

use super::*;

/// The lines `1` to `20`, with `changed` in place of line 10.
fn twenty(changed: Option<&str>) -> String {
    (1..=20)
        .map(|n| match changed {
            Some(text) if n == 10 => format!("{text}\n"),
            _ => format!("{n}\n"),
        })
        .collect()
}

/// A review whose round 1 changes line 10 of `long.txt`, renames `old.txt` to `new.txt`
/// with line 10 changed, and adds `work.txt`.
fn long_files() -> (TempDir, TempDir, Space) {
    let (state, repo) = (TempDir::new().unwrap(), repository());
    let space = Space::own(state.path(), "sp1").unwrap();
    fs::write(repo.path().join("long.txt"), twenty(None)).unwrap();
    fs::write(repo.path().join("old.txt"), twenty(None)).unwrap();
    run(repo.path(), &["add", "."]);
    run(repo.path(), &["commit", "--quiet", "--message", "long"]);
    fs::write(repo.path().join("long.txt"), twenty(Some("ten"))).unwrap();
    fs::remove_file(repo.path().join("old.txt")).unwrap();
    fs::write(repo.path().join("new.txt"), twenty(Some("tenth"))).unwrap();
    fs::write(repo.path().join("work.txt"), "alpha\n").unwrap();
    review::start(&space, "sp1", repo.path(), Some("HEAD"), 1).unwrap();
    (state, repo, space)
}

fn file_of<'a>(diff: &'a Diff, path: &str) -> &'a File {
    diff.files
        .iter()
        .find(|file| file.change.path == path)
        .unwrap()
}

fn expanded(space: &Space, repo: &TempDir, paths: &[&str]) -> Diff {
    let paths: Vec<String> = paths.iter().map(ToString::to_string).collect();
    of_round(space, "sp1", repo.path(), None, &paths).unwrap()
}

#[test]
fn of_round_gives_three_lines_around_a_change_when_no_file_is_expanded() {
    let (_state, repo, space) = long_files();

    let diff = expanded(&space, &repo, &[]);

    let long = file_of(&diff, "long.txt");
    assert!(!long.whole);
    assert_eq!(long.rows.len(), 9);
    assert_eq!(long.rows[1].new, Some(7));
}

#[test]
fn of_round_counts_every_line_of_a_file_whose_diff_shows_part_of_it() {
    let (_state, repo, space) = long_files();

    let diff = expanded(&space, &repo, &[]);

    let lines = ["long.txt", "new.txt", "work.txt"].map(|path| file_of(&diff, path).lines);
    assert_eq!(lines, [Some(20), Some(20), None]);
}

#[test]
fn of_round_gives_every_line_of_a_file_it_is_asked_to_expand_and_of_no_other() {
    let (_state, repo, space) = long_files();

    let diff = expanded(&space, &repo, &["./long.txt"]);

    let long = file_of(&diff, "long.txt");
    let lines: Vec<(Kind, Option<u32>, Option<u32>)> = long.rows[1..]
        .iter()
        .map(|row| (row.kind, row.old, row.new))
        .collect();
    assert!(long.whole);
    assert_eq!(long.rows[0].kind, Kind::Hunk);
    assert_eq!(lines.len(), 21);
    assert_eq!(lines[0], (Kind::Context, Some(1), Some(1)));
    assert_eq!(lines[9], (Kind::Removed, Some(10), None));
    assert_eq!(lines[10], (Kind::Added, None, Some(10)));
    assert_eq!(lines[20], (Kind::Context, Some(20), Some(20)));
    let renamed = file_of(&diff, "new.txt");
    assert!(!renamed.whole);
    assert_eq!(renamed.rows.len(), 9);
    let order = |diff: &Diff| -> Vec<String> {
        let paths = diff.files.iter().map(|file| file.change.path.clone());
        paths.collect()
    };
    assert_eq!(order(&diff), order(&expanded(&space, &repo, &[])));
}

#[test]
fn of_round_expands_a_renamed_file_as_a_rename() {
    let (_state, repo, space) = long_files();

    let diff = expanded(&space, &repo, &["new.txt", "long.txt"]);

    let renamed = file_of(&diff, "new.txt");
    assert!(renamed.whole);
    assert_eq!(renamed.status, Status::Renamed);
    assert_eq!(renamed.rows.len(), 22);
    assert_eq!(renamed.rows[1].old, Some(1));
    assert_eq!(renamed.rows[10].text, "10");
    assert_eq!(renamed.rows[11].text, "tenth");
    assert!(file_of(&diff, "long.txt").whole);
    assert_eq!(file_of(&diff, "long.txt").rows[11].text, "ten");
    assert!(!file_of(&diff, "work.txt").whole);
}

#[test]
fn of_round_places_a_finding_on_a_line_that_only_the_expanded_file_shows() {
    let (_state, repo, space) = long_files();
    let far = Report {
        file: "long.txt".to_string(),
        line: 1,
        ..a_finding()
    };
    findings::record(&space, repo.path(), None, far, 2).unwrap();

    let folded = expanded(&space, &repo, &[]);
    let whole = expanded(&space, &repo, &["long.txt"]);

    assert_eq!(folded.unplaced, ["F1"]);
    assert_eq!(whole.unplaced, Vec::<String>::new());
    assert_eq!(file_of(&whole, "long.txt").rows[1].threads, ["F1"]);
}

#[test]
fn of_round_ignores_a_path_to_expand_that_the_round_did_not_change() {
    let (_state, repo, space) = long_files();

    let diff = expanded(&space, &repo, &["kept.txt", "no/such.txt", "*"]);

    assert_eq!(diff, expanded(&space, &repo, &[]));
}
