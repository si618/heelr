//! Runs each command only an agent Heelr started runs in a terminal of another role, and in
//! one that isn't an `hc` terminal, and sees it refused before it does anything.

use std::process::{Command, Output, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use crate::common::{HEELR, Herd, SPACE};

/// Each command, the arguments it needs, and the `heelr.role` it needs, as its error
/// names it.
const COMMANDS: [(&str, &[&str], &str); 7] = [
    (
        "heelr run status",
        &["run", "status", "wrote a step", "--done", "20"],
        "`worker`",
    ),
    (
        "heelr run deliver",
        &["run", "deliver", "wrote it"],
        "`worker`",
    ),
    (
        "heelr review finding",
        &[
            "review",
            "finding",
            "--file",
            "a.txt",
            "--line",
            "1",
            "--severity",
            "must",
            "--summary",
            "one",
            "--scenario",
            "two",
            "--space",
            SPACE,
        ],
        "`reviewer`, `security`, or `adversary`",
    ),
    (
        "heelr review vote",
        &[
            "review",
            "vote",
            "F1",
            "--real",
            "--reason",
            "traced it",
            "--space",
            SPACE,
        ],
        "`verifier`",
    ),
    (
        "heelr review done",
        &["review", "done", "--space", SPACE],
        "`reviewer`, `security`, or `adversary`",
    ),
    (
        "heelr review reply",
        &[
            "review", "reply", "F1", "--fixed", "--note", "done", "--space", SPACE,
        ],
        "`worker`",
    ),
    ("heelr watch", &["watch", "--space", SPACE], "`watch`"),
];

/// What `command` printed, once it ended. A command the check lets through, such as
/// `heelr watch`, might never end, so after 30 seconds it's stopped and the test fails.
fn ended(mut command: Command) -> Output {
    let mut child = command
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let start = Instant::now();
    while child.try_wait().unwrap().is_none() {
        if start.elapsed() > Duration::from_secs(30) {
            child.kill().unwrap();
            panic!("{command:?} didn't end within 30 seconds");
        }
        thread::sleep(Duration::from_millis(50));
    }
    child.wait_with_output().unwrap()
}

/// What `heelr <args>` printed to its standard error, once it failed.
fn refused(herd: &Herd, address: Option<&str>, args: &[&str]) -> String {
    let mut command = herd.command(HEELR);
    command.args(args);
    if let Some(address) = address {
        command.env("HC_TERMINAL_ID", address);
    }
    let output = ended(command);
    assert!(!output.status.success(), "{args:?}: {output:?}");
    String::from_utf8(output.stderr).unwrap()
}

#[test]
fn agent_commands_refuse_a_process_outside_any_hc_terminal() {
    let herd = Herd::start();

    for (name, args, needs) in COMMANDS {
        let error = refused(&herd, None, args);

        let expected = format!(
            "`{name}` runs only in a terminal whose `heelr.role` is {needs}, and this terminal has none: only an agent Heelr started runs it"
        );
        assert!(error.contains(&expected), "{name}: {error}");
    }
}

#[test]
fn agent_commands_refuse_a_terminal_with_no_role() {
    let herd = Herd::start();
    let engineer = herd.terminal(&[("herdr.space", SPACE)]);

    for (name, args, needs) in COMMANDS {
        let error = refused(&herd, Some(&engineer), args);

        let expected = format!(
            "`{name}` runs only in a terminal whose `heelr.role` is {needs}, and this terminal has none"
        );
        assert!(error.contains(&expected), "{name}: {error}");
    }
}

#[test]
fn agent_commands_refuse_a_drovers_terminal() {
    let herd = Herd::start();
    let drover = herd.terminal(&[("herdr.space", SPACE), ("heelr.role", "drover")]);

    for (name, args, needs) in COMMANDS {
        let error = refused(&herd, Some(&drover), args);

        let expected = format!(
            "`{name}` runs only in a terminal whose `heelr.role` is {needs}, and this terminal's is `drover`"
        );
        assert!(error.contains(&expected), "{name}: {error}");
    }
}
