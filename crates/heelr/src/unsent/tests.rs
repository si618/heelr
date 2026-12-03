//! The tests of what the engineer hasn't submitted: what counts, and which reviews say so.

use std::fs;

use tempfile::TempDir;

use super::*;
use crate::comments::{self, Said};
use crate::findings::{self, Proposal};
use crate::fixes::fixture::{deliver, without_worker};
use crate::git;
use crate::reviewer::fixture::{a_finding, name_of, reviewed};
use crate::submit::Verdict;

fn comment_on(space: &Space, repo: &TempDir, line: u32, at: u64) {
    let said = Said {
        file: Some("work.txt".to_string()),
        line: Some(line),
        body: "name this".to_string(),
        ..Said::default()
    };
    comments::add(space, repo.path(), said, at).unwrap();
}

/// A review of the run `fix-anchors` whose round 1 holds C1, made at 5, and C2, made at
/// 4. Neither is submitted.
fn commented() -> (TempDir, TempDir, Space) {
    let (state, repo, space) = reviewed();
    deliver(&space, "fix-anchors", repo.path(), 0);
    comment_on(&space, &repo, 1, 5);
    comment_on(&space, &repo, 2, 4);
    (state, repo, space)
}

fn log(space: &Space, repo: &TempDir) -> Vec<Entry> {
    space.threads(&name_of(repo)).read().unwrap().records
}

fn nothing_handed() -> BTreeSet<String> {
    BTreeSet::new()
}

fn submit(space: &Space, repo: &TempDir) {
    let said = submit::Said {
        round: None,
        verdict: Verdict::Comment,
        body: None,
    };
    submit::submit(&without_worker(), space, "sp1", repo.path(), said, 9).unwrap();
}

fn answer(space: &Space, repo: &TempDir, id: &str) {
    findings::reply(space, repo.path(), id, Proposal::Answered, "it counts", 10).unwrap();
}

#[test]
fn to_note_counts_each_kind_and_leaves_out_a_kind_with_none() {
    let all = Drafts {
        since: 1,
        comments: 2,
        follow_ups: 1,
        marks: vec![Mark::Down, Mark::Question, Mark::Down, Mark::Up],
    };
    let one = Drafts {
        since: 1,
        comments: 1,
        follow_ups: 0,
        marks: Vec::new(),
    };
    let follow_ups = Drafts {
        since: 1,
        comments: 0,
        follow_ups: 2,
        marks: Vec::new(),
    };

    let notes = [all.to_note(), one.to_note(), follow_ups.to_note()];

    assert_eq!(
        notes,
        [
            "2 comments, 1 follow-up, 1 👍, 2 👎, 1 ❓ to send",
            "1 comment to send",
            "2 follow-ups to send"
        ]
    );
}

#[test]
fn drafts_counts_the_pending_comments_from_the_earliest() {
    let (_state, repo, space) = commented();

    let drafts = drafts(&log(&space, &repo), &nothing_handed());

    assert_eq!(
        drafts,
        Some(Drafts {
            since: 4,
            comments: 2,
            follow_ups: 0,
            marks: Vec::new(),
        })
    );
}

#[test]
fn drafts_finds_nothing_once_a_submission_sent_the_comments() {
    let (_state, repo, space) = commented();
    submit(&space, &repo);

    let drafts = drafts(&log(&space, &repo), &nothing_handed());

    assert_eq!(drafts, None);
}

#[test]
fn drafts_counts_a_pending_follow_up_and_a_mark_that_goes() {
    let (_state, repo, space) = commented();
    submit(&space, &repo);
    answer(&space, &repo, "C1");
    answer(&space, &repo, "C2");
    follow_ups::add(&space, repo.path(), "C1", "which rows?", 12).unwrap();
    marks::give(&space, repo.path(), "C2", Some(Mark::Down), 11).unwrap();

    let drafts = drafts(&log(&space, &repo), &nothing_handed());

    assert_eq!(
        drafts,
        Some(Drafts {
            since: 11,
            comments: 0,
            follow_ups: 1,
            marks: vec![Mark::Down],
        })
    );
}

#[test]
fn drafts_counts_no_thumb_up_on_an_answer() {
    let (_state, repo, space) = commented();
    submit(&space, &repo);
    answer(&space, &repo, "C1");
    marks::give(&space, repo.path(), "C1", Some(Mark::Up), 11).unwrap();

    let drafts = drafts(&log(&space, &repo), &nothing_handed());

    assert_eq!(drafts, None);
}

#[test]
fn drafts_counts_a_thumb_up_on_a_finding_only_while_the_worker_was_not_handed_it() {
    let (_state, repo, space) = reviewed();
    findings::record(&space, repo.path(), None, a_finding(), 3).unwrap();
    marks::give(&space, repo.path(), "F1", Some(Mark::Up), 6).unwrap();
    let f1 = BTreeSet::from(["F1".to_string()]);

    let unhanded = drafts(&log(&space, &repo), &nothing_handed());
    let handed = drafts(&log(&space, &repo), &f1);

    assert_eq!(unhanded.map(|drafts| drafts.marks), Some(vec![Mark::Up]));
    assert_eq!(handed, None);
}

#[test]
fn in_space_names_the_run_and_the_worktree_of_a_review_with_something_to_send() {
    let (_state, repo, space) = commented();

    let unsent = in_space(&space).unwrap();

    assert_eq!(
        unsent,
        [Unsent {
            run: "fix-anchors".to_string(),
            folder: git::root(repo.path()).unwrap(),
            drafts: Drafts {
                since: 4,
                comments: 2,
                follow_ups: 0,
                marks: Vec::new(),
            },
        }]
    );
}

#[test]
fn in_space_leaves_out_a_review_once_everything_is_submitted() {
    let (_state, repo, space) = commented();
    submit(&space, &repo);

    let unsent = in_space(&space).unwrap();

    assert_eq!(unsent, []);
}

#[test]
fn in_space_leaves_out_a_review_nobody_commented_on() {
    let (_state, repo, space) = reviewed();
    deliver(&space, "fix-anchors", repo.path(), 0);
    findings::record(&space, repo.path(), None, a_finding(), 3).unwrap();

    let unsent = in_space(&space).unwrap();

    assert_eq!(unsent, []);
}

#[test]
fn in_space_leaves_out_a_review_with_no_run_delivered_in_its_worktree() {
    let (_state, repo, space) = reviewed();
    comment_on(&space, &repo, 1, 5);

    let unsent = in_space(&space).unwrap();

    assert_eq!(unsent, []);
}

#[test]
fn in_space_leaves_out_a_review_whose_worktree_is_gone() {
    let (_state, repo, space) = commented();
    fs::remove_dir_all(repo.path()).unwrap();

    let unsent = in_space(&space).unwrap();

    assert_eq!(unsent, []);
}
