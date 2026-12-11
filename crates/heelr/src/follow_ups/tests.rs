//! The tests of a follow-up: adding one, changing it, and reading a comment's thread.

use std::fs;

use tempfile::TempDir;

use super::*;
use crate::comments::{self, Said};
use crate::findings::Proposal;
use crate::marks::{self, Mark};
use crate::reviewer::fixture::{a_finding, name_of, reviewed};
use crate::submit::{Submission, Verdict};

/// A review whose round 1 holds C1 on line 1 and C2 on line 2 of `work.txt`. The worker
/// has answered C1 and not C2.
fn answered() -> (TempDir, TempDir, Space) {
    let (state, repo, space) = reviewed();
    for line in [1, 2] {
        let said = Said {
            file: Some("work.txt".to_string()),
            line: Some(line),
            body: "name this".to_string(),
            ..Said::default()
        };
        comments::add(&space, repo.path(), said, 5).unwrap();
    }
    answer(&space, &repo, "C1", "it counts", 6);
    (state, repo, space)
}

fn answer(space: &Space, repo: &TempDir, id: &str, note: &str, at: u64) {
    findings::reply(space, repo.path(), id, Proposal::Answered, note, at).unwrap();
}

fn log(space: &Space, repo: &TempDir) -> Vec<Entry> {
    space.threads(&name_of(repo)).read().unwrap().records
}

fn log_lines(space: &Space, repo: &TempDir) -> Vec<String> {
    let text = fs::read_to_string(space.threads(&name_of(repo)).path()).unwrap();
    text.lines().map(String::from).collect()
}

/// A submission that sent the follow-ups on `follow_ups`, as the log holds it.
fn sending(id: &str, follow_ups: &[&str]) -> Entry {
    Entry::Submission(Submission {
        id: id.to_string(),
        round: 1,
        at: 9,
        verdict: Verdict::Comment,
        body: None,
        comments: Vec::new(),
        marks: Vec::new(),
        follow_ups: follow_ups.iter().map(ToString::to_string).collect(),
        agreed: Vec::new(),
    })
}

#[test]
fn add_records_a_follow_up_on_an_answered_comment() {
    let (_state, repo, space) = answered();

    let followed = add(&space, repo.path(), "C1", " which rows? ", 8).unwrap();

    let pending = FollowUp {
        on: "C1".to_string(),
        at: 8,
        body: "which rows?".to_string(),
        asked: false,
    };
    assert_eq!(followed.follow_up, pending);
    assert_eq!((followed.replaced, followed.removed), (false, false));
    assert_eq!(
        log_lines(&space, &repo).last().unwrap(),
        r#"{"record":"follow-up","on":"C1","at":8,"body":"which rows?"}"#
    );
    assert_eq!(
        followed.to_text(),
        "your follow-up on C1 is pending, and goes when you submit"
    );
}

#[test]
fn add_refuses_a_comment_the_worker_has_not_answered() {
    let (_state, repo, space) = answered();
    let before = log_lines(&space, &repo);

    let result = add(&space, repo.path(), "C2", "which rows?", 8);

    let error = result.unwrap_err();
    assert_eq!(
        error.to_string(),
        "the worker hasn't answered C2, so there's nothing to follow up on: `heelr review show` prints each comment's latest answer"
    );
    assert_eq!(log_lines(&space, &repo), before);
}

#[test]
fn add_refuses_a_comment_the_review_does_not_hold_and_an_empty_body() {
    let (_state, repo, space) = answered();
    let before = log_lines(&space, &repo);

    let unknown = add(&space, repo.path(), "C7", "which rows?", 8);
    let empty = add(&space, repo.path(), "C1", "  ", 8);

    assert!(
        matches!(&unknown, Err(Error::NoComment { id, .. }) if id == "C7"),
        "{unknown:?}"
    );
    assert!(matches!(empty, Err(Error::CommentEmpty)), "{empty:?}");
    assert_eq!(log_lines(&space, &repo), before);
}

