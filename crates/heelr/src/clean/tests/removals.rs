//! A removal that runs, and why the last one failed or was stopped.

use std::assert_matches;

use super::*;

#[test]
fn clean_lists_nothing_while_a_removal_runs_and_everything_once_it_ends() {
    let (state, space) = space();
    let removing = Removing::hold(&space).unwrap();

    let during = clean(&hc(), state.path(), Some("sp1"), false, NOW).unwrap();
    drop(removing);
    let after = clean(&hc(), state.path(), Some("sp1"), false, NOW).unwrap();

    assert!(during.removing);
    assert_eq!((during.runs.len(), during.items.clone()), (0, None));
    assert!(
        during.to_text().contains("is removing now"),
        "{}",
        during.to_text()
    );
    assert!(!after.removing);
    assert_eq!(after.runs, ["old", "older"]);
    assert_eq!(after.failed, None);
}

#[test]
fn clean_holds_the_space_while_it_removes() {
    let (_state, space) = space();

    let found = Removing::hold(&space)
        .unwrap()
        .run(taking(&[]), || under_way::find(&space));

    assert_matches!(found.unwrap(), UnderWay::Running);
}

#[test]
fn clean_says_why_the_last_removal_failed_until_one_succeeds() {
    let (state, space) = space();
    let list = || clean(&hc(), state.path(), Some("sp1"), false, NOW).unwrap();
    // A folder where the brief was can't be removed as a file.
    fs::remove_file(space.brief("old")).unwrap();
    fs::create_dir(space.brief("old")).unwrap();

    let error = clean(&hc(), state.path(), Some("sp1"), true, NOW).unwrap_err();
    let after = list();
    let refused = remove_listed(&state, "0-0-0");
    let still = list();
    fs::remove_dir(space.brief("old")).unwrap();
    fs::write(space.brief("old"), "brief").unwrap();
    let removed = clean(&hc(), state.path(), Some("sp1"), true, NOW).unwrap();
    left(&space, "later", Kind::Ready, 8);
    let next = list();

    assert_eq!(after.failed, Some(format!("{error:#}")));
    assert!(after.to_text().contains(&format!("{error:#}")));
    assert!(refused.changed);
    assert_eq!(still.failed, after.failed);
    assert!(removed.removed);
    assert_eq!(fs::read_to_string(space.clean_lock()).unwrap(), "");
    assert_eq!(next.runs, ["later"]);
    assert_eq!(next.failed, None);
}

/// What a removal at `NOW` was to take, when that was `runs`, which had no brief.
fn taking(runs: &[&str]) -> Taking {
    Taking {
        at: NOW,
        runs: runs.iter().map(|run| (run.to_string(), None)).collect(),
        reviews: Vec::new(),
        closed: Vec::new(),
        demos: Vec::new(),
        log: None,
    }
}

/// Leaves `space` as a removal of `taking` does when it's killed before it removes
/// anything.
fn stopped(space: &Space, taking: Taking) {
    let run = std::panic::AssertUnwindSafe(|| {
        Removing::hold(space)
            .unwrap()
            .run(taking, || -> anyhow::Result<()> { panic!("stopped") })
    });
    std::panic::catch_unwind(run).unwrap_err();
}

/// Why the last removal in `sp1` failed, as a list says it after `NOW`.
fn failed_of(state: &TempDir) -> Option<String> {
    let later = NOW + 2 * DAY;
    clean(&hc(), state.path(), Some("sp1"), false, later)
        .unwrap()
        .failed
}

const STOPPED: &str = "it was stopped before it finished";

#[test]
fn clean_says_that_the_last_removal_was_stopped_until_what_it_was_to_take_is_gone() {
    let (state, space) = space();
    stopped(&space, taking(&["old"]));

    let before = failed_of(&state);
    // The watcher's own removal takes what's left, and a run of the same name ends later.
    clean_hidden(&hc(), state.path(), "sp1", 0, u64::MAX).unwrap();
    left(&space, "old", Kind::Ready, NOW);
    let after = clean(&hc(), state.path(), Some("sp1"), false, NOW + 2 * DAY).unwrap();

    assert_eq!(before.as_deref(), Some(STOPPED));
    assert_eq!(after.runs, ["old"]);
    assert_eq!(after.failed, None);
}

