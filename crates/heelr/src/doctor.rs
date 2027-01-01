//! `heelr doctor`: checks that an install is whole, and names the command that fixes each
//! fault. It reads and reports, and never repairs anything.

use serde::Serialize;

use crate::colour::{Colour, Style};
use crate::demo::Notice;
use crate::dock::{self, Held};
use crate::hc::{Core, Found, Install, Location, Machine, Role, TESTED_VERSIONS, space_shown};
use crate::pr;
use crate::profile::CLAUDE_CODE;
use crate::review;
use crate::stamp;
use crate::status::{self, Entry};

mod commit;
mod draft;
mod herds;
mod limits;
mod skills;
mod watchers;

pub use commit::{with_commit, with_templates};
pub use draft::with_draft_wait;
pub use herds::{Lost, lost, with_herds};
pub use limits::with_limits;
pub use skills::with_skills;
pub use watchers::{Watching, watchers, with_watchers};

/// The version of the JSON this command prints. A mod checks it before it reads the rest.
pub const SCHEMA: u32 = 1;

#[derive(Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(rename = "DoctorReport"))]
pub struct Report {
    pub schema: u32,
    /// False when any check failed. A warning leaves it true.
    pub ok: bool,
    pub checks: Vec<Check>,
}

#[derive(Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(rename = "DoctorCheck"))]
pub struct Check {
    /// A stable name for the check: `hc-found`, `hc-version`, `core-running`,
    /// `hc-machines`, `cli-reach`, `mods`, `review-mod`, `reavr-mod`, `layout`, `agent`,
    /// `cli-commit`, `templates`, `limits`, `draft-wait`, `space`, `skills`, `herds`,
    /// `watchers`, or `demo`.
    pub id: &'static str,
    pub outcome: Outcome,
    /// One line on what the check found.
    pub summary: String,
    /// The command that fixes it, when the check didn't pass.
    pub fix: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(rename = "DoctorOutcome"))]
pub enum Outcome {
    Ok,
    /// Heelr works now, and might not after the next change.
    Warn,
    Fail,
    /// An earlier check failed, or the check doesn't apply, so it didn't run.
    Skipped,
}

impl Outcome {
    fn word(self) -> &'static str {
        match self {
            Self::Ok => "ok",
            Self::Warn => "warn",
            Self::Fail => "fail",
            Self::Skipped => "skip",
        }
    }

    /// The word's colour in a terminal. A check that didn't run has none.
    fn colour(self) -> Option<Colour> {
        match self {
            Self::Ok => Some(Colour::Green),
            Self::Warn => Some(Colour::Yellow),
            Self::Fail => Some(Colour::Red),
            Self::Skipped => None,
        }
    }

    /// Where a person reads it: what to fix first, then the rest. `doctorRows` in
    /// `mods/heelr-menu/logic.js` has the same order.
    fn rank(self) -> u8 {
        match self {
            Self::Fail => 0,
            Self::Warn => 1,
            Self::Ok | Self::Skipped => 2,
        }
    }
}

impl Report {
    /// The report as a person reads it in a terminal: failures, then warnings, then the rest,
    /// each in the order they ran. [`Style::Coloured`] colours each outcome's word.
    pub fn to_text(&self, style: Style) -> String {
        let mut checks: Vec<&Check> = self.checks.iter().collect();
        checks.sort_by_key(|check| check.outcome.rank());
        let mut lines = Vec::new();
        for check in checks {
            let word = format!("{:<5}", check.outcome.word());
            let word = match (style, check.outcome.colour()) {
                (Style::Coloured, Some(colour)) => colour.paint(&word),
                (Style::Coloured, None) | (Style::Plain, _) => word,
            };
            lines.push(format!("{word} {}", check.summary));
            if let Some(fix) = &check.fix {
                lines.push(format!("      fix: {fix}"));
            }
        }
        lines.join("\n")
    }

    /// A report that holds no check yet, which passes.
    pub fn empty() -> Self {
        Self {
            schema: SCHEMA,
            ok: true,
            checks: Vec::new(),
        }
    }

    /// Adds a check. A failed one fails the report.
    fn push(&mut self, check: Check) {
        self.ok &= check.outcome != Outcome::Fail;
        self.checks.push(check);
    }
}

