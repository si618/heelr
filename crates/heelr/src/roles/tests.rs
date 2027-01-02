use std::assert_matches;
use std::path::PathBuf;

use super::*;
use crate::hc::fake::{FakeHc, terminal};
use crate::hc::{FAKE_DEMO_SPACE, OLDER_REVIEWER_ROLES, ROLE_LABEL};

const ROLES: [Role; 6] = [
    Role::Drover,
    Role::Worker,
    Role::Reviewer,
    Role::Verifier,
    Role::Reflector,
    Role::Watch,
];

/// This process runs in terminal `t2`, which carries `labels`.
fn in_terminal(labels: &[(&str, &str)]) -> FakeHc {
    FakeHc {
        own_address: Some("t2".to_string()),
        terminals: vec![terminal("t2", labels)],
        ..FakeHc::default()
    }
}

/// This process runs in terminal `t2` of space `sp1`, whose `heelr.role` is `role`.
fn with_role(role: Option<&str>) -> FakeHc {
    let mut labels = vec![(SPACE_LABEL, "sp1")];
    labels.extend(role.map(|role| (ROLE_LABEL, role)));
    in_terminal(&labels)
}

/// The agent's commands, each with the roles it runs in.
fn agents() -> impl Iterator<Item = (Command, &'static [Role])> {
    Command::ALL
        .into_iter()
        .filter_map(|command| match command.runs() {
            Runs::In(needs) => Some((command, needs)),
            Runs::Engineer | Runs::EngineerOr(_) => None,
        })
}

/// The engineer's commands.
fn engineers() -> impl Iterator<Item = Command> {
    Command::ALL
        .into_iter()
        .filter(|command| command.runs() == Runs::Engineer)
}

/// The fake demo that started at 1700 in the space `heelr-demo-fake`.
fn fake_demo() -> Demo {
    Demo {
        space: FAKE_DEMO_SPACE.to_string(),
        folder: PathBuf::from("/demo"),
        at: 1700,
        fake: true,
    }
}

/// The demo's drover: a drover's terminal in `space` that carries `heelr.demo=<demo>`.
fn demo_drover(space: &str, demo: &str) -> FakeHc {
    in_terminal(&[
        (SPACE_LABEL, space),
        (ROLE_LABEL, "drover"),
        (DEMO_LABEL, demo),
    ])
}

/// The error an agent's `command` gives in a terminal whose role is `found`.
fn refusal(command: Command, found: Option<Role>) -> String {
    let Runs::In(needs) = command.runs() else {
        panic!("{command:?} is the engineer's");
    };
    Error::WrongRole {
        command: command.name(),
        needs,
        found,
    }
    .to_string()
}

/// The error the engineer's `command` gives in a terminal whose role is `found`.
fn engineers_refusal(command: Command, found: Role) -> String {
    Error::EngineersCommand {
        command: command.name(),
        found,
    }
    .to_string()
}

