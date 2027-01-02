//! The arguments `heelr` takes: each command, its options, and the help `--help` prints.
//! Only the `heelr` program reads this file. The program's files are the ones in this
//! folder, and the library's are in `src/`.

use std::ffi::OsStr;
use std::path::PathBuf;

use clap::{ArgGroup, Args, Parser, Subcommand};
use clap_complete::engine::{ArgValueCompleter, CompletionCandidate};
use heelr::commands::Audience;
use heelr::{findings, learn, playbook, settings};

#[derive(Parser)]
#[command(
    version = heelr::stamp::version(),
    about,
    arg_required_else_help = true,
    args_conflicts_with_subcommands = true,
    after_help = "Agent? Run: heelr --skill",
    group(ArgGroup::new("instead").args(["skill", "commands"]).required(true))
)]
pub(crate) struct Cli {
    /// The command to run. `--skill` and `--commands` are the ways to run without one
    #[command(subcommand)]
    pub(crate) command: Option<Command>,
    /// Print the manual an agent reads to use `heelr`
    #[arg(long)]
    pub(crate) skill: bool,
    /// Print the commands you run, each with what it does, as the Herdr app's help shows them
    #[arg(long)]
    pub(crate) commands: bool,
    /// With `--commands`, print JSON instead of text
    #[arg(long, requires = "commands")]
    pub(crate) json: bool,
}

/// Who runs each command, by its name. `heelr --commands` lists the engineer's, and a test
/// fails when a command has no audience here, or has two.
pub(crate) const AUDIENCE: [(&str, Audience); 26] = [
    ("status", Audience::Both),
    ("inbox", Audience::Both),
    ("state", Audience::Both),
    ("clean", Audience::Engineer),
    ("doctor", Audience::Both),
    ("dock", Audience::Engineer),
    ("undock", Audience::Engineer),
    ("up", Audience::Engineer),
    ("down", Audience::Engineer),
    ("pause", Audience::Engineer),
    ("resume", Audience::Engineer),
    ("route", Audience::Both),
    ("run", Audience::Agent),
    ("news", Audience::Agent),
    ("start", Audience::Agent),
    ("session", Audience::Agent),
    ("report", Audience::Both),
    ("review", Audience::Both),
    ("learn", Audience::Both),
    ("reflect", Audience::Both),
    ("pr", Audience::Engineer),
    ("settings", Audience::Engineer),
    ("playbook", Audience::Both),
    ("reviewer", Audience::Both),
    ("demo", Audience::Engineer),
    ("watch", Audience::Agent),
];

