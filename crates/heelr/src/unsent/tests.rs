//! The tests of what the engineer hasn't sent: what counts, and which reviews say so.

use std::fs;

use tempfile::TempDir;

use super::*;
use crate::comments::{self, Said};
use crate::decisions::Action;
use crate::findings::Severity;
use crate::findings::fixture::cant_tell;
use crate::fixes::fixture::with_worker;
use crate::git;
use crate::reviewer::fixture::reviewed;
use crate::submit::fixture::send;
use crate::threads::fixture::{decide, found};

fn comment_at(space: &Space, repo: &TempDir, at: u64) {
    let said = Said {
        body: "name this".to_string(),
        ..Said::default()
    };
    comments::add(space, repo.path(), said, at).unwrap();
}

/// A review of the run `fix-anchors` with F1 to fix, decided at 8, and C1, made at 4.
fn decided() -> (TempDir, TempDir, Space) {
    let (state, repo, space) = found(Severity::Must);
    decide(&space, &repo, "F1", Action::Fix);
    comment_at(&space, &repo, 4);
    (state, repo, space)
}

#[test]
fn in_space_counts_what_waits_and_gives_when_the_first_was_said() {
    let (_state, repo, space) = decided();

    let unsent = in_space(&space, &crate::review::all(&space).unwrap()).unwrap();

    let expected = Unsent {
        run: "fix-anchors".to_string(),
        folder: git::root(repo.path()).unwrap(),
        since: 4,
        count: 2,
        left_unsettled: None,
    };
    assert_eq!(expected.to_note(), "2 decisions to send");
    assert_eq!(unsent, [expected]);
}

#[test]
fn in_space_leaves_out_a_review_with_nothing_to_send() {
    let (_state, repo, space) = decided();
    send(&with_worker(), &space, repo.path(), 9).unwrap();
    let (_other_state, _other, undecided) = found(Severity::Must);

    assert_eq!(
        in_space(&space, &crate::review::all(&space).unwrap()).unwrap(),
        []
    );
    assert_eq!(
        in_space(&undecided, &crate::review::all(&undecided).unwrap()).unwrap(),
        []
    );
}

#[test]
fn in_space_leaves_out_a_review_with_no_run_and_one_whose_worktree_is_gone() {
    let (_state, repo, by_hand) = reviewed();
    comment_at(&by_hand, &repo, 5);
    let (_other_state, other, gone) = decided();
    fs::remove_dir_all(other.path()).unwrap();

    assert_eq!(
        in_space(&by_hand, &crate::review::all(&by_hand).unwrap()).unwrap(),
        []
    );
    assert_eq!(
        in_space(&gone, &crate::review::all(&gone).unwrap()).unwrap(),
        []
    );
}

#[test]
fn in_space_counts_what_a_verifier_could_not_tell_once_a_decision_settles_one() {
    let (_state, repo, space) = found(Severity::Must);
    cant_tell(&space, repo.path(), "F1", "nothing says", 6);
    comment_at(&space, &repo, 7);
    let left = || {
        let reviews = crate::review::all(&space).unwrap();
        in_space(&space, &reviews).unwrap()[0].left_unsettled
    };

    let undecided = left();
    decide(&space, &repo, "F1", Action::Leave);

    assert_eq!(undecided, None);
    assert_eq!(left(), Some(0));
}

#[test]
fn to_note_says_one_decision_as_one() {
    let unsent = Unsent {
        run: String::new(),
        folder: PathBuf::new(),
        since: 1,
        count: 1,
        left_unsettled: None,
    };

    assert_eq!(unsent.to_note(), "1 decision to send");
}
