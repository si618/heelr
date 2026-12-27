//! The watcher's part in a review: the reviewers, the verifier, and the news of how it ends.

use super::*;

/// Records what `heelr run deliver` records for `fix-anchors` in space `sp1`, when
/// it ran in `folder`.
fn say_delivered(root: &Path, folder: &Path) {
    let record = crate::run::Progress {
        run: "fix-anchors".to_string(),
        at: 5,
        text: "ready".to_string(),
        done: Some(100),
        ready: true,
        starts: false,
        folder: Some(folder.to_path_buf()),
        tree: None,
        began: None,
    };
    Space::new(root, "sp1")
        .unwrap()
        .progress()
        .append(&record)
        .unwrap();
}

/// An `hc` with a review's templates, which replays `events`.
fn reviewing(events: Vec<Event>) -> FakeHc {
    FakeHc {
        templates: vec![
            crate::hc::REVIEWER_TEMPLATE.to_string(),
            crate::hc::VERIFIER_TEMPLATE.to_string(),
        ],
        first_message: Some(crate::hc::FirstMessage {
            sent: true,
            reason: None,
        }),
        events,
        ..FakeHc::default()
    }
}

/// The events of `worker`, which starts, works, runs `heelr run deliver`, and ends its
/// turn.
fn a_delivery_by(worker: Detail) -> Vec<Event> {
    let address = worker.address.clone();
    let mut labels = worker.labels.clone();
    labels.insert(PROGRESS_LABEL.to_string(), "5".to_string());
    vec![
        Event::Created(worker),
        status(&address, "working"),
        Event::Labels {
            address: address.clone(),
            labels,
        },
        status(&address, "done"),
    ]
}

/// A repository with work in it that differs from its base.
fn work() -> tempfile::TempDir {
    let repo = crate::git::fixture::repository();
    std::fs::write(repo.path().join("work.txt"), "alpha\n").unwrap();
    repo
}

#[test]
fn watch_starts_the_review_of_a_run_that_is_delivered() {
    let folder = tempfile::tempdir().unwrap();
    let repo = work();
    say_delivered(folder.path(), repo.path());
    let hc = reviewing(a_delivery_by(worker("t2", "fix-anchors", None, 0)));
    let mut out = Vec::new();

    let _ = watch(
        &hc,
        folder.path(),
        None,
        Some("sp1"),
        || 5,
        &mut out,
        false,
        |_| false,
    );

    let launched = hc.launched.borrow();
    let name = crate::reviewer::fixture::name_of(&repo);
    assert_eq!(launched.len(), 3);
    assert_eq!(launched[0].template, "heelr-reviewer");
    assert_eq!(
        String::from_utf8(out).unwrap(),
        format!(
            "watching space sp1\n\
             run `fix-anchors` was delivered in terminal t2, and its review starts\n\
             run `fix-anchors`: review of {name}, round 1: started the security reviewer in terminal t99\n\
             review of {name}, round 1: started the adversarial reviewer in terminal t99\n\
             review of {name}, round 1: started the standards reviewer in terminal t99\n"
        )
    );
}

