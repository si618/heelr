//! Lines that `hc` holds while the engineer has an unfinished draft in the drover's
//! terminal.

use super::*;

/// A space with a drover in `t1` and a worker in `t2` that delivers its run, then `after`.
fn delivered_then(after: Vec<Event>) -> FakeHc {
    let mut events = vec![
        Event::Snapshot(vec![
            drover("t1"),
            worker("t2", "fix-anchors", Some("working"), 0),
        ]),
        status("t2", "done"),
    ];
    events.extend(after);
    FakeHc {
        events,
        ..FakeHc::default()
    }
}

/// What the watcher of space `sp1` writes while it follows `hc`, with a clock that reads 5.
fn written(root: &Path, hc: &FakeHc) -> String {
    let mut out = Vec::new();
    let _ = watch(
        hc,
        root,
        None,
        Some("sp1"),
        || 5,
        &mut out,
        false,
        |_| false,
    );
    String::from_utf8(out).unwrap()
}

/// The addresses `hc` typed a line into, in order.
fn typed_into(hc: &FakeHc) -> Vec<String> {
    let sent = hc.sent.borrow();
    sent.iter().map(|(address, _)| address.clone()).collect()
}

#[test]
fn watch_follows_the_space_while_hc_holds_the_news() {
    let folder = tempfile::tempdir().unwrap();
    say_ready(folder.path(), "fix-anchors", 4);
    let hc = delivered_then(vec![
        status("t2", "working"),
        status("t2", "blocked"),
        Event::Heartbeat,
    ]);
    hc.hold_sends.borrow_mut().push_back(u32::MAX);

    let out = written(folder.path(), &hc);

    assert!(out.contains("`hc` holds the news for t1"), "{out}");
    assert!(out.contains("run `fix-anchors` needs you"), "{out}");
    assert_eq!(hc.send_starts.borrow().len(), 1, "{out}");
    assert!(hc.sent.borrow().is_empty());
}

#[test]
fn watch_sends_held_news_once_and_the_next_after_it() {
    let folder = tempfile::tempdir().unwrap();
    say_ready(folder.path(), "fix-anchors", 4);
    let hc = delivered_then(vec![
        status("t2", "working"),
        status("t2", "blocked"),
        Event::Heartbeat,
        Event::Heartbeat,
    ]);
    // Held when it's sent, and at the two events after that.
    hc.hold_sends.borrow_mut().push_back(3);

    let out = written(folder.path(), &hc);

    let sent = hc.sent.borrow();
    assert_eq!(sent.len(), 2, "{out}");
    assert!(sent[0].1.contains("is ready"), "{sent:?}");
    assert!(sent[1].1.contains("needs you"), "{sent:?}");
    assert!(out.contains("t1 took the news `hc` held"), "{out}");
    let space = Space::new(folder.path(), "sp1").unwrap();
    let log = space.news().read::<News>().unwrap().records;
    assert!(taken::not_taken(&space, &log, 9).unwrap().is_empty());
}

#[test]
fn watch_records_held_news_at_the_drovers_status_change_that_follows_it() {
    let folder = tempfile::tempdir().unwrap();
    say_ready(folder.path(), "fix-anchors", 4);
    let hc = delivered_then(vec![status("t2", "working"), status("t1", "working")]);
    hc.hold_sends.borrow_mut().push_back(u32::MAX);
    hc.type_held_while_waited.set(true);

    let out = written(folder.path(), &hc);

    assert_eq!(typed_into(&hc), ["t1"], "{out}");
    assert!(out.contains("t1 took the news `hc` held"), "{out}");
    let space = Space::new(folder.path(), "sp1").unwrap();
    let log = space.news().read::<News>().unwrap().records;
    assert!(taken::not_taken(&space, &log, 9).unwrap().is_empty());
}

#[test]
fn watch_waits_for_held_news_only_at_the_drovers_status_change() {
    let folder = tempfile::tempdir().unwrap();
    say_ready(folder.path(), "fix-anchors", 4);
    let hc = delivered_then(vec![status("t2", "working"), Event::Heartbeat]);
    hc.hold_sends.borrow_mut().push_back(u32::MAX);
    hc.type_held_while_waited.set(true);

    let out = written(folder.path(), &hc);

    assert_eq!(typed_into(&hc), [""; 0], "{out}");
}

