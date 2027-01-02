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
reflect: ReflectOutlook | null, 
/**
 * Why the space couldn't be read, in an entry of `heelr status --all`. `space_name` is
 * then still given when a terminal has it, and `state` is `down` even for a live space.
 */
error: string | null, };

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
 * The run whose review a reviewer or a verifier works on. Only [`report`] sets it.
 */
reviews: string | null, 
/**
 * What the worker last reported about its run with `heelr run status`.
 */
progress: Progress | null, 
/**
 * The run's latest news, or `changes-requested` until it's settled. It can be of an earlier
 * terminal of the run, and an `approved` one then counts only while its delivery stands. `ready`
 * is None while the worker has a change to make.
 */
review_news: Told | null, 
/**
 * Where the review of a worker's run stands, as its pane's header says it. None without a
 * review, or when it can't be read. Only [`report`] sets it.
 */
review_line: string | null, 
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

export type AllStatus = { schema: number, 
/**
 * Each space, by id.
 */
spaces: Array<StatusReport>, };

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
 * Whether `heelr run start` made this record. A worker's own status can say `started` too.
 */
starts?: boolean, 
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

export type RunBrief = { run: string, 
/**
 * The path `heelr state --file` takes for it.
 */
path: string, 
/**
 * When the run last started, in milliseconds since the Unix epoch, which is when the
 * brief was copied. Null when the space no longer holds the record of it.
 */
started: number | null, };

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
 * engineer hasn't submitted, it's when they said the earliest of it. For a review that
 * hasn't started, it's when the run was delivered.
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
 * Whether the run's worktree has no review round, so there's no review to open.
 */
no_review: boolean, };

export type Why = "no-drover" | "paused" | "untold" | "needs-you" | "failed" | "turn-ended" | "not-reviewed" | "ready" | "not-submitted";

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
 * `hc-machines`, `cli-reach`, `mods`, `review-mod`, `reavr-mod`, `layout`, `agent`,
 * `cli-commit`, `templates`, `limits`, `draft-wait`, `space`, `skills`, `herds`,
 * `watchers`, or `demo`.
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

export type NewsKind = "ready" | "reviewing" | "review-stopped" | "turn-ended" | "needs-you" | "failed" | "working-again" | "approved" | "confirmed-late" | "unsettled" | "changes-requested" | "work-sent" | "done" | "drover-ended" | "setting";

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
 * The demos that ended and were kept, by when each started. Everything kept of one goes.
 */
demos: Array<number>, 
/**
 * What each of those spaces and demos holds of learnings, which goes with it. One with no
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
 * When the demo started. `None` for a space that has closed.
 */
demo: number | null, 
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
 * When the demo started. `None` for a space that has closed.
 */
demo: number | null, 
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

export type Route = { schema: number, space: string, title: string, 
/**
 * What the space is for.
 */
about: string, 
/**
 * The branch the space's work merges into.
 */
base: string, 
/**
 * The id of the step that's next.
 */
next: string | null, 
/**
 * How far the route has got, in plain English.
 */
position: string, steps: Array<RouteStep>, 
/**
 * Branch health, which isn't built.
 */
health: null, };

export type RouteStep = { id: string, title: string, 
/**
 * Who moves the step next. `None` for one that hasn't started.
 */
marker: RouteMarker | null, 
/**
 * The run that works on it.
 */
run: string | null, 
/**
 * What has to be true for the engineer to approve it.
 */
done_when: string | null, 
/**
 * The stage of the playbook it belongs to.
 */
stage: string | null, approved: RouteApproved | null, };

export type RouteMarker = "active" | "ready" | "blocked" | "done";

export type RouteApproved = { 
/**
 * The git tree of the work.
 */
tree: string, 
/**
 * When it was written, in UTC, as `2026-12-11T04:12:09Z`.
 */
at: string, };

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
 * The values the setting is one of, empty for one that takes any value of its kind.
 */
choices: Array<string>, 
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
worktree: string, 
/**
 * The pull request the review is of. Null for a run's review.
 */
