//! `heelr run start`: the worker it starts, the brief it copies, and what it refuses.

use std::assert_matches;

use super::*;
use crate::error::error_of;

#[test]
fn start_launches_the_worker_template_with_the_run_labels() {
    let folder = tempfile::tempdir().unwrap();
    let brief = brief_file(folder.path());
    let hc = drover();

    start(
        &hc,
        folder.path(),
        None,
        "fix-anchors",
        Brief::File(&brief),
        None,
        1,
        None,
    )
    .unwrap();

    let launched = hc.launched.borrow();
    assert_eq!(launched.len(), 1);
    assert_eq!(launched[0].template, "heelr-worker");
    assert_eq!(launched[0].parent, Parent::Outliving);
    assert_eq!(
        launched[0].labels,
        [
            ("herdr.space".to_string(), "sp1".to_string()),
            ("heelr.role".to_string(), "worker".to_string()),
            ("heelr.run".to_string(), "fix-anchors".to_string()),
            ("heelr.agent".to_string(), "claude-code".to_string()),
        ]
    );
}

#[test]
fn start_copies_the_brief_and_points_the_task_at_the_copy() {
    let folder = tempfile::tempdir().unwrap();
    let brief = brief_file(folder.path());
    let hc = drover();

    let started = start(
        &hc,
        folder.path(),
        None,
        "fix-anchors",
        Brief::File(&brief),
        None,
        1,
        None,
    )
    .unwrap();

    let copy = Space::new(folder.path(), "sp1")
        .unwrap()
        .brief("fix-anchors");
    assert_eq!(started.brief, copy);
    assert_eq!(fs::read_to_string(&copy).unwrap(), "Move the anchors.\n");
    let task = &hc.launched.borrow()[0].task;
    assert_eq!(
        *task,
        format!(
            "Your run is `fix-anchors`. Read your brief at {} before you start.",
            copy.display()
        )
    );
}

#[test]
fn start_records_a_fresh_start_in_the_progress_log() {
    let folder = tempfile::tempdir().unwrap();
    let brief = brief_file(folder.path());
    let space = Space::new(folder.path(), "sp1").unwrap();
    space
        .progress()
        .append(&Progress {
            run: "fix-anchors".to_string(),
            at: 1,
            text: "finished last time".to_string(),
            done: Some(100),
            ready: false,
            starts: false,
            folder: None,
            tree: None,
            began: None,
        })
        .unwrap();

    start(
        &drover(),
        folder.path(),
        None,
        "fix-anchors",
        Brief::File(&brief),
        None,
        2,
        None,
    )
    .unwrap();
    let latest = latest_progress(&space).unwrap();

    assert_eq!(
        latest["fix-anchors"],
        Progress {
            run: "fix-anchors".to_string(),
            at: 2,
            text: "started".to_string(),
            done: None,
            ready: false,
            starts: true,
            folder: None,
            tree: None,
            began: None,
        }
    );
}

#[test]
fn start_records_the_start_before_the_worker_can_report() {
    let folder = tempfile::tempdir().unwrap();
    let brief = brief_file(folder.path());
    let space = Space::new(folder.path(), "sp1").unwrap();
    let hc = drover();
    hc.refuse_start.set(true);

    let result = start(
        &hc,
        folder.path(),
        None,
        "fix-anchors",
        Brief::File(&brief),
        None,
        2,
        None,
    );

    // `hc` comes back once the worker has its task, so a record written after that
    // could follow the worker's first report. One that's there when `hc` fails was
    // written before the worker started.
    let records = space.progress().read::<Progress>().unwrap().records;
    assert_matches!(error_of(&result), Some(Error::HcFailed { .. }));
    assert_eq!(records[0].text, "started");
}

#[test]
fn start_records_that_a_run_whose_worker_did_not_start_did_not_start() {
    let folder = tempfile::tempdir().unwrap();
    let brief = brief_file(folder.path());
    let space = Space::new(folder.path(), "sp1").unwrap();
    let hc = drover();
    hc.refuse_start.set(true);

    let result = start(
        &hc,
        folder.path(),
        None,
        "fix-anchors",
        Brief::File(&brief),
        None,
        2,
        None,
    );

    let latest = latest_progress(&space)
        .unwrap()
        .remove("fix-anchors")
        .unwrap();
    let Err(error) = result else {
        panic!("the start was refused, so the run can't have started");
    };
    assert_eq!(latest.text, format!("didn't start: {error:#}"));
    assert_eq!(latest.at, 2);
    assert!(!latest.ready);
    assert_eq!(latest.folder, None);
}

