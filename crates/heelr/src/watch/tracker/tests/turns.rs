//! A worker's turns: the news of one that ends, blocks, fails, or goes back to work.

use super::*;

#[test]
fn a_tracker_that_starts_again_takes_a_turn_that_ended_as_already_told() {
    let mut tracker = Tracker::new(&[news(Kind::TurnEnded, None)]);

    let made = tracker.hear(
        Event::Snapshot(vec![worker("t2", "fix-anchors", Some("done"), 1)]),
        6,
    );

    assert_eq!(made, []);
}

#[test]
fn a_worker_that_starts_and_begins_its_first_turn_makes_no_news() {
    let mut tracker = Tracker::default();

    let created = tracker.hear(Event::Created(worker("t2", "fix-anchors", None, 0)), 1);
    let made = kinds(&mut tracker, &["idle", "working"]);

    assert_eq!(created, []);
    assert_eq!(made, []);
}

#[test]
fn a_worker_that_ends_its_turn_without_run_deliver_ended_its_turn() {
    let mut tracker = working();

    let made = tracker.hear(status("t2", "done"), 5);

    assert_eq!(made, [news(Kind::TurnEnded, None)]);
}

#[test]
fn a_worker_that_goes_idle_after_working_ended_its_turn() {
    let mut tracker = working();

    let made = kinds(&mut tracker, &["idle"]);

    assert_eq!(made, [Kind::TurnEnded]);
}

#[test]
fn a_worker_that_ends_its_turn_after_run_ready_is_ready() {
    let mut tracker = working();
    tracker.hear(relabelled("t2", "fix-anchors", &[(PROGRESS_LABEL, "4")]), 4);

    let made = tracker.hear_after_ready(status("t2", "done"), 5, 4);

    assert_eq!(made, [news(Kind::Ready, None)]);
}

#[test]
fn a_worker_whose_last_report_is_not_run_ready_ended_its_turn() {
    let mut tracker = working();
    tracker.hear(relabelled("t2", "fix-anchors", &[(PROGRESS_LABEL, "4")]), 4);

    let made = tracker.hear(status("t2", "done"), 5);

    assert_eq!(made, [news(Kind::TurnEnded, None)]);
}

#[test]
fn a_worker_that_reports_nothing_takes_no_run_ready_from_the_log() {
    let mut tracker = working();

    let made = tracker.hear_after_ready(status("t2", "done"), 5, 9);

    assert_eq!(
        made,
        [news(Kind::TurnEnded, None)],
        "the record is an earlier worker's, however late its time"
    );
}

#[test]
fn run_ready_from_before_the_worker_went_back_to_work_is_out_of_date() {
    let mut tracker = working();
    tracker.hear(relabelled("t2", "fix-anchors", &[(PROGRESS_LABEL, "4")]), 4);
    tracker.hear(status("t2", "blocked"), 5);
    tracker.hear(status("t2", "working"), 6);

    let made = tracker.hear_after_ready(status("t2", "done"), 7, 9);

    assert_eq!(
        made.iter().map(|news| news.kind).collect::<Vec<_>>(),
        [Kind::TurnEnded]
    );
}

#[test]
fn run_ready_after_the_last_news_counts_whatever_the_two_clocks_say() {
    let mut tracker = working();
    tracker.hear(status("t2", "blocked"), 50);
    tracker.hear(status("t2", "working"), 60);
    tracker.hear(
        relabelled("t2", "fix-anchors", &[(PROGRESS_LABEL, "4")]),
        61,
    );

    let made = tracker.hear_after_ready(status("t2", "done"), 62, 4);

    assert_eq!(
        made.iter().map(|news| news.kind).collect::<Vec<_>>(),
        [Kind::Ready],
        "the watcher stamped the news at 60, later than the worker's record at 4"
    );
}

