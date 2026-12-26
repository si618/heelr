//! Which round a reviewer may read: one that's being read, one that's finished, and the next.

use std::assert_matches;

use super::*;
use crate::error::error_of;

#[test]
fn start_refuses_while_a_reviewer_reads_the_worktree() {
    let (_state, repo, space) = reviewed();
    let mut hc = shell();
    let name = name_of(&repo);
    hc.terminals.push(terminal(
        "t5",
        &[
            (SPACE_LABEL, "sp1"),
            (ROLE_LABEL, "reviewer"),
            (REVIEW_LABEL, &name),
        ],
    ));

    let result = start(&hc, &space, "sp1", repo.path());

    assert_matches!(error_of(&result), Some(Error::ReviewerRunning { worktree, address })
            if *worktree == name && address == "t5");
    assert_eq!(hc.launched.borrow().len(), 0);
}

#[test]
fn start_takes_on_a_reviewer_of_the_round_that_a_failed_start_left_without_its_brief() {
    let (_state, repo, space) = reviewed();
    let mut hc = shell();
    let name = name_of(&repo);
    hc.terminals.push(terminal(
        "t5",
        &[
            (SPACE_LABEL, "sp1"),
            (ROLE_LABEL, "reviewer"),
            (REVIEW_LABEL, &name),
            (ROUND_LABEL, "1"),
        ],
    ));

    let reading = start(&hc, &space, "sp1", repo.path()).unwrap();

    assert_eq!(hc.launched.borrow().len(), 0, "no second reviewer starts");
    assert_eq!(reading.address, "t5");
    assert!(reading.adopted);
    assert!(reading.brief.is_file());
    let sent = hc.sent.borrow();
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].0, "t5");
    assert!(
        sent[0].1.contains(&reading.brief.display().to_string()),
        "{}",
        sent[0].1
    );
}

#[test]
fn start_says_the_task_was_not_sent_when_a_reviewer_it_takes_on_starts_no_turn() {
    let (_state, repo, space) = reviewed();
    let mut hc = shell();
    let name = name_of(&repo);
    hc.terminals.push(terminal(
        "t5",
        &[
            (SPACE_LABEL, "sp1"),
            (ROLE_LABEL, "reviewer"),
            (REVIEW_LABEL, &name),
            (ROUND_LABEL, "1"),
        ],
    ));
    hc.not_started.set(true);

    let reading = start(&hc, &space, "sp1", repo.path()).unwrap();

    assert!(reading.adopted);
    assert!(!reading.task_sent);
    assert_eq!(
        reading.reason.as_deref(),
        Some("the reviewer started no turn on its task, which might wait in its prompt")
    );
}

#[test]
fn start_lists_the_space_once_to_find_a_reviewer_already_there() {
    let (state, repo, space) = reviewed();
    // The fake records its calls only with a lock file, which this test never locks.
    let lock = state.path().join("listed.lock");
    std::fs::write(&lock, "").unwrap();
    let mut hc = shell();
    hc.lock_file = Some(lock);

    start(&hc, &space, "sp1", repo.path()).unwrap();

    let listings = hc
        .watched
        .borrow()
        .iter()
        .filter(|(call, _)| *call == "ls")
        .count();
    assert_eq!(listings, 1);
}

#[test]
fn start_refuses_while_a_reviewer_of_the_round_with_its_brief_reads_it() {
    let (_state, repo, space) = reviewed();
    let mut hc = shell();
    let name = name_of(&repo);
    let started = start(&hc, &space, "sp1", repo.path()).unwrap();
    hc.terminals.push(terminal(
        "t5",
        &[
            (SPACE_LABEL, "sp1"),
            (ROLE_LABEL, "reviewer"),
            (REVIEW_LABEL, &name),
            (ROUND_LABEL, "1"),
        ],
    ));

    let again = start(&hc, &space, "sp1", repo.path());

    assert!(started.brief.is_file());
    assert_matches!(error_of(&again), Some(Error::ReviewerRunning { address, .. }) if address == "t5");
    assert!(hc.sent.borrow().is_empty());
}

#[test]
fn start_ignores_a_reviewer_of_another_worktree() {
    let (_state, repo, space) = reviewed();
    let mut hc = shell();
    hc.terminals.push(terminal(
        "t5",
        &[
            (SPACE_LABEL, "sp1"),
            (ROLE_LABEL, "reviewer"),
            (REVIEW_LABEL, "another"),
        ],
    ));

    start(&hc, &space, "sp1", repo.path()).unwrap();

    assert_eq!(hc.launched.borrow().len(), 1);
}

