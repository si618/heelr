//! Starting a demo: what it makes, what it refuses, and what it removes when it fails.

use std::assert_matches;

use super::*;
use crate::error::error_of;
use crate::profile::CLAUDE_CODE;

#[test]
fn start_makes_the_demo_in_one_folder_and_points_its_own_space_at_it() {
    let root = tempfile::tempdir().unwrap();
    let folder = root.path().join("demo");
    let hc = hc();

    let started = start_in(&hc, root.path(), options()).unwrap();

    assert_eq!(
        started,
        Started {
            schema: 1,
            space: "heelr-demo".to_string(),
            folder: folder.clone(),
            repo: folder.join("heelr-demo"),
            page: folder.join("progress.html"),
            drover: "t99".to_string(),
            watcher: "t98".to_string(),
            task_sent: true,
            artifact: false,
            fake: false,
            line: "space heelr-demo has been running a demo since 1970-01-01 00:01 UTC: `heelr demo end` removes it"
                .to_string(),
        }
    );
    let demo = Demo {
        space: "heelr-demo".to_string(),
        folder: folder.clone(),
        at: 60_000,
        fake: false,
    };
    let space = Space::new(root.path(), "heelr-demo").unwrap();
    assert_eq!(space.demo(), Some(&demo));
    assert_eq!(space.dir(), folder.join("state"));
    assert_eq!(recorded(root.path()).unwrap(), Some(demo));
    assert!(folder.join("heelr-demo").join("README.md").is_file());
}

#[test]
fn start_writes_a_route_that_gives_each_run_a_worktree_and_starts_its_worker_there() {
    let root = tempfile::tempdir().unwrap();
    let folder = root.path().join("demo");

    start_in(&hc(), root.path(), options()).unwrap();

    let space = Space::new(root.path(), "heelr-demo").unwrap();
    let route = fs::read_to_string(space.route()).unwrap();
    let worktree = folder.join("<run>");
    let add = format!(
        "`git -C {} worktree add -b <run> {}`",
        folder.join("heelr-demo").display(),
        worktree.display()
    );
    let enter = format!("`cd {}`", worktree.display());
    let start = "`heelr run start <run> --brief -`";
    assert!(route.contains(&add), "{route}");
    assert!(route.contains(&enter), "{route}");
    assert!(route.contains(start), "{route}");
    assert!(route.find(&add) < route.find(&enter), "{route}");
    assert!(route.find(&enter) < route.find(start), "{route}");
    assert!(
        route.contains(&format!(
            "Work in the folder you start in, `{}`.",
            worktree.display()
        )),
        "{route}"
    );
    assert!(
        route.contains("report it with `heelr run status '<what you did>' --done <N times 30>`."),
        "{route}"
    );
}

#[test]
fn start_refuses_without_the_reviewers_or_the_verifiers_template() {
    for missing in [REVIEWER_TEMPLATE, VERIFIER_TEMPLATE] {
        let root = tempfile::tempdir().unwrap();
        let mut hc = hc();
        hc.templates.retain(|name| name != missing);

        let result = start_in(&hc, root.path(), options());

        assert_matches!(error_of(&result), Some(Error::NoTemplate { template }) if template == missing);
        assert!(hc.launched.borrow().is_empty());
        assert!(!root.path().join("demo").exists());
    }
}

#[test]
fn start_turns_the_report_on_and_copies_the_page_into_the_demos_folder() {
    let root = tempfile::tempdir().unwrap();

    let started = start_in(&hc(), root.path(), options()).unwrap();

    let space = Space::new(root.path(), "heelr-demo").unwrap();
    assert!(report::is_on(&space).unwrap());
    assert_eq!(
        publish_file::destination(&space).unwrap(),
        Some(started.page.clone())
    );
    let page = fs::read_to_string(&started.page).unwrap();
    assert!(page.contains("<h1>Demo: space heelr-demo</h1>"), "{page}");
    assert!(!publish_artifact::setting(&space).unwrap().on);
}

