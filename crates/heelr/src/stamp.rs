//! The stamp: the commit `heelr` was built from, and the files that carry it. `just
//! install-cli` builds with the variable [`VARIABLE`] set, and writes [`CHECKOUT_FILE`]
//! beside the binary. `just install-templates` writes [`TEMPLATE_KEY`] into each template.
//! Nothing else writes either. `heelr doctor` and `heelr reflect`
//! read both.

use std::ffi::OsString;
use std::fmt;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use crate::hc::TEMPLATES;
use crate::state::Platform;

/// The build-time variable that carries the stamp: a commit's full id, followed by
/// `-dirty` when the working tree had changes no commit holds.
pub const VARIABLE: &str = "HEELR_COMMIT";

/// The file beside the binary that names the checkout `just install-cli` built it from.
pub const CHECKOUT_FILE: &str = "heelr.checkout";

/// The front-matter key in a template that holds the stamp of the checkout that installed it.
/// herdr-core ignores a key it doesn't know.
pub const TEMPLATE_KEY: &str = "heelr-commit";

/// The length of a commit id as the version shows it.
const SHORT: usize = 7;

/// The commit a build or a template came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stamp {
    /// The commit's id, in lowercase hexadecimal.
    pub commit: String,
    /// Whether the working tree had changes no commit holds, so the build can't be told
    /// apart from its commit.
    pub dirty: bool,
}

impl Stamp {
    /// Reads the stamp from its text: a commit id of 7 to 40 hexadecimal digits, then
    /// `-dirty` when the tree had changes. `None` for anything else.
    pub fn parse(text: &str) -> Option<Self> {
        let text = text.trim();
        let (commit, dirty) = match text.strip_suffix("-dirty") {
            Some(commit) => (commit, true),
            None => (text, false),
        };
        let hex = commit
            .chars()
            .all(|digit| digit.is_ascii_digit() || ('a'..='f').contains(&digit));
        ((SHORT..=40).contains(&commit.len()) && hex).then(|| Self {
            commit: commit.to_string(),
            dirty,
        })
    }

    /// The commit's id cut to the length a person reads.
    pub fn short(&self) -> &str {
        self.commit.get(..SHORT).unwrap_or(&self.commit)
    }
}

/// The short id, and `, dirty` when the tree had changes: `d5ce815, dirty`.
impl fmt::Display for Stamp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.short())?;
        if self.dirty {
            f.write_str(", dirty")?;
        }
        Ok(())
    }
}

/// This build's stamp, or `None` for a build without `just install-cli`.
pub fn own() -> Option<Stamp> {
    option_env!("HEELR_COMMIT").and_then(Stamp::parse)
}

/// The version as `heelr --version` prints it after the program's name:
/// `0.0.0 (d5ce815)`, `0.0.0 (d5ce815, dirty)`, or `0.0.0 (unknown)`.
pub fn version_text(version: &str, stamp: Option<&Stamp>) -> String {
    match stamp {
        Some(stamp) => format!("{version} ({stamp})"),
        None => format!("{version} (unknown)"),
    }
}

/// This build's version, with its stamp.
pub fn version() -> &'static str {
    static TEXT: LazyLock<String> =
        LazyLock::new(|| version_text(env!("CARGO_PKG_VERSION"), own().as_ref()));
    TEXT.as_str()
}

/// The checkout that the binary at `program` was built from, as the file beside it names
/// it. `None` when there's no such file, or it names nothing.
pub fn checkout_of(program: &Path) -> Option<PathBuf> {
    let text = fs::read_to_string(program.with_file_name(CHECKOUT_FILE)).ok()?;
    let line = text.lines().next()?.trim();
    (!line.is_empty()).then(|| PathBuf::from(line))
}

/// The stamp a template's front matter holds under [`TEMPLATE_KEY`]. `None` when it has
/// none, as a template installed before the stamp has.
pub fn of_template(text: &str) -> Option<Stamp> {
    let text = text.replace("\r\n", "\n");
    let rest = text.strip_prefix("---\n")?;
    // Empty front matter closes on the line after the opening one, with no newline before it.
    let end = if rest.starts_with("---") {
        0
    } else {
        rest.find("\n---")?
    };
    let front = &rest[..end];
    front.lines().find_map(|line| {
        let (key, value) = line.split_once(':')?;
        (key.trim() == TEMPLATE_KEY)
            .then(|| Stamp::parse(value))
            .flatten()
    })
}

/// The folder herdr-core reads templates from: `herdr-core/templates` under
/// `XDG_CONFIG_HOME` on every platform, else under `.config` in the home folder, or
/// `APPDATA` on Windows. `var` reads an environment variable. A variable set to nothing
/// counts as unset.
pub fn templates_folder(
    platform: Platform,
    var: impl Fn(&str) -> Option<OsString>,
) -> Option<PathBuf> {
    let folder = |name: &str| {
        var(name)
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
    };
    let config = folder("XDG_CONFIG_HOME").or_else(|| match platform {
        Platform::Windows => folder("APPDATA"),
        Platform::Linux | Platform::MacOs => folder("HOME").map(|home| home.join(".config")),
    })?;
    Some(config.join("herdr-core").join("templates"))
}

/// The templates this `heelr` starts, as one folder holds them.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Templates {
    /// Each template the folder holds, by its name with the stamp it holds, sorted by name.
    pub found: Vec<(String, Option<Stamp>)>,
    /// The name of each template the folder doesn't hold, sorted.
    pub missing: Vec<String>,
}

impl Templates {
    /// The templates the folder holds that aren't from the commit `own`, each with the stamp
    /// it holds.
    pub fn unlike(&self, own: &Stamp) -> impl Iterator<Item = (&str, Option<&Stamp>)> {
        self.found
            .iter()
            .map(|(name, stamp)| (name.as_str(), stamp.as_ref()))
            .filter(move |(_, stamp)| *stamp != Some(own))
    }

    /// Whether the folder holds every template this `heelr` starts, each from the commit
    /// `own`.
    pub fn are_from(&self, own: &Stamp) -> bool {
        self.missing.is_empty() && self.unlike(own).next().is_none()
    }
}

/// The templates this `heelr` starts, read from `folder`: the ones it holds and the ones
/// it doesn't. Any other file is left out, such as a template a later commit removed or
/// renamed, which `just install-templates` doesn't overwrite, or one of the engineer's own.
/// A folder that isn't there holds none.
pub fn templates_in(folder: &Path) -> std::io::Result<Templates> {
    let mut templates = Templates::default();
    for name in TEMPLATES {
        match fs::read_to_string(folder.join(format!("{name}.md"))) {
            Ok(text) => templates.found.push((name.to_string(), of_template(&text))),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                templates.missing.push(name.to_string());
            }
            Err(error) => return Err(error),
        }
    }
    templates
        .found
        .sort_by(|(one, _), (other, _)| one.cmp(other));
    templates.missing.sort();
    Ok(templates)
}

#[cfg(test)]
mod tests;