#[test]
fn runs_follows_the_table_each_command_is_built_for() {
    let table: Vec<(&str, Vec<&str>)> = Command::ALL
        .iter()
        .map(|command| {
            let runs = match command.runs() {
                Runs::In(needs) => needs.iter().map(Role::as_str).collect(),
                Runs::Engineer => vec!["the engineer"],
                Runs::EngineerOr(needs) => ["the engineer"]
                    .into_iter()
                    .chain(needs.iter().map(Role::as_str))
                    .collect(),
            };
            (command.name(), runs)
        })
        .collect();

    assert_eq!(
        table,
        [
            ("heelr up --set", vec!["the engineer"]),
            ("heelr pause", vec!["the engineer"]),
            ("heelr resume", vec!["the engineer"]),
            ("heelr route set", vec!["the engineer", "drover"]),
            ("heelr route add", vec!["the engineer", "drover"]),
            ("heelr route edit", vec!["the engineer", "drover"]),
            ("heelr route move", vec!["the engineer", "drover"]),
            ("heelr route remove", vec!["the engineer", "drover"]),
            ("heelr route next", vec!["the engineer", "drover"]),
            ("heelr route done", vec!["the engineer", "drover"]),
            ("heelr route note", vec!["the engineer", "drover"]),
            ("heelr run status", vec!["worker"]),
            ("heelr run deliver", vec!["worker"]),
            ("heelr run done", vec!["drover"]),
            ("heelr news read", vec!["drover"]),
            ("heelr news wait", vec!["drover"]),
            (
                "heelr start",
                vec!["drover", "worker", "reviewer", "verifier", "reflector"]
            ),
            ("heelr review start --include", vec!["the engineer"]),
            ("heelr review finding", vec!["reviewer"]),
            ("heelr review vote", vec!["verifier"]),
            ("heelr review done", vec!["reviewer"]),
            ("heelr review reply", vec!["worker"]),
            ("heelr review comment", vec!["the engineer"]),
            ("heelr review ask", vec!["the engineer"]),
            ("heelr review decide", vec!["the engineer", "drover"]),
            ("heelr review open", vec!["the engineer"]),
            ("heelr review send", vec!["the engineer"]),
            ("heelr review approve", vec!["the engineer"]),
            ("heelr pr review", vec!["the engineer"]),
            ("heelr pr remove", vec!["the engineer"]),
            ("heelr pr pushed", vec!["the engineer"]),
            ("heelr reflect", vec!["the engineer", "drover"]),
            ("heelr reflect show", vec!["the engineer", "drover"]),
            ("heelr reflect suggest", vec!["reflector"]),
            ("heelr reflect done", vec!["reflector"]),
            ("heelr settings set", vec!["the engineer"]),
            ("heelr settings unset", vec!["the engineer"]),
            ("heelr demo --set", vec!["the engineer"]),
            ("heelr watch", vec!["watch"]),
        ]
    );
}

#[test]
fn check_runs_each_agents_command_in_a_terminal_of_its_role() {
    for (command, needs) in agents() {
        for role in needs {
            let hc = with_role(Some(role.as_str()));

            let checked = check(&hc, command, None);

            assert_eq!(
                checked.ok().flatten().as_ref(),
                Some(role),
                "{command:?} as {role:?}"
            );
        }
    }
}

#[test]
fn check_refuses_each_agents_command_in_a_terminal_with_no_role() {
    for (command, _) in agents() {
        let hc = with_role(None);

        let checked = check(&hc, command, None);

        let error = checked.expect_err(command.name());
        assert_eq!(error.to_string(), refusal(command, None), "{command:?}");
    }
}

#[test]
fn check_refuses_each_agents_command_outside_an_hc_terminal() {
    for (command, _) in agents() {
        let hc = FakeHc::default();

        let checked = check(&hc, command, None);

        let error = checked.expect_err(command.name());
        assert_eq!(error.to_string(), refusal(command, None), "{command:?}");
    }
}

#[test]
fn check_refuses_each_agents_command_in_a_terminal_of_every_other_role() {
    for (command, needs) in agents() {
        let others = ROLES.iter().filter(|role| !needs.contains(role));
        for role in others.chain(&[Role::Other("tester".to_string())]) {
            let hc = with_role(Some(role.as_str()));

            let checked = check(&hc, command, None);

            let error = checked.expect_err(command.name());
            let expected = refusal(command, Some(role.clone()));
            assert_eq!(error.to_string(), expected, "{command:?} as {role:?}");
        }
    }
}

#[test]
fn check_runs_each_engineers_command_in_a_terminal_with_no_role() {
    for command in engineers() {
        let hc = with_role(None);

        let checked = check(&hc, command, None);

        assert_eq!(checked.ok(), Some(None), "{command:?}");
    }
}

#[test]
fn check_runs_each_engineers_command_outside_an_hc_terminal() {
    for command in engineers() {
        let hc = FakeHc::default();

        let checked = check(&hc, command, None);

        assert_eq!(checked.ok(), Some(None), "{command:?}");
    }
}

#[test]
fn check_refuses_each_engineers_command_in_a_terminal_with_any_role() {
    for command in engineers() {
        for role in ROLES.iter().chain(&[Role::Other("tester".to_string())]) {
            let hc = with_role(Some(role.as_str()));

            let checked = check(&hc, command, None);

            let error = checked.expect_err(command.name());
            let expected = engineers_refusal(command, role.clone());
            assert_eq!(error.to_string(), expected, "{command:?} as {role:?}");
        }
    }
}

