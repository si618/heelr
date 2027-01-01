//! What each round brought, on real repositories: merges, rewritten branches, and commits that
//! are gone.

use std::fs;
use std::path::PathBuf;

use tempfile::TempDir;

use super::*;
use crate::diff;
use crate::git::fixture::{commit_file, repository, run, run_worktree};
use crate::review::{again, reference, start};

/// A run's worktree off `main`, and the space that reviews it.
fn of_run() -> (TempDir, TempDir, PathBuf, Space) {
    let (state, repo) = (TempDir::new().unwrap(), repository());
    let fix = run_worktree(repo.path());
    let space = Space::own(state.path(), "sp1").unwrap();
    (state, repo, fix, space)
}

/// Opens the next round, and gives what it brought.
fn open(space: &Space, fix: &Path) -> Brought {
    let opened = start(space, "sp1", fix, None, 7).unwrap();
    opened.round.unwrap().commits.unwrap()
}

/// What the diff of round `n` says each round brought, the oldest first.
fn listed(space: &Space, fix: &Path, n: u32) -> Vec<Commits> {
    let diff = diff::of_round(space, "sp1", fix, Some(n), &[]).unwrap();
    diff.rounds
        .into_iter()
        .map(|it| it.commits.unwrap())
        .collect()
}

fn messages_of(commits: &Commits) -> Vec<&str> {
    commits
        .listed
        .iter()
        .map(|it| it.message.as_str())
        .collect()
}

#[test]
fn a_round_brings_the_commits_since_the_round_before_newest_first() {
    let (_state, _repo, fix, space) = of_run();
    let one = commit_file(&fix, "one.txt", "1\n");
    let two = commit_file(&fix, "two.txt", "2\n");
    let first = open(&space, &fix);
    let three = commit_file(&fix, "three.txt", "3\n");

    let second = open(&space, &fix);

    assert_eq!((first.ids, first.count), (vec![two, one], 2));
    assert_eq!((second.ids, second.count), (vec![three], 1));
    assert!(!first.rewritten && !first.uncommitted);
    assert!(!second.rewritten && !second.uncommitted);
}

#[test]
fn a_round_says_whether_it_holds_work_no_commit_holds() {
    let (_state, _repo, fix, space) = of_run();
    let brings = |uncommitted| Brought {
        uncommitted,
        ..Brought::default()
    };
    fs::write(fix.join("new.txt"), "new\n").unwrap();

    let first = open(&space, &fix);
    commit_file(&fix, "new.txt", "newer\n");
    open(&space, &fix);
    let read_again = again(&space, "sp1", &fix, 8).unwrap().unwrap();

    assert_eq!(first, brings(true));
    assert_eq!(read_again.commits, Some(brings(false)));
}

#[test]
fn a_repository_with_no_commit_brings_uncommitted_work_alone() {
    let (state, folder) = (TempDir::new().unwrap(), TempDir::new().unwrap());
    run(folder.path(), &["init", "--quiet"]);
    fs::write(folder.path().join("new.txt"), "new\n").unwrap();
    let space = Space::own(state.path(), "sp1").unwrap();

    let first = open(&space, folder.path());

    assert!(first.uncommitted && first.ids.is_empty());
}

#[test]
fn a_merge_is_one_commit_whichever_branch_it_brought_in() {
    for branch in ["main", "other"] {
        let (_state, repo, fix, space) = of_run();
        let own = commit_file(&fix, "own.txt", "own\n");
        if branch == "other" {
            run(repo.path(), &["switch", "--quiet", "-c", "other"]);
        }
        commit_file(repo.path(), "a.txt", "a\n");
        run(repo.path(), &["switch", "--quiet", "main"]);
        run(&fix, &["merge", "--quiet", "--no-edit", branch]);
        let merge = git::head(&fix).unwrap().unwrap();

        assert_eq!(open(&space, &fix).ids, [merge, own], "{branch}");
    }
}

#[test]
fn a_rewritten_branch_lists_what_it_holds_now_and_did_not_then() {
    for (rewrite, lists) in [
        (
            &["rebase", "--quiet", "main"][..],
            &["two.txt", "one.txt"][..],
        ),
        (
            &["commit", "--quiet", "--amend", "--message", "better"],
            &["better"],
        ),
        (&["reset", "--quiet", "--hard", "HEAD~1"], &[]),
    ] {
        let (_state, repo, fix, space) = of_run();
        commit_file(&fix, "one.txt", "1\n");
        commit_file(&fix, "two.txt", "2\n");
        open(&space, &fix);
        commit_file(repo.path(), "main.txt", "main\n");
        fs::write(fix.join("more.txt"), "more\n").unwrap();
        run(&fix, rewrite);

        open(&space, &fix);

        let commits = listed(&space, &fix, 2);
        assert!(commits[1].rewritten && !commits[0].rewritten, "{rewrite:?}");
        assert_eq!(messages_of(&commits[1]), lists);
        assert_eq!(messages_of(&commits[0]), ["two.txt", "one.txt"]);
    }
}