/// Whether a list still shows that a removal of the run `old` was stopped, when only the
/// log `kept` (news, progress, or sessions) holds lines of `old`, and `old` has no brief.
fn stop_is_shown_when_only(kept: fn(&Space) -> crate::state::Log) -> bool {
    let (state, space) = space();
    for log in [space.news(), space.progress(), space.sessions()] {
        if log.path() != kept(&space).path() {
            log.retain(|line: &OfRun| line.run != "old").unwrap();
        }
    }
    fs::remove_file(space.brief("old")).unwrap();
    stopped(&space, taking(&["old"]));

    failed_of(&state).is_some()
}

#[test]
fn clean_knows_a_stopped_removal_left_a_runs_news_alone() {
    assert!(stop_is_shown_when_only(Space::news));
}

#[test]
fn clean_knows_a_stopped_removal_left_a_runs_progress_alone() {
    assert!(stop_is_shown_when_only(Space::progress));
}

#[test]
fn clean_knows_a_stopped_removal_left_a_runs_sessions_alone() {
    assert!(stop_is_shown_when_only(Space::sessions));
}

#[test]
fn clean_knows_what_a_stopped_removal_left_by_a_brief_a_space_or_a_log_line() {
    let (state, space) = space();
    for log in [space.news(), space.progress(), space.sessions()] {
        fs::remove_file(log.path()).unwrap();
    }
    closed(&state, "sp2");
    logged(&space, 1..=watch::LINES_KEPT as u64 + 5);
    let written = brief_time(&space, "old");
    let said = |taking| {
        stopped(&space, taking);
        failed_of(&state).is_some()
    };
    let brief = |written| Taking {
        runs: vec![("old".to_string(), written)],
        ..taking(&[])
    };
    let space_closed = |name: &str| Taking {
        closed: vec![name.to_string()],
        ..taking(&[])
    };
    let line = |at: u64| Logged {
        at,
        text: format!("line {at}"),
    };
    let log = |line: Option<Logged>| Taking {
        log: line.as_ref().map(Logged::digest),
        ..taking(&[])
    };

    assert!(said(brief(written)));
    assert!(!said(brief(written.map(|at| at - 1))), "another brief");
    assert!(!said(brief(None)), "a brief written since");
    let other = Taking {
        runs: vec![("another".to_string(), written)],
        ..taking(&[])
    };
    assert!(!said(other), "the brief of a run with another name");
    assert!(said(space_closed("sp2")));
    assert!(!said(space_closed("sp3")));
    assert!(said(log(Some(line(5)))));
    assert!(!said(log(Some(line(6)))), "a line that stays");
    assert!(!said(log(None)));
}

#[test]
fn clean_knows_a_review_a_stopped_removal_left_from_a_later_one_of_its_name() {
    let state = tempfile::tempdir().unwrap();
    let space = Space::new(state.path(), "sp1").unwrap();
    let repository = repository();
    let head = head_of(repository.path());
    let gone = repository.path().join("gone");
    reviewed(&space, repository.path(), &gone, "gone", &head);
    let round = items_of(&state).reviews[0].rounds[0].at;
    let said = |at, name: &str| {
        let reviews = vec![name.to_string()];
        stopped(
            &space,
            Taking {
                at,
                reviews,
                ..taking(&[])
            },
        );
        failed_of(&state).is_some()
    };

    assert!(said(round + 1, "gone"));
    assert!(!said(round, "gone"), "a round frozen since");
    assert!(!said(round + 1, "other"));
}

