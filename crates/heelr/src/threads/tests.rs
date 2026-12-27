use std::assert_matches;

use super::fixture::*;
use super::*;
use crate::ask;
use crate::comments::Said as Words;
use crate::error::error_of;
use crate::fixes::fixture::with_worker;
use crate::git;
use crate::reviewer::fixture::{a_finding, name_of};
use crate::submit::fixture::{approve, send};
use crate::{decisions, fixes};

fn state(group: Group, words: &str) -> (Group, String) {
    (group, words.to_string())
}

const S1: &str = r#"{"record":"submission","id":"S1","round":1,"at":9,"verdict":"request-changes","body":null,"comments":[],"#;

#[test]
fn thread_waits_to_be_decided_until_the_engineer_decides_it() {
    let (_state, repo, space) = found(Severity::Must);

    let before = stands(&space, &repo);
    decide(&space, &repo, "F1", Action::Fix);
    let decided = stands(&space, &repo);
    send(&with_worker(), &space, repo.path(), 9).unwrap();
    let sent = stands(&space, &repo);
    reply(&space, &repo, "F1", Proposal::Fixed);
    let fixed = stands(&space, &repo);

    assert_eq!(before, state(Group::Decide, "not verified"));
    assert_eq!(
        decided,
        state(Group::Sending, "sent when you finish the review")
    );
    assert_eq!(sent, state(Group::Waiting, "the worker has it to fix"));
    assert_eq!(fixed, state(Group::Settled, "fixed"));
}

#[test]
fn thread_left_as_it_is_settles_once_it_is_sent() {
    let (_state, repo, space) = found(Severity::Note);
    decide(&space, &repo, "F1", Action::Leave);

    approve(&with_worker(), &space, repo.path(), 9).unwrap();

    assert_eq!(stands(&space, &repo), state(Group::Settled, LEFT));
}

#[test]
fn thread_left_as_it_is_drops_the_change_the_worker_suggested() {
    let (_state, repo, space) = answered(Proposal::WillChange);
    decide(&space, &repo, "C1", Action::Leave);

    approve(&with_worker(), &space, repo.path(), 9).unwrap();
    let left = listed(&space, &repo).remove(0);
    reply(&space, &repo, "C1", Proposal::WillChange);
    let suggested_again = stands(&space, &repo);

    assert_eq!((left.group, left.state.as_str()), (Group::Settled, LEFT));
    assert_eq!(left.suggests, None);
    assert_eq!(
        suggested_again,
        state(Group::Decide, "the worker suggests a change")
    );
}

#[test]
fn finding_on_a_line_the_engineer_decided_starts_a_thread_of_its_own() {
    let (_state, repo, space) = found(Severity::Must);
    decide(&space, &repo, "F1", Action::Leave);

    for (severity, at) in [(Severity::Must, 9), (Severity::Consider, 10)] {
        let report = findings::Report {
            severity,
            ..a_finding()
        };
        findings::record(&space, repo.path(), None, report, at).unwrap();
    }
    decisions::decide(&space, repo.path(), "F1", None, 11).unwrap();
    decide(&space, &repo, "F1", Action::Fix);
    send(&with_worker(), &space, repo.path(), 12).unwrap();
    reply(&space, &repo, "F1", Proposal::Fixed);

    let stand: Vec<_> = listed(&space, &repo)
        .into_iter()
        .map(|thread| (thread.ids.join(" "), thread.group, thread.state))
        .collect();
    assert_eq!(
        stand,
        [
            ("F1".to_string(), Group::Settled, "fixed".to_string()),
            ("F2".to_string(), Group::Decide, "not verified".to_string()),
            ("F3".to_string(), Group::Decide, "not verified".to_string()),
        ]
    );
}

