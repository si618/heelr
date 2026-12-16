//! A round's diff with each comment on its row, and the submissions that sent them.

use super::*;

fn comment(id: &str, file: Option<&str>, side: Side, lines: Option<(u32, u32)>) -> Comment {
    Comment {
        id: id.to_string(),
        round: 1,
        at: 0,
        file: file.map(String::from),
        side,
        line: lines.map(|(first, _)| first),
        end_line: lines.map(|(_, last)| last),
        body: "name this".to_string(),
        code: None,
        asked: false,
    }
}

#[test]
fn place_comments_puts_a_comment_on_the_row_of_its_side() {
    let mut files = [file(
        "work.txt",
        vec![
            row(Kind::Removed, Some(2), None, "two"),
            row(Kind::Added, None, Some(2), "2"),
        ],
    )];
    let comments = [
        comment("C1", Some("work.txt"), Side::New, Some((2, 2))),
        comment("C2", Some("work.txt"), Side::Old, Some((2, 2))),
    ];

    let unplaced = place_comments(&mut files, &comments);

    assert_eq!(unplaced, Vec::<String>::new());
    assert_eq!(files[0].rows[0].comments, ["C2"]);
    assert_eq!(files[0].rows[1].comments, ["C1"]);
}

#[test]
fn place_comments_puts_a_range_on_the_last_line_of_it_the_diff_shows() {
    let mut files = [file(
        "work.txt",
        vec![
            row(Kind::Added, None, Some(1), "alpha"),
            row(Kind::Added, None, Some(2), "beta"),
            row(Kind::Context, Some(1), Some(3), "gamma"),
        ],
    )];
    let comments = [comment("C1", Some("work.txt"), Side::New, Some((1, 2)))];

    let unplaced = place_comments(&mut files, &comments);

    assert_eq!(unplaced, Vec::<String>::new());
    let on_rows: Vec<&[String]> = files[0]
        .rows
        .iter()
        .map(|row| row.comments.as_slice())
        .collect();
    assert_eq!(on_rows, [&[][..], &["C1".to_string()][..], &[][..]]);
}

#[test]
fn place_comments_lists_a_comment_the_diff_has_no_place_for() {
    let mut files = [file(
        "work.txt",
        vec![row(Kind::Added, None, Some(2), "beta")],
    )];
    let comments = [
        comment("C1", Some("work.txt"), Side::New, Some((9, 9))),
        comment("C2", Some("work.txt"), Side::Old, Some((2, 2))),
        comment("C3", Some("kept.txt"), Side::New, Some((2, 2))),
        comment("C4", Some("kept.txt"), Side::New, None),
        comment("C5", Some("work.txt"), Side::New, None),
        comment("C6", None, Side::New, None),
    ];

    let unplaced = place_comments(&mut files, &comments);

    assert_eq!(unplaced, ["C1", "C2", "C3", "C4"]);
    assert_eq!(files[0].rows[0].comments, Vec::<String>::new());
}

#[test]
fn place_comments_finds_an_old_line_of_a_renamed_file_by_its_old_path() {
    let mut renamed = file(
        "new.txt",
        vec![
            row(Kind::Removed, Some(1), None, "one"),
            row(Kind::Added, None, Some(1), "1"),
        ],
    );
    renamed.change.old_path = Some("old.txt".to_string());
    let mut files = [renamed];
    let comments = [
        comment("C1", Some("old.txt"), Side::Old, Some((1, 1))),
        comment("C2", Some("old.txt"), Side::New, Some((1, 1))),
        comment("C3", Some("old.txt"), Side::New, None),
    ];

    let unplaced = place_comments(&mut files, &comments);

    assert_eq!(unplaced, ["C2"]);
    assert_eq!(files[0].rows[0].comments, ["C1"]);
    assert_eq!(files[0].rows[1].comments, Vec::<String>::new());
}