#[test]
fn a_worker_first_seen_in_a_snapshot_is_ready_when_run_ready_is_no_older_than_its_news() {
    let working_again = News {
        at: 5,
        ..news(Kind::WorkingAgain, None)
    };
    let seen_working = || {
        let mut tracker = Tracker::new(std::slice::from_ref(&working_again));
        tracker.hear(
            Event::Snapshot(vec![worker("t2", "fix-anchors", Some("working"), 1)]),
            6,
        );
        tracker
    };

    let after = seen_working().hear_after_ready(status("t2", "done"), 7, 5);
    let before = seen_working().hear_after_ready(status("t2", "done"), 7, 4);

    assert_eq!(
        after.iter().map(|news| news.kind).collect::<Vec<_>>(),
        [Kind::Ready]
    );
    assert_eq!(
        before.iter().map(|news| news.kind).collect::<Vec<_>>(),
        [Kind::TurnEnded]
    );
}

#[test]
fn a_snapshot_whose_progress_label_changed_says_the_worker_reported() {
    let mut tracker = working();
    tracker.hear(status("t2", "blocked"), 4);
    tracker.hear(status("t2", "working"), 5);
    let mut reported_since = worker("t2", "fix-anchors", Some("working"), 1);
    reported_since
        .labels
        .insert(PROGRESS_LABEL.to_string(), "6".to_string());
    tracker.hear(Event::Snapshot(vec![reported_since]), 7);

    let made = tracker.hear_after_ready(status("t2", "done"), 8, 0);

    assert_eq!(
        made.iter().map(|news| news.kind).collect::<Vec<_>>(),
        [Kind::Ready],
        "the `labels` event was dropped, and the snapshot holds the new label"
    );
}

#[test]
fn a_status_that_repeats_makes_no_more_news() {
    let mut tracker = working();

    let made = kinds(&mut tracker, &["working", "done", "done", "idle"]);

    assert_eq!(made, [Kind::TurnEnded]);
}

#[test]
fn a_ready_worker_that_says_again_its_turn_ended_makes_no_more_news() {
    let mut tracker = ready();

    let made = kinds(&mut tracker, &["idle", "done"]);

    assert_eq!(made, []);
}

#[test]
fn a_blocked_worker_needs_you_with_what_it_waits_for() {
    let mut tracker = working();
    let blocked = |kind: Option<&str>, msg: Option<&str>| Event::Status {
        address: "t2".to_string(),
        status: Some(Reported {
            kind: kind.map(str::to_string),
            msg: msg.map(str::to_string),
            ..reported("blocked")
        }),
    };

    let both = tracker.hear(blocked(Some("permission"), Some("Run cargo")), 5);
    tracker.hear(status("t2", "working"), 5);
    let kind_only = tracker.hear(blocked(Some("question"), None), 5);
    tracker.hear(status("t2", "working"), 5);
    let neither = tracker.hear(blocked(None, None), 5);

    assert_eq!(both, [news(Kind::NeedsYou, Some("permission: Run cargo"))]);
    assert_eq!(kind_only, [news(Kind::NeedsYou, Some("question"))]);
    assert_eq!(neither, [news(Kind::NeedsYou, None)]);
}

#[test]
fn a_worker_that_reports_an_error_failed_with_its_message() {
    let mut tracker = working();

    let made = tracker.hear(
        Event::Status {
            address: "t2".to_string(),
            status: Some(Reported {
                msg: Some("API error".to_string()),
                ..reported("error")
            }),
        },
        5,
    );

    assert_eq!(made, [news(Kind::Failed, Some("API error"))]);
}

#[test]
fn a_worker_that_works_after_news_is_working_again() {
    let mut tracker = working();

    let made = kinds(
        &mut tracker,
        &["done", "working", "blocked", "working", "error", "working"],
    );

    assert_eq!(
        made,
        [
            Kind::TurnEnded,
            Kind::WorkingAgain,
            Kind::NeedsYou,
            Kind::WorkingAgain,
            Kind::Failed,
            Kind::WorkingAgain,
        ]
    );
}

