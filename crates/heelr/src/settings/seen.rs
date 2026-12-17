//! Each space's last-seen copy of each level's `settings.json`, and the news a difference
//! makes. An agent that writes a settings file by hand gets past the refusal, so every
//! change is news in the space, where the engineer is working, whoever made it.

use std::fmt::Write as _;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write as _};

use super::levels::{Change, Level, Place, recorded, set_command};
use super::{Key, Value, parse};
use crate::error::Error;
use crate::state::Space;
use crate::watch::News;

/// The space's last-seen copy of its own `settings.json`.
pub const SESSION_SEEN: &str = "settings.seen.json";

/// The space's last-seen copy of the engineer's `settings.json` in the config folder.
pub const USER_SEEN: &str = "user-settings.seen.json";

/// Compares `place`'s file with `space`'s last-seen copy of it, posts news in the space of
/// each setting that differs, and makes the copy the file. A space with no copy yet makes
/// one from the file as it is, and its news names only the values the level's change log
/// doesn't record, which Heelr ignores. A space with no folder yet has nothing to compare.
/// The copy is locked while it's read and written, so two readers at once post a change
/// once. Returns the news it posted.
pub(crate) fn compare(space: &Space, place: &Place, at: u64) -> Result<Vec<News>, Error> {
    if !space.dir().is_dir() {
        return Ok(Vec::new());
    }
    let path = space.dir().join(match place.level {
        Level::Session => SESSION_SEEN,
        Level::User => USER_SEEN,
    });
    let failed = |source| Error::State {
        path: path.clone(),
        source,
    };
    let mut copy = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(&path)
        .map_err(failed)?;
    // The lock ends when `copy` closes.
    copy.lock().map_err(failed)?;
    let mut was = String::new();
    copy.read_to_string(&mut was).map_err(failed)?;
    let text = match fs::read_to_string(&place.file) {
        Ok(text) => text,
        Err(source) if source.kind() == io::ErrorKind::NotFound => "{}\n".to_string(),
        Err(source) => {
            return Err(Error::Settings {
                path: place.file.clone(),
                reason: source.to_string(),
            });
        }
    };
    let now = match parse(&text, &place.file) {
        Ok(now) => now,
        // A space's own file that isn't settings sets nothing. It's news once, when it
        // changes, and the copy takes it, so the space knows when it changes again.
        Err(error @ Error::Settings { .. }) if place.level == Level::Session => {
            let news = if was == text {
                Vec::new()
            } else {
                rewrite_copy(&mut copy, &text).map_err(failed)?;
                vec![News::setting(
                    at,
                    format!(
                        "{error}, so Heelr ignores the whole file at the session level: `heelr settings set --space {}` writes it afresh",
                        space_id(space)
                    ),
                )]
            };
            for item in &news {
                space.news().append(item)?;
            }
            return Ok(news);
        }
        Err(error) => return Err(error),
    };
    let changes = place.log().read::<Change>()?.records;
    let id = space_id(space);
    // A copy that isn't settings, as one cut short, counts as none.
    let before = (!was.trim().is_empty())
        .then(|| parse(&was, &path).ok())
        .flatten();
    let news: Vec<News> = Key::ALL
        .into_iter()
        .filter_map(|key| {
            let new = key.of(&now);
            let is_recorded = recorded(&changes, key, new);
            let detail = match &before {
                Some(before) => {
                    let old = key.of(before);
                    (old != new).then(|| changed(place.level, &id, key, old, new, is_recorded))
                }
                None => new
                    .filter(|_| !is_recorded)
                    .map(|value| ignored(place.level, &id, key, value)),
            }?;
            Some(News::setting(at, detail))
        })
        .collect();
    if was != text {
        rewrite_copy(&mut copy, &text).map_err(failed)?;
    }
    let log = space.news();
    for item in &news {
        log.append(item)?;
    }
    Ok(news)
}

/// The space's id: its folder's name.
fn space_id(space: &Space) -> String {
    space
        .dir()
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// Makes the locked `copy` hold `text` alone.
fn rewrite_copy(copy: &mut File, text: &str) -> io::Result<()> {
    copy.set_len(0)?;
    copy.seek(SeekFrom::Start(0))?;
    copy.write_all(text.as_bytes())
}

/// What a value reads as in news: the value, or "not set".
fn shown(value: Option<Value>) -> String {
    value.map_or_else(|| "not set".to_string(), |value| value.to_string())
}

/// The news that `key` changed at `level` from `old` to `new`. A space's own value of a
/// key a repository can set wins over the repository's `heelr.json`, so the news says so.
/// One its change log doesn't record says that Heelr ignores it, and how to set it again.
fn changed(
    level: Level,
    space: &str,
    key: Key,
    old: Option<Value>,
    new: Option<Value>,
    is_recorded: bool,
) -> String {
    let mut text = format!(
        "`{}` changed at the {level} level from {} to {}",
        key.name(),
        shown(old),
        shown(new)
    );
    if level == Level::Session && key.takes_repository() && new.is_some() {
        text.push_str(", over any repository's `heelr.json`");
    }
    if !is_recorded {
        text.push_str(", outside `heelr`, and its change log doesn't record it");
        if let Some(value) = new {
            let _ = write!(
                text,
                ", so Heelr ignores it: set it again with `{}`",
                set_command(level, space, key, Some(value))
            );
        }
    }
    text
}

/// The news that `key` is `value` at `level` with no record, which Heelr ignores.
fn ignored(level: Level, space: &str, key: Key, value: Value) -> String {
    super::Ignored { key, level, value }.to_text(space)
}

#[cfg(test)]
mod tests;
