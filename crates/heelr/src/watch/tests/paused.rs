//! What the watcher holds while `heelr pause` has the space paused, and sends once
//! `heelr resume` resumes it.

use std::cell::RefCell;

use super::*;
use crate::state::write_whole;

/// A drover in `t1`, and a worker in `t2` whose turn ends, in a space that's paused. Once
/// the first stream ends, the pause is removed and a heartbeat follows.
fn paused_then_resumed(root: &Path) -> (FakeHc, Vec<u8>) {
    let space = Space::new(root, "sp1").unwrap();
    write_whole(&space.paused(), r#"{"at": 1, "agents": []}"#).unwrap();
    let hc = FakeHc {
        events: vec![
            Event::Snapshot(vec![
                drover("t1"),
                worker("t2", "fix-anchors", Some("working"), 0),
            ]),
            status("t2", "done"),
        ],
        later_events: RefCell::new(VecDeque::from([vec![Event::Heartbeat]])),
        ..FakeHc::default()
    };
    let sent_while_paused = RefCell::new(None);
    let mut out = Vec::new();
    let _ = watch(
        &hc,
        root,
        None,
        Some("sp1"),
        || 5,
        &mut out,
        false,
        |_| {
            let first = sent_while_paused.borrow().is_none();
            if first {
                sent_while_paused.replace(Some(hc.sent.borrow().len()));
                std::fs::remove_file(space.paused()).unwrap();
            }
            first
        },
    );
    assert_eq!(
        sent_while_paused.into_inner(),
        Some(0),
        "the drover got news while the space was paused"
    );
    (hc, out)
}

#[test]
fn watch_records_news_while_paused_and_sends_it_once_resumed() {
    let folder = tempfile::tempdir().unwrap();

    let (hc, _) = paused_then_resumed(folder.path());

    let log = Space::new(folder.path(), "sp1").unwrap().news();
    let kinds: Vec<Kind> = log
        .read::<News>()
        .unwrap()
        .records
        .into_iter()
        .map(|news| news.kind)
        .collect();
    assert_eq!(kinds, [Kind::TurnEnded]);
    let sent = hc.sent.borrow();
    assert_eq!(*sent, [("t1".to_string(), NUDGE.to_string())]);
}

#[test]
fn watch_says_when_the_space_is_paused_and_when_it_resumes() {
    let folder = tempfile::tempdir().unwrap();

    let (_, out) = paused_then_resumed(folder.path());

    let out = String::from_utf8(out).unwrap();
    assert!(out.contains(PAUSED_LINE), "{out}");
    assert!(
        out.contains("the engineer resumed the space with `heelr resume`, so the drover is nudged for any news that waits, and 0 waiting deliveries go now"),
        "{out}"
    );
}

#[test]
fn watch_cancels_the_nudge_hc_holds_once_the_space_is_paused_and_sends_it_after_resume() {
    let folder = tempfile::tempdir().unwrap();
    let space = Space::new(folder.path(), "sp1").unwrap();
    let hc = FakeHc {
        events: vec![
            Event::Snapshot(vec![
                drover("t1"),
                worker("t2", "fix-anchors", Some("working"), 0),
            ]),
            status("t2", "done"),
        ],
        later_events: RefCell::new(VecDeque::from([
            vec![Event::Heartbeat],
            vec![Event::Heartbeat],
        ])),
        ..FakeHc::default()
    };
    // The first line waits for the engineer's draft. Any line after it goes at once.
    hc.hold_sends.borrow_mut().push_back(u32::MAX);
    let while_paused = RefCell::new(None);
    let ends = std::cell::Cell::new(0);
    let mut out = Vec::new();

    let _ = watch(
        &hc,
        folder.path(),
        None,
        Some("sp1"),
        || 5,
        &mut out,
        false,
        |_| {
            ends.set(ends.get() + 1);
            match ends.get() {
                1 => write_whole(&space.paused(), r#"{"at": 1, "agents": []}"#).unwrap(),
                2 => {
                    let taken = std::fs::read_to_string(space.drover_taken()).unwrap();
                    while_paused.replace(Some((
                        hc.cancelled.borrow().len(),
                        hc.sent.borrow().len(),
                        taken.contains("\"nudged\""),
                    )));
                    std::fs::remove_file(space.paused()).unwrap();
                }
                _ => return false,
            }
            true
        },
    );

    let out = String::from_utf8(out).unwrap();
    assert_eq!(
        while_paused.into_inner(),
        Some((1, 0, false)),
        "the held nudge wasn't cancelled while the space was paused: {out}"
    );
    let sent = hc.sent.borrow();
    assert_eq!(*sent, [("t1".to_string(), NUDGE.to_string())], "{out}");
}

#[test]
fn watch_makes_no_news_of_a_turn_the_pause_ended_until_the_agent_is_resumed() {
    let folder = tempfile::tempdir().unwrap();
    let space = Space::new(folder.path(), "sp1").unwrap();
    crate::pause::fixture::pause_stopping(folder.path(), "sp1", 1, &[("t2", 0), ("t3", 0)]);
    let hc = FakeHc {
        events: vec![
            Event::Snapshot(vec![
                drover("t1"),
                worker("t2", "reached", Some("working"), 0),
                worker("t3", "unreached", Some("working"), 0),
                worker("t4", "asked", Some("working"), 0),
            ]),
            status("t2", "idle"),
            status("t3", "idle"),
            status("t4", "idle"),
        ],
        later_events: RefCell::new(VecDeque::from([vec![
            status("t2", "working"),
            status("t2", "idle"),
            Event::Heartbeat,
            Event::Heartbeat,
        ]])),
        ..FakeHc::default()
    };
    let runs = || -> Vec<String> {
        let read = space.news().read::<News>().unwrap();
        read.records.into_iter().map(|news| news.run).collect()
    };
    let while_paused = RefCell::new(None);

    let _ = watch(
        &hc,
        folder.path(),
        None,
        Some("sp1"),
        || 5,
        &mut Vec::new(),
        false,
        |_| {
            let first = while_paused.borrow().is_none();
            if first {
                while_paused.replace(Some(runs()));
                // `heelr resume` couldn't reach t3, so the space stays paused with it alone.
                crate::pause::fixture::pause_stopping(folder.path(), "sp1", 1, &[("t3", 0)]);
            }
            first
        },
    );

    assert_eq!(while_paused.into_inner(), Some(vec!["asked".to_string()]));
    assert_eq!(runs(), ["asked", "reached"]);
}

#[test]
fn watch_makes_news_of_a_turn_started_by_hand_after_the_stopped_one() {
    let folder = tempfile::tempdir().unwrap();
    let space = Space::new(folder.path(), "sp1").unwrap();
    crate::pause::fixture::pause_stopping(folder.path(), "sp1", 1, &[("t2", 4), ("t3", 4)]);
    let hc = FakeHc {
        events: vec![
            Event::Snapshot(vec![
                worker("t2", "by-hand", Some("working"), 4),
                worker("t3", "stopped", Some("working"), 4),
            ]),
            status("t2", "idle"),
            status("t3", "idle"),
            status("t2", "working"),
            status("t2", "idle"),
        ],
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

    let made: Vec<(String, Kind)> = space
        .news()
        .read::<News>()
        .unwrap()
        .records
        .into_iter()
        .map(|news| (news.run, news.kind))
        .collect();
    assert_eq!(made, [("by-hand".to_string(), Kind::TurnEnded)]);
}

#[test]
fn watch_says_a_pause_it_could_not_read_and_makes_the_news() {
    let folder = tempfile::tempdir().unwrap();
    let space = Space::new(folder.path(), "sp1").unwrap();
    write_whole(&space.paused(), "not a pause").unwrap();
    let hc = FakeHc {
        events: vec![
            Event::Snapshot(vec![worker("t2", "fix-anchors", Some("working"), 0)]),
            status("t2", "idle"),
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
    assert!(
        out.contains("couldn't read which agents `heelr pause` stopped"),
        "{out}"
    );
    assert!(
        !out.contains("couldn't read what the runs reported"),
        "{out}"
    );
    assert_eq!(space.news().read::<News>().unwrap().records.len(), 1);
}