#[test]
fn start_asks_for_an_artifact_only_when_told_to() {
    let root = tempfile::tempdir().unwrap();
    let options = Options {
        artifact: true,
        ..options()
    };

    let started = start_in(&hc(), root.path(), options).unwrap();

    let space = Space::new(root.path(), "heelr-demo").unwrap();
    assert!(started.artifact);
    assert!(publish_artifact::setting(&space).unwrap().on);
    assert!(
        started
            .to_text()
            .contains("the drover is asked to publish the report as an artifact")
    );
}

#[test]
fn start_leaves_the_space_it_runs_in_as_it_was() {
    let root = tempfile::tempdir().unwrap();
    let typed_in = Space::own(root.path(), "sp1").unwrap();
    typed_in.news().append(&"kept").unwrap();

    start_in(&hc(), root.path(), options()).unwrap();

    let names: Vec<_> = fs::read_dir(typed_in.dir())
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .collect();
    assert_eq!(names, ["news.jsonl"]);
    assert_eq!(Space::new(root.path(), "sp1").unwrap().demo(), None);
}

#[test]
fn start_runs_outside_a_terminal_of_any_space() {
    let root = tempfile::tempdir().unwrap();
    let mut hc = hc();
    hc.own_address = None;

    let started = start_in(&hc, root.path(), options()).unwrap();

    assert_eq!(started.space, "heelr-demo");
}

#[test]
fn start_says_which_space_to_show() {
    let root = tempfile::tempdir().unwrap();

    let started = start_in(&hc(), root.path(), options()).unwrap();

    assert_eq!(
        started.to_text().lines().nth(1),
        Some("the demo has a space of its own: show space heelr-demo in the Herdr app to watch it")
    );
}

#[test]
fn start_labels_the_drover_and_the_watcher_and_starts_both_in_the_repository_in_its_space() {
    let root = tempfile::tempdir().unwrap();
    let hc = hc();

    start_in(&hc, root.path(), options()).unwrap();

    let demo_label = (DEMO_LABEL.to_string(), "60000".to_string());
    let launched = hc.launched.borrow();
    assert_eq!(launched.len(), 1);
    assert_eq!(launched[0].template, DROVER_TEMPLATE);
    assert!(launched[0].labels.contains(&demo_label));
    assert_eq!(
        launched[0].cwd,
        Some(root.path().join("demo").join("heelr-demo"))
    );
    assert_eq!(
        launched[0].task,
        format!(
            "This is a Heelr demo. Your space is `heelr-demo`. Its route is in {}. {}",
            root.path()
                .join("demo")
                .join("state")
                .join("route.md")
                .display(),
            CLAUDE_CODE.news_wait.unwrap()
        )
    );
    let programs = hc.programs.borrow();
    assert_eq!(programs.len(), 1);
    assert!(programs[0].labels.contains(&demo_label));
    // The Herdr app calls the space after its first terminal's folder.
    assert_eq!(programs[0].cwd, launched[0].cwd);
    let in_its_space = (SPACE_LABEL.to_string(), "heelr-demo".to_string());
    assert!(launched[0].labels.contains(&in_its_space));
    // The watcher names its space with a label of its own, so the app gives it no tab.
    let watching = (WATCHED_LABEL.to_string(), "heelr-demo".to_string());
    assert!(programs[0].labels.contains(&watching));
    assert!(!programs[0].labels.contains(&in_its_space));
    assert_eq!(
        programs[0].argv,
        ["/bin/heelr", "watch", "--space", "heelr-demo"]
    );
}

#[test]
fn start_refuses_while_its_space_has_a_live_drover_or_watcher_and_makes_nothing() {
    for role in [Role::Drover.as_str(), Role::Watch.as_str()] {
        let root = tempfile::tempdir().unwrap();
        let mut hc = hc();
        hc.terminals.push(terminal(
            "t4",
            &[(SPACE_LABEL, "heelr-demo"), (ROLE_LABEL, role)],
        ));

        let result = start_in(&hc, root.path(), options());

        assert_matches!(error_of(&result), Some(Error::SpaceBusy { role: busy, address, .. })
                if busy == role && address == "t4");
        assert!(!root.path().join("demo").exists());
        assert!(!root.path().join("spaces").exists());
    }
}

