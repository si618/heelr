//! What the log keeps of a submission, and the lines that say it.

use std::assert_matches;

use super::*;

#[test]
fn pending_before_lists_an_earlier_round_s_comments_until_a_submission_sends_them() {
    let (_state, repo, space) = commented();
    fs::write(repo.path().join("work.txt"), "alpha\nbeta\ngamma\n").unwrap();
    review::start(&space, "sp1", repo.path(), None, 6).unwrap();
    comment_on(&space, &repo, 3, "why gamma");
    let name = name_of(&repo);
    let ids = |n| -> Vec<String> {
        let pending = pending_before(&space, &name, n).unwrap();
        pending.into_iter().map(|comment| comment.id).collect()
    };

    let (on_one, on_two) = (ids(1), ids(2));
    submit_as(&with_worker(), &space, &repo, Verdict::Comment).unwrap();
    let once_sent = ids(2);

    assert_eq!(on_one, [] as [&str; 0]);
    assert_eq!(on_two, ["C1"]);
    assert_eq!(once_sent, [] as [&str; 0]);
}

#[test]
fn submission_round_trips_through_the_log_with_its_record_name() {
    let (_state, repo, space) = commented();
    submit_as(&with_worker(), &space, &repo, Verdict::RequestChanges).unwrap();

    let log = fs::read_to_string(space.threads(&name_of(&repo)).path()).unwrap();
    let line = log.lines().last().unwrap();

    assert_eq!(
        line,
        r#"{"record":"submission","id":"S1","round":1,"at":9,"verdict":"request-changes","body":null,"comments":["C1"],"marks":[],"follow_ups":[],"agreed":[]}"#
    );
}

#[test]
fn verdict_reads_each_name_and_refuses_another() {
    let read = Verdict::NAMES.map(|name| name.parse::<Verdict>().unwrap());
    let refused = "reject".parse::<Verdict>().unwrap_err();

    assert_eq!(
        read,
        [Verdict::RequestChanges, Verdict::Comment, Verdict::Approve]
    );
    assert_eq!(
        refused,
        "`reject` isn't one of request-changes, comment, approve"
    );
}

#[test]
fn submission_line_names_the_verdict_the_comments_and_the_body() {
    let submission = Submission {
        id: "S2".to_string(),
        round: 3,
        at: 1,
        verdict: Verdict::Comment,
        body: Some("two\nlines".to_string()),
        comments: vec!["C1".to_string(), "C4".to_string()],
        marks: vec!["C2".to_string()],
        follow_ups: Vec::new(),
        agreed: Vec::new(),
    };

    let followed = |comments: &[&str], marks: &[&str]| Submission {
        comments: comments.iter().map(ToString::to_string).collect(),
        marks: marks.iter().map(ToString::to_string).collect(),
        follow_ups: vec!["C3".to_string()],
        agreed: Vec::new(),
        body: None,
        ..submission.clone()
    };

    assert_eq!(
        submission.to_line(),
        "S2 commented on round 3, with C1, C4, and your marks on C2: two lines"
    );
    assert_eq!(
        followed(&[], &["C2"]).to_line(),
        "S2 commented on round 3, with your marks on C2, and your follow-ups on C3"
    );
    assert_eq!(
        followed(&["C1"], &[]).to_line(),
        "S2 commented on round 3, with C1, and your follow-ups on C3"
    );
    assert_eq!(
        followed(&[], &[]).to_line(),
        "S2 commented on round 3, with your follow-ups on C3"
    );
}

#[test]
fn submitted_says_who_sends_a_round_that_waits_for_a_blocked_worker() {
    let (_state, repo, space) = commented();
    let unwatched = crate::waiting::fixture::with_blocked_worker();
    let mut watched = crate::waiting::fixture::with_blocked_worker();
    watched.terminals.push(crate::hc::fake::terminal(
        "t4",
        &[
            (crate::hc::SPACE_LABEL, "sp1"),
            (crate::hc::ROLE_LABEL, "watch"),
        ],
    ));

    let alone = submit_as(&unwatched, &space, &repo, Verdict::RequestChanges).unwrap();
    comment_on(&space, &repo, 1, "and this");
    let followed = submit_as(&watched, &space, &repo, Verdict::Comment).unwrap();

    assert_eq!(
        alone.to_text(),
        "submitted S1 asked for changes on round 1, with C1\n\
             run `fix-anchors` is blocked in terminal t3, so it wasn't sent yet: the space has no watcher to send it once the worker isn't blocked, and `heelr up` starts one"
    );
    assert_eq!(
        followed.to_text(),
        "submitted S2 commented on round 1, with C2\n\
             run `fix-anchors` is blocked in terminal t3, so it wasn't sent yet: the space's watcher sends it once the worker isn't blocked"
    );
}

