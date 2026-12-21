//! Work the engineer sends the worker of a ready run, and the news its turn makes.

use super::*;

/// The work the tests send.
const SENT: &str = "the engineer sent its worker a follow-up on F3";

/// What each test's restored news says of the turn.
const LEFT: &str = "its worker's turn left the work as it was delivered";

impl Tracker {
    /// Tells the tracker the engineer sent `fix-anchors` work at `at`, with nothing to say
    /// where it found the worker.
    fn hand(&mut self, detail: &str, at: u64) -> Vec<News> {
        self.handed(
            "fix-anchors",
            detail.to_string(),
            at,
            None,
            &mut nothing_done(),
        )
    }
}

fn sent(at: u64) -> News {
    News {
        at,
        ..news(Kind::WorkSent, Some(SENT))
    }
}

#[test]
fn handed_is_news_of_a_run_that_waits_on_the_engineer() {
    let told: Vec<Vec<News>> = [Kind::Ready, Kind::ReviewStopped, Kind::Approved]
        .into_iter()
        .map(|before| {
            let mut tracker = Tracker::new(&[news(before, None)]);
            tracker.hand(SENT, 9)
        })
        .collect();

    assert_eq!(told, [vec![sent(9)], vec![sent(9)], vec![sent(9)]]);
}

#[test]
fn handed_is_no_news_of_a_run_that_waits_on_its_worker_or_its_reviewers() {
    let told: Vec<Vec<News>> = [
        Kind::TurnEnded,
        Kind::NeedsYou,
        Kind::WorkingAgain,
        Kind::ChangesRequested,
        Kind::Reviewing,
        Kind::Failed,
        Kind::Done,
    ]
    .into_iter()
    .map(|before| {
        let mut tracker = Tracker::new(&[news(before, None)]);
        tracker.hand(SENT, 9)
    })
    .collect();

    assert!(told.iter().all(Vec::is_empty), "{told:?}");
}

#[test]
fn handed_is_no_news_of_a_run_the_watcher_never_heard_of() {
    let mut tracker = Tracker::default();

    let told = tracker.hand(SENT, 9);

    assert_eq!(told, []);
}

#[test]
fn a_turn_on_work_sent_that_leaves_the_work_as_delivered_says_the_run_is_ready_again() {
    let mut tracker = ready();
    tracker.hand(SENT, 5);

    let working = tracker.hear_after_delivery(status("t2", "working"), 6, 4, true);
    let done = tracker.hear_after_delivery(status("t2", "done"), 7, 4, true);

    assert_eq!(working, [], "the turn's end says how it left the run");
    assert_eq!(
        done,
        [
            News {
                at: 6,
                ..news(Kind::WorkingAgain, None)
            },
            News {
                at: 7,
                ..news(Kind::Ready, Some(LEFT))
            },
        ]
    );
    assert!(
        !done[1].is_delivery(),
        "no review reads the same work again"
    );
}

#[test]
fn a_turn_on_work_sent_says_again_what_the_run_was_before() {
    let mut tracker = ready();
    tracker.decided(
        "fix-anchors",
        Kind::Approved,
        "the engineer approved round 1".to_string(),
        5,
    );
    tracker.hand(SENT, 6);

    tracker.hear_after_delivery(status("t2", "working"), 7, 4, true);
    let done = tracker.hear_after_delivery(status("t2", "done"), 8, 4, true);

    assert_eq!(
        done.last(),
        Some(&News {
            at: 8,
            ..news(
                Kind::Approved,
                Some(&format!("{LEFT}; the engineer approved round 1"))
            )
        })
    );
}

#[test]
fn a_second_piece_of_work_keeps_what_the_run_was_before_the_first() {
    let mut tracker = ready();
    tracker.decided("fix-anchors", Kind::Approved, "S1".to_string(), 5);
    tracker.hand(SENT, 6);
    tracker.hand("a follow-up on F4", 7);

    tracker.hear_after_delivery(status("t2", "working"), 8, 4, true);
    let done = tracker.hear_after_delivery(status("t2", "done"), 9, 4, true);

    assert_eq!(
        done.last().map(|news| news.kind),
        Some(Kind::Approved),
        "{done:?}"
    );
}

#[test]
fn work_sent_after_the_worker_started_its_turn_still_makes_news_at_the_turns_end() {
    let mut tracker = ready();
    tracker.hear_after_delivery(status("t2", "working"), 5, 4, true);
    tracker.hand(SENT, 6);

    let done = tracker.hear_after_delivery(status("t2", "done"), 7, 4, true);

    assert_eq!(
        done.iter()
            .map(|news| (news.kind, news.at))
            .collect::<Vec<_>>(),
        [(Kind::WorkingAgain, 5), (Kind::Ready, 7)]
    );
}

#[test]
fn a_turn_on_work_sent_that_changes_the_work_ended_its_turn() {
    let mut tracker = ready();
    tracker.hand(SENT, 5);

    tracker.hear_after_delivery(status("t2", "working"), 6, 4, false);
    let done = tracker.hear_after_delivery(status("t2", "done"), 7, 4, false);

    assert_eq!(
        done.last(),
        Some(&News {
            at: 7,
            ..news(
                Kind::TurnEnded,
                Some("its work changed since it was delivered")
            )
        })
    );
}