#[test]
fn a_failed_removal_of_a_list_records_the_old_lines_that_were_listed() {
    let (state, space) = space();
    logged(&space, 1..=watch::LINES_KEPT as u64 + 5);
    fs::remove_file(space.brief("old")).unwrap();
    fs::create_dir(space.brief("old")).unwrap();
    let fifth = watch::old_lines(&space, None).unwrap()[4].clone();
    let listed = items_of(&state).listed;
    logged(&space, 1..=watch::LINES_KEPT as u64 + 8);

    clean_listed(&hc(), state.path(), Some("sp1"), &listed, NOW).unwrap_err();

    let said = fs::read_to_string(space.clean_lock()).unwrap();
    let said: serde_json::Value = serde_json::from_str(&said).unwrap();
    assert_eq!(said["taking"]["log"], fifth.digest());
}

#[test]
fn a_failed_removal_records_everything_it_was_to_take() {
    let (state, space) = space();
    let repository = repository();
    let head = head_of(repository.path());
    let gone = repository.path().join("gone");
    reviewed(&space, repository.path(), &gone, "gone", &head);
    closed(&state, "sp2");
    logged(&space, 1..=watch::LINES_KEPT as u64 + 5);
    let fifth = watch::old_lines(&space, None).unwrap()[4].clone();
    let written = brief_time(&space, "older");
    fs::remove_file(space.brief("old")).unwrap();
    fs::create_dir(space.brief("old")).unwrap();

    clean(&hc(), state.path(), Some("sp1"), true, NOW).unwrap_err();

    let said = fs::read_to_string(space.clean_lock()).unwrap();
    let said: serde_json::Value = serde_json::from_str(&said).unwrap();
    let taking = &said["taking"];
    assert_eq!(taking["at"], NOW);
    assert_eq!(taking["runs"][1], serde_json::json!(["older", written]));
    assert_eq!(taking["reviews"], serde_json::json!(["gone"]));
    assert_eq!(taking["closed"], serde_json::json!(["sp2"]));
    assert_eq!(taking["log"], fifth.digest());
}

#[test]
fn clean_ties_no_failure_to_a_line_as_old_as_one_the_failed_removal_was_to_take() {
    let state = tempfile::tempdir().unwrap();
    let space = Space::new(state.path(), "sp1").unwrap();
    logged_at_once(&space, 0..watch::LINES_KEPT + 2);
    // A folder where a brief would be can't be removed as a file.
    fs::create_dir_all(space.brief("old")).unwrap();
    clean(&hc(), state.path(), Some("sp1"), true, NOW).unwrap_err();
    fs::remove_dir(space.brief("old")).unwrap();

    let both_left = failed_of(&state);
    logged_at_once(&space, 1..watch::LINES_KEPT + 3);
    let one_left = failed_of(&state);
    logged_at_once(&space, 2..watch::LINES_KEPT + 4);
    let none_left = failed_of(&state);

    assert!(both_left.is_some());
    assert!(one_left.is_some());
    assert_eq!(none_left, None);
}

#[test]
fn clean_says_a_removal_failed_partway_through_a_reviews_files_until_a_later_one_takes_them() {
    let state = tempfile::tempdir().unwrap();
    let space = Space::new(state.path(), "sp1").unwrap();
    let repository = repository();
    let head = head_of(repository.path());
    let gone = repository.path().join("gone");
    reviewed(&space, repository.path(), &gone, "gone", &head);
    // A folder where a submission was can't be removed as a file, and its name sorts after
    // the rounds log's.
    let submission = space.submission("gone", "S1");
    fs::remove_file(&submission).unwrap();
    fs::create_dir(&submission).unwrap();

    let error = clean(&hc(), state.path(), Some("sp1"), true, NOW).unwrap_err();
    let after = clean(&hc(), state.path(), Some("sp1"), false, NOW).unwrap();
    fs::remove_dir(&submission).unwrap();
    let removed = clean(&hc(), state.path(), Some("sp1"), true, NOW).unwrap();

    assert_eq!(after.reviews, ["gone"]);
    assert_eq!(after.failed, Some(format!("{error:#}")));
    assert_eq!(removed.reviews, ["gone"]);
    assert_eq!(names(&space.reviews()).unwrap(), Vec::<String>::new());
}
