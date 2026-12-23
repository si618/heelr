//! The two levels the engineer writes, the user's and a space's, with the change log each
//! keeps, and the one function that resolves a setting from every place that sets it.
//!
//! Only `heelr settings set` and `unset`, `heelr up --set`, and `heelr demo --set` write a level, through
//! [`write`], which refuses a terminal that carries `heelr.role`, and records each change
//! in the level's change log. A value written into the file by hand still counts: the
//! space's news says its change log doesn't record it, through [`seen`].

use std::collections::BTreeSet;
use std::fmt;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::{FILE, Key, Set, Value, read, rewrite, seen};
use crate::error::Error;
use crate::hc::Hc;
use crate::roles::{self, Command};
use crate::state::{Log, NEWS, Space};
use crate::watch::News;

/// Each level's change log, beside its `settings.json`.
pub const CHANGES: &str = "settings-changes.jsonl";

/// A level the engineer writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    /// `settings.json` in Heelr's config folder, for every space.
    User,
    /// `settings.json` in one space's state folder, which wins over a repository's.
    Session,
}

impl fmt::Display for Level {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::User => "user",
            Self::Session => "session",
        })
    }
}

/// One change to a level, as its change log holds it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Change {
    /// When it was made, in milliseconds since the Unix epoch.
    pub at: u64,
    /// The setting's name, such as `review.rounds`. A name this version doesn't know is
    /// kept as it is.
    pub key: String,
    /// What the file held for the key before: `None` when it held nothing.
    pub old: Option<Value>,
    /// What the file holds for the key after: `None` once it's unset.
    pub new: Option<Value>,
    pub level: Level,
}

/// A level's files: its `settings.json` and its change log beside it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    pub level: Level,
    pub file: PathBuf,
    /// The id `--space` takes for a session level's space. Empty at the user level.
    pub(super) space: String,
}

impl Key {
    /// Whether a demo with real agents reads the setting from its own level: a model, or how a
    /// review runs. How a diff reads is the engineer's in every space.
    pub(crate) fn is_in_demo(self) -> bool {
        let is_of = |part| self.name().starts_with(part);
        self.suits_a_space() && (is_of("models.") || is_of("review."))
    }

    /// Why a demo refuses the setting, for [`Error::DemoOption`].
    pub(crate) fn not_in_demo(self) -> String {
        format!(
            "`{}` isn't `models.*`, `review.rounds`, `review.clean_rounds`, or `review.verifiers`, which are all a demo reads",
            self.name()
        )
    }
}

impl Place {
    /// The user level, in the engineer's settings `file`.
    pub fn user(file: &Path) -> Self {
        Self {
            level: Level::User,
            file: file.to_path_buf(),
            space: String::new(),
        }
    }

    /// The session level of `space`, in its own state folder, or in its demo's.
    pub fn session(space: &Space) -> Self {
        let folder = || Some(space.dir().file_name()?.to_string_lossy().into_owned());
        Self {
            level: Level::Session,
            file: space.dir().join(FILE),
            space: match space.demo() {
                Some(demo) => demo.space.clone(),
                None => folder().unwrap_or_default(),
            },
        }
    }

    /// The session level that `--space <space>` names, under `root`, to give `set` a value in:
    /// a demo's while the space runs one with real agents, and otherwise the space's own.
    ///
    /// # Errors
    ///
    /// Returns [`Error::SpaceName`] when `space` can't be a folder name, and [`Error::State`]
    /// when its `demo.json` can't be read. Returns [`Error::DemoOption`] for a setting that
    /// a demo with real agents doesn't read. Removing one is never refused, so `set` is `None`.
    pub fn named(root: &Path, space: &str, set: Option<Key>) -> Result<Self, Error> {
        let shown = Space::new(root, space)?;
        let unread = set.filter(|key| !key.is_in_demo());
        if let (Some(key), Some(false)) = (unread, shown.demo().map(|demo| demo.fake)) {
            return Err(Error::DemoOption {
                option: key.name(),
                reason: key.not_in_demo(),
            });
        }
        Ok(if shown.demo().is_some_and(|demo| demo.fake) {
            Self::session(&Space::own(root, space)?)
        } else {
            Self::session(&shown)
        })
    }

    /// The level's change log.
    pub fn log(&self) -> Log {
        Log::new(self.file.with_file_name(CHANGES))
    }

