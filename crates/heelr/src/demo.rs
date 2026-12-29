//! `heelr demo`: the features working together in a space of the demo's own, on work that
//! doesn't matter.
//!
//! A demo runs in the space [`demo_space`] names, `heelr-demo`, or `heelr-demo-fake` for
//! one with fake agents. The Herdr app makes it when the demo's first terminal starts, so
//! the space `heelr demo` is typed in stays as it was. A demo keeps everything in one
//! folder, `demo/` in the state folder: a local git repository, the copied progress
//! report, and a state folder of its own. A file in the demo space's state folder,
//! `demo.json`, points every `heelr` command there at that state while the demo runs.
//! `heelr demo end` stops the demo's terminals, keeps what they learned, and removes the
//! folder and the file.

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::checks;
use crate::error::Error;
use crate::hc::{
    AgentState, DEMO_LABEL, DEMO_SPACES, Detail, Hc, RUN_LABEL, Role, demo_space, drover_template,
    find_labelled, live_terminals, reflector_template, require_template, reviewer_template,
    space_of, verifier_template, worker_template,
};
use crate::publish_artifact::{self, Change};
use crate::publish_file;
use crate::report::{self, utc};
use crate::roles::{self, Command};
use crate::settings::{self, Place};
use crate::state::{Demo, Space, demo_folder, names, read_demo, write_whole};
use crate::up::{self, Extras};

mod end;
#[cfg(test)]
pub(crate) mod fixture;
pub(crate) mod kept;
mod options;
mod sample;
mod script;

pub use end::{EndOptions, Ended, end};
pub(crate) use options::MOST_TASKS;
pub use options::Options;
#[cfg(test)]
pub(crate) use script::TASKS;
pub(crate) use script::{fake_finder, fake_reading, fake_reflecting, fake_verifying};
use script::{fake_route, fake_scripts, route, works};

/// The step that frees this machine for a new demo, for [`Error::DemoExists`].
const END_DEMO: &str = "run `heelr demo end` first";

/// The version of the JSON `heelr demo`, `demo end`, and `demo status` print with `--json`.
pub const SCHEMA: u32 = 1;

/// What the task of every agent in a demo opens with.
pub const OPENING: &str = "This is a Heelr demo. ";

/// Why a space looks the way it does while it runs a demo.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
pub struct Notice {
    /// When the demo started, in milliseconds since the Unix epoch.
    pub at: u64,
    /// The demo's folder.
    pub folder: PathBuf,
    /// True when none of the demo's terminals is live, after a restart for example.
    pub left_behind: bool,
    /// The one line that says all of it, and how to end the demo.
    pub line: String,
}

/// What `heelr demo status` prints: the demo this machine runs.
#[derive(Debug, PartialEq, Eq, Serialize)]
#[cfg_attr(test, derive(ts_rs::TS))]
#[cfg_attr(test, ts(rename = "DemoStatus"))]
pub struct Status {
    pub schema: u32,
    /// `None` when no demo runs.
    pub demo: Option<Notice>,
}

impl Status {
    /// The result as a person reads it in a terminal.
    pub fn to_text(&self) -> String {
        self.demo.as_ref().map_or_else(
            || "this machine runs no demo".to_string(),
            |demo| demo.line.clone(),
        )
    }
}

/// The demo this machine runs, from any terminal, as [`on_machine`] finds it.
///
/// # Errors
///
/// Returns the error `hc` reports when it can't list a demo space's terminals.
pub fn status(hc: &impl Hc, root: &Path) -> anyhow::Result<Status> {
    Ok(Status {
        schema: SCHEMA,
        demo: on_machine(hc, root)?,
    })
}