#[test]
fn check_runs_each_engineers_command_for_the_fake_demos_drover() {
    let demo = fake_demo();
    for command in engineers() {
        let hc = demo_drover(FAKE_DEMO_SPACE, "1700");

        let checked = check(&hc, command, Some(&demo));

        assert_eq!(checked.ok(), Some(Some(Role::Drover)), "{command:?}");
    }
}

#[test]
fn check_tells_the_fake_demos_drover_from_one_that_records_what_the_engineer_said() {
    let demo = fake_demo();
    let stands_in = demo_drover(FAKE_DEMO_SPACE, "1700");
    let drover = with_role(Some("drover"));

    let engineer = check(&stands_in, Command::ReviewDecide, Some(&demo));
    let relays = check(&drover, Command::ReviewDecide, Some(&demo));

    assert_eq!(engineer.ok(), Some(None));
    assert_eq!(relays.ok(), Some(Some(Role::Drover)));
}

#[test]
fn check_refuses_the_engineers_command_for_a_drover_in_another_space() {
    let demo = fake_demo();
    let hc = with_role(Some("drover"));

    let checked = check(&hc, Command::ReviewSend, Some(&demo));

    let error = checked.expect_err("a drover in sp1");
    let expected = engineers_refusal(Command::ReviewSend, Role::Drover);
    assert_eq!(error.to_string(), expected);
}

#[test]
fn check_refuses_the_engineers_command_for_a_drover_that_names_the_demos_space() {
    let demo = fake_demo();
    let hc = demo_drover("sp1", "1700");

    let checked = check(&hc, Command::ReviewSend, Some(&demo));

    let error = checked.expect_err("a drover in sp1 with the demo's label");
    let expected = engineers_refusal(Command::ReviewSend, Role::Drover);
    assert_eq!(error.to_string(), expected);
}

#[test]
fn check_refuses_the_engineers_command_for_an_earlier_demos_drover() {
    let demo = fake_demo();
    let hc = demo_drover(FAKE_DEMO_SPACE, "1600");

    let checked = check(&hc, Command::ReviewSend, Some(&demo));

    let error = checked.expect_err("a drover of the demo that started at 1600");
    let expected = engineers_refusal(Command::ReviewSend, Role::Drover);
    assert_eq!(error.to_string(), expected);
}

#[test]
fn check_refuses_the_engineers_command_for_a_demo_drover_with_real_agents() {
    let demo = Demo {
        fake: false,
        ..fake_demo()
    };
    let hc = demo_drover(FAKE_DEMO_SPACE, "1700");

    let checked = check(&hc, Command::ReviewSend, Some(&demo));

    let error = checked.expect_err("a real demo's drover");
    let expected = engineers_refusal(Command::ReviewSend, Role::Drover);
    assert_eq!(error.to_string(), expected);
}

#[test]
fn check_refuses_the_engineers_command_for_a_demo_worker() {
    let demo = fake_demo();
    let hc = in_terminal(&[
        (SPACE_LABEL, FAKE_DEMO_SPACE),
        (ROLE_LABEL, "worker"),
        (DEMO_LABEL, "1700"),
    ]);

    let checked = check(&hc, Command::ReviewSend, Some(&demo));

    let error = checked.expect_err("the demo's worker");
    let expected = engineers_refusal(Command::ReviewSend, Role::Worker);
    assert_eq!(error.to_string(), expected);
}

#[test]
fn wrong_role_names_the_role_a_worker_command_needs_and_the_role_it_found() {
    let error = refusal(Command::RunStatus, Some(Role::Reviewer));

    assert_eq!(
        error,
        "`heelr run status` runs only in a terminal whose `heelr.role` is `worker`, and this terminal's is `reviewer`"
    );
}

#[test]
fn wrong_role_says_run_done_is_the_drovers_when_a_worker_runs_it() {
    let error = refusal(Command::RunDone, Some(Role::Worker));

    assert_eq!(
        error,
        "`heelr run done` runs only in a terminal whose `heelr.role` is `drover`, and this terminal's is `worker`"
    );
}

