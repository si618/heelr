//! The check that the lists of what each role may run and write reach its agent.

use std::fs;
use std::io::ErrorKind;
use std::path::Path;

use super::{Check, Outcome, Report};
use crate::hc::{
    DROVER_TEMPLATE, REFLECTOR_TEMPLATE, REVIEWER_TEMPLATE, Role, VERIFIER_TEMPLATE,
    WORKER_TEMPLATE,
};
use crate::limits::{self, Folders};
use crate::playbook::front;
use crate::profile::CLAUDE_CODE;
use crate::settings::{PROFILES, profile_files};

/// Each role that runs an agent, with the template that starts it.
const ROLES: [(Role, &str); 5] = [
    (Role::Drover, DROVER_TEMPLATE),
    (Role::Worker, WORKER_TEMPLATE),
    (Role::Reviewer, REVIEWER_TEMPLATE),
    (Role::Verifier, VERIFIER_TEMPLATE),
    (Role::Reflector, REFLECTOR_TEMPLATE),
];

/// `report` with the `limits` check: each installed template of a real agent runs
/// `heelr start`, which gives the agent its role's limits, a rule names each denied folder of
/// this machine, and `agents/` holds no profile file, which this `heelr` doesn't read. Each
/// fault is a warning, because every agent starts. `templates` is the folder herdr-core
/// reads, and a template that isn't there is the `templates` check's.
pub fn with_limits(mut report: Report, templates: Option<&Path>, folders: &Folders) -> Report {
    report.push(check_limits(templates, folders));
    report
}

fn check_limits(templates: Option<&Path>, folders: &Folders) -> Check {
    let id = "limits";
    // Each fault with its fix.
    let mut faults: Vec<(String, String)> = Vec::new();

    let (mut passed_by, mut unread) = (Vec::new(), Vec::new());
    for (_, name) in &ROLES {
        let Some(folder) = templates else { break };
        match fs::read_to_string(folder.join(format!("{name}.md"))) {
            Ok(text) if runs_heelr_start(&front(&text, "command:")) => {}
            Ok(_) => passed_by.push(*name),
            Err(error) if error.kind() == ErrorKind::NotFound => {}
            Err(error) => unread.push(format!("{name}: {error}")),
        }
    }
    if !passed_by.is_empty() {
        faults.push((
            format!(
                "Heelr's limits don't reach an agent started from {}, whose command isn't `heelr start`",
                passed_by.join(", ")
            ),
            "just install-templates".to_string(),
        ));
    }
    if !unread.is_empty() {
        faults.push((
            format!("a template wasn't read: {}", unread.join(", ")),
            "just install-templates".to_string(),
        ));
    }

    let every: Vec<(&Role, limits::Limits)> = ROLES
        .iter()
        .filter_map(|(role, _)| Some((role, limits::of(role, folders)?)))
        .collect();
    let mut unnamed = CLAUDE_CODE.syntax.unnamed(folders);
    unnamed.sort_unstable();
    unnamed.dedup();
    if !unnamed.is_empty() {
        faults.push((
            format!(
                "no rule of `{}` can name {}, so no agent is denied writes there",
                CLAUDE_CODE.name,
                unnamed.join(", ")
            ),
            "move it to a folder on this machine's own drive, with a name in Unicode".to_string(),
        ));
    }

    match folders.heelr_config().map(profile_files) {
        None => {}
        Some(Ok(files)) if files.is_empty() => {}
        Some(Ok(files)) => faults.push((
            format!(
                "this heelr reads no profile file, so {} in {PROFILES}/ in its config folder changes no agent",
                files.join(", ")
            ),
            "remove it, or leave it for a heelr that reads it".to_string(),
        )),
        Some(Err(error)) => faults.push((
            format!("the profile files weren't read: {error:#}"),
            format!("make {PROFILES}/ in Heelr's config folder readable"),
        )),
    }

    if faults.is_empty() {
        return Check {
            id,
            outcome: Outcome::Ok,
            summary: summary(&every, folders),
            fix: None,
        };
    }
    let (said, mut fixes): (Vec<String>, Vec<String>) = faults.into_iter().unzip();
    fixes.dedup();
    Check {
        id,
        outcome: Outcome::Warn,
        summary: said.join("; "),
        fix: Some(fixes.join("; ")),
    }
}

/// Whether a template's `command` runs `heelr start`, alone or after the `PATH` that
/// `just install-templates` puts in front.
fn runs_heelr_start(command: &str) -> bool {
    command == "heelr start" || command.ends_with(" heelr start")
}

/// What the limits deny, for a check that passes: each command with the roles it's denied, the
/// paths, and where each link leads, which it doesn't say is denied: no rule can name some paths.
fn summary(every: &[(&Role, limits::Limits)], folders: &Folders) -> String {
    let denied: Vec<&str> = every
        .iter()
        .filter(|(_, limits)| !limits.deny.is_empty())
        .map(|(role, _)| role.as_str())
        .collect();
    let commands = every
        .iter()
        .map(|(_, limits)| &limits.deny)
        .find(|deny| !deny.is_empty())
        .map_or_else(String::new, |deny| deny.join("`, `"));
    let links: String = folders
        .links()
        .map(|link| {
            let (path, real) = (link.path.display(), link.real.display());
            format!(". {path} is a link to {real}")
        })
        .collect();
    format!(
        "`heelr start` denies `{commands}` to the {}, and denies every role writes to Heelr's settings and profile files and Reavr's folders{links}",
        denied.join(", ")
    )
}

#[cfg(test)]
mod tests;
