//! A snapshot: what the tracker makes of terminals it first sees, or sees again after a gap.

use super::*;

#[test]
fn a_snapshot_reports_a_worker_that_finished_before_the_watcher_started() {
    let mut tracker = Tracker::default();

    let made = tracker.hear(
        Event::Snapshot(vec![
            worker("t2", "fix-anchors", Some("idle"), 4),
            worker("t3", "new-run", Some("idle"), 0),
            worker("t4", "busy-run", Some("working"), 2),
        ]),
        5,
    );

    assert_eq!(made, [news(Kind::TurnEnded, None)]);
}

#[test]
fn a_snapshot_does_not_repeat_the_news_already_in_the_log() {
    let mut tracker = Tracker::new(&[
        news(Kind::NeedsYou, Some("question")),
        news(Kind::Ready, None),
    ]);

    let made = tracker.hear(
        Event::Snapshot(vec![worker("t2", "fix-anchors", Some("done"), 4)]),
        9,
    );

    assert_eq!(made, []);
}

#[test]
fn a_snapshot_reports_what_changed_since_the_log_was_written() {
    let mut tracker = Tracker::new(&[news(Kind::Ready, None)]);

    let made = tracker.hear(
        Event::Snapshot(vec![worker("t2", "fix-anchors", Some("blocked"), 4)]),
        5,
    );

    assert_eq!(made, [news(Kind::NeedsYou, None)]);
}

#[test]
fn a_new_worker_does_not_take_the_last_news_of_a_run_with_its_name() {
    let mut tracker = Tracker::new(&[news(Kind::Ready, None)]);
    tracker.hear(Event::Created(worker("t2", "fix-anchors", None, 0)), 1);

    let made = kinds(&mut tracker, &["idle", "working", "done"]);

    assert_eq!(made, [Kind::TurnEnded]);
}

#[test]
fn a_later_snapshot_keeps_what_the_tracker_knows_and_drops_what_is_gone() {
    let mut tracker = working();
    tracker.hear(Event::Created(worker("t3", "gone-run", None, 0)), 1);
    tracker.hear(status("t3", "working"), 2);

    let from_snapshot = tracker.hear(
        Event::Snapshot(vec![worker("t2", "fix-anchors", None, 0)]),
        4,
    );
    let kept = kinds(&mut tracker, &["idle"]);
    let dropped = tracker.hear(status("t3", "done"), 5);

    assert_eq!(
        from_snapshot,
        [News {
            at: 4,
            kind: Kind::Failed,
            run: "gone-run".to_string(),
            address: "t3".to_string(),
            detail: Some("its terminal is gone".to_string()),
        }]
    );
    assert_eq!(
        kept,
        [Kind::TurnEnded],
        "t2 was working before the snapshot"
    );
    assert_eq!(dropped, []);
}

#[test]
fn a_later_snapshot_makes_no_news_of_a_ready_worker_that_is_gone() {
    let mut tracker = ready();

    let from_snapshot = tracker.hear(Event::Snapshot(vec![]), 5);

    assert_eq!(from_snapshot, []);
}

#[test]
fn a_finished_drover_in_a_snapshot_is_not_the_drover() {
    let mut tracker = Tracker::default();

    tracker.hear(
        Event::Snapshot(vec![finished_terminal(drover("t1"), Some(0))]),
        1,
    );

    assert_eq!(tracker.drover(), None);
}

#[test]
fn a_live_drover_beside_a_finished_one_is_the_drover() {
    let mut tracker = Tracker::default();

    tracker.hear(
        Event::Snapshot(vec![drover("t9"), finished_terminal(drover("t1"), Some(0))]),
        1,
    );

    assert_eq!(tracker.drover(), Some("t9"));
}

#[test]
fn a_snapshot_reports_a_worker_that_ended_unready_while_nothing_watched_once() {
    let mut tracker = Tracker::default();
    let ended = finished_terminal(worker("t2", "fix-anchors", None, 1), Some(3));

    let first = tracker.hear(Event::Snapshot(vec![ended.clone()]), 5);
    let second = tracker.hear(Event::Snapshot(vec![ended]), 6);
    let status_after = tracker.hear(status("t2", "working"), 7);

    assert_eq!(first, [failed(5, "exited with code 3")]);
    assert_eq!(second, []);
    assert_eq!(status_after, [], "a finished terminal isn't followed");
}

#[test]
fn a_snapshot_makes_no_news_of_a_finished_worker_that_run_done_labelled() {
    let mut tracker = Tracker::default();
    let mut ended = finished_terminal(worker("t2", "fix-anchors", None, 1), Some(129));
    ended.labels.insert(DONE_LABEL.to_string(), "4".to_string());

    let made = tracker.hear(Event::Snapshot(vec![ended]), 5);

    assert_eq!(made, []);
}

#[test]
fn a_snapshot_reports_how_a_followed_worker_ended_while_events_were_dropped() {
    let mut tracker = working();

    let made = tracker.hear(
        Event::Snapshot(vec![finished_terminal(
            worker("t2", "fix-anchors", None, 1),
            None,
        )]),
        5,
    );

    assert_eq!(made, [failed(5, "exited")]);
}

