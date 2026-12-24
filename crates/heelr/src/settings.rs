//! Heelr's settings: what each level's `settings.json` and a repository's `.heelr.json`
//! set, and which of them wins.
//!
//! A setting can be set in five places, and the first that sets it wins: a flag on the
//! command, the space's own `settings.json`, the repository's `.heelr.json`, the engineer's
//! `settings.json` in Heelr's config folder, and the default. Not every setting takes all
//! five: [`Key::takes_flag`] and [`Key::takes_repository`] say which do. [`resolve`] is the
//! one function that knows the order, and [`levels`] reads the two levels it takes.
//!
//! This module owns one platform difference: the config folder.

use std::collections::{BTreeMap, BTreeSet};
use std::env;
use std::ffi::OsString;
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value as Json};

use crate::checks;
use crate::error::Error;
use crate::findings::{Reviewer, kept};
use crate::profile::Runs;
use crate::state::{Platform, try_write_whole};

#[cfg(test)]
pub(crate) mod fixture;
mod levels;
mod models;
mod profiles;
mod seen;

pub use levels::{
    CHANGES, Change, Level, Levels, Place, Written, count, levels, resolve, switch, write,
};
pub(crate) use models::{levels_with_models, runs, runs_at_head, runs_in};
pub use profiles::{
    Compared, PROFILES, PROFILES_SEEN, compare_profiles, not_compared, profile_files,
};
pub use seen::{SESSION_SEEN, USER_SEEN};

/// The version of the JSON `heelr settings` prints. A mod checks it before it reads the rest.
pub const SCHEMA: u32 = 1;

/// The variable that names the config folder, in place of the platform's own.
pub const CONFIG_VARIABLE: &str = "HEELR_CONFIG";

/// The engineer's settings file, in the config folder.
pub const FILE: &str = "settings.json";

/// How many days of news `heelr status` shows when nothing sets `news.days`.
pub const NEWS_DAYS: u32 = 7;

/// How many rounds in a row hand findings back to a worker before a review stops, when
/// nothing sets `review.rounds`.
pub const REVIEW_ROUNDS: u32 = 3;

/// How many rounds in a row with nothing to fix end a review as ready, when nothing sets
/// `review.clean_rounds`.
pub const REVIEW_CLEAN_ROUNDS: u32 = 1;

/// How many verifiers vote on each finding of a round, when nothing sets
/// `review.verifiers`.
pub const REVIEW_VERIFIERS: u32 = 1;

/// Whether a space's watcher cleans up on its own when nothing sets `clean.auto`.
pub const CLEAN_AUTO: bool = false;

/// Whether `heelr down` starts a reflection when nothing sets `reflect.on_down`.
pub const REFLECT_ON_DOWN: bool = true;

/// What `review.layout` can be. The first is what it is when nothing sets it.
pub const LAYOUTS: [&str; 3] = ["unified", "split", "auto"];

/// What `review.colours` can be. The first is what it is when nothing sets it.
pub const COLOURS: [&str; 2] = ["green-red", "blue-orange"];

/// What the name of each named reviewer's model starts with.
const NAMED: &str = "models.reviewers.";

/// What a setting holds: a count, a switch that's on or off, or text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(rename = "SettingValue", untagged))]
pub enum Value {
    /// A whole number from 1 up.
    Count(u32),
    Switch(bool),
    /// A role's model, where empty is a model nothing sets, or one of a setting's
    /// [`Key::choices`].
    Text(String),
}

impl Value {
    const fn count(&self) -> Option<u32> {
        match self {
            Self::Count(count) => Some(*count),
            Self::Switch(_) | Self::Text(_) => None,
        }
    }

    const fn switch(&self) -> Option<bool> {
        match self {
            Self::Switch(on) => Some(*on),
            Self::Count(_) | Self::Text(_) => None,
        }
    }

    /// What a file holds for the value.
    fn to_json(&self) -> Json {
        match self {
            Self::Count(count) => Json::from(*count),
            Self::Switch(on) => Json::from(*on),
            Self::Text(text) => Json::from(text.as_str()),
        }
    }
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Count(count) => write!(f, "{count}"),
            Self::Switch(true) => f.write_str("on"),
            Self::Switch(false) => f.write_str("off"),
            Self::Text(text) if text.is_empty() => f.write_str("none"),
            // A file can hold any text, so a terminal never gets its control characters.
            Self::Text(text) => write!(f, "{}", text.escape_debug()),
        }
    }
}

impl From<&str> for Value {
    /// The value `heelr settings set` is given, as text when it's no count or switch.
    /// [`Key::check`] says whether a setting takes it.
    fn from(text: &str) -> Self {
        match text {
            "true" | "on" => Self::Switch(true),
            "false" | "off" => Self::Switch(false),
            _ => match text.parse::<u32>() {
                Ok(count) if count >= 1 => Self::Count(count),
                _ => Self::Text(text.to_string()),
            },
        }
    }
}

/// What one file sets. A setting the file leaves out is `None`.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Set {
    /// `news.days`.
    pub news_days: Option<u32>,
    /// `review.rounds`.
    pub review_rounds: Option<u32>,
    /// `review.clean_rounds`.
    pub review_clean_rounds: Option<u32>,
    /// `review.verifiers`.
    pub review_verifiers: Option<u32>,
    /// `clean.auto`.
    pub clean_auto: Option<bool>,
    /// `reflect.on_down`.
    pub reflect_on_down: Option<bool>,
    /// `review.layout`, one of [`LAYOUTS`].
    pub review_layout: Option<String>,
    /// `review.colours`, one of [`COLOURS`].
    pub review_colours: Option<String>,
    /// `models.*`, each as the file has it. [`Runs`] checks one when a terminal needs it, so
    /// a value it refuses stops nothing else that reads the file.
    pub models: BTreeMap<Key, String>,
}

/// A setting Heelr reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Key {
    NewsDays,
    ReviewRounds,
    ReviewCleanRounds,
    ReviewVerifiers,
    CleanAuto,
    ReflectOnDown,
    ReviewLayout,
    ReviewColours,
    ModelsDrover,
    ModelsWorker,
    ModelsReviewer,
    ModelsVerifier,
    /// `models.reviewers.<name>`.
    ModelsNamed(Reviewer),
}

impl Key {
    /// Every setting but `models.reviewers.<name>`, which has one for each reviewer.
    pub const ALL: [Self; 12] = [
        Self::NewsDays,
        Self::ReviewRounds,
        Self::ReviewCleanRounds,
        Self::ReviewVerifiers,
        Self::CleanAuto,
        Self::ReflectOnDown,
        Self::ReviewLayout,
        Self::ReviewColours,
        Self::ModelsDrover,
        Self::ModelsWorker,
        Self::ModelsReviewer,
        Self::ModelsVerifier,
    ];

    /// Each setting's name, in the order of [`Self::ALL`].
    pub const NAMES: [&'static str; 12] = [
        "news.days",
        "review.rounds",
        "review.clean_rounds",
        "review.verifiers",
        "clean.auto",
        "reflect.on_down",
        "review.layout",
        "review.colours",
        "models.drover",
        "models.worker",
        "models.reviewer",
        "models.verifier",
    ];

