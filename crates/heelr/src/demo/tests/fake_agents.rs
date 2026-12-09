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
    let brief = demo.join("fake").join("alpha.json");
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
