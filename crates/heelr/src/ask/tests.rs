use std::assert_matches;

use tempfile::TempDir;

use super::*;
use crate::decisions::{self, Action};
use crate::error::error_of;
use crate::findings::{Proposal, Severity};
use crate::fixes::Reached;
use crate::fixes::fixture::{stopped, with_worker, without_worker};
use crate::hc::Detail;
use crate::hc::fake::FakeHc;
use crate::reviewer::fixture::{name_of, reviewed};
use crate::submit::fixture::send;
use crate::threads::fixture::{answered, comment, delivered, found};

fn on_line(line: u32, body: &str) -> Said {
    Said {
        file: Some("work.txt".to_string()),
        line: Some(line),
        body: body.to_string(),
        ..Said::default()
    }
}

fn saying(body: &str) -> Said {
    Said {
        body: body.to_string(),
        ..Said::default()
    }
}

fn asks(
    hc: &FakeHc,
    space: &Space,
    repo: &TempDir,
    on: Option<&str>,
    said: Said,
) -> anyhow::Result<Asked> {
    ask(hc, space, "sp1", repo.path(), on.map(On::from), said, 7)
}

fn log(space: &Space, repo: &TempDir) -> String {
    fs::read_to_string(space.threads(&name_of(repo)).path()).unwrap_or_default()
}

