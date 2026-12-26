//! The engineer's verdict on a round, which the watcher makes news of its run.

use tempfile::TempDir;

use super::*;
use crate::decisions::Action;
use crate::findings::Severity;
use crate::fixes::fixture::with_worker;
use crate::hc::{VERDICT_LABEL, WHERE_LABEL};
use crate::reviewer::fixture::name_of;
use crate::submit::fixture::finish;
use crate::threads::fixture::{decide, found};

/// What the engineer did to the round: approved it, asked for a fix, or approved it with a
/// finding to leave as it is.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Did {
    Approve,
    Send,
    ApproveLeaving,
}

/// A space where the engineer finished round 1 of the review of the run `fix-anchors`, whose
/// last news is that it's ready in terminal `t3`, as `did` says.
fn decided(did: Did) -> (TempDir, TempDir, Space) {
    let (state, repo, space) = found(Severity::Must);
    let ready = News {
        at: 3,
        address: "t3".to_string(),
        ..news(Kind::Ready, None)
    };
    space.news().append(&ready).unwrap();
    match did {
        Did::Approve => {}
        Did::Send => decide(&space, &repo, "F1", Action::Fix),
        Did::ApproveLeaving => decide(&space, &repo, "F1", Action::Leave),
    }
    finish(&with_worker(), &space, repo.path(), did != Did::Send, 4).unwrap();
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

    (String::from_utf8(out).unwrap(), told(&hc, state.path()))
}

fn recorded(space: &Space) -> Vec<News> {
    space.news().read::<News>().unwrap().records
}

const APPROVED: &str = "run `fix-anchors` was approved in terminal t3: the engineer approved round 1 of its review, in submission S1";

#[test]
fn watch_makes_an_approval_news_of_its_run_and_tells_the_drover_once() {
    let (state, _repo, space) = decided(Did::Approve);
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
    let (state, _repo, space) = decided(Did::Send);

    let (out, _) = follow(&state, vec![status("t1", "working")]);

    assert_eq!(
        out,
        "watching space sp1\nrun `fix-anchors` has changes to make in terminal t3: the engineer sent back F1, on round 1 of its review, in submission S1\n"
    );
    let last = recorded(&space).pop().unwrap();
    assert_eq!(last.kind, Kind::ChangesRequested);
}

#[test]
fn watch_makes_no_news_of_a_verdict_on_an_event_that_changes_no_status() {
    let (state, _repo, space) = decided(Did::Approve);
    let events = vec![Event::Other, relabelled("t3", "fix-anchors", &[])];

    let (out, sent) = follow(&state, events);

    assert_eq!(out, "watching space sp1\n");
    assert_eq!(sent, []);
    assert_eq!(recorded(&space).len(), 1);
}

#[test]
fn watch_says_once_why_an_approval_of_an_earlier_round_is_no_news() {
    let (state, repo, space) = decided(Did::Approve);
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
    let (state, repo, space) = decided(Did::Approve);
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
    let (state, repo, space) = decided(Did::Approve);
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
    let (_state, _repo, space) = decided(Did::Approve);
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
        crate::reach::reached,
    );
    std::fs::remove_dir(space.news().path()).unwrap();
    std::fs::write(space.news().path(), &log).unwrap();
    let read = tell_verdicts(
        &space,
        &mut tracker,
        6,
        &mut trouble,
        &mut journal,
        crate::reach::reached,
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
    let (state, _repo, space) = decided(Did::Approve);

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
    let (state, _repo, space) = decided(Did::Approve);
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
    let (state, _repo, space) = decided(Did::Approve);
    let events = vec![
        drover_relabelled("t1", &[("herdr.seen", "5")]),
        drover_relabelled("t1", &[("herdr.seen", "5"), (WHERE_LABEL, "Heelr / 1")]),
    ];

    let (out, sent) = follow(&state, events);

    assert_eq!(out, "watching space sp1\n");
    assert_eq!(sent, []);
    assert_eq!(recorded(&space).len(), 1);
}

