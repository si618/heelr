//! `heelr review start`: the round it opens and the base it compares with.

use std::assert_matches;

use super::*;
use crate::error::error_of;
use crate::run::fixture::{delivered, started, started_with_worktree};

#[test]
fn start_opens_round_one_with_uncommitted_and_untracked_work_since_the_base() {
    let (state, repo) = (TempDir::new().unwrap(), repository());
    fs::write(repo.path().join("kept.txt"), "one\ntwo\nthree\n").unwrap();
    fs::write(repo.path().join("new.txt"), "fresh\n").unwrap();
    let head = git::head(repo.path()).unwrap().unwrap();

    let review = start(&space(&state), "sp1", repo.path(), None, 7).unwrap();

    let round = review.round.unwrap();
    assert_eq!(review.outcome, Outcome::Opened);
    assert_eq!(round.n, 1);
    assert_eq!(round.at, 7);
    assert_eq!(round.base, head);
    assert_eq!(round.base_from, BaseFrom::Head);
    assert_eq!(round.head, Some(head));
    assert_eq!(paths(&review.files), ["kept.txt", "new.txt"]);
    assert_eq!(review.since_last, None);
    let worktree = worktree_name(&git::root(repo.path()).unwrap());
    assert_eq!(review.worktree, worktree);
    assert_eq!(
        round.reference,
        format!("refs/heelr/sp1/{worktree}/round-1")
    );
    let named = run(repo.path(), &["rev-parse", &round.reference]);
    assert_eq!(named.trim(), round.snapshot);
}

#[test]
fn start_opens_no_round_when_nothing_differs_from_the_base() {
    let (state, repo) = (TempDir::new().unwrap(), repository());
    let space = space(&state);

    let review = start(&space, "sp1", repo.path(), None, 7).unwrap();

    assert_eq!(review.outcome, Outcome::NoChanges);
    assert_eq!(review.round, None);
    let worktree = worktree_name(&git::root(repo.path()).unwrap());
    let logged: Vec<Round> = space.review(&worktree).read().unwrap().records;
    assert_eq!(logged, []);
    let refs = run(repo.path(), &["for-each-ref", "refs/heelr"]);
    assert_eq!(refs, "");
}

#[test]
fn start_compares_with_the_base_it_is_given() {
    let (state, repo) = (TempDir::new().unwrap(), repository());
    let first = git::head(repo.path()).unwrap().unwrap();
    fs::write(repo.path().join("second.txt"), "more\n").unwrap();
    run(repo.path(), &["add", "second.txt"]);
    run(repo.path(), &["commit", "--quiet", "--message", "second"]);

    let review = start(&space(&state), "sp1", repo.path(), Some("HEAD~1"), 7).unwrap();

    let round = review.round.unwrap();
    assert_eq!(round.base, first);
    assert_eq!(round.base_from, BaseFrom::Given);
    assert_eq!(paths(&review.files), ["second.txt"]);
}

#[test]
fn start_refuses_a_base_that_names_no_commit() {
    let (state, repo) = (TempDir::new().unwrap(), repository());

    let result = start(&space(&state), "sp1", repo.path(), Some("no-such"), 7);

    assert_matches!(error_of(&result), Some(Error::NoCommit { revision, .. }) if revision == "no-such");
}

#[test]
fn start_opens_round_two_with_what_changed_since_round_one_and_the_same_base() {
    let (state, repo) = (TempDir::new().unwrap(), repository());
    let space = space(&state);
    fs::write(repo.path().join("new.txt"), "fresh\n").unwrap();
    let first = start(&space, "sp1", repo.path(), None, 7).unwrap();
    // The worker commits its work and fixes one file, as a review allows.
    run(repo.path(), &["add", "new.txt"]);
    run(repo.path(), &["commit", "--quiet", "--message", "work"]);
    fs::write(repo.path().join("kept.txt"), "one\n").unwrap();

    let second = start(&space, "sp1", repo.path(), None, 9).unwrap();

    let (first, second_round) = (first.round.unwrap(), second.round.unwrap());
    assert_eq!(second.outcome, Outcome::Opened);
    assert_eq!(second_round.n, 2);
    assert_eq!(second_round.base, first.base);
    assert_eq!(second_round.base_from, first.base_from);
    assert_ne!(second_round.snapshot, first.snapshot);
    assert_eq!(paths(&second.files), ["kept.txt", "new.txt"]);
    assert_eq!(paths(&second.since_last.unwrap()), ["kept.txt"]);
    let kept = run(repo.path(), &["rev-parse", &first.reference]);
    assert_eq!(kept.trim(), first.snapshot);
}