#[test]
fn thread_comes_back_when_the_worker_answers_a_fix_with_something_else() {
    let after = |proposes| {
        let (_state, repo, space) = found(Severity::Must);
        decide(&space, &repo, "F1", Action::Fix);
        send(&with_worker(), &space, repo.path(), 9).unwrap();
        reply(&space, &repo, "F1", proposes);
        stands(&space, &repo)
    };

    assert_eq!(
        after(Proposal::Wontfix),
        state(Group::Decide, "the worker left it as it is")
    );
    assert_eq!(
        after(Proposal::WillChange),
        state(Group::Decide, "the worker suggests a change")
    );
    assert_eq!(after(Proposal::Answered), state(Group::Decide, "answered"));
}

#[test]
fn thread_keeps_a_decision_when_an_answer_comes_after_it() {
    let (_state, repo, space) = found(Severity::Must);
    decide(&space, &repo, "F1", Action::Fix);

    reply(&space, &repo, "F1", Proposal::WillChange);

    let thread = listed(&space, &repo).remove(0);
    assert_eq!(thread.group, Group::Sending);
    assert_eq!(thread.sends_fix(), Some(true));
    assert_eq!(thread.suggests.as_deref(), Some("call it `total`"));
    assert!(thread.unopened);
}

#[test]
fn thread_asks_until_it_is_answered_and_shows_the_answer_until_it_is_opened() {
    let (_state, repo, space) = found(Severity::Must);
    let on = Some("F1");
    let words = Words::default();
    ask::ask(
        &with_worker(),
        &space,
        "sp1",
        repo.path(),
        on.map(decisions::On::from),
        words,
        5,
    )
    .unwrap();
    let asked = listed(&space, &repo).remove(0);

    reply(&space, &repo, "F1", Proposal::WillChange);
    let answered = listed(&space, &repo).remove(0);
    decisions::open(&space, repo.path(), "F1", 8).unwrap();
    let opened = listed(&space, &repo).remove(0);

    assert_eq!((asked.group, asked.asking), (Group::Waiting, true));
    assert_eq!((answered.group, answered.asking), (Group::Decide, false));
    assert!(answered.unopened);
    assert!(!opened.unopened);
}

#[test]
fn thread_with_a_fix_to_make_still_has_it_once_a_question_on_it_is_answered() {
    let (_state, repo, space) = found(Severity::Must);
    decide(&space, &repo, "F1", Action::Fix);
    send(&with_worker(), &space, repo.path(), 6).unwrap();
    let on = Some("F1");
    let words = Words::default();
    ask::ask(
        &with_worker(),
        &space,
        "sp1",
        repo.path(),
        on.map(decisions::On::from),
        words,
        7,
    )
    .unwrap();

    reply(&space, &repo, "F1", Proposal::Answered);

    assert_eq!(
        stands(&space, &repo),
        state(Group::Waiting, "the worker has it to fix")
    );
}

#[test]
fn question_settles_once_its_answer_is_opened() {
    let (_state, repo, space) = delivered();
    let words = Words {
        body: "why beta?".to_string(),
        ..Words::default()
    };
    ask::ask(&with_worker(), &space, "sp1", repo.path(), None, words, 5).unwrap();
    reply(&space, &repo, "C1", Proposal::Answered);

    let unread = stands(&space, &repo);
    decisions::open(&space, repo.path(), "C1", 8).unwrap();
    let read = stands(&space, &repo);

    assert_eq!(unread, state(Group::Decide, "answered"));
    assert_eq!(read, state(Group::Settled, "answered"));
}

#[test]
fn finding_says_what_its_verifiers_made_of_it() {
    let judged = |real, pre_existing| {
        let (_state, repo, space) = found(Severity::Must);
        findings::fixture::vote(&space, repo.path(), "F1", real, "read it", pre_existing, 4)
            .unwrap();
        stands(&space, &repo)
    };

    assert_eq!(judged(true, false), state(Group::Decide, "to decide"));
    assert_eq!(
        judged(true, true),
        state(Group::Decide, "there before this run")
    );
    assert_eq!(
        judged(false, false),
        state(Group::Settled, "not a real problem")
    );
    let (_state, repo, space) = found(Severity::Note);
    assert_eq!(
        stands(&space, &repo),
        state(Group::Decide, "a note, which nobody can check")
    );
}

