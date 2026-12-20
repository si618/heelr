//! The nudge, and the news the drover takes with `heelr news read` or `heelr news wait`
//! while the watcher runs.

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

/// How the drover takes its news while the watcher runs.
#[derive(Clone, Copy)]
enum Drover {
    /// It keeps a wait with `--held 60` running, and never reads.
    Waits,
    /// It runs `heelr news read` once each nudge was typed.
    Reads,
    /// It does neither.
    Ignores,
}

/// What the watcher of space `sp1` under `root` writes while it follows `hc`, and the news
/// the drover took, by run, while `drover` says how it takes it. The clock moves on `step`
/// milliseconds at each read, and the drover looks before each read, so it looks between
/// the watcher's steps.
fn watched(root: &Path, hc: &FakeHc, drover: Drover, step: u64) -> (String, Vec<String>) {
    let space = Space::new(root, "sp1").unwrap();
    let clock = Cell::new(1_000_000);
    let taken = RefCell::new(Vec::new());
    let read_for = Cell::new(0);
    let now = || {
        let at = clock.get() + step;
        clock.set(at);
        let log = space.news().read::<News>().unwrap().records;
        let held_ms = match drover {
            Drover::Waits => Some(60_000),
            Drover::Reads if hc.sent.borrow().len() > read_for.get() => {
                read_for.set(hc.sent.borrow().len());
                Some(0)
            }
            Drover::Reads | Drover::Ignores => None,
        };
        if let Some(held_ms) = held_ms
            && let Look::Took(news) = look(&space, &log, at, held_ms).unwrap()
        {
            taken
                .borrow_mut()
                .extend(news.into_iter().map(|news| news.run));
        }
        at
    };
    let mut out = Vec::new();
    let _ = watch(hc, root, None, Some("sp1"), now, &mut out, false, |_| false);
    (String::from_utf8(out).unwrap(), taken.into_inner())
}

#[test]
fn watch_cancels_a_held_nudge_once_a_wait_took_the_news() {
    let folder = tempfile::tempdir().unwrap();
    say_ready(folder.path(), "fix-anchors", 4);
    let hc = delivered_then_heartbeats(12);
    hc.hold_sends.borrow_mut().push_back(u32::MAX);

    let (out, taken) = watched(folder.path(), &hc, Drover::Waits, 10_000);

    assert_eq!(taken, ["fix-anchors"], "{out}");
    assert!(hc.sent.borrow().is_empty(), "{out}");
    assert_eq!(hc.cancelled.borrow().len(), 1, "{out}");
    assert!(
        out.contains("cancelled the nudge `hc` held for t1: it took the news with `heelr news read` or `heelr news wait`"),
        "{out}"
    );
}

#[test]
fn watch_nudges_nobody_once_a_wait_took_what_a_blocked_drover_refused() {
    let folder = tempfile::tempdir().unwrap();
    say_ready(folder.path(), "fix-anchors", 4);
    let hc = delivered_then_heartbeats(12);
    hc.refuse_sends.set(8);

    let (out, taken) = watched(folder.path(), &hc, Drover::Waits, 10_000);

    assert_eq!(taken, ["fix-anchors"], "{out}");
    assert!(hc.sent.borrow().is_empty(), "{out}");
}

#[test]
fn watch_leaves_a_wait_nothing_once_the_drover_read_on_its_nudge() {
    let folder = tempfile::tempdir().unwrap();
    say_ready(folder.path(), "fix-anchors", 4);
    let hc = delivered_then_heartbeats(12);

    let (out, taken) = watched(folder.path(), &hc, Drover::Reads, 10_000);

    assert_eq!(taken, ["fix-anchors"], "{out}");
    assert_eq!(
        sent_without_ids(&hc),
        [(
            "t1".to_string(),
            "heelr news waits: run `heelr news read`".to_string()
        )],
        "{out}"
    );
}

#[test]
fn watch_nudges_again_once_a_nudge_went_unanswered_for_ten_minutes() {
    let folder = tempfile::tempdir().unwrap();
    say_ready(folder.path(), "fix-anchors", 4);
    let hc = delivered_then_heartbeats(12);

    let (out, taken) = watched(folder.path(), &hc, Drover::Ignores, 60_000);

    assert_eq!(taken, [""; 0], "{out}");
    // Nudged at the delivery, then at the tenth heartbeat a minute apart.
    assert_eq!(hc.sent.borrow().len(), 2, "{out}");
}

#[test]
fn watch_cancels_the_nudge_held_for_a_drover_that_goes() {
    let folder = tempfile::tempdir().unwrap();
    say_ready(folder.path(), "fix-anchors", 4);
    let mut hc = delivered_then_heartbeats(0);
    // A new drover that never gets its task, so nothing nudges it.
    hc.events.extend([
        Event::Removed {
            address: "t1".to_string(),
        },
        Event::Created(new_drover("t9")),
    ]);
    hc.events.extend(std::iter::repeat_n(Event::Heartbeat, 12));
    hc.hold_sends.borrow_mut().push_back(u32::MAX);

    let (out, taken) = watched(folder.path(), &hc, Drover::Waits, 10_000);

    assert_eq!(hc.cancelled.borrow().len(), 1, "{out}");
    assert!(hc.sent.borrow().is_empty(), "{out}");
    // The run's news, then the news that the drover ended, which names no run.
    assert_eq!(taken, ["fix-anchors", ""], "{out}");
}
