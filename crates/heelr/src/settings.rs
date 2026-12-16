//! Heelr's settings: what the engineer's `settings.json` and a repository's `heelr.json`
//! set, and which of them wins.
//!
//! A setting can be set in three places, and the first that sets it wins: a flag on the
//! command, the repository's `heelr.json`, and the engineer's `settings.json` in Heelr's
//! config folder. Not every setting takes all three. Each function here that gives a
//! setting's value names the places it reads.
//!
//! This module owns one platform difference: the config folder.

use std::env;
use std::ffi::OsString;
use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::str::FromStr;

use serde::Serialize;
use serde_json::{Map, Value as Json};

use crate::error::Error;
use crate::state::{Platform, try_write_whole};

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

/// What a setting holds: a count, or a switch that's on or off.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(untagged)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(rename = "SettingValue", untagged))]
pub enum Value {
    /// A whole number from 1 up.
    Count(u32),
    Switch(bool),
}

impl Value {
    const fn count(self) -> Option<u32> {
        match self {
            Self::Count(count) => Some(count),
            Self::Switch(_) => None,
        }
    }

    const fn switch(self) -> Option<bool> {
        match self {
            Self::Switch(on) => Some(on),
            Self::Count(_) => None,
        }
    }

    /// What a file holds for the value.
    fn to_json(self) -> Json {
        match self {
            Self::Count(count) => Json::from(count),
            Self::Switch(on) => Json::from(on),
        }
    }
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Count(count) => write!(f, "{count}"),
            Self::Switch(true) => f.write_str("on"),
            Self::Switch(false) => f.write_str("off"),
        }
    }
}

impl FromStr for Value {
    type Err = String;

    /// The value `heelr settings set` is given: a whole number from 1 up for a count, and
    /// `true`, `false`, `on`, or `off` for a switch.
    fn from_str(text: &str) -> Result<Self, Self::Err> {
        match text {
            "true" | "on" => Ok(Self::Switch(true)),
            "false" | "off" => Ok(Self::Switch(false)),
            _ => text
                .parse::<u32>()
                .ok()
                .filter(|count| *count >= 1)
                .map(Self::Count)
                .ok_or_else(|| {
                    "it takes a whole number from 1 up, or `true` or `false`".to_string()
                }),
        }
    }
}

/// What one file sets. A setting the file leaves out is `None`.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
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
}

/// A setting Heelr reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    NewsDays,
    ReviewRounds,
    ReviewCleanRounds,
    ReviewVerifiers,
    CleanAuto,
    ReflectOnDown,
}

impl Key {
    pub const ALL: [Self; 6] = [
        Self::NewsDays,
        Self::ReviewRounds,
        Self::ReviewCleanRounds,
        Self::ReviewVerifiers,
        Self::CleanAuto,
        Self::ReflectOnDown,
    ];

    /// Each setting's name, in the order of [`Self::ALL`].
    pub const NAMES: [&'static str; 6] = [
        "news.days",
        "review.rounds",
        "review.clean_rounds",
        "review.verifiers",
        "clean.auto",
        "reflect.on_down",
    ];