#[test]
fn of_round_says_a_file_the_round_emptied_is_modified_and_one_it_filled_too() {
    let (state, repo) = (TempDir::new().unwrap(), repository());
    let space = Space::own(state.path(), "sp1").unwrap();
    fs::write(repo.path().join("blank.txt"), "").unwrap();
    run(repo.path(), &["add", "."]);
    run(repo.path(), &["commit", "--quiet", "--message", "blank"]);
    fs::write(repo.path().join("blank.txt"), "filled\n").unwrap();
    fs::write(repo.path().join("kept.txt"), "").unwrap();
    fs::write(repo.path().join("new.txt"), "fresh\n").unwrap();
    review::start(&space, "sp1", repo.path(), None, 1).unwrap();

    let diff = of_round(&space, "sp1", repo.path(), None, &[]).unwrap();

    let statuses: Vec<(&str, Status)> = diff
        .files
        .iter()
        .map(|file| (file.change.path.as_str(), file.status))
        .collect();
    assert_eq!(
        statuses,
        [
            ("blank.txt", Status::Modified),
            ("kept.txt", Status::Modified),
            ("new.txt", Status::Added),
        ]
    );
    let json = serde_json::to_value(&diff).unwrap();
    assert_eq!(json["files"][2]["status"], "added");
}

#[test]
fn of_round_lists_a_comment_still_pending_on_an_earlier_round_apart_from_its_own() {
    let (_state, repo, space) = reviewed();
    say(&space, &repo, Some("work.txt"), Some(2), "name this");
    fs::write(repo.path().join("more.txt"), "gamma\n").unwrap();
    review::start(&space, "sp1", repo.path(), None, 3).unwrap();

    let latest = of_round(&space, "sp1", repo.path(), None, &[]).unwrap();
    let first = of_round(&space, "sp1", repo.path(), Some(1), &[]).unwrap();

    let ids = |comments: &[Comment]| -> Vec<String> {
        comments.iter().map(|comment| comment.id.clone()).collect()
    };
    assert_eq!(ids(&latest.comments), [] as [&str; 0]);
    assert_eq!(ids(&latest.pending_before), ["C1"]);
    assert_eq!(ids(&first.comments), ["C1"]);
    assert_eq!(ids(&first.pending_before), [] as [&str; 0]);
}

#[test]
fn of_round_lists_an_earlier_rounds_note_apart_from_its_own_findings() {
    let (_state, repo, space) = reviewed();
    let note = Report {
        severity: findings::Severity::Note,
        ..a_finding()
    };
    findings::record(&space, repo.path(), None, note, 2).unwrap();
    let fixed = findings::Proposal::Fixed;
    findings::reply(&space, repo.path(), "F1", fixed, "reads beta now", 2).unwrap();
    fs::write(repo.path().join("more.txt"), "gamma\n").unwrap();
    review::start(&space, "sp1", repo.path(), None, 3).unwrap();

    let latest = of_round(&space, "sp1", repo.path(), None, &[]).unwrap();
    let first = of_round(&space, "sp1", repo.path(), Some(1), &[]).unwrap();

    let ids = |threads: &[Thread]| -> Vec<String> {
        threads
            .iter()
            .map(|thread| thread.finding.id.clone())
            .collect()
    };
    assert_eq!(ids(&latest.threads), [] as [&str; 0]);
    assert_eq!(ids(&latest.notes_before), ["F1"]);
    assert_eq!(ids(&first.threads), ["F1"]);
    assert_eq!(ids(&first.notes_before), [] as [&str; 0]);
    assert!(
        latest.to_text().ends_with(
            "\nnoted in an earlier round, and judged by no verifier\n  F1 note (not verified) work.txt:2 beta is never read, as round 1 froze it\n    the worker proposes fixed: reads beta now"
        ),
        "{}",
        latest.to_text()
    );
}

