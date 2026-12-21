//! The failures a `heelr` command can report.

use std::fmt;
use std::path::PathBuf;

use crate::hc::Role;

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
    /// `heelr run status` ran in a terminal that isn't doing a run.
    NoRun,
    /// `heelr session` ran in a terminal that Heelr didn't start.
    NoRole,
    /// No profile names the agent a terminal runs.
    UnknownAgent { name: String },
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
    /// The review didn't stop with findings kept for the engineer, so no round can be
    /// granted.
    NoMore { worktree: String },
    /// The agent of a run's worker left its terminal for a shell, and the engineer asked
    /// for the worker to take findings.
    WorkerShell {
        run: String,
        address: String,
        /// The command to run again, such as `heelr review more`.
        command: &'static str,
    },
    /// The engineer asked for changes, or commented, with no comment pending and nothing said.
    SubmitEmpty,
    /// The engineer approved a round they had already approved, and said nothing new.
    SubmitRepeats {
        round: u32,
        /// The submission that approved the round, such as `S1`.
        submission: String,
    },
    /// The worker of a run is still starting, and the engineer submitted a round to it
    /// or asked it a question.
    SubmitEarly {
        run: String,
        /// The command to run again, such as `heelr review submit`.
        command: &'static str,
    },
    /// The engineer asked a question about a worktree that no run was delivered in.
    AskNobody {
        worktree: String,
        /// The command that keeps it pending for a submission instead, as the message
        /// names it.
        instead: &'static str,
    },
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
    /// A mark names a comment the worker hasn't answered.
    NoAnswer {
        id: String,
        /// What the engineer can't do yet, such as `mark`.
        nothing: &'static str,
    },
    /// A removal names a comment with no pending follow-up.
    NoFollowUpPending { id: String },
    /// A worker asked for a follow-up the engineer never sent at once.
    NoFollowUpSent { id: String, worktree: String },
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
    /// The progress report's page has a name the watcher can't type into the drover's
    /// terminal.
    PagePath { path: PathBuf },
    /// The space runs a demo, so nothing but the demo starts terminals in it.
    DemoRunning { what: &'static str, line: String },
    /// A demo already runs on this machine, in `space`.
    DemoExists { space: String },
    /// This machine runs no demo.
    NoDemo,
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
        match self {
            Self::HcNotStarted { program, source } => {
                write!(f, "couldn't start `{program}`: {source}")
            }
            Self::HcFailed { args, stderr } => {
                write!(f, "`hc {}` failed: {}", args.join(" "), stderr.trim())
            }
            Self::HcOutput { args, source } => {
                write!(
                    f,
                    "couldn't read the output of `hc {}`: {source}",
                    args.join(" ")
                )
            }
            Self::HcVersion { output } => {
                write!(f, "`hc --version` printed `{}`", output.trim())
            }
            Self::SpaceName { space } => write!(
                f,
                "`{space}` isn't a space id: use letters, digits, `-`, and `_`"
            ),
            Self::StatePath { path, why } => write!(
                f,
                "won't read {}: {why}. Name a file in the space's state folder, relative to it, as `heelr state --files` lists it",
                path.display()
            ),
            Self::NoConfigFolder => write!(
                f,
                "no config folder: set HEELR_CONFIG, or HOME (APPDATA on Windows)"
            ),
            Self::NoStateFolder => write!(
                f,
                "no state folder: set HEELR_STATE, or HOME (LOCALAPPDATA on Windows)"
            ),
            Self::NoAppHome => write!(
                f,
                "no Herdr app home: pass --app-home, or set HERDR_APP_HOME, or HOME (USERPROFILE on Windows)"
            ),
            Self::LayoutName { name } => write!(
                f,
                "{name:?} can't name a layout: a layout is a file in the app home's layouts folder, named without its .json"
            ),
            Self::Layout { path, reason } => {
                write!(f, "nothing changed in {}: {reason}", path.display())
            }
            Self::State { path, source } => {
                write!(
                    f,
                    "couldn't use the state file {}: {source}",
                    path.display()
                )
            }
            Self::Usage { path, source } => {
                write!(
                    f,
                    "couldn't read the agent's record {}: {source}",
                    path.display()
                )
            }
            Self::Publish { path, source } => {
                write!(
                    f,
                    "couldn't copy the progress report to {}: {source}",
                    path.display()
                )
            }
            Self::Print { source } => write!(f, "couldn't print the output: {source}"),
            Self::RunName { run } => write!(
                f,
                "`{run}` isn't a run name: use 1 to 32 lowercase letters, digits, `-`, and `_`"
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
                "the run `{run}` has changes in {} that no commit holds, so it isn't done: ask the engineer what becomes of them",
                folder.display()
            ),
            Self::RunNoWorktree { run } => write!(
                f,
                "the run `{run}` wasn't started with `--worktree`, so Heelr has no worktree of its to remove: run `heelr run done {run}` without `--worktree`"
            ),
            Self::RunNotPushed {
                run,
                branch,
                commits,
            } => write!(
                f,
                "the run `{run}` has {commits} {} on its branch {branch} that no remote holds, so its worktree and branch weren't removed, and it isn't done: ask the engineer whether to push them, or to keep the branch with `heelr run done {run}`",
                if *commits == 1 { "commit" } else { "commits" }
            ),
            Self::WorktreeNoRepository { folder } => write!(
                f,
                "{} isn't in a git repository, so `--worktree` has no repository to make a worktree in",
                folder.display()
            ),
            Self::WorktreeFolderTaken { run, folder } => write!(
                f,
                "can't make a worktree for the run `{run}`: {} is already there. Give the run another name, or move what's there. When it's a worktree whose work nothing needs, `git worktree remove` removes it",
                folder.display()
            ),
            Self::WorktreeFolderListed {
                run,
                folder,
                branch,
            } => {
                let folder = folder.display();
                write!(
                    f,
                    "can't make a worktree for the run `{run}`: {folder} is gone, and git still lists a worktree there"
                )?;
                if let Some(branch) = branch {
                    write!(f, ", and the branch `{branch}` is there too")?;
                }
                write!(
                    f,
                    ". Give the run another name. When nothing needs the work in it, `git worktree remove {folder}` removes the entry"
                )?;
                match branch {
                    Some(branch) => {
                        write!(f, ", and then `git branch -D {branch}` removes the branch")
                    }
                    None => Ok(()),
                }
            }
            Self::WorktreeBranchTaken { run, branch } => write!(
                f,
                "can't make a worktree for the run `{run}`: the branch `{branch}` is already there. Give the run another name. When nothing needs the work on it, `git branch -D {branch}` removes it. Git refuses while a worktree has the branch and names that worktree, and `git worktree remove` with the path it names clears one whose folder is gone"
            ),
            Self::PlaybookName { name } => write!(
                f,
                "`{name}` can't name a playbook: use 1 to 64 lowercase letters, digits, `-`, and `_`"
            ),
            Self::NoPlaybook {
                name,
                folder,
                names,
            } => {
                write!(f, "no playbook `{name}` in {}: ", folder.display())?;
                if names.is_empty() {
                    f.write_str(
                        "it's empty, so run `just install-playbooks` in a clone of Heelr, or add a Markdown file there",
                    )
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
                "no reviewer `{name}` in {}: a playbook can name `{}`. Run `just install-playbooks` in a clone of Heelr for the ones it ships",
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
                "`{name}` can't name a reviewer: use 1 to 64 lowercase letters, digits, `-`, and `_`, and not `verifier` or `fixes`, which name a round's own files"
            ),
            Self::PlaybookDrover { address } => write!(
                f,
                "the space's drover is live in terminal {address}, and a drover reads its playbook when it starts: end it with `heelr down --drover`, then run `heelr up --playbook` again"
            ),
            Self::NoTemplate { template } => write!(
                f,
                "the `hc` template `{template}` isn't installed: run `just install-templates`"
            ),
            Self::Brief { path, source } => {
                write!(f, "couldn't read the brief {}: {source}", path.display())
            }
            Self::GitNotStarted { source } => {
                write!(f, "couldn't start `git`: {source}")
            }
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
                "{} is in a git repository but outside any of its working trees, so there's nothing to review",
                folder.display()
            ),
            Self::NoCommit { revision, folder } => {
                write!(f, "`{revision}` names no commit in {}", folder.display())
            }
            Self::ReviewElsewhere { worktree, root } => write!(
                f,
                "this space already reviews a worktree named {worktree}, at {}: two worktrees with one folder name can't both be reviewed in a space",
                root.display()
            ),
            Self::ReviewHasBase { worktree } => write!(
                f,
                "the review of {worktree} already has a base: only its first round takes `--base`"
            ),
            Self::NoReview { worktree } => write!(
                f,
                "{worktree} has no review round yet: run `heelr review start`"
            ),
            Self::NoRound { worktree, round } => write!(
                f,
                "the review of {worktree} has no round {round}: `heelr review show` gives the latest"
            ),
            Self::RoundOpened { worktree, round } => write!(
                f,
                "the review of {worktree} already has a round {round}, which the watcher or another `heelr review start` opened meanwhile: `heelr review show` gives the latest"
            ),
            Self::ReviewerRunning { worktree, address } => write!(
                f,
                "a reviewer is already reading the review of {worktree}, in terminal {address}"
            ),
            Self::RoundRead { worktree, round } => write!(
                f,
                "the reviewer already finished round {round} of the review of {worktree}: change the work, then start the next round"
            ),
            Self::VerifierRunning { worktree, address } => write!(
                f,
                "a verifier is already judging the findings of the review of {worktree}, in terminal {address}"
            ),
            Self::NothingToVerify { worktree, round } => write!(
                f,
                "round {round} of the review of {worktree} has no finding that waits for a verifier: `heelr review show` lists each with its verdict"
            ),
            Self::WorkerStarting { run } => write!(
                f,
                "the worker of run `{run}` is still starting, so its findings wait: `heelr review show` lists them"
            ),
            Self::WorkerLeft { run, address } => write!(
                f,
                "the agent of run `{run}` left terminal {address} for a shell: unless an agent reports there first, Heelr ends that terminal at the next heartbeat and starts the worker again to take its findings"
            ),
            Self::NoMore { worktree } => write!(
                f,
                "the review of {worktree} has no findings kept for you after its rounds ran out, so there's no round to grant: `heelr review show` lists each finding with its verdict"
            ),
            Self::WorkerShell {
                run,
                address,
                command,
            } => write!(
                f,
                "the agent of run `{run}` left terminal {address} for a shell: end that terminal with `hc kill {address}`, then run `{command}` again, and Heelr starts the worker again"
            ),
            Self::SubmitEmpty => write!(
                f,
                "there's nothing to submit: add a comment with `heelr review comment`, or say what you want with `--body`. Only `--verdict approve` needs neither"
            ),
            Self::SubmitRepeats { round, submission } => write!(
                f,
                "you already approved round {round}, in submission {submission}, so nothing was submitted: say something with `--body` to send the worker more, or give another verdict"
            ),
            Self::SubmitEarly { run, command } => write!(
                f,
                "the worker of run `{run}` is still starting, so nothing was sent: run `{command}` again once it reports"
            ),
            Self::AskNobody { worktree, instead } => write!(
                f,
                "no run was delivered in {worktree}, so there's nobody to ask: keep it pending with {instead}"
            ),
            Self::NoQuestion { id, worktree } => write!(
                f,
                "the review of {worktree} holds no question {id}: `heelr review show` lists each one the engineer asked"
            ),
            Self::NoSubmission { id, worktree } => write!(
                f,
                "the review of {worktree} holds nothing to read for submission {id}: `heelr review show` lists each submission"
            ),
            Self::NoFixes {
                worktree,
                round: Some(round),
            } => write!(
                f,
                "round {round} of the review of {worktree} handed no findings back to fix: `heelr review show` lists each with its verdict"
            ),
            Self::NoFixes {
                worktree,
                round: None,
            } => write!(
                f,
                "no round of the review of {worktree} handed findings back to fix: `heelr review show` lists each with its verdict"
            ),
            Self::FindingIncomplete { what } => write!(
                f,
                "it has no {what}: a finding says what goes wrong and for whom, a vote says why, and a reply says what you changed or why you changed nothing"
            ),
            Self::FindingPlace { file, line, reason } => write!(
                f,
                "{file}:{line} isn't a place in the round: {reason}. Give the path from the top of the worktree, and a line of the file as the round froze it"
            ),
            Self::NoteFromBase { file, branch } => write!(
                f,
                "{file} is as `{branch}` had it when the branch last merged it, so the run didn't change it and can't settle a note on it: record a note only on a file the run changed"
            ),
            Self::CommentEmpty => write!(
                f,
                "the comment has no body: say what you want changed, or what you want to know"
            ),
            Self::CommentSent { id } => write!(
                f,
                "{id} already went to the worker, so it can't be changed or removed: add a new comment in its place"
            ),
            Self::CommentAnswered { id } => write!(
                f,
                "the worker has answered {id}, so it can't be removed: change it, or follow up on it"
            ),
            Self::CommentFile { file, round } => write!(
                f,
                "{file} isn't a file of round {round} or of its base: give the path from the top of the worktree"
            ),
            Self::NoFinding { id, worktree } => write!(
                f,
                "the review of {worktree} has no finding {id}: `heelr review show` lists them"
            ),
            Self::NoComment { id, worktree } => write!(
                f,
                "the review of {worktree} has no comment {id}: `heelr review read --submission <id>` prints the comments you were sent"
            ),
            Self::NoAnswer { id, nothing } => write!(
                f,
                "the worker hasn't answered {id}, so there's nothing to {nothing}: `heelr review show` prints each comment's latest answer"
            ),
            Self::NoFollowUpPending { id } => write!(
                f,
                "{id} has no pending follow-up: one that went to the worker can't be removed"
            ),
            Self::NoFollowUpSent { id, worktree } => write!(
                f,
                "the review of {worktree} holds no follow-up that was sent at once on {id}: `heelr review read --submission <id>` prints one a submission sent"
            ),
            Self::NoRun => write!(
                f,
                "this terminal isn't doing a run: only a worker that `heelr run start` started can report on one"
            ),
            Self::NoRole => write!(
                f,
                "this terminal has no `heelr.role` label: only the command of a template Heelr starts runs `heelr session`"
            ),
            Self::UnknownAgent { name } => {
                write!(f, "Heelr has no profile for the agent `{name}`")
            }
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
                "`{command}` runs only in a terminal whose `heelr.role` is {}, and this terminal's is `{}`, which an older heelr gave its reviewers: the space's watcher that started this terminal runs an older heelr. Ask the engineer to restart it with `heelr down`, then `heelr up`. The new watcher gives this terminal the labels this heelr reads, and asks you to record your findings again",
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
                    None => write!(
                        f,
                        "and this terminal has none: only an agent Heelr started runs it"
                    ),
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
            Self::NoFolder { source } => write!(
                f,
                "couldn't find the folder this runs in, which might have been removed: {source}"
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
                write!(
                    f,
                    " in {}: fix what it reports, then run `heelr run deliver` again",
                    folder.display()
                )
            }
            Self::CheckNotStarted {
                command,
                folder,
                source,
            } => write!(
                f,
                "the run isn't ready: couldn't start the check `{command}` in {}: {source}",
                folder.display()
            ),
            Self::WatcherExists { space, address } => write!(
                f,
                "space {space} already has a watcher, in terminal {address}"
            ),
            Self::PagePath { path } => write!(
                f,
                "can't ask the drover to publish {}: its name holds a quote or a control character",
                path.display()
            ),
            Self::DemoRunning { what, line } => write!(f, "can't {what}: {line}"),
            Self::DemoExists { space } => write!(
                f,
                "a demo already runs in space {space}: run `heelr demo end` first"
            ),
            Self::NoDemo => write!(f, "no demo runs on this machine"),
            Self::SpaceBusy {
                space,
                role,
                address,
            } => write!(
                f,
                "a demo runs in space {space}, which has a live {role}, in terminal {address}, and a demo hides the space's own state: stop that terminal or close the space, then run `heelr demo` again"
            ),
            Self::DemoDroverEnded { address } => write!(
                f,
                "the demo's drover in terminal {address} ended before it took its task, so the demo was removed: run `heelr demo` again"
            ),
            Self::Paused { what, space, since } => write!(
                f,
                "can't {what}: space {space} is paused since {}, so run `heelr resume` to resume it first",
                crate::report::utc(*since)
            ),
            Self::UnknownSpace { space } => write!(
                f,
                "space {space} has no live terminal and no state, so there's nothing to end: check the space's id"
            ),
            Self::NoSpaceState { space } => write!(
                f,
                "space {space} has no Heelr state: check the id you passed to --space, or start the space's drover with `heelr up`"
            ),
            Self::DuplicateLearning { space, id, by } => write!(
                f,
                "learning {id} in space {space} already records this for {by}, with the same `--helped`, so it isn't recorded again"
            ),
            Self::NoReflection { space, n } => write!(
                f,
                "no reflector reads a reflection {n} of space {space}: `heelr reflect show --space {space}` lists the ones a reflector read"
            ),
            Self::NoReflectionLabel => write!(
                f,
                "this terminal's `heelr.reflection` names no reflection of its space: only a reflector that `heelr reflect --read` or `heelr down` started runs this"
            ),
            Self::ReflectorRunning { n, address } => write!(
                f,
                "a reflector still reads reflection {n}, in terminal {address}: wait for it, or close its tab to end it"
            ),
            Self::ReflectorNotStarted { n, path, source } => write!(
                f,
                "wrote reflection {n} to {}, and couldn't start a reflector on it: {source}. Any learnings in it stay unread, and the next reflection covers them again",
                path.display()
            ),
            Self::ReflectionDone { n } => write!(
                f,
                "reflection {n} is done: `heelr reflect done` has recorded it, so it takes nothing more"
            ),
            Self::NothingCited => write!(
                f,
                "a suggestion cites what it rests on: pass --learning with a learning's id, or --digest with the id of a line of the digest"
            ),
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
            Self::NotEndedNorLabelled { source, unlabelled } => {
                write!(f, "{source}\n{unlabelled}")
            }
            Self::DownHeld { space, source } => write!(
                f,
                "{source}. The hold is in place, so no command starts the watcher of space {space} again until `heelr up`"
            ),
            Self::SpaceClosed { space } => write!(
                f,
                "space {space} has closed: no terminal carries its label, so its watcher ended"
            ),
            Self::EventsEnded { space } => write!(
                f,
                "`hc events` stopped, so nothing watches space {space}: run `heelr up` to start the watcher again"
            ),
            Self::ArtifactUrl { url } => write!(
                f,
                "`{url}` isn't an artifact's URL: it starts `https://claude.ai/artifact/` or `https://claude.ai/code/artifact/`, and the rest holds only letters, digits, `-`, and `_`"
            ),
            Self::NoSpace => write!(
                f,
                "no space given: pass --space, or run this in a terminal that belongs to a space"
            ),
        }
    }
}

