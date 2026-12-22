// The JSON the `heelr` CLI prints for the mods, as TypeScript.
// Generated from the CLI's Rust types by `just types`. Don't edit it.

export type StatusReport = { schema: number, space: string, 
/**
 * The name the Herdr app shows for the space. `None` when no live terminal is in one of
 * the app's tabs.
 */
space_name: string | null, terminals: Array<Terminal>, 
/**
 * Why the space looks the way it does, while it runs a demo. `None` otherwise.
 */
demo: Notice | null, 
/**
 * What waits on the engineer, the most urgent first.
 */
inbox: Array<InboxItem>, 
/**
 * The latest news of the space's runs, the newest first.
 */
news: Array<Told>, 
/**
 * How many things `heelr clean` would list: the runs that are over, and the reviews
 * whose worktree is gone.
 */
leftovers: number, 
/**
 * The last things the space's watcher wrote to its terminal, the newest first.
 */
log: Array<Logged>, 
/**
 * The watcher this command started, or failed to start, because the space's drover or
 * herd is live and its watcher isn't. `None` when it started none.
 */
watcher: Revived | null, 
/**
 * Whether the space is up, paused, or down.
 */
state: State, 
/**
 * When `heelr pause` paused the space, in milliseconds since the Unix epoch. `None`
 * unless it's paused.
 */
paused_since: number | null, 
/**
 * What `heelr down` would do about a reflection. `heelr status` fills it in from the
 * engineer's settings, and it's `None` where no settings were read.
 */
reflect: ReflectOutlook | null, };

export type Terminal = { address: string, 
/**
 * The program in the terminal, as herdr-core names it: `claude-code`, or `bash`.
 */
agent: string | null, 
/**
 * The model Heelr started the agent on. `None` is the agent's own default.
 */
model: string | null, 
/**
 * What the agent reports: `working`, `blocked`, `idle`, or `done`. A shell reports nothing.
 */
status: AgentState | null, 
/**
 * One line on the agent's current step, when it gives one.
 */
message: string | null, 
/**
 * What a blocked agent waits for, as it names it: `permission`, or `question`.
 */
kind: string | null, cwd: string | null, 
/**
 * What Heelr started the terminal for: `drover`, `worker`, `reviewer`, or `watch`.
 */
role: Role | null, 
/**
 * Which reviewer it is, by name, such as `security`. Empty for any other role.
 */
reviewer: Reviewer | null, 
/**
 * What a panel calls that reviewer, such as `security reviewer`.
 */
reviewer_title: string | null, 
/**
 * The run a worker is doing.
 */
run: string | null, 
/**
 * What the worker last reported about its run with `heelr run status`.
 */
progress: Progress | null, 
/**
 * Whether the command that made this report ran in this terminal. An agent that reads
 * the report then knows which line is its own. Only [`report`] sets it.
 */
own: boolean, };

export type Told = { label: string, 
/**
 * When the watcher saw it, in milliseconds since the Unix epoch.
 */
at: number, kind: NewsKind, run: string, 
/**
 * The worker's terminal, or the drover's for `drover-ended`.
 */
address: string, 
/**
 * What a blocked worker waits for, or how a failed worker or the drover ended.
 */
detail: string | null, };

export type AgentState = string;

export type Role = string;

export type Progress = { run: string, 
/**
 * When it was reported, in milliseconds since the Unix epoch.
 */
at: number, text: string, 
/**
 * How much of the run is done, from 0 to 100, when the worker gave a figure.
 */
done: number | null, 
/**
 * Whether `heelr run deliver` made this record, after the repository's checks passed.
 */
ready?: boolean, 
/**
 * The folder `heelr run deliver` ran in, which says where the run's work is.
 */
folder?: string, 
/**
 * The git tree of the work in `folder` when `heelr run deliver` made this record,
 * which says whether a later turn changed the work. `None` when `folder` isn't in a
 * repository, or git failed.
 */
tree?: string, };

export type Notice = { 
/**
 * When the demo started, in milliseconds since the Unix epoch.
 */
at: number, 
/**
 * The demo's folder.
 */
folder: string, 
/**
 * True when none of the demo's terminals is live, after a restart for example.
 */
left_behind: boolean, 
/**
 * The one line that says all of it, and how to end the demo.
 */
line: string, };

export type DemoStatus = { schema: number, 
/**
 * `None` when no demo runs.
 */
demo: Notice | null, };

export type Revived = { 
/**
 * The terminal of the watcher it started. `None` when the start failed, and `line`
 * says why.
 */
address: string | null, line: string, };

