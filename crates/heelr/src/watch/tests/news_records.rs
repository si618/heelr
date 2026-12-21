//! The news the watcher makes of a run, what it writes and sends, and how it follows a
//! space.

use super::*;

/// A worker in `t2` that was working on `fix-anchors` and ends its turn.
fn a_turn_that_ends() -> FakeHc {
    FakeHc {
        events: vec![
            Event::Snapshot(vec![
                drover("t1"),
                worker("t2", "fix-anchors", Some("working"), 0),
            ]),
            status("t2", "done"),
        ],
        ..FakeHc::default()
    }
}

#[test]
fn watch_calls_a_turn_that_ends_without_run_deliver_a_turn_ended() {
    let folder = tempfile::tempdir().unwrap();
    let hc = a_turn_that_ends();

    let kinds = kinds_recorded(folder.path(), &hc);

    assert_eq!(kinds, [Kind::TurnEnded]);
    assert_eq!(
        told(&hc, folder.path()),
        [(
            "t1".to_string(),
            "heelr news: run `fix-anchors` ended its turn in terminal t2 \
             without `heelr run deliver`"
                .to_string()
        )]
    );
}

#[test]
fn watch_calls_a_turn_that_ends_after_run_deliver_ready() {
    let folder = tempfile::tempdir().unwrap();
    say_ready(folder.path(), "fix-anchors", 5);

    let kinds = kinds_recorded(folder.path(), &a_turn_that_ends());

    assert_eq!(kinds, [Kind::Ready]);
}

#[test]
fn watch_takes_no_other_runs_word_that_a_run_is_ready() {
    let folder = tempfile::tempdir().unwrap();
    say_ready(folder.path(), "add-tests", 5);

    let kinds = kinds_recorded(folder.path(), &a_turn_that_ends());

    assert_eq!(kinds, [Kind::TurnEnded]);
}

#[test]
fn watch_takes_a_report_after_run_ready_as_more_work() {
    let folder = tempfile::tempdir().unwrap();
    say_ready(folder.path(), "fix-anchors", 5);
    let later = crate::run::Progress {
        run: "fix-anchors".to_string(),
        at: 6,
        text: "One more fix".to_string(),
        done: Some(90),
        ready: false,
        folder: None,
        tree: None,
    };
    let space = Space::new(folder.path(), "sp1").unwrap();
    space.progress().append(&later).unwrap();

    let kinds = kinds_recorded(folder.path(), &a_turn_that_ends());

    assert_eq!(kinds, [Kind::TurnEnded]);
}

#[test]
fn watch_takes_run_ready_from_before_the_worker_went_back_to_work_as_out_of_date() {
    let folder = tempfile::tempdir().unwrap();
    say_ready(folder.path(), "fix-anchors", 4);
    let hc = FakeHc {
        events: vec![
            Event::Snapshot(vec![
                drover("t1"),
                worker("t2", "fix-anchors", Some("working"), 0),
            ]),
            status("t2", "done"),
            status("t2", "working"),
            status("t2", "done"),
        ],
        ..FakeHc::default()
    };

    let kinds = kinds_recorded(folder.path(), &hc);

    assert_eq!(
        kinds,
        [Kind::Ready, Kind::WorkingAgain, Kind::TurnEnded],
        "the news at 5 that the worker is working again is later than the record at 4"
    );
}

#[test]
fn watch_records_every_piece_of_news_in_the_spaces_log() {
    let folder = tempfile::tempdir().unwrap();
    say_ready(folder.path(), "fix-anchors", 5);
    let hc = a_run_from_start_to_ready();

    let result = watch(
        &hc,
        folder.path(),
        None,
        None,
        || 5,
        &mut Vec::new(),
        false,
        |_| false,
    );
    let log = Space::new(folder.path(), "sp1").unwrap().news();
    let records = log.read::<News>().unwrap().records;

    assert!(
        matches!(&result, Err(Error::EventsEnded { space }) if space == "sp1"),
        "{result:?}"
    );
    assert_eq!(
        records,
        [
            news(Kind::NeedsYou, None),
            news(Kind::WorkingAgain, None),
            news(Kind::Ready, None),
        ]
    );
}

#[test]
fn watch_sends_the_drover_only_the_news_that_needs_judgement() {
    let folder = tempfile::tempdir().unwrap();
    say_ready(folder.path(), "fix-anchors", 5);
    let hc = a_run_from_start_to_ready();

    let _ = watch(
        &hc,
        folder.path(),
        None,
        None,
        || 5,
        &mut Vec::new(),
        false,
        |_| false,
    );

    assert_eq!(
        told(&hc, folder.path()),
        [
            (
                "t1".to_string(),
                "heelr news: run `fix-anchors` needs you in terminal t2".to_string()
            ),
            (
                "t1".to_string(),
                "heelr news: run `fix-anchors` is ready in terminal t2".to_string()
            ),
        ]
    );
}

