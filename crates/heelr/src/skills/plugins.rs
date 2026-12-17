//! The skills Claude Code's installed plugins provide, from its record of what it installed.
//!
//! Claude Code keeps plugins under a plugins root, `~/.claude/plugins` unless
//! `CLAUDE_CODE_PLUGIN_CACHE_DIR` names another, and records each install in
//! `installed_plugins.json` there, with its `scope`, `installPath`, and `version`. A plugin
//! is named `<plugin>@<marketplace>`, which is its key in `enabledPlugins`. Its skills are in
//! `skills/` under its install path, and in each folder its manifest's `skills` field adds.
//! Read from <https://code.claude.com/docs/en/plugins/loading> and
//! <https://code.claude.com/docs/en/plugins-reference> on 2026-12-17.

use std::fs;
use std::path::{Component, Path, PathBuf};

use serde_json::Value;

/// The file under the plugins root that records each install.
const RECORD: &str = "installed_plugins.json";

/// One installed plugin.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Plugin {
    /// `<plugin>@<marketplace>`, as `enabledPlugins` names it.
    pub key: String,
    /// Each folder of its skills: `skills/`, then the ones its manifest adds.
    folders: Vec<PathBuf>,
}

impl Plugin {
    /// Whether the plugin provides `skill`: a folder of its skills holds `<skill>/SKILL.md`,
    /// or is itself the folder `<skill>` holding `SKILL.md`.
    pub fn provides(&self, skill: &str) -> bool {
        self.folders.iter().any(|folder| {
            folder.join(skill).join("SKILL.md").is_file()
                || (folder.file_name().is_some_and(|name| name == skill)
                    && folder.join("SKILL.md").is_file())
        })
    }
}

/// The record's path under the plugins root `root`.
pub(super) fn record(root: &Path) -> PathBuf {
    root.join(RECORD)
}

/// The plugins the record under `root` holds, each once. `None` when the record can't be
/// read or isn't the shape the docs give, so what plugins provide isn't known.
pub(super) fn installed(root: &Path) -> Option<Vec<Plugin>> {
    let text = fs::read_to_string(record(root)).ok()?;
    let json: Value = serde_json::from_str(&text).ok()?;
    let mut plugins = Vec::new();
    for (key, installs) in json.get("plugins")?.as_object()? {
        let mut folders = Vec::new();
        for install in installs.as_array()? {
            let Some(path) = install.get("installPath").and_then(Value::as_str) else {
                continue;
            };
            let path = PathBuf::from(path);
            for folder in skill_folders(&path) {
                if !folders.contains(&folder) {
                    folders.push(folder);
                }
            }
        }
        plugins.push(Plugin {
            key: key.clone(),
            folders,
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
