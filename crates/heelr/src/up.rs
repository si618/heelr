//! `heelr up`: starts a space's drover and its watcher, unless the space already has them.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::demo;
use crate::demo::kept::newest_reflected;
use crate::error::Error;
use crate::hc::{
    DEMO_LABEL, DONE_LABEL, Detail, Hc, Launch, Parent, ROLE_LABEL, RUN_LABEL, Role, SPACE_LABEL,
    drover_template, live_terminals, require_template, space_name, space_of, space_shown,
    task_not_sent,
};
use crate::playbook::{self, Playbook};
use crate::profile::{self, Runs};
use crate::reflect::reflector::{self, Unfinished, show_command};
use crate::reflect::suggestions;
use crate::reviewers::{self, ReviewerFile};
use crate::roles::Command;
use crate::run;
use crate::settings::{self, Key, Levels, Place, Value};
use crate::skills::Skills;
use crate::state::{Demo, Space, write_whole};

mod watcher;

pub use watcher::{Revival, Revived, STUCK_MS, revive, revive_from};
pub(crate) use watcher::{hold, lock, release};
use watcher::{remember_debug, start_watcher};

/// What `heelr up` found or did.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Up {
    pub space: String,
    /// The name the Herdr app shows for the space. `None` when no live terminal is in one of
    /// the app's tabs.
    pub space_name: Option<String>,
    /// The drover's terminal.
    pub address: String,
    /// False when the space already had a live drover, which is left as it was.
    pub started: bool,
    /// The route the drover was pointed at. It might not exist yet.
    pub route: PathBuf,
    /// The space's copy of its playbook, when a drover started now was pointed at one.
    pub playbook: Option<PathBuf>,
    /// The reviewers that each round of a review in the space starts, when a drover started
    /// now has a playbook. Each is an agent session for every round, so the engineer is
    /// told how many the playbook costs.
    pub reviewers: Vec<String>,
    /// The task a drover started now was given, for whoever has to send it again.
    #[serde(skip)]
    pub task: Option<String>,
    /// Whether the task reached a drover started now. Always true for one already running.
    pub task_sent: bool,
    /// The engineer's first request to the drover, from `--prompt`, as the task gives it.
    pub prompt: Option<String>,
    /// Whether the prompt reached a drover started now, in its task. False when the task
    /// wasn't sent, and for a drover that was already running, which has its task, so the
    /// engineer types the request to it instead. False without a prompt.
    pub prompt_sent: bool,
    pub reason: Option<String>,
    /// The watcher's terminal.
    pub watcher: String,
    /// False when the space already had a live watcher, which is left as it was.
    pub watcher_started: bool,
    /// The ids of the suggestions the engineer hasn't been shown, the oldest first.
    pub suggestions: Vec<String>,
    /// The ids of the suggestions the engineer hasn't been shown of the newest demo that ended
    /// and has a reflection, the oldest first.
    pub demo_suggestions: Vec<String>,
    /// The last reflection, when its reflector didn't finish.
    pub unfinished: Option<Unfinished>,
    /// What the engineer reads of the settings levels: the news reading them posted, of
    /// each change since the space's last-seen copies, or why they couldn't be read.
    pub settings: Vec<String>,
}

/// What `heelr up` prints: [`Up`], with what it found of the skills the space's playbook
/// names. A skill the drover's agent can't load is a warning, and `up` still starts it.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct WithSkills {
    #[serde(flatten)]
    pub up: Up,
    /// `None` when the space has no playbook, or it names no skill.
    pub skills: Option<Skills>,
    /// What fixes each skill the agent can't load.
    pub skills_fix: Option<String>,
}

impl WithSkills {
    /// `up` with `skills`, and their fix, which names Claude Code's config folder `config`.
    pub fn new(up: Up, skills: Option<Skills>, config: Option<&Path>) -> Self {
        let skills_fix = skills.as_ref().and_then(|skills| skills.fix(config));
        Self {
            up,
            skills,
            skills_fix,
        }
    }

    /// The result as a person reads it in a terminal. It says nothing of skills the agent
    /// can load.
    pub fn to_text(&self) -> String {
        let mut text = self.up.to_text();
        match &self.skills {
            Some(skills @ Skills::Skipped { .. }) => {
                let _ = write!(text, "\n{}", skills.summary());
            }
            Some(skills) if skills.warns() => {
                let _ = write!(text, "\nwarning: {}", skills.summary());
                if let Some(fix) = &self.skills_fix {
                    let _ = write!(text, "\n  fix: {fix}");
                }
            }
            _ => {}
        }
        text
    }
}

impl Up {
    /// The result as a person reads it in a terminal.
    pub fn to_text(&self) -> String {
        let space = space_shown(&self.space, self.space_name.as_deref());
        let mut text = if self.started {
            format!(
                "started the drover for space {space} in terminal {}",
                self.address
            )
        } else {
            format!(
                "space {space} already has a drover, in terminal {}",
                self.address
            )
        };
        if let Some(playbook) = &self.playbook {
            let _ = write!(text, "\nits playbook is in {}", playbook.display());
        }
        if !self.reviewers.is_empty() {
            let count = match self.reviewers.len() {
                1 => "1 reviewer".to_string(),
                more => format!("{more} reviewers"),
            };
            let _ = write!(
                text,
                "\neach round of a review starts {count}, `{}`: each is an agent session, in every round of every run's review",
                self.reviewers.join("`, `")
            );
        }
        if self.watcher_started {
            let _ = write!(text, "\nstarted its watcher in terminal {}", self.watcher);
        }
        if self.prompt.is_some() && !self.started {
            let _ = write!(
                text,
                "\nwarning: the prompt wasn't sent: the drover already has its task, so type the request in terminal {}",
                self.address
            );
        }
        if !self.task_sent {
            // What to do is indented under the warning, as the skills check's `fix:` is, so
            // the panel shows it with the warning.
            text.push_str("\nwarning: ");
            text.push_str(
                &task_not_sent(&self.address, self.reason.as_deref()).replace('\n', "\n  "),
            );
        }
        for (ids, from, show) in [
            (&self.suggestions, "", show_command(&self.space)),
            (
                &self.demo_suggestions,
                " from your last demo",
                "heelr reflect show --demo".to_string(),
            ),
        ] {
            let (many, wait, them) = match ids.len() {
                0 => continue,
                1 => ("1 suggestion".to_string(), "waits", "it"),
                n => (format!("{n} suggestions"), "wait", "them"),
            };
            let _ = write!(
                text,
                "\n{many}{from} {wait} for you, {}: `{show}` prints {them}",
                ids.join(", ")
            );
        }
        for line in &self.settings {
            let _ = write!(text, "\nsettings: {line}");
        }
        if let Some(Unfinished { n, learnings }) = &self.unfinished {
            let _ = write!(
                text,
                "\nthe reflector of reflection {n} didn't finish{}",
                match learnings {
                    0 => String::new(),
                    1 => ", so 1 learning is unread, and the next reflection covers it".to_string(),
                    many => format!(
                        ", so {many} learnings are unread, and the next reflection covers them"
                    ),
                }
            );
        }
        text
    }
}

/// Starts the drover and the watcher for `space`, or for the space this runs in. A space
/// has one of each, so a live one is reported and left as it was. Neither has a parent
/// terminal, so closing the terminal that ran `heelr up` doesn't end them. `heelr` is the
/// program the watcher runs, which is this one, and `debug` starts that watcher with
/// `--debug`.
///
/// # Errors
///
/// Returns [`Error::NoSpace`] when no space is named and this doesn't run in one, and
/// [`Error::Paused`] or [`Error::DemoRunning`] when the space can't start a drover now. Returns
/// [`Error::NoTemplate`] when `hc` has no template for a terminal it starts, [`Error::State`] when
/// the space's state can't be read or written, and the error `hc` reports when it fails.
pub fn up(
    hc: &impl Hc,
    root: &Path,
    space: Option<&str>,
    heelr: &Path,
    debug: bool,
) -> anyhow::Result<Up> {
    up_with_options(hc, root, space, heelr, debug, &Options::default())
}

/// `output`, with a line after it when the space this runs in has a live drover or herd
/// and no watcher, and this started one or failed to. `heelr` is the program the watcher
/// runs, and `at` is now.
pub fn with_revived(hc: &impl Hc, root: &Path, heelr: &Path, at: u64, output: String) -> String {
    match revive(hc, root, None, heelr, at) {
        Some(revived) => format!("{output}\n{}", revived.line),
        None => output,
    }
}

/// A playbook and the reviewers it names, which [`reviewers::of_playbook`] reads.
pub type Named<'a> = (&'a Playbook, &'a [ReviewerFile]);

/// Reads the default playbook and the reviewers it names. `up` calls it only for a space
/// that gets the default, so a default that can't be read stops no other space.
pub type ReadDefault<'a> = &'a dyn Fn() -> anyhow::Result<(Playbook, Vec<ReviewerFile>)>;

/// What the engineer gave `heelr up` beyond the space.
#[derive(Default)]
pub struct Options<'a> {
    /// The space's playbook from now on. A space with a live drover refuses one.
    pub named: Option<Named<'a>>,
    /// Reads the default playbook, which a space gets when its drover starts, when the
    /// engineer named none and the space has none.
    pub default: Option<ReadDefault<'a>>,
    /// The engineer's first request, which the task of a drover started now ends with. A
    /// drover that's already running has its task, so it doesn't get it.
    pub prompt: Option<&'a str>,
    /// The settings `heelr up --set` gives the space's own level, before anything starts.
    pub set: &'a [(Key, Value)],
    /// The engineer's settings file, which the space reads as its user level.
    pub settings: Option<&'a Path>,
    /// The folder a drover and a watcher started now start in. `None` is the folder this
    /// program runs in. A mod runs the CLI in the machine's home folder, so the panel names
    /// the folder where the space's new terminals start.
    pub folder: Option<&'a Path>,
}