/// Runs every check against the `hc` install.
pub fn report(install: &impl Install) -> Report {
    let location = install.location();
    let version = install.version();
    let core = match &version {
        Ok(version) => check_core(version, install.core()),
        Err(_) => skipped("core-running", "the core wasn't asked"),
    };
    // Asked only for a `heelr` in `~/.local/bin` with `hc` elsewhere, which is the one
    // place the answer decides the check. It comes after `install.core()`, because the
    // call starts a stopped core.
    let core_starts_hc = version.is_ok()
        && location.found == Found::Path
        && location.heelr_in_local_bin
        && install.hc_from_core().is_ok();
    let mut checks = vec![
        check_found(&location, version.as_ref().err(), core_starts_hc),
        match &version {
            Ok(version) => check_version(version, TESTED_VERSIONS),
            Err(_) => skipped("hc-version", "the hc version wasn't read"),
        },
        core,
    ];
    match &version {
        Ok(version) => {
            let mut layout = None;
            let machines = install.machines();
            // `None` when the machines weren't listed, which isn't the same as none to ask.
            let connected: Option<Vec<&Machine>> = machines.as_ref().ok().map(|machines| {
                machines
                    .iter()
                    .filter(|machine| machine.is_connected())
                    .collect()
            });
            let names: Option<Vec<&str>> = connected.as_ref().map(|connected| {
                connected
                    .iter()
                    .map(|machine| machine.name.as_str())
                    .collect()
            });
            let reach: Option<Vec<(&str, anyhow::Result<String>)>> = names.as_ref().map(|names| {
                names
                    .iter()
                    .map(|name| (*name, install.heelr_on(name)))
                    .collect()
            });
            checks.push(check_reach(stamp::version(), reach.as_deref()));
            for kept in &MODS {
                // An app home is on a machine with a window: this one, or one `hc` reaches.
                // Each one found is read, because nothing here says which one the window
                // loads.
                let homes: Vec<(Option<&str>, String)> = std::iter::once(None)
                    .chain(names.iter().flatten().map(|name| Some(*name)))
                    .filter_map(|machine| Some((machine, install.mod_logic(kept.name, machine)?)))
                    .collect();
                checks.push(check_mod(kept, &homes, names.as_deref()));
                if kept.name == PANEL_MOD {
                    // A home without the mod has nothing to dock, so only these are read.
                    let shown: Vec<(Option<&str>, Shown)> = homes
                        .iter()
                        .map(|(machine, _)| (*machine, shown(install, *machine)))
                        .collect();
                    layout = Some(check_layout(&shown));
                }
            }
            checks.extend(layout);
            checks.push(check_agent(install));
            checks.insert(3, check_machines(version, machines));
        }
        Err(_) => {
            checks.push(skipped("hc-machines", "the other machines weren't asked"));
            checks.push(skipped(
                "cli-reach",
                "heelr wasn't started on other machines",
            ));
            for kept in &MODS {
                checks.push(skipped(kept.id, "the mods weren't read"));
            }
            checks.push(skipped("layout", "the layouts weren't read"));
            checks.push(skipped("agent", "the agent wasn't looked for"));
        }
    }

    let mut report = Report {
        schema: SCHEMA,
        ok: true,
        checks: Vec::new(),
    };
    for check in checks {
        report.push(check);
    }
    report
}

/// `report` with a check for the demo this machine runs, when it runs one. A demo that
/// was left behind is a fault, because `heelr demo` is refused until it's removed.
pub fn with_demo(mut report: Report, notice: Option<&Notice>) -> Report {
    if let Some(notice) = notice {
        report.push(Check {
            id: "demo",
            outcome: if notice.left_behind {
                Outcome::Fail
            } else {
                Outcome::Ok
            },
            summary: if notice.left_behind {
                notice.line.clone()
            } else {
                "a demo is running: `heelr demo end` removes it".to_string()
            },
            fix: notice.left_behind.then(|| "heelr demo end".to_string()),
        });
    }
    report
}

