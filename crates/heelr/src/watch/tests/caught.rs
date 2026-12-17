//! News that `heelr news wait` catches when the watcher couldn't send it, and the race
//! where both reach one piece.

use std::cell::{Cell, RefCell};

use super::*;

/// A space with a drover in `t1` and a worker in `t2` that delivers its run, then
/// `heartbeats` heartbeats.
fn delivered_then_heartbeats(heartbeats: usize) -> FakeHc {
    let mut events = vec![
        Event::Snapshot(vec![
            drover("t1"),
            worker("t2", "fix-anchors", Some("working"), 0),
        ]),
        status("t2", "done"),
    ];
    events.extend(std::iter::repeat_n(Event::Heartbeat, heartbeats));
    FakeHc {
        events,
        ..FakeHc::default()
    }
}

/// What the watcher of space `sp1` under `root` writes while it follows `hc`, and what
/// came of each look a wait with `--held 60` made in the meantime. The clock moves on 10
/// seconds at each read, and the wait looks before each read, so it looks between the
/// watcher's steps.
fn watched_with_a_wait(root: &Path, hc: &FakeHc) -> (String, Vec<Look>) {
    let space = Space::new(root, "sp1").unwrap();
    let clock = Cell::new(1_000_000);
    let looks = RefCell::new(Vec::new());
    let now = || {
        let at = clock.get() + 10_000;
        clock.set(at);
        let log = space.news().read::<News>().unwrap().records;
        match look(&space, &log, at, 60_000, true).unwrap() {
            Look::Nothing => {}
            other => looks.borrow_mut().push(other),
        }
        at
    };
    let mut out = Vec::new();
    let _ = watch(hc, root, None, Some("sp1"), now, &mut out, false, |_| false);
    (String::from_utf8(out).unwrap(), looks.into_inner())
}

fn runs_taken(looks: &[Look]) -> Vec<String> {
    looks
        .iter()
        .filter_map(|look| match look {
            Look::Took(news) => Some(news.iter().map(|news| news.run.clone())),
            _ => None,
        })
        .flatten()
        .collect()
}

#[test]
fn watch_gives_held_news_to_a_wait_that_asks_and_never_sends_it() {
    let folder = tempfile::tempdir().unwrap();
    say_ready(folder.path(), "fix-anchors", 4);
    let hc = delivered_then_heartbeats(12);
    hc.hold_sends.borrow_mut().push_back(u32::MAX);

    let (out, looks) = watched_with_a_wait(folder.path(), &hc);

    assert_eq!(looks.first(), Some(&Look::Asked), "{out}");
    assert_eq!(runs_taken(&looks), ["fix-anchors"], "{out}");
    assert!(hc.sent.borrow().is_empty(), "{out}");
    assert_eq!(hc.cancelled.borrow().len(), 1, "{out}");
    assert!(
        out.contains("cancelled the news `hc` held for t1, because `heelr news wait` asked for it"),
        "{out}"
    );
    assert!(
        out.contains("t1 took this news from `heelr news wait`: run `fix-anchors` is ready"),
        "{out}"
    );
}

#[test]
fn watch_sends_no_news_a_wait_took_while_the_drover_refused_it() {
    let folder = tempfile::tempdir().unwrap();
    say_ready(folder.path(), "fix-anchors", 4);
    let hc = delivered_then_heartbeats(12);
    hc.refuse_send.set(true);

    let (out, looks) = watched_with_a_wait(folder.path(), &hc);

    assert_eq!(runs_taken(&looks), ["fix-anchors"], "{out}");
    assert!(!looks.contains(&Look::Asked), "{looks:?}");
    assert!(hc.sent.borrow().is_empty(), "{out}");
    assert!(
        out.contains("t1 took this news from `heelr news wait`"),
        "{out}"
    );
}

#[test]
fn watch_leaves_a_wait_nothing_of_news_it_sent() {
    let folder = tempfile::tempdir().unwrap();
    say_ready(folder.path(), "fix-anchors", 4);
    let hc = delivered_then_heartbeats(12);

    let (out, looks) = watched_with_a_wait(folder.path(), &hc);

    assert_eq!(looks, [], "{out}");
    assert_eq!(hc.sent.borrow().len(), 1, "{out}");
}

#[test]
fn watch_sends_news_held_and_typed_before_a_wait_asked_once() {
    let folder = tempfile::tempdir().unwrap();
    say_ready(folder.path(), "fix-anchors", 4);
    let hc = delivered_then_heartbeats(12);
    // Held when it's sent and at the next event, then typed: well before the minute.
    hc.hold_sends.borrow_mut().push_back(2);

    let (out, looks) = watched_with_a_wait(folder.path(), &hc);

    assert_eq!(looks, [], "{out}");
    assert_eq!(hc.sent.borrow().len(), 1, "{out}");
    assert!(hc.cancelled.borrow().is_empty(), "{out}");
}

#[test]
fn watch_drops_its_claim_when_the_drover_it_held_news_for_goes() {
    let folder = tempfile::tempdir().unwrap();
    say_ready(folder.path(), "fix-anchors", 4);
    let mut hc = delivered_then_heartbeats(0);
    // A new drover that never gets its task, so nothing claims the news again.
    hc.events.extend([
        Event::Removed {
            address: "t1".to_string(),
        },
        Event::Created(new_drover("t9")),
    ]);
    hc.events.extend(std::iter::repeat_n(Event::Heartbeat, 12));
    hc.hold_sends.borrow_mut().push_back(u32::MAX);

    let (out, looks) = watched_with_a_wait(folder.path(), &hc);

    assert_eq!(hc.cancelled.borrow().len(), 1, "{out}");
    assert!(!looks.contains(&Look::Asked), "{looks:?}");
    // The run's news, then the news that the drover ended, which names no run.
    assert_eq!(runs_taken(&looks), ["fix-anchors", ""], "{out}");
}
