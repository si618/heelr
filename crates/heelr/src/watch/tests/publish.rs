//! Asking the drover to publish the progress report as an artifact.

use super::*;

const ARTIFACT: &str = "https://claude.ai/artifact/0b1c2d3e";

/// Space `sp1` with its report and its publisher on, and an artifact's URL recorded,
/// so each request asks to update that artifact.
fn publishing_to_an_artifact(root: &Path) -> Space {
    let space = publishing(root);
    let url = publish_artifact::Change::Url(ARTIFACT.to_string());
    publish_artifact::change(&FakeHc::default(), root, Some("sp1"), url, 2).unwrap();
    space
}

/// The requests to publish that `hc` sent, with the terminal each went to.
fn asks(hc: &FakeHc) -> Vec<(String, String)> {
    hc.sent
        .borrow()
        .iter()
        .filter(|(_, message)| message.starts_with("heelr report, "))
        .cloned()
        .collect()
}

#[test]
fn watch_asks_the_drover_once_to_publish_a_report_that_changes_often() {
    let folder = tempfile::tempdir().unwrap();
    let hc = a_run_from_start_to_ready();
    let space = publishing(folder.path());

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

    assert_eq!(
        asks(&hc),
        [(
            "t1".to_string(),
            format!(
                "heelr report, no reply needed: publish \"{}\" and record its URL",
                space.report().display()
            )
        )]
    );
}

#[test]
fn watch_asks_a_drover_that_starts_again_without_waiting() {
    let folder = tempfile::tempdir().unwrap();
    publishing(folder.path());
    let hc = FakeHc {
        events: vec![
            Event::Snapshot(vec![drover("t1")]),
            Event::Finished {
                address: "t1".to_string(),
                exit_code: Some(0),
                reason: None,
            },
            Event::Created(drover("t9")),
            status("t9", "working"),
        ],
        ..FakeHc::default()
    };

    let _ = watch(
        &hc,
        folder.path(),
        None,
        Some("sp1"),
        clock(&[5, 6, 7, 8]),
        &mut Vec::new(),
        false,
        |_| false,
    );

    let asked: Vec<_> = asks(&hc).into_iter().map(|(address, _)| address).collect();
    assert_eq!(
        asked,
        ["t1", "t9"],
        "the request to t1 might be lost, and t9 is asked once"
    );
}

#[test]
fn watch_asks_the_drover_to_publish_a_page_whose_copy_could_not_be_written() {
    let folder = tempfile::tempdir().unwrap();
    let shared = tempfile::tempdir().unwrap();
    let to = shared.path().join("sp1.html");
    std::fs::create_dir_all(to.join("in-the-way")).unwrap();
    let space = publishing_to_an_artifact(folder.path());
    copy_the_report_to(&space, &to);
    let hc = FakeHc {
        events: vec![
            Event::Snapshot(vec![
                drover("t1"),
                worker("t2", "fix-anchors", Some("working"), 0),
            ]),
            status("t2", "blocked"),
        ],
        ..FakeHc::default()
    };
    let later = 5 + publish_artifact::ASK_EVERY_MS;

    let _ = watch(
        &hc,
        folder.path(),
        None,
        Some("sp1"),
        clock(&[5, later]),
        &mut Vec::new(),
        false,
        |_| false,
    );

    assert_eq!(asks(&hc).len(), 2, "{:?}", hc.sent.borrow());
}

