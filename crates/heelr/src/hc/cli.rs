//! The real `hc`: each call runs the program and reads what it prints.

use std::env;
use std::ffi::{OsStr, OsString};
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread;
use std::time::{Duration, Instant};

use super::{
    APP_HOME, Core, DRAFT_WAIT_DEFAULT, Detail, Event, Events, Found, Hc, Install, Launch, Line,
    Listed, Location, Machine, Program, ROLE_LABEL, RUN_LABEL, Role, SILENCE, SPACE_LABEL, Sending,
    Started, Typed, WATCHED_LABEL, core_config_from_env, core_folder, draft_wait, first_message,
    is_name_taken, mod_logic_path, parse_core, parse_detail, parse_event, parse_listing,
    parse_machines, parse_started, parse_templates, parse_typed, parse_version,
};
use crate::error::Error;
use crate::process;
use crate::state::Platform;

/// The lines of a running `hc events`, which ends when the stream is dropped. A stream that
/// says nothing for `silence` gives [`Event::Silent`] and ends, so a watcher whose `hc`
/// stopped answering follows the space again.
struct EventStream {
    child: Child,
    /// Each line, read on a thread of its own, so a wait for the next has a time limit.
    lines: Receiver<String>,
    silence: Duration,
    ended: bool,
}

impl EventStream {
    fn new(mut child: Child, silence: Duration) -> Self {
        let stdout = child.stdout.take().expect("stdout should be piped");
        let (sender, lines) = mpsc::channel();
        // The thread ends when the program does, which dropping the stream sees to.
        thread::spawn(move || {
            for line in BufReader::new(stdout).lines() {
                let Ok(line) = line else { break };
                if sender.send(line).is_err() {
                    break;
                }
            }
        });
        Self {
            child,
            lines,
            silence,
            ended: false,
        }
    }
}

impl Iterator for EventStream {
    type Item = Line;

    fn next(&mut self) -> Option<Line> {
        if self.ended {
            return None;
        }
        match self.lines.recv_timeout(self.silence) {
            Ok(raw) => Some(Line {
                event: parse_event(&raw),
                raw,
            }),
            Err(RecvTimeoutError::Timeout) => {
                self.ended = true;
                Some(Line {
                    raw: String::new(),
                    event: Event::Silent,
                })
            }
            // A line that can't be read means `hc events` is gone, which ends the stream.
            Err(RecvTimeoutError::Disconnected) => None,
        }
    }
}