#[test]
fn of_round_gives_the_mark_on_an_earlier_rounds_note_and_drops_one_a_thumb_up_settled() {
    let (_state, repo, space) = reviewed();
    for line in [1, 2] {
        let note = Report {
            line,
            severity: findings::Severity::Note,
            ..a_finding()
        };
        findings::record(&space, repo.path(), None, note, 2).unwrap();
    }
    marks::give(&space, repo.path(), "F1", Some(marks::Mark::Down), 3).unwrap();
    marks::give(&space, repo.path(), "F2", Some(marks::Mark::Up), 3).unwrap();
    fs::write(repo.path().join("more.txt"), "gamma\n").unwrap();
    review::start(&space, "sp1", repo.path(), None, 4).unwrap();

    let latest = of_round(&space, "sp1", repo.path(), None, &[]).unwrap();

    let notes: Vec<&str> = latest
        .notes_before
        .iter()
        .map(|thread| thread.finding.id.as_str())
        .collect();
    let marked: Vec<(&str, marks::Mark)> = latest
        .marks
        .iter()
        .map(|latest| (latest.on.as_str(), latest.mark))
        .collect();
    assert_eq!(notes, ["F1"]);
    assert_eq!(marked, [("F1", marks::Mark::Down)]);
}

fn say(space: &Space, repo: &TempDir, file: Option<&str>, line: Option<u32>, body: &str) {
    let said = comments::Said {
        file: file.map(String::from),
        line,
        body: body.to_string(),
        ..comments::Said::default()
    };
    comments::add(space, repo.path(), said, 4).unwrap();
}

#[test]
fn of_round_puts_the_rounds_comments_on_their_rows() {
    let (_state, repo, space) = two_rounds();
    say(&space, &repo, Some("more.txt"), Some(1), "in round 2");
    let earlier = comments::Said {
        round: Some(1),
        file: Some("work.txt".to_string()),
        line: Some(2),
        body: "in round 1".to_string(),
        ..comments::Said::default()
    };
    comments::add(&space, repo.path(), earlier, 5).unwrap();
    say(&space, &repo, Some("kept.txt"), Some(1), "not in the diff");

    let latest = of_round(&space, "sp1", repo.path(), None, &[]).unwrap();
    let first = of_round(&space, "sp1", repo.path(), Some(1), &[]).unwrap();

    let ids = |diff: &Diff| -> Vec<String> { diff.comments.iter().map(|c| c.id.clone()).collect() };
    assert_eq!(ids(&latest), ["C1", "C3"]);
    assert_eq!(latest.unplaced_comments, ["C3"]);
    assert_eq!(ids(&first), ["C2"]);
    assert_eq!(first.files[0].rows[2].comments, ["C2"]);
    let json = serde_json::to_value(&first).unwrap();
    let rows = &json["files"][0]["rows"];
    assert_eq!(rows[1].get("comments"), None);
    assert_eq!(rows[2]["comments"][0], "C2");
    assert_eq!(json["comments"][0]["body"], "in round 1");
    assert_eq!(json["comments"][0]["side"], "new");
    assert_eq!(json["unplaced_comments"], serde_json::json!([]));
}

#[test]
fn of_round_gives_the_mark_that_stands_on_an_answer() {
    let (_state, repo, space) = two_rounds();
    say(&space, &repo, Some("more.txt"), Some(1), "in round 2");
    say(&space, &repo, Some("more.txt"), None, "and the file");
    for id in ["C1", "C2"] {
        let answered = findings::Proposal::Answered;
        findings::reply(&space, repo.path(), id, answered, "it does", 6).unwrap();
    }
    let question = Some(crate::marks::Mark::Question);
    crate::marks::give(&space, repo.path(), "C2", question, 7).unwrap();

    let latest = of_round(&space, "sp1", repo.path(), None, &[]).unwrap();

    assert_eq!(
        serde_json::to_value(&latest).unwrap()["marks"],
        serde_json::json!([
            { "on": "C2", "at": 7, "mark": "question", "goes": true, "sent": null, "asked": false }
        ])
    );
}

