use tempfile::TempDir;

use super::*;
use crate::comments::{self, Said};
use crate::decisions::{self, Action};
use crate::findings::{self, Proposal, Reviewer, Severity};
use crate::fixes::fixture::with_worker;
use crate::reviewer::fixture::name_of;
use crate::submit::fixture::{approve, send};
use crate::threads::fixture::{answered, comment, decide, delivered, found, listed, log, reply};
use crate::{ask, review};

/// The ids and the words of the items for the author, then of those not included.
fn sorted(space: &Space, repo: &TempDir) -> [Vec<(String, String)>; 2] {
    let list = of(space, repo.path()).unwrap();
    assert_eq!(list.groups[0].to, Destination::Author);
    assert_eq!(list.groups[1].to, Destination::NotIncluded);
    [0, 1].map(|at| {
        let items = list.groups[at].items.iter();
        items
            .map(|item| (item.id.clone(), item.what.clone()))
            .collect()
    })
}

fn button(space: &Space, repo: &TempDir) -> Option<(bool, String)> {
    let button = of(space, repo.path()).unwrap().button;
    button.map(|button| (button.approves, button.label))
}

fn one(id: &str, what: &str) -> Vec<(String, String)> {
    vec![(id.to_string(), what.to_string())]
}

fn question(space: &Space, repo: &TempDir, on: Option<&str>) {
    let words = Said {
        body: "why?".to_string(),
        ..Said::default()
    };
    ask::ask(
        &with_worker(),
        space,
        "sp1",
        repo.path(),
        on.map(decisions::On::from),
        words,
        6,
    )
    .unwrap();
}

#[test]
fn list_sends_each_fix_and_each_thread_left_and_counts_only_the_fixes() {
    let (_state, repo, space) = found(Severity::Must);
    comment(&space, &repo, "name this");
    comment(&space, &repo, "and\nthis");
    decide(&space, &repo, "F1", Action::Leave);

    let list = of(&space, repo.path()).unwrap();

    let [sends, left] = sorted(&space, &repo);
    let what = |id: &str, what: &str| (id.to_string(), what.to_string());
    assert_eq!(
        sends,
        [
            what("F1", "Leave it"),
            what("C1", "Fix it"),
            what("C2", "Fix it")
        ]
    );
    assert_eq!(left, []);
    assert_eq!(list.groups[0].items[2].claim, "and this");
    assert_eq!(button(&space, &repo), Some((false, "Send 2 fixes".into())));
    assert_eq!(
        list.outcome,
        "The worker makes the fixes and delivers round 2"
    );
}

/// Each action the engineer had before 2026-12-22, by the one that replaces it.
#[test]
fn list_holds_what_each_old_action_became() {
    let (_state, repo, space) = found(Severity::Must);
    decide(&space, &repo, "F1", Action::Fix);
    let agreed_finding = sorted(&space, &repo);

    let (_state, repo, space) = answered(Proposal::WillChange);
    decide(&space, &repo, "C1", Action::Fix);
    let agreed_suggestion = sorted(&space, &repo);

    let (_state, repo, space) = found(Severity::Note);
    decide(&space, &repo, "F1", Action::Leave);
    let settled_note = sorted(&space, &repo);

    let (_state, repo, space) = answered(Proposal::Wontfix);
    question(&space, &repo, Some("C1"));
    let asked_more = sorted(&space, &repo);

    let (_state, repo, space) = delivered();
    comment(&space, &repo, "name this");
    let commented = sorted(&space, &repo);

    assert_eq!(agreed_finding, [one("F1", "Fix it"), vec![]]);
    assert_eq!(agreed_suggestion[0], one("C1", "Fix it"));
    assert_eq!(settled_note, [one("F1", "Leave it"), vec![]]);
    assert_eq!(
        asked_more,
        [vec![], one("C1", "your question has no answer yet")]
    );
    assert_eq!(commented, [one("C1", "Fix it"), vec![]]);
}

#[test]
fn list_gives_the_note_and_the_kind_that_go_with_a_decision() {
    let (_state, repo, space) = found(Severity::Must);
    let choice = Some((
        Action::Leave,
        Some("it's\nfine".to_string()),
        Some("naming".to_string()),
    ));
    decisions::decide(&space, repo.path(), "F1", choice, 8).unwrap();

    let list = of(&space, repo.path()).unwrap();

    assert_eq!(
        list.groups[0].items[0].note.as_deref(),
        Some("it's fine; don't raise this kind again: naming")
    );
}

