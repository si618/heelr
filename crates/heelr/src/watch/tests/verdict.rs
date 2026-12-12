//! The engineer's verdict on a round, which the watcher makes news of its run.

use tempfile::TempDir;

use super::*;
use crate::fixes::fixture::{deliver, with_worker};
use crate::hc::{VERDICT_LABEL, WHERE_LABEL};
use crate::reviewer::fixture::{name_of, reviewed};
use crate::submit::{self, Said, Verdict};

/// A space where the engineer gave `verdict` on round 1 of the review of the run
/// `fix-anchors`, whose last news is that it's ready in terminal `t3`.
fn decided(verdict: Verdict) -> (TempDir, TempDir, Space) {
    let (state, repo, space) = reviewed();
    deliver(&space, "fix-anchors", repo.path(), 0);
    let ready = News {
        at: 3,
        address: "t3".to_string(),
        ..news(Kind::Ready, None)
    };
    space.news().append(&ready).unwrap();
    let said = Said {
        round: None,
        verdict,
        body: Some("as a whole".to_string()),
    };
    submit::submit(&with_worker(), &space, "sp1", repo.path(), said, 4).unwrap();
    (state, repo, space)
}

/// What a watcher of space `sp1` in `state` writes, and what it sends, when it follows
/// `events` with a clock that reads 5.
fn follow(state: &TempDir, events: Vec<Event>) -> (String, Vec<(String, String)>) {
    let hc = FakeHc {
        events,
        // A shell in the space, so the watcher doesn't take the space for closed.
        terminals: vec![shell("t9")],
        ..FakeHc::default()
    };
    let mut out = Vec::new();

    let _ = watch(
        &hc,
        state.path(),
        None,
        Some("sp1"),
        || 5,
        &mut out,
        false,
        |_| false,
    );

    (String::from_utf8(out).unwrap(), hc.sent.take())
}

fn recorded(space: &Space) -> Vec<News> {
    space.news().read::<News>().unwrap().records
}

const APPROVED: &str = "run `fix-anchors` was approved in terminal t3: the engineer approved round 1 of its review, in submission S1";

#[test]
fn watch_makes_an_approval_news_of_its_run_and_tells_the_drover_once() {
    let (state, _repo, space) = decided(Verdict::Approve);
    let events = vec![
        Event::Snapshot(vec![drover("t1")]),
        Event::Heartbeat,
        Event::Heartbeat,
    ];

    let (out, sent) = follow(&state, events);

    assert_eq!(out, format!("watching space sp1\n{APPROVED}\n"));
    let message = format!("heelr news: {APPROVED}");
    assert_eq!(sent, [("t1".to_string(), message)]);
    let recorded = recorded(&space);
    let kinds: Vec<Kind> = recorded.iter().map(|news| news.kind).collect();
    assert_eq!(kinds, [Kind::Ready, Kind::Approved]);
    assert_eq!(recorded[1].at, 5);
}

#[test]
fn watch_makes_a_request_for_changes_news_of_its_run_at_a_status() {
    let (state, _repo, space) = decided(Verdict::RequestChanges);

    let (out, _) = follow(&state, vec![status("t1", "working")]);

    assert_eq!(
        out,
        "watching space sp1\nrun `fix-anchors` has changes to make in terminal t3: the engineer asked for changes on round 1 of its review, in submission S1\n"
    );
    let last = recorded(&space).pop().unwrap();
    assert_eq!(last.kind, Kind::ChangesRequested);
}

#[test]
fn watch_makes_no_news_of_a_verdict_on_an_event_that_changes_no_status() {
    let (state, _repo, space) = decided(Verdict::Approve);
    let events = vec![Event::Other, relabelled("t3", "fix-anchors", &[])];

    let (out, sent) = follow(&state, events);

    assert_eq!(out, "watching space sp1\n");
    assert_eq!(sent, []);
    assert_eq!(recorded(&space).len(), 1);
}

#[test]
fn watch_says_once_why_an_approval_of_an_earlier_round_is_no_news() {
    let (state, repo, space) = decided(Verdict::Approve);
    std::fs::write(repo.path().join("work.txt"), "alpha\nbeta\ngamma\n").unwrap();
    crate::review::start(&space, "sp1", repo.path(), None, 4).unwrap();

    let (out, sent) = follow(&state, vec![Event::Heartbeat, Event::Heartbeat]);

    assert_eq!(
        out,
        format!(
            "watching space sp1\nreview of {}: submission S1 approved round 1, and round 2 has opened since, so run `fix-anchors` isn't approved\n",
            name_of(&repo)
        )
    );
    assert_eq!(sent, []);
    assert_eq!(recorded(&space).len(), 1);
}