/// [`up`], with the playbook and the first request in `options`.
///
/// # Errors
///
/// Returns [`Error::NoSpace`] when no space is named and this doesn't run in one, and
/// [`Error::Paused`] or [`Error::DemoRunning`] when the space can't start a drover now. Returns
/// [`Error::NoTemplate`] when `hc` has no template for a terminal it starts, [`Error::State`] when
/// the space's state can't be read or written, and the error `hc` reports when it fails.
///
/// Also returns [`Error::PlaybookDrover`] when a playbook is named for a space with a live drover,
/// [`Error::NoStartFolder`] when `options.folder` isn't there, [`Error::NoDemo`] when the space's
/// demo ends as this runs, and the error a setting in `options.set` is refused with.
pub fn up_with_options(
    hc: &impl Hc,
    root: &Path,
    space: Option<&str>,
    heelr: &Path,
    debug: bool,
    options: &Options<'_>,
) -> anyhow::Result<Up> {
    let named = options.named;
    let space_id = space_of(hc, space)?;
    let own = Space::new(root, &space_id)?;
    // Checked again under the lock in `up_with`. This one refuses before a setting is written.
    crate::pause::refuse_while_paused(&own, &space_id, "start a drover")?;
    if let Some(demo) = own.demo() {
        let has_drover = with_role(&live_terminals(hc, &space_id)?, &Role::Drover).is_some();
        let asks_more = named.is_some() || options.prompt.is_some() || !options.set.is_empty();
        if !has_drover || asks_more {
            return Err(refuse_in_demo(hc, demo)?);
        }
        // `heelr down` ended the demo's watcher alone, so this starts it as the demo does.
        let extras = Extras {
            labels: vec![(DEMO_LABEL.to_string(), demo.label())],
            cwd: Some(own.dir().to_path_buf()),
            watcher_only: true,
            ..Extras::default()
        };
        return up_with(hc, root, &space_id, heelr, debug, &extras);
    }
    // Only the engineer seeds a space's settings, so a refusal starts nothing.
    if !options.set.is_empty() {
        let changes: Vec<(Key, Option<Value>)> = options
            .set
            .iter()
            .map(|(key, value)| (*key, Some(value.clone())))
            .collect();
        settings::write(
            hc,
            Command::UpSet,
            &Place::session(&own),
            &changes,
            run::now(),
        )?;
    }
    let extras = Extras {
        playbook: named.map(|(playbook, _)| playbook),
        reviewers: named.map_or(&[], |(_, reviewers)| reviewers),
        default: options.default,
        prompt: options.prompt,
        settings: options.settings,
        cwd: options.folder.map(Path::to_path_buf),
        ..Extras::default()
    };
    up_with(hc, root, &space_id, heelr, debug, &extras)
}

/// Why `heelr up` starts no drover in a space that runs `demo`: only the demo itself does.
fn refuse_in_demo(hc: &impl Hc, demo: &Demo) -> anyhow::Result<anyhow::Error> {
    let line = demo::line(hc, demo)?;
    let what = "start a drover";
    Ok(Error::DemoRunning { what, line }.into())
}

/// The folder the watcher starts in, from the one `up` was given, `cwd`. A folder that
/// isn't there refuses a drover about to start, so its agent never starts in a folder the
/// engineer didn't name. Beside a live drover only the watcher can start, so it starts in
/// the folder this runs in, and the space isn't held down by a folder it doesn't need.
fn start_folder(cwd: Option<&Path>, drover_live: bool) -> anyhow::Result<Option<PathBuf>> {
    match cwd {
        Some(folder) if !folder.is_dir() && drover_live => Ok(None),
        Some(folder) if !folder.is_dir() => Err(Error::NoStartFolder {
            folder: folder.to_path_buf(),
        }
        .into()),
        cwd => Ok(cwd.map(Path::to_path_buf)),
    }
}

/// [`up`], with `playbook` as the space's playbook from now on, and `reviewers` as the
/// reviewers it names, which [`reviewers::of_playbook`] reads. A space with a live drover
/// refuses a playbook.
///
/// # Errors
///
/// Returns the errors [`up_with_options`] does. A playbook named for a space with a live drover
/// returns [`Error::PlaybookDrover`].
pub fn up_with_playbook(
    hc: &impl Hc,
    root: &Path,
    space: Option<&str>,
    heelr: &Path,
    debug: bool,
    playbook: Option<&Playbook>,
    reviewers: &[ReviewerFile],
) -> anyhow::Result<Up> {
    let options = Options {
        named: playbook.map(|playbook| (playbook, reviewers)),
        ..Options::default()
    };
    up_with_options(hc, root, space, heelr, debug, &options)
}

/// What a demo changes about the terminals `up` starts.
#[derive(Default)]
pub(crate) struct Extras<'a> {
    /// The playbook to copy into the space before its drover starts.
    pub playbook: Option<&'a Playbook>,
    /// Reads the default playbook, which a space with no playbook of its own gets when its
    /// drover starts. A demo has none.
    pub default: Option<ReadDefault<'a>>,
    /// The reviewers the playbook names, to copy into the space with it.
    pub reviewers: &'a [ReviewerFile],
    /// Labels for the drover's terminal and the watcher's, on top of their own.
    pub labels: Vec<(String, String)>,
    /// The folder the drover and the watcher start in. `None` is the folder this program
    /// runs in.
    pub cwd: Option<PathBuf>,
    /// What the drover's task opens with.
    pub opening: &'static str,
    /// The engineer's first request, which the drover's task ends with. A demo has none.
    pub prompt: Option<&'a str>,
    /// Whether the drover's agent is a fake agent, which needs no model.
    pub fake: bool,
    /// Whether to refuse when the drover ended meanwhile: the engineer restarts a demo's watcher.
    pub watcher_only: bool,
    /// The engineer's settings file, which the space reads as its user level. A demo reads
    /// only the models of it, and how a diff looks.
    pub settings: Option<&'a Path>,
}

/// The task a drover starts with. `space_name` is the name the Herdr app shows for the space.
/// Two spaces can share a name, so the task tells the drover to pass the id to `--space` and
/// to give the id with the name when it names the space to the engineer. `playbook` is the space's copy of its playbook. `runs` are the space's live
/// runs, each with its worker's terminal. A space that has some had a drover before, so the
/// task says where the new one finds what the last one planned. `prompt` is the engineer's
/// first request, which the task ends with, after a line that marks it as theirs.
#[expect(clippy::too_many_arguments, reason = "each is a part of the task")]
fn drover_task(
    opening: &str,
    space_id: &str,
    space_name: Option<&str>,
    route: &Path,
    playbook: Option<&Path>,
    runs: &[(String, String)],
    briefs: &Path,
    news_wait: Option<&str>,
    prompt: Option<&str>,
) -> String {
    let space = match space_name {
        Some(name) => format!("{name} (`{space_id}`)"),
        None => format!("`{space_id}`"),
    };
    let mut task = format!(
        "{opening}Your space is {space}. Its route is in {}.",
        route.display()
    );
    if let Some(playbook) = playbook {
        let _ = write!(
            task,
            " Its playbook is in {}. Read it before you plan.",
            playbook.display()
        );
    }
    if space_name.is_some() {
        let _ = write!(
            task,
            " Pass `{space_id}` to `--space`, never the name, and give the id with the name when you name the space to the engineer."
        );
    }
    if !runs.is_empty() {
        let listed: Vec<String> = runs
            .iter()
            .map(|(run, address)| format!("`{run}` in terminal {address}"))
            .collect();
        let _ = write!(
            task,
            " You take over from a drover that ended, and its runs are live: {}. Each run's brief is in {}, named after the run. Read them before you ask the engineer anything, and don't start those runs again.",
            listed.join(", "),
            briefs.display()
        );
    }
    if let Some(news_wait) = news_wait {
        let _ = write!(task, " {news_wait}");
    }
    if let Some(prompt) = prompt {
        let _ = write!(
            task,
            "\n\nThe engineer's first request follows, from `heelr up --prompt`. Start on it as you would on a message they type to you.\n\n{prompt}"
        );
    }
    task
}

/// The address of the first of `terminals` that Heelr started as `role`.
pub(crate) fn with_role(terminals: &[Detail], role: &Role) -> Option<String> {
    terminals
        .iter()
        .find(|detail| detail.has_role(role))
        .map(|detail| detail.address.clone())
}

/// The runs among `terminals` that `space` holds a brief for, each with its worker's
/// terminal. A demo keeps its own briefs, so a run from before the demo isn't one of its
/// runs. A label that isn't a run's name names no brief.
fn live_runs(terminals: &[Detail], space: &Space) -> Vec<(String, String)> {
    terminals
        .iter()
        .filter_map(|detail| Some((detail.labels.get(RUN_LABEL)?, &detail.address)))
        .filter(|(run, _)| run::check_name(run).is_ok() && space.brief(run).is_file())
        .map(|(run, address)| (run.clone(), address.clone()))
        .collect()
}

