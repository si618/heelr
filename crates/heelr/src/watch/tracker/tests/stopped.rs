//! A turn that `heelr pause` ended, which is no news until the space resumes.

use super::*;

/// A paused space whose agents `heelr pause` stopped in their first turn.
fn paused() -> Space {
    Space {
        stopped: Some(1),
        ..nothing_done()
    }
}

/// A tracker whose worker `t2` was working when `heelr pause` ended its turn.
fn stopped() -> Tracker {
    let mut tracker = working();
    tracker.apply(status("t2", "idle"), 4, &mut paused());
    tracker
}

fn turn_ended(at: u64) -> News {
    News {
        at,
        ..news(Kind::TurnEnded, None)
    }
}

#[test]
fn a_turn_the_pause_ended_makes_no_news_while_the_space_is_paused() {
    let mut tracker = working();

    let when_idle = tracker.apply(status("t2", "idle"), 4, &mut paused());
    let later: Vec<News> = (5..9)
        .flat_map(|at| tracker.apply(Event::Heartbeat, at, &mut paused()))
        .collect();

    assert_eq!(when_idle, []);
    assert_eq!(later, []);
}

#[test]
fn a_turn_on_the_resume_line_that_ends_without_a_delivery_makes_news() {
    let mut tracker = stopped();

    let when_working = tracker.hear(status("t2", "working"), 5);
    let at_heartbeats = [
        tracker.hear(Event::Heartbeat, 6),
        tracker.hear(Event::Heartbeat, 7),
    ];
    let when_ended = tracker.hear(status("t2", "idle"), 8);

    assert_eq!(when_working, []);
    assert_eq!(at_heartbeats, [[], []]);
    assert_eq!(when_ended, [turn_ended(8)]);
}

#[test]
fn a_worker_that_starts_no_turn_after_the_resume_makes_news_at_the_second_heartbeat() {
    let mut tracker = stopped();
    // A heartbeat while the space is paused doesn't count.
    tracker.apply(Event::Heartbeat, 4, &mut paused());

    let at_one_heartbeat = tracker.hear(Event::Heartbeat, 5);
    let at_two = tracker.hear(Event::Heartbeat, 6);
    let after_that = tracker.hear(Event::Heartbeat, 7);

    assert_eq!(at_one_heartbeat, []);
    assert_eq!(at_two, [turn_ended(6)]);
    assert_eq!(after_that, []);
}

#[test]
fn a_stop_the_watcher_sees_only_after_the_resume_makes_news_that_the_next_turn_answers() {
    let mut tracker = working();

    let made = kinds(&mut tracker, &["idle", "working"]);

    assert_eq!(made, [Kind::TurnEnded, Kind::WorkingAgain]);
}

#[test]
fn a_delivery_just_before_the_pause_is_news_while_paused() {
    let mut tracker = working();
    tracker.hear(relabelled("t2", "fix-anchors", &[(PROGRESS_LABEL, "4")]), 4);
    let mut space = Space {
        ready_at: Some(4),
        ..paused()
    };

    let made = tracker.apply(status("t2", "idle"), 5, &mut space);

    assert_eq!(
        made,
        [News {
            at: 5,
            ..news(Kind::Ready, None)
        }]
    );
}

#[test]
fn a_question_a_worker_asks_while_paused_is_news() {
    let mut tracker = stopped();

    let made = tracker.apply(status("t2", "blocked"), 5, &mut paused());

    assert_eq!(made.len(), 1);
    assert_eq!(made[0].kind, Kind::NeedsYou);
}

#[test]
fn a_watcher_that_starts_while_paused_holds_the_stopped_turn_until_the_resume() {
    let mut tracker = Tracker::new(&[]);
    let listed = worker("t2", "fix-anchors", Some("idle"), 1);

    let when_listed = tracker.apply(Event::Snapshot(vec![listed]), 5, &mut paused());
    let after_resume = [
        tracker.hear(Event::Heartbeat, 6),
        tracker.hear(Event::Heartbeat, 7),
    ];

    assert_eq!(when_listed, []);
    assert_eq!(after_resume, [vec![], vec![turn_ended(7)]]);
}

#[test]
fn a_stopped_worker_whose_terminal_ends_failed_and_makes_no_more_news() {
    let mut tracker = stopped();

    let when_finished = tracker.apply(finished("t2", Some(1)), 5, &mut paused());
    let after_resume = [
        tracker.hear(Event::Heartbeat, 6),
        tracker.hear(Event::Heartbeat, 7),
    ];

    assert_eq!(when_finished, [failed(5, "exited with code 1")]);
    assert_eq!(after_resume, [[], []]);
}

