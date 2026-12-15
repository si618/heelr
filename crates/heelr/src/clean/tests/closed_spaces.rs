//! The spaces that have closed, which go whole, and the learnings that keep one from `clean.auto`.

use super::*;

/// Makes every file under `folder` as old as `at`.
fn all_written(folder: &Path, at: u64) {
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            all_written(&path, at);
            continue;
        }
        let file = fs::File::options().write(true).open(&path).unwrap();
        file.set_modified(UNIX_EPOCH + std::time::Duration::from_millis(at))
            .unwrap();
    }
}

#[test]
fn clean_lists_a_space_that_has_closed_and_removes_its_folder_when_told() {
    let (state, space) = space();
    let gone = closed(&state, "sp2");

    let listed = clean(&hc(), state.path(), Some("sp1"), false, NOW).unwrap();
    let kept = gone.dir().is_dir();
    let cleaned = clean(&hc(), state.path(), Some("sp1"), true, NOW).unwrap();

    assert_eq!(listed.closed, ["sp2"]);
    assert!(kept);
    assert_eq!(cleaned.closed, ["sp2"]);
    assert!(!gone.dir().exists());
    assert!(space.dir().is_dir());
    assert_eq!(runs_of(&space.news()), ["live"]);
}

#[test]
fn clean_ends_the_watcher_a_closed_space_left_when_it_removes_the_space() {
    let (state, _space) = space();
    let gone = closed(&state, "sp2");
    let mut hc = hc();
    let watching = [(WATCHED_LABEL, "sp2"), (ROLE_LABEL, "watch")];
    hc.terminals.push(reporting("t7", "idle", None, &watching));

    let listed = clean(&hc, state.path(), Some("sp1"), false, NOW).unwrap();
    let before = hc.killed.borrow().clone();
    clean(&hc, state.path(), Some("sp1"), true, NOW).unwrap();

    assert_eq!(listed.closed, ["sp2"], "a watcher keeps no space open");
    assert_eq!(before, Vec::<String>::new());
    assert_eq!(*hc.killed.borrow(), ["t7"]);
    assert!(!gone.dir().exists());
}

#[test]
fn clean_keeps_a_space_that_still_has_a_terminal_or_runs_a_demo() {
    let (state, _space) = space();
    let open = closed(&state, "sp2");
    let demo = closed(&state, "sp3");
    fs::write(demo.demo_pointer(), "{}").unwrap();
    fs::create_dir_all(state.path().join("spaces").join("not a space")).unwrap();
    fs::write(state.path().join("spaces").join("notes"), "kept").unwrap();
    let mut hc = hc();
    hc.terminals
        .push(reporting("t7", "idle", None, &[(SPACE_LABEL, "sp2")]));

    let cleaned = clean(&hc, state.path(), Some("sp1"), true, NOW).unwrap();

    assert_eq!(cleaned.closed, Vec::<String>::new());
    assert!(open.dir().is_dir());
    assert!(demo.dir().is_dir());
    assert!(state.path().join("spaces").join("not a space").is_dir());
    assert!(state.path().join("spaces").join("notes").is_file());
}

#[test]
fn clean_names_a_closed_spaces_unread_learnings_before_it_removes_the_folder() {
    let (state, _space) = space();
    let gone = closed(&state, "sp2");
    for id in ["L1", "L2", "L3"] {
        learned(&gone, id);
    }
    gone.reflections()
        .append(&reflect::Reflection {
            n: 1,
            at: 2,
            learnings: vec!["L1".to_string()],
            citable: None,
        })
        .unwrap();
    fs::create_dir_all(gone.reflections_folder()).unwrap();
    fs::write(gone.reflection(1), "# Reflection 1").unwrap();
    closed(&state, "sp3");

    let listed = clean(&hc(), state.path(), Some("sp1"), false, NOW).unwrap();
    let kept = gone.dir().is_dir();
    let cleaned = clean(&hc(), state.path(), Some("sp1"), true, NOW).unwrap();

    let named = [Learnings {
        space: "sp2".to_string(),
        unread: vec!["L2".to_string(), "L3".to_string()],
        reflections: vec![gone.reflection(1)],
        suggestions: vec![],
    }];
    assert_eq!(listed.learnings, named);
    assert!(kept);
    assert_eq!(cleaned.learnings, named);
    assert_eq!(cleaned.closed, ["sp2", "sp3"]);
    assert!(!gone.dir().exists());
}

#[test]
fn clean_hidden_leaves_a_closed_space_with_unread_learnings_alone_whatever_its_age() {
    let (state, _space) = aged_space();
    let since = NOW - 7 * DAY;
    let unread = closed(&state, "sp2");
    learned(&unread, "L1");
    all_written(unread.dir(), since - 1);
    let plain = closed(&state, "sp3");
    all_written(plain.dir(), since - 1);

    let cleaned = clean_hidden(&hc(), state.path(), "sp1", 7, NOW).unwrap();

    assert_eq!(cleaned.closed, ["sp3"]);
    assert_eq!(cleaned.learnings, []);
    assert!(unread.dir().is_dir());
    assert!(!plain.dir().exists());
}

