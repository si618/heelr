//! Runs the built `heelr --skill` as an agent does, on a machine with no `hc`.

use std::process::Command;

use crate::common::HEELR;

#[test]
fn heelr_prints_the_manual_without_hc_or_a_space() {
    let mut heelr = Command::new(HEELR);
    heelr.env_clear().arg("--skill");

    let output = heelr.output().unwrap();

    assert!(output.status.success(), "{output:?}");
    let printed = String::from_utf8(output.stdout).unwrap();
    assert!(printed.starts_with("# heelr manual\n"), "{printed}");
    assert!(printed.ends_with("don't run it.\n"), "{printed}");
    assert_eq!(output.stderr, b"");
}

#[test]
fn heelr_help_tells_an_agent_to_read_the_manual() {
    let mut heelr = Command::new(HEELR);
    heelr.arg("--help");

    let output = heelr.output().unwrap();

    let printed = String::from_utf8(output.stdout).unwrap();
    assert!(
        printed.ends_with("Agent? Run: heelr --skill\n"),
        "{printed}"
    );
}