    /// The setting's name, such as `news.days`.
    pub fn name(self) -> &'static str {
        match self {
            Self::NewsDays => "news.days",
            Self::ReviewRounds => "review.rounds",
            Self::ReviewCleanRounds => "review.clean_rounds",
            Self::ReviewVerifiers => "review.verifiers",
            Self::CleanAuto => "clean.auto",
            Self::ReflectOnDown => "reflect.on_down",
            Self::ReviewLayout => "review.layout",
            Self::ReviewColours => "review.colours",
            Self::ModelsDrover => "models.drover",
            Self::ModelsWorker => "models.worker",
            Self::ModelsReviewer => "models.reviewer",
            Self::ModelsVerifier => "models.verifier",
            Self::ModelsNamed(reviewer) => kept(&format!("{NAMED}{}", reviewer.name())),
        }
    }

    /// The setting that `name` names.
    ///
    /// # Errors
    ///
    /// Returns a message that lists the settings when `name` is none of them.
    pub fn named(name: &str) -> Result<Self, String> {
        Self::from_name(name).ok_or_else(|| {
            format!(
                "`{name}` isn't a setting: one of {}, or {NAMED}<name>",
                Self::NAMES.join(", ")
            )
        })
    }

    /// The setting that `name` names, when there is one.
    pub fn from_name(name: &str) -> Option<Self> {
        let named = || {
            let reviewer = Reviewer::named(name.strip_prefix(NAMED)?).ok()?;
            Some(Self::ModelsNamed(reviewer)).filter(|key| key.name() == name)
        };
        Self::ALL
            .into_iter()
            .find(|key| key.name() == name)
            .or_else(named)
    }

    /// Every setting to list for `sets`: [`Self::ALL`], then each named reviewer's model that
    /// one of them holds.
    pub(crate) fn every(sets: &[&Set]) -> Vec<Self> {
        let named: BTreeSet<Self> = sets
            .iter()
            .flat_map(|set| set.models.keys().copied())
            .filter(|key| matches!(key, Self::ModelsNamed(_)))
            .collect();
        Self::ALL.into_iter().chain(named).collect()
    }

    /// The keys that lead to the setting in the file, one inside another.
    fn path(self) -> Vec<&'static str> {
        self.name().split('.').collect()
    }

    /// The value the setting has when nothing sets it.
    pub fn default(self) -> Value {
        match self {
            Self::NewsDays => Value::Count(NEWS_DAYS),
            Self::ReviewRounds => Value::Count(REVIEW_ROUNDS),
            Self::ReviewCleanRounds => Value::Count(REVIEW_CLEAN_ROUNDS),
            Self::ReviewVerifiers => Value::Count(REVIEW_VERIFIERS),
            Self::CleanAuto => Value::Switch(CLEAN_AUTO),
            Self::ReflectOnDown => Value::Switch(REFLECT_ON_DOWN),
            Self::ReviewLayout => Value::Text(LAYOUTS[0].to_string()),
            Self::ReviewColours => Value::Text(COLOURS[0].to_string()),
            Self::ModelsDrover
            | Self::ModelsWorker
            | Self::ModelsReviewer
            | Self::ModelsVerifier
            | Self::ModelsNamed(_) => Value::Text(String::new()),
        }
    }

    /// What the setting takes, as an error says it.
    pub const fn takes(self) -> &'static str {
        match self {
            Self::NewsDays
            | Self::ReviewRounds
            | Self::ReviewCleanRounds
            | Self::ReviewVerifiers => "a whole number from 1 up",
            Self::CleanAuto | Self::ReflectOnDown => "`true` or `false`",
            Self::ReviewLayout => "`unified`, `split`, or `auto`",
            Self::ReviewColours => "`green-red` or `blue-orange`",
            Self::ModelsDrover
            | Self::ModelsWorker
            | Self::ModelsReviewer
            | Self::ModelsVerifier
            | Self::ModelsNamed(_) => "a model, such as `opus`",
        }
    }

    /// Checks that `value` is one the setting takes: a count from 1 up for a count, a switch
    /// for a switch, one of [`Self::choices`], and text that [`Runs`] reads for a model.
    ///
    /// # Errors
    ///
    /// Returns a message that names the setting and what it takes.
    pub fn check(self, value: &Value) -> Result<(), String> {
        if let Value::Text(text) = value
            && self.choices().contains(&text.as_str())
        {
            return Ok(());
        }
        match (self.default(), value) {
            (Value::Count(_), Value::Count(1..)) | (Value::Switch(_), Value::Switch(_)) => Ok(()),
            (Value::Text(_), Value::Text(text)) if self.takes_model() => text
                .parse::<Runs>()
                .map(|_| ())
                .map_err(|reason| format!("`{}` can't be `{text}`: {reason}", self.name())),
            _ => Err(format!("`{}` takes {}", self.name(), self.takes())),
        }
    }

    /// The value a file's `json` gives the setting. `None` when it isn't one the setting
    /// takes. A model is read by [`parse_models`] instead.
    fn read(self, json: &Json) -> Option<Value> {
        let value = match self.default() {
            Value::Count(_) => json
                .as_u64()
                .and_then(|count| u32::try_from(count).ok())
                .map(Value::Count),
            Value::Switch(_) => json.as_bool().map(Value::Switch),
            Value::Text(_) if !self.takes_model() => {
                json.as_str().map(|text| Value::Text(text.to_string()))
            }
            Value::Text(_) => None,
        }?;
        self.check(&value).ok().map(|()| value)
    }

    /// Whether a flag on a command can set it. Only `news.days` takes one, as
    /// `heelr status --news-days`: the watcher and `heelr review diff` both count a
    /// review's rounds, and a flag on one command would have the two disagree.
    pub const fn takes_flag(self) -> bool {
        matches!(self, Self::NewsDays)
    }

    /// Whether a repository's `.heelr.json` can set it. The rest are the engineer's
    /// alone, because a space can hold several repositories. docs/settings.md says why for each.
    pub const fn takes_repository(self) -> bool {
        matches!(
            self,
            Self::ReviewRounds
                | Self::ReviewCleanRounds
                | Self::ReviewVerifiers
                | Self::ModelsDrover
                | Self::ModelsWorker
                | Self::ModelsReviewer
                | Self::ModelsVerifier
                | Self::ModelsNamed(_)
        )
    }

    /// Whether a new space is offered the setting as one of its own. How the engineer reads is
    /// theirs in every space. The match names every setting, so a new one has to answer too.
    const fn suits_a_space(self) -> bool {
        match self {
            Self::NewsDays
            | Self::ReviewRounds
            | Self::ReviewCleanRounds
            | Self::ReviewVerifiers
            | Self::CleanAuto
            | Self::ReflectOnDown
            | Self::ModelsDrover
            | Self::ModelsWorker
            | Self::ModelsReviewer
            | Self::ModelsVerifier
            | Self::ModelsNamed(_) => true,
            Self::ReviewLayout | Self::ReviewColours => false,
        }
    }

    /// Whether the setting names a model.
    pub const fn takes_model(self) -> bool {
        matches!(
            self,
            Self::ModelsDrover
                | Self::ModelsWorker
                | Self::ModelsReviewer
                | Self::ModelsVerifier
                | Self::ModelsNamed(_)
        )
    }

    /// The values the setting is one of, for a surface to offer. Empty for one that takes
    /// any value of its kind.
    pub const fn choices(self) -> &'static [&'static str] {
        match self {
            Self::ReviewLayout => &LAYOUTS,
            Self::ReviewColours => &COLOURS,
            _ => &[],
        }
    }

    /// What a panel calls the setting.
    fn label(self) -> String {
        match self {
            Self::NewsDays => "Days of news",
            Self::ReviewRounds => "Review rounds",
            Self::ReviewCleanRounds => "Clean review rounds",
            Self::ReviewVerifiers => "Verifiers",
            Self::CleanAuto => "Clean up automatically",
            Self::ReflectOnDown => "Reflect when a space goes down",
            Self::ReviewLayout => "Diff layout",
            Self::ReviewColours => "Diff colours",
            Self::ModelsDrover => "Drover's model",
            Self::ModelsWorker => "Workers' model",
            Self::ModelsReviewer => "Reviewers' model",
            Self::ModelsVerifier => "Verifiers' model",
            Self::ModelsNamed(reviewer) => return format!("Model of the {}", reviewer.title()),
        }
        .to_string()
    }

    /// What the setting decides, in one line.
    const fn about(self) -> &'static str {
        match self {
            Self::NewsDays => "How many days of news `heelr status` and the panel show",
            Self::ReviewRounds => {
                "How many rounds in a row hand findings back to a worker before a review stops. A repository's `.heelr.json` wins over it"
            }
            Self::ReviewCleanRounds => {
                "How many rounds in a row with nothing to fix end a review as ready. A repository's `.heelr.json` wins over it"
            }
            Self::ReviewVerifiers => {
                "How many verifiers vote on each finding of a round. More than half of them decide it. A repository's `.heelr.json` wins over it"
            }
            Self::CleanAuto => {
                "Whether a space's watcher removes what `heelr clean --yes` removes, once it's older than the news `news.days` shows"
            }
            Self::ReflectOnDown => {
                "Whether `heelr down` starts an agent that reads what the space's agents learned and suggests changes, when there's something to read"
            }
            Self::ReviewLayout => {
                "How a review's diff is laid out when its pane opens: `unified`, `split` with the old lines beside the new ones, or `auto`, which splits when each side holds 80 columns"
            }
            Self::ReviewColours => {
                "The colours of the lines a review's diff adds and removes: `green-red`, or `blue-orange`, which a colour-blind reader can tell apart"
            }
            Self::ModelsDrover => {
                "The model the drover starts on, such as `opus`. A repository's `.heelr.json` wins over it, and with neither it's the agent's own default"
            }
            Self::ModelsWorker => {
                "The model a worker starts on, such as `sonnet`. A repository's `.heelr.json` wins over it, and with neither it's the agent's own default"
            }
            Self::ModelsReviewer => {
                "The model each reviewer starts on. A repository's `.heelr.json` wins over it, and with neither it's the workers' model"
            }
            Self::ModelsVerifier => {
                "The model each verifier starts on. A repository's `.heelr.json` wins over it, and with neither it's the reviewers' model"
            }
            Self::ModelsNamed(_) => {
                "The model this reviewer starts on, in place of the other reviewers' model. A repository's `.heelr.json` wins over it"
            }
        }
    }

    /// What `set` gives the setting.
    pub(crate) fn of(self, set: &Set) -> Option<Value> {
        match self {
            Self::NewsDays => set.news_days.map(Value::Count),
            Self::ReviewRounds => set.review_rounds.map(Value::Count),
            Self::ReviewCleanRounds => set.review_clean_rounds.map(Value::Count),
            Self::ReviewVerifiers => set.review_verifiers.map(Value::Count),
            Self::CleanAuto => set.clean_auto.map(Value::Switch),
            Self::ReflectOnDown => set.reflect_on_down.map(Value::Switch),
            Self::ReviewLayout => set.review_layout.clone().map(Value::Text),
            Self::ReviewColours => set.review_colours.clone().map(Value::Text),
            Self::ModelsDrover
            | Self::ModelsWorker
            | Self::ModelsReviewer
            | Self::ModelsVerifier
            | Self::ModelsNamed(_) => set.models.get(&self).cloned().map(Value::Text),
        }
    }
}

