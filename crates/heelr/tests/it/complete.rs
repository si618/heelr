//! Runs the built `heelr` as a shell does when Tab is pressed.

use std::fs;
use std::process::Command;

use crate::common::HEELR;

/// What `heelr` prints with `variable` set to `fish`, given `args`.
fn heelr(variable: &str, args: &[&str]) -> String {
    heelr_in(variable, args, &[])
}

/// [`heelr`], with `env` set as well.
fn heelr_in(variable: &str, args: &[&str], env: &[(&str, &std::path::Path)]) -> String {
    let mut command = Command::new(HEELR);
    command
        .env_remove("HEELR_COMPLETE")
        .env_remove("COMPLETE")
        .env(variable, "fish")
        .args(args);
    for (name, value) in env {
        command.env(name, value);
    }
    let output = command.output().unwrap();
    assert!(output.status.success(), "{output:?}");
    String::from_utf8(output.stdout).unwrap()
}

/// The words fish is offered, in order of the alphabet, without their descriptions.
fn offered(words: &[&str]) -> Vec<String> {
    let args: Vec<&str> = ["--", "heelr"].iter().chain(words).copied().collect();
    let printed = heelr("HEELR_COMPLETE", &args);
    let mut offered: Vec<String> = printed
        .lines()
        .filter_map(|line| line.split('\t').next())
        .map(String::from)
        .collect();
    offered.sort();
    offered
}

#[test]
fn heelr_prints_the_script_that_registers_it_with_a_shell() {
    let variable = "HEELR_COMPLETE";

    let script = heelr(variable, &[]);

    assert!(script.contains("HEELR_COMPLETE=fish"), "{script}");
    assert!(script.contains("complete "), "{script}");
}

#[test]
fn heelr_offers_the_subcommands_that_match_what_was_typed() {
    let typed = ["r"];

    let offered = offered(&typed);

    assert_eq!(offered, ["reflect", "report", "review", "reviewer", "run"]);
}

#[test]
fn heelr_offers_the_options_of_a_nested_subcommand() {
    let typed = ["run", "start", "--b"];

    let offered = offered(&typed);

    assert_eq!(offered, ["--brief"]);
}

#[test]
fn heelr_runs_its_command_when_another_programs_variable_is_set() {
    let variable = "COMPLETE";

    let printed = heelr(variable, &["--version"]);

    assert_eq!(printed.trim(), concat!("heelr ", env!("CARGO_PKG_VERSION")));
}

#[test]
fn heelr_offers_the_playbooks_in_its_config_folder_for_up_playbook() {
    let config = tempfile::tempdir().unwrap();
    let playbooks = config.path().join("playbooks");
    fs::create_dir_all(&playbooks).unwrap();
    fs::write(playbooks.join("lean.md"), "---\ndescription: Lean\n---\n").unwrap();
    fs::write(playbooks.join("lab.md"), "# Lab\n").unwrap();
    fs::write(playbooks.join("spec.md"), "# Spec\n").unwrap();
    let args = ["--", "heelr", "up", "--playbook", "l"];

    let printed = heelr_in("HEELR_COMPLETE", &args, &[("HEELR_CONFIG", config.path())]);

    let mut offered: Vec<&str> = printed.lines().collect();
    offered.sort_unstable();
    assert_eq!(offered, ["lab", "lean\tLean"]);
}
