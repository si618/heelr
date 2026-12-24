//! A run under review: the news that its review starts, and the news of how it ends.

use super::*;

#[test]
fn reviewed_is_news_while_the_runs_last_news_says_its_review_started() {
    let mut tracker = Tracker::new(&[news(Kind::Reviewing, None)]);

    let told = tracker.reviewed(
        "fix-anchors",
        Kind::Ready,
        "clean".to_string(),
        9,
        &mut nothing_done(),
    );

    let expected = News {
        at: 9,
        ..news(Kind::Ready, Some("clean"))
    };
    assert_eq!(told, Some(expected));
}

#[test]
fn reviewed_is_no_news_twice() {
    let mut tracker = Tracker::new(&[news(Kind::Reviewing, None)]);
    tracker.reviewed(
        "fix-anchors",
        Kind::ReviewStopped,
        "out".to_string(),
        9,
        &mut nothing_done(),
    );

    let again = tracker.reviewed(
        "fix-anchors",
        Kind::ReviewStopped,
        "out".to_string(),
        10,
        &mut nothing_done(),
    );

    assert_eq!(again, None);
}

#[test]
fn reviewed_is_no_news_when_only_the_counts_of_the_earlier_rounds_changed() {
    let last = "out. Earlier rounds: round 1: 1 still open";
    let mut tracker = Tracker::new(&[news(Kind::ReviewStopped, Some(last))]);

    let told = tracker.reviewed(
        "fix-anchors",
        Kind::ReviewStopped,
        "out. Earlier rounds: round 1: 1 fixed".to_string(),
        20,
        &mut nothing_done(),
    );

    assert_eq!(told, None);
}

#[test]
fn reviewed_is_news_again_when_a_review_that_stopped_ends_ready() {
    let mut tracker = Tracker::new(&[news(Kind::Reviewing, None)]);
    tracker.reviewed(
        "fix-anchors",
        Kind::ReviewStopped,
        "out".to_string(),
        9,
        &mut nothing_done(),
    );

    let told = tracker.reviewed(
        "fix-anchors",
        Kind::Ready,
        "out".to_string(),
        10,
        &mut nothing_done(),
    );

    assert_eq!(told.map(|news| news.kind), Some(Kind::Ready));
}

#[test]
fn reviewed_is_news_again_when_a_review_that_stopped_stops_for_another_reason() {
    let mut tracker = Tracker::new(&[news(Kind::ReviewStopped, Some("out"))]);

    let told = tracker.reviewed(
        "fix-anchors",
        Kind::ReviewStopped,
        "gone".to_string(),
        10,
        &mut nothing_done(),
    );

    assert_eq!(told.and_then(|news| news.detail), Some("gone".to_string()));
}

#[test]
fn reviewed_is_no_news_of_a_run_that_is_ready() {
    let mut tracker = Tracker::new(&[news(Kind::Ready, Some("clean"))]);

    let told = tracker.reviewed(
        "fix-anchors",
        Kind::ReviewStopped,
        "out".to_string(),
        10,
        &mut nothing_done(),
    );

    assert_eq!(told, None);
}

#[test]
fn reviewed_is_no_news_of_a_run_that_went_back_to_work() {
    let mut tracker = Tracker::new(&[news(Kind::Reviewing, None), news(Kind::WorkingAgain, None)]);

    let told = tracker.reviewed(
        "fix-anchors",
        Kind::Ready,
        "clean".to_string(),
        9,
        &mut nothing_done(),
    );

    assert_eq!(told, None);
}

#[test]
fn reviewed_is_no_news_of_a_run_the_watcher_never_heard_of() {
    let mut tracker = Tracker::default();

    let told = tracker.reviewed(
        "fix-anchors",
        Kind::Ready,
        "clean".to_string(),
        9,
        &mut nothing_done(),
    );

    assert_eq!(told, None);
}

#[test]
fn reviewed_names_the_terminal_of_a_worker_that_heelr_started_again() {
    let mut tracker = Tracker::new(&[news(Kind::Reviewing, None)]);
    tracker.hear(Event::Created(worker("t9", "fix-anchors", None, 0)), 6);

    let told = tracker.reviewed(
        "fix-anchors",
        Kind::Ready,
        "clean".to_string(),
        9,
        &mut nothing_done(),
    );

    assert_eq!(told.map(|news| news.address), Some("t9".to_string()));
}

