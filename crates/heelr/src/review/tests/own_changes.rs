//! What the engineer's side of a review holds once the run's branch merges a base branch:
//! the run's own files, counts, and what changed since the last round.

use std::path::PathBuf;

use super::*;
use crate::git::fixture::bare_clone;

const TEN: &str = "1\n2\n3\n4\n5\n6\n7\n8\n9\n10\n";

/// A repository on `main` that holds `both.txt`, ten lines long, and a run's worktree whose
/// review has a round 1. The run added `own.txt` and changed the last line of `both.txt`.
fn first_round() -> (TempDir, TempDir, PathBuf, Space) {
    let (state, repo) = (TempDir::new().unwrap(), repository());
    let space = space(&state);
    commit_file(repo.path(), "both.txt", TEN);
    let fix = run_worktree(repo.path());
    commit_file(&fix, "own.txt", "own\n");
    commit_file(&fix, "both.txt", &TEN.replace("10", "ten"));
    start(&space, "sp1", &fix, None, 1).unwrap();
    (state, repo, fix, space)
}

/// A space's branch `space` beside `main`, each in a worktree, and a run started from
/// `space` whose review has a round 1 with `own.txt`. `space` has a commit `main` lacks.
fn run_of_a_space() -> (TempDir, TempDir, PathBuf, Space) {
    let (state, clone) = (TempDir::new().unwrap(), bare_clone());
    let space = space(&state);
    let drover = clone.path().join("space");
    run(
        clone.path(),
        &["worktree", "add", "--quiet", "-b", "space", "space", "main"],
    );
    commit_file(&drover, "spaces.txt", "space\n");
    let fix = worktree::make(&space, &drover, "fix", 1).unwrap().folder;
    commit_file(&fix, "own.txt", "own\n");
    start(&space, "sp1", &fix, None, 1).unwrap();
    (state, clone, fix, space)
}

fn merge(fix: &Path, branch: &str) {
    run(fix, &["merge", "--quiet", "--no-edit", branch]);
}

/// The files and counts `git diff` gives for the branch's own work, as a pull request does.
fn of_pull_request(fix: &Path) -> Vec<Change> {
    git::parse_changes(&run(fix, &["diff", "--numstat", "-z", "main...HEAD"]))
}

#[test]
fn start_compares_with_the_base_before_a_merge() {
    let (_state, _repo, fix, space) = first_round();

    let shown = show(&space, "sp1", &fix).unwrap();

    let round = shown.round.unwrap();
    assert_eq!(round.own_from, None);
    assert_eq!(round.compared_with(), round.base);
    assert_eq!(round.merged_note(), None);
    assert_eq!(shown.files, of_pull_request(&fix));
}

#[test]
fn start_after_a_merge_gives_the_files_and_counts_of_the_pull_request() {
    let (_state, repo, fix, space) = first_round();
    commit_file(repo.path(), "merged.txt", "from main\n");
    let newest = commit_file(repo.path(), "both.txt", &TEN.replace("1\n2", "one\n2"));
    merge(&fix, "main");

    let opened = start(&space, "sp1", &fix, None, 2).unwrap();
    let shown = show(&space, "sp1", &fix).unwrap();

    assert_eq!(paths(&opened.files), ["both.txt", "own.txt"]);
    assert_eq!(
        (opened.files[0].added, opened.files[0].deleted),
        (Some(1), Some(1))
    );
    assert_eq!(opened.files, of_pull_request(&fix));
    assert_eq!(shown.files, opened.files);
    assert_eq!(shown.round.as_ref().unwrap().own_from, Some(newest.clone()));
    let text = shown.to_text();
    let compared = format!(
        "2 files changed since {} (the commit of `main` the branch last merged), 1 file changed since round 1, 1 commit",
        &newest[..10]
    );
    assert_eq!(text.lines().nth(2), Some(compared.as_str()));
}

#[test]
fn start_of_a_first_round_after_a_merge_gives_the_files_of_the_pull_request() {
    let (state, repo) = (TempDir::new().unwrap(), repository());
    let base = git::head(repo.path()).unwrap().unwrap();
    let fix = run_worktree(repo.path());
    commit_file(&fix, "own.txt", "own\n");
    commit_file(repo.path(), "merged.txt", "from main\n");
    merge(&fix, "main");

    let opened = start(&space(&state), "sp1", &fix, Some(&base), 1).unwrap();

    assert_eq!(paths(&opened.files), ["own.txt"]);
    assert_eq!(opened.files, of_pull_request(&fix));
}