    /// The level's own values: those its file sets, whether its change log records them or
    /// not. A space's own file that isn't settings is ignored whole, because it's in the
    /// state folder, where an agent's tools can write: it sets nothing, and its news says
    /// why. The engineer's file is refused, naming the key, as before the levels.
    ///
    /// # Errors
    ///
    /// Returns [`Error::Settings`] when the engineer's file can't be read, isn't settings, or gives
    /// a key a value it doesn't take. A space's own file never fails this way.
    pub fn read(&self) -> anyhow::Result<Set> {
        match read(Some(&self.file)) {
            Ok(set) => Ok(set),
            Err(Error::Settings { .. }) if self.level == Level::Session => Ok(Set::default()),
            Err(error) => Err(error.into()),
        }
    }
}

/// Whether the latest record of `key` in `changes` names `value`. With no record, only a
/// file that leaves the key out matches.
pub(crate) fn recorded(changes: &[Change], key: Key, value: Option<&Value>) -> bool {
    let latest = changes.iter().rev().find(|change| change.key == key.name());
    latest.map_or(value.is_none(), |change| change.new.as_ref() == value)
}

/// The command that sets `key` to `value` at `level`, or removes it with `None`.
pub(crate) fn set_command(level: Level, space: &str, key: Key, value: Option<&Value>) -> String {
    let space = match level {
        Level::User => String::new(),
        Level::Session => format!(" --space {space}"),
    };
    match value {
        Some(value) => format!("heelr settings set{space} {} {value}", key.name()),
        None => format!("heelr settings unset{space} {}", key.name()),
    }
}

/// The two levels the engineer writes, as a reader in one space finds them.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Levels {
    /// The space's own values, which win over a repository's.
    pub session: Set,
    /// The engineer's values, under a repository's.
    pub user: Set,
    /// The news this read posted, of changes since the space's last-seen copies.
    pub news: Vec<News>,
}

/// The levels `space` reads. Each level's file is compared with the space's last-seen copy of
/// it, and a difference is news in the space: [`seen`]. A demo with real agents gets its own
/// level alone, and one with fake agents gets none, as does a space given no settings.
///
/// # Errors
///
/// Returns [`Error::State`] when a last-seen copy or the space's news can't be read or written.
/// Returns [`Error::Settings`] when a level's file can't be read, or the engineer's file isn't
/// settings.
pub fn levels(space: &Space, at: u64) -> anyhow::Result<Levels> {
    if space.demo().is_some_and(|demo| !demo.fake) {
        let session = Place::session(space);
        let news = seen::compare(space, &session, at)?;
        let own = session.read()?;
        return Ok(Levels {
            // The keys `Key::is_in_demo` names. Any other sets nothing, even written by hand.
            session: Set {
                review_rounds: own.review_rounds,
                review_clean_rounds: own.review_clean_rounds,
                review_verifiers: own.review_verifiers,
                models: own.models,
                ..Set::default()
            },
            user: Set::default(),
            news,
        });
    }
    if !space.reads_settings() {
        return Ok(Levels::default());
    }
    let session = Place::session(space);
    let user = space.user_settings().map(Place::user);
    let mut news = seen::compare(space, &session, at)?;
    if let Some(user) = &user {
        news.extend(seen::compare(space, user, at)?);
    }
    let session = session.read()?;
    let user = match &user {
        Some(user) => user.read()?,
        None => Set::default(),
    };
    Ok(Levels {
        session,
        user,
        news,
    })
}

/// The value of `key`: the command's `flag`, then the space's own level, then the
/// repository's `project`, then the engineer's level, then the default. A place that
/// [`Key::takes_flag`] or [`Key::takes_repository`] says doesn't take the key is skipped.
/// Every reader resolves a setting here, so no two disagree.
pub fn resolve(key: Key, flag: Option<Value>, project: &Set, levels: &Levels) -> Value {
    find(key, flag, project, levels).map_or_else(|| key.default(), |(_, value)| value)
}

/// A place that sets a setting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Source {
    Flag,
    Session,
    Repository,
    User,
}

/// The first place that sets `key`, with its value, in the order [`resolve`] gives.
pub(super) fn find(
    key: Key,
    flag: Option<Value>,
    project: &Set,
    levels: &Levels,
) -> Option<(Source, Value)> {
    let of = |source, set| key.of(set).map(|value| (source, value));
    flag.filter(|_| key.takes_flag())
        .map(|value| (Source::Flag, value))
        .or_else(|| of(Source::Session, &levels.session))
        .or_else(|| of(Source::Repository, project).filter(|_| key.takes_repository()))
        .or_else(|| of(Source::User, &levels.user))
}

/// [`resolve`] for a count.
pub fn count(key: Key, flag: Option<u32>, project: &Set, levels: &Levels) -> u32 {
    match resolve(key, flag.map(Value::Count), project, levels) {
        Value::Count(count) => count,
        Value::Switch(_) | Value::Text(_) => unreachable!("`{}` is a count", key.name()),
    }
}