/// What the watcher says of what an approval tells the run's worker to leave.
const WORK_SENT: &str = "run `fix-anchors` has work again in terminal t3: the engineer left F1, on round 1 of its review, in submission S1";

#[test]
fn watch_tells_the_drover_of_an_approval_then_of_the_work_it_sent() {
    let (state, _repo, space) = decided(Did::ApproveLeaving);
    let events = vec![
        Event::Snapshot(vec![drover("t1")]),
        Event::Heartbeat,
        Event::Heartbeat,
    ];

    let (out, sent) = follow(&state, events);

    assert_eq!(
        out,
        format!("watching space sp1\n{APPROVED}\n{WORK_SENT}\n")
    );
    assert_eq!(
        sent,
        [APPROVED, WORK_SENT].map(|said| ("t1".to_string(), format!("heelr news: {said}")))
    );
    let kinds: Vec<Kind> = recorded(&space).iter().map(|news| news.kind).collect();
    assert_eq!(kinds, [Kind::Ready, Kind::Approved, Kind::WorkSent]);
}

#[test]
fn watch_says_why_work_sent_to_a_run_that_waits_on_its_worker_is_no_news() {
    let (state, repo, space) = decided(Did::Approve);
    let approval = crate::verdicts::untold(&space).unwrap().remove(0);
    crate::verdicts::told(&space, &approval, 4, false).unwrap();
    let ended = News {
        at: 4,
        address: "t3".to_string(),
        ..news(Kind::TurnEnded, None)
    };
    space.news().append(&ended).unwrap();
    decide(&space, &repo, "F1", Action::Leave);
    finish(&with_worker(), &space, repo.path(), true, 5).unwrap();

    let (out, sent) = follow(&state, vec![Event::Snapshot(vec![drover("t1")])]);

    assert_eq!(
        out,
        format!(
            "watching space sp1\nreview of {}: what submission S2 sent is no news, because run `fix-anchors` doesn't wait on the engineer\n",
            name_of(&repo)
        )
    );
    assert_eq!(sent, []);
}

#[test]
fn watch_tells_the_drover_a_run_is_approved_again_when_the_turn_on_its_work_leaves_it_as_delivered()
{
    let (state, repo, space) = decided(Did::ApproveLeaving);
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

    let again = "run `fix-anchors` was approved in terminal t3: its worker's turn left the work as it was delivered; the engineer approved round 1 of its review, in submission S1";
    let messages: Vec<&str> = sent.iter().map(|(_, message)| message.as_str()).collect();
    assert_eq!(
        messages,
        [
            format!("heelr news: {APPROVED}"),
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
        [
            Kind::Ready,
            Kind::Approved,
            Kind::WorkSent,
            Kind::WorkingAgain,
            Kind::Approved
        ]
    );
}

/// The runs whose reach the watcher recorded in `space`.
fn reached(space: &Space) -> Vec<String> {
    crate::reach::reaches(space).unwrap().into_keys().collect()
}

/// `decided(Did::ApproveLeaving)`, whose delivery records the work's tree, so the watcher can
/// say a turn left it as it was.
fn commented_with_tree() -> (TempDir, TempDir, Space) {
    let (state, repo, space) = decided(Did::ApproveLeaving);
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

const APPROVED_AGAIN: &str = "run `fix-anchors` was approved in terminal t3: its worker's turn left the work as it was delivered; the engineer approved round 1 of its review, in submission S1";

#[test]
fn watch_that_starts_after_the_turn_on_sent_work_ended_says_the_run_is_approved_again() {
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
            format!("heelr news: {APPROVED}"),
            format!("heelr news: {WORK_SENT}"),
            format!("heelr news: {APPROVED_AGAIN}")
        ]
    );
    let kinds: Vec<Kind> = recorded(&space).iter().map(|news| news.kind).collect();
    assert_eq!(
        kinds,
        [Kind::Ready, Kind::Approved, Kind::WorkSent, Kind::Approved]
    );
    let reaches: Vec<(String, u64)> = crate::reach::reaches(&space)
        .unwrap()
        .into_iter()
        .map(|(run, reach)| (run, reach.turn))
        .collect();
    assert_eq!(reaches, [("fix-anchors".to_string(), 1)]);
}