pull: PullRequest | null, 
/**
 * The pull request's description as of this round, as its author wrote it. Null for a run's
 * review, and for a round last opened before Heelr kept one.
 */
description: string | null, 
/**
 * What GitHub said of the pull request since its latest round, whichever round this is. Null
 * for a run's review.
 */
pushes: PullPushes | null, 
/**
 * The brief of the run the round reviews. Null for a pull request's review, a round no run
 * was delivered for, and a brief that's gone or that a start after the delivery wrote over.
 */
brief: RunBrief | null, round: number, 
/**
 * Every round of the review, the oldest first.
 */
rounds: Array<RoundSummary>, 
/**
 * The commit the diff compares with: the newest one the branch merged in from a base
 * branch, when it leaves out all that merges brought in, or the review's base.
 */
base: string, 
/**
 * `base` again when it's a commit the branch merged in, for a surface to name on an old
 * line. Null when it's the review's base.
 */
old_commit: string | null, 
/**
 * Why the diff can still hold work merged in from a base branch, and leave out a file the
 * run put back. Null when it can't.
 */
merged_note: string | null, 
/**
 * The new files held back from the round or since it opened, and the command that adds one,
 * as one text. Null when none is held back.
 */
held_back_note: string | null, 
/**
 * The commit that holds the worktree as the round froze it.
 */
snapshot: string, files: Array<DiffFile>, 
/**
 * The round's own threads, and each earlier one that isn't over, or that the drover left and
 * the engineer hasn't decided.
 */
threads: Array<Thread>, 
/**
 * The reviewers Heelr started for the round that haven't said they're done, so the
 * round's findings aren't all in yet.
 */
reading: Array<Reviewer>, 
/**
 * The reviewers of the round whose terminal ended before they finished it, so nobody reads it
 * for them. `Diff::ask` moves them here from `reading`.
 */
ended: Array<Reviewer>, 
/**
 * The reviewers that read the round and said they're done, in the order the round
 * started them.
 */
read_by: Array<Reviewer>, 
/**
 * The round's threads on a line or a file the diff doesn't show, by id. An earlier
 * round's thread is on no row, because its lines are counted in its own round.
 */
unplaced: Array<string>, 
/**
 * What came after the review's latest round, whichever round this is. Null when nothing did.
 */
after: AfterRound | null, 
/**
 * Where the review stands, whichever round this is.
 */
standing: ReviewStanding, 
/**
 * What finishing the review now would send, whichever round this is.
 */
finish: FinishList, 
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
 * How a surface lays the diff out when it opens: what `review.layout` is here.
 */
layout: string, 
/**
 * The colours a surface draws added and removed lines in: what `review.colours` is here.
 */
colours: string, 
/**
 * Why the settings can't be read, and what the diff uses the default of: the rounds, or
 * in a demo with real agents perhaps only the layout and colours. Null when they can be read.
 */
settings_error: string | null, };

export type PullRequest = { 
/**
 * The repository, as `owner/repository`.
 */
repository: string, number: number, url: string, title: string, author: string, 
/**
 * The branch it merges into.
 */
base: string, 
/**
 * The branch it comes from, which might be deleted.
 */
head: string, 
/**
 * Whether it comes from another repository.
 */
fork: boolean, };

export type PullPushes = { 
/**
 * When GitHub was last asked, in milliseconds since the Unix epoch.
 */
asked: number, 
/**
 * When to ask again. Null when nothing asks until the pull request is opened again.
 */
next: number | null, 
/**
 * How the pull request ended. Null while it's open.
 */
over: "merged" | "closed" | null, 
/**
 * The push that the latest round lacks. Null when there's none.
 */
new: Pushed | null, 
/**
 * Why the last check failed, or why there are no more. Null when it went well.
 */
why: string | null, 
/**
 * When the checks were last read. Null when they never were since the link was opened.
 */
read_at: number | null, 
/**
 * The checks of the latest round's commit. Null until they're read, and when they can't be.
 */
checks: Checks | null, 
/**
 * Why the checks couldn't be read, when the pull request could.
 */
checks_why: string | null, };