export type InboxItem = { why: Why, 
/**
 * The words for `why`, which a panel shows as they are.
 */
label: string, 
/**
 * The terminal to look at. The terminal of a run that failed, or whose review ended,
 * might be gone. It's empty for a run with no live terminal that no news names, and
 * for a space with no drover.
 */
address: string, 
/**
 * What Heelr started the terminal for, when it's live: `drover` or `worker`.
 */
role: Role | null, run: string | null, 
/**
 * When the watcher recorded it, in milliseconds since the Unix epoch. `None` when no
 * news says: a drover makes no news, and a watcher might not be running. For what the
 * engineer hasn't submitted, it's when they said the earliest of it.
 */
since: number | null, 
/**
 * What a blocked agent waits for, how a failed run ended, or what the engineer has
 * still to submit.
 */
detail: string | null, 
/**
 * Where the run's work is, which is the folder its review is opened in: the one Heelr
 * recorded, or the folder its live terminal is in when Heelr recorded none. `None`
 * when nothing says, and for a terminal with no run.
 */
folder: string | null, 
/**
 * Whether the run's last delivery got no review, because no file differs from the base,
 * so it has no review to open.
 */
no_review: boolean, };

export type Why = "no-drover" | "paused" | "untold" | "needs-you" | "failed" | "turn-ended" | "ready" | "not-submitted";

export type State = "up" | "paused" | "down";

export type AllSpaces = { schema: number, 
/**
 * Each space, by id.
 */
spaces: Array<SpaceSummary>, };

export type SpaceSummary = { space: string, 
/**
 * The name the Herdr app shows for the space. `None` when no live terminal is in one of
 * the app's tabs.
 */
space_name: string | null, state: State, 
/**
 * When `heelr pause` paused the space, in milliseconds since the Unix epoch.
 */
paused_since: number | null, 
/**
 * The space's live drover. `None` when it has none.
 */
drover: SpaceDrover | null, 
/**
 * How many of the space's agents report `working`, the drover included.
 */
working: number, 
/**
 * What waits on the engineer, the most urgent first, as `heelr inbox` gives it.
 */
inbox: Array<InboxItem>, 
/**
 * Why the space couldn't be read, when it couldn't. Its other fields are then empty.
 */
error: string | null, };

export type SpaceDrover = { address: string, status: AgentState | null, };

export type Commands = { schema: number, 
/**
 * Each of the engineer's commands, in the order `heelr --help` lists them.
 */
commands: Array<CommandLine>, };

export type CommandLine = { 
/**
 * The command as it's typed, such as `heelr up`.
 */
command: string, 
/**
 * What it does, as `heelr --help` says it.
 */
about: string, };

export type ReflectOutlook = { 
/**
 * Whether `reflect.on_down` is on, so `heelr down` starts a reflection unless told not to.
 */
on_down: boolean, 
/**
 * Whether a reflection would have something to read: a learning none has read, or a
 * run that failed or stopped since the last one.
 */
to_read: boolean, };

export type DoctorReport = { schema: number, 
/**
 * False when any check failed. A warning leaves it true.
 */
ok: boolean, checks: Array<DoctorCheck>, };

export type DoctorCheck = { 
/**
 * A stable name for the check: `hc-found`, `hc-version`, `core-running`,
 * `hc-machines`, `cli-reach`, `mods`, `review-mod`, `layout`, `agent`, `cli-commit`,
 * `templates`, `limits`, `draft-wait`, `space`, `skills`, `herds`, `watchers`, or
 * `demo`.
 */
id: string, outcome: DoctorOutcome, 
/**
 * One line on what the check found.
 */
summary: string, 
/**
 * The command that fixes it, when the check didn't pass.
 */
fix: string | null, };

export type DoctorOutcome = "ok" | "warn" | "fail" | "skipped";

export type NewsKind = "ready" | "reviewing" | "review-stopped" | "turn-ended" | "needs-you" | "failed" | "working-again" | "approved" | "changes-requested" | "work-sent" | "done" | "drover-ended" | "setting";

export type Logged = { 
/**
 * When it was written, in milliseconds since the Unix epoch.
 */
at: number, 
/**
 * What the watcher wrote to its terminal. What a clean-up removed takes several lines.
 */
text: string, };