    /// The setting's name, such as `news.days`.
    pub const fn name(self) -> &'static str {
        match self {
            Self::NewsDays => "news.days",
            Self::ReviewRounds => "review.rounds",
            Self::ReviewCleanRounds => "review.clean_rounds",
            Self::ReviewVerifiers => "review.verifiers",
            Self::CleanAuto => "clean.auto",
            Self::ReflectOnDown => "reflect.on_down",
        }
    }

    /// The setting that `name` names.
    pub fn from_name(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|key| key.name() == name)
    }

    /// The object in the file that holds the setting, and the setting's key in it.
    const fn place(self) -> (&'static str, &'static str) {
        match self {
            Self::NewsDays => ("news", "days"),
            Self::ReviewRounds => ("review", "rounds"),
            Self::ReviewCleanRounds => ("review", "clean_rounds"),
            Self::ReviewVerifiers => ("review", "verifiers"),
            Self::CleanAuto => ("clean", "auto"),
            Self::ReflectOnDown => ("reflect", "on_down"),
        }
    }

    /// The value the setting has when nothing sets it.
    pub const fn default(self) -> Value {
        match self {
            Self::NewsDays => Value::Count(NEWS_DAYS),
            Self::ReviewRounds => Value::Count(REVIEW_ROUNDS),
            Self::ReviewCleanRounds => Value::Count(REVIEW_CLEAN_ROUNDS),
            Self::ReviewVerifiers => Value::Count(REVIEW_VERIFIERS),
            Self::CleanAuto => Value::Switch(CLEAN_AUTO),
            Self::ReflectOnDown => Value::Switch(REFLECT_ON_DOWN),
        }
    }

    /// What the setting takes, as an error says it.
    const fn takes(self) -> &'static str {
        match self.default() {
            Value::Count(_) => "a whole number from 1 up",
            Value::Switch(_) => "`true` or `false`",
        }
    }

    /// Whether `value` is one the setting takes: a count from 1 up for a count, and a
    /// switch for a switch.
    const fn accepts(self, value: Value) -> bool {
        match (self.default(), value) {
            (Value::Count(_), Value::Count(count)) => count >= 1,
            (Value::Switch(_), Value::Switch(_)) => true,
            _ => false,
        }
    }

    /// The value a file's `json` gives the setting. `None` when it isn't one the setting
    /// takes.
    fn read(self, json: &Json) -> Option<Value> {
        let value = match self.default() {
            Value::Count(_) => json
                .as_u64()
                .and_then(|count| u32::try_from(count).ok())
                .map(Value::Count),
            Value::Switch(_) => json.as_bool().map(Value::Switch),
        }?;
        self.accepts(value).then_some(value)
    }

    /// What a panel calls the setting.
    const fn label(self) -> &'static str {
        match self {
            Self::NewsDays => "Days of news",
            Self::ReviewRounds => "Review rounds",
            Self::ReviewCleanRounds => "Clean review rounds",
            Self::ReviewVerifiers => "Verifiers",
            Self::CleanAuto => "Clean up on its own",
            Self::ReflectOnDown => "Reflect at the end",
        }
    }

    /// What the setting decides, in one line.
    const fn about(self) -> &'static str {
        match self {
            Self::NewsDays => "How many days of news `heelr status` and the panel show",
            Self::ReviewRounds => {
                "How many rounds in a row hand findings back to a worker before a review stops. A repository's `heelr.json` wins over it"
            }
            Self::ReviewCleanRounds => {
                "How many rounds in a row with nothing to fix end a review as ready. A repository's `heelr.json` wins over it"
            }
            Self::ReviewVerifiers => {
                "How many verifiers vote on each finding of a round. More than half of them decide it. A repository's `heelr.json` wins over it"
            }
            Self::CleanAuto => {
                "Whether a space's watcher removes what `heelr clean --yes` removes, once it's older than the news `news.days` shows"
            }
            Self::ReflectOnDown => {
                "Whether `heelr down` starts an agent that reads what the space's agents learned and suggests changes, when there's something to read"
            }
        }
    }

    /// What `set` gives the setting.
    fn of(self, set: &Set) -> Option<Value> {
        match self {
            Self::NewsDays => set.news_days.map(Value::Count),
            Self::ReviewRounds => set.review_rounds.map(Value::Count),
            Self::ReviewCleanRounds => set.review_clean_rounds.map(Value::Count),
            Self::ReviewVerifiers => set.review_verifiers.map(Value::Count),
            Self::CleanAuto => set.clean_auto.map(Value::Switch),
            Self::ReflectOnDown => set.reflect_on_down.map(Value::Switch),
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
    pub label: &'static str,
    /// What it decides, in one line.
    pub about: &'static str,
    /// The value in effect: the file's, else the default.
    pub value: Value,
    pub default: Value,
    /// Whether the file sets it.
    pub set: bool,
}

impl Shown {
    /// The settings as a person reads them in a terminal.
    pub fn to_text(&self) -> String {
        let mut lines = vec![format!("your settings are in {}", self.file.display())];
        for setting in &self.settings {
            let from = if setting.set {
                format!("yours, and {} without it", setting.default)
            } else {
                "the default".to_string()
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

/// The engineer's settings in `file`, each with the value it has.
pub fn show(file: Option<&Path>) -> Result<Shown, Error> {
    let file = file.ok_or(Error::NoConfigFolder)?;
    let set = read(Some(file))?;
    let settings = Key::ALL
        .into_iter()
        .map(|key| Setting {
            key: key.name(),
            label: key.label(),
            about: key.about(),
            value: key.of(&set).unwrap_or_else(|| key.default()),
            default: key.default(),
            set: key.of(&set).is_some(),
        })
        .collect();
    Ok(Shown {
        schema: SCHEMA,
        file: file.to_path_buf(),
        settings,
    })
}

/// Sets `key` to `value` in the engineer's settings `file`, or removes it when `value` is
/// `None`, so the setting has its default again. Everything else in the file stays,
/// including a key this version doesn't know. A file Heelr can't read is left as it is.
pub fn change(file: Option<&Path>, key: Key, value: Option<Value>) -> Result<Shown, Error> {
    let file = file.ok_or(Error::NoConfigFolder)?;
    let refused = |reason: String| Error::Settings {
        path: file.to_path_buf(),
        reason,
    };
    let text = match fs::read_to_string(file) {
        Ok(text) => text,
        Err(source) if source.kind() == io::ErrorKind::NotFound => "{}".to_string(),
        Err(source) => return Err(refused(source.to_string())),
    };
    parse(&text, file)?;
    let mut whole: Json =
        serde_json::from_str(&text).map_err(|source| refused(source.to_string()))?;
    let (group, name) = key.place();
    let top = whole
        .as_object_mut()
        .ok_or_else(|| refused("it isn't a JSON object".to_string()))?;
    match value {
        Some(value) if !key.accepts(value) => {
            return Err(refused(format!("`{}` takes {}", key.name(), key.takes())));
        }
        Some(value) => {
            let held = top.entry(group).or_insert_with(|| Json::Object(Map::new()));
            // `"review": false` isn't an object, and the engineer's file has no use for it.
            if !held.is_object() {
                *held = Json::Object(Map::new());
            }
            if let Some(held) = held.as_object_mut() {
                held.insert(name.to_string(), value.to_json());
            }
        }
        None => {
            if let Some(held) = top.get_mut(group).and_then(Json::as_object_mut) {
                held.remove(name);
                if held.is_empty() {
                    top.remove(group);
                }
            }
        }
    }
    let mut text =
        serde_json::to_string_pretty(&whole).map_err(|source| refused(source.to_string()))?;
    text.push('\n');
    try_write_whole(file, &text).map_err(|source| refused(source.to_string()))?;
    show(Some(file))
}

/// The engineer's settings file: in the folder `HEELR_CONFIG` names, else in `heelr` under
/// the platform's own config folder. `var` reads an environment variable. A variable set
/// to nothing counts as unset. `None` when no variable names a folder, so nothing is set.
pub fn file(platform: Platform, var: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    let folder = |name: &str| {
        var(name)
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
    };
    if let Some(named) = folder(CONFIG_VARIABLE) {
        return Some(named.join(FILE));
    }
    let parent = match platform {
        Platform::Linux => {
            folder("XDG_CONFIG_HOME").or_else(|| folder("HOME").map(|home| home.join(".config")))
        }
        Platform::MacOs => {
            folder("HOME").map(|home| home.join("Library").join("Application Support"))
        }
        Platform::Windows => folder("APPDATA"),
    };
    parent.map(|parent| parent.join("heelr").join(FILE))
}

/// The engineer's settings file for this process.
pub fn file_from_env() -> Option<PathBuf> {
    file(Platform::current(), |name| env::var_os(name))
}

/// What the settings file at `path` sets. A file that isn't there sets nothing, and so
/// does no path.
pub fn read(path: Option<&Path>) -> Result<Set, Error> {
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

/// What the text of a `settings.json` or a `heelr.json` sets. `path` names the file in an
/// error. A key this version doesn't know is ignored, so a later version can add one. A
/// setting it does know is refused unless its value is one it takes: a whole number from 1
/// up, or `true` or `false` for a switch.
pub fn parse(text: &str, path: &Path) -> Result<Set, Error> {
    let refused = |reason: String| Error::Settings {
        path: path.to_path_buf(),
        reason,
    };
    let file: Json = serde_json::from_str(text).map_err(|source| refused(source.to_string()))?;
    if !file.is_object() {
        return Err(refused("it isn't a JSON object".to_string()));
    }
    let held = |key: Key| {
        let (group, name) = key.place();
        match file.get(group).and_then(|group| group.get(name)) {
            None => Ok(None),
            Some(json) => key.read(json).map(Some).ok_or_else(|| {
                refused(format!(
                    "`{}` is {json}, and it takes {}",
                    key.name(),
                    key.takes()
                ))
            }),
        }
    };
    Ok(Set {
        news_days: held(Key::NewsDays)?.and_then(Value::count),
        review_rounds: held(Key::ReviewRounds)?.and_then(Value::count),
        review_clean_rounds: held(Key::ReviewCleanRounds)?.and_then(Value::count),
        review_verifiers: held(Key::ReviewVerifiers)?.and_then(Value::count),
        clean_auto: held(Key::CleanAuto)?.and_then(Value::switch),
        reflect_on_down: held(Key::ReflectOnDown)?.and_then(Value::switch),
    })
}

/// How many days of news `heelr status` shows: what the command's `flag` says, else the
/// engineer's `news.days`, else [`NEWS_DAYS`]. No `heelr.json` sets it, because a space
/// can hold several repositories, and the news is the engineer's view of all of them.
pub fn news_days(flag: Option<u32>, engineer: &Set) -> u32 {
    flag.or(engineer.news_days).unwrap_or(NEWS_DAYS)
}

/// How many rounds in a row hand findings back to a worker before a review stops: the
/// `review.rounds` of the `project`, else the engineer's, else [`REVIEW_ROUNDS`]. No flag
/// sets it, because the watcher and `heelr review more` both count a review's rounds, and
/// a flag on one command would have the two disagree.
pub fn review_rounds(project: &Set, engineer: &Set) -> u32 {
    project
        .review_rounds
        .or(engineer.review_rounds)
        .unwrap_or(REVIEW_ROUNDS)
}

/// How many rounds in a row with nothing to fix end a review as ready: the
/// `review.clean_rounds` of the `project`, else the engineer's, else
/// [`REVIEW_CLEAN_ROUNDS`]. No flag sets it, as none sets `review.rounds`.
pub fn review_clean_rounds(project: &Set, engineer: &Set) -> u32 {
    project
        .review_clean_rounds
        .or(engineer.review_clean_rounds)
        .unwrap_or(REVIEW_CLEAN_ROUNDS)
}

/// How many verifiers vote on each finding of a round: the `review.verifiers` of the
/// `project`, else the engineer's, else [`REVIEW_VERIFIERS`]. No flag sets it, because the
/// watcher and `heelr review verify` both start a round's verifiers, and a flag on one
/// command would have the two disagree.
pub fn review_verifiers(project: &Set, engineer: &Set) -> u32 {
    project
        .review_verifiers
        .or(engineer.review_verifiers)
        .unwrap_or(REVIEW_VERIFIERS)
}

/// Whether a space's watcher cleans up on its own: the engineer's `clean.auto`, else
/// [`CLEAN_AUTO`]. No `heelr.json` sets it, because a space's state is the engineer's and
/// a repository can't have it removed. No flag does, because the watcher takes none.
pub fn clean_auto(engineer: &Set) -> bool {
    engineer.clean_auto.unwrap_or(CLEAN_AUTO)
}

/// Whether `heelr down` starts a reflection when there's something to read: the engineer's
/// `reflect.on_down`, else [`REFLECT_ON_DOWN`]. No `heelr.json` sets it, because a
/// reflection is an agent session the engineer pays for, on a space that can hold several
/// repositories. `heelr down --reflect` asks for one whatever it says.
pub fn reflect_on_down(engineer: &Set) -> bool {
    engineer.reflect_on_down.unwrap_or(REFLECT_ON_DOWN)
}

#[cfg(test)]
mod tests {
    use super::*;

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
        let text = r#"{"news": {"days": 14, "later": true}, "review": {"rounds": 5, "clean_rounds": 2, "verifiers": 3}, "clean": {"auto": true}, "reflect": {"on_down": false}, "other": 1}"#;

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
            }
        );
    }

    #[test]
    fn parse_sets_nothing_for_a_file_that_turns_reviews_off() {
        let set = parse(r#"{"review": false}"#, Path::new("heelr.json")).unwrap();

        assert_eq!(set, Set::default());
    }

    #[test]
    fn parse_refuses_a_setting_that_is_not_a_whole_number_from_1_up() {
        for value in ["0", "-1", "1.5", "\"3\"", "null", "4294967296"] {
            let text = format!(r#"{{"review": {{"rounds": {value}}}}}"#);

            let error = parse(&text, Path::new("heelr.json")).unwrap_err();

            assert_eq!(
                error.to_string(),
                format!(
                    "couldn't read the settings in heelr.json: `review.rounds` is {value}, and it takes a whole number from 1 up"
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
    fn value_from_str_reads_a_count_or_a_switch_and_nothing_else() {
        let read: Vec<_> = ["14", "true", "on", "false", "off"]
            .iter()
            .map(|text| text.parse::<Value>())
            .collect();
        let refused: Vec<_> = ["0", "-1", "1.5", "yes", ""]
            .iter()
            .filter(|text| text.parse::<Value>().is_ok())
            .collect();

        assert_eq!(
            read,
            [
                Ok(Value::Count(14)),
                Ok(Value::Switch(true)),
                Ok(Value::Switch(true)),
                Ok(Value::Switch(false)),
                Ok(Value::Switch(false)),
            ]
        );
        assert_eq!(refused, Vec::<&&str>::new());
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
        assert!(
            matches!(&error, Error::Settings { path: named, .. } if *named == path),
            "{error}"
        );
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
                    label: "Days of news",
                    about: "How many days of news `heelr status` and the panel show",
                    value: Value::Count(days.0),
                    default: Value::Count(7),
                    set: days.1,
                },
                Setting {
                    key: "review.rounds",
                    label: "Review rounds",
                    about: "How many rounds in a row hand findings back to a worker before a review stops. A repository's `heelr.json` wins over it",
                    value: Value::Count(rounds.0),
                    default: Value::Count(3),
                    set: rounds.1,
                },
                Setting {
                    key: "review.clean_rounds",
                    label: "Clean review rounds",
                    about: "How many rounds in a row with nothing to fix end a review as ready. A repository's `heelr.json` wins over it",
                    value: Value::Count(1),
                    default: Value::Count(1),
                    set: false,
                },
                Setting {
                    key: "review.verifiers",
                    label: "Verifiers",
                    about: "How many verifiers vote on each finding of a round. More than half of them decide it. A repository's `heelr.json` wins over it",
                    value: Value::Count(1),
                    default: Value::Count(1),
                    set: false,
                },
                Setting {
                    key: "clean.auto",
                    label: "Clean up on its own",
                    about: "Whether a space's watcher removes what `heelr clean --yes` removes, once it's older than the news `news.days` shows",
                    value: Value::Switch(auto.0),
                    default: Value::Switch(false),
                    set: auto.1,
                },
                Setting {
                    key: "reflect.on_down",
                    label: "Reflect at the end",
                    about: "Whether `heelr down` starts an agent that reads what the space's agents learned and suggests changes, when there's something to read",
                    value: Value::Switch(true),
                    default: Value::Switch(true),
                    set: false,
                },
            ],
        }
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
                Some(Key::ReflectOnDown)
            ]
        );
        assert_eq!(Key::from_name("news"), None);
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
    fn show_refuses_when_no_variable_names_a_config_folder() {
        let result = show(None);

        assert!(matches!(result, Err(Error::NoConfigFolder)), "{result:?}");
    }

    #[test]
    fn to_text_lists_each_setting_with_where_its_value_is_from() {
        let all = shown(Path::new("settings.json"), (14, true), (3, false));

        let text = all.to_text();

        assert_eq!(
            text,
            "your settings are in settings.json\n\
             news.days           14   yours, and 7 without it: How many days of news `heelr status` and the panel show\n\
             review.rounds       3    the default: How many rounds in a row hand findings back to a worker before a review stops. A repository's `heelr.json` wins over it\n\
             review.clean_rounds 1    the default: How many rounds in a row with nothing to fix end a review as ready. A repository's `heelr.json` wins over it\n\
             review.verifiers    1    the default: How many verifiers vote on each finding of a round. More than half of them decide it. A repository's `heelr.json` wins over it\n\
             clean.auto          off  the default: Whether a space's watcher removes what `heelr clean --yes` removes, once it's older than the news `news.days` shows\n\
             reflect.on_down     on   the default: Whether `heelr down` starts an agent that reads what the space's agents learned and suggests changes, when there's something to read"
        );
    }

    #[test]
    fn change_writes_a_setting_to_a_file_and_a_folder_that_were_not_there() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("heelr").join("settings.json");

        let all = change(Some(&file), Key::NewsDays, Some(Value::Count(14))).unwrap();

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

        change(Some(&file), Key::ReviewRounds, Some(Value::Count(4))).unwrap();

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

        change(Some(&file), Key::NewsDays, None).unwrap();
        let all = change(Some(&file), Key::ReviewRounds, None).unwrap();

        let kept: Json = serde_json::from_str(&fs::read_to_string(&file).unwrap()).unwrap();
        assert_eq!(all, shown(&file, (7, false), (3, false)));
        assert_eq!(kept, serde_json::json!({"review": {"fix": "engineer"}}));
    }

    #[test]
    fn change_leaves_a_file_it_cannot_read_as_it_is() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("settings.json");
        fs::write(&file, "{ half").unwrap();

        let result = change(Some(&file), Key::NewsDays, Some(Value::Count(2)));

        assert!(matches!(result, Err(Error::Settings { .. })), "{result:?}");
        assert_eq!(fs::read_to_string(&file).unwrap(), "{ half");
    }

    #[test]
    fn change_refuses_zero_and_writes_nothing() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("settings.json");

        let error = change(Some(&file), Key::ReviewRounds, Some(Value::Count(0))).unwrap_err();

        assert!(
            error
                .to_string()
                .ends_with("`review.rounds` takes a whole number from 1 up"),
            "{error}"
        );
        assert!(!file.exists());
    }

    #[test]
    fn change_writes_a_switch_as_true_or_false_and_says_it_is_on() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("settings.json");

        let on = change(Some(&file), Key::CleanAuto, Some(Value::Switch(true))).unwrap();
        let written = fs::read_to_string(&file).unwrap();
        let off = change(Some(&file), Key::CleanAuto, Some(Value::Switch(false))).unwrap();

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

        let switch = change(Some(&file), Key::CleanAuto, Some(Value::Count(1))).unwrap_err();
        let count = change(Some(&file), Key::NewsDays, Some(Value::Switch(true))).unwrap_err();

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

    #[test]
    fn review_verifiers_takes_the_projects_then_the_engineers_then_one() {
        let project = Set {
            review_verifiers: Some(3),
            ..Set::default()
        };
        let engineer = Set {
            review_verifiers: Some(5),
            ..Set::default()
        };

        assert_eq!(review_verifiers(&project, &engineer), 3);
        assert_eq!(review_verifiers(&Set::default(), &engineer), 5);
        assert_eq!(review_verifiers(&Set::default(), &Set::default()), 1);
    }

    #[test]
    fn review_clean_rounds_takes_the_projects_then_the_engineers_then_one() {
        let project = Set {
            review_clean_rounds: Some(2),
            ..Set::default()
        };
        let engineer = Set {
            review_clean_rounds: Some(3),
            ..Set::default()
        };

        assert_eq!(review_clean_rounds(&project, &engineer), 2);
        assert_eq!(review_clean_rounds(&Set::default(), &engineer), 3);
        assert_eq!(review_clean_rounds(&Set::default(), &Set::default()), 1);
    }

    #[test]
    fn clean_auto_is_the_engineers_and_off_without_it() {
        let engineer = Set {
            clean_auto: Some(true),
            ..Set::default()
        };

        assert!(clean_auto(&engineer));
        assert!(!clean_auto(&Set::default()));
    }

    #[test]
    fn reflect_on_down_is_the_engineers_and_on_without_it() {
        let engineer = Set {
            reflect_on_down: Some(false),
            ..Set::default()
        };

        assert!(!reflect_on_down(&engineer));
        assert!(reflect_on_down(&Set::default()));
    }

    #[test]
    fn news_days_takes_the_flag_then_the_engineers_then_seven() {
        let engineer = Set {
            news_days: Some(14),
            ..Set::default()
        };

        assert_eq!(news_days(Some(30), &engineer), 30);
        assert_eq!(news_days(None, &engineer), 14);
        assert_eq!(news_days(None, &Set::default()), 7);
    }

    #[test]
    fn review_rounds_takes_the_projects_then_the_engineers_then_three() {
        let project = Set {
            review_rounds: Some(2),
            ..Set::default()
        };
        let engineer = Set {
            review_rounds: Some(5),
            ..Set::default()
        };

        assert_eq!(review_rounds(&project, &engineer), 2);
        assert_eq!(review_rounds(&Set::default(), &engineer), 5);
        assert_eq!(review_rounds(&Set::default(), &Set::default()), 3);
    }
}
