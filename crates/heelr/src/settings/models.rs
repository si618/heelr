//! What a role's terminal runs, from the `models` settings. A value is checked here, when a
//! terminal needs it, so one that Heelr refuses stops only the role it's for.

use std::env;
use std::path::{Path, PathBuf};

use super::levels::{Source, find};
use super::{FILE, Key, Levels, Set, levels, parse_models, read};
use crate::checks;
use crate::error::Error;
use crate::git;
use crate::profile::Runs;
use crate::state::Space;

/// What a repository's `.heelr.json` sets of `models`, and the name an error gives the file.
#[derive(Debug, Default)]
struct Declared {
    set: Set,
    path: PathBuf,
}

impl Declared {
    /// What `file` sets, which is a `.heelr.json`'s text and its name.
    fn of(file: Option<(String, PathBuf)>) -> Result<Self, Error> {
        match file {
            Some((text, path)) => Ok(Self {
                set: parse_models(&text, &path)?,
                path,
            }),
            None => Ok(Self::default()),
        }
    }
}

impl Key {
    /// The setting a role takes when nothing sets this one.
    const fn fallback(self) -> Option<Self> {
        match self {
            Self::ModelsNamed(_) | Self::ModelsVerifier => Some(Self::ModelsReviewer),
            Self::ModelsReviewer => Some(Self::ModelsWorker),
            _ => None,
        }
    }

    /// The role a model is for, as an error names it.
    fn role(self) -> String {
        match self {
            Self::ModelsDrover => "drover".to_string(),
            Self::ModelsNamed(reviewer) => reviewer.title(),
            Self::ModelsVerifier => "verifier".to_string(),
            _ => "worker".to_string(),
        }
    }
}

/// The levels `space` reads for its models: those of [`levels`], or in a demo the models of
/// the engineer's settings file alone. A demo with fake agents reads none.
pub(crate) fn levels_with_models(space: &Space, at: u64) -> anyhow::Result<Levels> {
    match space.demo() {
        None => levels(space, at),
        Some(demo) if demo.fake => Ok(Levels::default()),
        Some(_) => Ok(Levels {
            user: Set {
                models: read(space.settings_file())?.models,
                ..Set::default()
            },
            ..Levels::default()
        }),
    }
}

/// What the terminal of the role that `key` names runs in `space`, with `file` as the
/// repository's `.heelr.json`, which isn't read for a demo with fake agents.
///
/// # Errors
///
/// Returns [`Error::Settings`] when a settings file can't be read, or the value that wins is
/// one [`Runs`] refuses.
pub(crate) fn runs(
    space: &Space,
    key: Key,
    file: impl FnOnce() -> anyhow::Result<Option<(String, PathBuf)>>,
    at: u64,
) -> anyhow::Result<Runs> {
    let levels = levels_with_models(space, at)?;
    choose(space, key, file, &levels)
}

/// [`runs`] for a role that starts in `folder`, or in the folder this program runs in, with
/// the nearest `.heelr.json` there and the `levels` the caller has read.
pub(crate) fn runs_in(
    space: &Space,
    key: Key,
    folder: Option<&Path>,
    levels: &Levels,
) -> anyhow::Result<Runs> {
    let file = || {
        let folder = match folder {
            Some(folder) => folder.to_path_buf(),
            None => env::current_dir().map_err(|source| Error::NoFolder { source })?,
        };
        Ok(checks::nearest(&folder)?)
    };
    choose(space, key, file, levels)
}

/// [`runs_in`] for a role that starts in a new worktree of the repository `folder` is in, with
/// the `.heelr.json` of the commit the worktree starts at. A bare clone's top folder has no
/// file of its own.
pub(crate) fn runs_at_head(
    space: &Space,
    key: Key,
    folder: &Path,
    levels: &Levels,
) -> anyhow::Result<Runs> {
    let prefix = git::locate(folder).map_or_else(|_| String::new(), |(_, prefix)| prefix);
    let file = || checks::nearest_in(folder, &prefix, "HEAD");
    choose(space, key, file, levels)
}

fn choose(
    space: &Space,
    key: Key,
    file: impl FnOnce() -> anyhow::Result<Option<(String, PathBuf)>>,
    levels: &Levels,
) -> anyhow::Result<Runs> {
    if space.demo().is_some_and(|demo| demo.fake) {
        return Ok(Runs::default());
    }
    let declared = Declared::of(file()?)?;
    let mut next = Some(key);
    while let Some(tried) = next {
        if let Some((source, value)) = find(tried, None, &declared.set, levels) {
            return value.to_string().parse().map_err(|reason| {
                Error::Settings {
                    path: match source {
                        Source::Repository => declared.path.clone(),
                        Source::Session | Source::Flag => space.dir().join(FILE),
                        Source::User => space.settings_file().unwrap_or(Path::new(FILE)).into(),
                    },
                    reason: format!(
                        "`{}` is `{value}`, which is the model for the {}: {reason}",
                        tried.name(),
                        key.role()
                    ),
                }
                .into()
            });
        }
        next = tried.fallback();
    }
    Ok(Runs::default())
}

#[cfg(test)]
mod tests;