#[test]
fn work_the_engineer_sent_waits_for_the_resume_when_the_pause_ended_its_turn() {
    let mut tracker = Tracker::new(&[news(Kind::Ready, None)]);
    let listed = worker("t2", "fix-anchors", Some("idle"), 3);
    let mut while_paused = Space {
        ready_at: Some(0),
        unchanged: Some(true),
        stopped: Some(3),
        ..paused()
    };
    tracker.apply(Event::Snapshot(vec![listed]), 5, &mut while_paused);

    let made = tracker.handed(
        "fix-anchors",
        "sent".to_string(),
        6,
        Some(Reach {
            address: "t2".to_string(),
            turn: 2,
        }),
        &mut while_paused,
    );

    let kinds: Vec<Kind> = made.iter().map(|news| news.kind).collect();
    assert_eq!(kinds, [Kind::WorkSent]);
}

#[test]
fn an_idle_status_that_repeats_while_paused_keeps_the_end_of_the_stopped_turn() {
    for (listed, turns) in [("idle", 1), ("done", 0)] {
        let mut tracker = Tracker::new(&[]);
        let listed = worker("t2", "fix-anchors", Some(listed), turns);
        tracker.apply(Event::Snapshot(vec![listed]), 5, &mut paused());

        let when_repeated = tracker.apply(status("t2", "idle"), 6, &mut paused());
        let after_resume = [
            tracker.hear(Event::Heartbeat, 7),
            tracker.hear(Event::Heartbeat, 8),
        ];

        assert_eq!(when_repeated, []);
        assert_eq!(after_resume, [vec![], vec![turn_ended(8)]]);
    }
}

#[test]
fn a_stop_that_repeats_after_the_resume_makes_news_only_at_the_second_heartbeat() {
    let listed = || worker("t2", "fix-anchors", Some("idle"), 1);
    let repeats = [
        status("t2", "idle"),
        status("t2", "done"),
        Event::Snapshot(vec![listed()]),
    ];
    for repeat in repeats {
        let mut tracker = Tracker::new(&[]);
        tracker.apply(Event::Snapshot(vec![listed()]), 5, &mut paused());

        let before_the_second = [
            tracker.hear(repeat.clone(), 6),
            tracker.hear(Event::Heartbeat, 7),
            tracker.hear(repeat.clone(), 8),
        ];
        let at_the_second = tracker.hear(Event::Heartbeat, 9);

        assert_eq!(before_the_second, [[], [], []], "{repeat:?}");
        assert_eq!(at_the_second, [turn_ended(9)], "{repeat:?}");
    }
}

#[test]
fn a_stopped_turns_end_is_dropped_when_a_snapshot_lists_its_terminal_on_another_run() {
    let mut tracker = Tracker::new(&[]);
    let stopped = worker("t2", "fix-anchors", Some("idle"), 1);
    tracker.apply(Event::Snapshot(vec![stopped]), 5, &mut paused());
    let other_run = worker("t2", "add-tests", Some("idle"), 0);

    let made = [
        tracker.hear(Event::Snapshot(vec![other_run]), 6),
        tracker.hear(Event::Heartbeat, 7),
        tracker.hear(Event::Heartbeat, 8),
    ];

    assert_eq!(made, [[], [], []]);
}

#[test]
fn a_turn_the_engineer_starts_by_hand_while_paused_makes_news_when_it_ends() {
    let mut tracker = stopped();

    let when_working = tracker.apply(status("t2", "working"), 5, &mut paused());
    let when_ended = tracker.apply(status("t2", "idle"), 6, &mut paused());
    let after_resume = [
        tracker.hear(Event::Heartbeat, 7),
        tracker.hear(Event::Heartbeat, 8),
    ];

    assert_eq!(when_working, []);
    assert_eq!(when_ended, [turn_ended(6)]);
    assert_eq!(after_resume, [[], []]);
}

#[test]
fn a_watcher_that_starts_while_paused_makes_news_of_a_turn_after_the_stopped_one() {
    let listed = |state, turns| Event::Snapshot(vec![worker("t2", "fix-anchors", state, turns)]);
    let cases = [
        // The later turn ended before the watcher started.
        vec![listed(Some("idle"), 2)],
        // The later turn was under way when the watcher started.
        vec![listed(Some("working"), 1), status("t2", "idle")],
        // The watcher started between the two turns, and followed the later one.
        vec![
            listed(Some("idle"), 1),
            status("t2", "working"),
            status("t2", "idle"),
        ],
        // `hc` dropped the events of the later turn.
        vec![listed(Some("idle"), 1), listed(Some("idle"), 2)],
    ];
    for events in cases {
        let mut tracker = Tracker::new(&[]);

        let made: Vec<News> = events
            .iter()
            .flat_map(|event| tracker.apply(event.clone(), 5, &mut paused()))
            .collect();

        assert_eq!(made, [turn_ended(5)], "{events:?}");
    }
}
