//! The watcher's tests. Each drives `watch` with the events a fake `hc` replays, and the
//! modules sort them by what the watcher does.

use super::*;
use crate::hc::fake::{FakeHc, reported, status};
use crate::hc::{PROGRESS_LABEL, ROLE_LABEL, RUN_LABEL, WATCHED_LABEL};
use crate::publish_artifact::fixture::publishing;
use crate::watch::fixture::*;

mod blocked_worker;
mod caught;
mod claimed;
mod cleaning;
mod demo;
mod done;
mod held;
mod kept_lines;
mod late;
mod news_records;
mod page;
mod paused;
mod publish;
mod review;
mod verdict;

#[test]
fn in_space_reads_labels_that_name_another_space_as_leaving() {
    let here = relabelled("t2", "fix-anchors", &[]);
    let elsewhere = relabelled("t2", "fix-anchors", &[(SPACE_LABEL, "sp2")]);
    let nowhere = labelled("t2", &[(RUN_LABEL, "fix-anchors")]);
    let left = Event::Left {
        address: "t2".to_string(),
    };

    let events = [
        in_space(here.clone(), "sp1"),
        in_space(elsewhere, "sp1"),
        in_space(nowhere, "sp1"),
        in_space(status("t2", "working"), "sp1"),
    ];

    assert_eq!(events, [here, left.clone(), left, status("t2", "working")]);
}

/// A journal without `--debug`.
fn journal(out: &mut Vec<u8>) -> Journal<'_, Vec<u8>> {
    Journal::new(out, false)
}

/// The news that run `run` is ready, in terminal `t2`, at `at`.
fn ready(run: &str, at: u64) -> News {
    News {
        at,
        kind: Kind::Ready,
        run: run.to_string(),
        address: "t2".to_string(),
        detail: None,
    }
}

/// A space of its own.
fn a_space() -> (tempfile::TempDir, Space) {
    let state = tempfile::tempdir().unwrap();
    let space = Space::new(state.path(), "sp1").unwrap();
    (state, space)
}

/// A space whose watcher started at 0, with `log` in its news log.
fn a_space_with(log: &[News]) -> (tempfile::TempDir, Space) {
    let (state, space) = a_space();
    taken::not_taken(&space, &[], 0).unwrap();
    for item in log {
        space.news().append(item).unwrap();
    }
    (state, space)
}

/// Calls `nudge` for drover `drover` at `at`, and returns what it said and found.
fn nudged_at<'h>(
    hc: &'h FakeHc,
    space: &Space,
    drover: Option<&str>,
    outbox: &mut Outbox<'h>,
    at: u64,
) -> (Option<String>, Waits) {
    let mut waits = Waits::Owed;
    let why = nudge(
        hc,
        space,
        drover,
        outbox,
        &mut waits,
        at,
        &mut journal(&mut Vec::new()),
    );
    (why, waits)
}

#[test]
fn nudge_types_one_nudge_for_every_piece_that_waits() {
    let (_state, space) = a_space_with(&[ready("first", 1), ready("second", 2)]);
    let hc = FakeHc::default();

    let (why, waits) = nudged_at(&hc, &space, Some("t1"), &mut Outbox::default(), 5);

    assert_eq!(why, None);
    assert_eq!(waits, Waits::Nudged);
    assert_eq!(
        *hc.sent.borrow(),
        [("t1".to_string(), "run `heelr news read`".to_string())]
    );
    assert_eq!(
        taken::last_nudge(&space),
        Some(Nudged {
            at: 5,
            address: "t1".to_string()
        })
    );
}

#[test]
fn nudge_types_no_second_nudge_until_the_drover_reads() {
    let log = [ready("first", 1), ready("second", 2)];
    let (_state, space) = a_space_with(&log[..1]);
    let hc = FakeHc::default();
    nudged_at(&hc, &space, Some("t1"), &mut Outbox::default(), 5);
    space.news().append(&log[1]).unwrap();

    let (_, unanswered) = nudged_at(&hc, &space, Some("t1"), &mut Outbox::default(), 6);
    taken::read_now(&space, &log[..1], 7).unwrap();
    let (_, read) = nudged_at(&hc, &space, Some("t1"), &mut Outbox::default(), 8);

    assert_eq!((unanswered, read), (Waits::Nudged, Waits::Nudged));
    assert_eq!(hc.sent.borrow().len(), 2, "{:?}", hc.sent.borrow());
}