#[derive(Debug, Subcommand)]
pub(crate) enum Command {
    /// Show the terminals in a space and what each one reports
    Status {
        /// The space to report on. Defaults to the space of the terminal this runs in
        #[arg(long, conflicts_with = "all")]
        space: Option<String>,
        /// Report on every space on this machine with a live drover or herd, or with something in its inbox. Starts no watcher
        #[arg(long)]
        all: bool,
        /// How many days of news to show. Defaults to `news.days` in your settings, else 7
        #[arg(long, value_name = "DAYS", value_parser = clap::value_parser!(u32).range(1..))]
        news_days: Option<u32>,
        /// Print JSON instead of text
        #[arg(long)]
        json: bool,
    },
    /// Show what waits on you in a space: blocked agents, and runs that are ready, stopped, or failed
    Inbox {
        /// The space to report on. Defaults to the space of the terminal this runs in
        #[arg(long, conflicts_with = "all")]
        space: Option<String>,
        /// Report on every space on this machine with a live drover, herd, or watcher: its state, its drover, how many agents work, and its inbox
        #[arg(long)]
        all: bool,
        /// Print JSON instead of text
        #[arg(long)]
        json: bool,
    },
    /// Show what a space's state holds: the space, its drover and watcher, and each run
    State {
        /// The space to show. Defaults to the space of the terminal this runs in
        #[arg(long)]
        space: Option<String>,
        /// List the files in the space's state folder instead
        #[arg(long, conflicts_with_all = ["file", "search"])]
        files: bool,
        /// Print one file of the space's state folder instead, named relative to it, as
        /// `--files` lists it. Prints the first 256 KiB, or a log's last 500 records
        #[arg(long, value_name = "PATH", conflicts_with = "search")]
        file: Option<PathBuf>,
        /// Print the file from what's kept of a demo that ended instead, by when it started
        #[arg(
            long,
            value_name = "STARTED",
            requires = "file",
            conflicts_with = "space"
        )]
        demo: Option<u64>,
        /// Find a text in the names and the lines of the files in the space's state folder
        /// instead, ignoring case. Prints the first 200 matches
        #[arg(long, value_name = "TEXT", allow_hyphen_values = true)]
        search: Option<String>,
        /// Print JSON instead of text
        #[arg(long)]
        json: bool,
    },
    /// List what a space still holds about runs that are over, and remove it with `--yes`
    Clean {
        /// The space to clean. Defaults to the space of the terminal this runs in
        #[arg(long)]
        space: Option<String>,
        /// Remove what it lists. Without this, nothing is removed
        #[arg(long)]
        yes: bool,
        /// Remove only what an earlier list named, by the `listed` its `--json` gave. When
        /// something changed since, nothing is removed, and the new list is printed
        #[arg(long, value_name = "LISTED", requires = "yes")]
        listed: Option<String>,
        /// Print JSON instead of text
        #[arg(long)]
        json: bool,
    },
    /// Check that the install is whole, and say how to fix what isn't
    Doctor {
        /// Check only that each space's live watcher runs this heelr, as `just install-cli` does after it installs one
        #[arg(long)]
        watchers: bool,
        /// Print JSON instead of text
        #[arg(long)]
        json: bool,
    },
    /// Put Heelr's panel and its signal into a layout of the Herdr app
    ///
    /// Reavr's panel goes under Heelr's when the app home has the mod `reavr`
    Dock {
        /// The layout to dock into. Defaults to the one the app shows. A layout the app
        /// ships is copied to `heelr` first, because the app replaces its own on every start
        #[arg(long, value_name = "NAME")]
        layout: Option<String>,
        /// The Herdr app home. Defaults to `HERDR_APP_HOME`, else `.config/herdr-app` in
        /// your home folder
        #[arg(long, value_name = "FOLDER")]
        app_home: Option<PathBuf>,
        /// Print JSON instead of text
        #[arg(long)]
        json: bool,
    },
    /// Take Heelr's panel, Reavr's, and the signal out of a layout of the Herdr app
    Undock {
        /// The layout to take them out of. Defaults to the one the app shows
        #[arg(long, value_name = "NAME")]
        layout: Option<String>,
        /// The Herdr app home. Defaults to `HERDR_APP_HOME`, else `.config/herdr-app` in
        /// your home folder
        #[arg(long, value_name = "FOLDER")]
        app_home: Option<PathBuf>,
        /// Print JSON instead of text
        #[arg(long)]
        json: bool,
    },
    /// Start the space's drover and its watcher, unless it already has them
    Up {
        /// The space to start it in. Defaults to the space of the terminal this runs in
        #[arg(long)]
        space: Option<String>,
        /// Start the watcher with `--debug`. A watcher that's already live is left as it was
        #[arg(long)]
        debug: bool,
        /// The playbook the drover moves the work by. `heelr playbook list` names them. The
        /// space keeps a copy, which a later drover reads without the flag
        #[arg(long, value_name = "NAME", add = ArgValueCompleter::new(playbook_names))]
        playbook: Option<String>,
        /// The engineer's first request to the drover, which its task ends with. A drover
        /// that's already running has its task, so it isn't sent
        #[arg(long, allow_hyphen_values = true)]
        prompt: Option<String>,
        /// Set a setting for this space alone, as `heelr settings set --space` does. Give it
        /// once for each setting. Refused in a terminal that carries `heelr.role`
        #[arg(long = "set", value_name = "KEY=VALUE", value_parser = setting_pair)]
        set: Vec<(settings::Key, settings::Value)>,
        /// The folder the drover and the watcher start in. Defaults to the folder this runs
        /// in. Refused when it isn't there
        #[arg(long)]
        folder: Option<PathBuf>,
        /// Print JSON instead of text
        #[arg(long)]
        json: bool,
    },
    /// End the space's watcher, so `heelr up` can start it again, and start an agent that reads what the space's agents learned
    Down {
        /// The space to end it in. Defaults to the space of the terminal this runs in
        #[arg(long)]
        space: Option<String>,
        /// End the space's drover as well, which loses its conversation
        #[arg(long)]
        drover: bool,
        /// Start a reflection even when your `reflect.on_down` is off. With nothing to read, or while a reflector still reads, it starts none
        #[arg(long, conflicts_with = "no_reflect")]
        reflect: bool,
        /// Start no reflection, even when your `reflect.on_down` is on
        #[arg(long)]
        no_reflect: bool,
        /// Print JSON instead of text
        #[arg(long)]
        json: bool,
    },
    /// Pause every Heelr agent in a space: stop each one's turn and hold the watcher's news until `heelr resume`
    Pause {
        /// The space to pause. Defaults to the space of the terminal this runs in
        #[arg(long)]
        space: Option<String>,
        /// Print JSON instead of text
        #[arg(long)]
        json: bool,
    },
    /// Resume a space `heelr pause` paused: tell each agent it stopped to carry on, except a worker that already has, and let the watcher send what waited
    Resume {
        /// The space to resume. Defaults to the space of the terminal this runs in
        #[arg(long)]
        space: Option<String>,
        /// Print JSON instead of text
        #[arg(long)]
        json: bool,
    },
    /// Show the drover route, the space's plan, and change it
    Route {
        #[command(subcommand)]
        command: RouteCommand,
    },
    /// Start workers, and report how far a run has got
    Run {
        #[command(subcommand)]
        command: RunCommand,
    },
    /// Read the news the watcher recorded for the drover. It runs only in a drover's terminal
    News {
        #[command(subcommand)]
        command: NewsCommand,
    },
    /// Run this terminal's agent, with a session it records and the limits of the terminal's role. Only a template's command runs this
    Start,
    /// Print the arguments that give this terminal's agent its session, and record the session. Only a template whose command is `claude $(heelr session)` runs this
    #[command(hide = true)]
    Session,
    /// Build the page that shows a space's progress outside Herdr
    Report {
        #[command(subcommand)]
        command: ReportCommand,
    },
    /// Freeze a worktree's work as a review round, and show what a round covers
    Review {
        #[command(subcommand)]
        command: ReviewCommand,
    },
    /// Record a surprise or a correction in the space's learnings, with who met it and where
    Learn {
        /// What happened
        #[arg(allow_hyphen_values = true, value_parser = clap::builder::NonEmptyStringValueParser::new())]
        happened: String,
        /// What would have helped
        #[arg(long, allow_hyphen_values = true, value_parser = clap::builder::NonEmptyStringValueParser::new())]
        helped: String,
        /// Where the fix would go: Heelr itself, a prompt, the repository, or the work
        #[arg(long, value_parser = clap::builder::PossibleValuesParser::new(learn::About::NAMES))]
        about: Option<String>,
        /// The space to record it in. Defaults to the space of the terminal this runs in
        #[arg(long)]
        space: Option<String>,
        /// Print JSON instead of text
        #[arg(long)]
        json: bool,
    },
    /// Gather the learnings no reflection has read, a digest of each run, and the prompts the space used, into one file
    #[command(args_conflicts_with_subcommands = true)]
    Reflect {
        #[command(subcommand)]
        command: Option<ReflectCommand>,
        /// Also start an agent that reads the file and suggests changes, which `heelr reflect show` prints
        #[arg(long)]
        read: bool,
        /// The space to reflect on. Defaults to the space of the terminal this runs in
        #[arg(long)]
        space: Option<String>,
        /// Print JSON instead of text
        #[arg(long)]
        json: bool,
    },
    /// Open a GitHub pull request to read, and list those you opened
    Pr {
        #[command(subcommand)]
        command: PrCommand,
    },
    /// Show your own settings, and change them
    Settings {
        #[command(subcommand)]
        command: SettingsCommand,
    },
    /// List the playbooks a drover can move work by, and print one
    Playbook {
        #[command(subcommand)]
        command: PlaybookCommand,
    },
    /// List the reviewers a playbook can name for a review, and print one
    Reviewer {
        #[command(subcommand)]
        command: ReviewerCommand,
    },
    /// Show the features working together in a space of the demo's own, on work that doesn't matter
    #[command(args_conflicts_with_subcommands = true)]
    Demo {
        #[command(subcommand)]
        command: Option<DemoCommand>,
        /// Also have the drover publish the progress report as an artifact
        #[arg(long)]
        artifact: bool,
        /// Use fake agents, which need no model. They can't publish an artifact
        #[arg(long, conflicts_with = "artifact")]
        fake: bool,
        /// The playbook the drover follows, whose reviewers read each run. Defaults to `default`.
        /// Fake agents take its reviewers, and play the same script
        #[arg(long, value_name = "NAME", add = ArgValueCompleter::new(playbook_names))]
        playbook: Option<String>,
        /// Set a model, or a review's rounds or verifiers, for this demo alone. Give it once for
        /// each setting. Refused with `--fake`, and in a terminal that carries `heelr.role`
        #[arg(long = "set", value_name = "KEY=VALUE", value_parser = setting_pair)]
        set: Vec<(settings::Key, settings::Value)>,
        /// What a worker does in the sample repository, in one line. Give it once for each run,
        /// up to three. Defaults to the demo's own two tasks. Refused with `--fake`
        #[arg(long = "task", value_name = "TEXT", allow_hyphen_values = true)]
        tasks: Vec<String>,
        /// Start the watcher with `--debug`
        #[arg(long)]
        debug: bool,
        /// Print JSON instead of text
        #[arg(long)]
        json: bool,
    },
    /// Follow a space's terminals and record the news. It runs only in the terminal `heelr up` starts it in
    Watch {
        /// The space to watch. Defaults to the space of the terminal this runs in
        #[arg(long)]
        space: Option<String>,
        /// Also print each line of `hc events`, and what came of it
        #[arg(long)]
        debug: bool,
    },
}

/// What every `heelr route` command takes.
#[derive(Debug, Args)]
pub(crate) struct RouteOf {
    /// The space whose route it is. Defaults to the space of the terminal this runs in
    #[arg(long)]
    pub(crate) space: Option<String>,
    /// Print JSON instead of text
    #[arg(long)]
    pub(crate) json: bool,
}