#[test]
fn watch_sends_held_news_again_when_hc_then_refuses_it() {
    let folder = tempfile::tempdir().unwrap();
    say_ready(folder.path(), "fix-anchors", 4);
    let hc = delivered_then(vec![Event::Heartbeat, Event::Heartbeat]);
    hc.hold_sends.borrow_mut().push_back(1);
    hc.refuse_send.set(true);

    let out = written(folder.path(), &hc);

    // The held line, one more at the heartbeat that hears `hc` refused it, and one more at
    // the next heartbeat.
    assert_eq!(hc.send_starts.borrow().len(), 3, "{out}");
    assert_eq!(out.matches("not sent to t1 yet").count(), 2, "{out}");
}

#[test]
fn watch_cancels_news_held_for_a_drover_that_is_gone_and_tells_the_next() {
    let folder = tempfile::tempdir().unwrap();
    say_ready(folder.path(), "fix-anchors", 4);
    let hc = delivered_then(vec![
        labelled("t1", &[(SPACE_LABEL, "sp1")]),
        Event::Created(drover("t9")),
    ]);
    hc.hold_sends.borrow_mut().push_back(u32::MAX);

    let out = written(folder.path(), &hc);

    assert_eq!(hc.cancelled.borrow().len(), 1, "{out}");
    assert_eq!(typed_into(&hc), ["t9"], "{out}");
}

#[test]
fn settle_held_asks_again_for_a_page_that_changed_while_hc_held_the_request() {
    let (_state, space) = a_space();
    let hc = FakeHc::default();
    let request = {
        let folder = tempfile::tempdir().unwrap();
        let publishing = publishing(folder.path());
        std::fs::write(publishing.report(), "page").unwrap();
        Asker::new().due(&publishing, 5).unwrap().unwrap()
    };
    let settled_after = |changes: bool| {
        let mut outbox = Outbox::default();
        let mut asker = Asker::new();
        hc.hold_sends.borrow_mut().push_back(1);
        let carried = Carried::Publish {
            request: request.clone(),
            changed: false,
        };
        let went = outbox.send(&hc, "t1", "publish", carried).unwrap();
        if changes {
            outbox.page_changed();
        }
        let ended = settle_held(
            &space,
            &mut outbox,
            &mut VecDeque::new(),
            &mut asker,
            Duration::ZERO,
            5,
            &mut journal(&mut Vec::new()),
        );
        (went, ended, asker)
    };

    let unchanged = settled_after(false);
    let changed = settled_after(true);

    let mut asked = Asker::new();
    asked.sent(&request, 5);
    let mut owing = Asker::new();
    owing.sent(&request, 5);
    owing.owe();
    assert_eq!(unchanged, (false, true, asked));
    assert_eq!(changed, (false, true, owing));
}

#[test]
fn watch_asks_for_one_publish_while_hc_holds_the_request() {
    let folder = tempfile::tempdir().unwrap();
    publishing(folder.path());
    let hc = FakeHc {
        events: vec![
            Event::Snapshot(vec![drover("t1")]),
            Event::Heartbeat,
            Event::Heartbeat,
            Event::Heartbeat,
        ],
        ..FakeHc::default()
    };
    hc.hold_sends.borrow_mut().push_back(2);

    let out = written(folder.path(), &hc);

    assert_eq!(hc.send_starts.borrow().len(), 1, "{out}");
    assert_eq!(hc.sent.borrow().len(), 1, "{out}");
    assert!(
        out.contains("`hc` holds the request to publish for t1"),
        "{out}"
    );
}

/// What the watcher of space `sp1` writes while it follows `hc`, which runs `change` just
/// before each event with the event's number, counting from 1. The events are a minute
/// apart, so the settings are read again at each.
fn written_while(root: &Path, hc: &FakeHc, change: impl Fn(u64)) -> String {
    let calls = std::cell::Cell::new(0);
    let now = || {
        // The clock's first reading is for the line the watcher starts with.
        let event = calls.replace(calls.get() + 1);
        change(event);
        5 + event * 60_000
    };
    let mut out = Vec::new();
    let _ = watch(hc, root, None, Some("sp1"), now, &mut out, false, |_| false);
    String::from_utf8(out).unwrap()
}