#[test]
fn stamp_changes_with_white_space_the_list_does_not_show() {
    let (_state, repo, space) = found(Severity::Must);
    comment(&space, &repo, "if ready:\n  go()");
    let note = |words: &str| {
        let choice = Some((Action::Fix, Some(words.to_string()), None));
        decisions::decide(&space, repo.path(), "F1", choice, 8).unwrap();
        of(&space, repo.path()).unwrap()
    };

    let first = note("as\n  this");
    let noted = note("as\n    this");
    comments::edit(&space, repo.path(), "C1", "if ready:\n    go()").unwrap();
    let edited = of(&space, repo.path()).unwrap();

    assert_eq!(noted.groups, first.groups);
    assert_ne!(noted.stamp, first.stamp);
    assert_eq!(edited.groups, noted.groups);
    assert_ne!(edited.stamp, noted.stamp);
}

/// Each way something can be left out, which `Not included` has to show.
#[test]
fn list_says_what_is_not_included_and_why() {
    let left = |space: &Space, repo: &TempDir| sorted(space, repo)[1].clone();

    let (_state, repo, space) = found(Severity::Must);
    let undecided = left(&space, &repo);
    question(&space, &repo, Some("F1"));
    let unanswered = left(&space, &repo);
    reply(&space, &repo, "F1", Proposal::WillChange);
    let suggested = left(&space, &repo);
    decide(&space, &repo, "F1", Action::Fix);
    let decided = left(&space, &repo);
    send(&with_worker(), &space, repo.path(), 9).unwrap();
    let not_made = left(&space, &repo);
    reply(&space, &repo, "F1", Proposal::Fixed);
    let unopened = left(&space, &repo);
    decisions::open(&space, repo.path(), "F1", 10).unwrap();
    let over = left(&space, &repo);

    assert_eq!(undecided, one("F1", "undecided: not verified"));
    assert_eq!(unanswered, one("F1", "your question has no answer yet"));
    assert_eq!(
        suggested,
        one(
            "F1",
            "undecided: the worker suggests a change, and you haven't opened the answer"
        )
    );
    assert_eq!(decided, []);
    assert_eq!(
        not_made,
        one("F1", "no answer yet: the worker has it to fix")
    );
    assert_eq!(unopened, one("F1", "you haven't opened the answer"));
    assert_eq!(over, []);
}

#[test]
fn list_shows_an_answer_that_came_after_the_decision_and_a_question_beside_one() {
    let (_state, repo, space) = found(Severity::Must);
    decide(&space, &repo, "F1", Action::Fix);

    question(&space, &repo, Some("F1"));
    let asked = sorted(&space, &repo);
    reply(&space, &repo, "F1", Proposal::Answered);
    let answered = sorted(&space, &repo);

    assert_eq!(asked[0], one("F1", "Fix it"));
    assert_eq!(asked[1], one("F1", "your question has no answer yet"));
    assert_eq!(answered[0], one("F1", "Fix it"));
    assert_eq!(answered[1], one("F1", "you haven't opened the answer"));
}