#[test]
fn of_round_gives_the_workers_answers_to_the_rounds_comments_alone() {
    let (_state, repo, space) = two_rounds();
    say(&space, &repo, Some("more.txt"), Some(1), "in round 2");
    let earlier = comments::Said {
        round: Some(1),
        file: Some("work.txt".to_string()),
        line: Some(2),
        body: "in round 1".to_string(),
        ..comments::Said::default()
    };
    comments::add(&space, repo.path(), earlier, 5).unwrap();
    let answer = |id: &str, note: &str| {
        let fixed = findings::Proposal::Fixed;
        findings::reply(&space, repo.path(), id, fixed, note, 6).unwrap();
    };
    answer("C1", "renamed it");
    answer("C2", "split it");

    let latest = of_round(&space, "sp1", repo.path(), None, &[]).unwrap();
    let first = of_round(&space, "sp1", repo.path(), Some(1), &[]).unwrap();

    assert_eq!(
        serde_json::to_value(&latest).unwrap()["replies"],
        serde_json::json!([{
            "on": "C1", "at": 6, "proposes": "fixed", "note": "renamed it"
        }])
    );
    assert_eq!(first.replies.len(), 1);
    assert_eq!(first.replies[0].on, "C2");
}

#[test]
fn of_round_names_each_submission_that_sent_one_of_the_rounds_comments() {
    let (_state, repo, space) = two_rounds();
    let earlier = comments::Said {
        round: Some(1),
        file: Some("work.txt".to_string()),
        line: Some(2),
        body: "in round 1".to_string(),
        ..comments::Said::default()
    };
    comments::add(&space, repo.path(), earlier, 5).unwrap();
    let said = submit::Said {
        round: None,
        verdict: submit::Verdict::Comment,
        body: None,
    };
    let hc = crate::reviewer::fixture::shell();
    submit::submit(&hc, &space, "sp1", repo.path(), said, 6).unwrap();
    say(&space, &repo, Some("more.txt"), Some(1), "held");

    let latest = of_round(&space, "sp1", repo.path(), None, &[]).unwrap();
    let first = of_round(&space, "sp1", repo.path(), Some(1), &[]).unwrap();

    assert_eq!(latest.submissions, first.submissions);
    let json = serde_json::to_value(&first).unwrap();
    assert_eq!(
        json["submissions"],
        serde_json::json!([{
            "id": "S1", "round": 2, "at": 6, "verdict": "comment",
            "body": null, "comments": ["C1"], "marks": [], "follow_ups": [], "agreed": []
        }])
    );
}

#[test]
fn to_text_prints_each_comment_at_its_place() {
    let (_state, repo, space) = reviewed();
    say(&space, &repo, None, None, "split this change");
    say(&space, &repo, Some("work.txt"), None, "why a text file");
    say(&space, &repo, Some("work.txt"), Some(1), "name this");
    say(&space, &repo, Some("kept.txt"), None, "delete this");
    say(&space, &repo, Some("kept.txt"), Some(2), "and this line");

    let text = of_round(&space, "sp1", repo.path(), None, &[])
        .unwrap()
        .to_text();

    assert_eq!(
        text,
        format!(
            "round 1 of the review of {}\n\
             C1 on the round: split this change\n\
             work.txt +2 -0\n\
             \x20 C2 on work.txt: why a text file\n\
             @@ -0,0 +1,2 @@\n\
             \x20 1 + alpha\n\
             \x20   ^ C3 at work.txt:1: name this\n\
             \x20 2 + beta\n\
             on a line the diff doesn't show\n\
             \x20 C4 on kept.txt: delete this\n\
             \x20 C5 at kept.txt:2: and this line",
            name_of(&repo)
        )
    );
}

