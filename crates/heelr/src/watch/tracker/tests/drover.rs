//! Which terminal is the space's drover, and when a new one has its task.

use super::*;

#[test]
fn a_drover_whose_terminal_is_removed_or_leaves_is_not_the_drover() {
    let mut removed_from = Tracker::default();
    removed_from.hear(Event::Snapshot(vec![drover("t1")]), 1);
    let mut left = Tracker::default();
    left.hear(Event::Snapshot(vec![drover("t1")]), 1);

    removed_from.hear(removed("t1"), 2);
    left.hear(
        Event::Left {
            address: "t1".to_string(),
        },
        2,
    );

    assert_eq!(removed_from.drover(), None);
    assert_eq!(left.drover(), None);
}

#[test]
fn take_new_drover_says_once_that_the_space_has_another_drover() {
    let mut tracker = Tracker::default();

    tracker.hear(Event::Snapshot(vec![drover("t1")]), 1);
    let first = [tracker.take_new_drover(), tracker.take_new_drover()];
    tracker.hear(Event::Snapshot(vec![drover("t1")]), 2);
    let same_again = tracker.take_new_drover();
    tracker.hear(finished("t1", Some(0)), 3);
    tracker.hear(Event::Created(drover("t9")), 4);
    let another = tracker.take_new_drover();

    assert_eq!(first, [true, false]);
    assert!(!same_again);
    assert!(another);
}

#[test]
fn settled_drover_waits_until_a_new_drover_has_its_task() {
    let mut tracker = Tracker::default();

    tracker.hear(Event::Created(new_drover("t1")), 1);
    let started = tracker.settled_drover().map(str::to_string);
    tracker.hear(status("t1", "idle"), 2);
    let idle = tracker.settled_drover().map(str::to_string);
    tracker.hear(status("t1", "blocked"), 3);
    let blocked = tracker.settled_drover().map(str::to_string);
    tracker.hear(status("t1", "working"), 4);
    let working = tracker.settled_drover().map(str::to_string);
    tracker.hear(status("t1", "blocked"), 5);

    assert_eq!([started, idle, blocked], [None, None, None]);
    assert_eq!(working.as_deref(), Some("t1"));
    assert_eq!(
        tracker.settled_drover(),
        Some("t1"),
        "it still has its task"
    );
}

#[test]
fn settled_drover_takes_one_that_has_ended_a_turn() {
    let mut tracker = Tracker::default();

    tracker.hear(Event::Snapshot(vec![drover("t1")]), 1);

    assert_eq!(tracker.settled_drover(), Some("t1"));
}

#[test]
fn settled_drover_does_not_take_the_last_drovers_word_for_a_new_one() {
    let mut tracker = Tracker::default();
    tracker.hear(Event::Snapshot(vec![drover("t1")]), 1);
    tracker.hear(finished("t1", Some(0)), 2);

    tracker.hear(Event::Created(new_drover("t9")), 3);

    assert_eq!(tracker.drover(), Some("t9"));
    assert_eq!(tracker.settled_drover(), None);
}

#[test]
fn the_tracker_follows_the_drover_as_it_starts_and_ends() {
    let mut tracker = Tracker::default();

    tracker.hear(Event::Snapshot(vec![drover("t1")]), 1);
    let from_snapshot = tracker.drover().map(str::to_string);
    tracker.hear(
        Event::Finished {
            address: "t1".to_string(),
            exit_code: Some(0),
            reason: None,
        },
        2,
    );
    let after_it_ended = tracker.drover().map(str::to_string);
    tracker.hear(Event::Created(drover("t9")), 3);
    let after_a_restart = tracker.drover().map(str::to_string);
    tracker.hear(Event::Snapshot(vec![]), 4);
    let after_an_empty_snapshot = tracker.drover().map(str::to_string);

    assert_eq!(from_snapshot.as_deref(), Some("t1"));
    assert_eq!(after_it_ended, None);
    assert_eq!(after_a_restart.as_deref(), Some("t9"));
    assert_eq!(after_an_empty_snapshot, None);
}

#[test]
fn a_drover_whose_program_ends_is_news_with_how_it_ended() {
    let mut tracker = Tracker::default();
    tracker.hear(Event::Snapshot(vec![drover("t1")]), 1);

    let made = tracker.hear(finished("t1", Some(0)), 2);

    assert_eq!(
        made,
        [News::drover_ended(
            2,
            "t1",
            "exited with code 0".to_string()
        )]
    );
}

#[test]
fn a_drover_whose_terminal_is_removed_is_news_once() {
    let mut tracker = Tracker::default();
    tracker.hear(Event::Snapshot(vec![drover("t1")]), 1);
    let mut ended = Tracker::default();
    ended.hear(Event::Snapshot(vec![drover("t1")]), 1);
    ended.hear(finished("t1", None), 2);

    let made = tracker.hear(removed("t1"), 2);
    let after_its_end = ended.hear(removed("t1"), 3);

    assert_eq!(
        made,
        [News::drover_ended(
            2,
            "t1",
            "its terminal is gone".to_string()
        )]
    );
    assert_eq!(after_its_end, []);
}

