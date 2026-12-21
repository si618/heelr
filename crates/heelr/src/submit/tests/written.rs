//! What `submit` records and what the file it writes says.

use std::assert_matches;

use super::*;
use crate::error::error_of;

#[test]
fn submit_records_the_verdict_with_the_round_s_pending_comments() {
    let (_state, repo, space) = commented();
    comment_on(&space, &repo, 1, "and this");
    let hc = with_worker();

    let submitted = submit_as(&hc, &space, &repo, Verdict::RequestChanges).unwrap();

    let expected = Submission {
        id: "S1".to_string(),
        round: 1,
        at: 9,
        verdict: Verdict::RequestChanges,
        body: None,
        comments: vec!["C1".to_string(), "C2".to_string()],
        marks: Vec::new(),
        follow_ups: Vec::new(),
        agreed: Vec::new(),
    };
    assert_eq!(submitted.submission, expected);
    assert_eq!(logged(&space, &repo), [expected]);
}

/// The review of `commented`, after its worker answered C1 and the engineer marked the
/// answer.
fn marked(mark: marks::Mark) -> (TempDir, TempDir, Space, FakeHc) {
    let (state, repo, space) = commented();
    let hc = with_worker();
    submit_as(&hc, &space, &repo, Verdict::Comment).unwrap();
    let fixed = findings::Proposal::Fixed;
    findings::reply(&space, repo.path(), "C1", fixed, "named it `total`", 10).unwrap();
    marks::give(&space, repo.path(), "C1", Some(mark), 11).unwrap();
    (state, repo, space, hc)
}

#[test]
fn submit_sends_a_thumb_down_with_its_comment_and_the_answer_it_is_on() {
    let (_state, repo, space, hc) = marked(marks::Mark::Down);

    let submitted = submit_as(&hc, &space, &repo, Verdict::Comment).unwrap();

    assert_eq!(submitted.submission.marks, ["C1"]);
    assert_eq!(submitted.submission.comments, Vec::<String>::new());
    assert_eq!(
        submitted.submission.to_line(),
        "S2 commented on round 1, with your marks on C1"
    );
    let file = fs::read_to_string(space.submission(&name_of(&repo), "S2")).unwrap();
    let section = "\n## Your answers the engineer marked\n\n\
        ### C1: 👎 the engineer doesn't accept your answer\n\n\
        The engineer said, on `work.txt:2`:\n\nname this\n\n\
        You proposed fixed:\n\nnamed it `total`\n\n## What to do\n\n";
    assert!(file.contains(section), "{file}");
    assert!(!file.contains("## Comments"), "{file}");
    assert!(
        file.contains("If you change nothing, don't deliver again."),
        "{file}"
    );
    assert!(
        file.contains("work out what the answer missed: 👎 says it doesn't settle the comment, and ❓ that the engineer can't tell what it means. Then answer it again by its id: `heelr review reply <id> --fixed"),
        "{file}"
    );
}

#[test]
fn submit_sends_a_mark_once_and_never_a_thumb_up() {
    let (_state, repo, space, hc) = marked(marks::Mark::Question);
    let (_other, liked, liking, worker) = marked(marks::Mark::Up);

    submit_as(&hc, &space, &repo, Verdict::Comment).unwrap();
    let again = submit_as(&hc, &space, &repo, Verdict::Comment);
    let up = submit_as(&worker, &liking, &liked, Verdict::Comment);

    assert_matches!(error_of(&again), Some(Error::SubmitEmpty));
    assert_matches!(error_of(&up), Some(Error::SubmitEmpty));
}

#[test]
fn the_file_asks_for_each_marked_answer_and_each_comment_when_it_sends_both() {
    let (_state, repo, space, hc) = marked(marks::Mark::Question);
    comment_on(&space, &repo, 1, "and this");

    submit_as(&hc, &space, &repo, Verdict::RequestChanges).unwrap();

    let file = fs::read_to_string(space.submission(&name_of(&repo), "S2")).unwrap();
    assert!(
        file.contains("### C1: ❓ the engineer can't tell what your answer means"),
        "{file}"
    );
    assert!(
        file.contains("Then answer it again, and each comment, by its id: `heelr"),
        "{file}"
    );
    assert!(file.contains("say why with `--wontfix`."), "{file}");
}