#[test]
fn a_cleared_or_unknown_status_makes_no_news() {
    let mut tracker = working();

    let cleared = tracker.hear(
        Event::Status {
            address: "t2".to_string(),
            status: None,
        },
        5,
    );
    let unknown = kinds(&mut tracker, &["thinking"]);
    let after = kinds(&mut tracker, &["done"]);

    assert_eq!(cleared, []);
    assert_eq!(unknown, []);
    assert_eq!(after, [Kind::TurnEnded], "the worker was still working");
}

#[test]
fn a_terminal_without_a_run_makes_no_news() {
    let mut tracker = Tracker::default();
    tracker.hear(Event::Created(drover("t1")), 1);

    let made: Vec<_> = ["working", "blocked", "done"]
        .iter()
        .flat_map(|state| tracker.hear(status("t1", state), 5))
        .collect();

    assert_eq!(made, []);
}

#[test]
fn a_turn_on_a_ready_run_that_leaves_the_work_unchanged_makes_no_news() {
    let mut tracker = ready();

    let working = tracker.hear_after_delivery(status("t2", "working"), 5, 4, true);
    let done = tracker.hear_after_delivery(status("t2", "done"), 6, 4, true);
    let again = tracker.hear_after_delivery(status("t2", "working"), 7, 4, true);
    let done_again = tracker.hear_after_delivery(status("t2", "done"), 8, 4, true);

    assert_eq!(working, []);
    assert_eq!(done, []);
    assert_eq!(again, [], "the run is still ready");
    assert_eq!(done_again, []);
}

#[test]
fn a_turn_on_a_ready_run_that_changes_the_work_is_working_again_from_its_start() {
    let mut tracker = ready();

    tracker.hear_after_delivery(status("t2", "working"), 5, 4, false);
    let made = tracker.hear_after_delivery(status("t2", "done"), 6, 4, false);

    assert_eq!(
        made,
        [
            News {
                at: 5,
                ..news(Kind::WorkingAgain, None)
            },
            News {
                at: 6,
                ..news(
                    Kind::TurnEnded,
                    Some("its work changed since it was delivered")
                )
            },
        ]
    );
}

#[test]
fn a_turn_on_a_ready_run_whose_work_nothing_can_compare_ended_its_turn() {
    let mut tracker = ready();

    let made = kinds(&mut tracker, &["working", "done"]);

    assert_eq!(made, [Kind::WorkingAgain, Kind::TurnEnded]);
}

#[test]
fn a_turn_on_a_ready_run_that_reports_progress_is_not_kept_ready() {
    let mut tracker = ready();
    tracker.hear_after_delivery(status("t2", "working"), 5, 4, true);
    tracker.hear(relabelled("t2", "fix-anchors", &[(PROGRESS_LABEL, "6")]), 6);

    let made = tracker.hear_after_delivery(status("t2", "done"), 7, 6, true);

    assert_eq!(
        made.iter().map(|news| news.kind).collect::<Vec<_>>(),
        [Kind::WorkingAgain, Kind::Ready],
        "`heelr run deliver` ran again"
    );
}

#[test]
fn a_ready_run_whose_worker_blocks_is_working_again_then_needs_you() {
    let mut tracker = ready();

    tracker.hear_after_delivery(status("t2", "working"), 5, 4, true);
    let made = tracker.hear_after_delivery(status("t2", "blocked"), 6, 4, true);

    assert_eq!(
        made.iter()
            .map(|news| (news.kind, news.at))
            .collect::<Vec<_>>(),
        [(Kind::WorkingAgain, 5), (Kind::NeedsYou, 6)]
    );
}

#[test]
fn a_tracker_that_starts_again_says_a_ready_run_whose_work_changed_meanwhile_ended_its_turn() {
    let mut tracker = Tracker::new(&[news(Kind::Ready, None)]);

    let made = tracker.hear_after_delivery(
        Event::Snapshot(vec![worker("t2", "fix-anchors", Some("done"), 2)]),
        6,
        4,
        false,
    );

    assert_eq!(
        made,
        [News {
            at: 6,
            ..news(
                Kind::TurnEnded,
                Some("its work changed since it was delivered")
            )
        }]
    );
}

