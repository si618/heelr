//! The `heelr.verdict` label, which `heelr review submit` sets on the drover when it records
//! a verdict, so the watcher reads it at once.

use super::*;
use crate::hc::{VERDICT_LABEL, WHERE_LABEL};

#[test]
fn verdict_changed_counts_only_a_new_value() {
    let one = "1".to_string();
    let two = "2".to_string();

    let first = verdict_changed(None, Some(&one));
    let same = verdict_changed(Some(&one), Some(&one));
    let next = verdict_changed(Some(&one), Some(&two));
    let taken_off = verdict_changed(Some(&one), None);
    let never = verdict_changed(None, None);

    assert!(first, "a first verdict is new");
    assert!(!same, "the same value is another label's change");
    assert!(next, "a later verdict is new");
    assert!(!taken_off, "a label taken off records nothing");
    assert!(!never, "no label records nothing");
}

#[test]
fn take_new_verdict_says_once_that_the_drover_was_labelled_with_a_verdict() {
    let mut tracker = Tracker::default();
    tracker.hear(Event::Snapshot(vec![drover("t1")]), 1);

    tracker.hear(drover_relabelled("t1", &[(VERDICT_LABEL, "2")]), 2);
    let told = [tracker.take_new_verdict(), tracker.take_new_verdict()];

    assert_eq!(told, [true, false]);
}

#[test]
fn take_new_verdict_ignores_the_labels_the_herdr_app_sets() {
    let mut tracker = Tracker::default();
    tracker.hear(Event::Snapshot(vec![drover("t1")]), 1);
    tracker.hear(drover_relabelled("t1", &[(VERDICT_LABEL, "2")]), 2);
    tracker.take_new_verdict();

    tracker.hear(
        drover_relabelled("t1", &[(VERDICT_LABEL, "2"), ("herdr.seen", "3")]),
        3,
    );
    tracker.hear(
        drover_relabelled(
            "t1",
            &[
                (VERDICT_LABEL, "2"),
                ("herdr.seen", "3"),
                (WHERE_LABEL, "Heelr / 1"),
            ],
        ),
        4,
    );

    assert!(!tracker.take_new_verdict());
}

#[test]
fn take_new_verdict_ignores_a_verdict_the_snapshot_already_showed() {
    let mut tracker = Tracker::default();
    let mut labelled = drover("t1");
    labelled
        .labels
        .insert(VERDICT_LABEL.to_string(), "2".to_string());

    tracker.hear(Event::Snapshot(vec![labelled]), 1);
    let at_the_snapshot = tracker.take_new_verdict();
    tracker.hear(drover_relabelled("t1", &[(VERDICT_LABEL, "2")]), 2);
    let after = tracker.take_new_verdict();

    assert!(
        !at_the_snapshot,
        "the watcher reads verdicts at a snapshot anyway"
    );
    assert!(!after, "the label is as the snapshot showed it");
}

#[test]
fn take_new_verdict_counts_a_label_on_a_drover_that_came_back() {
    let mut tracker = Tracker::default();
    tracker.hear(Event::Snapshot(vec![drover("t1")]), 1);
    tracker.hear(drover_relabelled("t1", &[(VERDICT_LABEL, "2")]), 2);
    tracker.take_new_verdict();
    tracker.hear(removed("t1"), 3);
    tracker.hear(Event::Created(drover("t1")), 4);

    tracker.hear(drover_relabelled("t1", &[(VERDICT_LABEL, "2")]), 5);

    assert!(tracker.take_new_verdict());
}
