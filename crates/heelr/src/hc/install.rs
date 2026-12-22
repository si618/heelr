//! What `heelr doctor` asks of an install: the versions, the machines, and where each program is.

use serde::{Deserialize, Serialize};

#[cfg(doc)]
use crate::error::Error;

/// The `hc` versions Heelr's tests ran against. `heelr doctor` warns about any other.
pub const TESTED_VERSIONS: &[&str] = &["0.1.21", "0.1.22", "0.1.23"];

/// What `heelr doctor` asks about the `hc` install itself. Tests replace it with a fake.
pub trait Install {
    /// The `hc` program Heelr runs, and how Heelr chose it.
    fn location(&self) -> Location;
    /// The version `hc --version` prints, such as `0.1.21`.
    ///
    /// # Errors
    ///
    /// Returns [`Error::HcNotStarted`] or [`Error::HcFailed`] when `hc` doesn't start or fails, and
    /// [`Error::HcVersion`] when it prints no version.
    fn version(&self) -> anyhow::Result<String>;
    /// The running core, as `hc server status --json` describes it.
    ///
    /// # Errors
    ///
    /// Returns [`Error::HcNotStarted`] or [`Error::HcFailed`] when `hc` doesn't start or fails, and
    /// [`Error::HcOutput`] when its JSON can't be read.
    fn core(&self) -> anyhow::Result<Core>;
    /// The other machines `hc` knows, as `hc machine ls --json` lists them.
    ///
    /// # Errors
    ///
    /// Returns [`Error::HcNotStarted`] or [`Error::HcFailed`] when `hc` doesn't start or fails, and
    /// [`Error::HcOutput`] when its JSON can't be read.
    fn machines(&self) -> anyhow::Result<Vec<Machine>>;
    /// What `hc --version` prints when the core on this machine starts `hc` by name. A
    /// `heelr` that a mod starts finds `hc` the same way when none is beside it.
    ///
    /// # Errors
    ///
    /// Returns [`Error::HcNotStarted`] or [`Error::HcFailed`] when `hc` doesn't start, fails, or
    /// gives no answer in time.
    fn hc_from_core(&self) -> anyhow::Result<String>;
    /// Whether a terminal's `heelr start` finds the agent `program`: it's in the folder of
    /// `heelr` or of `hc`, which each installed template puts first on `PATH`, or the core on
    /// this machine starts `<program> --version` by name.
    ///
    /// # Errors
    ///
    /// Returns [`Error::HcNotStarted`] or [`Error::HcFailed`] when `program` is in neither folder,
    /// and `hc` doesn't start, the core can't start `program`, or no answer comes in time.
    fn finds_agent(&self, program: &str) -> anyhow::Result<()>;
    /// What `heelr --version` prints on `machine`, started through `hc` as a mod starts it.
    ///
    /// # Errors
    ///
    /// Returns [`Error::HcNotStarted`] or [`Error::HcFailed`] when `hc` doesn't start, `heelr`
    /// fails on `machine`, or no answer comes in time.
    fn heelr_on(&self, machine: &str) -> anyhow::Result<String>;
    /// The text of the mod `name`'s `logic.js` in the Herdr app home on `machine`, or on
    /// this machine for `None`. `None` when the mod isn't installed there.
    fn mod_logic(&self, name: &str, machine: Option<&str>) -> Option<String>;
    /// The text of a file in the Herdr app home on `machine`, or on this machine for
    /// `None`. `path` starts at the app home and uses forward slashes, as
    /// `layouts/main.json` does. `None` when the file isn't there.
    fn app_file(&self, path: &str, machine: Option<&str>) -> Option<String>;
}

/// The Herdr app home, from a machine's home folder. `hc file read` and a path on Windows
/// both take the forward slashes.
pub const APP_HOME: &str = ".config/herdr-app";

/// Where the logic of the mod `name` is, from a machine's home folder. `hc file read` and
/// a path on Windows both take the forward slashes.
pub fn mod_logic_path(name: &str) -> String {
    format!("{APP_HOME}/mods/{name}/logic.js")
}

/// Another machine as `hc machine ls --json` describes it. It prints more fields than these.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Machine {
    pub name: String,
    /// `connected` when `hc` reaches it.
    #[serde(default)]
    pub state: Option<String>,
    /// The version of `hc` there, when `hc` has reached it.
    #[serde(default)]
    pub version: Option<String>,
}

