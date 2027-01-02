//! The checks of one space: its drover and its watcher, and a demo it runs.

use super::*;
use crate::error::Error;

fn entry(address: &str, role: Option<&str>) -> Entry {
    Entry {
        review_news: None,
        review_line: None,
        address: address.to_string(),
        agent: None,
        model: None,
        status: None,
        message: None,
        kind: None,
        cwd: None,
        role: role.map(Role::from),
        reviewer: None,
        reviewer_title: None,
        run: None,
        reviews: None,
        works_on: None,
        progress: None,
        delivery: None,
        own: false,
        turns: 0,
        space_name: None,
    }
}

/// The entry as the Herdr app shows it, in a tab of the space it calls `name`.
fn shown(address: &str, role: Option<&str>, name: &str) -> Entry {
    Entry {
        space_name: Some(name.to_string()),
        ..entry(address, role)
    }
}

#[test]
fn with_space_passes_a_space_with_a_drover_and_a_watcher() {
    // The app shows the drover in a tab, and the watcher in none.
    let live = [
        entry("t2", Some("watch")),
        shown("t1", Some("drover"), "Heelr"),
    ];

    let report = with_space(report(&healthy()), "sp1", Ok(&live));

    let space = check(&report, "space");
    assert_eq!(space.outcome, Outcome::Ok);
    assert_eq!(space.summary, "space Heelr has a drover and a watcher");
}

#[test]
fn with_space_fails_a_drover_without_a_watcher() {
    let live = [entry("t1", Some("drover")), entry("t3", Some("worker"))];

    let report = with_space(report(&healthy()), "sp1", Ok(&live));

    let space = check(&report, "space");
    assert_eq!(space.outcome, Outcome::Fail);
    assert_eq!(space.fix.as_deref(), Some("heelr up"));
    assert!(!report.ok);
}

#[test]
fn with_space_warns_of_a_watcher_without_a_drover() {
    let report = with_space(report(&healthy()), "sp1", Ok(&[entry("t2", Some("watch"))]));

    let space = check(&report, "space");
    assert_eq!(space.outcome, Outcome::Warn);
    assert_eq!(space.fix.as_deref(), Some("heelr up"));
    assert!(report.ok);
}

#[test]
fn with_space_passes_a_space_that_has_neither() {
    let report = with_space(report(&healthy()), "sp1", Ok(&[shown("t3", None, "Heelr")]));

    let space = check(&report, "space");
    assert_eq!(space.outcome, Outcome::Ok);
    assert_eq!(
        space.summary,
        "space Heelr has no drover: `heelr up` starts one"
    );
    assert_eq!(space.fix, None);
}

#[test]
fn with_space_gives_the_id_when_no_terminal_has_the_spaces_name() {
    let report = with_space(report(&healthy()), "sp1", Ok(&[entry("t3", None)]));

    let space = check(&report, "space");
    assert_eq!(
        space.summary,
        "space sp1 has no drover: `heelr up` starts one"
    );
}

#[test]
fn with_space_warns_when_the_spaces_terminals_are_not_read() {
    let error = anyhow::Error::from(Error::HcFailed {
        args: vec!["ls".to_string()],
        stderr: "no answer".to_string(),
    });

    let report = with_space(report(&healthy()), "sp1", Err(&error));

    let space = check(&report, "space");
    assert_eq!(space.outcome, Outcome::Warn);
    assert_eq!(
        space.summary,
        "space sp1's terminals weren't read: `hc ls` failed: no answer"
    );
    assert_eq!(space.fix.as_deref(), Some("heelr status"));
    assert!(report.ok);
}

fn notice(left_behind: bool) -> Notice {
    Notice {
        at: 0,
        folder: "/state/demo".into(),
        left_behind,
        line: "space sp1 says why".to_string(),
    }
}

#[test]
fn with_demo_adds_nothing_for_a_space_that_runs_no_demo() {
    let report = with_demo(report(&healthy()), None);

    assert_eq!(report.checks.len(), 10);
    assert!(report.ok);
}

#[test]
fn with_demo_passes_a_demo_that_runs() {
    let report = with_demo(report(&healthy()), Some(&notice(false)));

    assert_eq!(
        report.checks[10],
        Check {
            id: "demo",
            outcome: Outcome::Ok,
            summary: "a demo is running: `heelr demo end` removes it".to_string(),
            fix: None,
        }
    );
    assert!(report.ok);
}

#[test]
fn with_demo_fails_a_demo_that_was_left_behind_and_names_the_fix() {
    let report = with_demo(report(&healthy()), Some(&notice(true)));

    assert_eq!(
        report.checks[10],
        Check {
            id: "demo",
            outcome: Outcome::Fail,
            summary: "space sp1 says why".to_string(),
            fix: Some("heelr demo end".to_string()),
        }
    );
    assert!(!report.ok);
}

#[test]
fn with_space_warns_of_a_herd_that_lives_without_a_drover() {
    let live = [
        entry("t2", Some("watch")),
        entry("t3", Some("worker")),
        entry("t4", Some("reviewer")),
    ];

    let report = with_space(report(&healthy()), "sp1", Ok(&live));

    let space = check(&report, "space");
    assert_eq!(space.outcome, Outcome::Warn);
    assert_eq!(
        space.summary,
        "space sp1 (its id: no live terminal has the Herdr app's name for it) has its herd live in terminals t3, t4 and no drover, so its news waits"
    );
    assert_eq!(space.fix.as_deref(), Some("heelr up"));
}