/// `report` with a check that the space with the id `space` has both a drover and a
/// watcher, from its live terminals. A drover without a watcher hears no news, and nothing
/// says so when a watcher stops. A herd that lives without a drover is a warning, because
/// its news waits for one.
///
/// The check names the space as the Herdr app does, from its live terminals. With no name
/// to read, it gives the id, and a check that doesn't pass says why.
///
/// `live` is what `status::live` returned. `hc ls` leaves a finished terminal out of it,
/// so a watcher whose program ended isn't there. A failure to read the terminals is a
/// warning, because the check then knows nothing about the space.
pub fn with_space(
    mut report: Report,
    space: &str,
    live: Result<&[Entry], &anyhow::Error>,
) -> Report {
    let id = "space";
    let live = match live {
        Ok(live) => live,
        Err(error) => {
            report.push(Check {
                id,
                outcome: Outcome::Warn,
                summary: format!("space {space}'s terminals weren't read: {error:#}"),
                fix: Some("heelr status".to_string()),
            });
            return report;
        }
    };
    let name = live.iter().find_map(|entry| entry.space_name.as_deref());
    // A check that passes gives the name alone, and one that doesn't gives the id too.
    let short = name.unwrap_or(space);
    let space = match name {
        Some(name) => space_shown(space, Some(name)),
        None => format!("{space} (its id: no live terminal has the Herdr app's name for it)"),
    };
    let has = |role: Role| {
        live.iter()
            .find(|entry| entry.role.as_ref() == Some(&role))
            .map(|entry| entry.address.as_str())
    };
    let herd: Vec<&str> = live
        .iter()
        .filter(|entry| entry.role.as_ref().is_some_and(Role::is_herd))
        .map(|entry| entry.address.as_str())
        .collect();
    let check = match (has(Role::Drover), has(Role::Watch)) {
        (Some(_), Some(_)) => Check {
            id,
            outcome: Outcome::Ok,
            summary: format!("space {short} has a drover and a watcher"),
            fix: None,
        },
        (Some(drover), None) => Check {
            id,
            outcome: Outcome::Fail,
            summary: format!(
                "space {space} has a drover in terminal {drover} and no watcher, so no news is recorded and the drover hears none"
            ),
            fix: Some("heelr up".to_string()),
        },
        (None, _) if !herd.is_empty() => Check {
            id,
            outcome: Outcome::Warn,
            summary: format!(
                "space {space} has its herd live in {} {} and no drover, so its news waits",
                if herd.len() == 1 {
                    "terminal"
                } else {
                    "terminals"
                },
                herd.join(", ")
            ),
            fix: Some("heelr up".to_string()),
        },
        (None, Some(watcher)) => Check {
            id,
            outcome: Outcome::Warn,
            summary: format!(
                "space {space} has a watcher in terminal {watcher} and no drover, so its news waits"
            ),
            fix: Some("heelr up".to_string()),
        },
        (None, None) => Check {
            id,
            outcome: Outcome::Ok,
            summary: format!("space {short} has no drover: `heelr up` starts one"),
            fix: None,
        },
    };
    report.push(check);
    report
}

fn skipped(id: &'static str, what: &str) -> Check {
    Check {
        id,
        outcome: Outcome::Skipped,
        summary: format!("{what}, because hc didn't start"),
        fix: None,
    }
}

/// The fix for a `heelr` that's nowhere a mod looks. Where a package put `hc` in a folder
/// such as `/usr/bin`, `just install-cli` can't write there, and installs to `~/.local/bin`.
const INSTALL_CLI_FIX: &str = "run `just install-cli`";

/// `hc` is found, and `heelr` is where a mod finds it. A mod starts `heelr` through
/// herdr-core, with the `PATH` the core started with, and then tries `.local/bin/heelr`
/// under the home folder. Beside `hc` is where `just install-cli` puts `heelr`, and
/// `heelr` anywhere else starts only while the core's `PATH` holds that folder. A `heelr`
/// in `.local/bin` has no `hc` beside it, so it passes only when `core_starts_hc` says the
/// core started `hc` by name.
fn check_found(
    location: &Location,
    failure: Option<&anyhow::Error>,
    core_starts_hc: bool,
) -> Check {
    let id = "hc-found";
    let program = &location.program;
    if let Some(error) = failure {
        return Check {
            id,
            outcome: Outcome::Fail,
            summary: format!("{error:#}"),
            fix: Some(match location.found {
                Found::Named => "set HEELR_HC to the path of hc, or unset it".to_string(),
                Found::Beside | Found::Path => {
                    "install herdr-core, then run `just install-cli`".to_string()
                }
            }),
        };
    }
    match location.found {
        Found::Beside => Check {
            id,
            outcome: Outcome::Ok,
            summary: format!("hc is {program}, beside heelr"),
            fix: None,
        },
        Found::Named => Check {
            id,
            outcome: Outcome::Ok,
            summary: format!("hc is {program}, which HEELR_HC names"),
            fix: None,
        },
        Found::Path if location.heelr_in_local_bin && core_starts_hc => Check {
            id,
            outcome: Outcome::Ok,
            summary: format!("hc and heelr are where the mods look: {program}, ~/.local/bin"),
            fix: None,
        },
        Found::Path if location.heelr_in_local_bin => Check {
            id,
            outcome: Outcome::Warn,
            summary: format!(
                "hc is {program}, found on PATH, and heelr is in ~/.local/bin. The core didn't start hc by name, so a heelr that a mod starts might not find hc"
            ),
            // The folder is the one `heelr` looks for `hc` in, which on Linux isn't
            // `~/.local/bin` when the file there is a link. No command is named, because
            // each platform has its own.
            fix: Some(match &location.heelr_folder {
                Some(folder) => format!("link or copy {program} into {folder}, beside heelr"),
                None => format!("link or copy {program} into the folder heelr runs from"),
            }),
        },
        Found::Path => Check {
            id,
            outcome: Outcome::Warn,
            summary: format!(
                "hc is {program}, found on PATH. heelr isn't beside it or in ~/.local/bin, so a mod might not find heelr"
            ),
            fix: Some(INSTALL_CLI_FIX.to_string()),
        },
    }
}

