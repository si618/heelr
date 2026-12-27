use std::assert_matches;

use tempfile::TempDir;

use super::*;
use crate::decisions::decide;
use crate::error::{Error, error_of};
use crate::findings::{Proposal, Severity};
use crate::finish;
use crate::fixes::fixture::with_worker;
use crate::hc::fake::reported;
use crate::state::write_whole;
use crate::submit::fixture::{approve, send};
use crate::threads::Who;
use crate::threads::fixture::{answered, comment, delivered, found, listed, reply, stands};

const WORDS: &str = "y, fix F1";

fn says(action: Action, words: &str, passed_on: bool) -> Relay {
    Relay {
        action,
        words: words.to_string(),
        passed_on,
    }
}

/// Records `Fix it` on F1 with `words`, and gives what the drover reads.
fn fix(space: &Space, repo: &TempDir, words: &str, passed_on: bool, at: u64) -> Relays {
    let fix = says(Action::Fix, words, passed_on);
    relay(space, repo.path(), "F1", &fix, at).unwrap()
}

/// Records `Fix it` on `id` as passed on, and gives what the drover reads.
fn pass_on(space: &Space, repo: &TempDir, id: &str, at: u64) -> Relays {
    relay(space, repo.path(), id, &says(Action::Fix, WORDS, true), at).unwrap()
}

/// The ids the finish list would send.
fn to_send(space: &Space, repo: &TempDir) -> Vec<String> {
    let list = finish::of(space, repo.path()).unwrap();
    list.groups[0]
        .items
        .iter()
        .map(|it| it.id.clone())
        .collect()
}

fn group(group: Group, words: &str) -> (Group, String) {
    (group, words.to_string())
}

#[test]
fn relay_that_waits_goes_with_the_review_and_says_who_recorded_it() {
    let (_state, repo, space) = found(Severity::Must);

    let relayed = relay(
        &space,
        repo.path(),
        "F1",
        &says(Action::Fix, " y, fix F1 ", false),
        8,
    )
    .unwrap();

    let list = finish::of(&space, repo.path()).unwrap();
    let item = &list.groups[0].items[0];
    assert_eq!(
        relayed.to_text(),
        "F1 is `Fix it`, and goes when the engineer finishes the review, so don't pass it on"
    );
    assert_eq!(
        relayed.decision.unwrap().relayed,
        Some(Relayed {
            round: 1,
            passed_on: false
        })
    );
    assert_eq!(item.what, "Fix it, recorded by the drover");
    assert_eq!(item.note.as_deref(), Some(WORDS));
    assert!(item.relayed);
    let thread = listed(&space, &repo).remove(0);
    assert_eq!(thread.said[0].who, Who::Drover);
    assert!(
        thread
            .to_lines()
            .ends_with("the drover recorded `Fix it`, quoting you: y, fix F1")
    );
}

#[test]
fn relay_that_was_passed_on_counts_as_given_to_the_worker_and_is_not_sent() {
    let (_state, repo, space) = found(Severity::Must);

    let relayed = pass_on(&space, &repo, "F1", 8);
    let given = stands(&space, &repo);
    let left_to_send = to_send(&space, &repo);
    reply(&space, &repo, "F1", Proposal::Fixed);
    let fixed = stands(&space, &repo);

    assert_eq!(
        relayed.to_text(),
        "F1 is `Fix it`, recorded as passed on, so the review won't send it"
    );
    assert!(!relayed.worker_has_it);
    assert_eq!(given, group(Group::Waiting, "the worker has it to fix"));
    assert_eq!(left_to_send, Vec::<String>::new());
    assert_eq!(fixed, group(Group::Settled, "fixed"));
    assert!(
        listed(&space, &repo)[0]
            .to_lines()
            .contains("the drover recorded `Fix it` and passed it on, quoting you: y, fix F1")
    );
}

