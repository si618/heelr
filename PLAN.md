# Heelr

A drover moves a herd along a stock route. **Heelr** gives a Herdr space one lead agent (the drover) that moves a herd of coding agents along a planned route, and brings their work through review to a merged pull request.

Status: Phase 0 built a first version of each part, from the CLI to a mod, and [Phase 0 findings](docs/findings.md#phase-0-findings) records what it proved. Three Phase 0 questions are still open.

## What's built

The plan holds the design and the decisions. What each part does as built, with its dated history, is in a file under `docs/`:

| File                                             | What it holds                                                                         |
| ------------------------------------------------ | ------------------------------------------------------------------------------------- |
| [docs/drover.md](docs/drover.md)                 | The drover, its workers, news, the inbox, checks, and worktrees                       |
| [docs/playbooks.md](docs/playbooks.md)           | Playbooks and reviewers: the ones Heelr ships, using and writing them                 |
| [docs/review.md](docs/review.md)                 | The reviewer's design, and each review command as built                               |
| [docs/review-surface.md](docs/review-surface.md) | The `heelr-review` pane, its stages, its keys, and finding a review again             |
| [docs/doctor.md](docs/doctor.md)                 | `heelr doctor` and its checks                                                         |
| [docs/dock.md](docs/dock.md)                     | `heelr dock` and `heelr undock`, the panel's place in a layout, and when it refreshes |
| [docs/report.md](docs/report.md)                 | The progress report and its publishers                                                |
| [docs/demo.md](docs/demo.md)                     | `heelr demo`, with real and with fake agents                                          |
| [docs/cleaning-up.md](docs/cleaning-up.md)       | `heelr clean` and what the watcher cleans                                             |
| [docs/settings.md](docs/settings.md)             | The engineer's settings and the `heelr-settings` mod                                  |
| [docs/debug.md](docs/debug.md)                   | The `heelr-debug` dialog, and `heelr state`                                           |
| [docs/testing.md](docs/testing.md)               | Each layer of tests, the fake agent, and the mods' checks                             |
| [docs/hosts.md](docs/hosts.md)                   | What a terminal host must give Heelr, signal by signal                                |
| [docs/findings.md](docs/findings.md)             | Phase 0's answers, the live tests, and what a Herdr release changed                   |
| [docs/comparisons.md](docs/comparisons.md)       | Heelr compared with other tools and methods                                           |

## Principles

1. **One drover per space.** A space is one piece of work, which is one route, and its folder is a worktree or a folder that holds several repositories. The herd may add worktrees as it goes, in more than one repository. However many it has, the space has one drover, and that drover is the only thing the engineer has to talk to. Work that needs a plan of its own gets a space of its own: [Spaces](#spaces).
2. **The CLI owns state; agents and mods only call it.** `heelr` is deterministic and is the single writer. The drover's prompt stays short because the rules live in code, not prose. Mods are views that run `heelr … --json`.
3. **Engineer-paced.** The drover plans in question-and-response with the recommendation first. There is no autopilot loop. It never pushes, merges, or removes a worktree unless the engineer says so. An autopilot loop for some processes might come later, once this way of working has proven itself or models and harnesses have improved, and it would always be opt-in.
4. **Herdr-native.** Built on `hc` (herdr-core) and Herdr app mods only. No tmux, no Windows Terminal tabs, and no terminal `herdr` CLI. `hc` runs every agent. A Claude Code mod and a web UI are later views over the CLI, and neither is a base.
5. **Status is reported, never guessed.** Agent state comes only from `hc` status (OSC 7501). No screen scraping, no `pgrep`, and no timer that stands in for a status. One wait has a limit: a review gives a live worker 30 seconds to report a turn on the line that hands it findings. Only the status it reports says it took the line, and the limit only decides when the engineer hears that it didn't: [Delivery](#delivery).
6. **Invisible from the outside.** Heelr commits nothing of its own to a target repository and posts nothing to a pull request. Team-mates who don't use Heelr see ordinary branches, commits and review comments. The one deliberate exception is the progress report, which is opt-in per space.
7. **One review engine, two sources.** Reviewing an agent's local diff and reviewing a pull request use the same thread model, the same anchoring, and the same mod.
8. **A command checks the role of the terminal it runs in.** A command that only an agent Heelr started runs, such as `heelr run deliver` or `heelr review vote`, refuses a terminal whose `heelr.role` is another role, and the engineer's own terminal, which carries none. The engineer's commands, such as `heelr review submit`, refuse a terminal that carries any role. Each `--help` says who runs it, and the wrong one still runs it by accident: a `heelr review vote` from the engineer's terminal counts as a verifier's, and with one verifier asked it decides the finding. An agent that runs `heelr review submit` can approve its own round. The check guards against those mistakes, and doesn't prove who ran the command, because the caller sets `HC_TERMINAL_ID`. Decided on 2026-12-09: [the drover's roles as built](docs/drover.md#the-drover).

## Vocabulary

| Term           | Meaning                                                                                                                                       |
| -------------- | --------------------------------------------------------------------------------------------------------------------------------------------- |
| **Drover**     | The lead agent for a space                                                                                                                    |
| **Herd**       | The worker and reviewer agents the drover started in that space                                                                               |
| **Route**      | The space's plan: an ordered list of steps with a marker each and one `next` pointer                                                          |
| **Playbook**   | A file that says which stages a drover moves a space's work through                                                                           |
| **Reviewer**   | An agent that reads a review's round for one thing, named for the file that says what                                                         |
| **Inbox**      | Everything in the space that is waiting on the engineer                                                                                       |
| **News**       | A status change the watcher pushes to the drover                                                                                              |
| **Report**     | A read-only progress page for a space, kept current as the herd moves                                                                         |
| **Pending**    | A comment or follow-up the engineer wrote that no submission has sent to the worker yet                                                       |
| **Submission** | One review the engineer submits on a round: a verdict, with what they say and the pending comments, marks, and follow-ups it sends the worker |

A review gives each of three things an id: a letter that says what it is, and a number that counts across the review, whatever the round.

| Id   | Names                                                         |
| ---- | ------------------------------------------------------------- |
| `S1` | A submission                                                  |
| `C1` | A comment of the engineer's, or a question they asked at once |
| `F1` | A finding a reviewer recorded                                 |

A line that names a submission writes the word before the id, such as `in submission S1`. Decided on 2026-12-10, after the engineer read "the engineer approved round 3 of its review, in S1" and had to ask what `S1` was.

## Architecture

[assets/architecture.svg](assets/architecture.svg) draws what is built and what is planned, and the README shows it. The sketch below is the original design.

```text
 Herdr app (window)                         herdr-core (hc)                    disk
┌──────────────────────────────┐   ┌────────────────────────────────┐   ┌──────────────────────────┐
│ layout: heelr                │   │ space terminals, by label      │   │ ~/.local/state/heelr/    │
│ ┌────────┬─────────┬───────┐ │   │                                │   │   spaces/<space>/        │
│ │ spaces │ drover  │ heelr │ │   │  drover   heelr.role=drover    │   │     route.md             │
│ │        │ terminal│ panel │ │   │   ├ worker    heelr.run=<name> │   │     inbox.jsonl          │
│ │        │         │ herd  │ │   │   ├ worker    heelr.run=<name> │   │     news.jsonl           │
│ │        │         │ inbox │ │   │   ├ reviewer  heelr.role=…     │   │     reviews/<id>.jsonl   │
│ │        │         │ route │ │   │   └ watcher   heelr.role=watch │   │ <git-dir>/heelr/         │
│ └────────┴─────────┴───────┘ │   │                                │   │   baselines/<session>    │
│ pane mods: review, pr        │   │ events ─► watcher ─► heelr CLI │   │ refs/heelr/…/round-N     │
└──────────────┬───────────────┘   └───────────────▲────────────────┘   └────────────▲─────────────┘
               │ exec `heelr … --json`             │ hc run / send / events          │
               └───────────────────────────────────┴──── heelr CLI (single writer) ──┘
                                                          │
                                                          └─► review providers: ado, github, …
```

### Components

- **`heelr` CLI:** Rust, one static binary, which also runs the watcher. Rust is Herdr's own language. A mod runs the CLI on every refresh, so start-up time counts, and one binary installs on any machine a space lives on without a runtime.
- **Watcher:** `heelr watch`, one per space, in a terminal of its own with no parent, so it outlives the drover. `heelr up` starts it beside the drover. Until `heelr down` stops it, a command that finds a space with a live drover and no live or working watcher starts another (`up::revive`). After `heelr down`, its `watcher-down` file stops any command starting one until `heelr up` runs, even while the drover is live. It consumes `hc events --label herdr.space=<id>`, and updates the inbox and the news with no model turn. It acts on Heelr's own labels as well as `hc` status: `heelr.progress` on a worker, and `heelr.verdict`, which `heelr review submit` sets on the drover, so the drover hears of a verdict at once. The 15-second heartbeat is the fallback for a label that wasn't set. `--debug` prints each event and what came of it. Each line it prints is also kept in the space's `watch.jsonl`.
- **`hc` templates:** `heelr-drover.md`, `heelr-worker.md`, `heelr-reviewer.md`, `heelr-verifier.md` in `~/.config/herdr-core/templates/`, or `%APPDATA%\herdr-core\templates\` on Windows. The drover's should stay under 4 KB.
- **Playbooks:** Markdown files in `playbooks/` in Heelr's config folder, three of them shipped. `heelr up --playbook <name>` copies one into the space for its drover. A playbook names its reviewers, which are files in `reviewers/` beside it. A playbook guides the drover, and sets no rule: [Playbooks](#playbooks).
- **Mod `heelr`:** A side panel with the herd, the inbox, the route, and a "start drover" action when the space has none. Forked from the shipped `agents` mod. Docked by the `heelr` layout, and a dialog in any other. It runs `heelr status` again when a status or a `heelr.*` label in the space changes, which the app's `terminals()` tells it, and every 5 seconds for the rest: [docs/dock.md](docs/dock.md#when-the-panel-asks-heelr-again).
- **`heelr dock`:** Adds the `heelr` panel, on the right of the shown tab, and one line under the list of spaces to a layout the engineer already uses. `heelr undock` takes them out. A click on the line hides and shows the panel. The line gets no height in a space Heelr has nothing in. A layout has one tab bar and names its own mods, so a layout of Heelr's own replaced the engineer's Files, Changes, and tab bar. Heelr's two blocks are found by their ids, and nothing else in the layout changes. A layout the app ships is copied to `heelr` first, because the app replaces its own on every start. [docs/dock.md](docs/dock.md) has it as built.
- **Mod `heelr-settings`:** A dialog mod with the engineer's settings, in sections, each setting with its control. Laid out as the app's own Settings, the `frame-settings` mod, and opened the same way: as a dialog 880 wide.
- **Mod `heelr-debug`:** A dialog mod with an overview of the space's state, which `heelr state` prints, the news, the watcher's log, and the state folder's files. Laid out as `heelr-settings` is. It took the news and `Logs` from the panel's foot: [docs/debug.md](docs/debug.md).
- **Mod `heelr-review`:** A pane mod with the review surface for a worktree's review. Forked from the shipped `changes` mod; the gallery's `reviewer` is the closest prior art.
- **Mod `heelr-pr`:** A pane mod with a pull request's summary, policies, votes, and threads, embedding the same diff component. Redline is the closest prior art, but is GitHub and GitLab only.
- **Claude Code plugin:** Skills that teach an agent the `heelr` verbs, and a `SessionStart` hook recording the review baseline. Published through a Claude Code plugin marketplace once stable. Until then `heelr --skill` prints one manual for any agent, as `hc --skill` does: [docs/drover.md](docs/drover.md).
- **Claude Code mod:** A view of a space in a Claude Code session: the herd, the inbox, and the news in a pane, and tools that let the session call `heelr`. It's planned for Phase 5. It reads `heelr status --json --space <id>`, as a Herdr mod does, so the CLI needs no change for it. The review surface stays in Herdr. [Other hosts](#other-hosts) gives the reasons.

Mods are plain JavaScript, run by the app's embedded QuickJS engine. They're type-checked against the app's typings and against types generated from the CLI's JSON, checked by ESLint, and tested: [docs/testing.md: The mods' checks](docs/testing.md#the-mods-checks).

Each JSON output carries a `schema` number, and every one stays at 1 until Heelr's first release. Until then you install the CLI and the mods together from one checkout, and a mod that is older than the CLI isn't reported.

The agent a template starts is fixed today: `heelr-drover.md` and `heelr-worker.md` each carry `command: claude`. Once Heelr runs with another agent, that becomes a Heelr setting, so an engineer chooses the agent for the drover and for workers without editing a template. `just install-templates` already rewrites the `command` line when it installs a template. The setting is designed under [Models](#models): the agent chooses the template, and the model is an argument `heelr session` adds.

Mods can't share code, and copies of shared code in every mod drift apart. Heelr avoids the problem by keeping mods thin: all logic is in the CLI, and each mod is a renderer over JSON.

### State

- **Per space:** the state directory has a folder for each space, `spaces/<space-id>/`. Opening a session reads `route.md`, and nothing else is mandatory. The folder holds:
  - `route.md`, `inbox.jsonl`, `news.jsonl`, and `progress.jsonl`
  - `route.lock`: locked by a command while it writes `route.md`, and by `heelr run start --step` from its check until `hc` has started the worker, so two starts take turns. A command that needs both locks takes `watcher.lock` first. Phase 4, not built
  - `journal.jsonl`: the route's changes and the drover's reasons for them, which no session reads on open: [The route file](#the-route-file). Phase 4, not built
  - `pull-requests.jsonl`: each pull request `heelr pr open` opened or found, with its worktree: [Opening a pull request](#opening-a-pull-request). Phase 4, not built
  - `playbook.md`: the space's copy of its playbook
  - `reviewers/<name>.md`: its copy of each reviewer the playbook names
  - `watch.jsonl`: what the watcher wrote
  - `drover-taken.json`: the last news the drover took from the watcher
  - `watcher-heartbeat`: when the watcher last called `hc` or read an event from `hc events`, so a command can tell a stuck watcher from a working one
  - `watcher-debug`: written by `heelr up --debug`, and removed by `heelr up` without it, so a watcher started again runs with `--debug` as `heelr up` started it
  - `watcher-down`: written by `heelr down`, and removed by `heelr up`, so nothing starts the watcher in between
  - `watcher.lock`: locked by `heelr down` while it holds and ends the watcher, by `heelr up` from before it lists the terminals until its drover has started, and by another command while it decides to start the watcher, so they take turns
  - `sessions.jsonl`: the agent session each terminal Heelr started began with
  - `worktrees.jsonl`: each worktree `heelr run start --worktree` made, with its repository and its run
  - `briefs/<run>.md`: a copy of each run's brief
  - `reviews/`: from Phase 2, each worktree's review
    - `<worktree>.jsonl`: its rounds
    - `<worktree>.threads.jsonl`: what its reviewers recorded
    - `<worktree>.round-<n>.<name>.md`: the brief each of a round's reviewers read, such as `round-1.standards.md`
    - `<worktree>.round-<n>.reviewers`: the reviewers the round started with
    - `<worktree>.round-<n>.verifier.md`: the brief its verifier read
    - `<worktree>.round-<n>.fixes.md`: the findings a round handed back
    - `<worktree>.submission-<id>.md`: each round the engineer submitted
- **Per repo:** `<git-dir>/heelr/` holds session baselines. Snapshots are commit objects at `refs/heelr/<space>/<worktree>/round-N`, built with a temporary index so the engineer's index is never touched.
- **The state directory is the platform's own:** `~/.local/state/heelr/` on Linux, `%LOCALAPPDATA%\heelr\` on Windows, and `~/Library/Application Support/heelr/` on macOS. On Linux, `XDG_STATE_HOME` replaces `~/.local/state`. `HEELR_STATE` names another folder on any platform, which the tests use.
- **Logs are append-only JSONL under a file lock**, with the current view derived on read. This is because agents, the watcher and mods all write through the CLI at once and a mutable `state.json` would race. A crash can cut a write short. The next write starts a new line, and a read skips the cut line and counts it.
- **Discovery is by label:** `heelr.role`, `heelr.run`, `heelr.review`, `heelr.round`, `heelr.reviewer`, plus Herdr's own `herdr.space` and `herdr.tab`. A space's watcher carries `heelr.space` in place of `herdr.space`, so the app gives it no tab. Workers are started with `--outlive-parent`, so a drover restart re-adopts its herd by label. A command that writes state the watcher acts on, and that no `hc` event announces, also sets a label to a value that changes on every write, such as its time, so the watcher reads the file on the `labels` event and no reader polls it: `heelr run status` sets `heelr.progress` on its worker, `heelr run done` sets `heelr.done`, and `heelr review submit` sets `heelr.verdict` on the space's drover.

## Spaces

A space is one route. Two pieces of work that need separate plans are two spaces, each with its own drover. Work that shares a plan shares a space, however many branches and pull requests the plan produces. Decided on 2026-12-01.

The engineer answers one question when work starts: is this part of a route they already have, or a new one?

| The work                                              | Its shape                                                                        |
| ----------------------------------------------------- | -------------------------------------------------------------------------------- |
| Two pieces of work that don't depend on each other    | A space each, with its own worktree, branch, drover, and pull request            |
| One piece of work that produces several pull requests | One space, with a child worktree and a branch for each pull request              |
| Several writers on one pull request                   | One space, with child worktrees whose branches merge into the space's own branch |

- **Worktrees, branches, and pull requests are details of a space.** A space has one or several of each, as [the drover's worktrees](docs/drover.md#the-drover) and [PR review](#pr-review) describe. Nothing asks the engineer to choose a kind of space.
- **A tab is a view of the space's route.** It holds a terminal or a mod, and it has no route, inbox, or drover of its own. Two tabs named after two pieces of work share one drover and one inbox, so start the second piece of work as a space.
- **Heelr adds no space above a space.** The plan considered a root space for a repository, with a space under it for each piece of work, and left it out. The Herdr app's spaces are flat: a space holds tabs, and a tab holds panes. herdr-core has no spaces, only the `herdr.space` label. A parent space would be Heelr's own, and the route, the inbox, the news, the watcher, and each round's ref are all found by one space id.
- **Herdr already groups a repository's worktrees.** The shipped `worktree` mod's New worktree runs `git worktree add` and then `space.new` in the new folder, so a worktree is a space. The shipped `spaces` sidebar draws each such space under the space that's in the repository's main checkout. It works the grouping out from git on each refresh and stores none of it. Read from herdr-app `256acfa`.
- **What it costs:** a drover for each piece of work uses more tokens than one drover for a repository, and the engineer has an inbox in each space.
- **A concern, with no decision yet:** a space is one worktree's work, so work that spans several spaces has nothing above its drovers to plan across them or to order what they do. Heelr might need a layer above the drover for that, and would add it only when a real piece of work needs it. Raised on 2026-12-03.

Not built yet:

- **`heelr new <slug>`:** makes the worktree and its branch, opens a space on it, and runs `heelr up` there. It has to be less work than a new tab, or the tab is what an engineer uses. The `worktree` mod makes the worktree and the space in one step when it's given `{branch, tab, argv}`. On 2026-12-01 one `tab.new` with `argv` left its tab at a shell prompt with no agent running. That isn't explained yet, and `heelr new` depends on it.
- **What waits, across spaces:** the line `heelr dock` puts under the list of spaces counts what waits in each space. With a drover for each piece of work, the engineer starts from that line, so it has to name each space that waits and open it.
- **Grouping in a bare clone:** the sidebar groups worktrees under a space in a checkout whose git folder is its own `.git`. A bare clone with its worktrees beside it has no such checkout, so its spaces aren't grouped. Either the `heelr` layout carries a copy of the `spaces` mod that groups by repository, or Herdr is asked to.
- **Splitting a space:** work that starts as one route can turn out to be two. `hc` can label a terminal into another space, and the watcher drops it from the first without news. Nothing moves a route's steps, a run's records, or a review to the second space.

## The drover

`heelr up`, built in Phase 1, starts a space's drover and its watcher. `heelr up --prompt` ends a new drover's task with the engineer's first request, and a drover that's already running doesn't get it. The drover starts each worker with `heelr run start`. A worker reports with `heelr run status` and hands in its run with `heelr run deliver`, which runs the repository's checks. The watcher turns status changes into news for the drover, and `heelr inbox` lists what waits on the engineer.

For each part as built, see [docs/drover.md](docs/drover.md): starting, delegating, progress, news, the inbox, checks, and worktrees.

### Worktrees not built yet

`heelr run start --worktree` makes a run's worktree and records it in `worktrees.jsonl`: [the drover's worktrees as built](docs/drover.md#the-drover). Three parts of the design aren't built:

- **`--repo <folder>`, not built:** names the repository when it isn't the one the drover's folder is in, so a space under an organisation's folder can work in each repository there. [A space that isn't a repository](#a-space-that-isnt-a-repository) asks whether to require it there.
- **Strays, not built:** a worker can still make a worktree on its own. `hc ls` gives each terminal's live folder, so `heelr status` would show a run whose folder is neither the space's own folder, nor a recorded worktree, nor a folder inside one of them. Heelr wouldn't adopt or remove it. Whether `hc ls` still gives the live folder after a terminal changes folder on Linux isn't measured yet, and the rule depends on it.
- **Removing, not built:** Heelr would remove only what it recorded, only when the engineer says so, and would refuse a worktree with work that is uncommitted or not yet pushed. [Removing declined work](#removing-declined-work) asks how to remove a branch the engineer declined.

### Playbooks

A playbook is a Markdown file that says which stages a drover moves a space's work through, such as research, design, plan, implement, test, and review, and what each stage's brief asks of a worker. `heelr up --playbook <name>` starts a drover with one. Built on 2026-12-04.

- **Why:** dogfooding showed that one fixed way of working is too narrow. Engineers already publish how they work with agents as skills, and they differ: one starts from a spec, another from an interview, another from principles. A playbook lets the engineer choose, and change the choice for each space.
- **It guides, and the CLI still enforces.** A playbook is prose the drover reads. The checks, the review, and the engineer's gate are code, and no playbook turns them off. Principle 2 holds: the rules that must hold are in the CLI.
- **The repository's conventions come first:** [The repository's conventions first](#the-repositorys-conventions-first). A playbook is for exploring a way of working, and a mature project's own way is in its `AGENTS.md`.
- **Heelr ships three to explore:** `addy-osmani`, `lauren-tan`, and `matt-pocock`, each written from that engineer's public, MIT-licensed skills. Each takes the skills that fit any repository, and names its sources.
- **The engineer adds their own** as a Markdown file in `playbooks/` in Heelr's config folder. Nothing is committed to a repository, so Principle 6 holds.
- **A space keeps a copy of its playbook,** so a drover that takes over reads what the last one read, and an edit to the file doesn't change work that's under way.
- **A playbook and the route:** the playbook says how any work moves, and the route says where this work is. In Phase 4 a step can name the stage it belongs to, and the route doesn't copy stages as steps: [Steps from a playbook](#steps-from-a-playbook).
- **A playbook and the review:** a playbook names the reviewers that a round of its review starts, and each shipped playbook's review stage says what they read for: [Reviewers as files](#reviewers-as-files).

For the shipped playbooks, the commands, and how to write one, see [docs/playbooks.md](docs/playbooks.md).

### The repository's conventions first

Heelr's default is to work by the conventions of the repository under work. A playbook stays, for exploring. Decided on 2026-12-08.

- **Why:** a mature project has settled how it works, and keeps that in its `AGENTS.md`, or a file for one agent such as `CLAUDE.md` or `GEMINI.md`, with files such as `REVIEW.md` and `DESIGN.md` beside them. Those files are the project's own playbook: its team and every agent read them, with Heelr or without. A playbook from Heelr's config folder that differs from them would have the herd work one way and the team another.
- **Playbooks are for exploring.** They let the engineer try another engineer's skills, and compare ways of working on one task, especially on a new project that has no conventions yet. What works belongs in the project's own files, where Principle 6 leaves it: the team writes it, and Heelr only reads it.
- **The templates name the files.** Before it plans, the drover reads `AGENTS.md` at the root of each repository it works in, and any instruction file there for one agent, such as `CLAUDE.md`. A worker reads them before it changes anything, with the files they or the brief name, such as `DESIGN.md`. Since 2026-12-11 the templates and `reviewers/standards.md` give `CLAUDE.md` as the one example, because each agent reads every word of them in every session. Each template's own rules win over the repository's, so a file that says to push or to work in a new worktree doesn't override the engineer's gate. A brief names the sections that apply and doesn't copy them. Built on 2026-12-08. Until then an agent read the files only when its harness did, and each harness reads its own. Claude Code reads `AGENTS.md` only when there's no `CLAUDE.md`, since version 2.1.277. Gemini CLI reads `GEMINI.md` unless its `context.fileName` setting adds `AGENTS.md`. Both were read on 2026-12-08 from reports, and neither from the vendor's own documentation: [DevOps.com: Claude Code Adds AGENTS.md Fallback](https://devops.com/claude-code-adds-agents-md-fallback-cutting-instruction-file-sprawl), [anthropics/claude-code#6235](https://github.com/anthropics/claude-code/issues/6235), and [Inventive HQ: How Each CLI Reads Project Context](https://inventivehq.com/blog/claude-md-vs-agents-md-vs-gemini-md). `AGENTS.md` comes first because most agents read it. Antigravity CLI, which replaced Gemini CLI for most accounts in 2026, reads both `AGENTS.md` and `GEMINI.md`: [Antigravity: Customization discovery](https://antigravity.google/docs/customization-discovery/) and [Antigravity: Migration](https://antigravity.google/docs/cli/gcli-migration/).
- **The repository decides.** A repository can adopt a playbook by pointing to it from its `AGENTS.md` or `REVIEW.md`, and the playbook is then one of its conventions. Heelr's own `AGENTS.md` points to the Awesome Humans of Rust conventions in the same way. A team can keep one playbook for all its repositories this way, with a short `AGENTS.md` in each. A playbook the engineer chooses to explore with is a trial. If one of its stages conflicts with the repository's files, such as on a commit trailer or a branch name, the drover follows the repository and tells the engineer. The drover's own rules still win over both. Built on 2026-12-08. For a repository to name its playbook so `heelr up` uses it without `--playbook`, see [Another playbook as the default](#another-playbook-as-the-default).
- **No playbook file in a repository.** A team shares its way of working by writing it into its `AGENTS.md`, which needs nothing from Heelr. A team that wants to share a playbook to explore with could still have `heelr.json` name a path, as it does for a check. That waits until someone asks for it.
- **The rest that follows the repository:** the `default` playbook has no stages, so a drover without a playbook plans as its template and its repository say. The `standards` reviewer judges by the repository's `REVIEW.md`, then its instruction files: [Reviewers as files](#reviewers-as-files). `heelr run deliver` runs the checks the repository's `heelr.json` names.
- **Open:** [A repository's own way of working](#a-repositorys-own-way-of-working).

For the templates as built, see [docs/drover.md](docs/drover.md).

### Reviewers as files

A reviewer reads a round for one thing, a Markdown file says what that is, and a playbook names its reviewers. Decided and built on 2026-12-05. For the shipped reviewers, the commands, and how to write one, see [docs/playbooks.md: Reviewers](docs/playbooks.md#reviewers).

- **Why:** the reviewer, the security reviewer, and the adversary are fixed in the code. An engineer who wants a reviewer for lean code, for tests, or for architecture has no place to put one, and each shipped playbook's own review runs outside Heelr's round.
- **What the published reviewers show:** eight were read on 2026-12-05, among them ponytail's `ponytail-review`, Addy Osmani's `code-review-and-quality`, Lauren Tan's `adversarial-review`, Matt Pocock's `code-review`, and the review skills of superpowers, gstack, and compound-engineering. Each is two things. One is a process: fix the diff, start reviewers with a fresh context, gather findings, print a report. `heelr review` already does that. The other is one or more lists of what to read for, and that list is the part to take.
- **The word:** reviewer is the kind, and each has a name, such as `standards`, `security`, `adversary`, or `ponytail`. The one built in takes the name `standards`, so reviewer is free to mean any of them, and it's the word every published one uses. The commands, the flag, the folder, and the label say reviewer. Since 2026-12-06 the rest says it too: the plan, the other docs, the code's `Reviewer` type, and the state files. Reader is left to mean a person who reads a page.
- **A reviewer's file is only what to read for.** It's the text a round's brief puts under `What to read for`, as the security reviewer's and the adversary's texts in `crates/heelr/src/reviewer.rs` are today. Its front matter can hold `description`, `source`, `skill`, and `brief`. `skill` names the published skill the file was written from, as a record alone: a reviewer holds its own text and never runs a skill, because a skill differs from machine to machine, brings a report format of its own, and can sit in the repository where the work under review could change it. `brief` says the reviewer is given the brief of the run that made the work.
- **The CLI keeps the rest:** the frozen round, what a reviewer can run, the finding and its evidence, the verifier, the verdicts, and the engineer's gate. A reviewer's file can't change how a finding is recorded, so a published reviewer's own output format is left out when its list is taken.
- **Where they are:** `reviewers/` in Heelr's config folder, beside `playbooks/`. Heelr ships `standards`, `security`, and `adversary` there with the texts it had in the code, and `just install-playbooks` copies them. The binary holds the same three files, so a review with no playbook needs nothing installed.
- **A default playbook holds the default.** `default` names `security`, `adversary`, and `standards`, and has no stages. When its drover starts, a space without a playbook gets a copy of `default`. Heelr takes it from `default.md` in the config folder, or from the binary when the folder has none. So every space's reviewers come from one place, a playbook's `reviewers` line, and the engineer can read and change the default. A drover isn't pointed at a playbook with no stages. Decided and built on 2026-12-06: the three were a list in the code until then, which a space with no playbook got and nothing could change.
- **`standards` judges by the standards of the repository under review.** Its file, `reviewers/standards.md`, says where they are. First is that repository's `REVIEW.md`, then its `AGENTS.md` and any instruction file for one agent, such as `CLAUDE.md`. Widened from `AGENTS.md` or `CLAUDE.md` on 2026-12-08. A repository can have none of them, or files that don't say how code is written or reviewed. Then the file lists what a careful reviewer reads for in any codebase. Heelr wrote the list in its own words from `five-axes`, `sceptic`, `minimalist`, and `ponytail`, and from the published skills they follow: `code-review-and-quality`, `adversarial-review`, and `ponytail-review`. The file names those skills and their repositories in its front matter alone. Its body goes into every round's brief, so it carries no attribution sentence, unlike the other reviewers. It keeps one line for a security fault or a risk to data, because a playbook such as `matt-pocock` starts no `security` reviewer. It leaves out the rest of what `security` and `adversary` read for. It also leaves out what a repository decides for itself, such as style. Decided on 2026-12-10. Until then that case had one line: a bug, a security fault, a risk to data, or a break with the pattern of the code around the change. No shipped file holds the standards. Heelr adds two lines to the brief. The first says how to read the round's copy of `REVIEW.md`. The second, added on 2026-12-10, names the round's other reviewers that read it. It leaves out one the base's `heelr.json` turns off, and one that said it couldn't read the round. It also leaves out one whose terminal ended before it said it's done. So `standards` reads for security only when no `security` reviewer reads the round. The watcher starts `standards` after a round's other reviewers, so its brief names none whose start then fails. Until 2026-12-06 it was named `rules` and had no file, so nothing in `reviewers/` said what it judged by.
- **The `reviewers` line is the whole list.** A playbook names its reviewers in its front matter, such as `reviewers: standards, spec`, and a round starts those and no other. A playbook without the line, and a space without a playbook, get the reviewers of the default playbook: `security`, `adversary`, and `standards`. Each shipped playbook names only the reviewers its own review skill asks for. `heelr up --playbook` copies each named reviewer's file into the space beside its copy of the playbook, and the watcher reads those copies and never the work under review. Decided on 2026-12-07. The first build started `standards` in every round whatever the line said, and each shipped playbook named Heelr's three beside its own, so a reader couldn't tell from the line what a round would start.
- **A round keeps its own list.** The watcher writes the reviewers a round starts with to `reviews/<worktree>.round-<n>.reviewers` before it starts the first, and every later check of that round reads the file: who it waits for, whether it's clean, how it closes, and which name `--reviewer` takes. A playbook that changes while a round is read changes the rounds after it. `verifier` and `fixes` can't name a reviewer, because a round keeps a file of its own under each name beside the briefs.
- **The settings still apply.** `false` at a reviewer's name under `review` in the base's `heelr.json` turns that reviewer off, whichever playbook names it, and `standards` like any other. When it turns off every reviewer of a round, the first of the round's list reads it, because a round with no reviewer never ends. Nothing limits how many reviewers a playbook names. A limit of four was built first and removed on 2026-12-05, before it merged: each reviewer is an agent session for every round, and the engineer who writes the list decides what that's worth. A playbook's process isn't Heelr's to cap, and its cost is Heelr's to show: `heelr up` names the reviewers each round starts and says each is a session, and the token report is to give the cost.
- **The reviewers Heelr ships,** each written from its source and naming it, as the playbooks do:
  - `ponytail` from `ponytail-review`
  - `five-axes` from Addy Osmani's `code-review-and-quality`
  - `sceptic`, `architect`, and `minimalist` from Lauren Tan's lenses
  - `spec` from Matt Pocock's spec axis
  - **The shipped playbooks' reviewers:** each names the ones its own review skill asks for, and none of the default's: `five-axes` for `addy-osmani`, `sceptic`, `architect`, and `minimalist` for `lauren-tan`, and `standards` and `spec` for `matt-pocock`. Until 2026-12-07 each added its own to `security`, `adversary`, and `standards`.
- **Commands:** `heelr reviewer list` and `heelr reviewer show <name>`, as for playbooks. `heelr up --playbook` refuses a playbook that names a reviewer that isn't there, before anything starts. `--reviewer` on `heelr review finding` and `heelr review done` replaces `--reader`, which still works.
- **How a named reviewer is told apart:** its terminal has the role `reviewer` and the label `heelr.reviewer=<name>`, so whatever follows a reviewer follows it. Its findings record under its name. `standards` records as `standards`. State written before 2026-12-06 named the field `reader` and the built-in one `reviewer` or `rules`, and Heelr reads each.
- **Not the same as a slice:** [The reviewer](#the-reviewer) plans reviewers that `heelr.json` names for the paths of a large diff. That isn't built, and it divides one reviewer's reading. A playbook's reviewers each read the whole change for one thing.

[Models](#models) designs a reviewer on another model, and [Reviewers by the size of the change](#reviewers-by-the-size-of-the-change) is still open.

## Review

### One engine

| Concern    | Decision                                                                                                                        |
| ---------- | ------------------------------------------------------------------------------------------------------------------------------- |
| Scope      | Session baseline recorded at `SessionStart`; a preflight reports `READY`, `NO_CHANGES` or `ALREADY_OPEN`                        |
| Snapshots  | Frozen rounds at `refs/heelr/<space>/<worktree>/round-N`, with "since last review"; commits are allowed during a review         |
| Threads    | Line, range, file and general comments; suggestions; stable ids; re-anchoring with an `outdated` flag                           |
| Verdict    | Request changes, Comment, Approve                                                                                               |
| Questions  | Ask on any comment, answered while the review is open; the recipient is never a typed mention                                   |
| Findings   | Agents post their own findings into the review before the engineer opens it                                                     |
| Resolution | The agent proposes `fixed`, `wontfix`, `answered` or `will-change` with a note; only the engineer closes a thread               |
| Routing    | An accepted finding becomes work, a declined one that constrains future work becomes a decision, an explanation stays in thread |

Round refs carry the space id and the worktree's name because refs belong to the repository, not the worktree. A ref without the worktree's name would be one ref for every worktree of a clone, so two reviews in two worktrees would overwrite each other's rounds. Heelr keeps review state in the space's state folder, one review for each worktree.

Nothing blocks a commit during a review: snapshot rounds freeze what's read, so commits are allowed. The mod shows a "changed since this round" banner instead.

### What's built of the review

Rounds, findings and votes, the three reviewers and the verifier, the watcher's part, the diff, comments, questions, marks, follow-ups, and submitting are built. [docs/review.md](docs/review.md) has each as built. The `heelr-review` pane is built to stage 1, and [docs/review-surface.md](docs/review-surface.md) has it, with its stages, its keys, and how a review is found again.

### The reviewer

Every run is read by a reviewer agent before the engineer looks at it. The reviewer is part of Heelr, as checks are: a run with no review isn't shown as ready. Only the engineer approves a run. A reviewer never approves, merges, or closes a thread, and a review with no findings is news, never a verdict.

The design:

| Part                      | Decision                                                                                                                                                                                     |
| ------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Who reads it              | A reviewer for each slice, a security reviewer, and an adversary. The security reviewer is built in, and each of the three has a setting                                                     |
| Who starts it             | Heelr, when `heelr run deliver` passes the checks. The worker doesn't start it and can't skip it                                                                                             |
| Who it is                 | A fresh agent from the `heelr-reviewer` template, labelled `heelr.role=reviewer`, `heelr.review=<worktree>`, and `heelr.run=<run>` when a run made the work, in the worktree. It never edits |
| What it reads             | The run's brief, and the diff from the review's baseline to the working tree, with uncommitted and untracked files                                                                           |
| What it judges by         | The repository's own rules. Heelr carries none                                                                                                                                               |
| What a finding is         | A defect the author must act on, with a failure scenario and the evidence the reviewer read. No praise, no style, nothing on code the diff didn't change                                     |
| How a finding is recorded | With `heelr review finding`, one call for each. Nothing reads the reviewer's screen                                                                                                          |
| Who checks it             | A verifier agent that tries to refute it. Only a finding that survives reaches anyone                                                                                                        |
| Where it goes             | Into the worktree's review, as a thread the reviewer wrote. The worker gets the ones at or above the must-fix level at once                                                                  |
| How many rounds           | Until one round is clean, or three have run. Then the run waits in the inbox for the engineer. Both numbers are settings                                                                     |

Each finding is its own record, which a program can sort and follow between rounds.

[docs/review.md: The reviewer's design](docs/review.md#the-reviewers-design) has each part. It covers the three reviewers and the verifier, when a review runs, what the reviewer is told, a finding, verifying, where findings go, the settings, a brief's own read, and what it costs.

### Delivery

Submitting writes the round to a file and sends the target terminal a one-line pointer, `heelr review read <id>`, which avoids the paste truncation other mods hit above about 8 KB. [Submitting as built](docs/review.md#submitting-as-built) says what exists. If the target is blocked, the round waits in the inbox and the watcher delivers it once the agent isn't. Heelr starts a stopped target again at once, so its round doesn't wait.

A stopped target is one whose terminal has ended, or whose agent has ended and left a shell. Heelr starts the agent again in a new terminal with the run's labels and the session it had, `claude --resume <session>` for Claude Code, and delivers the round once it reports `idle`. [Phase 0 findings](docs/findings.md#phase-0-findings) records the test. An agent that can't resume a session gets a new one, with the run's brief and the round.

A target that's live has taken its line when it reports `working`, or a later turn. `hc send` watches for that for 5 seconds, and an agent can be slower to start, so a review gives a worker that hasn't reported a turn on its findings' line 30 seconds before it stops for the engineer. Heelr never types the line again, because it might wait in the agent's prompt. Decided on 2026-12-08, after a hand-back that started no turn went unreported: [issue 43](https://github.com/si618/heelr/issues/43).

A live worker that's idle gets its line about 0.35 seconds after `heelr review submit` starts. Most of that time is in `hc`. `hc send` takes about 205 ms, mostly its pause between the paste and Enter. A listing of the space calls `hc ls` twice, at about 50 ms each. Until 2026-12-09 the command listed the space twice, and the line took about 0.45 seconds. Heelr lists the space once for a submission, and doesn't cache a listing or skip `hc`'s pause to go faster. A wait longer than that is a worker in the middle of a turn, a blocked worker, or a draft in the worker's terminal, which `hc` waits for. Measured and decided on 2026-12-09: [Submitting as built](docs/review.md#submitting-as-built).

Ask delivers a question the same way, at once, and the agent answers with `heelr review reply`.

### Who a comment is for

Nobody types a mention to address an agent. Each comment has two actions instead:

- **Comment:** adds the comment to the round, pending. Heelr delivers it when the engineer submits.
- **Ask:** sends a question now, and the answer appears in the thread while the review stays open.

Who receives it depends on the review:

|                            | Diff review                                   | PR review                                                                                                   |
| -------------------------- | --------------------------------------------- | ----------------------------------------------------------------------------------------------------------- |
| A comment                  | Goes to the agent whose diff it is, at Submit | Stays pending, and goes to the pull request when the engineer publishes. No agent acts on it                |
| An Ask                     | Goes to that agent now                        | Goes to the reviewer agent in the space now. The question and the answer stay local and are never published |
| Another reviewer's comment | Doesn't apply                                 | Reaches an agent only when the engineer routes it there                                                     |

In a diff review the agent is the only other party, so the recipient is inferred. In a PR review the reviewers are people, so an agent takes part only when the engineer asks it to.

A mention has one use: choosing among several agents. An Ask goes to the run that owns the diff. One that starts with a role or a run name, such as `@reviewer` or `@fix-anchors`, goes to that agent, and the Ask action offers the same choice as a list. Heelr removes the mention before it publishes anything.

Addressing never depends on the text of a comment, for two reasons. A stray `@claude` could reach a pull request, where Azure DevOps or GitHub would treat it as a person. And Heelr isn't tied to one vendor's agent.

### PR review

`heelr pr <id-or-url>` opens a pull request for review, with the `heelr-pr` mod. Comments stay pending locally until the engineer publishes, and agent findings arrive as pending comments the engineer can keep, edit or discard. Where it opens depends on whose pull request it is:

| The pull request                   | Where it's reviewed                                                                 | Why                                                                                                                                                             |
| ---------------------------------- | ----------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Someone else's, or other work      | A space of its own: a worktree at the PR head, and a reviewer agent beside it       | It's a different piece of work, with no route. It needs its own checkout, it's removed when the engineer has voted, and it works for someone who runs no drover |
| The one this space's work produced | This space: the worktree it came from, with the worker that wrote it and its briefs | The code, its author, and the plan are already here, and a reviewer's comment has to reach that worker                                                          |

- **How Heelr tells them apart:** a pull request is the space's own when its head branch is the branch of a worktree the space recorded. `heelr pr open` records the pull request with that worktree, so the space knows it without asking the provider.
- **Addressing in a space's own pull request:** the review's reviewers are still people, so a comment the engineer writes stays pending and no agent acts on it. A reviewer's comment that the engineer routes goes to the run that owns the worktree, as [Who a comment is for](#who-a-comment-is-for) says. An Ask goes to that run too, because it wrote the code.
- **What isn't designed:** this case was added on 2026-11-19, and the plan's PR review was written for the first. [A space's own pull request](#a-spaces-own-pull-request) lists what's open.

The provider is chosen from the remote URL and sits behind one interface:

| Operation                 | Azure DevOps                                   | GitHub                            |
| ------------------------- | ---------------------------------------------- | --------------------------------- |
| Auth                      | Token from `az account get-access-token`       | `gh` CLI                          |
| PR, base and head         | REST 7.1, iterations                           | `gh pr view`, `gh api`            |
| Threads: list, add, reply | PR threads                                     | Review comments                   |
| Thread state              | Active, resolved, won't fix, closed            | Resolved or not                   |
| Verdict                   | Vote (approve, with suggestions, wait, reject) | Approve, request changes, comment |
| Gates                     | Branch policies, required reviewers            | Checks, required reviews          |
| Suggestions               | Not native: rendered as a code block           | Native suggestion blocks          |

Each provider declares its capabilities, and the mod hides what a provider can't do. Azure DevOps comes first, and no gallery mod supports Azure DevOps at all. GitLab and others are a new provider module, with no change to the engine or the mods.

The same interface serves the outbound direction: `heelr pr open` assembles a pull request from the route, the run, and the checks, and opens it through the provider once the engineer confirms. [Opening a pull request](#opening-a-pull-request) has the design, and [What a provider gives the route](#what-a-provider-gives-the-route) lists the operations it needs.

## The route

A route is a space's plan: what the space is for, its steps in order, a marker on each, and one `next` pointer. It states the plan as it stands, and a journal keeps the reasons. Designed on 2026-12-11 for Phase 4, and nothing of it is built. [Building the route](#building-the-route) splits it into pull requests, and [The route and pull requests](#the-route-and-pull-requests) lists what's open.

- **Deliberately small:** a step is a line and a run, and the brief holds the detail. The route repeats nothing the inbox, the news, or a brief already holds.
- **The drover plans in a selector dialogue, recommendation first.** It writes each step through `heelr route`, never into the file, as Principle 2 asks.
- **It replaces the plan the drover keeps in its conversation.** Until Phase 4 the drover's template keeps the plan there, so a drover that's lost takes it with it: [heelr#76](https://github.com/si618/heelr/issues/76) part 6.
- **Position is said in plain English,** such as "2 of 4 steps done. `anchor-move` is active, and `docs` is next." The progress report shows the same.

### The route file

`route.md` is in the space's state folder. `heelr route` writes it whole, to a temporary name that it renames over the old file, under `route.lock`, so a reader never sees half a route. It's Markdown so a person can read it, and only the CLI writes it.

```markdown
# Anchors that follow their lines

Make a review thread's anchor follow its line when lines are added above it.

base: main
next: docs

- [DONE] `anchor-parse`: Parse anchors from a diff
  - run: anchor-parse
  - approved: 7c1e0f3a9d42b85e61f0c3d7a2b94e8f05d6c1a3
- [ACTIVE] `anchor-move`: Move an anchor when lines are added above it
  - run: anchor-move
  - done when: a thread on line 10 shows on line 12 after two lines are added above it
- `docs`: Document how anchors move
  - stage: Implement
```

- **The route's head:** a title, a paragraph on what the space is for, the base branch that branch health and `heelr pr open` measure against, and `next:`.
- **A step:** its marker, its id, and a one-line title. Under it, four lines that can each be left out: `run`, the run that works on it, `done when`, what has to be true for the engineer to approve it, `stage`, the playbook stage it belongs to, and `approved`, the git tree of the work the engineer accepted, which `heelr run done --accepted` writes.
- **A step's id:** kebab-case, from 1 to 64 characters, unique in the route. It's what every command names, and it's the run's name unless the drover gives another.
- **`next:`** names one step that's in the route and has no marker, or `none`. It's what the drover starts next, and nothing starts it on its own.
- **`next` moves on** when the step it names gets a run that `hc` started, becomes `[DONE]`, or is removed. It moves to the first step after that one with no marker, and from the route's first step when none after it has one, or to `none` when no step has one. So `heelr run start --step`, `heelr route done`, `heelr route remove`, and a read that writes a step's `[DONE]` back all move it, and no command leaves `next` naming a step that's done or gone: [Whether next moves on its own](#whether-next-moves-on-its-own).
- **No history:** what a step tried, why it changed, and which runs failed on it aren't in the file. The news, the inbox, and the journal hold them.
- **A file the CLI can't read** is an error that names its line, and no command writes over it. Only an engineer who edits the file by hand can make one.

The journal is `journal.jsonl` in the same folder, append-only like the other logs. Every `heelr route` command that changes the route appends a line for what it changed, and `heelr route note` appends the drover's reasons, such as the option the engineer chose and why. No session reads it on open. `heelr route journal` prints it, for a drover that needs a reason the route doesn't hold.

### Markers

A step's marker is the state of the run that works on it, so the route says who moves next. Decided on 2026-12-03, when `[ACTIVE]` replaced `[WIP]` and `[READY]` was added.

| Marker      | What it means                                              | Who moves next                     |
| ----------- | ---------------------------------------------------------- | ---------------------------------- |
| None        | Not started                                                | The drover                         |
| `[ACTIVE]`  | A run works on the step, or the run's review is going on   | The agents                         |
| `[READY]`   | The checks and the review passed, and the run waits on you | You, to approve or ask for changes |
| `[BLOCKED]` | A worker is blocked, the run failed, or its review stopped | You, to get it moving again        |
| `[DONE]`    | You approved the run                                       | Nobody                             |

- **`[READY]` is the word the news and the inbox already use,** for the same state. The progress report can print it as "ready for you", so a reader doesn't take it for ready to start.
- **An approval makes `[READY]` `[DONE]`,** and a request for changes makes it `[ACTIVE]` again.
- **A run that failed is `[BLOCKED]`, and one the engineer ended has no marker.** That a run tried the step is history, which the news and the inbox hold.
- **`[BLOCKED]` has several causes, and the route doesn't tell them apart.** The inbox does. A marker for each is where the route would start to repeat the inbox.

#### How a marker follows its run

While a step's run isn't done, its marker comes from the run's last news, which the watcher already records, with one exception: once the run is `approved`, the step stays `[DONE]` until the next delivery or verdict. One function applies that rule, and every command that reads the route uses it.

| The run's last news                                                          | Marker                                                                        |
| ---------------------------------------------------------------------------- | ----------------------------------------------------------------------------- |
| None yet, `working-again`, `turn-ended`, `reviewing`, or `changes-requested` | `[ACTIVE]`, or `[DONE]` after `approved` for `working-again` and `turn-ended` |
| `ready`                                                                      | `[READY]`                                                                     |
| `needs-you`, `failed`, or `review-stopped`                                   | `[BLOCKED]`, or `[DONE]` after `approved` for `needs-you` and `failed`        |
| `approved`                                                                   | `[DONE]`                                                                      |
| `done`, from `heelr run done --accepted`                                     | `[DONE]`                                                                      |
| `done`, from `heelr run done --dropped`                                      | None                                                                          |

- **A read keeps the file current.** A command that reads the route and finds a marker that differs from the file writes the file again, under the lock. So the file a person opens matches what `heelr route show` printed last. A read that finds `route.lock` taken treats a reservation with no terminal as a start in progress, skips the write, and prints what it worked out, so `heelr route show` and the panel never wait for a start, and the next read writes it.
- **`heelr run done` writes the last marker.** `heelr clean` removes a run's news an hour after it's done, so the marker of a done run can't come from the news. The news can't say whether the engineer kept the work either: a run with no review is never `approved`. So for a run on a step, `heelr run done` takes `--accepted` when the engineer accepted or merged the work, and `--dropped` when they dropped it, and refuses to guess without one. It writes `[DONE]` or no marker to the step before it records `done` news, and the step keeps it. With `--accepted` it also writes the tree of the run's last delivery as the step's `approved:` line, whatever that delivery's verdict was, because the engineer's acceptance covers the work as it was last delivered, and `heelr clean` later removes the `progress.jsonl` record that holds it. It refuses `--accepted` for a run with no delivery: the worker delivers first, or the drover ends the run with `--dropped` and marks the step with `heelr route done`.
- **An approval holds until the next delivery or verdict.** This is the one exception to the last news. After `approved`, `working-again`, `turn-ended`, `needs-you`, and `failed` leave the step `[DONE]`. A worker takes turns on approved work to answer a question or report progress, and the watcher makes that news whether or not the work changed: [docs/drover.md: The drover](docs/drover.md#the-drover). A new delivery's `reviewing` or `ready`, or `changes-requested`, sets the marker from the table again.
- **`heelr pr open` opens only the work the engineer approved.** `heelr run deliver` records the git tree of the work it delivers. `heelr pr open` checks against the step's `approved:` line once the run is done, and against the delivery the run's last verdict approved while it isn't. A live run with no review, or whose last verdict isn't an approval, has no tree to check against, so the drover ends it with `heelr run done --accepted` before `heelr pr open` takes its branch. It refuses a branch whose tip doesn't hold that tree, such as after a rebase, until the worker delivers again and the engineer approves it: [Opening a pull request](#opening-a-pull-request). A delivery outside a repository records no tree, and has no branch to open.
- **`turn-ended` is `[ACTIVE]` before an approval.** The worker asked something or stopped early, and the drover acts on it first. The inbox tells the engineer when they're needed.
- **A step can be done with no run.** `heelr route done <id>` marks one `[DONE]` when the engineer says its work was done another way, such as by hand. It refuses a step with a run that isn't done.

#### Nothing new tells the watcher

A marker needs no label like the `heelr.verdict` that [PR #78](https://github.com/si618/heelr/pull/78) added. That label exists because the watcher sends news of a verdict, and no `hc` event announced the write. The watcher doesn't act on a marker: each marker change follows news the watcher made itself, or `heelr run start`, whose terminal `hc` announces. The `heelr` panel reads the route every 5 seconds, as it reads the inbox: [docs/dock.md](docs/dock.md#when-the-panel-asks-heelr-again). A route edit that nothing else follows, such as `heelr route next`, reaches the progress page at its next render. [A label for a route edit](#a-label-for-a-route-edit) asks whether that's soon enough.

### The route's commands

The drover changes the route only through these. Each prints the route as it stands after the change, and `--json` gives it with `schema` 1.

| Command                                                                                        | What it does                                                                                          |
| ---------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------- |
| `heelr route show [--health] [--json]`                                                         | Prints the position, the steps with their markers and runs, and `next`. `--health` adds branch health |
| `heelr route set [--title <text>] [--about <text>] [--base <branch>]`                          | Makes the route, or changes its head                                                                  |
| `heelr route add <id> <title> [--after <id> \| --first] [--done-when <text>] [--stage <name>]` | Adds a step, at the end unless `--after` or `--first` says where                                      |
| `heelr route edit <id> [--title <text>] [--done-when <text>] [--stage <name>]`                 | Changes a step's lines                                                                                |
| `heelr route move <id> (--after <id> \| --first)`                                              | Reorders a step                                                                                       |
| `heelr route remove <id>`                                                                      | Removes a step, and moves `next` on when it named it. Refuses one whose run isn't done                |
| `heelr route next (<id> \| --none)`                                                            | Sets `next`. Refuses a step that has a marker                                                         |
| `heelr route done <id>`                                                                        | Marks a step whose run is done, or that has none, `[DONE]`, and moves `next` on when it named it      |
| `heelr route note <text> [--step <id>]`                                                        | Appends a reason to the journal                                                                       |
| `heelr route journal [--step <id>] [--json]`                                                   | Prints the journal                                                                                    |

- **Who runs them:** `show` and `journal` run anywhere, and a read in any terminal can write the markers it works out, and `next`, back to the file, as [How a marker follows its run](#how-a-marker-follows-its-run) says. The commands that write run in the drover's terminal and in the engineer's own, and refuse a worker, a reviewer, and a verifier, as Principle 8 asks: [Who writes the route](#who-writes-the-route).
- **`--base` defaults** to the branch the repository's `origin/HEAD` names when `heelr route set` makes the route.
- **The JSON a mod reads:** `title`, `about`, `base`, `next`, `position` as [The route](#the-route) words it, and `steps`, each with `id`, `title`, `done_when`, `stage`, `marker` as `null`, `active`, `ready`, `blocked`, or `done`, `run`, and `approved`. `health` is `null` without `--health`. The types go in `mods/types/heelr.d.ts`.
- **`heelr --skill` and the drover's template** name the commands, and leave their options to `--help`.

### A step's run

`heelr run start <name> --step <id> --brief <file>` starts a run on a step, as [A step's owner](#a-steps-owner) proposed.

- **It refuses before anything starts:** a step that isn't in the route, and a step whose run isn't done. A step has one run at a time, so the route always says which run moves it.
- **It starts or checks the watcher first,** as `heelr run deliver` does, and only then takes `route.lock`, so the order is always `watcher.lock` before `route.lock`.
- **It holds `route.lock` from its check until `hc` has started the worker.** Under the lock, it checks that the step has no run that isn't done, writes the new run's name on it, starts the worker, and moves `next`, so a second start, `heelr route done`, and `heelr route remove` wait and then find the step taken. When `hc` refuses the start, it clears the name before it lets go of the lock, and the step is as it was. So a reservation never sits unlocked while its start runs. One that a command finds with no terminal that `hc` lists, no news, and no record in `progress.jsonl` is a start that died, such as one whose `heelr` was killed. Its reservation counts as no run, so `heelr run start --step`, `heelr route done`, and `heelr route remove` all take the step. A step whose last run ended with no marker takes the new run's name in place of the old one.
- **`next` moves on** when the step was `next`, as [The route file](#the-route-file) says.
- **A run without `--step` still works.** It shows in `heelr status` and the inbox, and the route doesn't name it.

### Opening a session

A drover that opens reports three things to the engineer, and `heelr route show --health` prints each:

| What it reports | What computes it                                                                                                       |
| --------------- | ---------------------------------------------------------------------------------------------------------------------- |
| Position        | The markers, from the route file and each run's news: how many steps are done, and which are active, ready, or blocked |
| What's next     | The `next` pointer, with the step's title and `done when`                                                              |
| Branch health   | git and the provider, for each branch that carries a step: [Branch health](#branch-health)                             |

- **The drover's task says to run it first,** and to tell the engineer the three in a few lines before anything else. [heelr#76](https://github.com/si618/heelr/issues/76) part 4 already gives a new drover the inbox, the open reviews, and the runs with no live terminal. The route adds the plan they belong to, and names nothing part 4 names.
- **What Phase 4 delivers of part 6:** a new drover reads the plan from the route: what the space is for, each step, what each step has to show, what's next, and which run works on each. So it needs no resume to know the plan. The briefs hold each run's detail.
- **What stays in a lost session:** what the engineer said that the drover wrote into no step, no brief, and no journal line. Part 5's resume is the only way to keep that, so the drover's template tells it to write a decision into the route or the journal as the engineer makes it.

### Branch health

Branch health is measured for the space's own branch and for each recorded worktree's branch that carries a step, against the route's `base`.

| Measure        | What computes it                                                                                                                                                                                        |
| -------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Age            | The time of the branch's first commit that the base doesn't have, from `git rev-list --reverse <remote>/<base>..<branch>`. A branch with none says "no commits yet"                                     |
| Distance       | Commits ahead of and behind `<remote>/<base>`, from `git rev-list --left-right --count <remote>/<base>...<branch>`, with when the remote was last fetched                                               |
| Unmerged steps | Each `[DONE]` step whose work isn't in `<remote>/<base>`: its pull request isn't merged, by the provider, or with no pull request recorded, its run's branch tip isn't an ancestor of `<remote>/<base>` |

- **It doesn't fetch.** It measures against the remote branch as last fetched and says how long ago that was: [Fetching for branch health](#fetching-for-branch-health).
- **Only `--health` asks the provider.** The panel runs `heelr route show --json` without it, so a refresh never waits on the network.
- **A step can be unknown.** With no pull request recorded and its run's branch deleted, there's no tip to test, so the step is listed as unknown, with the reason, and counted neither way. A step done with `heelr route done` has no run and no pull request, so it's listed as unknown too, as done by hand.
- **A squash merge isn't an ancestor,** so a step merged that way with no pull request recorded shows as unmerged, and the line says no pull request is recorded.

### Checks

Phase 4's checks are the two that come before a pull request: branch health when a session opens, and the repository's checks that `heelr pr open` runs and reports. Proposed on 2026-12-11, with the alternatives in [What Phase 4's checks are](#what-phase-4s-checks-are).

- **`heelr pr open` runs the checks in `heelr.json`** in the run's own worktree, as `heelr run deliver` does, so they use the tools the worker installed there: [docs/drover.md: The drover](docs/drover.md#the-drover). It refuses at the first that fails, and the preview says which.
- **The description lists the checks that passed,** by their commands, such as `just verify`. A reviewer who doesn't use Heelr reads them as the author's own note.
- **The provider's own checks, such as GitHub's, aren't Phase 4's.** Following a pull request after it opens is news of a merge or a failed check, which needs the provider read on a schedule. That's later.

### Opening a pull request

`heelr pr open [<run>]` opens a pull request for the branch a run worked on, or for the space's own branch with no run. It shows the engineer what it would open, and opens it only with `--yes`.

- **The space's own branch, with no run:** its worktree is the space's folder, and the tree it checks against comes from the last `[DONE]` step in route order whose run worked there, which after `heelr clean` is a run with no record in `worktrees.jsonl`: its `approved:` line, or, while that run is live, the delivery its last verdict approved. It refuses a branch with commits after that delivery, and a branch with none, such as one whose steps were done by hand with `heelr route done`. The engineer opens that pull request with the provider's own tool, such as `gh`. When route order puts an older approval last, the tree is older than the branch's tip and `heelr pr open` refuses, so the engineer reorders the steps with `heelr route move`, or opens the pull request with `gh`.
- **Who runs it:** the drover and the engineer. It refuses a worker, a reviewer, and a verifier, with or without `--yes`, as Principle 8 asks, because it can push a branch and open a pull request.

**One rule guards the work.** Before it runs the checks, and again after them, `heelr pr open` refuses unless three things hold. The run's worktree has no uncommitted changes. Its branch's tip is the commit that holds the tree the engineer approved. The remote branch, if there is one, is that commit or an ancestor of it, so a remote branch with later commits, or one rebased elsewhere, is refused before the engineer confirms. A worker that commits while the checks run fails the second test. The push sends the commit the second test verified, so a commit the worker makes after it isn't pushed.

1. **The preview.** Without `--yes`, it prints the title, the base and the head, the description, the checks it ran, and whether the branch is pushed, and opens nothing. The drover shows it to the engineer as a selector, recommendation first.
2. **The engineer confirms.** The drover runs it again with `--yes` only when the engineer chooses to open it: [Who confirms a pull request](#who-confirms-a-pull-request).
3. **The branch is pushed.** A branch whose tip the remote branch doesn't hold is refused unless `--push` is given, and the preview names the commits. `--push` runs `git push <remote> <sha>:refs/heads/<branch>` with the commit the second test verified, and the preview says it will, so the engineer's one confirmation covers the push. It never force-pushes. It sets no upstream, so with git's default settings a plain `git push` refuses, and later commits don't reach the pull request.
4. **The provider opens it** by the branch's name, with `--draft` when the engineer asks for a draft. Then `heelr pr open` reads the branch's tip again and compares it with the commit the second test verified, whether or not it pushed, and says which commit the pull request opened at. When the tip differs from that commit, it says so and names the commits on each side, because the pull request doesn't hold them.
5. **Heelr records it** in the space's `pull-requests.jsonl`: the repository, the head branch, the worktree's folder, the run, the provider, the pull request's number and URL, and the time. [PR review](#pr-review) finds a space's own pull request by its head branch, and branch health reads its state.

- **What it refuses:** uncommitted changes in the worktree, a branch with no commits ahead of the base, a step on the branch that isn't `[DONE]`, work that differs from what the engineer approved, a remote branch that isn't the approved commit or an ancestor of it, a check that fails, and a branch that already has an open pull request. For the last, it records the pull request it found and opens none. The refusal for uncommitted changes says that committing them keeps the approval when the committed tree is the one delivered, because a delivery's tree includes uncommitted files.
- **The title and the description:** the drover writes them by the repository's conventions, from the route and the run's brief, and passes them as `--title` and `--body-file`. Without them, Heelr writes a title from the step's, or the route's when the branch carries several steps, and a description from each step's title and `done when`, the line each run delivered with, and the checks that passed: [Who writes a pull request](#who-writes-a-pull-request). A brief is written for an agent, so Heelr doesn't copy one into a pull request.
- **No reviewers yet.** The plan said it lists the reviewers the diff triggers. [heelr#79](https://github.com/si618/heelr/issues/79) decides how a diff chooses reviewers, and it's open, so `heelr pr open` names no reviewer until it's decided.
- **Principle 6 holds.** The pull request is the engineer's: its text names no Heelr and no agent, and Heelr posts nothing after it opens.

### What a provider gives the route

Phase 3 designs the provider interface and builds Azure DevOps first. This is the list of what `heelr pr open` and branch health need from it, so the interface can be checked against it. The GitHub provider is Phase 4's.

| Operation                          | Needed by         | The GitHub provider, with `gh`                                                            |
| ---------------------------------- | ----------------- | ----------------------------------------------------------------------------------------- |
| Say whether it can act             | Both              | `gh auth status`                                                                          |
| The repository's default branch    | `heelr route set` | `gh repo view --json defaultBranchRef`                                                    |
| Find a pull request by head branch | `heelr pr open`   | `gh pr list --head <branch> --state all --json number,url,state`                          |
| Open a pull request                | `heelr pr open`   | `gh pr create --base <base> --head <branch> --title <title> --body-file <file> [--draft]` |
| A pull request's state             | Branch health     | `gh pr view <number> --json state,mergedAt,url`, as open, merged, or closed               |

- **The push is git's,** not the provider's, so every provider shares it.
- **The provider comes from the remote's URL,** as [PR review](#pr-review) says.

### Steps from a playbook

A step can name the playbook stage it belongs to, and the route doesn't copy stages as steps. Proposed on 2026-12-11.

- **Why not a step for each stage:** a stage says how any work moves, and a step is a piece of this work. One stage can make several steps, such as `matt-pocock`'s Tickets, which cuts the tickets that Implement then builds one run each. Another makes none: its stage's review is each run's review.
- **`--stage <name>`** on `heelr route add` and `heelr route edit` takes a stage the space's playbook names, and refuses any other. Heelr reads a stage from a heading of the form `## <number>. <name>`, which every shipped playbook uses. A playbook with no such heading has no stages, and the option is refused.
- **The position names the stage:** "Stage 5 of 6, Implement: 2 of 4 steps done." The drover's template already tells it to tell the engineer which stage the work is at.
- **Open:** [Steps from a playbook's stages](#steps-from-a-playbooks-stages).

### Building the route

Each step is a pull request. The first five touch none of the files [heelr#76](https://github.com/si618/heelr/issues/76) changes: `watch.rs`, `up/watcher.rs`, `up.rs`, the inbox, `status.rs`, `doctor`, the `heelr` panel, and the drover's task that `heelr up` writes.

| Step | Delivers                                                                                                                                                 | Waits for                          | Done when                                                                                                                 |
| ---- | -------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------- | ------------------------------------------------------------------------------------------------------------------------- |
| 1    | The route file, its lock, `journal.jsonl`, the `heelr route` commands with `--json`, their types, the manual, the drover's template, and `docs/route.md` | Nothing                            | A drover in a demo plans three steps through `heelr route`, and `route.md` and the journal hold them                      |
| 2    | `heelr run start --step`, the marker from a run's news, and the last marker that `heelr run done --accepted` or `--dropped` writes                       | Step 1                             | A demo's step goes from no marker to `[ACTIVE]`, `[READY]`, and `[DONE]` as its run is delivered and approved             |
| 3    | Branch health from git, with `heelr route show --health`, and `--stage` with a playbook's stages                                                         | Step 1                             | A route with two branches prints each one's age, its distance from the base, and its unmerged steps                       |
| 4    | The GitHub provider's operations above                                                                                                                   | Phase 3's provider interface       | Each operation passes against a test repository on GitHub                                                                 |
| 5    | `heelr pr open`, its checks, `--push`, `pull-requests.jsonl`, and the provider's state in branch health                                                  | Steps 2 to 4                       | A run's branch is pushed and its pull request opened only after the engineer confirms, and branch health reads it as open |
| 6    | Session open: the drover's task runs `heelr route show --health` first, and a resumed drover is told the same                                            | Step 3, and heelr#76 parts 4 and 5 | A new drover's first message gives the position, what's next, and branch health                                           |
| 7    | The route in `heelr status --json`, the panel's route section, and the route on the progress page                                                        | Step 2, and heelr#76 parts 4 and 5 | The panel and the page show each step's marker and `next`, and change within 5 seconds of a run's news                    |

Steps 1 to 3 touch only `route` modules, `run start`, `run done`, `args.rs`, `main.rs`, the manual, `mod_types.rs`, the drover's template, `assets/architecture.svg`, and docs. Steps 4 and 5 add `pr` and provider modules. Steps 6 and 7 change the drover's task, `status.rs`, and the panel, which is why they wait for heelr#76.

## Doctor

`heelr doctor` checks that an install is whole and says how to fix what isn't. It reads and reports, and repairs nothing. For the checks, and how the ones that reach another machine work, see [docs/doctor.md](docs/doctor.md).

A drover can be lost by accident while its herd lives on, so doctor warns of every space whose herd is live with no drover, wherever it runs, and not only in the space's own terminals: [docs/doctor.md](docs/doctor.md). Decided on 2026-12-10, from [heelr#76](https://github.com/si618/heelr/issues/76).

## Progress report

You can follow a space's progress from outside Herdr on a page that updates as the herd moves. `heelr report render` writes it with no model, and a publisher puts it somewhere: an artifact, a file, or later the pull request's description. It's opt-in for each space. For what it shows and how it's published, see [docs/report.md](docs/report.md).

## Tokens and cost

Step 1 is built, as [docs/drover.md](docs/drover.md) describes under "Sessions". So is step 2's reader of a Claude Code record, under "Reading a session's usage" there, and nothing calls it yet. Heelr will say how many tokens each agent session in a space used, how long it took, and what the tokens cost at list price, from `heelr up` to the last `heelr down`. Designed on 2026-12-04 from [Token use and cost findings](docs/findings.md#token-use-and-cost-findings). It's four steps, each a pull request of its own, because it changes how every agent starts and waits on five decisions.

- **Usage is read, never estimated.** Each agent's harness already records the tokens of every request, in a file on the machine the space lives on. Heelr reads that file. It counts no tokens itself and reads no screen, as Principle 5 asks of status.
- **Heelr sends nothing anywhere.** "Not doing" rules out usage telemetry, and [Compared with OpenRig](docs/comparisons.md#openrig) kept cost out until Phase 2 ran. Phase 2 now starts four or more agents for each round, and nothing says what a round costs. `heelr usage` reads local files and prints to the engineer who runs it, so nothing leaves the machine.
- **Every terminal records its session.** Until 2026-12-08 only a worker did, through `heelr run session`, and the drover, the reviewer, the security reviewer, the adversary, and the verifier started with `command: claude` and no id. `heelr session` replaced `heelr run session` and works in any terminal that carries `heelr.role`. Each template's command is `claude $(heelr session)` with its other arguments.
- **What a session's record holds:** the role, the run, the review and its round for a reviewer or a verifier, the terminal's address, the agent's name, the session id, the folder, and the time. It's one line in `sessions.jsonl`, with the four fields a worker's line had and five more. A terminal that starts a second session adds a second line, and so does a worker that's started again and resumes its session, so a session can have a line for each terminal it ran in.
- **One reader for each agent.** A module for each agent finds a session's file and returns its requests: the model, and the tokens of each kind. Claude Code's is first. Codex's comes with its templates in Phase 5.

  | Agent       | Where it records                                                                                      | What Heelr reads                                                                                                                                   |
  | ----------- | ----------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------- |
  | Claude Code | `projects/<folder>/<session>.jsonl` in its config folder, and `<session>/subagents/` beside it        | `message.usage` and `message.model` of each `assistant` line, once for each `message.id`, because a message has a line for each block of its reply |
  | Codex       | `sessions/<year>/<month>/<day>/rollout-<time>-<id>.jsonl` in its home, which is `~/.codex` by default | The last `token_count` event's `total_token_usage`, and the model from `turn_context`                                                              |

- **A session's total adds what Claude Code counted beyond its record.** Claude Code writes its own totals for each model to a `cost-state` line, and they count requests with no `assistant` line of their own, which the record says nothing else of. Each Claude Code process writes one when the session goes idle or ends, counting from when that process started, so a resumed session starts again from 0. So a session's total for each model is its `assistant` lines, plus, for each process, what its last `cost-state` line counts beyond the `assistant` lines from the process's start to that line. The extra is kept apart as `unrecorded`, with no speed or region, and pricing reads those from the `assistant` lines. For a session that ran as one process and has ended, the total is the `cost-state` line's, which is what `/usage` shows. Found on 2026-12-10, and decided on 2026-12-11.
- **A session's times come from the same record.** Added on 2026-12-06 from [the timing rows of the findings](docs/findings.md#token-use-and-cost-findings). Every line of a record carries a `timestamp`, so each reader returns two times with the tokens, and Heelr runs no clock of its own.
  - **Elapsed:** from the session's first line to its last. It includes the time the session waited for the engineer or for news. A worker that's started again with its session writes to the same record from a new terminal, so its elapsed time also includes the time it was stopped.
  - **Working:** the sum of the session's turns. Claude Code writes a `system` line of subtype `turn_duration` with `durationMs` as a turn ends. Codex writes a `task_started` and a `task_complete` event for each turn, and the turn is the time between them.
  - **A subagent adds no time.** It runs inside its parent's turn, and its file has no `turn_duration` line.
  - **A session without turns has no working time.** `claude -p` writes no `turn_duration` line, so `heelr usage` shows that session's elapsed time alone. Every template starts an interactive session, which writes them.
- **Heelr keeps the totals.** Claude Code removes a session's file after 30 days by default, and `heelr clean` removes a run's lines from `sessions.jsonl`. So each read writes one line for a session to the space's `usage.jsonl`, with the session's totals for each model it used, its two times, and when it started and ended.
  - **The last line for a session is its whole total,** subagents on another model included. The watcher writes one when a terminal ends, and `heelr down` writes one for each session.
  - **`heelr clean` keeps `usage.jsonl` while the space is open.** It holds counts and model names, and no text of a conversation.
- **Cost comes from a price list in a file, never from a model's memory.** `prices.json` holds, for each model id, the price of a million tokens of input, output, each kind of cache write, and cache read, with the page it came from and the date it was read. Heelr ships one, which a `just` recipe writes from the published page, and a copy in Heelr's config folder replaces it. A model with no entry is shown with its tokens and `not priced`. Heelr never uses another model's price for it.
- **A price a request can't be given is said, not rounded.** The file's first version leaves out six things a request's price depends on, and the record of each request names the first four. `heelr usage` counts those requests as `not priced` until the file can express them.
  1. Fast mode
  2. Inference in the US alone
  3. A prompt over 100,000 tokens on Claude Haiku 5.5
  4. Web searches
  5. A cloud platform's own prices
  6. A contract's prices
- **It's the list price, and the report says so.** An engineer on a subscription pays nothing for each token, and one with a contract pays other rates. Claude Code labels its own figure an estimate at list price for the same reason. In the test of 2026-12-04, the list prices applied to the tokens Heelr would read gave the figure Claude Code printed, to the last digit.
- **The report:** `heelr usage` prints a space's total, then a line for each run with its worker, its reviewers, and its verifiers, then the drover. Each line has the session's tokens, its working time, and its elapsed time. A run's working time is the sum of its sessions', which can be longer than the run took, because a round's reviewers work at once. `--json` carries the same with `schema` 1, as each other view does. The progress page gets a part with the totals for each run, and the panel a line with the space's total.
- **What it doesn't count,** until [How Heelr learns a session](#how-heelr-learns-a-session) is settled:
  - A session an engineer starts by hand in the space
  - A fake agent
  - The tokens a worker uses after the engineer clears its conversation

The steps:

| Step | Delivers                                                                                                                              | Done when                                                                                                                                                                                                                            |
| ---- | ------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| 1    | Built on 2026-12-08: `heelr session`, the four templates' commands, and the new fields of a session's record                          | After a demo with real agents, `sessions.jsonl` has a line for every terminal `heelr status` showed                                                                                                                                  |
| 2    | Claude Code's reader, `usage.jsonl`, `heelr usage` with tokens and times, what `heelr clean` keeps, and the total `heelr down` writes | A demo's tokens for each session equal what Claude Code's `/usage` shows in that session, and each session's elapsed time is no longer than the time from when its first terminal started to when its last ended, as `hc` gives them |
| 3    | `prices.json`, the recipe that writes it, cost in `heelr usage`, and a `heelr doctor` check that warns of a model with no price       | A demo's cost for each session equals Claude Code's own figure for it                                                                                                                                                                |
| 4    | The progress page's part, the panel's line, and Codex's reader with its templates                                                     | The page shows a run's cost as its review ends, and a Codex worker's tokens are counted                                                                                                                                              |

Decisions it waits on:

1. **Where the prices come from.** The proposal is a file Heelr ships and the engineer can replace. It rules out the other two:
   - **Claude Code's own figure:** reading it needs the status line, which is the engineer's to set.
   - **A price list fetched when the report runs:** the report would depend on the network and on a third party. The public list LiteLLM keeps matched the published page for the four current models on 2026-12-04, and a recipe can check against it.
2. **Whether cost is shown to an engineer on a subscription.** Showing it, labelled as the list price, is proposed, with a `usage.cost` setting that turns it off and leaves the tokens.
3. **Whether the progress page shows cost.** The page can be shared outside the team, and Principle 6 keeps Heelr's own facts out of sight. Tokens and cost on the page only when `heelr report usage` turns them on is proposed.
4. **How a cleared conversation is followed.** `/clear` starts a new session with a new record, and nothing tells Heelr its id: [How Heelr learns a session](#how-heelr-learns-a-session).
5. **When it's built.** Steps 1 to 3 before Phase 3 is proposed, because Phase 2's reviews are what cost most and their settings, such as `review.verifiers`, are chosen without the numbers. Step 4 fits Phase 5. The engineer decided on 2026-12-08 to build step 1 then, so this waits only for steps 2 to 4.

## Demo

`heelr demo` shows the features working together in a space of its own, on work that doesn't matter, with real agents or with `--fake`. It's also where each phase's "done when" test starts. For what it runs and each demo that ran, see [docs/demo.md](docs/demo.md).

## Cleaning up

`heelr clean` lists what's left of runs that are over and of spaces that have closed, and `heelr clean --yes` removes it. With `clean.auto` on, the watcher does it. For each rule, see [docs/cleaning-up.md](docs/cleaning-up.md).

## Heelr's settings

A setting lives in the engineer's `settings.json` in Heelr's config folder, with the repository's `heelr.json` over it, and a flag on a command over both. `news.days`, `review.rounds`, `review.clean_rounds`, `review.verifiers`, and `clean.auto` are built. For each setting, the `heelr-settings` mod, and what still waits, see [docs/settings.md](docs/settings.md).

## Models

Not built. A space's drover, its workers, each named reviewer, and the verifier can each run on a model the engineer chooses, with a default for each role and an override for a playbook, a repository, or one command. Designed on 2026-12-08. It replaces `review.template`, which was designed and never read.

- **Why:** every template starts `claude` with no model, so every agent in a space runs on whatever Claude Code defaults to. A drover that plans and a reviewer that hunts for defects want a stronger model than a worker that renames a field. Lauren Tan's review and compound-engineering's both run a reviewer on another vendor's model, so it shares fewer mistakes with the author. The [Tokens and cost](#tokens-and-cost) report will show what a role costs, and this is the setting that changes it.
- **Two choices, kept apart:** the agent is the program a terminal runs, such as Claude Code or Codex, and the model is the one that agent asks for. Each agent has its own command line and its own way of limiting what a reviewer can run, so an agent needs templates of its own. A model is one argument, so it needs none.

### The value

A role's value is a model, such as `opus`, or an agent and a model, such as `codex/<model>`. With no agent, it's Claude Code. Heelr passes the model to the agent as written and keeps no list of model names, so a new model needs no new Heelr. Claude Code's aliases, such as `opus` and `sonnet`, and a full model id both work.

- **No value means no `--model`:** the agent uses its own default, as every template does today. So nothing changes until the engineer sets a value.
- **A value is checked before anything starts.** It goes into a command line, so Heelr refuses one with characters outside letters, digits, `.`, `-`, `_`, `:`, `/`, `[`, and `]`, as it does for a session id. `heelr up` and `heelr run start` refuse an agent Heelr has no templates for, naming the role and where the value came from.
- **Heelr doesn't check that the agent knows the model.** The agent says so when it starts. `heelr doctor` warns of a model that `prices.json` has no price for, once [Tokens and cost](#tokens-and-cost) step 3 is built.

### The roles

| Role             | Key                       | When it has no value               |
| ---------------- | ------------------------- | ---------------------------------- |
| Drover           | `models.drover`           | The agent's default                |
| Worker           | `models.worker`           | The agent's default                |
| Any reviewer     | `models.reviewer`         | `models.worker`                    |
| A named reviewer | `models.reviewers.<name>` | `models.reviewer`                  |
| Verifier         | `models.verifier`         | `models.reviewer`                  |
| A brief's read   | `models.brief`            | `models.reviewer`, once it's built |

- **A named reviewer's value sits under `models.reviewers`,** beside `models.reviewer`. One JSON key can't hold both a model and a set of names, so the two are separate keys. This file runs every reviewer on Opus, and the reviewer named `sceptic` on a Codex model:

  ```json
  {
    "models": {
      "worker": "sonnet",
      "reviewer": "opus",
      "reviewers": { "sceptic": "codex/<model>" }
    }
  }
  ```

- **A reviewer falls back to the worker's model,** which is what `review.template` was to do: the reviewer starts the same agent as the worker unless something names another.
- **The verifier is a role of its own** because it judges the reviewers' findings. A verifier on the same model as a reviewer shares that reviewer's blind spots, and one on a cheaper model costs less for each finding.
- **A demo with fake agents reads no models.** A demo with real agents reads them as any space does.

### Where a value comes from

The first place that sets a role's value wins:

1. **A flag:** `heelr up --model <role>=<value>`, which can be given more than once, and `heelr run start --model <value>` for one worker. A flag and a playbook's line name a role by its key without `models.`, so `reviewers.sceptic` is the reviewer named `sceptic`.
2. **The repository's `heelr.json`,** in the base of the round for a reviewer and the verifier, as for the reviewers themselves, so the work under review can't choose its own reviewer.
3. **The space's playbook,** in a `models` line of its front matter: `models: reviewer=opus, reviewers.sceptic=codex/<model>`. A reviewer's own file holds only what to read for, so its model is the playbook's to name.
4. **The engineer's `settings.json`** in Heelr's config folder.
5. **The agent's own default.**

- **A repository over a playbook:** a repository decides which vendors may read its code, and a playbook is the engineer's way of working for one space. A repository that allows one vendor sets each role to it, and no playbook sends its code elsewhere.
- **A text setting:** settings hold counts and switches today. `models` is the first that holds text, and [Another playbook as the default](#another-playbook-as-the-default) waits on the same change for `playbook`.

### How a terminal gets its model

Heelr decides a terminal's model when it starts the terminal, and labels it `heelr.model=<value>`. The template's command asks `heelr session` for its arguments, as [Tokens and cost](#tokens-and-cost) step 1 has every template do, and `heelr session` adds `--model <model>` from the label. So one template serves every model, and an engineer never edits one.

- **A session keeps its model.** A worker that's started again with its session takes the model its session record names, and not the setting's value now. An engineer who wants another model for that run starts a new one.
- **The session record holds the model,** beside the fields Tokens and cost step 1 adds, so `heelr usage` can say what each role cost on each model.
- **Each agent has a template for each role:** `heelr-worker` for Claude Code, and `heelr-worker-codex` for Codex, with the agent's own way of limiting what a reviewer and a verifier can run. `just install-templates` installs every agent's templates, and `heelr doctor` checks that the templates for each agent a value names are installed.
- **Heelr shows what it chose.** `heelr up` names each role's model and where the value came from, as it names each round's reviewers. `heelr status` shows each terminal's model, and the panel shows it on the terminal's line.

### Steps

| Step | Delivers                                                                                                                   | Done when                                                                                                                                          |
| ---- | -------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------- |
| 1    | Text settings, the `models` keys, the `heelr.model` label, `--model` from `heelr session`, and the model in `heelr status` | A demo with `models.worker` set to `sonnet` and nothing else set runs its workers on Sonnet and its drover on the default, as `heelr status` shows |
| 2    | The flags, the playbook's `models` line, the model in `heelr up`'s summary, and the model in the session record            | A playbook that sets one reviewer's model starts that reviewer on it, and a repository's `heelr.json` overrides it                                 |
| 3    | A second agent's templates, the `<agent>/<model>` form, and the `heelr doctor` check for them, with Codex in Phase 5       | A round with a Codex reviewer and a Claude Code worker completes, and the verifier votes on the Codex reviewer's findings                          |

Step 1 needs `heelr session` from Tokens and cost step 1, so it's built with it or straight after. Steps 1 and 2 need no agent but Claude Code.

### Decisions it waits on

1. **The order of a repository and a playbook.** The proposal puts the repository first, for the reason above. The other order lets a playbook's reviewer on another vendor run in every repository, and leaves a repository that forbids it to say so in its `AGENTS.md`, which the CLI doesn't read.
2. **Whether the drover chooses a worker's model.** `heelr run start --model` lets it, such as a cheaper model for a run that only reads. The proposal is that the drover's template tells it to use the flag only when the engineer or the playbook says so, because the choice spends the engineer's money and Principle 3 leaves such choices to them.
3. **A chain of agents for each role.** Shepherdr starts the next agent in a list when one is out of tokens: [Compared with Shepherdr](docs/comparisons.md). The value here is one agent and one model, and a list can follow once two agents have templates.

## Phases

| Phase            | Delivers                                                                                                                                                                                                                                                                                | Done when                                                                                                                     |
| ---------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------- |
| **Foundations**  | `AGENTS.md`, `.gitattributes`, the writing style, and `just` recipes for formatting, Markdown lint, and spelling. Recipes for `cargo fmt`, `clippy`, and the tests come with the crate, and the mods' test and type-check recipes with the first mod. CI runs them on each pull request | `just verify` passes locally, and CI passes on a pull request                                                                 |
| **0. Spikes**    | Answers to the open questions; a hello mod that renders `heelr status --json` for the focused space                                                                                                                                                                                     | The mod passes `herdr-app check` and shows live data from the Linux side                                                      |
| **1. Drover**    | CLI skeleton, state, templates, `up`, `run start/status/deliver`, watcher, news, the `heelr` panel, the progress report with the `artifact` and `file` publishers, `heelr demo` and `heelr demo end`, the fake agent and `heelr demo --fake`                                            | One space runs a drover and two workers, survives a drover restart without losing them, and its artifact updates as they move |
| **2. Review**    | The review engine, the reviewer and its verifier, stage 1 of the review surface, delivery through the inbox                                                                                                                                                                             | A two-round review of a worker's diff completes without leaving Herdr, including a stopped worker                             |
| **3. PR review** | Provider interface, Azure DevOps provider, `heelr-pr` mod, pending comments, agent findings                                                                                                                                                                                             | A real Azure DevOps PR is reviewed and its comments and vote published from the mod                                           |
| **4. Route**     | `route.md` and `heelr route`, `heelr run start --step`, session open, branch health, checks, `heelr pr open`, GitHub provider: [Building the route](#building-the-route)                                                                                                                | A piece of work goes from first prompt to an open PR with the engineer only answering selectors                               |
| **5. Share**     | Review surface stages 2 and 3, layout, `RECIPE.md` and previews, Claude Code plugin, Claude Code mod, Codex templates, heelr.dev                                                                                                                                                        | A colleague installs it from one line and completes a review                                                                  |

Each phase is usable alone, and each is built with the one before it: from Phase 2 on, Heelr reviews its own diffs.

### Later

These come after Phase 5. Only git in the process has a design yet.

- **Web UI:** the inbox, the herd and the reviews in a browser, for an engineer away from the Herdr app. The CLI already serves each view as versioned JSON, so a web page is another view beside the mods and holds no logic of its own.
- **Mobile UI:** the same views sized for a phone. The first use is to answer the inbox and read the progress report. Reviewing a diff on a phone comes last, if at all.
- **git in the process:** each git call is a process, which costs about 75 ms on Windows. The library tests start about 1,600, so `just verify-windows` takes about a minute. Measured on 2026-11-23.
  - **The change:** [gitoxide](https://github.com/GitoxideLabs/gitoxide), `gix`, would read refs, blobs, and diffs inside `heelr`, which roughly halves the calls. Only `crates/heelr/src/git.rs` changes: `rev-parse`, `rev-list`, `show`, `update-ref`, and `diff --numstat` move, with tests that compare each with git's output. Freezing a round stays with the git program.
  - **Why it waits:** `gix` adds a lot to a clean build, and Rust's coming compiler work should reduce that.
- **A clean-up of the docs and the site:** once the phases above are finished, review `docs/`, the README, and the heelr.dev site under `website/` together. Each `docs/` file keeps its dated history as it's built, so some of it no longer helps a reader. Remove that, merge what repeats, and check the site's pages against the answer Phase 5 gave to [The pages of heelr.dev](#the-pages-of-heelrdev).

The web and mobile views need the CLI to be reachable from outside the machine a space lives on. That is its own decision, because Heelr has no background service today.

## Design

Heelr has three mods and a website, heelr.dev, today, and later the web and mobile views. So far Heelr has laid out each of them one decision at a time, so the same kind of action has ended up in different places.

On 2026-12-02 the engineer found that the review pane's `Submit review` is at the top of the pane while the bar it opens is at the foot, about 1,800 pixels lower on a tall window. They asked for a design document and a design system that the app and the site share. [DESIGN.md](DESIGN.md) is its first version.

- **`DESIGN.md` beside `PLAN.md`:** written on 2026-12-03, in a first version. It holds the rules every view follows, each with its reason, written the way `AGENTS.md` writes its rules. `PLAN.md` keeps what Heelr does, and `DESIGN.md` says how it looks and where things go. A mod's section of the plan names only what departs from it.
- **Actions are at the top:** a view's actions go in its header or just under it, next to what they act on. A bar that an action opens appears under the header, and not at the foot. The foot is for a few things that are read rarely or set once, such as `Heelr Settings` in the panel, and each one needs a reason in `DESIGN.md`. The engineer decided this on 2026-12-02. The first change it makes is to the review pane: `Submit review` opens its bar under the header, which is GitHub's place for finishing a review.
- **Messages are at the foot:** what an action did, and an error that isn't about a field the engineer is filling in, show at the foot of the view, as Herdr shows its own. An error about a field shows beside that field. A view that's busy says so where the action was taken, with a spinner, and dims what can't be changed until it's done. The engineer noted Herdr's pattern on 2026-12-02.
- **What a bar's action did replaces the bar:** a bar under the header closes when its action succeeds, and a line in its place says what happened and what happens next, until it stops being true or the engineer dismisses it. The first is the review pane's submit bar. Decided on 2026-12-09, after the engineer pressed `Submit it`, saw nothing change by the button, and took the submission for slow. Its line was at the foot of the pane, and the worker had the submission in about half a second.
- **The submit line reads what the CLI records:** the line names a worker only when a send record names it, and ends on any answer to what the submission carried, on any round. So the watcher records what its send of a waiting submission returned in `inbox.jsonl`, and `heelr review diff --json` gives it in `waited`, with the answers on earlier rounds' threads in `replies_before`. The engineer widened the change to the CLI on 2026-12-10, after a review found that the line claimed a send that the watcher's records couldn't show, and missed answers on earlier rounds: [docs/review-surface.md](docs/review-surface.md#the-review-surface-as-built).
- **The line composer's buttons were an exception until 2026-12-02:** they were at the foot because a row of the page takes one click. They're now on the row under the composer's text, and the pane works out which was clicked from the pointer's place, as [The review surface as built](docs/review-surface.md#the-review-surface-as-built) says. The bar at the foot is left for a comment on a file, on the round, or on lines the page no longer shows.
- **The panel's `Logs` was built before `DESIGN.md`:** the plan proposed writing the document before the next change to a mod. On 2026-12-02 the engineer chose to build `Logs` first, so the watcher's tab stops being the only place to read its lines. It was at the panel's foot until 2026-12-09, when it moved to the debug dialog: [The debug dialog](docs/debug.md#the-debug-dialog).
- **The design system:** names for colour, type, spacing, and radius, and the parts that every view draws. The parts include a button, a chip, a header bar, a list row, a banner, a thread's box, and a mark. Each part has one look and one behaviour wherever it is drawn. It also covers wording: Australian English, plain words, and the same name for an action in every view.
- **The app takes its colours from Herdr's theme:** the mods read `theme()` today, so a Heelr view looks like the rest of the app in any theme. The design system names a role for each colour, such as `action` or `waiting`, and maps each role to a colour of the theme. heelr.dev has no app theme, so it gives the same roles colours of its own, in light and dark.
- **One source for both:** the names and their values are kept in one file, and `just` writes them out as a JavaScript module for the mods and as CSS custom properties for the site. A mod can't import shared code, so the module is copied into each mod, as `vendor-prism.mjs` is.
- **heelr.dev:** what Heelr is, how to install it with one line, and the documentation from `README.md`. The site is in `website/`, and has only its landing page so far. The rest belongs with Phase 5, which a colleague completes by installing Heelr from one line.

The progress report's page and the two diagrams take the brand's colours from 2026-12-03, by the roles `DESIGN.md` names. Not built yet: the design system's parts, its names for type, spacing, and radius, the `just` recipe that writes the names out, and heelr.dev beyond its landing page. [DESIGN.md: Not decided yet](DESIGN.md#not-decided-yet) lists what's open.

## Platforms

| Platform             | Support  | Notes                                                                                                                                                        |
| -------------------- | -------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| Windows 11, x64      | Required | The app and `hc` run natively. `hc` needs `sh` on `PATH`, which Git for Windows provides                                                                     |
| Linux, Ubuntu 26.04  | Required | The app and `hc` run natively. Under WSL it has no window, and the Windows app reaches it as an `hc` machine. Not yet tested with the app on a Linux desktop |
| macOS, Apple Silicon | Wanted   | The app and `hc` both ship for it. Supported once someone can test on it                                                                                     |

The usual arrangement is the app on Windows and the code on Linux, in a WSL distribution. Herdr handles it by adding the distribution as a machine, `hc machine add --via 'wsl.exe -d Ubuntu -e sh -c'`, and a space then lives on that machine. Four things follow:

- **The CLI runs where the space lives.** State, git, and the agents are on that machine. A mod on Windows runs the CLI there with `exec(…, {on: <machine>})` and reads only its JSON, so no path ever crosses the boundary.
- **One code base, three builds.** The CLI builds for `x86_64-pc-windows-msvc`, `x86_64-unknown-linux-musl`, and `aarch64-apple-darwin`. Platform differences stay in one module: the state directory, file locking, and how a child process starts.
- **Nothing assumes a Unix shell.** The CLI calls `git`, `hc`, and provider tools directly, never through `sh`. Test helpers are Rust binaries, not shell scripts.
- **Line endings are the repository's, not the platform's.** The review engine anchors on bytes, so a file checked out with CRLF on Windows and LF on Linux must anchor the same way. `.gitattributes` pins LF in this repository, and a test covers a CRLF target repository.

On each pull request, CI checks formatting, lint, types, and spelling on Linux, and lints the Rust and runs the tests on Linux and Windows. A pull request skips the jobs its changes can't affect: `just changes` lists the paths each job covers, and a change to `website/` alone skips the Rust lint, the tests, and CodeQL's Rust analysis. A change to a shared file, such as the `justfile`, `Cargo.lock`, or `.github/`, runs every job.

The integration tests run on Linux alone: [CLI integration tests](docs/testing.md#cli-integration-tests). `just verify` runs the same locally. For a change to the CLI, `just verify-windows` builds the tests on Linux with mingw-w64 and runs them on Windows through `hc`, so Windows needs no Rust toolchain. macOS joins when someone can test on it.

## Language

The CLI and the watcher are Rust, and the mods are JavaScript. That is the same split Herdr uses: `hc` and the app are Rust, and the app runs mods as JavaScript.

- **Why not Python:** Python would be the quickest to write, and three things rule it out. A mod runs the CLI on every refresh, so start-up time counts. The watcher holds an `hc` event stream open for the life of a space, and the install has to work on whichever machine a space lives on.
- **Why not TypeScript:** it would put one language in the CLI and the mods. Mods can't import shared code or use Node APIs, so little would be shared in practice, and the CLI would need Node or Bun installed.
- **The cost:** the review engine and the Azure DevOps client are written in Rust from the start.

## Testing

Most behaviour is in the CLI, so most tests are Rust: unit tests against a fake `hc`, and integration tests against a real `hc` core with a fake agent in place of every agent. The mods have logic tests with a coverage gate, a type check, a lint, and a load check in the app. For each layer, the fake agent, and the mods' checks, see [docs/testing.md](docs/testing.md).

## Phase 0 findings

Phase 0 built a first version of each part, from the CLI to a mod, and answered the questions the design depended on. [docs/findings.md](docs/findings.md) has each question and its answer, the live tests of Phases 1 and 2 with the faults they showed, what they changed in the plan, and what a Herdr release changed.

## Compared with other tools

[docs/comparisons.md](docs/comparisons.md) compares Heelr with other tools and methods for running coding agents:

- **[firstmate](https://github.com/kunchenguid/firstmate):** gives one engineer a first mate that runs a crew of agents over tmux, the terminal `herdr`, `hc`, or seven other backends. The comparison says where Heelr's review, checks, and status differ, and what firstmate has that the plan doesn't cover. [A run that delivers a report](#a-run-that-delivers-a-report), [A limit on the herd](#a-limit-on-the-herd), and [An effort for each role](#an-effort-for-each-role) come from it.
- **[Murmur](https://murmur.dev):** runs Claude Code and Codex agents on cloud VMs, steered by a local director, and feeds each agent its pull request's reviews and CI. The comparison says where Heelr's review, gate, and machine differ, why its autopilot stays out, and what it has that the plan already covers.
- **[Shepherdr](https://github.com/afogel/shepherdr):** puts a lead agent's subagents into the terminal `herdr`'s panes. The comparison says where Heelr's review, gate, and status differ, and what Shepherdr has that the plan doesn't cover.
- **[cockpit](https://github.com/quaresc/cockpit):** gathers every agent Herdr runs into one workspace, with each agent's ticket, pull request, CI run, and deploy, in the Herdr app and the terminal `herdr`. The comparison says how its runbooks differ from Heelr's playbooks, where its review and status differ, and what it has that the plan doesn't cover. [A setup command for a run's worktree](#a-setup-command-for-a-runs-worktree) comes from it.
- **[OpenRig](https://github.com/mvschwarz/openrig):** runs a team of Claude Code and Codex agents as one rig, over tmux. The comparison says what Heelr has that it doesn't, the gaps, and what Heelr leaves out on purpose. [Rules an agent can't override](#rules-an-agent-cant-override), [Resuming after a reboot](#resuming-after-a-reboot), and [A step's owner](#a-steps-owner) come from it.
- **[The Elephant-Goldfish Model](https://egm.dev/):** reviews a plan with fresh readers before anyone builds it. The comparison says how Heelr's reviewers fit it, and the read of a brief came from it.

## Risks

| Risk                                                                               | Response                                                                                                                                                                  |
| ---------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| herdr-app and herdr-core were first released on 2026-10-23, and still change often | Keep every `hc` and app call behind one module each; pin tested versions                                                                                                  |
| A worker's agent ends and leaves a live shell                                      | On Linux and macOS the watcher reports the run as failed from the cleared status. Windows doesn't clear a status then, so the run stays `working` until its terminal ends |
| The gpui-kit review surface is the largest single cost                             | Stage it; ship stage 1 early; borrow from the shipped `changes` mod and the gallery's `reviewer`                                                                          |
| Mods are unsandboxed and unversioned                                               | Mods contain no logic worth attacking or versioning; the CLI carries a version and the mods check it                                                                      |

## Not doing

A background service, multi-machine reach, scheduled or autopilot runs, files an agent keeps as proof of its work, a secrets vault, voice, usage telemetry, status heuristics, and auto-merge.

Usage telemetry means usage sent to anyone. Reading an agent's own record of its tokens for the engineer who runs `heelr usage` is planned: [Tokens and cost](#tokens-and-cost).

### Other hosts

On 2026-11-30 a sketch of Heelr over several hosts was compared with the code: the Herdr app, a Claude Code mod, and [Rex](https://www.superlogical.com/rex/docs), another terminal multiplexer. Four decisions came of it.

- **A Claude Code mod is planned for Phase 5.** A mod can't run a terminal, so it's a view and nothing more. It reads `heelr status --json --space <id>` and runs the commands a Herdr mod runs. `hc` still runs every agent, so Principle 4 holds.
- **Rex waits.** Its docs, read on 2026-11-30, give a block one label string where Heelr puts seven `key=value` labels on a terminal. They name no agent templates, no event for a label that changes, and no heartbeat, and a Lua script draws palette prompts and no panel. Rex is in beta, and its docs state no licence. Look again once a block takes labels with a key and a value, the docs say what `rex run --json` returns, and the licence is known.
- **Heelr doesn't prepare for a second runtime.** The `Hc` trait in `crates/heelr/src/hc.rs` stays as it is, and Heelr stays one crate. Rex would need typed tags in place of raw labels in about 20 source files. It would also need a tag registry, a progress signal that isn't a label, template rendering, and a timer for the watcher. Heelr needs none of that until it builds a second runtime.
- **Zed's [Agent Client Protocol](https://agentclientprotocol.com/protocol/overview) isn't used for Heelr's JSON.** It carries one client's talk with one agent: prompts, message chunks, tool calls, and permission requests. Heelr's JSON carries runs, news, inbox items, rounds, findings, and the rows of a diff, so nearly all of it would be an extension that no client of the protocol reads. `hc` reports a status and the end of a turn, so a message chunk would mean reading the screen, which Principle 5 rules out. The protocol's types also don't derive `ts_rs::TS`, so `mods/types/heelr.d.ts` couldn't cover them.

### What a terminal host must give Heelr

[docs/hosts.md](docs/hosts.md) lists every signal Heelr reads from `hc` for a terminal, with what Heelr uses it for, where the code reads it, and what Heelr does without it. A second host is measured against that list.

## Decisions made

Each links to the section that holds the detail.

- **Vocabulary:** drover, herd, and route stay. Review and round replaced muster on 2026-12-02, because the code uses them. Each reviewer is named for the part it plays, such as `adversary`: [Vocabulary](#vocabulary).
- **Open source:** Heelr is open source, under the Apache License 2.0.
- **Spaces:** a space is one route, and Heelr adds no space above a space: [Spaces](#spaces). Decided on 2026-12-01.
- **Repositories:** a space's worktrees may be in different repositories, such as the repositories of one organisation.
- **Commits by workers:** workers commit to their branch freely, and nothing is pushed without the engineer. A setting that lets a space push without asking might come later, and isn't designed.
- **Reviews:** one for each worktree. A setting might later merge child branches first.
- **Local review before PR review:** Phase 2 reviews a worker's diff, and Phase 3 a pull request. PR review first would have served engineers who don't use a drover, and Phase 2 was built first.
- **Deliver and ready:** a worker hands in its run with `heelr run deliver`. `ready` is the state the run reaches once its checks and its review pass, and it names the news and the inbox item. The command was `heelr run ready` until 2026-11-19, when the review made the two meanings differ.
- **The engineer's verdict:** an approval makes the run's news `approved`, and a request for changes makes it `changes-requested`. Either takes the run out of the inbox, and the drover is told. `ready` is the state before the engineer's approval, and never after it.
- **Ending a run:** an approval accepts a run's work, and doesn't end the run. When the engineer says the work was accepted, merged, or dropped, the drover runs `heelr run done <name>`, which records `done` news and then ends the worker's terminal. The watcher reads that news when the terminal ends, so it makes no `failed` news, and `heelr clean` treats the run as over. It refuses a run with uncommitted changes, and removes no worktree or branch: [the drover as built](docs/drover.md#the-drover). Decided on 2026-12-09, after two merged runs sat in the inbox as `failed` because the drover had ended their workers with `hc kill`.
- **A done run stays an hour:** `heelr clean` keeps a run for an hour after `heelr run done` records its `done` news, so the `heelr` panel can close the run's review tab before the news goes. The panel acts on that news, and keeps what it acted on in the app's storage, which the CLI can't read. `hc` has no command for the app's tabs, so the CLI can't close the tab itself. The panel looks every 5 seconds while the app runs, and the hour also covers an app that was closed and opened again. After the hour, `heelr clean` and `clean.auto` remove the run as before. Decided on 2026-12-09, after the drover ran `heelr clean --yes` seconds after `heelr run done` on four runs, and the `review role-check` tab stayed open.
- **A done run's terminal says so:** `heelr run done` labels the run's worker terminals `heelr.done`: the live one before it ends it, and each one in the space that had already ended. A watcher that starts makes no news of a finished terminal that carries the label, and a watcher that hears the label stops following the terminal. `hc` lists a finished terminal for a day, and `heelr clean` can remove the run's `done` news in that time, so the news alone can't tell a new watcher the run is over. The logs and the times can't either: `heelr clean` also removes a run whose worker failed while no watcher ran, and that run's terminal also ended before the watcher started. The label goes with the terminal. `hc label` sets a label on a finished terminal and sends a `labels` event, read from herdr-core at `659a754` and tried on `hc` 0.1.23. Heelr removes no terminal: `hc` drops it after a day, and the engineer might still read it: [the drover as built](docs/drover.md#the-drover). Decided on 2026-12-09, after a watcher that `heelr up` started made `failed` news, "exited with code 129", of three runs that were done and cleaned up. Their workers had ended hours before `heelr run done`, so the engineer extended the label to a terminal that had already ended. Since 2026-12-10 `heelr down --drover` also labels the drover `heelr.done` before it ends it, so a watcher that starts later makes no `drover-ended` news of that end.
- **The CLI starts a missing watcher:** `heelr status`, `heelr run status`, `heelr run deliver`, and `heelr up` start a space's watcher when its drover or any of its herd is live and its watcher isn't. So `heelr status`, which only read before, can start a terminal. herdr-core has no restart policy or exit hook, the drover can't notice because the watcher is what tells it, and the panel runs `heelr status` at each refresh, so the CLI notices within seconds and stays the one writer of state. It pushes, merges, and removes nothing, so the engineer still sets the pace. `heelr status` prints a line when it starts one, and `heelr down` holds the watcher down until `heelr up`. Decided on 2026-12-09 from the `watch-restart` findings: [the drover as built](docs/drover.md#the-drover). On 2026-12-10 the engineer extended it to a herd whose drover is lost, so the herd's news is still recorded for the next drover, and decided that a missing watcher isn't the sign of a lost drover: [heelr#76](https://github.com/si618/heelr/issues/76).
- **A lost drover reaches the engineer both ways:** when the drover's terminal ends, the watcher writes how it ended and records `drover-ended` news, which the next drover is sent. A watcher that starts records that news for a drover that ended before it, unless the drover carries `heelr.done`: `heelr down --drover` sets that label, because the engineer ended that drover on purpose. While the herd lives with no drover, the inbox lists `no drover` first, so `heelr status`, `heelr inbox`, and the panel say so. News is what the watcher sends the drover, and a lost drover can't take it, so the inbox is what tells the engineer. Decided on 2026-12-10, from [heelr#76](https://github.com/si618/heelr/issues/76): [the drover as built](docs/drover.md#the-drover).
- **The CLI ends a watcher it judges stuck:** a watcher can be live and do nothing, such as one waiting on a call that never answers, and the drover can't tell, because the watcher is what tells it. So the watcher records the time after each call to `hc` and at each event it reads, and `hc events` sends a heartbeat every 15 seconds. A command that finds every live watcher without a record for 90 seconds ends them through `hc` and starts another, under the lock and the name rule that keep one watcher a space. A working watcher records more often: each call ends within 30 seconds, or 75 for a template's start, a silent stream ends after 45 seconds, and a wait to follow again is at most 30 seconds. So a slow core, and the backoff after a core restarts, don't make a working watcher look stuck. The time counts from a watcher's start until it has a record of its own. Ending a stuck watcher loses nothing, because a new one catches up from the logs, and a reviewer a failed start left is taken on in place of a second. Decided on 2026-12-10: [the drover as built](docs/drover.md#the-drover).
- **A session's tokens:** the reader adds to a session's `assistant` lines what each Claude Code process's last `cost-state` line counts beyond them, and keeps that apart as `unrecorded`. The last `cost-state` line alone would count too little for a resumed session, which starts again from 0, and a running one, whose lines after it aren't in it. The `assistant` lines alone miss requests that have no line: the two differed in 383 of 458 recent records: [Tokens and cost](#tokens-and-cost). Decided on 2026-12-11.
- **Reviewers:** every run is read by the reviewers its space's playbook names before the engineer looks, and the `default` playbook names `security`, `adversary`, and `standards`. A Markdown file says what each reads for: [Reviewers as files](#reviewers-as-files). A worker fixes what it must before the engineer looks, which `review.fix` turns off. A fresh reviewer reads each brief before its run starts, which `review.briefs` turns off. Decided on 2026-12-05.
- **Where a pull request is reviewed:** someone else's pull request, or one for other work, gets a space and a worktree of its own. The pull request a space's own work produced is reviewed in that space: [PR review](#pr-review).
- **Playbooks:** the engineer chooses how a drover moves work for each space, and Heelr ships three playbooks to explore. A playbook guides the drover, and the CLI still enforces the checks and the review: [Playbooks](#playbooks). Decided on 2026-12-04.
- **The repository's conventions first:** by default, the herd works by the repository's instruction files, such as `AGENTS.md`, and its `REVIEW.md` and `DESIGN.md`. A playbook is for exploring, and what works belongs in the repository's own files: [The repository's conventions first](#the-repositorys-conventions-first). Decided on 2026-12-08.
- **Where actions go:** a view's actions are at its top, and the foot holds a few exceptions that each have a reason, such as settings. The app and heelr.dev share one `DESIGN.md`: [Design](#design). Decided on 2026-12-02.
- **The panel's news was at its foot until 2026-12-09:** the `heelr` panel drew the news as a row above `Logs`, closed until a click, with how many pieces it held and `clean up` on the row. Nearly all the news that waits on the engineer is in the inbox too: a failed run with no terminal for a day, and a run whose review ended until its verdict. The herd shows each live terminal, so the rest is history, which `DESIGN.md` puts at the foot. Open, its rows scroll in a box of their own, at most 220 px and a fifth of the panel tall. Decided on 2026-12-09, because the news took the space under a short herd and rarely held what the open terminals didn't.
- **The news and `Logs` are in a debug dialog:** the panel's foot is `Heelr Settings` and `Debug` on one line, with `Clean up` at its end, drawn as they are, with a broom, while there's something to clean up. The engineer put `Heelr Settings` first on 2026-12-09. `Debug` opens the `heelr-debug` dialog, laid out as Heelr Settings is, with an overview of the space's state, which `heelr state` prints, the news, the watcher's log, and the files of the state folder: [docs/debug.md](docs/debug.md). On 2026-12-10 the engineer named its sections `Overview`, `News`, `Logs`, and `State`, in that order, so the dialog opens on the overview and the state folder's files are under `State`. The engineer chose this on 2026-12-09, so the panel holds what waits on them and the herd, and what answers why something happened is in one place.
- **No file-system notification:** the watcher learns of a write to the state folder from a label the writing command sets, and the mods from `heelr … --json`, so nothing watches the state folder. Notification works differently on each platform: inotify on Linux, `ReadDirectoryChangesW` on Windows, and FSEvents on macOS. inotify doesn't see a change Windows makes under `/mnt/c`, where `HEELR_STATE` can point. Heelr writes a whole file to a temporary name and renames it over the old one, so a watch has to be on the folder. Each platform's queue can drop or merge events under load, so a reader rereads everything anyway, and the heartbeat stays. The app's `watchFolder` sees only the app's own machine, and a space on an `hc` machine keeps its state on that machine. A mod that watched the folder would also read behind the CLI, which owns state. Decided on 2026-12-10.

## Decisions wanted

[Tokens and cost](#tokens-and-cost) and [Models](#models) each list the decisions they wait on, and [DESIGN.md: Not decided yet](DESIGN.md#not-decided-yet) lists the design's. The rest are here, by area. Link to a decision by its heading, which stays when another decision closes.

### Reviews and pull requests

#### A baseline in a child worktree

Rounds start from `--base` or the commit the branch started from. The [One engine](#one-engine) table plans a session baseline recorded at `SessionStart`, which isn't built. In a child worktree, a new session would record a new baseline and leave out the branch's earlier commits. Open: whether a review should ever start from a session and not from the branch.

#### A space's own pull request

It's reviewed in the space that produced it: [PR review](#pr-review). Three things aren't designed:

- Whether a reviewer's comment reaches the worker when it arrives, or only when the engineer routes it.
- What happens when the worker has ended. [Delivery](#delivery) resumes a stopped worker for a local round, and the same rule could serve.
- Whether the local review and the pull request share one review surface in the space, or stay two panes with their own threads.

#### Reavr and PR review

Reavr is a pull request reviewer of its own, named on 2026-12-09, planned with its own crate, panel, and icon in this repository and the same look as Heelr. Only the crate exists: `crates/reavr/` holds its place and has no code yet. Open: which parts of [PR review](#pr-review) it takes from `heelr pr` and the `heelr-pr` mod, and how a run's work moves from Heelr's review to Reavr when its pull request is opened.

#### Reviewers by the size of the change

Every round starts every reviewer its playbook names. Lauren Tan's review starts one reviewer for a small change and three for a large one.

### The route and pull requests

[The route](#the-route) is designed and not built. Each choice it left open is here, recommendation first.

#### Where a marker comes from

1. **Recommended: from the run's news, as it's read.** Every command that reads the route works the marker out from the run's last news, and writes the file again when it differs. `heelr run done` writes the last one. The watcher doesn't change, so steps 1 to 3 of [Building the route](#building-the-route) wait for nothing.
2. **The watcher writes it** as it records each piece of news. The file is current without a reader, and `watch.rs` changes, so the step waits for heelr#76.

#### Who writes the route

1. **Recommended: the drover and the engineer.** The writing commands refuse a worker, a reviewer, and a verifier. An engineer can fix a step without asking the drover.
2. **The drover alone,** as the agents' commands refuse the engineer's terminal. The route then has one author, and the engineer asks the drover for every change.

#### Whether next moves on its own

1. **Recommended: it moves when its step gets a run that `hc` started, becomes `[DONE]`, or is removed,** to the first step after that one with no marker, and then from the route's start, so an earlier step that still waits isn't skipped. `next` then stays true without a second command, and never names a step that's done or gone.
2. **Only `heelr route next` moves it,** and a step that becomes `[DONE]` or is removed sets it to `none`. The drover chooses every time, and a drover that forgets leaves `next` naming a step that's active.

#### A label for a route edit

1. **Recommended: none.** A route edit reaches the progress page at its next render, and the panel within 5 seconds. Most edits come with a run's start or its news, which render the page at once.
2. **A `heelr.route` label on the drover,** set by each writing command as `heelr review submit` sets `heelr.verdict`, so the watcher renders the page at once. It changes `watch.rs`, so it waits for heelr#76.

#### Fetching for branch health

1. **Recommended: never fetch.** Branch health measures against the remote branch as last fetched, and says how long ago that was. A fetch changes the engineer's remote branches and needs the network.
2. **Fetch on `--health`.** Distance is current when a session opens, and opening a session waits on the network.

#### What Phase 4's checks are

1. **Recommended: branch health on open, and the repository's checks that `heelr pr open` runs and lists:** [Checks](#checks).
2. **The provider's checks,** such as GitHub's, read after the pull request opens. That needs the provider read on a schedule for news of a failed check or a merge, which [Compared with firstmate](docs/comparisons.md#firstmate) also asks for.
3. **Branch health alone.** `heelr run deliver` already runs the checks, but a branch with several runs isn't checked as one before it's opened.

#### Who confirms a pull request

1. **Recommended: the drover runs `heelr pr open --yes`** after the engineer chooses it in a selector, so Phase 4's done-when holds: the engineer only answers selectors. Only the drover's template stops a drover that runs it unasked. [Rules an agent can't override](#rules-an-agent-cant-override) denies the agent's own `git push` and `gh pr`, and `heelr pr open` runs those itself, so a deny rule would have to name `heelr pr open --yes`, which also stops the drover when the engineer chose it.
2. **`--yes` is the engineer's alone,** refused in any terminal with a role, as `heelr review submit` is. The engineer types it, or a panel action runs it.

#### Who writes a pull request

1. **Recommended: the drover,** with `--title` and `--body-file`, by the repository's conventions, which the CLI doesn't read. Heelr's own text is the fallback.
2. **Heelr alone,** from the route. Every pull request then reads the same, whatever the repository asks.

#### Steps from a playbook's stages

1. **Recommended: a step names its stage:** [Steps from a playbook](#steps-from-a-playbook).
2. **`heelr route set --from-playbook`** adds a step for each stage. A stage that makes several runs then needs its step split by hand.
3. **Nothing in Phase 4,** and the drover keeps the stage in its conversation, as it does today.

#### `heelr pr` beside Phase 3's command

Phase 3 plans `heelr pr <id-or-url>` to review a pull request, and Phase 4 adds `heelr pr open`. A pull request numbered like a subcommand can't be told apart from it. The proposal is a subcommand for each, such as `heelr pr review <id-or-url>`, for Phase 3 to decide as it builds the command.

### Spaces and runs

#### A space that isn't a repository

A space under an organisation's folder has no worktree of its own. A worker started without `--worktree` then has no branch to commit to and no `heelr.json`, and the drover has no worktree to stay in. Requiring `--repo` there is one answer.

A related question is a `heelr.json` in the organisation's folder that applies to every repository under it. The search for one stops at the repository's root today. A check runs in the folder its file is in, so such a file would need a rule for where its checks run.

#### When the work on spaces is built

[Spaces](#spaces) lists four parts that aren't built, and none has a phase. The proposal builds the line that says what waits across spaces first, because a drover for each piece of work gives the engineer several inboxes.

A question for the engineer: is `heelr new` built in Phase 4 or later? Phase 4 takes a piece of work from its first prompt, and `heelr new` would start that work in a space of its own. [The route](#the-route) doesn't depend on it.

1. **Recommended: later, once the route's steps are built.** It depends on a `tab.new` that left its tab at a shell prompt on 2026-12-01, which isn't explained.
2. **In Phase 4,** so Phase 4's done-when starts from `heelr new` and not from a space the engineer opened.

#### A drover that reports an error

The inbox lists a worker that reports `error`, and not a drover. On 2026-11-18 a fake drover whose scenario failed showed `error` in `heelr status` while the inbox said nothing waited.

#### A watcher that can't follow its space

The watcher tries again for ever, so a space that's gone looks the same as a core that restarted. It logs that it can't follow, and ends once its space has no terminal: [The watcher's log as built](docs/review.md#the-watchers-log-as-built). Since 2026-12-10 a command starts the watcher again while any of the herd lives, with or without a drover, and `heelr doctor` warns of a herd with no drover in any space: [docs/doctor.md](docs/doctor.md). Open: a watcher whose core never comes back, and a warning from `heelr doctor` for a watcher that's live and can't follow. The watcher could mark its own terminal while it can't follow, and the `space` check could warn on the mark.

#### Resuming after a reboot

A reboot ends every terminal, and nothing says which runs could resume. The proposal: `heelr up` lists each run that has a brief and no terminal, and resumes one only when the engineer says so, with the session from [How Heelr learns a session](#how-heelr-learns-a-session). From [Compared with OpenRig](docs/comparisons.md#openrig).

#### A step's owner

`heelr run start` names no step, so the route can't say which run is doing one. Designed for Phase 4 on 2026-12-11: [A step's run](#a-steps-run), with the marker from [How a marker follows its run](#how-a-marker-follows-its-run). Open: [Where a marker comes from](#where-a-marker-comes-from) and [Whether next moves on its own](#whether-next-moves-on-its-own). From [Compared with OpenRig](docs/comparisons.md#openrig).

#### A run that delivers a report

A run's result is its diff, so a run that investigates and changes no file has nowhere to put what it found. `heelr run deliver --report <file>` could hand in a file as the run's result, with no round, and the inbox would open it. A report could recommend a change, and wouldn't start one. From [Compared with firstmate](docs/comparisons.md#firstmate).

#### A limit on the herd

Nothing caps the agents a space runs, and a review round starts four or more. The proposal is a count in the settings that `heelr run start` refuses to pass, naming the runs that hold the places. Whether reviewers and verifiers count is open. From [Compared with firstmate](docs/comparisons.md#firstmate).

#### A setup command for a run's worktree

A new worktree has none of the repository's installed tools, such as `node_modules/`, so each worker installs them before it can run the checks, if its brief or the repository's `AGENTS.md` says to. The proposal is a `setup` command in `heelr.json` that `heelr run start --worktree` runs in the new worktree before the worker starts, and a run that fails it doesn't start. Open: whether Heelr asks the engineer before it runs a command that's new or changed, as cockpit does, when `heelr run deliver` already runs the checks the same file names. From [Compared with cockpit](docs/comparisons.md#cockpit).

#### Removing declined work

Heelr refuses to remove a worktree with work that isn't pushed, and nothing is pushed without the engineer. So Heelr can't remove a branch the engineer declined in its review. A removal that the engineer confirms discards the work is one answer. `heelr run done` ends a declined run, and leaves its worktree and branch as they are.

#### Cleaning up after a closed space

`heelr clean` treats a space as closed when no terminal carries its label: [Cleaning up](docs/cleaning-up.md#cleaning-up). Two things are open:

- The rule can't tell a closed space from one whose terminals a reboot ended, so `clean.auto` waits `news.days` before it removes one. Reading the app's `herdr-app` document would be exact, and `hc` has no command that reads it.
- Heelr finds a round's refs only from a folder above the worktree's, so the refs of a worktree outside its repository's folder stay.

### Agents and sessions

#### How Heelr learns a session

Each template asks `heelr session` for `--session-id <id>`, and Heelr records the id. The id goes stale at the first `/clear`, which starts a new session that nothing reports. A `SessionStart` hook receives the new id and its record's path. It could come with the Phase 5 plugin, or with `--settings` on each template's command, which isn't tested. [Resuming after a reboot](#resuming-after-a-reboot) and [Tokens and cost](#tokens-and-cost) depend on the answer.

#### Rules an agent can't override

Install the worker and drover templates with the agent's own deny rules for `git push`, `gh pr`, and `az repos pr`, and have `heelr doctor` check them. Today the rule is a line of prose in the worker's template. From [Compared with OpenRig](docs/comparisons.md#openrig).

#### An effort for each role

[Models](#models) designs an agent and a model for each role, and no effort. firstmate passes an effort beside the agent and the model to each worker it starts. From [Compared with firstmate](docs/comparisons.md#firstmate).

### Playbooks and settings

#### Settings to confirm

Three choices made while building the settings want confirming: no `heelr.json` sets `news.days`, no flag sets `review.rounds`, and `clean.auto` keeps whatever is as new as `news.days`, which `heelr clean --yes` doesn't. [Heelr's settings](docs/settings.md#heelrs-settings) gives the reason for each, and lists what still waits.

#### Another playbook as the default

A space with no playbook gets the one named `default`, and no setting names another, so each `heelr up` that wants one passes `--playbook`. The proposal is a `playbook` key in `settings.json`, with a repository's `heelr.json` over it. It needs a setting that holds text, which [Models](#models) step 1 builds.

The key in `heelr.json` is how a repository adopts a playbook in full: [The repository's conventions first](#the-repositorys-conventions-first). A repository whose `AGENTS.md` points to a playbook has its drover follow the stages, and Heelr doesn't know of it, so the playbook's `reviewers` line starts no reviewer unless `--playbook` names it too.

#### A repository's own way of working

The drover and its workers read a repository's instruction files, and the repository wins over a playbook: [The repository's conventions first](#the-repositorys-conventions-first). Open: whether the drover reports the stage of a playbook the conventions point to, as it does for one its task names. Also open: whether `heelr up` names the files it found in its summary, so the engineer sees which conventions the herd follows, and whether a drover that finds none of them suggests a playbook.

#### Whether a playbook's summary is enough

Each shipped playbook sums up its author's skills, and tells the drover to use a skill when it's installed and the summary when it isn't. Nothing has tested that.

- **The test:** before Heelr builds more on playbooks, run one task twice with each shipped playbook, once with the author's skills installed and once without. Compare what the drover and its workers did at each stage.
- **If the summary does worse:** write a longer summary, add a `heelr doctor` check for the skills in a playbook's `skills` line, or have `heelr up` refuse a playbook whose skills aren't installed. The last ties a playbook to one agent's way of installing skills.

#### Comparing playbooks on the same task

The engineer wants to run several playbooks, their own among them, on one task, then grade the results and compare the costs. The `compare-playbooks` and `compare-reviewers` skills run the trial by hand: [Comparing playbooks](docs/playbooks.md#comparing-playbooks). Open:

- **A command for it:** an attempt for each playbook in a space of its own, a judge that isn't told the playbook, and one page that shows the attempts side by side, rendered as the progress report is. Cost waits on [Tokens and cost](#tokens-and-cost).
- **A drover's questions:** two attempts differ by the engineer's answers as well as by the playbook. A trial needs the answers written down first, or a drover that runs without asking, which Principle 3 leaves out today.
- **Repeats:** an agent's results vary, so one attempt each says little, and repeats multiply the cost.
- **The judge's model:** it might favour work its own model wrote.

[Whether a playbook's summary is enough](#whether-a-playbooks-summary-is-enough) is the first trial to run, by hand, and it shows what a command would have to do.

### Reach and the site

#### Reach from outside the machine

"Not doing" rules out a background service and multi-machine reach, and the web and mobile views under [Later](#later) need both.

#### The pages of heelr.dev

Whether they're built from `README.md` and `DESIGN.md` or written apart. The site is in `website/`, built with Zensical and hosted on Cloudflare. Phase 5 decides it for the first site, and [the clean-up of the docs and the site](#later) looks at the pages again after that.
