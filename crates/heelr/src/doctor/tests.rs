//! The doctor's tests. Each builds an install and reads the report, and the modules sort
//! them by the check they cover.

use super::*;
use crate::error::Error;

mod commit;
mod draft;
mod hc_core;
mod herds;
mod layout;
mod machines;
mod mods;
mod skills;
mod space;

/// An `hc` install that answers with fixed values. `None` stands for a failure.
struct FakeInstall {
    found: Found,
    heelr_in_local_bin: bool,
    /// The folder `heelr` runs from, when the system says.
    heelr_folder: Option<&'static str>,
    /// Whether the core on this machine starts `hc` by name.
    core_starts_hc: bool,
    /// Whether a terminal finds the agent `claude`.
    finds_claude: bool,
    version: Option<&'static str>,
    core_version: Option<&'static str>,
    uptime_ms: Option<u64>,
    /// The other machines, each with its state and its `hc` version.
    machines: Vec<(&'static str, &'static str, Option<&'static str>)>,
    /// Whether `hc machine ls` fails.
    unlisted: bool,
    /// What `heelr --version` prints on each machine it starts on.
    heelr: Vec<(&'static str, String)>,
    /// The `heelr` mod's `logic.js` in each app home, with `None` for this machine.
    mods: Vec<(Option<&'static str>, &'static str)>,
    /// The `heelr-review` mod's `logic.js` in each app home.
    review_mods: Vec<(Option<&'static str>, &'static str)>,
    /// The files in each app home, by their path from it.
    files: Vec<(Option<&'static str>, &'static str, String)>,
}

impl Install for FakeInstall {
    fn location(&self) -> Location {
        Location {
            program: "/opt/hc".to_string(),
            found: self.found,
            heelr_in_local_bin: self.heelr_in_local_bin,
            heelr_folder: self.heelr_folder.map(str::to_string),
        }
    }

    fn version(&self) -> anyhow::Result<String> {
        Ok(self
            .version
            .map(str::to_string)
            .ok_or_else(|| Error::HcNotStarted {
                program: "/opt/hc".to_string(),
                source: std::io::ErrorKind::NotFound.into(),
            })?)
    }

    fn core(&self) -> anyhow::Result<Core> {
        Ok(self
            .core_version
            .map(|version| Core {
                version: version.to_string(),
                pid: 42,
                uptime_ms: self.uptime_ms,
            })
            .ok_or_else(|| Error::HcFailed {
                args: vec!["server".to_string(), "status".to_string()],
                stderr: "the core is stopped".to_string(),
            })?)
    }

    fn machines(&self) -> anyhow::Result<Vec<Machine>> {
        if self.unlisted {
            return Err(Error::HcFailed {
                args: vec!["machine".to_string(), "ls".to_string()],
                stderr: "no answer".to_string(),
            }
            .into());
        }
        Ok(self
            .machines
            .iter()
            .map(|(name, state, version)| Machine {
                name: (*name).to_string(),
                state: Some((*state).to_string()),
                version: version.map(str::to_string),
            })
            .collect())
    }

    fn hc_from_core(&self) -> anyhow::Result<String> {
        if self.core_starts_hc {
            return Ok("hc 0.1.21\n".to_string());
        }
        Err(Error::HcFailed {
            args: vec!["exec".to_string()],
            stderr: "cannot start hc".to_string(),
        }
        .into())
    }

    fn finds_agent(&self, program: &str) -> anyhow::Result<()> {
        if self.finds_claude && program == "claude" {
            return Ok(());
        }
        Err(Error::HcFailed {
            args: vec!["exec".to_string()],
            stderr: format!("cannot start {program}"),
        }
        .into())
    }

    fn heelr_on(&self, machine: &str) -> anyhow::Result<String> {
        Ok(self
            .heelr
            .iter()
            .find(|(name, _)| *name == machine)
            .map(|(_, answer)| answer.clone())
            .ok_or_else(|| Error::HcFailed {
                args: vec!["exec".to_string()],
                stderr: "cannot start heelr".to_string(),
            })?)
    }

    fn mod_logic(&self, name: &str, machine: Option<&str>) -> Option<String> {
        let mods = match name {
            "heelr" => &self.mods,
            "heelr-review" | "reavr" => &self.review_mods,
            other => panic!("doctor read a mod it doesn't install: {other}"),
        };
        mods.iter()
            .find(|(name, _)| *name == machine)
            .map(|(_, logic)| (*logic).to_string())
    }

    fn app_file(&self, path: &str, machine: Option<&str>) -> Option<String> {
        self.files
            .iter()
            .find(|(on, file, _)| *on == machine && *file == path)
            .map(|(_, _, text)| text.clone())
    }
}

/// A layout with the blocks that have these ids, each showing the mod `shows`.
fn layout_with(ids: &[&str], shows: &str) -> String {
    let children: Vec<serde_json::Value> = ids
        .iter()
        .map(|id| serde_json::json!({"type": "block", "id": id, "content": {"mod": shows}}))
        .collect();
    serde_json::json!({"type": "row", "children": [{"type": "column", "children": children}]})
        .to_string()
}

/// An app home on `machine` that shows the layout `mine`, with this text.
fn home_showing(
    machine: Option<&'static str>,
    layout: String,
) -> Vec<(Option<&'static str>, &'static str, String)> {
    vec![
        (machine, "shared.json", r#"{"layout": "mine"}"#.to_string()),
        (machine, "layouts/mine.json", layout),
        (machine, "mods/reavr/mod.json", "{}".to_string()),
    ]
}

/// What `heelr --version` prints for this build.
fn own() -> String {
    format!("heelr {}\n", stamp::version())
}

/// A mod's `logic.js` that reads the status schema this build prints. The number is
/// checked against `status::SCHEMA` in a test below.
const LOGIC: &str = "// The panel.\nexport const SCHEMA = 1;\nconst ORDER = [];\n";

/// A `heelr-review` mod's `logic.js` that reads the review schema this build prints.
const REVIEW_LOGIC: &str = "// The review surface.\nexport const SCHEMA = 1;\n";

/// A mod's `logic.js` that reads a status schema this build doesn't print.
fn other_logic() -> (u32, String) {
    let schema = status::SCHEMA + 1;
    (schema, format!("export const SCHEMA = {schema};\n"))
}

fn reads_own(places: &str) -> String {
    format!(
        "this heelr and the heelr mod on {places} both use status schema {}",
        status::SCHEMA
    )
}

fn healthy() -> FakeInstall {
    FakeInstall {
        found: Found::Beside,
        heelr_in_local_bin: false,
        heelr_folder: Some("/home/me/.cargo/bin"),
        core_starts_hc: true,
        finds_claude: true,
        version: Some(TESTED_VERSIONS[0]),
        core_version: Some(TESTED_VERSIONS[0]),
        uptime_ms: Some(JUST_STARTED_MS),
        machines: vec![("windows", "connected", Some(TESTED_VERSIONS[0]))],
        unlisted: false,
        heelr: vec![("windows", own())],
        mods: vec![(Some("windows"), LOGIC)],
        review_mods: vec![(Some("windows"), REVIEW_LOGIC)],
        files: home_showing(
            Some("windows"),
            layout_with(&["heelr", "reavr", "heelr-signal"], "heelr"),
        ),
    }
}

fn check<'a>(report: &'a Report, id: &str) -> &'a Check {
    report
        .checks
        .iter()
        .find(|check| check.id == id)
        .unwrap_or_else(|| panic!("no check {id}"))
}

#[test]
fn the_logic_the_tests_use_reads_the_schema_this_build_prints() {
    assert_eq!(mod_schema(LOGIC), Some(status::SCHEMA));
    assert_eq!(mod_schema(REVIEW_LOGIC), Some(review::SCHEMA));
}

fn outcomes(report: &Report) -> Vec<(&str, Outcome)> {
    report
        .checks
        .iter()
        .map(|check| (check.id, check.outcome))
        .collect()
}

#[test]
fn report_passes_every_check_on_a_whole_install() {
    let report = report(&healthy());

    assert_eq!(
        outcomes(&report),
        [
            ("hc-found", Outcome::Ok),
            ("hc-version", Outcome::Ok),
            ("core-running", Outcome::Ok),
            ("hc-machines", Outcome::Ok),
            ("cli-reach", Outcome::Ok),
            ("mods", Outcome::Ok),
            ("review-mod", Outcome::Ok),
            ("reavr-mod", Outcome::Ok),
            ("layout", Outcome::Ok),
            ("agent", Outcome::Ok),
        ]
    );
    assert!(report.ok);
    assert!(report.checks.iter().all(|check| check.fix.is_none()));
}

#[test]
fn report_serialises_the_schema_version_first_and_outcomes_in_lowercase() {
    let install = FakeInstall {
        found: Found::Path,
        ..healthy()
    };

    let json = serde_json::to_string(&report(&install)).unwrap();

    assert!(
        json.starts_with(
            r#"{"schema":1,"ok":true,"checks":[{"id":"hc-found","outcome":"warn","summary":"#
        ),
        "{json}"
    );
    assert!(
        json.contains(r#""fix":"run `just install-cli`"}"#),
        "{json}"
    );
}

/// A report of a check for each of `outcomes`, whose summary is its place in the order they ran.
fn of_outcomes(outcomes: &[Outcome]) -> Report {
    let mut report = Report::empty();
    for (at, &outcome) in outcomes.iter().enumerate() {
        report.push(Check {
            id: "x",
            outcome,
            summary: at.to_string(),
            fix: None,
        });
    }
    report
}

#[test]
fn to_text_puts_failures_then_warnings_first_each_in_the_order_they_ran() {
    use Outcome::{Fail, Ok, Skipped, Warn};
    let report = of_outcomes(&[Skipped, Warn, Ok, Fail, Warn, Skipped, Fail]);

    let text = report.to_text(Style::Plain);

    assert_eq!(
        text,
        "fail  3\nfail  6\nwarn  1\nwarn  4\nskip  0\nok    2\nskip  5"
    );
}

#[test]
fn to_text_colours_the_word_of_each_outcome_but_a_skipped_one() {
    use Outcome::{Fail, Ok, Skipped, Warn};
    let report = of_outcomes(&[Fail, Warn, Ok, Skipped]);

    let text = report.to_text(Style::Coloured);

    assert_eq!(
        text,
        format!(
            "{red}fail {off} 0\n{yellow}warn {off} 1\n{green}ok   {off} 2\nskip  3",
            red = "\x1b[31m",
            yellow = "\x1b[33m",
            green = "\x1b[32m",
            off = "\x1b[39m",
        )
    );
}

#[test]
fn to_text_puts_each_fix_under_its_check() {
    let install = FakeInstall {
        core_version: None,
        ..healthy()
    };

    let text = report(&install).to_text(Style::Plain);

    assert_eq!(
        text,
        format!(
            "fail  the core didn't answer: `hc server status` failed: the core is stopped\n\
             \x20     fix: hc server start\n\
             ok    hc is /opt/hc, beside heelr\n\
             ok    hc {hc} is a version Heelr was tested against\n\
             ok    hc is the same version on every machine: windows\n\
             ok    this heelr starts through hc on: windows\n\
             ok    the heelr mod works with this heelr\n\
             ok    the heelr-review mod works with this heelr\n\
             ok    the reavr mod works with this heelr\n\
             ok    the layout mine on the machine windows has Heelr's blocks\n\
             ok    a terminal finds `claude`, the agent Heelr starts",
            hc = TESTED_VERSIONS[0],
        )
    );
}
