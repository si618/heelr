//! The tests of starting a round's reviewers, sorted by what they cover. What's here is how
//! the result is printed.

use std::fs;

use tempfile::TempDir;

use super::fixture::*;
use super::*;
use crate::git::fixture::repository;
use crate::hc::fake::{FakeHc, terminal};
use crate::hc::{Detail, FAKE_REVIEWER_TEMPLATE, FirstMessage};

mod kinds;
mod rounds;
mod start;

fn round_of(space: &Space, repo: &TempDir, n: usize) -> Round {
    let root = git::root(repo.path()).unwrap();
    review::rounds(space, &name_of(repo), &root).unwrap()[n - 1].clone()
}

fn read(task_sent: bool) -> Read {
    let (_state, repo, space) = reviewed();
    Read {
        review: review::show(&space, "sp1", repo.path()).unwrap(),
        reviewer: Reading {
            address: "t99".to_string(),
            round: 1,
            brief: PathBuf::from("brief.md"),
            task_sent,
            reason: (!task_sent).then(|| "a trust dialogue is open".to_string()),
            adopted: false,
        },
    }
}

#[test]
fn to_text_names_the_reviewers_terminal_after_the_round() {
    let read = read(true);

    let text = read.to_text();

    assert_eq!(
        text,
        format!(
            "{}\nstarted the standards reviewer in terminal t99",
            read.review.to_text()
        )
    );
}

#[test]
fn to_text_says_when_the_task_was_not_sent() {
    let text = read(false).to_text();

    assert!(
        text.ends_with(
            "started the standards reviewer in terminal t99\n\
             the task wasn't sent: a trust dialogue is open\n\
             check its screen with `hc read t99`"
        ),
        "{text}"
    );
}

#[test]
fn read_prints_the_round_and_the_reviewer_as_one_json_object() {
    let read = read(true);

    let json = serde_json::to_value(&read).unwrap();

    assert_eq!(json["schema"], 1);
    assert_eq!(json["round"]["n"], 1);
    assert_eq!(json["reviewer"]["address"], "t99");
    assert_eq!(json["reviewer"]["round"], 1);
}

fn said_done(reviewer: Reviewer, not_reviewed: Option<&str>) -> findings::Done {
    findings::Done {
        round: 1,
        at: 7,
        reviewer,
        not_reviewed: not_reviewed.map(str::to_string),
    }
}

#[test]
fn could_not_read_names_a_reviewer_only_when_it_never_read_the_round() {
    let done = [
        said_done(Reviewer::Security, Some("the diff is too large")),
        said_done(Reviewer::Adversary, Some("the diff is too large")),
        said_done(Reviewer::Adversary, None),
        said_done(Reviewer::Security, Some("still too large")),
    ];

    let unread = could_not_read(&done);

    assert_eq!(unread, [Reviewer::Security]);
}