/// The notice for `space`, or for the space this runs in. `None` when it runs no demo.
/// A `demo.json` that can't be read is a demo left behind, because every other command in
/// the space fails on it until `heelr demo end` removes it.
///
/// # Errors
///
/// Returns [`Error::NoSpace`] when no space is named and this doesn't run in one, and
/// [`Error::SpaceName`] for a space id that can't be a folder name. Returns the error `hc` reports
/// when it can't list the space's terminals.
pub fn notice(hc: &impl Hc, root: &Path, space: Option<&str>) -> anyhow::Result<Option<Notice>> {
    let space_id = space_of(hc, space)?;
    let pointer = Space::own(root, &space_id)?.demo_pointer();
    let demo = match read_demo(&pointer) {
        Ok(Some(demo)) => demo,
        Ok(None) => return Ok(None),
        Err(error) => {
            return Ok(Some(Notice {
                at: 0,
                folder: demo_folder(root),
                left_behind: true,
                line: format!(
                    "space {space_id} has a demo left behind that can't be read, because {error:#}: `heelr demo end` removes it"
                ),
            }));
        }
    };
    let left_behind = is_left_behind(hc, &demo)?;
    Ok(Some(Notice {
        at: demo.at,
        line: line_of(&demo, left_behind),
        folder: demo.folder,
        left_behind,
    }))
}

/// The notice for the demo this machine runs, whatever space this runs in. `None` when
/// it runs none. A demo's space closes with its last terminal, so a demo left behind is
/// found from the demo's own record.
///
/// # Errors
///
/// Returns the error `hc` reports when it can't list a demo space's terminals.
pub fn on_machine(hc: &impl Hc, root: &Path) -> anyhow::Result<Option<Notice>> {
    let running = recorded(root).ok().flatten();
    // Without a record, either demo space's `demo.json` says which space runs it.
    let spaces = running
        .as_ref()
        .map_or_else(|| DEMO_SPACES.to_vec(), |demo| vec![demo.space.as_str()]);
    for space in spaces {
        if let Some(notice) = notice(hc, root, Some(space))? {
            return Ok(Some(notice));
        }
    }
    // A demo that stopped between its record and its space's file still refuses the next.
    let Some(demo) = running else {
        return Ok(None);
    };
    let left_behind = is_left_behind(hc, &demo)?;
    Ok(Some(Notice {
        at: demo.at,
        line: line_of(&demo, left_behind),
        folder: demo.folder,
        left_behind,
    }))
}

/// The line that says a space runs a demo, or that one was left behind in it.
///
/// # Errors
///
/// Returns the error `hc` reports when it can't list the demo space's terminals.
pub fn line(hc: &impl Hc, demo: &Demo) -> anyhow::Result<String> {
    Ok(line_of(demo, is_left_behind(hc, demo)?))
}

/// `output` with the line that says the space runs a demo before it, when it runs one.
/// JSON is left as it is, because a program reads it.
pub fn with_notice(
    hc: &impl Hc,
    root: &Path,
    space: Option<&str>,
    json: bool,
    output: String,
) -> String {
    if json {
        return output;
    }
    match notice(hc, root, space) {
        Ok(Some(notice)) => format!("{}\n{output}", notice.line),
        _ => output,
    }
}

fn is_left_behind(hc: &impl Hc, demo: &Demo) -> anyhow::Result<bool> {
    Ok(find_labelled(hc, &demo.space, DEMO_LABEL, &demo.label())?.is_none())
}

fn line_of(demo: &Demo, left_behind: bool) -> String {
    let what = if left_behind {
        "has a demo left behind, with none of its terminals live,"
    } else {
        "has been running a demo"
    };
    format!(
        "space {} {what} since {}: `heelr demo end` removes it",
        demo.space,
        utc(demo.at)
    )
}

/// What `heelr demo` did.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Started {
    pub schema: u32,
    pub space: String,
    /// The demo's folder, which holds everything it writes.
    pub folder: PathBuf,
    /// The local git repository the herd works in. It has no remote.
    pub repo: PathBuf,
    /// The copy of the progress report's page.
    pub page: PathBuf,
    /// The drover's terminal.
    pub drover: String,
    /// The watcher's terminal.
    pub watcher: String,
    /// Whether the drover has its task. It hasn't when the engineer didn't answer it.
    pub task_sent: bool,
    /// Whether the drover is asked to publish the report as an artifact.
    pub artifact: bool,
    /// Whether the demo's agents are fake agents, which need no model.
    pub fake: bool,
    pub line: String,
}