export type Checks = { list: Array<Check>, 
/**
 * Whether GitHub has more than the 100 that Heelr reads.
 */
more: boolean, };

export type Check = { name: string, 
/**
 * Its workflow and the event that started it, such as `CI (push)`.
 */
workflow: string | null, state: "failed" | "running" | "unknown" | "passed" | "skipped", 
/**
 * The state in words, or as GitHub names one that Heelr doesn't know.
 */
says: string, 
/**
 * The address of its page, as a stranger gave it.
 */
url: string | null, 
/**
 * The first step that failed, in a check that did.
 */
step: string | null, 
/**
 * How many steps failed after that one.
 */
more_steps: number, 
/**
 * What the check says of itself, unless that's only an exit code.
 */
message: string | null, };

export type Pushed = { 
/**
 * How many commits it added. Null when only a fetch could tell.
 */
commits: number | null, 
/**
 * Whether it replaced commits, which a force-push does.
 */
forced: boolean, };

export type AfterRound = { round: number, 
/**
 * What came after in words, such as `2 commits and uncommitted changes`. It's `no change` when
 * only `fixed` did, and `work git can't read` when git couldn't compare the work.
 */
work: string, 
/**
 * The threads the worker says it fixed since, by id.
 */
fixed: Array<string>, };

export type RoundSummary = { 
/**
 * Counted from 1.
 */
n: number, 
/**
 * The files its change holds. Null for a round opened before Heelr recorded it.
 */
files: number | null, 
/**
 * How many more lines its change adds and removes than the round before's. Null for
 * round 1, and when either round has no size.
 */
grew: number | null, 
/**
 * The threads its reviewers started, by how much each matters.
 */
must: number, should: number, consider: number, note: number, 
/**
 * Whether every reviewer read the round and none found anything. False while one reads.
 */
found_nothing: boolean, 
/**
 * The threads the engineer started.
 */
comments: number, 
/**
 * The threads the worker fixed.
 */
fixed: number, 
/**
 * The threads that are over with no fix: left as they are, answered, or not real.
 */
no_fix: number, 
/**
 * The findings the worker marked fixed with nobody asking.
 */
marked: number, 
/**
 * The threads that still wait for the engineer or the worker.
 */
open: number, 
/**
 * The commits it brought. Null for a round opened before Heelr recorded them.
 */
commits: RoundCommits | null, };

export type RoundCommits = { count: number, 
/**
 * Whether the branch was rewritten since the round before, as by a rebase or an amend. The
 * commits are then those it hadn't held.
 */
rewritten: boolean, 
/**
 * Whether the round froze work that no commit holds.
 */
uncommitted: boolean, 
/**
 * How many git no longer has.
 */
gone: number, 
/**
 * The commits, newest first. A diff lists none for a round after its own, and stops at a
 * most over all its rounds, so there can be fewer than `count`.
 */
listed: Array<Commit>, };

export type Commit = { id: string, 
/**
 * What its author wrote.
 */
message: string, 
/**
 * Whether the message goes on.
 */
cut: boolean, };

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
digest: string, 
/**
 * How many lines the snapshot's file has, which bounds the numbers a gap can show.
 * `None` for an added, a deleted, or a binary file.
 */
lines: number | null, rows: Array<DiffRow>, path: string, 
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
 * The threads on this line, by id.
 */
threads?: Array<string>, };

export type RowKind = "hunk" | "context" | "added" | "removed" | "note";

export type Thread = { 
/**
 * `C1` or `F1`.
 */
id: string, 
/**
 * Who it's from: `you`, or the reviewer.
 */
from: string, round: number, 
/**
 * The file it's on. A thread on the overview has none.
 */
file: string | null, side: Side, 
/**
 * The first line it's on. A thread on a whole file has none.
 */
line: number | null, end_line: number | null, 
/**
 * What it says: a finding's summary, or a comment's body.
 */
claim: string, 
/**
 * The change the worker suggests, until it's made.
 */
suggests: string | null, group: ThreadGroup, 
/**
 * The group in words that name what happened.
 */
state: string, decision: Made | null, 
/**
 * Whether a question in it has no answer yet.
 */
asking: boolean, 
/**
 * Whether the worker answered the engineer, who hasn't opened the answer.
 */
unopened: boolean, said: Array<ThreadTurn>, 
/**
 * Whether the worker has it to fix, whatever decision waits to be sent.
 */
owed: boolean, 
/**
 * The finding it starts with, with its verifiers' answers.
 */
finding: Judged | null, 
/**
 * The comment it starts with.
 */
comment: Comment | null, };

