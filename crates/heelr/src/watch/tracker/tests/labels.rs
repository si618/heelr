//! Labels that make a terminal a worker or the drover, or stop it being one.

use super::*;

#[test]
fn labels_that_give_a_terminal_the_drovers_role_make_it_the_drover() {
    let mut tracker = Tracker::default();
    tracker.hear(Event::Created(shell("t7")), 1);

    tracker.hear(labelled("t7", &[(ROLE_LABEL, Role::Drover.as_str())]), 2);
    let with_the_role = tracker.drover().map(str::to_string);
    tracker.hear(labelled("t7", &[]), 3);

    assert_eq!(with_the_role.as_deref(), Some("t7"));
    assert_eq!(tracker.drover(), None);
}

#[test]
fn labels_that_give_a_terminal_a_run_make_it_a_worker() {
    let mut tracker = Tracker::default();
    tracker.hear(Event::Created(shell("t2")), 1);

    tracker.hear(relabelled("t2", "fix-anchors", &[]), 2);
    let made = kinds(&mut tracker, &["working", "blocked"]);

    assert_eq!(made, [Kind::NeedsYou]);
}

#[test]
fn labels_that_take_a_terminals_run_away_stop_it_being_a_worker() {
    let mut tracker = working();

    tracker.hear(labelled("t2", &[(ROLE_LABEL, "worker")]), 4);
    let made = kinds(&mut tracker, &["blocked"]);

    assert_eq!(made, []);
}

#[test]
fn labels_that_keep_a_workers_run_keep_what_the_tracker_knows_of_it() {
    let mut tracker = working();
    tracker.hear(status("t2", "blocked"), 4);

    tracker.hear(relabelled("t2", "fix-anchors", &[("herdr.seen", "3")]), 5);
    let made = kinds(&mut tracker, &["working"]);

    assert_eq!(
        made,
        [Kind::WorkingAgain],
        "t2 was blocked before its labels changed"
    );
}

#[test]
fn labels_other_than_progress_are_no_report_from_the_worker() {
    let mut tracker = working();
    tracker.hear(relabelled("t2", "fix-anchors", &[("herdr.seen", "3")]), 4);

    let made = tracker.hear_after_ready(status("t2", "done"), 5, 4);

    assert_eq!(made, [news(Kind::TurnEnded, None)]);
}

#[test]
fn a_finished_worker_labelled_done_is_not_followed_so_its_removal_is_no_news() {
    let mut tracker = Tracker::default();
    tracker.hear(Event::Snapshot(vec![drover("t1")]), 1);
    tracker.hear(relabelled("t2", "fix-anchors", &[(DONE_LABEL, "2")]), 2);

    // `hc` removes the finished terminal a day later, after `heelr clean` removed the news.
    let made = tracker.hear(removed("t2"), 3);

    assert_eq!(made, []);
}

#[test]
fn a_live_worker_labelled_done_is_no_longer_followed() {
    let mut tracker = working();

    tracker.hear(relabelled("t2", "fix-anchors", &[(DONE_LABEL, "4")]), 4);
    let made = tracker.hear(finished("t2", Some(129)), 5);

    assert_eq!(made, []);
}