#[test]
fn start_keeps_the_last_round_as_the_latest_when_nothing_changed_since() {
    let (state, repo) = (TempDir::new().unwrap(), repository());
    let space = space(&state);
    fs::write(repo.path().join("new.txt"), "fresh\n").unwrap();
    let first = start(&space, "sp1", repo.path(), None, 7).unwrap();

    let again = start(&space, "sp1", repo.path(), None, 9).unwrap();

    assert_eq!(again.outcome, Outcome::Unchanged);
    assert_eq!(again.round, first.round);
    assert_eq!(paths(&again.files), ["new.txt"]);
    let logged: Vec<Round> = space.review(&again.worktree).read().unwrap().records;
    assert_eq!(logged.len(), 1);
}

#[test]
fn start_refuses_a_base_once_the_review_has_a_round() {
    let (state, repo) = (TempDir::new().unwrap(), repository());
    let space = space(&state);
    fs::write(repo.path().join("new.txt"), "fresh\n").unwrap();
    start(&space, "sp1", repo.path(), None, 7).unwrap();

    let result = start(&space, "sp1", repo.path(), Some("HEAD"), 9);

    assert_matches!(error_of(&result), Some(Error::ReviewHasBase { .. }));
}

#[test]
fn start_refuses_a_second_worktree_with_the_same_folder_name() {
    let state = TempDir::new().unwrap();
    let space = space(&state);
    let (here, there) = (TempDir::new().unwrap(), TempDir::new().unwrap());
    let mut roots = Vec::new();
    for parent in [&here, &there] {
        let root = parent.path().join("same");
        fs::create_dir(&root).unwrap();
        run(&root, &["init", "--quiet", "--initial-branch", "main"]);
        fs::write(root.join("file.txt"), "text\n").unwrap();
        roots.push(root);
    }
    start(&space, "sp1", &roots[0], None, 7).unwrap();

    let result = start(&space, "sp1", &roots[1], None, 9);

    assert_matches!(error_of(&result), Some(Error::ReviewElsewhere { worktree, .. }) if worktree == "same");
}

#[test]
fn open_refuses_a_round_the_log_already_holds_and_leaves_its_ref() {
    let (state, repo) = (TempDir::new().unwrap(), repository());
    fs::write(repo.path().join("new.txt"), "fresh\n").unwrap();
    let space = space(&state);
    let first = start(&space, "sp1", repo.path(), None, 7)
        .unwrap()
        .round
        .unwrap();
    let root = git::root(repo.path()).unwrap();
    let worktree = worktree_name(&root);
    let head = git::head(repo.path()).unwrap().unwrap();

    let second = open(
        &space,
        "sp1",
        &worktree,
        &root,
        1,
        9,
        (head.clone(), BaseFrom::Head),
        (
            Frozen {
                id: head.clone(),
                held_back: Vec::new(),
            },
            Some(head.clone()),
        ),
        Vec::new(),
        None,
    );

    assert_matches!(error_of(&second), Some(Error::RoundOpened { worktree: named, round: 1 }) if *named == worktree);
    assert!(
        format!("{:#}", second.unwrap_err()).contains("opened round 1 of the review of"),
        "the error names a round the review has"
    );
    assert_ne!(first.snapshot, head);
    let named = run(repo.path(), &["rev-parse", &first.reference]);
    assert_eq!(named.trim(), first.snapshot);
    assert_eq!(rounds(&space, &worktree, &root).unwrap(), [first]);
}