export type ThreadGroup = "decide" | "sending" | "marked" | "waiting" | "settled";

export type ThreadTurn = { who: Who, 
/**
 * What they did, to go after who they are, such as ``replied `fixed` ``.
 */
did: string, 
/**
 * Their words. A decision with no note has none.
 */
body: string, at: number, };

export type Who = "engineer" | "drover" | "worker";

export type Made = { sent: string | null, 
/**
 * The thread, by id: `C1` or `F1`.
 */
on: string, at: number, action: Action, 
/**
 * What the engineer adds.
 */
note: string | null, 
/**
 * What to stop raising in this run, in the engineer's words.
 */
kind: string | null, 
/**
 * How the drover recorded it, quoting the engineer in `note`. None for one the engineer
 * made in the review.
 */
relayed?: Relayed, };

export type Decision = { 
/**
 * The thread, by id: `C1` or `F1`.
 */
on: string, at: number, action: Action, 
/**
 * What the engineer adds.
 */
note: string | null, 
/**
 * What to stop raising in this run, in the engineer's words.
 */
kind: string | null, 
/**
 * How the drover recorded it, quoting the engineer in `note`. None for one the engineer
 * made in the review.
 */
relayed?: Relayed, };

export type Relayed = { 
/**
 * The review's latest round when it was recorded.
 */
round: number, 
/**
 * Whether the drover gives it to the worker itself.
 */
passed_on: boolean, };

export type Action = "fix" | "leave";

export type Judged = { 
/**
 * The finding the thread shows: the most serious of its own.
 */
finding: Finding, verdict: FindingVerdict, votes: Array<Vote>, 
/**
 * The thread's other findings, which this one stands for.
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

export type FindingVerdict = "confirmed" | "pre-existing" | "rejected" | "cant-tell" | "unverified";

export type Vote = { finding: string, at: number, 
/**
 * Whether the failure can happen from the code as written.
 */
real: boolean, 
/**
 * Whether the code can't say, so `real` says nothing. `reason` is then what would settle it.
 */
unsure: boolean, reason: string, 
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
end_line: number | null, 
/**
 * The commit an old side's lines are counted in, when it's one the branch merged in and
 * not the review's base.
 */
old_commit?: string, body: string, 
/**
 * The lines it's about, as its side's commit holds them.
 */
code: string | null, 
/**
 * Whether it's a question that `heelr review ask` sent the worker at once. No
 * submission sends one.
 */
asked?: boolean, 
/**
 * What it asks of the change. A question asks nothing until it's decided.
 */
action?: Action, 
/**
 * What to stop raising in this run, on one that leaves something as it is.
 */
kind?: string, };

export type Side = "old" | "new";

export type FinishList = { schema: number, round: number, groups: Array<FinishGroup>, 
/**
 * What isn't over in the round, one sentence each. They warn, and refuse nothing.
 */
warnings: Array<string>, 
/**
 * None once the round is approved and nothing waits to be sent.
 */
button: FinishButton | null, 
/**
 * What the button leads to, or why there's none.
 */
outcome: string, 
/**
 * What the list says, as a short string that differs when any of it does. It leaves
 * out the warnings, so a reviewer that finishes doesn't refuse a list you read.
 */
stamp: string, };

export type FinishGroup = { to: Destination, title: string, items: Array<FinishItem>, };

export type Destination = "author" | "you" | "not-included";

export type FinishItem = { id: string, 
/**
 * What goes, such as `Fix it`, or why it doesn't, such as `undecided: not verified`.
 */
what: string, 
/**
 * What the thread says, on one line.
 */
claim: string, place: string, 
/**
 * What the engineer adds, or what to stop raising.
 */
note: string | null, 
/**
 * Whether the drover recorded it, so `note` is its quote of the engineer.
 */
relayed: boolean, };