export type Cleaned = { schema: number, space: string, 
/**
 * The name the Herdr app shows for the space. `None` when no live terminal is in one of
 * the app's tabs.
 */
space_name: string | null, 
/**
 * Whether it was removed. `false` when the command only listed it.
 */
removed: boolean, 
/**
 * Whether nothing was removed because something changed since `--listed` was given
 * out. What's here is then the new list.
 */
changed: boolean, 
/**
 * Whether a removal runs in the space now. Nothing is listed then, because part of it
 * is gone, so every count is 0 and `items` is `None`.
 */
removing: boolean, 
/**
 * Why the last removal in the space failed, or that it was stopped. `None` once one
 * succeeds, and when nothing that removal was to take is left.
 */
failed: string | null, 
/**
 * The runs that are over: none has a live terminal, and none waits on the engineer.
 */
runs: Array<string>, 
/**
 * How many pieces of news those runs have.
 */
news: number, 
/**
 * How many lines of progress those runs reported.
 */
progress: number, 
/**
 * How many agent sessions those runs recorded.
 */
sessions: number, 
/**
 * How many of those runs have a brief.
 */
briefs: number, 
/**
 * The reviews whose worktree is gone, by the name each goes by.
 */
reviews: Array<string>, 
/**
 * How many refs those reviews' rounds still have in a repository that could be found.
 */
refs: number, 
/**
 * How many agent sessions those reviews' reviewers and verifiers recorded.
 */
review_sessions: number, 
/**
 * The other spaces on the machine that have closed: each has state, and no terminal
 * carries its label. Everything such a space left goes.
 */
closed: Array<string>, 
/**
 * What each of those spaces holds of learnings, which goes with it. A space with no
 * unread learning, no reflection, and no unread suggestion isn't here.
 */
learnings: Array<ClosedLearnings>, 
/**
 * How many lines of the watcher's log are older than the newest it keeps.
 */
log: number, 
/**
 * The runs that are over but stay, because `heelr run done` recorded their `done` news
 * less than an hour ago and the `heelr` panel might not have closed their review tabs.
 */
done: Array<string>, 
/**
 * Each thing the command would remove, with its content. `None` once it's removed, and
 * while `removing`.
 */
items: CleanItems | null, };

export type ClosedLearnings = { space: string, 
/**
 * The ids of the learnings no reflection has read, the oldest first.
 */
unread: Array<string>, 
/**
 * The files of the reflections `heelr reflect` wrote in the space, the first first.
 */
reflections: Array<string>, 
/**
 * The ids of the suggestions the engineer hasn't been shown, the oldest first.
 */
suggestions: Array<string>, };

export type CleanItems = { 
/**
 * What `--listed` takes, so that `--yes` removes only what's here. It's made from
 * everything below, so it changes when any of it does.
 */
listed: string, runs: Array<CleanRun>, reviews: Array<CleanReview>, closed: Array<CleanSpace>, 
/**
 * How many runs go that aren't in `runs`, because the list would be too long. Each
 * `more_` count here says the same of the items or lines it's named for.
 */
more_runs: number, more_reviews: number, more_closed: number, 
/**
 * How many lines of news, progress, and sessions those runs and reviews have.
 */
more_lines: number, 
/**
 * The lines of the watcher's log that would go, the newest first, up to a quarter of the
 * list's size.
 * The `log` beside the items counts them all.
 */
log: Array<Logged>, };

export type CleanRun = { run: string, 
/**
 * Its news, the newest first.
 */
news: Array<Told>, 
/**
 * What its worker reported, the newest first.
 */
progress: Array<Progress>, 
/**
 * The agent sessions its worker had, the newest first.
 */
sessions: Array<CleanSession>, 
/**
 * The brief it started with. `None` when it has none.
 */
brief: CleanFile | null, more_news: number, more_progress: number, more_sessions: number, };

export type CleanReview = { 
/**
 * The name it goes by: the worktree's folder name.
 */
worktree: string, 
/**
 * The folder the worktree was in.
 */
root: string, 
/**
 * Its rounds, the oldest first.
 */
rounds: Array<RoundState>, 
/**
 * How many of those rounds still have a ref in a repository.
 */
refs: number, 
/**
 * The agent sessions its reviewers and verifiers had, the newest first.
 */
sessions: Array<CleanSession>, 
/**
 * Its rounds, threads, briefs, submissions, and questions, as files.
 */
files: Array<CleanFile>, more_rounds: number, more_sessions: number, more_files: number, };

export type CleanSpace = { space: string, 
/**
 * The name the space had when its watcher last started. `None` when the watcher's log
 * doesn't say.
 */
name: string | null, 
/**
 * The folder its drover last started in. `None` when no drover was recorded.
 */
folder: string | null, 
/**
 * The learnings no reflection has read, the oldest first.
 */
unread: Array<CleanLearning>, 
/**
 * The suggestions the engineer hasn't been shown, the oldest first.
 */
suggestions: Array<CleanSuggestion>, 
/**
 * The reflections `heelr reflect` wrote, as paths in `files`, the first first.
 */
reflections: Array<string>, 
/**
 * The files it holds. The watcher's heartbeat and the locks hold nothing to read, so
 * they aren't here.
 */
files: Array<CleanFile>, more_unread: number, more_suggestions: number, more_files: number, };

export type CleanSession = { 
/**
 * When it started or was taken up again, in milliseconds since the Unix epoch.
 */
at: number, role: Role, 
/**
 * Which reviewer it was, by name, such as `security`. `None` for any other role, and for
 * a reviewer's session recorded before 2026-12-15.
 */
reviewer: Reviewer | null, 
/**
 * What a panel calls that reviewer, such as `security reviewer`.
 */
reviewer_title: string | null, 
/**
 * The round of the review it was started for. `None` for a worker.
 */
round: number | null, agent: string | null, session: string, };

