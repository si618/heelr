//! The progress report: when the watcher renders the page, and when it copies it.

use super::*;

#[test]
fn watch_renders_once_for_a_status_word_that_repeats() {
    let folder = tempfile::tempdir().unwrap();
    let hc = FakeHc {
        events: vec![
            Event::Snapshot(vec![worker("t2", "fix-anchors", Some("working"), 0)]),
            status_with_message("t2", "working", "Reading"),
            relabelled("t2", "fix-anchors", &[("where", "Heelr")]),
            status_with_message("t2", "working", "Editing"),
        ],
        ..FakeHc::default()
    };
    Space::new(folder.path(), "sp1")
        .unwrap()
        .report_switch()
        .append(&report::Switch { at: 1, on: true })
        .unwrap();
    let mut out = Vec::new();

    let _ = watch(
        &hc,
        folder.path(),
        None,
        Some("sp1"),
        || 5,
        &mut out,
        true,
        |_| false,
    );

    let out = String::from_utf8(out).unwrap();
    assert_eq!(
        out.matches("rendered the progress report").count(),
        1,
        "{out}"
    );
}

#[test]
fn watch_renders_the_progress_report_after_the_news_when_it_is_on() {
    let folder = tempfile::tempdir().unwrap();
    say_ready(folder.path(), "fix-anchors", 5);
    let hc = a_run_from_start_to_ready();
    let space = Space::new(folder.path(), "sp1").unwrap();
    report::turn_on(&hc, folder.path(), Some("sp1"), 1).unwrap();
    let before = std::fs::read_to_string(space.report()).unwrap();

    let _ = watch(
        &hc,
        folder.path(),
        None,
        None,
        || 5,
        &mut Vec::new(),
        false,
        |_| false,
    );

    let after = std::fs::read_to_string(space.report()).unwrap();
    let ready = "<span class=\"name\">fix-anchors</span><span class=\"status ready\">ready</span>";
    assert!(!before.contains(ready), "{before}");
    assert!(after.contains(ready), "{after}");
}

#[test]
fn watch_leaves_the_progress_report_alone_when_it_is_off() {
    let folder = tempfile::tempdir().unwrap();
    let hc = a_run_from_start_to_ready();
    let space = Space::new(folder.path(), "sp1").unwrap();
    report::turn_on(&hc, folder.path(), Some("sp1"), 1).unwrap();
    report::turn_off(&hc, folder.path(), Some("sp1"), 2).unwrap();
    let before = std::fs::read_to_string(space.report()).unwrap();

    let _ = watch(
        &hc,
        folder.path(),
        None,
        None,
        || 5,
        &mut Vec::new(),
        false,
        |_| false,
    );

    assert_eq!(std::fs::read_to_string(space.report()).unwrap(), before);
}

#[test]
fn watch_never_renders_a_report_nobody_turned_on() {
    let folder = tempfile::tempdir().unwrap();
    let hc = a_run_from_start_to_ready();

    let _ = watch(
        &hc,
        folder.path(),
        None,
        None,
        || 5,
        &mut Vec::new(),
        false,
        |_| false,
    );

    let space = Space::new(folder.path(), "sp1").unwrap();
    assert!(!space.report().exists());
}

#[test]
fn watch_renders_the_report_for_a_status_change_that_is_not_news() {
    let folder = tempfile::tempdir().unwrap();
    let hc = FakeHc {
        events: vec![Event::Snapshot(vec![drover("t1")])],
        ..FakeHc::default()
    };
    let space = Space::new(folder.path(), "sp1").unwrap();
    space
        .report_switch()
        .append(&report::Switch { at: 1, on: true })
        .unwrap();

    let _ = watch(
        &hc,
        folder.path(),
        None,
        Some("sp1"),
        || 5,
        &mut Vec::new(),
        false,
        |_| false,
    );

    assert!(space.report().is_file());
    assert!(space.news().read::<News>().unwrap().records.is_empty());
}

