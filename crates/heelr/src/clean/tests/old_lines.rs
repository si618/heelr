//! The old lines of the watcher's log.

use super::*;

#[test]
fn clean_lists_the_old_lines_of_the_watchers_log_and_removes_them_when_told() {
    let state = tempfile::tempdir().unwrap();
    let space = Space::new(state.path(), "sp1").unwrap();
    let last = watch::LINES_KEPT as u64 + 3;
    logged(&space, 1..=last);
    let lines = || space.watch_log().read::<OfLog>().unwrap().records.len();

    let listed = clean(&hc(), state.path(), Some("sp1"), false, NOW).unwrap();
    let untouched = lines();
    let cleaned = clean(&hc(), state.path(), Some("sp1"), true, NOW).unwrap();
    let again = clean(&hc(), state.path(), Some("sp1"), true, NOW).unwrap();

    assert_eq!(listed.log, 3);
    assert!(!listed.is_empty());
    assert!(!listed.left_by_others());
    assert_eq!(untouched, watch::LINES_KEPT + 3);
    assert_eq!(cleaned.log, 3);
    assert_eq!(lines(), watch::LINES_KEPT);
    assert!(again.is_empty(), "{again:?}");
}

#[test]
fn clean_hidden_keeps_a_line_of_the_watchers_log_from_its_days() {
    let state = tempfile::tempdir().unwrap();
    let space = Space::new(state.path(), "sp1").unwrap();
    let since = NOW - 7 * DAY;
    let newer = (0..watch::LINES_KEPT as u64).map(|n| NOW + n);
    logged(
        &space,
        [since - 2, since - 1, since].into_iter().chain(newer),
    );

    let cleaned = clean_hidden(&hc(), state.path(), "sp1", 7, NOW).unwrap();

    let kept = space.watch_log().read::<OfLog>().unwrap().records;
    assert_eq!(cleaned.log, 2);
    assert_eq!(kept.len(), watch::LINES_KEPT + 1);
    assert_eq!(kept[0].at, since);
}