export type CleanLearning = { id: string, 
/**
 * When it was recorded, in milliseconds since the Unix epoch.
 */
at: number, run: string | null, happened: string, helped: string, };

export type CleanSuggestion = { id: string, 
/**
 * When it was recorded, in milliseconds since the Unix epoch.
 */
at: number, 
/**
 * Where the fix would be written.
 */
target: About, 
/**
 * The file or the command to change.
 */
where: string, 
/**
 * What's wrong, in one sentence.
 */
summary: string, 
/**
 * What to add or change.
 */
change: string, };

export type About = "heelr" | "prompt" | "repository" | "work";

export type CleanFile = { 
/**
 * The path `heelr state --file` takes for it, with `/` between its parts.
 */
path: string, 
/**
 * Its size in bytes.
 */
size: number, 
/**
 * When it was last written, in milliseconds since the Unix epoch.
 */
written: number, };

export type SettingsShown = { schema: number, 
/**
 * The engineer's settings file, whether or not it exists yet.
 */
file: string, settings: Array<Setting>, };

export type Setting = { 
/**
 * The setting's name, such as `news.days`, which `heelr settings set` takes.
 */
key: string, 
/**
 * What a panel calls it.
 */
label: string, 
/**
 * What it decides, in one line.
 */
about: string, 
/**
 * The value in effect: the file's, else the default. For a new space, `from` says whose.
 */
value: SettingValue, default: SettingValue, 
/**
 * Whether the file sets it.
 */
set: boolean, 
/**
 * Where a new space's value comes from: `yours`, `repository`, or `default`. `None`
 * when it wasn't asked for a space.
 */
from?: string, };

export type SettingValue = number | boolean | string;

export type SpaceState = { schema: number, space: SpaceAbout, 
/**
 * The space's lead agent. `None` when no drover is live and none was ever started.
 */
drover: Seat | null, 
/**
 * The space's watcher. `None` when none is live.
 */
watcher: Seat | null, 
/**
 * When the watcher last started, and last wrote to its log, live or not.
 */
watching: WatcherSeen, 
/**
 * Each run the state names, by name.
 */
runs: Array<RunState>, 
/**
 * The live terminals that are neither the drover, the watcher, nor a run's worker,
 * such as a round's reviewers.
 */
others: Array<Seat>, cleaning: Cleaning, };

export type SpaceAbout = { 
/**
 * The id the `herdr.space` label holds.
 */
id: string, 
/**
 * The name the Herdr app shows. `None` when no live terminal is in one of its tabs.
 */
name: string | null, 
/**
 * The folder the drover last started in. `None` when no drover was recorded.
 */
folder: string | null, 
/**
 * The space's folder in the state folder.
 */
state: string, 
/**
 * The space's copy of its playbook. `None` when it has none.
 */
playbook: string | null, 
/**
 * What the playbook says it's for.
 */
description: string, 
/**
 * The reviewers a round starts, in the order it starts them.
 */
reviewers: Array<string>, 
/**
 * The folder of the demo the space runs. `None` when it runs none.
 */
demo: string | null, };

export type Seat = { 
/**
 * The `hc` address. `None` when the record names none.
 */
address: string | null, 
/**
 * Whether `hc` lists the terminal now.
 */
live: boolean, role: Role | null, 
/**
 * Which reviewer it is, by name, such as `security`. Empty for any other role.
 */
reviewer: Reviewer | null, 
/**
 * What a panel calls that reviewer, such as `security reviewer`.
 */
reviewer_title: string | null, 
/**
 * The program in it, as herdr-core names it.
 */
agent: string | null, 
/**
 * What it reports now. `None` for a terminal that isn't live, and for a shell.
 */
status: AgentState | null, 
/**
 * The agent session it last started with or took up again.
 */
session: string | null, 
/**
 * The folder it runs in, or started in when it isn't live.
 */
folder: string | null, };

export type RunState = { name: string, 
/**
 * Its worker's terminal, live or last recorded.
 */
terminal: Seat | null, 
/**
 * The worktree `heelr run start --worktree` made for it.
 */
worktree: Worktree | null, 
/**
 * Where its work is: its last delivery's folder, else where its worker started.
 */
folder: string | null, 
/**
 * What its worker last reported.
 */
progress: Progress | null, 
/**
 * The brief it started with. `None` once `heelr clean` removed it.
 */
brief: string | null, 
/**
 * When `heelr run done` recorded that it's over, in milliseconds since the Unix epoch.
 */
done: number | null, 
/**
 * The review of its work. `None` when none was opened.
 */
review: ReviewState | null, };