#[test]
fn submit_names_the_verdict_in_the_line_and_in_the_file() {
    let (_state, repo, space) = commented();
    let hc = with_worker();

    submit_as(&hc, &space, &repo, Verdict::Comment).unwrap();
    comment_on(&space, &repo, 1, "good");
    submit_as(&hc, &space, &repo, Verdict::Approve).unwrap();

    let sent = hc.sent.borrow();
    assert!(sent[0].1.contains("and left comments. Run"), "{sent:?}");
    assert!(sent[1].1.contains("approved round 1"), "{sent:?}");
    assert!(sent[1].1.contains("--submission S2"), "{sent:?}");
    let file = |id: &str| fs::read_to_string(space.submission(&name_of(&repo), id)).unwrap();
    assert!(
        file("S1").contains("and gives no verdict."),
        "{}",
        file("S1")
    );
    assert!(file("S2").contains("and approves it."), "{}", file("S2"));
    assert!(file("S2").contains("Change the code only where"));
    assert!(!file("S2").contains("Make each change"));
}

#[test]
fn the_file_says_how_to_answer_a_comment_only_when_it_sends_one() {
    let (_state, repo, space) = commented();
    let hc = with_worker();
    let said = |verdict| Said {
        body: Some("split it".to_string()),
        ..saying(verdict)
    };

    submit_as(&hc, &space, &repo, Verdict::RequestChanges).unwrap();
    submit(
        &hc,
        &space,
        "sp1",
        repo.path(),
        said(Verdict::RequestChanges),
        9,
    )
    .unwrap();
    comment_on(&space, &repo, 1, "good");
    submit_as(&hc, &space, &repo, Verdict::Comment).unwrap();
    submit(&hc, &space, "sp1", repo.path(), said(Verdict::Approve), 9).unwrap();

    let file = |id: &str| fs::read_to_string(space.submission(&name_of(&repo), id)).unwrap();
    let reply = "Answer each comment by its id: `heelr review reply <id> --fixed --note \"<what you changed>\"`, `--wontfix --note \"<why>\"` when you leave the code as it is, or `--answered --note \"<the answer>\"` for a question. ";
    assert!(
        file("S1").contains(&format!("asks for. {reply}Then run")),
        "{}",
        file("S1")
    );
    assert!(file("S1").ends_with("say why with `--wontfix`.\n"));
    assert!(!file("S2").contains("heelr review reply"), "{}", file("S2"));
    assert!(
        file("S2").ends_with("say why when you end your turn. Answer a question the same way.\n")
    );
    assert!(
        file("S3").contains(&format!("asks you to. {reply}If you change")),
        "{}",
        file("S3")
    );
    assert!(file("S3").ends_with("If you change nothing, don't deliver again.\n"));
    assert!(!file("S4").contains("heelr review reply"), "{}", file("S4"));
    assert!(file("S4").ends_with(
        "If you change nothing, answer what the engineer asks when you end your turn, and don't deliver again.\n"
    ));
}

#[test]
fn submit_sends_a_comment_once() {
    let (_state, repo, space) = commented();
    let hc = with_worker();
    submit_as(&hc, &space, &repo, Verdict::Comment).unwrap();
    comment_on(&space, &repo, 1, "and this");

    let second = submit_as(&hc, &space, &repo, Verdict::RequestChanges).unwrap();

    assert_eq!(second.submission.id, "S2");
    assert_eq!(second.submission.comments, ["C2"]);
    let written = fs::read_to_string(second.path.unwrap()).unwrap();
    assert!(!written.contains("### C1"), "{written}");
    assert!(!written.contains("name this"), "{written}");
}

#[test]
fn submit_sends_a_comment_pending_on_an_earlier_round_and_says_which() {
    let (_state, repo, space) = commented();
    fs::write(repo.path().join("work.txt"), "alpha\nbeta\ngamma\n").unwrap();
    review::start(&space, "sp1", repo.path(), None, 6).unwrap();
    let hc = with_worker();

    let submitted = submit_as(&hc, &space, &repo, Verdict::RequestChanges).unwrap();

    assert_eq!(submitted.submission.round, 2);
    assert_eq!(submitted.submission.comments, ["C1"]);
    let written = fs::read_to_string(submitted.path.unwrap()).unwrap();
    assert!(
        written.contains("### C1: `work.txt:2`, as round 1 froze it\n"),
        "{written}"
    );
}