#[derive(Debug, Subcommand)]
pub(crate) enum RouteCommand {
    /// Print how far the route has got, its steps, and which is next
    Show {
        #[command(flatten)]
        of: RouteOf,
    },
    /// Make the route, or change its head. Each text is one line
    #[command(group(ArgGroup::new("head").args(["title", "about", "base"]).required(true).multiple(true)))]
    Set {
        /// The route's title. A new route needs it
        #[arg(long, allow_hyphen_values = true)]
        title: Option<String>,
        /// What the space is for. A new route needs it
        #[arg(long, allow_hyphen_values = true)]
        about: Option<String>,
        /// The branch the work merges into. A new route takes the one `origin/HEAD` names
        #[arg(long)]
        base: Option<String>,
        #[command(flatten)]
        of: RouteOf,
    },
    /// Add a step, at the end unless `--after` or `--first` says where
    Add {
        /// The step's id, in kebab-case, which every other command names it by
        id: String,
        /// The step's title, on one line
        #[arg(allow_hyphen_values = true)]
        title: String,
        /// Put it after this step
        #[arg(long, value_name = "ID", conflicts_with = "first")]
        after: Option<String>,
        /// Put it before every other step
        #[arg(long)]
        first: bool,
        /// What has to be true for the engineer to approve it, on one line
        #[arg(long, value_name = "TEXT", allow_hyphen_values = true)]
        done_when: Option<String>,
        #[command(flatten)]
        of: RouteOf,
    },
    /// Change a step's title, or when it's done
    #[command(group(ArgGroup::new("texts").args(["title", "done_when"]).required(true).multiple(true)))]
    Edit {
        /// The step's id
        id: String,
        /// Its new title, on one line
        #[arg(long, allow_hyphen_values = true)]
        title: Option<String>,
        /// What has to be true for the engineer to approve it, on one line
        #[arg(long, value_name = "TEXT", allow_hyphen_values = true)]
        done_when: Option<String>,
        #[command(flatten)]
        of: RouteOf,
    },
    /// Put a step in another place
    #[command(group(ArgGroup::new("place").args(["after", "first"]).required(true)))]
    Move {
        /// The step's id
        id: String,
        /// Put it after this step
        #[arg(long, value_name = "ID")]
        after: Option<String>,
        /// Put it before every other step
        #[arg(long)]
        first: bool,
        #[command(flatten)]
        of: RouteOf,
    },
    /// Remove a step. Refused while the run its `run` line names isn't done
    Remove {
        /// The step's id
        id: String,
        #[command(flatten)]
        of: RouteOf,
    },
    /// Say which step is next. Refused for a step that has a marker
    #[command(group(ArgGroup::new("which").args(["id", "none"]).required(true)))]
    Next {
        /// The step's id
        id: Option<String>,
        /// Say that no step is next
        #[arg(long)]
        none: bool,
        #[command(flatten)]
        of: RouteOf,
    },
    /// Mark a step done. Refused while the run its `run` line names isn't done
    Done {
        /// The step's id
        id: String,
        #[command(flatten)]
        of: RouteOf,
    },
    /// Record a reason in the route's journal, such as what the engineer chose and why. A
    /// decision on a finding goes in `heelr review decide`
    Note {
        /// The reason
        #[arg(allow_hyphen_values = true)]
        text: String,
        /// The step it's about
        #[arg(long, value_name = "ID")]
        step: Option<String>,
        #[command(flatten)]
        of: RouteOf,
    },
    /// Print the journal: each change to the route, and each reason
    Journal {
        /// Print only what's about this step, and each change that made it next
        #[arg(long, value_name = "ID")]
        step: Option<String>,
        #[command(flatten)]
        of: RouteOf,
    },
}

#[derive(Debug, Subcommand)]
pub(crate) enum DemoCommand {
    /// Say whether this machine runs a demo
    Status {
        /// Print JSON instead of text
        #[arg(long)]
        json: bool,
    },
    /// Stop the demo's terminals, keep what its agents learned, remove everything else it wrote, and start an agent that reads what they learned
    End {
        /// Start no agent. What the demo's agents learned is kept all the same
        #[arg(long)]
        no_reflect: bool,
        /// Print JSON instead of text
        #[arg(long)]
        json: bool,
    },
}

#[derive(Debug, Subcommand)]
pub(crate) enum ReflectCommand {
    /// Print what the space's reflectors suggested. In your own terminal, `heelr up` then stops saying that it waits
    Show {
        /// The number of the reflection. Defaults to each one a reflector read
        n: Option<u32>,
        /// The space to show. Defaults to the space of the terminal this runs in
        #[arg(long)]
        space: Option<String>,
        /// Show a demo that ended instead: the newest an agent read, or the newest of all when
        /// an agent read none, or the one that started at this time, as `heelr demo end` and `heelr clean` name it
        #[arg(long, value_name = "STARTED", num_args = 0..=1, require_equals = true, conflicts_with = "space")]
        demo: Option<Option<u64>>,
        /// Print JSON instead of text. It doesn't count as you reading them
        #[arg(long)]
        json: bool,
    },
    /// Record a change you suggest. Only a reflector runs this. Cite at least one learning or line of the digest
    Suggest {
        /// Where the fix would go: Heelr itself, a prompt, the repository, or the work
        #[arg(long, value_parser = clap::builder::PossibleValuesParser::new(learn::About::NAMES))]
        target: String,
        /// The file or the command to change
        #[arg(long = "where", value_name = "FILE OR COMMAND", value_parser = clap::builder::NonEmptyStringValueParser::new())]
        place: String,
        /// What's wrong, in one sentence
        #[arg(long, allow_hyphen_values = true, value_parser = clap::builder::NonEmptyStringValueParser::new())]
        summary: String,
        /// What to add or change
        #[arg(long, allow_hyphen_values = true, value_parser = clap::builder::NonEmptyStringValueParser::new())]
        change: String,
        /// A learning it rests on, such as L2. Repeat it for each
        #[arg(long = "learning", value_name = "ID")]
        learnings: Vec<String>,
        /// A line of the digest it rests on, such as D3. Repeat it for each
        #[arg(long, value_name = "ID")]
        digest: Vec<String>,
        /// Print JSON instead of text
        #[arg(long)]
        json: bool,
    },
    /// Say that you've read the whole reflection, so its learnings count as read. Only a reflector runs this
    Done {
        /// Print JSON instead of text
        #[arg(long)]
        json: bool,
    },
}