export type ReviewState = { 
/**
 * The name the review goes by: the worktree's folder name.
 */
worktree: string, 
/**
 * The rounds, the oldest first.
 */
rounds: Array<RoundState>, };

export type RoundState = { 
/**
 * Counted from 1.
 */
n: number, 
/**
 * When it was opened, in milliseconds since the Unix epoch.
 */
at: number, 
/**
 * The commit the review compares with.
 */
base: string, 
/**
 * The commit that holds the worktree as the round froze it.
 */
snapshot: string, };

export type Cleaning = { 
/**
 * `clean.auto`: whether the watcher removes what `news.days` hides.
 */
auto: boolean, 
/**
 * The briefs the space still holds, by run name.
 */
briefs: Array<string>, };

export type WatcherSeen = { 
/**
 * The time of the newest line that starts with [`STARTED`]. `None` when the log holds
 * none, such as after `heelr clean` removed it.
 */
started: number | null, 
/**
 * The time of the newest line. `None` when the log is empty.
 */
last: number | null, };

export type StateFiles = { schema: number, space: string, 
/**
 * The space's state folder.
 */
root: string, 
/**
 * What's in it: folders first, then files, each by name.
 */
entries: Array<StateEntry>, };

export type StateEntry = { name: string, 
/**
 * The path `heelr state --file` takes for it: relative to the state folder, with `/`
 * between its parts on every platform.
 */
path: string, kind: EntryKind, 
/**
 * Its size in bytes. 0 for a folder and a link.
 */
size: number, 
/**
 * What a folder holds, in the same order. Empty for a file and a link.
 */
children: Array<StateEntry>, };

export type EntryKind = "folder" | "file" | "link";

export type StateFile = { schema: number, 
/**
 * The path as it was asked for.
 */
path: string, kind: FileKind, 
/**
 * The whole file's size in bytes.
 */
size: number, 
/**
 * The file's text, or the part of it `cut` names. Empty for a binary file.
 */
text: string, 
/**
 * What part of the file `text` holds when it isn't all of it, such as "the last 500
 * records". `None` when `text` is the whole file.
 */
cut: string | null, };

export type FileKind = "markdown" | "jsonl" | "json" | "html" | "text" | "binary";

export type StateSearch = { schema: number, 
/**
 * The text searched for. Case is ignored.
 */
text: string, 
/**
 * Each match, in the order `heelr state --files` lists the entries, and by line in a
 * file.
 */
matches: Array<StateFound>, 
/**
 * Why `matches` isn't all of them, such as "the first 200 matches". `None` when it is.
 */
cut: string | null, 
/**
 * The files too large for their lines to be searched, by path.
 */
unread: Array<string>, };

export type StateFound = { 
/**
 * The path `heelr state --file` takes for the file, or the folder's.
 */
path: string, kind: EntryKind, 
/**
 * The line it's on, counted from 1. `None` when the name holds the text.
 */
line: number | null, 
/**
 * The name, or the part of the line around the text, with `…` where it was cut.
 */
text: string, };

export type Worktree = { 
/**
 * The run that asked for it.
 */
run: string, 
/**
 * When it was made, in milliseconds since the Unix epoch.
 */
at: number, 
/**
 * The repository: its main worktree, or its git folder when it's bare.
 */
repository: string, folder: string, branch: string, 
/**
 * The commit the branch started at.
 */
commit: string, 
/**
 * The branch `HEAD` named in the drover's folder when the branch started, which a
 * review takes as a base branch of the run, beside the repository's default branch.
 * `None` when `HEAD` was detached there, and in a record written before 2026-12-16.
 */
from_branch?: string, };