/// A review whose round 1 reads the work of the run `fix-anchors`, with nothing pending.
fn delivered() -> (TempDir, TempDir, Space) {
    let (state, repo, space) = reviewed();
    deliver(&space, "fix-anchors", repo.path(), 0);
    (state, repo, space)
}

fn with_body(verdict: Verdict, body: &str) -> Said {
    Said {
        body: Some(body.to_string()),
        ..saying(verdict)
    }
}

/// The submissions whose verdict waits for the watcher to make news of it.
fn untold_ids(space: &Space) -> Vec<String> {
    let untold = verdicts::untold(space).unwrap();
    untold.into_iter().map(|kept| kept.submission).collect()
}

#[test]
fn submit_refuses_an_approval_that_repeats_one_and_says_nothing() {
    let (_state, repo, space) = delivered();
    let hc = with_worker();
    submit_as(&hc, &space, &repo, Verdict::Approve).unwrap();

    let again = submit_as(&hc, &space, &repo, Verdict::Approve).unwrap_err();

    assert_eq!(
        format!("{again:#}"),
        "say something with `--body` to send the worker more, or give another verdict: you already approved round 1, in submission S1, so nothing was submitted"
    );
    let ids: Vec<String> = logged(&space, &repo).into_iter().map(|s| s.id).collect();
    assert_eq!(ids, ["S1"]);
    assert_eq!(untold_ids(&space), ["S1"]);
}

#[test]
fn submit_sends_a_repeated_verdict_that_says_something_and_records_it_for_what_it_sends() {
    let (_state, repo, space) = delivered();
    let hc = with_worker();
    let first = submit_as(&hc, &space, &repo, Verdict::Approve).unwrap();

    let said = with_body(Verdict::Approve, "and thanks");
    let again = submit(&hc, &space, "sp1", repo.path(), said, 9).unwrap();

    assert_eq!(first.repeats, None);
    assert_eq!(again.repeats.as_deref(), Some("S1"));
    assert_eq!(again.submission.id, "S2");
    assert_eq!(hc.sent.borrow().len(), 1, "the worker is sent S2's line");
    assert_eq!(untold_ids(&space), ["S1", "S2"]);
    assert_eq!(
        again.to_text().lines().nth(1),
        Some(
            "submission S1 already approved round 1, so only what this one sends is news of its run"
        )
    );
}

#[test]
fn submit_records_a_repeated_request_for_changes_for_what_it_sends() {
    let (_state, repo, space) = delivered();
    let hc = with_worker();
    let ask = |body| {
        let said = with_body(Verdict::RequestChanges, body);
        submit(&hc, &space, "sp1", repo.path(), said, 9).unwrap()
    };

    let (first, again) = (ask("rename it"), ask("and add a test"));

    assert_eq!(first.repeats, None);
    assert_eq!(again.repeats.as_deref(), Some("S1"));
    assert_eq!(untold_ids(&space), ["S1", "S2"]);
}

#[test]
fn submit_records_a_verdict_that_differs_from_the_one_the_round_has() {
    let (_state, repo, space) = delivered();
    let hc = with_worker();
    let give = |said| submit(&hc, &space, "sp1", repo.path(), said, 9).unwrap();
    give(saying(Verdict::Approve));
    give(with_body(Verdict::Comment, "one thought"));

    let changes = give(with_body(
        Verdict::RequestChanges,
        "on reflection, rename it",
    ));
    let approved = give(saying(Verdict::Approve));

    assert_eq!(changes.repeats, None);
    assert_eq!(approved.repeats, None);
    assert_eq!(untold_ids(&space), ["S1", "S2", "S3", "S4"]);
}

#[test]
fn submit_passes_over_a_comment_when_it_looks_for_the_verdict_a_round_has() {
    let (_state, repo, space) = delivered();
    let hc = with_worker();
    submit_as(&hc, &space, &repo, Verdict::Approve).unwrap();
    let said = with_body(Verdict::Comment, "one thought");
    submit(&hc, &space, "sp1", repo.path(), said, 9).unwrap();

    let again = submit_as(&hc, &space, &repo, Verdict::Approve).unwrap_err();

    assert_matches!(again.downcast_ref::<Error>(), Some(Error::SubmitRepeats { round: 1, submission }) if submission == "S1");
}

#[test]
fn submit_takes_an_approval_of_a_later_round_than_the_one_approved() {
    let (_state, repo, space) = delivered();
    let hc = with_worker();
    submit_as(&hc, &space, &repo, Verdict::Approve).unwrap();
    fs::write(repo.path().join("work.txt"), "alpha\nbeta\ngamma\n").unwrap();
    review::start(&space, "sp1", repo.path(), None, 6).unwrap();

    let later = submit_as(&hc, &space, &repo, Verdict::Approve).unwrap();

    assert_eq!(later.submission.round, 2);
    assert_eq!(later.repeats, None);
    assert_eq!(untold_ids(&space), ["S1", "S2"]);
}