#[test]
fn a_tracker_that_starts_again_keeps_a_ready_run_whose_work_is_unchanged() {
    let mut tracker = Tracker::new(&[news(Kind::Ready, None)]);

    let first = tracker.hear_after_delivery(
        Event::Snapshot(vec![worker("t2", "fix-anchors", Some("done"), 2)]),
        6,
        4,
        true,
    );
    let again = tracker.hear_after_delivery(status("t2", "idle"), 7, 4, false);

    assert_eq!(first, []);
    assert_eq!(
        again,
        [],
        "the work was compared once, when the tracker started"
    );
}

/// A tracker whose run `fix-anchors` was ready in `t2`, and whose worker Heelr then
/// started again in `t3` to answer a question.
fn resumed() -> Tracker {
    let mut tracker = ready();
    tracker.hear(
        Event::Removed {
            address: "t2".to_string(),
        },
        5,
    );
    tracker.hear(Event::Created(worker("t3", "fix-anchors", None, 0)), 6);
    tracker
}

#[test]
fn a_worker_started_again_on_a_ready_run_whose_answer_changes_nothing_makes_no_news() {
    let mut tracker = resumed();

    let working = tracker.hear_after_delivery(status("t3", "working"), 7, 4, true);
    let done = tracker.hear_after_delivery(status("t3", "done"), 8, 4, true);

    assert_eq!(working, []);
    assert_eq!(done, []);
}

#[test]
fn a_worker_started_again_on_a_ready_run_that_changes_the_work_ended_its_turn() {
    let mut tracker = resumed();

    tracker.hear_after_delivery(status("t3", "working"), 7, 4, false);
    let made = tracker.hear_after_delivery(status("t3", "done"), 8, 4, false);

    assert_eq!(
        made.iter()
            .map(|news| (
                news.kind,
                news.at,
                news.address.as_str(),
                news.detail.as_deref()
            ))
            .collect::<Vec<_>>(),
        [(
            Kind::TurnEnded,
            8,
            "t3",
            Some("its work changed since it was delivered")
        )],
        "a worker's first turn is its start, so it makes no news that it's working again"
    );
}

#[test]
fn a_new_worker_on_a_run_whose_last_record_is_no_delivery_starts_as_any_other() {
    let mut tracker = resumed();

    let working = tracker.hear(status("t3", "working"), 7);
    let done = tracker.hear(status("t3", "done"), 8);

    assert_eq!(working, []);
    assert_eq!(
        done.iter().map(|news| news.kind).collect::<Vec<_>>(),
        [Kind::TurnEnded]
    );
}

/// A delivery of `fix-anchors` at 4, which finding it compared with the work when `compared`.
fn a_delivery(compared: bool) -> Delivery {
    Delivery {
        progress: Progress {
            run: "fix-anchors".to_string(),
            at: 4,
            text: "ready".to_string(),
            done: Some(100),
            ready: true,
            starts: false,
            folder: None,
            tree: None,
            began: None,
        },
        unchanged: compared,
    }
}

#[test]
fn unchanged_since_takes_the_comparison_that_finding_the_delivery_made() {
    let mut space = Space {
        ready_at: None,
        unchanged: Some(false),
        done_at: None,
        stopped: None,
    };

    let unchanged = unchanged_since(&mut space, &a_delivery(true));

    assert_eq!(unchanged, Some(true), "the work was compared again");
}

#[test]
fn unchanged_since_compares_the_work_when_finding_the_delivery_did_not() {
    let mut space = Space {
        ready_at: None,
        unchanged: Some(false),
        done_at: None,
        stopped: None,
    };

    let unchanged = unchanged_since(&mut space, &a_delivery(false));

    assert_eq!(unchanged, Some(false));
}