#[test]
fn start_reports_the_address_and_that_the_task_was_sent() {
    let folder = tempfile::tempdir().unwrap();
    let brief = brief_file(folder.path());

    let started = start(
        &drover(),
        folder.path(),
        None,
        "fix-anchors",
        Brief::File(&brief),
        None,
        1,
        None,
    )
    .unwrap();

    assert_eq!(started.address, "t99");
    assert_eq!(started.space, "sp1");
    assert!(started.task_sent);
    assert_eq!(started.to_text(), "started run fix-anchors in terminal t99");
}

#[test]
fn start_says_how_to_look_when_the_task_was_not_sent() {
    let folder = tempfile::tempdir().unwrap();
    let brief = brief_file(folder.path());
    let hc = FakeHc {
        first_message: Some(FirstMessage {
            sent: false,
            reason: Some("a trust dialogue is waiting".to_string()),
        }),
        ..drover()
    };

    let started = start(
        &hc,
        folder.path(),
        None,
        "fix-anchors",
        Brief::File(&brief),
        None,
        1,
        None,
    )
    .unwrap();

    assert!(!started.task_sent);
    assert_eq!(
        started.to_text(),
        format!(
            "started run fix-anchors in terminal t99\n\
             the task wasn't sent: a trust dialogue is waiting\n\
             check its screen with `hc read t99`\n\
             its brief is {}",
            started.brief.display()
        )
    );
}

#[test]
fn start_uses_the_named_space_without_its_machine() {
    let folder = tempfile::tempdir().unwrap();
    let brief = brief_file(folder.path());
    let hc = FakeHc {
        own_address: None,
        ..drover()
    };

    let started = start(
        &hc,
        folder.path(),
        Some("linux/sp2"),
        "fix-anchors",
        Brief::File(&brief),
        None,
        1,
        None,
    )
    .unwrap();

    assert_eq!(started.space, "sp2");
    assert_eq!(hc.launched.borrow()[0].labels[0].1, "sp2");
}

#[test]
fn start_refuses_when_the_template_is_not_installed() {
    let folder = tempfile::tempdir().unwrap();
    let brief = brief_file(folder.path());
    let hc = FakeHc {
        templates: vec!["reviewer".to_string()],
        ..drover()
    };

    let result = start(
        &hc,
        folder.path(),
        None,
        "fix-anchors",
        Brief::File(&brief),
        None,
        1,
        None,
    );

    assert_matches!(error_of(&result), Some(Error::NoTemplate { template }) if template == "heelr-worker");
    assert!(hc.launched.borrow().is_empty());
}

#[test]
fn start_refuses_in_a_paused_space_and_names_resume() {
    let folder = tempfile::tempdir().unwrap();
    let brief = brief_file(folder.path());
    let hc = drover();
    crate::pause::fixture::pause(folder.path(), "sp1", 1);

    let result = start(
        &hc,
        folder.path(),
        None,
        "fix-anchors",
        Brief::File(&brief),
        None,
        2,
        None,
    );

    let refused = result.unwrap_err().to_string();
    assert!(refused.contains("run `heelr resume`"), "{refused:#}");
    assert!(hc.launched.borrow().is_empty());
}

#[test]
fn start_holds_the_watchers_lock_until_the_worker_has_started() {
    let folder = tempfile::tempdir().unwrap();
    let brief = brief_file(folder.path());
    let space = Space::new(folder.path(), "sp1").unwrap();
    let hc = FakeHc {
        lock_file: Some(space.watcher_lock()),
        ..drover()
    };

    start(
        &hc,
        folder.path(),
        None,
        "fix-anchors",
        Brief::File(&brief),
        None,
        1,
        None,
    )
    .unwrap();

    assert_eq!(hc.watched.borrow().last(), Some(&("start", true)));
}

#[test]
fn start_refuses_a_run_that_is_already_live_in_the_space() {
    let folder = tempfile::tempdir().unwrap();
    let brief = brief_file(folder.path());
    let mut hc = drover();
    hc.terminals.push(terminal(
        "t5",
        &[(SPACE_LABEL, "sp1"), (RUN_LABEL, "fix-anchors")],
    ));

    let result = start(
        &hc,
        folder.path(),
        None,
        "fix-anchors",
        Brief::File(&brief),
        None,
        1,
        None,
    );

    assert_matches!(error_of(&result), Some(Error::RunExists { run, address }) if run == "fix-anchors" && address == "t5");
    assert!(hc.launched.borrow().is_empty());
}