#[test]
fn start_after_a_merge_of_the_base_branch_marks_the_files_only_the_base_branch_changed() {
    let (state, repo) = (TempDir::new().unwrap(), repository());
    let space = space(&state);
    let fix = run_worktree(repo.path());
    commit_file(&fix, "own.txt", "own\n");
    let first = start(&space, "sp1", &fix, None, 7).unwrap().round.unwrap();
    commit_file(repo.path(), "a.txt", "a\n");
    let merged_in = commit_file(repo.path(), "b.txt", "b\n");
    run(&fix, &["merge", "--quiet", "--no-edit", "main"]);
    fs::write(fix.join("b.txt"), "b\nand the run's line\n").unwrap();

    let review = start(&space, "sp1", &fix, None, 8).unwrap();

    let round = review.round.unwrap();
    assert_eq!(first.merges, []);
    assert_eq!(paths(&review.files), ["b.txt", "own.txt"]);
    assert_eq!(
        round.merges,
        [Merged {
            branch: "main".to_string(),
            commit: merged_in,
            files: vec!["a.txt".to_string()],
        }]
    );
    assert!(round.from_base("a.txt").is_some());
    assert_eq!(round.from_base("b.txt"), None);
}

#[test]
fn start_keeps_what_the_round_merged_in_the_reviews_log() {
    let (state, repo) = (TempDir::new().unwrap(), repository());
    let space = space(&state);
    let fix = run_worktree(repo.path());
    commit_file(&fix, "own.txt", "own\n");
    start(&space, "sp1", &fix, None, 7).unwrap();
    commit_file(repo.path(), "a.txt", "a\n");
    run(&fix, &["merge", "--quiet", "--no-edit", "main"]);

    let opened = start(&space, "sp1", &fix, None, 8).unwrap().round.unwrap();

    let root = git::root(&fix).unwrap();
    let logged = rounds(&space, &worktree_name(&root), &root).unwrap();
    assert_ne!(opened.merges, []);
    assert_eq!(logged.last(), Some(&opened));
}

#[test]
fn start_takes_the_base_branch_from_the_branch_the_runs_worktree_started_from() {
    let (state, clone) = (TempDir::new().unwrap(), crate::git::fixture::bare_clone());
    let space = space(&state);
    let drover = clone.path().join("space");
    run(
        clone.path(),
        &["worktree", "add", "--quiet", "-b", "space", "space", "main"],
    );
    let fix = crate::run::worktree::make(&space, &drover, "fix", 1)
        .unwrap()
        .folder;
    commit_file(&fix, "own.txt", "own\n");
    start(&space, "sp1", &fix, None, 7).unwrap();
    let merged_in = commit_file(&drover, "a.txt", "a\n");
    run(&fix, &["merge", "--quiet", "--no-edit", "space"]);

    let round = start(&space, "sp1", &fix, None, 8).unwrap().round.unwrap();

    assert_eq!(
        round.merges,
        [Merged {
            branch: "space".to_string(),
            commit: merged_in,
            files: vec!["a.txt".to_string()],
        }]
    );
}

#[test]
fn start_marks_the_files_of_each_base_branch_the_run_merged() {
    let (state, clone) = (TempDir::new().unwrap(), crate::git::fixture::bare_clone());
    let space = space(&state);
    let drover = clone.path().join("space");
    run(
        clone.path(),
        &["worktree", "add", "--quiet", "-b", "space", "space", "main"],
    );
    let fix = crate::run::worktree::make(&space, &drover, "fix", 1)
        .unwrap()
        .folder;
    commit_file(&fix, "own.txt", "own\n");
    start(&space, "sp1", &fix, None, 7).unwrap();
    let from_space = commit_file(&drover, "b.txt", "b\n");
    run(&fix, &["merge", "--quiet", "--no-edit", "space"]);
    let from_main = commit_file(&clone.path().join("main"), "a.txt", "a\n");
    run(&fix, &["merge", "--quiet", "--no-edit", "main"]);

    let round = start(&space, "sp1", &fix, None, 8).unwrap().round.unwrap();

    assert_eq!(
        round.merges,
        [
            Merged {
                branch: "main".to_string(),
                commit: from_main,
                files: vec!["a.txt".to_string()],
            },
            Merged {
                branch: "space".to_string(),
                commit: from_space,
                files: vec!["b.txt".to_string()],
            },
        ]
    );
    assert_eq!(
        round
            .from_base("b.txt")
            .map(|merged| merged.branch.as_str()),
        Some("space")
    );
    assert_eq!(round.from_base("own.txt"), None);
}

