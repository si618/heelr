//! What the integration tests share: a real `hc` core of its own for each test, with
//! `heelr-fake-agent` in place of each coding agent, so no test needs a model. A test
//! never sees the engineer's terminals.

use std::env;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU32, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use tempfile::TempDir;

/// The built `heelr`.
pub const HEELR: &str = env!("CARGO_BIN_EXE_heelr");

/// The space every test works in. A space is a label to `hc`, so it needs no app.
pub const SPACE: &str = "sp1";

/// The space a demo with real agents runs in, which is the demo's own.
pub const DEMO_SPACE: &str = "heelr-demo";

/// The space a demo with fake agents runs in, which is the demo's own.
pub const FAKE_DEMO_SPACE: &str = "heelr-demo-fake";

/// How long a test waits for the herd to reach a state. The fake demo takes about 40
/// seconds, and a machine that runs other tests at once is slower.
pub const PATIENCE: Duration = Duration::from_secs(120);

/// The template that starts a fake agent, as the repository ships it.
pub const FAKE_TEMPLATE: &str = include_str!("../../../../templates/heelr-fake-worker.md");

/// A core of its own, with the folders it and `heelr` keep their state in.
pub struct Herd {
    pub home: TempDir,
    session: String,
    path: OsString,
}

impl Herd {
    /// Starts a core that finds `heelr` and `heelr-fake-agent` first on its `PATH`, and
    /// starts a fake agent for every template Heelr uses.
    pub fn start() -> Self {
        Self::start_with(&[])
    }

    /// Starts a core as [`Herd::start`] does, with `core_env` added to the core's own
    /// environment, such as `HC_HEARTBEAT_MS`.
    pub fn start_with(core_env: &[(&str, &str)]) -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let heelr = Path::new(HEELR);
        let bin = heelr.parent().unwrap();
        assert!(
            bin.join("heelr-fake-agent").is_file(),
            "heelr-fake-agent isn't beside {}: run `just test`, which builds the workspace",
            heelr.display()
        );
        let mut folders = vec![bin.to_path_buf()];
        folders.extend(env::split_paths(&env::var_os("PATH").unwrap()));
        let herd = Self {
            home: TempDir::new().unwrap(),
            session: format!(
                "heelr-test-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ),
            path: env::join_paths(folders).unwrap(),
        };
        let templates = herd.home.path().join("config/herdr-core/templates");
        fs::create_dir_all(&templates).unwrap();
        for name in [
            "heelr-drover",
            "heelr-worker",
            "heelr-reviewer",
            "heelr-verifier",
            "heelr-reflector",
            "heelr-fake-drover",
            "heelr-fake-worker",
            "heelr-fake-reviewer",
            "heelr-fake-verifier",
            "heelr-fake-reflector",
        ] {
            fs::write(templates.join(format!("{name}.md")), FAKE_TEMPLATE).unwrap();
        }
        // `hc server start` gives the core this environment, with the build's folder first on
        // `PATH`. Since `hc` 0.1.23 a core that another command starts takes the login
        // shell's `PATH` first, so its terminals would run the installed `heelr`.
        let started = herd
            .command("hc")
            .envs(core_env.iter().copied())
            .args(["server", "start"])
            .output()
            .unwrap();
        assert!(started.status.success(), "hc server start: {started:?}");
        herd
    }

    /// `program`, with the environment that points it at this core and this state.
    pub fn command(&self, program: &str) -> Command {
        let mut command = Command::new(program);
        // A test that runs in an `hc` terminal would otherwise act as that terminal, and
        // one that runs under a git hook would have git work on the hook's repository.
        for (name, _) in env::vars_os() {
            let name_text = name.to_string_lossy();
            if name_text.starts_with("HC_") || name_text.starts_with("GIT_") {
                command.env_remove(name);
            }
        }
        command
            .env_remove("HEELR_HC")
            .env("HC_SESSION", &self.session)
            .env("XDG_CONFIG_HOME", self.home.path().join("config"))
            .env("XDG_STATE_HOME", self.home.path().join("state"))
            .env("HEELR_STATE", self.state())
            .env("HEELR_CONFIG", self.config())
            .env("PATH", &self.path)
            // The demo commits under the engineer's own name, and a CI runner has none.
            .env("GIT_AUTHOR_NAME", "Test")
            .env("GIT_AUTHOR_EMAIL", "test@localhost")
            .env("GIT_COMMITTER_NAME", "Test")
            .env("GIT_COMMITTER_EMAIL", "test@localhost")
            .current_dir(self.home.path());
        command
    }

    /// The folder `heelr` keeps its state in.
    pub fn state(&self) -> PathBuf {
        self.home.path().join("heelr")
    }

    /// The folder `heelr` reads the engineer's settings from. No test's `heelr` reads the
    /// settings of the person who runs the tests.
    pub fn config(&self) -> PathBuf {
        self.home.path().join("heelr-config")
    }

    pub fn output(&self, program: &str, args: &[&str]) -> Output {
        self.command(program).args(args).output().unwrap()
    }

    /// What `program` prints, once it has succeeded.
    pub fn printed(&self, program: &str, args: &[&str]) -> String {
        let output = self.output(program, args);
        assert!(output.status.success(), "{program} {args:?}: {output:?}");
        String::from_utf8(output.stdout).unwrap()
    }

    pub fn hc(&self, args: &[&str]) -> String {
        self.printed("hc", args)
    }

    pub fn heelr(&self, args: &[&str]) -> String {
        self.printed(HEELR, args)
    }