impl Started {
    /// The result as a person reads it in a terminal.
    pub fn to_text(&self) -> String {
        let mut lines = vec![
            self.line.clone(),
            format!(
                "the demo has a space of its own: show space {} in the Herdr app to watch it",
                self.space
            ),
            format!(
                "the drover is in terminal {}, and its watcher in {}",
                self.drover, self.watcher
            ),
            format!("the herd works in {}", self.repo.display()),
            format!("the progress report is copied to {}", self.page.display()),
        ];
        if self.artifact {
            lines.push("the drover is asked to publish the report as an artifact".to_string());
        }
        if self.fake {
            lines.push("its agents are fake agents, so it uses no model".to_string());
        } else {
            lines.push(
                "each run ends with a review of yours: the drover says when each is ready, and how to review it"
                    .to_string(),
            );
        }
        if !self.task_sent {
            lines.push(format!(
                "the drover has no task yet: answer it in terminal {}, then run `heelr demo end` and `heelr demo` again",
                self.drover
            ));
        }
        lines.join("\n")
    }
}

/// Starts a demo in a space of its own, [`demo_space`], whatever space this runs in.
/// `init_repo` makes the demo's repository in the folder it's given. A machine runs one
/// demo at a time. A demo hides its space's own state, so it's refused while a drover,
/// watcher, or worker that an engineer started there after an earlier demo is live. A
/// demo's terminal live in either demo space refuses it too, with no record. A
/// demo that fails to start stops the terminals it started and removes what it wrote.
///
/// An agent that starts in a new repository waits for the engineer to say they trust it.
/// The demo says so on `out`, and asks `wait` before each look at the drover, with how
/// many times it has looked. It sends the task once the drover takes one, and gives up
/// when `wait` says no. It never answers for the engineer.
///
/// # Errors
///
/// Returns [`Error::DemoExists`] when this machine already runs a demo, and [`Error::SpaceBusy`]
/// when a drover, watcher, or worker is live in the demo space. Returns [`Error::NoTemplate`] when
/// `hc` has no template a demo needs, and [`Error::DemoDroverEnded`] when the drover ends before it
/// takes its task. Returns [`Error::DemoOption`] for an option this demo can't take, and
/// [`Error::EngineersCommand`] for a setting given in an agent's terminal. Returns
/// [`Error::State`] when the demo's folder, repository, or state can't be
/// made, and passes on what `hc` reports when it fails.
pub fn start(
    hc: &impl Hc,
    root: &Path,
    options: Options<'_>,
    at: u64,
    init_repo: impl Fn(&Path) -> io::Result<()>,
    wait: impl FnMut(u32) -> bool,
    out: &mut impl Write,
) -> anyhow::Result<Started> {
    options.check()?;
    if !options.set.is_empty() {
        roles::check(hc, Command::DemoSet, None)?;
    }
    let space_id = demo_space(options.fake).to_string();
    let own = Space::own(root, &space_id)?;
    let folder = demo_folder(root);
    // `demo.json` and a fake agent's scenario are JSON, which holds a path as text.
    if folder.to_str().is_none() {
        return Err(Error::State {
            source: io::Error::new(
                io::ErrorKind::InvalidInput,
                "its path isn't Unicode, and a demo records it as text",
            ),
            path: folder,
        }
        .into());
    }
    if let Some(running) = recorded(root)? {
        return Err(Error::DemoExists {
            space: running.space,
        }
        .advise(END_DEMO));
    }
    // A demo whose record is gone still has its terminals, and both demos keep their files
    // in `demo/`.
    if let Some((space, _)) = live_demo_terminal(hc)? {
        return Err(Error::DemoExists {
            space: space.to_string(),
        }
        .advise(END_DEMO));
    }
    if let Some((role, address)) = busy(hc, &space_id)? {
        return Err(Error::SpaceBusy {
            space: space_id,
            role: role.as_str().to_string(),
            address,
        }
        .advise("stop that terminal or close the space, then run `heelr demo` again"));
    }
    require_template(hc, drover_template(options.fake))?;
    require_template(hc, worker_template(options.fake))?;
    // The watcher reviews each run, and a reviewer that can't start would hold the demo.
    require_template(hc, reviewer_template(options.fake))?;
    require_template(hc, verifier_template(options.fake))?;
    // `heelr demo end` starts one, on what the demo learned.
    require_template(hc, reflector_template(options.fake))?;

    let demo = Demo {
        space: space_id,
        folder,
        at,
        fake: options.fake,
    };
    claim(root, &demo)?;
    let made = make(hc, root, &own, &demo, options, init_repo, wait, out);
    if made.is_err() {
        // Half a demo would hide the space's own state for nothing, and a terminal of
        // it that outlived the state could only be stopped by hand.
        let stop = || stop(hc, &demo.space, Some(&demo.label()));
        // A full disk can refuse the hold, and the terminals must still go before their state.
        if halt(&Space::of_demo(root), at, stop).is_err() {
            let _ = stop();
        }
        let _ = remove(root, std::slice::from_ref(&own));
    }
    made
}