#[test]
fn submit_leaves_a_later_round_s_comment_pending_when_it_names_an_earlier_round() {
    let (_state, repo, space) = commented();
    fs::write(repo.path().join("work.txt"), "alpha\nbeta\ngamma\n").unwrap();
    review::start(&space, "sp1", repo.path(), None, 6).unwrap();
    comment_on(&space, &repo, 3, "why gamma");
    let hc = with_worker();
    let said = Said {
        round: Some(1),
        ..saying(Verdict::Comment)
    };

    let submitted = submit(&hc, &space, "sp1", repo.path(), said, 9).unwrap();

    assert_eq!(submitted.submission.round, 1);
    assert_eq!(submitted.submission.comments, ["C1"]);
}

#[test]
fn submit_refuses_a_round_the_review_does_not_have() {
    let (_state, repo, space) = commented();
    let said = Said {
        round: Some(2),
        ..saying(Verdict::Approve)
    };

    let refused = submit(&with_worker(), &space, "sp1", repo.path(), said, 9).unwrap_err();

    assert_matches!(
        refused.downcast_ref::<Error>(),
        Some(Error::NoRound { round: 2, .. })
    );
}

#[test]
fn submit_writes_the_body_and_each_kind_of_place() {
    let (_state, repo, space) = reviewed();
    deliver(&space, "fix-anchors", repo.path(), 0);
    let add = |said: comments::Said| comments::add(&space, repo.path(), said, 5).unwrap();
    add(comments::Said {
        file: Some("work.txt".to_string()),
        line: Some(1),
        end_line: Some(2),
        body: "both".to_string(),
        ..comments::Said::default()
    });
    add(comments::Said {
        file: Some("work.txt".to_string()),
        body: "the file".to_string(),
        ..comments::Said::default()
    });
    add(comments::Said {
        body: "all of it".to_string(),
        ..comments::Said::default()
    });
    let said = Said {
        body: Some("  split this\nin two \n".to_string()),
        ..saying(Verdict::RequestChanges)
    };

    let submitted = submit(&with_worker(), &space, "sp1", repo.path(), said, 9).unwrap();

    assert_eq!(
        submitted.submission.body.as_deref(),
        Some("split this\nin two")
    );
    let written = fs::read_to_string(submitted.path.unwrap()).unwrap();
    assert!(
        written.contains("## What the engineer says\n\nsplit this\nin two\n\n## Comments\n"),
        "{written}"
    );
    assert!(
        written.contains("### C1: `work.txt:1-2`\n\nboth\n\n```\nalpha\nbeta\n```\n"),
        "{written}"
    );
    assert!(
        written.contains("### C2: `work.txt`\n\nthe file\n\n### C3: the round\n\nall of it\n"),
        "{written}"
    );
}

#[test]
fn submit_says_a_line_of_the_old_side_is_in_the_file_as_it_was() {
    let (state, repo) = (TempDir::new().unwrap(), crate::git::fixture::repository());
    let space = Space::own(state.path(), "sp1").unwrap();
    fs::write(repo.path().join("work.txt"), "one\ntwo\n").unwrap();
    crate::git::fixture::run(repo.path(), &["add", "."]);
    crate::git::fixture::run(repo.path(), &["commit", "--quiet", "-m", "base"]);
    fs::write(repo.path().join("work.txt"), "one\n").unwrap();
    review::start(&space, "sp1", repo.path(), Some("HEAD"), 1).unwrap();
    let said = comments::Said {
        file: Some("work.txt".to_string()),
        line: Some(2),
        side: Side::Old,
        body: "why remove it".to_string(),
        ..comments::Said::default()
    };
    comments::add(&space, repo.path(), said, 5).unwrap();

    let submitted = submit_as(&with_worker(), &space, &repo, Verdict::Comment).unwrap();

    let written = fs::read_to_string(submitted.path.unwrap()).unwrap();
    assert!(
        written.contains(
            "### C1: `work.txt:2`, in the file as it was before your work\n\nwhy remove it\n\n```\ntwo\n```\n"
        ),
        "{written}"
    );
}

