//! Whether the agent a space's drover or a worker runs can load the skills its playbook names.
//!
//! A playbook works from its own summaries without its skills, so what this finds is a
//! warning, never a refusal. It reads files and changes none of them.
//!
//! Only Claude Code is checked. It loads a skill from a folder `<name>/SKILL.md` in
//! `skills/` in its config folder, and in `.claude/skills/` of the folder it starts in and
//! each folder above it to the repository's root. An installed plugin provides skills
//! too, which [`plugins`] finds, when `enabledPlugins` doesn't turn the plugin off.
//! `skillOverrides` in a settings file maps a skill's name to `on`, `name-only`,
//! `user-invocable-only`, or `off`, and the last two hide the skill from the agent. It
//! doesn't apply to a skill from a plugin installed from a marketplace. A key in a higher
//! settings file wins: `.claude/settings.local.json` at the repository's root, which is
//! the main checkout's for a worktree, then `.claude/settings.local.json` and
//! `.claude/settings.json` of the folder it starts in, then `settings.json` in its config
//! folder. Read from
//! <https://code.claude.com/docs/en/skills> and
//! <https://code.claude.com/docs/en/settings> on 2026-12-17, for Claude Code 2.1.351.

use std::cell::OnceCell;
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::git;
use crate::hc::DROVER_TEMPLATE;
use crate::hc::Role;
use crate::playbook;
use crate::profile::{self, CLAUDE_CODE};
use crate::stamp;
use crate::state::{Platform, Space};
use crate::status::Entry;
use crate::usage::claude_code_config_folder_from_env;

mod plugins;

/// The file of the drover's template, which says what program the drover runs.
fn drover_template_file() -> String {
    format!("{DROVER_TEMPLATE}.md")
}

/// The values of `skillOverrides` that hide a skill from the agent.
const HIDDEN: [&str; 2] = ["off", "user-invocable-only"];