#[test]
fn reviewing_makes_news_that_a_run_is_ready_the_news_that_its_review_starts() {
    let mut tracker = Tracker::default();
    let mut item = news(Kind::Ready, None);

    tracker.reviewing(&mut item);
    let ended = tracker.reviewed(
        "fix-anchors",
        Kind::Ready,
        "clean".to_string(),
        9,
        &mut nothing_done(),
    );

    assert_eq!(item.kind, Kind::Reviewing);
    assert_eq!(ended.map(|news| news.kind), Some(Kind::Ready));
}

#[test]
fn a_worker_that_ends_while_its_run_is_under_review_has_not_failed() {
    for last in [Kind::Reviewing, Kind::ReviewStopped] {
        let mut tracker = Tracker::new(&[news(last, None)]);
        tracker.hear(
            Event::Snapshot(vec![worker("t2", "fix-anchors", Some("done"), 1)]),
            8,
        );

        let told = tracker.hear(
            Event::Finished {
                address: "t2".to_string(),
                exit_code: Some(0),
                reason: None,
            },
            9,
        );

        assert_eq!(told, [], "after {last:?}");
    }
}

#[test]
fn decided_is_the_last_news_of_a_run_whatever_came_before() {
    let told: Vec<Option<News>> = [Kind::Ready, Kind::ReviewStopped, Kind::Reviewing]
        .into_iter()
        .map(|before| {
            let mut tracker = Tracker::new(&[news(before, None)]);
            tracker.decided("fix-anchors", Kind::Approved, "round 1".to_string(), 9)
        })
        .collect();

    let expected = Some(News {
        at: 9,
        ..news(Kind::Approved, Some("round 1"))
    });
    assert_eq!(told, [expected.clone(), expected.clone(), expected]);
}

#[test]
fn decided_is_no_news_of_a_run_the_watcher_never_heard_of() {
    let mut tracker = Tracker::default();

    let told = tracker.decided("fix-anchors", Kind::Approved, "round 1".to_string(), 9);

    assert_eq!(told, None);
}

#[test]
fn decided_names_the_terminal_of_the_runs_live_worker() {
    let mut tracker = Tracker::new(&[news(Kind::Ready, None)]);
    tracker.hear(Event::Created(worker("t9", "fix-anchors", None, 0)), 6);

    let told = tracker.decided("fix-anchors", Kind::ChangesRequested, "S1".to_string(), 9);

    assert_eq!(told.map(|news| news.address), Some("t9".to_string()));
}

#[test]
fn reviewed_is_no_news_of_a_run_the_engineer_gave_a_verdict_on() {
    let told: Vec<Option<News>> = [Kind::Approved, Kind::ChangesRequested]
        .into_iter()
        .map(|verdict| {
            let mut tracker = Tracker::new(&[news(Kind::Reviewing, None)]);
            tracker.decided("fix-anchors", verdict, "S1".to_string(), 8);
            tracker.reviewed(
                "fix-anchors",
                Kind::Ready,
                "clean".to_string(),
                9,
                &mut nothing_done(),
            )
        })
        .collect();

    assert_eq!(told, [None, None]);
}

#[test]
fn a_worker_that_works_after_a_request_for_changes_is_working_again() {
    let mut tracker = Tracker::default();
    tracker.hear(Event::Created(worker("t2", "fix-anchors", None, 0)), 1);
    tracker.hear(status("t2", "working"), 2);
    tracker.hear_after_ready(
        relabelled("t2", "fix-anchors", &[(PROGRESS_LABEL, "3")]),
        3,
        3,
    );
    tracker.hear_after_ready(status("t2", "done"), 4, 3);
    tracker.decided("fix-anchors", Kind::ChangesRequested, "S1".to_string(), 5);

    let idle = tracker.hear_after_ready(status("t2", "done"), 6, 3);
    let working = tracker.hear_after_ready(status("t2", "working"), 7, 3);

    let kinds = |news: &[News]| news.iter().map(|news| news.kind).collect::<Vec<_>>();
    assert_eq!(kinds(&idle), []);
    assert_eq!(kinds(&working), [Kind::WorkingAgain]);
}

