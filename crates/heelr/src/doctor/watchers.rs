//! The check that each space's live watcher runs the `heelr` that's installed. A watcher
//! keeps the build it started with, and `just install-cli` restarts none, because a review
//! can be under way. A watcher on an older build can start agents that the new CLI refuses,
//! so the check looks in every space, wherever `heelr doctor` runs: one install serves them
//! all.

use super::{Check, Outcome, Report};
use crate::hc::{
    BUILD_LABEL, Hc, Role, WATCHED_LABEL, is_not_found, live_terminals, space_name, space_shown,
};
use crate::stamp::Stamp;
use crate::watch::build::NO_STAMP;

/// A space's live watcher.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Watching {
    /// The id of the space it watches.
    pub space: String,
    /// The name the Herdr app shows for the space, when a live terminal of it is in a tab.
    pub name: Option<String>,
    pub address: String,
    /// What its `heelr.build` label says. `None` when it carries none, as a watcher that
    /// started before the label did.
    pub build: Option<String>,
}

/// Every live watcher on the machine, with the space it watches and the build it recorded.
///
/// # Errors
///
/// Returns the error `hc` reports when it can't list the watchers or describe one. A watcher that's
/// gone by then is skipped.
pub fn watchers(hc: &impl Hc) -> anyhow::Result<Vec<Watching>> {
    let mut found = Vec::new();
    for listed in hc.role_terminals(&Role::Watch)? {
        // A watcher that `hc rm` removed after the listing is gone, as a finished one is.
        let detail = match hc.terminal(&listed.address) {
            Err(error) if is_not_found(&error) => continue,
            read => read?,
        };
        if detail.is_finished() {
            continue;
        }
        let Some(space) = detail.labels.get(WATCHED_LABEL).cloned() else {
            continue;
        };
        // The watcher has no tab, so the space's name comes from its other terminals.
        let name = live_terminals(hc, &space)
            .ok()
            .and_then(|terminals| space_name(&terminals));
        found.push(Watching {
            space,
            name,
            address: detail.address,
            build: detail.labels.get(BUILD_LABEL).cloned(),
        });
    }
    Ok(found)
}

/// The command that restarts the watcher of `space` on the installed `heelr`.
fn restart(space: &str) -> String {
    format!("heelr down --space {space}, then heelr up --space {space}")
}

