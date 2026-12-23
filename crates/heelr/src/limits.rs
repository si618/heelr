//! What each role's agent may run, and what it may not run or write, as lists that hold
//! commands and paths and no agent's syntax. `heelr start` gives them to the terminal's
//! agent, as its profile renders them. PLAN.md: "Limits a role can't override".

use std::env;
use std::ffi::OsString;
use std::path::{self, Component, Path, PathBuf};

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
const DENIED_WRITES: [(Folder, &str); 6] = [
    (Folder::HeelrConfig, "settings.json"),
    (Folder::HeelrState, "spaces/*/settings.json"),
    (Folder::HeelrState, "demo/state/settings.json"),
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
    /// Anywhere else, from the root of the file system.
    Absolute(String),
}

impl Pattern {
    /// `under` in the folder this names.
    fn join(&self, under: &str) -> Self {
        match self {
            Self::Home(folder) => Self::Home(format!("{folder}/{under}")),
            Self::Absolute(folder) => Self::Absolute(format!("{folder}/{under}")),
        }
    }
}

/// A link in Heelr's config folder, at a path no role writes, to something that exists.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link {
    pub path: PathBuf,
    /// Where it leads, which no role writes either.
    pub real: PathBuf,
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

/// Where one folder is.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Place {
    /// The path a variable gives it.
    path: PathBuf,
    /// Its real path, with no `..` and no symbolic link. `None` until the disk is read.
    real: Option<PathBuf>,
}

impl Place {
    /// The place as this machine's disk has it. A relative path is under the folder this
    /// process runs in.
    fn located(self) -> Self {
        let path = path::absolute(&self.path).unwrap_or(self.path);
        Self {
            real: Some(real(&path)),
            path,
        }
    }

    /// The paths a rule names it by. An agent that's asked to write through a link checks the
    /// real path too, so that one covers both. The path as given stays beside it, because on
    /// Windows a mapped drive's real path can be a network path, which no rule names. A path
    /// that holds `..` matches nothing, so it's left out once the real one is known.
    fn names(&self) -> impl Iterator<Item = &Path> {
        let is_plain = !self
            .path
            .components()
            .any(|part| part == Component::ParentDir);
        let given = (is_plain || self.real.is_none()).then_some(self.path.as_path());
        given.into_iter().chain(self.real.as_deref())
    }
}

/// `path`, which is absolute, with each link in the part of it that exists followed. A `..`
/// takes the parent of what's before it once that's real, as the operating system does.
fn real(path: &Path) -> PathBuf {
    let mut real = PathBuf::new();
    for part in path.components() {
        match part {
            Component::ParentDir => {
                real.pop();
            }
            Component::Normal(name) => {
                real.push(name);
                if let Ok(found) = real.canonicalize() {
                    real = found;
                }
            }
            _ => real.push(part),
        }
    }
    real
}

/// Where this machine has the folders that hold the paths no role writes. One is `None` when
/// no variable names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Folders {
    platform: Platform,
    home: Option<PathBuf>,
    heelr_config: Option<Place>,
    heelr_state: Option<Place>,
    reavr_config: Option<Place>,
    reavr_state: Option<Place>,
    settings_link: Option<Link>,
    agents_link: Option<Link>,
}

impl Folders {
    /// The folders on `platform`, where `var` reads an environment variable. A variable set
    /// to nothing counts as unset. It reads no disk.
    pub fn of(platform: Platform, var: impl Fn(&str) -> Option<OsString>) -> Self {
        let named = |name: &str| {
            var(name)
                .filter(|value| !value.is_empty())
                .map(PathBuf::from)
        };
        let place = |path: Option<PathBuf>| path.map(|path| Place { path, real: None });
        Self {
            platform,
            home: named(match platform {
                Platform::Linux | Platform::MacOs => "HOME",
                Platform::Windows => "USERPROFILE",
            }),
            heelr_config: place(settings::folder(platform, &var)),
            heelr_state: place(state::root(platform, &var).ok()),
            reavr_config: place(
                settings::platform_folder(platform, &var).map(|folder| folder.join("reavr")),
            ),
            reavr_state: place(named(REAVR_STATE_VARIABLE).or_else(|| {
                state::platform_folder(platform, &var).map(|folder| folder.join("reavr"))
            })),
            settings_link: None,
            agents_link: None,
        }
    }

    /// The folders for this process.
    pub fn from_env() -> Self {
        Self::of(Platform::current(), |name| env::var_os(name)).located()
    }