#[test]
fn clean_hidden_leaves_a_closed_space_with_a_suggestion_nobody_has_read_alone() {
    let (state, _space) = aged_space();
    let since = NOW - 7 * DAY;
    let waits = closed(&state, "sp2");
    reflected(&waits);
    suggested(&waits, "1.1", 1);
    all_written(waits.dir(), since - 1);

    let cleaned = clean_hidden(&hc(), state.path(), "sp1", 7, NOW).unwrap();

    assert_eq!(cleaned.closed, Vec::<String>::new());
    assert!(waits.dir().is_dir());
}

#[test]
fn clean_hidden_removes_a_closed_space_whose_suggestions_were_shown() {
    let (state, _space) = aged_space();
    let since = NOW - 7 * DAY;
    let read = closed(&state, "sp2");
    reflected(&read);
    suggested(&read, "1.1", 1);
    read.suggestions()
        .append(&serde_json::json!({ "record": "shown", "suggestions": ["1.1"], "at": 1 }))
        .unwrap();
    all_written(read.dir(), since - 1);

    let cleaned = clean_hidden(&hc(), state.path(), "sp1", 7, NOW).unwrap();

    assert_eq!(cleaned.closed, ["sp2"]);
    assert!(!read.dir().exists());
}

#[test]
fn clean_names_a_closed_spaces_suggestions_and_the_command_that_prints_them() {
    let (state, _space) = space();
    let gone = closed(&state, "sp2");
    reflected(&gone);
    suggested(&gone, "1.1", 1);
    suggested(&gone, "1.2", 1);

    let listed = clean(&hc(), state.path(), Some("sp1"), false, NOW).unwrap();

    assert_eq!(listed.learnings[0].suggestions, ["1.1", "1.2"]);
    let text = listed.to_text();
    assert!(
        text.contains(
            "\n    space sp2 has 2 suggestions you haven't read: 1.1, 1.2. `heelr reflect show --space sp2` prints them\n"
        ),
        "{text}"
    );
}

#[test]
fn clean_names_a_closed_spaces_suggestion_when_its_reflections_file_is_gone() {
    let (state, _space) = space();
    let gone = closed(&state, "sp2");
    reflected(&gone);
    suggested(&gone, "1.1", 1);
    fs::remove_file(gone.reflection(1)).unwrap();

    let listed = clean(&hc(), state.path(), Some("sp1"), false, NOW).unwrap();

    assert_eq!(
        listed.learnings,
        [Learnings {
            space: "sp2".to_string(),
            unread: vec![],
            reflections: vec![],
            suggestions: vec!["1.1".to_string()],
        }]
    );
}

#[test]
fn clean_hidden_removes_a_closed_space_whose_reflection_covers_every_learning_once_hidden() {
    let (state, _space) = aged_space();
    let since = NOW - 7 * DAY;
    let old = closed(&state, "sp2");
    reflected(&old);
    all_written(old.dir(), since - 1);
    let new = closed(&state, "sp3");
    reflected(&new);
    all_written(new.dir(), since - 1);
    all_written(&new.reflections_folder(), since);

    let cleaned = clean_hidden(&hc(), state.path(), "sp1", 7, NOW).unwrap();

    assert_eq!(cleaned.closed, ["sp2"]);
    assert_eq!(
        cleaned.learnings,
        [Learnings {
            space: "sp2".to_string(),
            unread: vec![],
            reflections: vec![old.reflection(1)],
            suggestions: vec![],
        }]
    );
    assert!(!old.dir().exists());
    assert!(new.reflection(1).is_file());
}

#[test]
fn clean_names_a_closed_spaces_reflections_before_it_removes_the_folder() {
    let (state, _space) = space();
    let gone = closed(&state, "sp2");
    reflected(&gone);

    let listed = clean(&hc(), state.path(), Some("sp1"), false, NOW).unwrap();

    assert_eq!(
        listed.learnings,
        [Learnings {
            space: "sp2".to_string(),
            unread: vec![],
            reflections: vec![gone.reflection(1)],
            suggestions: vec![],
        }]
    );
}

#[test]
fn clean_removes_the_refs_of_a_closed_spaces_rounds() {
    let (state, _space) = space();
    let gone = closed(&state, "sp2");
    let repository = repository();
    let head = head_of(repository.path());
    let round = reviewed(&gone, repository.path(), repository.path(), "work", &head);

    clean(&hc(), state.path(), Some("sp1"), true, NOW).unwrap();

    assert_eq!(
        git::commit(repository.path(), &round.reference).unwrap(),
        None
    );
    assert!(!gone.dir().exists());
}

#[test]
fn clean_hidden_removes_a_closed_space_only_once_its_newest_file_is_older_than_its_days() {
    let (state, _space) = aged_space();
    let since = NOW - 7 * DAY;
    let hidden = closed(&state, "sp2");
    all_written(hidden.dir(), since - 1);
    let shown = closed(&state, "sp3");
    all_written(shown.dir(), 1);
    brief_written(&shown, "done", since);

    let cleaned = clean_hidden(&hc(), state.path(), "sp1", 7, NOW).unwrap();

    assert_eq!(cleaned.closed, ["sp2"]);
    assert!(!hidden.dir().exists());
    assert!(shown.dir().is_dir());
}

#[test]
fn clean_removes_a_closed_spaces_watcher_log() {
    let (state, _space) = space();
    let gone = closed(&state, "sp2");
    logged(&gone, [1, 2]);

    clean(&hc(), state.path(), Some("sp1"), true, NOW).unwrap();

    assert!(!gone.watch_log().path().exists());
    assert!(!gone.dir().exists());
}
