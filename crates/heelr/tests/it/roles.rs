//! Runs each command only an agent Heelr started runs in a terminal of another role, and in
//! one that isn't an `hc` terminal, and sees it refused before it does anything. Runs each
//! of the engineer's commands in an agent's terminal, and sees it refused, and in the
//! engineer's own, and sees it run.

use std::fs;
use std::path::Path;
use std::process::{Command, Output, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use crate::common::{HEELR, Herd, SPACE};

/// Each command, the arguments it needs, and the `heelr.role` it needs, as its error
/// names it.
const COMMANDS: [(&str, &[&str], &str); 9] = [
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
        "`reviewer`",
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
        "`reviewer`",
    ),
    (
        "heelr review reply",
        &[
            "review", "reply", "F1", "--fixed", "--note", "done", "--space", SPACE,
        ],
        "`worker`",
    ),
    (
        "heelr reflect suggest",
        &[
            "reflect",
            "suggest",
            "--target",
            "heelr",
            "--where",
            "a.txt",
            "--summary",
            "one",
            "--change",
            "two",
            "--learning",
            "L1",
        ],
        "`reflector`",
    ),
    ("heelr reflect done", &["reflect", "done"], "`reflector`"),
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

/// What `heelr <args>` did in `folder`, run as the terminal `address`, or outside `hc`.
fn run_as(herd: &Herd, address: Option<&str>, folder: &Path, args: &[&str]) -> Output {
    let mut command = herd.command(HEELR);
    command.current_dir(folder).args(args);
    if let Some(address) = address {
        command.env("HC_TERMINAL_ID", address);
    }
    ended(command)
}

/// What `heelr <args>` printed to its standard error, once it failed.
fn refused(herd: &Herd, address: Option<&str>, args: &[&str]) -> String {
    let output = run_as(herd, address, herd.home.path(), args);
    assert!(!output.status.success(), "{args:?}: {output:?}");
    String::from_utf8(output.stderr).unwrap()
}

#[test]
fn agent_commands_refuse_a_process_outside_any_hc_terminal() {
    let herd = Herd::start();

    for (name, args, needs) in COMMANDS {
        let error = refused(&herd, None, args);

        let expected = format!(
            "`{name}` runs only in a terminal whose `heelr.role` is {needs}, and this terminal has none"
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

/// Each of the engineer's commands, and the arguments it needs in a review that holds F1.
const ENGINEERS: [(&str, &[&str]); 6] = [
    (
        "heelr review start --include",
        &[
            "review",
            "start",
            "--include",
            "change.txt",
            "--space",
            SPACE,
        ],
    ),
    (
        "heelr review comment",
        &[
            "review",
            "comment",
            "--file",
            "change.txt",
            "--line",
            "1",
            "--body",
            "why one?",
            "--space",
            SPACE,
        ],
    ),
    (
        "heelr review ask",
        &["review", "ask", "--body", "why one?", "--space", SPACE],
    ),
    (
        "heelr review open",
        &["review", "open", "F1", "--space", SPACE],
    ),
    (
        "heelr review send",
        &["review", "send", "--seen", "none", "--space", SPACE],
    ),
    (
        "heelr review approve",
        &["review", "approve", "--seen", "none", "--space", SPACE],
    ),
];

/// A repository with a review of one round, whose reviewer recorded F1 on line 1.
fn reviewed(herd: &Herd) -> std::path::PathBuf {
    let work = herd.repository();
    fs::write(work.join("change.txt"), "one\n").unwrap();
    let start = herd.in_folder(&work, HEELR, &["review", "start", "--space", SPACE]);
    assert!(start.status.success(), "{start:?}");
    let reviewer = herd.terminal(&[("heelr.role", "reviewer")]);
    let finding = [
        "review",
        "finding",
        "--file",
        "change.txt",
        "--line",
        "1",
        "--severity",
        "must",
        "--summary",
        "one is never read",
        "--scenario",
        "a caller gets nothing",
        "--space",
        SPACE,
    ];
    let found = herd.as_terminal(&reviewer, &work, HEELR, &finding);
    assert!(found.status.success(), "{found:?}");
    work
}

/// Whether the role check let `heelr <args>` through: it succeeded, or it failed on what
/// comes after the check. A review that no run was delivered for has no worker to ask, and
/// `none` is no finish list's stamp.
fn let_through(name: &str, output: &Output) -> bool {
    let error = String::from_utf8_lossy(&output.stderr);
    output.status.success()
        || (name == "heelr review ask" && error.contains("so there's nobody to ask"))
        || error.contains("the review changed since you read its finish list")
}

#[test]
fn engineers_commands_refuse_a_workers_terminal() {
    let herd = Herd::start();
    let worker = herd.terminal(&[("herdr.space", SPACE), ("heelr.role", "worker")]);

    for (name, args) in ENGINEERS {
        let error = refused(&herd, Some(&worker), args);

        let expected = format!(
            "`{name}` is the engineer's: it runs only in a terminal with no `heelr.role`, and this terminal's is `worker`"
        );
        assert!(error.contains(&expected), "{name}: {error}");
    }
}

#[test]
fn engineers_commands_refuse_a_drover_outside_the_demos_space() {
    let herd = Herd::start();
    let drover = herd.terminal(&[("herdr.space", SPACE), ("heelr.role", "drover")]);

    for (name, args) in ENGINEERS {
        let error = refused(&herd, Some(&drover), args);

        let expected = format!(
            "`{name}` is the engineer's: it runs only in a terminal with no `heelr.role`, and this terminal's is `drover`"
        );
        assert!(error.contains(&expected), "{name}: {error}");
    }
}

#[test]
fn engineers_commands_run_outside_any_hc_terminal() {
    let herd = Herd::start();
    let work = reviewed(&herd);

    for (name, args) in ENGINEERS {
        let output = run_as(&herd, None, &work, args);

        assert!(let_through(name, &output), "{name}: {output:?}");
    }
}

#[test]
fn engineers_commands_run_in_a_terminal_with_no_role() {
    let herd = Herd::start();
    let work = reviewed(&herd);
    let engineer = herd.terminal(&[("herdr.space", SPACE)]);

    for (name, args) in ENGINEERS {
        let output = run_as(&herd, Some(&engineer), &work, args);

        assert!(let_through(name, &output), "{name}: {output:?}");
    }
}

#[test]
fn review_decide_takes_the_engineers_words_from_the_drover_and_refuses_every_other_agent() {
    let herd = Herd::start();
    let work = reviewed(&herd);
    let drover = herd.terminal(&[("herdr.space", SPACE), ("heelr.role", "drover")]);
    let decide = |terminal: Option<&str>, more: &[&str]| {
        let args = [&["review", "decide", "F1", "--space", SPACE], more].concat();
        run_as(&herd, terminal, &work, &args)
    };
    let refusal = |output: Output| {
        assert!(!output.status.success(), "{output:?}");
        String::from_utf8_lossy(&output.stderr).into_owned()
    };

    for role in ["worker", "reviewer", "verifier", "reflector"] {
        let agent = herd.terminal(&[("herdr.space", SPACE), ("heelr.role", role)]);
        let error = refusal(decide(
            Some(&agent),
            &["--fix", "--note", "y", "--passed-on"],
        ));
        assert!(
            error.contains(&format!("this terminal's is `{role}`")),
            "{role}: {error}"
        );
    }
    let takes = "in the drover's terminal, `heelr review decide` takes `--fix` or `--leave`";
    for wrong in [
        &["--fix"][..],
        &["--fix", "--note", " "],
        &["--undo"],
        &["--leave", "--note", "y", "--kind", "naming"],
        &["--fix", "--note", "y", "--answer", "0"],
    ] {
        let error = refusal(decide(Some(&drover), wrong));
        assert!(error.contains(takes), "{wrong:?}: {error}");
    }
    let error = refusal(decide(None, &["--fix", "--passed-on"]));
    assert!(
        error.contains("`--passed-on` is only for the drover's terminal"),
        "{error}"
    );

    let other = herd.terminal(&[("herdr.space", "sp-other"), ("heelr.role", "drover")]);
    let error = refusal(decide(Some(&other), &["--leave", "--note", "y"]));
    assert!(error.contains("sp-other"), "{error}");

    let recorded = decide(
        Some(&drover),
        &["--fix", "--note", "y, fix F1", "--passed-on"],
    );
    assert!(recorded.status.success(), "{recorded:?}");
}