#[test]
fn list_shows_what_an_older_heelr_never_sent() {
    let (_state, repo, space) = found(Severity::Must);

    log(
        &space,
        &repo,
        &[r#"{"record":"follow-up","on":"F1","at":8,"body":"of what?"}"#],
    );

    assert_eq!(
        sorted(&space, &repo)[1],
        one("F1", "undecided: what you said was never sent")
    );
}

#[test]
fn button_approves_a_round_with_no_fix_and_goes_once_it_is_approved() {
    let (_state, repo, space) = found(Severity::Must);
    let first = button(&space, &repo);
    approve(&with_worker(), &space, repo.path(), 9).unwrap();
    let approved = of(&space, repo.path()).unwrap();
    comment(&space, &repo, "name this");
    let later = button(&space, &repo);

    assert_eq!(first, Some((true, "Approve round 1".into())));
    assert_eq!(approved.button, None);
    assert_eq!(approved.outcome, "You approved round 1, in submission S1");
    assert_eq!(later, Some((false, "Send 1 fix".into())));
}

#[test]
fn button_comes_back_when_a_later_submission_sent_an_approved_round_back() {
    let (_state, repo, space) = delivered();
    let hc = with_worker();
    approve(&hc, &space, repo.path(), 9).unwrap();
    comment(&space, &repo, "name this");
    send(&hc, &space, repo.path(), 10).unwrap();

    assert_eq!(
        button(&space, &repo),
        Some((true, "Approve round 1".into()))
    );
}

#[test]
fn stamp_stays_until_what_the_list_says_changes() {
    let (_state, repo, space) = answered(Proposal::WillChange);
    let stamp = || of(&space, repo.path()).unwrap().stamp;

    let first = stamp();
    let again = stamp();
    decide(&space, &repo, "C1", Action::Fix);
    let decided = stamp();
    reply(&space, &repo, "C1", Proposal::Answered);
    let answered = stamp();

    assert_eq!(first, again);
    assert_ne!(first, decided);
    assert_ne!(decided, answered);
}

#[test]
fn list_is_the_latest_rounds_and_holds_what_an_earlier_one_left() {
    let (_state, repo, space) = found(Severity::Must);
    std::fs::write(repo.path().join("work.txt"), "alpha\nbeta\ngamma\n").unwrap();
    review::start(&space, "sp1", repo.path(), None, 9).unwrap();
    comments::add(
        &space,
        repo.path(),
        Said {
            body: "split it".to_string(),
            ..Said::default()
        },
        10,
    )
    .unwrap();

    let text = of(&space, repo.path()).unwrap();

    assert_eq!(listed(&space, &repo).len(), 2);
    assert_eq!(
        text.to_text(),
        format!(
            "round 2\n\
             For the worker (1)\n  C1 at the whole change: split it\n    Fix it\n\
             Not included (1)\n  F1 at work.txt:2: beta is never read\n    undecided: not verified\n\
             warning: F1 is not verified yet\n\
             The worker makes the fixes and delivers round 3\n\
             Send 1 fix: `heelr review send --seen {}`",
            text.stamp
        )
    );
}

/// Starts each of `reviewers` on round 1, as far as its folder says.
fn started(space: &Space, repo: &TempDir, reviewers: &[Reviewer]) {
    let worktree = crate::reviewer::fixture::name_of(repo);
    for reviewer in reviewers {
        std::fs::write(space.reviewer_brief(&worktree, 1, *reviewer), "read it").unwrap();
    }
}

fn warnings_of(space: &Space, repo: &TempDir) -> Vec<String> {
    of(space, repo.path()).unwrap().warnings
}

#[test]
fn warnings_name_each_reviewer_that_was_started_and_has_not_finished() {
    let (_state, repo, space) = delivered();
    let none = warnings_of(&space, &repo);
    started(&space, &repo, &[Reviewer::Security]);
    let one = warnings_of(&space, &repo);
    started(&space, &repo, &[Reviewer::Standards]);
    let two = warnings_of(&space, &repo);
    findings::done(&space, repo.path(), None, Reviewer::Security, None, 5).unwrap();
    findings::done(&space, repo.path(), None, Reviewer::Standards, None, 6).unwrap();
    let finished = warnings_of(&space, &repo);

    assert_eq!(none, [""; 0]);
    assert_eq!(one, ["1 reviewer is still reading: `security`"]);
    assert_eq!(two.len(), 1);
    assert!(
        two[0].starts_with("2 reviewers are still reading: `"),
        "{two:?}"
    );
    assert_eq!(finished, [""; 0]);
}

#[test]
fn warnings_name_a_finding_until_it_is_verified_and_then_until_it_is_decided() {
    let (_state, repo, space) = found(Severity::Must);

    let unverified = warnings_of(&space, &repo);
    findings::fixture::vote(&space, repo.path(), "F1", true, "traced it", false, 5).unwrap();
    let confirmed = warnings_of(&space, &repo);
    decide(&space, &repo, "F1", Action::Leave);
    let decided = warnings_of(&space, &repo);
    decide(&space, &repo, "F1", Action::Fix);
    send(&with_worker(), &space, repo.path(), 6).unwrap();
    let sent = warnings_of(&space, &repo);

    assert_eq!(sent, [""; 0]);
    assert_eq!(unverified, ["F1 is not verified yet"]);
    assert_eq!(confirmed, ["F1 is confirmed and not decided"]);
    assert_eq!(decided, [""; 0]);
}

#[test]
fn stamp_leaves_out_the_warnings_so_a_reviewer_that_starts_refuses_no_approval() {
    let (_state, repo, space) = delivered();
    let before = of(&space, repo.path()).unwrap();
    started(&space, &repo, &[Reviewer::Security]);

    let after = of(&space, repo.path()).unwrap();

    assert_ne!(before.warnings, after.warnings);
    assert_eq!(before.stamp, after.stamp);
}

#[test]
fn list_warns_of_what_a_verifier_could_not_tell_and_names_what_the_worker_marked_fixed() {
    let (_state, repo, space) = found(Severity::Must);
    findings::ask(&space, &name_of(&repo), 1, 3).unwrap();
    findings::fixture::vote(&space, repo.path(), "F1", true, "traced it", false, 4).unwrap();
    findings::fixture::cant_tell(&space, repo.path(), "F1", "ask", 4);
    let unsettled = of(&space, repo.path()).unwrap();

    let (_state, repo, space) = found(Severity::Must);
    findings::fixture::vote(&space, repo.path(), "F1", true, "traced it", false, 4).unwrap();
    reply(&space, &repo, "F1", Proposal::Fixed);
    let marked = of(&space, repo.path()).unwrap();

    assert_eq!(
        unsettled.warnings,
        ["a verifier couldn't tell whether F1 is real"]
    );
    assert_eq!(marked.warnings, ["F1 is confirmed and not decided"]);
    assert_eq!(
        sorted(&space, &repo)[1],
        one("F1", "undecided: the worker marked it fixed")
    );
}
