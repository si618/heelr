//! Each space's last-seen copy of the profile files in `agents/` in Heelr's config folder,
//! and the news a difference makes. A profile file will hold a role's limits, so the engineer
//! hears of one an agent wrote.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use super::seen;
use crate::error::Error;
use crate::state::{Space, names};
use crate::watch::News;

/// The folder of profile files, in Heelr's config folder.
pub const PROFILES: &str = "agents";

/// The space's last-seen copy of the profile files: each one's name, with its text.
pub const PROFILES_SEEN: &str = "agents.seen.json";

type Files = BTreeMap<String, String>;

/// The names of the profile files in the config folder `config`, sorted: each `<name>.toml`
/// in its `agents/`. A folder that isn't there holds none.
///
/// # Errors
///
/// Returns [`Error::Settings`] when the folder is there and can't be read.
pub fn profile_files(config: &Path) -> Result<Vec<String>, Error> {
    let folder = config.join(PROFILES);
    let mut files = names(&folder).map_err(|error| match error {
        Error::State { path, source } => unread(path, &source),
        error => error,
    })?;
    files.retain(|name| Path::new(name).extension().is_some_and(|end| end == "toml"));
    Ok(files)
}

/// Compares the profile files with `space`'s last-seen copy of them, posts news in the space
/// of each one added, changed, or removed, and makes the copy what's there. As with a
/// settings file, a space with no copy yet makes one and posts nothing, a space with no
/// folder has nothing to compare, and a demo compares nothing. Returns the news it posted.
///
/// # Errors
///
/// Returns [`Error::Settings`] when `agents/` or a profile file can't be read, and
/// [`Error::State`] when the copy or the space's news can't be read or written.
pub fn compare_profiles(space: &Space, at: u64) -> anyhow::Result<Vec<News>> {
    let config = space.user_settings().and_then(Path::parent);
    let (true, Some(config)) = (space.dir().is_dir(), config) else {
        return Ok(Vec::new());
    };
    let path = space.dir().join(PROFILES_SEEN);
    let (mut copy, was) = seen::open_copy(&path)?;
    // Read under the copy's lock, so two readers at once post a change once.
    let mut now = Files::new();
    for name in profile_files(config)? {
        let file = config.join(PROFILES).join(&name);
        match fs::read(&file) {
            Ok(bytes) => {
                now.insert(name, String::from_utf8_lossy(&bytes).into_owned());
            }
            // Removed since the folder was listed.
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(source) => return Err(unread(file, &source).into()),
        }
    }
    // A copy that can't be read, as one cut short, counts as none.
    let before: Option<Files> = serde_json::from_str(&was).ok();
    if before.as_ref() == Some(&now) {
        return Ok(Vec::new());
    }
    let news = before.map_or_else(Vec::new, |before| changed(&before, &now, at));
    let text = serde_json::to_string(&now)?;
    seen::rewrite_copy(&mut copy, &text).map_err(|source| Error::State { path, source })?;
    let log = space.news();
    for item in &news {
        log.append(item)?;
    }
    Ok(news)
}

fn unread(path: PathBuf, source: &io::Error) -> Error {
    Error::Settings {
        path,
        reason: source.to_string(),
    }
}

/// The news of each file that differs between `before` and `now`, in the order of their names.
fn changed(before: &Files, now: &Files, at: u64) -> Vec<News> {
    let names: BTreeSet<&String> = before.keys().chain(now.keys()).collect();
    names
        .into_iter()
        .filter_map(|name| {
            let what = match (before.get(name), now.get(name)) {
                (old, new) if old == new => return None,
                (None, _) => "was added to",
                (_, None) => "was removed from",
                _ => "changed in",
            };
            Some(News::setting(
                at,
                format!(
                    "`{PROFILES}/{}` {what} Heelr's config folder. This `heelr` reads no profile file, so no agent starts differently",
                    name.escape_debug()
                ),
            ))
        })
        .collect()
}

#[cfg(test)]
mod tests;