#[test]
fn watch_that_starts_again_after_the_turn_on_sent_work_ended_says_the_run_is_approved_again() {
    let (state, _repo, space) = commented_with_tree();
    // An earlier watcher told the submission, and ended before the worker's turn did.
    let decided = crate::verdicts::untold(&space).unwrap().remove(0);
    crate::verdicts::told(&space, &decided, 4, false).unwrap();
    let approved = "the engineer approved round 1 of its review, in submission S1";
    for (kind, detail) in [(Kind::Approved, approved), (Kind::WorkSent, "sent")] {
        let told = News {
            at: 4,
            address: "t3".to_string(),
            ..news(kind, Some(detail))
        };
        space.news().append(&told).unwrap();
    }
    let reach = decided.reach.clone().unwrap();
    crate::reach::reached(&space, "fix-anchors", &reach).unwrap();
    let events = vec![Event::Snapshot(vec![
        drover("t1"),
        worker("t3", "fix-anchors", Some("idle"), 2),
    ])];

    let (_, sent) = follow(&state, events);

    let messages: Vec<&str> = sent.iter().map(|(_, message)| message.as_str()).collect();
    assert!(
        messages.ends_with(&[format!("heelr news: {APPROVED_AGAIN}").as_str()]),
        "{messages:?}"
    );
}

/// A reach writer that can't write, as when `inbox.jsonl` can't be appended to.
fn cannot_write(space: &Space, _: &str, _: &crate::reach::Reach) -> anyhow::Result<()> {
    Err(crate::error::Error::State {
        path: space.inbox().path().to_path_buf(),
        source: std::io::Error::other("disk full"),
    }
    .into())
}

const UNWRITTEN: &str = "couldn't record where the work sent run `fix-anchors` found its worker: ";

/// A reach for `fix-anchors` that an earlier piece of work recorded.
fn stale_reach(space: &Space) {
    let stale = crate::reach::Reach {
        address: "t3".to_string(),
        turn: 0,
    };
    crate::reach::reached(space, "fix-anchors", &stale).unwrap();
}

#[test]
fn tell_verdicts_tells_the_work_with_no_trouble_when_its_reach_cannot_be_written() {
    let (_state, _repo, space) = decided(Did::ApproveLeaving);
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
    assert_eq!(kinds, [Kind::Approved, Kind::WorkSent]);
    assert_eq!(trouble.last, None);
    let out = String::from_utf8(out).unwrap();
    assert!(out.starts_with(UNWRITTEN), "{out}");
}

#[test]
fn tell_verdicts_leaves_no_stale_reach_when_the_new_one_cannot_be_written() {
    let (_state, _repo, space) = decided(Did::ApproveLeaving);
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
fn tell_verdicts_keeps_the_earlier_reach_for_work_recorded_with_none() {
    let (_state, _repo, space) = decided(Did::ApproveLeaving);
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
        crate::reach::reached,
    );

    assert_eq!(
        reached(&space),
        ["fix-anchors"],
        "a record with no reach leaves the earlier one"
    );
}

#[test]
fn watch_says_when_it_cannot_read_where_sent_work_found_each_worker() {
    let state = tempfile::tempdir().unwrap();
    let space = Space::new(state.path(), "sp1").unwrap();
    // A folder where the inbox should be can't be read as one.
    std::fs::create_dir_all(space.inbox().path()).unwrap();

    let (out, _) = follow(&state, vec![Event::Snapshot(vec![drover("t1")])]);

    assert!(
        out.contains("couldn't read where the work sent each run found its worker, so a turn on it that ended while no watcher ran waits for the worker's next turn: "),
        "{out}"
    );
}