#[test]
fn add_puts_a_changed_follow_up_last_and_leaves_the_other_lines() {
    let (_state, repo, space) = answered();
    add(&space, repo.path(), "C1", "which rows?", 8).unwrap();
    answer(&space, &repo, "C2", "later", 9);
    let before = log_lines(&space, &repo);

    let followed = add(&space, repo.path(), "C1", "which rows, and why?", 10).unwrap();

    assert!(followed.replaced);
    let after = log_lines(&space, &repo);
    assert_eq!(&after[..3], &before[..3]);
    assert_eq!(&after[3..after.len() - 1], &before[4..]);
    assert_eq!(
        after.last().unwrap(),
        r#"{"record":"follow-up","on":"C1","at":10,"body":"which rows, and why?"}"#
    );
    assert_eq!(
        followed.to_text(),
        "changed your pending follow-up on C1, which goes when you submit"
    );
}

#[test]
fn listed_counts_every_answer_before_a_pending_follow_up() {
    let (_state, repo, space) = answered();
    add(&space, repo.path(), "C1", "which rows?", 8).unwrap();
    answer(&space, &repo, "C1", "all of them", 9);

    let said = listed(&log(&space, &repo), "C1");

    assert_eq!(said.len(), 1);
    assert_eq!(said[0].after, 2);
}

#[test]
fn add_adds_a_follow_up_beside_one_that_went_to_the_worker() {
    let (_state, repo, space) = answered();
    add(&space, repo.path(), "C1", "which rows?", 8).unwrap();
    let threads = space.threads(&name_of(&repo));
    threads.append(&sending("S1", &["C1"])).unwrap();

    let followed = add(&space, repo.path(), "C1", "and the columns", 10).unwrap();
    let again = add(&space, repo.path(), "C1", "and the columns?", 11).unwrap();

    assert_eq!((followed.replaced, again.replaced), (false, true));
    let bodies: Vec<(String, Option<String>)> = listed(&log(&space, &repo), "C1")
        .into_iter()
        .map(|said| (said.body, said.sent))
        .collect();
    assert_eq!(
        bodies,
        [
            ("which rows?".to_string(), Some("S1".to_string())),
            ("and the columns?".to_string(), None),
        ]
    );
}

#[test]
fn remove_takes_out_the_follow_up_you_hold_and_no_other() {
    let (_state, repo, space) = answered();
    answer(&space, &repo, "C2", "it sorts", 6);
    add(&space, repo.path(), "C1", "which rows?", 8).unwrap();
    let before = log_lines(&space, &repo);
    add(&space, repo.path(), "C2", "why last?", 8).unwrap();

    let removed = remove(&space, repo.path(), "C2").unwrap();

    assert!(removed.removed);
    assert_eq!(removed.follow_up.body, "why last?");
    assert_eq!(log_lines(&space, &repo), before);
    assert_eq!(removed.to_text(), "removed your pending follow-up on C2");
}

#[test]
fn remove_refuses_a_comment_with_no_pending_follow_up() {
    let (_state, repo, space) = answered();
    add(&space, repo.path(), "C1", "which rows?", 8).unwrap();
    let threads = space.threads(&name_of(&repo));
    threads.append(&sending("S1", &["C1"])).unwrap();
    let before = log_lines(&space, &repo);

    let result = remove(&space, repo.path(), "C1");

    assert_eq!(
        result.unwrap_err().to_string(),
        "C1 has no pending follow-up: one that went to the worker can't be removed"
    );
    assert_eq!(log_lines(&space, &repo), before);
}