#[test]
fn watch_renders_the_report_when_a_worker_reports_progress() {
    let folder = tempfile::tempdir().unwrap();
    let hc = FakeHc {
        events: vec![
            Event::Snapshot(vec![worker("t2", "fix-anchors", Some("working"), 0)]),
            relabelled("t2", "fix-anchors", &[("heelr.progress", "7")]),
        ],
        ..FakeHc::default()
    };
    let space = Space::new(folder.path(), "sp1").unwrap();
    space
        .report_switch()
        .append(&report::Switch { at: 1, on: true })
        .unwrap();
    let record = |text: &str| crate::run::Progress {
        run: "fix-anchors".to_string(),
        at: 7,
        text: text.to_string(),
        done: Some(40),
        ready: false,
        folder: None,
        tree: None,
    };
    space.progress().append(&record("Reading")).unwrap();
    let calls = std::cell::Cell::new(0);
    // The worker's report lands in the log between the two events. The clock's first
    // reading is for the line the watcher starts with.
    let now = || {
        calls.set(calls.get() + 1);
        if calls.get() == 3 {
            space
                .progress()
                .append(&record("Moved two anchors"))
                .unwrap();
        }
        9
    };

    let _ = watch(
        &hc,
        folder.path(),
        None,
        Some("sp1"),
        now,
        &mut Vec::new(),
        false,
        |_| false,
    );

    let html = std::fs::read_to_string(space.report()).unwrap();
    assert!(html.contains("Moved two anchors"), "{html}");
    assert!(
        html.contains("<span class=\"status working\">working</span>"),
        "the worker's status comes from the events, not from `hc`: {html}"
    );
    assert!(space.news().read::<News>().unwrap().records.is_empty());
    assert!(hc.sent.borrow().is_empty());
}

/// A space whose report is on and can't be written, because a folder is where the
/// page goes. `now` takes the folder away when it's asked the time for the second event.
fn a_page_that_cannot_be_written_at_first(root: &Path) -> (Space, impl Fn() -> u64 + use<>) {
    let space = Space::new(root, "sp1").unwrap();
    space
        .report_switch()
        .append(&report::Switch { at: 1, on: true })
        .unwrap();
    let page = space.report();
    std::fs::create_dir_all(page.join("in-the-way")).unwrap();
    let calls = std::cell::Cell::new(0);
    let now = move || {
        calls.set(calls.get() + 1);
        if calls.get() == 3 {
            std::fs::remove_dir_all(&page).unwrap();
        }
        5
    };
    (space, now)
}

#[test]
fn watch_renders_again_at_the_next_event_after_a_render_that_failed() {
    let folder = tempfile::tempdir().unwrap();
    let (space, now) = a_page_that_cannot_be_written_at_first(folder.path());
    let hc = FakeHc {
        events: vec![
            Event::Snapshot(vec![worker("t2", "fix-anchors", Some("working"), 0)]),
            Event::Other,
        ],
        ..FakeHc::default()
    };
    let mut out = Vec::new();

    let _ = watch(
        &hc,
        folder.path(),
        None,
        Some("sp1"),
        now,
        &mut out,
        false,
        |_| false,
    );

    let out = String::from_utf8(out).unwrap();
    assert_eq!(out.matches("couldn't render").count(), 1, "{out}");
    assert!(space.report().is_file());
}

#[test]
fn watch_renders_again_at_a_heartbeat_after_a_render_that_failed() {
    let folder = tempfile::tempdir().unwrap();
    let (space, now) = a_page_that_cannot_be_written_at_first(folder.path());
    let hc = FakeHc {
        events: vec![
            Event::Snapshot(vec![worker("t2", "fix-anchors", Some("working"), 0)]),
            Event::Heartbeat,
            Event::Heartbeat,
        ],
        ..FakeHc::default()
    };
    let mut out = Vec::new();

    let _ = watch(
        &hc,
        folder.path(),
        None,
        Some("sp1"),
        now,
        &mut out,
        true,
        |_| false,
    );

    let out = String::from_utf8(out).unwrap();
    assert!(space.report().is_file());
    assert_eq!(
        out.matches("rendered the progress report").count(),
        1,
        "a page that's up to date isn't rendered at the next heartbeat: {out}"
    );
}

#[test]
fn watch_does_not_try_the_drover_again_when_its_labels_change() {
    let folder = tempfile::tempdir().unwrap();
    let hc = FakeHc {
        events: vec![
            Event::Snapshot(vec![
                drover("t1"),
                worker("t2", "fix-anchors", Some("working"), 0),
            ]),
            status("t2", "done"),
            Event::Labels {
                address: "t1".to_string(),
                labels: drover("t1").labels,
            },
            Event::Labels {
                address: "t1".to_string(),
                labels: drover("t1").labels,
            },
            status("t1", "idle"),
        ],
        ..FakeHc::default()
    };
    hc.refuse_send.set(true);
    let mut out = Vec::new();

    let _ = watch(
        &hc,
        folder.path(),
        None,
        Some("sp1"),
        || 5,
        &mut out,
        false,
        |_| false,
    );

    let out = String::from_utf8(out).unwrap();
    assert_eq!(
        out.matches("not sent to t1 yet").count(),
        2,
        "once for the news, and once when the drover's status changed: {out}"
    );
}