#[test]
fn ask_records_a_question_and_sends_the_worker_one_line_that_names_its_file() {
    let (_state, repo, space) = delivered();
    let hc = with_worker();

    let asked = asks(&hc, &space, &repo, None, on_line(2, " why beta? ")).unwrap();

    let path = space.question(&name_of(&repo), "C1");
    assert_eq!((asked.id.as_str(), &asked.path), ("C1", &path));
    assert_eq!(asked.sent.address, "t3");
    let line = format!(
        "The engineer asks a question about round 1 of your work. Run `heelr review read --ask C1` in {}, and answer it.",
        crate::git::root(repo.path()).unwrap().display()
    );
    assert_eq!(*hc.sent.borrow(), [("t3".to_string(), line)]);
    let written = fs::read_to_string(path).unwrap();
    assert!(
        written
            .contains("## C1: `work.txt:2`\n\nThe engineer said:\n\nwhy beta?\n\n```\nbeta\n```\n"),
        "{written}"
    );
    assert!(written.contains("Don't change the code"), "{written}");
    assert!(log(&space, &repo).trim_end().ends_with(r#""asked":true}"#));
}

#[test]
fn ask_puts_a_question_in_the_thread_it_names_with_everything_said_there() {
    let (_state, repo, space) = answered(Proposal::Fixed);
    let hc = with_worker();

    let asked = asks(&hc, &space, &repo, Some("C1"), saying("total of what?")).unwrap();

    assert_eq!(asked.id, "C1");
    assert_eq!(
        log(&space, &repo).lines().last().unwrap(),
        r#"{"record":"follow-up","on":"C1","at":7,"body":"total of what?","asked":true}"#
    );
    let written = read(&space, repo.path(), "C1").unwrap();
    assert_eq!((written.round, &written.path), (1, &asked.path));
    assert!(
        written.text.contains(
            "\nYou replied `fixed`:\n\ncall it `total`\n\nThe engineer asked:\n\ntotal of what?\n"
        ),
        "{}",
        written.text
    );
    assert_eq!(
        asked.to_text(),
        "asked in C1: total of what?\nsent to run `fix-anchors` in terminal t3"
    );
}

#[test]
fn ask_leaves_out_a_decision_that_has_not_gone() {
    let (_state, repo, space) = answered(Proposal::Answered);
    let choice = Some((Action::Fix, Some("use a u64".to_string()), None));
    decisions::decide(&space, repo.path(), "C1", choice, 8).unwrap();
    let hc = with_worker();

    asks(&hc, &space, &repo, Some("C1"), saying("why?")).unwrap();
    let before = read(&space, repo.path(), "C1").unwrap().text;
    send(&hc, &space, repo.path(), 9).unwrap();
    asks(&hc, &space, &repo, Some("C1"), saying("why?")).unwrap();
    let after = read(&space, repo.path(), "C1").unwrap().text;

    let told = "The engineer chose `Fix it`:\n\nuse a u64\n";
    assert!(!before.contains(told), "{before}");
    assert!(after.contains(told), "{after}");
}

#[test]
fn ask_with_no_words_asks_for_an_explanation_and_a_fix_unless_it_is_on_the_whole_change() {
    let (_state, repo, space) = found(Severity::Must);
    let hc = with_worker();

    let thread = asks(&hc, &space, &repo, Some("F1"), saying(" ")).unwrap();
    let line = asks(&hc, &space, &repo, None, on_line(2, "")).unwrap();
    let whole = asks(&hc, &space, &repo, None, saying(" "));

    assert_eq!(thread.body, "Explain it, and suggest a fix.");
    assert_eq!(line.body, "Explain it, and suggest a fix.");
    assert_matches!(error_of(&whole), Some(Error::CommentEmpty));
}

#[test]
fn ask_takes_a_question_on_the_whole_change() {
    let (_state, repo, space) = delivered();

    let asked = asks(&with_worker(), &space, &repo, None, saying("why now?")).unwrap();

    assert_eq!(asked.id, "C1");
}

#[test]
fn ask_refuses_a_worktree_no_run_was_delivered_in_and_a_place_that_is_not_there() {
    let (_state, repo, space) = reviewed();
    let (_other_state, other, delivered) = delivered();
    let hc = with_worker();

    let nobody = asks(&hc, &space, &repo, None, saying("why?"));
    let nowhere = asks(&hc, &delivered, &other, None, on_line(9, "why?"));

    assert_matches!(error_of(&nobody), Some(Error::AskNobody { .. }));
    assert_matches!(error_of(&nowhere), Some(Error::FindingPlace { .. }));
    assert_eq!(*hc.sent.borrow(), []);
}

#[test]
fn ask_refuses_a_comment_that_has_not_gone() {
    let (_state, repo, space) = delivered();
    comment(&space, &repo, "name this");

    let refused = asks(&with_worker(), &space, &repo, Some("C1"), saying("why?"));

    assert_matches!(error_of(&refused), Some(Error::CommentWaits { .. }));
}

#[test]
fn ask_leaves_nothing_asked_when_the_worker_cannot_take_it() {
    let (_state, repo, space) = delivered();
    let refuses = with_worker();
    refuses.refuse_send.set(true);
    let mut starting = without_worker();
    starting.terminals.push(Detail {
        turn: 0,
        ..stopped("t3", "fix-anchors")
    });

    let refused = asks(&refuses, &space, &repo, None, saying("why?"));
    let early = asks(&starting, &space, &repo, None, saying("why?")).unwrap_err();

    assert_matches!(error_of(&refused), Some(Error::HcFailed { .. }));
    assert_eq!(
        format!("{early:#}"),
        "run `heelr review ask` again once the worker reports: the worker of run `fix-anchors` is still starting, so nothing was sent"
    );
    assert_eq!(log(&space, &repo), "");
    assert!(!space.question(&name_of(&repo), "C1").exists());
}

#[test]
fn read_refuses_a_thread_with_no_question_and_one_that_is_not_there() {
    let (_state, repo, space) = found(Severity::Must);

    let none = read(&space, repo.path(), "F1");
    let unknown = read(&space, repo.path(), "C7");

    assert_matches!(error_of(&none), Some(Error::NoQuestion { .. }));
    assert_matches!(error_of(&unknown), Some(Error::NoQuestion { .. }));
}

#[test]
fn asked_to_text_says_when_the_worker_was_started_again_and_not_sent_its_line() {
    let (_state, repo, space) = delivered();
    let asked = asks(&with_worker(), &space, &repo, None, saying("why\u{1b}?")).unwrap();

    let text = Asked {
        sent: Sent {
            reached: Reached::Resumed,
            line_sent: false,
            reason: Some("a dialogue waits".to_string()),
            ..asked.sent
        },
        ..asked
    }
    .to_text();

    assert_eq!(
        text,
        "asked in C1: why\u{fffd}?\nsent to run `fix-anchors` in terminal t3, which Heelr started again with the session it had\nthe task wasn't sent: a dialogue waits\ncheck its screen with `hc read t3`"
    );
}