#[test]
fn a_snapshot_without_the_live_drover_is_news_of_its_end() {
    let mut missing = Tracker::default();
    missing.hear(Event::Snapshot(vec![drover("t1")]), 1);
    let mut listed_as_ended = Tracker::default();
    listed_as_ended.hear(Event::Snapshot(vec![drover("t1")]), 1);
    let mut replaced = Tracker::default();
    replaced.hear(Event::Snapshot(vec![drover("t1")]), 1);

    let gone = missing.hear(Event::Snapshot(vec![]), 2);
    let ended = listed_as_ended.hear(
        Event::Snapshot(vec![finished_terminal(drover("t1"), Some(1))]),
        2,
    );
    let by_another = replaced.hear(Event::Snapshot(vec![drover("t9")]), 2);
    let again = replaced.hear(Event::Snapshot(vec![drover("t9")]), 3);

    assert_eq!(
        gone,
        [News::drover_ended(
            2,
            "t1",
            "its terminal is gone".to_string()
        )]
    );
    assert_eq!(
        ended,
        [News::drover_ended(
            2,
            "t1",
            "exited with code 1".to_string()
        )]
    );
    assert_eq!(
        by_another,
        [News::drover_ended(
            2,
            "t1",
            "its terminal is gone".to_string()
        )]
    );
    assert_eq!(again, [], "the drover it has is live");
}

#[test]
fn a_drover_that_leaves_the_space_or_its_role_is_no_news() {
    let mut left = Tracker::default();
    left.hear(Event::Snapshot(vec![drover("t1")]), 1);
    let mut relabelled = Tracker::default();
    relabelled.hear(Event::Snapshot(vec![drover("t1")]), 1);

    let made = [
        left.hear(
            Event::Left {
                address: "t1".to_string(),
            },
            2,
        ),
        relabelled.hear(labelled("t1", &[(crate::hc::SPACE_LABEL, "sp1")]), 2),
        left.hear(finished("t1", Some(0)), 3),
        relabelled.hear(finished("t1", Some(0)), 3),
    ];

    assert_eq!(made, [vec![], vec![], vec![], vec![]]);
}

#[test]
fn a_kept_drover_that_herdr_core_recovers_is_still_the_drover() {
    let mut tracker = Tracker::default();
    tracker.hear(Event::Snapshot(vec![drover("t1")]), 1);
    let kept = crate::hc::fake::recovering(drover("t1"), "server_stop");

    let made = tracker.hear(Event::Snapshot(vec![kept]), 2);

    assert_eq!(made, []);
    assert_eq!(tracker.drover(), Some("t1"));
}

#[test]
fn a_snapshot_that_lists_the_drover_live_without_its_role_is_no_news() {
    let mut tracker = Tracker::default();
    tracker.hear(Event::Snapshot(vec![drover("t1")]), 1);
    let mut unlabelled = drover("t1");
    unlabelled.labels.remove(crate::hc::ROLE_LABEL);

    let made = tracker.hear(Event::Snapshot(vec![unlabelled]), 2);

    assert_eq!(made, []);
    assert_eq!(tracker.drover(), None);
}

#[test]
fn a_snapshot_tells_once_of_a_drover_that_ended_before_the_watcher_started() {
    let mut tracker = Tracker::new(&[]);
    let ended = finished_terminal(drover("t1"), Some(1));

    let first = tracker.hear(Event::Snapshot(vec![ended.clone()]), 2);
    let again = tracker.hear(Event::Snapshot(vec![ended]), 3);

    assert_eq!(
        first,
        [News::drover_ended(
            2,
            "t1",
            "exited with code 1".to_string()
        )]
    );
    assert_eq!(again, []);
}

#[test]
fn a_snapshot_makes_no_news_of_a_drovers_end_the_log_holds() {
    let said = News::drover_ended(5, "t1", "exited with code 1".to_string());
    let mut tracker = Tracker::new(&[said]);
    let ended = Detail {
        created_ms: Some(4),
        ..finished_terminal(drover("t1"), Some(1))
    };

    let made = tracker.hear(Event::Snapshot(vec![ended]), 6);

    assert_eq!(made, []);
}

#[test]
fn a_snapshot_tells_of_a_drover_that_ended_in_a_terminal_whose_address_an_earlier_one_had() {
    let said = News::drover_ended(5, "t1", "exited with code 1".to_string());
    let mut tracker = Tracker::new(&[said]);
    let ended = Detail {
        created_ms: Some(7),
        ..finished_terminal(drover("t1"), Some(0))
    };

    let made = tracker.hear(Event::Snapshot(vec![ended]), 9);

    assert_eq!(
        made,
        [News::drover_ended(
            9,
            "t1",
            "exited with code 0".to_string()
        )]
    );
}

#[test]
fn a_snapshot_makes_no_news_of_a_drover_that_heelr_down_ended() {
    let mut tracker = Tracker::new(&[]);
    let mut ended = finished_terminal(drover("t1"), None);
    ended
        .labels
        .insert(crate::hc::DONE_LABEL.to_string(), "5".to_string());

    let made = tracker.hear(Event::Snapshot(vec![ended]), 6);

    assert_eq!(made, []);
}