#[test]
fn start_refuses_a_second_demo_and_names_the_space_the_first_runs_in() {
    let root = tempfile::tempdir().unwrap();
    start_in(&hc(), root.path(), options()).unwrap();

    let result = start_in(&hc(), root.path(), options());

    assert_matches!(error_of(&result), Some(Error::DemoExists { space }) if space == "heelr-demo");
    assert_eq!(
        format!("{:#}", result.unwrap_err()),
        "run `heelr demo end` first: a demo already runs in space heelr-demo"
    );
}

#[test]
fn start_asks_for_the_templates_before_it_makes_anything() {
    let root = tempfile::tempdir().unwrap();
    let mut hc = hc();
    hc.templates = vec![DROVER_TEMPLATE.to_string()];

    let result = start_in(&hc, root.path(), options());

    assert_matches!(error_of(&result), Some(Error::NoTemplate { template }) if template == WORKER_TEMPLATE);
    assert!(!root.path().join("demo").exists());
}

#[test]
fn start_removes_what_it_made_when_a_step_fails() {
    let root = tempfile::tempdir().unwrap();
    let hc = hc();

    let result = start(
        &hc,
        root.path(),
        options(),
        0,
        |repo| {
            fs::create_dir_all(repo)?;
            Err(io::Error::other("no git"))
        },
        |_| true,
        &mut Vec::new(),
    );

    assert_matches!(error_of(&result), Some(Error::State { path, .. })
            if *path == root.path().join("demo").join("heelr-demo"));
    assert!(!root.path().join("demo").exists());
    assert_eq!(Space::new(root.path(), "heelr-demo").unwrap().demo(), None);
    assert!(hc.launched.borrow().is_empty());
}

/// A drover that `hc` couldn't give its task, because it asks the engineer something.
fn hc_with_a_drover_that_asks(statuses: &[Option<Reported>]) -> FakeHc {
    FakeHc {
        first_message: Some(FirstMessage {
            sent: false,
            reason: Some("t99 is blocked (permission)".to_string()),
        }),
        started_status: VecDeque::from(statuses.to_vec()).into(),
        ..hc()
    }
}

#[test]
fn start_waits_for_the_engineer_to_answer_the_drover_then_sends_its_task() {
    let root = tempfile::tempdir().unwrap();
    let hc = hc_with_a_drover_that_asks(&[None, reported("blocked"), reported("idle")]);
    let mut looks = Vec::new();
    let mut out = Vec::new();

    let started = start(
        &hc,
        root.path(),
        options(),
        0,
        fake_repo,
        |look| {
            looks.push(look);
            true
        },
        &mut out,
    )
    .unwrap();

    assert!(started.task_sent);
    assert_eq!(looks, [1, 2, 3]);
    assert_eq!(
        *hc.sent.borrow(),
        [("t99".to_string(), hc.launched.borrow()[0].task.clone())]
    );
    assert_eq!(
        String::from_utf8(out).unwrap(),
        format!(
            "the drover in terminal t99 is waiting for an answer, most likely whether you trust {}: answer it in that terminal, and the demo carries on\n",
            started.repo.display()
        )
    );
}

#[test]
fn start_gives_up_on_the_task_when_wait_says_no_and_keeps_the_demo() {
    let root = tempfile::tempdir().unwrap();
    let hc = hc_with_a_drover_that_asks(&[reported("blocked")]);

    let started = start(
        &hc,
        root.path(),
        options(),
        0,
        fake_repo,
        |look| look < 3,
        &mut Vec::new(),
    )
    .unwrap();

    assert!(!started.task_sent);
    assert!(hc.sent.borrow().is_empty());
    assert!(
        Space::new(root.path(), "heelr-demo")
            .unwrap()
            .demo()
            .is_some()
    );
    assert!(
        started.to_text().ends_with(
            "the drover has no task yet: answer it in terminal t99, then run `heelr demo end` and `heelr demo` again"
        ),
        "{}",
        started.to_text()
    );
}

