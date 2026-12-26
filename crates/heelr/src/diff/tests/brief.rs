//! The brief of the run a round reviews.

use super::*;
use crate::run::Progress;
use crate::state::write_whole;

/// Records that `fix-anchors` started at `at`, or that it was delivered in `folder` then.
fn record(space: &Space, at: u64, folder: Option<&Path>) {
    let progress = Progress {
        run: "fix-anchors".to_string(),
        at,
        text: String::new(),
        done: None,
        ready: folder.is_some(),
        starts: folder.is_none(),
        folder: folder.map(Path::to_path_buf),
        tree: None,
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
