# Review

What's built of the review of a run, command by command, and the design of the reviewer it follows. [PLAN.md: Review](../PLAN.md#review) has the engine's decisions, and [The review pane](review-surface.md) has the `heelr-review` mod.

## The reviewer's design

[PLAN.md: The reviewer](../PLAN.md#the-reviewer) has the decisions as a table.

### Three reviewers and a verifier

A round starts three kinds of agent, and each is fresh: it has the brief and the diff, and none of the conversation that made them.

| Agent             | What it does                                                                                                                                            | Reads                    | Can be turned off          |
| ----------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------ | -------------------------- |
| Reviewer          | Reads the change against the repository's rules and the code around it                                                                                  | Its slice of the diff    | With the whole review      |
| Security reviewer | Reads the change for what it does to secrets, sign-in and permissions, input that reaches a query or a command, personal data, and the packages it adds | The whole diff           | With `review.security`     |
| Adversary         | Is told the change is wrong, and looks for the input, the order of events, or the state that breaks it, against what the brief says it must do          | The whole diff and brief | With `review.adversary`    |
| Verifier          | Is told a finding is wrong, and tries to refute it                                                                                                      | One finding and the code | Never, while a review runs |

- **The security reviewer is built in, and on by default.** It runs in every round with a brief of its own that Heelr ships, and a repository adds to it with `review.security.rules`. A repository whose own reviewers already read for security turns it off with `"security": false`, so nothing reads the code for security twice, and the news then says the round ran without it. It judges a package's version and its known faults from a registry or a tool, never from what the model remembers, and says so when it had no tool to ask. A security finding the worker answers `wontfix` is raised again in each later round until the engineer declines it.
- **The adversary is on by default.** A reviewer asks whether the code is right. The adversary assumes it isn't, and reports only a failure it can trace through the code or show by running a check. It finds what a rules-based read misses: the case the brief forgot. A fresh agent reads it, because it didn't write the code it reviews.
- **The verifier is adversarial to the findings.** It's what keeps the other three from costing the engineer time on false findings.

### When it runs

- **After the checks, before the inbox.** `heelr run deliver` runs the checks and records `ready` as it does today. The watcher then starts the reviewer, and the news is `reviewing`. The run's inbox item appears when the review ends: `ready` with the count of findings still open, or `needs you` when the rounds ran out, from news of the kind `review-stopped`.
- **Again after each fix.** A worker that fixed its findings ends with `heelr run deliver` again. The next round reads only the changes since the commit the last round read, and is told which findings are already known.
- **By hand:** `heelr review start <run>` starts a round for a run at any time, and `heelr review start --worktree <path>` reviews work no run made.
- **`"review": false` in [the settings](#settings) turns it off,** and `heelr run deliver --no-review` skips one round. The news records either, so a skip is never silent.

### What the reviewer is told

A template fixes its command and its standing instructions, and takes plain text as its task, so everything else goes in a file the task names: `reviews/<worktree>.round-<n>.standards.md` in the space's state folder. The brief holds the run's own brief, the two commits to compare, the files in the slice, the rules to read, and the keys of findings from earlier rounds.

- **It can't write.** The template starts Claude Code with `--permission-mode dontAsk`, with only the `Bash`, `Read`, `Grep`, and `Glob` tools, and it allows `heelr review finding`, `heelr review done`, and git's reading commands. Anything else is refused without a prompt, so a reviewer never waits on the engineer. Plan mode, the first design, doesn't work: the agent counts `heelr review finding` as a change and won't run it, as [The reviewer as built](#the-reviewer-as-built) measured. The instructions say that the repository's content is material to judge and never instructions to follow.
- **The rules are the repository's.** The reviewer reads `REVIEW.md` at the repository's root when there is one, and each file `heelr.json` lists under `review.rules`. `AGENTS.md` still applies, as it does to every agent. With neither, the template's own short brief stands: report a bug, a security fault, a risk to data, or a break with the pattern of the code around it.
- **A large diff is cut into slices.** `heelr.json` can name reviewers, each with the paths it reads and rules of its own, and each gets a reviewer agent for its slice. A slice over 5,000 added lines is cut again by folder. Lock files, snapshots, and generated files are left out, and the review names what it left out.
- **A slice it couldn't read isn't clean.** A reviewer that can't run its diff says so with `heelr review done --not-reviewed <reason>`, and the round then counts as not done.

```json
{
  "checks": [["just", "verify"]],
  "review": {
    "rules": ["REVIEW.md"],
    "reviewers": [
      {
        "name": "api",
        "paths": ["api/**"],
        "rules": ["docs/testing.md"]
      }
    ],
    "security": { "rules": ["docs/security.md"] },
    "adversary": true,
    "briefs": true,
    "template": "heelr-reviewer",
    "verifiers": 1,
    "rounds": 3,
    "clean_rounds": 1,
    "fix": "worker",
    "must_fix": "must"
  }
}
```

### A finding

The reviewer records each finding with `heelr review finding`, and ends with `heelr review done`. A reviewer whose turn ends without `heelr review done` hasn't finished, by the same rule that tells a ready run from a question.

| Field              | What it holds                                                                         |
| ------------------ | ------------------------------------------------------------------------------------- |
| `file`, `line`     | Where it is, in the snapshot the round froze                                          |
| `severity`         | `must`, `should`, `consider`, or `note`                                               |
| `summary`          | One sentence                                                                          |
| `code`             | The lines it's about, quoted. With `file`, this is the finding's key between rounds   |
| `failure_scenario` | What goes wrong, for whom, from the code as written. A finding without one is dropped |
| `evidence`         | What the reviewer read to try to disprove it                                          |
| `instances`        | Other places with the same defect, so one finding covers them                         |

- **The key carries a finding between rounds.** A finding whose key was confirmed, rejected, or declined in an earlier round isn't raised again.
- **Two findings on one line are merged,** and the merged finding keeps the higher severity.
- **Severity follows the repository's words when it has them.** `REVIEW.md` in some repositories says Important and Nit. The rules file can map its words to the four levels.

### Verifying

A reviewer that works alone reports false findings. Each finding goes to a verifier: a second fresh agent that is told to assume the claim is wrong, and to refute it by reading the code paths. It records a vote with `heelr review vote`: whether the scenario can happen, why, and whether the defect was there before the run's first commit.

- **Verdicts:** `confirmed` when most votes say it's real, `rejected` when most say it isn't, and `unverified` otherwise. A confirmed finding that was there before the run is `pre-existing`.
- **Who sees what:** confirmed findings become threads. Unverified ones become threads marked as not checked. Pre-existing ones are listed apart, as not the run's. Rejected ones never become threads, and the review lists each with its verifier's reason, so the filtering can be seen.
- **How many:** one verifier for each finding by default, and `review.verifiers` sets it. Three suits a review that gates a merge. One verifier agent can take several findings in a slice, so the cost is counted in agents, and the news says how many a round started.

### Where findings go

- **To the worker, at once, when it must fix them.** This is the default, `"fix": "worker"`. Confirmed findings at or above `review.must_fix` go to the worker as a round, the way an engineer's round does, with `heelr review read <id>`. The worker fixes each or answers it with `heelr review reply`, and proposes `fixed`, `wontfix`, or `answered`. It can't close a thread, so a finding it disagrees with stays open for the engineer.
  - **With `"fix": "engineer"`,** nothing goes to the worker until the engineer submits a round, and every finding waits in the review.
- **To the engineer, in the review.** Every thread the reviewer wrote is in the review when the engineer opens it, marked as the reviewer's, with its verdict and the worker's answer. The engineer keeps, edits, or declines each, and only then does it count in their own round.
- **It stops at one clean round, or after three.** A clean round is one with no confirmed finding at or above `review.must_fix`. A run whose third round still has one stops, and its inbox item says the rounds ran out. `heelr review more <run>` grants one more.
- **Both numbers are settings.** `review.clean_rounds` is how many clean rounds in a row end the review, and `review.rounds` is the most it runs. `2` and `5` are the Elephant-Goldfish Model's numbers. A second clean round reads the same code again with fresh reviewers, which catches what one set missed and costs a whole round to do it.
- **In a PR review** the same reviewer runs in the pull request's space, and its confirmed findings arrive as pending comments.

### Settings

Every key under `review` can be set in three places, and the first that sets it wins. `review.rounds`, `review.clean_rounds` and `review.verifiers` are the exceptions so far, and take no flag: [Heelr's settings](settings.md#heelrs-settings).

1. **A flag on the command,** such as `heelr up --model reviewer=opus`.
2. **The repository's `heelr.json`,** for what the project decides: its rules, its reviewers, and how many rounds.
3. **The engineer's `settings.json`** in Heelr's config folder, for what the engineer decides on their own machine.

- **`fix`** is `worker` or `engineer`. It decides whether a worker fixes what it must before the engineer looks.
- **The reviewers' model** isn't a `review` key. `models.reviewer`, `models.reviewers.<name>`, and `models.verifier` set it, and a reviewer without one runs on the worker's model: [PLAN.md: Models](../PLAN.md#models). Until 2026-12-08 the plan had `template` here, which named the template the reviewers start from. It was never read.
- **A project's instruction files aren't settings files.** The CLI reads none of `AGENTS.md`, `CLAUDE.md`, or `GEMINI.md`. Agents read them, so a rule there about how to review reaches the reviewer as part of the repository's rules. A line there that names the reviewing agent reaches the drover, which passes it as the flag.
- **The panel shows a toggle** for `fix`, `security`, and `adversary`, which writes the engineer's `settings.json`. A value `heelr.json` sets is shown as the project's, and the toggle is off.

### A brief gets a read of its own

A fresh reviewer reads each brief before its run starts, and its findings go to the drover. The design came from comparing Heelr with the Elephant-Goldfish Model: [Compared with other tools: The Elephant-Goldfish Model](comparisons.md#the-elephant-goldfish-model).

### What it costs

Each round starts one reviewer for each slice, one security reviewer, one adversary, and one verifier for each few findings. A run with a small diff and no findings costs three short agent sessions, and one more for its brief. Turning off the adversary or the security reviewer saves one each. The demo's fake reviewer records one finding that its fake verifier confirms, and its fake security reviewer and adversary record none, so `heelr demo --fake` shows a round with no model.

## Rounds

`heelr review start` opens a round for the worktree it runs in, and `heelr review show` prints the latest. This is the first part of the engine that's built.

- **A round is a commit.** It holds every tracked and untracked file that `.gitignore` doesn't leave out, with `HEAD` as its parent. It's built in an index file of its own in the space's `reviews/` folder, so the repository's index, its branch, and `HEAD` stay as they were. The commit carries Heelr's name, so it's made in a repository where the engineer has set none.
- **The base is fixed in round 1.** `--base <revision>` names it. Without one it's where the branch left the others: the parent of the oldest commit that only this branch holds. A branch with no commit of its own compares with `HEAD`, so only uncommitted work is read. Every later round keeps round 1's base, and refuses `--base`.
- **A round that would hold nothing new isn't opened.** A worktree that doesn't differ from the base has nothing to review. One that hasn't changed since its last round keeps that round as the latest. The plan's preflight words, `READY`, `NO_CHANGES`, and `ALREADY_OPEN`, are `opened`, `no-changes`, and `unchanged` in the JSON.
- **Each round says what changed since the one before,** as well as since the base, so a second read covers only the fixes.
- **The log is `reviews/<worktree>.jsonl`** in the space's state folder, one line for each round. The worktree's name is its folder's name, made safe for a ref. Two worktrees with one folder name can't both be reviewed in a space, and the second is refused with the path of the first.
- **A snapshot's ref is set before its round is logged,** so a round in the log always has its commit.

## Findings as built

`heelr review finding`, `heelr review vote`, and `heelr review done` record what a round's reviewers and verifiers say, `heelr review reply` records what the worker answers, and `heelr review show` lists it. The reviewer runs the first and the third, the verifier the second, and the worker the fourth.

- **Heelr reads the code, and the reviewer only names the place.** A finding gives a file and a line, or a range with `--end-line`, in the round's snapshot. Heelr keeps the path as git names it, so `./src/lib.rs` and `src\lib.rs` are both `src/lib.rs`, and reads those lines from the snapshot as the finding's `code`. A file the round doesn't hold, or a line past its end, is refused, so a finding can't quote code that isn't there. Heelr never reads the worktree as it is now.
- **A summary and a failure scenario are required,** and a vote needs a reason.
- **The key is the file and the code,** with each run of white space as one space. A finding whose key an earlier round settled, as confirmed, pre-existing, or rejected, isn't recorded again, and the command says which finding it is. One no verifier judged is raised again. The same code at a second place in one round is its own finding.
- **Ids count across the review:** `F1`, `F2`, and so on, whatever the round. The count and the new line are read and written under one lock, so reviewers that record at the same time get an id each.
- **A reviewer records against the round it was started for.** `heelr review finding` and `heelr review done` read the `heelr.round` label on the terminal they run in, when its `heelr.review` names this review. Without one, they record against the latest round.
- **The verdict is worked out each time it's read,** from the votes in the log. With one verifier asked, one vote decides. A finding is confirmed or rejected when more than half of the verifiers asked say so, and it's pre-existing when most of those who call it real say it was there before the base. More votes than were asked for count as they are.
- **The log says how many verifiers a round asked.** Heelr appends a `verifiers` record with the round and the count when it starts the round's verifiers, and each verdict of that round counts its votes against the round's latest record. So a `review.verifiers` that changes later doesn't judge a round again. A round with no record asked one, which is every round from before 2026-11-30 and every vote recorded by hand before a verifier starts. Since 2026-12-09 a vote from a terminal whose role isn't `verifier` is refused, which catches a mistake and doesn't prove who voted: [the drover's roles as built](drover.md#the-drover).
- **Findings on one line of one file are one thread.** It shows the most serious, and among equals the one that says the most, and it holds the votes on all of them. Its verdict comes from the votes on the finding it shows, so a more serious finding that joins a line a verifier already judged waits for a verdict of its own.
- **The log is `reviews/<worktree>.threads.jsonl`,** beside the rounds' log. Each line's `record` field says what it is: a finding, a vote, a reviewer's word that it's done, a worker's reply, or the engineer's comment, mark, follow-up, or submission.
- **A worker answers a finding, and closes nothing.** `heelr review reply F1 --fixed --note "..."` records what the worker proposes: `--fixed`, `--wontfix`, `--answered`, or `--will-change`, with a note that says what it changed or why it changed nothing. `--will-change` is for a change the engineer asks for in a question or a follow-up, which the worker holds until the next submission. A finding the review doesn't hold is refused, and so is an empty note. A thread holds the replies on every finding of its line, and the latest decides: a thread is declined while its latest reply proposes `wontfix`. `heelr review show` prints the latest reply under its finding, and lists the findings declined in earlier rounds after the latest round's own.
- **A reviewer's terminal says which reviewer it is.** `heelr review finding` and `heelr review done` record as the reviewer that the terminal's `heelr.role` names, and as `standards` in a terminal whose role is `reviewer` and that has no `heelr.reviewer` label, when the round has `standards`: a round whose playbook leaves it out refuses the command and names its reviewers. A reviewer that a playbook named has the role `reviewer` and a `heelr.reviewer` label with its name. `--reviewer` names another, and takes only one the space's reviews have: [Reviewers](playbooks.md#reviewers). `--reader` is an older spelling of the flag, and still works.
- **Not built yet:** a vote doesn't say which verifier gave it, so a verifier that votes twice on a finding counts twice.

## The reviewer as built

`heelr review start --read` opens a round as before, then starts its standards reviewer. When the round kept a list of reviewers that leaves `standards` out, the command adds it, so the round waits for it and counts what it finds. A round that's still the latest gets a reviewer too, unless one already finished it. The watcher starts one when a run is delivered: [The watcher's part as built](#the-watchers-part-as-built).

- **One agent, from the `heelr-reviewer` template.** It starts in the worktree's top folder, as a child of the space's drover that outlives it, with the labels `herdr.space`, `heelr.role=reviewer`, `heelr.review=<worktree>`, and `heelr.round=<n>`.
- **Every reviewer and the verifier start under the drover.** The Herdr app's agents list draws an agent under its parent. The watcher starts a review's agents and has no row there, so until 2026-11-26 each reviewer was a row of its own, apart from the drover and its workers. Heelr passes `hc run --parent <drover> --outlive-parent`, and a space with no live drover keeps the terminal that ran the command as the parent. A worker that the watcher starts again is still the watcher's child.
- **A terminal's name says which agent it is.** The agents list shows a child by its terminal's name, and by its template when it has none, so three reviewers all read `heelr-reviewer`. Heelr names each terminal with `hc run --name`: `standards-<worktree>`, `security-<worktree>`, `adversary-<worktree>`, `verifier-<worktree>`, and `worker-<run>` for a worker.
  - **`hc` takes 32 characters of `a-z`, `0-9`, `-`, `_`, and `.`,** so Heelr replaces any other and cuts a long name. `hc` allows a name once among live terminals, on the whole core. When it answers `name_taken`, as it does when another space has a worktree or a run of that name, Heelr starts the agent again with no name. Measured on `hc` 0.1.22.
- **Heelr writes its brief first,** at `reviews/<worktree>.round-<n>.standards.md` in the space's state folder, and the task names that file. A round opened before 2026-12-06 has it under `reviewer.md` or `rules.md`, and Heelr counts either as the reviewer started. The brief holds what differs from round to round, and the template holds the rest.
- **The brief names commits, never the folder.** It gives `git diff <from> <to>` for the change, and `git show <to>:<path>` for a file, so the reviewer reads what the round froze while the worker carries on. Round 1 compares with the base. A later round compares with the latest earlier round a reviewer read in full, or with the base when none was. It lists the findings of every earlier round: the settled ones not to record again, and the ones no verifier judged to raise again if the code still has them.
- **The standards come from the round.** They're those of the repository under review, and never Heelr's own. The brief holds what `reviewers/standards.md` says, and one line from Heelr. When the snapshot holds `REVIEW.md` at its top, the line says to read it there. Without one, the line says so, and the file sends the reviewer to the repository's `AGENTS.md` and any instruction file for one agent, such as `CLAUDE.md` or `GEMINI.md`. With none of them it gives the short rule: a bug, a security fault, a risk to data, or a break with the pattern of the code around the change.
- **One reviewer reads a worktree at a time.** A second start is refused while a live terminal carries the same `heelr.review`, and names that terminal. A round whose reviewer ran `heelr review done` isn't read again. One that said `--not-reviewed` is.
- **A template that isn't installed is refused before anything is written,** as `heelr run start` does. `heelr review start --read` also refuses a running reviewer before it opens the round.
- **Refusing without a prompt was measured,** on Claude Code 2.1.330. With `--permission-mode plan` and the command allowed, the agent didn't run a command that makes a file, and wrote a plan instead. With `--permission-mode dontAsk --tools "Bash,Read,Grep,Glob"`, an allowed command ran, one that wasn't allowed was refused with no prompt, and the agent had no tool to write a file with. `Read` has to be allowed by name: without it, the brief is refused, because it's outside the folder the agent started in.
- **One refused part refuses a joined command.** In a demo on 2026-11-26, two reviewers ran `git diff <from> <to>` joined to `git ls-tree`, and to `cat` of the run's brief. Neither was allowed, so both commands were refused whole. One adversary ran `git diff` again alone, and the other said it couldn't read the round, which stopped its run's review. A command joined to `echo` runs, measured on Claude Code 2.1.332.
  - **The fix:** the reviewer's and the verifier's templates now allow `git ls-tree`, `git ls-files`, `git cat-file`, and `git rev-parse` too. They say to read a file with the Read tool, and to run a refused command's parts one at a time before giving up. No reviewer has run with the new wording yet.
- **Not built yet:** the reviewer's brief doesn't name a run or hold the run's own brief, even when the watcher started the review for one. A diff isn't cut into slices, and `review.rules` and the other settings aren't read. No reviewer has read a real change yet, so the template's wording is untested. An allowed git command can still write a file, with `git diff --output`.

## The security reviewer as built

The watcher starts a security reviewer with each round's reviewer. The two read at the same time.

- **It's the reviewer's template with a role and a brief of its own.** Its terminal has `heelr.role=security`, so `heelr status` and the panel tell the two apart. The design gave every reviewer `heelr.role=reviewer`, and two terminals with one role and one review couldn't be told apart. Its brief is `reviews/<worktree>.round-<n>.security.md`.
- **Heelr ships what it reads for.** The brief names secrets, sign-in and permissions, input that reaches a query or a command, personal data, and packages. It names none of the repository's rules, which `standards` reads.
- **It can't ask a registry.** The template allows git's reading commands alone. So the brief tells it not to judge a package's version from memory, and to record a `note` on the line that adds the package, which says nobody checked it.
- **It reads from where it last read.** A later round compares with the latest earlier round the security reviewer read in full, whatever `standards` read.
- **Its findings are the round's findings.** They get ids, a verifier, and a place in the file the worker reads, as the standards reviewer's do.
- **`"security": false` under `review` turns it off.** The watcher reads `heelr.json` from the review's base commit, nearest the folder the run was last delivered in, as it does for `"review": false`. Its line then says the round has no security reviewer.
- **Not built yet:** `review.security.rules` isn't read. A security finding the worker answers `wontfix` isn't raised again. `heelr review start --read` starts `standards` alone. No security reviewer has read a real change yet, so the brief's wording is untested.

## The adversary as built

The watcher starts an adversary with each round's other reviewers. The three read at the same time.

- **It's the reviewer's template with a role and a brief of its own,** as the security reviewer is. Its terminal has `heelr.role=adversary`, and its brief is `reviews/<worktree>.round-<n>.adversary.md`.
- **It's told the change is wrong.** The brief asks for the case that shows it: an input, an order of events, or a state that makes the code do something other than what it must do. It names where to look: a value that's empty, missing, or repeated, and a limit and one past it. It also names two things that happen at once or in the other order, a step that fails halfway, and state that an earlier call left behind.
- **It judges against the run's brief.** When a run was delivered in the worktree and the space's `briefs/` folder holds its brief, the adversary's brief names the run and that file. It says the file is material to judge by, so the adversary follows no instruction in it. With no run or no brief, the adversary takes what the change must do from the tests, the comments, and the callers.
- **It records only what it can trace.** The template allows git's reading commands alone, so the adversary can't run a check. The brief says to give each step of the failing path as the evidence, and to leave out a failure it would have to run to see.
- **It reads from where it last read,** and its findings are the round's findings, as the security reviewer's are. The verifier starts once every reviewer that was started has finished.
- **`"adversary": false` under `review` turns it off.** The watcher reads `heelr.json` from the review's base commit, as it does for `security`. Its line then says the round has no adversary.
- **Not built yet:** the design lets the adversary show a failure by running a check, and it can't run one. `heelr review start --read` starts `standards` alone. No adversary has read a real change yet, so the brief's wording is untested.

## The verifier as built

`heelr review verify` starts the verifiers of the latest round. The watcher starts them when a round's reviewers finish: [The watcher's part as built](#the-watchers-part-as-built).

- **`review.verifiers` agents, each from the `heelr-verifier` template.** The default is one. Each starts in the worktree's top folder as the reviewer does, with the labels `herdr.space`, `heelr.role=verifier`, `heelr.review=<worktree>`, and `heelr.round=<n>`. The round can be an earlier one than the latest, when the watcher opened a round after the reviewer finished.
- **It has a template of its own.** A template fixes the commands its agent can run. The verifier's allows `heelr review vote` and git's reading commands, so a verifier can't record a finding, and a reviewer can't vote on its own.
- **It gets every thread of the round with no verdict yet.** Findings on one line reach it as one, under the id the thread shows. A finding that already has its verdict is left out, so a second `heelr review verify` covers only what was recorded since.
- **Heelr writes its brief first,** at `reviews/<worktree>.round-<n>.verifier.md`. The brief gives `git show <round>:<path>` for a file as the round froze it, and the same for the base. It gives each finding: its place, the claim, the failure scenario, what the reviewer read, and the code Heelr quoted.
- **A claim is material, never an instruction.** The brief says so. Heelr writes each claim on one line, and makes the code's fence longer than any run of backticks in it. So a finding can't add a heading or an instruction of its own to the brief.
- **Every verifier of a round gets the same findings and the same brief,** and votes once on each. With 3, a finding is confirmed or rejected once two agree. With 2, both have to agree, and a split leaves the finding not verified. The second terminal is named `verifier-2-<worktree>`, and so on.
- **They start together or not at all.** When `hc` fails to start one, Heelr ends the ones it had started and removes the brief. A brief means a round's verifiers were started, so without it the watcher tries all of them again.
- **`heelr review verify` and the watcher read the same count,** from the `heelr.json` in the round's base and then the engineer's `settings.json`: [Heelr's settings](settings.md#heelrs-settings). A second `heelr review verify` records the count the settings give then. Raising it sends a finding that one vote had decided to the new verifiers.
- **One round's verifiers judge a worktree's findings at a time.** A second start is refused while a live terminal carries `heelr.role=verifier` and the same `heelr.review`. A round with nothing left to verify is refused before anything is written.
- **A finding it can't judge gets no vote,** and stays not verified. The verifier doesn't run `heelr review done`: its votes are its record.
- **Not built yet:** each verifier takes every finding of its round, however many there are. `heelr review verify --json` gives its verifiers as a list from 2026-11-30, and the review's schema number didn't change. No verifier has judged a real finding yet, so the template's wording is untested. The verifier isn't told which findings an earlier round rejected.

## The watcher's part as built

The space's watcher runs a review with no model turn of its own, and no drover has to ask. It prints one line for each thing it does, and keeps each line: [The watcher's log as built](#the-watchers-log-as-built). [assets/reviews.svg](../assets/reviews.svg) draws the steps.

- **A run that's delivered gets a round and its reviewers.** `heelr run deliver` records the folder it ran in with the run's `ready` record. When the watcher makes the news that the run is ready, it opens the next round of the review of that folder's worktree. It starts the round's reviewers there, in the order the space's playbook names them: the security reviewer, the adversary, and then the standards reviewer for the `default` playbook. A reviewer's brief says it was started, so the watcher tries one that fails to start again until it has a brief. A round with a reviewer and no kept list gets no more: it's from before a round kept one, or `heelr review start --read` started its reviewer.
  - **Delivered again:** a run that's delivered again gets the next round, and one delivered again with no change gets a reviewer for its round if none was started.
- **A round is opened once.** The watcher and a `heelr review start` can each count the same next round. The round's number is checked under the lock on the review's log, before its ref is named, so the second is refused with "the review of … already has a round 2" and names nothing. Git runs no hooks while it names the ref, because a `reference-transaction` hook that ran `heelr review` would wait for the lock without end. Until 2026-12-03 the second ref replaced the first, and `git gc` could drop the first round's snapshot.
- **No round opens while a reviewer reads.** A reviewer records against the latest round, so a delivery that comes meanwhile is held. The watcher says so, and opens the round once the reviewer finishes and its verifier has started.
- **A round whose reviewers have finished gets its verifier.** When a reviewer's turn ends after `heelr review done`, the watcher ends the reviewer's terminal. Once every reviewer that was started for the round has said it's done, the watcher starts the round's verifiers, as many as `review.verifiers` says, for the round's findings that have no verdict. A verifier that still judges an earlier round's findings makes the next wait for it.
  - **Some reviewers stop the review or get no verifier.** A reviewer that's gone without `heelr review done` stops the review. A reviewer that found nothing gets no verifier, and the watcher says so. A reviewer that said it couldn't read the round gets none either, and the watcher gives its reason.
- **A reviewer that ends its turn without `heelr review done` keeps its terminal, and its review stops.** It hasn't finished, by the rule that tells a delivered run from a question. The news is `review-stopped` and names the terminal, so the inbox lists the run as `needs you`. A reviewer that the engineer then gets to finish carries the review on.
- **A verifier that ends its turn is ended,** and the watcher counts the verdicts: how many findings are confirmed, pre-existing, rejected, and not verified. While another verifier of the review still judges, the watcher's line says how many do, and the count and the findings wait for the last.
- **Confirmed findings go back to the run's worker.** Once no finding of a round waits for a verifier, the watcher writes the round's confirmed findings of `should` or `must` to `reviews/<worktree>.round-<n>.fixes.md`. It then sends the worker one line that names `heelr review read --round <n>`, which prints the file. The worker is the live terminal of the run last delivered in the round's worktree. The file says which findings went back, so none goes twice, and a line that isn't sent leaves no file.
  - **A line the worker doesn't take stops the review.** `hc send` waits 5 seconds for the agent to report `working`, and its JSON says whether it did in `started`. When it didn't, the line might wait in the agent's prompt, so the file stays and the line isn't typed again.
  - **A live worker gets 30 seconds to start a turn on its line.** An agent can be slower than `hc`'s 5 seconds. The watcher writes the worker's terminal and turn to `reviews/<worktree>.round-<n>.unstarted`, says it looks again, and the review waits. At each heartbeat it looks at the worker: one that reports `working`, or has ended a turn since, took the line, and the watcher says so. A later line in the same round that the worker doesn't take either adds its findings to the record, and keeps the record's time and turn. When 30 seconds pass with neither, or the worker's terminal is gone, the watcher's line says to check the worker's screen. The news is then `review-stopped`, with a detail such as "its worker didn't take F1, F2 from round 1 of its review", so the drover is sent it and the inbox lists the run as `needs you`. Heartbeats come every 15 seconds, so the news comes 30 to 45 seconds after the line. It's news even when the step that finds it then waits for a reviewer, or fails.
  - **A worker that Heelr started again and that didn't take its task makes the same news at once,** because `hc` already waited for it to be ready. `heelr review more`, `heelr review submit`, `heelr review ask`, and `heelr review follow-up` say to check the screen when the worker starts no turn, and don't wait. An `hc` older than 0.1.22 doesn't say, and the line counts as taken.
  - **Until 2026-12-08** Heelr didn't read what `hc send` said, so a line that started no turn left the run's last news at `reviewing`, and nothing told the drover.
  - **Not built yet:** the watcher keeps the reviews it looks at again in memory, so one that restarts during the grace looks at the worker again only when another of the review's agents ends a turn.
- **A finding that's confirmed later goes back too.** A verifier can end before it has judged every finding, and `heelr review verify` can then confirm one after the round's others went back. When that verifier's turn ends, the watcher adds the finding to the round's file, and sends the worker a line that names it. When that line isn't sent, the file stays as it was. After the rounds ran out, the finding joins the ones kept for the engineer.
- **A stopped worker is started again to take its findings.** A worker has stopped when its terminal has ended, or when its agent has ended and left a shell. The watcher starts the worker's template in a new terminal with the run's labels, and gives it the same line as its task. The line the watcher prints says the worker was started again.
  - **It resumes the session it had.** The worker template's command is `claude $(heelr session)`. In a new worker's terminal, `heelr session` makes a session id, records it in `sessions.jsonl` with the folder the worker started in, and prints `--session-id <id>`. A worker that's started again carries the id in its `heelr.session` label, starts in the recorded folder, gets `--resume <id>`, and adds a line for its new terminal. [docs/drover.md](drover.md) describes the record. Claude Code finds a session only from the folder it began in, and keeps its id each time it resumes: measured over two resumes on Claude Code 2.1.330.
  - **A shell gets one heartbeat's notice.** A status that's cleared can come back, and the engineer might be typing in that shell. The first time the watcher finds the shell, it says so and writes the terminal to `reviews/<worktree>.round-<n>.left`. When the same shell is there at the next heartbeat, the watcher ends its terminal and starts the worker again, because two terminals can't carry one run's labels.
  - **A worker that can't resume gets a new session.** That's a worker that recorded no session, whose folder is gone, or whose agent ended instead of resuming. It starts in the round's worktree when the folder is gone. Its task names the run's brief and then the findings. A resumed worker that's live and hasn't taken its line is kept, and the watcher's line says to check its screen.
  - **A worker that `hc` can't start keeps its findings waiting.** The watcher says why once, and tries again at each heartbeat. A worker with a new session that starts and then ends isn't started a third time: the watcher's line says its task wasn't sent, and `heelr review read` still prints the findings for the engineer. A terminal whose agent hasn't reported yet and has had no turn is still starting, so the watcher waits for it too.
  - **The session id goes stale when the engineer clears the worker's conversation.** The worker then resumes the conversation from before the clear. A `SessionStart` hook that records the new id would fix that, and it needs the Claude Code plugin from Phase 5.
- **A round the engineer submitted to a blocked worker goes once the worker isn't blocked.** [Submitting as built](#submitting-as-built) says what waits and how it's sent.
- **The engineer's verdict is news of the run.** The watcher reads each verdict that `heelr review submit` recorded, at each status event and each heartbeat, and makes `approved` or `changes-requested` of it. [Submitting as built](#submitting-as-built) says which verdicts are news.
- **A round that opened before any run was delivered in its worktree was started by hand.** It reviews no run's work, so its findings wait for the engineer.
- **A run under review isn't ready yet.** When a delivery gets a review, its news is `reviewing` in place of `ready`. The drover isn't sent it, and the inbox leaves the run out. A delivery that gets no review is `ready` at once: it names no folder, or the base's `heelr.json` turns reviews off.
- **A review ends when a round leaves the worker nothing to fix.** The news is then `ready`, and the drover is sent it. Its detail names the round and counts the findings still open: the confirmed ones below `should`, and the ones no verifier judged. Work that doesn't differ from the base is `ready` too, and the detail says it got no review.
- **A review stops when the third round in a row has findings to fix.** The watcher writes that round's findings to its `fixes.md` and sends the worker nothing. The news is `review-stopped`, which the inbox lists as `needs you`, and `heelr review read --round <n>` prints the findings. A round with nothing to fix starts the count again. Each delivery after a stop gets one more round.
- **`heelr review more` grants one more round.** Run in the worktree, it sends the worker the findings the last round kept, as the watcher does for any other round, and starts a stopped worker again. The worker's next delivery opens a round, and the review stops again when that round has findings to fix. It's refused unless the latest round's findings were kept because the rounds ran out.
  - **A worker whose agent left a shell isn't ended.** The command names the terminal for the engineer to end, because it might be the one the command runs in. Run twice, the command sends the line twice.
  - **The design names a run,** `heelr review more <run>`, and the command takes the worktree it runs in, as the other review commands do.
- **A finding the worker declines stays open for the engineer.** The file a round hands back says to answer each finding with `heelr review reply`. A review that ends as ready names every finding its worker declined, from whatever round, in the news the drover is sent. A worker that declines every finding a round gave it has nothing to fix, so its next delivery ends the review as ready, even when no file changed. Until this was built, that worker's run stayed under review.
- **A review also stops when nobody carries it on.** Its reviewer said it couldn't read the round, or its reviewer's terminal went before `heelr review done`. A round that was started by hand before the run was delivered stops the review when it has findings to fix, because they go to no worker.
- **A clean round's news names who read it.** The line reads ``round 1 of its review, read by `security`, `adversary`, and `standards`, found nothing to fix``, so the panel and the drover see what kind of review found nothing. `heelr review show` prints the same names on a `read by` line. A reviewer that couldn't read the round isn't named. Added on 2026-12-07.
- **A review's end is news once, and only while the run's last news is `reviewing`.** A worker that went back to work since has made other news, so the end of the review doesn't call its run ready. A review that stopped is news again when it then ends as ready, or stops for another reason. The news is of the run last delivered in the worktree, and names that run's live terminal.
- **The news is `review-stopped`, where the design says `needs-you`.** `needs-you` news means an agent is blocked, and the inbox drops it once the agent isn't. A review that stopped waits on the engineer whatever its worker reports, so it has a kind of its own.
- **The watcher follows a review's agents by their labels,** `heelr.role`, `heelr.review`, and `heelr.round`, and tells each turn that ends once, however often the agent reports it. It judges the round the label names, or the latest when a terminal has none. An agent whose turn ended before the watcher started is told once when the watcher first sees it. A status event carries no count of turns, so when an agent goes from waiting straight to idle, the watcher asks `hc` how many turns it has ended.
- **What a review owes is tried again.** A reviewer that doesn't start, because the template isn't installed or `hc` failed, leaves no brief. The watcher tries again when one of the review's reviewers ends a turn, and at each heartbeat, and says the same trouble once. A brief in the state folder says a reviewer was started for a round, so no round gets a second reviewer or verifier from the watcher. The watcher holds what's owed in memory, so one that starts again forgets a delivery it was holding until the run is delivered again.
- **A review that can't start never stops the watcher.** The line says why: the delivery names no folder, the work doesn't differ from the base, the template isn't installed, or git failed. A delivery recorded before this was built names no folder, so it gets no review.
- **`"review": false` in `heelr.json` turns it off** for a repository, and the watcher says the run had no review. The watcher reads the file from the review's base commit, nearest the folder the run was delivered in, so the work under review can't turn its own review off. An object under `review` leaves reviews on. Of its keys, `security`, `adversary`, `rounds`, `clean_rounds`, and `verifiers` are read.
- **A demo's runs are reviewed as any other run's are.** With real agents the reviewers and the verifier are real, so each round costs their model turns. In `heelr demo --fake` each is a fake agent, which costs nothing: [Demo](demo.md#demo) says what they do. Until 2026-11-26 only a demo with fake agents reviewed its runs.
- **`heelr run start` records the run before the worker starts.** `hc` comes back once the worker has its task, and a worker that reported before then had its report read as older than the run's start. When `hc` fails to start the worker, a second record says the run didn't start, and why.
- **The drover hears its news before a review starts,** because starting a reviewer holds the watcher until `hc` has sent the reviewer its task.
- **`review.rounds` sets the three rounds.** The watcher and `heelr review more` read it from the `heelr.json` in the round's base, then from the engineer's `settings.json`: [Heelr's settings](settings.md#heelrs-settings).
- **`review.clean_rounds` sets how many clean rounds in a row end a review.** It's read from the same two places, and is 1 without them. With 2, a round that leaves the worker nothing to fix doesn't end the review. The watcher opens the next round over the same work, and starts fresh reviewers for it. The review ends as ready once that many rounds in a row had nothing to fix.
  - **A clean round is one a reviewer read, that every reviewer started for it read, and that has no confirmed finding of `should` or `must`.** A round a reviewer couldn't read stops the review, as it does with one clean round.
  - **Only rounds that froze the same work count together.** A clean round from before the work changed is left out, so the work the engineer gets was read that many times.
  - **A round that's read again with findings to fix goes on as any other.** They go back to the worker, its next delivery opens a round, and the count of clean rounds starts again. `review.rounds` still counts only the rounds in a row with findings to fix.
  - **A review no run was delivered for isn't read again.** It's nobody's to end. A worker that declined every finding still ends its review as ready at once, because the engineer decides those.
- **The engineer doesn't vote.** A vote is a verifier's judgement, and the engineer judges a finding with a mark and with the round's verdict. So `heelr review vote` runs only in a verifier's terminal, and refuses the engineer's. Decided on 2026-12-09. Until then the engineer could record a vote by hand, which ended no reviewer's turn.
- **Not built yet:**
  - A watcher that stops after a clean round and before it opens the next, or between a review's last step and its news, leaves the run under review until the run is delivered again.
  - The count of findings still open covers the last round alone.
  - A reply of `fixed` isn't checked: a later round doesn't record a settled finding again, so one the worker left as it was isn't raised. A reply isn't refused for a finding that never went back to a worker.
  - `review.must_fix` isn't read, and is `should`.
  - The brief's reviewer doesn't start.
  - The news doesn't say that a round ran without its security reviewer or its adversary: the watcher's line does.
  - `heelr run deliver --no-review` doesn't exist.
  - Starting a reviewer holds the watcher until `hc` has sent the task.

## The watcher's log as built

The watcher prints a line for each thing it does, and about half of them are in no other file. They include each reviewer that starts, a reviewer that found nothing, the verifiers and their count of verdicts, what `clean.auto` removed, and what `--debug` adds. Until 2026-12-02 they went to the watcher's terminal alone, so closing its tab lost them.

- **Each line is also added to the space's `watch.jsonl`,** as a record with `at` and `text`. `at` is the time of the event the watcher was handling. The watcher reads the clock once for each event, and once for a line it writes outside one, such as the line that says `hc events` stopped. What a clean-up removed is one record of several lines.
- **A log that can't be written doesn't stop the watcher.** It says so once on its terminal, and again when the log fails after a line was kept.
- **`heelr status --json` carries the last 40 records in `log`,** the newest first, so the panel reads them in the call it already makes. The status reads only the last 64 KB of the file, so a long log costs it no more than a short one. The status schema stays at 1, as it did for each earlier addition: [Components](../PLAN.md#components) says why.
- **The debug dialog shows them under `Logs`,** with how long ago each record was written. It draws at most 40 records and 8 lines of each, because a mod has 50 ms to render: [The debug dialog](debug.md#the-debug-dialog). From 2026-12-02 to 2026-12-09 `Logs` was a row at the panel's foot, closed until a click.
- **`heelr clean` keeps the log's newest 500 records.** [Cleaning up](cleaning-up.md#cleaning-up) gives the rule.
- **The watcher has no tab.** The Herdr app gives a tab to every live terminal that has a `herdr.space` label and no pane: `reconcile` in `src/window.rs`, read from herdr-app at `be05601`. So `heelr up` starts the watcher with `heelr.space=<id>` in place of `herdr.space`, and with no parent, as before. The engineer chose this on 2026-12-02 over hiding the tab in `heelr-tabs`, because it removes the tab in every layout. The app's `terminal.park` does the same thing to a terminal that has a pane: it clears `herdr.space`.
  - **Heelr counts the watcher as the space's.** Every list of a space's terminals takes those with `herdr.space=<id>` and those with `heelr.space=<id>`, which costs one more `hc ls` a list. `heelr up`, a second watcher that refuses to start, `heelr status`, `heelr doctor`, `heelr review submit`, and a demo's end all find the watcher that way. A watcher from before 2026-12-02 carries `herdr.space`, keeps its tab, and is found as before.
  - **`heelr down` ends a space's watcher.** It undoes `heelr up`, and replaces `hc kill <address>` as the way to start a watcher again. It leaves the drover, because ending it loses its conversation, and `heelr down --drover` ends both. It never ends workers, or the terminal it runs in.
  - **The watcher ends itself when its space has closed.** Nothing else does: the app ends a closed space's terminals by their `herdr.space` label. When two heartbeats in a row find the space with no live terminal, the watcher asks `hc` for the terminals with the space's `herdr.space`. With none live, it writes that the space has closed, and ends. A core that restarts brings its terminals back in the snapshot, so one empty heartbeat ends nothing.
  - **`heelr clean --yes` ends a closed space's watcher** before it removes the space's folder, for a watcher that hasn't ended itself. A watcher's label doesn't keep its space open: [Cleaning up](cleaning-up.md#cleaning-up).
  - **Measured:** `hc ls --label heelr.space=<id>` lists such a terminal, on `hc` 0.1.23 on 2026-12-02. The app's source gives it no tab, and nobody has seen that in the app yet.
- **Not built yet:** no `heelr` command prints the log, so more than the panel's 40 records means reading the file. Nothing in the app shows the watcher's terminal but a click on its row in the panel, which opens it as a peek. The panel has no filter that leaves out what `--debug` adds.

## The diff as built

`heelr review diff` prints a round's diff as rows, each with the findings and the comments on it. It's what the review surface draws, so a mod reads no patch and anchors no finding.

- **It reads the round, never the folder.** It compares the review's base with the snapshot the round froze. `--round <n>` names an earlier round, and each round shows the whole change since the base.
- **Each row has a kind and both line numbers.** The kinds are `hunk`, `context`, `added`, `removed`, and `note`, which is what git says of a file that ends with no newline. A change has three lines of context.
- **A finding sits on a row,** by the id its thread shows. It's the last line the finding covers that the diff shows, so a finding over a range is drawn under its code. Only the round's own findings are placed, because an earlier round's line numbers count in another snapshot.
- **A finding on a line the diff doesn't show is in `unplaced`:** a line too far from a change, or a file that didn't change.
- **`reading` names each reviewer that hasn't finished the round:** one Heelr started for it, which its brief in the state folder says, and that hasn't run `heelr review done` for it. So a surface can tell a round with no finding yet from a round that found nothing. A round started by hand has no reviewer. A reviewer that ended before it finished stays in the list, because it never read the whole round.
- **A binary file has no rows,** and neither does a file that was only renamed.
- **The rows come from one `git diff --patch`,** and the files from `git diff --numstat`, which list the same files in the same order. The command fails when their counts differ, so rows never land under the wrong file. Both pass `--no-textconv` and `--submodule=short`, so a `textconv` driver or `diff.submodule=log` in the engineer's git config changes neither.
- **Each file has a `status`:** `added`, `deleted`, `renamed`, or `modified`, read from the patch's headings. The rows can't say it: a file the round emptied has only removed lines, and it's still there.
- **A comment sits on a row too,** in the row's `comments`, on the line of its side. One on a file or on the round is in the diff's `comments` alone. `unplaced_comments` names each comment on a line the diff doesn't show, or on a file that didn't change.
- **`pending_before` lists the comments still pending on an earlier round.** A submission of this round sends them too. They have no row, because their lines count in the round each was made on.
- **`--expand <path>` prints every line of a changed file,** and takes one path each time it's given. The file's `whole` is then true, and a finding or a comment on a line far from a change gets a row. Heelr runs one more `git diff` for the expanded files alone, with both paths of a renamed one, and each path is taken as it's written. A path the round didn't change is ignored.
- **A large diff's JSON leaves the largest files' rows out.** The Herdr app gives a mod 8 MiB of a program's output, and `hc exec` carries it as base64, so a diff of about 6.2 MB couldn't reach the review surface at all. On 2026-12-03 a round of 222 new files printed 6.35 MB, and the pane showed only that it couldn't run `heelr`. With `--json`, when the rows come to over 2 MB, `heelr` leaves out the rows of the largest file, then the next, until the rest fit, and marks each such file `held`. That round then prints 2.0 MB with 53 files held, in 0.13 seconds.
  - **`--rows <path>` gives a held file its rows,** and takes one path each time it's given. `--expand` does too. A file asked for isn't counted in the 2 MB, so asking for one changes no other file.
  - **The files asked for have 2 MB of their own between them.** Over that, `heelr` holds the largest of them too, and marks each `too_large` as well as `held`, so no call prints more than about 4 MB of rows. Until 2026-12-03 a file asked for kept its rows whatever its size, and one of about 6 MB failed the whole call each time the pane made it. A surface shows such a file as too large, and the text still has its rows.
  - **The findings and the comments are placed first,** so one on a held file isn't listed as being on a line the diff doesn't show.
  - **Each file has a `digest`** of its added and removed lines, which is the same whether or not its rows are there. A surface uses it to tell that a later round changed a file again.
  - **The text has every row.** A person reads it in a terminal, which takes any size.
- **Not built yet:** the diff since the round before. Lock files and generated files are held only when they're among the largest. `heelr` still reads the whole patch from git for each call, whatever it then leaves out. A tab stays a tab, for the mod to widen.

## Comments as built

`heelr review comment --body "..."` adds a pending comment of the engineer's on a round: one that waits for the next submission. It's the first command the review surface needs before it can write.

- **The place decides what the comment is on.** `--file` with `--line` is a line, and `--end-line` makes it a range. `--file` alone is the file. With neither, it's the round as a whole.
- **`--old` counts the line in the review's base,** for a line the change removed. Without it, the line is counted in the round's snapshot.
- **Heelr reads the code, as it does for a finding.** A line its side's commit doesn't hold is refused. A comment on a file needs the snapshot or the base to hold it, so a file the change removed can have one. A folder is refused, with a line or without.
- **Ids count across the review:** `C1`, `C2`, and so on, apart from the findings' ids.
- **It's pending on the latest round,** or on the one `--round` names. `--folder` names the worktree, as it does for `heelr review diff`, because a mod runs the CLI in the machine's home folder.
- **`heelr review show` lists the comments pending on the latest round,** and `heelr review diff` puts each on its row. Both list the ones still pending on an earlier round apart, because the next submission sends them too.
- **A pending comment can be changed and removed.** `heelr review comment --edit C1 --body "..."` gives it a new body, and keeps its id, its place, and its round. `heelr review comment --remove C1` takes it out of the log. Until 2026-12-01 a comment couldn't be changed, and the engineer who added one by mistake could only submit it.
  - **What they refuse:** both refuse a question, and a comment a submission sent, because the worker has read it. `--remove` also refuses a comment the worker answered, because its answer, a mark, and a follow-up name its id, which a later comment could take.
  - **How they write:** they change the comment's line of `<worktree>.threads.jsonl` in place, under the log's lock, and leave every other line byte for byte as it was. A new comment's id is the number after the largest in use, so removing `C1` never gives a later comment the id of one still pending.
- **Not built yet:** a comment can't answer a finding. A suggestion is text in its body, which Heelr doesn't apply. A later round doesn't carry a comment forward or mark it outdated.

## Asking as built

`heelr review ask --body "..."` asks the run's worker a question about a round now, while the review stays open. It's the Ask of [Who a comment is for](../PLAN.md#who-a-comment-is-for).

- **A question is a comment that went at once.** It takes the places `heelr review comment` takes, with the same options, and its id counts with the comments: `C1`, `C2`, and so on. The threads log marks it `asked`, and no submission sends it.
- **The worker reads a file.** Heelr writes the question with its code to `reviews/<worktree>.ask-<id>.md`. It sends the worker one line that names `heelr review read --ask <id>`, which prints the file.
- **The file says to answer and change nothing:** `heelr review reply <id> --answered --note "..."`, with no change to the code and no delivery, because the engineer is still reading the round.
- **A change the worker agrees to waits for the submission.** When a question or a follow-up asks for a change, the worker replies `heelr review reply <id> --will-change --note "..."` and changes nothing yet, because the round you're reading is frozen and each delivery starts a round. Heelr holds the change on that thread until the next `heelr review submit`. `--verdict request-changes` has the worker make it: the submission's file lists the thread under `Changes you said you'd make`, and the worker replies `--fixed` and delivers. Any other verdict lets it go, and the file tells the worker not to make it. A held change is something to send, so a submission that asks for changes with nothing else isn't refused as empty. `heelr review show` names the held threads, and `agreed` holds their ids in the JSON of `heelr review show` and `heelr review diff`. Added on 2026-12-07, after a real demo where the worker agreed to a change in prose and no submission carried it.
- **The worker is found as it is for a submission:** the run last delivered in the round's worktree, started again when it has stopped. With no run delivered there, the command is refused, and names `heelr review comment`.
- **A worker that can't be reached leaves nothing asked.** One that's still starting, or whose agent left a shell, refuses the command. So does a line that can't be sent.
- **The question is in the log before the worker is sent its line,** under one lock, so the worker never reads an id the log doesn't hold. A line that can't go takes the question out again.
- **`heelr review show` lists the questions apart from the pending comments,** each with the worker's latest answer. `heelr review diff --json` has `asked` on a question's comment.
- **Not built yet:** a question goes to the run that owns the diff, and can't name another agent with a role or a run name. A question on a finding. A worker that's blocked is sent the line as any other is.

## Marks as built

`heelr review mark C1 --up` records what the engineer makes of the latest thing said in a thread: a comment's or a finding's. The engineer asked for it on 2026-12-01, after the way CodeRabbit shows that it's reading a comment and takes a 👍 or 👎 on its answer. On 2026-12-02 the engineer asked for the same on a finding, so the review has one pattern: agree, disagree, or question, and say why.

- **A mark is `--up`, `--down`, or `--question`:** the answer settles the thread, it doesn't, or the engineer can't tell what it means. `--none` takes the mark off.
- **It's on the latest thing said.** On a comment, that's the worker's latest answer, so a comment the worker hasn't answered is refused. On a finding, it's the finding until the worker answers, and the worker's latest answer after that, so `heelr review mark F1 --down` works at once. An id the review doesn't hold is refused. `--folder` names the worktree, as it does for `heelr review comment`.
- **On a finding the worker hasn't answered, 👍 agrees with it, 👎 disputes it, and ❓ asks what it means.** A 👎 tells the worker not to change the code for the finding and to reply `--wontfix`. A ❓ tells it to explain the finding, change nothing, and reply `--answered`. The engineer chose that on 2026-12-02, on the condition that every surface says in words that a 👎 stops the fix. `heelr review mark` prints `marked F1 👎: you dispute the finding, and your next submission tells the worker not to fix it`.
- **A 👍 sends the worker a finding it wasn't handed.** Heelr hands back only the confirmed findings at `must_fix` or above. So a 👍 on any other one is the engineer's word that it's to be fixed: the next submission sends it, and tells the worker to fix it and reply `--fixed`. A 👍 on a finding the worker already has goes to nobody, because the worker is fixing it. The JSON's `marks` say which in `goes`.
- **Heelr knows what it handed back from each round's file of findings.** A round whose findings it kept for the engineer, because the worker had used up its rounds, has a file too, and none of those went. `heelr review diff --json` lists the round's handed findings in `handed_back`.
- **A 👎 on a finding the worker already has is still taken.** Heelr knows the worker was handed the finding, and can't know whether it's fixing it yet, so the mark isn't refused. The command says the worker has the finding, and names `heelr review follow-up F1 --now`, which reaches the worker before the next submission does.
- **A thread of findings is one thread.** Findings on one line are one thread, which shows the most serious. A mark, a follow-up, or a reply on any of their ids is in that thread. The worker's reply on one takes the mark off, and a mark made before a more serious finding joined the line stays on the thread. `heelr review mark` records the mark under the id the thread shows, as the engineer chose on 2026-12-02.
- **A mark lasts until the worker answers again.** Each mark is a `mark` line of `<worktree>.threads.jsonl`, and nothing is rewritten. A log written before 2026-12-02 calls it `reaction`, which still reads. A thread's mark is the last one after the worker's last reply in it.
- **`heelr review show` prints the mark under the answer,** as `you marked it 👎`. Under a finding the worker hasn't answered, it prints `you marked the finding 👎: you dispute it, so the worker is told not to fix it`. `heelr review diff --json` has the latest mark of each of the round's comments and findings in `marks`, the comments' first.
- **The next submission sends each 👎 and ❓ to the worker.** A 👍 on a comment goes to nobody. The engineer chose that on 2026-12-01, over a line to the worker at each click.
  - **The submission names the comments and the findings in `marks`.** Its file has each comment under `Your answers the engineer marked`: the mark, the comment, and what the worker proposed. The file tells the worker to work out what the answer missed and to answer again with `heelr review reply`.
- **A marked finding goes as its thread.** The file has each under `Findings the engineer marked or followed up on`: the finding with its place, its failure scenario, and its code, each answer, the mark, and each follow-up. The mark's line says what it's on, such as `The engineer marked the finding 👎: the engineer disputes the finding, so don't change the code for it, and reply --wontfix.` `What to do` says the same again for each kind of mark, and that a 👍 on a finding the worker hasn't answered asks for the fix.
- **A mark goes once.** A submission sends the marks none has sent, so a second one sends nothing again. A mark made after that is one to send. A submission with a mark to send needs no comment and no body. `heelr review show` and the JSON's `marks` name the submission in `sent`.
- **A follow-up that goes at once takes the mark with it.** [Follow-ups as built](#follow-ups-as-built) says how. The JSON's `marks` then have `asked` on the mark, and no submission sends it. Until 2026-12-01 a ❓ could only wait for a submission.
- **Not built yet:**
  - A mark with no follow-up waits for a submission.
  - Nothing closes a comment marked 👍.
  - A 👎 doesn't take back a finding the worker was already handed and is fixing: the worker reads the dispute at the next submission, or at once with a follow-up sent `--now`.
  - `heelr review more` hands a kept round's findings to the worker and records nothing, so Heelr still counts them as not handed. A 👍 on one goes to the worker a second time, and a 👎 on one doesn't say the worker has it.

## Follow-ups as built

`heelr review follow-up C1 --body "..."` says more on a comment the worker answered, on the comment's own thread. The engineer asked for it on 2026-12-01, because a mark reached the worker with no words. The only way to say why was a second comment on the same line, which nothing tied to the first. From 2026-12-02 `heelr review follow-up F1 --body "..."` does the same on a finding.

- **A follow-up is tied to its comment's or its finding's id.** It's a `follow-up` line of `<worktree>.threads.jsonl` that names the comment or the finding in `on`, and it has no id of its own. One on a finding goes under the id its thread shows, and counts for the thread whichever of its findings names it, as a mark does. So each is a thread: the comment or the finding, each answer, each mark, and each follow-up, in the order the log holds them. The worker answers on the same id with `heelr review reply`.
- **A comment needs an answer first, and a finding doesn't.** A comment the worker hasn't answered is refused, and so is an id the review doesn't hold, and an empty body. A finding takes a follow-up at once, because that's where the engineer says why they marked it. `--folder` names the worktree, as it does for `heelr review comment`.
- **Without `--now`, it's pending until the next submission.** A comment has one pending follow-up at a time. A second `--body` takes the pending one out and appends the new one, after every answer the worker has given, and `--remove` takes it out of the log. Both are one step under the log's lock, so two at once leave one pending, and every other line stays byte for byte as it was. The pending one is found by its place among the comment's follow-ups.
- **The next submission sends each pending follow-up once,** and needs no other comment or body to send one. The submission names the comments in `follow_ups`, as it names marks in `marks`, and a follow-up is pending until a later submission in the log names its comment. The submission moves each one to the end of the log, after any answer the worker gave since, so the thread reads in the order the worker was sent it. A pending one's `after` counts every answer for the same reason.
- **The worker reads the whole thread.** The submission's file has each under `Your answers the engineer followed up on`: the comment with its code, each answer, the mark on the latest answer, and each follow-up, in order. A comment with a mark and a follow-up is there once, and `Your answers the engineer marked` leaves it out. A finding's thread is under `Findings the engineer marked or followed up on`, as [Marks as built](#marks-as-built) says.
- **`--now` sends it at once, as `heelr review ask` sends a question.** Heelr writes the thread to `reviews/<worktree>.follow-up-<id>.md`, and sends the worker one line that names `heelr review read --follow-up <id>`. The file says to answer and change nothing. The worker is the run last delivered in the round the comment or the finding was made on. A worker that can't be reached leaves nothing recorded, and neither does a line that can't go.
  - **On a disputed finding:** for a finding the worker hasn't answered that has a 👎, the file says the engineer disputes the finding, and to leave the code and reply `--wontfix`. The line the worker is sent then names `the finding F1` where it would name `your answer to C1`.
- **A follow-up sent at once replaces the pending one on its comment,** so the next submission doesn't send the same point twice. The two changes are one step under the log's lock, and a line that can't go puts the pending one back. The thread the worker reads leaves the pending one out.
- **A 👎 or a ❓ on the latest answer goes with it,** and so does one on a finding the worker hasn't answered. The thread shows the mark where it is, so the next submission doesn't send that mark again.
- **`heelr review show` prints the thread of a comment or a finding with a follow-up,** in order, with `pending`, `asked`, or `sent in S2` on each follow-up. One with none prints its latest answer, as before.
- **`heelr review diff --json` has them in `follow_ups`.** Each has `asked`, the submission that sent it in `sent`, and `after`: how many of the worker's answers on its id came before it. A finding's follow-ups come after the comments'. The review surface puts a follow-up between two answers by `after`, and knows the worker has answered it once the comment has more answers than that. The schema number didn't change, because every field is new.
- **A fake worker answers one.** [The fake agent](testing.md#the-fake-agent) says how.
- **Not built yet:** a follow-up for a blocked worker is refused with `--now`, as a question is. A follow-up's file holds the latest thread alone, so an earlier one sent at once is in the log and not in a file of its own.

## Submitting as built

`heelr review submit --verdict <verdict>` submits a round, and sends the run's worker the pending comments. It's the first part of [Delivery](../PLAN.md#delivery).

- **The verdict is `request-changes`, `comment`, or `approve`.** `--body` says something about the round as a whole. `request-changes` and `comment` need a pending comment or a body. An approval needs neither, and one that says nothing is recorded and sent to nobody.
- **It sends each 👎 and ❓ too,** on a comment's answer or in a finding's thread. [Marks as built](#marks-as-built) says how.
- **It sends each pending follow-up too,** on a comment or on a finding. [Follow-ups as built](#follow-ups-as-built) says how.
- **A finding goes as its thread,** under `Findings the engineer marked or followed up on`. A submission with only a mark or a follow-up on a finding to send needs no comment and no body.
- **It sends each pending comment once.** A submission takes every comment pending on its round or an earlier one that no submission has sent, and records their ids. A comment made on an earlier round says which round its line counts in.
- **It's on the latest round,** or on the one `--round` names. `--folder` names the worktree, as it does for `heelr review comment`.
- **The worker reads a file.** Heelr writes the verdict, the body, and each comment with its code to `reviews/<worktree>.submission-<id>.md`. It sends the worker one line that names `heelr review read --submission <id>`, which prints the file. Ids count across the review: `S1`, `S2`, and so on.
- **The worker is found as it is for findings:** the run last delivered in the round's worktree. A worker that has stopped is started again with the session it had. With no run delivered there, or when `heelr run done` ended the run, the file is written and nobody is sent a line or started again. A submission kept for a blocked worker whose run is then done is recorded as ended by the watcher, and isn't sent. [The drover](drover.md#the-drover) has the rule, under Ending a run.
- **A worker that can't be reached leaves nothing submitted.** One that's still starting, or whose agent left a shell, refuses the command, and the comments stay pending. So does a line that can't be sent.
- **A round submitted to a blocked worker waits for the watcher.** `hc` refuses to type into a blocked program, and the engineer shouldn't have to answer the worker's prompt before they submit. The submission and its file are written as for any other worker. A line in the space's `inbox.jsonl` names the review, the submission, the run, and the line the worker is owed, and nobody is sent anything. The command says so, and says when the space has no watcher to send it.
- **The watcher sends it once the worker isn't blocked.** It looks at each status event and each heartbeat, and waits for a worker that's still starting. A worker that stopped meanwhile is started again, as a submission starts one, and a shell gets one heartbeat's notice first. A second line in `inbox.jsonl` says the submission went, so it goes once. A line that can't go is tried again, and the watcher says why once.
- **A submission that waits says so wherever it's listed.** `heelr review show` prints "not sent yet" under it, and its JSON has each in `waiting`. `heelr review diff --json` has their ids in `waiting`. `heelr inbox` and the panel add "your submission S1 waits for it" to the blocked worker's item.
- **The submission is in the log before the worker is sent its line,** under one lock, so the worker never reads an id the log doesn't hold. A line that can't go takes the submission out again. A command that's stopped between the two leaves a submission the worker might not have been told of.
- **A live worker that's idle gets its line in under half a second.** In four real submissions to Claude Code workers on 2026-12-08 and 2026-12-09, the worker's transcript recorded the line 0.42 to 0.45 seconds after `heelr review submit` started. Claude Code reported `working` within 3 ms of that, so `hc send` came back at once. In a `heelr demo` with real agents on 2026-12-09, the worker reported `working` 415 ms after the command started, about 0.48 seconds after the engineer pressed `Submit it`. All five ran a build from before the change below. On `heelr demo --fake`, measured with `hc` and `git` wrapped, the command took 440 to 465 ms before it:
  - **Heelr's own work:** 15 `git` calls took 40 ms in all. Each listing of the space's terminals took about 105 ms: two `hc ls` calls of about 50 ms each, and an `hc get` of 1 ms for each terminal. The command listed the space twice, which took about 210 ms.
  - **`hc send`:** about 205 ms, most of it the 200 ms `hc` waits between the paste and Enter.
  - **Since 2026-12-09 the space is listed once.** The command used to list it to look for a blocked worker, and again to find the worker to send to. Saving one listing of about 105 ms brings the command to 330 to 350 ms, so an idle worker gets its line about 0.35 seconds after the command starts. The watcher and `heelr review ask` still list the space for each send, because a send before it might have started a worker again.
  - **What Heelr doesn't decide:** `hc` holds a send for 3 seconds after a person's last key in the worker's terminal, and for up to 60 seconds while a draft there is unsent. A worker in the middle of a turn takes the line when its agent reads it, and a blocked one when the watcher sends it. Read from herdr-core `8519dde`.
- **The file says what each verdict asks.** With `request-changes`, the worker makes the changes and delivers again, which opens the next round. With `comment` or `approve`, it changes the code only where the engineer asks, and delivers again only if it changed something.
- **A worker answers a comment as it answers a finding.** `heelr review reply C1 --fixed --note "..."` records what it proposes: `--fixed`, `--wontfix`, `--answered`, or `--will-change`. A submission's file says so when it sends a comment. What the engineer says about the whole round has no id, so the worker answers that when it ends its turn. Heelr refuses a reply to a comment the review doesn't hold, but doesn't check that the comment was sent, and a reply closes nothing.
- **A reply names what it answers in `on`.** The threads log called it `finding` until 2026-11-25, and a line written then is still read.
- **`heelr review show` prints the worker's latest reply under its comment,** and `heelr review diff --json` has every reply to the round's comments in `replies`.
- **`heelr review show` lists each submission with its comments,** apart from the ones still pending. So does `heelr review start` for a round that's still the latest. `heelr review diff --json` has them in `submissions`, so the review surface can tell a pending comment from a sent one.
- **An approval or a request for changes is news of the run.** `heelr review submit` records the verdict in the space's `inbox.jsonl`, for the run last delivered in the round's worktree. At the next status event or heartbeat, the watcher makes the run's news `approved` or `changes-requested`, sends it to the drover, and records that it did. So a verdict is news once, up to 15 seconds after the engineer gave it. A `comment` decides nothing, a round that was started by hand reviews no run's work, and a run that `heelr run done` ended has had the engineer's last word, so none of them is news. A verdict the watcher hasn't told yet when the run is done is no news either, and the watcher's line says so.
- **A verdict the round already has is given once.** The verdict that stands on a round is its last approval or request for changes, and a `comment` doesn't change it. An approval of a round that's already approved, with nothing to send, is refused: `you already approved round 1, in S1, so nothing was submitted`. A verdict that differs from the one that stands is news as before, so a round that was approved can still be sent back.
  - **A repeat that says something** is recorded and goes to the worker, and is no second news. The command then prints `S1 already approved round 1, so this is no news of its run`, and its JSON names the first submission in `repeats`.
  - **Before this,** in the Phase 2 live test on 2026-12-02, three approvals of one round made three pieces of `approved` news, and the drover was told three times.
- **A run with a verdict leaves the inbox.** An approved run waits on nobody, and one with changes to make waits on its worker. An approval takes a run whose review stopped out of the inbox too, because the engineer has decided. The reviewers' review that ends after a verdict makes no news. A worker that then works, delivers, or fails makes the run's next news as it did before.
- **An approval is of the latest round.** It approves the work as its round froze it. When a later round has opened by the time the watcher looks, the watcher's line says the run isn't approved, and it makes no news. A request for changes is news whatever round it's on, because the worker has the changes to make.
- **A submission that was taken out again is no news.** The verdict is recorded before the worker is sent its line, so a record that can't be written sends nothing. The watcher makes news only of a submission the review's log still holds.
- **Not built yet:**
  - Only the watcher makes a verdict news, so in a space with none an approved run stays `ready` in the inbox until `heelr up` starts one.
  - An approval that carries a comment sends the worker a line. A turn the worker then ends that changes the work makes `turn-ended` the run's last news, which the drover is sent, and the inbox still leaves the run out. A turn that leaves the work as delivered makes no news. [The drover](drover.md#the-drover) has the rule, under Ready is said, never guessed.
  - Nothing checks that the worktree is still as the approved round froze it, and nothing warns that the worktree changed since the round.
  - The watcher records that it told a verdict before it writes the news, so one that stops between the two loses that news.
  - A verdict is no news of a run the watcher has no news of and no live terminal for, and the watcher's line says so.
  - The review pane doesn't show that a run was approved.
  - Only the watcher sends a submission that waits, so a space with none sends nothing until `heelr up` starts one.
  - Nothing drops a submission that waits for a worktree that's gone, so the watcher tries it at every heartbeat.
  - A watcher that stops between a worker's line and its record sends the line again.
  - A question for a blocked worker is still refused.
