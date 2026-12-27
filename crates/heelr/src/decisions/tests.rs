use std::assert_matches;

use super::*;
use crate::error::error_of;
use crate::findings::fixture::reply_as_asked;
use crate::findings::{Proposal, Severity};
use crate::fixes::fixture::with_worker;
use crate::reviewer::fixture::name_of;
use crate::submit::fixture::send;
use crate::threads::fixture::{answered, comment, delivered, found, listed};

fn logged(space: &Space, repo: &tempfile::TempDir) -> Vec<Decision> {
    let entries: Vec<Entry> = space.threads(&name_of(repo)).read().unwrap().records;
    entries
        .into_iter()
        .filter_map(|entry| match entry {
            Entry::Decision(made) => Some(made),
            _ => None,
        })
        .collect()
}

fn leave(note: &str, kind: &str) -> Option<(Action, Option<String>, Option<String>)> {
    let some = |text: &str| Some(text.to_string());
    Some((Action::Leave, some(note), some(kind)))
}

#[test]
fn decide_records_the_action_with_its_note_and_kind() {
    let (_state, repo, space) = found(Severity::Must);

    let decided = decide(
        &space,
        repo.path(),
        "F1",
        leave(" it's fine ", " naming "),
        8,
    )
    .unwrap();

    let made = Decision {
        on: "F1".to_string(),
        at: 8,
        action: Action::Leave,
        note: Some("it's fine".to_string()),
        kind: Some("naming".to_string()),
        read: None,
        relayed: None,
    };
    assert_eq!(decided.decision.as_ref(), Some(&made));
    assert_eq!(
        decided.to_text(),
        "F1 is `Leave it`, and goes when you finish"
    );
    assert_eq!(logged(&space, &repo), [made]);
}

#[test]
fn decide_replaces_a_decision_that_has_not_gone_and_keeps_one_that_has() {
    let (_state, repo, space) = found(Severity::Must);
    let fix = || Some((Action::Fix, None, Some("dropped".to_string())));
    decide(&space, repo.path(), "F1", leave("", ""), 6).unwrap();
    decide(&space, repo.path(), "F1", fix(), 7).unwrap();
    send(&with_worker(), &space, repo.path(), 8).unwrap();

    decide(&space, repo.path(), "F1", leave("", ""), 9).unwrap();

    let made: Vec<_> = logged(&space, &repo)
        .into_iter()
        .map(|made| (made.at, made.action, made.note, made.kind))
        .collect();
    assert_eq!(
        made,
        [(7, Action::Fix, None, None), (9, Action::Leave, None, None)]
    );
}

#[test]
fn decide_takes_back_only_what_has_not_gone() {
    let (_state, repo, space) = found(Severity::Must);
    let fix = Some((Action::Fix, None, None));
    decide(&space, repo.path(), "F1", fix.clone(), 6).unwrap();

    let undone = decide(&space, repo.path(), "F1", None, 7).unwrap();
    let nothing = decide(&space, repo.path(), "F1", None, 7);
    decide(&space, repo.path(), "F1", fix, 8).unwrap();
    send(&with_worker(), &space, repo.path(), 9).unwrap();
    let sent = decide(&space, repo.path(), "F1", None, 10);

    assert_eq!(undone.decision, None);
    assert_matches!(error_of(&nothing), Some(Error::NotDecided { .. }));
    assert_matches!(error_of(&sent), Some(Error::NotDecided { .. }));
    assert_eq!(logged(&space, &repo).len(), 1);
}

#[test]
fn decide_refuses_a_comment_that_waits_and_a_thread_that_is_not_there() {
    let (_state, repo, space) = delivered();
    comment(&space, &repo, "name this");

    let own = decide(&space, repo.path(), "C1", leave("", ""), 8);
    let comment = decide(&space, repo.path(), "C7", leave("", ""), 8);
    let finding = decide(&space, repo.path(), "F7", leave("", ""), 8);

    assert_matches!(error_of(&own), Some(Error::CommentWaits { id }) if id == "C1");
    assert_matches!(error_of(&comment), Some(Error::NoComment { .. }));
    assert_matches!(error_of(&finding), Some(Error::NoFinding { .. }));
}

#[test]
fn open_records_that_an_answer_was_read_once_and_says_what_waits() {
    let (_state, repo, space) = answered(Proposal::WillChange);
    let fix = Some((Action::Fix, None, None));
    let path = space.threads(&name_of(&repo)).path().to_path_buf();
    let lines = || std::fs::read_to_string(&path).unwrap().lines().count();
    let before = lines();

    open(&space, repo.path(), "C1", 8).unwrap();
    let once = lines();
    open(&space, repo.path(), "C1", 9).unwrap();
    let twice = lines();
    decide(&space, repo.path(), "C1", fix, 10).unwrap();
    let decided = open(&space, repo.path(), "C1", 11).unwrap();

    assert_eq!((once, twice), (before + 1, before + 1));
    assert!(!listed(&space, &repo)[0].unopened);
    assert_eq!(decided.decision.map(|made| made.at), Some(10));
}

/// A thread whose answer at 7 the engineer read, and whose answer at 9 they haven't.
fn answered_again() -> (tempfile::TempDir, tempfile::TempDir, Space) {
    let (state, repo, space) = answered(Proposal::Answered);
    let suggests = Proposal::WillChange;
    reply_as_asked(&space, repo.path(), "C1", suggests, "or `sum`", 9).unwrap();
    (state, repo, space)
}

const FIRST: On<'_> = On {
    id: "C1",
    read: Some(7),
};

#[test]
fn open_records_nothing_when_a_newer_answer_came() {
    let (_state, repo, space) = answered_again();

    let first = open(&space, repo.path(), FIRST, 10).unwrap();
    let after_first = listed(&space, &repo)[0].unopened;
    let latest = On {
        read: Some(9),
        ..FIRST
    };
    open(&space, repo.path(), latest, 11).unwrap();
    let after_latest = listed(&space, &repo)[0].unopened;

    assert!(after_first);
    assert!(first.to_text().contains("has a newer answer"));
    assert!(!after_latest);
}

#[test]
fn decide_leaves_an_answer_the_engineer_has_not_read_unopened() {
    let (_state, repo, space) = answered_again();
    let fix = || Some((Action::Fix, None, None));

    decide(&space, repo.path(), FIRST, fix(), 10).unwrap();
    let having_read_the_first = listed(&space, &repo)[0].unopened;
    decide(&space, repo.path(), "C1", fix(), 11).unwrap();
    let having_read_the_latest = listed(&space, &repo)[0].unopened;

    assert!(having_read_the_first);
    assert!(!having_read_the_latest);
}

#[test]
fn ask_leaves_an_answer_the_engineer_has_not_read_unopened() {
    let (_state, repo, space) = answered_again();
    let words = crate::comments::Said {
        body: "why?".to_string(),
        ..Default::default()
    };

    let hc = with_worker();
    crate::ask::ask(&hc, &space, "sp1", repo.path(), Some(FIRST), words, 10).unwrap();

    assert!(listed(&space, &repo)[0].unopened);
}