#[test]
fn start_after_two_merges_leaves_out_another_run_squashed_between_them() {
    let (_state, repo, fix, space) = first_round();
    commit_file(repo.path(), "first.txt", "first\n");
    merge(&fix, "main");
    run(repo.path(), &["switch", "--quiet", "-c", "other"]);
    commit_file(repo.path(), "other.txt", "one\n");
    commit_file(repo.path(), "other.txt", "one\ntwo\n");
    run(repo.path(), &["switch", "--quiet", "main"]);
    run(repo.path(), &["merge", "--quiet", "--squash", "other"]);
    run(repo.path(), &["commit", "--quiet", "--message", "squashed"]);
    merge(&fix, "main");

    let opened = start(&space, "sp1", &fix, None, 2).unwrap();

    assert_eq!(opened.round.unwrap().merges.len(), 2);
    assert_eq!(paths(&opened.files), ["both.txt", "own.txt"]);
    assert_eq!(opened.files, of_pull_request(&fix));
}

#[test]
fn start_shows_a_conflict_the_run_resolved() {
    let (_state, repo, fix, space) = first_round();
    commit_file(repo.path(), "merged.txt", "from main\n");
    commit_file(repo.path(), "both.txt", &TEN.replace("10", "X"));
    let merging = crate::checks::in_folder("git", &fix)
        .args(["-c", "user.name=Test", "-c", "user.email=test@localhost"])
        .args(["merge", "--quiet", "main"])
        .output()
        .unwrap();
    assert_eq!(merging.status.code(), Some(1), "{merging:?}");
    commit_file(&fix, "both.txt", &TEN.replace("10", "ten and X"));

    let opened = start(&space, "sp1", &fix, None, 2).unwrap();

    assert_eq!(paths(&opened.files), ["both.txt", "own.txt"]);
    assert_eq!(opened.files, of_pull_request(&fix));
    assert_eq!(paths(&opened.since_last.unwrap()), ["both.txt"]);
}

#[test]
fn start_after_merges_no_one_commit_holds_leaves_out_unchanged_merged_files_and_says_so() {
    let (_state, clone, fix, space) = run_of_a_space();
    let (drover, main) = (clone.path().join("space"), clone.path().join("main"));
    commit_file(&drover, "b.txt", "b\n");
    merge(&fix, "space");
    commit_file(&main, "a.txt", "a\n");
    commit_file(&main, "edited.txt", "main\n");
    merge(&fix, "main");
    commit_file(&fix, "edited.txt", "main\nand the run\n");

    let opened = start(&space, "sp1", &fix, None, 2).unwrap();

    let round = opened.round.as_ref().unwrap();
    assert_eq!(round.compared_with(), round.base);
    assert_eq!(paths(&opened.files), ["edited.txt", "own.txt"]);
    let note = "The branch merged `main` and `space`, so this list can hold merged work, and can leave out a file the run put back as it was.";
    assert_eq!(opened.to_text().lines().nth(2), Some(note));
    assert_eq!(paths(&opened.since_last.unwrap()), ["edited.txt"]);
}

#[test]
fn start_keeps_the_base_when_the_merged_commit_does_not_hold_it() {
    let (_state, clone, fix, space) = run_of_a_space();
    commit_file(&clone.path().join("main"), "a.txt", "a\n");
    merge(&fix, "main");

    let opened = start(&space, "sp1", &fix, None, 2).unwrap();

    // The diff from `main` would show `spaces.txt`, which the space's branch added.
    assert_eq!(opened.round.unwrap().own_from, None);
    assert_eq!(paths(&opened.files), ["own.txt"]);
}

#[test]
fn start_shows_a_file_the_run_removed_when_git_reads_it_as_renamed_to_a_merged_one() {
    let (_state, clone, fix, space) = run_of_a_space();
    commit_file(&clone.path().join("main"), "copy.txt", "one\ntwo\n");
    merge(&fix, "main");
    run(&fix, &["rm", "--quiet", "kept.txt"]);
    run(&fix, &["commit", "--quiet", "--message", "remove"]);

    let opened = start(&space, "sp1", &fix, None, 2).unwrap();

    assert_eq!(paths(&opened.files), ["copy.txt", "own.txt"]);
    assert_eq!(opened.files[0].old_path.as_deref(), Some("kept.txt"));
}