fn late(detail: &str) -> Late {
    Late {
        run: "fix-anchors".to_string(),
        detail: detail.to_string(),
    }
}

#[test]
fn confirmed_late_is_news_once_for_each_approval_across_a_restart() {
    let mut tracker = Tracker::new(&[news(Kind::Approved, Some("S1"))]);

    let first = tracker.confirmed_late(late("F2"), None, 9, &mut nothing_done());
    let again = tracker.confirmed_late(late("F2"), None, 10, &mut nothing_done());
    let recorded = [news(Kind::Approved, Some("S1")), first.clone().unwrap()];
    let mut restarted = Tracker::new(&recorded);
    let after_restart = restarted.confirmed_late(late("F2"), None, 11, &mut nothing_done());
    let more = restarted.confirmed_late(late("F2 and F3"), None, 12, &mut nothing_done());

    assert_eq!(
        first,
        Some(News {
            at: 9,
            ..news(Kind::ConfirmedLate, Some("F2"))
        })
    );
    assert_eq!(again, None);
    assert_eq!(after_restart, None);
    assert_eq!(more.map(|news| news.at), Some(12));
}

#[test]
fn confirmed_late_is_no_news_of_a_run_that_is_done_delivered_again_or_unheard_of() {
    let mut again = Tracker::new(&[news(Kind::Reviewing, None)]);
    let mut done = Tracker::new(&[news(Kind::Approved, None)]);
    let mut unheard = Tracker::default();
    let mut over = Space {
        done_at: Some(8),
        ..nothing_done()
    };

    assert_eq!(done.confirmed_late(late("F2"), None, 9, &mut over), None);
    assert_eq!(
        again.confirmed_late(late("F2"), None, 9, &mut nothing_done()),
        None
    );
    assert_eq!(
        unheard.confirmed_late(late("F2"), None, 9, &mut nothing_done()),
        None
    );
}

#[test]
fn reviewed_after_a_late_confirmation_is_news_only_when_the_run_is_ready() {
    let told = [Kind::ReviewStopped, Kind::Ready].map(|kind| {
        let mut tracker = Tracker::new(&[news(Kind::ConfirmedLate, None)]);
        tracker
            .reviewed("fix-anchors", kind, "S".to_string(), 9, &mut nothing_done())
            .map(|news| news.kind)
    });

    assert_eq!(told, [None, Some(Kind::Ready)]);
}

#[test]
fn started_after_all_is_news_only_after_news_that_the_review_could_not_start() {
    let stuck = format!("{NOT_STARTED}: the core stopped");
    let mut failed = Tracker::new(&[news(Kind::ReviewStopped, Some(&stuck))]);
    let mut out = Tracker::new(&[news(Kind::ReviewStopped, Some("out of rounds"))]);

    let told = failed.started_after_all("fix-anchors", 9);
    let again = failed.started_after_all("fix-anchors", 10);

    assert_eq!(told.map(|news| news.kind), Some(Kind::Reviewing));
    assert_eq!(again, None);
    assert_eq!(out.started_after_all("fix-anchors", 9), None);
}

#[test]
fn confirmed_late_names_the_live_workers_terminal_before_the_one_the_last_news_named() {
    let mut tracker = Tracker::new(&[news(Kind::Approved, None)]);

    let worker = Some("t7".to_string());
    let told = tracker.confirmed_late(late("F2"), worker, 9, &mut nothing_done());

    assert_eq!(told.map(|news| news.address), Some("t7".to_string()));
}

#[test]
fn a_turn_after_a_late_confirmation_that_leaves_the_work_unchanged_makes_no_news() {
    let mut tracker = ready();
    tracker.decided("fix-anchors", Kind::Approved, "S1".to_string(), 5);
    tracker.confirmed_late(late("F2"), None, 6, &mut nothing_done());

    let working = tracker.hear_after_delivery(status("t2", "working"), 7, 4, true);
    let done = tracker.hear_after_delivery(status("t2", "done"), 8, 4, true);

    assert_eq!(working, []);
    assert_eq!(done, []);
}