#[test]
fn watch_writes_what_it_sees_to_its_terminal() {
    let folder = tempfile::tempdir().unwrap();
    say_ready(folder.path(), "fix-anchors", 5);
    let hc = a_run_from_start_to_ready();
    let mut out = Vec::new();

    let _ = watch(
        &hc,
        folder.path(),
        None,
        None,
        || 5,
        &mut out,
        false,
        |_| false,
    );

    assert_eq!(
        String::from_utf8(out).unwrap(),
        "watching space sp1\n\
         run `fix-anchors` needs you in terminal t2\n\
         run `fix-anchors` is working again in terminal t2\n\
         run `fix-anchors` is ready in terminal t2\n\
         no review of run `fix-anchors`: its delivery doesn't say where the work is\n"
    );
}

#[test]
fn watch_with_debug_writes_each_event_and_what_came_of_it() {
    let folder = tempfile::tempdir().unwrap();
    say_ready(folder.path(), "fix-anchors", 5);
    let hc = FakeHc {
        events: vec![
            Event::Snapshot(vec![worker("t2", "fix-anchors", Some("working"), 0)]),
            Event::Other,
            Event::Heartbeat,
            status("t2", "done"),
            Event::Created(drover("t1")),
        ],
        ..FakeHc::default()
    };
    let mut out = Vec::new();

    let _ = watch(
        &hc,
        folder.path(),
        None,
        Some("sp1"),
        || 5,
        &mut out,
        true,
        |_| false,
    );

    assert_eq!(
        without_ids(&String::from_utf8(out).unwrap()),
        "watching space sp1\n\
         event: line 1\n  \
           no news: nothing changed for a run\n\
         event: line 2\n  \
           no news: Heelr doesn't act on this\n\
         event: line 4\n\
         run `fix-anchors` is ready in terminal t2\n  \
           holding the nudge for a drover: the space has none\n\
         no review of run `fix-anchors`: its delivery doesn't say where the work is\n\
         event: line 5\n  \
           no news: nothing changed for a run\n  \
           sent to t1: heelr news waits: run `heelr news read`\n"
    );
}