/// A live drover, watcher, or worker in `space`, with its terminal. `None` when it has none.
fn busy(hc: &impl Hc, space: &str) -> anyhow::Result<Option<(Role, String)>> {
    let terminals = live_terminals(hc, space)?;
    Ok([Role::Drover, Role::Watch]
        .into_iter()
        .find_map(|role| {
            let address = up::with_role(&terminals, &role)?;
            Some((role, address))
        })
        .or_else(|| {
            // A worker outlives its drover, and its reports would land in the demo's state.
            let worker = terminals
                .iter()
                .find(|detail| detail.labels.contains_key(RUN_LABEL))?;
            Some((Role::Worker, worker.address.clone()))
        }))
}

/// Records `demo` as the one this machine runs. Only one of two commands that start at
/// the same moment creates the file, and the other is refused.
fn claim(root: &Path, demo: &Demo) -> anyhow::Result<()> {
    let path = record(root);
    let failed = |source| Error::State {
        path: path.clone(),
        source,
    };
    fs::create_dir_all(demo_folder(root)).map_err(failed)?;
    let created = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path);
    match created {
        Ok(mut file) => {
            let pointer =
                serde_json::to_string(demo).expect("a demo should always serialise as JSON");
            Ok(file.write_all(pointer.as_bytes()).map_err(failed)?)
        }
        Err(error) if error.kind() == io::ErrorKind::AlreadyExists => Err(Error::DemoExists {
            space: recorded(root)?.map_or_else(|| demo.space.clone(), |running| running.space),
        }
        .advise(END_DEMO)),
        Err(source) => Err(failed(source).into()),
    }
}

/// Runs `stop`, which lists and stops a demo's terminals, while no command can start a watcher on
/// its `state`. When it fails, what's still live can have its watcher back.
fn halt<T>(state: &Space, at: u64, stop: impl FnOnce() -> anyhow::Result<T>) -> anyhow::Result<T> {
    // It ends with this function, because Windows can't move a folder with an open file in it.
    let _lock = up::lock(state)?;
    let was_held = state.watcher_down().exists();
    up::hold(state, at)?;
    let stopped = stop();
    if stopped.is_err() && !was_held {
        let _ = up::release(state);
    }
    stopped
}

/// Stops the live terminals in `space` of the demo labelled `only`, or of any, and returns their
/// addresses: the watcher first, then the drover, and never the one this runs in.
fn stop(hc: &impl Hc, space: &str, only: Option<&str>) -> anyhow::Result<Vec<String>> {
    let ended = |address: &str| {
        hc.terminal(address)
            .map_or(true, |detail| detail.is_finished())
    };
    let mut stopped = Vec::new();
    let mut failed = None;
    let mut terminals: Vec<Detail> = hc
        .terminals_in_space(space)?
        .iter()
        .filter_map(|listed| hc.terminal(&listed.address).ok())
        .collect();
    terminals.sort_by_key(|detail| {
        let is = |role| detail.has_role(&role);
        (!is(Role::Watch), !is(Role::Drover))
    });
    for detail in terminals {
        let address = detail.address.clone();
        let of_demo = detail
            .labels
            .get(DEMO_LABEL)
            .is_some_and(|label| only.is_none_or(|only| label == only));
        let own = hc.own_address() == Some(address.as_str());
        if !of_demo || own || detail.is_finished() {
            continue;
        }
        match hc.kill(&address) {
            Ok(()) => stopped.push(address),
            Err(_) if ended(&address) => {}
            Err(error) => {
                failed.get_or_insert(error);
            }
        }
    }
    failed.map_or(Ok(stopped), |error| Err(error.into()))
}