export type ReviewDiff = { schema: number, space: string, 
/**
 * The name the review goes by: the worktree's folder name.
 */
worktree: string, round: number, 
/**
 * The commit the review compares with.
 */
base: string, 
/**
 * The commit that holds the worktree as the round froze it.
 */
snapshot: string, files: Array<DiffFile>, 
/**
 * What the round's reviewers found, each with its verifiers' verdict.
 */
threads: Array<Thread>, 
/**
 * The reviewers Heelr started for the round that haven't said they're done, so the
 * round's findings aren't all in yet. A reviewer that ended before it finished stays
 * here, because it never read the whole round.
 */
reading: Array<Reviewer>, 
/**
 * The reviewers that read the round and said they're done, in the order the round
 * started them.
 */
read_by: Array<Reviewer>, 
/**
 * The comments and the findings with a change the worker agreed to make and holds
 * until the engineer submits and asks for changes, by id.
 */
agreed: Array<string>, 
/**
 * The findings on a line the diff doesn't show, by id: a line too far from a change,
 * or a file that didn't change.
 */
unplaced: Array<string>, 
/**
 * What the engineer said about the round: on a line, on a file, or on all of it.
 */
comments: Array<Comment>, 
/**
 * The comments on a line the diff doesn't show, or on a file that didn't change, by
 * id.
 */
unplaced_comments: Array<string>, 
/**
 * What the worker answered to the round's comments, the earliest first. Each names
 * its comment in `on`.
 */
replies: Array<Reply>, 
/**
 * What the engineer makes of the latest thing said in a thread, for each of the
 * round's comments and findings with a mark: on the worker's latest answer, or on a
 * finding the worker hasn't answered. The comments' marks come first.
 */
marks: Array<LatestMark>, 
/**
 * What the engineer said next on the round's comments and findings, each thread's
 * earliest first, the comments' first. Each names its comment or its finding in `on`,
 * and how many of the worker's answers to it came before it in `after`.
 */
follow_ups: Array<FollowUp>, 
/**
 * The round's findings that Heelr handed to the run's worker to fix, by the id their
 * thread shows. A thumb up on one goes to nobody, and a thumb down reaches a worker
 * that might be fixing it. A thumb up on any other finding tells the worker to fix it.
 */
handed_back: Array<string>, 
/**
 * Each submission that gave a verdict on the round or sent one of its comments. A
 * comment that none names is still pending.
 */
submissions: Array<Submission>, 
/**
 * The comments still pending on an earlier round, which a submission of this round
 * sends with its own. The diff has no row for them: their lines are counted in the
 * round each was made on.
 */
pending_before: Array<Comment>, 
/**
 * The notes of earlier rounds that no verifier judged. A later round doesn't record
 * a note again, so they're listed here for the engineer. The diff has no row for
 * them: their lines are those of the round each was recorded in.
 */
notes_before: Array<Thread>, 
/**
 * The comments and the findings the next submission sends a mark on, by id, on this
 * round or any other.
 */
marks_to_send: Array<string>, 
/**
 * The comments and the findings the next submission sends a follow-up on, by id, on
 * this round or any other.
 */
follow_ups_to_send: Array<string>, 
/**
 * The submissions that wait for a blocked worker, by id. The space's watcher sends
 * each once the worker isn't blocked.
 */
waiting: Array<string>, 
/**
 * What became of each submission of the review that waited for a blocked worker and
 * waits no longer: the worker the watcher sent it to, or the run that ended.
 */
waited: Array<Waited>, 
/**
 * The worker's answers in each thread of an earlier round that a submission of this
 * round carried a comment, a mark, a follow-up, or a held change on. This round's
 * own answers are in `replies` and `threads`.
 */
replies_before: Array<RepliesBefore>, };

export type DiffFile = { status: FileStatus, 
/**
 * Whether git treats the file as binary, so it has no rows.
 */
binary: boolean, 
/**
 * Whether the rows hold every line of the file, because the command was asked to
 * expand it. A surface then folds the lines far from a change itself.
 */
whole: boolean, 
/**
 * Whether the rows were left out because the round's diff is large. A surface asks
 * for them with `--rows <path>` when it shows the file.
 */
held: boolean, 
/**
 * Whether the file is held though it was asked for, because the rows of the files
 * asked for weigh more than a surface can take. Asking again gives the same answer.
 */
too_large: boolean, 
/**
 * What the file's added and removed lines are, as a short string. It's the same
 * whether or not the rows are here, so a surface can tell that a later round changed
 * the file again.
 */
digest: string, rows: Array<DiffRow>, path: string, 
/**
 * The path it had before, when it was renamed.
 */
old_path: string | null, 
/**
 * The lines added. `None` for a file git treats as binary.
 */
added: number | null, 
/**
 * The lines removed. `None` for a file git treats as binary.
 */
deleted: number | null, };

export type FileStatus = "added" | "deleted" | "renamed" | "modified";

export type DiffRow = { kind: RowKind, 
/**
 * The line's number in the base, counted from 1. An added line has none.
 */
old: number | null, 
/**
 * The line's number in the round's snapshot. A removed line has none.
 */
new: number | null, 
/**
 * The line without its marker.
 */
text: string, 
/**
 * The findings on this line, by the id each one's thread shows.
 */
threads?: Array<string>, 
/**
 * The engineer's comments on this line, by id.
 */
comments?: Array<string>, };

export type RowKind = "hunk" | "context" | "added" | "removed" | "note";

export type Thread = { 
/**
 * The finding the thread shows: the most serious on its line.
 */
finding: Finding, verdict: FindingVerdict, votes: Array<Vote>, 
/**
 * The other findings on the same line, which this one stands for.
 */
merged: Array<string>, 
/**
 * What the worker said of the thread's findings, the earliest first.
 */
replies: Array<Reply>, };