#[test]
fn submit_refuses_changes_or_a_comment_with_nothing_said() {
    let (_state, repo, space) = reviewed();
    deliver(&space, "fix-anchors", repo.path(), 0);
    let hc = with_worker();
    let blank = Said {
        body: Some(" \n".to_string()),
        ..saying(Verdict::Comment)
    };

    let changes = submit_as(&hc, &space, &repo, Verdict::RequestChanges).unwrap_err();
    let comment = submit(&hc, &space, "sp1", repo.path(), blank, 9).unwrap_err();

    assert_matches!(changes.downcast_ref::<Error>(), Some(Error::SubmitEmpty));
    assert_matches!(comment.downcast_ref::<Error>(), Some(Error::SubmitEmpty));
    assert_eq!(logged(&space, &repo), []);
    assert_eq!(hc.sent.borrow().len(), 0);
}

/// A review whose worker answered C1, which S1 sent, and whose engineer holds a
/// follow-up on it.
fn followed_up() -> (TempDir, TempDir, Space, FakeHc) {
    let (state, repo, space) = commented();
    let hc = with_worker();
    submit_as(&hc, &space, &repo, Verdict::Comment).unwrap();
    let fixed = findings::Proposal::Fixed;
    findings::reply(&space, repo.path(), "C1", fixed, "named it `total`", 10).unwrap();
    follow_ups::add(&space, repo.path(), "C1", "total of what?", 11).unwrap();
    (state, repo, space, hc)
}

#[test]
fn submit_sends_a_pending_follow_up_with_its_comments_thread() {
    let (_state, repo, space, hc) = followed_up();

    let submitted = submit_as(&hc, &space, &repo, Verdict::Comment).unwrap();

    assert_eq!(submitted.submission.follow_ups, ["C1"]);
    assert_eq!(submitted.submission.comments, Vec::<String>::new());
    assert_eq!(
        submitted.submission.to_line(),
        "S2 commented on round 1, with your follow-ups on C1"
    );
    let file = fs::read_to_string(space.submission(&name_of(&repo), "S2")).unwrap();
    let section = "\n## Your answers the engineer followed up on\n\n\
        ### C1: `work.txt:2`\n\nThe engineer said:\n\nname this\n\n```\nbeta\n```\n\n\
        You proposed fixed:\n\nnamed it `total`\n\n\
        The engineer followed up:\n\ntotal of what?\n\n## What to do\n\n";
    assert!(file.contains(section), "{file}");
    assert!(
        file.contains("asks you to. For each follow-up, read its thread in order, and answer what the engineer said last, by its id: `heelr review reply <id> --fixed"),
        "{file}"
    );
    assert!(
        file.ends_with("If you change nothing, don't deliver again.\n"),
        "{file}"
    );
    let read = read(&space, repo.path(), "S2").unwrap();
    assert_eq!(read.follow_ups, ["C1"]);
}

#[test]
fn submit_sends_a_follow_up_once() {
    let (_state, repo, space, hc) = followed_up();

    submit_as(&hc, &space, &repo, Verdict::Comment).unwrap();
    let again = submit_as(&hc, &space, &repo, Verdict::Comment);

    assert_matches!(error_of(&again), Some(Error::SubmitEmpty));
}

#[test]
fn submit_puts_a_pending_follow_up_after_an_answer_the_worker_gave_since() {
    let (_state, repo, space, hc) = followed_up();
    let answered = findings::Proposal::Answered;
    findings::reply(&space, repo.path(), "C1", answered, "and `count`", 12).unwrap();

    submit_as(&hc, &space, &repo, Verdict::Comment).unwrap();

    let file = fs::read_to_string(space.submission(&name_of(&repo), "S2")).unwrap();
    assert!(
        file.contains(
            "named it `total`\n\nYou proposed answered:\n\nand `count`\n\nThe engineer followed up:\n\ntotal of what?\n"
        ),
        "{file}"
    );
    let entries: Vec<Entry> = space.threads(&name_of(&repo)).read().unwrap().records;
    let last: Vec<&str> = entries[entries.len() - 3..]
        .iter()
        .map(|entry| match entry {
            Entry::Reply(_) => "reply",
            Entry::FollowUp(_) => "follow-up",
            Entry::Submission(_) => "submission",
            _ => "other",
        })
        .collect();
    assert_eq!(last, ["reply", "follow-up", "submission"]);
}