/// Everything `start` does once it knows the demo can run.
#[expect(clippy::too_many_arguments, reason = "the arguments of `start`")]
fn make(
    hc: &impl Hc,
    root: &Path,
    own: &Space,
    demo: &Demo,
    options: Options<'_>,
    init_repo: impl Fn(&Path) -> io::Result<()>,
    mut wait: impl FnMut(u32) -> bool,
    out: &mut impl Write,
) -> anyhow::Result<Started> {
    // The Herdr app calls a space it wasn't given a name for after the folder of the
    // space's first terminal, so the repository's folder has the space's id.
    let repo = demo.folder.join(&demo.space);
    let page = demo.folder.join("progress.html");
    let pointer = serde_json::to_string(demo).expect("a demo should always serialise as JSON");

    init_repo(&repo).map_err(|source| Error::State {
        path: repo.clone(),
        source,
    })?;
    write_whole(&own.demo_pointer(), &pointer)?;
    // From here every command reads the demo's state for this space.
    let space = Space::new(root, &demo.space)?;
    let route = if demo.fake {
        let briefs = demo.folder.join("fake");
        for (path, script) in fake_scripts(&demo.folder, &briefs) {
            write_whole(&path, &script)?;
        }
        fake_route(&briefs)
    } else {
        route(
            &repo,
            &demo.folder,
            &works(options.tasks),
            options.named.map(|(playbook, _)| playbook),
        )
    };
    write_whole(&space.route(), &route)?;

    if !options.set.is_empty() {
        let changes: Vec<_> = options
            .set
            .iter()
            .map(|(key, value)| (*key, Some(value.clone())))
            .collect();
        let place = Place::session(&space);
        settings::write(hc, Command::DemoSet, &place, &changes, demo.at)?;
    }

    report::turn_on(hc, root, Some(&demo.space), demo.at)?;
    publish_file::set(hc, root, Some(&demo.space), &page, demo.at)?;
    if options.artifact {
        publish_artifact::change(hc, root, Some(&demo.space), Change::On, demo.at)?;
    }

    let extras = Extras {
        playbook: options.named.map(|(playbook, _)| playbook),
        reviewers: options.named.map_or(&[], |(_, reviewers)| reviewers),
        default: None,
        labels: vec![(DEMO_LABEL.to_string(), demo.label())],
        cwd: Some(repo.clone()),
        opening: OPENING,
        prompt: None,
        fake: demo.fake,
        watcher_only: false,
        settings: options.settings,
    };
    let up = up::up_with(hc, root, &demo.space, options.heelr, options.debug, &extras)?;

    let mut task_sent = up.task_sent;
    if let (false, Some(task)) = (task_sent, &up.task) {
        let _ = writeln!(
            out,
            "the drover in terminal {} is waiting for an answer, most likely whether you trust {}: answer it in that terminal, and the demo carries on",
            up.address,
            repo.display()
        );
        let mut looks = 0;
        task_sent = loop {
            looks += 1;
            if !wait(looks) {
                break false;
            }
            let drover = hc.terminal(&up.address)?;
            if drover.is_finished() {
                return Err(Error::DemoDroverEnded {
                    address: up.address,
                }
                .advise("run `heelr demo` again"));
            }
            // An agent reports nothing until it's ready, and `blocked` while it asks.
            let ready = drover
                .status
                .is_some_and(|reported| reported.state != AgentState::Blocked);
            if ready && hc.send(&up.address, task).is_ok() {
                break true;
            }
        };
    }

    Ok(Started {
        schema: SCHEMA,
        space: demo.space.clone(),
        folder: demo.folder.clone(),
        repo,
        page,
        drover: up.address,
        watcher: up.watcher,
        task_sent,
        artifact: options.artifact,
        fake: demo.fake,
        line: line_of(demo, false),
    })
}