/// Turns the report's `artifact` publisher on or off, as `heelr report artifact` does.
fn switch_publisher(root: &Path, on: bool) {
    let change = if on {
        publish_artifact::Change::On
    } else {
        publish_artifact::Change::Off
    };
    publish_artifact::change(&FakeHc::default(), root, Some("sp1"), change, 9).unwrap();
}

/// A space with a drover in `t1`, then `heartbeats` heartbeats. `hc` holds the first line
/// until the third event.
fn held_until_the_third_event(heartbeats: usize) -> FakeHc {
    let mut events = vec![Event::Snapshot(vec![drover("t1")])];
    events.extend(std::iter::repeat_n(Event::Heartbeat, heartbeats));
    let hc = FakeHc {
        events,
        ..FakeHc::default()
    };
    hc.hold_sends.borrow_mut().push_back(2);
    hc
}

#[test]
fn watch_cancels_a_held_request_once_the_publisher_is_off() {
    let folder = tempfile::tempdir().unwrap();
    publishing(folder.path());
    let hc = held_until_the_third_event(3);

    let out = written_while(folder.path(), &hc, |event| {
        if event == 2 {
            switch_publisher(folder.path(), false);
        }
    });

    assert_eq!(typed_into(&hc), [""; 0], "{out}");
    assert_eq!(hc.cancelled.borrow().len(), 1, "{out}");
    assert!(
        out.contains("cancelled the request to publish `hc` held for t1"),
        "{out}"
    );
}

#[test]
fn watch_cancels_a_held_request_once_the_space_is_paused() {
    let folder = tempfile::tempdir().unwrap();
    let space = publishing(folder.path());
    let hc = held_until_the_third_event(3);

    let out = written_while(folder.path(), &hc, |event| {
        if event == 2 {
            crate::pause::fixture::pause(folder.path(), "sp1", 9);
        }
    });

    assert_eq!(typed_into(&hc), [""; 0], "{out}");
    assert_eq!(hc.cancelled.borrow().len(), 1, "{out}");
    assert!(
        out.contains(
            "cancelled the request to publish `hc` held for t1, because the space is paused"
        ),
        "{out}"
    );
    assert!(space.paused().exists());
}

#[test]
fn watch_cancels_a_held_request_once_the_report_is_off() {
    let folder = tempfile::tempdir().unwrap();
    publishing(folder.path());
    let hc = held_until_the_third_event(3);

    let out = written_while(folder.path(), &hc, |event| {
        if event == 2 {
            report::turn_off(&FakeHc::default(), folder.path(), Some("sp1"), 9).unwrap();
        }
    });

    assert_eq!(typed_into(&hc), [""; 0], "{out}");
    assert_eq!(hc.cancelled.borrow().len(), 1, "{out}");
}

#[test]
fn watch_cancels_a_held_request_for_a_new_artifact_once_a_url_is_recorded_and_names_it_next() {
    let folder = tempfile::tempdir().unwrap();
    publishing(folder.path());
    let hc = held_until_the_third_event(3);
    let url = "https://claude.ai/artifact/0b1c2d3e";

    let out = written_while(folder.path(), &hc, |event| {
        if event == 2 {
            let change = publish_artifact::Change::Url(url.to_string());
            publish_artifact::change(&FakeHc::default(), folder.path(), Some("sp1"), change, 9)
                .unwrap();
        }
    });

    let cancelled = hc.cancelled.borrow();
    assert_eq!(cancelled.len(), 1, "{out}");
    assert!(
        cancelled[0].ends_with("and record its URL"),
        "{cancelled:?}"
    );
    let sent = hc.sent.borrow();
    assert_eq!(sent.len(), 1, "{out}");
    assert!(sent[0].1.ends_with(&format!(" to {url}")), "{sent:?}");
    assert!(
        out.contains("cancelled the request to publish `hc` held for t1: the recorded URL changed"),
        "{out}"
    );
}