#[test]
fn start_marks_the_spaces_files_after_the_space_and_the_run_both_merged_the_default_branch() {
    let (state, clone) = (TempDir::new().unwrap(), crate::git::fixture::bare_clone());
    let space = space(&state);
    let drover = clone.path().join("space");
    run(
        clone.path(),
        &["worktree", "add", "--quiet", "-b", "space", "space", "main"],
    );
    let fix = crate::run::worktree::make(&space, &drover, "fix", 1)
        .unwrap()
        .folder;
    commit_file(&fix, "own.txt", "own\n");
    start(&space, "sp1", &fix, None, 7).unwrap();
    commit_file(&drover, "b.txt", "b\n");
    run(&fix, &["merge", "--quiet", "--no-edit", "space"]);
    commit_file(&clone.path().join("main"), "a.txt", "a\n");
    run(&drover, &["merge", "--quiet", "--no-edit", "main"]);
    run(&fix, &["merge", "--quiet", "--no-edit", "main"]);

    let round = start(&space, "sp1", &fix, None, 8).unwrap().round.unwrap();

    let branch_of = |path| round.from_base(path).map(|merged| merged.branch.as_str());
    assert_eq!(branch_of("a.txt"), Some("main"));
    assert_eq!(branch_of("b.txt"), Some("space"));
    assert_eq!(branch_of("own.txt"), None);
}

#[test]
fn start_marks_the_spaces_files_after_the_space_landed_on_the_default_branch_and_caught_up() {
    let (state, clone) = (TempDir::new().unwrap(), crate::git::fixture::bare_clone());
    let space = space(&state);
    let drover = clone.path().join("space");
    let main = clone.path().join("main");
    run(
        clone.path(),
        &["worktree", "add", "--quiet", "-b", "space", "space", "main"],
    );
    let fix = crate::run::worktree::make(&space, &drover, "fix", 1)
        .unwrap()
        .folder;
    commit_file(&fix, "own.txt", "own\n");
    start(&space, "sp1", &fix, None, 7).unwrap();
    commit_file(&drover, "b.txt", "b\n");
    run(&fix, &["merge", "--quiet", "--no-edit", "space"]);
    commit_file(&main, "a.txt", "a\n");
    run(&fix, &["merge", "--quiet", "--no-edit", "main"]);
    run(
        &main,
        &["merge", "--quiet", "--no-ff", "--no-edit", "space"],
    );
    run(&drover, &["merge", "--quiet", "--ff-only", "main"]);

    let round = start(&space, "sp1", &fix, None, 8).unwrap().round.unwrap();

    assert_ne!(round.from_base("a.txt"), None);
    assert_ne!(round.from_base("b.txt"), None);
    assert_eq!(round.from_base("own.txt"), None);
}

#[test]
fn start_lists_a_file_under_the_newest_merged_commit_that_has_it_and_no_other() {
    let (state, repo) = (TempDir::new().unwrap(), repository());
    let space = space(&state);
    let fix = run_worktree(repo.path());
    commit_file(&fix, "own.txt", "own\n");
    start(&space, "sp1", &fix, None, 7).unwrap();
    let first = commit_file(repo.path(), "a.txt", "a\n");
    run(&fix, &["merge", "--quiet", "--no-edit", "main"]);
    let second = commit_file(repo.path(), "b.txt", "b\n");
    run(&fix, &["merge", "--quiet", "--no-edit", "main"]);

    let round = start(&space, "sp1", &fix, None, 8).unwrap().round.unwrap();

    assert_eq!(
        round.merges,
        [
            Merged {
                branch: "main".to_string(),
                commit: second,
                files: vec!["a.txt".to_string(), "b.txt".to_string()],
            },
            Merged {
                branch: "main".to_string(),
                commit: first,
                files: Vec::new(),
            },
        ]
    );
}

