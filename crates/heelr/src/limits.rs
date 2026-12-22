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
    /// One file, where a link leads.
    File(String),
}

/// A denied path that's a symbolic link, or a junction on Windows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Link {
    /// The link.
    pub path: PathBuf,
    /// Where it leads. `None` when nothing is there, so no rule can name it.
    pub real: Option<PathBuf>,
    /// Whether it's to a folder, and everything below is denied.
    is_folder: bool,
    /// The folder it's in.
    within: Folder,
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

/// One path of a folder on this machine.
struct Name {
    text: String,
    /// The one of [`Folder::defaults`] it is, when it's one.
    default: Option<&'static str>,
}

impl Name {
    /// What `under` it is denied.
    fn under(self, under: &'static str) -> Pattern {
        match self.default {
            Some(default) => Pattern::Home(format!("{default}/{under}")),
            None => Pattern::Absolute {
                folder: self.text,
                under,
            },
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
            real: Some(real(&path).unwrap_or_else(|| path.clone())),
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

/// Where `path`, which is absolute, really is: each link on it followed, whether what it leads
/// to is there or not. `None` for links that go round in a circle.
fn real(path: &Path) -> Option<PathBuf> {
    // Linux follows no more links than this in one path.
    follow(PathBuf::new(), path, &mut 40)
}

/// `path` from the folder `real`, following at most `links` links that lead to nothing. A `..`
/// takes the parent of what's before it once that's real, as the operating system does.
fn follow(mut real: PathBuf, path: &Path, links: &mut u32) -> Option<PathBuf> {
    for part in path.components() {
        match part {
            Component::ParentDir => {
                real.pop();
            }
            Component::CurDir => {}
            Component::Normal(name) => {
                let next = real.join(name);
                real = if let Ok(found) = next.canonicalize() {
                    found
                } else if let Ok(to) = next.read_link() {
                    *links = links.checked_sub(1)?;
                    follow(real, &to, links)?
                } else {
                    next
                };
            }
            Component::Prefix(_) | Component::RootDir => real.push(part),
        }
    }
    Some(real)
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
    links: Vec<Link>,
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
            links: Vec::new(),
        }
    }

    /// The folders for this process.
    pub fn from_env() -> Self {
        Self::of(Platform::current(), |name| env::var_os(name)).located()
    }

    /// The folders with the real path of each, and the links among the denied paths, as this
    /// machine's disk has them.
    fn located(self) -> Self {
        let folders = Self {
            platform: self.platform,
            home: self.home,
            heelr_config: self.heelr_config.map(Place::located),
            heelr_state: self.heelr_state.map(Place::located),
            reavr_config: self.reavr_config.map(Place::located),
            reavr_state: self.reavr_state.map(Place::located),
            links: Vec::new(),
        };
        Self {
            links: folders.find_links(),
            ..folders
        }
    }

    /// Each link among the settings files, `agents/`, and the profile files in it. One that
    /// leads into `agents/` is left out, because everything there is denied already. A folder
    /// that can't be listed gives none, and its reader says why.
    fn find_links(&self) -> Vec<Link> {
        let listed = |folder: &Path| state::names(folder).unwrap_or_default();
        let mut paths = Vec::new();
        if let Some(config) = self.heelr_config() {
            let agents = config.join(settings::PROFILES);
            let within = Folder::HeelrConfig;
            paths.push((config.join(settings::FILE), false, within));
            paths.extend(
                listed(&agents)
                    .into_iter()
                    .map(|name| agents.join(name))
                    .filter(|file| file.extension().is_some_and(|end| end == "toml"))
                    .map(|file| (file, false, within)),
            );
            paths.push((agents, true, within));
        }
        if let Some(state) = &self.heelr_state {
            let spaces = state.path.join("spaces");
            paths.extend(listed(&spaces).into_iter().map(|space| {
                let file = spaces.join(space).join(settings::FILE);
                (file, false, Folder::HeelrState)
            }));
        }
        let agents = self
            .heelr_config()
            .and_then(|config| real(&config.join(settings::PROFILES)));
        paths
            .into_iter()
            .filter(|(path, ..)| path.is_symlink())
            .filter(|(path, is_folder, _)| {
                let is_denied = real(path)
                    .zip(agents.as_ref())
                    .is_some_and(|(real, agents)| real.starts_with(agents));
                *is_folder || !is_denied
            })
            .map(|(path, is_folder, within)| Link {
                real: path.canonicalize().ok(),
                path,
                is_folder,
                within,
            })
            .collect()
    }

    /// The links among the denied paths. Each one's real path is denied too.
    pub fn links(&self) -> &[Link] {
        &self.links
    }

    /// Heelr's config folder, which holds `agents/`.
    pub fn heelr_config(&self) -> Option<&Path> {
        self.heelr_config.as_ref().map(|place| place.path.as_path())
    }

    /// Each path no role writes: where every platform puts it, where this machine has it when
    /// that's somewhere else, and where a link there leads.
    fn denied_writes(&self) -> Vec<Pattern> {
        let mut patterns = Vec::new();
        for (folder, under) in DENIED_WRITES {
            let homes = folder
                .defaults()
                .map(|default| Pattern::Home(format!("{default}/{under}")));
            let here = self
                .places(folder)
                .into_iter()
                .map(|name| name.under(under));
            for pattern in homes.into_iter().chain(here) {
                // macOS has a program's state and its config in one folder.
                if !patterns.contains(&pattern) {
                    patterns.push(pattern);
                }
            }
        }
        patterns.extend(self.links.iter().filter_map(|link| self.led_to(link)));
        patterns
    }

    /// What's denied where `link` leads.
    fn led_to(&self, link: &Link) -> Option<Pattern> {
        let real = self.text(link.real.as_deref()?);
        Some(if link.is_folder {
            Pattern::Absolute {
                folder: real,
                under: "**",
            }
        } else {
            Pattern::File(real)
        })
    }

    /// The paths of each denied folder on this machine, and of each link in one, that lead to
    /// the same place, each with a pattern that names it.
    pub(crate) fn same_places(&self) -> Vec<Vec<(String, Pattern)>> {
        let folders = [
            Folder::HeelrConfig,
            Folder::HeelrState,
            Folder::ReavrConfig,
            Folder::ReavrState,
        ]
        .map(|folder| {
            let places = self.places(folder).into_iter();
            places
                .map(|name| (name.text.clone(), name.under("**")))
                .collect()
        });
        let links = self.links.iter().map(|link| {
            let real = link.real.as_deref().map(|real| self.text(real));
            // The folder's rule names the link, so what names the folder decides.
            let place = self.place(link.within).as_ref();
            place
                .map(|place| {
                    let folder = self.name(link.within, &place.path);
                    (self.text(&link.path), folder.under("**"))
                })
                .into_iter()
                .chain(real.zip(self.led_to(link)))
                .collect()
        });
        folders.into_iter().chain(links).collect()
    }

    fn place(&self, folder: Folder) -> &Option<Place> {
        match folder {
            Folder::HeelrConfig => &self.heelr_config,
            Folder::HeelrState => &self.heelr_state,
            Folder::ReavrConfig => &self.reavr_config,
            Folder::ReavrState => &self.reavr_state,
        }
    }

    /// Each path this machine has `folder` at.
    fn places(&self, folder: Folder) -> Vec<Name> {
        let mut names: Vec<Name> = Vec::new();
        for path in self.place(folder).iter().flat_map(Place::names) {
            let found = self.name(folder, path);
            if !names
                .iter()
                .any(|name| self.is_same(&name.text, &found.text))
            {
                names.push(found);
            }
        }
        names
    }

    /// `path`, which is one of `folder`'s.
    fn name(&self, folder: Folder, path: &Path) -> Name {
        let text = self.text(path);
        let default = self.home.as_deref().and_then(|home| {
            let home = self.text(home);
            folder
                .defaults()
                .into_iter()
                .find(|default| self.is_same(&format!("{home}/{default}"), &text))
        });
        Name { text, default }
    }

    fn is_same(&self, a: &str, b: &str) -> bool {
        match self.platform {
            Platform::Windows => a.eq_ignore_ascii_case(b),
            Platform::Linux | Platform::MacOs => a == b,
        }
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