#[test]
fn relay_to_leave_that_was_passed_on_settles_the_thread() {
    let (_state, repo, space) = answered(Proposal::WillChange);

    relay(
        &space,
        repo.path(),
        "C1",
        &says(Action::Leave, "no, leave it", true),
        8,
    )
    .unwrap();

    let thread = listed(&space, &repo).remove(0);
    assert_eq!(
        (thread.group, thread.state.as_str()),
        (Group::Settled, threads::LEFT)
    );
    assert_eq!(thread.suggests, None);
    assert!(thread.unopened, "the drover can't say the engineer read it");
}

#[test]
fn finish_list_names_what_the_drover_left_until_the_engineer_decides_it() {
    let (_state, repo, space) = found(Severity::Must);
    let before = finish::of(&space, repo.path()).unwrap();
    let leave = says(Action::Leave, "y", true);
    relay(&space, repo.path(), "F1", &leave, 8).unwrap();

    let left = finish::of(&space, repo.path()).unwrap();
    decide(
        &space,
        repo.path(),
        "F1",
        Some((Action::Leave, None, None)),
        9,
    )
    .unwrap();
    approve(&with_worker(), &space, repo.path(), 10).unwrap();
    let decided = finish::of(&space, repo.path()).unwrap();

    let item = &left.groups[1].items[0];
    assert_eq!(item.what, "left as it is, recorded by the drover");
    assert_eq!((item.note.as_deref(), item.relayed), (Some("y"), true));
    assert_eq!(
        left.warnings,
        ["the drover recorded `Leave it` on F1, and you haven't decided it in the review"]
    );
    assert_ne!(
        before.stamp, left.stamp,
        "a list read before it can't approve"
    );
    assert_eq!(
        (decided.groups[1].items.len(), decided.warnings.len()),
        (0, 0)
    );
}

#[test]
fn later_round_shows_what_the_drover_left_until_the_engineer_decides_it() {
    let (_state, repo, space) = found(Severity::Must);
    let leave = says(Action::Leave, "y", true);
    relay(&space, repo.path(), "F1", &leave, 8).unwrap();
    crate::git::fixture::commit_file(repo.path(), "one.txt", "one");
    review::start(&space, "sp1", repo.path(), None, 9).unwrap();
    let shown = || -> Vec<String> {
        let diff = crate::diff::of_round(&space, "sp1", repo.path(), None, &[]).unwrap();
        assert_eq!(diff.round, 2);
        diff.threads.into_iter().map(|thread| thread.id).collect()
    };

    let left = shown();
    let diff = crate::diff::of_round(&space, "sp1", repo.path(), None, &[]).unwrap();
    let texts = [
        review::show(&space, "sp1", repo.path()).unwrap().to_text(),
        diff.to_text(),
    ];
    decide(
        &space,
        repo.path(),
        "F1",
        Some((Action::Leave, None, None)),
        10,
    )
    .unwrap();
    approve(&with_worker(), &space, repo.path(), 11).unwrap();

    assert_eq!(left, ["F1"]);
    for text in texts {
        let heading =
            "left by the drover in an earlier round, and not decided in the review\n  F1 ";
        assert!(text.contains(heading), "{text}");
        assert!(!text.contains("still open"), "{text}");
    }
    assert_eq!(shown(), Vec::<String>::new());
}

#[test]
fn finish_list_warns_of_each_thread_the_drover_left() {
    let (_state, repo, space) = found(Severity::Must);
    comment(&space, &repo, "name this");
    send(&with_worker(), &space, repo.path(), 6).unwrap();
    reply(&space, &repo, "C1", Proposal::WillChange);
    let leave = says(Action::Leave, "y", true);
    for id in ["F1", "C1"] {
        relay(&space, repo.path(), id, &leave, 8).unwrap();
    }

    let list = finish::of(&space, repo.path()).unwrap();

    assert_eq!(
        list.warnings,
        ["the drover recorded `Leave it` on F1 and C1, and you haven't decided them in the review"]
    );
}