/// The engineer's settings, as `heelr settings show` prints them.
#[derive(Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(rename = "SettingsShown"))]
pub struct Shown {
    pub schema: u32,
    /// The engineer's settings file, whether or not it exists yet.
    pub file: PathBuf,
    pub settings: Vec<Setting>,
}

/// One setting, with the value it has for the engineer.
#[derive(Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Setting {
    /// The setting's name, such as `news.days`, which `heelr settings set` takes.
    pub key: &'static str,
    /// What a panel calls it.
    pub label: String,
    /// What it decides, in one line.
    pub about: &'static str,
    /// The value in effect: the file's, else the default. For a new space, `from` says whose.
    pub value: Value,
    pub default: Value,
    /// The values the setting is one of, empty for one that takes any value of its kind.
    pub choices: &'static [&'static str],
    /// Whether the file sets it.
    pub set: bool,
    /// Where a new space's value comes from: `yours`, `repository`, or `default`. `None`
    /// when it wasn't asked for a space.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(test, ts(optional))]
    pub from: Option<&'static str>,
}

impl Shown {
    /// The settings as a person reads them in a terminal.
    pub fn to_text(&self) -> String {
        let mut lines = vec![format!("your settings are in {}", self.file.display())];
        for setting in &self.settings {
            let from = match setting.from {
                Some("repository") => "the repository's".to_string(),
                Some("default") => "the default".to_string(),
                _ if setting.set => format!("yours, and {} without it", setting.default),
                _ => "the default".to_string(),
            };
            lines.push(format!(
                "{:<19} {:<4} {from}: {}",
                setting.key,
                setting.value.to_string(),
                setting.about
            ));
        }
        lines.join("\n")
    }
}

/// [`Error::NoConfigFolder`], with the variables that give a config folder.
#[must_use]
pub fn no_config_folder() -> anyhow::Error {
    Error::NoConfigFolder.advise("set HEELR_CONFIG, or HOME (APPDATA on Windows)")
}

/// The engineer's settings in `file`, each with the value it has.
///
/// # Errors
///
/// Returns [`Error::NoConfigFolder`] when `file` is `None`, and [`Error::Settings`] when the file
/// can't be read or holds a value Heelr refuses.
pub fn show(file: Option<&Path>) -> anyhow::Result<Shown> {
    let file = file.ok_or_else(no_config_folder)?;
    let set = read(Some(file))?;
    let settings = Key::every(&[&set])
        .into_iter()
        .map(|key| Setting {
            key: key.name(),
            label: key.label(),
            about: key.about(),
            value: key.of(&set).unwrap_or_else(|| key.default()),
            default: key.default(),
            choices: key.choices(),
            set: key.of(&set).is_some(),
            from: None,
        })
        .collect();
    Ok(Shown {
        schema: SCHEMA,
        file: file.to_path_buf(),
        settings,
    })
}

/// The settings a new space in `folder` would start with: [`show`]'s, with each value as
/// [`resolve`] finds it before the space has a level of its own. That's the repository's
/// nearest `.heelr.json` over the engineer's `file`. The drover starts in the folder, so its
/// model is from the `.heelr.json` on disk. The rest are from the one at `HEAD`, which a run's
/// worktree and its review start from. A setting that's how the engineer reads, and no
/// space's own, is left out.
///
/// # Errors
///
/// Returns [`Error::NoStartFolder`] when `folder` isn't one, the errors [`show`] does, and
/// [`Error::Checks`] or [`Error::Settings`] when either `.heelr.json` can't be read or is refused.
pub fn show_new(file: Option<&Path>, folder: &Path) -> anyhow::Result<Shown> {
    if !folder.is_dir() {
        return Err(Error::NoStartFolder {
            folder: folder.to_path_buf(),
        }
        .into());
    }
    // Only `models` is read from the disk's copy, as the drover's start reads it, so a count
    // with a mistake there refuses nothing that `heelr up` would start.
    let on_disk = match checks::nearest(folder)? {
        Some((text, path)) => parse_models(&text, &path)?,
        None => Set::default(),
    };
    let at_head = match checks::nearest_at_head(folder)? {
        Some((text, path)) => parse(&text, &path)?,
        None => Set::default(),
    };
    let file = file.ok_or_else(no_config_folder)?;
    let levels = Levels {
        user: read(Some(file))?,
        ..Levels::default()
    };
    // A repository can name a reviewer's model that the engineer's file doesn't.
    let settings = Key::every(&[&levels.user, &at_head])
        .into_iter()
        .filter(|key| key.suits_a_space())
        .map(|key| {
            let read = if key == Key::ModelsDrover {
                &on_disk
            } else {
                &at_head
            };
            let found = levels::find(key, None, read, &levels);
            let from = match found {
                Some((levels::Source::Repository, _)) => "repository",
                Some(_) => "yours",
                None => "default",
            };
            Setting {
                key: key.name(),
                label: key.label(),
                about: key.about(),
                value: found.map_or_else(|| key.default(), |(_, value)| value),
                default: key.default(),
                choices: key.choices(),
                set: key.of(&levels.user).is_some(),
                from: Some(from),
            }
        })
        .collect();
    Ok(Shown {
        schema: SCHEMA,
        file: file.to_path_buf(),
        settings,
    })
}

/// What [`rewrite`] did to a settings file, so a change log can record it and a failed
/// record can take it back.
#[derive(Debug)]
pub(crate) struct Rewritten {
    /// The value the file gave the setting before.
    pub old: Option<Value>,
    /// The file's text before, or `None` when there was no file.
    pub before: Option<String>,
    /// Whether the file was written from nothing, dropping every other value it held.
    pub afresh: bool,
}