export type Finding = { 
/**
 * `F1`, `F2`, and so on, counted across the review's rounds.
 */
id: string, 
/**
 * The round whose snapshot it was read in.
 */
round: number, at: number, 
/**
 * Written as `reader` before a reviewer had a name of its own.
 */
reviewer: Reviewer, file: string, 
/**
 * The first line it's about, counted from 1 in the round's snapshot.
 */
line: number, 
/**
 * The last line it's about.
 */
end_line: number, severity: Severity, summary: string, 
/**
 * What goes wrong, for whom, from the code as written.
 */
failure_scenario: string, 
/**
 * What the reviewer read to try to disprove it.
 */
evidence: string | null, 
/**
 * Other places with the same defect, as `file:line`.
 */
instances: Array<string>, 
/**
 * The lines it's about, as the snapshot holds them. Heelr reads them, so a reviewer
 * can't quote code that isn't there.
 */
code: string, 
/**
 * What makes it the same finding in a later round: the file, and the code with its
 * white space collapsed.
 */
key: string, };

export type Reviewer = string;

export type Severity = "note" | "consider" | "should" | "must";

export type FindingVerdict = "confirmed" | "pre-existing" | "rejected" | "unverified";

export type Vote = { finding: string, at: number, 
/**
 * Whether the failure can happen from the code as written.
 */
real: boolean, reason: string, 
/**
 * Whether the defect was there before the review's base.
 */
pre_existing: boolean, };

export type Reply = { 
/**
 * The finding or the comment it answers, by id: `F1` or `C1`. A log written before
 * a comment could be answered calls it `finding`.
 */
on: string, at: number, proposes: Proposal, 
/**
 * What the worker changed, or why it changed nothing.
 */
note: string, };

export type Proposal = "fixed" | "wontfix" | "answered" | "will-change";

export type LatestMark = { 
/**
 * The comment or the finding whose thread it's in, by id: `C1` or `F1`. It marks
 * the worker's latest answer there, or the finding itself while the worker hasn't
 * answered it.
 */
on: string, at: number, mark: Mark, 
/**
 * Whether a submission sends it to the worker: a thumb down or a question mark, and
 * a thumb up on a finding the worker hasn't answered and wasn't handed to fix, which
 * tells the worker to fix it. Any other thumb up goes to nobody.
 */
goes: boolean, 
/**
 * The submission that sent it to the worker, by id. None for a mark that goes to
 * nobody, and for one the next submission still has to send.
 */
sent: string | null, 
/**
 * Whether a follow-up that `heelr review follow-up --now` sent at once took it to
 * the worker, so no submission sends it.
 */
asked: boolean, };

export type Mark = "up" | "down" | "question";

export type FollowUp = { 
/**
 * The comment or the finding whose thread it's in, by id: `C1` or `F1`.
 */
on: string, at: number, body: string, 
/**
 * Whether it went to the worker at once.
 */
asked: boolean, 
/**
 * The submission that sent it to the worker, by id. None for one that went at
 * once, and for one the next submission still has to send.
 */
sent: string | null, 
/**
 * How many of the worker's answers in the thread came before it. The worker has
 * answered it once the thread has more answers than that. A pending one counts every
 * answer, because its submission puts it after them.
 */
after: number, };

export type Comment = { 
/**
 * `C1`, `C2`, and so on, counted across the review's rounds.
 */
id: string, 
/**
 * The round it was made on.
 */
round: number, at: number, 
/**
 * The file it's about. A comment on the round as a whole has none.
 */
file: string | null, side: Side, 
/**
 * The first line it's about, counted from 1 on its side. A comment on a file has
 * none.
 */
line: number | null, 
/**
 * The last line it's about.
 */
end_line: number | null, body: string, 
/**
 * The lines it's about, as its side's commit holds them.
 */
code: string | null, 
/**
 * Whether it's a question that `heelr review ask` sent the worker at once. No
 * submission sends one.
 */
asked?: boolean, };

export type Side = "old" | "new";

export type Submission = { 
/**
 * `S1`, `S2`, and so on, counted across the review's rounds.
 */
id: string, 
/**
 * The round the verdict is on.
 */
round: number, at: number, verdict: SubmitVerdict, 
/**
 * What the engineer says about the round as a whole.
 */
body: string | null, 
/**
 * The comments that went with it, by id: each one pending on this round or an
 * earlier one, which no submission had sent.
 */
comments: Array<string>, 
/**
 * The comments and the findings whose thread the engineer marked with a thumb down
 * or a question mark, which went to the worker with it, by id. A log written before
 * a mark could go has none.
 */
marks: Array<string>, 
/**
 * The comments and the findings whose thread the engineer followed up on, by id: each
 * one with a pending follow-up, which went to the worker with it. A log written before
 * a thread could have a follow-up has none.
 */
follow_ups: Array<string>, 
/**
 * The comments and the findings with a change the worker had agreed to make and held
 * for this submission, by id. A verdict that asks for changes has the worker make
 * them, and any other lets them go.
 */
agreed: Array<string>, };

