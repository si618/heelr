//! A demo with fake agents, which need no model.

use super::*;

#[test]
fn start_with_fake_agents_starts_the_fake_drover_and_says_so() {
    let root = tempfile::tempdir().unwrap();
    let hc = hc_with_fake_templates();

    let started = start_in(&hc, root.path(), fake()).unwrap();

    assert_eq!(hc.launched.borrow()[0].template, "heelr-fake-drover");
    assert!(started.fake);
    assert!(
        started
            .to_text()
            .contains("its agents are fake agents, so it uses no model")
    );
    assert!(!started.to_text().contains("a review of yours"));
}

#[test]
fn start_with_real_agents_does_not_say_they_are_fake() {
    let root = tempfile::tempdir().unwrap();
    let hc = hc();

    let started = start_in(&hc, root.path(), options()).unwrap();

    assert_eq!(hc.launched.borrow()[0].template, "heelr-drover");
    assert!(!started.fake);
    assert!(!started.to_text().contains("fake"));
    assert!(
        started.to_text().contains(
            "each run ends with a review of yours: the drover says when both are ready, and how to review them"
        ),
        "{}",
        started.to_text()
    );
}

#[test]
fn start_with_fake_agents_names_a_scenario_in_the_drovers_task() {
    let root = tempfile::tempdir().unwrap();
    let hc = hc_with_fake_templates();
    let demo = root.path().join("demo");
    let brief = demo.join("fake").join("alpha.md");
    let text = |path: &Path| path.to_string_lossy().into_owned();

    start_in(&hc, root.path(), fake()).unwrap();

    let task = hc.launched.borrow()[0].task.clone();
    let scenario = heelr_fake_agent::scenario_in(&task, Path::new(".")).unwrap();
    // Each run gets a worktree of its own, and its worker starts there.
    let add_alpha: Vec<String> = ["git", "worktree", "add", "--quiet", "-b", "alpha"]
        .into_iter()
        .map(String::from)
        .chain([text(&demo.join("alpha"))])
        .collect();
    let start_alpha = RunIn {
        folder: demo.join("alpha"),
        command: ["heelr", "run", "start", "alpha", "--brief"]
            .into_iter()
            .map(String::from)
            .chain([text(&brief)])
            .collect(),
    };
    let added = scenario
        .steps
        .iter()
        .position(|step| step == &Step::Run(add_alpha.clone()));
    let started = scenario
        .steps
        .iter()
        .position(|step| step == &Step::RunIn(start_alpha.clone()));
    assert!(added.is_some(), "{scenario:?}");
    assert!(added < started, "{scenario:?}");
    assert_eq!(
        scenario.steps.last(),
        Some(&Step::Say(format!(
            "`alpha` is done: it left the inbox, its worker's terminal ended, and `heelr clean` keeps what it left for an hour, so the `heelr` panel can close its review tab. `beta` stays approved. Each run's review took three rounds: two before the engineer's round, and one after the change it asked for. Their worktrees are in {}. The demo is finished: `heelr demo end` removes it.",
            demo.display()
        )))
    );
}

#[test]
fn start_with_fake_agents_refuses_without_the_fake_reviewers_template() {
    let root = tempfile::tempdir().unwrap();
    let mut hc = hc_with_fake_templates();
    hc.templates.retain(|name| name != FAKE_REVIEWER_TEMPLATE);

    let result = start_in(&hc, root.path(), fake());

    assert!(
        matches!(&result, Err(Error::NoTemplate { template }) if template == "heelr-fake-reviewer"),
        "{result:?}"
    );
    assert!(hc.launched.borrow().is_empty());
}

#[test]
fn start_with_fake_agents_refuses_without_the_fake_verifiers_template() {
    let root = tempfile::tempdir().unwrap();
    let mut hc = hc_with_fake_templates();
    hc.templates.retain(|name| name != FAKE_VERIFIER_TEMPLATE);

    let result = start_in(&hc, root.path(), fake());

    assert!(
        matches!(&result, Err(Error::NoTemplate { template }) if template == "heelr-fake-verifier"),
        "{result:?}"
    );
    assert!(hc.launched.borrow().is_empty());
}

