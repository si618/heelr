//! The skills Claude Code's installed plugins provide, from its record of what it installed.
//!
//! Claude Code keeps plugins under a plugins root, `~/.claude/plugins` unless
//! `CLAUDE_CODE_PLUGIN_CACHE_DIR` names another, and records each install in
//! `installed_plugins.json` there, with its `scope`, `installPath`, and `version`. A plugin
//! is named `<plugin>@<marketplace>`, which is its key in `enabledPlugins`. Its skills are in
//! `skills/` under its install path, and in each folder its manifest's `skills` field adds.
//! Read from <https://code.claude.com/docs/en/plugins/loading> and
//! <https://code.claude.com/docs/en/plugins-reference> on 2026-12-17.
//!
//! A `user` install is for every project, and a `project` or `local` one for one
//! repository: <https://code.claude.com/docs/en/discover-plugins>. The docs don't say
//! which field names that repository. The record Claude Code 2.1.351 writes gives
//! `projectPath` on each `project` install, so that's what's read for a `project` or a
//! `local` install, and an install that gives none, or has another scope, might or might
//! not be the drover's.

use std::cell::OnceCell;
use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};

use serde_json::Value;

use crate::git;

/// The file under the plugins root that records each install.
const RECORD: &str = "installed_plugins.json";

/// One installed plugin.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Plugin {
    /// `<plugin>@<marketplace>`, as `enabledPlugins` names it.
    pub key: String,
    installs: Vec<Install>,
}

/// One install of a plugin, as the record gives it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Install {
    scope: Scope,
    /// Each folder of its skills: `skills/`, then the ones its manifest adds.
    folders: Vec<PathBuf>,
}

/// Which sessions an install is for.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Scope {
    /// A `user` install: every project.
    Everywhere,
    /// A `project` or `local` install for the repository at this path.
    Project(PathBuf),
    /// A scope the record gives with no repository, or one Heelr doesn't know.
    Unknown,
}

/// Whether a plugin provides a skill for a drover's folder.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Provides {
    No,
    /// An install has the skill, and the record doesn't say whether it's for this folder.
    Might,
    Yes,
}

impl Plugin {
    /// Whether the plugin provides `skill` to a drover that starts in `start`: an install
    /// for it has a folder of skills that holds `<skill>/SKILL.md`, or is itself the folder
    /// `<skill>` holding `SKILL.md`. A `user` install is for every folder. A `project` or
    /// `local` install with a `projectPath` is for `start` when `start` is that path or a
    /// folder below it, or when git gives both the same common directory, as it does for
    /// two worktrees of one repository. When git can't answer for either, the install
    /// might be for `start`. `start_common` holds `start`'s common directory once it's
    /// asked for.
    pub fn provides(
        &self,
        skill: &str,
        start: &Path,
        start_common: &OnceCell<Option<PathBuf>>,
    ) -> Provides {
        self.installs
            .iter()
            .filter(|install| {
                install.folders.iter().any(|folder| {
                    folder.join(skill).join("SKILL.md").is_file()
                        || (folder.file_name().is_some_and(|name| name == skill)
                            && folder.join("SKILL.md").is_file())
                })
            })
            .map(|install| match &install.scope {
                Scope::Everywhere => Provides::Yes,
                Scope::Project(path) if start.starts_with(path) => Provides::Yes,
                Scope::Project(path) => match (
                    start_common.get_or_init(|| git::common_dir(start)),
                    git::common_dir(path),
                ) {
                    (Some(start), Some(project)) if *start == project => Provides::Yes,
                    (Some(_), Some(_)) => Provides::No,
                    _ => Provides::Might,
                },
                Scope::Unknown => Provides::Might,
            })
            .max()
            .unwrap_or(Provides::No)
    }
}

/// The record's path under the plugins root `root`.
pub(super) fn record(root: &Path) -> PathBuf {
    root.join(RECORD)
}

/// The plugins the record under `root` holds. No record means no plugin is installed.
/// `None` when the record is there and can't be read, or isn't the shape the docs give, so
/// what plugins provide isn't known.
pub(super) fn installed(root: &Path) -> Option<Vec<Plugin>> {
    let text = match fs::read_to_string(record(root)) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Some(Vec::new()),
        Err(_) => return None,
    };
    let json: Value = serde_json::from_str(&text).ok()?;
    let mut plugins = Vec::new();
    for (key, installs) in json.get("plugins")?.as_object()? {
        let installs = installs
            .as_array()?
            .iter()
            .filter_map(|install| {
                let path = install.get("installPath").and_then(Value::as_str)?;
                let field = |name: &str| install.get(name).and_then(Value::as_str);
                let scope = match (field("scope"), field("projectPath")) {
                    (Some("user"), _) => Scope::Everywhere,
                    (Some("project" | "local"), Some(project)) if !project.is_empty() => {
                        Scope::Project(PathBuf::from(project))
                    }
                    _ => Scope::Unknown,
                };
                Some(Install {
                    scope,
                    folders: skill_folders(Path::new(path)),
                })
            })
            .collect();
        plugins.push(Plugin {
            key: key.clone(),
            installs,
        });
    }
    Some(plugins)
}

/// The folders of skills of the plugin installed at `install`: `skills/`, then each folder
/// its manifest's `skills` field names, which adds to `skills/`. A path that leaves the
/// plugin's folder is passed over.
fn skill_folders(install: &Path) -> Vec<PathBuf> {
    let mut folders = vec![install.join("skills")];
    let manifest = fs::read_to_string(install.join(".claude-plugin").join("plugin.json"))
        .ok()
        .and_then(|text| serde_json::from_str::<Value>(&text).ok());
    let named: Vec<String> = match manifest.as_ref().and_then(|json| json.get("skills")) {
        Some(Value::String(path)) => vec![path.clone()],
        Some(Value::Array(paths)) => paths
            .iter()
            .filter_map(Value::as_str)
            .map(str::to_string)
            .collect(),
        _ => Vec::new(),
    };
    for path in named {
        let path = Path::new(&path);
        let inside = path
            .components()
            .all(|part| matches!(part, Component::Normal(_) | Component::CurDir));
        if inside {
            folders.push(install.join(path));
        }
    }
    folders
}