#[test]
fn watch_does_not_render_for_an_event_heelr_does_not_act_on() {
    let folder = tempfile::tempdir().unwrap();
    let hc = FakeHc {
        events: vec![Event::Other, Event::Heartbeat, Event::Unreadable],
        ..FakeHc::default()
    };
    let space = Space::new(folder.path(), "sp1").unwrap();
    space
        .report_switch()
        .append(&report::Switch { at: 1, on: true })
        .unwrap();

    let _ = watch(
        &hc,
        folder.path(),
        None,
        Some("sp1"),
        || 5,
        &mut Vec::new(),
        false,
        |_| false,
    );

    assert!(!space.report().exists());
}

#[test]
fn watch_keeps_going_and_says_so_when_the_report_cannot_be_written() {
    let folder = tempfile::tempdir().unwrap();
    let hc = a_run_from_start_to_ready();
    let space = Space::new(folder.path(), "sp1").unwrap();
    space
        .report_switch()
        .append(&report::Switch { at: 1, on: true })
        .unwrap();
    // A folder where the page goes, so the page can't replace it.
    std::fs::create_dir_all(space.report().join("in-the-way")).unwrap();
    let mut out = Vec::new();

    let result = watch(
        &hc,
        folder.path(),
        None,
        None,
        || 5,
        &mut out,
        false,
        |_| false,
    );

    let out = String::from_utf8(out).unwrap();
    assert!(
        out.contains("couldn't render the progress report: couldn't use the state file"),
        "{out}"
    );
    assert!(
        matches!(result, Err(Error::EventsEnded { .. })),
        "{result:?}"
    );
    assert_eq!(space.news().read::<News>().unwrap().records.len(), 3);
}

#[test]
fn watch_with_debug_says_when_it_rendered_the_report() {
    let folder = tempfile::tempdir().unwrap();
    let hc = FakeHc {
        events: vec![Event::Snapshot(vec![drover("t1")])],
        ..FakeHc::default()
    };
    Space::new(folder.path(), "sp1")
        .unwrap()
        .report_switch()
        .append(&report::Switch { at: 1, on: true })
        .unwrap();
    let mut out = Vec::new();

    let _ = watch(
        &hc,
        folder.path(),
        None,
        Some("sp1"),
        || 5,
        &mut out,
        true,
        |_| false,
    );

    assert_eq!(
        String::from_utf8(out).unwrap(),
        "watching space sp1\n\
         event: line 1\n  \
           no news: nothing changed for a run\n  \
           rendered the progress report\n"
    );
}

#[test]
fn watch_copies_the_report_to_the_place_that_is_set_after_each_render() {
    let folder = tempfile::tempdir().unwrap();
    say_ready(folder.path(), "fix-anchors", 5);
    let shared = tempfile::tempdir().unwrap();
    let to = shared.path().join("sp1.html");
    let hc = a_run_from_start_to_ready();
    let space = Space::new(folder.path(), "sp1").unwrap();
    report::turn_on(&hc, folder.path(), Some("sp1"), 1).unwrap();
    copy_the_report_to(&space, &to);

    let _ = watch(
        &hc,
        folder.path(),
        None,
        None,
        || 5,
        &mut Vec::new(),
        false,
        |_| false,
    );

    let copy = std::fs::read_to_string(&to).unwrap();
    assert!(
        copy.contains(
            "<span class=\"name\">fix-anchors</span><span class=\"status ready\">ready</span>"
        ),
        "{copy}"
    );
    assert_eq!(copy, std::fs::read_to_string(space.report()).unwrap());
}

#[test]
fn watch_copies_nothing_while_the_report_is_off() {
    let folder = tempfile::tempdir().unwrap();
    let shared = tempfile::tempdir().unwrap();
    let to = shared.path().join("sp1.html");
    let hc = a_run_from_start_to_ready();
    // The page exists, so a copy would succeed.
    report::render(&hc, folder.path(), Some("sp1"), 1).unwrap();
    copy_the_report_to(&Space::new(folder.path(), "sp1").unwrap(), &to);

    let _ = watch(
        &hc,
        folder.path(),
        None,
        None,
        || 5,
        &mut Vec::new(),
        false,
        |_| false,
    );

    assert!(!to.exists());
}