#[test]
fn start_allows_a_run_name_that_is_live_in_another_space() {
    let folder = tempfile::tempdir().unwrap();
    let brief = brief_file(folder.path());
    let mut hc = drover();
    hc.terminals.push(terminal(
        "t5",
        &[(SPACE_LABEL, "sp2"), (RUN_LABEL, "fix-anchors")],
    ));

    let result = start(
        &hc,
        folder.path(),
        None,
        "fix-anchors",
        Brief::File(&brief),
        None,
        1,
        None,
    );

    assert!(result.is_ok(), "{result:?}");
}

#[test]
fn start_refuses_a_brief_it_cant_read() {
    let folder = tempfile::tempdir().unwrap();
    let missing = folder.path().join("missing.md");
    let hc = drover();

    let result = start(
        &hc,
        folder.path(),
        None,
        "fix-anchors",
        Brief::File(&missing),
        None,
        1,
        None,
    );

    assert_matches!(error_of(&result), Some(Error::Brief { path, .. }) if *path == missing);
    assert!(hc.launched.borrow().is_empty());
}

#[test]
fn start_refuses_a_bad_name_before_it_calls_hc() {
    let folder = tempfile::tempdir().unwrap();
    let brief = brief_file(folder.path());
    let hc = drover();

    let result = start(
        &hc,
        folder.path(),
        None,
        "Fix Anchors",
        Brief::File(&brief),
        None,
        1,
        None,
    );

    assert_matches!(error_of(&result), Some(Error::RunName { .. }));
    assert!(hc.launched.borrow().is_empty());
}

#[test]
fn start_names_the_workers_terminal_after_its_run() {
    let folder = tempfile::tempdir().unwrap();
    let brief = brief_file(folder.path());
    let hc = drover();

    start(
        &hc,
        folder.path(),
        None,
        "fix-anchors",
        Brief::File(&brief),
        None,
        1,
        None,
    )
    .unwrap();

    assert_eq!(
        hc.launched.borrow()[0].name.as_deref(),
        Some("worker-fix-anchors")
    );
}

#[test]
fn start_with_a_worktree_starts_the_worker_in_the_worktree_it_records() {
    let state = tempfile::tempdir().unwrap();
    let brief = brief_file(state.path());
    let clone = crate::git::fixture::bare_clone();
    let hc = drover();

    let started = start(
        &hc,
        state.path(),
        None,
        "fix-anchors",
        Brief::File(&brief),
        Some(clone.path()),
        1,
        None,
    )
    .unwrap();

    let made = started.worktree.clone().unwrap();
    let space = Space::new(state.path(), "sp1").unwrap();
    assert_eq!(
        fs::canonicalize(&made.folder).unwrap(),
        fs::canonicalize(clone.path().join("fix-anchors")).unwrap()
    );
    assert_eq!(hc.launched.borrow()[0].cwd, Some(made.folder.clone()));
    assert_eq!(
        started.to_text(),
        format!(
            "started run fix-anchors in terminal t99, in the worktree {} on the branch fix-anchors",
            made.folder.display()
        )
    );
    assert_eq!(worktree::recorded(&space).unwrap(), [made]);
}

#[test]
fn start_without_a_worktree_starts_the_worker_where_hc_puts_it() {
    let folder = tempfile::tempdir().unwrap();
    let brief = brief_file(folder.path());
    let hc = drover();

    let started = start(
        &hc,
        folder.path(),
        None,
        "fix-anchors",
        Brief::File(&brief),
        None,
        1,
        None,
    )
    .unwrap();

    assert_eq!(hc.launched.borrow()[0].cwd, None);
    assert_eq!(started.worktree, None);
}

#[test]
fn start_refuses_a_worktree_that_is_taken_before_it_starts_a_worker() {
    let state = tempfile::tempdir().unwrap();
    let brief = brief_file(state.path());
    let clone = crate::git::fixture::bare_clone();
    let hc = drover();

    let result = start(
        &hc,
        state.path(),
        None,
        "main",
        Brief::File(&brief),
        Some(clone.path()),
        1,
        None,
    );

    let space = Space::new(state.path(), "sp1").unwrap();
    assert_matches!(error_of(&result), Some(Error::WorktreeFolderTaken { .. }));
    assert!(hc.launched.borrow().is_empty());
    assert_eq!(latest_progress(&space).unwrap(), BTreeMap::new());
}

#[test]
fn start_with_a_worktree_starts_again_in_the_worktree_a_failed_start_left() {
    let state = tempfile::tempdir().unwrap();
    let brief = brief_file(state.path());
    let clone = crate::git::fixture::bare_clone();
    let hc = drover();
    hc.refuse_start.set(true);
    let failed = start(
        &hc,
        state.path(),
        None,
        "fix-anchors",
        Brief::File(&brief),
        Some(clone.path()),
        1,
        None,
    );
    hc.refuse_start.set(false);

    let started = start(
        &hc,
        state.path(),
        None,
        "fix-anchors",
        Brief::File(&brief),
        Some(clone.path()),
        2,
        None,
    );

    assert_matches!(error_of(&failed), Some(Error::HcFailed { .. }));
    let made = started.unwrap().worktree.unwrap();
    assert_eq!(made.at, 2);
    assert_eq!(hc.launched.borrow().last().unwrap().cwd, Some(made.folder));
}