#[test]
fn submit_lists_a_pending_comment_it_follows_up_on_in_its_thread_alone() {
    let (_state, repo, space) = commented();
    let hc = with_worker();
    let answered = findings::Proposal::Answered;
    findings::reply(&space, repo.path(), "C1", answered, "it counts", 10).unwrap();
    follow_ups::add(&space, repo.path(), "C1", "counts what?", 11).unwrap();

    let submitted = submit_as(&hc, &space, &repo, Verdict::Comment).unwrap();

    assert_eq!(submitted.submission.comments, ["C1"]);
    assert_eq!(submitted.submission.follow_ups, ["C1"]);
    let file = fs::read_to_string(space.submission(&name_of(&repo), "S1")).unwrap();
    assert_eq!(file.matches("### C1").count(), 1, "{file}");
    assert!(!file.contains("\n## Comments\n"), "{file}");
}

#[test]
fn the_file_shows_a_mark_in_its_thread_when_a_follow_up_goes_with_it() {
    let (_state, repo, space, hc) = followed_up();
    marks::give(&space, repo.path(), "C1", Some(marks::Mark::Down), 12).unwrap();
    comment_on(&space, &repo, 1, "and this");

    let submitted = submit_as(&hc, &space, &repo, Verdict::RequestChanges).unwrap();

    assert_eq!(submitted.submission.marks, ["C1"]);
    assert_eq!(
        submitted.submission.to_line(),
        "S2 asked for changes on round 1, with C2, and your marks on C1, and your follow-ups on C1"
    );
    let file = fs::read_to_string(space.submission(&name_of(&repo), "S2")).unwrap();
    assert!(
        !file.contains("## Your answers the engineer marked"),
        "{file}"
    );
    assert!(
        file.contains(
            "named it `total`\n\nThe engineer marked that answer 👎: the engineer doesn't accept your answer.\n\nThe engineer followed up:\n\ntotal of what?\n"
        ),
        "{file}"
    );
    assert!(
        file.contains("for a question. For each follow-up, read its thread in order, and answer what the engineer said last, on the thread's id, in the same way. Then run"),
        "{file}"
    );
    assert!(file.ends_with("say why with `--wontfix`.\n"), "{file}");
}

#[test]
fn of_round_gives_a_later_rounds_submission_that_sent_a_follow_up_on_its_comment() {
    let (_state, repo, space, hc) = followed_up();
    fs::write(repo.path().join("work.txt"), "alpha\nbeta\ngamma\n").unwrap();
    review::start(&space, "sp1", repo.path(), None, 12).unwrap();

    let submitted = submit_as(&hc, &space, &repo, Verdict::Comment).unwrap();

    assert_eq!(submitted.submission.round, 2);
    let ids: Vec<String> = logged(&space, &repo)
        .into_iter()
        .map(|submission| submission.id)
        .collect();
    assert_eq!(ids, ["S1", "S2"]);
}

/// The review of `commented`, after a submission sent C1, with the finding F1 on line 2
/// of `work.txt`, which the worker hasn't answered.
fn found() -> (TempDir, TempDir, Space, FakeHc) {
    let (state, repo, space) = commented();
    let hc = with_worker();
    submit_as(&hc, &space, &repo, Verdict::Comment).unwrap();
    let finding = crate::reviewer::fixture::a_finding();
    findings::record(&space, repo.path(), None, finding, 10).unwrap();
    (state, repo, space, hc)
}