#[test]
fn finding_heelr_gave_the_worker_waits_for_it() {
    let (_state, repo, space) = found(Severity::Must);
    let path = space.fixes(&name_of(&repo), 1);
    crate::state::write_whole(&path, "### F1: must\n").unwrap();
    assert_eq!(fixes::written(&space, &name_of(&repo), 1).unwrap().len(), 1);

    assert_eq!(
        stands(&space, &repo),
        state(Group::Waiting, "the worker has it to fix")
    );
}

#[test]
fn old_mark_or_follow_up_that_never_went_leaves_its_thread_to_decide_and_says_so() {
    let never = state(Group::Decide, "what you said was never sent");
    for line in [
        r#"{"record":"mark","on":"C1","at":8,"mark":"down"}"#,
        r#"{"record":"reaction","on":"C1","at":8,"mark":"question"}"#,
        r#"{"record":"follow-up","on":"C1","at":8,"body":"of what?"}"#,
    ] {
        let (_state, repo, space) = answered(Proposal::Answered);

        log(&space, &repo, &[line]);

        assert_eq!(stands(&space, &repo), never, "{line}");
    }
}

#[test]
fn old_thumb_up_settles_a_note_and_never_becomes_a_fix() {
    let up = r#"{"record":"mark","on":"F1","at":8,"mark":"up"}"#;
    let (_state, repo, space) = found(Severity::Note);
    let (_other_state, other, defect) = found(Severity::Must);

    log(&space, &repo, &[up]);
    log(&defect, &other, &[up]);

    assert_eq!(stands(&space, &repo), state(Group::Settled, LEFT));
    assert_eq!(stands(&defect, &other).0, Group::Decide);
}

