//! What `heelr clean` prints for a person.

use super::*;

#[test]
fn to_text_counts_the_old_lines_of_the_watchers_log() {
    let state = tempfile::tempdir().unwrap();
    let space = Space::new(state.path(), "sp1").unwrap();
    logged(&space, 1..=watch::LINES_KEPT as u64 + 1);

    let listed = clean(&hc(), state.path(), Some("sp1"), false, NOW).unwrap();
    logged(&space, 1..=watch::LINES_KEPT as u64 + 2);
    let cleaned = clean(&hc(), state.path(), Some("sp1"), true, NOW).unwrap();

    assert_eq!(
        listed.to_text(),
        "space sp1: `heelr clean --yes` removes\n  \
         1 line of the watcher's log, which keeps its newest 500"
    );
    assert_eq!(
        cleaned.to_text(),
        "space sp1: removed\n  2 lines of the watcher's log, which keeps its newest 500"
    );
}

#[test]
fn to_text_names_the_space_by_its_name_and_its_id() {
    let state = tempfile::tempdir().unwrap();
    Space::new(state.path(), "sp1").unwrap();
    let mut hc = hc();
    hc.terminals[0]
        .labels
        .insert(WHERE_LABEL.to_string(), "Heelr / live".to_string());

    let none = clean(&hc, state.path(), Some("sp1"), false, NOW).unwrap();

    assert_eq!(none.to_text(), "nothing to clean up in space Heelr (sp1)");
}

#[test]
fn to_text_names_the_spaces_that_have_closed() {
    let state = tempfile::tempdir().unwrap();
    Space::new(state.path(), "sp1").unwrap();
    closed(&state, "sp2");
    closed(&state, "sp3");

    let listed = clean(&hc(), state.path(), Some("sp1"), false, NOW).unwrap();
    let cleaned = clean(&hc(), state.path(), Some("sp1"), true, NOW).unwrap();
    let none = clean(&hc(), state.path(), Some("sp1"), true, NOW).unwrap();

    assert_eq!(
        listed.to_text(),
        "space sp1: `heelr clean --yes` removes\n  \
         everything left by 2 spaces that have closed: sp2, sp3"
    );
    assert_eq!(
        cleaned.to_text(),
        "space sp1: removed\n  everything left by 2 spaces that have closed: sp2, sp3"
    );
    assert_eq!(none.to_text(), "nothing to clean up in space sp1");
}

#[test]
fn to_text_names_a_closed_spaces_unread_learnings() {
    let state = tempfile::tempdir().unwrap();
    Space::new(state.path(), "sp1").unwrap();
    let gone = closed(&state, "sp2");
    learned(&gone, "L1");

    let listed = clean(&hc(), state.path(), Some("sp1"), false, NOW).unwrap();

    assert_eq!(
        listed.to_text(),
        "space sp1: `heelr clean --yes` removes\n  \
         everything left by 1 space that has closed: sp2\n    \
         space sp2 has 1 learning no reflection has read: L1. \
         `heelr reflect --space sp2` writes them to a file in the space, so read it before `heelr clean --yes`"
    );
}

#[test]
fn to_text_names_a_closed_spaces_reflections() {
    let state = tempfile::tempdir().unwrap();
    Space::new(state.path(), "sp1").unwrap();
    let gone = closed(&state, "sp2");
    reflected(&gone);

    let listed = clean(&hc(), state.path(), Some("sp1"), false, NOW).unwrap();

    assert_eq!(
        listed.to_text(),
        format!(
            "space sp1: `heelr clean --yes` removes\n  \
             everything left by 1 space that has closed: sp2\n    \
             space sp2 has 1 reflection, which goes with it: {}",
            gone.reflection(1).display()
        )
    );
}

#[test]
fn to_text_says_what_would_go_and_how_to_remove_it() {
    let (state, space) = space();
    let repository = repository();
    let gone = repository.path().join("gone");
    reviewed(
        &space,
        repository.path(),
        &gone,
        "gone",
        &head_of(repository.path()),
    );

    let listed = clean(&hc(), state.path(), Some("sp1"), false, NOW).unwrap();
    let cleaned = clean(&hc(), state.path(), Some("sp1"), true, NOW).unwrap();

    assert_eq!(
        listed.to_text(),
        "space sp1: `heelr clean --yes` removes\n  \
         2 runs that are over: old, older\n    \
         2 pieces of news, 4 lines of progress, 2 sessions, 2 briefs\n  \
         1 review of a worktree that's gone: gone\n    \
         1 round's ref, 0 sessions"
    );
    assert!(cleaned.to_text().starts_with("space sp1: removed\n"));
}

#[test]
fn to_text_counts_one_of_each_in_the_singular_and_says_when_nothing_is_left() {
    let state = tempfile::tempdir().unwrap();
    let space = Space::new(state.path(), "sp1").unwrap();
    space
        .news()
        .append(&News {
            at: 1,
            kind: Kind::Ready,
            run: "old".to_string(),
            address: "t9".to_string(),
            detail: None,
        })
        .unwrap();

    let one = clean(&hc(), state.path(), Some("sp1"), true, NOW).unwrap();
    let none = clean(&hc(), state.path(), Some("sp1"), true, NOW).unwrap();

    assert_eq!(
        one.to_text(),
        "space sp1: removed\n  1 run that is over: old\n    \
         1 piece of news, 0 lines of progress, 0 sessions, 0 briefs"
    );
    assert_eq!(none.to_text(), "nothing to clean up in space sp1");
}

#[test]
fn to_text_says_which_done_runs_stay_and_why() {
    let (state, _space) = done_at(NOW);
    let (others, _other) = done_at(NOW);
    let other = Space::new(others.path(), "sp1").unwrap();
    left(&other, "merged", Kind::Done, NOW);

    let one = clean(&hc(), state.path(), Some("sp1"), true, NOW).unwrap();
    let two = clean(&hc(), others.path(), Some("sp1"), true, NOW).unwrap();

    assert_eq!(
        one.to_text(),
        "nothing to clean up in space sp1\n  \
         1 run that is done stays an hour after `heelr run done`, \
         so the `heelr` panel can close its review tab: finished"
    );
    assert_eq!(
        two.to_text(),
        "nothing to clean up in space sp1\n  \
         2 runs that are done stay an hour after `heelr run done`, \
         so the `heelr` panel can close their review tabs: finished, merged"
    );
}

#[test]
fn to_text_ends_with_the_done_runs_that_stay_after_what_goes() {
    let (state, space) = done_at(NOW);
    left(&space, "old", Kind::Ready, 5);

    let cleaned = clean(&hc(), state.path(), Some("sp1"), false, NOW).unwrap();

    assert_eq!(
        cleaned.to_text(),
        "space sp1: `heelr clean --yes` removes\n  \
         1 run that is over: old\n    \
         1 piece of news, 2 lines of progress, 1 session, 1 brief\n  \
         1 run that is done stays an hour after `heelr run done`, \
         so the `heelr` panel can close its review tab: finished"
    );
}