/// Sets `key` to `value` in the settings `file`, or removes it when `value` is `None`, so
/// the setting has its default again. Everything else in the file stays, including a key
/// this version doesn't know. A file Heelr can't read is left as it is, unless `afresh`
/// says to write it from nothing, as a space's own file that Heelr ignores whole is. Its
/// text is still `before`, so a failed record can put it back.
pub(crate) fn rewrite(
    file: &Path,
    key: Key,
    value: Option<&Value>,
    afresh: bool,
) -> anyhow::Result<Rewritten> {
    let refused = |reason: String| Error::Settings {
        path: file.to_path_buf(),
        reason,
    };
    let before = match fs::read_to_string(file) {
        Ok(text) => Some(text),
        Err(source) if source.kind() == io::ErrorKind::NotFound => None,
        Err(source) => return Err(refused(source.to_string()).into()),
    };
    let afresh = afresh
        && before
            .as_deref()
            .is_some_and(|text| parse(text, file).is_err());
    let text = match before.as_deref() {
        Some(_) if afresh => "{}",
        Some(text) => text,
        None => "{}",
    };
    let old = key.of(&parse(text, file)?);
    let mut whole: Json =
        serde_json::from_str(text).map_err(|source| refused(source.to_string()))?;
    let top = whole
        .as_object_mut()
        .ok_or_else(|| refused("it isn't a JSON object".to_string()))?;
    match value {
        Some(value) => {
            key.check(value).map_err(refused)?;
            insert(top, &key.path(), value.to_json());
        }
        None => remove(top, &key.path()),
    }
    let mut text =
        serde_json::to_string_pretty(&whole).map_err(|source| refused(source.to_string()))?;
    text.push('\n');
    try_write_whole(file, &text).map_err(|source| refused(source.to_string()))?;
    Ok(Rewritten {
        old,
        before,
        afresh,
    })
}

/// Puts `value` at `path` in `held`, making each object on the way.
fn insert(held: &mut Map<String, Json>, path: &[&str], value: Json) {
    let [name, rest @ ..] = path else { return };
    if rest.is_empty() {
        held.insert((*name).to_string(), value);
        return;
    }
    let inner = held.entry(*name).or_insert(Json::Null);
    // `"review": false` isn't an object, and the engineer's file has no use for it.
    if !inner.is_object() {
        *inner = Json::Object(Map::new());
    }
    if let Some(inner) = inner.as_object_mut() {
        insert(inner, rest, value);
    }
}

/// Removes what's at `path` in `held`, and each object that leaves empty.
fn remove(held: &mut Map<String, Json>, path: &[&str]) {
    let [name, rest @ ..] = path else { return };
    if rest.is_empty() {
        held.remove(*name);
    } else if let Some(inner) = held.get_mut(*name).and_then(Json::as_object_mut) {
        remove(inner, rest);
        if inner.is_empty() {
            held.remove(*name);
        }
    }
}

/// The engineer's settings file, in Heelr's config [`folder`]. `None` when no variable names
/// one, so nothing is set.
pub fn file(platform: Platform, var: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    folder(platform, var).map(|folder| folder.join(FILE))
}

/// Heelr's config folder: the one `HEELR_CONFIG` names, else `heelr` under the platform's own.
/// `var` reads an environment variable. A variable set to nothing counts as unset.
pub(crate) fn folder(
    platform: Platform,
    var: impl Fn(&str) -> Option<OsString>,
) -> Option<PathBuf> {
    match var(CONFIG_VARIABLE).filter(|value| !value.is_empty()) {
        Some(named) => Some(named.into()),
        None => platform_folder(platform, var).map(|parent| parent.join("heelr")),
    }
}

/// The folder `platform` keeps each program's settings in. `None` when no variable names it.
pub(crate) fn platform_folder(
    platform: Platform,
    var: impl Fn(&str) -> Option<OsString>,
) -> Option<PathBuf> {
    let folder = |name: &str| {
        var(name)
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
    };
    match platform {
        Platform::Linux => {
            folder("XDG_CONFIG_HOME").or_else(|| folder("HOME").map(|home| home.join(".config")))
        }
        Platform::MacOs => {
            folder("HOME").map(|home| home.join("Library").join("Application Support"))
        }
        Platform::Windows => folder("APPDATA"),
    }
}

/// The engineer's settings file for this process.
pub fn file_from_env() -> Option<PathBuf> {
    file(Platform::current(), |name| env::var_os(name))
}

/// What the settings file at `path` sets. A file that isn't there sets nothing, and so
/// does no path.
///
/// # Errors
///
/// Returns [`Error::Settings`] when the file is there and can't be read, or holds settings that
/// [`parse`] refuses.
pub fn read(path: Option<&Path>) -> Result<Set, Error> {
    read_with(path, parse)
}

/// [`read`], with `parse` to read the file's text.
fn read_with(
    path: Option<&Path>,
    parse: impl FnOnce(&str, &Path) -> Result<Set, Error>,
) -> Result<Set, Error> {
    let Some(path) = path else {
        return Ok(Set::default());
    };
    match fs::read_to_string(path) {
        Ok(text) => parse(&text, path),
        Err(source) if source.kind() == io::ErrorKind::NotFound => Ok(Set::default()),
        Err(source) => Err(Error::Settings {
            path: path.to_path_buf(),
            reason: source.to_string(),
        }),
    }
}

/// What the text of a `settings.json` or a `.heelr.json` sets. `path` names the file in an
/// error. A key this version doesn't know is ignored, so a later version can add one. A
/// setting it does know is refused unless its value is one it takes: a whole number from 1
/// up, or `true` or `false` for a switch.
///
/// # Errors
///
/// Returns [`Error::Settings`] when `text` isn't a JSON object, or a setting it knows has a value
/// it doesn't take.
pub fn parse(text: &str, path: &Path) -> Result<Set, Error> {
    let refused = |reason: String| Error::Settings {
        path: path.to_path_buf(),
        reason,
    };
    let file = object(text, path)?;
    let held = |key: Key| match at(&file, key) {
        None => Ok(None),
        Some(json) => key.read(json).map(Some).ok_or_else(|| {
            refused(format!(
                "`{}` is {json}, and it takes {}",
                key.name(),
                key.takes()
            ))
        }),
    };
    let word = |key: Key| {
        Ok(match held(key)? {
            Some(Value::Text(word)) => Some(word),
            _ => None,
        })
    };
    Ok(Set {
        news_days: held(Key::NewsDays)?.and_then(|value| value.count()),
        review_rounds: held(Key::ReviewRounds)?.and_then(|value| value.count()),
        review_clean_rounds: held(Key::ReviewCleanRounds)?.and_then(|value| value.count()),
        review_verifiers: held(Key::ReviewVerifiers)?.and_then(|value| value.count()),
        clean_auto: held(Key::CleanAuto)?.and_then(|value| value.switch()),
        reflect_on_down: held(Key::ReflectOnDown)?.and_then(|value| value.switch()),
        review_layout: word(Key::ReviewLayout)?,
        review_colours: word(Key::ReviewColours)?,
        models: models_in(&file),
    })
}

/// What `text` sets of `models` alone, for a terminal that needs nothing else of the file, so
/// a count it gives a wrong value stops no agent.
///
/// # Errors
///
/// Returns [`Error::Settings`] when `text` isn't a JSON object.
pub(crate) fn parse_models(text: &str, path: &Path) -> Result<Set, Error> {
    Ok(Set {
        models: models_in(&object(text, path)?),
        ..Set::default()
    })
}

/// How the engineer reads a diff, from their settings file at `path`, and nothing else of it.
pub(crate) fn read_reading(path: Option<&Path>) -> Result<Set, Error> {
    read_with(path, |text, path| {
        let file = object(text, path)?;
        let review = file.get("review").and_then(Json::as_object);
        let mut review = review.cloned().unwrap_or_default();
        review.retain(|name, _| name == "layout" || name == "colours");
        parse(&serde_json::json!({ "review": review }).to_string(), path)
    })
}

/// The JSON object that `text` holds.
fn object(text: &str, path: &Path) -> Result<Json, Error> {
    let refused = |reason: String| Error::Settings {
        path: path.to_path_buf(),
        reason,
    };
    let file: Json = serde_json::from_str(text).map_err(|source| refused(source.to_string()))?;
    if file.is_object() {
        Ok(file)
    } else {
        Err(refused("it isn't a JSON object".to_string()))
    }
}