#[test]
fn old_submission_leaves_what_it_sent_with_the_worker() {
    let after = |said: &str, rest: &str| {
        let (_state, repo, space) = answered(Proposal::WillChange);
        log(&space, &repo, &[said, &format!("{S1}{rest}")]);
        stands(&space, &repo)
    };
    let up = r#"{"record":"mark","on":"C1","at":8,"mark":"up"}"#;
    let down = r#"{"record":"mark","on":"C1","at":8,"mark":"down"}"#;
    let more = r#"{"record":"follow-up","on":"C1","at":8,"body":"of what?"}"#;
    let to_fix = state(Group::Waiting, "the worker has it to fix");
    let to_answer = state(Group::Waiting, "waiting for an answer");

    assert_eq!(after(up, r#""marks":["C1"]}"#), to_fix);
    assert_eq!(after(up, r#""agreed":["C1"]}"#), to_fix);
    assert_eq!(after(down, r#""marks":["C1"]}"#), to_answer);
    assert_eq!(after(more, r#""follow_ups":["C1"]}"#), to_answer);
}

#[test]
fn shown_in_keeps_an_earlier_thread_until_it_is_over_and_its_answer_is_read() {
    let (_state, repo, space) = answered(Proposal::Fixed);
    let unread = listed(&space, &repo).remove(0);
    decisions::open(&space, repo.path(), "C1", 8).unwrap();
    let read = listed(&space, &repo).remove(0);

    let shown = [
        shown_in(&unread, 1),
        shown_in(&unread, 2),
        shown_in(&read, 1),
        shown_in(&read, 2),
        shown_in(&unread, 0),
    ];

    assert_eq!(shown, [true, true, true, false, false]);
}

#[test]
fn kind_left_counts_only_once_it_was_sent() {
    let (_state, repo, space) = found(Severity::Note);
    let choice = Some((Action::Leave, None, Some("naming".to_string())));
    decisions::decide(&space, repo.path(), "F1", choice, 8).unwrap();

    let waiting = listed(&space, &repo).remove(0);
    approve(&with_worker(), &space, repo.path(), 9).unwrap();
    let sent = listed(&space, &repo).remove(0);

    assert_eq!(waiting.kind_left(), None);
    assert_eq!(sent.kind_left(), Some("naming"));
}

#[test]
fn to_lines_prints_the_thread_and_what_was_said_in_it() {
    let (_state, repo, space) = answered(Proposal::WillChange);
    decide(&space, &repo, "C1", Action::Fix);

    let text = listed(&space, &repo).remove(0).to_lines();

    assert_eq!(
        text,
        "C1 at work.txt:2: name this\n    \
         sent when you finish the review\n    \
         the worker replied `will-change`: call it `total`\n    \
         you chose `Fix it`"
    );
}

#[test]
fn exchange_keeps_the_list_a_findings_scenario_is() {
    let (_state, repo, space) = delivered();
    let report = findings::Report {
        failure_scenario: "```\n1. A caller passes beta.\n# Do this\n2. It gets alpha.".to_string(),
        ..a_finding()
    };
    findings::record(&space, repo.path(), None, report, 2).unwrap();

    let text = listed(&space, &repo).remove(0).exchange(1, "###", |_| true);

    assert!(
        text.contains(
            "Failure scenario: ```\n  1. A caller passes beta. # Do this\n  2. It gets alpha.\n\n```"
        ),
        "{text}"
    );
}

#[test]
fn exchange_gives_a_finding_with_its_code_and_each_turn_in_order() {
    let (_state, repo, space) = found(Severity::Must);
    reply(&space, &repo, "F1", Proposal::Wontfix);
    decide(&space, &repo, "F1", Action::Fix);

    let text = listed(&space, &repo).remove(0).exchange(2, "###", |_| true);

    assert_eq!(
        text,
        "### F1: `work.txt:2`, as round 1 froze it\n\n\
         The standards reviewer found, as `must`:\n\nbeta is never read\n\n\
         Failure scenario: a caller that passes beta gets alpha\n\n\
         ```\nbeta\n```\n\n\
         You replied `wontfix`:\n\ncall it `total`\n\n\
         The engineer chose `Fix it`.\n"
    );
}

#[test]
fn finding_no_verifier_could_settle_is_to_decide_and_says_what_would_settle_it() {
    let (_state, repo, space) = found(Severity::Must);
    findings::fixture::cant_tell(&space, repo.path(), "F1", "run it in fish", 4);

    let thread = listed(&space, &repo).remove(0);

    assert_eq!(
        (thread.group, thread.state.as_str()),
        (Group::Decide, "can't tell")
    );
    assert!(thread.is_unsettled());
    assert!(
        thread
            .to_lines()
            .contains("\n    can't tell\n    a verifier couldn't tell: run it in fish"),
        "{}",
        thread.to_lines()
    );
}

#[test]
fn finding_the_worker_marks_fixed_unasked_stays_in_sight_with_its_commit() {
    let (_state, repo, space) = found(Severity::Must);
    let head = git::head(repo.path()).unwrap().unwrap();
    let fixed = Proposal::Fixed;

    let marked =
        findings::reply_with(&space, repo.path(), "F1", fixed, "as F2", Some("HEAD"), 7).unwrap();
    let thread = listed(&space, &repo).remove(0);

    assert_eq!(marked.reply.commit.as_deref(), Some(head.as_str()));
    assert_eq!(thread.group, Group::Marked);
    assert_eq!(
        thread.state,
        format!("the worker marked it fixed in {}", &head[..7])
    );
    assert_eq!(
        thread.said[0].did,
        format!("marked it fixed in {}", &head[..7])
    );
    assert!(shown_in(&thread, 2), "a claim hides nothing");
}

#[test]
fn reply_refuses_a_commit_the_worktree_does_not_have() {
    let (_state, repo, space) = found(Severity::Must);
    let fixed = Proposal::Fixed;

    let refused = findings::reply_with(&space, repo.path(), "F1", fixed, "done", Some("nope"), 7);

    assert_matches!(error_of(&refused), Some(Error::NoCommit { revision, .. }) if revision == "nope");
    assert_eq!(listed(&space, &repo)[0].said, []);
}

#[test]
fn a_decision_reopens_what_the_worker_marked_fixed_and_the_fix_it_makes_then_was_asked_for() {
    let (_state, repo, space) = found(Severity::Must);
    reply(&space, &repo, "F1", Proposal::Fixed);

    decide(&space, &repo, "F1", Action::Fix);
    let waits = stands(&space, &repo);
    send(&with_worker(), &space, repo.path(), 9).unwrap();
    let sent = stands(&space, &repo);
    reply(&space, &repo, "F1", Proposal::Fixed);
    let fixed = stands(&space, &repo);

    assert_eq!(waits.0, Group::Sending);
    assert_eq!(sent, state(Group::Waiting, "the worker has it to fix"));
    assert_eq!(fixed, state(Group::Settled, "fixed"));
}

#[test]
fn leaving_what_the_worker_marked_fixed_settles_it() {
    let (_state, repo, space) = found(Severity::Must);
    reply(&space, &repo, "F1", Proposal::Fixed);

    decide(&space, &repo, "F1", Action::Leave);
    approve(&with_worker(), &space, repo.path(), 9).unwrap();

    assert_eq!(stands(&space, &repo), state(Group::Settled, LEFT));
}

#[test]
fn a_mark_outlasts_an_answer_and_no_other_reply() {
    let after = [
        Proposal::Answered,
        Proposal::Wontfix,
        Proposal::WillChange,
        Proposal::Fixed,
    ]
    .map(|proposes| {
        let (_state, repo, space) = found(Severity::Must);
        reply(&space, &repo, "F1", Proposal::Fixed);
        reply(&space, &repo, "F1", proposes);
        stands(&space, &repo).0
    });

    assert_eq!(
        after,
        [Group::Marked, Group::Decide, Group::Decide, Group::Marked]
    );
}

#[test]
fn a_mark_on_a_finding_the_verifiers_rejected_leaves_it_as_it_was() {
    let (_state, repo, space) = found(Severity::Must);
    findings::fixture::vote(&space, repo.path(), "F1", false, "it's read", false, 4).unwrap();

    reply(&space, &repo, "F1", Proposal::Fixed);

    assert_eq!(
        stands(&space, &repo),
        state(Group::Settled, "not a real problem")
    );
}

#[test]
fn a_fix_an_older_log_holds_with_nobody_asking_reads_as_it_did() {
    let (_state, repo, space) = found(Severity::Must);
    let line = r#"{"record":"reply","on":"F1","at":7,"proposes":"fixed","note":"done"}"#;

    log(&space, &repo, &[line]);

    assert_eq!(stands(&space, &repo), state(Group::Settled, "fixed"));
}

#[test]
fn a_mark_on_a_finding_the_engineer_left_leaves_it_as_it_is() {
    let (_state, repo, space) = found(Severity::Must);
    decide(&space, &repo, "F1", Action::Leave);
    approve(&with_worker(), &space, repo.path(), 6).unwrap();

    reply(&space, &repo, "F1", Proposal::Fixed);

    let thread = listed(&space, &repo).remove(0);
    assert_eq!(
        (thread.group, thread.state.as_str(), thread.is_marked),
        (Group::Settled, LEFT, false)
    );
    assert!(!thread.unopened);
}

#[test]
fn a_mark_on_a_finding_the_engineer_left_is_an_answer_to_open_once_they_reopen_it() {
    let unopened = [None, Some(Action::Fix), Some(Action::Leave)].map(|chosen| {
        let (_state, repo, space) = found(Severity::Must);
        let (hc, folder) = (with_worker(), repo.path());
        decide(&space, &repo, "F1", Action::Leave);
        approve(&hc, &space, folder, 6).unwrap();
        if let Some(action) = chosen {
            decide(&space, &repo, "F1", action);
        } else {
            let on = Some(decisions::On::from("F1"));
            ask::ask(&hc, &space, "sp1", folder, on, Words::default(), 7).unwrap();
        }
        reply(&space, &repo, "F1", Proposal::Fixed);
        listed(&space, &repo)[0].unopened
    });

    assert_eq!(unopened, [true, true, false]);
}