#[test]
fn submit_tells_the_worker_not_to_fix_a_finding_the_engineer_disputes() {
    let (_state, repo, space, hc) = found();
    marks::give(&space, repo.path(), "F1", Some(marks::Mark::Down), 11).unwrap();

    let submitted = submit_as(&hc, &space, &repo, Verdict::Comment).unwrap();

    assert_eq!(submitted.submission.marks, ["F1"]);
    assert_eq!(
        submitted.submission.to_line(),
        "S2 commented on round 1, with your marks on F1"
    );
    let file = fs::read_to_string(space.submission(&name_of(&repo), "S2")).unwrap();
    let section = "\n## Findings the engineer marked or followed up on\n\n\
        ### F1: `work.txt:2`\n\nThe standards reviewer found, as `must`:\n\nbeta is never read\n\n\
        Failure scenario: a caller that passes beta gets alpha\n\n```\nbeta\n```\n\n\
        The engineer marked the finding 👎: the engineer disputes the finding, so don't \
        change the code for it, and reply `--wontfix`.\n\n## What to do\n\n";
    assert!(file.contains(section), "{file}");
    assert!(
        !file.contains("## Your answers the engineer marked"),
        "{file}"
    );
    assert!(
        file.contains(
            "A 👎 on a finding you haven't answered says the engineer disputes it: don't \
             fix it, leave the code as it is for that finding, and reply `heelr review \
             reply <id> --wontfix --note \"<that the engineer disputed it>\"`. A ❓ there \
             asks you to explain the finding: change nothing for it, and reply `--answered"
        ),
        "{file}"
    );
    assert!(
        file.ends_with("If you change nothing, don't deliver again.\n"),
        "{file}"
    );
    let read = read(&space, repo.path(), "S2").unwrap();
    assert_eq!(read.marks, ["F1"]);
    assert_eq!(logged(&space, &repo).len(), 2);
}

#[test]
fn submit_tells_the_worker_to_fix_a_finding_the_engineer_agrees_with_and_it_was_not_handed() {
    let (_state, repo, space, hc) = found();
    marks::give(&space, repo.path(), "F1", Some(marks::Mark::Up), 11).unwrap();

    let submitted = submit_as(&hc, &space, &repo, Verdict::Comment).unwrap();
    let again = submit_as(&hc, &space, &repo, Verdict::Comment);

    assert_eq!(submitted.submission.marks, ["F1"]);
    let file = fs::read_to_string(space.submission(&name_of(&repo), "S2")).unwrap();
    assert!(
        file.contains(
            "```\nbeta\n```\n\nThe engineer marked the finding 👍: the engineer agrees with the finding.\n\n## What to do\n"
        ),
        "{file}"
    );
    assert!(
        file.contains(
            "A 👍 on a finding you haven't answered says the engineer agrees with it: fix it, and reply `heelr review reply <id> --fixed --note"
        ),
        "{file}"
    );
    assert_matches!(error_of(&again), Some(Error::SubmitEmpty));
}

#[test]
fn submit_sends_no_thumb_up_on_a_finding_the_worker_already_has_to_fix() {
    let (_state, repo, space, hc) = found();
    crate::state::write_whole(&space.fixes(&name_of(&repo), 1), "### F1: must\n").unwrap();
    marks::give(&space, repo.path(), "F1", Some(marks::Mark::Up), 11).unwrap();

    let up = submit_as(&hc, &space, &repo, Verdict::Comment);
    marks::give(&space, repo.path(), "F1", Some(marks::Mark::Question), 12).unwrap();
    let question = submit_as(&hc, &space, &repo, Verdict::Comment);

    assert_matches!(error_of(&up), Some(Error::SubmitEmpty));
    assert_eq!(question.unwrap().submission.marks, ["F1"]);
}