#[test]
fn diff_prints_a_rows_threads_only_when_it_has_some() {
    let (_state, repo, space) = reviewed();
    findings::record(&space, repo.path(), None, a_finding(), 2).unwrap();

    let json =
        serde_json::to_value(of_round(&space, "sp1", repo.path(), None, &[]).unwrap()).unwrap();

    let rows = &json["files"][0]["rows"];
    assert_eq!(json["files"][0]["path"], "work.txt");
    assert_eq!(rows[0]["kind"], "hunk");
    assert_eq!(rows[1]["kind"], "added");
    assert_eq!(rows[1].get("threads"), None);
    assert_eq!(rows[2]["threads"][0], "F1");
    assert_eq!(rows[2]["new"], 2);
    assert_eq!(rows[2]["old"], serde_json::Value::Null);
    assert_eq!(json["threads"][0]["finding"]["id"], "F1");
}

#[test]
fn of_round_names_each_submission_that_waits_for_a_blocked_worker() {
    let (_state, repo, space) = crate::waiting::fixture::kept();

    let waits = of_round(&space, "sp1", repo.path(), None, &[]).unwrap();
    crate::waiting::deliver(&crate::fixes::fixture::with_worker(), &space, "sp1", 12).unwrap();
    let sent = of_round(&space, "sp1", repo.path(), None, &[]).unwrap();

    assert_eq!(waits.waiting, ["S1"]);
    assert_eq!(serde_json::to_value(&waits).unwrap()["waiting"][0], "S1");
    assert_eq!(sent.waiting, Vec::<String>::new());
}

#[test]
fn of_round_gives_each_follow_up_on_the_rounds_comments() {
    let (_state, repo, space) = two_rounds();
    say(&space, &repo, Some("more.txt"), Some(1), "in round 2");
    let answered = findings::Proposal::Answered;
    findings::reply(&space, repo.path(), "C1", answered, "it does", 6).unwrap();
    crate::follow_ups::add(&space, repo.path(), "C1", "does what?", 7).unwrap();

    let latest = of_round(&space, "sp1", repo.path(), None, &[]).unwrap();
    let first = of_round(&space, "sp1", repo.path(), Some(1), &[]).unwrap();

    assert_eq!(
        serde_json::to_value(&latest).unwrap()["follow_ups"],
        serde_json::json!([{
            "on": "C1", "at": 7, "body": "does what?",
            "asked": false, "sent": null, "after": 1
        }])
    );
    assert_eq!(first.follow_ups, []);
}

#[test]
fn of_round_names_the_marks_and_follow_ups_the_next_submission_sends_on_any_round() {
    let (_state, repo, space) = reviewed();
    say(&space, &repo, Some("work.txt"), Some(2), "name this");
    say(&space, &repo, Some("work.txt"), Some(1), "and this");
    let answered = crate::findings::Proposal::Answered;
    crate::findings::reply(&space, repo.path(), "C1", answered, "done", 3).unwrap();
    crate::findings::reply(&space, repo.path(), "C2", answered, "done", 3).unwrap();
    crate::follow_ups::add(&space, repo.path(), "C1", "which name?", 4).unwrap();
    let down = Some(crate::marks::Mark::Down);
    crate::marks::give(&space, repo.path(), "C2", down, 4).unwrap();
    fs::write(repo.path().join("more.txt"), "gamma\n").unwrap();
    review::start(&space, "sp1", repo.path(), None, 5).unwrap();

    let latest = of_round(&space, "sp1", repo.path(), None, &[]).unwrap();

    assert_eq!(latest.round, 2);
    assert_eq!(latest.follow_ups, []);
    assert_eq!(latest.follow_ups_to_send, ["C1"]);
    assert_eq!(latest.marks_to_send, ["C2"]);
}