#[derive(Debug, Subcommand)]
pub(crate) enum ReviewCommand {
    /// Open the next round for the worktree this runs in: freeze its files, uncommitted ones too. A new file over 1 MiB, or named like a secret, is held back and listed
    Start {
        /// The commit to compare with, for the first round. Defaults to where the branch started
        #[arg(long)]
        base: Option<String>,
        /// A file to have in this round and every later one, though it would be held back. Repeat it for each. Only the engineer's terminal takes it
        #[arg(long, value_name = "PATH")]
        include: Vec<PathBuf>,
        /// Start the reviewer on the round: a fresh agent that records what it finds
        #[arg(long)]
        read: bool,
        /// The space the review belongs to. Defaults to the space of the terminal this runs in.
        /// Ignored in a pull request's folder, whose review is in no space
        #[arg(long)]
        space: Option<String>,
        /// Print JSON instead of text
        #[arg(long)]
        json: bool,
    },
    /// Record a defect in the latest round. It runs only in a reviewer's terminal
    Finding {
        /// The file, as a path from the top of the worktree
        #[arg(long)]
        file: String,
        /// The first line it's about, in the file as the round froze it
        #[arg(long)]
        line: u32,
        /// The last line it's about, when it covers more than one
        #[arg(long)]
        end_line: Option<u32>,
        /// How much it matters
        #[arg(long, value_parser = clap::builder::PossibleValuesParser::new(findings::Severity::NAMES))]
        severity: String,
        /// One sentence on what's wrong
        #[arg(long, allow_hyphen_values = true)]
        summary: String,
        /// The steps to what goes wrong, for whom, from the code as written
        #[arg(long, allow_hyphen_values = true)]
        scenario: String,
        /// What you read to try to disprove it
        #[arg(long, allow_hyphen_values = true)]
        evidence: Option<String>,
        /// Another place with the same defect, as `file:line`. Repeat it for each
        #[arg(long = "instance")]
        instances: Vec<String>,
        /// An earlier finding heelr matched this one to, when yours is a different defect: say in `--evidence` how they differ. Repeat it for each
        #[arg(long, value_name = "FINDING")]
        not_same: Vec<String>,
        /// Which reviewer you are, by its name. Defaults to the one this terminal was started as, or `standards`
        #[arg(long, alias = "reader", value_name = "NAME", value_parser = reviewer_name)]
        reviewer: Option<String>,
        /// The space the review belongs to. Defaults to the space of the terminal this runs in.
        /// Ignored in a pull request's folder, whose review is in no space
        #[arg(long)]
        space: Option<String>,
        /// Print JSON instead of text
        #[arg(long)]
        json: bool,
    },
    /// Say whether a finding's failure can happen. It runs only in a verifier's terminal
    #[command(group(clap::ArgGroup::new("answer").required(true)))]
    Vote {
        /// The finding, such as F1
        finding: String,
        /// The failure can happen from the code as written
        #[arg(long, group = "answer")]
        real: bool,
        /// The failure can't happen
        #[arg(long, group = "answer")]
        not_real: bool,
        /// Nothing the repository holds can answer it, so the engineer decides
        #[arg(long, group = "answer")]
        cant_tell: bool,
        /// Why, from the code you read. With `--cant-tell`, what would settle it
        #[arg(long, allow_hyphen_values = true)]
        reason: String,
        /// The defect was there before the review's base
        #[arg(long, conflicts_with_all = ["not_real", "cant_tell"])]
        pre_existing: bool,
        /// The earlier finding on its line that this one is the same defect as
        #[arg(long, value_name = "FINDING", conflicts_with = "cant_tell")]
        same_as: Option<String>,
        /// The space the review belongs to. Defaults to the space of the terminal this runs in.
        /// Ignored in a pull request's folder, whose review is in no space
        #[arg(long)]
        space: Option<String>,
        /// Print JSON instead of text
        #[arg(long)]
        json: bool,
    },
    /// Start the latest round's verifiers: fresh agents that each try to refute every finding
    Verify {
        /// The space the review belongs to. Defaults to the space of the terminal this runs in.
        /// Ignored in a pull request's folder, whose review is in no space
        #[arg(long)]
        space: Option<String>,
        /// Print JSON instead of text
        #[arg(long)]
        json: bool,
    },
    /// Say you have finished reading the latest round. It runs only in a reviewer's terminal
    Done {
        /// Which reviewer you are, by its name. Defaults to the one this terminal was started as, or `standards`
        #[arg(long, alias = "reader", value_name = "NAME", value_parser = reviewer_name)]
        reviewer: Option<String>,
        /// Why you couldn't read what you were given. The round then isn't clean
        #[arg(long, allow_hyphen_values = true)]
        not_reviewed: Option<String>,
        /// The space the review belongs to. Defaults to the space of the terminal this runs in.
        /// Ignored in a pull request's folder, whose review is in no space
        #[arg(long)]
        space: Option<String>,
        /// Print JSON instead of text
        #[arg(long)]
        json: bool,
    },
    /// Answer a finding a review gave you to fix, or a comment the engineer sent you.
    /// It runs only in a worker's terminal
    #[command(group(clap::ArgGroup::new("proposes").required(true)))]
    Reply {
        /// The finding or the comment, such as F1 or C1
        id: String,
        /// You changed the code. On a finding nobody asked you to fix, it marks it fixed too
        #[arg(long, group = "proposes")]
        fixed: bool,
        /// You left the code as it is, and the engineer decides
        #[arg(long, group = "proposes")]
        wontfix: bool,
        /// It asked something, and the note answers it
        #[arg(long, group = "proposes")]
        answered: bool,
        /// The engineer asked for a change while still reading the round, and you'll make
        /// it once they submit the round and ask for changes
        #[arg(long, group = "proposes")]
        will_change: bool,
        /// What you changed, or why you changed nothing
        #[arg(long, allow_hyphen_values = true)]
        note: String,
        /// The commit that holds the fix
        #[arg(long, requires = "fixed")]
        commit: Option<String>,
        /// The space the review belongs to. Defaults to the space of the terminal this runs in.
        /// Ignored in a pull request's folder, whose review is in no space
        #[arg(long)]
        space: Option<String>,
        /// Print JSON instead of text
        #[arg(long)]
        json: bool,
    },
    /// Print the findings a round handed back for you to fix, a round as the engineer
    /// submitted it, or a question the engineer asked, in the worktree this runs in
    Read {
        /// The round. Defaults to the latest that handed findings back
        #[arg(long)]
        round: Option<u32>,
        /// The engineer's submission to print instead, such as S1
        #[arg(long, conflicts_with = "round")]
        submission: Option<String>,
        /// The thread to print instead, with the question the engineer asked in it, such as C1
        /// or F1
        #[arg(long, conflicts_with_all = ["round", "submission"])]
        ask: Option<String>,
        /// The space the review belongs to. Defaults to the space of the terminal this runs in.
        /// Ignored in a pull request's folder, whose review is in no space
        #[arg(long)]
        space: Option<String>,
        /// Print JSON instead of text
        #[arg(long)]
        json: bool,
    },
    /// Say what you want changed on a round: on a line, on a file, or on the overview. It
    /// goes when you finish the review. With `--edit` or `--remove`, change one that hasn't
    /// gone. Only the engineer runs this: it refuses an agent's terminal
    Comment {
        /// What you want changed
        #[arg(long, required_unless_present = "remove", allow_hyphen_values = true)]
        body: Option<String>,
        /// Give a pending comment, such as C1, the new `--body`, in place of adding
        /// another
        #[arg(long, value_name = "COMMENT", conflicts_with_all = ["file", "round", "remove"])]
        edit: Option<String>,
        /// Remove a pending comment, such as C1
        #[arg(long, value_name = "COMMENT", conflicts_with_all = ["body", "file", "round"])]
        remove: Option<String>,
        /// Leave the code as it is, and tell the worker so, in place of asking for a change
        #[arg(long, conflicts_with_all = ["edit", "remove"])]
        leave: bool,
        /// With `--leave`, what not to raise again in this run, in your words
        #[arg(
            long,
            value_name = "TEXT",
            requires = "leave",
            allow_hyphen_values = true
        )]
        kind: Option<String>,
        /// The file, as a path from the top of the worktree. Without one, the comment is on
        /// the overview
        #[arg(long)]
        file: Option<String>,
        /// The first line it's about, in the file as the round froze it. Without one, the
        /// comment is on the file
        #[arg(long, requires = "file")]
        line: Option<u32>,
        /// The last line it's about, when it covers more than one
        #[arg(long, requires = "line")]
        end_line: Option<u32>,
        /// Count the lines in the commit the diff compares with, for a line the change
        /// removed. `heelr review diff --json` gives it as `base`
        #[arg(long, requires = "line")]
        old: bool,
        /// The round. Defaults to the latest
        #[arg(long)]
        round: Option<u32>,
        /// A folder in the worktree. Defaults to the folder this runs in
        #[arg(long)]
        folder: Option<PathBuf>,
        /// The space the review belongs to. Defaults to the space of the terminal this runs in.
        /// Ignored in a pull request's folder, whose review is in no space
        #[arg(long)]
        space: Option<String>,
        /// Print JSON instead of text
        #[arg(long)]
        json: bool,
    },
    /// Ask the run's worker a question now, while you read a round: in a thread, on a line, on
    /// a file, or on the overview. The answer changes no code. Only the engineer runs
    /// this: it refuses an agent's terminal
    Ask {
        /// The thread to ask in, such as C1 or F1
        #[arg(long, value_name = "ID", conflicts_with_all = ["file", "round"])]
        on: Option<String>,
        /// When the latest answer you read in it was made, in milliseconds since the Unix
        /// epoch, or 0 when you read none. A newer answer stays unread. Defaults to the latest
        #[arg(long, value_name = "AT", requires = "on")]
        answer: Option<u64>,
        /// What you want to know. Without it, the worker is asked to explain and to suggest a
        /// fix. A question on the overview needs it
        #[arg(long, allow_hyphen_values = true)]
        body: Option<String>,
        /// The file, as a path from the top of the worktree. Without one, the question is on
        /// the overview
        #[arg(long)]
        file: Option<String>,
        /// The first line it's about, in the file as the round froze it. Without one, the
        /// question is on the file
        #[arg(long, requires = "file")]
        line: Option<u32>,
        /// The last line it's about, when it covers more than one
        #[arg(long, requires = "line")]
        end_line: Option<u32>,
        /// Count the lines in the commit the diff compares with, for a line the change
        /// removed. `heelr review diff --json` gives it as `base`
        #[arg(long, requires = "line")]
        old: bool,
        /// The round. Defaults to the latest
        #[arg(long)]
        round: Option<u32>,
        /// A folder in the worktree. Defaults to the folder this runs in
        #[arg(long)]
        folder: Option<PathBuf>,
        /// The space the review belongs to. Defaults to the space of the terminal this runs in.
        /// Ignored in a pull request's folder, whose review is in no space
        #[arg(long)]
        space: Option<String>,
        /// Print JSON instead of text
        #[arg(long)]
        json: bool,
    },
    /// Decide what to do about a thread: a finding, a comment, or an answer. It goes when you
    /// finish the review, and stands until you change it. The drover's terminal records what
    /// the engineer said there, in `--note`. It refuses every other agent's
    #[command(group(clap::ArgGroup::new("choice").required(true)))]
    Decide {
        /// The thread, such as C1 or F1
        id: String,
        /// Have the worker make the change, as the latest suggestion in the thread has it
        #[arg(long, group = "choice")]
        fix: bool,
        /// Leave the code as it is
        #[arg(long, group = "choice")]
        leave: bool,
        /// Take back a decision that hasn't gone
        #[arg(long, group = "choice")]
        undo: bool,
        /// What you add to it
        #[arg(long, conflicts_with = "undo", allow_hyphen_values = true)]
        note: Option<String>,
        /// Say that you give the worker the decision yourself, so the review doesn't send it.
        /// Only for the drover
        #[arg(long, conflicts_with = "undo")]
        passed_on: bool,
        /// With `--leave`, what not to raise again in this run, in your words
        #[arg(long, value_name = "TEXT", conflicts_with_all = ["fix", "undo"], allow_hyphen_values = true)]
        kind: Option<String>,
        /// When the latest answer you read in it was made, in milliseconds since the Unix
        /// epoch, or 0 when you read none. A newer answer stays unread. Defaults to the latest
        #[arg(long, value_name = "AT")]
        answer: Option<u64>,
        /// A folder in the worktree. Defaults to the folder this runs in
        #[arg(long)]
        folder: Option<PathBuf>,
        /// The space the review belongs to. Defaults to the space of the terminal this runs in.
        /// Ignored in a pull request's folder, whose review is in no space
        #[arg(long)]
        space: Option<String>,
        /// Print JSON instead of text
        #[arg(long)]
        json: bool,
    },
    /// Record that you read the latest answer in a thread, so the finish list doesn't say you
    /// haven't. Only the engineer runs this: it refuses an agent's terminal
    Open {
        /// The thread, such as C1 or F1
        id: String,
        /// When the latest answer you read in it was made, in milliseconds since the Unix
        /// epoch, or 0 when you read none. Nothing is recorded when a newer one came. Defaults to the latest
        #[arg(long, value_name = "AT")]
        answer: Option<u64>,
        /// A folder in the worktree. Defaults to the folder this runs in
        #[arg(long)]
        folder: Option<PathBuf>,
        /// The space the review belongs to. Defaults to the space of the terminal this runs in.
        /// Ignored in a pull request's folder, whose review is in no space
        #[arg(long)]
        space: Option<String>,
        /// Print JSON instead of text
        #[arg(long)]
        json: bool,
    },
    /// Print what goes to the worker when you finish the review, and what doesn't
    Finish {
        /// A folder in the worktree. Defaults to the folder this runs in
        #[arg(long)]
        folder: Option<PathBuf>,
        /// The space the review belongs to. Defaults to the space of the terminal this runs in.
        /// Ignored in a pull request's folder, whose review is in no space
        #[arg(long)]
        space: Option<String>,
        /// Print JSON instead of text
        #[arg(long)]
        json: bool,
    },
    /// Send the latest round back to the run's worker, with the fixes on the finish list. Only
    /// the engineer runs this: it refuses an agent's terminal
    Send {
        /// The stamp `heelr review finish` gave the list. A list that changed since is refused
        #[arg(long, value_name = "STAMP")]
        seen: String,
        /// A folder in the worktree. Defaults to the folder this runs in
        #[arg(long)]
        folder: Option<PathBuf>,
        /// The space the review belongs to. Defaults to the space of the terminal this runs in.
        /// Ignored in a pull request's folder, whose review is in no space
        #[arg(long)]
        space: Option<String>,
        /// Print JSON instead of text
        #[arg(long)]
        json: bool,
    },
    /// Approve the latest round, when no fix waits to be sent and the worker has none to make.
    /// Only the engineer runs this: it refuses an agent's terminal
    Approve {
        /// Approve it even though the worker still has a change to make
        #[arg(long)]
        anyway: bool,
        /// The stamp `heelr review finish` gave the list. A list that changed since is refused
        #[arg(long, value_name = "STAMP")]
        seen: String,
        /// A folder in the worktree. Defaults to the folder this runs in
        #[arg(long)]
        folder: Option<PathBuf>,
        /// The space the review belongs to. Defaults to the space of the terminal this runs in.
        /// Ignored in a pull request's folder, whose review is in no space
        #[arg(long)]
        space: Option<String>,
        /// Print JSON instead of text
        #[arg(long)]
        json: bool,
    },
    /// Print a round's diff with each thread on its line, for the worktree this runs in
    Diff {
        /// The round. Defaults to the latest
        #[arg(long)]
        round: Option<u32>,
        /// A folder in the worktree to read. Defaults to the folder this runs in
        #[arg(long)]
        folder: Option<PathBuf>,
        /// A changed file to print every line of, and not three lines around each change.
        /// Give it once for each file
        #[arg(long, value_name = "PATH")]
        expand: Vec<String>,
        /// A file to print the rows of, when `--json` leaves the largest files' rows out of
        /// a large diff and marks each `held`. Give it once for each file
        #[arg(long, value_name = "PATH")]
        rows: Vec<String>,
        /// The space the review belongs to. Defaults to the space of the terminal this runs in.
        /// Ignored in a pull request's folder, whose review is in no space
        #[arg(long)]
        space: Option<String>,
        /// Print JSON instead of text
        #[arg(long)]
        json: bool,
    },
    /// Show the latest round for the worktree this runs in, as it was frozen, and what each earlier one came to
    Show {
        /// The space the review belongs to. Defaults to the space of the terminal this runs in.
        /// Ignored in a pull request's folder, whose review is in no space
        #[arg(long)]
        space: Option<String>,
        /// Print JSON instead of text
        #[arg(long)]
        json: bool,
    },
}

