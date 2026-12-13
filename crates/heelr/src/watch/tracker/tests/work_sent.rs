//! Work the engineer sends the worker of a ready run, and the news its turn makes.

use super::*;

/// The work the tests send.
const SENT: &str = "the engineer sent its worker a follow-up on F3";

/// What each test's restored news says of the turn.
const LEFT: &str = "its worker's turn left the work as it was delivered";

fn sent(at: u64) -> News {
    News {
        at,
        ..news(Kind::WorkSent, Some(SENT))
    }
}

#[test]
fn handed_is_news_of_a_run_that_waits_on_the_engineer() {
    let told: Vec<Option<News>> = [Kind::Ready, Kind::ReviewStopped, Kind::Approved]
        .into_iter()
        .map(|before| {
            let mut tracker = Tracker::new(&[news(before, None)]);
            tracker.handed("fix-anchors", SENT.to_string(), 9)
        })
        .collect();

    assert_eq!(told, [Some(sent(9)), Some(sent(9)), Some(sent(9))]);
}

#[test]
fn handed_is_no_news_of_a_run_that_waits_on_its_worker_or_its_reviewers() {
    let told: Vec<Option<News>> = [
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
        tracker.handed("fix-anchors", SENT.to_string(), 9)
    })
    .collect();

    assert_eq!(told, [None, None, None, None, None, None, None]);
}

#[test]
fn handed_is_no_news_of_a_run_the_watcher_never_heard_of() {
    let mut tracker = Tracker::default();

    let told = tracker.handed("fix-anchors", SENT.to_string(), 9);

    assert_eq!(told, None);
}

#[test]
fn a_turn_on_work_sent_that_leaves_the_work_as_delivered_says_the_run_is_ready_again() {
    let mut tracker = ready();
    tracker.handed("fix-anchors", SENT.to_string(), 5);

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
    tracker.handed("fix-anchors", SENT.to_string(), 6);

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
    tracker.handed("fix-anchors", SENT.to_string(), 6);
    tracker.handed("fix-anchors", "a follow-up on F4".to_string(), 7);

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
    tracker.handed("fix-anchors", SENT.to_string(), 6);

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
    tracker.handed("fix-anchors", SENT.to_string(), 5);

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
    tracker.handed("fix-anchors", SENT.to_string(), 5);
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