/// The demo's own copy of `demo.json`, which says which space a demo runs in when that
/// space's file was never written.
fn record(root: &Path) -> PathBuf {
    demo_folder(root).join("demo.json")
}

/// The first live terminal a demo started in either demo space, with its space. The
/// terminal this runs in doesn't count, because `heelr demo end` leaves it alone.
fn live_demo_terminal(hc: &impl Hc) -> anyhow::Result<Option<(&'static str, String)>> {
    for space in DEMO_SPACES {
        let found = live_terminals(hc, space)?.into_iter().find(|detail| {
            detail.labels.contains_key(DEMO_LABEL)
                && hc.own_address() != Some(detail.address.as_str())
        });
        if let Some(detail) = found {
            return Ok(Some((space, detail.address)));
        }
    }
    Ok(None)
}

/// The demo this machine runs. `None` when it runs none.
fn recorded(root: &Path) -> anyhow::Result<Option<Demo>> {
    Ok(read_demo(&record(root))?)
}

/// Removes the demo's folder, the file that points each of the spaces `owns` at the demo,
/// and each space's own state folder when that leaves it empty. The demo's folder is always
/// `demo/` in the state folder, whatever a `demo.json` says. Its record goes after the rest
/// of it, so a removal that fails part way can run again and still knows the demo.
fn remove(root: &Path, owns: &[Space]) -> anyhow::Result<()> {
    let gone = |result: io::Result<()>, path: &Path| match result {
        Err(source) if source.kind() != io::ErrorKind::NotFound => Err(Error::State {
            path: path.to_path_buf(),
            source,
        }),
        _ => Ok(()),
    };
    let folder = demo_folder(root);
    let record = record(root);
    for name in names(&folder)? {
        let path = folder.join(name);
        if path == record {
            continue;
        }
        let removed = if path.is_dir() {
            fs::remove_dir_all(&path)
        } else {
            fs::remove_file(&path)
        };
        gone(removed, &path)?;
    }
    for own in owns {
        let pointer = own.demo_pointer();
        gone(fs::remove_file(&pointer), &pointer)?;
        // The demo's space is the demo's alone, so its folder goes too, unless someone has
        // since kept state of their own there.
        let _ = fs::remove_dir(own.dir());
    }
    Ok(gone(fs::remove_dir_all(&folder), &folder)?)
}

/// Makes the demo's repository in `repo`: one commit on `main` that holds a README, a
/// `.heelr.json`, and the [`sample`] files as they are before a worker changes them. It has
/// no remote. It runs `git`, so the commit carries the engineer's own name.
///
/// # Errors
///
/// Returns the I/O error when a file or folder can't be written, `git` can't start, or a `git` step
/// exits with a failure.
pub fn init_repo(repo: &Path) -> io::Result<()> {
    fs::create_dir_all(repo)?;
    fs::write(
        repo.join("README.md"),
        "# Heelr demo\n\nA Heelr demo made this repository. `heelr demo end` removes it.\n",
    )?;
    // One check, so `heelr run deliver` has something to run. It passes unless a tracked
    // file gains a whitespace error, and no shell reads it, so it runs on every platform.
    fs::write(
        repo.join(checks::FILE),
        "{\n  \"checks\": [[\"git\", \"diff\", \"--check\"]]\n}\n",
    )?;
    let mut add = vec!["add", "README.md", checks::FILE];
    for sample in sample::all() {
        let Some(text) = sample.before else { continue };
        // Git and every platform's file calls take `/` between a path's parts.
        let file = repo.join(sample.path);
        if let Some(folder) = file.parent() {
            fs::create_dir_all(folder)?;
        }
        fs::write(file, text)?;
        add.push(sample.path);
    }
    let steps: [&[&str]; 3] = [
        &["init", "--quiet", "--initial-branch", "main"],
        &add,
        &["commit", "--quiet", "--message", "chore: start the demo"],
    ];
    for args in steps {
        let status = checks::in_folder("git", repo).args(args).status()?;
        if !status.success() {
            return Err(io::Error::other(format!(
                "`git {}` failed in {}",
                args.join(" "),
                repo.display()
            )));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests;