#[derive(Debug, Subcommand)]
pub(crate) enum ReportCommand {
    /// Write the page to the space's state folder, from what `heelr status` reports
    Render {
        /// The space to report on. Defaults to the space of the terminal this runs in
        #[arg(long)]
        space: Option<String>,
        /// Print JSON instead of text
        #[arg(long)]
        json: bool,
    },
    /// Have the space's watcher render the page again whenever a status changes
    On {
        /// The space to turn it on for. Defaults to the space of the terminal this runs in
        #[arg(long)]
        space: Option<String>,
        /// Print JSON instead of text
        #[arg(long)]
        json: bool,
    },
    /// Stop the watcher rendering the page. The page stays as it last was
    Off {
        /// The space to turn it off for. Defaults to the space of the terminal this runs in
        #[arg(long)]
        space: Option<String>,
        /// Print JSON instead of text
        #[arg(long)]
        json: bool,
    },
    /// Copy the page to a file after each render, such as one on a shared drive
    File {
        /// Where the copy goes. A relative path starts from the current folder
        #[arg(required_unless_present = "off", conflicts_with = "off")]
        path: Option<PathBuf>,
        /// Stop copying the page. The last copy stays as it is
        #[arg(long)]
        off: bool,
        /// The space to copy the page for. Defaults to the space of the terminal this runs in
        #[arg(long)]
        space: Option<String>,
        /// Print JSON instead of text
        #[arg(long)]
        json: bool,
    },
    /// Have the watcher ask the drover to publish the page as an artifact
    Artifact {
        /// Record the artifact the page was published to, so the next publish updates it
        #[arg(long, conflicts_with = "off")]
        url: Option<String>,
        /// Stop asking the drover to publish. The artifact stays as it last was
        #[arg(long)]
        off: bool,
        /// The space to change it for. Defaults to the space of the terminal this runs in
        #[arg(long)]
        space: Option<String>,
        /// Print JSON instead of text
        #[arg(long)]
        json: bool,
    },
}