#[test]
fn of_round_gives_the_mark_and_the_follow_up_on_a_finding_after_the_comments() {
    let (_state, repo, space) = reviewed();
    findings::record(&space, repo.path(), None, a_finding(), 3).unwrap();
    let said = comments::Said {
        body: "say why".to_string(),
        ..comments::Said::default()
    };
    comments::add(&space, repo.path(), said, 4).unwrap();
    let answered = findings::Proposal::Answered;
    findings::reply(&space, repo.path(), "C1", answered, "it does", 5).unwrap();
    crate::marks::give(&space, repo.path(), "F1", Some(crate::marks::Mark::Down), 6).unwrap();
    crate::marks::give(&space, repo.path(), "C1", Some(crate::marks::Mark::Up), 7).unwrap();
    crate::follow_ups::add(&space, repo.path(), "F1", "main reads beta", 8).unwrap();

    let latest = of_round(&space, "sp1", repo.path(), None, &[]).unwrap();

    let json = serde_json::to_value(&latest).unwrap();
    assert_eq!(
        json["marks"],
        serde_json::json!([
            { "on": "C1", "at": 7, "mark": "up", "goes": false, "sent": null, "asked": false },
            { "on": "F1", "at": 6, "mark": "down", "goes": true, "sent": null, "asked": false }
        ])
    );
    assert_eq!(
        json["follow_ups"],
        serde_json::json!([{
            "on": "F1", "at": 8, "body": "main reads beta", "asked": false, "sent": null,
            "after": 0
        }])
    );
    assert_eq!(json["marks_to_send"], serde_json::json!(["F1"]));
    assert_eq!(json["follow_ups_to_send"], serde_json::json!(["F1"]));
    assert_eq!(json["handed_back"], serde_json::json!([]));
}

#[test]
fn of_round_names_the_findings_the_worker_was_handed_and_sends_no_thumb_up_on_one() {
    let (_state, repo, space) = reviewed();
    findings::record(&space, repo.path(), None, a_finding(), 3).unwrap();
    crate::marks::give(&space, repo.path(), "F1", Some(crate::marks::Mark::Up), 4).unwrap();

    let before = of_round(&space, "sp1", repo.path(), None, &[]).unwrap();
    crate::state::write_whole(&space.fixes(&name_of(&repo), 1), "### F1: must\n").unwrap();
    let after = of_round(&space, "sp1", repo.path(), None, &[]).unwrap();

    assert_eq!(before.handed_back, Vec::<String>::new());
    assert_eq!(
        (before.marks[0].goes, &before.marks_to_send),
        (true, &vec!["F1".to_string()])
    );
    assert_eq!(after.handed_back, ["F1"]);
    assert_eq!(
        (after.marks[0].goes, &after.marks_to_send),
        (false, &Vec::new())
    );
}

#[test]
fn of_round_says_which_worker_the_watcher_sent_a_submission_that_waited() {
    let (_state, repo, space) = crate::waiting::fixture::kept();

    let waits = of_round(&space, "sp1", repo.path(), None, &[]).unwrap();
    crate::waiting::deliver(&crate::fixes::fixture::with_worker(), &space, "sp1", 12).unwrap();
    let sent = of_round(&space, "sp1", repo.path(), None, &[]).unwrap();

    assert_eq!(waits.waited, []);
    assert_eq!(
        serde_json::to_value(&sent).unwrap()["waited"],
        serde_json::json!([{
            "submission": "S1",
            "sent": {
                "run": "fix-anchors", "address": "t3", "reached": "live",
                "line_sent": true, "reason": null
            },
            "ended": null
        }])
    );
}

#[test]
fn of_round_says_which_run_ended_while_a_submission_waited() {
    let (_state, repo, space) = crate::waiting::fixture::kept();

    crate::waiting::end(&space, "fix-anchors", 11).unwrap();
    let ended = of_round(&space, "sp1", repo.path(), None, &[]).unwrap();

    assert_eq!(
        serde_json::to_value(&ended).unwrap()["waited"],
        serde_json::json!([{ "submission": "S1", "sent": null, "ended": "fix-anchors" }])
    );
}