/// Where Claude Code looks for a drover's or a worker's skills and their switches.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Places {
    /// Claude Code's config folder, which holds its personal `skills/` and the user's
    /// `settings.json`. `None` when no variable names a home folder.
    pub config: Option<PathBuf>,
    /// Claude Code's plugins root, which holds its record of installed plugins. `None`
    /// when no variable names a home folder.
    pub plugins: Option<PathBuf>,
    /// The folder the drover or the worker starts in.
    pub start: PathBuf,
    /// The engineer's home folder. Claude Code keeps a repository's local settings in the
    /// start folder when the repository's root is this folder.
    pub home: Option<PathBuf>,
    /// Whether the agent runs on Windows, where Claude Code keeps a repository's local
    /// settings in the start folder.
    pub windows: bool,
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
    /// No folder Claude Code looks in holds `<skill>/SKILL.md`, and no installed plugin
    /// provides it.
    NotInstalled,
    /// No folder Claude Code looks in holds `<skill>/SKILL.md`, and its record of installed
    /// plugins, `record`, couldn't be read, so a plugin might provide it.
    NotFound { record: PathBuf },
    /// `skillOverrides` in `file` sets the skill to `value`, which hides it.
    TurnedOff { file: PathBuf, value: String },
    /// Only the plugin `plugin` provides it, and `enabledPlugins` in `file` turns that off.
    PluginOff { plugin: String, file: PathBuf },
    /// The plugin `plugin` provides it from an install whose record doesn't say it's for
    /// this repository, so a plugin might provide it.
    PluginScope { plugin: String },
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
                        Why::NotFound { record } => write!(
                            text,
                            " `{}` isn't in a skills folder, and {} couldn't be read, so a plugin might provide it;",
                            skill.skill,
                            record.display()
                        ),
                        Why::PluginScope { plugin } => write!(
                            text,
                            " `{}` comes from the plugin `{plugin}`, and its install record doesn't say it's for this repository, so it might not load;",
                            skill.skill
                        ),
                        Why::PluginOff { plugin, file } => write!(
                            text,
                            " `{}` comes from the plugin `{plugin}`, which `enabledPlugins` turns off in {};",
                            skill.skill,
                            file.display()
                        ),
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
            match &skill.why {
                Why::NotInstalled => {}
                Why::NotFound { .. } => fixes.push(format!(
                    "see in Claude Code's `/plugin` whether a plugin provides `{}` before you install it",
                    skill.skill
                )),
                Why::TurnedOff { file, .. } => fixes.push(format!(
                    "remove `{}` from `skillOverrides` in {}, or set it to `on`",
                    skill.skill,
                    file.display()
                )),
                Why::PluginScope { plugin } => fixes.push(format!(
                    "see in Claude Code's `/plugin` whether `{plugin}` is installed for this repository"
                )),
                Why::PluginOff { plugin, file } => fixes.push(format!(
                    "set `{plugin}` to true in `enabledPlugins` in {}",
                    file.display()
                )),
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
/// else its first word. `just install-templates` writes `export PATH=...; exec <command>`.
/// `None` when it has no command.
pub fn program(text: &str) -> Option<String> {
    let command = playbook::front(text, "command:");
    let mut words = command.split_whitespace();
    let first = words.next()?;
    let after_exec = words.skip_while(|word| *word != "exec").nth(1);
    Some(after_exec.unwrap_or(first).to_string())
}

/// Whether `program` is `name`, by itself or as a path that ends in it.
fn is(program: &str, name: &str) -> bool {
    let file = program.rsplit(['/', '\\']).next().unwrap_or(program);
    file.trim_suffix(".exe") == name
}

/// Whether `program` is Claude Code, which a template whose command isn't `heelr start` names.
fn is_claude(program: &str) -> bool {
    is(program, CLAUDE_CODE.program)
}

/// Checks the skills the space's copy of its playbook names, for the agent the drover's
/// template in `templates` runs. `None` when the space has no playbook, or it names no
/// skill.
pub fn of_space(space: &Space, templates: Option<&Path>, places: &Places) -> Option<Skills> {
    of_template(space, DROVER_TEMPLATE, templates, places)
}

/// The skills the space's copy of its playbook names that the agent the template `name` runs
/// can load, in the playbook's order. Empty too when that can't be checked.
pub(crate) fn loadable(
    space: &Space,
    name: &str,
    templates: Option<&Path>,
    places: &Places,
) -> Vec<String> {
    let Some(Skills::Checked {
        mut named,
        unavailable,
    }) = of_template(space, name, templates, places)
    else {
        return Vec::new();
    };
    named.retain(|skill| unavailable.iter().all(|it| it.skill != *skill));
    named
}

/// [`of_space`] for the agent that the template `name` runs.
fn of_template(
    space: &Space,
    name: &str,
    templates: Option<&Path>,
    places: &Places,
) -> Option<Skills> {
    let text = fs::read_to_string(space.playbook()).ok()?;
    let named = playbook::skills(&text);
    if named.is_empty() {
        return None;
    }
    let template =
        templates.and_then(|folder| fs::read_to_string(folder.join(format!("{name}.md"))).ok());
    Some(check(&named, template.as_deref(), places))
}

/// The folder the space's live drover started in, from its terminals `live`. `None` when
/// it has no live drover, or `hc` gave no folder for it.
pub fn drover_folder(live: &[Entry]) -> Option<PathBuf> {
    live.iter()
        .find(|entry| entry.role == Some(Role::Drover))
        .and_then(|entry| entry.cwd.as_deref())
        .filter(|cwd| !cwd.is_empty())
        .map(PathBuf::from)
}

/// The plugins root: the folder `CLAUDE_CODE_PLUGIN_CACHE_DIR` names, else `plugins` in
/// Claude Code's config folder `config`. `var` reads an environment variable.
pub fn plugins_root(
    config: Option<&Path>,
    var: impl Fn(&str) -> Option<std::ffi::OsString>,
) -> Option<PathBuf> {
    var("CLAUDE_CODE_PLUGIN_CACHE_DIR")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .or_else(|| config.map(|config| config.join("plugins")))
}

/// Where this process's Claude Code keeps its skills, for an agent that starts in `start`,
/// or else in the folder this runs in. `None` when neither is known.
pub fn places_from_env(start: Option<PathBuf>) -> Option<Places> {
    let config = claude_code_config_folder_from_env();
    Some(Places {
        plugins: plugins_root(config.as_deref(), |name| std::env::var_os(name)),
        config,
        start: match start {
            Some(start) => start,
            None => std::env::current_dir().ok()?,
        },
        home: std::env::var_os(match Platform::current() {
            Platform::Windows => "USERPROFILE",
            Platform::Linux | Platform::MacOs => "HOME",
        })
        .filter(|home| !home.is_empty())
        .map(PathBuf::from),
        windows: Platform::current() == Platform::Windows,
    })
}

/// [`of_space`] for the space `space` under the state folder `root`, with the templates
/// folder and the places this process's environment gives, for a drover that starts in
/// `start`, or else in the folder this runs in.
pub fn of_space_from_env(root: &Path, space: &str, start: Option<PathBuf>) -> Option<Skills> {
    let space = Space::own(root, space).ok()?;
    let templates = stamp::templates_folder(Platform::current(), |name| std::env::var_os(name));
    of_space(&space, templates.as_deref(), &places_from_env(start)?)
}

/// Checks `named` for the agent that the template `template` runs. A template that isn't there,
/// or runs another agent, skips the check, and the reason calls it the drover's.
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
        // `heelr start` runs the agent `heelr up` labels the drover with, which is the default.
        Some(program) if is(&program, "heelr") && profile::DEFAULT == CLAUDE_CODE.name => {}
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
    let installed = places.plugins.as_deref().and_then(plugins::installed);
    // Asked once, and only when a plugin is installed for one repository.
    let start_common = OnceCell::new();
    let unavailable = named
        .iter()
        .filter_map(|skill| {
            let why = why(
                skill,
                &folders,
                &settings,
                installed.as_deref(),
                places,
                &start_common,
            )?;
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

/// Why the agent can't load `skill`, or `None` when it can. A plugin that provides it and
/// that `enabledPlugins` leaves on is enough, because `skillOverrides` doesn't reach a
/// marketplace plugin's skill. `installed` is `None` when the record of installed plugins
/// couldn't be read.
fn why(
    skill: &str,
    folders: &[PathBuf],
    settings: &[PathBuf],
    installed: Option<&[plugins::Plugin]>,
    places: &Places,
    start_common: &OnceCell<Option<PathBuf>>,
) -> Option<Why> {
    if !plain(skill) {
        return Some(Why::NotInstalled);
    }
    let mut off = None;
    let mut might = None;
    for plugin in installed.unwrap_or_default() {
        let provides = plugin.provides(skill, &places.start, start_common);
        if provides == plugins::Provides::No {
            continue;
        }
        match plugin_off(&plugin.key, settings) {
            // A plugin that's on and is for this folder provides the skill.
            None if provides == plugins::Provides::Yes => return None,
            None => might = might.or(Some(plugin.key.clone())),
            Some(file) => off = off.or(Some((plugin.key.clone(), file))),
        }
    }
    if folders
        .iter()
        .any(|folder| folder.join(skill).join("SKILL.md").is_file())
    {
        return hidden(skill, settings);
    }
    if let Some(plugin) = might {
        return Some(Why::PluginScope { plugin });
    }
    if let Some((plugin, file)) = off {
        return Some(Why::PluginOff { plugin, file });
    }
    match (installed, &places.plugins) {
        (None, Some(root)) => Some(Why::NotFound {
            record: plugins::record(root),
        }),
        _ => Some(Why::NotInstalled),
    }
}

/// The settings file that turns the plugin `key` off: the highest of `files` whose
/// `enabledPlugins` sets it, when that sets it to false. A plugin no file sets is on,
/// because installing one writes it there.
fn plugin_off(key: &str, files: &[PathBuf]) -> Option<PathBuf> {
    for file in files {
        let Some(on) =
            read_json(file).and_then(|json| json.get("enabledPlugins")?.get(key)?.as_bool())
        else {
            continue;
        };
        return (!on).then(|| file.clone());
    }
    None
}

/// The JSON in `file`. `None` when it can't be read or isn't JSON, which counts as a file
/// that sets nothing.
fn read_json(file: &Path) -> Option<serde_json::Value> {
    fs::read_to_string(file)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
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

/// The settings files that can hold `skillOverrides`, the highest first: the local file at
/// the repository's root, which [`local_root`] finds, the start folder's local and shared
/// files, then the user's. Managed settings aren't read.
fn settings_files(places: &Places) -> Vec<PathBuf> {
    let project = places.start.join(".claude");
    let mut files: Vec<PathBuf> = local_root(places)
        .map(|root| root.join(".claude").join("settings.local.json"))
        .into_iter()
        .collect();
    files.extend([
        project.join("settings.local.json"),
        project.join("settings.json"),
    ]);
    files.extend(
        places
            .config
            .iter()
            .map(|config| config.join("settings.json")),
    );
    files
}

/// The folder whose `.claude/settings.local.json` Claude Code reads for a drover that
/// starts in a folder of a git repository other than its root: the repository's root, or
/// for a worktree the main checkout's root. Claude Code still reads a local file in the
/// start folder, and the root's value wins. `None` outside a repository, at the root, in a
/// bare repository's worktree, on Windows, and when the root is the home folder, where
/// Claude Code reads the start folder's alone. Claude Code also keeps it in the start folder when the root, its `.git`,
/// or its `.claude` isn't the engineer's, which isn't checked.
fn local_root(places: &Places) -> Option<PathBuf> {
    if places.windows {
        return None;
    }
    let common = git::common_dir(&places.start)?;
    // A worktree's common directory is the main checkout's `.git`. A bare repository has
    // no main checkout, and Claude Code 2.1.352 then reads the start folder's file alone.
    let root = match common.file_name() {
        Some(name) if name == ".git" => common.parent()?.to_path_buf(),
        _ => return None,
    };
    let same = |a: &Path, b: &Path| match (fs::canonicalize(a), fs::canonicalize(b)) {
        (Ok(a), Ok(b)) => a == b,
        _ => a == b,
    };
    if same(&root, &places.start) || places.home.as_deref().is_some_and(|home| same(&root, home)) {
        return None;
    }
    Some(root)
}

/// Why `skill` is hidden, from the highest of `files` whose `skillOverrides` sets it.
/// `None` when that file leaves it on, or no file sets it. A file that can't be read or
/// isn't JSON is passed over, as one that sets nothing.
fn hidden(skill: &str, files: &[PathBuf]) -> Option<Why> {
    for file in files {
        let Some(value) = read_json(file).and_then(|json| {
            json.get("skillOverrides")?
                .get(skill)?
                .as_str()
                .map(str::to_string)
        }) else {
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