#[test]
fn start_leaves_out_a_file_a_base_branch_renamed() {
    let (_state, clone, fix, space) = run_of_a_space();
    let main = clone.path().join("main");
    run(&main, &["mv", "kept.txt", "moved.txt"]);
    run(&main, &["commit", "--quiet", "--message", "rename"]);
    merge(&fix, "main");

    let opened = start(&space, "sp1", &fix, None, 2).unwrap();

    assert_eq!(paths(&opened.files), ["own.txt"]);
    assert_eq!(opened.round.unwrap().left_out, ["moved.txt"]);
    assert_eq!(opened.since_last, Some(Vec::new()));
}

#[test]
fn start_opens_a_round_with_no_new_change_after_a_merge_alone() {
    let (_state, repo, fix, space) = first_round();
    commit_file(repo.path(), "merged.txt", "from main\n");
    merge(&fix, "main");

    let opened = start(&space, "sp1", &fix, None, 2).unwrap();

    assert_eq!(opened.outcome, Outcome::Opened);
    assert_eq!(opened.since_last, Some(Vec::new()));
}

#[test]
fn since_last_shows_a_file_the_run_put_back_as_the_merged_commit_has_it() {
    let (_state, repo, fix, space) = first_round();
    commit_file(repo.path(), "merged.txt", "from main\n");
    merge(&fix, "main");
    commit_file(&fix, "both.txt", TEN);

    let opened = start(&space, "sp1", &fix, None, 2).unwrap();

    assert_eq!(paths(&opened.files), ["own.txt"]);
    assert_eq!(paths(&opened.since_last.unwrap()), ["both.txt"]);
}

#[test]
fn since_last_leaves_out_what_a_later_merge_put_back_as_the_base_had_it() {
    let (_state, repo, fix, space) = first_round();
    commit_file(repo.path(), "kept.txt", "changed\n");
    merge(&fix, "main");
    start(&space, "sp1", &fix, None, 2).unwrap();
    commit_file(repo.path(), "kept.txt", "one\ntwo\n");
    merge(&fix, "main");
    commit_file(&fix, "own.txt", "own\nmore\n");

    let opened = start(&space, "sp1", &fix, None, 3).unwrap();

    assert_eq!(paths(&opened.since_last.unwrap()), ["own.txt"]);
}

#[test]
fn since_last_shows_a_merged_file_the_run_then_changed() {
    let (_state, repo, fix, space) = first_round();
    commit_file(repo.path(), "merged.txt", "from main\n");
    commit_file(repo.path(), "untouched.txt", "from main\n");
    merge(&fix, "main");
    commit_file(&fix, "merged.txt", "from main\nand the run\n");

    let opened = start(&space, "sp1", &fix, None, 2).unwrap();

    assert_eq!(paths(&opened.since_last.unwrap()), ["merged.txt"]);
}

#[test]
fn start_shows_a_file_the_run_put_back_to_an_older_merged_copy() {
    let (_state, clone, fix, space) = run_of_a_space();
    let main = clone.path().join("main");
    commit_file(&main, "back.txt", "v1\n");
    commit_file(&main, "kept_new.txt", "v1\n");
    merge(&fix, "main");
    commit_file(&main, "back.txt", "v2\n");
    commit_file(&main, "kept_new.txt", "v2\n");
    merge(&fix, "main");
    commit_file(&fix, "back.txt", "v1\n");

    let opened = start(&space, "sp1", &fix, None, 2).unwrap();

    let round = opened.round.unwrap();
    assert_eq!(round.merges.len(), 2);
    assert_eq!(paths(&opened.files), ["back.txt", "own.txt"]);
    assert_eq!(round.left_out, ["kept_new.txt"]);
}

