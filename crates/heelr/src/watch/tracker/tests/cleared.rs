//! A status that's cleared, which is a failure only when nothing follows it.

use super::*;

fn cleared(address: &str) -> Event {
    Event::Status {
        address: address.to_string(),
        status: None,
    }
}

#[test]
fn a_worker_whose_agent_left_for_the_shell_failed_at_the_second_heartbeat() {
    let mut tracker = working();

    let when_cleared = tracker.hear(cleared("t2"), 6);
    let at_one_heartbeat = tracker.hear(Event::Heartbeat, 7);
    let at_two = tracker.hear(Event::Heartbeat, 8);
    let after_that = tracker.hear(Event::Heartbeat, 9);

    assert_eq!(when_cleared, []);
    assert_eq!(
        at_one_heartbeat,
        [],
        "a heartbeat can come between a cleared status and the end it announces"
    );
    assert_eq!(at_two, [failed(8, "its agent stopped reporting")]);
    assert_eq!(after_that, []);
}

#[test]
fn a_cleared_status_before_a_terminal_ends_makes_one_piece_of_news_with_the_exit_code() {
    let mut tracker = working();

    let when_cleared = tracker.hear(cleared("t2"), 6);
    let at_a_heartbeat = tracker.hear(Event::Heartbeat, 7);
    let when_finished = tracker.hear(finished("t2", Some(1)), 8);

    assert_eq!(when_cleared, []);
    assert_eq!(at_a_heartbeat, []);
    assert_eq!(when_finished, [failed(8, "exited with code 1")]);
}

#[test]
fn a_cleared_status_that_a_new_status_follows_is_no_failure() {
    let mut tracker = working();
    tracker.hear(cleared("t2"), 6);

    let made = tracker.hear(status("t2", "working"), 7);
    let later = [
        tracker.hear(Event::Heartbeat, 8),
        tracker.hear(Event::Heartbeat, 9),
    ];

    assert_eq!(made, []);
    assert_eq!(later, [vec![], vec![]]);
}

#[test]
fn other_events_do_not_settle_a_cleared_status() {
    let mut tracker = working();
    tracker.hear(Event::Created(drover("t1")), 1);
    tracker.hear(Event::Created(worker("t3", "add-tests", None, 0)), 1);
    tracker.hear(cleared("t2"), 6);

    let made = [
        tracker.hear(status("t3", "working"), 7),
        tracker.hear(relabelled("t3", "add-tests", &[("herdr.seen", "3")]), 7),
        tracker.hear(Event::Other, 7),
        tracker.hear(finished("t1", Some(0)), 7),
        tracker.hear(Event::Heartbeat, 7),
    ];
    let when_finished = tracker.hear(finished("t2", Some(3)), 8);

    let drover_ended = News::drover_ended(7, "t1", "exited with code 0".to_string());
    assert_eq!(made, [vec![], vec![], vec![], vec![drover_ended], vec![]]);
    assert_eq!(when_finished, [failed(8, "exited with code 3")]);
}

#[test]
fn a_blocked_worker_whose_agent_left_for_the_shell_failed() {
    let mut tracker = working();
    tracker.hear(status("t2", "blocked"), 2);
    tracker.hear(cleared("t2"), 6);
    tracker.hear(Event::Heartbeat, 7);

    let made = tracker.hear(Event::Heartbeat, 8);

    assert_eq!(made, [failed(8, "its agent stopped reporting")]);
}

#[test]
fn a_worker_whose_turn_ended_makes_no_news_when_its_status_is_cleared() {
    let mut tracker = working();
    tracker.hear(status("t2", "done"), 2);
    tracker.hear(cleared("t2"), 6);
    tracker.hear(Event::Heartbeat, 7);

    let made = tracker.hear(Event::Heartbeat, 8);

    assert_eq!(made, []);
}

#[test]
fn a_worker_that_failed_by_leaving_makes_no_more_news_when_its_terminal_ends() {
    let mut tracker = working();
    tracker.hear(cleared("t2"), 6);
    tracker.hear(Event::Heartbeat, 7);
    tracker.hear(Event::Heartbeat, 8);

    let when_finished = tracker.hear(finished("t2", Some(0)), 9);

    assert_eq!(when_finished, []);
}

#[test]
fn a_snapshot_that_shows_the_worker_reporting_again_explains_a_cleared_status() {
    let mut tracker = working();
    tracker.hear(cleared("t2"), 6);

    let from_snapshot = tracker.hear(
        Event::Snapshot(vec![worker("t2", "fix-anchors", Some("working"), 1)]),
        7,
    );
    let later = [
        tracker.hear(Event::Heartbeat, 8),
        tracker.hear(Event::Heartbeat, 9),
    ];

    assert_eq!(from_snapshot, []);
    assert_eq!(later, [vec![], vec![]]);
}

#[test]
fn a_snapshot_that_shows_how_the_worker_ended_explains_a_cleared_status() {
    let mut tracker = working();
    tracker.hear(cleared("t2"), 6);

    let made = tracker.hear(
        Event::Snapshot(vec![finished_terminal(
            worker("t2", "fix-anchors", None, 1),
            Some(3),
        )]),
        7,
    );

    assert_eq!(made, [failed(7, "exited with code 3")]);
}

#[test]
fn a_snapshot_keeps_the_heartbeats_a_cleared_status_already_waited() {
    let mut tracker = working();
    tracker.hear(cleared("t2"), 6);
    tracker.hear(Event::Heartbeat, 7);
    tracker.hear(
        Event::Snapshot(vec![worker("t2", "fix-anchors", None, 1)]),
        8,
    );

    let made = tracker.hear(Event::Heartbeat, 9);

    assert_eq!(made, [failed(9, "its agent stopped reporting")]);
}

#[test]
fn a_snapshot_of_a_busy_worker_that_reports_nothing_fails_it_at_the_second_heartbeat() {
    let mut tracker = Tracker::new(&[news(Kind::WorkingAgain, None)]);

    let from_snapshot = tracker.hear(
        Event::Snapshot(vec![worker("t2", "fix-anchors", None, 1)]),
        6,
    );
    let at_one_heartbeat = tracker.hear(Event::Heartbeat, 7);
    let at_two = tracker.hear(Event::Heartbeat, 8);

    assert_eq!(from_snapshot, []);
    assert_eq!(at_one_heartbeat, []);
    assert_eq!(at_two, [failed(8, "its agent stopped reporting")]);
}

#[test]
fn a_snapshot_of_a_new_worker_that_reports_nothing_yet_is_no_failure() {
    let mut tracker = Tracker::default();
    tracker.hear(
        Event::Snapshot(vec![worker("t2", "fix-anchors", None, 0)]),
        6,
    );
    tracker.hear(Event::Heartbeat, 7);

    let made = tracker.hear(Event::Heartbeat, 8);

    assert_eq!(made, []);
}