#[test]
fn submit_sends_a_follow_up_on_a_finding_in_its_thread_with_the_mark_on_its_answer() {
    let (_state, repo, space, hc) = found();
    let fixed = findings::Proposal::Fixed;
    findings::reply(&space, repo.path(), "F1", fixed, "read beta", 11).unwrap();
    marks::give(&space, repo.path(), "F1", Some(marks::Mark::Down), 12).unwrap();
    follow_ups::add(&space, repo.path(), "F1", "main still drops it", 13).unwrap();

    let submitted = submit_as(&hc, &space, &repo, Verdict::RequestChanges).unwrap();

    assert_eq!(submitted.submission.marks, ["F1"]);
    assert_eq!(submitted.submission.follow_ups, ["F1"]);
    let file = fs::read_to_string(space.submission(&name_of(&repo), "S2")).unwrap();
    assert_eq!(file.matches("### F1: ").count(), 1, "{file}");
    assert!(
        file.contains(
            "```\nbeta\n```\n\nYou proposed fixed:\n\nread beta\n\n\
             The engineer marked that answer 👎: the engineer doesn't accept your answer.\n\n\
             The engineer followed up:\n\nmain still drops it\n\n## What to do\n\n"
        ),
        "{file}"
    );
    assert!(
        file.contains("Answer a follow-up on its finding's id too. Then run `heelr run deliver"),
        "{file}"
    );
    assert!(file.contains("say why with `--wontfix`."), "{file}");
}

#[test]
fn submit_sends_a_follow_up_on_a_finding_that_has_no_mark() {
    let (_state, repo, space, hc) = found();
    follow_ups::add(&space, repo.path(), "F1", "which caller?", 11).unwrap();

    let submitted = submit_as(&hc, &space, &repo, Verdict::Comment).unwrap();

    assert_eq!(submitted.submission.marks, Vec::<String>::new());
    assert_eq!(submitted.submission.follow_ups, ["F1"]);
    let file = fs::read_to_string(space.submission(&name_of(&repo), "S2")).unwrap();
    assert!(
        file.contains(
            "```\nbeta\n```\n\nThe engineer followed up:\n\nwhich caller?\n\n## What to do\n"
        ),
        "{file}"
    );
}

#[test]
fn of_round_gives_a_later_rounds_submission_that_sent_a_mark_on_its_finding() {
    let (_state, repo, space, hc) = found();
    marks::give(&space, repo.path(), "F1", Some(marks::Mark::Question), 11).unwrap();
    fs::write(repo.path().join("work.txt"), "alpha\nbeta\ngamma\n").unwrap();
    review::start(&space, "sp1", repo.path(), None, 12).unwrap();

    let submitted = submit_as(&hc, &space, &repo, Verdict::Comment).unwrap();

    assert_eq!(submitted.submission.round, 2);
    let ids: Vec<String> = logged(&space, &repo)
        .into_iter()
        .map(|submission| submission.id)
        .collect();
    assert_eq!(ids, ["S1", "S2"]);
    let file = fs::read_to_string(space.submission(&name_of(&repo), "S2")).unwrap();
    assert!(
        file.contains("### F1: `work.txt:2`, as round 1 froze it\n"),
        "{file}"
    );
}

/// A review whose round 1 holds C1, a question the engineer asked while reading, which
/// its worker answered with a change it will make.
fn agreed() -> (TempDir, TempDir, Space, FakeHc) {
    let (state, repo, space) = reviewed();
    deliver(&space, "fix-anchors", repo.path(), 0);
    let hc = with_worker();
    let said = comments::Said {
        file: Some("work.txt".to_string()),
        line: Some(2),
        body: "use the helper here".to_string(),
        ..comments::Said::default()
    };
    crate::ask::ask(&hc, &space, "sp1", repo.path(), said, 5).unwrap();
    let will_change = findings::Proposal::WillChange;
    findings::reply(
        &space,
        repo.path(),
        "C1",
        will_change,
        "I'll call the helper",
        6,
    )
    .unwrap();
    (state, repo, space, hc)
}

