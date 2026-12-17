//! Whether the agent a space's drover runs can load the skills its playbook names.
//!
//! A playbook works from its own summaries without its skills, so what this finds is a
//! warning, never a refusal. It reads files and changes none of them.
//!
//! Only Claude Code is checked. It loads a skill from a folder `<name>/SKILL.md` in
//! `skills/` in its config folder, and in `.claude/skills/` of the folder it starts in and
//! each folder above it to the repository's root. A plugin's skills are named
//! `<plugin>:<skill>`, so a playbook's plain name never means one. `skillOverrides` in a
//! settings file maps a skill's name to `on`, `name-only`, `user-invocable-only`, or
//! `off`, and the last two hide the skill from the agent. A key in a higher settings
//! file wins: `.claude/settings.local.json`, then `.claude/settings.json` of the folder it
//! starts in, then `settings.json` in its config folder. Read from
//! <https://code.claude.com/docs/en/skills> and
//! <https://code.claude.com/docs/en/settings> on 2026-12-17, for Claude Code 2.1.351.

use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::hc::DROVER_TEMPLATE;
use crate::playbook;
use crate::stamp;
use crate::state::{Platform, Space};
use crate::usage::claude_code_config_folder_from_env;

/// The file of the drover's template, which says what program the drover runs.
fn drover_template_file() -> String {
    format!("{DROVER_TEMPLATE}.md")
}

/// The program Claude Code runs as.
const CLAUDE: &str = "claude";

/// The values of `skillOverrides` that hide a skill from the agent.
const HIDDEN: [&str; 2] = ["off", "user-invocable-only"];

/// Where Claude Code looks for a drover's skills and their switches.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Places {
    /// Claude Code's config folder, which holds its personal `skills/` and the user's
    /// `settings.json`. `None` when no variable names a home folder.
    pub config: Option<PathBuf>,
    /// The folder the drover starts in.
    pub start: PathBuf,
}

/// What the check found for a playbook's skills.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "outcome", rename_all = "kebab-case")]
pub enum Skills {
    /// Claude Code was checked. Each skill it can't load is in `unavailable`, in the
    /// playbook's order, and an empty list means it can load them all.
    Checked {
        named: Vec<String>,
        unavailable: Vec<Unavailable>,
    },
    /// The drover doesn't run Claude Code, or what it runs isn't known.
    Skipped { reason: String },
}

/// A skill the drover's agent can't load, and why.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Unavailable {
    pub skill: String,
    #[serde(flatten)]
    pub why: Why,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "why", rename_all = "kebab-case")]
pub enum Why {
    /// No folder Claude Code looks in holds `<skill>/SKILL.md`.
    NotInstalled,
    /// `skillOverrides` in `file` sets the skill to `value`, which hides it.
    TurnedOff { file: PathBuf, value: String },
}

impl Skills {
    /// Whether anything needs the engineer: a skill the agent can't load.
    pub fn warns(&self) -> bool {
        matches!(self, Self::Checked { unavailable, .. } if !unavailable.is_empty())
    }

    /// One line on what the check found.
    pub fn summary(&self) -> String {
        match self {
            Self::Skipped { reason } => format!("the playbook's skills weren't checked: {reason}"),
            Self::Checked { named, unavailable } if unavailable.is_empty() => format!(
                "Claude Code can load the {} the space's playbook names",
                count(named.len(), "skill")
            ),
            Self::Checked { named, unavailable } => {
                let mut text = format!(
                    "Claude Code can't load {} of the {} the space's playbook names, so the drover works from the playbook's summary for {}:",
                    unavailable.len(),
                    count(named.len(), "skill"),
                    if unavailable.len() == 1 { "it" } else { "them" }
                );
                for skill in unavailable {
                    let _ = match &skill.why {
                        Why::NotInstalled => write!(text, " `{}` isn't installed;", skill.skill),
                        Why::TurnedOff { file, value } => write!(
                            text,
                            " `{}` is turned off, set to `{value}` in `skillOverrides` in {};",
                            skill.skill,
                            file.display()
                        ),
                    };
                }
                text.pop();
                text
            }
        }
    }

    /// What fixes each skill the agent can't load, when there's one. `config` is Claude
    /// Code's config folder, where a skill of the engineer's own is installed.
    pub fn fix(&self, config: Option<&Path>) -> Option<String> {
        let Self::Checked { unavailable, .. } = self else {
            return None;
        };
        let mut fixes = Vec::new();
        let missing: Vec<&str> = unavailable
            .iter()
            .filter(|skill| skill.why == Why::NotInstalled)
            .map(|skill| skill.skill.as_str())
            .collect();
        if !missing.is_empty() {
            let folder = config.map_or_else(
                || "skills/ in Claude Code's config folder".to_string(),
                |config| config.join("skills").display().to_string(),
            );
            fixes.push(format!(
                "install `{}` as <name>/SKILL.md in {folder}",
                missing.join("`, `")
            ));
        }
        for skill in unavailable {
            if let Why::TurnedOff { file, .. } = &skill.why {
                fixes.push(format!(
                    "remove `{}` from `skillOverrides` in {}, or set it to `on`",
                    skill.skill,
                    file.display()
                ));
            }
        }
        (!fixes.is_empty()).then(|| fixes.join("; "))
    }
}

/// `n` of `what`, with `what` made plural when `n` isn't 1.
fn count(n: usize, what: &str) -> String {
    if n == 1 {
        format!("1 {what}")
    } else {
        format!("{n} {what}s")
    }
}

