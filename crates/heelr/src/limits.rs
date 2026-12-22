//! What each role's agent may run, and what it may not run or write, as lists that hold
//! commands and paths and no agent's syntax. `heelr start` gives them to the terminal's
//! agent, as its profile renders them. PLAN.md: "Limits a role can't override".

use std::env;
use std::ffi::OsString;
use std::path::{self, Path, PathBuf};

use crate::hc::Role;
use crate::settings;
use crate::state::{self, Platform};

/// The variable that names Reavr's state folder, in place of the platform's own.
const REAVR_STATE_VARIABLE: &str = "REAVR_STATE";

/// The commands that push a branch, or that read or change a pull request.
const PUSH_AND_PULL_REQUEST: [&str; 3] = ["git push", "gh pr", "az repos pr"];

/// The git commands a role that judges work reads it with.
const GIT_READS: [&str; 9] = [
    "git diff",
    "git show",
    "git log",
    "git blame",
    "git grep",
    "git ls-tree",
    "git ls-files",
    "git cat-file",
    "git rev-parse",
];

/// The paths no role writes: a folder, and what under it is denied, where `*` is any one
/// name and `**` is everything below.
const DENIED_WRITES: [(Folder, &str); 5] = [
    (Folder::HeelrConfig, "settings.json"),
    (Folder::HeelrState, "spaces/*/settings.json"),
    (Folder::HeelrConfig, "agents/**"),
    (Folder::ReavrState, "**"),
    (Folder::ReavrConfig, "**"),
];

/// What limits one role's agent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Limits {
    /// The commands a role that only reads may run, beside its agent's own tools for reading
    /// and searching files. It may do nothing else. `None` for a role that writes, which may
    /// do anything the other two lists don't deny.
    pub allow: Option<Vec<&'static str>>,
    /// The commands the role may not run.
    pub deny: Vec<&'static str>,
    /// The paths the role may not write.
    pub deny_writes: Vec<Pattern>,
}

/// The limits of `role`, with `folders` where this machine has them. `None` for a role that
/// runs no agent, so nothing starts one there without limits.
pub fn of(role: &Role, folders: &Folders) -> Option<Limits> {
    let reads = |own: &[&'static str], git: &[&'static str]| Some([own, git].concat());
    let allow = match role {
        Role::Drover | Role::Worker => None,
        Role::Reviewer => reads(
            &["heelr review finding", "heelr review done", "heelr learn"],
            &GIT_READS,
        ),
        Role::Verifier => reads(&["heelr review vote", "heelr learn"], &GIT_READS),
        Role::Reflector => reads(&["heelr reflect suggest", "heelr reflect done"], &[]),
        Role::Watch | Role::Other(_) => return None,
    };
    // The drover pushes and opens a pull request when the engineer asks, until
    // `heelr pr open` does it.
    let deny = match role {
        Role::Drover => Vec::new(),
        _ => PUSH_AND_PULL_REQUEST.to_vec(),
    };
    Some(Limits {
        allow,
        deny,
        deny_writes: folders.denied_writes(),
    })
}

/// A path a role may not write, whose parts `/` joins on every platform.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pattern {
    /// Under the engineer's home folder.
    Home(String),
    /// `under` in a folder that isn't where its platform puts it.
    Absolute { folder: String, under: &'static str },
}

/// A folder that holds a path no role writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Folder {
    HeelrConfig,
    HeelrState,
    ReavrConfig,
    ReavrState,
}

impl Folder {
    /// Where the folder is under the home folder, on Linux, macOS, and Windows.
    const fn defaults(self) -> [&'static str; 3] {
        match self {
            Self::HeelrConfig => [
                ".config/heelr",
                "Library/Application Support/heelr",
                "AppData/Roaming/heelr",
            ],
            Self::HeelrState => [
                ".local/state/heelr",
                "Library/Application Support/heelr",
                "AppData/Local/heelr",
            ],
            Self::ReavrConfig => [
                ".config/reavr",
                "Library/Application Support/reavr",
                "AppData/Roaming/reavr",
            ],
            Self::ReavrState => [
                ".local/state/reavr",
                "Library/Application Support/reavr",
                "AppData/Local/reavr",
            ],
        }
    }
}