#[test]
fn start_ignores_a_terminal_that_only_shares_the_reviews_name() {
    let (_state, repo, space) = reviewed();
    let mut hc = shell();
    let name = name_of(&repo);
    hc.terminals.push(terminal(
        "t5",
        &[
            (SPACE_LABEL, "sp1"),
            (ROLE_LABEL, "verifier"),
            (REVIEW_LABEL, &name),
        ],
    ));

    start(&hc, &space, "sp1", repo.path()).unwrap();

    assert_eq!(hc.launched.borrow().len(), 1);
}

#[test]
fn start_ignores_a_reviewer_whose_terminal_finished() {
    let (_state, repo, space) = reviewed();
    let mut hc = shell();
    let name = name_of(&repo);
    hc.terminals.push(Detail {
        state: Some("finished".to_string()),
        ..terminal(
            "t5",
            &[
                (SPACE_LABEL, "sp1"),
                (ROLE_LABEL, "reviewer"),
                (REVIEW_LABEL, &name),
            ],
        )
    });

    start(&hc, &space, "sp1", repo.path()).unwrap();

    assert_eq!(hc.launched.borrow().len(), 1);
}

#[test]
fn start_refuses_a_round_the_reviewer_finished() {
    let (_state, repo, space) = reviewed();
    findings::done(&space, repo.path(), None, Reviewer::Standards, None, 2).unwrap();
    let hc = shell();

    let result = start(&hc, &space, "sp1", repo.path());

    assert_matches!(error_of(&result), Some(Error::RoundRead { round: 1, .. }));
    assert_eq!(hc.launched.borrow().len(), 0);
}

#[test]
fn start_reads_a_round_again_when_the_reviewer_could_not_read_it() {
    let (_state, repo, space) = reviewed();
    findings::done(
        &space,
        repo.path(),
        None,
        Reviewer::Standards,
        Some("no git"),
        2,
    )
    .unwrap();
    let hc = shell();

    start(&hc, &space, "sp1", repo.path()).unwrap();

    assert_eq!(hc.launched.borrow().len(), 1);
}

#[test]
fn start_reads_a_round_that_only_another_reviewer_finished() {
    let (_state, repo, space) = reviewed();
    findings::done(&space, repo.path(), None, Reviewer::Security, None, 2).unwrap();
    let hc = shell();

    start(&hc, &space, "sp1", repo.path()).unwrap();

    assert_eq!(hc.launched.borrow().len(), 1);
}

#[test]
fn start_reads_a_new_round_after_the_reviewer_finished_the_last() {
    let (_state, repo, space) = reviewed();
    findings::done(&space, repo.path(), None, Reviewer::Standards, None, 2).unwrap();
    fs::write(repo.path().join("more.txt"), "gamma\n").unwrap();
    review::start(&space, "sp1", repo.path(), None, 3).unwrap();

    let reading = start(&shell(), &space, "sp1", repo.path()).unwrap();

    assert_eq!(reading.round, 2);
}

#[test]
fn start_reports_a_task_that_was_not_sent() {
    let (_state, repo, space) = reviewed();
    let hc = FakeHc {
        first_message: Some(FirstMessage {
            sent: false,
            reason: Some("a trust dialogue is open".to_string()),
        }),
        ..shell()
    };

    let reading = start(&hc, &space, "sp1", repo.path()).unwrap();

    assert!(!reading.task_sent);
    assert_eq!(reading.reason.as_deref(), Some("a trust dialogue is open"));
}

#[test]
fn start_works_from_a_folder_under_the_worktrees_root() {
    let (_state, repo, space) = reviewed();
    let deep = repo.path().join("deep");
    fs::create_dir(&deep).unwrap();
    let hc = shell();

    start(&hc, &space, "sp1", &deep).unwrap();

    assert_eq!(
        hc.launched.borrow()[0].cwd,
        Some(git::root(repo.path()).unwrap())
    );
}

#[test]
fn start_tells_the_reviewer_what_the_round_holds_back() {
    let (_state, repo, space) = reviewed();
    fs::write(repo.path().join("work.txt"), "changed\n").unwrap();
    fs::write(repo.path().join(".env"), "TOKEN=1\n").unwrap();
    let before = start(&shell(), &space, "sp1", repo.path()).unwrap();
    review::start(&space, "sp1", repo.path(), None, 2).unwrap();

    let after = start(&shell(), &space, "sp1", repo.path()).unwrap();

    let told = "1 new file is held back from the round for the size or the name: \
                `.env` (named like a secret). The worktree has each one";
    let read = |reading: &Reading| fs::read_to_string(&reading.brief).unwrap();
    assert!(!read(&before).contains("held back"), "{}", read(&before));
    assert!(read(&after).contains(told), "{}", read(&after));
}
