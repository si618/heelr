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

/// herdr-core's settings, with each key's type as `Config` in its `config.rs` has it at
/// `74d904e`. The core uses its default for every key when one has the wrong type, so each
/// is here though Heelr reads only `draft_wait`. A key the core doesn't know is ignored, by
/// both.
#[derive(Deserialize)]
#[expect(dead_code, reason = "read for their types alone")]
struct CoreConfig {
    shell: Option<Vec<String>>,
    detach_key: Option<String>,
    wait_timeout: Option<f64>,
    notes: Option<bool>,
    notes_quiet: Option<f64>,
    draft_wait: Option<f64>,
    headless: Option<String>,
    history_mb: Option<f64>,
    restore_screen: Option<bool>,
    socket: Option<String>,
    machine_timeout: Option<f64>,
    cloud_url: Option<String>,
}

/// `seconds` as the core reads the setting `name`: a negative value is zero, and one that
/// isn't finite or doesn't fit in a duration is refused.
fn seconds(name: &str, seconds: f64) -> Result<Duration, String> {
    if !seconds.is_finite() {
        return Err(format!("{name} is {seconds}, which isn't a time"));
    }
    Duration::try_from_secs_f64(seconds.max(0.0)).map_err(|error| format!("{name}: {error:#}"))
}

/// The `draft_wait` that the settings file `config` gives herdr-core. A file that isn't
/// there, or doesn't set it, gives the default. The error says why the core can't read the
/// file, whichever key is at fault, and it then uses its defaults.
///
/// # Errors
///
/// Returns a message when the file can't be read or isn't valid TOML, or when `draft_wait` or
/// `notes_quiet` isn't a time the core takes.
pub fn draft_wait(config: &Path) -> Result<Duration, String> {
    let text = match fs::read_to_string(config) {
        Ok(text) => text,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(DRAFT_WAIT_DEFAULT),
        Err(error) => return Err(format!("{error:#}")),
    };
    let parsed: CoreConfig = toml::from_str(&text).map_err(|error| error.message().to_string())?;
    if let Some(quiet) = parsed.notes_quiet {
        seconds("notes_quiet", quiet)?;
    }
    parsed
        .draft_wait
        .map_or(Ok(DRAFT_WAIT_DEFAULT), |wait| seconds("draft_wait", wait))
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

    #[test]
    fn draft_wait_refuses_a_file_with_any_key_the_core_refuses() {
        for other in [
            "shell = \"nu\"",
            "detach_key = 1",
            "wait_timeout = \"180\"",
            "notes = \"off\"",
            "notes_quiet = \"3\"",
            "notes_quiet = inf",
            "headless = 200",
            "history_mb = \"5\"",
            "restore_screen = 1",
            "socket = 1",
            "machine_timeout = \"30\"",
            "cloud_url = 1",
        ] {
            let text = format!("draft_wait = 1800\n{other}\n");
            assert!(read(&text).is_err(), "{other}");
        }
    }

    #[test]
    fn draft_wait_reads_a_file_that_sets_every_key_the_core_knows() {
        let every = "shell = [\"nu\"]\ndetach_key = \"ctrl+]\"\nwait_timeout = 180\nnotes = true\n\
                     notes_quiet = -1\ndraft_wait = 1800\nheadless = \"200x120\"\nhistory_mb = 5\n\
                     restore_screen = false\nsocket = \"/run/hc.sock\"\nmachine_timeout = 30\n\
                     cloud_url = \"https://cloud.herdr.dev\"\na_key_the_core_ignores = 1\n";

        assert_eq!(read(every), Ok(Duration::from_secs(1800)));
    }
}