#[test]
fn nudge_types_nothing_when_no_news_waits() {
    let (_state, space) = a_space_with(&[]);
    let hc = FakeHc::default();

    let (why, waits) = nudged_at(&hc, &space, Some("t1"), &mut Outbox::default(), 5);

    assert_eq!(why, None);
    assert_eq!(waits, Waits::Nothing);
    assert!(hc.sent.borrow().is_empty());
}

#[test]
fn nudge_says_why_hc_refused_and_records_no_nudge() {
    let (_state, space) = a_space_with(&[ready("first", 1)]);
    let hc = FakeHc::default();
    hc.refuse_send.set(true);

    let (why, waits) = nudged_at(&hc, &space, Some("t1"), &mut Outbox::default(), 5);
    hc.refuse_send.set(false);
    let (why_not_after, _) = nudged_at(&hc, &space, Some("t1"), &mut Outbox::default(), 6);

    assert_eq!(
        why.as_deref(),
        Some("not sent to t1 yet: `hc send t1` failed: blocked")
    );
    assert_eq!(waits, Waits::Owed);
    assert_eq!(why_not_after, None);
    assert_eq!(taken::last_nudge(&space).map(|nudged| nudged.at), Some(6));
}

#[test]
fn nudge_waits_while_the_space_has_no_drover() {
    let (_state, space) = a_space_with(&[ready("first", 1)]);
    let hc = FakeHc::default();

    let (_, waits) = nudged_at(&hc, &space, None, &mut Outbox::default(), 5);

    assert!(hc.sent.borrow().is_empty());
    assert_eq!(waits, Waits::Owed);
    assert_eq!(taken::last_nudge(&space), None);
}

#[test]
fn cancel_answered_cancels_a_held_nudge_once_the_drover_took_the_news() {
    let log = [ready("first", 1)];
    let (_state, space) = a_space_with(&log);
    let hc = FakeHc::default();
    hc.hold_sends.borrow_mut().push_back(10);
    let mut outbox = Outbox::default();
    nudged_at(&hc, &space, Some("t1"), &mut outbox, 5);

    let before = cancel_answered(&space, &mut outbox, &mut journal(&mut Vec::new()));
    taken::look(&space, &log, 6, 0).unwrap();
    let after = cancel_answered(&space, &mut outbox, &mut journal(&mut Vec::new()));

    assert_eq!((before, after), (false, true));
    assert!(!outbox.is_holding());
}

/// Records what `heelr run deliver` records for `run` in space `sp1`, at `at`.
fn say_ready(root: &Path, run: &str, at: u64) {
    let record = crate::run::Progress {
        run: run.to_string(),
        at,
        text: "ready".to_string(),
        done: Some(100),
        ready: true,
        starts: false,
        folder: None,
        tree: None,
        began: None,
    };
    Space::new(root, "sp1")
        .unwrap()
        .progress()
        .append(&record)
        .unwrap();
}

/// The kinds of news in the log of space `sp1` after a watcher follows `hc` to the end
/// of its events, with a clock that reads 5.
fn kinds_recorded(root: &Path, hc: &FakeHc) -> Vec<Kind> {
    let _ = watch(
        hc,
        root,
        None,
        Some("sp1"),
        || 5,
        &mut Vec::new(),
        false,
        |_| false,
    );
    let log = Space::new(root, "sp1").unwrap().news();
    let records = log.read::<News>().unwrap().records;
    records.into_iter().map(|news| news.kind).collect()
}

/// A space with a drover in `t1`, and a worker in `t2` that works, asks, works again,
/// runs `heelr run deliver`, and ends its turn. The record that `heelr run deliver` makes
/// is `say_ready`'s to write.
fn a_run_from_start_to_ready() -> FakeHc {
    FakeHc {
        own_address: Some("t8".to_string()),
        terminals: vec![terminal(
            "t8",
            &[(SPACE_LABEL, "sp1"), (ROLE_LABEL, Role::Watch.as_str())],
            None,
            0,
        )],
        events: vec![
            Event::Snapshot(vec![drover("t1")]),
            Event::Created(worker("t2", "fix-anchors", None, 0)),
            status("t2", "idle"),
            status("t2", "working"),
            Event::Other,
            status("t2", "blocked"),
            status("t2", "working"),
            relabelled("t2", "fix-anchors", &[(PROGRESS_LABEL, "5")]),
            status("t2", "done"),
        ],
        ..FakeHc::default()
    }
}

