//! Who a submission reaches: the worker's line, a worker started again, and a round kept
//! for a blocked worker.

use std::assert_matches;

use super::*;
use crate::error::error_of;

/// How many things still wait to be sent.
fn waits_to_go(space: &Space, repo: &TempDir) -> usize {
    finish::of(space, repo.path()).unwrap().groups[0]
        .items
        .len()
}

#[test]
fn submit_sends_the_worker_a_line_that_names_the_file_it_wrote() {
    let (_state, repo, space) = commented();
    let hc = with_worker();

    let submitted = submit_as(&hc, &space, &repo, Finish::Send).unwrap();

    let path = space.submission(&name_of(&repo), "S1");
    let sent = Sent {
        run: "fix-anchors".to_string(),
        address: "t3".to_string(),
        reached: Reached::Live,
        line_sent: true,
        reason: None,
        turn: 1,
    };
    assert_eq!(submitted.sent, Some(sent));
    assert_eq!(submitted.path.as_deref(), Some(path.as_path()));
    let line = format!(
        "The engineer reviewed round 1 of your work and asks for fixes. Run `heelr review read --submission S1` in {}, and follow it.",
        crate::git::root(repo.path()).unwrap().display()
    );
    assert_eq!(*hc.sent.borrow(), [("t3".to_string(), line)]);
    let written = fs::read_to_string(path).unwrap();
    assert!(
        written.contains(
            "### C1: `work.txt:2`\n\nThe engineer said:\n\nname this\n\n```\nbeta\n```\n"
        ),
        "{written}"
    );
    assert!(written.contains("and asks for fixes."), "{written}");
    assert!(
        written.contains("**Fix each thread under Fix.**"),
        "{written}"
    );
}

