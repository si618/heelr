//! What the engineer asks a demo for: a playbook, settings, and tasks.

use std::assert_matches;

use super::*;
use crate::error::error_of;
use crate::hc::ROLE_LABEL;
use crate::playbook::{self, Playbook};
use crate::reviewers;
use crate::settings::{self, Key, Set, Value};

/// A playbook with one stage, whose one reviewer Heelr builds in.
fn staged() -> Playbook {
    Playbook {
        name: "mine".to_string(),
        text: "---\nreviewers: security\n---\n\n## 1. Plan\n".to_string(),
        ..playbook::built_in()
    }
}

/// Why `options` is refused. It fails when the refused demo made anything.
fn refusal(options: Options<'_>) -> String {
    let root = tempfile::tempdir().unwrap();
    let hc = hc_with_fake_templates();

    let refused = start_in(&hc, root.path(), options);

    assert_matches!(error_of(&refused), Some(Error::DemoOption { .. }));
    assert!(hc.launched.borrow().is_empty());
    assert_eq!(fs::read_dir(root.path()).unwrap().count(), 0);
    refused.unwrap_err().to_string()
}

#[test]
fn start_gives_the_space_the_playbook_and_its_reviewers_and_tells_the_drover_to_read_it() {
    let root = tempfile::tempdir().unwrap();
    let hc = hc();
    let playbook = staged();
    let files = reviewers::of_playbook(root.path(), &playbook).unwrap();
    let named = Some((&playbook, files.as_slice()));

    start_in(&hc, root.path(), Options { named, ..options() }).unwrap();

    let space = Space::new(root.path(), "heelr-demo").unwrap();
    let route = fs::read_to_string(space.route()).unwrap();
    let names: Vec<_> = reviewers::of_space(&space)
        .unwrap()
        .into_iter()
        .map(|it| it.name())
        .collect();
    assert_eq!(names, ["security"]);
    assert!(space.reviewer_file("security").is_file());
    assert!(route.contains("Your playbook is `mine`."), "{route}");
    let task = &hc.launched.borrow()[0].task;
    let read = format!("Its playbook is in {}.", space.playbook().display());
    assert!(task.contains(&read), "{task}");
}

#[test]
fn start_gives_the_demo_alone_the_settings_it_was_asked_for() {
    let root = tempfile::tempdir().unwrap();
    let opus = Value::Text("opus".to_string());
    let set = [
        (Key::ModelsDrover, opus),
        (Key::ReviewRounds, Value::Count(5)),
    ];
    let hc = hc();

    start_in(
        &hc,
        root.path(),
        Options {
            set: &set,
            ..options()
        },
    )
    .unwrap();

    let space = Space::new(root.path(), "heelr-demo").unwrap();
    let levels = settings::levels(&space, 1).unwrap();
    let rounds = settings::count(Key::ReviewRounds, None, &Set::default(), &levels);
    assert_eq!(rounds, 5);
    let model = ("heelr.model".to_string(), "opus".to_string());
    assert!(hc.launched.borrow()[0].labels.contains(&model));
    assert!(!root.path().join("spaces/heelr-demo/settings.json").exists());
}

#[test]
fn start_writes_each_typed_task_into_the_route() {
    let root = tempfile::tempdir().unwrap();
    let tasks = ["Name each account.".to_string()];

    start_in(
        &hc(),
        root.path(),
        Options {
            tasks: &tasks,
            ..options()
        },
    )
    .unwrap();

    let space = Space::new(root.path(), "heelr-demo").unwrap();
    let route = fs::read_to_string(space.route()).unwrap();
    assert!(
        route.contains("is the task: Name each account.\n"),
        "{route}"
    );
}

#[test]
fn start_refuses_a_setting_or_a_task_with_fake_agents_and_says_why() {
    let set = [(Key::ReviewRounds, Value::Count(5))];
    let tasks = ["Name each account.".to_string()];

    let setting = refusal(Options {
        set: &set,
        ..fake()
    });
    let task = refusal(Options {
        tasks: &tasks,
        ..fake()
    });

    assert_eq!(
        setting,
        "this demo can't take `--set`: fake agents use no model, and their script counts on the default review settings"
    );
    assert_eq!(
        task,
        "this demo can't take `--task`: fake agents play a fixed script, so they can't do another task"
    );
}

#[test]
fn start_refuses_a_setting_no_demo_reads() {
    let opus = (Key::ModelsDrover, Value::Text("opus".to_string()));
    let refused = |key: Key| {
        let set = [opus.clone(), (key, key.default())];
        refusal(Options {
            set: &set,
            ..options()
        })
    };

    for key in [Key::NewsDays, Key::ReviewLayout, Key::ReviewColours] {
        let why = format!(
            "this demo can't take `--set`: `{}` isn't `models.*`,",
            key.name()
        );
        assert!(refused(key).starts_with(&why), "{}", refused(key));
    }
}

#[test]
fn start_refuses_a_fourth_task_and_one_that_is_empty_or_more_than_a_line() {
    let refused = |tasks: &[&str]| {
        let tasks: Vec<String> = tasks.iter().map(ToString::to_string).collect();
        refusal(Options {
            tasks: &tasks,
            ..options()
        })
    };

    assert_eq!(
        refused(&["a", "b", "c", "d"]),
        "this demo can't take `--task`: a demo has 3 tasks at most, because each has a worker and reviewers of its own, and this names 4"
    );
    assert_eq!(
        refused(&["a", " "]),
        "this demo can't take `--task`: a task is empty"
    );
    for hidden in ["a\u{200B}b", "a\u{202E}b", "a\u{E0041}b", "a\u{FEFF}"] {
        assert_eq!(
            refused(&[hidden]),
            "this demo can't take `--task`: a task holds a character that doesn't show"
        );
    }
    for two in ["a\n4. Push it.", "a\r", "a\u{2028}b"] {
        assert_eq!(
            refused(&[two]),
            "this demo can't take `--task`: a task is one line of text"
        );
    }
}

#[test]
fn start_refuses_a_setting_in_an_agents_terminal_before_it_makes_anything() {
    let root = tempfile::tempdir().unwrap();
    let mut hc = hc();
    hc.terminals = vec![terminal("t1", &[(ROLE_LABEL, "worker")])];
    let set = [(Key::ReviewRounds, Value::Count(5))];

    let refused = start_in(
        &hc,
        root.path(),
        Options {
            set: &set,
            ..options()
        },
    );

    assert_matches!(
        error_of(&refused),
        Some(Error::EngineersCommand {
            command: "heelr demo --set",
            ..
        })
    );
    assert_eq!(fs::read_dir(root.path()).unwrap().count(), 0);
}
