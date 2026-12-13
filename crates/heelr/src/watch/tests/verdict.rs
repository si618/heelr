//! The engineer's verdict on a round, which the watcher makes news of its run.

use tempfile::TempDir;

use super::*;
use crate::fixes::fixture::{deliver, with_worker};
use crate::hc::{VERDICT_LABEL, WHERE_LABEL};
use crate::reviewer::fixture::{name_of, reviewed};
use crate::submit::{self, Said, Verdict};

/// A space where the engineer gave `verdict` on round 1 of the review of the run
/// `fix-anchors`, whose last news is that it's ready in terminal `t3`. An approval says
/// nothing more, and any other verdict sends a note on the round.
fn decided(verdict: Verdict) -> (TempDir, TempDir, Space) {
    let (state, repo, space) = reviewed();
    deliver(&space, "fix-anchors", repo.path(), 0);
    let ready = News {
        at: 3,
        address: "t3".to_string(),
        ..news(Kind::Ready, None)
    };
    space.news().append(&ready).unwrap();
    let body = (verdict != Verdict::Approve).then(|| "as a whole".to_string());
    let said = Said {
        round: None,
        verdict,
        body,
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
        "watching space sp1\nrun `fix-anchors` has changes to make in terminal t3: the engineer asked for changes on round 1 of its review, in submission S1, with a note on the round\n"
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

    let unread = tell_verdicts(
        &space,
        &mut tracker,
        5,
        &mut trouble,
        &mut journal,
        crate::handed::reached,
    );
    std::fs::remove_dir(space.news().path()).unwrap();
    std::fs::write(space.news().path(), &log).unwrap();
    let read = tell_verdicts(
        &space,
        &mut tracker,
        6,
        &mut trouble,
        &mut journal,
        crate::handed::reached,
    );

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

/// What the watcher says when the engineer's comment sends the run's worker work.
const WORK_SENT: &str = "run `fix-anchors` has work again in terminal t3: the engineer sent its worker a note on the round, in submission S1 on round 1 of its review";

#[test]
fn watch_tells_the_drover_that_a_comment_sent_a_ready_runs_worker_work() {
    let (state, _repo, space) = decided(Verdict::Comment);
    let events = vec![
        Event::Snapshot(vec![drover("t1")]),
        Event::Heartbeat,
        Event::Heartbeat,
    ];

    let (out, sent) = follow(&state, events);

    assert_eq!(out, format!("watching space sp1\n{WORK_SENT}\n"));
    assert_eq!(
        sent,
        [("t1".to_string(), format!("heelr news: {WORK_SENT}"))]
    );
    let kinds: Vec<Kind> = recorded(&space).iter().map(|news| news.kind).collect();
    assert_eq!(kinds, [Kind::Ready, Kind::WorkSent]);
}

#[test]
fn watch_tells_the_drover_of_an_approval_then_of_the_work_it_sent() {
    let (state, repo, space) = decided(Verdict::Comment);
    let said = Said {
        round: None,
        verdict: Verdict::Approve,
        body: Some("and thanks".to_string()),
    };
    // S1 sends work first, and the watcher tells both submissions at once.
    submit::submit(&with_worker(), &space, "sp1", repo.path(), said, 4).unwrap();

    let (_, sent) = follow(&state, vec![Event::Snapshot(vec![drover("t1")])]);

    let kinds: Vec<Kind> = recorded(&space).iter().map(|news| news.kind).collect();
    assert_eq!(
        kinds,
        [Kind::Ready, Kind::WorkSent, Kind::Approved, Kind::WorkSent]
    );
    assert_eq!(sent.len(), 3, "{sent:?}");
    assert!(
        sent[2].1.ends_with("the engineer sent its worker a note on the round, in submission S2 on round 1 of its review"),
        "{sent:?}"
    );
}

#[test]
fn watch_says_why_work_sent_to_a_run_that_waits_on_its_worker_is_no_news() {
    let (state, repo, space) = decided(Verdict::Comment);
    let ended = News {
        at: 4,
        address: "t3".to_string(),
        ..news(Kind::TurnEnded, None)
    };
    space.news().append(&ended).unwrap();

    let (out, sent) = follow(&state, vec![Event::Snapshot(vec![drover("t1")])]);

    assert_eq!(
        out,
        format!(
            "watching space sp1\nreview of {}: what submission S1 sent is no news, because run `fix-anchors` doesn't wait on the engineer\n",
            name_of(&repo)
        )
    );
    assert_eq!(sent, []);
}

#[test]
fn watch_tells_the_drover_a_run_is_ready_again_when_the_turn_on_its_work_leaves_it_as_delivered() {
    let (state, repo, space) = decided(Verdict::Comment);
    // The delivery records the work's tree, so the watcher can say the turn left it as it was.
    let delivered = crate::run::Progress {
        tree: crate::run::work_tree(&space, repo.path()),
        ..crate::run::latest_progress(&space)
            .unwrap()
            .remove("fix-anchors")
            .unwrap()
    };
    space.progress().append(&delivered).unwrap();
    let events = vec![
        Event::Snapshot(vec![
            drover("t1"),
            worker("t3", "fix-anchors", Some("idle"), 1),
        ]),
        status("t3", "working"),
        status("t3", "done"),
    ];

    let (out, sent) = follow(&state, events);

    let again = "run `fix-anchors` is ready in terminal t3: its worker's turn left the work as it was delivered";
    let messages: Vec<&str> = sent.iter().map(|(_, message)| message.as_str()).collect();
    assert_eq!(
        messages,
        [
            format!("heelr news: {WORK_SENT}"),
            format!("heelr news: {again}")
        ]
    );
    assert!(
        !out.contains("round 2"),
        "the same work gets no second round: {out}"
    );
    let kinds: Vec<Kind> = recorded(&space).iter().map(|news| news.kind).collect();
    assert_eq!(
        kinds,
        [Kind::Ready, Kind::WorkSent, Kind::WorkingAgain, Kind::Ready]
    );
}

/// A space whose run `fix-anchors` last made `last` news in terminal `t3`, and whose
/// engineer then sent its worker a follow-up on F3.
fn followed_up(last: Kind) -> (TempDir, Space) {
    followed_up_at(
        last,
        Some(crate::handed::Reach {
            address: "t3".to_string(),
            turn: 1,
        }),
    )
}

/// `followed_up(last)`, whose follow-up found the worker at `reach`.
fn followed_up_at(last: Kind, reach: Option<crate::handed::Reach>) -> (TempDir, Space) {
    let state = tempfile::tempdir().unwrap();
    let space = Space::new(state.path(), "sp1").unwrap();
    let told = News {
        at: 3,
        address: "t3".to_string(),
        ..news(last, None)
    };
    space.news().append(&told).unwrap();
    let work = crate::handed::Handed {
        worktree: "fix-anchors".to_string(),
        run: "fix-anchors".to_string(),
        work: crate::handed::Work::FollowUp {
            on: "F3".to_string(),
        },
        at: 4,
        reach,
    };
    crate::handed::keep(&space, &work).unwrap();
    let hc = crate::hc::fake::FakeHc::default();
    crate::handed::sent(&hc, &space, "sp1", &work, true).unwrap();
    (state, space)
}

/// The runs whose reach the watcher recorded in `space`.
fn reached(space: &Space) -> Vec<String> {
    crate::handed::reaches(space).unwrap().into_keys().collect()
}

#[test]
fn watch_tells_the_drover_once_of_a_follow_up_sent_to_a_ready_run() {
    let (state, space) = followed_up(Kind::Ready);
    let events = vec![
        Event::Snapshot(vec![drover("t1")]),
        Event::Heartbeat,
        Event::Heartbeat,
    ];

    let (_, sent) = follow(&state, events);

    assert_eq!(
        sent,
        [(
            "t1".to_string(),
            "heelr news: run `fix-anchors` has work again in terminal t3: the engineer sent its worker a follow-up on F3".to_string()
        )]
    );
    let kinds: Vec<Kind> = recorded(&space).iter().map(|news| news.kind).collect();
    assert_eq!(kinds, [Kind::Ready, Kind::WorkSent]);
    assert_eq!(reached(&space), ["fix-anchors"]);
}

#[test]
fn watch_says_why_a_follow_up_to_a_run_that_waits_on_its_worker_is_no_news() {
    let (state, space) = followed_up(Kind::ChangesRequested);

    let (out, sent) = follow(&state, vec![Event::Snapshot(vec![drover("t1")])]);

    assert_eq!(
        out,
        "watching space sp1\nreview of fix-anchors: the engineer sent its worker a follow-up on F3, which is no news, because run `fix-anchors` doesn't wait on the engineer\n"
    );
    assert_eq!(sent, []);
    assert_eq!(recorded(&space).len(), 1);
    assert_eq!(reached(&space), [""; 0], "work that's no news has no reach");
}

#[test]
fn watch_says_why_a_follow_up_to_a_run_that_is_done_is_no_news() {
    let (state, space) = followed_up(Kind::Done);

    let (out, sent) = follow(&state, vec![Event::Snapshot(vec![drover("t1")])]);

    assert_eq!(
        out,
        "watching space sp1\nreview of fix-anchors: the engineer sent its worker a follow-up on F3, which is no news, because run `fix-anchors` is done\n"
    );
    assert_eq!(sent, []);
    assert_eq!(recorded(&space).len(), 1);
}

/// `decided(Verdict::Comment)`, whose delivery records the work's tree, so the watcher can
/// say a turn left it as it was.
fn commented_with_tree() -> (TempDir, TempDir, Space) {
    let (state, repo, space) = decided(Verdict::Comment);
    let delivered = crate::run::Progress {
        tree: crate::run::work_tree(&space, repo.path()),
        ..crate::run::latest_progress(&space)
            .unwrap()
            .remove("fix-anchors")
            .unwrap()
    };
    space.progress().append(&delivered).unwrap();
    (state, repo, space)
}

const READY_AGAIN: &str = "run `fix-anchors` is ready in terminal t3: its worker's turn left the work as it was delivered";

#[test]
fn watch_that_starts_after_the_turn_on_sent_work_ended_says_the_run_is_ready_again() {
    let (state, _repo, space) = commented_with_tree();
    // The submission found t3 after 1 turn, and it ended another before the watcher started.
    let events = vec![Event::Snapshot(vec![
        drover("t1"),
        worker("t3", "fix-anchors", Some("idle"), 2),
    ])];

    let (_, sent) = follow(&state, events);

    let messages: Vec<&str> = sent.iter().map(|(_, message)| message.as_str()).collect();
    assert_eq!(
        messages,
        [
            format!("heelr news: {WORK_SENT}"),
            format!("heelr news: {READY_AGAIN}")
        ]
    );
    let kinds: Vec<Kind> = recorded(&space).iter().map(|news| news.kind).collect();
    assert_eq!(kinds, [Kind::Ready, Kind::WorkSent, Kind::Ready]);
    let reaches: Vec<(String, u64)> = crate::handed::reaches(&space)
        .unwrap()
        .into_iter()
        .map(|(run, reach)| (run, reach.turn))
        .collect();
    assert_eq!(reaches, [("fix-anchors".to_string(), 1)]);
}

#[test]
fn watch_that_starts_again_after_the_turn_on_sent_work_ended_says_the_run_is_ready_again() {
    let (state, _repo, space) = commented_with_tree();
    // An earlier watcher told the submission, and ended before the worker's turn did.
    let decided = crate::verdicts::untold(&space).unwrap().remove(0);
    crate::verdicts::told(&space, &decided, 4, false).unwrap();
    let told = News {
        at: 4,
        address: "t3".to_string(),
        ..news(Kind::WorkSent, Some("sent"))
    };
    space.news().append(&told).unwrap();
    let reach = decided.reach.clone().unwrap();
    crate::handed::reached(&space, "fix-anchors", &reach).unwrap();
    // A follow-up whose line didn't go found the worker after its turn on the submission.
    let taken_back = crate::handed::Handed {
        worktree: decided.worktree.clone(),
        run: "fix-anchors".to_string(),
        work: crate::handed::Work::FollowUp {
            on: "C1".to_string(),
        },
        at: 6,
        reach: Some(crate::handed::Reach {
            turn: reach.turn + 1,
            ..reach
        }),
    };
    crate::handed::keep(&space, &taken_back).unwrap();
    crate::handed::told(&space, &taken_back, false).unwrap();
    let events = vec![Event::Snapshot(vec![
        drover("t1"),
        worker("t3", "fix-anchors", Some("idle"), 2),
    ])];

    let (_, sent) = follow(&state, events);

    let messages: Vec<&str> = sent.iter().map(|(_, message)| message.as_str()).collect();
    assert!(
        messages.ends_with(&[format!("heelr news: {READY_AGAIN}").as_str()]),
        "{messages:?}"
    );
}

/// A reach writer that can't write, as when `inbox.jsonl` can't be appended to.
fn cannot_write(
    space: &Space,
    _: &str,
    _: &crate::handed::Reach,
) -> Result<(), crate::error::Error> {
    Err(crate::error::Error::State {
        path: space.inbox().path().to_path_buf(),
        source: std::io::Error::other("disk full"),
    })
}

const UNWRITTEN: &str = "couldn't record where the work sent run `fix-anchors` found its worker: ";

/// A reach for `fix-anchors` that an earlier piece of work recorded.
fn stale_reach(space: &Space) {
    let stale = crate::handed::Reach {
        address: "t3".to_string(),
        turn: 0,
    };
    crate::handed::reached(space, "fix-anchors", &stale).unwrap();
}

#[test]
fn tell_handed_tells_the_work_with_no_trouble_when_its_reach_cannot_be_written() {
    let (_state, space) = followed_up(Kind::Ready);
    let mut tracker = Tracker::new(&recorded(&space));
    let mut trouble = Complaint::default();
    let mut out = Vec::new();

    let told = tell_handed(
        &space,
        &mut tracker,
        5,
        &mut trouble,
        &mut journal(&mut out),
        cannot_write,
    );

    let kinds: Vec<Kind> = told.iter().map(|news| news.kind).collect();
    assert_eq!(kinds, [Kind::WorkSent]);
    assert_eq!(trouble.last, None);
    let out = String::from_utf8(out).unwrap();
    assert!(out.starts_with(UNWRITTEN), "{out}");
}

#[test]
fn tell_verdicts_tells_the_work_with_no_trouble_when_its_reach_cannot_be_written() {
    let (_state, _repo, space) = decided(Verdict::Comment);
    let mut tracker = Tracker::new(&recorded(&space));
    let mut trouble = Complaint::default();
    let mut out = Vec::new();

    let told = tell_verdicts(
        &space,
        &mut tracker,
        5,
        &mut trouble,
        &mut journal(&mut out),
        cannot_write,
    );

    let kinds: Vec<Kind> = told.iter().map(|news| news.kind).collect();
    assert_eq!(kinds, [Kind::WorkSent]);
    assert_eq!(trouble.last, None);
    let out = String::from_utf8(out).unwrap();
    assert!(out.starts_with(UNWRITTEN), "{out}");
}

#[test]
fn tell_handed_leaves_no_stale_reach_when_the_new_one_cannot_be_written() {
    let (_state, space) = followed_up(Kind::Ready);
    stale_reach(&space);
    let mut tracker = Tracker::new(&recorded(&space));
    let mut out = Vec::new();

    tell_handed(
        &space,
        &mut tracker,
        5,
        &mut Complaint::default(),
        &mut journal(&mut out),
        cannot_write,
    );

    assert_eq!(
        reached(&space),
        [""; 0],
        "a watcher that starts again would take the stale reach"
    );
}

#[test]
fn tell_verdicts_leaves_no_stale_reach_when_the_new_one_cannot_be_written() {
    let (_state, _repo, space) = decided(Verdict::Comment);
    stale_reach(&space);
    let mut tracker = Tracker::new(&recorded(&space));
    let mut out = Vec::new();

    tell_verdicts(
        &space,
        &mut tracker,
        5,
        &mut Complaint::default(),
        &mut journal(&mut out),
        cannot_write,
    );

    assert_eq!(
        reached(&space),
        [""; 0],
        "a watcher that starts again would take the stale reach"
    );
}

#[test]
fn tell_handed_keeps_the_earlier_reach_for_work_recorded_with_none() {
    let (_state, space) = followed_up_at(Kind::Ready, None);
    stale_reach(&space);
    let mut tracker = Tracker::new(&recorded(&space));
    let mut out = Vec::new();

    tell_handed(
        &space,
        &mut tracker,
        5,
        &mut Complaint::default(),
        &mut journal(&mut out),
        handed::reached,
    );

    assert_eq!(
        reached(&space),
        ["fix-anchors"],
        "a record with no reach leaves the earlier one"
    );
}

#[test]
fn tell_verdicts_keeps_the_earlier_reach_for_work_recorded_with_none() {
    let (_state, _repo, space) = decided(Verdict::Comment);
    // A record from before work had a reach.
    let inbox = std::fs::read_to_string(space.inbox().path()).unwrap();
    let unreached = inbox.replace(r#","reach":{"address":"t3","turn":1}"#, "");
    assert_ne!(unreached, inbox);
    std::fs::write(space.inbox().path(), unreached).unwrap();
    stale_reach(&space);
    let mut tracker = Tracker::new(&recorded(&space));
    let mut out = Vec::new();

    tell_verdicts(
        &space,
        &mut tracker,
        5,
        &mut Complaint::default(),
        &mut journal(&mut out),
        handed::reached,
    );

    assert_eq!(
        reached(&space),
        ["fix-anchors"],
        "a record with no reach leaves the earlier one"
    );
}

/// A space where run `fix-anchors` is ready in `t3`, and `heelr review follow-up --now`
/// kept a follow-up that found `t3` after 1 turn, then ended before it knew whether the
/// line went.
fn orphaned() -> (TempDir, Space) {
    let state = tempfile::tempdir().unwrap();
    let space = Space::new(state.path(), "sp1").unwrap();
    let told = News {
        at: 3,
        address: "t3".to_string(),
        ..news(Kind::Ready, None)
    };
    space.news().append(&told).unwrap();
    crate::handed::keep(&space, &orphan(4)).unwrap();
    (state, space)
}

fn orphan(at: u64) -> crate::handed::Handed {
    crate::handed::Handed {
        worktree: "fix-anchors".to_string(),
        run: "fix-anchors".to_string(),
        work: crate::handed::Work::FollowUp {
            on: "F3".to_string(),
        },
        at,
        reach: Some(crate::handed::Reach {
            address: "t3".to_string(),
            turn: 1,
        }),
    }
}

fn still_untold(space: &Space) -> Vec<u64> {
    crate::handed::untold(space)
        .unwrap()
        .into_iter()
        .map(|untold| untold.handed.at)
        .collect()
}

#[test]
fn watch_makes_no_news_of_work_with_no_outcome_while_its_worker_shows_none() {
    let (state, space) = orphaned();
    let events = vec![
        Event::Snapshot(vec![
            drover("t1"),
            worker("t3", "fix-anchors", Some("idle"), 1),
        ]),
        Event::Heartbeat,
    ];

    let (_, sent) = follow(&state, events);

    assert_eq!(sent, []);
    assert_eq!(still_untold(&space), [4], "it waits for the worker");
}

#[test]
fn watch_tells_work_with_no_outcome_once_its_worker_works() {
    let (state, space) = orphaned();
    let events = vec![
        Event::Snapshot(vec![
            drover("t1"),
            worker("t3", "fix-anchors", Some("idle"), 1),
        ]),
        status("t3", "working"),
    ];

    let (_, sent) = follow(&state, events);

    assert_eq!(
        sent,
        [(
            "t1".to_string(),
            "heelr news: run `fix-anchors` has work again in terminal t3: the engineer sent its worker a follow-up on F3".to_string()
        )]
    );
    assert_eq!(still_untold(&space), [0u64; 0]);
}

#[test]
fn watch_makes_no_news_of_work_with_no_outcome_once_later_work_went_to_its_run() {
    let (state, space) = orphaned();
    let later = orphan(5);
    crate::handed::keep(&space, &later).unwrap();
    let hc = crate::hc::fake::FakeHc::default();
    crate::handed::sent(&hc, &space, "sp1", &later, true).unwrap();
    let events = vec![Event::Snapshot(vec![
        drover("t1"),
        worker("t3", "fix-anchors", Some("idle"), 1),
    ])];

    let (out, sent) = follow(&state, events);

    assert!(
        out.contains("because its command ended before it knew whether the line went, and later work went to run `fix-anchors`"),
        "{out}"
    );
    assert_eq!(sent.len(), 1, "{sent:?}");
    assert_eq!(still_untold(&space), [0u64; 0]);
}