export type SubmitVerdict = "request-changes" | "comment" | "approve";

export type Waited = { 
/**
 * The submission's id, such as `S1`.
 */
submission: string, 
/**
 * The worker the watcher sent it to, and whether its line reached it. `None` when
 * its run ended first, and in a log written before the watcher recorded the worker.
 */
sent: Sent | null, 
/**
 * The run that `heelr run done` ended while the submission waited, so nobody was
 * sent it.
 */
ended: string | null, };

export type RepliesBefore = { 
/**
 * The thread's ids: a comment's, or a finding's and those of the findings merged
 * into it.
 */
ids: Array<string>, 
/**
 * What the worker answered in the thread, the earliest first.
 */
replies: Array<Reply>, };

export type Commented = { schema: number, 
/**
 * `C1`, `C2`, and so on, counted across the review's rounds.
 */
id: string, 
/**
 * The round it was made on.
 */
round: number, at: number, 
/**
 * The file it's about. A comment on the round as a whole has none.
 */
file: string | null, side: Side, 
/**
 * The first line it's about, counted from 1 on its side. A comment on a file has
 * none.
 */
line: number | null, 
/**
 * The last line it's about.
 */
end_line: number | null, body: string, 
/**
 * The lines it's about, as its side's commit holds them.
 */
code: string | null, 
/**
 * Whether it's a question that `heelr review ask` sent the worker at once. No
 * submission sends one.
 */
asked?: boolean, };

export type Asked = { schema: number, worktree: string, 
/**
 * The file the worker reads.
 */
path: string, 
/**
 * The worker that was sent the file.
 */
sent: Sent, 
/**
 * `C1`, `C2`, and so on, counted across the review's rounds.
 */
id: string, 
/**
 * The round it was made on.
 */
round: number, at: number, 
/**
 * The file it's about. A comment on the round as a whole has none.
 */
file: string | null, side: Side, 
/**
 * The first line it's about, counted from 1 on its side. A comment on a file has
 * none.
 */
line: number | null, 
/**
 * The last line it's about.
 */
end_line: number | null, body: string, 
/**
 * The lines it's about, as its side's commit holds them.
 */
code: string | null, 
/**
 * Whether it's a question that `heelr review ask` sent the worker at once. No
 * submission sends one.
 */
asked?: boolean, };

export type Submitted = { schema: number, worktree: string, 
/**
 * The file a worker reads. An approval that says nothing has none.
 */
path: string | null, 
/**
 * The worker that was sent the file. `None` when there's no file, or no run was
 * delivered in the worktree.
 */
sent: Sent | null, 
/**
 * The worker the submission waits for, because it's blocked. `None` when the
 * submission went, or had nobody to go to.
 */
waits: Waits | null, 
/**
 * The submission that already gave this verdict on the round, such as `S1`, when one
 * did. The verdict was news of the run then, so only what this one sends is news.
 */
repeats: string | null, 
/**
 * Whether the space's drover was labelled with the verdict, so the watcher tells it at
 * once. `None` when the submission recorded no verdict for the watcher.
 */
drover_label: DroverLabel | null, 
/**
 * `S1`, `S2`, and so on, counted across the review's rounds.
 */
id: string, 
/**
 * The round the verdict is on.
 */
round: number, at: number, verdict: SubmitVerdict, 
/**
 * What the engineer says about the round as a whole.
 */
body: string | null, 
/**
 * The comments that went with it, by id: each one pending on this round or an
 * earlier one, which no submission had sent.
 */
comments: Array<string>, 
/**
 * The comments and the findings whose thread the engineer marked with a thumb down
 * or a question mark, which went to the worker with it, by id. A log written before
 * a mark could go has none.
 */
marks: Array<string>, 
/**
 * The comments and the findings whose thread the engineer followed up on, by id: each
 * one with a pending follow-up, which went to the worker with it. A log written before
 * a thread could have a follow-up has none.
 */
follow_ups: Array<string>, 
/**
 * The comments and the findings with a change the worker had agreed to make and held
 * for this submission, by id. A verdict that asks for changes has the worker make
 * them, and any other lets them go.
 */
agreed: Array<string>, };

export type DroverLabel = { "outcome": "labelled", address: string, } | { "outcome": "no-drover" } | { "outcome": "failed", reason: string, };

export type Sent = { run: string, 
/**
 * The worker's terminal.
 */
address: string, reached: Reached, 
/**
 * Whether the parcel's line reached the worker. When it didn't, the worker Heelr
 * started is still running, and its screen says what it's waiting for.
 */
line_sent: boolean, reason: string | null, };

export type Waits = { run: string, 
/**
 * The worker's terminal.
 */
address: string, 
/**
 * Whether the space has a watcher, which sends the submission once the worker isn't
 * blocked.
 */
watched: boolean, };

export type Reached = "live" | "resumed" | "fresh";