/// `heelr start` finds the program of the agent every terminal runs. A missing one is a
/// warning, because `heelr demo --fake` needs none.
fn check_agent(install: &impl Install) -> Check {
    let id = "agent";
    let program = CLAUDE_CODE.program;
    match install.finds_agent(program) {
        Ok(()) => Check {
            id,
            outcome: Outcome::Ok,
            summary: format!("a terminal finds `{program}`, the agent Heelr starts"),
            fix: None,
        },
        Err(error) => Check {
            id,
            outcome: Outcome::Warn,
            summary: format!(
                "a terminal doesn't find `{program}`, the agent Heelr starts: {error:#}"
            ),
            fix: Some(format!(
                "install `{program}` in a folder on the PATH the core started with, or in the one heelr is in"
            )),
        },
    }
}

/// `hc` is a version Heelr was tested against.
fn check_version(version: &str, tested: &[&str]) -> Check {
    let id = "hc-version";
    if tested.contains(&version) {
        return Check {
            id,
            outcome: Outcome::Ok,
            summary: format!("hc {version} is a version Heelr was tested against"),
            fix: None,
        };
    }
    let newest = tested
        .iter()
        .copied()
        .max_by_key(|tested| numbers(tested))
        .unwrap_or_default();
    // An older `hc` can move up to a tested one. A newer `hc` needs a newer Heelr.
    let fix = if numbers(version) < numbers(newest) {
        format!("hc update --version {newest}")
    } else {
        "update Heelr, then run `just install-cli`".to_string()
    };
    Check {
        id,
        outcome: Outcome::Warn,
        summary: format!(
            "hc {version} isn't a version Heelr was tested against ({})",
            tested.join(", ")
        ),
        fix: Some(fix),
    }
}

/// The parts of a version as numbers, so `0.1.9` sorts before `0.1.21`.
fn numbers(version: &str) -> Vec<u64> {
    version
        .split('.')
        .map(|part| part.parse().unwrap_or(0))
        .collect()
}

/// `hc` is the same version on every machine it reaches. `hc update` on one side leaves
/// the other behind until `hc machine update` copies it there.
fn check_machines(version: &str, machines: anyhow::Result<Vec<Machine>>) -> Check {
    let id = "hc-machines";
    let machines = match machines {
        Ok(machines) => machines,
        Err(error) => {
            return Check {
                id,
                outcome: Outcome::Warn,
                summary: format!("the other machines weren't read: {error:#}"),
                fix: Some("hc machine ls".to_string()),
            };
        }
    };
    if machines.is_empty() {
        return Check {
            id,
            outcome: Outcome::Ok,
            summary: "hc knows no other machine".to_string(),
            fix: None,
        };
    }
    // Every machine that needs something is named, so one fault doesn't hide the next.
    let faults: Vec<(String, String)> = machines
        .iter()
        .filter_map(|machine| {
            if !machine.is_connected() {
                return Some((
                    format!(
                        "hc doesn't reach the machine {}: it's {}",
                        machine.name,
                        machine.state.as_deref().unwrap_or("in no state hc names")
                    ),
                    format!("hc machine login {}", machine.name),
                ));
            }
            (machine.version.as_deref() != Some(version)).then(|| {
                (
                    format!(
                        "hc is {version} here and {} on the machine {}",
                        machine.version.as_deref().unwrap_or("an unknown version"),
                        machine.name
                    ),
                    format!("hc machine update {}", machine.name),
                )
            })
        })
        .collect();
    if !faults.is_empty() {
        let (summaries, fixes): (Vec<String>, Vec<String>) = faults.into_iter().unzip();
        return Check {
            id,
            outcome: Outcome::Warn,
            summary: summaries.join("; "),
            fix: Some(fixes.join(", then ")),
        };
    }
    let names: Vec<&str> = machines
        .iter()
        .map(|machine| machine.name.as_str())
        .collect();
    Check {
        id,
        outcome: Outcome::Ok,
        summary: format!(
            "hc is the same version on every machine: {}",
            names.join(", ")
        ),
        fix: None,
    }
}