    /// The folders with the real path of each, and the links, as this machine's disk has them.
    fn located(self) -> Self {
        let heelr_config = self.heelr_config.map(Place::located);
        let link = |name: &str| {
            let path = heelr_config.as_ref()?.path.join(name);
            let real = path.is_symlink().then(|| path.canonicalize().ok())??;
            Some(Link { path, real })
        };
        Self {
            platform: self.platform,
            home: self.home,
            settings_link: link(settings::FILE),
            agents_link: link(settings::PROFILES),
            heelr_config,
            heelr_state: self.heelr_state.map(Place::located),
            reavr_config: self.reavr_config.map(Place::located),
            reavr_state: self.reavr_state.map(Place::located),
        }
    }

    /// Heelr's config folder, which holds `agents/`.
    pub fn heelr_config(&self) -> Option<&Path> {
        self.heelr_config.as_ref().map(|place| place.path.as_path())
    }

    /// The links at `settings.json` and `agents/` in Heelr's config folder.
    pub fn links(&self) -> impl Iterator<Item = &Link> {
        self.settings_link.iter().chain(&self.agents_link)
    }

    /// Each path no role writes: where every platform puts it, where this machine has it when
    /// that's somewhere else, and where a link leads.
    fn denied_writes(&self) -> Vec<Pattern> {
        let mut patterns = Vec::new();
        for (folder, under) in DENIED_WRITES {
            let usual = folder
                .defaults()
                .map(|path| Pattern::Home(path.to_string()));
            for place in usual.into_iter().chain(self.places(folder)) {
                let pattern = place.join(under);
                // macOS has a program's state and its config in one folder.
                if !patterns.contains(&pattern) {
                    patterns.push(pattern);
                }
            }
        }
        let led_to = |link: &Link| Pattern::Absolute(self.text(&link.real));
        patterns.extend(self.settings_link.as_ref().map(led_to));
        patterns.extend(
            self.agents_link
                .as_ref()
                .map(|link| led_to(link).join("**")),
        );
        patterns
    }

    /// The paths of each folder that holds a path no role writes.
    pub(crate) fn every_place(&self) -> [Vec<Pattern>; 4] {
        [
            Folder::HeelrConfig,
            Folder::HeelrState,
            Folder::ReavrConfig,
            Folder::ReavrState,
        ]
        .map(|folder| self.places(folder))
    }

    /// Each path this machine has `folder` at, under the home folder for one of
    /// [`Folder::defaults`].
    fn places(&self, folder: Folder) -> Vec<Pattern> {
        let place = match folder {
            Folder::HeelrConfig => &self.heelr_config,
            Folder::HeelrState => &self.heelr_state,
            Folder::ReavrConfig => &self.reavr_config,
            Folder::ReavrState => &self.reavr_state,
        };
        let is_same = |a: &str, b: &str| match self.platform {
            Platform::Windows => a.eq_ignore_ascii_case(b),
            Platform::Linux | Platform::MacOs => a == b,
        };
        let home = self.home.as_deref().map(|home| self.text(home));
        let mut places = Vec::new();
        for path in place.iter().flat_map(Place::names) {
            let text = self.text(path);
            let default = home.as_deref().and_then(|home| {
                let mut defaults = folder.defaults().into_iter();
                defaults.find(|default| is_same(&format!("{home}/{default}"), &text))
            });
            let place = match default {
                Some(default) => Pattern::Home(default.to_string()),
                None => Pattern::Absolute(text),
            };
            if !places.contains(&place) {
                places.push(place);
            }
        }
        places
    }

    /// `folder` with `/` between its parts and none at its end. The host joined the parts, so
    /// its separators count on every platform, and `\` counts on Windows too, where the
    /// `\\?\` that starts a real path goes. Two `/` at the start name a network path there,
    /// and mean the same as one on the other platforms. A character that isn't Unicode becomes
    /// U+FFFD, which no agent's rule can match.
    fn text(&self, folder: &Path) -> String {
        let is_windows = self.platform == Platform::Windows;
        let separates =
            |character: char| path::is_separator(character) || (is_windows && character == '\\');
        let text = folder.to_string_lossy().replace(separates, "/");
        let text = match text.strip_prefix("//?/") {
            Some(rest) if is_windows => match rest.strip_prefix("UNC/") {
                Some(share) => format!("//{share}"),
                None => rest.to_string(),
            },
            None if !is_windows && text.starts_with("//") => {
                format!("/{}", text.trim_start_matches('/'))
            }
            _ => text,
        };
        text.trim_end_matches('/').to_string()
    }
}

#[cfg(test)]
pub(crate) mod fixture;
#[cfg(test)]
mod tests;