#[derive(Debug, Subcommand)]
pub(crate) enum NewsCommand {
    /// Print the news the drover hasn't taken, each piece with its id, and record it as taken. Run it when the watcher types a line that says to
    Read {
        /// The space whose news to read. Defaults to the space of the terminal this runs in
        #[arg(long)]
        space: Option<String>,
        /// Print JSON instead of text
        #[arg(long)]
        json: bool,
    },
    /// Wait until news for the drover has gone untaken for `--held` seconds, then print it as `heelr news read` does, record it as taken, and end. Keep it running in the background, and start it again once it ends
    Wait {
        /// How many seconds news waits for the drover to read it before this takes it
        #[arg(long, value_name = "SECONDS", default_value_t = 60, value_parser = clap::value_parser!(u64).range(1..))]
        held: u64,
        /// The space whose news to wait for. Defaults to the space of the terminal this runs in
        #[arg(long)]
        space: Option<String>,
        /// Print JSON instead of text
        #[arg(long)]
        json: bool,
    },
}

#[derive(Debug, Subcommand)]
pub(crate) enum RunCommand {
    /// Start a worker on a run, in a new terminal in the space
    Start {
        /// The run's name: 1 to 32 lowercase letters, digits, `-`, and `_`
        name: String,
        /// The file that holds the worker's brief, or `-` to read the brief from standard input. When a run whose brief came that way can't start, the error gives a file that holds it
        #[arg(long)]
        brief: PathBuf,
        /// Make the run a worktree and a branch of its own in the repository this folder is in, and start the worker there. The branch is the run's name, and starts at the commit `HEAD` names here. In a bare clone the worktree is `<run>` beside the others, and in a checkout it's `<checkout>-<run>` beside the checkout
        #[arg(long)]
        worktree: bool,
        /// The space to start it in. Defaults to the space of the terminal this runs in
        #[arg(long)]
        space: Option<String>,
        /// Print JSON instead of text
        #[arg(long)]
        json: bool,
    },
    /// Report how far this terminal's run has got. It runs only in a worker's terminal
    Status {
        /// One short line on what the worker is doing
        #[arg(allow_hyphen_values = true)]
        text: String,
        /// How much of the run is done, from 0 to 100
        #[arg(long, value_parser = clap::value_parser!(u8).range(0..=100))]
        done: Option<u8>,
    },
    /// `heelr session` by another name, for a worker template whose command is `claude $(heelr run session)`
    #[command(hide = true)]
    Session,
    /// Hand in this terminal's run: it is ready once the checks in the repository's `.heelr.json` pass. It lists each new file a review would hold back. It runs only in a worker's terminal
    Deliver {
        /// One short line on what the run did
        #[arg(allow_hyphen_values = true)]
        text: Option<String>,
        /// Print JSON instead of text
        #[arg(long)]
        json: bool,
    },
    /// End a run once the engineer says its work was accepted, merged, or dropped: record `done` news, which takes it out of the inbox, then end its worker's terminal. It refuses a run with uncommitted changes, and leaves its worktree and branch alone unless `--worktree` says otherwise. It runs only in a drover's terminal
    Done {
        /// The run's name
        name: String,
        /// The space it's in. Defaults to the space of the terminal this runs in
        #[arg(long)]
        space: Option<String>,
        /// Also remove the worktree `heelr run start --worktree` made for the run, and delete its branch, when the engineer asks. Refuses, and changes nothing, while the worktree has uncommitted or untracked changes, or the branch has commits no remote holds. A branch whose whole change a remote branch holds, as after a squash merge, counts as pushed
        #[arg(long)]
        worktree: bool,
        /// Print JSON instead of text
        #[arg(long)]
        json: bool,
    },
}

/// The names of the playbooks in Heelr's config folder that start with what was typed, each
/// with what it's for, as `heelr playbook list` lists them.
fn playbook_names(typed: &OsStr) -> Vec<CompletionCandidate> {
    let (Some(typed), Ok(folder)) = (
        typed.to_str(),
        playbook::folder(settings::file_from_env().as_deref()),
    ) else {
        return Vec::new();
    };
    playbook::starting_with(&folder, typed)
        .into_iter()
        .map(|playbook| {
            CompletionCandidate::new(playbook.name).help(
                Some(playbook.description)
                    .filter(|it| !it.is_empty())
                    .map(Into::into),
            )
        })
        .collect()
}

