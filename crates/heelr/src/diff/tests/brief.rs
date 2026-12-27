//! The brief of the run a round reviews.

use super::*;
use crate::fixes::{self, Parcel, fixture::without_worker};
use crate::run::Progress;
use crate::state::write_whole;

/// Records that `fix-anchors` started at `at`, or that it was delivered in `folder` then.
fn record(space: &Space, at: u64, folder: Option<&Path>) {
    record_run(space, "fix-anchors", at, folder);
}

fn record_run(space: &Space, run: &str, at: u64, folder: Option<&Path>) {
    let progress = Progress {
        run: run.to_string(),
        at,
        text: String::new(),
        done: None,
        ready: folder.is_some(),
        starts: folder.is_none(),
        folder: folder.map(Path::to_path_buf),
        tree: None,
        began: None,
    };
    space.progress().append(&progress).unwrap();
}

/// A review with a round opened at 1 and one opened at 3, and a brief for `fix-anchors`.
fn briefed() -> (TempDir, TempDir, Space) {
    let (state, repo, space) = two_rounds();
    write_whole(&space.brief("fix-anchors"), "Keep an anchor on its line.\n").unwrap();
    (state, repo, space)
}

fn brief_in(space: &Space, repo: &TempDir, round: u32) -> Option<RunBrief> {
    of_round(space, "sp1", repo.path(), Some(round), &[])
        .unwrap()
        .brief
}

#[test]
fn of_round_names_the_brief_of_the_run_and_when_it_last_started() {
    let (_state, repo, space) = briefed();
    record(&space, 1, None);
    record(&space, 2, None);
    record(&space, 3, Some(repo.path()));

    let brief = brief_in(&space, &repo, 2);

    let expected = RunBrief {
        run: "fix-anchors".to_string(),
        path: "briefs/fix-anchors.md".to_string(),
        started: Some(2),
    };
    assert_eq!(brief, Some(expected));
}

#[test]
fn of_round_has_no_brief_for_a_round_opened_before_a_run_was_delivered() {
    let (_state, repo, space) = briefed();
    record(&space, 2, Some(repo.path()));

    let brief = brief_in(&space, &repo, 1);

    assert_eq!(brief, None);
}

#[test]
fn of_round_names_the_run_each_round_froze_when_two_were_delivered_in_one_folder() {
    let (_state, repo, space) = briefed();
    write_whole(&space.brief("add-totals"), "Add the totals.\n").unwrap();
    record(&space, 1, Some(repo.path()));
    record_run(&space, "add-totals", 2, Some(repo.path()));

    let runs = [1, 2].map(|round| brief_in(&space, &repo, round).unwrap().run);

    assert_eq!(runs, ["fix-anchors", "add-totals"]);
}

#[test]
fn of_round_has_no_brief_for_a_round_opened_before_its_run_last_started() {
    let (_state, repo, space) = briefed();
    record(&space, 0, None);
    record(&space, 1, Some(repo.path()));
    record(&space, 2, None);
    record(&space, 3, Some(repo.path()));

    let started = [1, 2].map(|round| brief_in(&space, &repo, round).map(|it| it.started));

    assert_eq!(started, [None, Some(Some(2))]);
}

#[test]
fn of_round_has_no_brief_when_its_run_started_between_the_delivery_and_the_round() {
    let (_state, repo, space) = briefed();
    record(&space, 0, None);
    record(&space, 1, Some(repo.path()));
    record(&space, 2, None);

    let brief = brief_in(&space, &repo, 2);

    assert_eq!(brief, None);
}

#[test]
fn of_round_keeps_the_brief_when_the_worker_is_started_again() {
    let (_state, repo, space) = briefed();
    record(&space, 0, None);
    record(&space, 1, Some(repo.path()));
    let before = brief_in(&space, &repo, 1);
    let worktree = name_of(&repo);
    let round = review::rounds(&space, &worktree, &git::root(repo.path()).unwrap())
        .unwrap()
        .remove(0);
    let parcel = Parcel {
        path: &space.fixes(&worktree, 1),
        text: "Fix F1.",
        pointer: "Read the findings.",
    };

    let hc = without_worker();
    let run = "fix-anchors".to_string();
    fixes::send(
        &hc,
        &space,
        "sp1",
        Vec::new(),
        &worktree,
        &round,
        run,
        &parcel,
    )
    .unwrap();

    assert_eq!(hc.launched.borrow().len(), 1);
    assert_eq!(before.as_ref().unwrap().started, Some(0));
    assert_eq!(brief_in(&space, &repo, 1), before);
}

#[test]
fn of_round_has_no_brief_once_it_has_been_cleaned_up() {
    let (_state, repo, space) = briefed();
    record(&space, 2, Some(repo.path()));
    fs::remove_file(space.brief("fix-anchors")).unwrap();

    let brief = brief_in(&space, &repo, 2);

    assert_eq!(brief, None);
}

#[test]
fn of_round_says_no_start_when_the_space_holds_no_record_of_it() {
    let (_state, repo, space) = briefed();
    record(&space, 2, Some(repo.path()));

    let brief = brief_in(&space, &repo, 2).unwrap();

    assert_eq!(brief.started, None);
}