#[test]
fn launch_gives_a_worker_that_resumes_the_agent_its_session_is_for() {
    let state = tempfile::tempdir().unwrap();
    let space = Space::new(state.path(), "sp1").unwrap();
    let session = |agent: Option<&str>| Session {
        role: Role::Worker,
        reviewer: None,
        run: Some("fix-anchors".to_string()),
        review: None,
        round: None,
        address: None,
        agent: agent.map(str::to_string),
        model: None,
        session: "0b9f6a52-7c1e-4d38-9a41-5e2c8f7d3b60".to_string(),
        folder: PathBuf::from("/work"),
        at: 7,
    };
    let agent_of = |session: &Session| {
        let launch = launch(
            &space,
            "sp1",
            "fix-anchors",
            String::new(),
            Some(session),
            &session.runs(),
            None,
        );
        launch
            .labels
            .into_iter()
            .find(|(key, _)| key == "heelr.agent")
            .map(|(_, agent)| agent)
    };

    let recorded = agent_of(&session(Some("pi")));
    let older = agent_of(&session(None));

    assert_eq!(recorded.as_deref(), Some("pi"));
    assert_eq!(older.as_deref(), Some("claude-code"));
}

#[test]
fn start_labels_the_worker_with_the_model_of_the_engineers_settings() {
    let folder = tempfile::tempdir().unwrap();
    let brief = brief_file(folder.path());
    let file = folder.path().join("settings.json");
    fs::write(&file, r#"{"models": {"worker": "sonnet"}}"#).unwrap();
    let hc = drover();

    start(
        &hc,
        folder.path(),
        None,
        "fix-anchors",
        Brief::File(&brief),
        None,
        1,
        Some(&file),
    )
    .unwrap();

    let model = ("heelr.model".to_string(), "sonnet".to_string());
    assert_eq!(hc.launched.borrow()[0].labels.last(), Some(&model));
}

#[test]
fn start_reads_the_workers_model_from_a_file_with_another_setting_wrong() {
    let folder = tempfile::tempdir().unwrap();
    let brief = brief_file(folder.path());
    let file = folder.path().join("settings.json");
    let text = r#"{"news": {"days": 0}, "models": {"worker": "sonnet"}}"#;
    fs::write(&file, text).unwrap();
    let hc = drover();

    start(
        &hc,
        folder.path(),
        None,
        "fix-anchors",
        Brief::File(&brief),
        None,
        1,
        Some(&file),
    )
    .unwrap();

    let model = ("heelr.model".to_string(), "sonnet".to_string());
    assert_eq!(hc.launched.borrow()[0].labels.last(), Some(&model));
}

#[test]
fn start_refuses_a_model_it_cannot_use_before_it_makes_a_worktree() {
    let folder = tempfile::tempdir().unwrap();
    let repo = git::fixture::repository();
    let brief = brief_file(folder.path());
    let file = folder.path().join("settings.json");
    fs::write(&file, r#"{"models": {"worker": "contoso/large"}}"#).unwrap();
    let hc = drover();

    let result = start(
        &hc,
        folder.path(),
        None,
        "fix-anchors",
        Brief::File(&brief),
        Some(repo.path()),
        1,
        Some(&file),
    );

    assert_matches!(error_of(&result), Some(Error::Settings { path, .. }) if *path == file);
    let space = Space::new(folder.path(), "sp1").unwrap();
    assert!(worktree::recorded(&space).unwrap().is_empty());
    assert!(hc.launched.borrow().is_empty());
}

#[test]
fn start_with_a_worktree_takes_the_model_committed_in_a_bare_clone() {
    let folder = tempfile::tempdir().unwrap();
    let repo = git::fixture::bare_clone();
    let main = repo.path().join("main");
    let committed = r#"{"models": {"worker": "sonnet"}}"#;
    git::fixture::commit_file(&main, ".heelr.json", committed);
    let brief = brief_file(folder.path());
    let hc = drover();

    start(
        &hc,
        folder.path(),
        None,
        "fix-anchors",
        Brief::File(&brief),
        Some(repo.path()),
        1,
        None,
    )
    .unwrap();

    let model = ("heelr.model".to_string(), "sonnet".to_string());
    assert_eq!(hc.launched.borrow()[0].labels.last(), Some(&model));
}