#[test]
fn start_with_fake_agents_refuses_without_the_fake_reflectors_template() {
    let root = tempfile::tempdir().unwrap();
    let mut hc = hc_with_fake_templates();
    hc.templates.retain(|name| name != FAKE_REFLECTOR_TEMPLATE);

    let result = start_in(&hc, root.path(), fake());

    assert!(
        matches!(&result, Err(Error::NoTemplate { template }) if template == "heelr-fake-reflector"),
        "{result:?}"
    );
    assert!(hc.launched.borrow().is_empty());
}

#[test]
fn start_with_fake_agents_refuses_when_their_templates_are_not_installed() {
    let root = tempfile::tempdir().unwrap();
    let hc = hc();

    let result = start_in(&hc, root.path(), fake());

    assert!(
        matches!(&result, Err(Error::NoTemplate { template }) if template == "heelr-fake-drover"),
        "{result:?}"
    );
    assert!(hc.launched.borrow().is_empty());
    assert!(!root.path().join("demo").exists());
}

#[test]
fn start_with_fake_agents_runs_in_a_space_of_its_own() {
    let root = tempfile::tempdir().unwrap();
    let folder = root.path().join("demo");
    let hc = hc_with_fake_templates();

    let started = start_in(&hc, root.path(), fake()).unwrap();

    assert_eq!(started.space, "heelr-demo-fake");
    assert_eq!(started.repo, folder.join("heelr-demo-fake"));
    assert_eq!(hc.launched.borrow()[0].cwd, Some(started.repo.clone()));
    assert_eq!(
        Space::new(root.path(), "heelr-demo-fake").unwrap().demo(),
        recorded(root.path()).unwrap().as_ref()
    );
    assert_eq!(Space::new(root.path(), "heelr-demo").unwrap().demo(), None);
    assert!(
        started
            .to_text()
            .contains("show space heelr-demo-fake in the Herdr app"),
        "{}",
        started.to_text()
    );
}

#[test]
fn start_with_fake_agents_is_refused_while_a_demo_with_real_agents_runs() {
    let root = tempfile::tempdir().unwrap();
    start_in(&hc(), root.path(), options()).unwrap();

    let result = start_in(&hc_with_fake_templates(), root.path(), fake());

    assert!(
        matches!(&result, Err(Error::DemoExists { space }) if space == "heelr-demo"),
        "{result:?}"
    );
}

#[test]
fn start_with_real_agents_is_refused_while_a_demo_with_fake_agents_runs() {
    let root = tempfile::tempdir().unwrap();
    start_in(&hc_with_fake_templates(), root.path(), fake()).unwrap();

    let result = start_in(&hc(), root.path(), options());

    assert!(
        matches!(&result, Err(Error::DemoExists { space }) if space == "heelr-demo-fake"),
        "{result:?}"
    );
}

#[test]
fn end_ends_a_demo_with_fake_agents_and_stops_a_demos_terminal_in_the_other_space() {
    let root = tempfile::tempdir().unwrap();
    start_in(&hc_with_fake_templates(), root.path(), fake()).unwrap();
    let pointer = Space::own(root.path(), "heelr-demo-fake")
        .unwrap()
        .demo_pointer();
    let hc = hc_in_a_fake_demo();

    let ended = end(&hc, root.path()).unwrap();

    assert_eq!(ended.space, "heelr-demo-fake");
    assert_eq!(*hc.killed.borrow(), ["t8", "t6"]);
    assert!(!pointer.exists());
    assert!(!root.path().join("demo").exists());
}

#[test]
fn end_finds_a_demo_with_fake_agents_from_its_space_when_its_record_cannot_be_read() {
    let root = tempfile::tempdir().unwrap();
    start_in(&hc_with_fake_templates(), root.path(), fake()).unwrap();
    fs::write(root.path().join("demo").join("demo.json"), "{\"space\":").unwrap();
    let pointer = Space::own(root.path(), "heelr-demo-fake")
        .unwrap()
        .demo_pointer();
    let mut hc = hc_in_a_fake_demo();
    hc.terminals.pop();

    let ended = end(&hc, root.path()).unwrap();

    assert_eq!(ended.space, "heelr-demo-fake");
    assert_eq!(*hc.killed.borrow(), ["t6"]);
    assert!(!pointer.exists());
}

