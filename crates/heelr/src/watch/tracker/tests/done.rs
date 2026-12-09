//! A worker whose terminal ends after `heelr run done` recorded that its run is over.

use super::*;

#[test]
fn a_working_worker_whose_program_ends_after_its_run_is_done_makes_no_news() {
    let mut tracker = working();

    let made = tracker.hear_after_done(finished("t2", None), 6, 5);

    assert_eq!(made, []);
}

#[test]
fn a_worker_whose_terminal_is_removed_after_its_run_is_done_makes_no_news() {
    let mut tracker = working();

    let made = tracker.hear_after_done(removed("t2"), 6, 5);

    assert_eq!(made, []);
}

#[test]
fn a_worker_whose_end_was_among_dropped_events_after_its_run_is_done_makes_no_news() {
    let mut tracker = working();

    let made = tracker.hear_after_done(Event::Snapshot(Vec::new()), 6, 5);

    assert_eq!(made, []);
}

#[test]
fn a_tracker_that_starts_again_makes_no_news_of_a_finished_worker_whose_run_is_done() {
    let mut tracker = Tracker::new(&[news(Kind::TurnEnded, None)]);
    let ended = finished_terminal(worker("t2", "fix-anchors", None, 1), None);

    let made = tracker.hear_after_done(Event::Snapshot(vec![ended]), 6, 5);

    assert_eq!(made, []);
}

#[test]
fn a_tracker_that_starts_again_after_done_news_makes_none_of_a_finished_worker() {
    let mut tracker = Tracker::new(&[news(Kind::Done, None)]);
    let ended = finished_terminal(worker("t2", "fix-anchors", None, 1), None);

    // The log the tracker started from says the run is done, so it asks nothing more.
    let made = tracker.hear(Event::Snapshot(vec![ended]), 6);

    assert_eq!(made, []);
}

#[test]
fn a_review_that_ends_after_its_run_is_done_makes_no_news() {
    let mut tracker = working();
    let mut started = news(Kind::Ready, None);
    tracker.reviewing(&mut started);
    tracker.hear_after_done(finished("t2", None), 6, 5);

    let made = tracker.reviewed(
        "fix-anchors",
        Kind::Ready,
        "nothing to fix".to_string(),
        7,
        &mut nothing_done(),
    );

    assert_eq!(made, None);
}

#[test]
fn a_worker_whose_program_ends_with_no_done_news_still_failed() {
    let mut tracker = working();

    let made = tracker.hear(finished("t2", None), 6);

    assert_eq!(made, [failed(6, "exited")]);
}

#[test]
fn a_worker_that_ended_its_turn_after_approval_makes_no_news_when_run_done_removes_it() {
    let mut tracker = ready();
    tracker.decided("fix-anchors", Kind::Approved, "approved".to_string(), 5);
    tracker.hear(status("t2", "working"), 6);
    tracker.hear(status("t2", "done"), 7);

    let made = tracker.hear_after_done(removed("t2"), 9, 8);

    assert_eq!(made, []);
}

#[test]
fn a_review_that_ends_after_its_delivered_run_is_done_makes_no_news() {
    let mut tracker = ready();
    let mut started = news(Kind::Ready, None);
    tracker.reviewing(&mut started);
    tracker.hear_after_done(finished("t2", None), 7, 6);

    let made = tracker.reviewed(
        "fix-anchors",
        Kind::Ready,
        "nothing to fix".to_string(),
        8,
        &mut nothing_done(),
    );

    assert_eq!(made, None);
}

#[test]
fn a_review_that_ends_after_a_snapshot_finds_its_delivered_run_done_makes_no_news() {
    let mut tracker = ready();
    let mut started = news(Kind::Ready, None);
    tracker.reviewing(&mut started);
    let ended = finished_terminal(worker("t2", "fix-anchors", None, 1), None);
    tracker.hear_after_done(Event::Snapshot(vec![ended]), 7, 6);

    let made = tracker.reviewed(
        "fix-anchors",
        Kind::Ready,
        "nothing to fix".to_string(),
        8,
        &mut nothing_done(),
    );

    assert_eq!(made, None);
}

#[test]
fn a_review_that_ends_after_run_done_ends_a_stopped_worker_makes_no_news() {
    let mut tracker = ready();
    let mut started = news(Kind::Ready, None);
    tracker.reviewing(&mut started);
    // The worker stopped while its run was under review, which is no news.
    tracker.hear(finished("t2", Some(0)), 6);
    // `heelr run done` then finds no live terminal, so no event follows it.
    let mut done = Space {
        ready_at: None,
        unchanged: None,
        done_at: Some(7),
        cleaned: false,
    };

    let made = tracker.reviewed(
        "fix-anchors",
        Kind::Ready,
        "nothing to fix".to_string(),
        8,
        &mut done,
    );
    let again = tracker.reviewed(
        "fix-anchors",
        Kind::ReviewStopped,
        "stopped".to_string(),
        9,
        &mut nothing_done(),
    );

    assert_eq!(made, None);
    assert_eq!(again, None, "the run's last news here is done");
}
