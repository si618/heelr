//! A round's diff with each comment on its row, and the threads of earlier rounds.

use std::collections::BTreeSet;

use super::*;
use crate::comments::{self, Comment};
use crate::decisions::{self, Action};
use crate::findings::{Entry, Proposal};

/// A thread that a comment starts.
fn comment(id: &str, file: Option<&str>, side: Side, lines: Option<(u32, u32)>) -> Thread {
    let comment = Comment {
        id: id.to_string(),
        round: 1,
        at: 0,
        file: file.map(String::from),
        side,
        line: lines.map(|(first, _)| first),
        end_line: lines.map(|(_, last)| last),
        old_commit: None,
        body: "name this".to_string(),
        code: None,
        asked: false,
        action: Action::Fix,
        kind: None,
    };
    threads::all(&[Entry::Comment(comment)], &BTreeSet::new()).remove(0)
}

#[test]
fn place_passes_over_a_thread_of_an_earlier_round() {
    let line = row(Kind::Added, None, Some(2), "beta");
    let mut files = [file("work.txt", vec![line])];
    let comments = [comment("C1", Some("work.txt"), Side::New, Some((2, 2)))];

    let unplaced = place(&mut files, &comments, 2);

    assert_eq!(unplaced, Vec::<String>::new());
    assert_eq!(files[0].rows[0].threads, Vec::<String>::new());
}

#[test]
fn of_round_gives_an_earlier_thread_that_is_not_over_and_the_latest_finish_list() {
    let (_state, repo, space) = reviewed();
    say(&space, &repo, Some("work.txt"), Some(2), "name this");
    fs::write(repo.path().join("more.txt"), "gamma\n").unwrap();
    review::start(&space, "sp1", repo.path(), None, 3).unwrap();

    let latest = of_round(&space, "sp1", repo.path(), None, &[]).unwrap();
    let first = of_round(&space, "sp1", repo.path(), Some(1), &[]).unwrap();

    let on_rows = |diff: &Diff| -> Vec<String> {
        let rows = diff.files.iter().flat_map(|file| &file.rows);
        rows.flat_map(|row| row.threads.clone()).collect()
    };
    assert_eq!(latest.threads.len(), 1);
    assert_eq!(on_rows(&latest), [""; 0]);
    assert_eq!(on_rows(&first), ["C1"]);
    assert_eq!(latest.unplaced, [""; 0]);
    assert_eq!((latest.finish.round, first.finish.round), (2, 2));
    assert_eq!(first.finish, latest.finish);
    assert!(
        latest.to_text().ends_with(
            "\nstill open from an earlier round\n  C1 at work.txt:2: name this\n    sent when you finish the review"
        ),
        "{}",
        latest.to_text()
    );
}

#[test]
fn place_puts_a_comment_on_the_row_of_its_side() {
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

    let unplaced = place(&mut files, &comments, 1);

    assert_eq!(unplaced, Vec::<String>::new());
    assert_eq!(files[0].rows[0].threads, ["C2"]);
    assert_eq!(files[0].rows[1].threads, ["C1"]);
}

#[test]
fn place_puts_a_range_on_the_last_line_of_it_the_diff_shows() {
    let mut files = [file(
        "work.txt",
        vec![
            row(Kind::Added, None, Some(1), "alpha"),
            row(Kind::Added, None, Some(2), "beta"),
            row(Kind::Context, Some(1), Some(3), "gamma"),
        ],
    )];
    let comments = [comment("C1", Some("work.txt"), Side::New, Some((1, 2)))];

    let unplaced = place(&mut files, &comments, 1);

    assert_eq!(unplaced, Vec::<String>::new());
    let on_rows: Vec<&[String]> = files[0]
        .rows
        .iter()
        .map(|row| row.threads.as_slice())
        .collect();
    assert_eq!(on_rows, [&[][..], &["C1".to_string()][..], &[][..]]);
}

#[test]
fn place_lists_a_comment_the_diff_has_no_place_for() {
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

    let unplaced = place(&mut files, &comments, 1);

    assert_eq!(unplaced, ["C1", "C2", "C3", "C4"]);
    assert_eq!(files[0].rows[0].threads, Vec::<String>::new());
}

#[test]
fn place_finds_an_old_line_of_a_renamed_file_by_its_old_path() {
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

    let unplaced = place(&mut files, &comments, 1);

    assert_eq!(unplaced, ["C2"]);
    assert_eq!(files[0].rows[0].threads, ["C1"]);
    assert_eq!(files[0].rows[1].threads, Vec::<String>::new());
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

    let ids =
        |diff: &Diff| -> Vec<String> { diff.threads.iter().map(|it| it.id.clone()).collect() };
    assert_eq!(ids(&latest), ["C1", "C2", "C3"]);
    assert_eq!(latest.unplaced, ["C3"]);
    assert_eq!(ids(&first), ["C2"]);
    assert_eq!(first.files[0].rows[2].threads, ["C2"]);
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
             \x20 C1 at the whole change: split this change\n    sent when you finish the review\n\
             work.txt +2 -0\n\
             \x20 C2 at work.txt: why a text file\n    sent when you finish the review\n\
             @@ -0,0 +1,2 @@\n\
             \x20 1 + alpha\n\
             \x20   ^ C3 at work.txt:1: name this\n    sent when you finish the review\n\
             \x20 2 + beta\n\
             on a line the diff doesn't show\n\
             \x20 C4 at kept.txt: delete this\n    sent when you finish the review\n\
             \x20 C5 at kept.txt:2: and this line\n    sent when you finish the review",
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
    assert_eq!(json["threads"][0]["id"], "F1");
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
fn of_round_lists_every_round_and_counts_a_settled_thread_the_page_leaves_out() {
    let (_state, repo, space) = threads::fixture::answered(Proposal::Fixed);
    decisions::open(&space, repo.path(), "C1", 8).unwrap();
    fs::write(repo.path().join("more.txt"), "gamma\n").unwrap();
    review::start(&space, "sp1", repo.path(), None, 9).unwrap();

    let latest = of_round(&space, "sp1", repo.path(), None, &[]).unwrap();
    let first = of_round(&space, "sp1", repo.path(), Some(1), &[]).unwrap();

    let fixed: Vec<_> = latest.rounds.iter().map(|it| (it.n, it.fixed)).collect();
    assert_eq!(fixed, [(1, 1), (2, 0)]);
    assert_eq!(latest.threads, []);
    assert_eq!(first.rounds, latest.rounds);
}

#[test]
fn of_round_says_a_round_found_nothing_once_it_was_read_and_holds_no_finding() {
    let (_state, repo, space) = reviewed();
    let done = |at| {
        findings::done(&space, repo.path(), None, Reviewer::Standards, None, at).unwrap();
    };
    let found_nothing = || {
        let diff = of_round(&space, "sp1", repo.path(), None, &[]).unwrap();
        diff.rounds
            .iter()
            .map(|it| it.found_nothing)
            .collect::<Vec<_>>()
    };
    let note = Report {
        severity: findings::Severity::Note,
        ..a_finding()
    };

    findings::record(&space, repo.path(), None, note, 2).unwrap();
    done(3);
    fs::write(repo.path().join("more.txt"), "gamma\n").unwrap();
    review::start(&space, "sp1", repo.path(), None, 4).unwrap();
    let unread = found_nothing();
    done(5);
    let read = found_nothing();

    assert_eq!(unread, [false, false]);
    assert_eq!(read, [false, true]);
}
