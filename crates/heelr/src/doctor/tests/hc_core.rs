//! `hc` and the core: where `hc` was found, its version, and whether the core answers.

use super::*;

#[test]
fn report_fails_and_skips_the_rest_when_hc_fails_to_start() {
    let install = FakeInstall {
        version: None,
        ..healthy()
    };

    let report = report(&install);

    assert_eq!(
        outcomes(&report),
        [
            ("hc-found", Outcome::Fail),
            ("hc-version", Outcome::Skipped),
            ("core-running", Outcome::Skipped),
            ("hc-machines", Outcome::Skipped),
            ("cli-reach", Outcome::Skipped),
            ("mods", Outcome::Skipped),
            ("review-mod", Outcome::Skipped),
            ("reavr-mod", Outcome::Skipped),
            ("layout", Outcome::Skipped),
            ("agent", Outcome::Skipped),
        ]
    );
    assert!(!report.ok);
    assert_eq!(
        report.checks[0].fix.as_deref(),
        Some("install herdr-core, then run `just install-cli`")
    );
}

#[test]
fn report_points_at_heelr_hc_when_the_named_program_fails_to_start() {
    let install = FakeInstall {
        found: Found::Named,
        version: None,
        ..healthy()
    };

    let report = report(&install);

    assert_eq!(
        report.checks[0].fix.as_deref(),
        Some("set HEELR_HC to the path of hc, or unset it")
    );
}

#[test]
fn report_warns_when_hc_is_found_on_path_and_heelr_is_nowhere_a_mod_looks() {
    let install = FakeInstall {
        found: Found::Path,
        ..healthy()
    };

    let report = report(&install);

    assert_eq!(report.checks[0].outcome, Outcome::Warn);
    assert_eq!(
        report.checks[0].summary,
        "hc is /opt/hc, found on PATH. heelr isn't beside it or in ~/.local/bin, so a mod might not find heelr"
    );
    assert_eq!(
        report.checks[0].fix.as_deref(),
        Some("run `just install-cli`")
    );
    assert!(report.ok, "a warning doesn't fail the report");
}

#[test]
fn report_warns_when_heelr_is_in_local_bin_and_the_core_cannot_start_hc() {
    let install = FakeInstall {
        found: Found::Path,
        heelr_in_local_bin: true,
        core_starts_hc: false,
        ..healthy()
    };

    let report = report(&install);

    assert_eq!(report.checks[0].outcome, Outcome::Warn);
    assert_eq!(
        report.checks[0].summary,
        "hc is /opt/hc, found on PATH, and heelr is in ~/.local/bin. The core didn't start hc by name, so a heelr that a mod starts might not find hc"
    );
    assert_eq!(
        report.checks[0].fix.as_deref(),
        Some("link or copy /opt/hc into /home/me/.cargo/bin, beside heelr")
    );
}

#[test]
fn report_names_no_folder_in_the_fix_when_the_system_gives_none() {
    let install = FakeInstall {
        found: Found::Path,
        heelr_in_local_bin: true,
        heelr_folder: None,
        core_starts_hc: false,
        ..healthy()
    };

    let report = report(&install);

    assert_eq!(
        report.checks[0].fix.as_deref(),
        Some("link or copy /opt/hc into the folder heelr runs from")
    );
}

#[test]
fn report_accepts_an_hc_on_path_when_heelr_is_in_local_bin() {
    let install = FakeInstall {
        found: Found::Path,
        heelr_in_local_bin: true,
        ..healthy()
    };

    let report = report(&install);

    assert_eq!(report.checks[0].outcome, Outcome::Ok);
    assert_eq!(
        report.checks[0].summary,
        "hc and heelr are where the mods look: /opt/hc, ~/.local/bin"
    );
    assert_eq!(report.checks[0].fix, None);
}

#[test]
fn report_warns_when_a_terminal_does_not_find_the_agent() {
    let install = FakeInstall {
        finds_claude: false,
        ..healthy()
    };

    let report = report(&install);

    let agent = report.checks.iter().find(|check| check.id == "agent");
    let agent = agent.unwrap();
    assert_eq!(agent.outcome, Outcome::Warn);
    assert_eq!(
        agent.summary,
        "a terminal doesn't find `claude`, the agent Heelr starts: `hc exec` failed: cannot start claude"
    );
    assert!(agent.fix.as_deref().unwrap().contains("install `claude`"));
    assert!(report.ok);
    // `just install-templates` finds this warning by its words.
    let justfile = include_str!("../../../../../justfile");
    assert!(justfile.contains("grep -A 1 \"a terminal doesn't find\""));
}

#[test]
fn report_accepts_an_hc_that_heelr_hc_names() {
    let install = FakeInstall {
        found: Found::Named,
        ..healthy()
    };

    let report = report(&install);

    assert_eq!(report.checks[0].outcome, Outcome::Ok);
    assert_eq!(
        report.checks[0].summary,
        "hc is /opt/hc, which HEELR_HC names"
    );
}

#[test]
fn report_fails_when_the_core_gives_no_answer() {
    let install = FakeInstall {
        core_version: None,
        ..healthy()
    };

    let report = report(&install);

    assert_eq!(report.checks[2].outcome, Outcome::Fail);
    assert_eq!(report.checks[2].fix.as_deref(), Some("hc server start"));
    assert!(!report.ok);
}

#[test]
fn report_fails_when_hc_started_a_stopped_core_to_answer() {
    let install = FakeInstall {
        uptime_ms: Some(JUST_STARTED_MS - 1),
        ..healthy()
    };

    let report = report(&install);

    assert_eq!(report.checks[2].outcome, Outcome::Fail);
    assert_eq!(
        report.checks[2].summary,
        "the core was stopped. hc started it to answer, 999 ms ago"
    );
    assert_eq!(
        report.checks[2].fix.as_deref(),
        Some("run `heelr status` to see which terminals are left")
    );
    assert!(!report.ok);
}

#[test]
fn report_passes_a_core_that_gives_no_uptime() {
    let install = FakeInstall {
        uptime_ms: None,
        ..healthy()
    };

    let report = report(&install);

    assert_eq!(report.checks[2].outcome, Outcome::Ok);
}

#[test]
fn report_warns_when_the_core_runs_another_version_than_hc() {
    let install = FakeInstall {
        core_version: Some("0.1.20"),
        ..healthy()
    };

    let report = report(&install);

    assert_eq!(report.checks[2].outcome, Outcome::Warn);
    assert_eq!(report.checks[2].fix.as_deref(), Some("hc server restart"));
}

#[test]
fn check_version_tells_an_older_hc_to_update_to_the_newest_tested_version() {
    let check = check_version("0.1.9", &["0.1.21", "0.1.100"]);

    assert_eq!(check.outcome, Outcome::Warn);
    assert_eq!(check.fix.as_deref(), Some("hc update --version 0.1.100"));
}

#[test]
fn check_version_tells_a_newer_hc_to_update_heelr() {
    let check = check_version("0.2.0", &["0.1.21"]);

    assert_eq!(check.outcome, Outcome::Warn);
    assert_eq!(
        check.fix.as_deref(),
        Some("update Heelr, then run `just install-cli`")
    );
    assert_eq!(
        check.summary,
        "hc 0.2.0 isn't a version Heelr was tested against (0.1.21)"
    );
}