#[test]
fn finish_list_warns_of_no_fix_the_drover_passed_on() {
    let (_state, repo, space) = found(Severity::Must);
    pass_on(&space, &repo, "F1", 8);

    let list = finish::of(&space, repo.path()).unwrap();

    assert_eq!(
        list.groups[1].items[0].what,
        "no answer yet: the worker has it to fix"
    );
    assert_eq!(list.warnings, Vec::<String>::new());
}

#[test]
fn relay_changes_nothing_where_the_engineer_decided_in_the_review() {
    let (_state, repo, space) = found(Severity::Must);
    let leave = Some((Action::Leave, None, None));
    decide(&space, repo.path(), "F1", leave, 7).unwrap();
    let before = listed(&space, &repo);

    let relayed = pass_on(&space, &repo, "F1", 8);

    assert_eq!(
        relayed.to_text(),
        "F1 is unchanged: the engineer already chose `Leave it` in the review, which goes when they finish it, so don't pass it on"
    );
    assert_eq!((relayed.decision, relayed.worker_has_it), (None, false));
    assert_eq!(listed(&space, &repo), before);
}

#[test]
fn relay_says_the_worker_has_what_the_engineer_sent() {
    let (_state, repo, space) = found(Severity::Must);
    comment(&space, &repo, "name this");
    let fix = Some((Action::Fix, None, None));
    decide(&space, repo.path(), "F1", fix, 7).unwrap();
    send(&with_worker(), &space, repo.path(), 8).unwrap();
    let before = listed(&space, &repo);

    let said = ["F1", "C1"].map(|id| pass_on(&space, &repo, id, 9));

    for (relayed, id) in said.iter().zip(["F1", "C1"]) {
        assert_eq!(
            relayed.to_text(),
            format!(
                "{id} is unchanged: the engineer already sent `Fix it` in the review, so don't pass it on: the worker has it to fix"
            )
        );
        assert!(relayed.worker_has_it);
    }
    assert_eq!(listed(&space, &repo), before);
}

#[test]
fn relay_says_the_watcher_gives_a_blocked_worker_what_the_engineer_sent() {
    let (_state, repo, space) = found(Severity::Must);
    let fix = Some((Action::Fix, None, None));
    decide(&space, repo.path(), "F1", fix, 7).unwrap();
    let mut hc = with_worker();
    let worker = hc.terminals.last_mut().unwrap();
    worker.status = Some(reported("blocked"));
    send(&hc, &space, repo.path(), 8).unwrap();

    let relayed = pass_on(&space, &repo, "F1", 9);

    assert_eq!(
        relayed.to_text(),
        "F1 is unchanged: the engineer already sent `Fix it` in S1, which the watcher gives the worker once it isn't blocked, so don't pass it on"
    );
    assert!(!relayed.worker_has_it);
}

#[test]
fn relay_says_the_watcher_gives_a_blocked_worker_a_comment() {
    let (_state, repo, space) = delivered();
    comment(&space, &repo, "name this");
    let mut hc = with_worker();
    hc.terminals.last_mut().unwrap().status = Some(reported("blocked"));
    send(&hc, &space, repo.path(), 8).unwrap();

    let relayed = pass_on(&space, &repo, "C1", 9);

    assert!(relayed.to_text().contains("in S1, which the watcher gives"));
    assert!(!relayed.worker_has_it);
}

#[test]
fn relay_records_an_answer_to_what_the_worker_said_of_a_sent_decision() {
    let (_state, repo, space) = found(Severity::Must);
    let fix = Some((Action::Fix, None, None));
    decide(&space, repo.path(), "F1", fix, 6).unwrap();
    send(&with_worker(), &space, repo.path(), 6).unwrap();
    reply(&space, &repo, "F1", Proposal::WillChange);

    let relayed = pass_on(&space, &repo, "F1", 8);

    assert!(relayed.decision.is_some());
    assert_eq!(
        stands(&space, &repo),
        group(Group::Waiting, "the worker has it to fix")
    );
}