#[test]
fn start_shows_a_conflict_the_run_resolved_by_taking_one_side_whole() {
    let (_state, clone, fix, space) = run_of_a_space();
    let (drover, main) = (clone.path().join("space"), clone.path().join("main"));
    commit_file(&drover, "kept.txt", "the space's\n");
    merge(&fix, "space");
    commit_file(&main, "kept.txt", "main's\n");
    commit_file(&main, "a.txt", "a\n");
    let takes_mains = ["merge", "--quiet", "--no-edit", "-X", "theirs", "main"];
    run(&fix, &takes_mains);

    let opened = start(&space, "sp1", &fix, None, 2).unwrap();

    assert_eq!(paths(&opened.files), ["kept.txt", "own.txt"]);
}

#[test]
fn start_shows_a_merged_file_that_undoes_what_the_base_had() {
    let (_state, clone, fix, space) = run_of_a_space();
    let main = clone.path().join("main");
    // The base has the space's `spaces.txt`, and `main` made a file of that name too.
    commit_file(&main, "spaces.txt", "main's\n");
    run(
        &fix,
        &["merge", "--quiet", "--no-edit", "-X", "theirs", "main"],
    );

    let opened = start(&space, "sp1", &fix, None, 2).unwrap();

    assert_eq!(paths(&opened.files), ["own.txt", "spaces.txt"]);
}

#[test]
fn start_leaves_nothing_out_when_the_merged_commit_shares_no_history_with_the_base() {
    let (_state, clone, fix, space) = run_of_a_space();
    let main = clone.path().join("main");
    run(&main, &["switch", "--quiet", "--orphan", "fresh"]);
    commit_file(&main, "fresh.txt", "fresh\n");
    run(&main, &["switch", "--quiet", "-C", "main"]);
    let unrelated = "--allow-unrelated-histories";
    run(&fix, &["merge", "--quiet", "--no-edit", unrelated, "main"]);

    let opened = start(&space, "sp1", &fix, None, 2).unwrap();

    assert_eq!(opened.round.unwrap().merges.len(), 1);
    assert_eq!(paths(&opened.files), ["fresh.txt", "own.txt"]);
}

#[test]
fn since_last_shows_a_merged_file_the_run_removed_by_a_rename() {
    let (_state, clone, fix, space) = run_of_a_space();
    let main = clone.path().join("main");
    commit_file(&main, "old.txt", "moved\nlines\n");
    merge(&fix, "main");
    start(&space, "sp1", &fix, None, 2).unwrap();
    commit_file(&main, "copy.txt", "moved\nlines\n");
    merge(&fix, "main");
    run(&fix, &["rm", "--quiet", "old.txt"]);

    let opened = start(&space, "sp1", &fix, None, 3).unwrap();

    let since_last = opened.since_last.unwrap();
    assert_eq!(paths(&since_last), ["copy.txt"]);
    assert_eq!(since_last[0].old_path.as_deref(), Some("old.txt"));
}

#[test]
fn since_last_shows_a_rename_that_drops_an_edit_of_another_branch() {
    let (_state, clone, fix, space) = run_of_a_space();
    let (drover, main) = (clone.path().join("space"), clone.path().join("main"));
    commit_file(&main, "old.txt", TEN);
    merge(&drover, "main");
    commit_file(&drover, "old.txt", &TEN.replace("10", "the space's"));
    merge(&fix, "space");
    start(&space, "sp1", &fix, None, 2).unwrap();
    run(&main, &["mv", "old.txt", "new.txt"]);
    run(&main, &["commit", "--quiet", "--message", "rename"]);
    merge(&fix, "main");
    commit_file(&fix, "new.txt", TEN);

    let opened = start(&space, "sp1", &fix, None, 3).unwrap();

    assert_eq!(opened.round.unwrap().left_out, ["new.txt"]);
    assert_eq!(paths(&opened.since_last.unwrap()), ["new.txt"]);
}

#[test]
fn start_leaves_out_a_file_both_merged_branches_changed_alike() {
    let (_state, clone, fix, space) = run_of_a_space();
    commit_file(&clone.path().join("space"), "same.txt", "same\n");
    merge(&fix, "space");
    commit_file(&clone.path().join("main"), "same.txt", "same\n");
    merge(&fix, "main");

    let opened = start(&space, "sp1", &fix, None, 2).unwrap();

    assert_eq!(opened.round.unwrap().merges.len(), 2);
    assert_eq!(paths(&opened.files), ["own.txt"]);
}