/// `heelr` starts through `hc` on each machine `hc` reaches, and is this version and stamp,
/// as `own` gives them after the program's name. A mod
/// starts the CLI that way on the machine a space lives on, so a machine where it doesn't
/// start shows no panel for its spaces. `reach` is `None` when the machines weren't listed.
fn check_reach(own: &str, reach: Option<&[(&str, anyhow::Result<String>)]>) -> Check {
    let id = "cli-reach";
    let Some(reach) = reach else {
        return Check {
            id,
            outcome: Outcome::Warn,
            summary: "the other machines weren't listed, so heelr wasn't started on any"
                .to_string(),
            fix: Some("hc machine ls".to_string()),
        };
    };
    if reach.is_empty() {
        return Check {
            id,
            outcome: Outcome::Ok,
            summary: "no other machine to start heelr on".to_string(),
            fix: None,
        };
    }
    let expected = format!("heelr {own}");
    for (machine, answer) in reach {
        let (summary, fix) = match answer {
            Ok(answer) if answer.trim() == expected => continue,
            Ok(answer) => (
                format!(
                    "heelr is {own} here and `{}` on the machine {machine}",
                    answer.trim()
                ),
                format!("run `just install-cli` on {machine}"),
            ),
            Err(error) => (
                format!(
                    "heelr doesn't start through hc on the machine {machine}, so a space there shows no panel: {error:#}"
                ),
                format!("run `just install-cli` on {machine}, if spaces live there"),
            ),
        };
        return Check {
            id,
            outcome: Outcome::Warn,
            summary,
            fix: Some(fix),
        };
    }
    let names: Vec<&str> = reach.iter().map(|(machine, _)| *machine).collect();
    Check {
        id,
        outcome: Outcome::Ok,
        summary: format!("this heelr starts through hc on: {}", names.join(", ")),
        fix: None,
    }
}

/// The schema number a mod reads, from the line of its `logic.js` that sets it.
pub(crate) fn mod_schema(logic: &str) -> Option<u32> {
    let rest = logic.split("export const SCHEMA =").nth(1)?;
    rest.split(';').next()?.trim().parse().ok()
}

/// A machine as a summary names it: `None` is this one.
fn place(machine: Option<&str>) -> String {
    machine.map_or_else(
        || "this machine".to_string(),
        |machine| format!("the machine {machine}"),
    )
}

/// The layout an app home shows, and what it holds of Heelr.
struct Shown {
    /// `None` when `shared.json` wasn't read, so which layout the app shows isn't known.
    /// The app writes the file as it runs, so a home whose app has started has one.
    name: Option<String>,
    /// `None` when the layout's file wasn't read, or isn't JSON.
    held: Option<Held>,
    /// Whether the app home has the mod that draws Reavr's panel.
    reavr_mod: bool,
}

/// Reads the layout the app home on `machine` shows, or on this machine for `None`.
fn shown(install: &impl Install, machine: Option<&str>) -> Shown {
    let Some(shared) = install.app_file("shared.json", machine) else {
        return Shown {
            name: None,
            held: None,
            reavr_mod: false,
        };
    };
    let name = dock::shown_name(Some(&shared));
    let held = dock::layout_path(&name)
        .and_then(|path| install.app_file(&path, machine))
        .and_then(|text| dock::held(&text));
    Shown {
        name: Some(name),
        held,
        reavr_mod: install.app_file("mods/reavr/mod.json", machine).is_some(),
    }
}