/// The program the template `text` runs: the word after `exec` in its `command:` line, or
/// else its first word. `just install-templates` writes `export PATH=...; exec <program>`.
/// `None` when it has no command.
pub fn program(text: &str) -> Option<String> {
    let command = playbook::front(text, "command:");
    let mut words = command.split_whitespace();
    let first = words.next()?;
    let after_exec = words.skip_while(|word| *word != "exec").nth(1);
    Some(after_exec.unwrap_or(first).to_string())
}

/// Whether `program` is Claude Code, by its name or by a path that ends in it.
fn is_claude(program: &str) -> bool {
    let name = program.rsplit(['/', '\\']).next().unwrap_or(program);
    let name = name.strip_suffix(".exe").unwrap_or(name);
    name == CLAUDE
}

/// Checks the skills the space's copy of its playbook names, for the agent the drover's
/// template in `templates` runs. `None` when the space has no playbook, or it names no
/// skill.
pub fn of_space(space: &Space, templates: Option<&Path>, places: &Places) -> Option<Skills> {
    let text = fs::read_to_string(space.playbook()).ok()?;
    let named = playbook::skills(&text);
    if named.is_empty() {
        return None;
    }
    let template =
        templates.and_then(|folder| fs::read_to_string(folder.join(drover_template_file())).ok());
    Some(check(&named, template.as_deref(), places))
}

/// Where this process's Claude Code keeps its skills, for a drover that starts in the
/// folder this runs in. `None` when that folder can't be read.
pub fn places_from_env() -> Option<Places> {
    Some(Places {
        config: claude_code_config_folder_from_env(),
        start: std::env::current_dir().ok()?,
    })
}

/// [`of_space`] for the space `space` under the state folder `root`, with the templates
/// folder and the places this process's environment gives.
pub fn of_space_from_env(root: &Path, space: &str) -> Option<Skills> {
    let space = Space::own(root, space).ok()?;
    let templates = stamp::templates_folder(Platform::current(), |name| std::env::var_os(name));
    of_space(&space, templates.as_deref(), &places_from_env()?)
}

/// Checks `named` for the agent that the drover's template `template` runs. A template
/// that isn't there, or runs another agent, skips the check.
pub fn check(named: &[String], template: Option<&str>, places: &Places) -> Skills {
    let Some(template) = template else {
        return Skills::Skipped {
            reason: format!(
                "the drover's template, {DROVER_TEMPLATE}, isn't installed, so its agent isn't known"
            ),
        };
    };
    match program(template) {
        Some(program) if is_claude(&program) => {}
        Some(program) => {
            return Skills::Skipped {
                reason: format!(
                    "the drover runs `{program}`, and Heelr checks skills for Claude Code alone"
                ),
            };
        }
        None => {
            return Skills::Skipped {
                reason: format!(
                    "the drover's template, {}, has no command",
                    drover_template_file()
                ),
            };
        }
    }
    let folders = skill_folders(places);
    let settings = settings_files(places);
    let unavailable = named
        .iter()
        .filter_map(|skill| {
            let why = if !plain(skill)
                || !folders
                    .iter()
                    .any(|folder| folder.join(skill).join("SKILL.md").is_file())
            {
                Why::NotInstalled
            } else {
                hidden(skill, &settings)?
            };
            Some(Unavailable {
                skill: skill.clone(),
                why,
            })
        })
        .collect();
    Skills::Checked {
        named: named.to_vec(),
        unavailable,
    }
}

/// Whether `name` can be a folder's name in `skills/`: no path in it.
fn plain(name: &str) -> bool {
    !name.is_empty()
        && name != "."
        && name != ".."
        && name
            .chars()
            .all(|c| c.is_alphanumeric() || matches!(c, '-' | '_' | '.'))
}

/// The folders Claude Code loads skills from, for a drover that starts in `start`: the
/// personal one, then `.claude/skills/` from the start folder up to the repository's
/// root, a folder that holds `.git`.
fn skill_folders(places: &Places) -> Vec<PathBuf> {
    let mut folders: Vec<PathBuf> = places
        .config
        .iter()
        .map(|config| config.join("skills"))
        .collect();
    for folder in places.start.ancestors() {
        folders.push(folder.join(".claude").join("skills"));
        if folder.join(".git").exists() {
            break;
        }
    }
    folders
}

/// The settings files that can hold `skillOverrides`, the highest first. Managed settings
/// aren't read.
fn settings_files(places: &Places) -> Vec<PathBuf> {
    let project = places.start.join(".claude");
    let mut files = vec![
        project.join("settings.local.json"),
        project.join("settings.json"),
    ];
    files.extend(
        places
            .config
            .iter()
            .map(|config| config.join("settings.json")),
    );
    files
}

/// Why `skill` is hidden, from the highest of `files` whose `skillOverrides` sets it.
/// `None` when that file leaves it on, or no file sets it. A file that can't be read or
/// isn't JSON is passed over, as one that sets nothing.
fn hidden(skill: &str, files: &[PathBuf]) -> Option<Why> {
    for file in files {
        let Some(value) = fs::read_to_string(file)
            .ok()
            .and_then(|text| serde_json::from_str::<serde_json::Value>(&text).ok())
            .and_then(|json| {
                json.get("skillOverrides")?
                    .get(skill)?
                    .as_str()
                    .map(str::to_string)
            })
        else {
            continue;
        };
        return HIDDEN.contains(&value.as_str()).then(|| Why::TurnedOff {
            file: file.clone(),
            value,
        });
    }
    None
}

#[cfg(test)]
mod tests;