#[test]
fn a_turn_on_work_sent_that_delivers_again_is_a_delivery() {
    let mut tracker = ready();
    tracker.hand(SENT, 5);
    tracker.hear_after_delivery(status("t2", "working"), 6, 4, true);
    tracker.hear(relabelled("t2", "fix-anchors", &[(PROGRESS_LABEL, "7")]), 7);

    let done = tracker.hear_after_delivery(status("t2", "done"), 8, 7, true);

    assert_eq!(
        done.last(),
        Some(&News {
            at: 8,
            ..news(Kind::Ready, None)
        })
    );
    assert!(done[1].is_delivery());
}

#[test]
fn a_tracker_that_starts_again_says_what_the_run_was_before_the_work_was_sent() {
    let mut tracker = Tracker::new(&[
        news(Kind::Ready, None),
        news(Kind::Approved, Some("S1")),
        sent(6),
    ]);
    tracker.hear_after_delivery(
        Event::Snapshot(vec![worker("t2", "fix-anchors", Some("working"), 2)]),
        7,
        4,
        true,
    );

    let done = tracker.hear_after_delivery(status("t2", "done"), 8, 4, true);

    assert_eq!(
        done.last(),
        Some(&News {
            at: 8,
            ..news(Kind::Approved, Some(&format!("{LEFT}; S1")))
        })
    );
}

#[test]
fn a_turn_held_on_a_ready_run_ends_as_news_once_the_engineer_asks_for_changes() {
    let mut tracker = ready();
    tracker.hear_after_delivery(status("t2", "working"), 5, 4, true);
    tracker.decided("fix-anchors", Kind::ChangesRequested, "S1".to_string(), 6);

    let done = tracker.hear_after_delivery(status("t2", "done"), 7, 4, true);

    assert_eq!(
        done.iter()
            .map(|news| (news.kind, news.at))
            .collect::<Vec<_>>(),
        [(Kind::WorkingAgain, 5), (Kind::TurnEnded, 7)],
        "the drover waits to hear of the changes"
    );
}

/// A space where `heelr run deliver` ran for every run at 4, and a comparison of the work
/// since says `unchanged`.
fn delivered(unchanged: bool) -> Space {
    Space {
        ready_at: Some(4),
        unchanged: Some(unchanged),
        done_at: None,
        stopped: false,
    }
}

/// Where the work found the worker `address`, after it had ended `turn` turns.
fn reach(address: &str, turn: u64) -> Reach {
    Reach {
        address: address.to_string(),
        turn,
    }
}

/// A tracker that started after `fix-anchors` was ready, and whose first snapshot lists its
/// worker `address` idle, after `turn` turns.
fn listed(address: &str, turn: u64) -> Tracker {
    let mut tracker = Tracker::new(&[news(Kind::Ready, None)]);
    let worker = worker(address, "fix-anchors", Some("idle"), turn);
    tracker.hear_after_delivery(Event::Snapshot(vec![worker]), 5, 4, true);
    tracker
}

fn kinds_of(made: &[News]) -> Vec<(Kind, Option<&str>)> {
    made.iter()
        .map(|news| (news.kind, news.detail.as_deref()))
        .collect()
}

#[test]
fn handed_says_the_turn_ended_when_the_listing_counts_a_turn_since_the_work() {
    let mut tracker = listed("t2", 3);

    let made = tracker.handed(
        "fix-anchors",
        SENT.to_string(),
        6,
        Some(reach("t2", 2)),
        &mut delivered(true),
    );

    assert_eq!(
        kinds_of(&made),
        [(Kind::WorkSent, Some(SENT)), (Kind::Ready, Some(LEFT))]
    );
}

#[test]
fn handed_waits_for_the_turn_when_the_listing_counts_no_turn_since_the_work() {
    let mut tracker = listed("t2", 3);

    let made = tracker.handed(
        "fix-anchors",
        SENT.to_string(),
        6,
        Some(reach("t2", 3)),
        &mut delivered(true),
    );

    assert_eq!(kinds_of(&made), [(Kind::WorkSent, Some(SENT))]);
}

#[test]
fn handed_says_the_turn_ended_when_a_worker_heelr_started_for_the_work_ended_one() {
    let mut tracker = listed("t5", 1);

    let made = tracker.handed(
        "fix-anchors",
        SENT.to_string(),
        6,
        Some(reach("t2", 7)),
        &mut delivered(false),
    );

    assert_eq!(
        kinds_of(&made),
        [
            (Kind::WorkSent, Some(SENT)),
            (
                Kind::TurnEnded,
                Some("its work changed since it was delivered")
            )
        ]
    );
}

