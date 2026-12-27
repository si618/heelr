//! What the log keeps of a submission, the lines that say it, and the finish lists it
//! refuses.

use std::assert_matches;

use super::*;
use crate::findings::fixture::reply_as_asked;
use crate::verdicts;

/// A review whose round 1 reads the work of the run `fix-anchors`, with nothing said.
fn delivered() -> (TempDir, TempDir, Space) {
    let (state, repo, space) = reviewed();
    deliver(&space, "fix-anchors", repo.path(), 0);
    (state, repo, space)
}

#[test]
fn submission_is_logged_under_its_record_name_with_what_went() {
    let (_state, repo, space) = commented();
    submit_as(&with_worker(), &space, &repo, Finish::Send).unwrap();

    let log = fs::read_to_string(space.threads(&name_of(&repo)).path()).unwrap();

    assert_eq!(
        log.lines().last().unwrap(),
        r#"{"record":"submission","id":"S1","round":1,"at":9,"finish":"send","comments":["C1"],"decisions":[]}"#
    );
}

#[test]
fn submission_reads_a_line_from_before_the_engineer_decided_threads() {
    let line = r#"{"record":"submission","id":"S1","round":1,"at":9,"verdict":"request-changes","body":"rename\nit","comments":["C1"],"marks":["C2"],"follow_ups":["F3"],"agreed":["F4"]}"#;

    let entry: Entry = serde_json::from_str(line).unwrap();

    let Entry::Submission(submission) = entry else {
        panic!("{entry:?}");
    };
    assert_eq!(submission.finish, Finish::Send);
    assert_eq!(
        submission.to_line(),
        "S1 asked for fixes on round 1, with C1, and your marks on C2, and your follow-ups on F3, and the changes its worker agreed to on F4: rename it"
    );
}

#[test]
fn submit_refuses_a_list_that_changed_since_it_was_read() {
    let (_state, repo, space) = commented();
    let hc = with_worker();
    let seen = finish::of(&space, repo.path()).unwrap().stamp;
    comment_on(&space, &repo, 1, "and this");

    let refused = submit(&hc, &space, "sp1", repo.path(), Verdict::Send, &seen, 9).unwrap_err();

    assert_eq!(
        format!("{refused:#}"),
        "read what goes with `heelr review finish`: the review changed since you read its finish list, so nothing was sent"
    );
    assert_eq!(logged(&space, &repo), []);
    assert_eq!(*hc.sent.borrow(), []);
}

#[test]
fn submit_refuses_a_list_whose_waiting_fix_got_another_suggestion() {
    let (_state, repo, space) = commented();
    let hc = with_worker();
    submit_as(&hc, &space, &repo, Finish::Send).unwrap();
    let suggest = |words: &str, at| {
        let suggests = crate::findings::Proposal::WillChange;
        reply_as_asked(&space, repo.path(), "C1", suggests, words, at).unwrap();
    };
    suggest("call it `total`", 7);
    let fix = Some((crate::record::Action::Fix, None, None));
    crate::decisions::decide(&space, repo.path(), "C1", fix, 8).unwrap();
    suggest("call it `sum`", 9);
    let seen = finish::of(&space, repo.path()).unwrap();

    suggest("delete it", 10);
    let now = finish::of(&space, repo.path()).unwrap();
    let refused = submit(
        &hc,
        &space,
        "sp1",
        repo.path(),
        Verdict::Send,
        &seen.stamp,
        11,
    );

    // Nothing the list shows says that the fix would send another suggestion.
    assert_eq!(now.groups, seen.groups);
    assert!(refused.is_err());
    assert_eq!(logged(&space, &repo).len(), 1);
}

#[test]
fn submit_does_only_what_the_lists_button_does() {
    let (_state, repo, space) = commented();
    let (_other_state, other, clean) = delivered();
    let hc = with_worker();

    let approved = submit_as(&hc, &space, &repo, Finish::Approve).unwrap_err();
    let sent = submit_as(&hc, &clean, &other, Finish::Send).unwrap_err();

    assert_matches!(
        approved.downcast_ref::<Error>(),
        Some(Error::NotThatFinish { fits: Some(fits), .. }) if fits == "Send 1 fix"
    );
    assert_matches!(
        sent.downcast_ref::<Error>(),
        Some(Error::NotThatFinish { fits: Some(fits), .. }) if fits == "Approve round 1"
    );
    assert_eq!(logged(&space, &repo), []);
}

#[test]
fn submit_refuses_to_approve_a_round_twice_with_nothing_new() {
    let (_state, repo, space) = delivered();
    let hc = with_worker();
    submit_as(&hc, &space, &repo, Finish::Approve).unwrap();

    let again = submit_as(&hc, &space, &repo, Finish::Approve).unwrap_err();

    assert_eq!(
        format!("{again:#}"),
        "read what goes with `heelr review finish`: nothing was sent: You approved round 1, in submission S1"
    );
    assert_eq!(logged(&space, &repo).len(), 1);
}

#[test]
fn submit_approves_a_later_round_and_records_each_for_the_watcher() {
    let (_state, repo, space) = delivered();
    let hc = with_worker();
    submit_as(&hc, &space, &repo, Finish::Approve).unwrap();
    fs::write(repo.path().join("work.txt"), "alpha\nbeta\ngamma\n").unwrap();
    review::start(&space, "sp1", repo.path(), None, 6).unwrap();

    let later = submit_as(&hc, &space, &repo, Finish::Approve).unwrap();

    assert_eq!(later.submission.round, 2);
    let untold = verdicts::untold(&space).unwrap();
    let told: Vec<&str> = untold.iter().map(|kept| kept.submission.as_str()).collect();
    assert_eq!(told, ["S1", "S2"]);
}

#[test]
fn submitted_says_who_sends_a_round_that_waits_for_a_blocked_worker() {
    let (_state, repo, space) = commented();
    let unwatched = waiting::fixture::with_blocked_worker();
    let mut watched = waiting::fixture::with_blocked_worker();
    let labels = [
        (crate::hc::SPACE_LABEL, "sp1"),
        (crate::hc::ROLE_LABEL, "watch"),
    ];
    watched
        .terminals
        .push(crate::hc::fake::terminal("t4", &labels));

    let alone = submit_as(&unwatched, &space, &repo, Finish::Send).unwrap();
    comment_on(&space, &repo, 1, "and this");
    let followed = submit_as(&watched, &space, &repo, Finish::Send).unwrap();

    assert_eq!(
        alone.to_text(),
        "submission S1 asked for fixes on round 1, with C1\n\
             run `fix-anchors` is blocked in terminal t3, so it wasn't sent yet: the space has no watcher to send it once the worker isn't blocked, and `heelr up` starts one"
    );
    assert_eq!(
        followed.to_text(),
        "submission S2 asked for fixes on round 1, with C2\n\
             run `fix-anchors` is blocked in terminal t3, so it wasn't sent yet: the space's watcher sends it once the worker isn't blocked"
    );
}
