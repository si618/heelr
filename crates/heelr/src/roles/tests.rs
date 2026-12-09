use super::*;
use crate::hc::fake::{FakeHc, terminal};
use crate::hc::{ROLE_LABEL, SPACE_LABEL};

const ROLES: [Role; 7] = [
    Role::Drover,
    Role::Worker,
    Role::Reviewer,
    Role::Security,
    Role::Adversary,
    Role::Verifier,
    Role::Watch,
];

/// This process runs in terminal `t2` of space `sp1`, whose `heelr.role` is `role`.
fn in_terminal(role: Option<&str>) -> FakeHc {
    let mut labels = vec![(SPACE_LABEL, "sp1")];
    labels.extend(role.map(|role| (ROLE_LABEL, role)));
    FakeHc {
        own_address: Some("t2".to_string()),
        terminals: vec![terminal("t2", &labels)],
        ..FakeHc::default()
    }
}

/// The error `command` gives in a terminal whose role is `found`.
fn refusal(command: AgentCommand, found: Option<Role>) -> String {
    Error::WrongRole {
        command: command.name(),
        needs: command.roles(),
        found,
    }
    .to_string()
}

#[test]
fn roles_follow_the_table_each_command_is_built_for() {
    let table: Vec<(&str, Vec<&str>)> = AgentCommand::ALL
        .iter()
        .map(|command| {
            let roles = command.roles().iter().map(Role::as_str).collect();
            (command.name(), roles)
        })
        .collect();

    assert_eq!(
        table,
        [
            ("heelr run status", vec!["worker"]),
            ("heelr run deliver", vec!["worker"]),
            (
                "heelr review finding",
                vec!["reviewer", "security", "adversary"]
            ),
            ("heelr review vote", vec!["verifier"]),
            (
                "heelr review done",
                vec!["reviewer", "security", "adversary"]
            ),
            ("heelr review reply", vec!["worker"]),
            ("heelr watch", vec!["watch"]),
        ]
    );
}

#[test]
fn check_runs_each_command_in_a_terminal_of_its_role() {
    for command in AgentCommand::ALL {
        for role in command.roles() {
            let hc = in_terminal(Some(role.as_str()));

            let checked = check(&hc, command);

            assert_eq!(checked.ok().as_ref(), Some(role), "{command:?} as {role:?}");
        }
    }
}

#[test]
fn check_refuses_each_command_in_a_terminal_with_no_role() {
    for command in AgentCommand::ALL {
        let hc = in_terminal(None);

        let checked = check(&hc, command);

        let error = checked.expect_err(command.name());
        assert_eq!(error.to_string(), refusal(command, None), "{command:?}");
    }
}

#[test]
fn check_refuses_each_command_outside_an_hc_terminal() {
    for command in AgentCommand::ALL {
        let hc = FakeHc::default();

        let checked = check(&hc, command);

        let error = checked.expect_err(command.name());
        assert_eq!(error.to_string(), refusal(command, None), "{command:?}");
    }
}

#[test]
fn check_refuses_each_command_in_a_terminal_of_every_other_role() {
    for command in AgentCommand::ALL {
        let others = ROLES.iter().filter(|role| !command.roles().contains(role));
        for role in others.chain(&[Role::Other("tester".to_string())]) {
            let hc = in_terminal(Some(role.as_str()));

            let checked = check(&hc, command);

            let error = checked.expect_err(command.name());
            let expected = refusal(command, Some(role.clone()));
            assert_eq!(error.to_string(), expected, "{command:?} as {role:?}");
        }
    }
}

#[test]
fn wrong_role_names_the_role_a_worker_command_needs_and_the_role_it_found() {
    let error = refusal(AgentCommand::RunStatus, Some(Role::Reviewer));

    assert_eq!(
        error,
        "`heelr run status` runs only in a terminal whose `heelr.role` is `worker`, and this terminal's is `reviewer`"
    );
}

#[test]
fn wrong_role_lists_each_reviewer_role_and_says_when_it_found_none() {
    let error = refusal(AgentCommand::ReviewFinding, None);

    assert_eq!(
        error,
        "`heelr review finding` runs only in a terminal whose `heelr.role` is `reviewer`, `security`, or `adversary`, and this terminal has none: only an agent Heelr started runs it"
    );
}