#[test]
fn wrong_role_names_the_role_a_reviewer_command_needs_and_says_when_it_found_none() {
    let error = refusal(Command::ReviewFinding, None);

    assert_eq!(
        error,
        "`heelr review finding` runs only in a terminal whose `heelr.role` is `reviewer`, and this terminal has none"
    );
}

#[test]
fn check_refuses_a_reviewers_command_in_an_older_reviewers_terminal_naming_the_older_watcher() {
    let commands = [
        Command::ReviewFinding,
        Command::ReviewDone,
        Command::ReviewVote,
    ];
    for command in commands {
        for older in OLDER_REVIEWER_ROLES {
            let hc = with_role(Some(older));

            let checked = check(&hc, command, None);

            let error = checked.expect_err(command.name());
            assert_matches!(
                error,
                Error::OlderRole { .. },
                "{command:?} as {older}: {error:#}"
            );
            let error = error.to_string();
            assert!(
                error.contains("runs an older heelr"),
                "{command:?} as {older}: {error:#}"
            );
        }
    }
}

#[test]
fn older_role_names_the_role_it_needs_the_role_it_found_and_how_to_restart_the_watcher() {
    let error = Error::OlderRole {
        command: Command::ReviewDone.name(),
        needs: &[Role::Reviewer],
        found: Role::from("security"),
    };

    assert_eq!(
        error.to_string(),
        "`heelr review done` runs only in a terminal whose `heelr.role` is `reviewer`, and this terminal's is `security`, from a watcher that runs an older heelr: ask the engineer to restart the watcher with `heelr down`, then `heelr up`, and record your findings again when it asks"
    );
}

#[test]
fn check_refuses_an_unknown_role_without_naming_an_older_watcher() {
    let hc = with_role(Some("tester"));

    let checked = check(&hc, Command::ReviewDone, None);

    assert_matches!(checked, Err(Error::WrongRole { .. }));
}

#[test]
fn engineers_command_says_it_is_the_engineers_and_names_the_role_it_found() {
    let error = engineers_refusal(Command::ReviewSend, Role::Worker);

    assert_eq!(
        error,
        "`heelr review send` is the engineer's: it runs only in a terminal with no `heelr.role`, and this terminal's is `worker`"
    );
}

#[test]
fn check_runs_reflect_and_its_show_in_the_engineers_terminal_and_the_drovers() {
    for command in [Command::Reflect, Command::ReflectShow] {
        for (role, expected) in [(None, None), (Some("drover"), Some(Role::Drover))] {
            let hc = with_role(role);

            let checked = check(&hc, command, None);

            assert_eq!(checked.ok(), Some(expected), "{command:?} as {role:?}");
        }
    }
}

#[test]
fn check_runs_reflect_outside_an_hc_terminal() {
    let hc = FakeHc::default();

    let checked = check(&hc, Command::Reflect, None);

    assert_eq!(checked.ok(), Some(None));
}

#[test]
fn check_refuses_reflect_and_its_show_in_a_terminal_of_every_other_role() {
    let commands = [
        (Command::Reflect, "heelr reflect"),
        (Command::ReflectShow, "heelr reflect show"),
    ];
    for (command, name) in commands {
        let others = ROLES.iter().filter(|role| **role != Role::Drover);
        for role in others.chain(&[Role::Other("tester".to_string())]) {
            let hc = with_role(Some(role.as_str()));

            let checked = check(&hc, command, None);

            let error = checked.expect_err(role.as_str());
            let expected = Error::EngineerOrRole {
                command: name,
                needs: &[Role::Drover],
                found: role.clone(),
            }
            .to_string();
            assert_eq!(error.to_string(), expected, "{name} as {role:?}");
        }
    }
}

#[test]
fn engineer_or_role_says_who_runs_reflect_and_names_the_role_it_found() {
    let error = Error::EngineerOrRole {
        command: "heelr reflect",
        needs: &[Role::Drover],
        found: Role::Worker,
    };

    assert_eq!(
        error.to_string(),
        "`heelr reflect` runs only in the engineer's terminal, which has no `heelr.role`, or in one whose `heelr.role` is `drover`, and this terminal's is `worker`"
    );
}
