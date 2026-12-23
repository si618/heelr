//! The other machines: one with another version, one `hc` doesn't reach, and a listing
//! that fails.

use super::*;

#[test]
fn report_warns_of_a_machine_with_another_hc_version_and_names_the_update() {
    let install = FakeInstall {
        machines: vec![
            ("windows", "connected", Some(TESTED_VERSIONS[0])),
            ("vps", "connected", Some("0.1.2")),
        ],
        ..healthy()
    };

    let report = report(&install);

    let machines = check(&report, "hc-machines");
    assert_eq!(machines.outcome, Outcome::Warn);
    assert_eq!(
        machines.summary,
        format!(
            "hc is {} here and 0.1.2 on the machine vps",
            TESTED_VERSIONS[0]
        )
    );
    assert_eq!(machines.fix.as_deref(), Some("hc machine update vps"));
    assert!(report.ok, "a warning doesn't fail the report");
}

#[test]
fn report_warns_of_a_machine_hc_does_not_reach_and_asks_it_nothing() {
    let install = FakeInstall {
        machines: vec![("vps", "needs_login", None)],
        heelr: vec![],
        mods: vec![],
        ..healthy()
    };

    let report = report(&install);

    let machines = check(&report, "hc-machines");
    assert_eq!(machines.outcome, Outcome::Warn);
    assert_eq!(
        machines.summary,
        "hc doesn't reach the machine vps: it's needs_login"
    );
    assert_eq!(machines.fix.as_deref(), Some("hc machine login vps"));
    assert_eq!(
        check(&report, "cli-reach").summary,
        "no other machine to start heelr on"
    );
}

#[test]
fn report_passes_an_install_with_no_other_machine_and_the_mod_on_this_one() {
    let install = FakeInstall {
        machines: vec![],
        heelr: vec![],
        mods: vec![(None, LOGIC)],
        ..healthy()
    };

    let report = report(&install);

    assert_eq!(
        check(&report, "hc-machines").summary,
        "hc knows no other machine"
    );
    assert_eq!(check(&report, "cli-reach").outcome, Outcome::Ok);
    assert_eq!(
        check(&report, "mods").summary,
        "the heelr mod works with this heelr"
    );
}

#[test]
fn report_warns_of_a_machine_where_heelr_does_not_start() {
    let install = FakeInstall {
        heelr: vec![],
        ..healthy()
    };

    let report = report(&install);

    let reach = check(&report, "cli-reach");
    assert_eq!(reach.outcome, Outcome::Warn);
    assert_eq!(
        reach.summary,
        "heelr doesn't start through hc on the machine windows, so a space there shows no panel: `hc exec` failed: cannot start heelr"
    );
    assert_eq!(
        reach.fix.as_deref(),
        Some("run `just install-cli` on windows, if spaces live there")
    );
}

#[test]
fn report_warns_of_a_machine_with_another_heelr_version() {
    let install = FakeInstall {
        heelr: vec![("windows", "heelr 9.9.9\n".to_string())],
        ..healthy()
    };

    let report = report(&install);

    let reach = check(&report, "cli-reach");
    assert_eq!(reach.outcome, Outcome::Warn);
    assert_eq!(
        reach.summary,
        format!(
            "heelr is {} here and `heelr 9.9.9` on the machine windows",
            stamp::version()
        )
    );
}

#[test]
fn report_warns_that_heelr_was_started_nowhere_when_the_machines_are_not_listed() {
    let install = FakeInstall {
        unlisted: true,
        ..healthy()
    };

    let report = report(&install);

    let reach = check(&report, "cli-reach");
    assert_eq!(reach.outcome, Outcome::Warn);
    assert_eq!(
        reach.summary,
        "the other machines weren't listed, so heelr wasn't started on any"
    );
    assert_eq!(reach.fix.as_deref(), Some("hc machine ls"));
}

#[test]
fn report_warns_of_no_mod_and_says_the_machines_are_not_listed() {
    let install = FakeInstall {
        unlisted: true,
        ..healthy()
    };

    let report = report(&install);

    let mods = check(&report, "mods");
    assert_eq!(mods.outcome, Outcome::Warn);
    assert_eq!(
        mods.summary,
        "no heelr mod is in a Herdr app home on this machine, and the other machines weren't listed"
    );
}

#[test]
fn report_warns_of_a_current_mod_here_when_the_machines_are_not_listed() {
    let install = FakeInstall {
        unlisted: true,
        mods: vec![(None, LOGIC)],
        ..healthy()
    };

    let report = report(&install);

    let mods = check(&report, "mods");
    assert_eq!(mods.outcome, Outcome::Warn);
    assert_eq!(
        mods.summary,
        format!(
            "{}, and the other machines weren't listed",
            reads_own("this machine")
        )
    );
    assert_eq!(mods.fix.as_deref(), Some("hc machine ls"));
}

#[test]
fn report_warns_of_every_machine_that_needs_something() {
    let install = FakeInstall {
        machines: vec![
            ("vps", "needs_login", None),
            ("windows", "connected", Some("0.1.2")),
        ],
        ..healthy()
    };

    let report = report(&install);

    let machines = check(&report, "hc-machines");
    assert_eq!(machines.outcome, Outcome::Warn);
    assert_eq!(
        machines.summary,
        format!(
            "hc doesn't reach the machine vps: it's needs_login; hc is {} here and 0.1.2 on the machine windows",
            TESTED_VERSIONS[0]
        )
    );
    assert_eq!(
        machines.fix.as_deref(),
        Some("hc machine login vps, then hc machine update windows")
    );
}

#[test]
fn check_reach_warns_of_a_machine_with_the_same_version_from_another_commit() {
    let reach = [("windows", Ok("heelr 0.0.0 (abc1234)\n".to_string()))];

    let checked = check_reach("0.0.0 (d5ce815)", Some(&reach));

    assert_eq!(checked.outcome, Outcome::Warn);
    assert_eq!(
        checked.summary,
        "heelr is 0.0.0 (d5ce815) here and `heelr 0.0.0 (abc1234)` on the machine windows"
    );
}

#[test]
fn check_reach_passes_a_machine_with_the_same_version_and_commit() {
    let reach = [("windows", Ok("heelr 0.0.0 (d5ce815)\n".to_string()))];

    let checked = check_reach("0.0.0 (d5ce815)", Some(&reach));

    assert_eq!(checked.outcome, Outcome::Ok);
}