/// What `file` holds for `key`.
fn at(file: &Json, key: Key) -> Option<&Json> {
    key.path()
        .iter()
        .try_fold(file, |held, name| held.get(name))
}

/// Each model `file` names, unchecked, with JSON that isn't text kept as it's written. A
/// reviewer whose name no playbook can use is ignored, as an unknown key is.
fn models_in(file: &Json) -> BTreeMap<Key, String> {
    let named = file
        .pointer("/models/reviewers")
        .and_then(Json::as_object)
        .into_iter()
        .flat_map(Map::keys)
        .filter_map(|name| Key::from_name(&format!("{NAMED}{name}")));
    Key::ALL
        .into_iter()
        .filter(|key| key.takes_model())
        .chain(named)
        .filter_map(|key| {
            let value = match at(file, key)? {
                Json::Null => return None,
                Json::String(text) => text.clone(),
                other => other.to_string(),
            };
            (!value.is_empty()).then_some((key, value))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use std::assert_matches;

    use super::*;
    use crate::error::error_of;
    use crate::git::fixture::{bare_clone, commit_file, repository, run};

    /// An environment with the given variables and no others.
    fn env_of(pairs: &'static [(&'static str, &'static str)]) -> impl Fn(&str) -> Option<OsString> {
        move |name| {
            pairs
                .iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| OsString::from(value))
        }
    }

    const EVERYTHING: &[(&str, &str)] = &[
        ("XDG_CONFIG_HOME", "/xdg"),
        ("HOME", "/home/me"),
        ("APPDATA", "/roaming"),
    ];

    #[test]
    fn file_is_in_the_folder_heelr_config_names_on_every_platform() {
        let var = env_of(&[("HEELR_CONFIG", "/elsewhere"), ("HOME", "/home/me")]);

        for platform in [Platform::Linux, Platform::MacOs, Platform::Windows] {
            assert_eq!(
                file(platform, &var),
                Some(Path::new("/elsewhere").join("settings.json"))
            );
        }
    }

    #[test]
    fn file_on_linux_is_under_xdg_config_home() {
        let file = file(Platform::Linux, env_of(EVERYTHING));

        assert_eq!(
            file,
            Some(Path::new("/xdg").join("heelr").join("settings.json"))
        );
    }

    #[test]
    fn file_on_linux_falls_back_to_config_under_home() {
        let var = env_of(&[("XDG_CONFIG_HOME", ""), ("HOME", "/home/me")]);

        let file = file(Platform::Linux, var);

        assert_eq!(
            file,
            Some(
                Path::new("/home/me")
                    .join(".config")
                    .join("heelr")
                    .join("settings.json")
            )
        );
    }

    #[test]
    fn file_on_macos_is_under_application_support() {
        let file = file(Platform::MacOs, env_of(EVERYTHING));

        assert_eq!(
            file,
            Some(
                Path::new("/home/me")
                    .join("Library")
                    .join("Application Support")
                    .join("heelr")
                    .join("settings.json")
            )
        );
    }

    #[test]
    fn file_on_windows_is_under_appdata() {
        let file = file(Platform::Windows, env_of(EVERYTHING));

        assert_eq!(
            file,
            Some(Path::new("/roaming").join("heelr").join("settings.json"))
        );
    }

    #[test]
    fn file_is_none_when_no_variable_names_a_folder() {
        let file = file(Platform::Linux, env_of(&[("APPDATA", "/roaming")]));

        assert_eq!(file, None);
    }

    #[test]
    fn parse_reads_each_setting_and_ignores_a_key_it_does_not_know() {
        let text = r#"{"news": {"days": 14, "later": true}, "review": {"rounds": 5, "clean_rounds": 2, "verifiers": 3, "layout": "auto", "colours": "blue-orange"}, "clean": {"auto": true}, "reflect": {"on_down": false}, "models": {"worker": "sonnet", "drover": "", "verifier": null, "reviewers": {"sceptic": "opus", "Not A Name": "x"}}, "other": 1}"#;

        let set = parse(text, Path::new("settings.json")).unwrap();

        assert_eq!(
            set,
            Set {
                news_days: Some(14),
                review_rounds: Some(5),
                review_clean_rounds: Some(2),
                review_verifiers: Some(3),
                clean_auto: Some(true),
                reflect_on_down: Some(false),
                review_layout: Some("auto".to_string()),
                review_colours: Some("blue-orange".to_string()),
                models: BTreeMap::from([
                    (Key::ModelsWorker, "sonnet".to_string()),
                    (
                        Key::ModelsNamed(Reviewer::Named("sceptic")),
                        "opus".to_string()
                    ),
                ]),
            }
        );
    }

    #[test]
    fn parse_sets_nothing_for_a_file_that_turns_reviews_off() {
        let set = parse(r#"{"review": false}"#, Path::new(".heelr.json")).unwrap();

        assert_eq!(set, Set::default());
    }

    #[test]
    fn parse_refuses_a_setting_that_is_not_a_whole_number_from_1_up() {
        for value in ["0", "-1", "1.5", "\"3\"", "null", "4294967296"] {
            let text = format!(r#"{{"review": {{"rounds": {value}}}}}"#);

            let error = parse(&text, Path::new(".heelr.json")).unwrap_err();

            assert_eq!(
                error.to_string(),
                format!(
                    "couldn't read the settings in .heelr.json: `review.rounds` is {value}, and it takes a whole number from 1 up"
                )
            );
        }
    }

    #[test]
    fn parse_refuses_a_switch_that_is_not_true_or_false() {
        for value in ["1", "0", "\"on\"", "null"] {
            let text = format!(r#"{{"clean": {{"auto": {value}}}}}"#);

            let error = parse(&text, Path::new("settings.json")).unwrap_err();

            assert_eq!(
                error.to_string(),
                format!(
                    "couldn't read the settings in settings.json: `clean.auto` is {value}, and it takes `true` or `false`"
                )
            );
        }
    }

    #[test]
    fn parse_reads_a_switch_that_is_off() {
        let set = parse(r#"{"clean": {"auto": false}}"#, Path::new("settings.json")).unwrap();

        assert_eq!(set.clean_auto, Some(false));
    }

    #[test]
    fn value_from_text_is_a_count_a_switch_or_text() {
        let read = ["14", "true", "on", "false", "off", "0", "opus"].map(Value::from);

        assert_eq!(
            read,
            [
                Value::Count(14),
                Value::Switch(true),
                Value::Switch(true),
                Value::Switch(false),
                Value::Switch(false),
                Value::Text("0".to_string()),
                Value::Text("opus".to_string()),
            ]
        );
    }

    #[test]
    fn check_refuses_what_a_setting_does_not_take() {
        let check = |key: Key, text: &str| key.check(&Value::from(text));

        assert_eq!(check(Key::ModelsWorker, "claude-code/opus[1m]"), Ok(()));
        assert_eq!(
            check(Key::NewsDays, "0").unwrap_err(),
            "`news.days` takes a whole number from 1 up"
        );
        assert_eq!(
            check(Key::ModelsWorker, "4").unwrap_err(),
            "`models.worker` takes a model, such as `opus`"
        );
        assert_eq!(
            check(Key::ModelsWorker, "contoso/large").unwrap_err(),
            "`models.worker` can't be `contoso/large`: it names the agent `contoso`, which this `heelr` has no profile for: it has `claude-code`"
        );
    }

    #[test]
    fn parse_refuses_text_that_is_not_a_json_object() {
        let error = parse("[]", Path::new("settings.json")).unwrap_err();

        assert_eq!(
            error.to_string(),
            "couldn't read the settings in settings.json: it isn't a JSON object"
        );
    }

    #[test]
    fn read_sets_nothing_when_the_file_is_not_there() {
        let folder = tempfile::tempdir().unwrap();

        let set = read(Some(&folder.path().join("settings.json"))).unwrap();

        assert_eq!(set, Set::default());
        assert_eq!(read(None).unwrap(), Set::default());
    }

    #[test]
    fn read_reads_the_file_and_names_it_when_it_cannot() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("settings.json");
        fs::write(&path, r#"{"news": {"days": 2}}"#).unwrap();

        let set = read(Some(&path)).unwrap();
        fs::write(&path, "{").unwrap();
        let error = read(Some(&path)).unwrap_err();

        assert_eq!(set.news_days, Some(2));
        assert_matches!(&error, Error::Settings { path: named, .. } if *named == path);
    }

    /// The setting of a model that nothing sets.
    fn no_model(key: Key) -> Setting {
        Setting {
            key: key.name(),
            label: key.label(),
            about: key.about(),
            value: Value::Text(String::new()),
            default: Value::Text(String::new()),
            choices: &[],
            set: false,
            from: None,
        }
    }

    fn shown(file: &Path, days: (u32, bool), rounds: (u32, bool)) -> Shown {
        shown_with(file, days, rounds, (false, false))
    }

    fn shown_with(
        file: &Path,
        days: (u32, bool),
        rounds: (u32, bool),
        auto: (bool, bool),
    ) -> Shown {
        Shown {
            schema: 1,
            file: file.to_path_buf(),
            settings: vec![
                Setting {
                    key: "news.days",
                    label: "Days of news".to_string(),
                    about: "How many days of news `heelr status` and the panel show",
                    value: Value::Count(days.0),
                    default: Value::Count(7),
                    choices: &[],
                    set: days.1,
                    from: None,
                },
                Setting {
                    key: "review.rounds",
                    label: "Review rounds".to_string(),
                    about: "How many rounds in a row hand findings back to a worker before a review stops. A repository's `.heelr.json` wins over it",
                    value: Value::Count(rounds.0),
                    default: Value::Count(3),
                    choices: &[],
                    set: rounds.1,
                    from: None,
                },
                Setting {
                    key: "review.clean_rounds",
                    label: "Clean review rounds".to_string(),
                    about: "How many rounds in a row with nothing to fix end a review as ready. A repository's `.heelr.json` wins over it",
                    value: Value::Count(1),
                    default: Value::Count(1),
                    choices: &[],
                    set: false,
                    from: None,
                },
                Setting {
                    key: "review.verifiers",
                    label: "Verifiers".to_string(),
                    about: "How many verifiers vote on each finding of a round. More than half of them decide it. A repository's `.heelr.json` wins over it",
                    value: Value::Count(1),
                    default: Value::Count(1),
                    choices: &[],
                    set: false,
                    from: None,
                },
                Setting {
                    key: "clean.auto",
                    label: "Clean up automatically".to_string(),
                    about: "Whether a space's watcher removes what `heelr clean --yes` removes, once it's older than the news `news.days` shows",
                    value: Value::Switch(auto.0),
                    default: Value::Switch(false),
                    choices: &[],
                    set: auto.1,
                    from: None,
                },
                Setting {
                    key: "reflect.on_down",
                    label: "Reflect when a space goes down".to_string(),
                    about: "Whether `heelr down` starts an agent that reads what the space's agents learned and suggests changes, when there's something to read",
                    value: Value::Switch(true),
                    default: Value::Switch(true),
                    choices: &[],
                    set: false,
                    from: None,
                },
                Setting {
                    key: "review.layout",
                    label: "Diff layout".to_string(),
                    about: "How a review's diff is laid out when its pane opens: `unified`, `split` with the old lines beside the new ones, or `auto`, which splits when each side holds 80 columns",
                    value: Value::Text("unified".to_string()),
                    default: Value::Text("unified".to_string()),
                    choices: &["unified", "split", "auto"],
                    set: false,
                    from: None,
                },
                Setting {
                    key: "review.colours",
                    label: "Diff colours".to_string(),
                    about: "The colours of the lines a review's diff adds and removes: `green-red`, or `blue-orange`, which a colour-blind reader can tell apart",
                    value: Value::Text("green-red".to_string()),
                    default: Value::Text("green-red".to_string()),
                    choices: &["green-red", "blue-orange"],
                    set: false,
                    from: None,
                },
                no_model(Key::ModelsDrover),
                no_model(Key::ModelsWorker),
                no_model(Key::ModelsReviewer),
                no_model(Key::ModelsVerifier),
            ],
        }
    }

    #[test]
    fn check_takes_each_layout_and_no_other_text() {
        let checked: Vec<bool> = ["unified", "split", "auto", "wide", "opus"]
            .map(|text| {
                Key::ReviewLayout
                    .check(&Value::Text(text.to_string()))
                    .is_ok()
            })
            .to_vec();

        assert_eq!(checked, [true, true, true, false, false]);
    }

    #[test]
    fn check_takes_both_colours_and_no_other_text() {
        let checked = ["green-red", "blue-orange", "unified", "opus"].map(|text| {
            Key::ReviewColours
                .check(&Value::Text(text.to_string()))
                .is_ok()
        });

        assert_eq!(checked, [true, true, false, false]);
    }

    #[test]
    fn parse_refuses_colours_that_are_neither_pair() {
        let text = r#"{"review": {"colours": "red-green"}}"#;

        let refused = parse(text, Path::new("settings.json")).unwrap_err();

        assert_eq!(
            refused.to_string(),
            "couldn't read the settings in settings.json: `review.colours` is \"red-green\", and it takes `green-red` or `blue-orange`"
        );
    }

    #[test]
    fn parse_refuses_a_layout_that_is_none_of_the_three() {
        let text = r#"{"review": {"layout": "wide"}}"#;

        let refused = parse(text, Path::new("settings.json")).unwrap_err();

        assert_eq!(
            refused.to_string(),
            "couldn't read the settings in settings.json: `review.layout` is \"wide\", and it takes `unified`, `split`, or `auto`"
        );
    }

    #[test]
    fn a_repository_file_cant_set_the_layout_or_the_colours() {
        assert!(!Key::ReviewLayout.takes_repository());
        assert!(!Key::ReviewColours.takes_repository());
    }

    #[test]
    fn key_from_name_finds_each_name_and_no_other() {
        let found: Vec<_> = Key::NAMES.iter().map(|name| Key::from_name(name)).collect();

        assert_eq!(
            found,
            [
                Some(Key::NewsDays),
                Some(Key::ReviewRounds),
                Some(Key::ReviewCleanRounds),
                Some(Key::ReviewVerifiers),
                Some(Key::CleanAuto),
                Some(Key::ReflectOnDown),
                Some(Key::ReviewLayout),
                Some(Key::ReviewColours),
                Some(Key::ModelsDrover),
                Some(Key::ModelsWorker),
                Some(Key::ModelsReviewer),
                Some(Key::ModelsVerifier),
            ]
        );
        assert_eq!(Key::from_name("news"), None);
        assert_eq!(
            Key::from_name("models.reviewers.sceptic"),
            Some(Key::ModelsNamed(Reviewer::Named("sceptic")))
        );
        assert_eq!(Key::from_name("models.reviewers.Not A Name"), None);
    }

    #[test]
    fn show_gives_each_setting_its_default_when_no_file_sets_it() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("settings.json");

        let all = show(Some(&file)).unwrap();

        assert_eq!(all, shown(&file, (7, false), (3, false)));
    }

    #[test]
    fn show_gives_a_setting_the_files_value_and_says_the_file_sets_it() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("settings.json");
        fs::write(&file, r#"{"review": {"rounds": 5}}"#).unwrap();

        let all = show(Some(&file)).unwrap();

        assert_eq!(all, shown(&file, (7, false), (5, true)));
    }

    #[test]
    fn show_new_takes_a_repository_file_over_yours_and_says_where_each_value_is_from() {
        let config = tempfile::tempdir().unwrap();
        let file = config.path().join("settings.json");
        fs::write(
            &file,
            r#"{"news": {"days": 9}, "review": {"rounds": 5}, "clean": {"auto": true}}"#,
        )
        .unwrap();
        let repo = repository();
        commit_file(
            repo.path(),
            ".heelr.json",
            r#"{"news": {"days": 2}, "review": {"rounds": 2}, "models": {"reviewers": {"sceptic": "opus"}}}"#,
        );

        let all = show_new(Some(&file), repo.path()).unwrap();

        let found = |key: &str| {
            let setting = all.settings.iter().find(|one| one.key == key).unwrap();
            (setting.value.to_string(), setting.from.unwrap())
        };
        assert_eq!(found("review.rounds"), ("2".to_string(), "repository"));
        assert_eq!(found("news.days"), ("9".to_string(), "yours"));
        assert_eq!(found("review.verifiers"), ("1".to_string(), "default"));
        assert_eq!(
            found("models.reviewers.sceptic"),
            ("opus".to_string(), "repository")
        );
    }

    #[test]
    fn show_new_leaves_out_how_a_diff_reads_alone_of_what_show_lists() {
        let config = tempfile::tempdir().unwrap();
        let file = config.path().join("settings.json");
        fs::write(&file, r#"{"review": {"layout": "split"}}"#).unwrap();
        let folder = tempfile::tempdir().unwrap();

        let new = show_new(Some(&file), folder.path()).unwrap();

        let keys = |all: Shown| -> Vec<&str> { all.settings.iter().map(|one| one.key).collect() };
        let mut listed = keys(show(Some(&file)).unwrap());
        listed.retain(|key| !["review.layout", "review.colours"].contains(key));
        assert_eq!(keys(new), listed);
    }

    #[test]
    fn show_new_reads_the_committed_file_for_the_top_folder_of_a_bare_clone() {
        let config = tempfile::tempdir().unwrap();
        let file = config.path().join("settings.json");
        let clone = bare_clone();
        commit_file(
            &clone.path().join("main"),
            ".heelr.json",
            r#"{"review": {"rounds": 2}}"#,
        );

        let all = show_new(Some(&file), clone.path()).unwrap();

        let rounds = all.settings.iter().find(|one| one.key == "review.rounds");
        let rounds = rounds.unwrap();
        assert_eq!(
            (rounds.value.to_string(), rounds.from),
            ("2".to_string(), Some("repository"))
        );
    }

    #[test]
    fn show_new_gives_the_drover_no_model_from_a_bare_clones_committed_file() {
        let config = tempfile::tempdir().unwrap();
        let file = config.path().join("settings.json");
        let clone = bare_clone();
        commit_file(
            &clone.path().join("main"),
            ".heelr.json",
            r#"{"models": {"drover": "sonnet", "worker": "opus"}}"#,
        );

        let all = show_new(Some(&file), clone.path()).unwrap();

        let from = |key: &str| all.settings.iter().find(|one| one.key == key).unwrap().from;
        assert_eq!(from("models.drover"), Some("default"));
        assert_eq!(from("models.worker"), Some("repository"));
    }

    /// The value `show_new` gives `key` for a new space in `folder`, and where it's from.
    fn new_value(folder: &Path, key: &str) -> (String, &'static str) {
        let config = tempfile::tempdir().unwrap();
        let all = show_new(Some(&config.path().join("settings.json")), folder).unwrap();
        let setting = all.settings.iter().find(|one| one.key == key).unwrap();
        (setting.value.to_string(), setting.from.unwrap())
    }

    #[test]
    fn show_new_takes_an_uncommitted_edit_for_the_drover_alone() {
        let repo = repository();
        commit_file(
            repo.path(),
            ".heelr.json",
            r#"{"review": {"rounds": 2}, "models": {"drover": "haiku", "worker": "haiku"}}"#,
        );
        fs::write(
            repo.path().join(".heelr.json"),
            r#"{"review": {"rounds": 9}, "models": {"drover": "opus", "worker": "opus"}}"#,
        )
        .unwrap();

        let found = |key| new_value(repo.path(), key);

        assert_eq!(found("models.drover"), ("opus".to_string(), "repository"));
        assert_eq!(found("models.worker"), ("haiku".to_string(), "repository"));
        assert_eq!(found("review.rounds"), ("2".to_string(), "repository"));
    }

    #[test]
    fn show_new_lists_the_reviewers_the_committed_file_names() {
        let config = tempfile::tempdir().unwrap();
        let repo = repository();
        let naming = |name: &str| format!(r#"{{"models": {{"reviewers": {{"{name}": "opus"}}}}}}"#);
        commit_file(repo.path(), ".heelr.json", &naming("sceptic"));
        fs::write(repo.path().join(".heelr.json"), naming("security")).unwrap();

        let all = show_new(Some(&config.path().join("settings.json")), repo.path()).unwrap();

        let named: Vec<&str> = all.settings.iter().map(|one| one.key).collect();
        assert!(named.contains(&"models.reviewers.sceptic"), "{named:?}");
        assert!(!named.contains(&"models.reviewers.security"), "{named:?}");
    }

    #[test]
    fn show_new_reads_the_committed_file_nearest_the_folder() {
        let repo = repository();
        let inner = repo.path().join("web");
        fs::create_dir(&inner).unwrap();
        commit_file(repo.path(), ".heelr.json", r#"{"review": {"rounds": 2}}"#);
        commit_file(&inner, ".heelr.json", r#"{"review": {"rounds": 4}}"#);

        assert_eq!(new_value(&inner, "review.rounds").0, "4");
        assert_eq!(new_value(repo.path(), "review.rounds").0, "2");
    }

    #[test]
    fn show_new_gives_a_file_no_commit_holds_to_the_drover_alone() {
        let text = r#"{"review": {"rounds": 9}, "models": {"drover": "opus"}}"#;
        let untracked = repository();
        fs::write(untracked.path().join(".heelr.json"), text).unwrap();
        let unborn = tempfile::tempdir().unwrap();
        run(unborn.path(), &["init", "--quiet"]);
        fs::write(unborn.path().join(".heelr.json"), text).unwrap();

        for folder in [untracked.path(), unborn.path()] {
            assert_eq!(new_value(folder, "models.drover").0, "opus");
            assert_eq!(new_value(folder, "review.rounds").1, "default");
        }
    }

    #[test]
    fn show_new_reads_no_repository_file_outside_a_repository() {
        let folder = tempfile::tempdir().unwrap();
        fs::write(
            folder.path().join(".heelr.json"),
            r#"{"review": {"rounds": 9}, "models": {"drover": "opus"}}"#,
        )
        .unwrap();

        assert_eq!(new_value(folder.path(), "models.drover").1, "default");
        assert_eq!(new_value(folder.path(), "review.rounds").1, "default");
    }

    #[test]
    fn show_new_reads_head_past_a_file_beside_a_bare_clone() {
        let clone = bare_clone();
        commit_file(
            &clone.path().join("main"),
            ".heelr.json",
            r#"{"review": {"rounds": 2}, "models": {"drover": "haiku"}}"#,
        );
        fs::write(
            clone.path().join(".heelr.json"),
            r#"{"models": {"drover": "opus"}}"#,
        )
        .unwrap();

        assert_eq!(new_value(clone.path(), "models.drover").0, "opus");
        assert_eq!(new_value(clone.path(), "review.rounds").0, "2");
    }

    #[test]
    fn show_new_refuses_the_mistake_that_stops_what_reads_that_copy() {
        let config = tempfile::tempdir().unwrap();
        let refused = |committed: &str, on_disk: &str| {
            let repo = repository();
            commit_file(repo.path(), ".heelr.json", committed);
            fs::write(repo.path().join(".heelr.json"), on_disk).unwrap();
            let result = show_new(Some(&config.path().join("settings.json")), repo.path());
            match error_of(&result) {
                Some(Error::Settings { path, .. }) => Some(path.starts_with(repo.path())),
                _ => None,
            }
        };

        assert_eq!(refused("{}", "{"), Some(true), "the disk's, by its path");
        assert_eq!(refused("{", "{}"), Some(false), "the commit's, by its name");
        assert_eq!(
            refused("{}", r#"{"review": {"rounds": "x"}}"#),
            None,
            "the drover reads no count, and `heelr up` starts it"
        );
    }

    #[test]
    fn to_text_names_the_source_a_new_spaces_value_has() {
        let mut all = shown(Path::new("settings.json"), (14, true), (3, false));
        all.settings[0].from = Some("repository");
        all.settings[1].from = Some("default");
        all.settings[1].set = true;

        let text = all.to_text();

        let lines: Vec<&str> = text.lines().skip(1).collect();
        assert!(lines[0].contains("the repository's: "), "{}", lines[0]);
        assert!(lines[1].contains("the default: "), "{}", lines[1]);
    }

    #[test]
    fn show_new_refuses_a_missing_folder() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("settings.json");

        let result = show_new(Some(&file), &folder.path().join("missing"));

        assert_matches!(error_of(&result), Some(Error::NoStartFolder { .. }));
    }

    #[test]
    fn show_refuses_when_no_variable_names_a_config_folder() {
        let result = show(None);

        assert_matches!(error_of(&result), Some(Error::NoConfigFolder));
    }

    #[test]
    fn to_text_lists_each_setting_with_where_its_value_is_from() {
        let all = shown(Path::new("settings.json"), (14, true), (3, false));

        let text = all.to_text();

        assert_eq!(
            text,
            "your settings are in settings.json\n\
             news.days           14   yours, and 7 without it: How many days of news `heelr status` and the panel show\n\
             review.rounds       3    the default: How many rounds in a row hand findings back to a worker before a review stops. A repository's `.heelr.json` wins over it\n\
             review.clean_rounds 1    the default: How many rounds in a row with nothing to fix end a review as ready. A repository's `.heelr.json` wins over it\n\
             review.verifiers    1    the default: How many verifiers vote on each finding of a round. More than half of them decide it. A repository's `.heelr.json` wins over it\n\
             clean.auto          off  the default: Whether a space's watcher removes what `heelr clean --yes` removes, once it's older than the news `news.days` shows\n\
             reflect.on_down     on   the default: Whether `heelr down` starts an agent that reads what the space's agents learned and suggests changes, when there's something to read\n\
             review.layout       unified the default: How a review's diff is laid out when its pane opens: `unified`, `split` with the old lines beside the new ones, or `auto`, which splits when each side holds 80 columns\n\
             review.colours      green-red the default: The colours of the lines a review's diff adds and removes: `green-red`, or `blue-orange`, which a colour-blind reader can tell apart\n\
             models.drover       none the default: The model the drover starts on, such as `opus`. A repository's `.heelr.json` wins over it, and with neither it's the agent's own default\n\
             models.worker       none the default: The model a worker starts on, such as `sonnet`. A repository's `.heelr.json` wins over it, and with neither it's the agent's own default\n\
             models.reviewer     none the default: The model each reviewer starts on. A repository's `.heelr.json` wins over it, and with neither it's the workers' model\n\
             models.verifier     none the default: The model each verifier starts on. A repository's `.heelr.json` wins over it, and with neither it's the reviewers' model"
        );
    }

    /// The settings in `file` once [`rewrite`] has changed it.
    fn changed(file: &Path, key: Key, value: Option<Value>) -> anyhow::Result<Shown> {
        rewrite(file, key, value.as_ref(), false)?;
        show(Some(file))
    }

    #[test]
    fn rewrite_gives_the_old_value_and_the_text_before() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("settings.json");
        let first = rewrite(&file, Key::ReviewRounds, Some(&Value::Count(4)), false).unwrap();
        let written = fs::read_to_string(&file).unwrap();

        let second = rewrite(&file, Key::ReviewRounds, None, false).unwrap();

        assert_eq!((first.old, first.before), (None, None));
        assert_eq!(second.old, Some(Value::Count(4)));
        assert_eq!(second.before, Some(written));
    }

    #[test]
    fn change_writes_a_setting_to_a_file_and_a_folder_that_were_not_there() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("heelr").join("settings.json");

        let all = changed(&file, Key::NewsDays, Some(Value::Count(14))).unwrap();

        assert_eq!(all, shown(&file, (14, true), (3, false)));
        assert_eq!(
            fs::read_to_string(&file).unwrap(),
            "{\n  \"news\": {\n    \"days\": 14\n  }\n}\n"
        );
    }

    #[test]
    fn change_keeps_everything_else_the_file_holds() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("settings.json");
        fs::write(
            &file,
            r#"{"later": [1], "review": {"rounds": 2, "fix": "engineer"}}"#,
        )
        .unwrap();

        changed(&file, Key::ReviewRounds, Some(Value::Count(4))).unwrap();

        let kept: Json = serde_json::from_str(&fs::read_to_string(&file).unwrap()).unwrap();
        assert_eq!(
            kept,
            serde_json::json!({"later": [1], "review": {"rounds": 4, "fix": "engineer"}})
        );
    }

    #[test]
    fn change_removes_a_setting_and_the_object_it_leaves_empty() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("settings.json");
        fs::write(
            &file,
            r#"{"news": {"days": 2}, "review": {"rounds": 2, "fix": "engineer"}}"#,
        )
        .unwrap();

        changed(&file, Key::NewsDays, None).unwrap();
        let all = changed(&file, Key::ReviewRounds, None).unwrap();

        let kept: Json = serde_json::from_str(&fs::read_to_string(&file).unwrap()).unwrap();
        assert_eq!(all, shown(&file, (7, false), (3, false)));
        assert_eq!(kept, serde_json::json!({"review": {"fix": "engineer"}}));
    }

    #[test]
    fn change_writes_and_removes_a_named_reviewers_model_and_lists_it_while_it_is_set() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("settings.json");
        let sceptic = Key::ModelsNamed(Reviewer::Named("sceptic"));

        let all = changed(&file, sceptic, Some(Value::Text("opus".to_string()))).unwrap();
        let written = fs::read_to_string(&file).unwrap();
        let after = changed(&file, sceptic, None).unwrap();

        let last = all.settings.last().unwrap();
        assert_eq!(last.key, "models.reviewers.sceptic");
        assert_eq!(last.label, "Model of the `sceptic` reviewer");
        assert_eq!(last.value, Value::Text("opus".to_string()));
        assert_eq!(
            serde_json::from_str::<Json>(&written).unwrap(),
            serde_json::json!({"models": {"reviewers": {"sceptic": "opus"}}})
        );
        assert_eq!(after, shown(&file, (7, false), (3, false)));
        assert_eq!(fs::read_to_string(&file).unwrap(), "{}\n");
    }

    #[test]
    fn change_leaves_a_file_it_cannot_read_as_it_is() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("settings.json");
        fs::write(&file, "{ half").unwrap();

        let result = changed(&file, Key::NewsDays, Some(Value::Count(2)));

        assert_matches!(error_of(&result), Some(Error::Settings { .. }));
        assert_eq!(fs::read_to_string(&file).unwrap(), "{ half");
    }

    #[test]
    fn change_refuses_zero_and_writes_nothing() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("settings.json");

        let error = changed(&file, Key::ReviewRounds, Some(Value::Count(0))).unwrap_err();

        assert!(
            error
                .to_string()
                .ends_with("`review.rounds` takes a whole number from 1 up"),
            "{error:#}"
        );
        assert!(!file.exists());
    }

    #[test]
    fn change_writes_a_switch_as_true_or_false_and_says_it_is_on() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("settings.json");

        let on = changed(&file, Key::CleanAuto, Some(Value::Switch(true))).unwrap();
        let written = fs::read_to_string(&file).unwrap();
        let off = changed(&file, Key::CleanAuto, Some(Value::Switch(false))).unwrap();

        assert_eq!(on, shown_with(&file, (7, false), (3, false), (true, true)));
        assert_eq!(written, "{\n  \"clean\": {\n    \"auto\": true\n  }\n}\n");
        assert_eq!(
            off,
            shown_with(&file, (7, false), (3, false), (false, true))
        );
        assert!(
            on.to_text()
                .contains("clean.auto          on   yours, and off without it:")
        );
    }

    #[test]
    fn change_refuses_a_value_of_the_other_kind_and_writes_nothing() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("settings.json");

        let switch = changed(&file, Key::CleanAuto, Some(Value::Count(1))).unwrap_err();
        let count = changed(&file, Key::NewsDays, Some(Value::Switch(true))).unwrap_err();

        assert!(
            switch
                .to_string()
                .ends_with("`clean.auto` takes `true` or `false`"),
            "{switch}"
        );
        assert!(
            count
                .to_string()
                .ends_with("`news.days` takes a whole number from 1 up"),
            "{count}"
        );
        assert!(!file.exists());
    }
}