#[test]
fn a_message_is_as_its_author_wrote_it_whatever_git_is_set_to_print() {
    let (_state, _repo, fix, space) = of_run();
    run(&fix, &["config", "log.showSignature", "true"]);
    run(&fix, &["config", "i18n.logOutputEncoding", "ISO-8859-1"]);
    let message = "Café\n\nWhy.\n\nRefs: #1";
    let commit = ["commit", "--quiet", "--allow-empty", "--message", message];
    fs::write(fix.join("new.txt"), "new\n").unwrap();
    run(&fix, &commit);
    open(&space, &fix);

    let commits = listed(&space, &fix, 1);

    assert_eq!(messages_of(&commits[0]), [message]);
    assert!(!commits[0].listed[0].cut);
}

#[test]
fn a_diff_lists_its_own_round_and_the_earlier_ones_and_counts_the_later_ones() {
    let (_state, _repo, fix, space) = of_run();
    for name in ["one.txt", "two.txt", "three.txt"] {
        commit_file(&fix, name, name);
        open(&space, &fix);
    }

    let commits = listed(&space, &fix, 2);

    let each: Vec<_> = commits
        .iter()
        .map(|it| (it.count, messages_of(it)))
        .collect();
    assert_eq!(
        each,
        [(1, vec!["one.txt"]), (1, vec!["two.txt"]), (1, vec![])]
    );
}

#[test]
fn a_diff_opens_and_counts_the_commits_git_no_longer_has() {
    let (_state, repo, fix, space) = of_run();
    commit_file(&fix, "one.txt", "1\n");
    open(&space, &fix);
    run(&fix, &["commit", "--quiet", "--amend", "--message", "kept"]);
    fs::write(fix.join("more.txt"), "more\n").unwrap();
    open(&space, &fix);
    git::forget(repo.path(), &reference("sp1", "fix", 1)).unwrap();
    let now = ["--expire=now", "--expire-unreachable=now", "--all"];
    let expire = [&["reflog", "expire"][..], &now].concat();
    run(repo.path(), &expire);
    run(&fix, &expire);
    run(repo.path(), &["gc", "--quiet", "--prune=now"]);

    let commits = listed(&space, &fix, 2);

    assert_eq!((commits[0].count, commits[0].gone), (1, 1));
    assert_eq!(messages_of(&commits[0]), Vec::<&str>::new());
    assert_eq!(commits[1].gone, 0);
    assert_eq!(messages_of(&commits[1]), ["kept"]);
}

#[test]
fn list_stops_at_each_limit_over_all_rounds_and_keeps_each_title() {
    let (_state, _repo, fix, space) = of_run();
    let message = format!("title\n\n{}", "x".repeat(3_000));
    commit_file(&fix, "one.txt", "1\n");
    run(
        &fix,
        &["commit", "--quiet", "--amend", "--message", &message],
    );
    let id = git::head(&fix).unwrap().unwrap();
    let mut round = start(&space, "sp1", &fix, None, 7).unwrap().round.unwrap();
    round.commits = Some(Brought {
        ids: vec![id; 150],
        count: 150,
        ..Brought::default()
    });
    let second = Round {
        n: 2,
        ..round.clone()
    };
    let rounds = [round, second];
    let mut summaries = crate::review::summary::of(&rounds, &[]);

    list(&fix, &rounds, 2, &mut summaries).unwrap();

    let [first, second] = [0, 1].map(|at| summaries[at].commits.as_ref().unwrap());
    assert_eq!((first.count, first.listed.len(), first.gone), (150, 50, 0));
    assert_eq!((second.count, second.listed.len()), (150, 150));
    assert_eq!(messages_of(second)[0], message);
    assert_eq!(messages_of(first), ["title"; 50]);
}

#[test]
fn shortened_cuts_at_the_most_characters_lines_or_bytes() {
    let long = format!("a\n{}", "é".repeat(MESSAGE_MOST));
    let tall = "a\n".repeat(LINES_MOST + 1);

    let (characters, cut) = shortened(&long, usize::MAX);
    let (lines, cut_lines) = shortened(&tall, usize::MAX);

    assert_eq!((characters.chars().count(), cut), (MESSAGE_MOST, true));
    assert_eq!((lines.lines().count(), cut_lines), (LINES_MOST, true));
    assert_eq!(shortened("a\néé", 5), ("a\né".to_string(), true));
    assert_eq!(shortened("a\néé", 6), ("a\néé".to_string(), false));
}

#[test]
fn shortened_keeps_a_title_up_to_its_own_most_when_there_is_no_room() {
    let title = "é".repeat(TITLE_MOST);

    assert_eq!(shortened(&title, 0), (title.clone(), false));
    assert_eq!(
        shortened(&format!("{title}é"), 9_999),
        (title.clone(), true)
    );
    assert_eq!(shortened(&format!("{title}\n\nwhy"), 0), (title, true));
}