/// Points space `sp1` at a demo, as `heelr demo` does.
fn in_a_demo(root: &Path) {
    in_a_demo_with(root, false);
}

/// Points space `sp1` at a demo whose agents are fake when `fake` says so.
fn in_a_demo_with(root: &Path, fake: bool) {
    let demo = crate::state::Demo {
        space: "sp1".to_string(),
        folder: root.join("demo"),
        at: 1,
        fake,
    };
    let pointer = Space::own(root, "sp1").unwrap().demo_pointer();
    crate::state::write_whole(&pointer, &serde_json::to_string(&demo).unwrap()).unwrap();
}

/// Has the page of space `sp1` copied to `to`, without making the first copy.
fn copy_the_report_to(space: &Space, to: &Path) {
    space
        .report_file()
        .append(&publish_file::Setting {
            at: 1,
            path: Some(to.to_path_buf()),
        })
        .unwrap();
}

/// A clock that gives each of `times` in turn, one for each event. The watcher reads the
/// clock once before its first event, for the line it starts with, and that reading is the
/// first of `times` too.
fn clock(times: &[u64]) -> impl Fn() -> u64 + use<> {
    let times = times.to_vec();
    let calls = std::cell::Cell::new(0_usize);
    move || {
        let earlier = calls.replace(calls.get() + 1);
        times[earlier.saturating_sub(1)]
    }
}

#[test]
fn settle_held_records_a_held_nudge_by_when_it_was_asked_for_once_hc_typed_it() {
    let (_state, space) = a_space_with(&[ready("first", 1)]);
    let hc = FakeHc::default();
    // Held at the send's own look, then typed.
    hc.hold_sends.borrow_mut().push_back(1);
    let mut outbox = Outbox::default();
    let (_, before) = nudged_at(&hc, &space, Some("t1"), &mut outbox, 2);
    let mut waits = before;

    let ended = settle_held(
        &space,
        &mut outbox,
        &mut waits,
        &mut publish_artifact::Asker::default(),
        Duration::ZERO,
        5,
        &mut journal(&mut Vec::new()),
    );

    assert!(ended);
    assert_eq!((before, waits), (Waits::Owed, Waits::Nudged));
    assert_eq!(taken::last_nudge(&space).map(|nudged| nudged.at), Some(2));
}

#[test]
fn settle_held_types_no_second_nudge_for_news_that_came_after_a_wait_took_news() {
    let log = [ready("first", 1), ready("second", 4)];
    let (_state, space) = a_space_with(&log[..1]);
    let hc = FakeHc::default();
    hc.hold_sends.borrow_mut().push_back(1);
    let mut outbox = Outbox::default();
    let (_, mut waits) = nudged_at(&hc, &space, Some("t1"), &mut outbox, 2);
    taken::look(&space, &log[..1], 3, 0).unwrap();
    space.news().append(&log[1]).unwrap();

    settle_held(
        &space,
        &mut outbox,
        &mut waits,
        &mut publish_artifact::Asker::default(),
        Duration::ZERO,
        5,
        &mut journal(&mut Vec::new()),
    );
    let (_, after) = nudged_at(&hc, &space, Some("t1"), &mut outbox, 6);

    assert_eq!(taken::last_nudge(&space).map(|nudged| nudged.at), Some(2));
    assert_eq!(after, Waits::Nudged);
    assert_eq!(hc.sent.borrow().len(), 1, "{:?}", hc.sent.borrow());
}

#[test]
fn settle_held_records_no_nudge_hc_failed_to_send() {
    let (_state, space) = a_space_with(&[ready("first", 1)]);
    let hc = FakeHc::default();
    hc.hold_sends.borrow_mut().push_back(1);
    let mut outbox = Outbox::default();
    let (_, mut waits) = nudged_at(&hc, &space, Some("t1"), &mut outbox, 2);
    hc.refuse_send.set(true);

    let ended = settle_held(
        &space,
        &mut outbox,
        &mut waits,
        &mut publish_artifact::Asker::default(),
        Duration::ZERO,
        5,
        &mut journal(&mut Vec::new()),
    );

    assert!(ended);
    assert_eq!(waits, Waits::Owed);
    assert_eq!(taken::last_nudge(&space), None);
}