#[test]
fn relay_takes_the_same_decision_once_and_a_new_one_in_its_place() {
    let (_state, repo, space) = found(Severity::Must);
    pass_on(&space, &repo, "F1", 8);

    let again = pass_on(&space, &repo, "F1", 9);
    let more = fix(&space, &repo, "and call it total", true, 10);

    assert_eq!(
        again.to_text(),
        "F1 is unchanged: you already recorded `Fix it` as passed on, so don't pass it on again"
    );
    assert!(again.worker_has_it);
    assert_eq!(
        more.to_text(),
        "F1 is `Fix it`, recorded as passed on, so the review won't send it. The worker already had it to fix, so pass on only what the engineer added"
    );
    assert_eq!(to_send(&space, &repo), Vec::<String>::new());
}

#[test]
fn relay_takes_back_a_decision_whose_send_failed() {
    let (_state, repo, space) = found(Severity::Must);
    pass_on(&space, &repo, "F1", 8);

    let failed = fix(&space, &repo, WORDS, false, 9);
    let sends = to_send(&space, &repo);
    decide(&space, repo.path(), "F1", None, 10).unwrap();

    assert_eq!(
        failed.to_text(),
        "F1 is `Fix it`, and goes when the engineer finishes the review, so don't pass it on"
    );
    assert!(!failed.worker_has_it);
    assert_eq!(sends, ["F1"]);
    let undone = listed(&space, &repo).remove(0);
    assert_eq!((undone.group, undone.decision), (Group::Decide, None));
    assert_eq!(undone.said, []);
}

#[test]
fn relay_takes_back_a_failed_send_under_the_engineers_own_decision() {
    let (_state, repo, space) = found(Severity::Must);
    pass_on(&space, &repo, "F1", 8);
    let leave = Some((Action::Leave, None, None));
    decide(&space, repo.path(), "F1", leave, 9).unwrap();

    let failed = fix(&space, &repo, WORDS, false, 10);
    let chosen = listed(&space, &repo).remove(0).decision.unwrap().made;
    decide(&space, repo.path(), "F1", None, 11).unwrap();

    assert_eq!(
        failed.to_text(),
        "F1 is unchanged: the engineer already chose `Leave it` in the review, which goes when they finish it, so don't pass it on. What you recorded as passed on is taken back"
    );
    assert_eq!((chosen.action, chosen.relayed), (Action::Leave, None));
    let undone = listed(&space, &repo).remove(0);
    assert_eq!((undone.group, undone.decision), (Group::Decide, None));
}

#[test]
fn relay_whose_send_failed_keeps_what_the_worker_was_given_before_it() {
    let (_state, repo, space) = found(Severity::Must);
    pass_on(&space, &repo, "F1", 8);
    fix(&space, &repo, "and call it total", true, 9);

    let failed = fix(&space, &repo, "and call it total", false, 10);
    decide(&space, repo.path(), "F1", None, 11).unwrap();

    assert_eq!(
        failed.to_text(),
        "F1 is `Fix it`, and goes when the engineer finishes the review, so don't pass it on. The worker already had it to fix, and gets this with the review"
    );
    assert!(failed.worker_has_it);
    let thread = listed(&space, &repo).remove(0);
    assert_eq!(thread.group, Group::Waiting);
    assert_eq!(thread.decision.unwrap().made.note.as_deref(), Some(WORDS));
}

#[test]
fn relay_that_adds_to_a_decision_passed_on_keeps_it() {
    let (_state, repo, space) = found(Severity::Must);
    pass_on(&space, &repo, "F1", 8);

    let added = fix(&space, &repo, "and call it total", false, 9);

    assert!(added.worker_has_it);
    assert_eq!(listed(&space, &repo)[0].said.len(), 2);
}