#[test]
fn watch_says_what_was_confirmed_after_an_approval_and_keeps_the_approval() {
    let (state, repo, space) = decided(Did::Approve);
    crate::findings::fixture::vote(&space, repo.path(), "F1", true, "traced it", false, 5).unwrap();
    // The run whose news it is, as its delivery names it.
    let run = crate::fixes::last_delivered(&space, &crate::git::root(repo.path()).unwrap());
    assert_eq!(run.unwrap().as_deref(), Some("fix-anchors"));

    let events = || {
        vec![
            Event::Snapshot(vec![drover("t1")]),
            Event::Heartbeat,
            Event::Heartbeat,
        ]
    };
    let (out, _) = follow(&state, events());
    follow(&state, events());

    let kinds: Vec<Kind> = recorded(&space).iter().map(|news| news.kind).collect();
    assert_eq!(kinds, [Kind::Ready, Kind::Approved, Kind::ConfirmedLate]);
    assert!(
        out.contains("F1 was confirmed after the engineer approved round 1"),
        "{out}"
    );
}

#[test]
fn watch_makes_an_approval_news_before_what_a_verifier_that_then_ended_confirmed() {
    let (state, repo, space) = found(Severity::Must);
    let ready = News {
        at: 3,
        address: "t3".to_string(),
        ..news(Kind::Ready, None)
    };
    space.news().append(&ready).unwrap();
    let name = name_of(&repo);
    let verifier = terminal(
        "t6",
        &[
            (SPACE_LABEL, "sp1"),
            (ROLE_LABEL, "verifier"),
            (crate::hc::REVIEW_LABEL, &name),
            (crate::hc::ROUND_LABEL, "1"),
        ],
        Some("done"),
        1,
    );
    let hc = FakeHc {
        // A terminal that's new is no status, which alone would have the verdicts told.
        events: vec![
            Event::Snapshot(vec![drover("t1")]),
            Event::Created(verifier),
        ],
        terminals: vec![shell("t9")],
        ..FakeHc::default()
    };
    // The clock is read at the start and at each event, so this is while the second is handled.
    let asked = std::cell::Cell::new(0);
    let now = || {
        asked.set(asked.get() + 1);
        if asked.get() == 3 {
            finish(&with_worker(), &space, repo.path(), true, 4).unwrap();
            crate::findings::fixture::vote(&space, repo.path(), "F1", true, "traced it", false, 5)
                .unwrap();
        }
        5
    };

    let _ = watch(
        &hc,
        state.path(),
        None,
        Some("sp1"),
        now,
        &mut Vec::new(),
        false,
        |_| false,
    );

    let kinds: Vec<Kind> = recorded(&space).iter().map(|news| news.kind).collect();
    assert_eq!(kinds, [Kind::Ready, Kind::Approved, Kind::ConfirmedLate]);
}

#[test]
fn watch_names_the_terminal_a_late_findings_worker_was_started_again_in() {
    let (state, repo, space) = decided(Did::Approve);
    crate::findings::fixture::vote(&space, repo.path(), "F1", true, "traced it", false, 5).unwrap();
    let hc = FakeHc {
        // No event has told the watcher of t7 yet.
        events: vec![Event::Snapshot(vec![drover("t1")])],
        terminals: vec![worker("t7", "fix-anchors", Some("working"), 0)],
        ..FakeHc::default()
    };

    let _ = watch(
        &hc,
        state.path(),
        None,
        Some("sp1"),
        || 5,
        &mut Vec::new(),
        false,
        |_| false,
    );

    let last = recorded(&space).pop().unwrap();
    assert_eq!(
        (last.kind, last.address.as_str()),
        (Kind::ConfirmedLate, "t7")
    );
}