#[test]
fn watch_asks_at_a_heartbeat_for_a_change_that_came_too_soon_after_the_last_request() {
    let folder = tempfile::tempdir().unwrap();
    let hc = FakeHc {
        events: vec![
            Event::Snapshot(vec![drover("t1")]),
            status("t1", "working"),
            Event::Heartbeat,
            Event::Heartbeat,
        ],
        ..FakeHc::default()
    };
    publishing_to_an_artifact(folder.path());
    let every = publish_artifact::ASK_EVERY_MS;
    let mut asked = Vec::new();
    let now = {
        let times = clock(&[10, 11, 9 + every, 10 + every]);
        let hc = &hc;
        let asked = std::cell::RefCell::new(&mut asked);
        move || {
            asked.borrow_mut().push(asks(hc).len());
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

    assert_eq!(
        asked,
        [0, 0, 1, 1, 1, 2],
        "how many were sent before the watcher's first line, before each event, and when the stream ended"
    );
    assert_eq!(asks(&hc).len(), 2);
}

#[test]
fn watch_asks_nothing_at_a_heartbeat_when_the_report_has_not_changed() {
    let folder = tempfile::tempdir().unwrap();
    let hc = FakeHc {
        events: vec![
            Event::Snapshot(vec![drover("t1")]),
            Event::Heartbeat,
            Event::Heartbeat,
        ],
        ..FakeHc::default()
    };
    publishing(folder.path());
    let every = publish_artifact::ASK_EVERY_MS;

    let _ = watch(
        &hc,
        folder.path(),
        None,
        Some("sp1"),
        clock(&[10, 10 + every, 10 + every * 2]),
        &mut Vec::new(),
        false,
        |_| false,
    );

    assert_eq!(asks(&hc).len(), 1);
}

#[test]
fn watch_asks_nothing_while_the_artifact_publisher_is_off() {
    let folder = tempfile::tempdir().unwrap();
    let hc = a_run_from_start_to_ready();
    let space = Space::new(folder.path(), "sp1").unwrap();
    space
        .report_switch()
        .append(&report::Switch { at: 1, on: true })
        .unwrap();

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

    assert!(space.report().is_file());
    assert_eq!(asks(&hc), []);
}

#[test]
fn watch_asks_once_when_a_drover_starts_in_a_space_that_had_none() {
    let folder = tempfile::tempdir().unwrap();
    let shell = || terminal("t5", &[(SPACE_LABEL, "sp1")], None, 0);
    let hc = FakeHc {
        events: vec![
            Event::Snapshot(vec![shell()]),
            Event::Snapshot(vec![shell()]),
            Event::Created(drover("t9")),
        ],
        ..FakeHc::default()
    };
    publishing(folder.path());
    let every = publish_artifact::ASK_EVERY_MS;
    let mut out = Vec::new();

    let _ = watch(
        &hc,
        folder.path(),
        None,
        Some("sp1"),
        clock(&[10, 10 + every, 10 + every * 2]),
        &mut out,
        true,
        |_| false,
    );

    let out = String::from_utf8(out).unwrap();
    let asked: Vec<_> = asks(&hc).into_iter().map(|(address, _)| address).collect();
    assert_eq!(asked, ["t9"]);
    assert!(
        !out.contains("holding"),
        "no request waits in a queue: {out}"
    );
}

/// How many requests to publish `hc` sends when a watcher follows `events` in space
/// `sp1`, whose report and publisher are on.
fn asked_after(events: Vec<Event>) -> usize {
    let folder = tempfile::tempdir().unwrap();
    publishing(folder.path());
    let hc = FakeHc {
        events,
        ..FakeHc::default()
    };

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

    asks(&hc).len()
}

#[test]
fn watch_asks_a_new_drover_only_once_it_has_its_task() {
    let starting = || vec![Event::Created(new_drover("t9")), status("t9", "idle")];
    let mut with_its_task = starting();
    with_its_task.push(status("t9", "working"));

    let before = asked_after(starting());
    let after = asked_after(with_its_task);

    assert_eq!(before, 0, "the request would arrive ahead of the task");
    assert_eq!(after, 1);
}

#[test]
fn watch_asks_a_drover_that_a_snapshot_shows_at_work() {
    let at_work = Detail {
        status: Some(reported("working")),
        ..new_drover("t1")
    };

    let asked = asked_after(vec![Event::Snapshot(vec![at_work])]);

    assert_eq!(asked, 1);
}

/// A clock like `clock`, which also has `hc` take sends again from the event numbered
/// `from`, counting from 1.
fn clock_that_unblocks<'a>(
    hc: &'a FakeHc,
    times: &[u64],
    from: usize,
) -> impl Fn() -> u64 + use<'a> {
    let times = clock(times);
    let calls = std::cell::Cell::new(0);
    move || {
        calls.set(calls.get() + 1);
        // The clock's first reading is for the line the watcher starts with.
        if calls.get() == from + 1 {
            hc.refuse_send.set(false);
        }
        times()
    }
}

#[test]
fn watch_sends_one_request_to_a_drover_that_was_blocked_while_the_page_changed() {
    let folder = tempfile::tempdir().unwrap();
    publishing_to_an_artifact(folder.path());
    let hc = FakeHc {
        events: vec![
            Event::Snapshot(vec![
                drover("t1"),
                worker("t2", "fix-anchors", Some("working"), 1),
            ]),
            status("t2", "blocked"),
            status("t1", "working"),
        ],
        ..FakeHc::default()
    };
    hc.refuse_send.set(true);
    let every = publish_artifact::ASK_EVERY_MS;
    let now = clock_that_unblocks(&hc, &[10, 10 + every, 10 + every * 2], 3);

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

    assert_eq!(
        asks(&hc).len(),
        1,
        "the request `hc` refused and the one for the later change are one request: {:?}",
        hc.sent.borrow()
    );
}