#[test]
fn on_machine_finds_a_demo_with_fake_agents_from_its_space_when_its_record_is_gone() {
    let root = tempfile::tempdir().unwrap();
    start_in(&hc_with_fake_templates(), root.path(), fake()).unwrap();
    fs::remove_file(root.path().join("demo").join("demo.json")).unwrap();

    let found = on_machine(&hc_in_a_fake_demo(), root.path())
        .unwrap()
        .unwrap();

    assert!(!found.left_behind);
    assert!(
        found
            .line
            .starts_with("space heelr-demo-fake has been running a demo"),
        "{}",
        found.line
    );
}

#[test]
fn start_with_real_agents_is_refused_while_a_demo_with_fake_agents_is_live_without_its_record() {
    let root = tempfile::tempdir().unwrap();
    start_in(&hc_with_fake_templates(), root.path(), fake()).unwrap();
    let record = root.path().join("demo").join("demo.json");
    fs::remove_file(&record).unwrap();
    let mut hc = hc_in_a_fake_demo();
    hc.terminals.pop();

    let result = start_in(&hc, root.path(), options());

    assert!(
        matches!(&result, Err(Error::DemoExists { space }) if space == "heelr-demo-fake"),
        "{result:?}"
    );
    assert!(!record.exists());
    assert!(!root.path().join("demo").join("heelr-demo").exists());
}

#[test]
fn start_with_fake_agents_is_refused_while_a_demo_with_real_agents_is_live_without_its_record() {
    let root = tempfile::tempdir().unwrap();
    start_in(&hc(), root.path(), options()).unwrap();
    let record = root.path().join("demo").join("demo.json");
    fs::remove_file(&record).unwrap();
    let mut hc = hc_in_a_demo();
    hc.templates = hc_with_fake_templates().templates;

    let result = start_in(&hc, root.path(), fake());

    assert!(
        matches!(&result, Err(Error::DemoExists { space }) if space == "heelr-demo"),
        "{result:?}"
    );
    assert!(!record.exists());
    assert!(!root.path().join("demo").join("heelr-demo-fake").exists());
}

#[test]
fn start_with_real_agents_runs_beside_an_engineers_own_herd_in_the_fake_demos_space() {
    let root = tempfile::tempdir().unwrap();
    let mut hc = hc_with_fake_templates();
    hc.terminals.extend([
        terminal(
            "t4",
            &[
                (SPACE_LABEL, "heelr-demo-fake"),
                (ROLE_LABEL, Role::Drover.as_str()),
            ],
        ),
        terminal(
            "t5",
            &[(SPACE_LABEL, "heelr-demo-fake"), (RUN_LABEL, "fix-anchors")],
        ),
    ]);

    let started = start_in(&hc, root.path(), options()).unwrap();

    assert_eq!(started.space, "heelr-demo");
}

#[test]
fn end_finds_a_demo_from_its_terminals_when_its_record_and_both_spaces_files_are_gone() {
    let root = tempfile::tempdir().unwrap();
    start_in(&hc_with_fake_templates(), root.path(), fake()).unwrap();
    fs::remove_dir_all(root.path().join("demo")).unwrap();
    fs::remove_file(
        Space::own(root.path(), "heelr-demo-fake")
            .unwrap()
            .demo_pointer(),
    )
    .unwrap();
    let mut hc = hc_in_a_fake_demo();
    hc.terminals.pop();

    let ended = end(&hc, root.path()).unwrap();

    assert_eq!(ended.space, "heelr-demo-fake");
    assert_eq!(*hc.killed.borrow(), ["t6"]);
}

#[test]
fn end_finds_no_demo_when_only_the_terminal_it_runs_in_is_of_one() {
    let root = tempfile::tempdir().unwrap();
    let mut hc = hc_in_a_fake_demo();
    hc.terminals.pop();
    hc.own_address = Some("t6".to_string());

    let result = end(&hc, root.path());

    assert!(matches!(result, Err(Error::NoDemo)), "{result:?}");
}

#[test]
fn start_runs_from_a_terminal_a_demo_with_no_record_left_behind() {
    let root = tempfile::tempdir().unwrap();
    let mut hc = hc_in_a_fake_demo();
    hc.terminals.pop();
    hc.own_address = Some("t6".to_string());

    let started = start_in(&hc, root.path(), options()).unwrap();

    assert_eq!(started.space, "heelr-demo");
}