/// The layout each Herdr app home shows has each block that `heelr dock` puts there. Without
/// those blocks, the mods are installed and nothing shows them.
///
/// `homes` holds the layout of each app home with the `heelr` mod, and the machine it's
/// on, `None` for this one. A fault is a warning, because the CLI works without the panel.
fn check_layout(homes: &[(Option<&str>, Shown)]) -> Check {
    if homes.is_empty() {
        return Check {
            id: "layout",
            outcome: Outcome::Skipped,
            summary: "no Herdr app home has the heelr mod, so no layout was read".to_string(),
            fix: None,
        };
    }
    let dock_on = |machine: Option<&str>| match machine {
        None => "heelr dock".to_string(),
        Some(machine) => format!("run `heelr dock` on the machine {machine}"),
    };
    let start_on = |machine: Option<&str>| {
        format!(
            "start the Herdr app on {} and run `heelr doctor` again",
            place(machine)
        )
    };
    let mut faults: Vec<(String, String)> = Vec::new();
    let mut whole = Vec::new();
    for (machine, shown) in homes {
        let Shown {
            name,
            held,
            reavr_mod,
        } = shown;
        let Some(name) = name else {
            faults.push((
                format!(
                    "shared.json in the app home on {} wasn't read, so the layout it shows isn't known",
                    place(*machine)
                ),
                start_on(*machine),
            ));
            continue;
        };
        let layout = format!("the layout {name} on {}", place(*machine));
        match held {
            None => faults.push((format!("{layout} wasn't read"), dock_on(*machine))),
            Some(held) if held.old_tabs => faults.push((
                format!("{layout} is the one `just install-layouts` made, with the tab bar heelr-tabs"),
                format!(
                    "switch to another layout, delete layouts/{name}.json and mods/heelr-tabs in the Herdr app home, then {}",
                    dock_on(*machine)
                ),
            )),
            // The app shows `main` in place of a layout that names a mod it doesn't have.
            Some(held) if held.reavr && !reavr_mod => faults.push((
                format!("{layout} has Reavr's panel, and the app home has no mod reavr"),
                format!(
                    "heelr undock --layout {name} and then heelr dock --layout {name}, on {}",
                    place(*machine)
                ),
            )),
            Some(held) if held.panel && held.signal && held.reavr == *reavr_mod => {
                whole.push(layout);
            }
            Some(held) => {
                let blocks = [
                    (held.panel, "Heelr panel"),
                    (held.reavr || !reavr_mod, "Reavr panel"),
                    (held.signal, "Heelr signal"),
                ];
                let missing: Vec<&str> = blocks.iter().filter(|it| !it.0).map(|it| it.1).collect();
                let missing = missing.join(" or ");
                faults.push((format!("{layout} has no {missing}"), dock_on(*machine)));
            }
        }
    }
    if faults.is_empty() {
        return Check {
            id: "layout",
            outcome: Outcome::Ok,
            summary: match whole.as_slice() {
                [layout] => format!("{layout} has Heelr's blocks"),
                _ => format!(
                    "the layouts of {} Herdr app homes have Heelr's blocks",
                    whole.len()
                ),
            },
            fix: None,
        };
    }
    // Every home's repair is given, so docking one machine doesn't leave the next undocked.
    let (summaries, fixes): (Vec<String>, Vec<String>) = faults.into_iter().unzip();
    Check {
        id: "layout",
        outcome: Outcome::Warn,
        summary: summaries.join("; "),
        fix: Some(fixes.join(", then ")),
    }
}

/// The mod that draws Heelr's panel and signal, whose homes the `layout` check reads.
const PANEL_MOD: &str = "heelr";

/// A mod Heelr installs, and the schema it reads.
struct Mod {
    /// The mod's folder in a Herdr app home.
    name: &'static str,
    /// The check that reads it.
    id: &'static str,
    /// What its schema is of, as a summary says it: `status`, or `review`.
    reads: &'static str,
    /// The schema this CLI prints for it.
    own: u32,
}

/// The mods, in the order their checks are reported.
const MODS: [Mod; 3] = [
    Mod {
        name: "heelr",
        id: "mods",
        reads: "status",
        own: status::SCHEMA,
    },
    Mod {
        name: "heelr-review",
        id: "review-mod",
        reads: "review",
        own: review::SCHEMA,
    },
    Mod {
        name: dock::REAVR,
        id: "reavr-mod",
        reads: "pull request",
        own: pr::SCHEMA,
    },
];

