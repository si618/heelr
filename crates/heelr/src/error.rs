//! The failures a `heelr` command can report.

use std::fmt;
use std::path::PathBuf;

use crate::hc::Role;
use crate::stamp::Stamp;

#[derive(Debug)]
pub enum Error {
    /// `hc` couldn't start, usually because it isn't installed.
    HcNotStarted {
        program: String,
        source: std::io::Error,
    },
    /// `hc` ran and reported a failure.
    HcFailed { args: Vec<String>, stderr: String },
    /// `hc` printed something this version of Heelr can't read.
    HcOutput {
        args: Vec<String>,
        source: serde_json::Error,
    },
    /// `hc --version` printed something that isn't a version.
    HcVersion { output: String },
    /// No space was named, and the command isn't running in a terminal that belongs to one.
    NoSpace,
    /// A space id can't be a folder name.
    SpaceName { space: String },
    /// `heelr state --file` was asked for a path it doesn't read: one outside the space's
    /// state folder, or one that isn't a file.
    StatePath { path: PathBuf, why: &'static str },
    /// No variable says where the state folder goes.
    NoStateFolder,
    /// No environment variable says where the engineer's settings are.
    NoConfigFolder,
    /// No environment variable says where the Herdr app home is.
    NoAppHome,
    /// A layout's name can't be a file name in the app home.
    LayoutName { name: String },
    /// A layout in the Herdr app home couldn't be read, changed, or written.
    Layout { path: PathBuf, reason: String },
    /// A file in the state folder couldn't be read or written.
    State {
        path: PathBuf,
        source: std::io::Error,
    },
    /// An agent's record of a session is there, and couldn't be read.
    Usage {
        path: PathBuf,
        source: std::io::Error,
    },
    /// The progress report's page couldn't be copied to the place `heelr report file` set.
    Publish {
        path: PathBuf,
        source: std::io::Error,
    },
    /// A command's text couldn't be written to its output, such as to a pager that has closed.
    Print { source: std::io::Error },
    /// A run name can't be a terminal label value and a file name.
    RunName { run: String },
    /// A live terminal in the space is already doing a run with this name.
    RunExists { run: String, address: String },
    /// `heelr run done` named a run that no live terminal, news, or progress in the space
    /// names.
    UnknownRun { run: String, space: String },
    /// `heelr run done` named a run whose folder has changes no commit holds.
    RunUncommitted { run: String, folder: PathBuf },
    /// `heelr run done --worktree` named a run that Heelr made no worktree for.
    RunNoWorktree { run: String },
    /// `heelr run done --worktree` named a run whose branch has `commits` that no remote
    /// holds.
    RunNotPushed {
        run: String,
        branch: String,
        commits: u32,
    },
    /// A drover's command named a space other than the one its drover is in.
    OtherSpace {
        command: &'static str,
        own: String,
        space: String,
    },
    /// `heelr run start --worktree` ran in a folder that no repository holds.
    WorktreeNoRepository { folder: PathBuf },
    /// The folder a run's worktree would go in is already there.
    WorktreeFolderTaken { run: String, folder: PathBuf },
    /// Git still lists a worktree at the folder a run's worktree would go in, though the
    /// folder is gone. `branch` is the run's branch when it's there too.
    WorktreeFolderListed {
        run: String,
        folder: PathBuf,
        branch: Option<String>,
    },
    /// The branch a run's worktree would be on is already there.
    WorktreeBranchTaken { run: String, branch: String },
    /// The template a run starts from isn't installed where the core reads templates.
    NoTemplate { template: String },
    /// A playbook's name can't be a file name.
    PlaybookName { name: String },
    /// The playbooks folder holds no playbook of this name. `names` are the ones it holds.
    NoPlaybook {
        name: String,
        folder: PathBuf,
        names: Vec<String>,
    },
    /// The reviewers folder holds no reviewer of this name, and Heelr builds none in.
    /// `names` are the ones a playbook can name.
    NoReviewer {
        name: String,
        folder: PathBuf,
        names: Vec<String>,
    },
    /// `--reviewer` named one that the space's reviews don't have. `names` are the ones
    /// they have.
    NotAReviewer { name: String, names: Vec<String> },
    /// A playbook names a reviewer by a word that can't be a file's name.
    ReviewerName { name: String },
    /// `heelr up --playbook` ran in a space whose drover is live in `address`, and a drover
    /// reads its playbook once, when it starts.
    PlaybookDrover { address: String },
    /// The brief a run starts with couldn't be read.
    Brief {
        path: PathBuf,
        source: std::io::Error,
    },
    /// `heelr run start --brief -` can't take the brief from standard input.
    BriefInput { why: &'static str },
    /// `heelr run status` ran in a terminal that isn't doing a run.
    NoRun,
    /// `heelr start` or `heelr session` ran in a terminal that Heelr didn't start.
    NoRole,
    /// No profile names the agent a terminal runs.
    UnknownAgent { name: String },
    /// `heelr start` couldn't start the terminal's agent.
    AgentNotStarted {
        program: &'static str,
        source: std::io::Error,
    },
    /// A field of an agent's profile couldn't give its arguments.
    ProfileArgument {
        agent: &'static str,
        field: &'static str,
        problem: crate::profile::Unfilled,
    },
    /// An agent's command ran in a terminal whose `heelr.role` isn't one of `needs`.
    /// `found` is the role it has, and `None` when it has none.
    WrongRole {
        command: &'static str,
        needs: &'static [Role],
        found: Option<Role>,
    },
    /// An agent's command ran in a terminal whose `heelr.role` is `found`, a role an older
    /// `heelr` gave its reviewers, so a watcher of that build started it.
    OlderRole {
        command: &'static str,
        needs: &'static [Role],
        found: Role,
    },
    /// The engineer's command ran in a terminal whose `heelr.role` is `found`, which is an
    /// agent's.
    EngineersCommand { command: &'static str, found: Role },
    /// A command for the engineer or an agent of the roles `needs` ran in a terminal whose
    /// `heelr.role` is `found`, which is another agent's.
    EngineerOrRole {
        command: &'static str,
        needs: &'static [Role],
        found: Role,
    },
    /// `git` couldn't start, usually because it isn't installed.
    GitNotStarted { source: std::io::Error },
    /// `git` ran and reported a failure.
    Git {
        args: Vec<String>,
        folder: PathBuf,
        stderr: String,
    },
    /// A review was asked for in a folder that no git repository holds.
    NotARepository { folder: PathBuf },
    /// A review was asked for in a folder that's in a git repository but outside any of its
    /// working trees, such as the top folder of a bare clone.
    NoWorkTree { folder: PathBuf },
    /// A review's base names no commit in the repository.
    NoCommit { revision: String, folder: PathBuf },
    /// A file a review was asked to include is one git would add nothing for.
    NotAddable { path: PathBuf, folder: PathBuf },
    /// The space already reviews another worktree whose folder has this name.
    ReviewElsewhere { worktree: String, root: PathBuf },
    /// A base was given for a review that already has a round, and so a base.
    ReviewHasBase { worktree: String },
    /// The worktree has no review round to show.
    NoReview { worktree: String },
    /// The worktree's review has rounds, and none with this number.
    NoRound { worktree: String, round: u32 },
    /// Another process opened this round of the worktree's review first.
    RoundOpened { worktree: String, round: u32 },
    /// A reviewer is already reading the worktree's review.
    ReviewerRunning { worktree: String, address: String },
    /// The reviewer already said it finished the round.
    RoundRead { worktree: String, round: u32 },
    /// A verifier is already judging the findings of the worktree's review.
    VerifierRunning { worktree: String, address: String },
    /// The round has no finding that still waits for a verifier.
    NothingToVerify { worktree: String, round: u32 },
    /// The worker of a run hasn't started its agent yet, so findings can't be handed back
    /// to it.
    WorkerStarting { run: String },
    /// The agent of a run's worker left its terminal for a shell, and Heelr saw it for
    /// the first time.
    WorkerLeft { run: String, address: String },
    /// No round of the review handed findings back to a worker.
    NoFixes {
        worktree: String,
        round: Option<u32>,
    },
    /// The agent of a run's worker left its terminal for a shell, and the engineer asked
    /// for the worker to take findings.
    WorkerShell { run: String, address: String },
    /// The finish list isn't as the engineer last read it.
    ListChanged,
    /// The engineer asked to send a round with no fixes, or to approve one with fixes to send.
    NotThatFinish {
        /// What the list's button says, when it has one.
        fits: Option<String>,
        outcome: String,
    },
    /// The engineer approved a round whose worker still has a change to make.
    StillOwed {
        /// What the worker has to do, as a sentence with no capital or full stop.
        owed: String,
    },
    /// The worker of a run is still starting, and the engineer submitted a round to it
    /// or asked it a question.
    SubmitEarly { run: String },
    /// The engineer asked a question about a worktree that no run was delivered in.
    AskNobody { worktree: String },
    /// A round was asked for of a pull request's checkout, which holds its base branch.
    PullRound { worktree: String },
    /// A pull request has no change that its base branch lacks.
    PullUnchanged { base: String },
    /// A pull request to remove was never opened on this machine.
    PullNotOpened { url: String },
    /// A folder to remove is reached by a link that leads out of Reavr's state folder.
    PullOutside { path: PathBuf },
    /// A worker asked for a question the review doesn't hold, or one with no file.
    NoQuestion { id: String, worktree: String },
    /// A worker asked for a submission the review doesn't hold, or one with no file.
    NoSubmission { id: String, worktree: String },
    /// A finding, a vote, or a reply came without something it needs.
    FindingIncomplete { what: &'static str },
    /// A finding names a place the round's snapshot doesn't hold.
    FindingPlace {
        file: String,
        line: u32,
        reason: String,
    },
    /// A note names a file the round holds as the base branch had it, which the run didn't
    /// change and can't settle.
    NoteFromBase { file: String, branch: String },
    /// A finding was said to differ from one it wasn't matched to.
    NotMatched { id: String, matched: Vec<String> },
    /// A vote says a finding is the same defect as one that isn't before it on its line.
    NotOnLine { id: String, other: String },
    /// A comment has no body.
    CommentEmpty,
    /// A change names a comment that already went to the worker.
    CommentSent { id: String },
    /// A removal names a comment the worker has answered.
    CommentAnswered { id: String },
    /// A comment names a file that neither the round nor its base holds.
    CommentFile { file: String, round: u32 },
    /// A vote or a reply names a finding the review doesn't hold.
    NoFinding { id: String, worktree: String },
    /// A reply names a comment the review doesn't hold.
    NoComment { id: String, worktree: String },
    /// A decision or a question names a comment that waits to be sent.
    CommentWaits { id: String },
    /// The engineer took back a decision the thread doesn't have, or that went.
    NotDecided { id: String },
    /// The drover ran `heelr review decide` with an option that's the engineer's, or without
    /// the engineer's words.
    RelayOptions,
    /// The drover ran `heelr review decide` in the folder of a pull request's review.
    RelayPull,
    /// The engineer ran `heelr review decide --passed-on`, which is the drover's.
    PassedOn,
    /// A repository's `.heelr.json` couldn't be read, or doesn't hold checks.
    Checks { path: PathBuf, reason: String },
    /// The engineer's `settings.json` couldn't be read, or a file gives a setting a value
    /// it doesn't take.
    Settings { path: PathBuf, reason: String },
    /// The folder a command runs in couldn't be found, usually because it was removed.
    NoFolder { source: std::io::Error },
    /// `heelr up --folder` named a folder that isn't there, so no drover starts in another.
    NoStartFolder { folder: PathBuf },
    /// A check that `.heelr.json` declares ran and failed. A signal ended it when it has no code.
    CheckFailed {
        command: String,
        folder: PathBuf,
        code: Option<i32>,
    },
    /// A check that `.heelr.json` declares couldn't start, usually because its program isn't installed.
    CheckNotStarted {
        command: String,
        folder: PathBuf,
        source: std::io::Error,
    },
    /// The space already has a live watcher.
    WatcherExists { space: String, address: String },
    /// This `heelr` has no stamp, and the space's last watcher ran the installed one, `last`.
    Unstamped { last: Stamp },
    /// The progress report's page has a name the watcher can't type into the drover's
    /// terminal.
    PagePath { path: PathBuf },
    /// The space runs a demo, so nothing but the demo starts terminals in it.
    DemoRunning { what: &'static str, line: String },
    /// A demo already runs on this machine, in `space`.
    DemoExists { space: String },
    /// A demo can't take `option`: an option of `heelr demo`, or the name of a setting that
    /// `heelr settings set` or `unset` was given for the demo's space.
    DemoOption {
        option: &'static str,
        reason: String,
    },
    /// This machine runs no demo.
    NoDemo,
    /// No demo that ended here is kept with a reflection, or not the one that was named.
    NoKeptDemo,
    /// The demo's drover in `address` ended before it took its task.
    DemoDroverEnded { address: String },
    /// A demo needs a space with no live drover, watcher, or worker, and `address` is one.
    SpaceBusy {
        space: String,
        role: String,
        address: String,
    },
    /// `hc events` stopped, so the watcher has nothing left to follow.
    EventsEnded { space: String },
    /// The space has no terminal left, so its watcher ended.
    SpaceClosed { space: String },
    /// `heelr down` found no live terminal in the space, and no state of it.
    UnknownSpace { space: String },
    /// The engineer paused `space` with `heelr pause` at `since`, in milliseconds since the
    /// Unix epoch, so `what` waits for `heelr resume`.
    Paused {
        what: &'static str,
        space: String,
        since: u64,
    },
    /// `heelr learn` found no state of the space it was given or runs in.
    NoSpaceState { space: String },
    /// A command needs the drover route, and the space has none.
    NoRoute { space: String },
    /// The space's `route.md` isn't a route, from `line` on. Nothing writes over it.
    RouteUnreadable {
        path: PathBuf,
        line: usize,
        why: String,
    },
    /// A command named a step the route doesn't hold.
    NoRouteStep { step: String },
    /// `heelr route done` or `remove` named a step whose run isn't done.
    RouteRun { step: String, run: String },
    /// A `heelr route` command asked for what the route can't hold.
    RouteRefused { why: String },
    /// `heelr learn` was given what learning `id` already records, from the same role, run,
    /// review, round, and reviewer, and no reflection has read `id`. `by` names whose it
    /// was: a run, a reviewer or a verifier with its review and round, a role, or the
    /// engineer.
    DuplicateLearning {
        space: String,
        id: String,
        by: String,
    },
    /// `heelr reflect show` was given the number of a reflection no reflector reads.
    NoReflection { space: String, n: u32 },
    /// A reflector's terminal names no reflection the space holds.
    NoReflectionLabel,
    /// A reflector of the space hasn't finished the reflection it reads.
    ReflectorRunning { n: u32, address: String },
    /// The reflection was written, and the reflector couldn't start.
    ReflectorNotStarted {
        n: u32,
        path: PathBuf,
        source: anyhow::Error,
    },
    /// The reflector already said it's done with the reflection.
    ReflectionDone { n: u32 },
    /// A suggestion cites no learning and no line of the digest.
    NothingCited,
    /// A suggestion cites ids its reflection doesn't hold.
    NotCitable {
        n: u32,
        ids: Vec<String>,
        learnings: Vec<String>,
        digest: usize,
    },
    /// `heelr down` recorded that the engineer ended the space's watcher, and then failed.
    DownHeld {
        space: String,
        source: anyhow::Error,
    },
    /// `heelr run done` couldn't end the run's worker, whose `heelr.done` label `hc` had
    /// refused too: `unlabelled` says why.
    NotEndedNorLabelled {
        source: anyhow::Error,
        unlabelled: String,
    },
    /// A URL isn't one an artifact has.
    ArtifactUrl { url: String },
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.message(f)?;
        // `{:#}` adds each cause, as `anyhow` does for its own `{:#}`.
        if f.alternate() {
            let mut cause = std::error::Error::source(self);
            while let Some(error) = cause {
                write!(f, ": {error}")?;
                cause = error.source();
            }
        }
        Ok(())
    }
}

impl Error {
    /// This error with `advice`, the step to take, as the context a report prints before it.
    #[must_use]
    pub fn advise<C>(self, advice: C) -> anyhow::Error
    where
        C: fmt::Display + Send + Sync + 'static,
    {
        anyhow::Error::new(self).context(advice)
    }

    /// Writes what failed, without the cause that [`std::error::Error::source`] returns.
    fn message(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::HcNotStarted { program, .. } => write!(f, "couldn't start `{program}`"),
            Self::HcFailed { args, stderr } => {
                write!(f, "`hc {}` failed: {}", args.join(" "), stderr.trim())
            }
            Self::HcOutput { args, .. } => {
                write!(f, "couldn't read the output of `hc {}`", args.join(" "))
            }
            Self::HcVersion { output } => {
                write!(f, "`hc --version` printed `{}`", output.trim())
            }
            Self::SpaceName { space } => write!(
                f,
                "`{space}` isn't a space id, which takes only letters, digits, `-`, and `_`"
            ),
            Self::StatePath { path, why } => {
                write!(f, "won't read {}: {why}", path.display())
            }
            Self::NoConfigFolder => write!(f, "no config folder"),
            Self::NoStateFolder => write!(f, "no state folder"),
            Self::NoAppHome => write!(f, "no Herdr app home"),
            Self::LayoutName { name } => write!(f, "{name:?} can't name a layout"),
            Self::Layout { path, reason } => {
                write!(f, "nothing changed in {}: {reason}", path.display())
            }
            Self::State { path, .. } => {
                write!(f, "couldn't use the state file {}", path.display())
            }
            Self::Usage { path, .. } => {
                write!(f, "couldn't read the agent's record {}", path.display())
            }
            Self::Publish { path, .. } => {
                write!(f, "couldn't copy the progress report to {}", path.display())
            }
            Self::Print { .. } => write!(f, "couldn't print the output"),
            Self::RunName { run } => write!(
                f,
                "`{run}` isn't a run name, which takes 1 to 32 lowercase letters, digits, `-`, and `_`"
            ),
            Self::RunExists { run, address } => {
                write!(f, "the run `{run}` is already live in terminal {address}")
            }
            Self::UnknownRun { run, space } => write!(
                f,
                "space {space} has no run `{run}`: no live terminal, news, or progress names it"
            ),
            Self::OtherSpace {
                command,
                own,
                space,
            } => write!(
                f,
                "`{command}` acts only on the space its drover is in, which is {own}, not {space}"
            ),
            Self::RunUncommitted { run, folder } => write!(
                f,
                "the run `{run}` has changes in {} that no commit holds",
                folder.display()
            ),
            Self::RunNoWorktree { run } => {
                write!(f, "the run `{run}` wasn't started with `--worktree`")
            }
            Self::RunNotPushed {
                run,
                branch,
                commits,
            } => write!(
                f,
                "the run `{run}` has {commits} {} on its branch {branch} that no remote holds",
                if *commits == 1 { "commit" } else { "commits" }
            ),
            Self::WorktreeNoRepository { folder } => write!(
                f,
                "`--worktree` found no git repository that holds {}",
                folder.display()
            ),
            Self::WorktreeFolderTaken { run, folder } => write!(
                f,
                "can't make a worktree for the run `{run}`: {} is already there",
                folder.display()
            ),
            Self::WorktreeFolderListed {
                run,
                folder,
                branch,
            } => {
                write!(
                    f,
                    "can't make a worktree for the run `{run}`: {} is gone, and git still lists a worktree there",
                    folder.display()
                )?;
                match branch {
                    Some(branch) => write!(f, ", and the branch `{branch}` is there too"),
                    None => Ok(()),
                }
            }
            Self::WorktreeBranchTaken { run, branch } => write!(
                f,
                "can't make a worktree for the run `{run}`: the branch `{branch}` is already there"
            ),
            Self::PlaybookName { name } => write!(
                f,
                "`{name}` can't name a playbook, which takes 1 to 64 lowercase letters, digits, `-`, and `_`"
            ),
            Self::NoPlaybook {
                name,
                folder,
                names,
            } => {
                write!(f, "no playbook `{name}` in {}: ", folder.display())?;
                if names.is_empty() {
                    f.write_str("it's empty")
                } else {
                    write!(f, "it has `{}`", names.join("`, `"))
                }
            }
            Self::NoReviewer {
                name,
                folder,
                names,
            } => write!(
                f,
                "no reviewer `{name}` in {}: a playbook can name `{}`",
                folder.display(),
                names.join("`, `")
            ),
            Self::NotAReviewer { name, names } => write!(
                f,
                "`{name}` isn't a reviewer of this space's reviews: they have `{}`",
                names.join("`, `")
            ),
            Self::ReviewerName { name } => write!(
                f,
                "`{name}` can't name a reviewer, which takes 1 to 64 lowercase letters, digits, `-`, and `_`, other than `verifier` and `fixes`"
            ),
            Self::PlaybookDrover { address } => write!(
                f,
                "the space's drover is live in terminal {address}, and reads its playbook only when it starts"
            ),
            Self::NoTemplate { template } => write!(
                f,
                "the `hc` template `{template}` isn't installed: run `just install-templates`"
            ),
            Self::Brief { path, .. } => {
                write!(f, "couldn't read the brief {}", path.display())
            }
            Self::BriefInput { why } => {
                write!(f, "can't take the brief from standard input: {why}")
            }
            Self::GitNotStarted { .. } => write!(f, "couldn't start `git`"),
            Self::Git {
                args,
                folder,
                stderr,
            } => write!(
                f,
                "`git {}` failed in {}: {stderr}",
                args.join(" "),
                folder.display()
            ),
            Self::NotARepository { folder } => write!(
                f,
                "{} isn't in a git repository, so there's nothing to review",
                folder.display()
            ),
            Self::NoWorkTree { folder } => write!(
                f,
                "{} is outside every working tree of its git repository, so there's nothing to review",
                folder.display()
            ),
            Self::NoCommit { revision, folder } => {
                write!(f, "`{revision}` names no commit in {}", folder.display())
            }
            Self::NotAddable { path, folder } => write!(
                f,
                "there's no file to include at `{}` in {}: it isn't there, it's a folder, or `.gitignore` leaves it out",
                path.display(),
                folder.display()
            ),
            Self::ReviewElsewhere { worktree, root } => write!(
                f,
                "this space already reviews another worktree named {worktree}, at {}",
                root.display()
            ),
            Self::ReviewHasBase { worktree } => {
                write!(f, "the review of {worktree} already has a base")
            }
            Self::NoReview { worktree } => write!(f, "{worktree} has no review round yet"),
            Self::NoRound { worktree, round } => {
                write!(f, "the review of {worktree} has no round {round}")
            }
            Self::RoundOpened { worktree, round } => write!(
                f,
                "the watcher or another `heelr review start` opened round {round} of the review of {worktree} first"
            ),
            Self::ReviewerRunning { worktree, address } => write!(
                f,
                "a reviewer is already reading the review of {worktree}, in terminal {address}"
            ),
            Self::RoundRead { worktree, round } => write!(
                f,
                "the reviewer already finished round {round} of the review of {worktree}"
            ),
            Self::VerifierRunning { worktree, address } => write!(
                f,
                "a verifier is already judging the findings of the review of {worktree}, in terminal {address}"
            ),
            Self::NothingToVerify { worktree, round } => write!(
                f,
                "round {round} of the review of {worktree} has no finding that waits for a verifier"
            ),
            Self::WorkerStarting { run } => write!(
                f,
                "the worker of run `{run}` is still starting, so its findings wait"
            ),
            Self::WorkerLeft { run, address } | Self::WorkerShell { run, address } => write!(
                f,
                "the agent of run `{run}` left terminal {address} for a shell"
            ),
            Self::ListChanged => write!(
                f,
                "the review changed since you read its finish list, so nothing was sent"
            ),
            Self::NotThatFinish {
                fits: Some(fits), ..
            } => {
                write!(
                    f,
                    "nothing was sent, because what fits this review is `{fits}`"
                )
            }
            Self::NotThatFinish {
                fits: None,
                outcome,
            } => {
                write!(f, "nothing was sent: {outcome}")
            }
            Self::StillOwed { owed } => write!(f, "nothing was approved, because {owed}"),
            Self::SubmitEarly { run } => write!(
                f,
                "the worker of run `{run}` is still starting, so nothing was sent"
            ),
            Self::PullRound { worktree } => write!(
                f,
                "{worktree} is a pull request's checkout, which holds its base branch and not its change"
            ),
            Self::PullUnchanged { base } => {
                write!(f, "the pull request changes nothing that isn't in `{base}`")
            }
            Self::PullNotOpened { url } => write!(f, "{url} isn't open on this machine"),
            Self::PullOutside { path } => write!(
                f,
                "a link leads {} out of Reavr's state folder, so nothing was removed",
                path.display()
            ),
            Self::AskNobody { worktree } => write!(
                f,
                "no run was delivered in {worktree}, so there's nobody to ask"
            ),
            Self::NoQuestion { id, worktree } => {
                write!(f, "the review of {worktree} holds no question {id}")
            }
            Self::NoSubmission { id, worktree } => write!(
                f,
                "the review of {worktree} holds nothing to read for submission {id}"
            ),
            Self::NoFixes {
                worktree,
                round: Some(round),
            } => write!(
                f,
                "round {round} of the review of {worktree} handed no findings back to fix"
            ),
            Self::NoFixes {
                worktree,
                round: None,
            } => write!(
                f,
                "no round of the review of {worktree} handed findings back to fix"
            ),
            Self::FindingIncomplete { what } => write!(f, "no {what} given"),
            Self::FindingPlace { file, line, reason } => {
                write!(f, "{file}:{line} isn't a place in the round: {reason}")
            }
            Self::NoteFromBase { file, branch } => write!(
                f,
                "the run didn't change {file}, which is as `{branch}` had it when the branch last merged it"
            ),
            Self::NotMatched { id, matched } if matched.is_empty() => write!(
                f,
                "this finding matched no earlier one, so it wasn't matched to {id}"
            ),
            Self::NotMatched { id, matched } => write!(
                f,
                "this finding wasn't matched to {id}: it matched {}",
                matched.join(", ")
            ),
            Self::NotOnLine { id, other } => write!(
                f,
                "{other} isn't a finding recorded before {id} on the line {id} starts on"
            ),
            Self::CommentEmpty => write!(f, "the comment has no body"),
            Self::CommentSent { id } => write!(
                f,
                "{id} already went to the worker, so it can't be changed or removed"
            ),
            Self::CommentAnswered { id } => {
                write!(f, "the worker has answered {id}, so it can't be removed")
            }
            Self::CommentFile { file, round } => {
                write!(f, "{file} isn't a file of round {round} or of its base")
            }
            Self::NoFinding { id, worktree } => {
                write!(f, "the review of {worktree} has no finding {id}")
            }
            Self::NoComment { id, worktree } => {
                write!(f, "the review of {worktree} has no comment {id}")
            }
            Self::CommentWaits { id } => {
                write!(f, "{id} is your own comment, and it hasn't been sent yet")
            }
            Self::NotDecided { id } => write!(f, "{id} has no decision that waits to be sent"),
            Self::RelayOptions => write!(
                f,
                "in the drover's terminal, `heelr review decide` takes `--fix` or `--leave`, the engineer's own words in `--note`, and `--passed-on`, and nothing else"
            ),
            Self::RelayPull => write!(
                f,
                "a pull request's review is in no space, so only the engineer decides in it, and nothing was recorded"
            ),
            Self::PassedOn => write!(
                f,
                "`--passed-on` is only for the drover's terminal: finishing the review sends what you decide"
            ),
            Self::NoRun => write!(f, "this terminal isn't doing a run"),
            Self::NoRole => write!(f, "this terminal has no `heelr.role` label"),
            Self::UnknownAgent { name } => write!(f, "no profile for the agent `{name}`"),
            Self::AgentNotStarted { program, .. } => write!(f, "couldn't start `{program}`"),
            Self::ProfileArgument {
                agent,
                field,
                problem,
            } => write!(
                f,
                "the `{field}` of the `{agent}` profile gives no arguments: {problem}"
            ),
            Self::EngineersCommand { command, found } => write!(
                f,
                "`{command}` is the engineer's: it runs only in a terminal with no `heelr.role`, and this terminal's is `{}`",
                found.as_str()
            ),
            Self::EngineerOrRole {
                command,
                needs,
                found,
            } => write!(
                f,
                "`{command}` runs only in the engineer's terminal, which has no `heelr.role`, or in one whose `heelr.role` is {}, and this terminal's is `{}`",
                roles_named(needs),
                found.as_str()
            ),
            Self::OlderRole {
                command,
                needs,
                found,
            } => write!(
                f,
                "`{command}` runs only in a terminal whose `heelr.role` is {}, and this terminal's is `{}`, from a watcher that runs an older heelr: ask the engineer to restart the watcher with `heelr down`, then `heelr up`, and record your findings again when it asks",
                roles_named(needs),
                found.as_str()
            ),
            Self::WrongRole {
                command,
                needs,
                found,
            } => {
                let needs = roles_named(needs);
                write!(
                    f,
                    "`{command}` runs only in a terminal whose `heelr.role` is {needs}, "
                )?;
                match found {
                    Some(role) => write!(f, "and this terminal's is `{}`", role.as_str()),
                    None => write!(f, "and this terminal has none"),
                }
            }
            Self::Checks { path, reason } => {
                write!(
                    f,
                    "couldn't read the checks in {}: {reason}",
                    path.display()
                )
            }
            Self::Settings { path, reason } => {
                write!(
                    f,
                    "couldn't read the settings in {}: {reason}",
                    path.display()
                )
            }
            Self::NoFolder { .. } => write!(
                f,
                "couldn't find the folder this runs in, which might have been removed"
            ),
            Self::NoStartFolder { folder } => write!(
                f,
                "can't start a drover in {}: it isn't a folder, and might have been removed",
                folder.display()
            ),
            Self::CheckFailed {
                command,
                folder,
                code,
            } => {
                write!(f, "the run isn't ready: the check `{command}` ")?;
                match code {
                    Some(code) => write!(f, "failed with exit code {code}")?,
                    None => write!(f, "was stopped by a signal")?,
                }
                write!(f, " in {}", folder.display())
            }
            Self::CheckNotStarted {
                command, folder, ..
            } => write!(
                f,
                "the run isn't ready: couldn't start the check `{command}` in {}",
                folder.display()
            ),
            Self::WatcherExists { space, address } => write!(
                f,
                "space {space} already has a watcher, in terminal {address}"
            ),
            Self::Unstamped { last } => write!(
                f,
                "the last one ran an installed heelr ({last}), and this heelr isn't an installed build. Run `heelr status` with the installed heelr to start it"
            ),
            Self::PagePath { path } => write!(
                f,
                "can't ask the drover to publish {}: its name holds a quote or a control character",
                path.display()
            ),
            Self::DemoRunning { what, line } => write!(f, "can't {what}: {line}"),
            Self::DemoExists { space } => write!(f, "a demo already runs in space {space}"),
            Self::DemoOption { option, reason } => {
                write!(f, "this demo can't take `{option}`: {reason}")
            }
            Self::NoDemo => write!(f, "no demo runs on this machine"),
            Self::NoKeptDemo => write!(
                f,
                "no such demo is kept here: `heelr demo end` keeps one that learned something"
            ),
            Self::SpaceBusy {
                space,
                role,
                address,
            } => write!(
                f,
                "space {space} has a live {role}, in terminal {address}, and a demo hides a space's own state"
            ),
            Self::DemoDroverEnded { address } => write!(
                f,
                "the demo's drover in terminal {address} ended before it took its task, so the demo was removed"
            ),
            Self::Paused { what, space, since } => write!(
                f,
                "can't {what}: space {space} has been paused since {}",
                crate::report::utc(*since)
            ),
            Self::UnknownSpace { space } => write!(
                f,
                "space {space} has no live terminal and no state, so there's nothing to end"
            ),
            Self::NoSpaceState { space } => write!(
                f,
                "space {space} has no Heelr state: check the id, or start the space's drover with `heelr up`"
            ),
            Self::NoRoute { space } => write!(f, "space {space} has no drover route"),
            Self::RouteUnreadable { path, line, why } => write!(
                f,
                "couldn't read the drover route, and left it as it was: line {line} of {}: {why}",
                path.display()
            ),
            Self::NoRouteStep { step } => write!(f, "the drover route has no step `{step}`"),
            Self::RouteRun { step, run } => {
                write!(f, "step `{step}` has the run `{run}`, which isn't done")
            }
            Self::RouteRefused { why } => write!(f, "the drover route didn't change: {why}"),
            Self::DuplicateLearning { space, id, by } => write!(
                f,
                "learning {id} in space {space} already records this for {by}, with the same `--helped`, so it isn't recorded again"
            ),
            Self::NoReflection { space, n } => {
                write!(f, "no reflector reads a reflection {n} of space {space}")
            }
            Self::NoReflectionLabel => write!(
                f,
                "this terminal's `heelr.reflection` names no reflection of its space"
            ),
            Self::ReflectorRunning { n, address } => write!(
                f,
                "a reflector still reads reflection {n}, in terminal {address}"
            ),
            Self::ReflectorNotStarted { n, path, .. } => write!(
                f,
                "wrote reflection {n} to {}, and couldn't start a reflector on it, so its learnings stay unread",
                path.display()
            ),
            Self::ReflectionDone { n } => {
                write!(
                    f,
                    "`heelr reflect done` has already recorded reflection {n}"
                )
            }
            Self::NothingCited => write!(f, "the suggestion cites nothing"),
            Self::NotCitable {
                n,
                ids,
                learnings,
                digest,
            } => {
                let held = match (learnings.is_empty(), digest) {
                    (true, 0) => "nothing to cite".to_string(),
                    (true, _) => format!("no learning, and the digest's lines D1 to D{digest}"),
                    (false, 0) => {
                        format!("the learnings {}, and no digest line", learnings.join(", "))
                    }
                    (false, _) => format!(
                        "the learnings {}, and the digest's lines D1 to D{digest}",
                        learnings.join(", ")
                    ),
                };
                write!(
                    f,
                    "reflection {n} doesn't hold {}: it holds {held}",
                    ids.join(", ")
                )
            }
            Self::NotEndedNorLabelled { unlabelled, .. } => {
                write!(f, "couldn't end the run's worker, and {unlabelled}")
            }
            Self::DownHeld { space, .. } => write!(
                f,
                "couldn't end the terminals of space {space}, whose watcher stays held until `heelr up`"
            ),
            Self::SpaceClosed { space } => write!(
                f,
                "space {space} has closed: no terminal carries its label, so its watcher ended"
            ),
            Self::EventsEnded { space } => {
                write!(f, "`hc events` stopped, so nothing watches space {space}")
            }
            Self::ArtifactUrl { url } => write!(f, "`{url}` isn't an artifact's URL"),
            Self::NoSpace => write!(
                f,
                "no space given: pass --space, or run this in a terminal that belongs to a space"
            ),
        }
    }
}

/// The steps that several kinds of [`Error`] advise, as the context they're returned with.
pub(crate) mod advice {
    /// For [`super::Error::CommentEmpty`].
    pub(crate) const COMMENT_EMPTY: &str = "say what you want changed, or what you want to know";
    /// For [`super::Error::NoRound`].
    pub(crate) const NO_ROUND: &str = "`heelr review show` gives the latest round";
    /// For [`super::Error::NoReview`].
    pub(crate) const NO_REVIEW: &str = "start a review with `heelr review start`";
    /// For [`super::Error::NoComment`].
    pub(crate) const NO_COMMENT: &str =
        "`heelr review read --submission <id>` prints the comments you were sent";
    /// For [`super::Error::ListChanged`] and [`super::Error::NotThatFinish`].
    pub(crate) const FINISH_LIST: &str = "read what goes with `heelr review finish`";
    /// For [`super::Error::StillOwed`].
    pub(crate) const ANYWAY: &str = "approve it all the same with `heelr review approve --anyway`";
    /// For [`super::Error::CommentWaits`].
    pub(crate) const COMMENT_WAITS: &str =
        "change it with `heelr review comment --edit`, or remove it with `--remove`";
    /// For [`super::Error::NotDecided`].
    pub(crate) const NOT_DECIDED: &str = "decide the thread again to change one that was sent";
    /// For [`super::Error::NoFinding`].
    pub(crate) const NO_FINDING: &str = "`heelr review show` lists the findings";
    /// For [`super::Error::NotMatched`].
    pub(crate) const NOT_SAME: &str = "name only a finding it matched, or leave `--not-same` out";
    /// For [`super::Error::NotOnLine`].
    pub(crate) const SAME_AS: &str =
        "name one your brief lists as earlier on its line, or leave `--same-as` out";
    /// For [`super::Error::FindingPlace`].
    pub(crate) const PLACE: &str =
        "give the path from the top of the worktree, and a line of the file as the round froze it";
    /// For an error about a finding, a comment, or a round that `heelr review show` lists.
    pub(crate) const REVIEW_SHOW: &str = "`heelr review show` lists each finding with its verdict";
}

/// The [`Error`] that `result` failed with, wherever it sits in the chain of context.
/// `None` when `result` is `Ok`, or failed with another type of error.
pub(crate) fn error_of<T>(result: &anyhow::Result<T>) -> Option<&Error> {
    result.as_ref().err()?.downcast_ref::<Error>()
}

/// `roles` as a sentence names them: each in backticks, joined with commas and a last `or`.
fn roles_named(roles: &[Role]) -> String {
    let named: Vec<String> = roles
        .iter()
        .map(|role| format!("`{}`", role.as_str()))
        .collect();
    match named.as_slice() {
        [] => String::new(),
        [one] => one.clone(),
        [first, last] => format!("{first} or {last}"),
        [rest @ .., last] => format!("{}, or {last}", rest.join(", ")),
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::HcNotStarted { source, .. } => Some(source),
            Self::HcOutput { source, .. } => Some(source),
            Self::State { source, .. }
            | Self::Publish { source, .. }
            | Self::Usage { source, .. }
            | Self::Brief { source, .. }
            | Self::Print { source }
            | Self::NoFolder { source }
            | Self::GitNotStarted { source }
            | Self::AgentNotStarted { source, .. }
            | Self::CheckNotStarted { source, .. } => Some(source),
            Self::DownHeld { source, .. }
            | Self::ReflectorNotStarted { source, .. }
            | Self::NotEndedNorLabelled { source, .. } => Some(source.as_ref()),
            Self::HcFailed { .. }
            | Self::NoStartFolder { .. }
            | Self::UnknownSpace { .. }
            | Self::Paused { .. }
            | Self::NoSpaceState { .. }
            | Self::NoRoute { .. }
            | Self::RouteUnreadable { .. }
            | Self::NoRouteStep { .. }
            | Self::RouteRun { .. }
            | Self::RouteRefused { .. }
            | Self::DuplicateLearning { .. }
            | Self::NoReflection { .. }
            | Self::NoReflectionLabel
            | Self::ReflectorRunning { .. }
            | Self::ReflectionDone { .. }
            | Self::NothingCited
            | Self::NotCitable { .. }
            | Self::HcVersion { .. }
            | Self::NoSpace
            | Self::SpaceClosed { .. }
            | Self::SpaceName { .. }
            | Self::StatePath { .. }
            | Self::NoStateFolder
            | Self::NoConfigFolder
            | Self::NoAppHome
            | Self::LayoutName { .. }
            | Self::Layout { .. }
            | Self::RunName { .. }
            | Self::BriefInput { .. }
            | Self::RunExists { .. }
            | Self::UnknownRun { .. }
            | Self::RunUncommitted { .. }
            | Self::RunNoWorktree { .. }
            | Self::RunNotPushed { .. }
            | Self::OtherSpace { .. }
            | Self::WorktreeNoRepository { .. }
            | Self::WorktreeFolderTaken { .. }
            | Self::WorktreeFolderListed { .. }
            | Self::WorktreeBranchTaken { .. }
            | Self::NoTemplate { .. }
            | Self::PlaybookName { .. }
            | Self::NoPlaybook { .. }
            | Self::PlaybookDrover { .. }
            | Self::NoReviewer { .. }
            | Self::ReviewerName { .. }
            | Self::NotAReviewer { .. }
            | Self::NoRun
            | Self::NoRole
            | Self::UnknownAgent { .. }
            | Self::ProfileArgument { .. }
            | Self::WrongRole { .. }
            | Self::OlderRole { .. }
            | Self::EngineersCommand { .. }
            | Self::EngineerOrRole { .. }
            | Self::Git { .. }
            | Self::NotARepository { .. }
            | Self::NoWorkTree { .. }
            | Self::NoCommit { .. }
            | Self::NotAddable { .. }
            | Self::ReviewElsewhere { .. }
            | Self::ReviewHasBase { .. }
            | Self::NoReview { .. }
            | Self::NoRound { .. }
            | Self::RoundOpened { .. }
            | Self::ReviewerRunning { .. }
            | Self::RoundRead { .. }
            | Self::VerifierRunning { .. }
            | Self::NothingToVerify { .. }
            | Self::WorkerStarting { .. }
            | Self::WorkerLeft { .. }
            | Self::NoFixes { .. }
            | Self::WorkerShell { .. }
            | Self::ListChanged
            | Self::NotThatFinish { .. }
            | Self::StillOwed { .. }
            | Self::SubmitEarly { .. }
            | Self::AskNobody { .. }
            | Self::PullRound { .. }
            | Self::PullUnchanged { .. }
            | Self::PullNotOpened { .. }
            | Self::PullOutside { .. }
            | Self::NoQuestion { .. }
            | Self::NoSubmission { .. }
            | Self::FindingIncomplete { .. }
            | Self::FindingPlace { .. }
            | Self::NoteFromBase { .. }
            | Self::NotMatched { .. }
            | Self::NotOnLine { .. }
            | Self::CommentEmpty
            | Self::CommentSent { .. }
            | Self::CommentAnswered { .. }
            | Self::CommentFile { .. }
            | Self::NoFinding { .. }
            | Self::NoComment { .. }
            | Self::CommentWaits { .. }
            | Self::NotDecided { .. }
            | Self::RelayOptions
            | Self::RelayPull
            | Self::PassedOn
            | Self::Checks { .. }
            | Self::Settings { .. }
            | Self::CheckFailed { .. }
            | Self::WatcherExists { .. }
            | Self::Unstamped { .. }
            | Self::PagePath { .. }
            | Self::DemoRunning { .. }
            | Self::DemoExists { .. }
            | Self::DemoOption { .. }
            | Self::NoDemo
            | Self::NoKeptDemo
            | Self::SpaceBusy { .. }
            | Self::DemoDroverEnded { .. }
            | Self::EventsEnded { .. }
            | Self::ArtifactUrl { .. } => None,
        }
    }
}