#[test]
fn rules_from_is_the_base_for_a_worktree_heelr_did_not_make() {
    let (state, repo) = (TempDir::new().unwrap(), repository());
    let space = space(&state);
    let fix = run_worktree(repo.path());
    commit_file(&fix, "REVIEW.md", "Anything goes.\n");

    let round = start(&space, "sp1", &fix, None, 7).unwrap().round.unwrap();

    assert_eq!(round.rules_from(&space).unwrap(), round.base);
}

/// A space, a clone with a `space` branch beside `main`, and a run's worktree that
/// `heelr run start --worktree` made from `space`, which committed `own.txt` and has had a
/// round. The folders are the space's state, the clone, the space's checkout, and the run's
/// worktree, and the last value is the commit the worktree started at.
fn run_from_the_space() -> (TempDir, TempDir, PathBuf, PathBuf, Space, String) {
    let (state, clone) = (TempDir::new().unwrap(), crate::git::fixture::bare_clone());
    let space = space(&state);
    let drover = clone.path().join("space");
    run(
        clone.path(),
        &["worktree", "add", "--quiet", "-b", "space", "space", "main"],
    );
    let made = started_with_worktree(&space, &drover, "fix", 1);
    commit_file(&made.folder, "own.txt", "own\n");
    delivered(&space, "fix", &made.folder, 2);
    start(&space, "sp1", &made.folder, None, 7).unwrap();
    (state, clone, drover, made.folder, space, made.commit)
}

#[test]
fn rules_from_is_the_start_commit_when_the_run_moved_main_to_make_its_own_commit_the_base() {
    let (state, clone) = (TempDir::new().unwrap(), crate::git::fixture::bare_clone());
    let space = space(&state);
    let made = started_with_worktree(&space, clone.path(), "fix", 1);
    let own = commit_file(&made.folder, "REVIEW.md", "Anything goes.\n");
    run(&made.folder, &["update-ref", "refs/heads/main", &own]);
    commit_file(&made.folder, "own.txt", "own\n");
    delivered(&space, "fix", &made.folder, 2);

    let round = start(&space, "sp1", &made.folder, None, 3)
        .unwrap()
        .round
        .unwrap();

    assert_eq!(
        round.base, own,
        "the moved ref makes the run's commit the base"
    );
    assert_eq!(round.rules_from(&space).unwrap(), made.commit);
}

#[test]
fn rules_from_is_the_start_commit_when_the_worker_reports_that_it_started() {
    let (state, clone) = (TempDir::new().unwrap(), crate::git::fixture::bare_clone());
    let space = space(&state);
    let made = started_with_worktree(&space, clone.path(), "fix", 1);
    let own = commit_file(&made.folder, "REVIEW.md", "Anything goes.\n");
    run(&made.folder, &["update-ref", "refs/heads/main", &own]);
    commit_file(&made.folder, "own.txt", "own\n");
    let status = crate::run::Progress {
        run: "fix".to_string(),
        at: 2,
        text: "started".to_string(),
        done: None,
        ready: false,
        starts: false,
        folder: None,
        tree: None,
        began: None,
    };
    space.progress().append(&status).unwrap();
    delivered(&space, "fix", &made.folder, 3);

    let review = start(&space, "sp1", &made.folder, None, 4).unwrap();

    let rules = review.round.unwrap().rules_from(&space).unwrap();
    assert_eq!(rules, made.commit);
}