    /// What `heelr <args> --space sp1 --json` prints.
    pub fn json(&self, args: &[&str]) -> Value {
        self.json_in(SPACE, args)
    }

    /// What `heelr <args> --space <space> --json` prints.
    pub fn json_in(&self, space: &str, args: &[&str]) -> Value {
        let args: Vec<&str> = args
            .iter()
            .chain(&["--space", space, "--json"])
            .copied()
            .collect();
        serde_json::from_str(&self.heelr(&args)).unwrap()
    }

    pub fn status(&self) -> Value {
        self.json(&["status"])
    }

    /// Waits until `reached` says the status of space `sp1` is the one `what` describes.
    pub fn wait_for(&self, what: &str, reached: impl Fn(&Value) -> bool) -> Value {
        self.wait_for_in(SPACE, what, reached)
    }

    /// Waits until `reached` says the status of `space` is the one `what` describes.
    pub fn wait_for_in(&self, space: &str, what: &str, reached: impl Fn(&Value) -> bool) -> Value {
        self.wait_for_json(space, &["status"], what, reached)
    }

    /// Waits until `reached` says what `heelr <args>` prints for `space` is what `what`
    /// describes.
    pub fn wait_for_json(
        &self,
        space: &str,
        args: &[&str],
        what: &str,
        reached: impl Fn(&Value) -> bool,
    ) -> Value {
        self.wait_for_printed(what, || self.json_in(space, args), reached)
    }

    /// Waits until `reached` says what `print` gives is what `what` describes.
    pub fn wait_for_printed(
        &self,
        what: &str,
        print: impl Fn() -> Value,
        reached: impl Fn(&Value) -> bool,
    ) -> Value {
        let start = Instant::now();
        loop {
            let printed = print();
            if reached(&printed) {
                return printed;
            }
            assert!(
                start.elapsed() < PATIENCE,
                "{what} didn't happen within {PATIENCE:?}: {printed:#}"
            );
            thread::sleep(Duration::from_millis(200));
        }
    }

    /// Writes a scenario for a fake agent to play, and gives the file's path.
    pub fn scenario(&self, name: &str, steps: &Value) -> String {
        let path = self.home.path().join(format!("{name}.json"));
        fs::write(&path, json!({ "steps": steps }).to_string()).unwrap();
        path.to_str().unwrap().to_string()
    }

    /// Makes a git repository of its own in the herd's folder, with no commit.
    pub fn repository(&self) -> PathBuf {
        let work = self.home.path().join("work");
        fs::create_dir(&work).unwrap();
        let init = self.in_folder(&work, "git", &["init", "--quiet"]);
        assert!(init.status.success(), "{init:?}");
        work
    }

    /// Runs `program` in `folder`, and gives what came of it.
    pub fn in_folder(&self, folder: &Path, program: &str, args: &[&str]) -> Output {
        self.command(program)
            .current_dir(folder)
            .args(args)
            .output()
            .unwrap()
    }

    /// Starts a terminal that carries `labels` and runs `sleep` until its core stops, so a
    /// command can run as that terminal. It gives the terminal's address.
    pub fn terminal(&self, labels: &[(&str, &str)]) -> String {
        let mut args = vec!["run".to_string(), "--bg".into(), "--json".into()];
        for (key, value) in labels {
            args.extend(["--label".to_string(), format!("{key}={value}")]);
        }
        args.extend(["--no-parent", "--", "sleep", "600"].map(String::from));
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let started: Value = serde_json::from_str(&self.hc(&args)).unwrap();
        started["address"].as_str().unwrap().to_string()
    }

    /// Runs `program` in `folder` as the terminal `address`, which `HC_TERMINAL_ID` names.
    pub fn as_terminal(
        &self,
        address: &str,
        folder: &Path,
        program: &str,
        args: &[&str],
    ) -> Output {
        self.command(program)
            .env("HC_TERMINAL_ID", address)
            .current_dir(folder)
            .args(args)
            .output()
            .unwrap()
    }

    /// Starts a worker on `run` that plays `steps`, and gives its terminal.
    pub fn start_run(&self, run: &str, steps: &Value) -> String {
        let brief = self.scenario(run, steps);
        let started = self.json(&["run", "start", run, "--brief", &brief]);
        started["address"].as_str().unwrap().to_string()
    }
}

impl Drop for Herd {
    fn drop(&mut self) {
        // The terminals end with their core. A test that already failed has more to say
        // than a core that didn't stop.
        let _ = self.output("hc", &["server", "stop"]);
    }
}

/// The status entries with the role `role`.
pub fn with_role<'a>(status: &'a Value, role: &str) -> Vec<&'a Value> {
    status["terminals"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|entry| entry["role"] == role)
        .collect()
}

/// The status entries of the reviewer named `reviewer`.
pub fn with_reviewer<'a>(status: &'a Value, reviewer: &str) -> Vec<&'a Value> {
    with_role(status, "reviewer")
        .into_iter()
        .filter(|entry| entry["reviewer"] == reviewer)
        .collect()
}

/// The kinds of the news about `run`, the oldest first.
pub fn news_of(status: &Value, run: &str) -> Vec<String> {
    let mut kinds: Vec<String> = status["news"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|told| told["run"] == run)
        .map(|told| told["kind"].as_str().unwrap().to_string())
        .collect();
    kinds.reverse();
    kinds
}

/// The inbox's reasons for `run`.
pub fn inbox_of(status: &Value, run: &str) -> Vec<String> {
    status["inbox"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|item| item["run"] == run)
        .map(|item| item["why"].as_str().unwrap().to_string())
        .collect()
}
