//! The check that every herd on the machine has a drover.

use std::assert_matches;

use super::*;
use crate::error::Error;
use crate::error::error_of;
use crate::hc::fake::{FakeHc, recovering, terminal};
use crate::hc::{ROLE_LABEL, SPACE_LABEL, WHERE_LABEL};

/// A live terminal of `role` in space `space`.
fn of(address: &str, space: &str, role: &str) -> crate::hc::Detail {
    terminal(address, &[(SPACE_LABEL, space), (ROLE_LABEL, role)])
}

#[test]
fn lost_finds_each_space_whose_herd_lives_without_a_drover() {
    let mut named = of("t5", "sp2", "reviewer");
    named
        .labels
        .insert(WHERE_LABEL.to_string(), "Docs / review".to_string());
    let hc = FakeHc {
        terminals: vec![
            of("t1", "sp1", "drover"),
            of("t2", "sp1", "worker"),
            of("t3", "sp2", "worker"),
            named,
            of("t6", "sp3", "watch"),
        ],
        ..FakeHc::default()
    };

    let lost = lost(&hc).unwrap();

    assert_eq!(
        lost,
        [Lost {
            space: "sp2".to_string(),
            name: Some("Docs".to_string()),
            herd: vec!["t3".to_string(), "t5".to_string()],
        }]
    );
}

#[test]
fn lost_passes_over_a_terminal_removed_after_the_listing() {
    let hc = FakeHc {
        terminals: vec![
            of("t1", "sp1", "worker"),
            of("t2", "sp2", "drover"),
            of("t3", "sp2", "worker"),
        ],
        removed_after_listing: vec!["t1".to_string(), "t2".to_string()],
        ..FakeHc::default()
    };

    let lost = lost(&hc).unwrap();

    assert_eq!(
        lost,
        [Lost {
            space: "sp2".to_string(),
            name: None,
            herd: vec!["t3".to_string()],
        }]
    );
}

#[test]
fn lost_fails_when_hc_cannot_read_a_listed_terminal() {
    let hc = FakeHc {
        terminals: vec![of("t1", "sp1", "drover"), of("t2", "sp1", "worker")],
        ..FakeHc::default()
    };
    hc.refuse_get.set(true);

    let lost = lost(&hc);

    assert_matches!(error_of(&lost), Some(Error::HcFailed { .. }));
}

#[test]
fn lost_takes_a_kept_drover_that_herdr_core_recovers_as_the_drover() {
    let hc = FakeHc {
        terminals: vec![
            recovering(of("t1", "sp1", "drover"), "server_stop"),
            of("t2", "sp1", "worker"),
        ],
        ..FakeHc::default()
    };

    let lost = lost(&hc).unwrap();

    assert_eq!(lost, []);
}

#[test]
fn lost_passes_over_a_herd_whose_program_has_ended() {
    let mut ended = of("t2", "sp1", "worker");
    ended.state = Some("finished".to_string());
    let hc = FakeHc {
        terminals: vec![ended],
        ..FakeHc::default()
    };

    let lost = lost(&hc).unwrap();

    assert_eq!(lost, []);
}

#[test]
fn with_herds_warns_of_each_lost_herd_but_the_one_the_space_check_covers() {
    let lost = [
        Lost {
            space: "sp1".to_string(),
            name: None,
            herd: vec!["t2".to_string()],
        },
        Lost {
            space: "sp2".to_string(),
            name: Some("Docs".to_string()),
            herd: vec!["t3".to_string(), "t5".to_string()],
        },
    ];

    let report = with_herds(report(&healthy()), Some("sp1"), Ok(&lost));

    let herds: Vec<&Check> = report.checks.iter().filter(|c| c.id == "herds").collect();
    assert_eq!(herds.len(), 1);
    assert_eq!(herds[0].outcome, Outcome::Warn);
    assert_eq!(
        herds[0].summary,
        "space Docs (sp2) has its herd live in terminals t3, t5 and no drover, so its news waits"
    );
    assert_eq!(herds[0].fix.as_deref(), Some("heelr up --space sp2"));
    assert!(report.ok, "a warning leaves the report passing");
}

#[test]
fn with_herds_passes_when_every_herd_has_a_drover() {
    let anywhere = with_herds(report(&healthy()), None, Ok(&[]));
    let lost_here = [Lost {
        space: "sp1".to_string(),
        name: None,
        herd: vec!["t2".to_string()],
    }];
    let in_a_space = with_herds(report(&healthy()), Some("sp1"), Ok(&lost_here));

    let anywhere = check(&anywhere, "herds");
    let in_a_space = check(&in_a_space, "herds");
    assert_eq!(anywhere.outcome, Outcome::Ok);
    assert_eq!(
        anywhere.summary,
        "every space with a live herd has a drover"
    );
    assert_eq!(in_a_space.outcome, Outcome::Ok);
    assert_eq!(
        in_a_space.summary,
        "every other space with a live herd has a drover"
    );
}

#[test]
fn with_herds_warns_when_hc_does_not_list_the_terminals() {
    let error = anyhow::Error::from(Error::HcFailed {
        args: vec!["ls".to_string()],
        stderr: "no answer in 4 seconds".to_string(),
    });

    let report = with_herds(report(&healthy()), None, Err(&error));

    let herds = check(&report, "herds");
    assert_eq!(herds.outcome, Outcome::Warn);
    assert_eq!(
        herds.summary,
        "the herds' terminals weren't read: `hc ls` failed: no answer in 4 seconds"
    );
}