export type FinishButton = { 
/**
 * Whether it approves the round. Otherwise it sends the fixes.
 */
approves: boolean, label: string, 
/**
 * What the worker still has to do, when approving now takes `--anyway`. The stamp leaves it
 * out, because `heelr review approve` asks again.
 */
owed: string | null, };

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

export type OpenedPull = { schema: number, 
/**
 * The latest round.
 */
round: number, 
/**
 * Whether this opened the round, because the pull request is new or was pushed to.
 */
new_round: boolean, key: string, 
/**
 * The checkout, which is where its review is read.
 */
folder: string, 
/**
 * When it was last opened, in milliseconds since the Unix epoch.
 */
at: number, 
/**
 * The repository, as `owner/repository`.
 */
repository: string, number: number, url: string, title: string, author: string, 
/**
 * The branch it merges into.
 */
base: string, 
/**
 * The branch it comes from, which might be deleted.
 */
head: string, 
/**
 * Whether it comes from another repository.
 */
fork: boolean, };

export type Which = { schema: number, 
/**
 * The repository a number alone is in, as `owner/repository`.
 */
repository: string | null, 
/**
 * The page of the pull request that was typed, when one was.
 */
url: string | null, 
/**
 * Whether what was typed names no owner, so `repository` decides what it opens.
 */
needs_repository: boolean, };

export type ListedPulls = { schema: number, pulls: Array<ListedPull>, };

export type ListedPull = { 
/**
 * How many comments the engineer wrote.
 */
comments: number, key: string, 
/**
 * The checkout, which is where its review is read.
 */
folder: string, 
/**
 * When it was last opened, in milliseconds since the Unix epoch.
 */
at: number, 
/**
 * The repository, as `owner/repository`.
 */
repository: string, number: number, url: string, title: string, author: string, 
/**
 * The branch it merges into.
 */
base: string, 
/**
 * The branch it comes from, which might be deleted.
 */
head: string, 
/**
 * Whether it comes from another repository.
 */
fork: boolean, };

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
end_line: number | null, 
/**
 * The commit an old side's lines are counted in, when it's one the branch merged in and
 * not the review's base.
 */
old_commit?: string, body: string, 
/**
 * The lines it's about, as its side's commit holds them.
 */
code: string | null, 
/**
 * Whether it's a question that `heelr review ask` sent the worker at once. No
 * submission sends one.
 */
asked?: boolean, 
/**
 * What it asks of the change. A question asks nothing until it's decided.
 */
action?: Action, 
/**
 * What to stop raising in this run, on one that leaves something as it is.
 */
kind?: string, };

export type Asked = { schema: number, worktree: string, 
/**
 * The thread the question is in, by id: a new comment's, or the one it was asked in.
 */
id: string, body: string, 
/**
 * The file the worker reads.
 */
path: string, 
/**
 * The worker that was sent the file.
 */
sent: Sent, };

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
 * Whether the space's drover was labelled with the submission, so the watcher tells it at
 * once. `None` when there was nothing to tell the watcher.
 */
drover_label: DroverLabel | null, 
/**
 * `S1`, `S2`, and so on, counted across the review's rounds.
 */
id: string, round: number, at: number, 
/**
 * An older log names it `verdict`.
 */
finish: Finish, 
/**
 * The comments that went with it, by id.
 */
comments: Array<string>, 
/**
 * The threads whose decision went with it, by id.
 */
decisions: Array<string>, };

export type Submission = { 
/**
 * `S1`, `S2`, and so on, counted across the review's rounds.
 */
id: string, round: number, at: number, 
/**
 * An older log names it `verdict`.
 */
finish: Finish, 
/**
 * The comments that went with it, by id.
 */
comments: Array<string>, 
/**
 * The threads whose decision went with it, by id.
 */
decisions: Array<string>, };

export type Finish = "send" | "approve" | "comment";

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
