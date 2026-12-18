//! The watcher's tests. Each drives `watch` with the events a fake `hc` replays, and the
//! modules sort them by what the watcher does.

use super::*;
use crate::hc::fake::{FakeHc, reported, status};
use crate::hc::{PROGRESS_LABEL, ROLE_LABEL, RUN_LABEL, WATCHED_LABEL};
use crate::publish_artifact::fixture::publishing;
use crate::watch::fixture::*;

mod blocked_worker;
mod caught;
mod cleaning;
mod demo;
mod done;
mod held;
mod kept_lines;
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

/// The runs of `pending`, in order.
fn runs_of(pending: &VecDeque<News>) -> Vec<&str> {
    pending.iter().map(|news| news.run.as_str()).collect()
}

/// A space of its own.
fn a_space() -> (tempfile::TempDir, Space) {
    let state = tempfile::tempdir().unwrap();
    let space = Space::new(state.path(), "sp1").unwrap();
    (state, space)
}

#[test]
fn deliver_sends_the_oldest_message_first() {
    let (_state, space) = a_space();
    let hc = FakeHc::default();
    let mut pending = VecDeque::from([ready("first", 1), ready("second", 2)]);

    deliver(
        &hc,
        &space,
        Some("t1"),
        &mut Outbox::default(),
        &mut pending,
        5,
        &mut journal(&mut Vec::new()),
    );

    assert_eq!(
        *hc.sent.borrow(),
        [
            ("t1".to_string(), ready("first", 1).to_message()),
            ("t1".to_string(), ready("second", 2).to_message()),
        ]
    );
    assert!(pending.is_empty());
}

#[test]
fn deliver_records_the_last_news_the_drover_took() {
    let (_state, space) = a_space();
    let hc = FakeHc::default();
    let log = [ready("first", 1), ready("second", 2)];
    let mut pending = VecDeque::from([log[0].clone()]);

    deliver(
        &hc,
        &space,
        Some("t1"),
        &mut Outbox::default(),
        &mut pending,
        5,
        &mut journal(&mut Vec::new()),
    );

    let left = taken::not_taken(&space, &log, 9).unwrap();
    assert_eq!(runs_of(&left), ["second"]);
}

#[test]
fn deliver_keeps_what_hc_refuses_and_says_why() {
    let (_state, space) = a_space();
    let hc = FakeHc::default();
    hc.refuse_send.set(true);
    let log = [ready("before", 0), ready("first", 1), ready("second", 2)];
    taken::record(&space, &log[0], 0).unwrap();
    let mut pending = VecDeque::from([log[1].clone(), log[2].clone()]);

    let why = deliver(
        &hc,
        &space,
        Some("t1"),
        &mut Outbox::default(),
        &mut pending,
        5,
        &mut journal(&mut Vec::new()),
    );
    let refused = pending.clone();
    let not_taken = taken::not_taken(&space, &log, 0).unwrap();
    hc.refuse_send.set(false);
    let why_not_after = deliver(
        &hc,
        &space,
        Some("t1"),
        &mut Outbox::default(),
        &mut pending,
        6,
        &mut journal(&mut Vec::new()),
    );

    assert_eq!(runs_of(&refused), ["first", "second"]);
    assert_eq!(runs_of(&not_taken), ["first", "second"]);
    assert_eq!(
        why.as_deref(),
        Some("not sent to t1 yet: `hc send t1` failed: blocked")
    );
    assert_eq!(why_not_after, None);
    assert_eq!(hc.sent.borrow().len(), 2);
    assert!(pending.is_empty());
}

#[test]
fn deliver_waits_while_the_space_has_no_drover() {
    let (_state, space) = a_space();
    let hc = FakeHc::default();
    let mut pending = VecDeque::from([ready("first", 1)]);

    deliver(
        &hc,
        &space,
        None,
        &mut Outbox::default(),
        &mut pending,
        5,
        &mut journal(&mut Vec::new()),
    );

    assert!(hc.sent.borrow().is_empty());
    assert_eq!(runs_of(&pending), ["first"]);
}

/// Records what `heelr run deliver` records for `run` in space `sp1`, at `at`.
fn say_ready(root: &Path, run: &str, at: u64) {
    let record = crate::run::Progress {
        run: run.to_string(),
        at,
        text: "ready".to_string(),
        done: Some(100),
        ready: true,
        folder: None,
        tree: None,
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
fn settle_held_drops_the_claim_on_news_hc_failed_to_send() {
    let (_state, space) = a_space();
    let hc = FakeHc::default();
    let log = [ready("first", 1)];
    taken::not_taken(&space, &log, 0).unwrap();
    taken::claim(&space, &log, &log[0], 2).unwrap();
    // Held at the send's own look, then refused.
    hc.hold_sends.borrow_mut().push_back(1);
    hc.refuse_send.set(true);
    let mut outbox = Outbox::default();
    let went = outbox.send(&hc, "t1", &log[0].to_message(), Carried::News);
    let mut pending = VecDeque::from([log[0].clone()]);

    let ended = settle_held(
        &space,
        &mut outbox,
        &mut pending,
        &mut publish_artifact::Asker::default(),
        Duration::ZERO,
        5,
        &mut journal(&mut Vec::new()),
    );

    assert!(!went.unwrap());
    assert!(ended);
    let look = taken::look(&space, &log, 60_001, 60_000, true).unwrap();
    assert_eq!(look, Look::Took(log.to_vec()), "the claim was dropped");
}