#[test]
fn a_snapshot_makes_no_news_of_a_finished_worker_the_log_says_was_ready() {
    let mut tracker = Tracker::new(&[news(Kind::Ready, None)]);

    let made = tracker.hear(
        Event::Snapshot(vec![finished_terminal(
            worker("t2", "fix-anchors", None, 1),
            Some(0),
        )]),
        5,
    );

    assert_eq!(made, []);
}

#[test]
fn a_finished_terminal_says_nothing_of_a_run_that_a_live_one_took_over() {
    let mut tracker = Tracker::default();

    let made = tracker.hear(
        Event::Snapshot(vec![
            finished_terminal(worker("t2", "fix-anchors", None, 1), Some(1)),
            worker("t5", "fix-anchors", Some("working"), 0),
        ]),
        5,
    );

    assert_eq!(made, []);
}

#[test]
fn a_snapshot_reports_a_finished_worker_that_ran_run_ready_as_ready_once() {
    let mut tracker = Tracker::new(&[News {
        at: 3,
        ..news(Kind::WorkingAgain, None)
    }]);
    let ended = finished_terminal(worker("t2", "fix-anchors", None, 1), Some(0));

    let first = tracker.hear_after_ready(Event::Snapshot(vec![ended.clone()]), 5, 3);
    let second = tracker.hear_after_ready(Event::Snapshot(vec![ended]), 6, 3);

    assert_eq!(first, [news(Kind::Ready, None)]);
    assert_eq!(second, []);
}

#[test]
fn a_snapshot_reports_a_finished_worker_that_worked_on_after_run_ready_as_failed() {
    let mut tracker = Tracker::new(&[News {
        at: 4,
        ..news(Kind::WorkingAgain, None)
    }]);
    let ended = finished_terminal(worker("t2", "fix-anchors", None, 1), Some(0));

    let made = tracker.hear_after_ready(Event::Snapshot(vec![ended]), 5, 3);

    assert_eq!(made, [failed(5, "exited with code 0")]);
}

#[test]
fn a_followed_worker_that_ran_run_ready_and_ended_while_events_were_dropped_is_ready() {
    let mut tracker = working();
    let ended = finished_terminal(worker("t2", "fix-anchors", None, 1), Some(0));

    let made = tracker.hear_after_ready(Event::Snapshot(vec![ended]), 5, 4);

    assert_eq!(made, [news(Kind::Ready, None)]);
}

#[test]
fn a_finished_terminal_labelled_into_the_space_is_not_the_drover() {
    let mut tracker = Tracker::default();
    tracker.hear(Event::Snapshot(vec![drover("t1")]), 1);

    let made = tracker.hear(Event::Created(finished_terminal(drover("t9"), Some(0))), 2);

    assert_eq!(made, []);
    assert_eq!(tracker.drover(), Some("t1"));
}

#[test]
fn a_finished_worker_labelled_into_the_space_is_not_followed() {
    let mut tracker = Tracker::default();
    let ended = finished_terminal(worker("t2", "fix-anchors", None, 1), Some(1));

    let made = tracker.hear(Event::Created(ended), 2);
    let after = tracker.hear(removed("t2"), 3);

    assert_eq!(made, []);
    assert_eq!(after, [], "a followed worker's removal would be news");
}

#[test]
fn a_finished_terminal_is_no_news_of_a_delivery_that_the_log_already_says_is_ready() {
    let mut tracker = Tracker::new(&[news(Kind::Ready, None)]);
    let ended = finished_terminal(worker("t2", "fix-anchors", Some("done"), 1), Some(0));

    let told = tracker.hear_after_delivery(Event::Snapshot(vec![ended]), 6, 5, true);

    assert_eq!(told, []);
}

#[test]
fn a_snapshot_makes_no_news_of_an_unseen_delivery_of_a_run_that_is_live_or_done() {
    let mut live = Tracker::new(&[news(Kind::ReviewStopped, None)]);
    let mut over = Tracker::new(&[news(Kind::ReviewStopped, None)]);
    let mut done = Space {
        ready_at: Some(6),
        done_at: Some(7),
        ..nothing_done()
    };

    let working = Event::Snapshot(vec![worker("t5", "fix-anchors", Some("working"), 0)]);
    let live = live.hear_after_delivery(working, 8, 6, true);
    let over = over.apply(Event::Snapshot(Vec::new()), 8, &mut done);

    assert_eq!(live, []);
    assert_eq!(over, []);
}

#[test]
fn a_snapshot_tells_once_of_a_delivery_that_its_finished_terminal_already_says() {
    let mut tracker = Tracker::new(&[news(Kind::WorkingAgain, None)]);
    let ended = finished_terminal(worker("t2", "fix-anchors", Some("done"), 1), Some(0));

    let told = tracker.hear_after_delivery(Event::Snapshot(vec![ended]), 8, 6, true);

    assert_eq!(told.len(), 1, "{told:?}");
}