#[test]
fn submit_refuses_settings_heelr_cannot_read_and_sends_nothing() {
    let (state, repo, space) = commented();
    let seen = finish::of(&space, repo.path()).unwrap().stamp;
    let file = state.path().join("settings.json");
    fs::write(&file, r#"{"news": {"days": 0}}"#).unwrap();
    let space = space.with_settings(Some(file));
    let hc = with_worker();

    let submitted = submit(&hc, &space, "sp1", repo.path(), Verdict::Send, &seen, 9);

    assert_matches!(error_of(&submitted), Some(Error::Settings { .. }));
    assert_eq!(logged(&space, &repo), []);
    assert_eq!(*hc.sent.borrow(), []);
}

#[test]
fn submit_records_the_time_just_before_the_line_goes() {
    let (_state, repo, space) = commented();
    let seen = finish::of(&space, repo.path()).unwrap().stamp;
    let hc = with_worker();
    // The time is how often the space was listed, which finds the worker.
    let clock = || u64::from(hc.listings.get());

    let sent = submit(&hc, &space, "sp1", repo.path(), Verdict::Send, &seen, clock).unwrap();

    assert_eq!(sent.submission.at, 1);
}

#[test]
fn submit_lists_the_space_once_to_reach_a_live_worker() {
    let (_state, repo, space) = commented();
    let hc = with_worker();

    submit_as(&hc, &space, &repo, Finish::Send).unwrap();

    // Each listing is an `hc ls` of about 50 ms, before the worker is sent its line.
    assert_eq!(hc.listings.get(), 1);
    assert_eq!(hc.sent.borrow().len(), 1);
}

#[test]
fn submit_records_an_approval_that_says_nothing_and_sends_nobody_a_line() {
    let (_state, repo, space) = reviewed();
    deliver(&space, "fix-anchors", repo.path(), 0);
    let hc = with_worker();

    let submitted = submit_as(&hc, &space, &repo, Finish::Approve).unwrap();

    assert_eq!((&submitted.path, &submitted.sent), (&None, &None));
    assert_eq!(logged(&space, &repo).len(), 1);
    assert!(!space.submission(&name_of(&repo), "S1").exists());
    assert_eq!(hc.sent.borrow().len(), 0);
    assert_eq!(submitted.to_text(), "submission S1 approved round 1");
}

#[test]
fn submit_writes_the_file_and_sends_nobody_a_line_when_no_run_was_delivered() {
    let (_state, repo, space) = reviewed();
    comment_on(&space, &repo, 2, "name this");
    let hc = with_worker();

    let submitted = submit_as(&hc, &space, &repo, Finish::Send).unwrap();

    assert_eq!(submitted.sent, None);
    assert!(space.submission(&name_of(&repo), "S1").exists());
    assert_eq!(logged(&space, &repo).len(), 1);
    assert_eq!(hc.sent.borrow().len(), 0);
    assert_eq!(
        submitted.to_text(),
        format!(
            "submission S1 asked for fixes on round 1, with C1\nno run is open in {}, so no worker was sent it: `heelr review read --submission S1` prints it",
            name_of(&repo)
        )
    );
}

#[test]
fn submit_starts_a_worker_whose_terminal_ended_again() {
    let (_state, repo, space) = commented();
    let hc = without_worker();

    let submitted = submit_as(&hc, &space, &repo, Finish::Send).unwrap();

    let sent = submitted.sent.as_ref().unwrap();
    assert_eq!(sent.reached, Reached::Fresh);
    let launched = hc.launched.borrow();
    assert_eq!(launched.len(), 1);
    assert!(
        launched[0]
            .task
            .contains("Run `heelr review read --submission S1`"),
        "{:?}",
        launched[0]
    );
    assert_eq!(
        submitted.to_text(),
        format!(
            "submission S1 asked for fixes on round 1, with C1\nsent to run `fix-anchors` in terminal {}, which Heelr started again with a new session",
            sent.address
        )
    );
}

#[test]
fn submit_leaves_nothing_submitted_when_the_worker_cannot_take_it() {
    let (_state, repo, space) = commented();
    let mut starting = without_worker();
    starting.terminals.push(Detail {
        turn: 0,
        ..stopped("t3", "fix-anchors")
    });
    let mut left = without_worker();
    left.terminals.push(stopped("t3", "fix-anchors"));

    let early = submit_as(&starting, &space, &repo, Finish::Send).unwrap_err();
    let shell = submit_as(&left, &space, &repo, Finish::Send).unwrap_err();

    assert_eq!(
        format!("{early:#}"),
        "run `heelr review send` again once the worker reports: the worker of run `fix-anchors` is still starting, so nothing was sent"
    );
    assert_eq!(
        format!("{shell:#}"),
        "end that terminal with `hc kill t3`, then run `heelr review send` again, and Heelr starts the worker again: the agent of run `fix-anchors` left terminal t3 for a shell"
    );
    assert_eq!(logged(&space, &repo), []);
    assert!(!space.submission(&name_of(&repo), "S1").exists());
    assert_eq!(waits_to_go(&space, &repo), 1);
}

#[test]
fn submit_leaves_nothing_submitted_when_the_line_cannot_be_sent() {
    let (_state, repo, space) = commented();
    let hc = with_worker();
    hc.refuse_send.set(true);
    let before = fs::read_to_string(space.threads(&name_of(&repo)).path()).unwrap();

    let refused = submit_as(&hc, &space, &repo, Finish::Send).unwrap_err();

    assert_matches!(
        refused.downcast_ref::<Error>(),
        Some(Error::HcFailed { .. })
    );
    let after = fs::read_to_string(space.threads(&name_of(&repo)).path()).unwrap();
    assert_eq!(after, before);
    assert!(!space.submission(&name_of(&repo), "S1").exists());
    assert_eq!(waits_to_go(&space, &repo), 1);
}

#[test]
fn submit_keeps_a_round_for_a_blocked_worker_and_sends_nothing() {
    let (_state, repo, space) = commented();
    let hc = crate::waiting::fixture::with_blocked_worker();

    let submitted = submit_as(&hc, &space, &repo, Finish::Send).unwrap();

    let waits = Waits {
        run: "fix-anchors".to_string(),
        address: "t3".to_string(),
        watched: false,
    };
    assert_eq!((&submitted.sent, &submitted.waits), (&None, &Some(waits)));
    assert_eq!(*hc.sent.borrow(), []);
    assert_eq!(logged(&space, &repo).len(), 1);
    let kept = Waiting {
        worktree: name_of(&repo),
        root: crate::git::root(repo.path()).unwrap(),
        submission: "S1".to_string(),
        round: 1,
        run: "fix-anchors".to_string(),
        pointer: crate::waiting::fixture::pointer(&repo),
        at: 9,
    };
    assert_eq!(waiting::waiting(&space).unwrap(), [kept]);
    let written = fs::read_to_string(space.submission(&name_of(&repo), "S1")).unwrap();
    assert!(written.contains("### C1: `work.txt:2`"), "{written}");
}

#[test]
fn submit_keeps_nothing_for_a_worker_that_is_not_blocked() {
    let (_state, repo, space) = commented();

    let submitted = submit_as(&with_worker(), &space, &repo, Finish::Send).unwrap();

    assert_eq!(submitted.waits, None);
    assert_eq!(waiting::waiting(&space).unwrap(), []);
}

/// Records that `heelr run done` ended the run `fix-anchors`.
fn done(space: &Space) {
    space
        .news()
        .append(&crate::watch::News {
            at: 8,
            kind: crate::watch::Kind::Done,
            run: "fix-anchors".to_string(),
            address: "t3".to_string(),
            detail: None,
        })
        .unwrap();
}

#[test]
fn submit_writes_a_submission_for_a_run_that_is_done_and_starts_no_worker() {
    let (_state, repo, space) = commented();
    done(&space);
    let hc = without_worker();

    let submitted = submit_as(&hc, &space, &repo, Finish::Send).unwrap();

    assert_eq!(submitted.sent, None);
    assert_eq!(submitted.waits, None);
    assert_eq!(
        hc.launched.borrow().len(),
        0,
        "a run that's done started again"
    );
    assert!(space.submission(&name_of(&repo), "S1").exists());
    assert_eq!(crate::verdicts::untold(&space).unwrap(), []);
}

#[test]
fn submit_sends_nothing_to_a_done_runs_worker_that_is_still_live() {
    let (_state, repo, space) = commented();
    done(&space);
    let hc = with_worker();

    let submitted = submit_as(&hc, &space, &repo, Finish::Send).unwrap();

    assert_eq!(submitted.sent, None);
    assert_eq!(hc.sent.borrow().len(), 0);
}
