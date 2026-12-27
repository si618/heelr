//! What a submission sends of what the engineer said, and what its file tells the worker.

use super::*;
use crate::decisions::Action;
use crate::findings::Proposal;
use crate::findings::fixture::reply_as_asked;

fn decide(space: &Space, repo: &TempDir, id: &str, action: Action, note: &str, kind: &str) {
    let some = |text: &str| Some(text.to_string());
    let choice = Some((action, some(note), some(kind)));
    decisions::decide(space, repo.path(), id, choice, 8).unwrap();
}

/// The review of `commented` once the worker answered C1 with a fix it suggests.
fn suggested() -> (TempDir, TempDir, Space, FakeHc) {
    let (state, repo, space) = commented();
    let hc = with_worker();
    submit_as(&hc, &space, &repo, Finish::Send).unwrap();
    let suggests = Proposal::WillChange;
    reply_as_asked(&space, repo.path(), "C1", suggests, "call it `total`", 7).unwrap();
    (state, repo, space, hc)
}

fn file_of(space: &Space, repo: &TempDir, id: &str) -> String {
    fs::read_to_string(space.submission(&name_of(repo), id)).unwrap()
}

#[test]
fn submit_sends_an_agreed_suggestion_to_the_worker_as_a_fix() {
    let (_state, repo, space, hc) = suggested();
    decide(&space, &repo, "C1", Action::Fix, "and its tests", "");

    let submitted = submit_as(&hc, &space, &repo, Finish::Send).unwrap();

    assert_eq!(submitted.submission.decisions, ["C1"]);
    assert_eq!(submitted.submission.comments, Vec::<String>::new());
    let file = file_of(&space, &repo, "S2");
    let turns = "\nYou replied `will-change`:\n\ncall it `total`\n\n\
                 The engineer chose `Fix it`:\n\nand its tests\n";
    assert!(
        file.contains("\n## Fix\n\n### C1: `work.txt:2`\n"),
        "{file}"
    );
    assert!(file.contains(turns), "{file}");
    assert!(file.contains("**Deliver again**"), "{file}");
    assert!(!file.contains("## Leave as it is"), "{file}");
}

#[test]
fn submit_approves_with_what_to_leave_and_tells_the_worker_the_kind() {
    let (_state, repo, space, hc) = suggested();
    decide(&space, &repo, "C1", Action::Leave, "it reads well", "names");

    let submitted = submit_as(&hc, &space, &repo, Finish::Approve).unwrap();

    assert_eq!(submitted.submission.finish, Finish::Approve);
    assert_eq!(submitted.submission.decisions, ["C1"]);
    let line = &hc.sent.borrow()[1].1;
    assert!(
        line.starts_with("The engineer approved round 1 of your work, and says what to leave"),
        "{line}"
    );
    let file = file_of(&space, &repo, "S2");
    assert!(file.contains("\n## Leave as it is\n\n### C1: "), "{file}");
    assert!(
        file.contains("it reads well\n\nDon't raise this kind again: names\n"),
        "{file}"
    );
    assert!(file.contains("**Don't deliver again.**"), "{file}");
    assert!(!file.contains("\n## Fix\n"), "{file}");
    assert_eq!(read(&space, repo.path(), "S2").unwrap().fixes, [""; 0]);
}

#[test]
fn submit_sends_a_comment_that_leaves_the_code_with_its_kind_and_owes_it_no_reply() {
    let (_state, repo, space) = commented();
    let said = comments::Said {
        body: "the layout is fine".to_string(),
        action: Action::Leave,
        kind: Some("layout".to_string()),
        ..comments::Said::default()
    };
    comments::add(&space, repo.path(), said, 6).unwrap();

    submit_as(&with_worker(), &space, &repo, Finish::Send).unwrap();

    let read = read(&space, repo.path(), "S1").unwrap();
    assert_eq!(read.fixes, ["C1"]);
    let left = read.text.split_once("\n## Leave as it is\n").unwrap().1;
    assert!(left.contains("the layout is fine\n"), "{left}");
    assert!(
        left.contains("Don't raise this kind again: layout\n"),
        "{left}"
    );
    assert!(!left.contains("name this"), "{left}");
}

#[test]
fn submit_sends_nothing_undecided() {
    let (_state, repo, space, hc) = suggested();
    comment_on(&space, &repo, 1, "and this");

    let submitted = submit_as(&hc, &space, &repo, Finish::Send).unwrap();

    assert_eq!(submitted.submission.comments, ["C2"]);
    assert_eq!(submitted.submission.decisions, Vec::<String>::new());
    let file = file_of(&space, &repo, "S2");
    // The file also names the repository's folder, whose random name can hold `C1`.
    let threads: Vec<&str> = file
        .lines()
        .filter(|line| line.starts_with("### "))
        .collect();
    assert_eq!(threads, ["### C2: `work.txt:1`"], "{file}");
}

#[test]
fn submit_sends_a_comment_pending_on_an_earlier_round() {
    let (_state, repo, space) = commented();
    fs::write(repo.path().join("work.txt"), "alpha\nbeta\ngamma\n").unwrap();
    review::start(&space, "sp1", repo.path(), None, 6).unwrap();

    let submitted = submit_as(&with_worker(), &space, &repo, Finish::Send).unwrap();

    assert_eq!(submitted.submission.round, 2);
    assert_eq!(submitted.submission.comments, ["C1"]);
    let file = file_of(&space, &repo, "S1");
    assert!(file.contains("as round 1 froze it"), "{file}");
}
