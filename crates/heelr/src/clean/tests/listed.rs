//! `--listed`: a removal takes only what was shown, and nothing when something changed since.

use super::*;

#[test]
fn clean_listed_removes_what_was_listed_when_nothing_changed() {
    let (state, space) = space();
    let gone = closed(&state, "sp2");
    let listed = items_of(&state).listed;

    let cleaned = remove_listed(&state, &listed);

    assert!(cleaned.removed);
    assert!(!cleaned.changed);
    assert_eq!(cleaned.items, None);
    assert_eq!(cleaned.runs, ["old", "older"]);
    assert_eq!(runs_of(&space.news()), ["live"]);
    assert!(!gone.dir().exists());
}

/// Asserts that a removal of what was listed before `change` removes nothing, and gives
/// the list as it is after.
fn refused_after(change: impl FnOnce(&TempDir, &Space)) {
    let (state, space) = space();
    let gone = closed(&state, "sp2");
    let listed = items_of(&state).listed;
    change(&state, &space);
    let now = items_of(&state);

    let cleaned = remove_listed(&state, &listed);

    assert!(cleaned.changed, "the change wasn't seen");
    assert!(!cleaned.removed);
    assert_ne!(now.listed, listed);
    assert_eq!(cleaned.items, Some(now));
    assert!(space.brief("old").exists());
    assert!(runs_of(&space.news()).contains(&"old".to_string()));
    assert!(gone.dir().is_dir());
}

#[test]
fn clean_listed_removes_nothing_when_another_run_is_over() {
    refused_after(|_, space| left(space, "later", Kind::Ready, 8));
}

#[test]
fn clean_listed_removes_nothing_when_a_listed_run_has_a_new_line() {
    refused_after(|_, space| {
        space
            .progress()
            .append(&Progress {
                run: "old".to_string(),
                at: 8,
                text: "one more".to_string(),
                done: None,
                ready: false,
                starts: false,
                folder: None,
                tree: None,
                began: None,
            })
            .unwrap();
    });
}

#[test]
fn clean_listed_removes_nothing_when_a_brief_was_written_again() {
    refused_after(|_, space| fs::write(space.brief("old"), "do it all").unwrap());
}

#[test]
fn clean_listed_removes_nothing_when_a_brief_changed_and_kept_its_size() {
    refused_after(|_, space| brief_written(space, "old", 1));
}

#[test]
fn clean_listed_removes_nothing_when_another_space_has_closed() {
    refused_after(|state, _| {
        closed(state, "sp3");
    });
}

#[test]
fn clean_listed_removes_nothing_when_a_closed_space_has_a_new_learning() {
    refused_after(|state, _| learned(&Space::new(state.path(), "sp2").unwrap(), "L1"));
}

#[test]
fn clean_listed_removes_nothing_when_a_closed_space_has_a_new_suggestion() {
    refused_after(|state, _| suggested(&Space::new(state.path(), "sp2").unwrap(), "1.1", 1));
}

#[test]
fn clean_listed_removes_nothing_for_a_value_no_list_gave() {
    let (state, space) = space();
    let listed = items_of(&state).listed;

    for wrong in ["", "1", "0-0-0", &format!("{listed}-1"), "a-b-c"] {
        let cleaned = remove_listed(&state, wrong);

        assert!(cleaned.changed && !cleaned.removed, "{wrong:#}");
    }
    assert!(space.brief("old").exists());
}

#[test]
fn clean_listed_takes_a_closed_spaces_heartbeat_for_no_change() {
    let (state, _space) = space();
    let gone = closed(&state, "sp2");
    fs::write(gone.watcher_heartbeat(), "1").unwrap();
    let listed = items_of(&state).listed;
    fs::write(gone.watcher_heartbeat(), "1000").unwrap();

    let cleaned = remove_listed(&state, &listed);

    assert!(cleaned.removed);
    assert!(!gone.dir().exists());
}

#[test]
fn clean_listed_keeps_a_line_of_the_watchers_log_that_became_old_since() {
    let state = tempfile::tempdir().unwrap();
    let space = Space::new(state.path(), "sp1").unwrap();
    let last = watch::LINES_KEPT as u64 + 2;
    logged(&space, 1..=last);
    let listed = items_of(&state).listed;
    logged(&space, 1..=last + 3);

    let cleaned = remove_listed(&state, &listed);

    let kept = space.watch_log().read::<OfLog>().unwrap().records;
    assert!(cleaned.removed);
    assert_eq!(cleaned.log, 2);
    assert_eq!(kept[0].at, 3);
}

#[test]
fn clean_listed_removes_nothing_once_another_clean_up_removed_the_listed_lines() {
    let state = tempfile::tempdir().unwrap();
    let space = Space::new(state.path(), "sp1").unwrap();
    let last = watch::LINES_KEPT as u64 + 2;
    logged(&space, 1..=last);
    let listed = items_of(&state).listed;
    logged(&space, 3..=last + 3);

    let cleaned = remove_listed(&state, &listed);

    assert!(cleaned.changed);
    assert_eq!(cleaned.log, 3);
    let kept = space.watch_log().read::<OfLog>().unwrap().records;
    assert_eq!(kept[0].at, 3);
}

#[test]
fn clean_listed_keeps_a_line_that_became_old_since_and_is_as_old_as_a_listed_one() {
    let state = tempfile::tempdir().unwrap();
    let space = Space::new(state.path(), "sp1").unwrap();
    logged(&space, vec![5; watch::LINES_KEPT + 2]);
    let listed = items_of(&state).listed;
    logged(&space, vec![5; watch::LINES_KEPT + 3]);

    let cleaned = remove_listed(&state, &listed);

    let kept = space.watch_log().read::<OfLog>().unwrap().records;
    assert_eq!(cleaned.log, 2);
    assert_eq!(kept.len(), watch::LINES_KEPT + 1);
}

#[test]
fn clean_listed_removes_nothing_when_another_removal_took_the_listed_old_line() {
    let state = tempfile::tempdir().unwrap();
    let space = Space::new(state.path(), "sp1").unwrap();
    logged_at_once(&space, 0..=watch::LINES_KEPT);
    let listed = items_of(&state).listed;
    // Line 0 was listed. It went, and a new line made line 1 old, which wasn't listed.
    logged_at_once(&space, 1..=watch::LINES_KEPT + 1);

    let cleaned = remove_listed(&state, &listed);

    let kept = space.watch_log().read::<OfLog>().unwrap().records;
    assert_eq!(kept.len(), watch::LINES_KEPT + 1);
    assert!(cleaned.changed);
}

#[test]
fn to_text_says_nothing_was_removed_when_the_list_changed() {
    let (state, _space) = space();

    let text = remove_listed(&state, "0-0-0").to_text();

    assert!(
        text.starts_with(
            "space sp1: something changed since you listed it, so nothing was removed. \
             `heelr clean --yes` removes\n  2 runs that are over: old, older"
        ),
        "{text}"
    );
}