/// [`up`] for the space with the id `space_id`, whether or not it runs a demo.
pub(crate) fn up_with(
    hc: &impl Hc,
    root: &Path,
    space_id: &str,
    heelr: &Path,
    debug: bool,
    extras: &Extras<'_>,
) -> anyhow::Result<Up> {
    let space_id = space_id.to_string();
    let folder = Space::new(root, &space_id)?;
    let route = folder.route();
    // Held until this returns, after the drover has started, so `heelr down` and a command
    // that starts the watcher run wholly before or after it, and the terminals it lists
    // decide both the drover and the watcher.
    let _held = lock(&folder)?;
    // Under the lock, as `heelr pause` lists the space's agents under it, so a pause either
    // refuses this drover or finds it and stops it.
    crate::pause::refuse_while_paused(&folder, &space_id, "start a drover")?;
    // Everything is read before anything starts, so a failure leaves the space as it was.
    let terminals = live_terminals(hc, &space_id)?;
    // The engineer's own terminal is in one of the app's tabs, so the space's name is known
    // before the drover's terminal exists.
    let space_name = space_name(&terminals);
    let suggestions: Vec<String> = suggestions::waiting(&folder)?
        .into_iter()
        .map(|suggestion| suggestion.id)
        .collect();
    // A demo that ended is no part of this space, so one that can't be read stops nothing.
    let demo_suggestions: Vec<String> = newest_reflected(root)
        .ok()
        .flatten()
        .and_then(|kept| suggestions::waiting(&kept).ok())
        .unwrap_or_default()
        .into_iter()
        .map(|suggestion| suggestion.id)
        .collect();
    let unfinished = reflector::unfinished(&folder, &terminals)?;
    let reads = folder
        .clone()
        .with_settings(extras.settings.map(Path::to_path_buf));
    let (settings, levels) = settings_lines(&reads);
    let drover = with_role(&terminals, &Role::Drover);
    let template = drover_template(extras.fake);
    // The demo can end after the caller's check, and the space then reads as one with no demo.
    if drover.is_none() && extras.watcher_only {
        return Err(match folder.demo() {
            Some(demo) => refuse_in_demo(hc, demo)?,
            None => Error::NoDemo.into(),
        });
    }
    match (&drover, extras.playbook) {
        // A drover reads its playbook once, so a live one would never see a new playbook.
        (Some(address), Some(_)) => {
            return Err(Error::PlaybookDrover {
                address: address.clone(),
            }
            .advise(
                "end the drover with `heelr down --drover`, then run `heelr up --playbook` again",
            ));
        }
        (Some(_), None) => {}
        (None, _) => require_template(hc, template)?,
    }
    let runs = match &drover {
        Some(_) => Runs::default(),
        None => settings::runs_in(&reads, Key::ModelsDrover, extras.cwd.as_deref(), &levels)?,
    };
    let watcher_cwd = start_folder(extras.cwd.as_deref(), drover.is_some())?;
    // A `heelr down --drover` whose kill failed leaves the drover live with `heelr.done`,
    // and with it a later end of this drover would be no news.
    let marked = terminals
        .iter()
        .filter(|detail| detail.has_role(&Role::Drover) && detail.labels.contains_key(DONE_LABEL));
    for detail in marked {
        hc.label(&detail.address, DONE_LABEL, "")?;
    }
    // It's written before anything starts, so a copy that can't be written starts nothing.
    // The space keeps a copy, so a drover that takes over reads what the last one read, and
    // a later edit to the playbook doesn't change work that's under way.
    // The reviewers a round starts are the ones the space's copy of the playbook names, so
    // their copies are written first, and the last playbook's are gone before then.
    // A space that has none gets the default when its drover starts, so every space's
    // reviewers come from a playbook the engineer can read and change.
    // The default is read only here, so one that names a reviewer that's gone stops no
    // space that keeps a playbook of its own.
    let default = match extras.default {
        Some(read)
            if extras.playbook.is_none() && drover.is_none() && !folder.playbook().is_file() =>
        {
            Some(read()?)
        }
        _ => None,
    };
    let chosen = extras
        .playbook
        .map(|playbook| (playbook, extras.reviewers))
        .or(default
            .as_ref()
            .map(|(playbook, reviewers)| (playbook, reviewers.as_slice())));
    if let Some((playbook, named)) = chosen {
        // The new copies and the playbook are written before the last playbook's copies
        // go, so a write that fails leaves the space with the reviewers its playbook names.
        for reviewer in named {
            write_whole(&folder.reviewer_file(&reviewer.name), &reviewer.text)?;
        }
        write_whole(&folder.playbook(), &playbook.text)?;
        let copies = folder.reviewer_file("any");
        if let Some(copies) = copies.parent() {
            for (name, path) in playbook::files(copies)? {
                if named.iter().any(|reviewer| reviewer.name == name) {
                    continue;
                }
                std::fs::remove_file(&path).map_err(|source| Error::State { path, source })?;
            }
        }
    }
    // Read before anything starts, so a copy that names what's no reviewer starts nothing.
    let reviewers: Vec<String> = if folder.playbook().is_file() {
        reviewers::of_space(&folder)?
            .into_iter()
            .map(|reviewer| reviewer.name().to_string())
            .collect()
    } else {
        Vec::new()
    };
    // A request of blank lines asks nothing.
    let prompt = extras
        .prompt
        .map(str::trim)
        .filter(|prompt| !prompt.is_empty())
        .map(String::from);
    // `heelr up` undoes `heelr down`, so a watcher that ends from now on is started again,
    // with `--debug` as this one has it or not.
    release(&folder)?;
    remember_debug(&folder, debug)?;
    // The watcher starts first, so it sees the drover start.
    let (watcher, watcher_started) = match with_role(&terminals, &Role::Watch) {
        Some(address) => (address, false),
        None => {
            let watcher_extras = Extras {
                labels: extras.labels.clone(),
                cwd: watcher_cwd,
                ..Extras::default()
            };
            let watcher = start_watcher(hc, &space_id, heelr, debug, &watcher_extras)?;
            (watcher.address, watcher.started)
        }
    };
    if let Some(address) = drover {
        return Ok(Up {
            space: space_id,
            space_name,
            address,
            started: false,
            route,
            playbook: None,
            reviewers: Vec::new(),
            task: None,
            task_sent: true,
            prompt,
            prompt_sent: false,
            reason: None,
            watcher,
            watcher_started,
            suggestions,
            demo_suggestions,
            unfinished,
            settings,
        });
    }

    // A playbook with nothing after its front matter, as the default, has nothing for a
    // drover to read.
    let playbook = Some(folder.playbook()).filter(|path| {
        std::fs::read_to_string(path).is_ok_and(|text| !playbook::body(&text).is_empty())
    });
    let task = drover_task(
        extras.opening,
        &space_id,
        space_name.as_deref(),
        &route,
        playbook.as_deref(),
        &live_runs(&terminals, &folder),
        &folder.briefs(),
        profile::named(&runs.agent)
            .filter(|_| !extras.fake)
            .and_then(|profile| profile.news_wait),
        prompt.as_deref(),
    );
    let started = hc.start(&Launch {
        template: template.to_string(),
        task: task.clone(),
        labels: [
            (SPACE_LABEL.to_string(), space_id.clone()),
            (ROLE_LABEL.to_string(), Role::Drover.into()),
        ]
        .into_iter()
        .chain(runs.labels(extras.fake))
        .chain(extras.labels.iter().cloned())
        .collect(),
        parent: Parent::None,
        name: None,
        cwd: extras.cwd.clone(),
    })?;

    let (address, task_sent, reason) = started.into_parts();
    Ok(Up {
        space: space_id,
        space_name,
        task: Some(task),
        task_sent,
        prompt_sent: task_sent && prompt.is_some(),
        prompt,
        reason,
        address,
        started: true,
        route,
        playbook,
        reviewers,
        watcher,
        watcher_started,
        suggestions,
        demo_suggestions,
        unfinished,
        settings,
    })
}