/// [`resolve`] for a switch, which no flag sets.
pub fn switch(key: Key, project: &Set, levels: &Levels) -> bool {
    match resolve(key, None, project, levels) {
        Value::Switch(on) => on,
        Value::Count(_) | Value::Text(_) => unreachable!("`{}` is a switch", key.name()),
    }
}

/// Sets each key of `changes` to its value at `place`, or removes it with `None`, and
/// records each in the level's change log. `by` is the command that writes, which refuses
/// a terminal that carries `heelr.role` before it writes anything: only the engineer
/// changes a setting. A change whose record can't be written is taken back.
///
/// A space's own file that isn't settings is written afresh, which drops every value the
/// log still names: each is recorded as removed, so the log says what the file holds, and
/// the space's news names it and how to set it again. A key that `changes`
/// sets is never one of them, because the same call writes it.
///
/// # Errors
///
/// Returns a role error such as [`Error::EngineersCommand`] when an agent's terminal runs it.
/// Returns [`Error::Settings`] when the engineer's file isn't settings or a key doesn't take its
/// value. Returns [`Error::State`] when the file, its change log, or the space's news can't be
/// written.
pub fn write(
    hc: &impl Hc,
    by: Command,
    place: &Place,
    changes: &[(Key, Option<Value>)],
    at: u64,
) -> anyhow::Result<Written> {
    roles::check(hc, by, None)?;
    let log = place.log();
    let set: Vec<Key> = changes.iter().map(|(key, _)| *key).collect();
    let mut written = Written::default();
    // The file is written under the log's lock, so a log that can't be opened changes no
    // file, and one that can't take the record has the file taken back.
    for (key, value) in changes {
        let key = *key;
        let (change, _, dropped) = log.append_all_after_or_undo(
            |records: Vec<Change>| -> anyhow::Result<_> {
                // Readers ignore a space's own file that isn't settings, so the engineer can
                // write it afresh. The engineer's file is refused, as readers refuse it.
                let afresh = place.level == Level::Session;
                let rewritten = rewrite(&place.file, key, value.as_ref(), afresh)?;
                let change = Change {
                    at,
                    key: key.name().to_string(),
                    old: rewritten.old,
                    new: value.clone(),
                    level: place.level,
                };
                let dropped = if rewritten.afresh {
                    dropped(&records, &set, place.level, at)
                } else {
                    Vec::new()
                };
                let mut appended = vec![change.clone()];
                appended.extend(dropped.iter().cloned());
                Ok((appended, (change, rewritten.before, dropped)))
            },
            |(_, before, _)| {
                // The file goes back to what it held, so it holds no value without a record.
                let _ = match before {
                    Some(text) => crate::state::try_write_whole(&place.file, text),
                    None => std::fs::remove_file(&place.file),
                };
            },
        )?;
        written.changes.push(change);
        if !dropped.is_empty() {
            post_dropped(place, &dropped, at)?;
        }
        written.dropped.extend(dropped);
    }
    Ok(written)
}

/// What [`write`] recorded.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Written {
    /// One change for each it was given, in the same order.
    pub changes: Vec<Change>,
    /// The removal of each value a fresh write of a space's own file dropped.
    pub dropped: Vec<Change>,
}

/// The removal of each key outside `set` whose latest record in `records` still names a
/// value, for a file written afresh that no longer holds it.
fn dropped(records: &[Change], set: &[Key], level: Level, at: u64) -> Vec<Change> {
    let named: BTreeSet<Key> = records
        .iter()
        .filter_map(|change| Key::from_name(&change.key))
        .collect();
    named
        .into_iter()
        .filter(|other| !set.contains(other))
        .filter_map(|other| {
            let latest = records
                .iter()
                .rev()
                .find(|change| change.key == other.name())?;
            latest.new.clone().map(|value| Change {
                at,
                key: other.name().to_string(),
                old: Some(value),
                new: None,
                level,
            })
        })
        .collect()
}

/// Posts news in the space whose own file `place` is, naming each `dropped` value and the
/// command that sets it again.
fn post_dropped(place: &Place, dropped: &[Change], at: u64) -> anyhow::Result<()> {
    let Some(folder) = place.file.parent() else {
        return Ok(());
    };
    let news = Log::new(folder.join(NEWS));
    for change in dropped {
        let (Some(key), Some(value)) = (Key::from_name(&change.key), &change.old) else {
            continue;
        };
        news.append(&News::setting(
            at,
            format!(
                "`{name}` was {value} at the {level} level, and writing its file afresh dropped it, so Heelr no longer counts it: set it again with `{command}`",
                name = change.key,
                level = place.level,
                command = set_command(place.level, &place.space, key, Some(value)),
            ),
        ))?;
    }
    Ok(())
}

#[cfg(test)]
mod tests;
