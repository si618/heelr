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
fn watch_sends_held_news_again_when_hc_then_refuses_it() {
    let folder = tempfile::tempdir().unwrap();
    say_ready(folder.path(), "fix-anchors", 4);
    let hc = delivered_then(vec![Event::Heartbeat, Event::Heartbeat]);
    hc.hold_sends.borrow_mut().push_back(1);
    hc.refuse_send.set(true);

    let out = written(folder.path(), &hc);

    // The held line, and one more at the heartbeat that hears `hc` refused it.
    assert_eq!(hc.send_starts.borrow().len(), 2, "{out}");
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