#[test]
fn watch_always_says_when_it_cannot_read_a_line() {
    let folder = tempfile::tempdir().unwrap();
    let hc = FakeHc {
        events: vec![Event::Heartbeat, Event::Unreadable, Event::Other],
        ..FakeHc::default()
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

    assert_eq!(
        String::from_utf8(out).unwrap(),
        "watching space sp1\n\
         couldn't read a line from `hc events`: line 2\n"
    );
}

#[test]
fn watch_holds_the_news_until_a_drover_starts() {
    let folder = tempfile::tempdir().unwrap();
    say_ready(folder.path(), "fix-anchors", 5);
    let hc = FakeHc {
        events: vec![
            Event::Snapshot(vec![worker("t2", "fix-anchors", Some("working"), 0)]),
            status("t2", "done"),
            Event::Created(drover("t9")),
        ],
        ..FakeHc::default()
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

    assert_eq!(
        told(&hc, folder.path()),
        [(
            "t9".to_string(),
            "heelr news: run `fix-anchors` is ready in terminal t2".to_string()
        )]
    );
}

/// A space whose worker is ready while it has no drover, then gets a new drover in `t9`,
/// whose agent has just started, and then the events in `after`.
fn a_new_drover_then(after: Vec<Event>) -> FakeHc {
    let mut events = vec![
        Event::Snapshot(vec![worker("t2", "fix-anchors", Some("working"), 0)]),
        status("t2", "done"),
        Event::Created(new_drover("t9")),
    ];
    events.extend(after);
    FakeHc {
        events,
        ..FakeHc::default()
    }
}

#[test]
fn watch_holds_the_news_while_a_new_drover_waits_for_its_task() {
    let folder = tempfile::tempdir().unwrap();
    say_ready(folder.path(), "fix-anchors", 5);
    let hc = a_new_drover_then(Vec::new());
    let mut out = Vec::new();

    let _ = watch(
        &hc,
        folder.path(),
        None,
        Some("sp1"),
        || 5,
        &mut out,
        true,
        |_| false,
    );

    assert!(hc.sent.borrow().is_empty(), "{:?}", hc.sent);
    let out = String::from_utf8(out).unwrap();
    assert!(
        out.contains("holding the nudge for drover t9: it doesn't have its task yet\n"),
        "{out}"
    );
}

#[test]
fn watch_sends_the_held_news_once_a_new_drover_has_its_task() {
    let folder = tempfile::tempdir().unwrap();
    say_ready(folder.path(), "fix-anchors", 5);
    let hc = a_new_drover_then(vec![status("t9", "working")]);
    let mut out = Vec::new();

    let _ = watch(
        &hc,
        folder.path(),
        None,
        Some("sp1"),
        || 5,
        &mut out,
        true,
        |_| false,
    );

    assert_eq!(
        told(&hc, folder.path()),
        [(
            "t9".to_string(),
            "heelr news: run `fix-anchors` is ready in terminal t2".to_string()
        )]
    );
    // The fourth event is the drover's `working`. Fails if the news went out when its
    // terminal appeared, before its task.
    let out = String::from_utf8(out).unwrap();
    let (before, after) = out.split_once("event: line 4\n").unwrap();
    assert!(!before.contains("sent to t9:"), "{out}");
    assert!(after.contains("sent to t9:"), "{out}");
}

#[test]
fn watch_says_once_without_debug_that_it_holds_the_news_for_a_drover() {
    let folder = tempfile::tempdir().unwrap();
    say_ready(folder.path(), "fix-anchors", 5);
    let hc = a_new_drover_then(vec![status("t9", "idle")]);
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

    let out = String::from_utf8(out).unwrap();
    let said = out.matches("holding the nudge for drover t9 until it has its task\n");
    assert_eq!(said.count(), 1, "{out}");
}

#[test]
fn watch_does_not_repeat_the_news_a_watcher_before_it_recorded() {
    let folder = tempfile::tempdir().unwrap();
    let log = Space::new(folder.path(), "sp1").unwrap().news();
    log.append(&news(Kind::Ready, None)).unwrap();
    let hc = FakeHc {
        events: vec![Event::Snapshot(vec![
            drover("t1"),
            worker("t2", "fix-anchors", Some("done"), 1),
        ])],
        ..FakeHc::default()
    };

    let _ = watch(
        &hc,
        folder.path(),
        None,
        Some("sp1"),
        || 9,
        &mut Vec::new(),
        false,
        |_| false,
    );

    assert_eq!(log.read::<News>().unwrap().records.len(), 1);
    assert!(hc.sent.borrow().is_empty());
}

/// A space whose core restarts while a worker is busy: the first stream ends, and the
/// next one opens with a snapshot in which the worker is done.
fn a_core_that_restarts() -> FakeHc {
    let hc = FakeHc {
        events: vec![Event::Snapshot(vec![
            drover("t1"),
            worker("t2", "fix-anchors", Some("working"), 0),
        ])],
        ..FakeHc::default()
    };
    hc.later_events
        .borrow_mut()
        .push_back(vec![Event::Snapshot(vec![
            drover("t1"),
            worker("t2", "fix-anchors", Some("done"), 1),
        ])]);
    hc
}

#[test]
fn watch_follows_the_space_again_when_hc_events_stops() {
    let folder = tempfile::tempdir().unwrap();
    say_ready(folder.path(), "fix-anchors", 5);
    let hc = a_core_that_restarts();
    let mut out = Vec::new();
    let mut asked = Vec::new();

    let result = watch(
        &hc,
        folder.path(),
        None,
        Some("sp1"),
        || 5,
        &mut out,
        false,
        |attempt| {
            asked.push(attempt);
            asked.len() < 2
        },
    );

    let log = Space::new(folder.path(), "sp1").unwrap().news();
    assert_eq!(
        log.read::<News>().unwrap().records,
        [news(Kind::Ready, None)]
    );
    assert_eq!(hc.followed.get(), 2);
    assert_eq!(
        asked,
        [1, 1],
        "a stream that said something starts the count again"
    );
    assert_eq!(
        String::from_utf8(out).unwrap(),
        "watching space sp1\n\
         `hc events` stopped for space sp1: following it again\n\
         run `fix-anchors` is ready in terminal t2\n\
         no review of run `fix-anchors`: its delivery doesn't say where the work is\n"
    );
    assert!(
        matches!(result, Err(Error::EventsEnded { .. })),
        "{result:?}"
    );
}

#[test]
fn watch_counts_the_streams_in_a_row_that_said_nothing() {
    let folder = tempfile::tempdir().unwrap();
    let hc = FakeHc::default();
    let mut asked = Vec::new();

    let _ = watch(
        &hc,
        folder.path(),
        None,
        Some("sp1"),
        || 5,
        &mut Vec::new(),
        false,
        |attempt| {
            asked.push(attempt);
            asked.len() < 3
        },
    );

    assert_eq!(asked, [1, 2, 3]);
    assert_eq!(hc.followed.get(), 3);
}

#[test]
fn watch_settles_a_cleared_status_on_the_second_heartbeat() {
    let folder = tempfile::tempdir().unwrap();
    let hc = FakeHc {
        events: vec![
            Event::Snapshot(vec![worker("t2", "fix-anchors", Some("working"), 0)]),
            Event::Status {
                address: "t2".to_string(),
                status: None,
            },
            Event::Heartbeat,
            Event::Heartbeat,
        ],
        ..FakeHc::default()
    };
    let mut out = Vec::new();

    let _ = watch(
        &hc,
        folder.path(),
        None,
        Some("sp1"),
        || 5,
        &mut out,
        true,
        |_| false,
    );

    let out = String::from_utf8(out).unwrap();
    assert!(
        out.ends_with(
            "event: line 2\n  no news: nothing changed for a run\n\
             run `fix-anchors` failed in terminal t2: its agent stopped reporting\n  \
               holding the nudge for a drover: the space has none\n"
        ),
        "{out}"
    );
}

#[test]
fn watch_names_the_space_by_its_name_and_its_id_in_its_first_line() {
    let folder = tempfile::tempdir().unwrap();
    let hc = FakeHc {
        terminals: vec![terminal(
            "t9",
            &[(SPACE_LABEL, "sp1"), (crate::hc::WHERE_LABEL, "Heelr / 1")],
            None,
            0,
        )],
        ..FakeHc::default()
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

    let out = String::from_utf8(out).unwrap();
    assert_eq!(
        out.lines().next(),
        Some("watching space Heelr (sp1)"),
        "{out}"
    );
}

#[test]
fn watch_refuses_to_start_beside_another_watcher() {
    let folder = tempfile::tempdir().unwrap();
    let mut hc = a_run_from_start_to_ready();
    hc.terminals.push(terminal(
        "t7",
        &[(SPACE_LABEL, "sp1"), (ROLE_LABEL, Role::Watch.as_str())],
        None,
        0,
    ));

    let result = watch(
        &hc,
        folder.path(),
        None,
        None,
        || 5,
        &mut Vec::new(),
        false,
        |_| false,
    );

    assert!(
        matches!(&result, Err(Error::WatcherExists { space, address }) if space == "sp1" && address == "t7"),
        "{result:?}"
    );
    assert!(hc.sent.borrow().is_empty());
}

#[test]
fn watch_refuses_to_start_beside_a_watcher_that_has_no_tab() {
    let folder = tempfile::tempdir().unwrap();
    let mut hc = a_run_from_start_to_ready();
    hc.terminals.push(terminal(
        "t7",
        &[(WATCHED_LABEL, "sp1"), (ROLE_LABEL, Role::Watch.as_str())],
        None,
        0,
    ));

    let result = watch(
        &hc,
        folder.path(),
        None,
        None,
        || 5,
        &mut Vec::new(),
        false,
        |_| false,
    );

    assert!(
        matches!(&result, Err(Error::WatcherExists { address, .. }) if address == "t7"),
        "{result:?}"
    );
}

/// The watcher in `t8` of [`a_run_from_start_to_ready`], started at `own`, beside one in `t7`
/// started at `other`, and how the one in `t8` ended.
fn beside_a_watcher_started_at(own: u64, other: u64) -> Result<Infallible, Error> {
    let folder = tempfile::tempdir().unwrap();
    let mut hc = a_run_from_start_to_ready();
    hc.terminals[0].created_ms = Some(own);
    hc.terminals.push(Detail {
        created_ms: Some(other),
        ..terminal(
            "t7",
            &[(WATCHED_LABEL, "sp1"), (ROLE_LABEL, Role::Watch.as_str())],
            None,
            0,
        )
    });

    watch(
        &hc,
        folder.path(),
        None,
        None,
        || 5,
        &mut Vec::new(),
        false,
        |_| false,
    )
}

#[test]
fn watch_stays_beside_a_watcher_hc_started_after_it() {
    let result = beside_a_watcher_started_at(100, 200);

    assert!(
        matches!(&result, Err(Error::EventsEnded { .. })),
        "{result:?}"
    );
}

#[test]
fn watch_ends_beside_a_watcher_hc_started_before_it() {
    let result = beside_a_watcher_started_at(200, 100);

    assert!(
        matches!(&result, Err(Error::WatcherExists { address, .. }) if address == "t7"),
        "{result:?}"
    );
}

#[test]
fn watch_started_in_the_same_millisecond_as_another_goes_by_address() {
    let result = beside_a_watcher_started_at(100, 100);

    // `t7` comes before `t8`.
    assert!(
        matches!(&result, Err(Error::WatcherExists { address, .. }) if address == "t7"),
        "{result:?}"
    );
}

#[test]
fn watch_starts_beside_a_watcher_whose_program_has_ended() {
    let folder = tempfile::tempdir().unwrap();
    let mut hc = a_run_from_start_to_ready();
    hc.terminals.push(finished_terminal(
        terminal(
            "t7",
            &[(SPACE_LABEL, "sp1"), (ROLE_LABEL, Role::Watch.as_str())],
            None,
            0,
        ),
        Some(0),
    ));

    let result = watch(
        &hc,
        folder.path(),
        None,
        None,
        || 5,
        &mut Vec::new(),
        false,
        |_| false,
    );

    assert!(
        !matches!(&result, Err(Error::WatcherExists { .. })),
        "{result:?}"
    );
    assert!(!hc.sent.borrow().is_empty());
}

/// What a watcher of space `sp1` writes, and how it ends, when it follows `events` beside
/// the terminals `hc` lists.
fn ending(events: Vec<Event>, terminals: Vec<Detail>) -> (String, Result<Infallible, Error>) {
    let folder = tempfile::tempdir().unwrap();
    let hc = FakeHc {
        own_address: Some("t8".to_string()),
        events,
        terminals,
        ..FakeHc::default()
    };
    let mut out = Vec::new();

    let result = watch(
        &hc,
        folder.path(),
        None,
        Some("sp1"),
        || 5,
        &mut out,
        false,
        |_| false,
    );

    (String::from_utf8(out).unwrap(), result)
}

const CLOSED: &str = "space sp1 has closed: no terminal carries its label, so its watcher ended";

#[test]
fn watch_ends_once_its_space_has_no_terminal_at_two_heartbeats_in_a_row() {
    let events = vec![
        Event::Snapshot(vec![shell("t9")]),
        removed("t9"),
        Event::Heartbeat,
        Event::Heartbeat,
        // The watcher has ended, so this isn't read.
        Event::Unreadable,
    ];
    // The watcher's own terminal, and a terminal that finished, keep no space open.
    let own = terminal(
        "t8",
        &[(WATCHED_LABEL, "sp1"), (ROLE_LABEL, Role::Watch.as_str())],
        None,
        0,
    );
    let done = finished_terminal(shell("t9"), Some(0));

    let (out, result) = ending(events, vec![own, done]);

    assert!(
        matches!(&result, Err(Error::SpaceClosed { space }) if space == "sp1"),
        "{result:?}"
    );
    assert_eq!(out, format!("watching space sp1\n{CLOSED}\n"));
}

#[test]
fn watch_in_a_tab_of_its_space_does_not_keep_the_space_open() {
    // The app gave the watcher a tab, so it carries `herdr.space`, and the events list it.
    let own = terminal(
        "t8",
        &[(SPACE_LABEL, "sp1"), (ROLE_LABEL, Role::Watch.as_str())],
        None,
        0,
    );
    let events = vec![
        Event::Snapshot(vec![own.clone(), shell("t9")]),
        removed("t9"),
        Event::Heartbeat,
        Event::Heartbeat,
    ];

    let (out, result) = ending(events, vec![own]);

    assert!(
        matches!(&result, Err(Error::SpaceClosed { space }) if space == "sp1"),
        "{result:?}"
    );
    assert_eq!(out, format!("watching space sp1\n{CLOSED}\n"));
}

#[test]
fn watch_carries_on_after_one_heartbeat_with_no_terminal() {
    let events = vec![
        Event::Snapshot(vec![]),
        Event::Heartbeat,
        Event::Created(shell("t9")),
        Event::Heartbeat,
        removed("t9"),
        Event::Heartbeat,
    ];

    let (out, result) = ending(events, vec![]);

    assert!(
        matches!(&result, Err(Error::EventsEnded { .. })),
        "{result:?}"
    );
    assert_eq!(out, "watching space sp1\n");
}

#[test]
fn watch_carries_on_while_hc_lists_a_live_terminal_in_its_space() {
    let events = vec![Event::Snapshot(vec![]); 1]
        .into_iter()
        .chain(std::iter::repeat_n(Event::Heartbeat, 5))
        .collect();

    let (out, result) = ending(events, vec![shell("t9")]);

    assert!(
        matches!(&result, Err(Error::EventsEnded { .. })),
        "{result:?}"
    );
    assert_eq!(out, "watching space sp1\n");
}

#[test]
fn watch_does_not_count_a_watcher_in_another_space() {
    let folder = tempfile::tempdir().unwrap();
    let mut hc = a_run_from_start_to_ready();
    hc.terminals.push(terminal(
        "t7",
        &[(SPACE_LABEL, "sp2"), (ROLE_LABEL, Role::Watch.as_str())],
        None,
        0,
    ));

    let result = watch(
        &hc,
        folder.path(),
        None,
        None,
        || 5,
        &mut Vec::new(),
        false,
        |_| false,
    );

    assert!(
        matches!(result, Err(Error::EventsEnded { .. })),
        "{result:?}"
    );
}

#[test]
fn watch_keeps_going_and_says_so_when_the_progress_log_cannot_be_read() {
    let folder = tempfile::tempdir().unwrap();
    let space = Space::new(folder.path(), "sp1").unwrap();
    std::fs::create_dir_all(space.progress().path()).unwrap();
    let hc = a_turn_that_ends();
    let mut out = Vec::new();

    let result = watch(
        &hc,
        folder.path(),
        None,
        Some("sp1"),
        || 5,
        &mut out,
        false,
        |_| false,
    );

    let out = String::from_utf8(out).unwrap();
    let kinds: Vec<_> = space.news().read::<News>().unwrap().records;
    assert!(
        matches!(result, Err(Error::EventsEnded { .. })),
        "{result:?}"
    );
    assert!(
        out.contains("couldn't read what the runs reported: "),
        "{out}"
    );
    assert_eq!(kinds, [news(Kind::TurnEnded, None)]);
}

#[test]
fn watch_calls_a_worker_ready_that_ran_run_ready_and_ended_while_nothing_watched() {
    let folder = tempfile::tempdir().unwrap();
    say_ready(folder.path(), "fix-anchors", 4);
    let ended = finished_terminal(worker("t2", "fix-anchors", None, 1), Some(0));
    let hc = FakeHc {
        events: vec![Event::Snapshot(vec![ended])],
        ..FakeHc::default()
    };

    let kinds = kinds_recorded(folder.path(), &hc);

    assert_eq!(kinds, [Kind::Ready]);
}

#[test]
fn unwritten_keeps_news_a_log_refuses_and_writes_it_first_once_the_log_takes_it() {
    let state = tempfile::tempdir().unwrap();
    let space = Space::new(state.path(), "sp1").unwrap();
    let log = space.news();
    // A folder where the log's file goes, so the log can't be opened.
    std::fs::create_dir_all(log.path()).unwrap();
    let (first, second) = (news(Kind::Ready, None), news(Kind::Failed, Some("exited")));
    let mut out = Vec::new();
    let mut unwritten = Unwritten::default();

    unwritten.write(&log, Some(&first), &mut journal(&mut out));
    unwritten.write(&log, None, &mut journal(&mut out));
    unwritten.write(&log, Some(&second), &mut journal(&mut out));
    let kept = unwritten.news.len();
    std::fs::remove_dir(log.path()).unwrap();
    unwritten.write(&log, None, &mut journal(&mut out));

    assert_eq!(kept, 2);
    assert_eq!(log.read::<News>().unwrap().records, [first, second]);
    assert!(unwritten.news.is_empty());
    let said = String::from_utf8(out).unwrap();
    assert_eq!(
        said.matches("couldn't write the news, which waits to be written")
            .count(),
        1,
        "{said}"
    );
}

#[test]
fn unwritten_says_whether_it_wrote_news_that_needs_the_drovers_judgement() {
    let state = tempfile::tempdir().unwrap();
    let log = Space::new(state.path(), "sp1").unwrap().news();
    let mut unwritten = Unwritten::default();
    let mut out = Vec::new();

    let judged = [
        unwritten.write(
            &log,
            Some(&news(Kind::WorkingAgain, None)),
            &mut journal(&mut out),
        ),
        unwritten.write(&log, Some(&news(Kind::Ready, None)), &mut journal(&mut out)),
        unwritten.write(&log, None, &mut journal(&mut out)),
    ];

    assert_eq!(judged, [false, true, false]);
}

/// Unix alone: Windows has no read-only mode that a test can set on a file and then lift.
#[cfg(unix)]
#[test]
fn watch_nudges_the_drover_for_news_once_a_log_that_refused_it_takes_it() {
    use std::os::unix::fs::PermissionsExt;
    let folder = tempfile::tempdir().unwrap();
    say_ready(folder.path(), "fix-anchors", 4);
    let log = Space::new(folder.path(), "sp1").unwrap().news();
    std::fs::write(log.path(), "").unwrap();
    let mode = |bits| std::fs::set_permissions(log.path(), std::fs::Permissions::from_mode(bits));
    // The log reads, and refuses the ready news, as a full disk would.
    mode(0o444).unwrap();
    let hc = FakeHc {
        events: vec![
            Event::Snapshot(vec![
                drover("t1"),
                worker("t2", "fix-anchors", Some("working"), 0),
            ]),
            status("t2", "done"),
            Event::Other,
        ],
        ..FakeHc::default()
    };
    let reads = std::cell::Cell::new(0);
    let mut out = Vec::new();

    let _ = watch(
        &hc,
        folder.path(),
        None,
        Some("sp1"),
        || {
            // The fourth read is the last event's: the log takes the news from there, and no
            // heartbeat comes after it to try the nudge again.
            if reads.replace(reads.get() + 1) == 3 {
                mode(0o644).unwrap();
            }
            5
        },
        &mut out,
        false,
        |_| false,
    );

    let out = String::from_utf8(out).unwrap();
    assert!(out.contains("couldn't write the news"), "{out}");
    assert_eq!(
        *hc.sent.borrow(),
        [("t1".to_string(), NUDGE.to_string())],
        "{out}"
    );
}

#[test]
fn watch_writes_the_news_that_waits_before_it_ends() {
    let (plain, refused) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    say_ready(plain.path(), "fix-anchors", 5);
    say_ready(refused.path(), "fix-anchors", 5);
    let expected = kinds_recorded(plain.path(), &a_run_from_start_to_ready());
    let log = Space::new(refused.path(), "sp1").unwrap().news();
    let blocked = std::cell::Cell::new(false);

    let result = watch(
        &a_run_from_start_to_ready(),
        refused.path(),
        None,
        None,
        // The watcher has read the log by its first event. A folder in the log's place
        // then refuses every write.
        || {
            if !blocked.replace(true) {
                std::fs::create_dir_all(log.path()).unwrap();
            }
            5
        },
        &mut Vec::new(),
        false,
        |_| {
            std::fs::remove_dir(log.path()).unwrap();
            false
        },
    );

    assert!(
        matches!(&result, Err(Error::EventsEnded { .. })),
        "{result:?}"
    );
    let kinds: Vec<Kind> = log
        .read::<News>()
        .unwrap()
        .records
        .into_iter()
        .map(|news| news.kind)
        .collect();
    assert!(!expected.is_empty());
    assert_eq!(kinds, expected);
}

/// A worker in `t2` that delivers `fix-anchors`, ends its turn, then takes one more turn.
fn a_turn_after_ready() -> FakeHc {
    FakeHc {
        events: vec![
            Event::Snapshot(vec![
                drover("t1"),
                worker("t2", "fix-anchors", Some("working"), 0),
            ]),
            status("t2", "done"),
            status("t2", "working"),
            status("t2", "done"),
        ],
        ..FakeHc::default()
    }
}

/// Records that `heelr run deliver` ran for `fix-anchors` in `work` at `at`, with the tree
/// of the work then.
fn deliver_in(root: &Path, work: &Path, at: u64) {
    let space = Space::new(root, "sp1").unwrap();
    let record = crate::run::Progress {
        run: "fix-anchors".to_string(),
        at,
        text: "ready".to_string(),
        done: Some(100),
        ready: true,
        folder: Some(work.to_path_buf()),
        tree: crate::run::work_tree(&space, work),
    };
    space.progress().append(&record).unwrap();
}

#[test]
fn watch_keeps_a_run_ready_when_a_turn_after_run_deliver_changes_no_file() {
    let folder = tempfile::tempdir().unwrap();
    let work = crate::git::fixture::repository();
    deliver_in(folder.path(), work.path(), 4);
    let hc = a_turn_after_ready();

    let kinds = kinds_recorded(folder.path(), &hc);

    assert_eq!(kinds, [Kind::Reviewing, Kind::Ready]);
    let sent = hc.sent.borrow();
    assert!(
        sent.iter()
            .all(|(_, text)| !text.contains("ended its turn")),
        "{sent:?}"
    );
}

#[test]
fn watch_says_a_turn_after_run_deliver_that_changed_the_work_ended_its_turn() {
    let folder = tempfile::tempdir().unwrap();
    let work = crate::git::fixture::repository();
    deliver_in(folder.path(), work.path(), 4);
    std::fs::write(work.path().join("kept.txt"), "changed\n").unwrap();
    let hc = a_turn_after_ready();

    let kinds = kinds_recorded(folder.path(), &hc);

    let log = Space::new(folder.path(), "sp1").unwrap().news();
    let records = log.read::<News>().unwrap().records;
    let last = records.last().unwrap();
    assert_eq!(
        kinds,
        [Kind::Reviewing, Kind::WorkingAgain, Kind::TurnEnded],
        "the review of the changed work is still going"
    );
    assert_eq!(
        last.detail.as_deref(),
        Some("its work changed since it was delivered")
    );
}

/// Records that the worker on `fix-anchors` ran `heelr run status` at `at`.
fn report_status(root: &Path, at: u64) {
    let record = crate::run::Progress {
        run: "fix-anchors".to_string(),
        at,
        text: "Delivered: checks pass".to_string(),
        done: Some(100),
        ready: false,
        folder: None,
        tree: None,
    };
    Space::new(root, "sp1")
        .unwrap()
        .progress()
        .append(&record)
        .unwrap();
}

/// A worker in `t2` that reports progress on `fix-anchors`, ends its turn, then takes
/// `after`.
fn a_reported_turn_then(after: Vec<Event>) -> FakeHc {
    let mut events = vec![
        Event::Snapshot(vec![
            drover("t1"),
            worker("t2", "fix-anchors", Some("working"), 0),
        ]),
        relabelled("t2", "fix-anchors", &[(PROGRESS_LABEL, "4")]),
        status("t2", "done"),
    ];
    events.extend(after);
    FakeHc {
        events,
        ..FakeHc::default()
    }
}

#[test]
fn watch_reviews_a_delivery_that_a_status_follows_when_the_work_is_unchanged() {
    let folder = tempfile::tempdir().unwrap();
    let work = crate::git::fixture::repository();
    std::fs::write(work.path().join("work.txt"), "alpha\n").unwrap();
    deliver_in(folder.path(), work.path(), 3);
    report_status(folder.path(), 4);
    let hc = a_reported_turn_then(Vec::new());

    let kinds = kinds_recorded(folder.path(), &hc);

    let space = Space::new(folder.path(), "sp1").unwrap();
    let name = crate::reviewer::fixture::name_of(&work);
    let rounds = space.review(&name).read::<crate::review::Round>().unwrap();
    assert_eq!(rounds.records.len(), 1, "the review opened no round");
    assert_eq!(kinds, [Kind::Reviewing]);
}

#[test]
fn watch_keeps_ready_a_delivery_that_a_status_follows_after_a_turn_that_changes_no_file() {
    let folder = tempfile::tempdir().unwrap();
    let work = crate::git::fixture::repository();
    std::fs::write(work.path().join("work.txt"), "alpha\n").unwrap();
    deliver_in(folder.path(), work.path(), 3);
    report_status(folder.path(), 4);
    let hc = a_reported_turn_then(vec![status("t2", "working"), status("t2", "done")]);

    let kinds = kinds_recorded(folder.path(), &hc);

    assert_eq!(kinds, [Kind::Reviewing]);
}

#[test]
fn watch_says_a_delivery_that_a_status_follows_ended_its_turn_when_the_work_changed() {
    let folder = tempfile::tempdir().unwrap();
    let work = crate::git::fixture::repository();
    deliver_in(folder.path(), work.path(), 3);
    report_status(folder.path(), 4);
    std::fs::write(work.path().join("kept.txt"), "changed\n").unwrap();
    let hc = a_reported_turn_then(Vec::new());

    let kinds = kinds_recorded(folder.path(), &hc);

    assert_eq!(kinds, [Kind::TurnEnded]);
}

#[test]
fn watch_says_a_status_after_changes_were_requested_ended_its_turn() {
    let folder = tempfile::tempdir().unwrap();
    let work = crate::git::fixture::repository();
    deliver_in(folder.path(), work.path(), 2);
    let asked = News {
        at: 3,
        ..news(Kind::ChangesRequested, None)
    };
    Space::new(folder.path(), "sp1")
        .unwrap()
        .news()
        .append(&asked)
        .unwrap();
    report_status(folder.path(), 4);
    let hc = a_reported_turn_then(Vec::new());

    let kinds = kinds_recorded(folder.path(), &hc);

    assert_eq!(
        kinds,
        [Kind::ChangesRequested, Kind::WorkingAgain, Kind::TurnEnded]
    );
}

/// A watcher of space `sp1`, under `root`, that sees its drover in `t1` and nothing else,
/// and what it wrote.
fn sees_its_drover(root: &Path) -> (FakeHc, String) {
    let hc = FakeHc {
        own_address: Some("t8".to_string()),
        events: vec![Event::Snapshot(vec![drover("t1")])],
        ..FakeHc::default()
    };
    let mut out = Vec::new();
    let _ = watch(
        &hc,
        root,
        None,
        Some("sp1"),
        || 50,
        &mut out,
        false,
        |_| false,
    );
    (hc, String::from_utf8(out).unwrap())
}

#[test]
fn watch_sends_once_the_news_an_earlier_watcher_made_that_the_drover_did_not_take() {
    let folder = tempfile::tempdir().unwrap();
    let space = Space::new(folder.path(), "sp1").unwrap();
    // The earlier watcher started at 1, before it made the news.
    taken::not_taken(&space, &[], 1).unwrap();
    let made = news(Kind::Ready, None);
    space.news().append(&made).unwrap();

    let (first, wrote) = sees_its_drover(folder.path());
    let (second, _) = sees_its_drover(folder.path());

    assert_eq!(
        *first.sent.borrow(),
        [("t1".to_string(), NUDGE.to_string())]
    );
    // The first watcher's nudge is unanswered, so the second sends none.
    assert!(second.sent.borrow().is_empty(), "{:?}", second.sent);
    assert_eq!(
        told(&first, folder.path())[0].1,
        without_ids(&made.to_message())
    );
    assert_eq!(
        wrote,
        "watching space sp1\n\
         1 of the news an earlier watcher made waits for the drover, which hasn't taken it\n"
    );
}

#[test]
fn watch_says_when_the_last_watcher_wrote_its_last_line() {
    let folder = tempfile::tempdir().unwrap();
    let space = Space::new(folder.path(), "sp1").unwrap();
    space
        .watch_log()
        .append(&Logged {
            at: 20,
            text: "watching space sp1".to_string(),
        })
        .unwrap();

    let (_, wrote) = sees_its_drover(folder.path());

    assert_eq!(
        wrote.lines().nth(1),
        Some(
            "the last watcher wrote its last line at 1970-01-01 00:00 UTC, 0 seconds before this one started"
        )
    );
}

#[test]
fn watch_says_nothing_of_a_last_watcher_in_a_space_that_never_had_one() {
    let folder = tempfile::tempdir().unwrap();

    let (_, wrote) = sees_its_drover(folder.path());

    assert_eq!(wrote, "watching space sp1\n");
}

#[test]
fn gap_reads_in_seconds_then_minutes_then_hours() {
    let gaps = [119_999, 120_000, 7_199_999, 7_200_000].map(gap);

    assert_eq!(gaps, ["119 seconds", "2 minutes", "119 minutes", "2 hours"]);
}

/// Whether the space's `watcher-heartbeat` was written since it was last taken, taking it
/// so the next write shows.
fn taken(folder: &Space) -> bool {
    std::fs::remove_file(folder.watcher_heartbeat()).is_ok()
}

#[test]
fn watch_records_that_it_works_at_an_event_that_makes_no_call() {
    let state = tempfile::tempdir().unwrap();
    let folder = Space::new(state.path(), "sp1").unwrap();
    let hc = FakeHc {
        events: vec![Event::Other, Event::Other, Event::Other],
        ..FakeHc::default()
    };
    // Whether the record was written before each reading of the clock.
    let seen = std::cell::RefCell::new(Vec::new());

    let _ = watch(
        &hc,
        state.path(),
        None,
        Some("sp1"),
        || {
            seen.borrow_mut().push(taken(&folder));
            50
        },
        &mut Vec::new(),
        false,
        |_| false,
    );

    // Nothing before the start. The first event follows the call to `hc events`, and the
    // two after it follow an event that cleaned nothing up and called nothing.
    assert_eq!(*seen.borrow(), [false, true, true, true]);
}

#[test]
fn watch_records_that_it_works_after_a_follow_that_failed() {
    let state = tempfile::tempdir().unwrap();
    let folder = Space::new(state.path(), "sp1").unwrap();
    let hc = FakeHc::default();
    hc.refuse_events.set(true);
    let seen = std::cell::RefCell::new(Vec::new());

    let _ = watch(
        &hc,
        state.path(),
        None,
        Some("sp1"),
        || 50,
        &mut Vec::new(),
        false,
        |_| {
            seen.borrow_mut().push(taken(&folder));
            false
        },
    );

    assert_eq!(*seen.borrow(), [true]);
}

#[test]
fn watch_writes_the_drovers_end_and_sends_it_to_the_next_drover() {
    let folder = tempfile::tempdir().unwrap();
    let hc = FakeHc {
        events: vec![
            Event::Snapshot(vec![
                drover("t1"),
                worker("t2", "fix-anchors", Some("working"), 0),
            ]),
            finished("t1", Some(0)),
            Event::Created(drover("t9")),
        ],
        ..FakeHc::default()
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

    let written = String::from_utf8(out).unwrap();
    assert!(
        written.contains("\nthe drover in terminal t1 ended: exited with code 0\n"),
        "{written}"
    );
    let logged = Space::new(folder.path(), "sp1")
        .unwrap()
        .news()
        .read::<News>()
        .unwrap()
        .records;
    assert_eq!(
        logged,
        [News::drover_ended(
            5,
            "t1",
            "exited with code 0".to_string()
        )]
    );
    assert_eq!(
        told(&hc, folder.path()),
        [(
            "t9".to_string(),
            "heelr news: the drover in terminal t1 ended: exited with code 0".to_string()
        )]
    );
}
