//! Each space's last-seen copy of each level's `settings.json`, and the news a difference
//! makes. An agent that writes a settings file by hand gets past the refusal, so every
//! change is news in the space, where the engineer is working, whoever made it.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Seek, SeekFrom, Write as _};
use std::path::Path;

use super::levels::{Change, Level, Place, recorded};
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
/// one from the file as it is, and posts nothing, so it reports nothing older than the
/// space. A space with no folder yet has nothing to compare.
/// The copy is locked while it's read and written, so two readers at once post a change
/// once. Returns the news it posted.
pub(crate) fn compare(space: &Space, place: &Place, at: u64) -> anyhow::Result<Vec<News>> {
    if !space.dir().is_dir() {
        return Ok(Vec::new());
    }
    let path = space.dir().join(match place.level {
        Level::Session => SESSION_SEEN,
        Level::User => USER_SEEN,
    });
    let (mut copy, was) = open_copy(&path)?;
    let text = match fs::read_to_string(&place.file) {
        Ok(text) => text,
        Err(source) if source.kind() == io::ErrorKind::NotFound => "{}\n".to_string(),
        Err(source) => {
            return Err(Error::Settings {
                path: place.file.clone(),
                reason: source.to_string(),
            }
            .into());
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
                let news = vec![News::setting(
                    at,
                    format!(
                        "{error:#}, so Heelr ignores the whole file at the session level: `heelr settings set --space {}` writes it afresh",
                        place.space
                    ),
                )];
                post(space, &news, &mut copy, &text, &path)?;
                news
            };
            return Ok(news);
        }
        Err(error) => return Err(error.into()),
    };
    let changes = place.log().read::<Change>()?.records;
    // A copy that isn't settings, as one cut short, counts as none.
    let before = (!was.trim().is_empty())
        .then(|| parse(&was, &path).ok())
        .flatten();
    // A demo ignores the other keys, so a change to one is no news there.
    let is_read = |key: &Key| space.demo().is_none() || key.is_in_demo();
    let news: Vec<News> = before
        .iter()
        .flat_map(|before| {
            Key::every(&[before, &now])
                .into_iter()
                .filter(is_read)
                .filter_map(|key| {
                    let (old, new) = (key.of(before), key.of(&now));
                    let is_recorded = recorded(&changes, key, new.as_ref());
                    (old != new).then(|| {
                        News::setting(
                            at,
                            changed(place.level, key, old.as_ref(), new.as_ref(), is_recorded),
                        )
                    })
                })
        })
        .collect();
    if was != text {
        post(space, &news, &mut copy, &text, &path)?;
    }
    Ok(news)
}

/// Opens the last-seen copy at `path`, which it makes when it isn't there, and gives its text.
/// The copy is locked until the file it returns closes.
pub(super) fn open_copy(path: &Path) -> Result<(File, String), Error> {
    let failed = |source| Error::State {
        path: path.to_path_buf(),
        source,
    };
    let mut copy = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)
        .map_err(failed)?;
    copy.lock().map_err(failed)?;
    let mut text = String::new();
    copy.read_to_string(&mut text).map_err(failed)?;
    Ok((copy, text))
}

/// Posts `news` in `space`, and then makes the locked `copy` at `path` hold `text`. In that
/// order no failure loses the news: when a line isn't written the copy stays as it was, so
/// the next reader posts every line again, some of them a second time.
pub(super) fn post(
    space: &Space,
    news: &[News],
    copy: &mut File,
    text: &str,
    path: &Path,
) -> anyhow::Result<()> {
    let log = space.news();
    for item in news {
        log.append(item)?;
    }
    rewrite_copy(copy, text).map_err(|source| Error::State {
        path: path.to_path_buf(),
        source,
    })?;
    Ok(())
}

/// Makes the locked `copy` hold `text` alone.
fn rewrite_copy(copy: &mut File, text: &str) -> io::Result<()> {
    copy.set_len(0)?;
    copy.seek(SeekFrom::Start(0))?;
    copy.write_all(text.as_bytes())
}

/// What a value reads as in news: the value, or "not set".
fn shown(value: Option<&Value>) -> String {
    value.map_or_else(|| "not set".to_string(), ToString::to_string)
}

/// The news that `key` changed at `level` from `old` to `new`. A space's own value of a
/// key a repository can set wins over the repository's `.heelr.json`, so the news says so.
/// One its change log doesn't record says so, because an agent might have made it.
fn changed(
    level: Level,
    key: Key,
    old: Option<&Value>,
    new: Option<&Value>,
    is_recorded: bool,
) -> String {
    let mut text = format!(
        "`{}` changed at the {level} level from {} to {}",
        key.name(),
        shown(old),
        shown(new)
    );
    if level == Level::Session && key.takes_repository() && new.is_some() {
        text.push_str(", over any repository's `.heelr.json`");
    }
    if !is_recorded {
        text.push_str(", outside `heelr`, and its change log doesn't record it");
    }
    text
}

#[cfg(test)]
mod tests;