#[test]
fn watch_holds_a_delivery_while_paused_and_starts_its_review_once_resumed() {
    let folder = tempfile::tempdir().unwrap();
    let repo = work();
    say_delivered(folder.path(), repo.path());
    let space = Space::new(folder.path(), "sp1").unwrap();
    crate::state::write_whole(&space.paused(), r#"{"at": 1, "agents": []}"#).unwrap();
    let hc = reviewing(a_delivery_by(worker("t2", "fix-anchors", None, 0)));
    hc.later_events
        .borrow_mut()
        .push_back(vec![Event::Heartbeat]);
    let started_while_paused = std::cell::RefCell::new(None);

    let _ = watch(
        &hc,
        folder.path(),
        None,
        Some("sp1"),
        || 5,
        &mut Vec::new(),
        false,
        |_| {
            let first = started_while_paused.borrow().is_none();
            if first {
                started_while_paused.replace(Some(hc.launched.borrow().len()));
                std::fs::remove_file(space.paused()).unwrap();
            }
            first
        },
    );

    assert_eq!(started_while_paused.into_inner(), Some(0));
    assert_eq!(hc.launched.borrow().len(), 3);
}

#[test]
fn watch_started_while_paused_starts_the_review_its_last_watcher_held_once_resumed() {
    let folder = tempfile::tempdir().unwrap();
    let repo = work();
    say_delivered(folder.path(), repo.path());
    let space = Space::new(folder.path(), "sp1").unwrap();
    crate::state::write_whole(&space.paused(), r#"{"at": 1, "agents": []}"#).unwrap();
    // The first watcher logs the delivery while paused, and ends.
    let first = reviewing(a_delivery_by(worker("t2", "fix-anchors", None, 0)));
    let _ = watch(
        &first,
        folder.path(),
        None,
        Some("sp1"),
        || 5,
        &mut Vec::new(),
        false,
        |_| false,
    );
    let mut delivered = worker("t2", "fix-anchors", Some("done"), 0);
    delivered
        .labels
        .insert(PROGRESS_LABEL.to_string(), "5".to_string());
    let second = reviewing(vec![
        Event::Snapshot(vec![drover("t1"), delivered]),
        Event::Heartbeat,
    ]);
    second
        .later_events
        .borrow_mut()
        .push_back(vec![Event::Heartbeat]);
    let started_while_paused = std::cell::RefCell::new(None);

    let _ = watch(
        &second,
        folder.path(),
        None,
        Some("sp1"),
        || 6,
        &mut Vec::new(),
        false,
        |_| {
            let first_end = started_while_paused.borrow().is_none();
            if first_end {
                started_while_paused.replace(Some(second.launched.borrow().len()));
                std::fs::remove_file(space.paused()).unwrap();
            }
            first_end
        },
    );

    assert_eq!(first.launched.borrow().len(), 0);
    assert_eq!(started_while_paused.into_inner(), Some(0));
    assert_eq!(second.launched.borrow().len(), 3);
}

#[test]
fn watch_starts_no_review_of_a_turn_that_ends_without_run_deliver() {
    let folder = tempfile::tempdir().unwrap();
    let repo = work();
    say_delivered(folder.path(), repo.path());
    let hc = reviewing(vec![
        Event::Created(worker("t2", "fix-anchors", None, 0)),
        status("t2", "working"),
        status("t2", "done"),
    ]);

    let kinds = kinds_recorded(folder.path(), &hc);

    assert_eq!(kinds, [Kind::TurnEnded]);
    assert_eq!(hc.launched.borrow().len(), 0);
}

#[test]
fn a_fake_demos_watcher_starts_the_reviewers_of_a_run_that_is_delivered() {
    let folder = tempfile::tempdir().unwrap();
    in_a_demo_with(folder.path(), true);
    let repo = work();
    say_delivered(folder.path(), repo.path());
    let mut worker = worker("t2", "fix-anchors", None, 0);
    worker
        .labels
        .insert(DEMO_LABEL.to_string(), "1".to_string());
    let hc = FakeHc {
        templates: vec![crate::hc::FAKE_REVIEWER_TEMPLATE.to_string()],
        ..reviewing(a_delivery_by(worker))
    };

    let _ = watch(
        &hc,
        folder.path(),
        None,
        Some("sp1"),
        || 5,
        &mut Vec::new(),
        false,
        |_| false,
    );

    let launched = hc.launched.borrow();
    let templates: Vec<&str> = launched
        .iter()
        .map(|launch| launch.template.as_str())
        .collect();
    assert_eq!(templates, ["heelr-fake-reviewer"; 3]);
}

#[test]
fn a_demos_watcher_starts_the_reviewers_of_a_run_that_is_delivered() {
    let folder = tempfile::tempdir().unwrap();
    in_a_demo(folder.path());
    let repo = work();
    say_delivered(folder.path(), repo.path());
    let mut worker = worker("t2", "fix-anchors", None, 0);
    worker
        .labels
        .insert(DEMO_LABEL.to_string(), "1".to_string());
    let hc = reviewing(a_delivery_by(worker));

    let _ = watch(
        &hc,
        folder.path(),
        None,
        Some("sp1"),
        || 5,
        &mut Vec::new(),
        false,
        |_| false,
    );

    let launched = hc.launched.borrow();
    let templates: Vec<&str> = launched
        .iter()
        .map(|launch| launch.template.as_str())
        .collect();
    let of_the_demo = (DEMO_LABEL.to_string(), "1".to_string());
    assert_eq!(templates, ["heelr-reviewer"; 3]);
    for launch in launched.iter() {
        assert!(launch.labels.contains(&of_the_demo), "{:?}", launch.labels);
    }
}

#[test]
fn watch_starts_the_verifier_when_a_reviewer_that_is_done_ends_its_turn() {
    use crate::findings::{self, Reviewer};
    use crate::reviewer::fixture::{a_finding, name_of, reviewed};
    let (state, repo, space) = reviewed();
    findings::record(&space, repo.path(), None, a_finding(), 2).unwrap();
    findings::done(&space, repo.path(), None, Reviewer::Standards, None, 3).unwrap();
    let name = name_of(&repo);
    let labels = [
        (SPACE_LABEL, "sp1"),
        (ROLE_LABEL, "reviewer"),
        (crate::hc::REVIEW_LABEL, name.as_str()),
    ];
    let hc = reviewing(vec![
        Event::Created(terminal("t5", &labels, None, 0)),
        status("t5", "working"),
        status("t5", "done"),
    ]);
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

    let launched = hc.launched.borrow();
    assert_eq!(launched.len(), 1);
    assert_eq!(launched[0].template, "heelr-verifier");
    assert_eq!(*hc.killed.borrow(), ["t5"]);
    assert_eq!(
        String::from_utf8(out).unwrap(),
        format!(
            "watching space sp1\n\
             review of {name}, round 1: started the verifier in terminal t99 for F1\n"
        )
    );
}

#[test]
fn watch_keeps_going_and_says_so_when_a_reviews_agent_has_no_review() {
    let folder = tempfile::tempdir().unwrap();
    let labels = [
        (SPACE_LABEL, "sp1"),
        (ROLE_LABEL, "verifier"),
        (crate::hc::REVIEW_LABEL, "work"),
    ];
    let hc = reviewing(vec![
        Event::Created(terminal("t6", &labels, Some("working"), 0)),
        status("t6", "done"),
        Event::Created(worker("t2", "fix-anchors", Some("working"), 0)),
        status("t2", "done"),
    ]);
    let mut out = Vec::new();

    let _ = watch(
        &hc,
        folder.path(),
        None,
        Some("sp1"),
        || 5,
        &mut out,
        false,
        |_| false,
    );

    assert_eq!(
        String::from_utf8(out).unwrap(),
        "watching space sp1\n\
         review of work: work has no review round yet\n\
         run `fix-anchors` ended its turn in terminal t2 without `heelr run deliver`\n"
    );
}

/// The events of a drover in `t1`, and then of a worker in `t2` that delivers
/// `fix-anchors`.
fn a_delivery_with_a_drover() -> Vec<Event> {
    let mut events = vec![Event::Created(drover("t1"))];
    events.extend(a_delivery_by(worker("t2", "fix-anchors", None, 0)));
    events
}

/// A space whose review of `fix-anchors` has a round 1 that its reviewer finished
/// with no findings, and the run's delivery of the same work.
fn reviewed_clean() -> (tempfile::TempDir, tempfile::TempDir, String) {
    use crate::findings::{self, Reviewer};
    let (state, repo, space) = crate::reviewer::fixture::reviewed();
    findings::done(&space, repo.path(), None, Reviewer::Standards, None, 3).unwrap();
    say_delivered(state.path(), repo.path());
    let name = crate::reviewer::fixture::name_of(&repo);
    (state, repo, name)
}

#[test]
fn watch_says_a_run_is_ready_when_its_review_ends_with_nothing_to_fix() {
    let (state, _repo, name) = reviewed_clean();
    let hc = reviewing(a_delivery_with_a_drover());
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

    assert_eq!(
        String::from_utf8(out).unwrap(),
        format!(
            "watching space sp1\n\
             run `fix-anchors` was delivered in terminal t2, and its review starts\n\
             run `fix-anchors`: review of {name}, round 1: nothing changed since it opened\n\
             run `fix-anchors` is ready in terminal t2: round 1 found nothing to fix\n"
        )
    );
}

#[test]
fn watch_records_that_a_review_started_and_then_that_its_run_is_ready() {
    let (state, _repo, _name) = reviewed_clean();
    let hc = reviewing(a_delivery_with_a_drover());

    let kinds = kinds_recorded(state.path(), &hc);

    assert_eq!(kinds, [Kind::Reviewing, Kind::Ready]);
}

#[test]
fn watch_tells_the_drover_of_a_run_when_its_review_ends_and_not_when_it_starts() {
    let (state, _repo, _name) = reviewed_clean();
    let hc = reviewing(a_delivery_with_a_drover());

    kinds_recorded(state.path(), &hc);

    let message =
        "heelr news: run `fix-anchors` is ready in terminal t2: round 1 found nothing to fix";
    assert_eq!(nudges(&hc), 1);
    assert_eq!(
        told(&hc, state.path()),
        [("t1".to_string(), message.to_string())]
    );
}

#[test]
fn watch_records_a_run_as_ready_at_once_when_its_delivery_gets_no_review() {
    let folder = tempfile::tempdir().unwrap();
    let no_folder = crate::run::Progress {
        run: "fix-anchors".to_string(),
        at: 5,
        text: "ready".to_string(),
        done: Some(100),
        ready: true,
        starts: false,
        folder: None,
        tree: None,
        began: None,
    };
    let space = Space::own(folder.path(), "sp1").unwrap();
    space.progress().append(&no_folder).unwrap();
    let hc = reviewing(a_delivery_by(worker("t2", "fix-anchors", None, 0)));

    let kinds = kinds_recorded(folder.path(), &hc);

    assert_eq!(kinds, [Kind::Ready]);
}

#[test]
fn a_demos_watcher_records_a_delivered_run_as_under_review() {
    let folder = tempfile::tempdir().unwrap();
    in_a_demo(folder.path());
    let repo = work();
    say_delivered(folder.path(), repo.path());
    let mut worker = worker("t2", "fix-anchors", None, 0);
    worker
        .labels
        .insert(DEMO_LABEL.to_string(), "1".to_string());
    let hc = reviewing(a_delivery_by(worker));

    let kinds = kinds_recorded(folder.path(), &hc);

    assert_eq!(kinds, [Kind::Reviewing]);
}

#[test]
fn watch_records_that_a_review_stopped_when_its_reviewer_could_not_read_the_round() {
    use crate::findings::{self, Reviewer};
    let (state, repo, space) = crate::reviewer::fixture::reviewed();
    let why = Some("git refused the diff");
    findings::done(&space, repo.path(), None, Reviewer::Standards, why, 3).unwrap();
    say_delivered(state.path(), repo.path());
    let hc = reviewing(a_delivery_with_a_drover());

    let kinds = kinds_recorded(state.path(), &hc);

    assert_eq!(kinds, [Kind::Reviewing, Kind::ReviewStopped]);
}

#[test]
fn watch_tries_again_at_its_first_heartbeat_what_an_open_review_owed_an_earlier_watcher() {
    let folder = tempfile::tempdir().unwrap();
    let repo = work();
    say_delivered(folder.path(), repo.path());
    let space = Space::new(folder.path(), "sp1").unwrap();
    // The earlier watcher opened round 1, and none of its reviewers started.
    let refusing = reviewing(Vec::new());
    refusing.refuse_start.set(true);
    crate::reviewing::of_run(&refusing, &space, "sp1", "fix-anchors", 6);
    space
        .news()
        .append(&News {
            at: 6,
            kind: Kind::Reviewing,
            run: "fix-anchors".to_string(),
            address: "t2".to_string(),
            detail: None,
        })
        .unwrap();
    let hc = reviewing(vec![
        Event::Snapshot(vec![worker("t2", "fix-anchors", Some("done"), 1)]),
        Event::Heartbeat,
    ]);
    let mut out = Vec::new();

    let _ = watch(
        &hc,
        folder.path(),
        None,
        Some("sp1"),
        || 9,
        &mut out,
        false,
        |_| false,
    );

    let name = crate::reviewer::fixture::name_of(&repo);
    assert_eq!(hc.launched.borrow().len(), 3);
    let wrote = String::from_utf8(out).unwrap();
    assert!(
        wrote.starts_with(&format!(
            "watching space sp1\n\
             the review of {name} is still open, so what it owes is tried again at the first heartbeat\n\
             review of {name}, round 1: started"
        )),
        "{wrote}"
    );
}

#[test]
fn watch_takes_over_a_reviewer_that_a_watcher_of_an_older_heelr_started_and_says_so() {
    let folder = tempfile::tempdir().unwrap();
    let older = crate::hc::fake::terminal(
        "t7",
        &[
            (SPACE_LABEL, "sp1"),
            (ROLE_LABEL, "security"),
            (crate::hc::REVIEW_LABEL, "work"),
        ],
    );
    let hc = FakeHc {
        own_address: Some("t9".to_string()),
        terminals: vec![older],
        ..reviewing(Vec::new())
    };
    let mut out = Vec::new();

    let _ = watch(
        &hc,
        folder.path(),
        None,
        Some("sp1"),
        || 5,
        &mut out,
        false,
        |_| false,
    );

    let labelled = hc.labelled.borrow();
    let keys: Vec<(&str, &str)> = labelled
        .iter()
        .map(|(address, key, _)| (address.as_str(), key.as_str()))
        .collect();
    assert_eq!(
        keys,
        [
            ("t9", crate::hc::BUILD_LABEL),
            ("t7", crate::hc::REVIEWER_LABEL),
            ("t7", ROLE_LABEL),
        ]
    );
    assert_eq!(hc.sent.borrow()[0].0, "t7");
    assert!(
        String::from_utf8(out).unwrap().contains(
            "gave the security reviewer in terminal t7, which a watcher of an older heelr started as `security`, the role `reviewer`"
        )
    );
}

#[test]
fn watch_makes_one_news_line_for_two_reviewers_of_a_round_that_end_their_turns_without_done() {
    let (state, repo, space) = crate::reviewer::fixture::reviewed();
    say_delivered(state.path(), repo.path());
    space
        .news()
        .append(&News {
            at: 4,
            kind: Kind::Reviewing,
            run: "fix-anchors".to_string(),
            address: "t2".to_string(),
            detail: None,
        })
        .unwrap();
    let name = crate::reviewer::fixture::name_of(&repo);
    let reviewer = |address: &str, which: &str| {
        let labels = [
            (SPACE_LABEL, "sp1"),
            (ROLE_LABEL, "reviewer"),
            (crate::hc::REVIEW_LABEL, name.as_str()),
            (crate::hc::REVIEWER_LABEL, which),
        ];
        terminal(address, &labels, None, 0)
    };
    let (security, adversary) = (reviewer("t7", "security"), reviewer("t8", "adversary"));
    let hc = FakeHc {
        // What `hc` lists while the watcher acts on the events.
        terminals: vec![security.clone(), adversary.clone()],
        ..reviewing(vec![
            Event::Created(security),
            Event::Created(adversary),
            status("t7", "working"),
            status("t8", "working"),
            status("t7", "done"),
            status("t8", "done"),
        ])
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

    let records = space.news().read::<News>().unwrap().records;
    let stopped: Vec<Option<String>> = records
        .into_iter()
        .filter(|news| news.kind == Kind::ReviewStopped)
        .map(|news| news.detail)
        .collect();
    assert_eq!(
        stopped,
        [Some(
            "the security reviewer in terminal t7 and the adversarial reviewer in terminal t8 of round 1 ended their turns without `heelr review done`"
                .to_string()
        )]
    );
}

/// What a watcher records of `events`, each a minute after the one before it.
fn kinds_a_minute_apart(root: &Path, hc: &FakeHc) -> Vec<(Kind, Option<String>)> {
    let clock = std::cell::Cell::new(0);
    let _ = watch(
        hc,
        root,
        None,
        Some("sp1"),
        || {
            clock.set(clock.get() + 60_000);
            clock.get()
        },
        &mut Vec::new(),
        false,
        |_| false,
    );
    let news = Space::new(root, "sp1").unwrap().news();
    let recorded = news.read::<News>().unwrap().records;
    recorded
        .into_iter()
        .map(|news| (news.kind, news.detail))
        .collect()
}

#[test]
fn watch_says_once_that_a_review_could_not_start_after_a_minute_of_trying() {
    let folder = tempfile::tempdir().unwrap();
    let repo = work();
    say_delivered(folder.path(), repo.path());
    let mut events = a_delivery_with_a_drover();
    events.extend([Event::Heartbeat, Event::Heartbeat, Event::Heartbeat]);
    let hc = reviewing(events);
    hc.refuse_start.set(true);

    let told = kinds_a_minute_apart(folder.path(), &hc);

    let kinds: Vec<Kind> = told.iter().map(|(kind, _)| *kind).collect();
    assert_eq!(kinds, [Kind::Reviewing, Kind::ReviewStopped]);
    let why = told[1].1.as_deref().unwrap();
    assert!(why.starts_with("its review couldn't start: "), "{why}");
}

#[test]
fn watch_says_a_review_starts_after_all_once_what_kept_it_is_over() {
    let folder = tempfile::tempdir().unwrap();
    let repo = work();
    say_delivered(folder.path(), repo.path());
    let mut events = a_delivery_with_a_drover();
    events.extend([Event::Heartbeat, Event::Heartbeat]);
    let stuck = reviewing(events);
    stuck.refuse_start.set(true);
    kinds_a_minute_apart(folder.path(), &stuck);
    let recovered = reviewing(vec![
        Event::Snapshot(vec![worker("t2", "fix-anchors", Some("done"), 1)]),
        Event::Heartbeat,
    ]);

    let told = kinds_a_minute_apart(folder.path(), &recovered);

    let kinds: Vec<Kind> = told.iter().map(|(kind, _)| *kind).collect();
    assert_eq!(
        kinds,
        [Kind::Reviewing, Kind::ReviewStopped, Kind::Reviewing]
    );
}

#[test]
fn watch_calls_a_run_ready_when_it_starts_and_the_delivery_gets_no_review_after_all() {
    let folder = tempfile::tempdir().unwrap();
    let repo = crate::git::fixture::repository();
    std::fs::write(repo.path().join(".heelr.json"), r#"{"review": false}"#).unwrap();
    crate::git::fixture::run(repo.path(), &["add", ".heelr.json"]);
    crate::git::fixture::run(repo.path(), &["commit", "--quiet", "--message", "settings"]);
    std::fs::write(repo.path().join("work.txt"), "alpha\n").unwrap();
    say_delivered(folder.path(), repo.path());
    let space = Space::new(folder.path(), "sp1").unwrap();
    let starts = News {
        address: "t2".to_string(),
        ..news(Kind::Reviewing, None)
    };
    space.news().append(&starts).unwrap();
    let hc = reviewing(vec![
        // The worker's terminal is gone, so no event of its own says that it's ready.
        Event::Snapshot(vec![drover("t1")]),
        Event::Heartbeat,
    ]);

    let kinds = kinds_recorded(folder.path(), &hc);

    assert_eq!(kinds, [Kind::Reviewing, Kind::Ready]);
}

#[test]
fn watch_reviews_a_fix_once_whose_terminal_ended_while_none_ran_however_many_hc_lists() {
    let kinds = [0, 1, 2].map(|listed| {
        let folder = tempfile::tempdir().unwrap();
        let repo = work();
        say_delivered(folder.path(), repo.path());
        let space = Space::new(folder.path(), "sp1").unwrap();
        let stopped = News {
            at: 4,
            ..news(Kind::ReviewStopped, None)
        };
        space.news().append(&stopped).unwrap();
        let ended = ["t2", "t5"].map(|address| {
            finished_terminal(worker(address, "fix-anchors", Some("done"), 1), Some(0))
        });
        let terminals = std::iter::once(drover("t1")).chain(ended.into_iter().take(listed));
        let hc = reviewing(vec![Event::Snapshot(terminals.collect()), Event::Heartbeat]);
        kinds_recorded(folder.path(), &hc)
    });

    assert_eq!(
        kinds,
        [(); 3].map(|()| vec![Kind::ReviewStopped, Kind::Reviewing])
    );
}
