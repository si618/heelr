//! The `heelr.verdict` label a submission sets on the space's drover, so the watcher tells
//! the drover of the verdict without waiting for a heartbeat.

use super::*;
use crate::hc::fake::terminal;
use crate::hc::{ROLE_LABEL, SPACE_LABEL, VERDICT_LABEL};
use crate::verdicts;

/// The engineer's shell, the worker of `fix-anchors` in `t3`, and the drover in `t2`.
fn with_drover() -> FakeHc {
    let mut hc = with_worker();
    let drover = [(SPACE_LABEL, "sp1"), (ROLE_LABEL, Role::Drover.as_str())];
    hc.terminals.push(terminal("t2", &drover));
    hc
}

/// The `heelr.verdict` labels `hc` was asked to set, by address and value.
fn verdict_labels(hc: &FakeHc) -> Vec<(String, String)> {
    hc.labelled
        .borrow()
        .iter()
        .filter(|(_, key, _)| key == VERDICT_LABEL)
        .map(|(address, _, value)| (address.clone(), value.clone()))
        .collect()
}

/// The `heelr.verdict` label a submission `id` of the review of `repo` sets on the drover
/// in `t2`.
fn labelled_for(repo: &TempDir, id: &str) -> (String, String) {
    ("t2".to_string(), format!("9/{}/{id}", name_of(repo)))
}

#[test]
fn submit_labels_the_drover_with_the_time_the_review_and_the_id_of_a_verdict_it_records() {
    let (_state, repo, space) = commented();
    let hc = with_drover();

    submit_as(&hc, &space, &repo, Verdict::Approve).unwrap();

    assert_eq!(verdict_labels(&hc), [labelled_for(&repo, "S1")]);
}

#[test]
fn submit_labels_the_drover_anew_for_a_second_verdict_in_the_same_millisecond() {
    let (_state, repo, space) = commented();
    let hc = with_drover();

    submit_as(&hc, &space, &repo, Verdict::RequestChanges).unwrap();
    submit_as(&hc, &space, &repo, Verdict::Approve).unwrap();

    let labels = verdict_labels(&hc);
    assert_eq!(labels.len(), 2, "{labels:?}");
    assert_ne!(
        labels[0].1, labels[1].1,
        "the watcher reads verdicts only when the label's value changes"
    );
}

#[test]
fn verdict_label_differs_for_two_reviews_that_give_one_id_in_the_same_millisecond() {
    let one = verdict_label("anchors", "S1", 9);

    let other = verdict_label("links", "S1", 9);

    assert_ne!(one, other);
}

#[test]
fn submit_labels_the_drover_of_an_approval_that_sends_nobody_a_line() {
    let (_state, repo, space) = reviewed();
    deliver(&space, "fix-anchors", repo.path(), 0);
    let hc = with_drover();

    submit_as(&hc, &space, &repo, Verdict::Approve).unwrap();

    assert_eq!(hc.sent.borrow().len(), 0);
    assert_eq!(verdict_labels(&hc), [labelled_for(&repo, "S1")]);
}

#[test]
fn submit_finds_the_drover_in_the_listing_that_reached_the_worker() {
    let (_state, repo, space) = commented();
    let hc = with_drover();

    submit_as(&hc, &space, &repo, Verdict::RequestChanges).unwrap();

    assert_eq!(hc.listings.get(), 1);
    assert_eq!(verdict_labels(&hc), [labelled_for(&repo, "S1")]);
}

#[test]
fn submit_labels_no_drover_for_a_submission_that_only_comments() {
    let (_state, repo, space) = commented();
    let hc = with_drover();

    submit_as(&hc, &space, &repo, Verdict::Comment).unwrap();

    assert_eq!(verdict_labels(&hc), []);
}

#[test]
fn submit_labels_no_drover_for_a_verdict_the_round_already_has() {
    let (_state, repo, space) = commented();
    submit_as(&with_drover(), &space, &repo, Verdict::RequestChanges).unwrap();
    comment_on(&space, &repo, 1, "and this");
    let hc = with_drover();

    submit_as(&hc, &space, &repo, Verdict::RequestChanges).unwrap();

    assert_eq!(verdict_labels(&hc), []);
}

#[test]
fn submit_labels_nothing_in_a_space_with_no_drover() {
    let (_state, repo, space) = commented();
    let hc = with_worker();

    submit_as(&hc, &space, &repo, Verdict::Approve).unwrap();

    assert_eq!(verdict_labels(&hc), []);
}

#[test]
fn submit_says_the_same_in_a_space_with_no_drover() {
    let (_state, repo, space) = commented();
    let hc = with_worker();

    let submitted = submit_as(&hc, &space, &repo, Verdict::Approve).unwrap();

    assert_eq!(submitted.to_text(), submit_as_text(Verdict::Approve));
}

#[test]
fn submit_keeps_a_verdict_in_a_space_with_no_drover() {
    let (_state, repo, space) = commented();
    let hc = with_worker();

    submit_as(&hc, &space, &repo, Verdict::Approve).unwrap();

    let untold = verdicts::untold(&space).unwrap();
    assert_eq!(
        untold.len(),
        1,
        "the watcher reads it at its next heartbeat"
    );
}

#[test]
fn submit_keeps_a_verdict_when_the_drover_cannot_be_labelled() {
    let (_state, repo, space) = commented();
    let hc = with_drover();
    hc.refuse_label.set(true);

    let submitted = submit_as(&hc, &space, &repo, Verdict::Approve);

    assert!(submitted.is_ok(), "{submitted:?}");
    let untold = verdicts::untold(&space).unwrap();
    assert_eq!(
        untold.len(),
        1,
        "the watcher reads it at its next heartbeat"
    );
}

/// What a submission of `verdict` on round 1 with C1 says, as a space with a drover has
/// it said, so a space without one can be shown to say the same.
fn submit_as_text(verdict: Verdict) -> String {
    let (_state, repo, space) = commented();
    submit_as(&with_drover(), &space, &repo, verdict)
        .unwrap()
        .to_text()
}