/// The names of the settings that start with what was typed.
fn setting_names(typed: &OsStr) -> Vec<CompletionCandidate> {
    settings::Key::NAMES
        .into_iter()
        .filter(|name| typed.to_str().is_some_and(|typed| name.starts_with(typed)))
        .map(CompletionCandidate::new)
        .collect()
}

#[derive(Debug, Subcommand)]
pub(crate) enum PrCommand {
    /// Open a GitHub pull request to read, with comments only you see. Run it again after a push
    ///
    /// It needs a public repository. It downloads less when this folder or a terminal is in a clone
    Review {
        /// The pull request: `271` in this folder's repository, `<repository>#271` of the same owner, `<owner>/<repository>#271`, or its link
        ///
        /// This folder's repository is the one its git remote `upstream` names on GitHub, or else `origin`, or else the only one its other remotes name. `#271` works too, and some shells need it in quotes
        #[arg(value_name = "NUMBER OR LINK")]
        pull: String,
        /// Print JSON instead of text
        #[arg(long)]
        json: bool,
    },
    /// Say which pull request some text names, as JSON for the app's dialog. It asks GitHub nothing
    #[command(hide = true)]
    Which {
        /// What was typed, as `heelr pr review` takes it. Without it, only the repository is given
        pull: Option<String>,
        /// The folder whose repository a number is in. Without it, a number is refused
        #[arg(long)]
        folder: Option<PathBuf>,
    },
    /// Ask GitHub whether an opened pull request was pushed to, and how its checks stand, for the app's review pane. It asks at most once in 2 minutes, and prints JSON
    #[command(hide = true)]
    Pushed {
        /// The folder `heelr pr review` named
        #[arg(long)]
        folder: PathBuf,
        /// Ask without waiting for the 2 minutes, unless the last request for the checks ended under 10 seconds ago
        #[arg(long)]
        now: bool,
    },
    /// List the pull requests you opened, the latest first
    List {
        /// Print JSON instead of text
        #[arg(long)]
        json: bool,
    },
    /// Delete a pull request you opened from this machine, with your comments on it
    ///
    /// It says what it deletes, and deletes nothing without `--yes`. Nothing brings it back
    Remove {
        /// The pull request, as `heelr pr review` takes it
        #[arg(value_name = "NUMBER OR LINK")]
        pull: String,
        /// Delete what it lists. Without this, nothing is deleted
        #[arg(long)]
        yes: bool,
        /// Print JSON instead of text
        #[arg(long)]
        json: bool,
    },
}

#[derive(Debug, Subcommand)]
pub(crate) enum PlaybookCommand {
    /// List each playbook in Heelr's config folder with what it's for
    List {
        /// Print JSON instead of text
        #[arg(long)]
        json: bool,
    },
    /// Print a playbook as a drover reads it
    Show {
        /// The playbook's name, as `heelr playbook list` gives it
        name: String,
        /// Print JSON instead of text
        #[arg(long)]
        json: bool,
    },
}

#[derive(Debug, Subcommand)]
pub(crate) enum ReviewerCommand {
    /// List each reviewer a playbook can name with what it reads for
    List {
        /// Print JSON instead of text
        #[arg(long)]
        json: bool,
    },
    /// Print what a reviewer reads for, as its file gives it
    Show {
        /// The reviewer's name, as `heelr reviewer list` gives it
        name: String,
        /// Print JSON instead of text
        #[arg(long)]
        json: bool,
    },
}

/// A `KEY=VALUE` that `heelr up --set` takes: a setting's name, and a value it takes.
fn setting_pair(text: &str) -> Result<(settings::Key, settings::Value), String> {
    let (name, value) = text
        .split_once('=')
        .ok_or_else(|| format!("`{text}` isn't KEY=VALUE"))?;
    let key = settings::Key::named(name)?;
    let value = settings::Value::from(value);
    key.check(&value)?;
    Ok((key, value))
}

/// A name `--reviewer` takes: one Heelr builds in, or one that can be a file's name.
fn reviewer_name(name: &str) -> Result<String, String> {
    findings::Reviewer::named(name).map(|_| name.to_string())
}

#[derive(Debug, Subcommand)]
pub(crate) enum SettingsCommand {
    /// List each setting with its value, and say where your settings file is
    Show {
        /// Show what a new space in this folder would start with, and where each value is from
        #[arg(long)]
        folder: Option<PathBuf>,
        /// Print JSON instead of text
        #[arg(long)]
        json: bool,
    },
    /// Set one of your settings, in `settings.json` in Heelr's config folder, or in a space's own with `--space`, and record it in that level's change log. Refused in a terminal that carries `heelr.role`
    Set {
        /// The setting, as `heelr settings show` names it, or `models.reviewers.<name>` for one reviewer's model
        #[arg(value_parser = settings::Key::named, add = ArgValueCompleter::new(setting_names))]
        key: settings::Key,
        /// A whole number from 1 up, `true` or `false` for a setting that's on or off, or a model such as `sonnet`
        value: settings::Value,
        /// Set it for this space alone, in its own level, which wins over a repository's `.heelr.json`
        #[arg(long, value_name = "ID")]
        space: Option<String>,
        /// Print JSON instead of text
        #[arg(long)]
        json: bool,
    },
    /// Remove one of your settings, so the next place that sets it wins, and record it in that level's change log. Refused in a terminal that carries `heelr.role`
    Unset {
        /// The setting, as `heelr settings show` names it, or `models.reviewers.<name>` for one reviewer's model
        #[arg(value_parser = settings::Key::named, add = ArgValueCompleter::new(setting_names))]
        key: settings::Key,
        /// Remove it from this space's own level
        #[arg(long, value_name = "ID")]
        space: Option<String>,
        /// Print JSON instead of text
        #[arg(long)]
        json: bool,
    },
}

#[cfg(test)]
mod tests {
    use std::assert_matches;

    use clap::CommandFactory;

    use super::*;

    #[test]
    fn status_takes_a_space_or_every_space_and_not_both() {
        let parse = |args: &[&str]| Cli::try_parse_from([&["heelr", "status"], args].concat());

        let both = parse(&["--all", "--space", "sp1"]);

        assert_eq!(
            both.err().unwrap().kind(),
            clap::error::ErrorKind::ArgumentConflict
        );
        assert!(parse(&["--all"]).is_ok());
        assert!(parse(&["--space", "sp1"]).is_ok());
    }

    #[test]
    fn up_takes_a_prompt() {
        let cli = Cli::try_parse_from(["heelr", "up", "--prompt", "Add a dark theme."]).unwrap();

        let Some(Command::Up { prompt, .. }) = cli.command else {
            panic!("not `heelr up`");
        };
        assert_eq!(prompt.as_deref(), Some("Add a dark theme."));
    }

