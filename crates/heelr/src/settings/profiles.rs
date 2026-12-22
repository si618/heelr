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
/// in its `agents/` that's a regular file or a link to one, because reading a named pipe would
/// wait for a writer. One that can't be looked up counts, so its reader says why. An `agents/`
/// that isn't there holds none.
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
    files.retain(|name| {
        let file = folder.join(name);
        file.extension().is_some_and(|end| end == "toml")
            && match fs::metadata(&file) {
                Ok(found) => found.is_file(),
                Err(error) => error.kind() != io::ErrorKind::NotFound,
            }
    });
    Ok(files)
}

/// What [`compare_profiles`] found.
#[derive(Debug, Default)]
pub struct Compared {
    /// The news it posted.
    pub news: Vec<News>,
    /// Why each profile file that couldn't be read wasn't compared.
    pub unread: Vec<String>,
}

/// What a comparison didn't compare, and why, on one line: some of the profile files, or all
/// of them when it failed. `None` when it compared every file.
pub fn not_compared(compared: &anyhow::Result<Compared>) -> Option<String> {
    match compared {
        Ok(compared) if compared.unread.is_empty() => None,
        Ok(compared) => Some(format!(
            "compared the profile files with this space's copy, apart from what it couldn't read: {}",
            compared.unread.join("; ")
        )),
        Err(error) => Some(format!(
            "couldn't compare the profile files with this space's copy: {error:#}"
        )),
    }
}

/// Compares the profile files with `space`'s last-seen copy of them, posts news in the space
/// of each one added, changed, or removed, and makes the copy what's there. As with a
/// settings file, a space with no copy yet makes one and posts nothing, a space with no
/// folder has nothing to compare, and a demo compares nothing. A file that can't be read keeps
/// what the copy holds of it, and the rest are compared.
///
/// # Errors
///
/// Returns [`Error::Settings`] when `agents/` can't be read, and
/// [`Error::State`] when the copy or the space's news can't be read or written.
pub fn compare_profiles(space: &Space, at: u64) -> anyhow::Result<Compared> {
    let config = space.user_settings().and_then(Path::parent);
    let (true, Some(config)) = (space.dir().is_dir(), config) else {
        return Ok(Compared::default());
    };
    let path = space.dir().join(PROFILES_SEEN);
    let (mut copy, was) = seen::open_copy(&path)?;
    // A copy that can't be read, as one cut short, counts as none.
    let before: Option<Files> = serde_json::from_str(&was).ok();
    // Read under the copy's lock, so two readers at once post a change once.
    let mut now = Files::new();
    let mut unread_files = Vec::new();
    for name in profile_files(config)? {
        let file = config.join(PROFILES).join(&name);
        match fs::read(&file) {
            Ok(bytes) => {
                now.insert(name, String::from_utf8_lossy(&bytes).into_owned());
            }
            // Removed since the folder was listed.
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(source) => {
                unread_files.push(unread(file, &source).to_string());
                if let Some(text) = before.as_ref().and_then(|before| before.get(&name)) {
                    now.insert(name, text.clone());
                }
            }
        }
    }
    if before.as_ref() == Some(&now) {
        return Ok(Compared {
            news: Vec::new(),
            unread: unread_files,
        });
    }
    let news = before.map_or_else(Vec::new, |before| changed(&before, &now, at));
    let text = serde_json::to_string(&now)?;
    seen::post(space, &news, &mut copy, &text, &path)?;
    Ok(Compared {
        news,
        unread: unread_files,
    })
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