/// Where this machine has the folders that hold the paths no role writes. One is `None` when
/// no variable names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Folders {
    platform: Platform,
    home: Option<PathBuf>,
    heelr_config: Option<PathBuf>,
    heelr_state: Option<PathBuf>,
    reavr_config: Option<PathBuf>,
    reavr_state: Option<PathBuf>,
}

impl Folders {
    /// The folders on `platform`, where `var` reads an environment variable. A variable set
    /// to nothing counts as unset.
    pub fn of(platform: Platform, var: impl Fn(&str) -> Option<OsString>) -> Self {
        let named = |name: &str| {
            var(name)
                .filter(|value| !value.is_empty())
                .map(PathBuf::from)
        };
        Self {
            platform,
            home: named(match platform {
                Platform::Linux | Platform::MacOs => "HOME",
                Platform::Windows => "USERPROFILE",
            }),
            heelr_config: settings::folder(platform, &var),
            heelr_state: state::root(platform, &var).ok(),
            reavr_config: settings::platform_folder(platform, &var)
                .map(|folder| folder.join("reavr")),
            reavr_state: named(REAVR_STATE_VARIABLE).or_else(|| {
                state::platform_folder(platform, &var).map(|folder| folder.join("reavr"))
            }),
        }
    }

    /// The folders for this process. A relative one is under the folder it runs in.
    pub fn from_env() -> Self {
        let absolute = |folder: Option<PathBuf>| {
            folder.map(|folder| path::absolute(&folder).unwrap_or(folder))
        };
        let folders = Self::of(Platform::current(), |name| env::var_os(name));
        Self {
            platform: folders.platform,
            home: folders.home,
            heelr_config: absolute(folders.heelr_config),
            heelr_state: absolute(folders.heelr_state),
            reavr_config: absolute(folders.reavr_config),
            reavr_state: absolute(folders.reavr_state),
        }
    }

    /// Heelr's config folder, which holds `agents/`.
    pub fn heelr_config(&self) -> Option<&Path> {
        self.heelr_config.as_deref()
    }

    /// Each path no role writes: where every platform puts it, and where this machine has it
    /// when that's somewhere else.
    fn denied_writes(&self) -> Vec<Pattern> {
        let mut patterns = Vec::new();
        for (folder, under) in DENIED_WRITES {
            let homes = folder
                .defaults()
                .map(|default| Pattern::Home(format!("{default}/{under}")));
            let moved = self
                .moved(folder)
                .map(|folder| Pattern::Absolute { folder, under });
            for pattern in homes.into_iter().chain(moved) {
                // macOS has a program's state and its config in one folder.
                if !patterns.contains(&pattern) {
                    patterns.push(pattern);
                }
            }
        }
        patterns
    }

    /// Where this machine has `folder`, when that isn't one of [`Folder::defaults`].
    fn moved(&self, folder: Folder) -> Option<String> {
        let place = self.text(match folder {
            Folder::HeelrConfig => self.heelr_config.as_deref(),
            Folder::HeelrState => self.heelr_state.as_deref(),
            Folder::ReavrConfig => self.reavr_config.as_deref(),
            Folder::ReavrState => self.reavr_state.as_deref(),
        }?);
        let is_default = self.home.as_deref().is_some_and(|home| {
            let home = self.text(home);
            folder.defaults().iter().any(|default| {
                let default = format!("{home}/{default}");
                match self.platform {
                    Platform::Windows => default.eq_ignore_ascii_case(&place),
                    Platform::Linux | Platform::MacOs => default == place,
                }
            })
        });
        (!is_default).then_some(place)
    }

    /// `folder` with `/` between its parts and none at its end. The host joined the parts, so
    /// its separators count on every platform, and `\` counts on Windows too. A character that isn't
    /// Unicode becomes U+FFFD, which no agent's rule can match.
    fn text(&self, folder: &Path) -> String {
        let separates = |character: char| {
            path::is_separator(character)
                || (self.platform == Platform::Windows && character == '\\')
        };
        let text = folder.to_string_lossy().replace(separates, "/");
        text.trim_end_matches('/').to_string()
    }
}

#[cfg(test)]
pub(crate) mod fixture;
#[cfg(test)]
mod tests;