impl Drop for EventStream {
    fn drop(&mut self) {
        // Both fail only when the program has already ended.
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[cfg(windows)]
const HC_FILE_NAME: &str = "hc.exe";
#[cfg(not(windows))]
const HC_FILE_NAME: &str = "hc";

/// Picks the `hc` to run. herdr-core starts a program with the `PATH` the core itself
/// started with, which can leave out the folder `hc` is installed in. `just install-cli`
/// puts `heelr` in that same folder, so an `hc` beside it is tried before `PATH`.
fn choose_program(
    named: Option<OsString>,
    beside: Option<PathBuf>,
    on_path: Option<PathBuf>,
) -> (OsString, Found) {
    if let Some(name) = named.filter(|name| !name.is_empty()) {
        return (name, Found::Named);
    }
    if let Some(beside) = beside {
        return (beside.into_os_string(), Found::Beside);
    }
    let program = on_path.map_or_else(|| "hc".into(), PathBuf::into_os_string);
    (program, Found::Path)
}

/// The first `hc` in the folders of a `PATH` value, so `heelr doctor` can say where it is.
fn search_path(path: &OsStr, is_file: impl Fn(&Path) -> bool) -> Option<PathBuf> {
    env::split_paths(path)
        .map(|folder| folder.join(HC_FILE_NAME))
        .find(|candidate| is_file(candidate))
}

/// Whether the program `exe` is the file at `.local/bin/heelr` under `home`. Each mod's
/// `candidates` tries that path when the core's `PATH` doesn't hold `heelr`. Both paths are
/// resolved first, so a link there to this program counts.
fn is_in_local_bin(exe: &Path, home: &Path) -> bool {
    let candidate = home
        .join(".local")
        .join("bin")
        .join(format!("heelr{}", env::consts::EXE_SUFFIX));
    match (exe.canonicalize(), candidate.canonicalize()) {
        (Ok(exe), Ok(candidate)) => exe == candidate,
        _ => false,
    }
}

/// The home folder, which is where herdr-core starts a program.
fn home() -> Option<OsString> {
    env::var_os("HOME").or_else(|| env::var_os("USERPROFILE"))
}

/// herdr-core, reached by running the `hc` program.
pub struct HcCli {
    program: OsString,
    found: Found,
    heelr_in_local_bin: bool,
    heelr_folder: Option<String>,
    own_address: Option<String>,
    /// herdr-core's settings file, which sets how long it holds a send for a draft.
    core_config: Option<PathBuf>,
    /// How long each call can take before it's ended and reported as failed. `None` waits
    /// as long as `hc` takes, except where a call has a limit of its own.
    limit: Option<Duration>,
}

impl HcCli {
    /// Uses the program `HEELR_HC` names, else an `hc` beside this executable, else `hc`
    /// from `PATH`. The terminal is the one `HC_TERMINAL_ID` names.
    pub fn from_env() -> Self {
        let exe = env::current_exe().ok();
        let beside = exe
            .as_deref()
            .and_then(|exe| exe.parent().map(|folder| folder.join(HC_FILE_NAME)))
            .filter(|candidate| candidate.is_file());
        let heelr_folder = exe
            .as_deref()
            .and_then(Path::parent)
            .map(|folder| folder.to_string_lossy().into_owned());
        let heelr_in_local_bin = exe
            .zip(home())
            .is_some_and(|(exe, home)| is_in_local_bin(&exe, Path::new(&home)));
        let on_path = env::var_os("PATH").and_then(|path| search_path(&path, Path::is_file));
        let (program, found) = choose_program(env::var_os("HEELR_HC"), beside, on_path);
        Self {
            program,
            found,
            heelr_in_local_bin,
            heelr_folder,
            own_address: env::var("HC_TERMINAL_ID").ok().filter(|id| !id.is_empty()),
            core_config: core_config_from_env(),
            limit: None,
        }
    }

    /// The same `hc`, with each call ended after `limit` and reported as failed. `hc events`
    /// keeps its own limit, [`SILENCE`].
    #[must_use]
    pub fn within(self, limit: Duration) -> Self {
        Self {
            limit: Some(limit),
            ..self
        }
    }

    fn run(&self, args: &[&str]) -> Result<String, Error> {
        self.run_limited(args, self.limit)
    }

    /// `run`, ended after `limit` when there is one.
    fn run_limited(&self, args: &[&str], limit: Option<Duration>) -> Result<String, Error> {
        if let Some(limit) = limit {
            return self.run_within(args, limit);
        }
        let owned = || args.iter().map(ToString::to_string).collect();
        let output = Command::new(&self.program)
            .args(args)
            .output()
            .map_err(|source| Error::HcNotStarted {
                program: self.program.to_string_lossy().into_owned(),
                source,
            })?;
        if !output.status.success() {
            return Err(Error::HcFailed {
                args: owned(),
                stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
            });
        }
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    }

    /// `run` for a call to another machine, which a half-open link can leave without an
    /// answer. The call is ended after `limit`, and that's reported as a failure.
    fn run_within(&self, args: &[&str], limit: Duration) -> Result<String, Error> {
        let mut call = Call::start(&self.program, args, limit)?;
        match call.wait_within(limit) {
            Some(status) => call.answer(status),
            None => Err(call.no_answer()),
        }
    }
}

/// A running `hc` with a limit. Dropping it ends the program, when it hasn't ended.
struct Call {
    child: Child,
    args: Vec<String>,
    started: Instant,
    limit: Duration,
    stdout: Option<thread::JoinHandle<String>>,
    stderr: Option<thread::JoinHandle<String>>,
    /// Disconnects once both pipes have closed, which they do when the program ends, so a
    /// wait wakes then and not at the next of a series of checks.
    closed: Receiver<()>,
}

impl Call {
    fn start(program: &OsStr, args: &[&str], limit: Duration) -> Result<Self, Error> {
        let child = Command::new(program)
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|source| Error::HcNotStarted {
                program: program.to_string_lossy().into_owned(),
                source,
            })?;
        Ok(Self::of(child, args, limit))
    }

    /// The call that `child`, started with `args`, makes, with a limit of `limit`.
    fn of(mut child: Child, args: &[&str], limit: Duration) -> Self {
        // Each pipe is read on its own thread, so a long answer can't fill one and stall.
        let (open, closed) = mpsc::channel();
        let stdout = child
            .stdout
            .take()
            .map(|pipe| read_on_a_thread(pipe, open.clone()));
        let stderr = child.stderr.take().map(|pipe| read_on_a_thread(pipe, open));
        Self {
            child,
            args: args.iter().map(ToString::to_string).collect(),
            started: Instant::now(),
            limit,
            stdout,
            stderr,
            closed,
        }
    }

    /// Waits up to `wait` for the program to end. `None` says it hasn't.
    fn exit_within(&mut self, wait: Duration) -> Option<ExitStatus> {
        let deadline = Instant::now() + wait;
        // Nothing is sent: the wait ends when both readers drop their end, or at the deadline.
        if let Err(RecvTimeoutError::Timeout) = self.closed.recv_timeout(wait) {
            return None;
        }
        // The pipes close as the program ends, a moment before the system reports its end.
        // A program that closes them and runs on is still held to the deadline.
        loop {
            match self.child.try_wait() {
                Ok(Some(status)) => return Some(status),
                Ok(None) if Instant::now() < deadline => thread::sleep(Duration::from_millis(1)),
                Ok(None) | Err(_) => return None,
            }
        }
    }

    /// Waits for the program to end, and kills it when it hasn't after `limit`. `None` says
    /// it was killed.
    fn wait_within(&mut self, limit: Duration) -> Option<ExitStatus> {
        let status = self.exit_within(limit);
        if status.is_none() {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
        status
    }

    /// What the program printed, once it has ended with `status`.
    fn answer(&mut self, status: ExitStatus) -> Result<String, Error> {
        let text = |reader: Option<thread::JoinHandle<String>>| {
            reader
                .and_then(|reader| reader.join().ok())
                .unwrap_or_default()
        };
        if status.success() {
            return Ok(text(self.stdout.take()));
        }
        Err(Error::HcFailed {
            args: self.args.clone(),
            stderr: text(self.stderr.take()),
        })
    }

    fn no_answer(&self) -> Error {
        Error::HcFailed {
            args: self.args.clone(),
            stderr: format!("no answer in {} seconds", self.limit.as_secs()),
        }
    }
}

impl Drop for Call {
    fn drop(&mut self) {
        // Both fail only when the program has already ended.
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Sending for Call {
    fn ended(&mut self, wait: Duration) -> Option<anyhow::Result<Typed>> {
        let Some(status) = self.exit_within(wait) else {
            return (self.started.elapsed() >= self.limit).then(|| Err(self.no_answer().into()));
        };
        Some(
            self.answer(status)
                .and_then(|json| {
                    parse_typed(&json).map_err(|source| Error::HcOutput {
                        args: self.args.clone(),
                        source,
                    })
                })
                .map_err(anyhow::Error::from),
        )
    }
}

/// How much longer than herdr-core's `draft_wait` a send in the background can take: the
/// quiet `hc` waits for, the paste, and the 5 seconds it watches for a turn to start, with
/// room for a slow machine. A send ended after `hc` typed the line would be sent again, so
/// the limit is for a core that answers nothing.
const SEND_MARGIN: Duration = Duration::from_secs(60);

/// The limit on a send in the background, where herdr-core's settings are in `config`. It
/// reads the file at each send, as the core does. The core uses its default for a file it
/// can't read.
fn send_limit(config: Option<&Path>) -> Duration {
    config
        .and_then(|config| draft_wait(config).ok())
        .unwrap_or(DRAFT_WAIT_DEFAULT)
        .saturating_add(SEND_MARGIN)
}

/// How long each `hc` call of `heelr status`, and of a command that starts a missing or
/// stuck watcher, can take. It's for a core that answers nothing, which the `heelr` panel
/// would otherwise wait on until it ends the `heelr status` at 10 seconds: the status's
/// first listing fails, and its watcher check shares that listing, so the two limits fit.
/// A core that answers each call just inside the limit can still take longer over the
/// several calls a status makes.
pub const CLI_LIMIT: Duration = Duration::from_secs(4);

/// The least a limited `hc` gives a template's start. herdr-core waits up to 60 seconds,
/// or `HC_READY_MS`, for the agent to be ready before it sends the task, read at `659a754`.
pub const START_LIMIT: Duration = Duration::from_secs(75);

/// The limit on a template's start for an `hc` whose calls have `limit`. `hc` waits for the
/// agent to be ready before it sends the task, so a start gets at least [`START_LIMIT`].
fn start_limit(limit: Option<Duration>) -> Option<Duration> {
    limit.map(|limit| limit.max(START_LIMIT))
}

/// How long `heelr doctor` waits for one answer from another machine.
const REMOTE_LIMIT: Duration = Duration::from_secs(15);

/// The seconds `hc exec` gives a program on another machine before it ends it there,
/// shorter than `REMOTE_LIMIT` so `hc` reports the timeout itself when the link is up.
const EXEC_TIMEOUT_SECS: &str = "10";

/// Reads `pipe` to its end on a thread of its own, and drops `open` once it's there.
fn read_on_a_thread(
    mut pipe: impl Read + Send + 'static,
    open: Sender<()>,
) -> thread::JoinHandle<String> {
    thread::spawn(move || {
        let mut bytes = Vec::new();
        let _ = pipe.read_to_end(&mut bytes);
        drop(open);
        String::from_utf8_lossy(&bytes).into_owned()
    })
}

impl Install for HcCli {
    fn location(&self) -> Location {
        Location {
            program: self.program.to_string_lossy().into_owned(),
            found: self.found,
            heelr_in_local_bin: self.heelr_in_local_bin,
            heelr_folder: self.heelr_folder.clone(),
        }
    }

    fn version(&self) -> anyhow::Result<String> {
        let output = self.run(&["--version"])?;
        Ok(parse_version(&output).ok_or(Error::HcVersion { output })?)
    }

    fn core(&self) -> anyhow::Result<Core> {
        let args = ["server", "status", "--json"];
        let json = self.run(&args)?;
        Ok(parse_core(&json).map_err(|source| Error::HcOutput {
            args: args.iter().map(ToString::to_string).collect(),
            source,
        })?)
    }

    fn machines(&self) -> anyhow::Result<Vec<Machine>> {
        let args = ["machine", "ls", "--json"];
        let json = self.run(&args)?;
        Ok(parse_machines(&json).map_err(|source| Error::HcOutput {
            args: args.iter().map(ToString::to_string).collect(),
            source,
        })?)
    }

    fn hc_from_core(&self) -> anyhow::Result<String> {
        let args = ["exec", "--timeout", EXEC_TIMEOUT_SECS, "hc", "--version"];
        Ok(self.run_within(&args, REMOTE_LIMIT)?)
    }

    fn finds_agent(&self, program: &str) -> anyhow::Result<()> {
        let file = format!("{program}{}", env::consts::EXE_SUFFIX);
        let beside_heelr = self.heelr_folder.as_deref().map(Path::new);
        let beside_hc = Path::new(&self.program).parent();
        if [beside_heelr, beside_hc]
            .into_iter()
            .flatten()
            .any(|folder| folder.is_absolute() && process::can_run(&folder.join(&file)))
        {
            return Ok(());
        }
        let args = ["exec", "--timeout", EXEC_TIMEOUT_SECS, program, "--version"];
        self.run_within(&args, REMOTE_LIMIT)?;
        Ok(())
    }

    fn heelr_on(&self, machine: &str) -> anyhow::Result<String> {
        let args = [
            "exec",
            "--on",
            machine,
            "--timeout",
            EXEC_TIMEOUT_SECS,
            "heelr",
            "--version",
        ];
        Ok(self.run_within(&args, REMOTE_LIMIT)?)
    }

    fn mod_logic(&self, name: &str, machine: Option<&str>) -> Option<String> {
        self.home_file(&mod_logic_path(name), machine)
    }

    fn app_file(&self, path: &str, machine: Option<&str>) -> Option<String> {
        self.home_file(&format!("{APP_HOME}/{path}"), machine)
    }
}

impl HcCli {
    /// The text of the file at `path` from the home folder on `machine`, or on this
    /// machine for `None`.
    fn home_file(&self, path: &str, machine: Option<&str>) -> Option<String> {
        match machine {
            Some(machine) => self
                .run_within(&["file", "read", "--on", machine, path], REMOTE_LIMIT)
                .ok(),
            None => {
                let home = home()?;
                std::fs::read_to_string(Path::new(&home).join(path)).ok()
            }
        }
    }
}

impl HcCli {
    /// The terminals that carry `key=value`.
    fn labelled(&self, key: &str, value: &str) -> Result<Vec<Listed>, Error> {
        self.listing(&["ls", "--json", "--label", &format!("{key}={value}")])
    }

    /// The terminals that `hc <args>` lists.
    fn listing(&self, args: &[&str]) -> Result<Vec<Listed>, Error> {
        let json = self.run(args)?;
        parse_listing(&json).map_err(|source| Error::HcOutput {
            args: args.iter().map(ToString::to_string).collect(),
            source,
        })
    }
}

impl HcCli {
    /// The terminals that carry `key=value`, finished ones included.
    fn labelled_all(&self, key: &str, value: &str) -> anyhow::Result<Vec<Listed>> {
        let label = format!("{key}={value}");
        let args = ["ls", "--json", "--all", "--label", &label];
        let json = self.run(&args)?;
        Ok(parse_listing(&json).map_err(|source| Error::HcOutput {
            args: args.iter().map(ToString::to_string).collect(),
            source,
        })?)
    }
}

impl Hc for HcCli {
    fn terminals_in_space(&self, space: &str) -> Result<Vec<Listed>, Error> {
        let mut terminals = self.app_terminals(space)?;
        // A watcher from before it had a label of its own carries both.
        for watcher in self.labelled(WATCHED_LABEL, space)? {
            if terminals
                .iter()
                .all(|listed| listed.address != watcher.address)
            {
                terminals.push(watcher);
            }
        }
        Ok(terminals)
    }

    fn app_terminals(&self, space: &str) -> Result<Vec<Listed>, Error> {
        self.labelled(SPACE_LABEL, space)
    }

    fn live_everywhere(&self) -> Result<Vec<Listed>, Error> {
        let args = ["ls", "--json"];
        let json = self.run(&args)?;
        parse_listing(&json).map_err(|source| Error::HcOutput {
            args: args.iter().map(ToString::to_string).collect(),
            source,
        })
    }

    fn run_terminals(&self, run: &str) -> anyhow::Result<Vec<Listed>> {
        self.labelled_all(RUN_LABEL, run)
    }

    fn role_terminals(&self, role: &Role) -> anyhow::Result<Vec<Listed>> {
        Ok(self.labelled(ROLE_LABEL, role.as_str())?)
    }

    fn live_terminals(&self) -> Result<Vec<Listed>, Error> {
        self.listing(&["ls", "--json"])
    }

    fn terminal(&self, address: &str) -> Result<Detail, Error> {
        let args = ["get", address, "--json"];
        let json = self.run(&args)?;
        parse_detail(&json).map_err(|source| Error::HcOutput {
            args: args.iter().map(ToString::to_string).collect(),
            source,
        })
    }

    fn own_address(&self) -> Option<&str> {
        self.own_address.as_deref()
    }

    fn templates(&self) -> Result<Vec<String>, Error> {
        let args = ["templates", "--json"];
        let json = self.run(&args)?;
        parse_templates(&json).map_err(|source| Error::HcOutput {
            args: args.iter().map(ToString::to_string).collect(),
            source,
        })
    }

    fn start(&self, launch: &Launch) -> Result<Started, Error> {
        let limit = start_limit(self.limit);
        let start = |launch: &Launch| {
            let args = launch.args();
            let borrowed: Vec<&str> = args.iter().map(String::as_str).collect();
            let json = self.run_limited(&borrowed, limit)?;
            parse_started(&json).map_err(|source| Error::HcOutput { args, source })
        };
        match start(launch) {
            // A name only says what the Herdr app lists the terminal by, and `hc` allows
            // one live terminal for each. A second space can hold a worktree or a run of
            // the same name, so the agent then starts with no name.
            Err(error) if launch.name.is_some() && is_name_taken(&error) => {
                start(&launch.without_name())
            }
            started => started,
        }
    }

    fn first_message(&self, template: &str, task: &str) -> Option<String> {
        let file = core_folder(Platform::current(), |name| env::var_os(name))?
            .join("templates")
            .join(format!("{template}.md"));
        first_message(&std::fs::read_to_string(file).ok()?, task)
    }

    fn run_program(&self, program: &Program) -> Result<Started, Error> {
        let args = program.args();
        let borrowed: Vec<&str> = args.iter().map(String::as_str).collect();
        let json = self.run(&borrowed)?;
        parse_started(&json).map_err(|source| Error::HcOutput { args, source })
    }

    fn send(&self, address: &str, text: &str) -> Result<Typed, Error> {
        let args = ["send", "--json", address, text];
        let json = self.run(&args)?;
        parse_typed(&json).map_err(|source| Error::HcOutput {
            args: args.iter().map(ToString::to_string).collect(),
            source,
        })
    }

    fn start_send(&self, address: &str, text: &str) -> anyhow::Result<Box<dyn Sending + '_>> {
        let args = ["send", "--json", address, text];
        let limit = send_limit(self.core_config.as_deref());
        Ok(Box::new(Call::start(&self.program, &args, limit)?))
    }

    fn label(&self, address: &str, key: &str, value: &str) -> anyhow::Result<()> {
        Ok(self
            .run(&["label", address, &format!("{key}={value}")])
            .map(|_| ())?)
    }

    fn kill(&self, address: &str) -> Result<(), Error> {
        self.run(&["kill", address]).map(|_| ())
    }

    fn interrupt(&self, address: &str) -> anyhow::Result<()> {
        Ok(self.run(&["interrupt", address]).map(|_| ())?)
    }

    fn events(&self, space: &str) -> anyhow::Result<Events> {
        let child = Command::new(&self.program)
            .args(["events", "--json", "--label"])
            .arg(format!("{SPACE_LABEL}={space}"))
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .spawn()
            .map_err(|source| Error::HcNotStarted {
                program: self.program.to_string_lossy().into_owned(),
                source,
            })?;
        Ok(Box::new(EventStream::new(child, SILENCE)))
    }
}

#[cfg(test)]
mod tests {
    use std::assert_matches;

    use super::*;
    use crate::error::error_of;

    /// A home folder with an empty file at `.local/bin/heelr`, and that file's path.
    fn home_with_heelr() -> (tempfile::TempDir, PathBuf) {
        let home = tempfile::tempdir().unwrap();
        let bin = home.path().join(".local").join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        let heelr = bin.join(format!("heelr{}", env::consts::EXE_SUFFIX));
        std::fs::write(&heelr, "").unwrap();
        (home, heelr)
    }

    #[test]
    fn is_in_local_bin_accepts_the_program_at_local_bin_under_home() {
        let (home, heelr) = home_with_heelr();

        let found = is_in_local_bin(&heelr, home.path());

        assert!(found);
    }

    #[test]
    fn is_in_local_bin_rejects_a_program_in_another_folder() {
        let (home, _heelr) = home_with_heelr();
        let elsewhere = home.path().join("heelr");
        std::fs::write(&elsewhere, "").unwrap();

        let found = is_in_local_bin(&elsewhere, home.path());

        assert!(!found);
    }

    #[test]
    fn is_in_local_bin_rejects_a_home_without_heelr_in_local_bin() {
        let home = tempfile::tempdir().unwrap();
        let elsewhere = home.path().join("heelr");
        std::fs::write(&elsewhere, "").unwrap();

        let found = is_in_local_bin(&elsewhere, home.path());

        assert!(!found);
    }

    #[cfg(unix)]
    #[test]
    fn is_in_local_bin_accepts_a_link_in_local_bin_to_the_program() {
        let home = tempfile::tempdir().unwrap();
        let bin = home.path().join(".local").join("bin");
        std::fs::create_dir_all(&bin).unwrap();
        let program = home.path().join("heelr");
        std::fs::write(&program, "").unwrap();
        std::os::unix::fs::symlink(&program, bin.join("heelr")).unwrap();

        let found = is_in_local_bin(&program, home.path());

        assert!(found);
    }

    #[test]
    fn choose_program_prefers_the_named_program() {
        let choice = choose_program(
            Some("/opt/hc".into()),
            Some(PathBuf::from("/bin/hc")),
            Some(PathBuf::from("/usr/bin/hc")),
        );

        assert_eq!(choice, ("/opt/hc".into(), Found::Named));
    }

    #[test]
    fn choose_program_uses_the_one_beside_heelr_before_path() {
        let choice = choose_program(
            None,
            Some(PathBuf::from("/home/me/.local/bin/hc")),
            Some(PathBuf::from("/usr/bin/hc")),
        );

        assert_eq!(choice, ("/home/me/.local/bin/hc".into(), Found::Beside));
    }

    #[test]
    fn choose_program_uses_the_one_on_path_when_none_is_beside_heelr() {
        let choice = choose_program(Some("".into()), None, Some(PathBuf::from("/usr/bin/hc")));

        assert_eq!(choice, ("/usr/bin/hc".into(), Found::Path));
    }

    #[test]
    fn choose_program_leaves_the_search_to_the_system_when_hc_is_nowhere() {
        let choice = choose_program(None, None, None);

        assert_eq!(choice, ("hc".into(), Found::Path));
    }

    #[test]
    fn search_path_returns_the_first_folder_that_holds_hc() {
        let path = env::join_paths(["/first", "/second", "/third"]).unwrap();
        let second = Path::new("/second").join(HC_FILE_NAME);
        let third = Path::new("/third").join(HC_FILE_NAME);

        let found = search_path(&path, |candidate| candidate == second || candidate == third);

        assert_eq!(found, Some(second.clone()));
    }

    #[test]
    fn search_path_finds_nothing_when_no_folder_holds_hc() {
        let path = env::join_paths(["/first", "/second"]).unwrap();

        let found = search_path(&path, |_| false);

        assert_eq!(found, None);
    }

    /// Not a test of its own: a test of `wait_within` starts this as a child that outlasts it.
    #[test]
    #[ignore = "a helper that only sleeps"]
    fn sleeps_as_the_child_of_another_test() {
        thread::sleep(Duration::from_secs(30));
    }

    fn this_test_program_to(args: &[&str], stdout: Stdio) -> Child {
        Command::new(env::current_exe().unwrap())
            .args(args)
            .stdout(stdout)
            .stderr(Stdio::null())
            .spawn()
            .unwrap()
    }

    /// A call to this test program, with `args` and a limit of `limit`.
    fn call_this(args: &[&str], limit: Duration) -> Call {
        Call::start(env::current_exe().unwrap().as_os_str(), args, limit).unwrap()
    }

    /// The arguments that make this test program sleep for 30 seconds.
    fn sleeper_args() -> [String; 3] {
        let module = module_path!();
        let (_, module) = module.split_once("::").unwrap();
        let sleeper = format!("{module}::sleeps_as_the_child_of_another_test");
        ["--ignored".to_string(), "--exact".to_string(), sleeper]
    }

    #[test]
    fn wait_within_kills_a_call_that_outlasts_the_limit() {
        let args = sleeper_args();
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let mut call = call_this(&args, Duration::from_millis(200));
        let started = Instant::now();

        let status = call.wait_within(Duration::from_millis(200));

        assert_eq!(status, None);
        assert!(
            started.elapsed() < Duration::from_secs(10),
            "waited {:?}",
            started.elapsed()
        );
        // Killed, so it has ended, long before the 30 seconds it sleeps.
        assert!(
            call.child.try_wait().unwrap().is_some(),
            "the call is still running"
        );
    }

    #[test]
    fn wait_within_returns_once_a_quick_call_ends() {
        let limit = Duration::from_secs(10);
        let mut call = call_this(&["--list"], limit);
        let started = Instant::now();

        call.wait_within(limit);

        // A wait that ran to its limit, as one that missed the end would, takes 10 seconds.
        assert!(
            started.elapsed() < Duration::from_secs(2),
            "waited {:?}",
            started.elapsed()
        );
    }

    /// What the helper below prints once it reads its input.
    const READING: &str = "reading its input";

    /// Not a test of its own: a test of `wait_within` starts this as a child that ends when
    /// its input does.
    #[test]
    #[ignore = "a helper that reads its input to the end"]
    fn reads_its_input_to_the_end_as_the_child_of_another_test() {
        println!("{READING}");
        let _ = std::io::stdin().read_to_end(&mut Vec::new());
    }

    /// How long a call's wait takes from the moment the call's program is told to end,
    /// leaving out how long the program takes to start.
    fn wait_from_the_end() -> Duration {
        let module = module_path!();
        let (_, module) = module.split_once("::").unwrap();
        let helper = format!("{module}::reads_its_input_to_the_end_as_the_child_of_another_test");
        let mut child = Command::new(env::current_exe().unwrap())
            .args(["--ignored", "--exact", &helper, "--nocapture"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let mut stdout = BufReader::new(child.stdout.take().unwrap());
        let mut line = String::new();
        while !line.contains(READING) {
            line.clear();
            assert_ne!(stdout.read_line(&mut line).unwrap(), 0, "the helper ended");
        }
        child.stdout = Some(stdout.into_inner());
        let input = child.stdin.take().unwrap();
        let limit = Duration::from_secs(10);
        let mut call = Call::of(child, &[], limit);

        let started = Instant::now();
        drop(input);
        let status = call.wait_within(limit);
        let waited = started.elapsed();

        assert_eq!(status.map(|status| status.success()), Some(true));
        waited
    }

    #[test]
    fn wait_within_returns_without_waiting_for_a_later_check() {
        let mut waits: Vec<Duration> = (0..25).map(|_| wait_from_the_end()).collect();

        // A wait that checked every 20 ms would find each program still running at its first
        // check, so every wait would take at least 20 ms. The median leaves out a slow exit.
        waits.sort();
        let median = waits[waits.len() / 2];
        assert!(
            median < Duration::from_millis(20),
            "median {median:?}: {waits:?}"
        );
    }

    #[test]
    fn a_held_call_gives_nothing_until_its_limit_and_then_fails() {
        let args = sleeper_args();
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let mut call = call_this(&args, Duration::from_millis(600));

        let early = call.ended(Duration::ZERO);
        let late = call.ended(Duration::from_millis(700));

        assert!(early.is_none(), "{early:?}");
        assert_matches!(
            late.as_ref().and_then(error_of),
            Some(Error::HcFailed { stderr, .. }) if stderr.starts_with("no answer")
        );
    }

    #[test]
    fn a_held_call_gives_what_the_program_said_once_it_ends() {
        let mut call = call_this(&["--list"], Duration::from_secs(20));

        let ended = call.ended(Duration::from_secs(20));

        // The test program's list of tests isn't the JSON a send prints.
        assert_matches!(
            ended.as_ref().and_then(error_of),
            Some(Error::HcOutput { .. })
        );
    }

    #[test]
    fn send_limit_outlasts_the_draft_wait_the_core_uses() {
        let folder = tempfile::tempdir().unwrap();
        let config = folder.path().join("config.toml");
        let unset = send_limit(Some(&config));
        std::fs::write(&config, "draft_wait = 1800").unwrap();
        let set = send_limit(Some(&config));
        std::fs::write(&config, "draft_wait = [").unwrap();
        let unreadable = send_limit(Some(&config));

        assert_eq!(unset, Duration::from_secs(60 + 60));
        assert_eq!(set, Duration::from_secs(1800 + 60));
        assert_eq!(unreadable, Duration::from_secs(60 + 60));
        assert_eq!(send_limit(None), Duration::from_secs(60 + 60));
    }

    #[test]
    fn wait_within_gives_the_status_of_a_call_that_ends_in_time() {
        let mut call = call_this(&["--list"], Duration::from_secs(20));

        let status = call.wait_within(Duration::from_secs(20));

        assert_eq!(status.map(|status| status.success()), Some(true));
    }

    /// A child that prints the test harness's first lines, then sleeps.
    fn sleeper(stdout: Stdio) -> Child {
        let args = sleeper_args();
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        this_test_program_to(&args, stdout)
    }

    #[test]
    fn event_stream_says_it_went_silent_and_ends() {
        let mut stream = EventStream::new(sleeper(Stdio::piped()), Duration::from_millis(300));
        let started = Instant::now();

        let events: Vec<Event> = stream.by_ref().map(|line| line.event).collect();

        assert_eq!(events.last(), Some(&Event::Silent), "{events:?}");
        assert_eq!(
            events
                .iter()
                .filter(|event| **event == Event::Silent)
                .count(),
            1
        );
        assert!(
            started.elapsed() < Duration::from_secs(10),
            "waited {:?}",
            started.elapsed()
        );
        assert!(stream.next().is_none());
    }

    #[test]
    fn event_stream_ends_without_silence_when_its_program_does() {
        let stream = EventStream::new(
            this_test_program_to(&["--list"], Stdio::piped()),
            Duration::from_secs(20),
        );

        let events: Vec<Event> = stream.map(|line| line.event).collect();

        assert!(!events.is_empty());
        assert!(!events.contains(&Event::Silent), "{events:?}");
    }

    #[test]
    fn run_ends_a_call_that_outlasts_the_limit() {
        let module = module_path!();
        let (_, module) = module.split_once("::").unwrap();
        let sleeper = format!("{module}::sleeps_as_the_child_of_another_test");
        let hc = HcCli {
            program: env::current_exe().unwrap().into_os_string(),
            ..HcCli::from_env()
        }
        .within(Duration::from_millis(300));
        let started = Instant::now();

        let result = hc.run(&["--ignored", "--exact", &sleeper]);

        assert_matches!(&result, Err(Error::HcFailed { stderr, .. }) if stderr.starts_with("no answer"));
        assert!(
            started.elapsed() < Duration::from_secs(10),
            "waited {:?}",
            started.elapsed()
        );
    }

    /// An `hc` that a `heelr` runs from `heelr_folder`. Each call to it fails, because
    /// this test program knows none of `hc`'s options.
    fn hc_that_fails(heelr_folder: &Path) -> HcCli {
        HcCli {
            program: env::current_exe().unwrap().into_os_string(),
            heelr_folder: Some(heelr_folder.to_str().unwrap().to_string()),
            ..HcCli::from_env()
        }
    }

    #[test]
    fn finds_agent_finds_a_program_beside_heelr_that_the_core_does_not() {
        let folder = tempfile::tempdir().unwrap();
        let agent = format!("claude{}", env::consts::EXE_SUFFIX);
        let agent = folder.path().join(agent);
        std::fs::write(&agent, "").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;

            std::fs::set_permissions(&agent, std::fs::Permissions::from_mode(0o755)).unwrap();
        }

        let found = hc_that_fails(folder.path()).finds_agent("claude");

        assert!(found.is_ok(), "{found:?}");
    }

    #[cfg(unix)]
    #[test]
    fn finds_agent_passes_over_a_file_beside_heelr_that_is_not_executable() {
        use std::os::unix::fs::PermissionsExt;

        let folder = tempfile::tempdir().unwrap();
        let agent = folder.path().join("claude");
        std::fs::write(&agent, "").unwrap();
        std::fs::set_permissions(&agent, std::fs::Permissions::from_mode(0o644)).unwrap();

        let found = hc_that_fails(folder.path()).finds_agent("claude");

        assert_matches!(error_of(&found), Some(Error::HcFailed { .. }));
    }

    #[test]
    fn finds_agent_returns_the_failure_of_the_core_for_a_program_that_is_nowhere() {
        let folder = tempfile::tempdir().unwrap();

        let found = hc_that_fails(folder.path()).finds_agent("claude");

        assert_matches!(error_of(&found), Some(Error::HcFailed { .. }));
    }

    #[test]
    fn start_limit_outlasts_the_wait_for_an_agent_to_be_ready() {
        let short = start_limit(Some(Duration::from_secs(30)));
        let long = start_limit(Some(Duration::from_secs(100)));
        let none = start_limit(None);

        assert_eq!(short, Some(START_LIMIT));
        assert_eq!(long, Some(Duration::from_secs(100)));
        assert_eq!(none, None);
    }
}