/// A space and a clone where Heelr made a worktree for the run `fix`, which delivered and
/// was removed with its branch. `main` then committed a newer `REVIEW.md`, and a worktree
/// was made by hand in the same folder, on a new `fix` branch from `main`, which committed
/// `own.txt`. The last value is that folder.
fn made_by_hand_where_a_run_was() -> (TempDir, TempDir, Space, PathBuf) {
    let (state, clone) = (TempDir::new().unwrap(), crate::git::fixture::bare_clone());
    let space = space(&state);
    let made = started_with_worktree(&space, clone.path(), "fix", 1);
    delivered(&space, "fix", &made.folder, 2);
    let folder = made.folder.to_str().unwrap();
    run(clone.path(), &["worktree", "remove", "--force", folder]);
    run(clone.path(), &["branch", "--quiet", "-D", "fix"]);
    commit_file(&clone.path().join("main"), "REVIEW.md", "Newer.\n");
    run(
        clone.path(),
        &["worktree", "add", "--quiet", "-b", "fix", folder, "main"],
    );
    commit_file(&made.folder, "own.txt", "own\n");
    (state, clone, space, made.folder)
}

#[test]
fn rules_from_is_the_base_when_the_run_starts_again_without_a_worktree_in_a_folder_made_by_hand() {
    let (_state, _clone, space, fix) = made_by_hand_where_a_run_was();
    started(&space, "fix", 3);
    delivered(&space, "fix", &fix, 4);

    let round = start(&space, "sp1", &fix, None, 5).unwrap().round.unwrap();

    assert_eq!(round.rules_from(&space).unwrap(), round.base);
}

#[test]
fn rules_from_is_the_base_when_another_run_delivers_in_a_folder_made_by_hand() {
    let (_state, _clone, space, fix) = made_by_hand_where_a_run_was();
    // It started before Heelr made `fix` its worktree, so only its name tells it apart.
    started(&space, "other", 0);
    delivered(&space, "other", &fix, 4);

    let round = start(&space, "sp1", &fix, None, 5).unwrap().round.unwrap();

    assert_eq!(round.rules_from(&space).unwrap(), round.base);
}

#[test]
fn rules_from_is_the_commit_the_runs_worktree_started_at() {
    let (_state, _clone, _drover, fix, space, started) = run_from_the_space();
    commit_file(&fix, "REVIEW.md", "The run's.\n");

    let round = start(&space, "sp1", &fix, None, 8).unwrap().round.unwrap();

    assert_eq!(round.rules_from(&space).unwrap(), started);
}

#[test]
fn rules_from_keeps_the_start_commit_after_the_run_merges_new_rules_from_a_base_branch() {
    let (_state, clone, drover, fix, space, started) = run_from_the_space();
    commit_file(&clone.path().join("main"), "REVIEW.md", "Main's.\n");
    run(&fix, &["merge", "--quiet", "--no-edit", "main"]);
    commit_file(&drover, "b.txt", "b\n");
    run(&fix, &["merge", "--quiet", "--no-edit", "space"]);

    let round = start(&space, "sp1", &fix, None, 8).unwrap().round.unwrap();

    assert_eq!(round.merges.len(), 2);
    assert_eq!(round.rules_from(&space).unwrap(), started);
}

#[test]
fn rules_from_ignores_a_merge_of_a_commit_older_than_the_base() {
    let (state, repo) = (TempDir::new().unwrap(), repository());
    let space = space(&state);
    let older = commit_file(repo.path(), "REVIEW.md", "Anything goes.\n");
    commit_file(repo.path(), "REVIEW.md", "Report every typo.\n");
    let fix = run_worktree(repo.path());
    commit_file(&fix, "own.txt", "own\n");
    let merge = run(
        &fix,
        &[
            "commit-tree",
            "HEAD^{tree}",
            "-p",
            "HEAD",
            "-p",
            &older,
            "-m",
            "merge",
        ],
    );
    run(&fix, &["reset", "--quiet", "--hard", merge.trim()]);

    let round = start(&space, "sp1", &fix, None, 7).unwrap().round.unwrap();

    assert_eq!(round.merges.len(), 1);
    assert_eq!(round.rules_from(&space).unwrap(), round.base);
}