impl Machine {
    pub fn is_connected(&self) -> bool {
        self.state.as_deref() == Some("connected")
    }
}

/// Reads the output of `hc machine ls --json`.
///
/// # Errors
///
/// Returns the `serde_json` error when `json` isn't a listing of machines.
pub fn parse_machines(json: &str) -> Result<Vec<Machine>, serde_json::Error> {
    #[derive(Deserialize)]
    struct Listing {
        #[serde(default)]
        machines: Vec<Machine>,
    }
    serde_json::from_str::<Listing>(json).map(|listing| listing.machines)
}

/// The `hc` program Heelr runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Location {
    pub program: String,
    pub found: Found,
    /// Whether this `heelr` is the one at `.local/bin/heelr` under the home folder, which a
    /// mod tries when the core's `PATH` doesn't hold `heelr`.
    pub heelr_in_local_bin: bool,
    /// The folder this `heelr` runs from, as `std::env::current_exe` gives it. Linux resolves
    /// a link to it, and macOS might not. `heelr` looks for `hc` there first. `None` when
    /// the system doesn't say.
    pub heelr_folder: Option<String>,
}

/// How Heelr chose the `hc` program it runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Found {
    /// `HEELR_HC` names it.
    Named,
    /// It's in the folder `heelr` is in.
    Beside,
    /// It's in a folder on `PATH`, or nowhere, and then it doesn't start.
    Path,
}

/// The core as `hc server status --json` describes it. It prints more fields than these.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Core {
    pub version: String,
    pub pid: u32,
    /// How long the core has run. `hc` starts a stopped core to answer, so a few
    /// milliseconds here means the core wasn't running when Heelr asked.
    #[serde(default)]
    pub uptime_ms: Option<u64>,
}

/// Reads the output of `hc --version`, which is `hc 0.1.21`.
pub fn parse_version(output: &str) -> Option<String> {
    let version = output.trim().strip_prefix("hc ")?.trim();
    let numeric = version.starts_with(|first: char| first.is_ascii_digit());
    numeric.then(|| version.to_string())
}

/// Reads the output of `hc server status --json`.
///
/// # Errors
///
/// Returns the `serde_json` error when `json` isn't a core's status with a version and a pid.
pub fn parse_core(json: &str) -> Result<Core, serde_json::Error> {
    serde_json::from_str(json)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_version_reads_the_number_after_the_program_name() {
        assert_eq!(parse_version("hc 0.1.21\n").as_deref(), Some("0.1.21"));
    }

    #[test]
    fn parse_version_rejects_output_without_a_version() {
        assert_eq!(parse_version("0.1.21"), None);
        assert_eq!(parse_version("hc - run programs"), None);
        assert_eq!(parse_version(""), None);
    }

    #[test]
    fn parse_core_reads_the_version_and_pid_and_ignores_unknown_fields() {
        let json = r#"{"core":{"id":"bc1d","name":"box"},"finished":7,"holder":null,
            "live":26,"pid":660341,"uptime_ms":6705597,"version":"0.1.21"}"#;

        let core = parse_core(json).unwrap();

        assert_eq!(
            core,
            Core {
                version: "0.1.21".to_string(),
                pid: 660_341,
                uptime_ms: Some(6_705_597),
            }
        );
    }

    #[test]
    fn parse_machines_reads_each_machines_name_state_and_version() {
        let json = r#"{"machines":[
            {"host":"box","id":"2df1","name":"windows","state":"connected","version":"0.1.21","via":true},
            {"name":"vps","state":"needs_login"}]}"#;

        let machines = parse_machines(json).unwrap();

        assert_eq!(
            machines,
            [
                Machine {
                    name: "windows".to_string(),
                    state: Some("connected".to_string()),
                    version: Some("0.1.21".to_string()),
                },
                Machine {
                    name: "vps".to_string(),
                    state: Some("needs_login".to_string()),
                    version: None,
                },
            ]
        );
        assert!(machines[0].is_connected());
        assert!(!machines[1].is_connected());
    }

    #[test]
    fn parse_machines_takes_a_listing_without_machines_as_none() {
        assert_eq!(parse_machines("{}").unwrap(), []);
    }

    #[test]
    fn parse_core_accepts_a_core_that_gives_no_uptime() {
        let core = parse_core(r#"{"pid":7,"version":"0.1.21"}"#).unwrap();

        assert_eq!(core.uptime_ms, None);
    }
}