#[test]
fn watch_says_why_a_verdict_is_no_news_of_a_run_it_never_heard_of() {
    let (state, repo, space) = decided(Verdict::Approve);
    std::fs::remove_file(space.news().path()).unwrap();

    let (out, _) = follow(&state, vec![Event::Heartbeat]);

    assert_eq!(
        out,
        format!(
            "watching space sp1\nreview of {}: submission S1 is no news, because run `fix-anchors` has made none for it to follow\n",
            name_of(&repo)
        )
    );
    assert_eq!(recorded(&space), []);
}

#[test]
fn watch_says_once_why_a_verdict_on_a_run_that_is_done_is_no_news() {
    let (state, repo, space) = decided(Verdict::Approve);
    // The drover ran `heelr run done` before the watcher told the approval.
    let done = News {
        at: 4,
        address: "t3".to_string(),
        ..news(Kind::Done, None)
    };
    space.news().append(&done).unwrap();
    let events = vec![
        Event::Snapshot(vec![drover("t1")]),
        Event::Heartbeat,
        Event::Heartbeat,
    ];

    let (out, sent) = follow(&state, events);

    assert_eq!(
        out,
        format!(
            "watching space sp1\nreview of {}: submission S1 is no news, because run `fix-anchors` is done\n",
            name_of(&repo)
        )
    );
    assert_eq!(sent, []);
    let kinds: Vec<Kind> = recorded(&space).iter().map(|news| news.kind).collect();
    assert_eq!(kinds, [Kind::Ready, Kind::Done]);
}

#[test]
fn tell_verdicts_tells_a_verdict_again_once_it_can_read_whether_its_run_is_done() {
    let (_state, _repo, space) = decided(Verdict::Approve);
    let log = std::fs::read_to_string(space.news().path()).unwrap();
    // A folder where the log should be can't be read as one.
    std::fs::remove_file(space.news().path()).unwrap();
    std::fs::create_dir_all(space.news().path()).unwrap();
    let mut tracker = Tracker::new(&recorded_from(&log));
    let mut trouble = Complaint::default();
    let mut out = Vec::new();
    let mut journal = journal(&mut out);

    let unread = tell_verdicts(&space, &mut tracker, 5, &mut trouble, &mut journal);
    std::fs::remove_dir(space.news().path()).unwrap();
    std::fs::write(space.news().path(), &log).unwrap();
    let read = tell_verdicts(&space, &mut tracker, 6, &mut trouble, &mut journal);

    assert_eq!(unread, []);
    let kinds: Vec<Kind> = read.iter().map(|news| news.kind).collect();
    assert_eq!(kinds, [Kind::Approved], "the verdict was never told");
}

fn recorded_from(log: &str) -> Vec<News> {
    log.lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

#[test]
fn watch_tells_the_drover_of_a_verdict_when_submit_labels_the_drover() {
    let (state, _repo, space) = decided(Verdict::Approve);

    // A drover that has ended a turn has its task, so it takes news. The watcher reads no
    // verdicts when a terminal is created, so only the label can tell this one.
    let events = vec![
        Event::Created(drover("t1")),
        drover_relabelled("t1", &[(VERDICT_LABEL, "4")]),
    ];

    let (out, sent) = follow(&state, events);

    assert_eq!(out, format!("watching space sp1\n{APPROVED}\n"));
    let message = format!("heelr news: {APPROVED}");
    assert_eq!(sent, [("t1".to_string(), message)]);
    assert_eq!(recorded(&space).len(), 2);
}

#[test]
fn watch_tells_a_verdict_once_when_its_label_and_a_heartbeat_both_come() {
    let (state, _repo, space) = decided(Verdict::Approve);
    let events = vec![
        Event::Created(drover("t1")),
        drover_relabelled("t1", &[(VERDICT_LABEL, "4")]),
        drover_relabelled("t1", &[(VERDICT_LABEL, "4"), ("herdr.seen", "5")]),
        Event::Heartbeat,
    ];

    let (_, sent) = follow(&state, events);

    assert_eq!(sent.len(), 1, "{sent:?}");
    let kinds: Vec<Kind> = recorded(&space).iter().map(|news| news.kind).collect();
    assert_eq!(kinds, [Kind::Ready, Kind::Approved]);
}

#[test]
fn watch_makes_no_news_of_a_verdict_when_the_app_labels_the_drover() {
    let (state, _repo, space) = decided(Verdict::Approve);
    let events = vec![
        drover_relabelled("t1", &[("herdr.seen", "5")]),
        drover_relabelled("t1", &[("herdr.seen", "5"), (WHERE_LABEL, "Heelr / 1")]),
    ];

    let (out, sent) = follow(&state, events);

    assert_eq!(out, "watching space sp1\n");
    assert_eq!(sent, []);
    assert_eq!(recorded(&space).len(), 1);
}