#[test]
fn watch_does_not_try_a_refused_request_again_at_each_heartbeat() {
    let folder = tempfile::tempdir().unwrap();
    publishing(folder.path());
    let hc = FakeHc {
        events: vec![
            Event::Snapshot(vec![drover("t1")]),
            Event::Heartbeat,
            Event::Heartbeat,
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
    assert_eq!(out.matches("not sent to t1 yet").count(), 1, "{out}");
}

#[test]
fn watch_sends_a_refused_request_once_the_drovers_status_changes() {
    let folder = tempfile::tempdir().unwrap();
    publishing(folder.path());
    let hc = FakeHc {
        events: vec![
            Event::Snapshot(vec![drover("t1")]),
            Event::Heartbeat,
            status("t1", "working"),
        ],
        ..FakeHc::default()
    };
    hc.refuse_send.set(true);
    let now = clock_that_unblocks(&hc, &[5, 6, 7], 2);
    let mut asked = Vec::new();
    let now = {
        let hc = &hc;
        let asked = std::cell::RefCell::new(&mut asked);
        move || {
            asked.borrow_mut().push(asks(hc).len());
            now()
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

    assert_eq!(
        asked,
        [0, 0, 0, 0, 1],
        "how many were sent before the watcher's first line, before each event, and when the stream ended"
    );
    assert_eq!(asks(&hc).len(), 1);
}

#[test]
fn watch_asks_once_and_says_once_while_a_copy_keeps_failing() {
    let folder = tempfile::tempdir().unwrap();
    let shared = tempfile::tempdir().unwrap();
    let to = shared.path().join("sp1.html");
    std::fs::create_dir_all(to.join("in-the-way")).unwrap();
    let space = publishing_to_an_artifact(folder.path());
    copy_the_report_to(&space, &to);
    let hc = FakeHc {
        events: vec![
            Event::Snapshot(vec![drover("t1")]),
            Event::Heartbeat,
            Event::Heartbeat,
        ],
        ..FakeHc::default()
    };
    let every = publish_artifact::ASK_EVERY_MS;
    let mut out = Vec::new();

    let _ = watch(
        &hc,
        folder.path(),
        None,
        Some("sp1"),
        clock(&[5, 5 + every, 5 + every * 2]),
        &mut out,
        true,
        |_| false,
    );

    let out = String::from_utf8(out).unwrap();
    assert_eq!(
        asks(&hc).len(),
        1,
        "the page didn't change: {:?}",
        hc.sent.borrow()
    );
    assert_eq!(out.matches("couldn't copy").count(), 1, "{out}");
    assert_eq!(
        out.matches("rendered the progress report").count(),
        1,
        "only the copy is tried again: {out}"
    );
}

#[test]
fn watch_says_once_that_the_publishers_setting_cannot_be_read() {
    let folder = tempfile::tempdir().unwrap();
    let space = Space::new(folder.path(), "sp1").unwrap();
    std::fs::create_dir_all(space.report_artifact().path()).unwrap();
    let hc = FakeHc {
        events: vec![
            Event::Snapshot(vec![drover("t1")]),
            Event::Heartbeat,
            Event::Heartbeat,
        ],
        ..FakeHc::default()
    };
    let check = publish_artifact::CHECK_EVERY_MS;
    let mut out = Vec::new();

    let _ = watch(
        &hc,
        folder.path(),
        None,
        Some("sp1"),
        clock(&[5, 5 + check, 5 + check * 2]),
        &mut out,
        false,
        |_| false,
    );

    let out = String::from_utf8(out).unwrap();
    assert_eq!(out.matches("couldn't ask the drover").count(), 1, "{out}");
}

#[test]
fn watch_keeps_going_and_says_so_when_the_publishers_setting_cannot_be_read() {
    let folder = tempfile::tempdir().unwrap();
    let hc = a_run_from_start_to_ready();
    let space = Space::new(folder.path(), "sp1").unwrap();
    std::fs::create_dir_all(space.report_artifact().path()).unwrap();
    let mut out = Vec::new();

    let _ = watch(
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
        out.contains(
            "couldn't ask the drover to publish the progress report: couldn't use the state file"
        ),
        "{out}"
    );
    assert_eq!(space.news().read::<News>().unwrap().records.len(), 3);
}