#[test]
fn watch_asks_again_when_publishing_is_back_on_after_a_cancelled_request() {
    let folder = tempfile::tempdir().unwrap();
    publishing(folder.path());
    let hc = held_until_the_third_event(4);

    let out = written_while(folder.path(), &hc, |event| match event {
        2 => switch_publisher(folder.path(), false),
        4 => switch_publisher(folder.path(), true),
        _ => {}
    });

    assert_eq!(hc.cancelled.borrow().len(), 1, "{out}");
    assert_eq!(typed_into(&hc), ["t1"], "{out}");
}

#[test]
fn watch_sends_the_news_behind_a_cancelled_request_at_once() {
    let folder = tempfile::tempdir().unwrap();
    publishing(folder.path());
    say_ready(folder.path(), "fix-anchors", 4);
    let hc = delivered_then(vec![Event::Heartbeat]);
    hc.hold_sends.borrow_mut().push_back(u32::MAX);

    let out = written_while(folder.path(), &hc, |event| {
        if event == 3 {
            switch_publisher(folder.path(), false);
        }
    });

    let sent = hc.sent.borrow();
    assert_eq!(sent.len(), 1, "{out}");
    assert!(sent[0].1.contains("is ready"), "{sent:?}");
}

#[test]
fn watch_leaves_held_news_with_hc_when_publishing_is_off() {
    let folder = tempfile::tempdir().unwrap();
    say_ready(folder.path(), "fix-anchors", 4);
    let hc = delivered_then(vec![Event::Heartbeat, Event::Heartbeat]);
    hc.hold_sends.borrow_mut().push_back(2);

    let out = written(folder.path(), &hc);

    assert_eq!(hc.send_starts.borrow().len(), 1, "{out}");
    assert_eq!(typed_into(&hc), ["t1"], "{out}");
}

#[test]
fn watch_leaves_a_held_request_with_hc_when_the_settings_cannot_be_read() {
    let folder = tempfile::tempdir().unwrap();
    let space = publishing(folder.path());
    let hc = held_until_the_third_event(2);
    hc.hold_sends.borrow_mut()[0] = u32::MAX;
    let cancelled = std::cell::Cell::new(0);

    let out = written_while(folder.path(), &hc, |event| {
        if event == 2 {
            let file = space.report_artifact();
            std::fs::remove_file(file.path()).unwrap();
            std::fs::create_dir_all(file.path()).unwrap();
        }
        cancelled.set(hc.cancelled.borrow().len());
    });

    assert_eq!(cancelled.get(), 0, "{out}");
    assert_eq!(
        out.matches("couldn't check whether to cancel").count(),
        1,
        "{out}"
    );
}

#[test]
fn watch_sends_the_news_behind_a_held_line_after_an_event_it_cannot_read() {
    let folder = tempfile::tempdir().unwrap();
    say_ready(folder.path(), "fix-anchors", 4);
    let hc = delivered_then(vec![
        status("t2", "working"),
        status("t2", "blocked"),
        Event::Unreadable,
        Event::Heartbeat,
    ]);
    // Held when it's sent, and at the two events after that.
    hc.hold_sends.borrow_mut().push_back(3);

    let out = written(folder.path(), &hc);

    assert_eq!(typed_into(&hc), ["t1", "t1"], "{out}");
}

#[test]
fn watch_sends_refused_news_at_the_next_heartbeat_to_an_idle_drover() {
    let folder = tempfile::tempdir().unwrap();
    say_ready(folder.path(), "fix-anchors", 4);
    let hc = delivered_then(vec![Event::Heartbeat]);
    hc.refuse_sends.set(1);

    let out = written(folder.path(), &hc);

    assert_eq!(typed_into(&hc), ["t1"], "{out}");
    let space = Space::new(folder.path(), "sp1").unwrap();
    let log = space.news().read::<News>().unwrap().records;
    assert!(taken::not_taken(&space, &log, 9).unwrap().is_empty());
}

#[test]
fn watch_says_once_why_news_it_tries_again_at_each_heartbeat_was_refused() {
    let folder = tempfile::tempdir().unwrap();
    say_ready(folder.path(), "fix-anchors", 4);
    let hc = delivered_then(vec![Event::Heartbeat, Event::Heartbeat, Event::Heartbeat]);
    hc.refuse_send.set(true);

    let out = written(folder.path(), &hc);

    assert_eq!(hc.send_starts.borrow().len(), 4, "{out}");
    assert_eq!(out.matches("not sent to t1 yet").count(), 1, "{out}");
}