#[test]
fn relay_takes_back_a_failed_send_after_an_earlier_answer() {
    let (_state, repo, space) = found(Severity::Must);
    reply(&space, &repo, "F1", Proposal::WillChange);
    pass_on(&space, &repo, "F1", 8);

    let failed = fix(&space, &repo, WORDS, false, 9);
    decide(&space, repo.path(), "F1", None, 10).unwrap();

    assert!(!failed.worker_has_it);
    let undone = listed(&space, &repo).remove(0);
    assert_eq!((undone.group, undone.decision), (Group::Decide, None));
}

#[test]
fn relay_keeps_a_decision_the_worker_answered() {
    let (_state, repo, space) = found(Severity::Must);
    pass_on(&space, &repo, "F1", 8);
    reply(&space, &repo, "F1", Proposal::WillChange);

    fix(&space, &repo, WORDS, false, 9);

    let said: Vec<Who> = listed(&space, &repo)[0]
        .said
        .iter()
        .map(|it| it.who)
        .collect();
    assert_eq!(said, [Who::Drover, Who::Worker, Who::Drover]);
}

#[test]
fn relay_says_the_worker_has_a_finding_its_round_handed_back() {
    let (_state, repo, space) = found(Severity::Must);
    let name = crate::reviewer::fixture::name_of(&repo);
    write_whole(&space.fixes(&name, 1), "### F1: must\n").unwrap();

    let fix = pass_on(&space, &repo, "F1", 8);

    assert!(fix.worker_has_it);
}

#[test]
fn engineer_undoes_a_relayed_decision_that_waits_and_replaces_one_passed_on() {
    let (_state, repo, space) = found(Severity::Must);
    fix(&space, &repo, WORDS, false, 6);

    decide(&space, repo.path(), "F1", None, 7).unwrap();
    let undone = listed(&space, &repo).remove(0);
    pass_on(&space, &repo, "F1", 8);
    let gone = decide(&space, repo.path(), "F1", None, 9);
    let leave = Some((Action::Leave, None, None));
    decide(&space, repo.path(), "F1", leave, 10).unwrap();
    let replaced = to_send(&space, &repo);
    approve(&with_worker(), &space, repo.path(), 11).unwrap();

    assert_eq!((undone.group, undone.decision), (Group::Decide, None));
    assert_matches!(error_of(&gone), Some(Error::NotDecided { .. }));
    assert_eq!(replaced, ["F1"]);
    assert_eq!(stands(&space, &repo), group(Group::Settled, threads::LEFT));
}

#[test]
fn relay_refuses_a_comment_that_waits() {
    let (_state, repo, space) = delivered();
    comment(&space, &repo, "name this");

    let own = relay(
        &space,
        repo.path(),
        "C1",
        &says(Action::Fix, WORDS, true),
        8,
    );

    assert_matches!(error_of(&own), Some(Error::CommentWaits { .. }));
}

#[test]
fn worker_reads_a_relayed_decision_as_the_drovers_quote() {
    let (_state, repo, space) = found(Severity::Must);
    fix(&space, &repo, WORDS, false, 8);
    send(&with_worker(), &space, repo.path(), 9).unwrap();

    let read = crate::submit::read(&space, repo.path(), "S1").unwrap();

    assert!(
        read.text
            .contains("Quoting the engineer, the drover recorded `Fix it`:\n\ny, fix F1\n"),
        "{}",
        read.text
    );
    assert_eq!(read.fixes, ["F1"]);
}

#[test]
fn relay_decides_again_what_the_worker_marked_fixed_after_the_engineer_left_it() {
    let (_state, repo, space) = found(Severity::Must);
    decide(
        &space,
        repo.path(),
        "F1",
        Some((Action::Leave, None, None)),
        5,
    )
    .unwrap();
    approve(&with_worker(), &space, repo.path(), 6).unwrap();
    reply(&space, &repo, "F1", Proposal::Fixed);

    let relayed = fix(&space, &repo, WORDS, false, 9);

    assert!(relayed.decision.is_some(), "{}", relayed.to_text());
}