#[test]
fn handed_says_the_turn_ended_for_work_that_found_no_live_worker() {
    let mut tracker = listed("t5", 1);

    let made = tracker.handed(
        "fix-anchors",
        SENT.to_string(),
        6,
        Some(reach("", 0)),
        &mut delivered(true),
    );

    assert_eq!(
        kinds_of(&made),
        [(Kind::WorkSent, Some(SENT)), (Kind::Ready, Some(LEFT))],
        "work that found no live worker has a reach of its own"
    );
}

#[test]
fn handed_says_the_turn_ended_when_it_ended_before_the_work_was_told() {
    let mut tracker = listed("t2", 2);
    // The watcher couldn't tell the work yet, and the worker took a turn on it.
    tracker.hear_after_delivery(status("t2", "working"), 6, 4, true);
    tracker.hear_after_delivery(status("t2", "idle"), 7, 4, true);

    let made = tracker.handed(
        "fix-anchors",
        SENT.to_string(),
        8,
        Some(reach("t2", 2)),
        &mut delivered(true),
    );

    assert_eq!(
        kinds_of(&made),
        [(Kind::WorkSent, Some(SENT)), (Kind::Ready, Some(LEFT))]
    );
}

#[test]
fn handed_waits_for_a_turn_on_the_work_that_has_not_ended() {
    let mut tracker = listed("t2", 2);
    tracker.hear_after_delivery(status("t2", "working"), 6, 4, true);

    let made = tracker.handed(
        "fix-anchors",
        SENT.to_string(),
        7,
        Some(reach("t2", 2)),
        &mut delivered(true),
    );

    assert_eq!(kinds_of(&made), [(Kind::WorkSent, Some(SENT))]);
}

#[test]
fn handed_counts_no_turn_for_a_status_that_found_the_worker_idle() {
    let mut tracker = listed("t2", 2);
    tracker.hear_after_delivery(status("t2", "idle"), 6, 4, true);

    let made = tracker.handed(
        "fix-anchors",
        SENT.to_string(),
        7,
        Some(reach("t2", 2)),
        &mut delivered(true),
    );

    assert_eq!(kinds_of(&made), [(Kind::WorkSent, Some(SENT))]);
}

#[test]
fn a_tracker_that_starts_again_says_a_turn_on_sent_work_ended_while_none_followed() {
    let mut tracker = Tracker::new(&[news(Kind::Ready, None), sent(5)]);
    tracker.reached("fix-anchors", reach("t2", 2));
    let worker = worker("t2", "fix-anchors", Some("idle"), 3);

    let made = tracker.hear_after_delivery(Event::Snapshot(vec![worker]), 7, 4, true);

    assert_eq!(kinds_of(&made), [(Kind::Ready, Some(LEFT))]);
}

#[test]
fn a_tracker_that_starts_again_waits_for_a_turn_on_sent_work_that_has_not_ended() {
    let mut tracker = Tracker::new(&[news(Kind::Ready, None), sent(5)]);
    tracker.reached("fix-anchors", reach("t2", 3));
    let worker = worker("t2", "fix-anchors", Some("idle"), 3);

    let made = tracker.hear_after_delivery(Event::Snapshot(vec![worker]), 7, 4, true);

    assert_eq!(made, []);
}

#[test]
fn reached_counts_only_for_a_run_whose_last_news_is_work_sent() {
    let mut tracker = Tracker::new(&[news(Kind::Ready, None)]);
    tracker.reached("fix-anchors", reach("t2", 2));
    let worker = worker("t2", "fix-anchors", Some("idle"), 3);
    tracker.hear_after_delivery(Event::Snapshot(vec![worker]), 5, 4, true);

    let made = tracker.handed(
        "fix-anchors",
        SENT.to_string(),
        6,
        None,
        &mut delivered(true),
    );

    assert_eq!(kinds_of(&made), [(Kind::WorkSent, Some(SENT))]);
}

#[test]
fn handed_says_a_turn_that_ended_unseen_ended_its_turn_when_nothing_can_compare_the_work() {
    let mut tracker = listed("t2", 3);
    let mut space = Space {
        ready_at: Some(4),
        unchanged: None,
        done_at: None,
        stopped: false,
    };

    let made = tracker.handed(
        "fix-anchors",
        SENT.to_string(),
        6,
        Some(reach("t2", 2)),
        &mut space,
    );

    assert_eq!(
        kinds_of(&made),
        [(Kind::WorkSent, Some(SENT)), (Kind::TurnEnded, None)]
    );
}

#[test]
fn handed_says_each_piece_of_work_whose_turn_ended_unseen_ended() {
    let mut tracker = listed("t2", 5);
    tracker.handed(
        "fix-anchors",
        SENT.to_string(),
        6,
        Some(reach("t2", 3)),
        &mut delivered(true),
    );

    let second = tracker.handed(
        "fix-anchors",
        "a follow-up on F4".to_string(),
        7,
        Some(reach("t2", 4)),
        &mut delivered(true),
    );

    assert_eq!(
        kinds_of(&second),
        [
            (Kind::WorkSent, Some("a follow-up on F4")),
            (Kind::Ready, Some(LEFT))
        ]
    );
}