#[test]
fn of_round_gives_the_answers_on_an_earlier_rounds_threads_that_a_submission_of_the_round_carried()
{
    let (_state, repo, space) = reviewed();
    findings::record(&space, repo.path(), None, a_finding(), 2).unwrap();
    let elsewhere = Report {
        line: 1,
        ..a_finding()
    };
    findings::record(&space, repo.path(), None, elsewhere, 2).unwrap();
    say(&space, &repo, Some("work.txt"), Some(2), "name this");
    say(&space, &repo, Some("work.txt"), Some(1), "and this");
    say(&space, &repo, Some("work.txt"), None, "not carried");
    let hc = crate::reviewer::fixture::shell();
    let comment = |round| submit::Said {
        round,
        verdict: submit::Verdict::Comment,
        body: None,
    };
    submit::submit(&hc, &space, "sp1", repo.path(), comment(Some(1)), 4).unwrap();
    let answered = findings::Proposal::Answered;
    for id in ["F1", "F2", "C1", "C2", "C3"] {
        findings::reply(&space, repo.path(), id, answered, "done", 5).unwrap();
    }
    crate::follow_ups::add(&space, repo.path(), "C1", "which name?", 6).unwrap();
    crate::marks::give(&space, repo.path(), "C2", Some(crate::marks::Mark::Down), 6).unwrap();
    crate::marks::give(&space, repo.path(), "F1", Some(crate::marks::Mark::Down), 6).unwrap();
    fs::write(repo.path().join("more.txt"), "gamma\n").unwrap();
    review::start(&space, "sp1", repo.path(), None, 7).unwrap();
    // Round 2's submission sends the follow-up on C1 and the marks on C2 and F1, and
    // nothing on C3 or F2.
    submit::submit(&hc, &space, "sp1", repo.path(), comment(None), 9).unwrap();
    findings::reply(&space, repo.path(), "C1", answered, "this name", 10).unwrap();

    let latest = of_round(&space, "sp1", repo.path(), None, &[]).unwrap();
    let first = of_round(&space, "sp1", repo.path(), Some(1), &[]).unwrap();

    let ids: Vec<&[String]> = latest
        .replies_before
        .iter()
        .map(|thread| thread.ids.as_slice())
        .collect();
    let notes: Vec<Vec<&str>> = latest
        .replies_before
        .iter()
        .map(|thread| {
            thread
                .replies
                .iter()
                .map(|reply| reply.note.as_str())
                .collect()
        })
        .collect();
    assert_eq!(latest.submissions.len(), 1, "{:?}", latest.submissions);
    assert_eq!(
        ids,
        [["C1"], ["C2"], ["F1"]]
            .map(|id| id.map(String::from))
            .as_slice()
    );
    assert_eq!(
        notes,
        [vec!["done", "this name"], vec!["done"], vec!["done"]]
    );
    assert_eq!(first.replies_before, [], "round 1 has no round before it");
}

#[test]
fn replies_before_reads_the_earlier_rounds_from_the_entries_it_is_given() {
    let (_state, repo, space) = reviewed();
    say(&space, &repo, Some("work.txt"), Some(2), "name this");
    let hc = crate::reviewer::fixture::shell();
    let comment = |round| submit::Said {
        round,
        verdict: submit::Verdict::Comment,
        body: None,
    };
    submit::submit(&hc, &space, "sp1", repo.path(), comment(Some(1)), 4).unwrap();
    let answered = findings::Proposal::Answered;
    findings::reply(&space, repo.path(), "C1", answered, "done", 5).unwrap();
    crate::follow_ups::add(&space, repo.path(), "C1", "which name?", 6).unwrap();
    fs::write(repo.path().join("more.txt"), "gamma\n").unwrap();
    review::start(&space, "sp1", repo.path(), None, 7).unwrap();
    submit::submit(&hc, &space, "sp1", repo.path(), comment(None), 9).unwrap();
    let latest = of_round(&space, "sp1", repo.path(), None, &[]).unwrap();
    let entries: Vec<Entry> = space.threads(&latest.worktree).read().unwrap().records;
    // The log is gone, so only `entries` can give the answers.
    fs::remove_file(space.threads(&latest.worktree).path()).unwrap();

    let before = replies_before(&entries, latest.round, &latest.submissions);

    assert_eq!(before, latest.replies_before);
    assert_eq!(before.len(), 1, "{before:?}");
    assert_eq!(before[0].ids, ["C1"]);
}