#[test]
fn listed_counts_the_answers_before_each_follow_up_and_names_its_submission() {
    let (_state, repo, space) = answered();
    let threads = space.threads(&name_of(&repo));
    add(&space, repo.path(), "C1", "which rows?", 8).unwrap();
    threads.append(&sending("S1", &["C1"])).unwrap();
    answer(&space, &repo, "C1", "all of them", 10);
    let asked = FollowUp {
        on: "C1".to_string(),
        at: 11,
        body: "since when?".to_string(),
        asked: true,
    };
    threads.append(&Entry::FollowUp(asked)).unwrap();
    // A submission sends what's pending, and never what went at once.
    threads.append(&sending("S2", &["C1"])).unwrap();
    add(&space, repo.path(), "C1", "and now?", 12).unwrap();

    let said = listed(&log(&space, &repo), "C1");

    let places: Vec<(u32, bool, Option<&str>, bool)> = said
        .iter()
        .map(|one| (one.after, one.asked, one.sent.as_deref(), one.pending()))
        .collect();
    assert_eq!(
        places,
        [
            (1, false, Some("S1"), false),
            (2, true, None, false),
            (2, false, None, true),
        ]
    );
    let lines: Vec<String> = said.iter().map(Listed::to_line).collect();
    assert_eq!(
        lines,
        [
            "you followed up (sent in submission S1): which rows?",
            "you followed up (asked): since when?",
            "you followed up (pending): and now?",
        ]
    );
}

#[test]
fn to_send_gives_each_comment_with_a_pending_follow_up_in_the_comments_order() {
    let (_state, repo, space) = answered();
    answer(&space, &repo, "C2", "it sorts", 6);
    let threads = space.threads(&name_of(&repo));

    let none = to_send(&log(&space, &repo));
    add(&space, repo.path(), "C2", "why last?", 8).unwrap();
    add(&space, repo.path(), "C1", "which rows?", 8).unwrap();
    let both = to_send(&log(&space, &repo));
    threads.append(&sending("S1", &["C2"])).unwrap();
    let after = to_send(&log(&space, &repo));

    assert_eq!(none, Vec::<String>::new());
    assert_eq!(both, ["C1", "C2"]);
    assert_eq!(after, ["C1"]);
}

#[test]
fn of_gives_the_follow_ups_of_the_comments_it_is_asked_about() {
    let (_state, repo, space) = answered();
    answer(&space, &repo, "C2", "it sorts", 6);
    add(&space, repo.path(), "C2", "why last?", 8).unwrap();
    add(&space, repo.path(), "C1", "which rows?", 8).unwrap();

    let both = of(&space, &name_of(&repo), &["C1", "C2"]).unwrap();
    let second = of(&space, &name_of(&repo), &["C2"]).unwrap();

    let on = |said: &[Listed]| -> Vec<String> { said.iter().map(|one| one.on.clone()).collect() };
    assert_eq!(on(&both), ["C1", "C2"]);
    assert_eq!(on(&second), ["C2"]);
}

#[test]
fn exchange_gives_the_thread_in_the_order_it_was_said() {
    let (_state, repo, space) = answered();
    let threads = space.threads(&name_of(&repo));
    add(&space, repo.path(), "C1", "which rows?", 8).unwrap();
    threads.append(&sending("S1", &["C1"])).unwrap();
    findings::reply(&space, repo.path(), "C1", Proposal::Fixed, "named them", 10).unwrap();
    marks::give(&space, repo.path(), "C1", Some(Mark::Question), 11).unwrap();
    add(&space, repo.path(), "C1", "named what?", 12).unwrap();
    let entries = log(&space, &repo);
    let comment = Subject::find(&entries, "C1", "work").unwrap();

    let with_pending = exchange(&entries, comment, 1, "###", true);
    let sent_alone = exchange(&entries, comment, 2, "##", false);

    let sent = "The engineer said:\n\nname this\n\n```\nalpha\n```\n\n\
         You proposed answered:\n\nit counts\n\n\
         The engineer followed up:\n\nwhich rows?\n\n\
         You proposed fixed:\n\nnamed them\n\n\
         The engineer marked that answer ❓: the engineer can't tell what your answer means.\n";
    assert_eq!(
        with_pending,
        format!("### C1: `work.txt:1`\n\n{sent}\nThe engineer followed up:\n\nnamed what?\n")
    );
    assert_eq!(
        sent_alone,
        format!("## C1: `work.txt:1`, as round 1 froze it\n\n{sent}")
    );
}

/// The review of `answered`, with the finding F1 on line 2 of `work.txt`, which the
/// worker hasn't answered.
fn found() -> (TempDir, TempDir, Space) {
    let (state, repo, space) = answered();
    findings::record(&space, repo.path(), None, a_finding(), 7).unwrap();
    (state, repo, space)
}

