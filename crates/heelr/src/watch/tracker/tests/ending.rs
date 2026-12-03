//! A worker whose program ends, or whose terminal is removed or leaves the space.

use super::*;

#[test]
fn a_worker_whose_program_ends_while_working_failed() {
    let finished = |exit_code, reason: Option<&str>| Event::Finished {
        address: "t2".to_string(),
        exit_code,
        reason: reason.map(str::to_string),
    };

    let exited = working().hear(finished(Some(3), Some("exited")), 5);
    let killed = working().hear(finished(None, Some("killed")), 5);
    let unexplained = working().hear(finished(None, None), 5);

    assert_eq!(exited, [news(Kind::Failed, Some("exited with code 3"))]);
    assert_eq!(killed, [news(Kind::Failed, Some("killed"))]);
    assert_eq!(unexplained, [news(Kind::Failed, Some("ended"))]);
}

#[test]
fn a_worker_closed_after_it_was_ready_or_failed_makes_no_news() {
    let finished = || Event::Finished {
        address: "t2".to_string(),
        exit_code: Some(0),
        reason: Some("exited".to_string()),
    };
    let mut failed = working();
    failed.hear(status("t2", "error"), 4);

    let after_ready = ready().hear(finished(), 5);
    let after_failed = failed.hear(finished(), 5);

    assert_eq!(after_ready, []);
    assert_eq!(after_failed, []);
}

#[test]
fn a_worker_whose_program_ends_after_its_turn_ended_without_run_deliver_failed() {
    let mut tracker = working();
    tracker.hear(status("t2", "done"), 4);

    let made = tracker.hear(finished("t2", Some(0)), 5);

    assert_eq!(made, [failed(5, "exited with code 0")]);
}

#[test]
fn a_tracker_that_starts_again_reports_a_worker_that_ended_after_its_turn_ended() {
    let mut tracker = Tracker::new(&[news(Kind::TurnEnded, None)]);
    let ended = finished_terminal(worker("t2", "fix-anchors", None, 1), Some(0));

    let made = tracker.hear(Event::Snapshot(vec![ended]), 6);

    assert_eq!(made, [failed(6, "exited with code 0")]);
}

#[test]
fn a_finished_worker_is_forgotten() {
    let mut tracker = working();
    tracker.hear(
        Event::Finished {
            address: "t2".to_string(),
            exit_code: Some(1),
            reason: None,
        },
        4,
    );

    let made = kinds(&mut tracker, &["working", "done"]);

    assert_eq!(made, []);
}

#[test]
fn a_removed_worker_is_forgotten() {
    let mut tracker = working();
    tracker.hear(removed("t2"), 4);

    let made = kinds(&mut tracker, &["done"]);

    assert_eq!(made, []);
}

#[test]
fn a_worker_removed_while_working_failed() {
    let mut tracker = working();

    let made = tracker.hear(removed("t2"), 5);

    assert_eq!(made, [failed(5, "its terminal is gone")]);
}

#[test]
fn a_worker_removed_after_it_finished_makes_no_more_news() {
    let mut tracker = working();
    tracker.hear(finished("t2", Some(1)), 4);

    let made = tracker.hear(removed("t2"), 5);

    assert_eq!(made, []);
}

#[test]
fn a_worker_that_left_the_space_is_forgotten_without_news() {
    let mut tracker = working();

    let left = tracker.hear(
        Event::Left {
            address: "t2".to_string(),
        },
        5,
    );
    let after = kinds(&mut tracker, &["done"]);

    assert_eq!(left, []);
    assert_eq!(after, []);
}