/// The [`Error`] that `result` failed with, wherever it sits in the chain of context.
/// `None` when `result` is `Ok`, or failed with another type of error.
#[cfg(test)]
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
            | Self::CheckNotStarted { source, .. } => Some(source),
            Self::DownHeld { source, .. }
            | Self::ReflectorNotStarted { source, .. }
            | Self::NotEndedNorLabelled { source, .. } => Some(source.as_ref()),
            Self::HcFailed { .. }
            | Self::NoStartFolder { .. }
            | Self::UnknownSpace { .. }
            | Self::Paused { .. }
            | Self::NoSpaceState { .. }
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
            | Self::NoMore { .. }
            | Self::WorkerShell { .. }
            | Self::SubmitEmpty
            | Self::SubmitRepeats { .. }
            | Self::SubmitEarly { .. }
            | Self::AskNobody { .. }
            | Self::NoQuestion { .. }
            | Self::NoSubmission { .. }
            | Self::FindingIncomplete { .. }
            | Self::FindingPlace { .. }
            | Self::NoteFromBase { .. }
            | Self::CommentEmpty
            | Self::CommentSent { .. }
            | Self::CommentAnswered { .. }
            | Self::CommentFile { .. }
            | Self::NoFinding { .. }
            | Self::NoComment { .. }
            | Self::NoAnswer { .. }
            | Self::NoFollowUpPending { .. }
            | Self::NoFollowUpSent { .. }
            | Self::Checks { .. }
            | Self::Settings { .. }
            | Self::CheckFailed { .. }
            | Self::WatcherExists { .. }
            | Self::PagePath { .. }
            | Self::DemoRunning { .. }
            | Self::DemoExists { .. }
            | Self::NoDemo
            | Self::SpaceBusy { .. }
            | Self::DemoDroverEnded { .. }
            | Self::EventsEnded { .. }
            | Self::ArtifactUrl { .. } => None,
        }
    }
}