#[test]
fn add_records_a_follow_up_on_a_finding_the_worker_has_not_answered() {
    let (_state, repo, space) = found();

    let followed = add(&space, repo.path(), "F1", "beta is read in main", 8).unwrap();
    let unknown = add(&space, repo.path(), "F7", "beta is read in main", 8);

    assert_eq!(followed.follow_up.on, "F1");
    assert_eq!(
        log_lines(&space, &repo).last().unwrap(),
        r#"{"record":"follow-up","on":"F1","at":8,"body":"beta is read in main"}"#
    );
    assert_eq!(to_send(&log(&space, &repo)), ["F1"]);
    assert!(
        matches!(&unknown, Err(Error::NoFinding { id, .. }) if id == "F7"),
        "{unknown:?}"
    );
}

#[test]
fn exchange_puts_a_mark_on_an_unanswered_finding_straight_after_the_finding() {
    let (_state, repo, space) = found();
    marks::give(&space, repo.path(), "F1", Some(Mark::Down), 8).unwrap();
    add(&space, repo.path(), "F1", "beta is read in main", 9).unwrap();
    let entries = log(&space, &repo);
    let finding = Subject::find(&entries, "F1", "work").unwrap();

    let thread = exchange(&entries, finding, 1, "###", true);

    assert_eq!(
        thread,
        "### F1: `work.txt:2`\n\nThe standards reviewer found, as `must`:\n\nbeta is never read\n\n\
         Failure scenario: a caller that passes beta gets alpha\n\n```\nbeta\n```\n\n\
         The engineer marked the finding 👎: the engineer disputes the finding, so don't \
         change the code for it, and reply `--wontfix`.\n\n\
         The engineer followed up:\n\nbeta is read in main\n"
    );
}

#[test]
fn exchange_puts_a_mark_on_a_findings_answer_straight_after_that_answer() {
    let (_state, repo, space) = found();
    findings::reply(&space, repo.path(), "F1", Proposal::Fixed, "read it", 8).unwrap();
    marks::give(&space, repo.path(), "F1", Some(Mark::Question), 9).unwrap();
    let entries = log(&space, &repo);
    let finding = Subject::find(&entries, "F1", "work").unwrap();

    let thread = exchange(&entries, finding, 1, "###", true);

    assert!(
        thread.ends_with(
            "```\nbeta\n```\n\nYou proposed fixed:\n\nread it\n\n\
             The engineer marked that answer ❓: the engineer can't tell what your answer means.\n"
        ),
        "{thread}"
    );
}

#[test]
fn a_follow_up_and_an_answer_on_a_finding_its_thread_stands_for_are_in_the_thread() {
    let (_state, repo, space) = found();
    let lesser = crate::findings::Report {
        severity: crate::findings::Severity::Note,
        summary: "beta is misnamed".to_string(),
        ..a_finding()
    };
    findings::record(&space, repo.path(), None, lesser, 7).unwrap();

    let followed = add(&space, repo.path(), "F2", "which caller?", 8).unwrap();
    findings::reply(&space, repo.path(), "F2", Proposal::Answered, "main", 9).unwrap();

    assert_eq!(followed.follow_up.on, "F1");
    let entries = log(&space, &repo);
    let said: Vec<(String, u32)> = listed(&entries, "F1")
        .into_iter()
        .map(|one| (one.on, one.after))
        .collect();
    // A pending follow-up counts every answer in its thread, and the answer on F2 is one.
    assert_eq!(said, [("F1".to_string(), 1)]);
    assert_eq!(to_send(&entries), ["F1"]);
    let finding = Subject::find(&entries, "F2", "work").unwrap();
    let thread = exchange(&entries, finding, 1, "###", true);
    assert!(thread.starts_with("### F1: `work.txt:2`"), "{thread}");
    assert!(
        thread.ends_with(
            "The engineer followed up:\n\nwhich caller?\n\nYou proposed answered:\n\nmain\n"
        ),
        "{thread}"
    );
}