/// What `heelr up` says of `space`'s settings, and the levels its drover's model comes from.
/// When either can't be read, the lines say so, and the space starts all the same.
fn settings_lines(space: &Space) -> (Vec<String>, Levels) {
    let models = settings::levels_with_models(space);
    let all = settings::levels(space, run::now());
    let lines = match all.as_ref().err().or(models.as_ref().err()) {
        Some(error) => vec![format!("couldn't read them: {error:#}")],
        None => all
            .iter()
            .flat_map(|levels| &levels.news)
            .filter_map(|news| news.detail.clone())
            .collect(),
    };
    (lines, models.unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use std::assert_matches;

    use super::*;
    use crate::error::error_of;
    use crate::hc::fake::{FakeHc, terminal};
    use crate::hc::{
        AGENT_LABEL, DROVER_TEMPLATE, Detail, FAKE_DROVER_TEMPLATE, FirstMessage, Program,
        RUN_LABEL, WATCHED_LABEL, WHERE_LABEL, WORKER_TEMPLATE,
    };
    use crate::profile::CLAUDE_CODE;
    use crate::reflect::fixture as reflected;

    /// What the task of a drover on the default agent says of news it hasn't read.
    const NEWS_WAIT: &str = CLAUDE_CODE.news_wait.unwrap();

    /// The engineer's shell in space `sp1`, in terminal `t1`, with both templates installed.
    fn shell() -> FakeHc {
        FakeHc {
            own_address: Some("t1".to_string()),
            terminals: vec![terminal("t1", &[(SPACE_LABEL, "sp1")])],
            templates: vec![WORKER_TEMPLATE.to_string(), DROVER_TEMPLATE.to_string()],
            first_message: Some(FirstMessage {
                sent: true,
                reason: None,
            }),
            ..FakeHc::default()
        }
    }

    #[test]
    fn up_in_a_paused_space_starts_nothing_and_names_resume() {
        let state = tempfile::tempdir().unwrap();
        let hc = shell();
        crate::pause::fixture::pause(state.path(), "sp1", 1);

        let result = up(&hc, state.path(), None, Path::new("/bin/heelr"), false);

        let refused = format!("{:#}", result.unwrap_err());
        assert_eq!(
            refused,
            "run `heelr resume` first: can't start a drover: space sp1 has been paused since 1970-01-01 00:00 UTC"
        );
        assert!(hc.launched.borrow().is_empty());
        assert!(hc.programs.borrow().is_empty());
    }

    #[test]
    fn up_with_refuses_a_paused_space_once_it_holds_the_lock() {
        let state = tempfile::tempdir().unwrap();
        let hc = shell();
        crate::pause::fixture::pause(state.path(), "sp1", 1);

        let result = up_with(
            &hc,
            state.path(),
            "sp1",
            Path::new("/bin/heelr"),
            false,
            &Extras::default(),
        );

        assert_matches!(
            error_of(&result),
            Some(Error::Paused {
                what: "start a drover",
                ..
            })
        );
        assert!(hc.launched.borrow().is_empty());
    }

    #[test]
    fn up_starts_the_drover_template_without_a_parent() {
        let state = tempfile::tempdir().unwrap();
        let hc = shell();

        up(&hc, state.path(), None, Path::new("/bin/heelr"), false).unwrap();

        let launched = hc.launched.borrow();
        assert_eq!(launched.len(), 1);
        assert_eq!(launched[0].template, "heelr-drover");
        assert_eq!(launched[0].parent, Parent::None);
        assert_eq!(
            launched[0].labels,
            [
                ("herdr.space".to_string(), "sp1".to_string()),
                ("heelr.role".to_string(), "drover".to_string()),
                ("heelr.agent".to_string(), "claude-code".to_string()),
            ]
        );
    }

    #[test]
    fn up_starts_the_drover_on_its_model_and_refuses_one_it_cannot_use() {
        let state = tempfile::tempdir().unwrap();
        let file = state.path().join("settings.json");
        let up_on = |model: &str| {
            let text = format!(r#"{{"models": {{"drover": "{model}"}}}}"#);
            std::fs::write(&file, text).unwrap();
            let options = Options {
                settings: Some(&file),
                ..Options::default()
            };
            let hc = shell();
            let up = up_with_options(&hc, state.path(), None, Path::new("heelr"), false, &options);
            (up, hc)
        };

        let (refused, idle) = up_on("contoso/large");
        let (started, hc) = up_on("opus");

        assert_matches!(error_of(&refused), Some(Error::Settings { .. }));
        assert!(idle.launched.borrow().is_empty());
        assert!(idle.programs.borrow().is_empty());
        started.unwrap();
        let model = ("heelr.model".to_string(), "opus".to_string());
        assert_eq!(hc.launched.borrow()[0].labels.last(), Some(&model));
    }

    #[test]
    fn up_starts_the_drover_on_its_model_when_another_setting_is_wrong_and_says_so() {
        let state = tempfile::tempdir().unwrap();
        let file = state.path().join("settings.json");
        let text = r#"{"news": {"days": 0}, "models": {"drover": "opus"}}"#;
        std::fs::write(&file, text).unwrap();
        let options = Options {
            settings: Some(&file),
            ..Options::default()
        };
        let hc = shell();

        let up =
            up_with_options(&hc, state.path(), None, Path::new("heelr"), false, &options).unwrap();

        let model = ("heelr.model".to_string(), "opus".to_string());
        assert_eq!(hc.launched.borrow()[0].labels.last(), Some(&model));
        assert!(
            up.settings[0].contains("`news.days` is 0"),
            "{:?}",
            up.settings
        );
    }

    #[test]
    fn up_gives_a_fake_drover_no_agent_label_and_no_news_wait() {
        let state = tempfile::tempdir().unwrap();
        let mut hc = shell();
        hc.templates.push(FAKE_DROVER_TEMPLATE.to_string());
        let extras = Extras {
            fake: true,
            ..Extras::default()
        };

        up_with(
            &hc,
            state.path(),
            "sp1",
            Path::new("/bin/heelr"),
            false,
            &extras,
        )
        .unwrap();

        let launched = hc.launched.borrow();
        assert_eq!(launched[0].template, "heelr-fake-drover");
        assert!(
            launched[0].labels.iter().all(|(key, _)| key != AGENT_LABEL),
            "{:?}",
            launched[0].labels
        );
        assert!(
            !launched[0].task.contains("heelr news wait"),
            "{}",
            launched[0].task
        );
    }

    #[test]
    fn up_points_the_drover_at_the_spaces_route() {
        let state = tempfile::tempdir().unwrap();
        let hc = shell();
        let root = state.path();

        let result = up(&hc, root, None, Path::new("/bin/heelr"), false).unwrap();

        let route = Space::new(root, "sp1").unwrap().route();
        assert_eq!(result.route, route);
        assert_eq!(
            hc.launched.borrow()[0].task,
            format!(
                "Your space is `sp1`. Its route is in {}. {NEWS_WAIT}",
                route.display()
            )
        );
    }

    #[test]
    fn up_names_a_named_space_by_its_name_and_its_id_in_the_drovers_task() {
        let state = tempfile::tempdir().unwrap();
        let mut hc = shell();
        hc.terminals[0]
            .labels
            .insert(WHERE_LABEL.to_string(), "Heelr / 1".to_string());
        let root = state.path();

        let result = up(&hc, root, None, Path::new("/bin/heelr"), false).unwrap();

        let route = Space::new(root, "sp1").unwrap().route();
        assert_eq!(
            hc.launched.borrow()[0].task,
            format!(
                "Your space is Heelr (`sp1`). Its route is in {}. Pass `sp1` to `--space`, never the name, and give the id with the name when you name the space to the engineer. {NEWS_WAIT}",
                route.display()
            )
        );
        assert_eq!(
            result.to_text().lines().next(),
            Some("started the drover for space Heelr (sp1) in terminal t99")
        );
    }

    #[test]
    fn up_says_which_suggestions_wait_for_the_engineer() {
        let text_with = |ids: &[&str]| {
            let state = reflected::state();
            let space = reflected::sp1(state.path());
            reflected::for_reflector(&space, 3, &[], 1);
            for id in ids {
                reflected::suggested(&space, id, 3);
            }
            reflected::finished(&space, 3);
            up(&shell(), state.path(), None, Path::new("/bin/heelr"), false)
                .unwrap()
                .to_text()
        };

        let (none, one, two) = (
            text_with(&[]),
            text_with(&["3.1"]),
            text_with(&["3.1", "3.2"]),
        );

        assert_eq!(
            none.lines().last(),
            Some("started its watcher in terminal t98")
        );
        assert_eq!(
            one.lines().last(),
            Some("1 suggestion waits for you, 3.1: `heelr reflect show --space sp1` prints it")
        );
        assert_eq!(
            two.lines().last(),
            Some(
                "2 suggestions wait for you, 3.1, 3.2: `heelr reflect show --space sp1` prints them"
            )
        );
    }

    #[test]
    fn up_says_which_suggestions_of_the_last_demo_wait_until_they_are_shown() {
        let state = reflected::state();
        let demo = crate::demo::fixture::kept(state.path(), 60_000);
        reflected::for_reflector(&demo, 1, &[], 1);
        reflected::suggested(&demo, "1.1", 1);
        let last_line = || {
            let up = up(&shell(), state.path(), None, Path::new("/bin/heelr"), false).unwrap();
            up.to_text().lines().last().map(ToString::to_string)
        };

        let before = last_line();
        demo.suggestions()
            .append(&serde_json::json!({ "record": "shown", "suggestions": ["1.1"], "at": 7 }))
            .unwrap();
        let after = last_line();

        assert_eq!(
            before.as_deref(),
            Some(
                "1 suggestion from your last demo waits for you, 1.1: `heelr reflect show --demo` prints it"
            )
        );
        assert_eq!(
            after.as_deref(),
            Some("started its watcher in terminal t98")
        );
    }

    #[test]
    fn up_says_when_the_last_reflector_did_not_finish_and_what_it_left_unread() {
        let text_with = |ids: &[&str]| {
            let state = reflected::state();
            let space = reflected::sp1(state.path());
            for id in ids {
                reflected::learned(&space, id, None, None);
            }
            reflected::for_reflector(&space, 2, ids, 1);
            up(&shell(), state.path(), None, Path::new("/bin/heelr"), false)
                .unwrap()
                .to_text()
        };

        let last = [&[][..], &["L1"], &["L1", "L2"]]
            .map(|ids| text_with(ids).lines().last().unwrap().to_string());

        assert_eq!(
            last,
            [
                "the reflector of reflection 2 didn't finish",
                "the reflector of reflection 2 didn't finish, so 1 learning is unread, and the next reflection covers it",
                "the reflector of reflection 2 didn't finish, so 2 learnings are unread, and the next reflection covers them",
            ]
        );
    }

    #[test]
    fn up_beside_a_live_drover_says_what_waits_too() {
        let state = reflected::state();
        let space = reflected::sp1(state.path());
        reflected::for_reflector(&space, 1, &[], 1);
        reflected::suggested(&space, "1.1", 1);
        let mut hc = shell();
        hc.terminals.push(terminal(
            "t2",
            &[(SPACE_LABEL, "sp1"), (ROLE_LABEL, "drover")],
        ));

        let result = up(&hc, state.path(), None, Path::new("/bin/heelr"), false).unwrap();

        assert!(!result.started);
        assert_eq!(result.suggestions, ["1.1"]);
        assert_eq!(result.unfinished, Some(Unfinished { n: 1, learnings: 0 }));
    }

    #[test]
    fn up_reports_the_drover_it_started() {
        let state = tempfile::tempdir().unwrap();
        let result = up(&shell(), state.path(), None, Path::new("/bin/heelr"), false).unwrap();

        assert!(result.started);
        assert_eq!(result.address, "t99");
        assert_eq!(
            result.to_text(),
            "started the drover for space sp1 in terminal t99\n\
             started its watcher in terminal t98"
        );
    }

    #[test]
    fn with_skills_warns_of_a_skill_the_agent_cant_load_and_names_the_fix() {
        let state = tempfile::tempdir().unwrap();
        let result = up(&shell(), state.path(), None, Path::new("/bin/heelr"), false).unwrap();
        let skills = Skills::Checked {
            named: vec!["tdd".to_string()],
            unavailable: vec![crate::skills::Unavailable {
                skill: "tdd".to_string(),
                why: crate::skills::Why::NotInstalled,
            }],
        };
        let config = Path::new("claude");

        let shown = WithSkills::new(result, Some(skills.clone()), Some(config));

        assert_eq!(
            shown.to_text(),
            format!(
                "started the drover for space sp1 in terminal t99\n\
                 started its watcher in terminal t98\n\
                 warning: {}\n  fix: {}",
                skills.summary(),
                skills.fix(Some(config)).unwrap()
            )
        );
        let json = serde_json::to_value(&shown).unwrap();
        assert_eq!(json["address"], "t99");
        assert_eq!(json["skills"]["unavailable"][0]["skill"], "tdd");
        assert_eq!(json["skills_fix"], skills.fix(Some(config)).unwrap());
    }

    #[test]
    fn with_skills_says_the_check_was_skipped_and_nothing_of_skills_the_agent_can_load() {
        let state = tempfile::tempdir().unwrap();
        let result = up(&shell(), state.path(), None, Path::new("/bin/heelr"), false).unwrap();
        let plain = result.to_text();
        let skipped = Skills::Skipped {
            reason: "the drover runs `pi`".to_string(),
        };
        let loaded = Skills::Checked {
            named: vec!["tdd".to_string()],
            unavailable: Vec::new(),
        };

        let shown_skipped = WithSkills::new(
            up(&shell(), state.path(), None, Path::new("/bin/heelr"), false).unwrap(),
            Some(skipped),
            None,
        );
        let shown_loaded = WithSkills::new(result, Some(loaded), None);

        assert_eq!(
            shown_skipped.to_text().lines().last(),
            Some("the playbook's skills weren't checked: the drover runs `pi`")
        );
        assert_eq!(shown_loaded.to_text(), plain);
    }

    #[test]
    fn up_tells_a_drover_that_takes_over_which_runs_are_live_and_where_their_briefs_are() {
        let root = tempfile::tempdir().unwrap();
        let space = Space::new(root.path(), "sp1").unwrap();
        crate::state::write_whole(&space.brief("fix-anchors"), "Move the anchors.\n").unwrap();
        let mut hc = shell();
        hc.terminals.extend([
            terminal(
                "t2",
                &[(SPACE_LABEL, "sp1"), (crate::hc::RUN_LABEL, "fix-anchors")],
            ),
            terminal(
                "t3",
                &[
                    (SPACE_LABEL, "sp1"),
                    (crate::hc::RUN_LABEL, "from-elsewhere"),
                ],
            ),
        ]);

        up(&hc, root.path(), None, Path::new("/bin/heelr"), false).unwrap();

        assert_eq!(
            hc.launched.borrow()[0].task,
            format!(
                "Your space is `sp1`. Its route is in {}. You take over from a drover that \
                 ended, and its runs are live: `fix-anchors` in terminal t2. Each run's brief \
                 is in {}, named after the run. Read them before you ask the engineer \
                 anything, and don't start those runs again. {NEWS_WAIT}",
                space.route().display(),
                space.briefs().display()
            )
        );
    }

    /// A playbook named `mine`, as `playbook::find` reads one.
    fn mine() -> Playbook {
        Playbook {
            name: "mine".to_string(),
            description: String::new(),
            path: PathBuf::from("/config/playbooks/mine.md"),
            skills: Vec::new(),
            text: "# Mine\n\n1. Plan\n".to_string(),
        }
    }

    #[test]
    fn up_with_a_playbook_copies_it_into_the_space_and_names_the_copy() {
        let hc = shell();
        let root = tempfile::tempdir().unwrap();
        let heelr = Path::new("/bin/heelr");

        let result =
            up_with_playbook(&hc, root.path(), None, heelr, false, Some(&mine()), &[]).unwrap();

        let space = Space::new(root.path(), "sp1").unwrap();
        assert_eq!(
            std::fs::read_to_string(space.playbook()).unwrap(),
            "# Mine\n\n1. Plan\n"
        );
        assert_eq!(result.playbook, Some(space.playbook()));
        assert_eq!(
            hc.launched.borrow()[0].task,
            format!(
                "Your space is `sp1`. Its route is in {}. Its playbook is in {}. Read it before you plan. {NEWS_WAIT}",
                space.route().display(),
                space.playbook().display()
            )
        );
        assert!(
            result.to_text().contains(&format!(
                "\nits playbook is in {}",
                space.playbook().display()
            )),
            "{}",
            result.to_text()
        );
    }

    #[test]
    fn up_names_the_playbook_the_space_already_holds() {
        let root = tempfile::tempdir().unwrap();
        let heelr = Path::new("/bin/heelr");
        up_with_playbook(
            &shell(),
            root.path(),
            None,
            heelr,
            false,
            Some(&mine()),
            &[],
        )
        .unwrap();
        let hc = shell();

        let result = up(&hc, root.path(), None, heelr, false).unwrap();

        let playbook = Space::new(root.path(), "sp1").unwrap().playbook();
        assert_eq!(result.playbook, Some(playbook.clone()));
        assert!(
            hc.launched.borrow()[0]
                .task
                .contains(&format!("Its playbook is in {}.", playbook.display()))
        );
    }

    /// A reviewer named `name`, as `reviewers::of_playbook` reads one.
    fn reviewer(name: &str) -> ReviewerFile {
        ReviewerFile {
            name: name.to_string(),
            description: String::new(),
            path: None,
            skill: String::new(),
            brief: false,
            text: format!("Read as {name}.\n"),
        }
    }

    #[test]
    fn up_with_a_playbook_copies_the_reviewers_it_names_into_the_space() {
        let hc = shell();
        let root = tempfile::tempdir().unwrap();
        let heelr = Path::new("/bin/heelr");
        let named = [reviewer("spec"), reviewer("lean")];

        up_with_playbook(&hc, root.path(), None, heelr, false, Some(&mine()), &named).unwrap();

        let space = Space::new(root.path(), "sp1").unwrap();
        let copies = ["spec", "lean"]
            .map(|name| std::fs::read_to_string(space.reviewer_file(name)).unwrap());
        assert_eq!(copies, ["Read as spec.\n", "Read as lean.\n"]);
    }

    #[test]
    fn up_says_which_reviewers_each_round_starts_and_that_each_is_a_session() {
        let root = tempfile::tempdir().unwrap();
        let heelr = Path::new("/bin/heelr");
        let naming = Playbook {
            text: "---\nreviewers: spec, lean\n---\n# Mine\n".to_string(),
            ..mine()
        };
        let named = [reviewer("spec"), reviewer("lean")];

        let first = up_with_playbook(
            &shell(),
            root.path(),
            None,
            heelr,
            false,
            Some(&naming),
            &named,
        )
        .unwrap();
        let later = up(&shell(), root.path(), None, heelr, false).unwrap();

        assert_eq!(first.reviewers, ["spec", "lean"]);
        assert!(
            first.to_text().contains(
                "\neach round of a review starts 2 reviewers, `spec`, `lean`: each is an agent session, in every round of every run's review"
            ),
            "{}",
            first.to_text()
        );
        assert_eq!(later.reviewers, first.reviewers);
    }

    #[test]
    fn up_with_a_playbook_that_names_no_reviewers_says_the_three_it_gets() {
        let root = tempfile::tempdir().unwrap();
        let heelr = Path::new("/bin/heelr");

        let result = up_with_playbook(
            &shell(),
            root.path(),
            None,
            heelr,
            false,
            Some(&mine()),
            &[],
        )
        .unwrap();

        assert_eq!(result.reviewers, ["security", "adversary", "standards"]);
    }

    #[test]
    fn up_with_another_playbook_leaves_no_copy_of_the_last_ones_reviewers() {
        let root = tempfile::tempdir().unwrap();
        let heelr = Path::new("/bin/heelr");
        let first = [reviewer("spec"), reviewer("lean")];
        up_with_playbook(
            &shell(),
            root.path(),
            None,
            heelr,
            false,
            Some(&mine()),
            &first,
        )
        .unwrap();
        let second = [reviewer("lean")];

        up_with_playbook(
            &shell(),
            root.path(),
            None,
            heelr,
            false,
            Some(&mine()),
            &second,
        )
        .unwrap();

        let space = Space::new(root.path(), "sp1").unwrap();
        assert!(!space.reviewer_file("spec").exists());
        assert!(space.reviewer_file("lean").is_file());
    }

    #[test]
    fn up_without_a_playbook_keeps_the_copies_the_space_holds() {
        let root = tempfile::tempdir().unwrap();
        let heelr = Path::new("/bin/heelr");
        let named = [reviewer("spec")];
        up_with_playbook(
            &shell(),
            root.path(),
            None,
            heelr,
            false,
            Some(&mine()),
            &named,
        )
        .unwrap();

        up(&shell(), root.path(), None, heelr, false).unwrap();

        let space = Space::new(root.path(), "sp1").unwrap();
        assert!(space.reviewer_file("spec").is_file());
    }

    #[test]
    fn up_without_a_playbook_names_none() {
        let hc = shell();
        let root = tempfile::tempdir().unwrap();

        let result = up(&hc, root.path(), None, Path::new("/bin/heelr"), false).unwrap();

        assert_eq!(result.playbook, None);
        assert_eq!(result.reviewers, Vec::<String>::new());
        assert!(!result.to_text().contains("reviewer"));
        assert!(!hc.launched.borrow()[0].task.contains("playbook"));
        assert!(!result.to_text().contains("playbook"));
    }

    /// The default playbook as a config folder that names `lean` in it gives it.
    fn default() -> Playbook {
        Playbook {
            text: "---\nreviewers: standards, lean\n---\n".to_string(),
            ..playbook::built_in()
        }
    }

    #[test]
    fn up_gives_a_space_with_no_playbook_the_default_and_points_no_drover_at_it() {
        let hc = shell();
        let root = tempfile::tempdir().unwrap();
        let heelr = Path::new("/bin/heelr");

        let result = up_with_options(
            &hc,
            root.path(),
            None,
            heelr,
            false,
            &Options {
                default: Some(&|| Ok((default(), vec![reviewer("lean")]))),
                ..Options::default()
            },
        )
        .unwrap();

        let space = Space::new(root.path(), "sp1").unwrap();
        assert_eq!(
            std::fs::read_to_string(space.playbook()).unwrap(),
            default().text
        );
        assert_eq!(
            std::fs::read_to_string(space.reviewer_file("lean")).unwrap(),
            "Read as lean.\n"
        );
        assert_eq!(result.reviewers, ["standards", "lean"]);
        // It has no stages, so there's nothing for a drover to read.
        assert_eq!(result.playbook, None);
        assert!(!hc.launched.borrow()[0].task.contains("playbook"));
        assert!(
            result
                .to_text()
                .contains("starts 2 reviewers, `standards`, `lean`")
        );
    }

    #[test]
    fn up_starts_nothing_in_a_space_that_needs_a_default_that_cannot_be_read() {
        let hc = shell();
        let root = tempfile::tempdir().unwrap();
        let heelr = Path::new("/bin/heelr");

        let error = up_with_options(
            &hc,
            root.path(),
            None,
            heelr,
            false,
            &Options {
                default: Some(&|| Err(Error::NoConfigFolder.into())),
                ..Options::default()
            },
        )
        .unwrap_err();

        assert_matches!(error.downcast_ref::<Error>(), Some(Error::NoConfigFolder));
        assert!(hc.launched.borrow().is_empty());
    }

    #[test]
    fn up_starts_the_drover_and_the_watcher_in_the_folder_it_is_given() {
        let hc = shell();
        let root = tempfile::tempdir().unwrap();
        let repo = tempfile::tempdir().unwrap();

        up_with_options(
            &hc,
            root.path(),
            None,
            Path::new("/bin/heelr"),
            false,
            &Options {
                folder: Some(repo.path()),
                ..Options::default()
            },
        )
        .unwrap();

        assert_eq!(hc.launched.borrow()[0].cwd.as_deref(), Some(repo.path()));
        assert_eq!(hc.programs.borrow()[0].cwd.as_deref(), Some(repo.path()));
    }

    #[test]
    fn up_starts_nothing_in_a_folder_that_is_not_there() {
        let hc = shell();
        let root = tempfile::tempdir().unwrap();
        let removed = root.path().join("removed");

        let error = up_with_options(
            &hc,
            root.path(),
            None,
            Path::new("/bin/heelr"),
            false,
            &Options {
                folder: Some(&removed),
                ..Options::default()
            },
        )
        .unwrap_err();

        assert_eq!(
            error.to_string(),
            format!(
                "can't start a drover in {}: it isn't a folder, and might have been removed",
                removed.display()
            )
        );
        assert!(hc.launched.borrow().is_empty());
        assert!(hc.programs.borrow().is_empty());
    }

    #[test]
    fn up_beside_a_live_drover_starts_the_watcher_here_when_its_folder_is_not_there() {
        let mut hc = shell();
        hc.terminals.push(terminal(
            "t2",
            &[(SPACE_LABEL, "sp1"), (ROLE_LABEL, "drover")],
        ));
        let root = tempfile::tempdir().unwrap();
        let removed = root.path().join("removed");

        let result = up_with_options(
            &hc,
            root.path(),
            None,
            Path::new("/bin/heelr"),
            false,
            &Options {
                folder: Some(&removed),
                ..Options::default()
            },
        )
        .unwrap();

        assert!(result.watcher_started);
        assert_eq!(hc.programs.borrow()[0].cwd, None);
    }

    #[test]
    fn up_keeps_the_playbook_a_space_holds_over_the_default() {
        let hc = shell();
        let root = tempfile::tempdir().unwrap();
        let heelr = Path::new("/bin/heelr");
        up_with_playbook(
            &hc,
            root.path(),
            None,
            heelr,
            false,
            Some(&mine()),
            &[reviewer("spec")],
        )
        .unwrap();

        up_with_options(
            &shell(),
            root.path(),
            None,
            heelr,
            false,
            &Options {
                // One that can't be read, which this space never reads.
                default: Some(&|| Err(Error::NoConfigFolder.into())),
                ..Options::default()
            },
        )
        .unwrap();

        let space = Space::new(root.path(), "sp1").unwrap();
        assert_eq!(
            std::fs::read_to_string(space.playbook()).unwrap(),
            mine().text
        );
        assert!(space.reviewer_file("spec").is_file());
        assert!(!space.reviewer_file("lean").exists());
    }

    #[test]
    fn up_gives_no_default_to_a_space_whose_drover_is_live() {
        let mut hc = shell();
        hc.terminals.push(terminal(
            "t5",
            &[(SPACE_LABEL, "sp1"), (ROLE_LABEL, "drover")],
        ));
        let root = tempfile::tempdir().unwrap();
        let heelr = Path::new("/bin/heelr");

        let result = up_with_options(
            &hc,
            root.path(),
            None,
            heelr,
            false,
            &Options {
                // One that can't be read, which this space never reads.
                default: Some(&|| Err(Error::NoConfigFolder.into())),
                ..Options::default()
            },
        )
        .unwrap();

        assert!(!result.started);
        assert!(!Space::new(root.path(), "sp1").unwrap().playbook().exists());
    }

    #[test]
    fn up_with_a_playbook_keeps_the_last_ones_reviewers_when_a_copy_fails() {
        let root = tempfile::tempdir().unwrap();
        let heelr = Path::new("/bin/heelr");
        let first = [reviewer("spec")];
        up_with_playbook(
            &shell(),
            root.path(),
            None,
            heelr,
            false,
            Some(&mine()),
            &first,
        )
        .unwrap();
        let space = Space::new(root.path(), "sp1").unwrap();
        // A folder where the copy of `lean` goes, so writing that copy fails.
        std::fs::create_dir(space.reviewer_file("lean")).unwrap();
        let next = Playbook {
            text: "---\nreviewers: lean\n---\n".to_string(),
            ..mine()
        };

        let result = up_with_playbook(
            &shell(),
            root.path(),
            None,
            heelr,
            false,
            Some(&next),
            &[reviewer("lean")],
        );

        assert_matches!(error_of(&result), Some(Error::State { .. }));
        assert_eq!(
            std::fs::read_to_string(space.playbook()).unwrap(),
            mine().text
        );
        assert_eq!(
            std::fs::read_to_string(space.reviewer_file("spec")).unwrap(),
            "Read as spec.\n"
        );
    }

    #[test]
    fn up_with_a_playbook_that_cannot_be_copied_starts_nothing() {
        let hc = shell();
        let root = tempfile::tempdir().unwrap();
        let space = Space::new(root.path(), "sp1").unwrap();
        // A folder where the copy goes, so the copy can't be written.
        std::fs::create_dir_all(space.playbook()).unwrap();
        let heelr = Path::new("/bin/heelr");

        let result = up_with_playbook(&hc, root.path(), None, heelr, false, Some(&mine()), &[]);

        assert_matches!(error_of(&result), Some(Error::State { .. }));
        assert_eq!(hc.programs.borrow().len(), 0);
        assert_eq!(hc.launched.borrow().len(), 0);
    }

    #[test]
    fn up_with_a_playbook_refuses_a_space_whose_drover_is_live() {
        let mut hc = shell();
        hc.terminals.push(terminal(
            "t5",
            &[(SPACE_LABEL, "sp1"), (ROLE_LABEL, "drover")],
        ));
        let root = tempfile::tempdir().unwrap();
        let heelr = Path::new("/bin/heelr");

        let error =
            up_with_playbook(&hc, root.path(), None, heelr, false, Some(&mine()), &[]).unwrap_err();

        assert_matches!(error.downcast_ref::<Error>(), Some(Error::PlaybookDrover { address }) if address == "t5");
        assert!(!Space::new(root.path(), "sp1").unwrap().playbook().exists());
        assert_eq!(hc.programs.borrow().len(), 0);
    }

    #[test]
    fn up_starts_the_watcher_from_this_program_without_a_parent() {
        let state = tempfile::tempdir().unwrap();
        let hc = shell();

        let result = up(&hc, state.path(), None, Path::new("/bin/heelr"), false).unwrap();

        assert_eq!(
            *hc.programs.borrow(),
            [Program {
                argv: ["/bin/heelr", "watch", "--space", "sp1"]
                    .map(String::from)
                    .to_vec(),
                // No `herdr.space`, which would have the app give the watcher a tab.
                labels: vec![
                    ("heelr.space".to_string(), "sp1".to_string()),
                    ("heelr.role".to_string(), "watch".to_string()),
                ],
                name: Some("wsp1".to_string()),
                cwd: None,
            }]
        );
        assert!(result.watcher_started);
        assert_eq!(result.watcher, "t98");
    }

    #[test]
    fn up_passes_debug_to_the_watcher_it_starts() {
        let state = tempfile::tempdir().unwrap();
        let hc = shell();

        up(&hc, state.path(), None, Path::new("/bin/heelr"), true).unwrap();

        assert_eq!(
            hc.programs.borrow()[0].argv,
            ["/bin/heelr", "watch", "--space", "sp1", "--debug"]
        );
    }

    #[test]
    fn up_leaves_a_watcher_that_names_the_space_with_its_own_label() {
        let state = tempfile::tempdir().unwrap();
        let mut hc = shell();
        hc.terminals.push(terminal(
            "t5",
            &[(WATCHED_LABEL, "sp1"), (ROLE_LABEL, "watch")],
        ));
        hc.terminals.push(terminal(
            "t6",
            &[(WATCHED_LABEL, "sp2"), (ROLE_LABEL, "watch")],
        ));

        let result = up(&hc, state.path(), None, Path::new("/bin/heelr"), false).unwrap();

        assert!(hc.programs.borrow().is_empty());
        assert_eq!(result.watcher, "t5");
    }

    #[test]
    fn up_leaves_a_live_watcher_alone() {
        let state = tempfile::tempdir().unwrap();
        let mut hc = shell();
        hc.terminals.push(terminal(
            "t5",
            &[(SPACE_LABEL, "sp1"), (ROLE_LABEL, "watch")],
        ));

        let result = up(&hc, state.path(), None, Path::new("/bin/heelr"), false).unwrap();

        assert!(hc.programs.borrow().is_empty());
        assert!(!result.watcher_started);
        assert_eq!(result.watcher, "t5");
        assert_eq!(
            result.to_text(),
            "started the drover for space sp1 in terminal t99"
        );
    }

    #[test]
    fn up_starts_a_watcher_when_only_another_space_has_one() {
        let state = tempfile::tempdir().unwrap();
        let mut hc = shell();
        hc.terminals.push(terminal(
            "t5",
            &[(SPACE_LABEL, "sp2"), (ROLE_LABEL, "watch")],
        ));

        let result = up(&hc, state.path(), None, Path::new("/bin/heelr"), false).unwrap();

        assert!(result.watcher_started);
        assert_eq!(hc.programs.borrow().len(), 1);
    }

    #[test]
    fn up_starts_a_missing_watcher_beside_a_live_drover() {
        let state = tempfile::tempdir().unwrap();
        let mut hc = shell();
        hc.terminals.push(terminal(
            "t4",
            &[(SPACE_LABEL, "sp1"), (ROLE_LABEL, "drover")],
        ));

        let result = up(&hc, state.path(), None, Path::new("/bin/heelr"), false).unwrap();

        assert!(hc.launched.borrow().is_empty());
        assert_eq!(hc.programs.borrow().len(), 1);
        assert_eq!(
            result.to_text(),
            "space sp1 already has a drover, in terminal t4\n\
             started its watcher in terminal t98"
        );
    }

    /// Space `sp1` with a live drover and no watcher, after `heelr up` with `debug`, and
    /// the program a command that starts the watcher again then runs.
    fn started_again_after_up(debug: bool, before: impl FnOnce(&Space)) -> Vec<String> {
        let state = tempfile::tempdir().unwrap();
        let folder = Space::new(state.path(), "sp1").unwrap();
        before(&folder);
        let mut hc = shell();
        hc.terminals.push(terminal(
            "t4",
            &[(SPACE_LABEL, "sp1"), (ROLE_LABEL, "drover")],
        ));
        up(&hc, state.path(), None, Path::new("/bin/heelr"), debug).unwrap();

        revive(&hc, state.path(), Some("sp1"), Path::new("/bin/heelr"), 0).unwrap();

        hc.programs.borrow().last().unwrap().argv.clone()
    }

    #[test]
    fn up_with_debug_has_a_watcher_started_again_run_with_debug() {
        let argv = started_again_after_up(true, |_| {});

        assert_eq!(argv, ["/bin/heelr", "watch", "--space", "sp1", "--debug"]);
    }

    #[test]
    fn up_without_debug_has_a_watcher_started_again_run_without_it() {
        let argv = started_again_after_up(false, |folder| {
            write_whole(&folder.watcher_debug(), "").unwrap();
        });

        assert_eq!(argv, ["/bin/heelr", "watch", "--space", "sp1"]);
    }

    #[test]
    fn up_holds_the_lock_from_its_listing_until_the_drover_has_started() {
        let state = tempfile::tempdir().unwrap();
        let folder = Space::new(state.path(), "sp1").unwrap();
        let hc = FakeHc {
            lock_file: Some(folder.watcher_lock()),
            ..shell()
        };

        up(&hc, state.path(), None, Path::new("/bin/heelr"), false).unwrap();

        assert_eq!(
            *hc.watched.borrow(),
            [("ls", true), ("run", true), ("start", true)]
        );
    }

    #[test]
    fn up_leaves_a_live_drover_alone() {
        let state = tempfile::tempdir().unwrap();
        let mut hc = shell();
        hc.terminals.push(terminal(
            "t4",
            &[(SPACE_LABEL, "sp1"), (ROLE_LABEL, "drover")],
        ));
        hc.terminals.push(terminal(
            "t5",
            &[(SPACE_LABEL, "sp1"), (ROLE_LABEL, "watch")],
        ));

        let result = up(&hc, state.path(), None, Path::new("/bin/heelr"), false).unwrap();

        assert!(hc.launched.borrow().is_empty());
        assert!(hc.programs.borrow().is_empty());
        assert!(!result.started);
        assert!(result.task_sent, "a running drover has its task");
        assert_eq!(result.address, "t4");
        assert_eq!(
            result.to_text(),
            "space sp1 already has a drover, in terminal t4"
        );
    }

    #[test]
    fn up_clears_heelr_done_from_a_live_drover_it_keeps_and_labels_no_other() {
        let state = tempfile::tempdir().unwrap();
        let mut marked = shell();
        marked.terminals.push(terminal(
            "t4",
            &[
                (SPACE_LABEL, "sp1"),
                (ROLE_LABEL, "drover"),
                (DONE_LABEL, "5"),
            ],
        ));
        let mut unmarked = shell();
        unmarked.terminals.push(terminal(
            "t4",
            &[(SPACE_LABEL, "sp1"), (ROLE_LABEL, "drover")],
        ));

        up(&marked, state.path(), None, Path::new("/bin/heelr"), false).unwrap();
        up(
            &unmarked,
            state.path(),
            None,
            Path::new("/bin/heelr"),
            false,
        )
        .unwrap();

        assert_eq!(
            *marked.labelled.borrow(),
            [("t4".to_string(), DONE_LABEL.to_string(), String::new())]
        );
        assert_eq!(*unmarked.labelled.borrow(), []);
    }

    #[test]
    fn up_starts_a_drover_when_only_another_space_has_one() {
        let state = tempfile::tempdir().unwrap();
        let mut hc = shell();
        hc.terminals.push(terminal(
            "t4",
            &[(SPACE_LABEL, "sp2"), (ROLE_LABEL, "drover")],
        ));

        let result = up(&hc, state.path(), None, Path::new("/bin/heelr"), false).unwrap();

        assert!(result.started);
        assert_eq!(hc.launched.borrow().len(), 1);
    }

    #[test]
    fn up_does_not_count_a_worker_as_the_drover() {
        let state = tempfile::tempdir().unwrap();
        let mut hc = shell();
        hc.terminals.push(terminal(
            "t4",
            &[
                (SPACE_LABEL, "sp1"),
                (ROLE_LABEL, "worker"),
                (RUN_LABEL, "drover"),
            ],
        ));

        let result = up(&hc, state.path(), None, Path::new("/bin/heelr"), false).unwrap();

        assert!(result.started);
    }

    #[test]
    fn up_uses_the_named_space_without_its_machine() {
        let state = tempfile::tempdir().unwrap();
        let hc = FakeHc {
            own_address: None,
            ..shell()
        };

        let result = up(
            &hc,
            state.path(),
            Some("linux/sp2"),
            Path::new("/bin/heelr"),
            false,
        )
        .unwrap();

        assert_eq!(result.space, "sp2");
        assert_eq!(hc.launched.borrow()[0].labels[0].1, "sp2");
    }

    #[test]
    fn up_refuses_when_the_drover_template_is_not_installed() {
        let state = tempfile::tempdir().unwrap();
        let hc = FakeHc {
            templates: vec![WORKER_TEMPLATE.to_string()],
            ..shell()
        };

        let result = up(&hc, state.path(), None, Path::new("/bin/heelr"), false);

        assert_matches!(error_of(&result), Some(Error::NoTemplate { template }) if template == "heelr-drover");
        assert!(hc.launched.borrow().is_empty());
        assert!(
            hc.programs.borrow().is_empty(),
            "a watcher started for a drover that can't"
        );
    }

    #[test]
    fn up_says_how_to_look_when_the_task_was_not_sent() {
        let state = tempfile::tempdir().unwrap();
        let hc = FakeHc {
            first_message: Some(FirstMessage {
                sent: false,
                reason: Some("a trust dialogue is waiting".to_string()),
            }),
            ..shell()
        };

        let result = up(&hc, state.path(), None, Path::new("/bin/heelr"), false).unwrap();

        assert!(!result.task_sent);
        assert_eq!(
            result.to_text(),
            "started the drover for space sp1 in terminal t99\n\
             started its watcher in terminal t98\n\
             warning: the task wasn't sent: a trust dialogue is waiting\n  \
             check its screen with `hc read t99`"
        );
    }

    fn finished(address: &str, labels: &[(&str, &str)]) -> Detail {
        Detail {
            state: Some("finished".to_string()),
            ..terminal(address, labels)
        }
    }

    #[test]
    fn up_does_not_tell_a_new_drover_of_a_run_whose_terminal_finished() {
        let root = tempfile::tempdir().unwrap();
        let space = Space::new(root.path(), "sp1").unwrap();
        crate::state::write_whole(&space.brief("fix-anchors"), "Move the anchors.\n").unwrap();
        let mut hc = shell();
        hc.terminals.push(finished(
            "t2",
            &[(SPACE_LABEL, "sp1"), (RUN_LABEL, "fix-anchors")],
        ));

        up(&hc, root.path(), None, Path::new("/bin/heelr"), false).unwrap();

        assert_eq!(
            hc.launched.borrow()[0].task,
            format!(
                "Your space is `sp1`. Its route is in {}. {NEWS_WAIT}",
                space.route().display()
            )
        );
    }

    #[test]
    fn up_starts_a_drover_when_the_last_ones_terminal_finished() {
        let state = tempfile::tempdir().unwrap();
        let mut hc = shell();
        hc.terminals.push(finished(
            "t2",
            &[(SPACE_LABEL, "sp1"), (ROLE_LABEL, Role::Drover.as_str())],
        ));

        let result = up(&hc, state.path(), None, Path::new("/bin/heelr"), false).unwrap();

        assert!(result.started);
        assert_eq!(result.address, "t99");
    }

    #[test]
    fn up_does_not_look_for_a_brief_under_a_label_that_is_no_run_name() {
        let root = tempfile::tempdir().unwrap();
        let space = Space::new(root.path(), "sp1").unwrap();
        crate::state::write_whole(&space.route(), "# Route\n").unwrap();
        crate::state::write_whole(&space.briefs().join("kept.md"), "Kept.\n").unwrap();
        let mut hc = shell();
        hc.terminals.push(terminal(
            "t2",
            &[(SPACE_LABEL, "sp1"), (RUN_LABEL, "../route")],
        ));

        up(&hc, root.path(), None, Path::new("/bin/heelr"), false).unwrap();

        assert_eq!(
            hc.launched.borrow()[0].task,
            format!(
                "Your space is `sp1`. Its route is in {}. {NEWS_WAIT}",
                space.route().display()
            )
        );
    }

    #[test]
    fn up_keeps_the_task_it_gave_the_drover_it_started() {
        let state = tempfile::tempdir().unwrap();
        let hc = shell();

        let result = up(&hc, state.path(), None, Path::new("/bin/heelr"), false).unwrap();

        assert_eq!(result.task, Some(hc.launched.borrow()[0].task.clone()));
    }

    /// [`up`] in `hc`'s space, with `prompt` as the engineer's first request.
    fn up_with_prompt(hc: &FakeHc, root: &Path, prompt: &str) -> Up {
        let options = Options {
            prompt: Some(prompt),
            ..Options::default()
        };
        up_with_options(hc, root, None, Path::new("/bin/heelr"), false, &options).unwrap()
    }

    #[test]
    fn up_ends_the_drovers_task_with_the_engineers_request_marked_as_theirs() {
        let state = tempfile::tempdir().unwrap();
        let hc = shell();

        let result = up_with_prompt(&hc, state.path(), "  Add a dark theme to the panel.\n");

        let route = Space::new(state.path(), "sp1").unwrap().route();
        assert_eq!(
            hc.launched.borrow()[0].task,
            format!(
                "Your space is `sp1`. Its route is in {}. {NEWS_WAIT}\n\n\
                 The engineer's first request follows, from `heelr up --prompt`. Start on it \
                 as you would on a message they type to you.\n\n\
                 Add a dark theme to the panel.",
                route.display()
            )
        );
        assert_eq!(
            result.prompt.as_deref(),
            Some("Add a dark theme to the panel.")
        );
        assert!(result.prompt_sent);
    }

    #[test]
    fn up_gives_no_request_for_a_prompt_of_blank_lines() {
        let state = tempfile::tempdir().unwrap();
        let hc = shell();

        let result = up_with_prompt(&hc, state.path(), " \n\t");

        let route = Space::new(state.path(), "sp1").unwrap().route();
        assert_eq!(
            hc.launched.borrow()[0].task,
            format!(
                "Your space is `sp1`. Its route is in {}. {NEWS_WAIT}",
                route.display()
            )
        );
        assert_eq!(result.prompt, None);
        assert!(!result.prompt_sent);
    }

    #[test]
    fn up_says_a_live_drover_did_not_get_the_prompt_and_where_to_type_it() {
        let state = tempfile::tempdir().unwrap();
        let mut hc = shell();
        hc.terminals.extend([
            terminal("t4", &[(SPACE_LABEL, "sp1"), (ROLE_LABEL, "drover")]),
            terminal("t5", &[(SPACE_LABEL, "sp1"), (ROLE_LABEL, "watch")]),
        ]);

        let result = up_with_prompt(&hc, state.path(), "Add a dark theme to the panel.");

        assert!(hc.launched.borrow().is_empty());
        assert!(!result.prompt_sent);
        assert_eq!(
            result.prompt.as_deref(),
            Some("Add a dark theme to the panel.")
        );
        assert_eq!(
            result.to_text(),
            "space sp1 already has a drover, in terminal t4\n\
             warning: the prompt wasn't sent: the drover already has its task, so type the request in terminal t4"
        );
    }

    #[test]
    fn up_puts_the_prompt_and_whether_it_was_sent_in_its_json() {
        let state = tempfile::tempdir().unwrap();
        let hc = shell();

        let result = up_with_prompt(&hc, state.path(), "Add a dark theme to the panel.");

        let json = serde_json::to_value(&result).unwrap();
        assert_eq!(json["prompt"], "Add a dark theme to the panel.");
        assert_eq!(json["prompt_sent"], true);
    }

    #[test]
    fn up_without_a_prompt_says_nothing_of_one() {
        let state = tempfile::tempdir().unwrap();
        let mut hc = shell();
        hc.terminals.push(terminal(
            "t4",
            &[(SPACE_LABEL, "sp1"), (ROLE_LABEL, "drover")],
        ));

        let result = up(&hc, state.path(), None, Path::new("/bin/heelr"), false).unwrap();

        let json = serde_json::to_value(&result).unwrap();
        assert_eq!(json["prompt"], serde_json::Value::Null);
        assert_eq!(json["prompt_sent"], false);
        assert!(!result.to_text().contains("prompt"), "{}", result.to_text());
    }

    #[test]
    fn up_says_the_prompt_was_not_sent_when_the_task_was_not() {
        let state = tempfile::tempdir().unwrap();
        let hc = FakeHc {
            first_message: Some(FirstMessage {
                sent: false,
                reason: Some("a trust dialogue is waiting".to_string()),
            }),
            ..shell()
        };

        let result = up_with_prompt(&hc, state.path(), "Add a dark theme to the panel.");

        assert!(!result.task_sent);
        assert!(
            !result.prompt_sent,
            "the request is in a task that wasn't sent"
        );
    }

    fn up_setting(hc: &FakeHc, root: &Path, set: &[(Key, Value)]) -> anyhow::Result<Up> {
        let options = Options {
            set,
            ..Options::default()
        };
        up_with_options(hc, root, None, Path::new("/bin/heelr"), false, &options)
    }

    #[test]
    fn up_set_writes_each_setting_to_the_spaces_own_level_and_records_it() {
        let state = tempfile::tempdir().unwrap();
        let set = [
            (Key::ReviewRounds, Value::Count(5)),
            (Key::CleanAuto, Value::Switch(true)),
        ];

        let up = up_setting(&shell(), state.path(), &set).unwrap();

        let space = Space::new(state.path(), "sp1").unwrap();
        let place = Place::session(&space);
        let changes = place.log().read::<settings::Change>().unwrap().records;
        let recorded: Vec<_> = changes
            .iter()
            .map(|c| (c.key.as_str(), c.new.clone()))
            .collect();
        assert_eq!(
            recorded,
            [
                ("review.rounds", Some(Value::Count(5))),
                ("clean.auto", Some(Value::Switch(true))),
            ]
        );
        assert_eq!(
            place.read().unwrap(),
            settings::Set {
                review_rounds: Some(5),
                clean_auto: Some(true),
                ..settings::Set::default()
            }
        );
        assert!(up.started);
        assert_eq!(up.settings, Vec::<String>::new());
    }

    #[test]
    fn up_set_is_refused_in_a_terminal_that_carries_a_role_and_starts_nothing() {
        let state = tempfile::tempdir().unwrap();
        let mut hc = shell();
        hc.terminals = vec![terminal(
            "t1",
            &[(SPACE_LABEL, "sp1"), (ROLE_LABEL, "worker")],
        )];

        let refused = up_setting(&hc, state.path(), &[(Key::ReviewRounds, Value::Count(1))]);

        let space = Space::new(state.path(), "sp1").unwrap();
        assert_eq!(
            refused.unwrap_err().to_string(),
            "`heelr up --set` is the engineer's: it runs only in a terminal with no `heelr.role`, and this terminal's is `worker`"
        );
        assert!(!Place::session(&space).file.exists());
        assert!(hc.launched.borrow().is_empty());
    }
}