/// A mod in each Herdr app home reads the schema this CLI prints for it. A CLI updated
/// without its mods, or the reverse, leaves the mod with an error.
///
/// `homes` holds each copy's `logic.js` and the machine it was found on, `None` for this
/// one. Every one is compared, because a stale mod in one home doesn't excuse another.
/// `machines` are the other machines that were asked, or `None` when they weren't listed.
fn check_mod(kept: &Mod, homes: &[(Option<&str>, String)], machines: Option<&[&str]>) -> Check {
    let Mod {
        name,
        id,
        reads,
        own,
    } = *kept;
    let fix = "just install-mods <your Herdr app home>";
    let unlisted = ", and the other machines weren't listed";
    if homes.is_empty() {
        let mut places = vec!["this machine"];
        places.extend(machines.unwrap_or_default());
        return Check {
            id,
            outcome: Outcome::Warn,
            summary: format!(
                "no {name} mod is in a Herdr app home on {}{}",
                places.join(" or "),
                if machines.is_none() { unlisted } else { "" }
            ),
            fix: Some(fix.to_string()),
        };
    }
    let read: Vec<(String, Option<u32>)> = homes
        .iter()
        .map(|(machine, logic)| (place(*machine), mod_schema(logic)))
        .collect();
    let others: Vec<String> = read
        .iter()
        .filter_map(|(place, schema)| {
            let schema = schema.filter(|schema| *schema != own)?;
            Some(format!(
                "the {name} mod on {place} reads {reads} schema {schema}, and this heelr prints {own}"
            ))
        })
        .collect();
    if !others.is_empty() {
        return Check {
            id,
            outcome: Outcome::Fail,
            summary: others.join("; "),
            fix: Some(
                "run `just install-cli` and `just install-mods <your Herdr app home>` from the same checkout"
                    .to_string(),
            ),
        };
    }
    let silent: Vec<&str> = read
        .iter()
        .filter(|(_, schema)| schema.is_none())
        .map(|(place, _)| place.as_str())
        .collect();
    if !silent.is_empty() {
        return Check {
            id,
            outcome: Outcome::Warn,
            summary: format!(
                "the {name} mod on {} doesn't say which {reads} schema it reads",
                silent.join(" and ")
            ),
            fix: Some(fix.to_string()),
        };
    }
    if machines.is_none() {
        let places: Vec<&str> = read.iter().map(|(place, _)| place.as_str()).collect();
        return Check {
            id,
            outcome: Outcome::Warn,
            summary: format!(
                "this heelr and the {name} mod on {} both use {reads} schema {own}{unlisted}",
                places.join(" and ")
            ),
            fix: Some("hc machine ls".to_string()),
        };
    }
    Check {
        id,
        outcome: Outcome::Ok,
        summary: format!("the {name} mod works with this heelr"),
        fix: None,
    }
}

/// A core younger than this was started by the call that asked for its status.
/// `hc server status` starts a stopped core in about 10 ms.
const JUST_STARTED_MS: u64 = 1000;

/// The core is running and answers, and it's the same version as `hc`. After `hc update`
/// the two differ until the core restarts.
///
/// Every `hc` command starts a stopped core before it answers, so the call itself never
/// fails on one. A core that has run for under a second is one this check started.
fn check_core(hc_version: &str, core: anyhow::Result<Core>) -> Check {
    let id = "core-running";
    match core {
        Err(error) => Check {
            id,
            outcome: Outcome::Fail,
            summary: format!("the core didn't answer: {error:#}"),
            fix: Some("hc server start".to_string()),
        },
        Ok(core)
            if core
                .uptime_ms
                .is_some_and(|uptime| uptime < JUST_STARTED_MS) =>
        {
            Check {
                id,
                outcome: Outcome::Fail,
                summary: format!(
                    "the core was stopped. hc started it to answer, {} ms ago",
                    core.uptime_ms.unwrap_or_default()
                ),
                fix: Some("run `heelr status` to see which terminals are left".to_string()),
            }
        }
        Ok(core) if core.version != hc_version => Check {
            id,
            outcome: Outcome::Warn,
            summary: format!("the core runs {} and hc is {hc_version}", core.version),
            fix: Some("hc server restart".to_string()),
        },
        Ok(_) => Check {
            id,
            outcome: Outcome::Ok,
            summary: "the core is running, on the same version as hc".to_string(),
            fix: None,
        },
    }
}

#[cfg(test)]
mod tests;