#[test]
fn watch_keeps_going_and_copies_again_at_the_next_event_after_a_copy_that_failed() {
    let folder = tempfile::tempdir().unwrap();
    let shared = tempfile::tempdir().unwrap();
    let to = shared.path().join("sp1.html");
    // A folder where the copy goes, until `now` is asked the time a second time.
    std::fs::create_dir_all(to.join("in-the-way")).unwrap();
    let space = Space::new(folder.path(), "sp1").unwrap();
    space
        .report_switch()
        .append(&report::Switch { at: 1, on: true })
        .unwrap();
    copy_the_report_to(&space, &to);
    let hc = FakeHc {
        events: vec![
            Event::Snapshot(vec![worker("t2", "fix-anchors", Some("working"), 0)]),
            Event::Other,
            Event::Other,
        ],
        ..FakeHc::default()
    };
    let calls = std::cell::Cell::new(0);
    let blocked = to.clone();
    let now = move || {
        calls.set(calls.get() + 1);
        if calls.get() == 3 {
            std::fs::remove_dir_all(&blocked).unwrap();
        }
        5
    };
    let mut out = Vec::new();

    let _ = watch(
        &hc,
        folder.path(),
        None,
        Some("sp1"),
        now,
        &mut out,
        true,
        |_| false,
    );

    let out = String::from_utf8(out).unwrap();
    assert_eq!(
        out.matches(&format!(
            "couldn't copy the progress report to {}: ",
            to.display()
        ))
        .count(),
        1,
        "{out}"
    );
    assert_eq!(
        out.matches(&format!("  copied it to {}\n", to.display()))
            .count(),
        1,
        "a copy that's up to date isn't made again: {out}"
    );
    assert_eq!(
        std::fs::read_to_string(&to).unwrap(),
        std::fs::read_to_string(space.report()).unwrap()
    );
}

#[test]
fn watch_says_once_that_the_report_cannot_be_written() {
    let folder = tempfile::tempdir().unwrap();
    let space = Space::new(folder.path(), "sp1").unwrap();
    space
        .report_switch()
        .append(&report::Switch { at: 1, on: true })
        .unwrap();
    std::fs::create_dir_all(space.report().join("in-the-way")).unwrap();
    let hc = FakeHc {
        events: vec![
            Event::Snapshot(vec![worker("t2", "fix-anchors", Some("working"), 0)]),
            Event::Heartbeat,
            Event::Heartbeat,
        ],
        ..FakeHc::default()
    };
    let mut out = Vec::new();

    let _ = watch(
        &hc,
        folder.path(),
        None,
        Some("sp1"),
        || 5,
        &mut out,
        false,
        |_| false,
    );

    let out = String::from_utf8(out).unwrap();
    assert_eq!(out.matches("couldn't render").count(), 1, "{out}");
}

#[test]
fn watch_renders_the_page_again_a_day_after_a_run_lost_its_terminal() {
    let folder = tempfile::tempdir().unwrap();
    let space = Space::new(folder.path(), "sp1").unwrap();
    space
        .report_switch()
        .append(&report::Switch { at: 1, on: true })
        .unwrap();
    let hc = FakeHc {
        events: vec![
            Event::Snapshot(vec![worker("t2", "fix-anchors", Some("working"), 1)]),
            finished("t2", Some(1)),
            Event::Heartbeat,
            Event::Heartbeat,
        ],
        // The engineer's shell is still in the space, so the watcher doesn't end.
        terminals: vec![shell("t9")],
        ..FakeHc::default()
    };
    let day = report::RUN_KEPT_MS;
    let mut emptied = Vec::new();
    let now = {
        let times = clock(&[1_000, 2_000, 2_000 + day, 2_001 + day]);
        let page = space.report();
        let emptied = std::cell::RefCell::new(&mut emptied);
        move || {
            let page = std::fs::read_to_string(&page).unwrap_or_default();
            emptied.borrow_mut().push(page.contains("No runs yet."));
            times()
        }
    };

    let _ = watch(
        &hc,
        folder.path(),
        None,
        Some("sp1"),
        now,
        &mut Vec::new(),
        false,
        |_| false,
    );

    let page = std::fs::read_to_string(space.report()).unwrap();
    assert_eq!(
        emptied,
        [false, false, false, false, false, true],
        "at the watcher's first line and at each event, the page lists the run until a day after its news at 2000, and it's gone when the stream ends"
    );
    assert!(page.contains("No runs yet."), "{page}");
}

#[test]
fn watch_takes_a_worker_off_the_page_when_its_labels_name_another_space() {
    let folder = tempfile::tempdir().unwrap();
    let space = Space::new(folder.path(), "sp1").unwrap();
    space
        .report_switch()
        .append(&report::Switch { at: 1, on: true })
        .unwrap();
    let mut moved = worker("t2", "fix-anchors", None, 1).labels;
    moved.insert(SPACE_LABEL.to_string(), "sp2".to_string());
    let hc = FakeHc {
        events: vec![
            Event::Snapshot(vec![worker("t2", "fix-anchors", Some("working"), 1)]),
            Event::Labels {
                address: "t2".to_string(),
                labels: moved,
            },
        ],
        ..FakeHc::default()
    };

    let kinds = kinds_recorded(folder.path(), &hc);

    let page = std::fs::read_to_string(space.report()).unwrap();
    assert!(page.contains("No runs yet."), "{page}");
    assert_eq!(kinds, [], "the worker lives on in the other space");
}