#[cfg(unix)]
#[test]
fn start_in_a_folder_whose_path_is_not_unicode_fails_and_leaves_nothing() {
    use std::os::unix::ffi::OsStrExt;
    let folder = tempfile::tempdir().unwrap();
    let root = folder
        .path()
        .join(std::ffi::OsStr::from_bytes(b"state-\xff"));
    let hc = hc();

    let result = start_in(&hc, &root, options());

    assert!(
        result
            .as_ref()
            .is_err_and(|error| format!("{error:#}").contains("its path isn't Unicode")),
        "{result:?}"
    );
    assert!(hc.launched.borrow().is_empty());
    assert!(!root.join("demo").exists());
}

#[test]
fn start_refuses_while_its_space_has_a_live_worker_and_makes_nothing() {
    let root = tempfile::tempdir().unwrap();
    let mut hc = hc();
    hc.terminals.push(terminal(
        "t4",
        &[(SPACE_LABEL, "heelr-demo"), (RUN_LABEL, "fix-anchors")],
    ));

    let result = start_in(&hc, root.path(), options());

    assert_matches!(error_of(&result), Some(Error::SpaceBusy { role, address, .. })
            if role == "worker" && address == "t4");
    assert!(!root.path().join("demo").exists());
    assert!(!root.path().join("spaces").exists());
}

#[test]
fn start_stops_the_terminals_it_started_when_a_later_step_fails() {
    let root = tempfile::tempdir().unwrap();
    let mut hc = FakeHc {
        first_message: Some(FirstMessage {
            sent: false,
            reason: None,
        }),
        lock_file: Some(Space::of_demo(root.path()).watcher_lock()),
        ..hc()
    };
    hc.launched_terminals.push(terminal(
        "t98",
        &[(SPACE_LABEL, "heelr-demo"), (DEMO_LABEL, "60000")],
    ));

    let result = start(
        &hc,
        root.path(),
        options(),
        60_000,
        fake_repo,
        |_| true,
        &mut Vec::new(),
    );

    assert_matches!(error_of(&result), Some(Error::HcFailed { .. }));
    assert_eq!(*hc.killed.borrow(), ["t98"]);
    let watched = hc.watched.borrow();
    assert!(
        watched.ends_with(&[("ls", true), ("kill", true)]),
        "a watcher could start meanwhile: {watched:?}"
    );
    assert!(!root.path().join("demo").exists());
}

#[test]
fn start_that_fails_stops_its_terminals_even_when_it_cannot_hold_the_watcher() {
    let root = tempfile::tempdir().unwrap();
    let mut hc = FakeHc {
        first_message: Some(FirstMessage {
            sent: false,
            reason: None,
        }),
        ..hc()
    };
    hc.launched_terminals.push(terminal(
        "t98",
        &[(SPACE_LABEL, "heelr-demo"), (DEMO_LABEL, "60000")],
    ));
    let hold = Space::of_demo(root.path()).watcher_down();

    let result = start(
        &hc,
        root.path(),
        options(),
        60_000,
        fake_repo,
        // A folder in the hold's place refuses its file, once the terminals have started.
        |_| fs::create_dir_all(hold.join("in-the-way")).is_ok(),
        &mut Vec::new(),
    );

    assert_matches!(error_of(&result), Some(Error::HcFailed { .. }));
    assert_eq!(*hc.killed.borrow(), ["t98"]);
    assert!(!root.path().join("demo").exists());
}

#[test]
fn start_fails_and_removes_the_demo_when_its_drover_ended_before_its_task() {
    let root = tempfile::tempdir().unwrap();
    let mut hc = FakeHc {
        first_message: Some(FirstMessage {
            sent: false,
            reason: None,
        }),
        ..hc()
    };
    hc.terminals.push(Detail {
        state: Some("finished".to_string()),
        ..terminal("t99", &[(SPACE_LABEL, "heelr-demo"), (DEMO_LABEL, "60000")])
    });

    let result = start(
        &hc,
        root.path(),
        options(),
        60_000,
        fake_repo,
        |_| true,
        &mut Vec::new(),
    );

    assert_matches!(error_of(&result), Some(Error::DemoDroverEnded { address }) if address == "t99");
    assert!(!root.path().join("demo").exists());
    assert_eq!(Space::new(root.path(), "heelr-demo").unwrap().demo(), None);
}
