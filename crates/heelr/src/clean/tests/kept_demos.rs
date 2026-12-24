//! What `heelr demo end` kept of the demos that ended, which goes by a closed space's rules.

use std::thread;
use std::time::Duration;

use super::*;
use crate::demo::fixture::{as_kept_reflector, kept as kept_demo};
use crate::state::{lock_file, reflector_lock};

/// A kept demo with the unread learning `L1`.
fn unread(state: &TempDir, at: u64) -> Space {
    let demo = kept_demo(state.path(), at);
    learned(&demo, "L1");
    demo
}

#[test]
fn clean_lists_a_kept_demo_apart_from_the_closed_spaces_and_removes_it_when_told() {
    let (state, _space) = space();
    let demo = unread(&state, 60_000);

    let listed = clean(&hc(), state.path(), Some("sp1"), false, NOW).unwrap();
    let kept = demo.dir().is_dir();
    let cleaned = clean(&hc(), state.path(), Some("sp1"), true, NOW).unwrap();

    assert_eq!(listed.demos, [60_000]);
    assert_eq!(listed.closed, Vec::<String>::new());
    assert!(kept);
    assert_eq!(cleaned.demos, [60_000]);
    assert!(!demo.dir().exists());
}

#[test]
fn clean_names_a_kept_demos_unread_learnings_and_suggestions_before_it_removes_them() {
    let (state, _space) = space();
    let demo = unread(&state, 60_000);
    suggested(&demo, "1.1", 1);

    let listed = clean(&hc(), state.path(), Some("sp1"), false, NOW).unwrap();

    let text = listed.to_text();
    for line in [
        "  everything kept of 1 demo that ended, by when it started: 1970-01-01 00:01 UTC\n",
        "    the demo of 1970-01-01 00:01 UTC has 1 learning no reflection has read: L1. `heelr state --demo 60000 --file learnings.jsonl` prints them, so read them before `heelr clean --yes`\n",
        "    the demo of 1970-01-01 00:01 UTC has 1 suggestion you haven't read: 1.1. `heelr reflect show --demo=60000` prints them",
    ] {
        assert!(text.contains(line), "{text}");
    }
}

#[test]
fn clean_leaves_a_kept_demo_whose_reflector_still_reads() {
    let (state, _space) = space();
    let demo = unread(&state, 60_000);
    let mut hc = hc();
    hc.terminals.extend(as_kept_reflector(60_000).terminals);

    let cleaned = clean(&hc, state.path(), Some("sp1"), true, NOW).unwrap();

    assert_eq!(cleaned.demos, Vec::<u64>::new());
    assert!(demo.dir().is_dir());
}

#[test]
fn clean_of_a_kept_demo_ends_no_terminal_of_a_later_demo_in_its_space() {
    let (state, _space) = space();
    unread(&state, 60_000);
    let mut hc = hc();
    let later = [(SPACE_LABEL, "heelr-demo-fake"), (ROLE_LABEL, "drover")];
    hc.terminals.push(reporting("t7", "idle", None, &later));

    let cleaned = clean(&hc, state.path(), Some("sp1"), true, NOW).unwrap();

    assert_eq!(cleaned.demos, [60_000]);
    assert_eq!(*hc.killed.borrow(), Vec::<String>::new());
}

#[test]
fn clean_hidden_removes_a_kept_demo_only_once_it_is_read_and_old() {
    let (state, _space) = aged_space();
    let since = NOW - 7 * DAY;
    let ages = [(1, since - 1), (2, since), (3, since - 1)];
    let demos = ages.map(|(at, _)| kept_demo(state.path(), at));
    for (demo, (at, written)) in demos.iter().zip(ages) {
        if at == 3 {
            learned(demo, "L1");
        } else {
            reflected(demo);
        }
        all_written(demo.dir(), written);
    }

    let cleaned = clean_hidden(&hc(), state.path(), "sp1", 7, NOW).unwrap();

    assert_eq!(cleaned.demos, [1]);
    assert_eq!(
        demos.map(|demo| demo.dir().is_dir()),
        [false, true, true],
        "read and old, read and new, unread and old"
    );
}

#[test]
fn clean_listed_removes_a_kept_demo_only_while_it_is_as_it_was_listed() {
    let (state, _space) = space();
    let demo = unread(&state, 60_000);
    let items = items_of(&state);
    learned(&demo, "L2");

    let cleaned = remove_listed(&state, &items.listed);

    assert_eq!(items.closed[0].demo, Some(60_000));
    assert!(cleaned.changed);
    assert!(demo.dir().is_dir());
}

#[test]
fn clean_hidden_leaves_only_the_demo_whose_suggestions_cannot_be_read() {
    let (state, _space) = aged_space();
    let since = NOW - 7 * DAY;
    let [broken, whole] = [1, 2].map(|at| kept_demo(state.path(), at));
    for demo in [&broken, &whole] {
        reflected(demo);
        all_written(demo.dir(), since - 1);
    }
    // A folder in a log's place can't be opened as a file.
    fs::create_dir(broken.suggestions().path()).unwrap();

    let cleaned = clean_hidden(&hc(), state.path(), "sp1", 7, NOW).unwrap();

    assert_eq!(cleaned.demos, [2]);
    assert!(broken.dir().is_dir());
}

#[test]
fn clean_looks_for_a_live_reflector_while_none_can_start() {
    let (state, _space) = space();
    unread(&state, 60_000);
    let hc = FakeHc {
        lock_file: Some(reflector_lock(state.path())),
        ..hc()
    };

    clean(&hc, state.path(), Some("sp1"), true, NOW).unwrap();

    assert_eq!(hc.watched.borrow().last(), Some(&("ls", true)));
}

#[test]
fn clean_removes_no_kept_demo_or_closed_space_while_a_reflector_is_being_started() {
    let (state, _space) = space();
    let demo = unread(&state, 60_000);
    let gone = closed(&state, "sp2");
    let held = lock_file(&reflector_lock(state.path())).unwrap();

    let left = thread::scope(|scope| {
        let cleaning = scope.spawn(|| clean(&hc(), state.path(), Some("sp1"), true, NOW).unwrap());
        thread::sleep(Duration::from_millis(200));
        let left = [&demo, &gone].map(|space| space.dir().is_dir());
        drop(held);
        cleaning.join().unwrap();
        left
    });

    assert_eq!(left, [true, true]);
    assert!(!demo.dir().exists());
    assert!(!gone.dir().exists());
}

#[test]
fn clean_hidden_leaves_kept_demos_and_closed_spaces_for_later_while_a_reflector_is_being_started() {
    let (state, _space) = aged_space();
    let demo = kept_demo(state.path(), 1);
    reflected(&demo);
    let gone = closed(&state, "sp2");
    for space in [&demo, &gone] {
        all_written(space.dir(), NOW - 7 * DAY - 1);
    }
    let held = lock_file(&reflector_lock(state.path())).unwrap();

    let during = clean_hidden(&hc(), state.path(), "sp1", 7, NOW).unwrap();
    drop(held);
    let after = clean_hidden(&hc(), state.path(), "sp1", 7, NOW).unwrap();

    assert_eq!(during.demos, Vec::<u64>::new());
    assert_eq!(during.closed, Vec::<String>::new());
    assert_eq!(after.demos, [1]);
    assert_eq!(after.closed, ["sp2"]);
}