/// `report` with the `watchers` check: each watcher in `watching` recorded the build `own`,
/// the stamp this `heelr` was built with. Each that didn't gets a warning that names its
/// space, its terminal, both builds, and how to restart it. With none, one check passes. A
/// build with no stamp has nothing to compare, so it passes and says so. A failure to list
/// the watchers is a warning, because the check then knows nothing about them.
pub fn with_watchers(
    mut report: Report,
    own: Option<&Stamp>,
    watching: Result<&[Watching], &anyhow::Error>,
) -> Report {
    let id = "watchers";
    let ok = |summary: String| Check {
        id,
        outcome: Outcome::Ok,
        summary,
        fix: None,
    };
    let watching = match watching {
        Ok(watching) => watching,
        Err(error) => {
            report.push(Check {
                id,
                outcome: Outcome::Warn,
                summary: format!("the watchers' terminals weren't read: {error:#}"),
                fix: None,
            });
            return report;
        }
    };
    if watching.is_empty() {
        report.push(ok("no space has a live watcher".to_string()));
        return report;
    }
    let Some(own) = own else {
        report.push(ok(match watching.len() {
            1 => "this heelr has no stamp to compare the watcher with".to_string(),
            n => format!("this heelr has no stamp to compare the {n} watchers with"),
        }));
        return report;
    };
    let stale: Vec<&Watching> = watching
        .iter()
        .filter(|watcher| watcher.build.as_deref().and_then(Stamp::parse).as_ref() != Some(own))
        .collect();
    if stale.is_empty() {
        report.push(ok(match watching.len() {
            1 => "the one watcher runs this heelr".to_string(),
            2 => "both watchers run this heelr".to_string(),
            n => format!("all {n} watchers run this heelr"),
        }));
        return report;
    }
    for watcher in stale {
        let runs = match watcher.build.as_deref() {
            None => "recorded no build, so it runs a heelr from before 2026-12-16".to_string(),
            Some(NO_STAMP) => "runs a heelr built without a stamp".to_string(),
            Some(build) => match Stamp::parse(build) {
                Some(theirs) => format!("runs a heelr from {theirs}"),
                None => format!("recorded the build `{build}`, which isn't a commit"),
            },
        };
        report.push(Check {
            id,
            outcome: Outcome::Warn,
            summary: format!(
                "the watcher of space {} in terminal {} {runs}, and this heelr is from {own}",
                space_shown(&watcher.space, watcher.name.as_deref()),
                watcher.address
            ),
            fix: Some(restart(&watcher.space)),
        });
    }
    report
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::Error;
    use crate::hc::fake::{FakeHc, terminal};
    use crate::hc::{ROLE_LABEL, SPACE_LABEL, WHERE_LABEL};

    const OWN: &str = "d5ce8154a1b2c3d4e5f60718293a4b5c6d7e8f90";
    const OLDER: &str = "0123456789abcdef0123456789abcdef01234567";

    fn own() -> Stamp {
        Stamp::parse(OWN).unwrap()
    }

    fn watching(space: &str, address: &str, build: Option<&str>) -> Watching {
        Watching {
            space: space.to_string(),
            name: None,
            address: address.to_string(),
            build: build.map(str::to_string),
        }
    }

    fn checks(report: &Report) -> Vec<(Outcome, &str, Option<&str>)> {
        report
            .checks
            .iter()
            .map(|check| (check.outcome, check.summary.as_str(), check.fix.as_deref()))
            .collect()
    }

    #[test]
    fn with_watchers_passes_when_each_watcher_recorded_this_build() {
        let found = [
            watching("sp1", "t9", Some(OWN)),
            watching("sp2", "t8", Some(OWN)),
            watching("sp3", "t7", Some(OWN)),
        ];

        let report = with_watchers(Report::empty(), Some(&own()), Ok(&found));

        assert_eq!(
            checks(&report),
            [(Outcome::Ok, "all 3 watchers run this heelr", None)]
        );
    }

    #[test]
    fn with_watchers_words_one_watcher_and_two_as_such() {
        let found = [
            watching("sp1", "t9", Some(OWN)),
            watching("sp2", "t8", Some(OWN)),
        ];

        let said = [1, 2].map(|count| {
            let report = with_watchers(Report::empty(), Some(&own()), Ok(&found[..count]));
            report.checks[0].summary.clone()
        });

        assert_eq!(
            said,
            [
                "the one watcher runs this heelr",
                "both watchers run this heelr"
            ]
        );
    }

    #[test]
    fn with_watchers_warns_of_a_watcher_on_another_build_naming_both_and_how_to_restart_it() {
        let found = [
            watching("sp1", "t9", Some(OWN)),
            watching("sp2", "t8", Some(OLDER)),
        ];

        let report = with_watchers(Report::empty(), Some(&own()), Ok(&found));

        assert_eq!(
            checks(&report),
            [(
                Outcome::Warn,
                "the watcher of space sp2 in terminal t8 runs a heelr from 0123456, and this heelr is from d5ce815",
                Some("heelr down --space sp2, then heelr up --space sp2")
            )]
        );
        assert!(report.ok);
    }

    #[test]
    fn with_watchers_warns_of_a_watcher_that_recorded_no_build() {
        let found = [watching("sp1", "t9", None)];

        let report = with_watchers(Report::empty(), Some(&own()), Ok(&found));

        assert_eq!(
            checks(&report)[0].1,
            "the watcher of space sp1 in terminal t9 recorded no build, so it runs a heelr from before 2026-12-16, and this heelr is from d5ce815"
        );
    }

    #[test]
    fn with_watchers_warns_of_a_watcher_built_without_a_stamp() {
        let found = [watching("sp1", "t9", Some(NO_STAMP))];

        let report = with_watchers(Report::empty(), Some(&own()), Ok(&found));

        assert_eq!(
            checks(&report)[0].1,
            "the watcher of space sp1 in terminal t9 runs a heelr built without a stamp, and this heelr is from d5ce815"
        );
    }

    #[test]
    fn with_watchers_tells_a_dirty_build_from_its_clean_commit() {
        let found = [watching("sp1", "t9", Some(&format!("{OWN}-dirty")))];

        let report = with_watchers(Report::empty(), Some(&own()), Ok(&found));

        assert_eq!(checks(&report)[0].0, Outcome::Warn);
    }

    #[test]
    fn with_watchers_passes_and_says_so_with_no_live_watcher() {
        let report = with_watchers(Report::empty(), Some(&own()), Ok(&[]));

        assert_eq!(
            checks(&report),
            [(Outcome::Ok, "no space has a live watcher", None)]
        );
    }

    #[test]
    fn with_watchers_compares_nothing_for_a_heelr_with_no_stamp() {
        let found = [watching("sp1", "t9", Some(OLDER))];

        let report = with_watchers(Report::empty(), None, Ok(&found));

        assert_eq!(
            checks(&report),
            [(
                Outcome::Ok,
                "this heelr has no stamp to compare the watcher with",
                None
            )]
        );
    }

    #[test]
    fn with_watchers_warns_when_the_watchers_were_not_read() {
        let error = Error::NoRun.into();

        let report = with_watchers(Report::empty(), Some(&own()), Err(&error));

        assert_eq!(checks(&report)[0].0, Outcome::Warn);
    }

    #[test]
    fn watchers_finds_each_live_watcher_with_its_space_its_name_and_its_build() {
        let watcher = terminal(
            "t9",
            &[
                (ROLE_LABEL, "watch"),
                (WATCHED_LABEL, "sp1"),
                (BUILD_LABEL, OLDER),
            ],
        );
        let drover = terminal(
            "t1",
            &[
                (ROLE_LABEL, "drover"),
                (SPACE_LABEL, "sp1"),
                (WHERE_LABEL, "Heelr / 1"),
            ],
        );
        let finished = crate::hc::Detail {
            state: Some("finished".to_string()),
            ..terminal("t8", &[(ROLE_LABEL, "watch"), (WATCHED_LABEL, "sp2")])
        };
        let hc = FakeHc {
            terminals: vec![watcher, drover, finished],
            ..FakeHc::default()
        };

        let found = watchers(&hc).unwrap();

        assert_eq!(
            found,
            [Watching {
                space: "sp1".to_string(),
                name: Some("Heelr".to_string()),
                address: "t9".to_string(),
                build: Some(OLDER.to_string()),
            }]
        );
    }
}