    #[test]
    fn reflect_show_takes_the_last_demo_or_one_by_its_start_beside_a_number() {
        let parsed = |args: &[&str]| {
            let args = ["heelr", "reflect", "show"].iter().chain(args);
            match Cli::try_parse_from(args).ok()?.command {
                Some(Command::Reflect {
                    command: Some(ReflectCommand::Show { n, demo, .. }),
                    ..
                }) => Some((n, demo)),
                _ => None,
            }
        };

        let found = [
            parsed(&[]),
            parsed(&["--demo"]),
            parsed(&["--demo", "2"]),
            parsed(&["--demo=7"]),
            parsed(&["--demo", "--space", "sp1"]),
        ];

        assert_eq!(
            found,
            [
                Some((None, None)),
                Some((None, Some(None))),
                Some((Some(2), Some(None))),
                Some((None, Some(Some(7)))),
                None,
            ]
        );
    }

    #[test]
    fn cli_takes_skill_with_no_command() {
        let args = ["heelr", "--skill"];

        let cli = Cli::try_parse_from(args).unwrap();

        assert!(cli.skill);
        assert!(cli.command.is_none());
    }

    #[test]
    fn cli_takes_a_command_without_skill() {
        let args = ["heelr", "doctor"];

        let cli = Cli::try_parse_from(args).unwrap();

        assert!(!cli.skill);
        assert_matches!(
            cli.command,
            Some(Command::Doctor {
                watchers: false,
                json: false
            })
        );
    }

    #[test]
    fn cli_refuses_skill_beside_a_command() {
        let args = ["heelr", "--skill", "doctor"];

        let error = Cli::try_parse_from(args).err().map(|error| error.kind());

        assert_eq!(error, Some(clap::error::ErrorKind::ArgumentConflict));
    }

    #[test]
    fn cli_prints_help_when_it_gets_neither_a_command_nor_skill() {
        let args = ["heelr"];

        let error = Cli::try_parse_from(args).err().map(|error| error.kind());

        assert_eq!(
            error,
            Some(clap::error::ErrorKind::DisplayHelpOnMissingArgumentOrSubcommand)
        );
    }

    #[test]
    fn run_session_still_parses_for_a_template_installed_before_heelr_session() {
        let args = ["heelr", "run", "session"];

        let cli = Cli::try_parse_from(args).unwrap();

        assert_matches!(
            cli.command,
            Some(Command::Run {
                command: RunCommand::Session
            })
        );
    }

    #[test]
    fn run_help_leaves_out_run_session() {
        let mut command = Cli::command();
        let run = command.find_subcommand_mut("run").unwrap();

        let help = run.render_help().to_string();

        assert!(!help.contains("session"), "{help}");
    }

    fn reply_with(flags: &[&str]) -> bool {
        let start = ["heelr", "review", "reply", "F1", "--note", "main reads it"];
        Cli::try_parse_from(start.iter().chain(flags)).is_ok()
    }

    #[test]
    fn review_reply_takes_exactly_one_proposal() {
        let none = reply_with(&[]);
        let each =
            ["--fixed", "--wontfix", "--answered", "--will-change"].map(|flag| reply_with(&[flag]));
        let two = reply_with(&["--fixed", "--wontfix"]);

        assert_eq!((none, each, two), (false, [true, true, true, true], false));
    }

    fn comment_with(flags: &[&str]) -> bool {
        let start = ["heelr", "review", "comment", "--body", "name this"];
        Cli::try_parse_from(start.iter().chain(flags)).is_ok()
    }

    #[test]
    fn review_comment_takes_a_line_only_with_a_file_and_a_side_only_with_a_line() {
        let places = [
            comment_with(&[]),
            comment_with(&["--file", "a.rs"]),
            comment_with(&["--file", "a.rs", "--line", "2", "--end-line", "3", "--old"]),
        ];
        let refused = [
            comment_with(&["--line", "2"]),
            comment_with(&["--file", "a.rs", "--end-line", "3"]),
            comment_with(&["--file", "a.rs", "--old"]),
        ];

        assert_eq!((places, refused), ([true; 3], [false; 3]));
    }

    #[test]
    fn review_comment_edits_with_a_body_and_removes_without_one() {
        let taken = [
            parses(&["comment", "--edit", "C1", "--body", "more"]),
            parses(&["comment", "--remove", "C1"]),
            parses(&["comment", "--remove", "C1", "--folder", "work"]),
        ];
        let refused = [
            parses(&["comment", "--edit", "C1"]),
            parses(&["comment"]),
            parses(&["comment", "--remove", "C1", "--body", "more"]),
            parses(&[
                "comment", "--edit", "C1", "--remove", "C1", "--body", "more",
            ]),
            parses(&[
                "comment", "--edit", "C1", "--body", "more", "--file", "a.rs",
            ]),
            parses(&["comment", "--remove", "C1", "--round", "2"]),
        ];

        assert_eq!((taken, refused), ([true; 3], [false; 6]));
    }

    fn parses(arguments: &[&str]) -> bool {
        Cli::try_parse_from(["heelr", "review"].iter().chain(arguments)).is_ok()
    }

    #[test]
    fn review_done_takes_its_reviewer_by_the_flag_or_the_spelling_it_had() {
        let taken = ["--reviewer", "--reader"].map(|flag| parses(&["done", flag, "spec"]));
        let refused = parses(&["done", "--reviewer", "Not A Name"]);

        assert_eq!(taken, [true, true]);
        assert!(!refused);
    }

    #[test]
    fn review_decide_takes_one_choice_and_a_kind_only_with_leave() {
        let taken = [
            parses(&["decide", "F1", "--fix", "--note", "and its tests"]),
            parses(&["decide", "F1", "--leave", "--kind", "names"]),
            parses(&["decide", "F1", "--undo"]),
            parses(&["comment", "--body", "fine", "--leave", "--kind", "names"]),
        ];
        let refused = [
            parses(&["decide", "F1"]),
            parses(&["decide", "F1", "--fix", "--leave"]),
            parses(&["decide", "F1", "--fix", "--kind", "names"]),
            parses(&["decide", "F1", "--undo", "--note", "why"]),
            parses(&["comment", "--body", "fine", "--kind", "names"]),
        ];

        assert_eq!((taken, refused), ([true; 4], [false; 5]));
    }

    #[test]
    fn review_ask_takes_a_thread_or_a_place_and_needs_no_words() {
        let taken = [
            parses(&["ask", "--on", "F1"]),
            parses(&["ask", "--file", "a.rs", "--line", "2", "--old"]),
        ];
        let refused = [
            parses(&["ask", "--on", "F1", "--file", "a.rs"]),
            parses(&["ask", "--line", "2"]),
        ];

        assert_eq!((taken, refused), ([true; 2], [false; 2]));
    }

    #[test]
    fn review_send_and_approve_need_the_stamp_of_the_list_that_was_read() {
        for verb in ["send", "approve"] {
            assert!(parses(&[verb, "--seen", "ab12"]), "{verb}");
            assert!(!parses(&[verb]), "{verb}");
        }
    }

    #[test]
    fn review_read_takes_a_round_a_submission_or_a_question() {
        let either = [
            parses(&["read", "--round", "2"]),
            parses(&["read", "--submission", "S1"]),
            parses(&["read", "--ask", "C1"]),
        ];
        let two = [
            parses(&["read", "--round", "2", "--submission", "S1"]),
            parses(&["read", "--round", "2", "--ask", "C1"]),
            parses(&["read", "--submission", "S1", "--ask", "C1"]),
        ];

        assert_eq!((either, two), ([true; 3], [false; 3]));
    }
}
