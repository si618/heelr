//! How long herdr-core holds a send while a person has an unfinished draft in the
//! terminal, which its `config.toml` sets. Heelr reads the setting and never writes it.

use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::Deserialize;

use crate::state::Platform;

/// What herdr-core uses when its `config.toml` doesn't set `draft_wait`, or can't be read:
/// `default_draft_timeout` in its `input.rs`, read at `74d904e`.
pub const DRAFT_WAIT_DEFAULT: Duration = Duration::from_secs(60);

/// The shortest `draft_wait` that `heelr doctor` passes: half an hour. Once `draft_wait` has
/// passed since the engineer's last key, `hc` types a send into their draft and submits it.
pub const DRAFT_WAIT_ADVISED: Duration = Duration::from_secs(30 * 60);

/// The folder herdr-core reads its settings and templates from: `herdr-core` under
/// `XDG_CONFIG_HOME` on every platform, else under `.config` in the home folder, or
/// `APPDATA` on Windows. `var` reads an environment variable. A variable set to nothing
/// counts as unset.
pub fn core_folder(platform: Platform, var: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    let folder = |name: &str| {
        var(name)
            .filter(|value| !value.is_empty())
            .map(PathBuf::from)
    };
    let config = folder("XDG_CONFIG_HOME").or_else(|| match platform {
        Platform::Windows => folder("APPDATA"),
        Platform::Linux | Platform::MacOs => folder("HOME").map(|home| home.join(".config")),
    })?;
    Some(config.join("herdr-core"))
}

/// herdr-core's settings file for this process.
pub fn core_config_from_env() -> Option<PathBuf> {
    core_folder(Platform::current(), |name| std::env::var_os(name))
        .map(|folder| folder.join("config.toml"))
}

/// The `draft_wait` that the settings file `config` gives herdr-core. A file that isn't
/// there, or doesn't set it, gives the default. A negative value is zero, as the core takes
/// it. The error says why the file can't be read, and the core then uses its defaults.
pub fn draft_wait(config: &Path) -> Result<Duration, String> {
    #[derive(Deserialize)]
    struct Config {
        draft_wait: Option<f64>,
    }
    let text = match fs::read_to_string(config) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(DRAFT_WAIT_DEFAULT),
        Err(error) => return Err(error.to_string()),
    };
    let parsed: Config = toml::from_str(&text).map_err(|error| error.message().to_string())?;
    let Some(seconds) = parsed.draft_wait else {
        return Ok(DRAFT_WAIT_DEFAULT);
    };
    if !seconds.is_finite() {
        return Err(format!("draft_wait is {seconds}, which isn't a time"));
    }
    Duration::try_from_secs_f64(seconds.max(0.0)).map_err(|error| format!("draft_wait: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What `draft_wait` reads from a settings file that holds `text`.
    fn read(text: &str) -> Result<Duration, String> {
        let folder = tempfile::tempdir().unwrap();
        let config = folder.path().join("config.toml");
        fs::write(&config, text).unwrap();
        draft_wait(&config)
    }

    #[test]
    fn draft_wait_reads_whole_and_part_seconds() {
        let whole = read("shell = [\"nu\"]\ndraft_wait = 1800 # half an hour\n");
        let part = read("draft_wait = 2.5\n");

        assert_eq!(whole, Ok(Duration::from_secs(1800)));
        assert_eq!(part, Ok(Duration::from_millis(2500)));
    }

    #[test]
    fn draft_wait_takes_a_negative_value_as_zero() {
        assert_eq!(read("draft_wait = -1\n"), Ok(Duration::ZERO));
    }

    #[test]
    fn draft_wait_is_the_cores_default_when_nothing_sets_it() {
        let folder = tempfile::tempdir().unwrap();

        let no_file = draft_wait(&folder.path().join("config.toml"));
        let no_setting = read("notes = false\n");

        assert_eq!(no_file, Ok(Duration::from_secs(60)));
        assert_eq!(no_setting, Ok(Duration::from_secs(60)));
    }

    #[test]
    fn draft_wait_refuses_what_the_core_refuses() {
        for text in [
            "draft_wait = inf",
            "draft_wait = nan",
            "draft_wait = 1e100",
            "draft_wait = \"60\"",
            "draft_wait =",
        ] {
            assert!(read(text).is_err(), "{text}");
        }
    }
}
