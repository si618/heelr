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

/// The `heelr.verdict` label `t2` gets for submission S1, made at 9, in the review of `repo`.
fn labelled_s1(repo: &TempDir) -> Vec<(String, String)> {
    vec![("t2".to_string(), format!("{}:S1:9", name_of(repo)))]
}

#[test]
fn submit_labels_the_drover_with_the_review_the_submission_and_its_time() {
    let (_state, repo, space) = commented();
    let hc = with_drover();

    submit_as(&hc, &space, &repo, Verdict::Approve).unwrap();

    assert_eq!(verdict_labels(&hc), labelled_s1(&repo));
}

#[test]
fn verdict_value_differs_for_two_submissions_made_in_the_same_millisecond() {
    let (_state, repo, space) = commented();
    let first = submit_as(&with_drover(), &space, &repo, Verdict::RequestChanges).unwrap();
    let second = Submission {
        id: "S2".to_string(),
        ..first.submission.clone()
    };

    let values = [
        verdict_value("work", &first.submission),
        verdict_value("work", &second),
        verdict_value("other", &first.submission),
    ];

    assert_eq!(values, ["work:S1:9", "work:S2:9", "other:S1:9"]);
}

#[test]
fn submit_says_which_drover_it_labelled() {
    let (_state, repo, space) = commented();

    let submitted = submit_as(&with_drover(), &space, &repo, Verdict::Approve).unwrap();

    assert_eq!(
        submitted.drover_label,
        Some(DroverLabel::Labelled {
            address: "t2".to_string()
        })
    );
}

#[test]
fn submit_labels_the_drover_of_an_approval_that_sends_nobody_a_line() {
    let (_state, repo, space) = reviewed();
    deliver(&space, "fix-anchors", repo.path(), 0);
    let hc = with_drover();

    submit_as(&hc, &space, &repo, Verdict::Approve).unwrap();

    assert_eq!(hc.sent.borrow().len(), 0);
    assert_eq!(verdict_labels(&hc), labelled_s1(&repo));
}

#[test]
fn submit_finds_the_drover_in_the_listing_that_reached_the_worker() {
    let (_state, repo, space) = commented();
    let hc = with_drover();

    submit_as(&hc, &space, &repo, Verdict::RequestChanges).unwrap();

    assert_eq!(hc.listings.get(), 1);
    assert_eq!(verdict_labels(&hc), labelled_s1(&repo));
}

#[test]
fn submit_labels_the_drover_for_a_comment_because_it_sends_its_worker_something() {
    let (_state, repo, space) = commented();
    let hc = with_drover();

    let submitted = submit_as(&hc, &space, &repo, Verdict::Comment).unwrap();

    assert_eq!(verdict_labels(&hc).len(), 1);
    assert!(
        matches!(submitted.drover_label, Some(DroverLabel::Labelled { .. })),
        "{:?}",
        submitted.drover_label
    );
}

#[test]
fn submit_labels_the_drover_for_a_verdict_the_round_already_has_for_what_it_sends() {
    let (_state, repo, space) = commented();
    submit_as(&with_drover(), &space, &repo, Verdict::RequestChanges).unwrap();
    comment_on(&space, &repo, 1, "and this");
    let hc = with_drover();

    submit_as(&hc, &space, &repo, Verdict::RequestChanges).unwrap();

    assert_eq!(verdict_labels(&hc).len(), 1);
}

#[test]
fn submit_labels_nothing_in_a_space_with_no_drover() {
    let (_state, repo, space) = commented();
    let hc = with_worker();

    submit_as(&hc, &space, &repo, Verdict::Approve).unwrap();

    assert_eq!(verdict_labels(&hc), []);
}

#[test]
fn submit_says_a_space_had_no_drover_to_label() {
    let (_state, repo, space) = commented();

    let submitted = submit_as(&with_worker(), &space, &repo, Verdict::Approve).unwrap();

    assert_eq!(submitted.drover_label, Some(DroverLabel::NoDrover));
}

#[test]
fn submit_says_nothing_more_in_a_space_with_no_drover() {
    let (_state, repo, space) = commented();

    let submitted = submit_as(&with_worker(), &space, &repo, Verdict::Approve).unwrap();

    assert_eq!(submitted.to_text(), submit_as_text(Verdict::Approve));
}

#[test]
fn submit_keeps_the_verdict_for_the_heartbeat_in_a_space_with_no_drover() {
    let (_state, repo, space) = commented();

    submit_as(&with_worker(), &space, &repo, Verdict::Approve).unwrap();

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

#[test]
fn submit_says_why_the_drover_could_not_be_labelled() {
    let (_state, repo, space) = commented();
    let hc = with_drover();
    hc.refuse_label.set(true);

    let submitted = submit_as(&hc, &space, &repo, Verdict::Approve).unwrap();

    let Some(DroverLabel::Failed { reason }) = &submitted.drover_label else {
        panic!("{:?}", submitted.drover_label);
    };
    let second_line = submitted
        .to_text()
        .lines()
        .nth(1)
        .unwrap_or_default()
        .to_string();
    assert_eq!(
        second_line,
        format!(
            "the drover wasn't told at once, so the watcher tells it at its next heartbeat: {reason}"
        )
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