#[test]
fn submit_that_asks_for_changes_has_the_worker_make_the_change_it_agreed_to() {
    let (_state, repo, space, hc) = agreed();
    let waiting = review::show(&space, "sp1", repo.path()).unwrap();

    let submitted = submit_as(&hc, &space, &repo, Verdict::RequestChanges).unwrap();

    assert_eq!(waiting.agreed, ["C1"]);
    assert!(
        waiting.to_text().contains(
            "the worker agreed to change the code for C1, and holds it: `heelr review submit \
             --verdict request-changes` has it make the change"
        ),
        "{}",
        waiting.to_text()
    );
    assert_eq!(submitted.submission.agreed, ["C1"]);
    assert_eq!(submitted.submission.comments, Vec::<String>::new());
    assert_eq!(
        submitted.submission.to_line(),
        "S1 asked for changes on round 1, with the change its worker agreed to on C1"
    );
    let text = fs::read_to_string(submitted.path.unwrap()).unwrap();
    assert!(
        text.contains("\n## Changes you said you'd make\n\n### C1: "),
        "{text}"
    );
    assert!(text.contains("I'll call the helper"), "{text}");
    assert!(
        text.contains(
            "You said you'd change the code for C1 once the engineer submitted the round, and \
             now they have: make each of those changes, and reply on its id with `--fixed"
        ),
        "{text}"
    );
    // The submission settles it, so nothing waits after.
    assert_eq!(
        review::show(&space, "sp1", repo.path()).unwrap().agreed,
        Vec::<String>::new()
    );
}

#[test]
fn submit_that_approves_lets_go_of_the_change_the_worker_agreed_to() {
    let (_state, repo, space, hc) = agreed();

    let submitted = submit_as(&hc, &space, &repo, Verdict::Approve).unwrap();

    assert_eq!(
        submitted.submission.to_line(),
        "S1 approved round 1, without the change its worker agreed to on C1"
    );
    let text = fs::read_to_string(submitted.path.unwrap()).unwrap();
    assert!(
        text.contains(
            "You said you'd change the code for C1, and the engineer didn't ask for changes: \
             don't make them."
        ),
        "{text}"
    );
    assert!(!text.contains("make each of those changes"), "{text}");
}

#[test]
fn agreed_is_each_thread_whose_latest_reply_holds_a_change_since_the_last_submission() {
    let (_state, repo, space, hc) = agreed();
    let read = || findings::agreed(&space.threads(&name_of(&repo)).read().unwrap().records);
    let reply = |proposes, at| {
        findings::reply(&space, repo.path(), "C1", proposes, "note", at).unwrap();
    };

    let first = read();
    reply(findings::Proposal::Answered, 7);
    let answered = read();
    reply(findings::Proposal::WillChange, 8);
    let again = read();
    submit_as(&hc, &space, &repo, Verdict::Comment).unwrap();
    let submitted = read();

    assert_eq!(first, ["C1"]);
    assert_eq!(answered, Vec::<String>::new());
    assert_eq!(again, ["C1"]);
    assert_eq!(submitted, Vec::<String>::new());
}

#[test]
fn submit_sends_a_change_agreed_on_a_finding_that_a_more_serious_one_stands_for() {
    let (_state, repo, space) = reviewed();
    deliver(&space, "fix-anchors", repo.path(), 0);
    let hc = with_worker();
    let consider = findings::Report {
        severity: findings::Severity::Consider,
        summary: "beta wants a name".to_string(),
        failure_scenario: "a reader can't tell what beta holds".to_string(),
        ..crate::reviewer::fixture::a_finding()
    };
    findings::record(&space, repo.path(), None, consider, 4).unwrap();
    let will_change = findings::Proposal::WillChange;
    findings::reply(&space, repo.path(), "F1", will_change, "I'll name it", 5).unwrap();
    // A more serious finding on the same line, from another reviewer, now shows the thread.
    let must = findings::Report {
        reviewer: findings::Reviewer::Security,
        ..crate::reviewer::fixture::a_finding()
    };
    findings::record(&space, repo.path(), None, must, 6).unwrap();
    let entries = space.threads(&name_of(&repo)).read().unwrap().records;
    let shown = findings::thread_of(&entries, "F1").unwrap().finding.id;

    let submitted = submit_as(&hc, &space, &repo, Verdict::RequestChanges).unwrap();

    assert_eq!(shown, "F2");
    assert_eq!(findings::agreed(&entries), ["F2"]);
    assert_eq!(submitted.submission.agreed, ["F2"]);
    let text = fs::read_to_string(submitted.path.unwrap()).unwrap();
    assert!(
        text.contains("\n## Changes you said you'd make\n\n### F2: "),
        "{text}"
    );
    assert!(text.contains("I'll name it"), "{text}");
}
