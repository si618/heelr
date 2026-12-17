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
| [docs/cleaning-up.md](docs/cleaning-up.md)       | `heelr clean`, the `heelr-clean` dialog, and what the watcher cleans                  |
| [docs/learnings.md](docs/learnings.md)           | `heelr learn`, `heelr reflect`, and the reflector that suggests changes from them     |
| [docs/settings.md](docs/settings.md)             | The engineer's settings and the `heelr-settings` mod                                  |
| [docs/debug.md](docs/debug.md)                   | The `heelr-debug` dialog, and `heelr state`                                           |
| [docs/testing.md](docs/testing.md)               | Each layer of tests, the fake agent, and the mods' checks                             |
| [docs/hosts.md](docs/hosts.md)                   | What a terminal host must give Heelr, and what Heelr waits on from Herdr              |
| [docs/leaks.md](docs/leaks.md)                   | The leak check: `just leaks`, its patterns and lists, and the hooks                   |
| [docs/findings.md](docs/findings.md)             | Phase 0's answers, the live tests, what a Herdr release changed, and research         |
| [docs/comparisons.md](docs/comparisons.md)       | Heelr compared with other tools and methods                                           |

## Principles

1. **One drover per space.** A space is one piece of work, which is one route, and its folder is a worktree or a folder that holds several repositories. The herd may add worktrees as it goes, in more than one repository. However many it has, the space has one drover, and that drover is the only thing the engineer has to talk to. Work that needs a plan of its own gets a space of its own: [Spaces](#spaces).
2. **The CLI owns state; agents and mods only call it.** `heelr` is deterministic and is the single writer. The drover's prompt stays short because the rules live in code, not prose. Mods are views that run `heelr … --json`.
3. **Engineer-paced.** The drover plans in question-and-response with the recommendation first. There is no autopilot loop. It never pushes, merges, or removes a worktree unless the engineer says so. An autopilot loop for some processes might come later, once this way of working has proven itself or models and harnesses have improved, and it would always be opt-in. One agent starts without being asked for at that moment: the reflector that `heelr down` starts, which is on by default. It changes nothing and only suggests. It's skipped when there's nothing to read. `reflect.on_down` turns it off: [docs/learnings.md](docs/learnings.md#when-heelr-down-starts-one).
4. **Herdr-native.** Built on `hc` (herdr-core) and Herdr app mods only. No tmux, no Windows Terminal tabs, and no terminal `herdr` CLI. `hc` runs every agent. A Claude Code mod and a web UI are later views over the CLI, and neither is a base.
5. **Status is reported, never guessed.** Agent state comes only from `hc` status (OSC 7501). No screen scraping, no `pgrep`, and no timer that stands in for a status. One wait has a limit: a review gives a live worker 30 seconds to report a turn on the line that hands it findings. Only the status it reports says it took the line, and the limit only decides when the engineer hears that it didn't: [Delivery](#delivery).
6. **Invisible from the outside.** Heelr commits nothing of its own to a target repository and posts nothing to a pull request. Team-mates who don't use Heelr see ordinary branches, commits and review comments. The one deliberate exception is the progress report, which is opt-in per space.
7. **One review engine, two sources.** Reviewing an agent's local diff and reviewing a pull request use the same thread model, the same diff component, and the same look. Each source keeps its own anchoring and its own pane. A local round anchors with Heelr's engine, and a pull request's threads keep the provider's anchoring, because the provider holds them and the team reads them there. Until 2026-12-10 the two sources shared the anchoring and the mod. [Reavr and Heelr](#reavr-and-heelr) then split the pull request into its own pane, so a local thread is never one click from publishing.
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
| **Learning**   | A surprise or a correction an agent or the engineer met, which `heelr learn` records in the space's state                                     |
| **Reflection** | A file `heelr reflect` writes of what a reflection reads: the learnings no reflection has read, a digest of each run, and the space's prompts |
| **Reflector**  | An agent that reads a reflection and suggests changes, which the engineer decides on                                                          |
| **Submission** | One review the engineer submits on a round: a verdict, with what they say and the pending comments, marks, and follow-ups it sends the worker |
| **Work data**  | Anything from an employer's provider or repository: names, URLs, people, numbers, and text                                                    |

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
│ │        │         │ inbox │ │   │   ├ reviewer  heelr.reviewer=… │   │     reviews/<id>.jsonl   │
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
- **Watcher:** `heelr watch`, one per space, in a terminal of its own with no parent, so it outlives the drover. `heelr up` starts it beside the drover. Until `heelr down` stops it, a command that finds a space with a live drover and no live or working watcher starts another (`up::revive`). After `heelr down`, its `watcher-down` file stops any command starting one until `heelr up` runs, even while the drover is live. It consumes `hc events --label herdr.space=<id>`, and updates the inbox and the news with no model turn. It acts on Heelr's own labels as well as `hc` status: `heelr.progress` on a worker, and `heelr.verdict`, which `heelr review submit`, `heelr review follow-up --now`, and `heelr review more` set on the drover, so the drover hears of a verdict or of work sent to a worker at once. The 15-second heartbeat is the fallback for a label that wasn't set. `--debug` prints each event and what came of it. Each line it prints is also kept in the space's `watch.jsonl`.
- **`hc` templates:** `heelr-drover.md`, `heelr-worker.md`, `heelr-reviewer.md`, `heelr-verifier.md`, `heelr-reflector.md` in `~/.config/herdr-core/templates/`, or `%APPDATA%\herdr-core\templates\` on Windows. The drover's should stay under 4 KB.
- **Playbooks:** Markdown files in `playbooks/` in Heelr's config folder, three of them shipped. `heelr up --playbook <name>` copies one into the space for its drover. A playbook names its reviewers, which are files in `reviewers/` beside it. A playbook guides the drover, and sets no rule: [Playbooks](#playbooks).
- **Mod `heelr`:** A side panel with the herd, the inbox, the route, and a "start drover" action when the space has none. Forked from the shipped `agents` mod. Docked by the `heelr` layout, and a dialog in any other. It runs `heelr status` again when a status or a `heelr.*` label in the space changes, which the app's `terminals()` tells it, when the clean-up dialog has removed something, and every 5 seconds for the rest: [docs/dock.md](docs/dock.md#when-the-panel-asks-heelr-again).
- **`heelr dock`:** Adds the `heelr` panel, on the right of the shown tab, and one line under the list of spaces to a layout the engineer already uses. `heelr undock` takes them out. A click on the line hides and shows the panel. The line gets no height in a space Heelr has nothing in. A layout has one tab bar and names its own mods, so a layout of Heelr's own replaced the engineer's Files, Changes, and tab bar. Heelr's two blocks are found by their ids, and nothing else in the layout changes. A layout the app ships is copied to `heelr` first, because the app replaces its own on every start. [docs/dock.md](docs/dock.md) has it as built.
- **Mod `heelr-settings`:** A dialog mod with the engineer's settings, in sections, each setting with its control. Laid out as the app's own Settings, the `frame-settings` mod, and opened the same way, as a dialog. Its size is a share of the window since 2026-12-15, as `heelr-debug`'s and `heelr-clean`'s are: [docs/settings.md](docs/settings.md#heelrs-settings).
- **Mod `heelr-debug`:** A dialog mod with an overview of the space's state, which `heelr state` prints, the news, the watcher's log, and the state folder's files. Laid out as `heelr-settings` is. It took the news and `Logs` from the panel's foot: [docs/debug.md](docs/debug.md).
- **Mod `heelr-clean`:** A dialog mod that shows each thing `heelr clean` would remove, with its content, and removes it on `Clean up`. Laid out as `heelr-settings` is: [docs/cleaning-up.md](docs/cleaning-up.md#the-clean-up-dialog).
- **Mod `heelr-review`:** A pane mod with the review surface for a worktree's review. Forked from the shipped `changes` mod; the gallery's `reviewer` is the closest prior art.
- **Reavr:** The `reavr` CLI, the `reavr` pane and panel mods, and the `reavr-settings` and `reavr-debug` dialog mods: a pull request's review, beside Heelr. It has its own crate, state folder, and mods. It owns the providers, and Heelr's engine reads the change for it: [PR review](#pr-review). It replaces the `heelr-pr` mod of the first design. Its panel sits under the `heelr` panel in the same dock. Its foot has `Reavr Debug` and `Reavr Settings` as icons at its right, each named in a tooltip, as the `heelr` panel's has `Heelr Debug` and `Heelr Settings`: [Reavr's settings and debug](#reavrs-settings-and-debug).
- **Claude Code plugin:** Skills that teach an agent the `heelr` verbs, and a `SessionStart` hook recording the review baseline. Published through a Claude Code plugin marketplace once stable. Until then `heelr --skill` prints one manual for any agent, as `hc --skill` does: [docs/drover.md](docs/drover.md).
- **Claude Code mod:** A view of a space in a Claude Code session: the herd, the inbox, and the news in a pane, and tools that let the session call `heelr`. It's planned for Phase 5. It reads `heelr status --json --space <id>`, as a Herdr mod does, so the CLI needs no change for it. The review surface stays in Herdr. [Other hosts](#other-hosts) gives the reasons.

Mods are plain JavaScript, run by the app's embedded QuickJS engine. They're type-checked against the app's typings and against types generated from the CLI's JSON, checked by ESLint, and tested: [docs/testing.md: The mods' checks](docs/testing.md#the-mods-checks).

Each JSON output carries a `schema` number, and every one stays at 1 until Heelr's first release. Until then you install the CLI and the mods together from one checkout, and a mod that is older than the CLI isn't reported.

The agent a template starts is fixed today: each of the five templates' commands is `claude $(heelr session)`, and the reviewer's, the verifier's, and the reflector's add Claude Code's limits. Once Heelr runs with another agent, the agent becomes a Heelr setting, so an engineer chooses the agent for each role without editing a template. The command becomes `heelr start`, which reads the terminal's agent from a label and runs it from the agent's profile, so one template serves every agent for its role. `just install-templates` already rewrites the `command` line when it installs a template. [Models](#models) designs the setting, and [Agent profiles](#agent-profiles) what Heelr knows of each agent.

Mods can't share code, and copies of shared code in every mod drift apart. Heelr avoids the problem by keeping mods thin: all logic is in the CLI, and each mod is a renderer over JSON.

### State

- **Per space:** the state directory has a folder for each space, `spaces/<space-id>/`. Opening a session reads `route.md`, and nothing else is mandatory. The folder holds:
  - `route.md`, `inbox.jsonl`, `news.jsonl`, and `progress.jsonl`
  - `route.lock`: locked by a command while it writes `route.md`, and by `heelr run start --step` from its check until `hc` has started the worker, so two starts take turns. A command that needs both locks takes `watcher.lock` first. Phase 4, not built
  - `journal.jsonl`: the route's changes and the drover's reasons for them, which no session reads on open: [The route file](#the-route-file). Phase 4, not built
  - `playbook.md`: the space's copy of its playbook
  - `reviewers/<name>.md`: its copy of each reviewer the playbook names
  - `watch.jsonl`: what the watcher wrote
  - `drover-taken.json`: the last news the drover took from the watcher
  - `settings.json`, `settings-changes.jsonl`, and `settings.seen.json`: the session level's settings, its change log, and the last copy a reader saw, from [Settings levels](#settings-levels)
  - `user-settings.seen.json`: the last copy of the user level's `settings.json` a reader in this space saw, from [Settings levels](#settings-levels)
  - `watcher-heartbeat`: when the watcher last called `hc` or read an event from `hc events`, so a command can tell a stuck watcher from a working one
  - `watcher-debug`: written by `heelr up --debug`, and removed by `heelr up` without it, so a watcher started again runs with `--debug` as `heelr up` started it
  - `watcher-down`: written by `heelr down`, and removed by `heelr up`, so nothing starts the watcher in between
  - `handing.lock`: locked by `heelr review follow-up --now` and `heelr review more` from the record of the work they hand a worker until they know whether its line went, and shared by the watcher while it reads that work, so it never reads work whose outcome is still coming. The watcher tries for it for 250 ms and doesn't wait longer: while a command holds it, the watcher leaves handed work for the label the command sets once it releases the lock, or for its next heartbeat. A command takes it after the review's log, as `follow-up` does, and takes `inbox.jsonl` only inside it, as the watcher does, so none waits on another in a circle
  - `clean.lock`: locked by `heelr clean --yes` while it removes, so a list taken meanwhile says so. It holds why the last removal failed and what it was to take, and nothing once one succeeds
  - `watcher.lock`: locked by `heelr down` while it holds and ends the watcher, by `heelr up` from before it lists the terminals until its drover has started, and by another command while it decides to start the watcher, so they take turns
  - `sessions.jsonl`: the agent session each terminal Heelr started began with
  - `learnings.jsonl`: each learning `heelr learn` recorded, which `heelr clean` keeps while the space is open. Once it closes, `clean.auto` keeps the space while a learning or a suggestion is unread
  - `reflections/<n>.md`: each reflection `heelr reflect` wrote, counted from 1. Once the space closes, one keeps the space only until `news.days` would hide it
  - `reflections.jsonl`: the number of each reflection and the ids of the learnings it covered. `heelr reflect` reads it, numbers the next, and records what it covers under the file's lock, so two at once don't cover a learning twice. One written for a reflector covers its learnings once the reflector is done
  - `suggestions.jsonl`: each change a reflector suggested, each reflector's word that it's done, and which suggestions the engineer has been shown
  - `reflector.lock`: locked by `heelr reflect --read` and `heelr down` from before they look for a reflector that still reads until theirs has started, so two at once start one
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
- **Reavr's own:** Reavr keeps what it fetched from a provider in a state folder of its own, and Heelr records only a pull request's key: [Reavr's state](#reavrs-state).
- **Per repo:** `<git-dir>/heelr/` holds session baselines. Snapshots are commit objects at `refs/heelr/<space>/<worktree>/round-N`, built with a temporary index so the engineer's index is never touched.
- **The state directory is the platform's own:** `~/.local/state/heelr/` on Linux, `%LOCALAPPDATA%\heelr\` on Windows, and `~/Library/Application Support/heelr/` on macOS. On Linux, `XDG_STATE_HOME` replaces `~/.local/state`. `HEELR_STATE` names another folder on any platform, which the tests use.
- **Logs are append-only JSONL under a file lock**, with the current view derived on read. This is because agents, the watcher and mods all write through the CLI at once and a mutable `state.json` would race. A crash can cut a write short. The next write starts a new line, and a read skips the cut line and counts it.
- **Discovery is by label:** `heelr.role`, `heelr.run`, `heelr.review`, `heelr.round`, `heelr.reviewer`, `heelr.reflection`, plus Herdr's own `herdr.space` and `herdr.tab`. A space's watcher carries `heelr.space` in place of `herdr.space`, so the app gives it no tab. Workers are started with `--outlive-parent`, so a drover restart re-adopts its herd by label. A command that writes state the watcher acts on, and that no `hc` event announces, also sets a label to a value that changes on every write, such as its time, so the watcher reads the file on the `labels` event and no reader polls it: `heelr run status` sets `heelr.progress` on its worker, `heelr run done` sets `heelr.done`, and `heelr review submit`, `heelr review follow-up --now`, and `heelr review more` set `heelr.verdict` on the space's drover.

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

`heelr run start --worktree` makes a run's worktree and records it in `worktrees.jsonl`, and `heelr run done --worktree` removes it with its branch: [the drover's worktrees as built](docs/drover.md#the-drover). Two parts of the design aren't built:

- **`--repo <folder>`, not built:** names the repository when it isn't the one the drover's folder is in, so a space under an organisation's folder can work in each repository there. [A space that isn't a repository](#a-space-that-isnt-a-repository) asks whether to require it there.
- **Strays, not built:** a worker can still make a worktree on its own. `hc ls` gives each terminal's live folder, so `heelr status` would show a run whose folder is neither the space's own folder, nor a recorded worktree, nor a folder inside one of them. Heelr wouldn't adopt or remove it. Whether `hc ls` still gives the live folder after a terminal changes folder on Linux isn't measured yet, and the rule depends on it.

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

- **Why:** the reviewer, the security reviewer, and the adversarial reviewer are fixed in the code. An engineer who wants a reviewer for lean code, for tests, or for architecture has no place to put one, and each shipped playbook's own review runs outside Heelr's round.
- **What the published reviewers show:** eight were read on 2026-12-05, among them ponytail's `ponytail-review`, Addy Osmani's `code-review-and-quality`, Lauren Tan's `adversarial-review`, Matt Pocock's `code-review`, and the review skills of superpowers, gstack, and compound-engineering. Each is two things. One is a process: fix the diff, start reviewers with a fresh context, gather findings, print a report. `heelr review` already does that. The other is one or more lists of what to read for, and that list is the part to take.
- **The word:** reviewer is the kind, and each has a name, such as `standards`, `security`, `adversary`, or `ponytail`. The one built in takes the name `standards`, so reviewer is free to mean any of them, and it's the word every published one uses. The commands, the flag, the folder, and the label say reviewer. Since 2026-12-06 the rest says it too: the plan, the other docs, the code's `Reviewer` type, and the state files. Reader is left to mean a person who reads a page.
- **A reviewer's file is only what to read for.** It's the text a round's brief puts under `What to read for`, as the security reviewer's and the adversarial reviewer's texts in `crates/heelr/src/reviewer.rs` are today. Its front matter can hold `description`, `source`, `skill`, and `brief`. `skill` names the published skill the file was written from, as a record alone: a reviewer holds its own text and never runs a skill, because a skill differs from machine to machine, brings a report format of its own, and can sit in the repository where the work under review could change it. `brief` says the reviewer is given the brief of the run that made the work.
- **The CLI keeps the rest:** the frozen round, what a reviewer can run, the finding and its evidence, the verifier, the verdicts, and the engineer's gate. A reviewer's file can't change how a finding is recorded, so a published reviewer's own output format is left out when its list is taken.
- **Where they are:** `reviewers/` in Heelr's config folder, beside `playbooks/`. Heelr ships `standards`, `security`, and `adversary` there with the texts it had in the code, and `just install-playbooks` copies them. The binary holds the same three files, so a review with no playbook needs nothing installed.
- **A default playbook holds the default.** `default` names `security`, `adversary`, and `standards`, and has no stages. When its drover starts, a space without a playbook gets a copy of `default`. Heelr takes it from `default.md` in the config folder, or from the binary when the folder has none. So every space's reviewers come from one place, a playbook's `reviewers` line, and the engineer can read and change the default. A drover isn't pointed at a playbook with no stages. Decided and built on 2026-12-06: the three were a list in the code until then, which a space with no playbook got and nothing could change.
- **`standards` judges by the standards of the repository under review.** Its file, `reviewers/standards.md`, says where they are. First is that repository's `REVIEW.md`, then its `AGENTS.md` and any instruction file for one agent, such as `CLAUDE.md`. Widened from `AGENTS.md` or `CLAUDE.md` on 2026-12-08. A repository can have none of them, or files that don't say how code is written or reviewed. Then the file lists what a careful reviewer reads for in any codebase. Heelr wrote the list in its own words from `five-axes`, `sceptic`, `minimalist`, and `ponytail`, and from the published skills they follow: `code-review-and-quality`, `adversarial-review`, and `ponytail-review`. The file names those skills and their repositories in its front matter alone. Its body goes into every round's brief, so it carries no attribution sentence, unlike the other reviewers. It keeps one line for a security fault or a risk to data, because a playbook such as `matt-pocock` starts no `security` reviewer. It leaves out the rest of what `security` and `adversary` read for. It also leaves out what a repository decides for itself, such as style. Decided on 2026-12-10. Until then that case had one line: a bug, a security fault, a risk to data, or a break with the pattern of the code around the change. No shipped file holds the standards. Heelr adds two lines to the brief. The first names the commit that holds the standards, and whether it has a `REVIEW.md`. That's the commit the run's worktree started at, which `heelr run start --worktree` records before the worker can act, else the review's base, and never one a ref names, because a worker can move a base branch's local or remote-tracking ref to a commit of its own. So a run is judged by the rules it started under, and a rules change that lands mid-run applies from the next run. Decided on 2026-12-17, in review round 6 of settings levels: until then a merged commit a base branch's ref held could give the rules. The same commit gives the `review` section of `heelr.json`, so a run can't turn off a reviewer or change its own rounds. Decided on 2026-12-17: until then the line named the round's copy of `REVIEW.md`, so a run that loosened it was judged by its loosened copy: [docs/review.md: The rules come from the base](docs/review.md#the-rules-come-from-the-base). The second, added on 2026-12-10, names the round's other reviewers that read it. It leaves out one the base's `heelr.json` turns off, and one that said it couldn't read the round. It also leaves out one whose terminal ended before it said it's done. So `standards` reads for security only when no `security` reviewer reads the round. The watcher starts `standards` after a round's other reviewers, so its brief names none whose start then fails. Until 2026-12-06 it was named `rules` and had no file, so nothing in `reviewers/` said what it judged by.
- **The `reviewers` line is the whole list.** A playbook names its reviewers in its front matter, such as `reviewers: standards, spec`, and a round starts those and no other. A playbook without the line, and a space without a playbook, get the reviewers of the default playbook: `security`, `adversary`, and `standards`. Each shipped playbook names only the reviewers its own review skill asks for. `heelr up --playbook` copies each named reviewer's file into the space beside its copy of the playbook, and the watcher reads those copies and never the work under review. Decided on 2026-12-07. The first build started `standards` in every round whatever the line said, and each shipped playbook named Heelr's three beside its own, so a reader couldn't tell from the line what a round would start.
- **A round keeps its own list.** The watcher writes the reviewers a round starts with to `reviews/<worktree>.round-<n>.reviewers` before it starts the first, and every later check of that round reads the file: who it waits for, whether it's clean, how it closes, and which name `--reviewer` takes. A playbook that changes while a round is read changes the rounds after it. `verifier` and `fixes` can't name a reviewer, because a round keeps a file of its own under each name beside the briefs.
- **The settings still apply.** `false` at a reviewer's name under `review` in the `heelr.json` of the commit a round's rules come from turns that reviewer off, whichever playbook names it, and `standards` like any other. When it turns off every reviewer of a round, the first of the round's list reads it, because a round with no reviewer never ends. Nothing limits how many reviewers a playbook names. A limit of four was built first and removed on 2026-12-05, before it merged: each reviewer is an agent session for every round, and the engineer who writes the list decides what that's worth. A playbook's process isn't Heelr's to cap, and its cost is Heelr's to show: `heelr up` names the reviewers each round starts and says each is a session, and the token report is to give the cost.
- **The reviewers Heelr ships,** each written from its source and naming it, as the playbooks do:
  - `ponytail` from `ponytail-review`
  - `five-axes` from Addy Osmani's `code-review-and-quality`
  - `sceptic`, `architect`, and `minimalist` from Lauren Tan's lenses
  - `spec` from Matt Pocock's spec axis
  - **The shipped playbooks' reviewers:** each names the ones its own review skill asks for, and none of the default's: `five-axes` for `addy-osmani`, `sceptic`, `architect`, and `minimalist` for `lauren-tan`, and `standards` and `spec` for `matt-pocock`. Until 2026-12-07 each added its own to `security`, `adversary`, and `standards`.
- **Commands:** `heelr reviewer list` and `heelr reviewer show <name>`, as for playbooks. `heelr up --playbook` refuses a playbook that names a reviewer that isn't there, before anything starts. `--reviewer` on `heelr review finding` and `heelr review done` replaces `--reader`, which still works.
- **How a reviewer is told apart:** its terminal has the role `reviewer` and the label `heelr.reviewer=<name>`, so whatever follows a reviewer follows it. Its findings record under its name. That's so of every reviewer, `standards`, `security`, and `adversary` among them.
- **How one was told apart before:** until 2026-12-15, `security` and `adversary` were roles of their own, so two labels each said which reviewer an agent was. The engineer decided that day that Heelr doesn't read those two roles in older labels and records as reviewers. State written before 2026-12-06 named the field `reader` and the built-in one `reviewer` or `rules`, and Heelr reads each.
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

| Part                      | Decision                                                                                                                                                                                                                                                                                                      |
| ------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Who reads it              | A reviewer for each slice, a security reviewer, and an adversarial reviewer. The security reviewer is built in, and each of the three has a setting                                                                                                                                                           |
| Who starts it             | Heelr, when `heelr run deliver` passes the checks. The worker doesn't start it and can't skip it                                                                                                                                                                                                              |
| Who it is                 | A fresh agent from the `heelr-reviewer` template, labelled `heelr.role=reviewer`, `heelr.reviewer=<name>`, `heelr.review=<worktree>`, and `heelr.run=<run>` when a run made the work, in the worktree. It never edits                                                                                         |
| What it reads             | The run's brief, the diff from the review's baseline to the working tree, with uncommitted and untracked files, and the commit messages, where the worker puts what it read outside the repository. After the run's branch merges its base branch, the brief marks each file that's as the base branch had it |
| What it judges by         | The repository's own rules. Heelr carries none                                                                                                                                                                                                                                                                |
| What a finding is         | A defect the author must act on, with a failure scenario and the evidence the reviewer read. No praise, no style, nothing on code the diff didn't change                                                                                                                                                      |
| How a finding is recorded | With `heelr review finding`, one call for each. Nothing reads the reviewer's screen                                                                                                                                                                                                                           |
| Who checks it             | A verifier agent that tries to refute it. Only a finding that survives reaches anyone. A `note`, which nobody on the run can settle, such as a claim about code outside the repository, goes to no verifier and waits for the engineer                                                                        |
| Where it goes             | Into the worktree's review, as a thread the reviewer wrote. The worker gets the ones at or above the must-fix level at once                                                                                                                                                                                   |
| How many rounds           | Until one round is clean, or three have run. Then the run waits in the inbox for the engineer. Both numbers are settings                                                                                                                                                                                      |

Each finding is its own record, which a program can sort and follow between rounds.

A review keeps round 1's base, so once the run's branch merges its base branch, the diff holds the base branch's changes too. Each round records each commit the branch merged in from a base branch, and the files that are as that commit has them. The briefs mark those files, and a note on one is refused. A real fault in one is pre-existing unless the run's own change causes it, which the verifier decides, so the base branch's own faults wait for the engineer and don't go to the worker. The files stay in the diff, because some of those faults are real and worth keeping: leaving them out would hide them. A run has two base branches: the one its worktree started from, the branch `HEAD` named in the drover's folder, which `worktrees.jsonl` records, and the repository's default branch. A run started from a space's own branch can merge either, or both, and once the two merge each other, which one a commit came from can't always be told. So a round counts every commit merged in, and a file is the base branches' when it's as any of them has it. Decided on 2026-12-16: [heelr#130](https://github.com/si618/heelr/issues/130).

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

Reavr reviews a pull request. It's a program of its own beside Heelr, with its own crate, mod, panel, and state, and Heelr's review engine reads the change for it. Designed on 2026-12-10. `reavr open <url>` opens a pull request for review in the `reavr` mod. Comments stay pending locally until the engineer publishes, and agent findings arrive as pending comments the engineer can keep, edit, or discard. Where it opens depends on whose pull request it is:

| The pull request                   | Where it's reviewed                                                                 | Why                                                                                                                                                             |
| ---------------------------------- | ----------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Someone else's, or other work      | A space of its own: a worktree at the PR head, and a reviewer agent beside it       | It's a different piece of work, with no route. It needs its own checkout, it's removed when the engineer has voted, and it works for someone who runs no drover |
| The one this space's work produced | This space: the worktree it came from, with the worker that wrote it and its briefs | The code, its author, and the plan are already here, and a reviewer's comment has to reach that worker                                                          |

- **How Heelr tells them apart:** a pull request is the space's own when its head branch is the branch of a worktree the space recorded. [The hand-over](#the-hand-over) says how Reavr asks.
- **Addressing in a space's own pull request:** the review's reviewers are still people, so a comment the engineer writes stays pending and no agent acts on it. A reviewer's comment that the engineer routes goes to the run that owns the worktree, as [Who a comment is for](#who-a-comment-is-for) says. An Ask goes to that run too, because it wrote the code.

#### Reavr and Heelr

Reavr takes everything that touches a provider, and Heelr keeps everything that reads code or reaches an agent. Decided on 2026-12-10.

| Part                                                                | Owner                      | How                                                                                                                                                                                                                                                                  |
| ------------------------------------------------------------------- | -------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| The provider interface and each provider                            | Reavr                      | `crates/reavr/` holds the interface, the Azure DevOps provider, and the fake provider the tests use. Heelr has no provider code, so it reaches no pull request, and Principle 6 holds for it                                                                         |
| The pull request: base, head, iterations, threads, votes, and gates | Reavr                      | Fetched when its mod refreshes, at most once a minute for each pull request, and kept in its state folder. Reavr runs no background service                                                                                                                          |
| Pending comments, replies, and the vote                             | Reavr                      | Kept in its state until the engineer publishes them. Only `reavr publish` writes to a provider, and it refuses a terminal that carries `heelr.role`, as the engineer's Heelr commands do                                                                             |
| Agent findings                                                      | Heelr's engine, then Reavr | A round of Heelr's review reads the pull request's worktree, from `heelr review start --read`, with `--base <merge-base>` while the worktree has no review: [The hand-over](#the-hand-over). Reavr turns each finding the verifier confirmed into a pending comment  |
| The review engine: rounds, threads, anchoring, and verdicts         | Heelr                      | Reavr has no engine of its own, as Principle 7 asks. It runs `heelr review` commands and reads their JSON, as a mod does                                                                                                                                             |
| The pane                                                            | Reavr                      | The `reavr` pane mod replaces the planned `heelr-pr`. It draws the diff as `heelr-review` does, with the provider's threads, the pending comments, the gates, and the votes. Reavr's panel, the `reavr` panel mod, lists the pull requests that wait on the engineer |
| `heelr pr open`                                                     | Heelr, through Reavr       | Phase 4. The drover writes the title and the description, with Heelr's text from the route as the fallback, and `reavr create` creates the pull request. It pushes, so the engineer runs it, or the drover when the engineer asks                                    |
| A run: its worker, brief, address, and rounds                       | Heelr                      | Reavr records no terminal. It reaches a worker through `heelr review` commands                                                                                                                                                                                       |

- **Two programs that call each other's CLI:** `reavr` runs `heelr … --json`, and `heelr` runs `reavr … --json`, as Heelr runs `hc`. Neither crate depends on the other, and each is the single writer of its own state, so Principle 2 holds for both.
- **Reavr works without a drover.** Someone else's pull request gets a space with a watcher and no drover, which `heelr up --watcher-only` starts, so the round's reviewers and verifier run. `reavr open` makes the worktree at the pull request's head in the clone the engineer names, opens the space, and starts the round.
- **What Heelr drops:** `heelr pr <id-or-url>` from the first design, which `reavr open` replaces, and the `heelr-pr` mod.

#### Reavr's state

- **Its own folder:** `reavr/` in the platform's state directory, beside `heelr/`. That's `~/.local/state/reavr/` on Linux, `%LOCALAPPDATA%\reavr\` on Windows, and `~/Library/Application Support/reavr/` on macOS. On Linux, `XDG_STATE_HOME` replaces `~/.local/state`, and `REAVR_STATE` names another folder on any platform, which the tests use. It's in no worktree.
- **A pull request has a key:** `pr-` and ten random lower-case letters and digits, made when Reavr first opens it. A hash of the pull request's URL would let anyone who guesses an organisation's name confirm it, and a random key carries nothing.
- **The files:**
  - `index.jsonl`: each key with its provider, host, organisation, project, repository, and number, and once `reavr clean` removes its folder, its final state, merged or closed, and when. With `repos.jsonl`, it's the only file that names them
  - `repos.jsonl`: each remote URL `reavr repo-id` resolved, with no user name or password, and the provider's repository id, from [The hand-over](#the-hand-over)
  - `prs/<key>/pr.json`: the latest fetch, with the title, the description, the base, the head, the iterations, the votes, and the gates
  - `prs/<key>/threads.jsonl`: the provider's threads, as last fetched
  - `prs/<key>/pending.jsonl`: the engineer's pending comments, replies, and vote, and the agent findings that became pending comments
  - `prs/<key>/published.jsonl`: what `reavr publish` sent, with the ids the provider gave it
  - `prs/<key>/routed.jsonl`: each thread the engineer routed to a run, with the run, the space, and the comment's id in Heelr's review
  - `news.jsonl`: what Reavr saw change on each pull request, such as new comments, a vote, a merge, or a close, and what `reavr publish` sent, by key
  - `deny/words.txt`, `deny/lines.txt`, `deny/allow.txt`, and `deny/dismissed.jsonl`: the deny list, its dismissals, and their log of `add` and `remove` records, which [Work data](#work-data) describes
  - `spaces/<space>/`: the session level's `settings.json` and its `settings-changes.jsonl`, from [Reavr's settings and debug](#reavrs-settings-and-debug)
  - `seen/`: the last-seen copy of the user level's `settings.json`, of each space's session level, and of `deny/allow.txt`, which [Reavr's settings and debug](#reavrs-settings-and-debug) compares with the files
  - `log.jsonl`: what Reavr did, by key, with no name, title, or text from a pull request
- **Heelr records only the key.** `worktrees.jsonl` gains `pr`, the key of a worktree's pull request. Heelr's state, its news, the watcher's log, and `heelr state` name a pull request by its key alone, and a mod asks `reavr show <key> --json` for its title and link.

#### Reavr's settings and debug

Reavr looks and works as Heelr does, so an engineer who knows one panel knows the other. Decided by the engineer on 2026-12-11.

- **A panel of its own, under Heelr's:** the `reavr` panel mod stays separate from the `heelr` panel, and sits under it in the same dock, split top and bottom, with Reavr in the bottom half. The `heelr` panel shows one space. Reavr's lists the pull requests that wait on the engineer in every repository, and works without a drover. Drawn inside the `heelr` panel, it would leave the `heelr` panel to handle Reavr not being installed. The app's dock already splits a group: a drop either merges into a group's tabs or splits beside it, as `DockDrop` in herdr-app's `api/gpui-kit.d.ts` says, read on `master` at `3b155aa`. Decided by the engineer on 2026-12-12. Whether Reavr places it there is [a decision wanted](#where-reavrs-panel-goes-when-its-installed).
- **The panel's foot:** from left to right, `Reavr Clean up` while there's something to clean up, then `Reavr Debug`, then `Reavr Settings` at the right edge. It's drawn as the `heelr` panel draws its foot, as icons alone at the right of the panel's bottom edge, each named in a tooltip: [docs/debug.md](docs/debug.md) and [DESIGN.md](DESIGN.md). Each tooltip starts with the product's name, as the `heelr` panel's `Heelr Clean up`, `Heelr Debug`, and `Heelr Settings` do, so no two tooltips the engineer sees are both `Debug` or both `Clean up`. Decided by the engineer on 2026-12-12, when the `heelr` panel's foot kept `Debug` to match the names of Herdr's own. On 2026-12-13 the engineer chose the icons, their order, and the product's name on every tooltip of both feet.
- **`Reavr Settings`** opens the `reavr-settings` dialog, laid out as `heelr-settings` is. Reavr's settings follow what [Settings levels](#settings-levels) builds for Heelr from [issue 89](https://github.com/si618/heelr/issues/89), so the two settings dialog mods and the two CLIs work the same way. Phase 3's step 2 waits on it. Decided by the engineer on 2026-12-11:

  | Level      | File                                                   | Whose it is                                  |
  | ---------- | ------------------------------------------------------ | -------------------------------------------- |
  | User       | `settings.json` in Reavr's config folder               | The engineer's, for every space              |
  | Repository | None of Reavr's settings take one today                | The repository's, for everyone               |
  | Session    | `spaces/<space>/settings.json` in Reavr's state folder | The engineer's, for one space's pull request |

  The levels work as Settings levels builds them for Heelr:

  - **One resolving function,** as Settings levels builds for Heelr: a flag where the key takes one, then the session, then the repository, then the user, then the default. Every Reavr command reads a setting through it.
  - **`reavr settings set`, `unset`, and `show` take `--space <id>`,** which writes or shows the session level, as `heelr settings` will once Settings levels step 1 builds it. `show --space` prints every level and which wins, and the dialog shows each level's value on a row that expands, with a control under its header that chooses `User` or `This space`.
  - **How Reavr knows the space:** a pull request's space is the one Heelr recorded its key in, through `heelr pr link`, or the one `reavr open` made for someone else's pull request. `--space` names it otherwise.
  - **Where Reavr differs, and why:**
    - **The guarded settings take the user level alone.** `public_repos`, `hosts`, and any later setting that decides what reaches the deny list or where a token goes have no session level and no repository level. They decide things while `reavr open` reads the pull request and finds its run, before any space is known, and a repository's visibility or an SSH alias's host is the same in every space. A repository can't vouch for itself either, as [Work data](#work-data) decided. Decided by the engineer on 2026-12-11.
    - **One last-seen copy of the user level, where Heelr keeps one in each space.** Heelr's news goes to each space's own panel, so each space reports a change itself. Reavr's news has one place, the `reavr` panel, which lists the pull requests of every space, so one copy makes a change news once where the engineer sees it. A copy for each space would repeat the line there. A reader with no space, such as `reavr seen` from a hook, reads the same copy. Decided by the engineer on 2026-12-12.
    - **The other settings take the user and session levels,** and no repository level: `refresh.seconds` and `clean.days` are about the engineer's machine and state. A session value is resolved once the space is known. The dialog shows each level that doesn't apply as not applicable, so its rows have the same shape as Heelr's.
    - **The session level is guarded as the user level is,** though it holds only the settings that aren't guarded ones. Either level refuses a change from a terminal that carries `heelr.role`. Each change is recorded in `settings-changes.jsonl` beside its level's file, as Heelr records its own: in `spaces/<space>/` in Reavr's state folder for the session level, and in Reavr's config folder for the user level. A record holds the level, the space, the setting, its new value, and the time. The hooks and `just leaks` check both levels: they fail on a value in either file that isn't the value its latest record gives, and say it's the engineer's to confirm. So a value a worker writes, or one the engineer removed and a worker put back, fails. The session file is in Reavr's state folder, outside any worktree, under the same template write denies as the config folder: [Work data](#work-data).
  - **A token goes only to the provider's own hosts,** built into the code: `dev.azure.com` and `*.visualstudio.com` for Azure DevOps, and the same for each later provider. No setting adds a host that receives a token. Decided by the engineer on 2026-12-11, after a review found that a confirmation in a file a worker can append to would send the token wherever a worker pointed it.
  - **Every change is news at the next check.** Reavr keeps a last-seen copy of each level's `settings.json` and of `deny/allow.txt` in `seen/` in its state folder, with one copy of the user level for every space, as "Where Reavr differs" above says. Every `reavr` command and the panel's refresh compare the files with the copies, and so do the hooks and `just leaks`, through `reavr seen`, when Reavr is installed. A difference writes a line to `news.jsonl`, naming the setting or the entry, the level, and the old value from the copy and the new from the file, then updates the copy. A session-level line also names its space, by name and id, and the `reavr` panel shows both, because it lists every space's pull requests and the space says which file changed. A user-level line names no space. One with no matching record in its log says so too. So an allow entry added before a commit or a push is news at that hook, even if it's removed afterwards. The `reavr` panel shows each such line until the engineer dismisses it, as the `heelr` panel shows news that waits, and `reavr-debug` lists it under `News`. A change made and undone between two checks, or one that also rewrites the copy, is the accepted risk: [Decisions made: What an agent can get past](#decisions-made).
  - **A value with no record counts,** as Heelr's does: the logs and the news are there for the engineer to see a change, and no reader ignores a value its log doesn't record. Reavr follows Heelr's decision of 2026-12-17 in [Settings levels](#settings-levels).
  - **What the guards don't do:** [Decisions made: What an agent can get past](#decisions-made). The token rule keeps Reavr from sending the token somewhere by mistake, or because a pull request's text asked.

  The settings:
  - `public_repos`: the public repositories the engineer names, by provider host and repository, such as `github.com/<owner>/<repo>`. A pull request of one adds nothing to the deny list: [Work data](#work-data)
  - `hosts`: a remote's host that Reavr doesn't know, such as an SSH alias, mapped onto one of a provider's built-in hosts. A mapping to any other host is refused, so `hosts` never adds a place a token goes. [Azure DevOps Server](#azure-devops-server) is open
  - `refresh.seconds`: the least time between two fetches of one pull request, 60 by default
  - `clean.days`: how long `reavr clean` keeps a pull request's folder after it merged or closed, 14 by default

- **`Reavr Debug`** opens the `reavr-debug` dialog, laid out as `heelr-debug` is, with the sections `Overview`, `News`, `Logs`, and `State`, and it opens on `Overview`:
  - **Overview:** what `reavr state --json` prints, as a card for each group. The groups are the settings, each pull request Reavr holds, the deny list's counts and dismissals, and what `reavr clean` would remove. A pull request's card shows its key, provider, state, pending comments, and the run it's linked to
  - **News:** `news.jsonl`, the newest first
  - **Logs:** `log.jsonl`, the newest first
  - **State:** the files of Reavr's state folder as they are, as `heelr-debug` shows a space's
- **`reavr state`** prints the overview, and `--json` gives it to the dialog with `schema` 1, as `heelr state` does. It writes nothing.
- **`reavr clean`** lists the folders of pull requests that merged or closed more than `clean.days` ago, and `--yes` removes them. It keeps each key's final state, merged or closed and when, on its line in `index.jsonl`, and `reavr show` gives that for a cleaned key. It never removes the deny list, because an entry removed would let a copied name pass.
- **The dialog shows work data, and keeps it on the machine.** Its sections show names, titles, and comments, because the dialog reads Reavr's local state for the engineer. Nothing in it is published, and nothing copies it into a repository. A value copied out of it by hand is what the leak check catches.

#### Reavr's doctor

`reavr doctor` checks that Reavr's install is whole, as `heelr doctor` does for Heelr: [Doctor](#doctor). It follows the same rules. It reads and reports, and repairs nothing. A check passes, warns, or fails, and names the command that fixes it when it doesn't pass. Only a failure makes it exit with an error, and `--json` prints the checks for the `reavr` panel and the drover. In a terminal that carries `heelr.role`, it names no remote, as [Work data](#work-data) asks. Decided by the engineer on 2026-12-12.

| Check                                                                                                                                                                                 | What it catches                                                                                                                              | The fix it names                         | Built in                  |
| ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------- | ------------------------- |
| `az` is installed and signed in, when `index.jsonl` or `repos.jsonl` names Azure DevOps                                                                                               | A fetch or a `reavr publish` that fails on a lapsed sign-in                                                                                  | `az login`                               | [Step 3](#phase-3s-steps) |
| `gh` is installed and signed in, when `index.jsonl` or `repos.jsonl` names GitHub                                                                                                     | The same, for GitHub                                                                                                                         | `gh auth login`                          | [Step 7](#phase-3s-steps) |
| Each level's `settings.json` parses, each value is valid, and each matches its latest record, `public_repos` and `hosts` among them                                                   | A `hosts` mapping onto a host that isn't a provider's, a `public_repos` entry with no host, and a value a worker wrote, which the news names | `reavr settings set`, at the level named | [Step 2](#phase-3s-steps) |
| In a clone whose `heelr.json` says `"public": true`, `core.hooksPath` is the absolute path of a folder under `heelr-hooks/` in the common git folder, and that folder holds the hooks | A clone where no hook runs the leak check or `reavr seen`, or where git runs the hooks of the branch that's checked out                      | `just install-hooks`                     | [Step 2](#phase-3s-steps) |
| Each app home has the `reavr` pane and panel mods and the `reavr-settings` and `reavr-debug` mods, at the CLI's schema                                                                | A panel that shows an error in place of the pull requests                                                                                    | `just install-mods <app home>`           | [Step 5](#phase-3s-steps) |
| Each entry in `repos.jsonl` resolves through its provider to the id it holds                                                                                                          | An id that changed, such as for a repository deleted and created again, and a remote that no longer resolves                                 | `reavr repo-id --refresh <url>`          | [Step 6](#phase-3s-steps) |

- **The frame comes in step 2, and each check with the step that builds what it checks.** Step 2 builds the binary, the settings, and `reavr seen`, so it builds `reavr doctor` with the settings and hooks checks. `az` has nothing to sign in to before step 3 reads Azure DevOps, the mods arrive in step 5, `repos.jsonl` in step 6, and `gh` in step 7. A check written before its part would test nothing.
- **A provider's checks wait on its sign-in.** When `az` or `gh` isn't signed in, each of that provider's `repos.jsonl` entries warns that it wasn't checked, so a lapsed sign-in never reads as a remote that's gone.
- **`reavr doctor` never shows a remote's URL in a terminal that carries `heelr.role`.** A `repos.jsonl` line names its remote's URL, which is work data. In the engineer's own terminal and the `reavr` panel, the check names each entry that doesn't pass by its URL, with its fix. In a terminal that carries `heelr.role`, such as the drover's, it gives only the count of entries that don't pass, and its fix is to run `reavr doctor` in the engineer's own terminal. An agent can still read `repos.jsonl` itself until the templates deny reads of Reavr's state folder, which waits on [Rules an agent can't override](#rules-an-agent-cant-override): [Decisions made: What an agent can get past](#decisions-made).

#### A space's own pull request

Settled on 2026-12-10, from the three questions [Decisions wanted](#decisions-wanted) held:

- **A reviewer's comment reaches the worker only when the engineer routes it.** A pull request's reviewers are people. Their comment can be a question for the engineer, a request the engineer disagrees with, or a change to work the engineer approved. A worker that acted on each as it arrived would change code without the engineer, which Principle 3 rules out. A new comment makes the run's news `pr-comments` instead, and the run waits in the inbox.
- **Routing is a submission.** The `reavr` pane's `Send to worker` on one or more threads first runs `heelr review start` in the worktree. That opens a round only when the worktree changed since the latest one, and starts no reviewer without `--read`. It adds each thread with `heelr review comment --pr-thread <key>/<thread>`, then runs `heelr review submit --verdict comment`. The worker reads it with `heelr review read --submission` and answers with `heelr review reply`, as it does today. Reavr reads the answer from `heelr review diff --json` and offers it as a pending reply on the thread. Nothing reaches the pull request until the engineer publishes.
- **A worker that has ended is started again, as [Delivery](#delivery) does for a round.** A stopped worker resumes its session and gets the submission once it's idle. A run that `heelr run done` ended gets nothing: the submission is written, and the inbox says the run is done. The engineer can then ask the drover for a new run on the same worktree, with the old brief and the submission.
- **Two panes, each with its own threads.** `heelr-review` keeps the local review, and the `reavr` pane the pull request. A local thread is between the engineer and an agent and is never published, and a pull request's thread is the team's. One surface would put a local thread one click from the provider. The panes share the diff's look and the thread model, so they read alike. The `reavr` pane shows the run's local review as one line, with its rounds, its last verdict, and its open threads, and a click opens `heelr-review`.

#### The hand-over

A run's work moves from Heelr's review to Reavr when its pull request opens. Decided on 2026-12-10.

- **Who starts it:** whatever opens the pull request. `heelr pr open`, in Phase 4, hands over as it creates one. Until then, and for a pull request the engineer opened in the provider, `reavr open <url>` runs `heelr pr find --head-repo <repo> --branch <branch> --json`. It names the space and the run whose recorded worktree matches the pull request's head on its repository and its branch both. Matching on both is the engineer's decision of 2026-12-11.
  - **The head's repository:** Azure DevOps and GitHub each report the repository a pull request's head is in, and whether it's a fork. Reavr passes it as the provider's repository id.
  - **A worktree's repository:** for each recorded worktree, Heelr takes the remote its run's branch is pushed to, in the order `git push` reads it: `branch.<name>.pushRemote`, then `remote.pushDefault`, then the upstream's `branch.<name>.remote`. A fork the engineer pushes to through `pushRemote` is then the remote that matches its pull request. Heelr reads that remote's `pushurl` where it has one, and its `url` otherwise. Heelr has no provider code, so it asks `reavr repo-id <url> --json` for that remote's repository id, and Reavr resolves it through the provider. Heelr removes any user name and password from the URL before it passes it, so a token in a remote such as `https://user:<token>@dev.azure.com/...` reaches no command line, cache, or `unresolved` reason. Reavr removes them too, for a caller that didn't. Reavr caches each id by that cleaned URL in `repos.jsonl`, so one `reavr open` makes one provider call for each distinct remote, however many worktrees share it. A failure isn't cached, so a remote resolves once the engineer signs in again. A cached id the provider later changes, such as for a repository deleted and created again, stays until `reavr repo-id --refresh <url>` resolves the remote again and replaces its entry, or removes the entry when the remote no longer resolves. [Reavr's doctor](#reavrs-doctor) finds such an entry and names that command. Comparing ids, and not URL text, makes an SSH and an HTTPS form agree, and Azure DevOps' several URL forms too.
  - **A remote Reavr can't resolve:** `heelr pr find` never fails as a whole on one.
    - **Another provider's host:** a remote on a host that Reavr knows belongs to another provider can't be the head, such as `github.com` for an Azure DevOps pull request. The worktree is left out, and its JSON says why.
    - **Any other failure:** the remote is listed in `unresolved` with the reason, such as a lapsed sign-in, a host that doesn't answer, or a host Reavr doesn't know, such as an SSH alias from `~/.ssh/config`. A worktree there whose branch has the head's name is a candidate.
    - **A host Reavr doesn't know:** `hosts` in [Reavr's settings](#reavrs-settings-and-debug) maps it onto a provider's built-in host, so it resolves from then on. A server on premises isn't a provider's host, so its remotes stay unresolved: [Azure DevOps Server](#azure-devops-server).
    - **With a candidate:** Reavr links nothing without asking, even with one match elsewhere, and shows the reason. The engineer links with `--run`, or signs in and opens it again. So a failed lookup never makes a run's own pull request someone else's.
  - **What matches:** an outsider's fork matches no remote, so its pull request is someone else's. A run pushed to the engineer's own fork matches through that remote. A branch with no push remote never matches.
  - **The branch:** it matches by name and not by commit. A run's branch and the pull request's head part as soon as the worker commits again or the provider adds a commit, such as an applied suggestion. `heelr pr find` leaves out a worktree whose folder is gone, and its JSON says when the branch and the head differ, which the `reavr` pane shows.
  - **A run that's ended:** once Reavr is installed, the drover keeps a run whose work the engineer accepts for a pull request until the pull request merges, as [Decisions made: Ending a run](#decisions-made) says. As a fallback for a run the engineer ended anyway, `heelr pr find` returns a run that `heelr run done` ended while its recorded worktree still exists, marked `done`. It reads the run from `worktrees.jsonl`, and marks it `done` when its newest news is `done` or `heelr clean` has removed its news, which it does an hour after `done`. `heelr clean` keeps a run's brief while its recorded worktree's folder exists, as it keeps the worktree's review, so the brief is there to offer. Reavr links such a match as any other, so the pull request stays the space's own and its key sits on the worktree. The `reavr` pane says the run is done, and offers to ask the drover for a new run on the same worktree, with the old brief, as [A space's own pull request](#a-spaces-own-pull-request) says. Decided by the engineer on 2026-12-12, after a review found that a run ended on acceptance made its own pull request someone else's.
  - **The outcome:** with one match on the repository and the branch both, Reavr runs `heelr pr link <run> --key <key> --space <id>` without asking, and opens the pull request in that space. With several, Reavr links none and lists them. `reavr open <url> --run <space>/<run>` links the run the engineer names, with several matches or with none, such as a branch with no push remote. With none and no `--run`, the pull request is someone else's.
- **What moves:** only the key. Heelr keeps the rounds, the threads, the findings, the briefs, and the worker's address, and Reavr reads them through `heelr review diff --json` when it draws the run's line. A copy would drift from Heelr's, and would put threads that stay local into Reavr's state, one step from a provider.
- **The run afterwards:**
  - `heelr pr link` records the key on the run's worktree in `worktrees.jsonl`, and makes the run's news `pr-open`. The run leaves the inbox, because nothing in Heelr waits on the engineer, and `heelr status` shows it as `in PR`.
  - Reavr reports what changed with `heelr pr status <run> --comments <n>`, `--merged`, or `--closed`, which makes the run's news `pr-comments`, `pr-merged`, or `pr-closed`. A run with `pr-comments` waits in the inbox until the engineer routes or resolves the comments. The other two wait for the drover.
  - On `pr-merged` the drover runs `heelr run done --accepted`, because the engineer's merge accepts the work. On `pr-closed` it asks the engineer first, as it does for dropped work, and runs it with `--accepted` or `--dropped` as the engineer says.
  - The local review stays as it was, and its rounds keep counting.
  - **A round for the pull request keeps the review's base.** `heelr review start` refuses `--base` once a review has a round, so Reavr starts a round in a run's worktree with `--read` alone. When that base isn't the pull request's merge base, such as after the worker rebased on the target, the `reavr` pane says so on the run's line. Reavr then makes a pending comment only of a finding on a line the pull request's diff shows, because a provider anchors a comment only there.
- **No new label or state file in Heelr.** A run's pull request is found through `worktrees.jsonl`.

#### Providers

The provider is chosen from the remote URL, and sits behind one interface that Reavr owns:

| Operation                 | Azure DevOps                                   | GitHub                            |
| ------------------------- | ---------------------------------------------- | --------------------------------- |
| Auth                      | Token from `az account get-access-token`       | `gh` CLI                          |
| PR, base and head         | REST 7.1, iterations                           | `gh pr view`, `gh api`            |
| Threads: list, add, reply | PR threads                                     | Review comments                   |
| Thread state              | Active, resolved, won't fix, closed            | Resolved or not, `gh api graphql` |
| Verdict                   | Vote (approve, with suggestions, wait, reject) | Approve, request changes, comment |
| Gates                     | Branch policies, required reviewers            | Checks, required reviews          |
| Suggestions               | Suggestion blocks, which the author applies    | Native suggestion blocks          |

- **Through REST and `gh`, never an MCP server.** Reavr reaches Azure DevOps through REST 7.1 with a token from `az`, and GitHub through `gh`. Decided by the engineer on 2026-12-12, because:
  - An MCP server in an agent's harness would get past the guards in [Work data](#work-data): the refusal in a public repository, and the token going only to the provider's built-in hosts.
  - An MCP tool posts a comment when it's called, and the plan keeps each comment pending until the engineer publishes.
  - Reavr owns a pull request's state as the one path to it. A second path would change a pull request where Reavr doesn't see it.
  - The `fake` provider's contract suite tests one Rust interface, and an MCP server is outside it.
- **A GitHub thread's state is GraphQL alone.** GitHub's REST API can't read or change whether a review thread is resolved, so the GitHub provider uses `gh api graphql` for it.
- **`az` on Windows is `az.cmd`,** a batch file, which Rust's `Command` runs only through `cmd.exe`. That's close to the rule against calling a shell, and it's open: [A token from `az` on Windows](#a-token-from-az-on-windows).

Each provider declares its capabilities, and the mod hides what a provider can't do. Azure DevOps comes first, and no gallery mod supports Azure DevOps at all. GitLab and others are a new provider module, with no change to the engine or the mods. [How the providers compare](#how-the-providers-compare) has what the interface has to cover. A fake provider, `fake`, reads a folder of JSON files for the tests.

The same interface serves the outbound direction. `heelr pr open` assembles a pull request from the route, the run, and the checks, and once the engineer confirms, `reavr create` opens it through the provider. [Opening a pull request](#opening-a-pull-request) has the design, and [What a provider gives the route](#what-a-provider-gives-the-route) lists the operations it needs.

#### How the providers compare

On 2026-12-10 the engineer asked for the plan to say how a pull request's workflow and its page relate and differ between Azure DevOps and GitHub, with GitLab in view. One provider interface has to serve all three. Read on 2026-12-10 from each vendor's own documentation: [Azure DevOps: Review pull requests](https://learn.microsoft.com/en-us/azure/devops/repos/git/review-pull-requests?view=azure-devops), [Complete pull requests](https://learn.microsoft.com/en-us/azure/devops/repos/git/complete-pull-requests?view=azure-devops), the [threads](https://learn.microsoft.com/en-us/rest/api/azure/devops/git/pull-request-threads/create?view=azure-devops-rest-7.1), [reviewers](https://learn.microsoft.com/en-us/rest/api/azure/devops/git/pull-request-reviewers/create-pull-request-reviewer?view=azure-devops-rest-7.1), [iterations](https://learn.microsoft.com/en-us/rest/api/azure/devops/git/pull-request-iterations?view=azure-devops-rest-7.1), and [labels](https://learn.microsoft.com/en-us/rest/api/azure/devops/git/pull-request-labels?view=azure-devops-rest-7.1) REST references, [GitHub: Reviewing proposed changes](https://docs.github.com/en/pull-requests/collaborating-with-pull-requests/reviewing-changes-in-pull-requests/reviewing-proposed-changes-in-a-pull-request), [About merge methods](https://docs.github.com/en/repositories/configuring-branches-and-merges-in-your-repository/configuring-pull-request-merges/about-merge-methods-on-github), [Managing labels](https://docs.github.com/en/issues/using-labels-and-milestones-to-track-work/managing-labels), [GitLab: Merge request reviews](https://docs.gitlab.com/ee/user/project/merge_requests/reviews/), [Merge methods](https://docs.gitlab.com/user/project/merge_requests/methods/), [Labels](https://docs.gitlab.com/user/project/labels/), and [Discussions API](https://docs.gitlab.com/api/discussions/).

| Concern                     | Azure DevOps                                                                                                                         | GitHub                                                                                                                               | GitLab                                                                                                                                     |
| --------------------------- | ------------------------------------------------------------------------------------------------------------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------ |
| A review as one batch       | None: each comment posts when it's made                                                                                              | A pending review, seen only by its author, submitted as one                                                                          | `Start a review` keeps comments as draft notes, and submitting publishes them as one                                                       |
| The verdict                 | A vote: 10 approve, 5 approve with suggestions, 0 none, -5 waiting for author, -10 reject. It stands until the reviewer changes it   | The review's state: approve, request changes, or comment                                                                             | Approve. Request changes from 17.2, and from 19.6 only for someone who may approve                                                         |
| A thread's state            | Active, pending, resolved, won't fix, and closed in the page. The API adds by design                                                 | Resolved or not, and outdated when its lines change                                                                                  | Resolved or not. A project can block the merge until every thread is resolved                                                              |
| Where a comment is anchored | An iteration for each push, and a thread's context names the iterations it compares, with a tracking id that follows it across them  | A commit and a line, marked outdated after a push changes the line                                                                   | A diff version, and a position of three commits: base, start, and head                                                                     |
| Suggestions                 | A suggestion block. The author applies it, which stages it, then commits                                                             | A suggestion block. Anyone who can write applies it, as one commit with the suggesters as co-authors                                 | A suggestion block, applied as a commit, and several can go in one                                                                         |
| Labels                      | Tags in the page and labels in the API, from the same pool as work items' tags. The branch policies' documentation doesn't name them | Labels of the repository, on issues and pull requests too. A workflow can run on `labeled` and `unlabeled`                           | Labels on issues, merge requests, and epics. A scoped label, `key::value`, replaces another with the same key                              |
| Links written in text       | `#<id>` links a work item and `!<id>` a pull request. Linked work items can be completed by the merge                                | A closing keyword, such as `Closes #12`, closes the issue when the merge reaches the default branch                                  | A closing pattern, such as `Closes #12`, closes the issue when the change reaches the default branch                                       |
| Merge types                 | Merge with no fast-forward, squash, rebase and fast-forward, and semi-linear. A branch policy limits them                            | Merge commit, squash, and rebase, each allowed in the repository's settings. A squash's message can be the title and the description | Merge commit, merge commit with semi-linear history, and fast-forward. Squash is a setting of its own: never, allow, encourage, or require |
| Merging when the gates pass | Auto-complete                                                                                                                        | Auto-merge, and a merge queue                                                                                                        | Not read                                                                                                                                   |
| Gates                       | Branch policies: required reviewers, builds, and linked work items                                                                   | Branch protection or rulesets: approvals, code owners, and status checks                                                             | Approval rules, which need a paid tier, and resolved threads                                                                               |
| Drafts                      | A draft gets no votes and starts no build by itself. Making a pull request a draft removes its votes                                 | A draft can't be merged                                                                                                              | Not read                                                                                                                                   |

What it means for Reavr's design:

- **Reavr batches for every provider.** Its pending comments are local, so the engineer always reviews as a batch. `reavr publish` sends them as one review to GitHub and to GitLab's draft notes, so the team gets one notice with the verdict. Azure DevOps has no batch, so it sends each thread, then the vote.
- **A verdict maps to each provider.** `approve` is 10 on Azure DevOps, `request-changes` is -5, waiting for the author, and `comment` leaves the vote as it is. Reject, -10, and approve with suggestions, 5, are Azure DevOps verdicts the pane offers only there. GitLab's request changes depends on its version and the engineer's permission, so the provider asks the server.
- **A thread's state is open or resolved, and a provider adds its own.** The interface carries both, and declares Azure DevOps' won't fix, by design, pending, and closed as extra states. A worker's `--wontfix` becomes won't fix on Azure DevOps and a reply on the others, pending until the engineer publishes.
- **The provider anchors, and Reavr doesn't work out outdated itself.** Each thread keeps the provider's own position: the iterations and tracking id, the commit, or the three commits. Reavr shows it on Heelr's round frozen at the head the provider names, and takes outdated from the provider.
- **Suggestions are native on all three.** The pane offers `Suggest` wherever a provider declares it. The table above, under Providers, had Azure DevOps without them until 2026-12-10.
- **Labels are plain text, and setting one is publishing.** A label can start a GitHub workflow or replace a GitLab scoped label, so a label the engineer sets waits with the pending comments. Reavr shows a scoped label's key and value apart, and reads nothing into a label.
- **Text that links is escaped.** In an agent's finding, `#12` would link Azure DevOps work item 12, or close GitHub issue 12 after a closing keyword. Reavr escapes `#<n>` and `!<n>` in text an agent wrote before it's pending, as it removes a mention, and the engineer sees the escaped text.
- **Reavr doesn't merge.** "Not doing" rules out auto-merge, and Principle 3 leaves merging to the engineer. The pane shows the merge types the target allows and the gates, so the engineer knows what completing does. A squash can take the description as the commit's body, so the drover writes the description to the repository's rules for one.
- **Work items and closing keywords are the provider's.** `reavr create` links the Azure DevOps work items that `heelr pr open --work-item` names, through the API. The drover writes a closing keyword or a trailer only where the repository asks for one. That's Phase 4.
- **The capabilities a provider declares:** `batch_review`, `verdicts`, `thread_states`, `suggestions`, `labels`, `scoped_labels`, `merge_types`, `drafts`, and `work_items`. A GitLab provider declares them from its server's version, and the pane and the engine need no change for it.

#### Work data

Work data is anything from a provider, or from a repository the engineer reviews with Reavr, that isn't this repository's own. It includes an organisation, project, or repository name, a URL, a person's user name, display name, or email, a pull request's number, and any title, description, comment, or diff text. The engineer uses Reavr on an employer's Azure DevOps organisation, and this repository is public. So work data never reaches a committed file, a test fixture, output a test snapshots, a log a test keeps, a commit message, an issue, a pull request, or a comment here. Decided on 2026-12-10, as a hard constraint. Four layers keep it out, and each catches what the one before it misses.

1. **It lives outside every worktree.** Reavr's state folder holds what Reavr fetched and names it by key, as [Reavr's state](#reavrs-state) says, so a path, a log line, and Reavr's JSON name a pull request by its key. Only the fields a mod draws, such as a title, carry text. The `reavr` mods keep keys alone in the app's storage. A space's state already holds work data when its work is the employer's, such as briefs, worktree paths, and threads, and that's in the state folder, never here.
2. **Tests use invented data.**
   - **The `fake` provider** reads a pull request, its iterations, threads, votes, and gates from JSON files under `crates/reavr/tests/fixtures/<case>/`. The tests and the `reavr` mod's logic tests use it, and no test reaches a real provider.
   - **Names come from `leaks.allow.txt`:** the organisations `contoso` and `fabrikam`, the host `example.com`, and people such as `Ada Example <ada@example.com>`. A test's text is written for the test.
   - **The Azure DevOps provider's tests** read responses written by hand from the REST reference, with the same names. The provider contract suite runs on the fake and on those responses.
   - **Nothing is recorded from a real organisation.** A recorder that removes names can't prove it removed them from a comment or a diff, which is free text. [Recording from a provider](#recording-from-a-provider) asks whether an organisation made for fixtures is an exception.
3. **A check fails when work data is found.** It's below, under The leak check.
4. **Agents are told, and Reavr refuses.**
   - **`"public": true` in `heelr.json`** marks a repository public, and this one sets it. It works in one direction only: it makes Reavr more cautious, never less, so a copy of it in another repository costs nothing. Reavr refuses every command that reads or fetches another repository's pull request, `reavr show` among them, in two places. One is a terminal that carries `heelr.role` whose space works in a public repository, and the other is any folder inside a worktree of one. It asks `heelr` for the terminal's space, as `reavr publish` reads `heelr.role`. Reavr can still review this repository's own pull requests. It guards against a mistake, and Layers 2 and 3 still stand when it's got past: [Decisions made: What an agent can get past](#decisions-made).
   - **`AGENTS.md` gains a section, `Work data`,** which the worker reads before it changes anything. It says what work data is, and to take names from `leaks.allow.txt`. It says to run Reavr here only with the `fake` provider and `REAVR_STATE` in a temporary folder, and to leave `just install-hooks` to the engineer, since one installed copy serves every worktree. It says never to paste output from a space whose work isn't this repository's into a file, an issue, a pull request, or a comment.
   - **`REVIEW.md` gains an Important item:** work data in a file, a fixture, a message, or a description, and any change to `leaks.allow.txt` or the check's script that lets more through.
   - **The `security` reviewer gains a line** that applies to any repository: data copied from another system into a committed file, a fixture, or a message, such as a recorded response that holds real names.
   - **Reavr's state and config folders are in no worktree,** and the templates deny writes to both, as the Prevention item under [Work data: A false match is dismissed locally](#work-data) says. A deny rule for reading it waits on [Rules an agent can't override](#rules-an-agent-cant-override), because the templates are the same in every repository and an agent reads a pull request through `reavr`.
   - **Every Reavr setting is the engineer's.** The guarded ones, `public_repos` and `hosts`, take the user level alone, and the others the user and session levels. Reavr's token goes only to the provider's own hosts, built into the code, and no setting adds one. This stops a mistake and a pull request's say-so, and not an agent: [Reavr's settings and debug](#reavrs-settings-and-debug) and [Decisions made: What an agent can get past](#decisions-made). Decided by the engineer on 2026-12-11.

The leak check:

- **`just leaks`** reads every tracked file, and the message of each commit on the branch since `main`, and fails on a match. `just check` runs it, so `just verify` and CI do too. `scripts/leaks.mjs` does the matching, with tests that `node --test` runs, as it runs a mod's logic.
- **Patterns the repository can hold,** which need no list of real names:
  - `dev.azure.com/<name>`, `ssh.dev.azure.com:v3/<name>`, `<name>.visualstudio.com`, and the SSH forms on `vs-ssh.visualstudio.com` that [docs/leaks.md](docs/leaks.md#what-it-matches) lists, where the name isn't in `leaks.allow.txt`
  - `/_git/`, `/pullrequest/<number>`, and `/_workitems/edit/<number>` on a host that isn't in the allow list. On `dev.azure.com` and `*.visualstudio.com`, the organisation decides, so an invented one passes. Built so on 2026-12-13
  - an email address on a domain that isn't in the allow list
  - a branch name of the form `users/<name>/`
- **`leaks.allow.txt`** at the root holds the invented names and the domains this repository uses, one a line, sorted as `cspell.words.txt` is. A real name added there is itself a leak, which is why `REVIEW.md` makes a change to it Important.
- **The deny list,** which the repository can't hold:
  - Reavr writes `deny/words.txt` as it opens a pull request. It holds the organisation, the project, and the repository, each person's user name and display name, and the domain of each email. It holds the pull request's number only next to its organisation's or repository's name, such as `<repository>#<n>`, `<repository>!<n>`, and `<repository>/pullrequest/<n>`. A bare `#<n>`, `!<n>`, or `PR <n>` stays out of the list, because this repository writes `#<n>` for its own issues and pull requests, and a work pull request's small number would match them. A line that copies the number with the rest of its text still matches through `deny/lines.txt`. Decided by the engineer on 2026-12-12. The engineer adds words by hand, such as the employer's name. It writes nothing for a pull request only when its repository is in `public_repos` in [Reavr's settings](#reavrs-settings-and-debug), by provider host and repository, and the provider reports it public. So this repository's own pull requests add nothing once the engineer names it. A repository can't vouch for itself, so `heelr.json` plays no part here: a copied `"public": true` in a work repository would turn the list off for it. A mirror in the employer's organisation has another host and organisation, so it's never on the list, and any other pull request adds its entries, even one the provider reports as public. Decided by the engineer on 2026-12-11.
  - Reavr writes `deny/lines.txt` too: a SHA-256 of each line of 40 or more characters, trimmed and in lower case, from each title, description, comment, and added diff line it fetched. A staged line with the same hash was copied from a pull request. The hash keeps the file small, and isn't for secrecy, because the file never leaves the machine.
  - **A false match is dismissed locally.** `deny/allow.txt` holds words and line hashes that Reavr leaves out of the other two lists, and Reavr never writes over it. `just leaks` names the list and line that matched. `reavr deny dismiss <list>:<line>` copies that entry into `deny/allow.txt`, such as a licence's text or a pinned action's line that a work pull request shares with this repository. The dismissal stays on the machine, so nothing it names reaches the repository. Dismissing is the engineer's, and nothing makes a worker's dismissal impossible: [Decisions made: What an agent can get past](#decisions-made). Two layers make it hard and visible, decided by the engineer on 2026-12-11:
    - **Prevention:** `reavr deny dismiss` refuses a terminal that carries `heelr.role`, as `reavr publish` does. Heelr's worker and reviewer templates also deny writes to Reavr's state folder and its config folder, which holds its settings. They do it through the agent harness's own permission rules and sandbox, a setting each template carries. Claude Code denies the folder to its edit tools with a permission rule, and its sandbox limits what a shell command writes. Codex's sandbox lets a command write only the workspace and the folders it names. Where the harness enforces the rule for shell commands too, that's a real barrier. Which commands each harness's sandbox covers is to be confirmed against its documentation when step 1 adds the setting, and a harness Heelr can't confirm gets the refusal alone. Step 1 confirmed Claude Code's on 2026-12-13, and the templates carry its `Edit` deny rules alone: [docs/leaks.md: Agents](docs/leaks.md#agents). A rule stops the edit tools, a shell redirect, and the file commands Claude Code recognises, and not a program that writes the file itself. The sandbox would stop every shell command, but it limits writes to the worktree, and a worker's `heelr` and `git` write outside it, so turning it on waits on [Rules an agent can't override](#rules-an-agent-cant-override). Codex has no template yet.
    - **Detection:** `reavr deny dismiss` appends an `add` record to `deny/dismissed.jsonl` beside `deny/allow.txt`, with the entry and the time. `reavr deny withdraw <entry>`, and the same action in the `reavr-debug` dialog's `State` section, removes the entry from `allow.txt` and appends a `remove` record. It refuses a terminal that carries `heelr.role`, as `reavr deny dismiss` does. The hooks and `just leaks` read the latest record for each entry, and fail on an entry in `allow.txt` whose latest record isn't an `add`, and say it's the engineer's to confirm. Settings are checked the same way: [Reavr's settings and debug](#reavrs-settings-and-debug).
    - **Withdraw with the command, not by hand.** A line deleted from `allow.txt` by hand leaves its `add` as the latest record, so the same entry appended again later passes the check. The detection can't tell that from the engineer's own dismissal, and it's a gap the plan doesn't close: the command is the only withdrawal that counts.
    - **What this makes of a bypass:** a change to `allow.txt` is news at the next check, the hooks among them, recorded or not, as [Reavr's settings and debug](#reavrs-settings-and-debug) says. What a check can't see is in [Decisions made: What an agent can get past](#decisions-made).
    - **What stands either way:** the CI pattern check, which reads no local file. A hook's message on a match tells a worker to end its turn, as its template already says for a decision that isn't its own.
  - `HEELR_DENY_LIST` names another file of words, for a machine without Reavr, such as the Windows checkout when Reavr runs in WSL.
  - `just leaks` names the lists it read. With none, it says so and runs the patterns alone, so a machine with no list never passes without saying so.
  - A match prints the file, the line number, and which line of which list matched, and never the word or the line, so a CI log doesn't repeat it.
- **Where it runs:**

  | Where                                                                                                   | When                                                         | What it reads                                                                           | What it catches                                                                 |
  | ------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------ | --------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------- |
  | `.githooks/pre-commit`                                                                                  | Each commit                                                  | The lines the commit adds                                                               | The patterns and the local lists, before anything is committed                  |
  | `.githooks/commit-msg`                                                                                  | Each commit                                                  | The message                                                                             | The same, in the message                                                        |
  | `.githooks/pre-push`                                                                                    | Each push                                                    | Each file the pushed commits change, their messages, and the name each ref is pushed to | A commit made with `--no-verify`, or on a machine without the hooks             |
  | `just check`, so `just verify`                                                                          | Before a pull request                                        | Every tracked file, and the branch's messages                                           | A name added to a list after the commit that holds it                           |
  | The `check` job in `.github/workflows/checks.yml`                                                       | Each pull request                                            | Every tracked file, and the branch's messages                                           | The patterns alone. It never reads the deny list                                |
  | The `pr-text` job in `.github/workflows/pr-text.yml`                                                    | Each pull request, and each edit of its title or description | The pull request's title and description, with `just leaks-event`                       | The patterns alone, without cancelling or repeating the other checks on an edit |
  | `.github/workflows/leaks-deny.yml`, if [CI's copy of the deny list](#cis-copy-of-the-deny-list) adds it | Each pull request from a branch here                         | What `check` and `pr-text` read, with `main`'s copy of the script                       | The deny list in the secret, which a pull request's own code never reaches      |

- **`just install-hooks`** copies the hooks and `scripts/leaks.mjs` to a new folder under `heelr-hooks/` in the clone's common git folder, and then sets `core.hooksPath` to that folder's absolute path, once for every worktree. An install that fails or is stopped leaves the old hooks on. The hooks run the copied script with `node`, and find each program only in the absolute folders on `PATH`. So a branch you check out, commit on, or push runs no hook, recipe, or script of its own. `just install` runs it only in a clone that has no copy. Until 2026-12-15 the setting was the relative path `.githooks`, and a branch's own hooks ran: [docs/leaks.md: The installed hooks](docs/leaks.md#the-installed-hooks).
- **The pull request's title and description** come from the event file at `GITHUB_EVENT_PATH`. They're never in a step's `env` or pasted into its script, because GitHub prints both in the public log: [#126](https://github.com/si618/heelr/issues/126).
- **The text has a workflow of its own.** Until 2026-12-16, `checks.yml` ran on `edited`, in one concurrency group per ref that cancels a pull request's run in progress. Each edit of the title or description cancelled the Rust lint and the tests and ran them again, and a run cancelled before its matrix expanded reported a failed `test` on the head commit. `pr-text.yml` runs on the same events and on `edited`, in a group of its own. An edit can't run `checks.yml` with its other jobs skipped instead, because a skipped job satisfies a required check, and a skipped `check` would replace a failed one. The main ruleset requires `pr-text`, so a leak in the text blocks the merge, as it did in `check`.
- **Not on a push to `main`:** the `check` job skips a push, and the leak check with it. CI reads no deny list, so it would repeat the patterns the merged pull request passed. Decided when step 1 was built, on 2026-12-13.
- **Not checked:** a comment posted on an issue or a pull request, which no hook sees. The `AGENTS.md` section covers it.

The report and the mods:

- **A published report can carry work data.** Its pull request part shows the link, the gates, and the votes, from `reavr show <key> --json`, and never a title, a description, a comment, or diff text, as it shows no code today. An artifact starts private, and sharing it is the engineer's choice.
- **It never comes back into this repository.** `heelr report file` refuses a path inside a worktree of a repository whose `heelr.json` says `"public": true`, and `just leaks` catches a page copied here by its link's shape.
- **A mod reads `reavr … --json` in memory.** `mods/types/reavr.d.ts` holds the types, with no data, and each mod's logic tests use the fake's names.

#### Phase 3's steps

Each step is a pull request, and the leak check comes before any code that talks to a provider.

| Step | Delivers                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                              | Done when                                                                                                                                                                                                                                                                                                                                                                                                                                                                                              |
| ---- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| 1    | `just leaks`, `just leaks-text`, `just install-hooks`, `scripts/leaks.mjs`, `leaks.allow.txt`, `.githooks/`, the CI step, `"public": true` in this repository's `heelr.json`, the changes to `AGENTS.md`, `REVIEW.md`, and the `security` reviewer, and the templates' setting that denies writes to Reavr's state and config folders                                                                                                                                                                                                                                                                                                                                                                                                                 | A word from a local deny list fails a commit, its message, and `just verify`, and an invented `dev.azure.com` organisation outside the allow list fails CI                                                                                                                                                                                                                                                                                                                                             |
| 2    | The `reavr` binary, its state folder and keys, its settings with one resolving function and `--space`, following [Settings levels](#settings-levels), which is built first, `public_repos` and `hosts` at the user level alone, `settings-changes.jsonl` for both levels, the refusal of every setting in a `heelr.role` terminal, the token sent only to the provider's built-in hosts, the last-seen copies in `seen/` and `reavr seen`, which the hooks run, `reavr doctor` with its settings and hooks checks, `deny/dismissed.jsonl` with `reavr deny dismiss`, `reavr deny withdraw`, and `reavr deny export`, the checks of both logs, the provider interface, the `fake` provider, the contract suite, and the refusal in a public repository | `reavr open` on a fake pull request lists its threads, and refuses a real one in this repository. An allow entry added before a commit is news at its pre-commit hook. `reavr doctor` fails on a `hosts` mapping onto a host that isn't a provider's, and names `just install-hooks` in a clone without the hooks                                                                                                                                                                                      |
| 3    | The Azure DevOps provider's reading: sign-in, the pull request, iterations, threads, votes, and gates, the deny list Reavr writes, and `reavr doctor`'s `az` check                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                    | A real pull request is read, and `deny/words.txt` then names its organisation. `reavr doctor` fails with `az login` as the fix once `az` is signed out                                                                                                                                                                                                                                                                                                                                                 |
| 4    | Pending comments, replies, the vote, and `reavr publish`                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                              | A pending comment and a vote reach a real pull request, and nothing else does                                                                                                                                                                                                                                                                                                                                                                                                                          |
| 5    | The `reavr` pane and panel mods, the panel's foot, the `reavr-settings` and `reavr-debug` dialog mods, `reavr state`, `reavr clean`, `reavr open` for someone else's pull request, `heelr up --watcher-only`, and agent findings as pending comments, `reavr demo` with `reavr demo end` on the `fake` provider, and `reavr doctor`'s mods check                                                                                                                                                                                                                                                                                                                                                                                                      | The Phase 3 "done when", with a finding the verifier confirmed among the comments. `reavr doctor` names an app home that lacks one of Reavr's mods                                                                                                                                                                                                                                                                                                                                                     |
| 6    | The hand-over: `heelr pr find --head-repo`, `reavr repo-id` with `--refresh`, `reavr doctor`'s `repos.jsonl` check, `heelr pr link`, `heelr pr status`, the `pr-*` news, `--pr-thread`, routing, `in PR` in `heelr status`, `heelr clean` keeping a run's brief while its worktree exists, the drover template's change that keeps an accepted run until its pull request merges, and the hand-over as the last stage of `heelr demo --fake`                                                                                                                                                                                                                                                                                                          | A run the engineer accepts waits for its pull request, which then hands over, and the run goes `in PR`. A pull request opened after `heelr run done` ended its run hands over too, with a new run on its worktree offered. A routed comment reaches its worker, and the worker's reply waits as a pending reply on the thread. `reavr doctor` reports a `repos.jsonl` entry whose id the `fake` provider changed, with `reavr repo-id --refresh <url>` as the fix, and that command replaces the entry |
| 7    | The GitHub provider: sign-in through `gh`, the pull request, threads with their state through `gh api graphql`, reviews and checks, pending comments, replies, the review's vote through `reavr publish`, the deny list Reavr writes, the head's repository and whether it's a fork, `reavr repo-id` for a `github.com` remote in its SSH and HTTPS forms, `reavr doctor`'s `gh` check, and GitHub responses written by hand for the contract suite                                                                                                                                                                                                                                                                                                   | A real GitHub pull request is read, and a pending comment and a vote reach it, and nothing else does. A pull request of a repository in `public_repos` adds nothing to `deny/words.txt`. A run's pull request on GitHub hands over, from an SSH remote and from an HTTPS one. `reavr doctor` fails with `gh auth login` as the fix once `gh` is signed out                                                                                                                                             |

Step 1 is built: [docs/leaks.md](docs/leaks.md). `heelr pr open` and `reavr create` are Phase 4. The GitHub provider moved into Phase 3 as step 7 on 2026-12-12, decided by the engineer, so Reavr reviews a GitHub pull request as it does an Azure DevOps one. `assets/architecture.svg` draws Reavr since 2026-12-11: its mods, with its panel, settings, and debug, in place of the `heelr-pr` mod, and a box with its providers and its state, which runs `heelr` as `heelr` runs it. The `pr` chip stays, for `heelr pr find`, `link`, `status`, and later `open`. `assets/reviews.svg` adds a review that ends in a hand-over, with `pr-open`, once step 6 builds it. `docs/demo.md` says the demo leaves PR review out, and steps 5 and 6 change it to describe `reavr demo` and the hand-over stage. The diagram doesn't draw the demo, so the demo leaves it as it is.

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
  - approved: 7c1e0f3a9d42b85e61f0c3d7a2b94e8f05d6c1a3 at 2026-12-11T04:12:09Z
- [ACTIVE] `anchor-move`: Move an anchor when lines are added above it
  - run: anchor-move
  - done when: a thread on line 10 shows on line 12 after two lines are added above it
- `docs`: Document how anchors move
  - stage: Implement
```

- **The route's head:** a title, a paragraph on what the space is for, the base branch that branch health and `heelr pr open` measure against, and `next:`.
- **A step:** its marker, its id, and a one-line title. Under it, four lines that can each be left out: `run`, the run that works on it, `done when`, what has to be true for the engineer to approve it, `stage`, the playbook stage it belongs to, and `approved`, the git tree of the work the engineer accepted and the UTC time it was written, which `heelr route accept` or `heelr run done --accepted` writes.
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

While a step's run isn't done, its marker comes from the run's last news, which the watcher already records, with one exception: once the run is `approved`, or the engineer accepts it with `heelr route accept`, the step stays `[DONE]` until the next delivery or verdict. One function applies that rule, and every command that reads the route uses it.

| The run's last news                                                                       | Marker                                                                                      |
| ----------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------- |
| None yet, `working-again`, `turn-ended`, `reviewing`, `changes-requested`, or `work-sent` | `[ACTIVE]`, or `[DONE]` after `approved` for `working-again`, `turn-ended`, and `work-sent` |
| `ready`                                                                                   | `[READY]`                                                                                   |
| `needs-you`, `failed`, or `review-stopped`                                                | `[BLOCKED]`, or `[DONE]` after `approved` for `needs-you` and `failed`                      |
| `approved`                                                                                | `[DONE]`                                                                                    |
| `done`, from `heelr run done --accepted`                                                  | `[DONE]`                                                                                    |
| `done`, from `heelr run done --dropped`                                                   | None                                                                                        |
| `pr-open`, `pr-comments`, or `pr-closed`                                                  | The marker the run's last news before them gave                                             |
| `pr-merged`                                                                               | `[DONE]`                                                                                    |

- **A read keeps the file current.** A command that reads the route and finds a marker that differs from the file writes the file again, under the lock. So the file a person opens matches what `heelr route show` printed last. A read that finds `route.lock` taken treats a reservation with no terminal as a start in progress, skips the write, and prints what it worked out, so `heelr route show` and the panel never wait for a start, and the next read writes it.
- **`heelr run done` writes the last marker.** `heelr clean` removes a run's news an hour after it's done, so the marker of a done run can't come from the news. The news can't say whether the engineer kept the work either: a run with no review is never `approved`. So for a run on a step, `heelr run done` takes `--accepted` when the engineer accepted or merged the work, and `--dropped` when they dropped it, and refuses to guess without one. It writes `[DONE]` or no marker to the step before it records `done` news, and the step keeps it. With `--accepted` it also writes the tree of the run's last delivery as the step's `approved:` line, whatever that delivery's verdict was, because the engineer's acceptance covers the work as it was last delivered, and `heelr clean` later removes the `progress.jsonl` record that holds it. It refuses `--accepted` for a run with no delivery: the worker delivers first, or the drover ends the run with `--dropped` and marks the step with `heelr route done`.
- **An approval holds until the next delivery or verdict.** This is the one exception to the last news. After `approved`, `working-again`, `turn-ended`, `work-sent`, `needs-you`, and `failed` leave the step `[DONE]`. A worker takes turns on approved work to answer a question or report progress, and the watcher makes that news whether or not the work changed: [docs/drover.md: The drover](docs/drover.md#the-drover). A new delivery's `reviewing` or `ready`, or `changes-requested`, sets the marker from the table again.
- **`heelr pr open` opens only the work the engineer approved.** `heelr run deliver` records the git tree of the work it delivers. `heelr pr open` checks against the engineer's latest approval of the run: the step's `approved:` line or the delivery an approving verdict covers, whichever the engineer gave last. It orders the two by the time on the `approved:` line and the time of the run's `approved` news. A live run with no review, or whose last verdict isn't an approval, has neither until the engineer accepts it: the drover then runs `heelr route accept <id>`, which writes the tree of the run's last delivery as the step's `approved:` line, marks the step `[DONE]`, and leaves the run live, because once Reavr is installed a run accepted for a pull request stays live until the pull request merges: [Decisions made: Ending a run](#decisions-made). Run again after a later delivery, it replaces the line. It refuses a step whose run has no delivery, as `heelr run done --accepted` does. `heelr pr open` refuses a branch whose tip doesn't hold that tree, such as after a rebase, until the worker delivers again and the engineer approves it: [Opening a pull request](#opening-a-pull-request). A delivery outside a repository records no tree, and has no branch to open.
- **A pull request doesn't approve.** A pull request the engineer opened in the provider can hold work nobody approved, and a delivery after it opens can be unapproved. So `pr-open`, `pr-comments`, and `pr-closed` leave the marker the run's other news gave. The inbox follows [The hand-over](#the-hand-over): `pr-open` takes the run out, `pr-comments` puts it back for the engineer, and `pr-closed` waits for the drover. A run with no approval leaves the inbox too once it's linked, and its step's marker still says it waits on the engineer's approval, such as `[READY]`. A merge is the engineer's acceptance, as [The hand-over](#the-hand-over) says, so `pr-merged` makes the step `[DONE]`, and the drover then runs `heelr run done --accepted`.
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
| `heelr route accept <id>`                                                                      | Records the engineer's acceptance of a live run's last delivery as `approved:`, and marks it `[DONE]` |
| `heelr route note <text> [--step <id>]`                                                        | Appends a reason to the journal                                                                       |
| `heelr route journal [--step <id>] [--json]`                                                   | Prints the journal                                                                                    |

- **Who runs them:** `show` and `journal` run anywhere, and a read in any terminal can write the markers it works out, and `next`, back to the file, as [How a marker follows its run](#how-a-marker-follows-its-run) says. The commands that write run in the drover's terminal and in the engineer's own, and refuse a worker, a reviewer, and a verifier, as Principle 8 asks: [Who writes the route](#who-writes-the-route).
- **`--base` defaults** to the branch the repository's `origin/HEAD` names when `heelr route set` makes the route.
- **The JSON a mod reads:** `title`, `about`, `base`, `next`, `position` as [The route](#the-route) words it, and `steps`, each with `id`, `title`, `done_when`, `stage`, `marker` as `null`, `active`, `ready`, `blocked`, or `done`, `run`, and `approved`, with its `tree` and `at`. `health` is `null` without `--health`. The types go in `mods/types/heelr.d.ts`.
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
| Branch health   | git, and Reavr for a pull request's state, for each branch that carries a step: [Branch health](#branch-health)        |

- **The drover's task says to run it first,** and to tell the engineer the three in a few lines before anything else. [heelr#76](https://github.com/si618/heelr/issues/76) part 4 already gives a new drover the inbox, the open reviews, and the runs with no live terminal. The route adds the plan they belong to, and names nothing part 4 names.
- **What Phase 4 delivers of part 6:** a new drover reads the plan from the route: what the space is for, each step, what each step has to show, what's next, and which run works on each. So it needs no resume to know the plan. The briefs hold each run's detail.
- **What stays in a lost session:** what the engineer said that the drover wrote into no step, no brief, and no journal line. Part 5's resume is the only way to keep that, so the drover's template tells it to write a decision into the route or the journal as the engineer makes it.

### Branch health

Branch health is measured for the space's own branch and for each recorded worktree's branch that carries a step, against the route's `base`.

| Measure        | What computes it                                                                                                                                                                                                 |
| -------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Age            | The time of the branch's first commit that the base doesn't have, from `git rev-list --reverse <remote>/<base>..<branch>`. A branch with none says "no commits yet"                                              |
| Distance       | Commits ahead of and behind `<remote>/<base>`, from `git rev-list --left-right --count <remote>/<base>...<branch>`, with when the remote was last fetched                                                        |
| Unmerged steps | Each `[DONE]` step whose work isn't in `<remote>/<base>`: its pull request isn't merged, as Reavr last fetched it, or with no pull request recorded, its run's branch tip isn't an ancestor of `<remote>/<base>` |

- **It doesn't fetch.** It measures against the remote branch as last fetched and says how long ago that was: [Fetching for branch health](#fetching-for-branch-health).
- **Only `--health` asks Reavr, and nothing asks a provider.** It reads each pull request's state with `reavr show <key> --json`, as Reavr last fetched it, and says when that was, so branch health never waits on the network. A key whose folder `reavr clean` removed reads as its final state, merged or closed. The panel runs `heelr route show --json` without `--health`.
- **A pull request is recorded by its key on the run's worktree,** in `worktrees.jsonl`, which `heelr pr link` writes. A step whose worktree's record `heelr clean` has removed has no pull request recorded.
- **A step can be unknown.** With no pull request recorded and its run's branch deleted, there's no tip to test, so the step is listed as unknown, with the reason, and counted neither way. A step done with `heelr route done` has no run and no pull request, so it's listed as unknown too, as done by hand.
- **A squash merge isn't an ancestor,** so a step merged that way with no pull request recorded shows as unmerged, and the line says no pull request is recorded.

### Checks

Phase 4's checks are the two that come before a pull request: branch health when a session opens, and the repository's checks that `heelr pr open` runs and reports. Proposed on 2026-12-11, with the alternatives in [What Phase 4's checks are](#what-phase-4s-checks-are).

- **`heelr pr open` runs the checks in `heelr.json`** in the run's own worktree, as `heelr run deliver` does, so they use the tools the worker installed there: [docs/drover.md: The drover](docs/drover.md#the-drover). It refuses at the first that fails, and the preview says which.
- **The description lists the checks that passed,** by their commands, such as `just verify`. A reviewer who doesn't use Heelr reads them as the author's own note.
- **The provider's own checks, such as GitHub's, aren't Phase 4's.** Heelr reads no provider. Reavr reports a merge and a close through `heelr pr status` when its mod fetches the pull request, as [The hand-over](#the-hand-over) says, and news of a failed check would come the same way, later.

### Opening a pull request

`heelr pr open [<run>]` opens a pull request for the branch a run worked on, or for the space's own branch with no run. It shows the engineer what it would open, and opens it only with `--yes`.

- **The space's own branch, with no run:** its worktree is the space's folder, and the tree it checks against comes from the last `[DONE]` step in route order whose run worked there, which after `heelr clean` is a run with no record in `worktrees.jsonl`: the engineer's latest approval of that run, its `approved:` line or the delivery an approving verdict covers, as for a run's branch. It refuses a branch with commits after that delivery, and a branch with none, such as one whose steps were done by hand with `heelr route done`. The engineer opens that pull request with the provider's own tool, such as `gh`. When route order puts an older approval last, the tree is older than the branch's tip and `heelr pr open` refuses, so the engineer reorders the steps with `heelr route move`, or opens the pull request with `gh`.
- **Who runs it:** the drover and the engineer. It refuses a worker, a reviewer, and a verifier, with or without `--yes`, as Principle 8 asks, because it can push a branch and open a pull request.

**One rule guards the work.** Before it runs the checks, and again after them, `heelr pr open` refuses unless three things hold. The run's worktree has no uncommitted changes. Its branch's tip is the commit that holds the tree the engineer approved. The remote branch, if there is one, is that commit or an ancestor of it, so a remote branch with later commits, or one rebased elsewhere, is refused before the engineer confirms. A worker that commits while the checks run fails the second test. The push sends the commit the second test verified, so a commit the worker makes after it isn't pushed.

1. **The preview.** Without `--yes`, it prints the title, the base and the head, the description, the checks it ran, and whether the branch is pushed, and opens nothing. It asks `reavr find` for a pull request on the branch, so a branch that already has an open one is refused here. The drover shows it to the engineer as a selector, recommendation first.
2. **The engineer confirms.** The drover runs it again with `--yes` only when the engineer chooses to open it: [Who confirms a pull request](#who-confirms-a-pull-request).
3. **The branch is pushed.** A branch whose tip the remote branch doesn't hold is refused unless `--push` is given, and the preview names the commits. `--push` runs `git push <remote> <sha>:refs/heads/<branch>` with the commit the second test verified, and the preview says it will, so the engineer's one confirmation covers the push. It never force-pushes. It sets no upstream, so with git's default settings a plain `git push` refuses, and later commits don't reach the pull request.
4. **`reavr create` opens it** through the provider, by the branch's name, with `--draft` when the engineer asks for a draft, and the Azure DevOps work items `--work-item` names. Then `heelr pr open` reads the branch's tip again and compares it with the commit the second test verified, whether or not it pushed, and says which commit the pull request opened at. When the tip differs from that commit, it says so and names the commits on each side, because the pull request doesn't hold them.
5. **It hands over.** It runs `heelr pr link` with the key `reavr create` returns, so the key sits on the run's worktree in `worktrees.jsonl`, the run goes `in PR`, and Reavr reports its comments, merge, or close: [The hand-over](#the-hand-over). Heelr writes no other record of the pull request. Reavr finds the pull request's run on the head's repository and branch both.

- **What it refuses:** uncommitted changes in the worktree, a branch with no commits ahead of the base, a step on the branch that isn't `[DONE]`, work that differs from what the engineer approved, a remote branch that isn't the approved commit or an ancestor of it, a check that fails, and a branch that already has an open pull request. For the last, it names the pull request `reavr find` found and opens none. The preview links nothing, and with `--yes` it links that pull request to the run, as step 5 does. The space's own branch has no run to link: [A pull request for the space's own branch](#a-pull-request-for-the-spaces-own-branch). The refusal for uncommitted changes says that committing them keeps the approval when the committed tree is the one delivered, because a delivery's tree includes uncommitted files.
- **The title and the description:** the drover writes them by the repository's conventions, from the route and the run's brief, and passes them as `--title` and `--body-file`. Without them, Heelr writes a title from the step's, or the route's when the branch carries several steps, and a description from each step's title and `done when`, the line each run delivered with, and the checks that passed: [Decisions made: Reconciling Phase 4 with Reavr](#decisions-made). A brief is written for an agent, so Heelr doesn't copy one into a pull request.
- **No reviewers yet.** The plan said it lists the reviewers the diff triggers. [heelr#79](https://github.com/si618/heelr/issues/79) decides how a diff chooses reviewers, and it's open, so `heelr pr open` names no reviewer until it's decided.
- **Principle 6 holds.** The pull request is the engineer's: its text names no Heelr and no agent, and Heelr posts nothing after it opens.

### What a provider gives the route

Heelr reaches no provider. Reavr owns the providers, and builds Azure DevOps and then GitHub in Phase 3: [Phase 3's steps](#phase-3s-steps). `heelr pr open` and branch health call `reavr`, and Phase 4 opens a pull request on each provider Reavr has. This lists what they need, so Reavr's interface can be checked against it.

| Heelr needs                      | Needed by       | Reavr's command                                                                                           | Azure DevOps, through REST 7.1                                 | GitHub, through `gh`                                                     |
| -------------------------------- | --------------- | --------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------- | ------------------------------------------------------------------------ |
| A pull request found by its head | `heelr pr open` | `reavr find <remote-url> --branch <branch> --json`, with each pull request's key and state                | Pull requests by `searchCriteria.sourceRefName`, of any status | `gh pr list --head <branch> --state all --json number,url,state`         |
| A pull request opened            | `heelr pr open` | `reavr create`, with the base, the head, the title, the description's file, `--draft`, and `--work-item`  | Create a pull request, with `isDraft` and `workItemRefs`       | `gh pr create --base <base> --head <branch> --title <title> --body-file` |
| A pull request's state           | Branch health   | `reavr show <key> --json`: open, merged, or closed, as Reavr last fetched it, with the time of that fetch | Fetched as Reavr's mod refreshes                               | Fetched as Reavr's mod refreshes                                         |

- **The push is git's,** not the provider's, so every provider shares it.
- **The base branch is git's:** `heelr route set` defaults `--base` to the branch `origin/HEAD` names, so it calls no provider.
- **A sign-in that lapsed** fails the `reavr` command, which names the fix, such as `az login` or `gh auth login`, as `reavr doctor` does: [Reavr's doctor](#reavrs-doctor).
- **The provider comes from the remote's URL,** as [PR review](#pr-review) says. `reavr find` and `reavr create` resolve the remote the branch is pushed to as [The hand-over](#the-hand-over) does.

### Steps from a playbook

A step can name the playbook stage it belongs to, and the route doesn't copy stages as steps. Proposed on 2026-12-11.

- **Why not a step for each stage:** a stage says how any work moves, and a step is a piece of this work. One stage can make several steps, such as `matt-pocock`'s Tickets, which cuts the tickets that Implement then builds one run each. Another makes none: its stage's review is each run's review.
- **`--stage <name>`** on `heelr route add` and `heelr route edit` takes a stage the space's playbook names, and refuses any other. Heelr reads a stage from a heading of the form `## <number>. <name>`, which every shipped playbook uses. A playbook with no such heading has no stages, and the option is refused.
- **The position names the stage:** "Stage 5 of 6, Implement: 2 of 4 steps done." The drover's template already tells it to tell the engineer which stage the work is at.
- **Open:** [Steps from a playbook's stages](#steps-from-a-playbooks-stages).

### Building the route

Each step is a pull request. The first five touch none of the files [heelr#76](https://github.com/si618/heelr/issues/76) changes: `watch.rs`, `up/watcher.rs`, `up.rs`, the inbox, `status.rs`, `doctor`, the `heelr` panel, and the drover's task that `heelr up` writes.

| Step | Delivers                                                                                                                                                 | Waits for                          | Done when                                                                                                                                       |
| ---- | -------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------- |
| 1    | The route file, its lock, `journal.jsonl`, the `heelr route` commands with `--json`, their types, the manual, the drover's template, and `docs/route.md` | Nothing                            | A drover in a demo plans three steps through `heelr route`, and `route.md` and the journal hold them                                            |
| 2    | `heelr run start --step`, the marker from a run's news, `heelr route accept`, and the last marker that `heelr run done --accepted` or `--dropped` writes | Step 1                             | A demo's step goes from no marker to `[ACTIVE]`, `[READY]`, and `[DONE]` as its run is delivered and approved                                   |
| 3    | Branch health from git, with `heelr route show --health`, and `--stage` with a playbook's stages                                                         | Step 1                             | A route with two branches prints each one's age, its distance from the base, and its unmerged steps                                             |
| 4    | `reavr find` and `reavr create`, with `--draft` and `--work-item`, on each provider Reavr has                                                            | Phase 3's steps 3 and 7            | Each command passes on the `fake` provider, and against a test repository on Azure DevOps and one on GitHub                                     |
| 5    | `heelr pr open`, its checks, `--push`, the hand-over through `heelr pr link`, the markers for `pr-*` news, and `reavr show`'s state in branch health     | Steps 2 to 4, and Phase 3's step 6 | A run's branch is pushed and its pull request opened only after the engineer confirms, the run goes `in PR`, and branch health reads it as open |
| 6    | Session open: the drover's task runs `heelr route show --health` first, and a resumed drover is told the same                                            | Step 3, and heelr#76 parts 4 and 5 | A new drover's first message gives the position, what's next, and branch health                                                                 |
| 7    | The route in `heelr status --json`, the panel's route section, and the route on the progress page                                                        | Step 2, and heelr#76 parts 4 and 5 | The panel and the page show each step's marker and `next`, and change within 5 seconds of a run's news                                          |

Steps 1 to 3 touch only `route` modules, `run start`, `run done`, `args.rs`, `main.rs`, the manual, `mod_types.rs`, the drover's template, `assets/architecture.svg`, and docs. Step 4 changes Reavr's crate, and step 5 adds `pr` modules. Steps 6 and 7 change the drover's task, `status.rs`, and the panel, which is why they wait for heelr#76.

## Doctor

`heelr doctor` checks that an install is whole and says how to fix what isn't. It reads and reports, and repairs nothing. For the checks, and how the ones that reach another machine work, see [docs/doctor.md](docs/doctor.md).

A drover can be lost by accident while its herd lives on, so doctor warns of every space whose herd is live with no drover, wherever it runs, and not only in the space's own terminals: [docs/doctor.md](docs/doctor.md). Decided on 2026-12-10, from [heelr#76](https://github.com/si618/heelr/issues/76).

Heelr has no releases, so the commit a binary was built from is its version. `just install-cli` stamps the commit into the CLI and records the checkout beside the binary, and `just install-templates` writes the commit into each template. Doctor compares the stamp with `main` in that checkout, with the CLI on each other machine, and with the templates. The stamp lives in the `justfile` and not a `build.rs`, so a build needs no git, and doctor reads the local repository and not the remote, so it works offline: [docs/doctor.md](docs/doctor.md). Decided on 2026-12-13, from [heelr#104](https://github.com/si618/heelr/issues/104).

A watcher keeps the build it started with, and an install restarts none, because a review can be under way. So each watcher labels its own terminal `heelr.build` with its stamp when it starts, and doctor warns of every live watcher on another build, wherever it runs, as it does for a lost herd. `just install-cli` ends with the same warning. A watcher that starts takes over the reviewers an older build started with a role this build refuses: it gives each the labels this build reads and asks it to record its findings again, so the round finishes where it was. That's smaller than a command to start a round's reviewers again, and keeps what each reviewer has read: [docs/drover.md](docs/drover.md#the-drover). Decided on 2026-12-16, from [heelr#129](https://github.com/si618/heelr/issues/129).

Reavr has a doctor of its own, which checks the providers' sign-in, its settings, its hooks and mods, and `repos.jsonl`: [Reavr's doctor](#reavrs-doctor). Heelr has no provider code, so the row of [docs/doctor.md](docs/doctor.md) that has `heelr doctor` check the provider's tool moves to `reavr doctor` when Phase 3's step 3 builds its `az` check.

## Progress report

You can follow a space's progress from outside Herdr on a page that updates as the herd moves. `heelr report render` writes it with no model, and a publisher puts it somewhere: an artifact, a file, or later the pull request's description. It's opt-in for each space. For what it shows and how it's published, see [docs/report.md](docs/report.md).

## Tokens and cost

Step 1 is built, as [docs/drover.md](docs/drover.md) describes under "Sessions". So is step 2's reader of a Claude Code record, under "Reading a session's usage" there, and nothing calls it yet. Heelr will say how many tokens each agent session in a space used, how long it took, and what the tokens cost at list price, from `heelr up` to the last `heelr down`. Designed on 2026-12-04 from [Token use and cost findings](docs/findings.md#token-use-and-cost-findings). It's four steps, each a pull request of its own, because it changes how every agent starts and waits on five decisions.

- **Usage is read, never estimated.** Each agent's harness already records the tokens of every request, in a file on the machine the space lives on. Heelr reads that file. It counts no tokens itself and reads no screen, as Principle 5 asks of status.
- **Heelr sends nothing anywhere.** "Not doing" rules out usage telemetry, and [Compared with OpenRig](docs/comparisons.md#openrig) kept cost out until Phase 2 ran. Phase 2 now starts four or more agents for each round, and nothing says what a round costs. `heelr usage` reads local files and prints to the engineer who runs it, so nothing leaves the machine.
- **Every terminal records its session.** Until 2026-12-08 only a worker did, through `heelr run session`, and the drover, the reviewer, the security reviewer, the adversarial reviewer, and the verifier started with `command: claude` and no id. `heelr session` replaced `heelr run session` and works in any terminal that carries `heelr.role`. Each template's command is `claude $(heelr session)` with its other arguments.
- **What a session's record holds:** the role, the reviewer's name when the role is `reviewer`, such as `security`, the run, the review and its round for a reviewer or a verifier, the terminal's address, the agent's name, the session id, the folder, and the time. It's one line in `sessions.jsonl`, with the four fields a worker's line had and six more. A terminal that starts a second session adds a second line, and so does a worker that's started again and resumes its session, so a session can have a line for each terminal it ran in. The reviewer's name was added on 2026-12-15, when `security` and `adversary` stopped being roles.
- **One reader for each agent.** A module for each agent finds a session's file and returns its requests: the model, and the tokens of each kind. Claude Code's is first. Pi's comes with its profile in step 3 of [Models: Steps](#steps), and Codex's with its profile in step 4. agy has no reader: its record is SQLite holding protobuf blobs, and neither is documented, so `heelr usage` shows its sessions as `not recorded` and `heelr doctor` warns of it. Decided on 2026-12-13: [Agent profiles](#agent-profiles).

  | Agent       | Where it records                                                                                      | What Heelr reads                                                                                                                                                                                          |
  | ----------- | ----------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
  | Claude Code | `projects/<folder>/<session>.jsonl` in its config folder, and `<session>/subagents/` beside it        | `message.usage` and `message.model` of each `assistant` line, once for each `message.id`, because a message has a line for each block of its reply                                                        |
  | Pi          | `~/.pi/agent/sessions/--<path>--/<time>_<id>.jsonl`                                                   | `message.usage` and `message.model` of each assistant `message` entry, which carry the cost too, and the `usage` entries for requests that aren't messages                                                |
  | Codex       | `sessions/<year>/<month>/<day>/rollout-<time>-<id>.jsonl` in its home, which is `~/.codex` by default | The last `token_count` event's `total_token_usage`, and the model from `turn_context`. Check first that `codex migrate-rollouts` leaves this file, because it moves sessions to `thread_history_1.sqlite` |

- **A session's total adds what Claude Code counted beyond its record.** Claude Code writes its own totals for each model to a `cost-state` line, and they count requests with no `assistant` line of their own, which the record says nothing else of. Each Claude Code process writes one when the session goes idle or ends, counting from when that process started, so a resumed session starts again from 0. So a session's total for each model is its `assistant` lines, plus, for each process, what its last `cost-state` line counts beyond the `assistant` lines from the process's start to that line. The extra is kept apart as `unrecorded`, with no speed or region, and pricing reads those from the `assistant` lines. For a session that ran as one process and has ended, the total is the `cost-state` line's, which is what `/usage` shows. Found on 2026-12-10, and decided on 2026-12-11.
- **A session's times come from the same record.** Added on 2026-12-06 from [the timing rows of the findings](docs/findings.md#token-use-and-cost-findings). Every line of a record carries a `timestamp`, so each reader returns two times with the tokens, and Heelr runs no clock of its own.
  - **Elapsed:** from the session's first line to its last. It includes the time the session waited for the engineer or for news. A worker that's started again with its session writes to the same record from a new terminal, so its elapsed time also includes the time it was stopped.
  - **Working:** the sum of the session's turns. Claude Code writes a `system` line of subtype `turn_duration` with `durationMs` as a turn ends. Codex writes a `task_started` and a `task_complete` event for each turn, and the turn is the time between them. Pi writes no line for a turn, so a turn is the span from a user message to the last entry before the next one, which is still read from the record.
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
  - An agy session, which has no record Heelr can read

The steps:

| Step | Delivers                                                                                                                                      | Done when                                                                                                                                                                                                                            |
| ---- | --------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| 1    | Built on 2026-12-08: `heelr session`, the four templates' commands, and the new fields of a session's record                                  | After a demo with real agents, `sessions.jsonl` has a line for every terminal `heelr status` showed                                                                                                                                  |
| 2    | Claude Code's reader, `usage.jsonl`, `heelr usage` with tokens and times, what `heelr clean` keeps, and the total `heelr down` writes         | A demo's tokens for each session equal what Claude Code's `/usage` shows in that session, and each session's elapsed time is no longer than the time from when its first terminal started to when its last ended, as `hc` gives them |
| 3    | `prices.json`, the recipe that writes it, cost in `heelr usage`, and a `heelr doctor` check that warns of a model with no price               | A demo's cost for each session equals Claude Code's own figure for it                                                                                                                                                                |
| 4    | The progress page's part and the panel's line. Pi's and Codex's readers come with their profiles, in steps 3 and 4 of [Models: Steps](#steps) | The page shows a run's cost as its review ends                                                                                                                                                                                       |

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

Reavr gets a demo of its own, on the `fake` provider. The engineer asked for it on 2026-12-11.

- **`reavr demo`** opens an invented pull request from the `fake` provider in a space of its own, in the `reavr` pane, with threads, a vote, gates that fail, and agent findings from Heelr's engine as pending comments. `reavr demo end` removes it, as `heelr demo end` does.
- **Its state** goes in `demo/` in Reavr's state folder, as Heelr's demo keeps its own in `demo/`, and `reavr demo end` removes the folder. It touches no provider and needs no token, so it runs on a machine with no sign-in.
- **`heelr demo --fake` gains a last stage,** the hand-over: a run's work goes from Heelr's review to a fake pull request in Reavr, so the demo shows a run reaching `in PR`.
- **It uses only invented data,** with the names in `leaks.allow.txt`, from the fixtures the tests use where they fit. So the engineer can try it, record it, or publish it with no work data.
- **Phase 3's "done when" starts there,** before a real Azure DevOps pull request, as each phase's test starts in a demo.

## Cleaning up

`heelr clean` lists what's left of runs that are over and of spaces that have closed, and `heelr clean --yes` removes it. `Heelr Clean up` shows each thing with its content in a dialog before it goes. With `clean.auto` on, the watcher does it. For each rule, see [docs/cleaning-up.md](docs/cleaning-up.md).

## Heelr's settings

A setting lives in the engineer's `settings.json` in Heelr's config folder, with the repository's `heelr.json` over it, a space's own `settings.json` over both, and a flag on a command over all three. `news.days`, `review.rounds`, `review.clean_rounds`, `review.verifiers`, `clean.auto`, and `reflect.on_down` are built. For each setting, the `heelr-settings` mod, and what still waits, see [docs/settings.md](docs/settings.md).

### Settings levels

[Issue 89](https://github.com/si618/heelr/issues/89) gives a setting three levels: the user's `settings.json`, the repository's `heelr.json`, and a session level in the space's state folder, which wins over the repository. One function resolves them in the order flag, session, repository, user, default. `heelr settings set`, `unset`, and `show` take `--space <id>`, and the dialog shows every level's value and which one wins. The engineer decided its design on 2026-12-11. Scheduled on 2026-12-11 to be built before [Phase 3's step 2](#phase-3s-steps), because Reavr's settings follow what it builds. Step 1 was built on 2026-12-17, as [docs/settings.md](docs/settings.md) records, and steps 2 and 3 wait.

Heelr's settings are guarded as Reavr's are. Decided by the engineer on 2026-12-11, and issue 89 has comments with the same, the second for `heelr up --set`, the file denies, and the ignored value, which the engineer dropped on 2026-12-17:

- **Only the engineer changes a setting.** `heelr settings set` and `unset` refuse a terminal that carries `heelr.role`, at the user level and the session level. So does `heelr up --set`, which records each value it writes in the session level's change log as `heelr settings set` does. Every command that writes a settings level goes through the same refusal and the same log, and the `heelr-settings` dialog writes through `heelr settings`. This closes a path that exists today: an agent can change the user level wherever a repository doesn't set the key, and with a session level over the repository it could override the repository too.
- **Every change is recorded,** in `settings-changes.jsonl` in the space's state folder for the session level, and beside `settings.json` in Heelr's config folder for the user level, with the key, the old and new values, the level, and the time.
- **The dialog marks a session value that overrides a repository's value,** and names the repository it overrides.
- **The templates deny writes to the two settings files alone,** `settings.json` in the space's state folder and `settings.json` in Heelr's config folder, and not to the folders, because a worker's own `heelr` commands write the rest of the state folder. Claude Code can deny a single file to its edit tools with a permission rule, and its sandbox's rules for shell commands take a path. Codex's sandbox allows writes by folder, and a worker's `heelr` needs the state folder writable, so it can't deny one file there, and a Codex worker gets the check below alone. What each harness covers is to be confirmed against its documentation when step 1 adds the setting, as [Work data](#work-data) says of Reavr's folders.
- **An unrecorded value counts.** The resolving function reads a value at the user or the session level whether its change log records it or not, and the news says when it doesn't. The guards are there to make a change visible, not to stop an agent that writes files on purpose, which can write any file the engineer can. Decided by the engineer on 2026-12-17, while step 1 was under review, in place of the rule decided on 2026-12-11 that ignored such a value. That rule cost the engineer: a hand edit of `settings.json` was silently ignored, and every value saved before the log had to be set again, a cost accepted on 2026-12-12 and dropped with the rule.
- **Every change is news at the next check.** Each space keeps a last-seen copy of each `settings.json` it guards in its state folder: `settings.seen.json` for its session level, and `user-settings.seen.json` beside it for the user level. Every reader compares the file with its copy: the resolving function, a watcher as it starts, and `heelr up`. A difference posts news naming the key, the level, the old value from the copy and the new from the file, and whether it overrides a repository's `heelr.json`, then updates the copy. An unrecorded change says so as well. So a change made while no space is up, or while a watcher is replaced, is news when the next reader runs. A session level's news goes to its own space. A change to the user level is news once in each space that's up, from that space's own copy, and in a space that's down when `heelr up` next runs there. The news is how the engineer notices a setting an agent changed, so it goes to every space, where the engineer is working. A reader with no space compares with nothing and updates nothing. A new space's copy starts from the file as it is, so it reports nothing older than the space. Settings change rarely, so a copy for each space adds little news. A change made and undone between two checks, or one that also rewrites the copy, is the accepted risk: [Decisions made: What an agent can get past](#decisions-made). Decided by the engineer on 2026-12-11, and a copy of the user level for each space on 2026-12-12.
- **How step 1 read three points the items above leave open,** on 2026-12-17. The news says a session value of a key a repository can set wins "over any repository's `heelr.json`", and doesn't name the repository, because a reader such as the watcher as it starts knows no round's base. A `setting` line is in the space's `news.jsonl`, which `heelr status` and the debug dialog's `News` section list, and isn't sent to the drover, because only the watcher sends news, and every other reader posts it too.
- **What the refusal doesn't do:** it stops an agent changing a setting through Heelr, and not one that writes the file itself, which the items above make visible: [Decisions made: What an agent can get past](#decisions-made).

| Step | Delivers                                                                                                                                                                                                                                                                                                                                                                         | Done when                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                  |
| ---- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| 1    | The session file, the one resolving function, `--space` on `heelr settings set` and `unset`, `heelr up --set`, the refusal of a `heelr.role` terminal at both levels and on `heelr up --set`, both change logs, the templates' denies of the two settings files, and the last-seen copies in each space, of its session level and of the user level, with news from every reader | A space started with `--set review.rounds=5` stops a review after five rounds, while a second space on the same repository stops after three. `heelr settings set` in a worker's terminal is refused at either level, and so is `heelr up --set`. Each change the engineer makes has a line in its level's log. Every change at either level, through `heelr` or by hand, is news that names its key, level, and old and new values. A change to the user level is news once in each space that's up, and a new space made after it reports nothing of it. A hand edit to a settings file while no space is up is news when the next `heelr up` runs in a space that already has its copy. |
| 2    | `heelr settings show --space` with every level, schema 2, and the regenerated types                                                                                                                                                                                                                                                                                              | Its JSON names `session` as the source of `review.rounds` in the first space, and the repository or `default` in the second                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                |
| 3    | The dialog: the source on each row, the level control, expanded rows, `Reset` for each level, and the mark on a session value that overrides a repository's                                                                                                                                                                                                                      | With `review.rounds` set at all three levels, the row shows the session's value, marked as overriding the repository it names, and its expanded lines mark the user's and the repository's overridden                                                                                                                                                                                                                                                                                                                                                                                                                                                                                      |

## Models

Not built. A space's drover, its workers, each named reviewer, and the verifier can each run on a model the engineer chooses, with a default for each role and an override for a playbook, a repository, or one command. Designed on 2026-12-08, and changed on 2026-12-13 by [Agent profiles](#agent-profiles). It replaces `review.template`, which was designed and never read.

- **Why:** every template starts `claude` with no model, so every agent in a space runs on whatever Claude Code defaults to. A drover that plans and a reviewer that hunts for defects want a stronger model than a worker that renames a field. Lauren Tan's review and compound-engineering's both run a reviewer on another vendor's model, so it shares fewer mistakes with the author. The [Tokens and cost](#tokens-and-cost) report will show what a role costs, and this is the setting that changes it.
- **Two choices, kept apart:** the agent is the program a terminal runs, such as Claude Code or Pi, and the model is the one that agent asks for. Each agent has its own command line and its own way of limiting what a reviewer can run, which Heelr holds in the agent's profile. A model is one argument. Neither needs a template of its own.

### The value

A role's value is a model, such as `opus`, or an agent and a model, such as `pi/openai-codex/gpt-6.3`. Heelr splits the value at its first `/` alone, so that value is Pi with the model `openai-codex/gpt-6.3`. With no `/`, the value is a model for Claude Code. Heelr passes the model to the agent as written and keeps no list of model names, so a new model needs no new Heelr. Claude Code's aliases, such as `opus` and `sonnet`, and a full model id both work.

- **No value means no `--model`:** the agent uses its own default, as every template does today. So nothing changes until the engineer sets a value.
- **A value is checked before anything starts.** It goes into a command line, so Heelr refuses one with characters outside letters, digits, `.`, `-`, `_`, `:`, `/`, `[`, and `]`, as it does for a session id. `heelr up` and `heelr run start` refuse a value whose agent names no [profile](#agent-profiles), naming the role and where the value came from.
- **Heelr doesn't check that the agent knows the model.** The agent says so when it starts. `heelr doctor` warns of a model that `prices.json` has no price for, once [Tokens and cost](#tokens-and-cost) step 3 is built.
- **Effort is a key of its own, proposed.** A model value already holds `/`, and Pi's can end in `:<thinking>`, so a suffix for effort could be misread. `efforts.<role>` takes the same roles and the same order of sources as `models.<role>`. Heelr passes it through the profile's `effort` argument, and refuses a level that isn't in the profile's `effort_levels`: [An effort for each role](#an-effort-for-each-role).

### The roles

| Role             | Key                       | When it has no value               |
| ---------------- | ------------------------- | ---------------------------------- |
| Drover           | `models.drover`           | The agent's default                |
| Worker           | `models.worker`           | The agent's default                |
| Any reviewer     | `models.reviewer`         | `models.worker`                    |
| A named reviewer | `models.reviewers.<name>` | `models.reviewer`                  |
| Verifier         | `models.verifier`         | `models.reviewer`                  |
| A brief's read   | `models.brief`            | `models.reviewer`, once it's built |

- **A named reviewer's value sits under `models.reviewers`,** beside `models.reviewer`. One JSON key can't hold both a model and a set of names, so the two are separate keys. This file runs every reviewer on Opus, and the reviewer named `sceptic` on another vendor's model through Pi:

  ```json
  {
    "models": {
      "worker": "sonnet",
      "reviewer": "opus",
      "reviewers": { "sceptic": "pi/<provider>/<model>" }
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
3. **The space's playbook,** in a `models` line of its front matter: `models: reviewer=opus, reviewers.sceptic=pi/<provider>/<model>`. A reviewer's own file holds only what to read for, so its model is the playbook's to name.
4. **The engineer's `settings.json`** in Heelr's config folder.
5. **The agent's own default.**

- **A repository over a playbook:** a repository decides which vendors may read its code, and a playbook is the engineer's way of working for one space. A repository that allows one vendor sets each role to it, and no playbook sends its code elsewhere.
- **A text setting:** settings hold counts and switches today. `models` is the first that holds text, and [Another playbook as the default](#another-playbook-as-the-default) waits on the same change for `playbook`.

### How a terminal gets its model

Heelr decides a terminal's agent and model when it starts the terminal, and labels it `heelr.agent=<name>` and `heelr.model=<value>`. The template's command, `heelr start`, reads both labels and passes the model through the profile's `model` argument: [How a terminal starts its agent](#how-a-terminal-starts-its-agent). Until `heelr start` is built, `heelr session` adds `--model <model>` from the label. So one template serves every agent and every model, and an engineer never edits one.

- **A session keeps its agent and its model.** A worker that's started again with its session takes the agent and the model its session record names, and not the setting's value now. An engineer who wants another model for that run starts a new one.
- **The session record holds the model,** beside the fields Tokens and cost step 1 adds, so `heelr usage` can say what each role cost on each model. Its `agent` field takes the profile's name.
- **One template for each role, whatever the agent.** Until 2026-12-13 the plan gave each agent a template for each role, such as `heelr-worker-codex`. The agent's command line and its limits are in its profile instead, so `just install-templates` installs the five templates it does today. `heelr doctor` checks that the program of each agent a value names is on `PATH`.
- **Heelr shows what it chose.** `heelr up` names each role's agent and model and where the value came from, as it names each round's reviewers. `heelr status` shows each terminal's agent from the `app` its status reports, and its model from the label. The panel shows both on the terminal's line.

### Steps

| Step | Delivers                                                                                                                                                                                        | Done when                                                                                                                                                        |
| ---- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| 1    | Text settings, the `models` keys, the `heelr.model` label, `--model` from `heelr session`, and the model in `heelr status`                                                                      | A demo with `models.worker` set to `sonnet` and nothing else set runs its workers on Sonnet and its drover on the default, as `heelr status` shows               |
| 2    | The flags, the playbook's `models` line, the model in `heelr up`'s summary, and the model in the session record                                                                                 | A playbook that sets one reviewer's model starts that reviewer on it, and a repository's `heelr.json` overrides it                                               |
| 3    | Pi's profile, `pi-guard.ts`, Pi's usage reader, profile files in the config folder, the `<agent>/<model>` form, and the `heelr doctor` checks of an agent. Pi replaced Codex here on 2026-12-13 | A round with a Pi reviewer on another vendor's model and a Claude Code worker completes, the verifier votes on its findings, and `heelr usage` counts its tokens |
| 4    | Codex's profile, learning its session, and its usage reader                                                                                                                                     | A Codex worker's run is resumed after it stops, its tokens are counted, and its `git push` and `gh pr create` fail in Codex's sandbox                            |
| 5    | agy's profile, with no usage reader                                                                                                                                                             | An agy reviewer completes a round, and `heelr usage` shows it as `not recorded`                                                                                  |
| 6    | `efforts.<role>`                                                                                                                                                                                | A playbook that sets the verifier's effort starts it at that level, as `heelr up` names                                                                          |

Step 1 needs `heelr session` from Tokens and cost step 1, so it's built with it or straight after. Steps 1 and 2 need no agent but Claude Code. Step 3 needs the three steps of [Agent profiles](#steps-before-a-second-agent), which can land before step 1. Step 4 also tests what [Codex's rules and trust in a worktree](#codexs-rules-and-trust-in-a-worktree) leaves open.

### Decisions it waits on

1. **The order of a repository and a playbook.** The proposal puts the repository first, for the reason above. The other order lets a playbook's reviewer on another vendor run in every repository, and leaves a repository that forbids it to say so in its `AGENTS.md`, which the CLI doesn't read.
2. **Whether the drover chooses a worker's model.** `heelr run start --model` lets it, such as a cheaper model for a run that only reads. The proposal is that the drover's template tells it to use the flag only when the engineer or the playbook says so, because the choice spends the engineer's money and Principle 3 leaves such choices to them.
3. **A chain of agents for each role.** Shepherdr starts the next agent in a list when one is out of tokens: [Compared with Shepherdr](docs/comparisons.md). The value here is one agent and one model, and a list can follow once two agents have profiles.

## Agent profiles

Not built. A profile is everything Heelr knows about one agent: its program, how it starts and resumes a session, its arguments for a model, an effort, and a title, how it limits a role, and how Heelr reads its usage. Heelr runs Claude Code today, and adds Pi, then Codex, then agy, one profile at a time. Designed on 2026-12-13 from [Agent findings](docs/findings.md#agent-findings).

- **Why:** [Models](#models) wants a reviewer on another vendor's model. Today what Heelr knows of Claude Code is spread across the five templates, `heelr session`, and the usage reader. A profile puts it in one place, so a new agent that fits its fields needs no new Heelr code apart from a usage reader.
- **Every agent here reports its own status.** Claude Code, Pi, Codex, and agy each ask the terminal whether it answers OSC 7501, and report when it does. So Heelr installs nothing for status. An agent that reports no status can't take a role, because the watcher would make no news of it and Principle 5 rules out reading its screen. `heelr doctor` refuses such an agent, and Heelr installs no reporter for it.
- **Principles 2 and 4 hold.** `heelr start` records the session before the agent runs, and the templates carry no knowledge of any agent.

### The order of agents

Claude Code, then Pi, then Codex, then agy. Decided by the engineer on 2026-12-13.

- **Pi first:** it costs least to add. It takes a session id up front, a title, a model as `provider/id`, and a thinking level. It records usage for each request in JSONL, reads `AGENTS.md` and `CLAUDE.md`, and runs natively on Windows and Linux. Through its providers, one profile reaches OpenAI's and Google's models, which is what Models wants a second agent for. So Pi replaces Codex in [Models: Steps](#steps) step 3.
- **Codex second:** it can't take a session id up front, its command rules load only from config folders it shares with the engineer's other sessions, and it needs `--no-daemon`.
- **agy last:** it can't take a session id up front, its usage record is undocumented SQLite, and it's closed source.

### What a profile holds

| Field                                                                       | Claude Code                                                                  | Pi                                          | Codex                                                                                                                                      | agy                                               |
| --------------------------------------------------------------------------- | ---------------------------------------------------------------------------- | ------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------ | ------------------------------------------------- |
| `name`, which is the `app` word its status reports and the agent in a value | `claude-code`                                                                | `pi`                                        | `codex`                                                                                                                                    | `agy`, unconfirmed: its `app` word wasn't seen    |
| `program`                                                                   | `claude`                                                                     | `pi`                                        | `codex`                                                                                                                                    | `agy`                                             |
| `args`, on every start                                                      | none                                                                         | none                                        | `--no-daemon`                                                                                                                              | none                                              |
| `roles.<writing role>.args`, for the drover and a worker                    | none: `deny` is passed to every role                                         | `-e {guard}`, with the deny list alone      | `--sandbox workspace-write -c sandbox_workspace_write.network_access=false -c sandbox_workspace_write.writable_roots={writable}`, untested | `--settings {settings}`, with the deny list alone |
| `session.new`                                                               | `--session-id {id}`                                                          | `--session-id {id}`                         | none: the id is learnt                                                                                                                     | none: the id is learnt                            |
| `session.resume`                                                            | `--resume {id}`                                                              | `--session {id}`                            | `resume {id}`                                                                                                                              | `--conversation {id}`                             |
| `session.learn`                                                             | none                                                                         | none                                        | `CODEX_THREAD_ID`, untested                                                                                                                | open                                              |
| `title`                                                                     | `-n {title}`                                                                 | `--name {title}`                            | none                                                                                                                                       | none                                              |
| `model`                                                                     | `--model {model}`                                                            | `--model {model}`                           | `-m {model}`                                                                                                                               | `--model {model}`                                 |
| `effort`                                                                    | `--effort {effort}`                                                          | `--thinking {effort}`                       | `-c model_reasoning_effort={effort}`, untested                                                                                             | `--effort {effort}`                               |
| `effort_levels`                                                             | the levels `claude --help` lists                                             | `off` to `max`, as `pi --help` lists them   | open: the key is untested                                                                                                                  | `none` to `max`                                   |
| `trust`                                                                     | none                                                                         | `--no-approve` for a reading role           | open: [Codex's rules and trust in a worktree](#codexs-rules-and-trust-in-a-worktree)                                                       | open                                              |
| `roles.<reading role>.args`                                                 | Today's `--permission-mode dontAsk --tools …`                                | `--tools read,grep,find,ls,bash -e {guard}` | `--sandbox read-only --ask-for-approval never`                                                                                             | `--settings {settings}`                           |
| `allow`                                                                     | Today's `Bash(heelr review finding:*)` and git's reading commands            | The same list, read by `pi-guard.ts`        | `prefix_rule(…, decision = "allow")`, open                                                                                                 | `command(heelr review finding)` and the rest      |
| `deny`                                                                      | `--disallowedTools "Bash(git push:*)" "Bash(gh pr:*)" "Bash(az repos pr:*)"` | The same list, read by `pi-guard.ts`        | none: the sandbox has no network                                                                                                           | `deny` in `--settings`                            |
| `usage`                                                                     | `claude-code` reader                                                         | `pi` reader                                 | `codex` reader                                                                                                                             | none: `not recorded`                              |
| `min_version` for OSC 7501                                                  | unknown                                                                      | 1.6.1 or earlier                            | 0.163.0                                                                                                                                    | 1.4.0                                             |

- **Every role gets the deny list.** The drover and a worker are the writing roles, and get it with no allow list, so they can run anything else: Pi's guard and agy's settings carry the deny list alone for them, and the reading roles' arguments add the allow list.
- **`allow` and `deny` hold commands and paths, not an agent's syntax.** Heelr keeps one list of the commands each role may run. Another lists the commands no role runs and the paths no role writes. Those paths are `agents/` in Heelr's config folder, the two settings files, and Reavr's two folders. Reavr's state folder is `reavr/` in the platform's state directory, or the folder `REAVR_STATE` names. Reavr's config folder is `reavr/` in the platform's config directory: `~/.config/reavr/` on Linux, `%APPDATA%\reavr\` on Windows, and `~/Library/Application Support/reavr/` on macOS. Each profile renders them: Claude Code's `Bash(<command>:*)` and an edit rule for a path, a Codex `prefix_rule`, agy's `command(<command>)` and `write_file(<path>)`, or a file the Pi extension reads. So `heelr doctor` checks one list: [Limits a role can't override](#limits-a-role-cant-override).
- **No field for instruction files.** Pi, Codex, and agy read `AGENTS.md`, and Claude Code reads `CLAUDE.md`. The drover's and the worker's templates tell their agent to read both, and the reviewer's, the verifier's, and the reflector's name neither, which Claude Code doesn't need because it loads `CLAUDE.md` itself. Agent profiles step 2 adds the same line to the reviewer's and the verifier's, so every agent reads the repository's conventions whichever file holds them. The reviewer's and the verifier's templates also each say "Read a file with the Read tool", which names Claude Code's tool. That becomes "with your agent's tool for reading a file", so a template's prose is the same for every agent. The reflector's names Read, Grep, and Glob, and changes the same way. It needs no line about `AGENTS.md`, because its reflection names the files to read.
- **Eight placeholders.** Five carry a value from a label, a setting, or the terminal: `{id}`, `{title}`, `{model}`, `{effort}`, and `{folder}`. Heelr checks each before it reaches an argument, as `is_session_id` checks a session and [The value](#the-value) a model, and checks `{effort}` against the profile's `effort_levels`. Two carry what Heelr builds itself from the role's allow and deny lists, and take no outside input. `{guard}` is the path of the `pi-guard.ts` that `heelr start` writes, and `{settings}` is the JSON for agy's `--settings`. The eighth, `{writable}`, lists the folders outside its own worktree that a writing role's `heelr` and git commands write. Every writing role gets Heelr's state folder. The drover also gets the folder its worktrees go in and the folder it writes briefs to. It also gets the parts of the repository's git folder that `git worktree add` writes: `refs/`, `objects/`, `logs/`, and `worktrees/`. `{writable}` never names the git folder itself, so `hooks/` and `config` stay read-only. A hook or a `core.hooksPath` written there would run with the network on at the next git command outside the sandbox.
- **Limits a worker can't rewrite.** A profile file holds a role's limits, so a worker that rewrote one would start the next reviewer without them. Every profile renders a deny of writes to `agents/` in Heelr's config folder, beside the denies of the two settings files in [Settings levels](#settings-levels) and of Reavr's two folders. [heelr#114](https://github.com/si618/heelr/pull/114) has the templates deny Reavr's folders through Claude Code's `--settings` with `permissions.deny` rules of the form `Edit(...)`, so the Claude Code profile carries those rules over. `pi-guard.ts` and agy's `--settings` deny the same folders. `heelr start` writes `pi-guard.ts` from the copy built into the binary before each start, to a file of its own for the terminal, so an edit lasts until the next start at most. A change to a profile file is news, as a change to a settings file is: each space keeps a last-seen copy of `agents/`, and `heelr start` and the watcher compare it. A worker set on getting past this can, as [Decisions made: What an agent can get past](#decisions-made) accepts.
- **Where profiles live, proposed:** in the binary and in files, as `prices.json` and the playbooks are. A file `agents/<name>.toml` in Heelr's config folder replaces the built-in profile of that name whole, so a profile is never a mix of two versions. A file with a new name adds an agent, which shows `not recorded` for usage until Heelr has a reader for it. `heelr agents` prints each profile and where it came from. [Profiles in the binary or in files](#profiles-in-the-binary-or-in-files) waits on the engineer.

### How a terminal starts its agent

Each template's command becomes `heelr start`, with one template for each role and the profiles held by Heelr. Decided by the engineer on 2026-12-13.

`heelr start` reads the terminal's labels as `heelr session` does today, and picks the profile from the `heelr.agent` label. It records the session, builds the argument list from the profile, and runs the agent with no shell. On Linux and macOS it replaces itself with the agent through `exec`. On Windows it starts the agent as a child and returns its exit code, in the one module that owns how a child process starts: [Platforms](#platforms). It replaces `heelr session`.

- **One template for each role, whatever the agent.** `heelr-worker.md` serves Claude Code, Pi, Codex, and agy, so `heelr up`, `heelr run start`, a review, and a reflection keep naming the five templates they name today.
- **Nothing in Herdr's format knows an agent.** A template holds a description, `command: heelr start`, and prose with no agent in it. Supporting an agent adds a profile to Heelr and nothing to Herdr.
- **No shell splits the arguments.** The `$(heelr session)` substitution goes, and so does the no-break space that joins a title's words today because the shell splits them. A folder can be an argument, which Codex's trust setting would need.
- **`just install-templates` gets simpler.** It still writes the `PATH` line, from [heelr#13](https://github.com/si618/heelr/issues/13), and no longer finds the agent's program. `heelr doctor` checks the program instead, on each machine a space lives on.
- **No chip in the diagram.** `heelr start` is a template's command, as `heelr session` is, and `heelr agents` is the engineer's to read, as `heelr doctor` is. Neither is a command a mod or an agent calls, so each goes in `NOT_DRAWN` when it's built. [assets/architecture.svg](assets/architecture.svg) draws the planned profiles in the `hc` box.

The rejected alternative was to render a template for each agent at install: `heelr templates install` would write `heelr-worker-<agent>.md` for each profile. It keeps Heelr out of the agent's process. The engineer rejected it on 2026-12-13, because it multiplies the templates by the agents and keeps the shell substitution. It also writes each profile's limits into Herdr's format, where an engineer's edit to an installed template drifts from the profile. A second host would also need a renderer of its own.

### Learning a session Heelr can't choose

Codex and agy make their own session id, so `heelr start` records the session with no id, and Heelr learns it later. Proposed, and [How Heelr learns a session](#how-heelr-learns-a-session) waits on it.

- **Codex:** at the agent's first `heelr` command, which every role runs early, `heelr` reads `CODEX_THREAD_ID` and completes the record. That the variable is set in the commands Codex runs is untested. If it isn't, a `SessionStart` hook that runs `heelr session record` does the same, and the engineer has to trust the hook.
- **agy:** open. A `SessionStart` hook might receive the conversation's id. Until one does, an agy terminal has no session id, so it can't be resumed or counted.
- **A record without an id:** the session field of a record becomes optional, and a reader skips a record without one.
- **`/clear` and `/new`:** for an agent with a hook or a variable, the same `heelr session record` adds a line for the session a clear starts.

### Limits a role can't override

[Rules an agent can't override](#rules-an-agent-cant-override) becomes one list with a rendering for each profile.

- **Claude Code:** `--disallowedTools` for the denies, beside the reviewer's, the verifier's, and the reflector's `--allowedTools` today.
- **Pi:** Pi has no permission system. `--tools` allows tools by name, and an extension's `tool_call` handler can block a call. So Heelr ships one TypeScript file, `pi-guard.ts`, built into the binary, which `heelr start` writes for each Pi terminal and passes with `-e`. It's the one part of Heelr in another agent's language: [TypeScript for Pi](#typescript-for-pi).
- **agy:** `deny` in the JSON `--settings` takes, which agy never saves. Deny wins over allow, so a reviewer can't deny every command and allow Heelr's. Whether a `write_file` deny stops the writes of a command in its sandbox as well as the edit tool's is untested.
- **Codex:** a worker's `git push`, `gh pr`, and `az repos pr` fail because Codex's sandbox has no network. Decided by the engineer on 2026-12-13, and Models step 4 tests it. The engineer's own `~/.codex/config.toml` can turn the network on, or set `danger-full-access`, so Codex's profile sets the drover's and a worker's sandbox on its command line: `--sandbox workspace-write`, `-c sandbox_workspace_write.network_access=false`, and `writable_roots` for the folders `{writable}` names, which override the config for that run. Without those folders a Codex drover couldn't write a brief, record a run, or make a worktree, and a worker couldn't report its progress. Step 4 tests it on a machine whose config turns the network on. A Codex rule would load from `~/.codex/rules/`, which applies to every Codex session the engineer runs, or from a trusted project's `.codex/rules/`. A rule in a worktree is a file the worker can edit, delete, or commit, and trusting the worktree also loads the repository's own `.codex/` config and hooks. Rules are also experimental in Codex. [Codex's rules and trust in a worktree](#codexs-rules-and-trust-in-a-worktree) holds what's left to test.

### An agent with no usage record

An agent whose usage Heelr can't read is allowed. `heelr usage` shows its sessions as `not recorded`, and `heelr doctor` warns of it. Decided by the engineer on 2026-12-13. agy is the first: its record is SQLite holding protobuf blobs, and neither is documented. Refusing it would rule out agy as the reviewer on a third vendor's model.

### A second host

[Other hosts](#other-hosts) keeps the `Hc` trait as it is, and profiles don't change that. Measured against [docs/hosts.md](docs/hosts.md), a profile depends on two signals: a terminal's labels, which `heelr start` reads, and status through OSC 7501, which the agent sends to any terminal that answers its query. A second host would reuse every profile whole, and need its own way to run `heelr start` in a terminal with labels.

### Steps before a second agent

| Step | Delivers                                                                                                                                                                                                             | Done when                                                                                                                         |
| ---- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------- |
| 1    | The profile type, the built-in Claude Code profile, and `heelr session` building its arguments from it, with no change in behaviour                                                                                  | Every template starts as before, and `sessions.jsonl` names `claude-code` from the profile                                        |
| 2    | `heelr start`, the `heelr.agent` label, template prose with no agent in it, the line in the reviewer's and the verifier's templates that names `AGENTS.md` and `CLAUDE.md`, and the simpler `just install-templates` | A demo with real agents runs with `command: heelr start` in all five templates, the reflector's included, on Linux and on Windows |
| 3    | The allow and deny lists, rendered for Claude Code, the deny of writes to `agents/`, the news of a change to a profile file, and the `heelr doctor` check of them                                                    | Claude Code refuses a worker's `git push`, and no line of prose is what stops it                                                  |

These need no agent but Claude Code, and can land before [Models: Steps](#steps) step 1. Models steps 3 to 5 then add Pi, Codex, and agy, one profile each, which Phase 5 delivers.

## Phases

| Phase            | Delivers                                                                                                                                                                                                                                                                                                                        | Done when                                                                                                                                                                                                                                           |
| ---------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| **Foundations**  | `AGENTS.md`, `.gitattributes`, the writing style, and `just` recipes for formatting, Markdown lint, and spelling. Recipes for `cargo fmt`, `clippy`, and the tests come with the crate, and the mods' test and type-check recipes with the first mod. CI runs them on each pull request                                         | `just verify` passes locally, and CI passes on a pull request                                                                                                                                                                                       |
| **0. Spikes**    | Answers to the open questions; a hello mod that renders `heelr status --json` for the focused space                                                                                                                                                                                                                             | The mod passes `herdr-app check` and shows live data from the Linux side                                                                                                                                                                            |
| **1. Drover**    | CLI skeleton, state, templates, `up`, `run start/status/deliver`, watcher, news, the `heelr` panel, the progress report with the `artifact` and `file` publishers, `heelr demo` and `heelr demo end`, the fake agent and `heelr demo --fake`                                                                                    | One space runs a drover and two workers, survives a drover restart without losing them, and its artifact updates as they move                                                                                                                       |
| **2. Review**    | The review engine, the reviewer and its verifier, stage 1 of the review surface, delivery through the inbox                                                                                                                                                                                                                     | A two-round review of a worker's diff completes without leaving Herdr, including a stopped worker                                                                                                                                                   |
| **3. PR review** | Reavr: the provider interface, the `fake`, Azure DevOps, and GitHub providers, `reavr demo` on the `fake` provider, the `reavr` pane and panel mods, pending comments and publishing, agent findings from Heelr's engine, and the hand-over from a run. Before them, the leak check that keeps work data out of this repository | A real Azure DevOps PR and a real GitHub PR are each reviewed, and their comments and vote published from the `reavr` mod. A run's pull request hands over, and a routed comment reaches its worker. A word from the local deny list fails a commit |
| **4. Route**     | `route.md` and `heelr route`, `heelr run start --step`, session open, branch health, checks, `heelr pr open` with `reavr create`: [Building the route](#building-the-route)                                                                                                                                                     | A piece of work goes from first prompt to an open PR with the engineer only answering selectors                                                                                                                                                     |
| **5. Share**     | Review surface stages 2 and 3, layout, `RECIPE.md` and previews, Claude Code plugin, Claude Code mod, [agent profiles](#agent-profiles) for Pi, Codex, and agy, heelr.dev                                                                                                                                                       | A colleague installs it from one line and completes a review                                                                                                                                                                                        |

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

The integration tests run on Linux alone: [CLI integration tests](docs/testing.md#cli-integration-tests). `just verify` runs the same locally. To chase a failure that shows only on Windows, `just verify-windows` builds the tests on Linux with mingw-w64 and runs them on Windows through `hc`, so Windows needs no Rust toolchain. macOS joins when someone can test on it.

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

[docs/hosts.md](docs/hosts.md) lists every signal Heelr reads from `hc` for a terminal, with what Heelr uses it for, where the code reads it, and what Heelr does without it. A second host is measured against that list. It also lists [what Heelr waits on from Herdr](docs/hosts.md#what-heelr-waits-on-from-herdr).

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
- **Work sent to a ready run:** a submission that sends the worker anything besides a request for changes, a follow-up sent with `--now`, and findings `heelr review more` hands back make the run's news `work-sent`, which the drover is sent, while the run's last news says it waits on the engineer. It's a kind of its own, and not `working-again` with a detail: `working-again` is a status `hc` reported, and `work-sent` is what the engineer did, which comes before any status and says nothing of whether the worker took it. The drover is sent every `work-sent`, and only the kind decides that. The worker's turn on the work then makes news when it ends, and a turn that leaves the work as delivered makes the run's earlier news again, so the drover hears the run is ready again. A question sent with `heelr review ask` is no `work-sent`, and its turn keeps the hold. Decided on 2026-12-13, after the drover told the engineer to send a finding back that a `comment` submission had already sent.
- **Ending a run:** an approval accepts a run's work, and doesn't end the run. When the engineer says the work was accepted, merged, or dropped, the drover runs `heelr run done <name>`, which records `done` news and then ends the worker's terminal. The watcher reads that news when the terminal ends, so it makes no `failed` news, and `heelr clean` treats the run as over. It refuses a run with uncommitted changes, and removes no worktree or branch unless the engineer asks the drover to add `--worktree`, which refuses work that isn't committed or pushed: [the drover as built](docs/drover.md#the-drover). Decided on 2026-12-09, after two merged runs sat in the inbox as `failed` because the drover had ended their workers with `hc kill`.
  - **Once Reavr is installed, a run ends when its pull request merges.** Work the engineer accepts for a pull request keeps its run, which waits for its pull request, and goes `in PR` when `heelr pr link` links it. The drover runs `heelr run done` on `pr-merged`, or on `pr-closed` once the engineer agrees, as [The hand-over](#the-hand-over) says. Dropped work still ends at once, and without Reavr the rule stays as it is above. Phase 3's step 6 changes the drover template. Decided by the engineer on 2026-12-12, so a run ended on acceptance doesn't make its own pull request someone else's.
- **A done run stays an hour:** `heelr clean` keeps a run for an hour after `heelr run done` records its `done` news, so the `heelr` panel can close the run's review tab before the news goes. The panel acts on that news, and keeps what it acted on in the app's storage, which the CLI can't read. `hc` has no command for the app's tabs, so the CLI can't close the tab itself. The panel looks every 5 seconds while the app runs, and the hour also covers an app that was closed and opened again. After the hour, `heelr clean` and `clean.auto` remove the run as before. Decided on 2026-12-09, after the drover ran `heelr clean --yes` seconds after `heelr run done` on four runs, and the `review role-check` tab stayed open.
- **A done run's terminal says so:** `heelr run done` labels the run's worker terminals `heelr.done`: the live one before it ends it, and each one in the space that had already ended. A watcher that starts makes no news of a finished terminal that carries the label, and a watcher that hears the label stops following the terminal. `hc` lists a finished terminal for a day, and `heelr clean` can remove the run's `done` news in that time, so the news alone can't tell a new watcher the run is over. The logs and the times can't either: `heelr clean` also removes a run whose worker failed while no watcher ran, and that run's terminal also ended before the watcher started. The label goes with the terminal. `hc label` sets a label on a finished terminal and sends a `labels` event, read from herdr-core at `659a754` and tried on `hc` 0.1.23. Heelr removes no terminal: `hc` drops it after a day, and the engineer might still read it: [the drover as built](docs/drover.md#the-drover). Decided on 2026-12-09, after a watcher that `heelr up` started made `failed` news, "exited with code 129", of three runs that were done and cleaned up. Their workers had ended hours before `heelr run done`, so the engineer extended the label to a terminal that had already ended. Since 2026-12-10 `heelr down --drover` also labels the drover `heelr.done` before it ends it, so a watcher that starts later makes no `drover-ended` news of that end.
- **The CLI starts a missing watcher:** `heelr status`, `heelr run status`, `heelr run deliver`, and `heelr up` start a space's watcher when its drover or any of its herd is live and its watcher isn't. So `heelr status`, which only read before, can start a terminal. herdr-core has no restart policy or exit hook, the drover can't notice because the watcher is what tells it, and the panel runs `heelr status` at each refresh, so the CLI notices within seconds and stays the one writer of state. It pushes, merges, and removes nothing, so the engineer still sets the pace. `heelr status` prints a line when it starts one, and `heelr down` holds the watcher down until `heelr up`. Decided on 2026-12-09 from the `watch-restart` findings: [the drover as built](docs/drover.md#the-drover). On 2026-12-10 the engineer extended it to a herd whose drover is lost, so the herd's news is still recorded for the next drover, and decided that a missing watcher isn't the sign of a lost drover: [heelr#76](https://github.com/si618/heelr/issues/76).
- **A lost drover reaches the engineer both ways:** when the drover's terminal ends, the watcher writes how it ended and records `drover-ended` news, which the next drover is sent. A watcher that starts records that news for a drover that ended before it, unless the drover carries `heelr.done`: `heelr down --drover` sets that label, because the engineer ended that drover on purpose. While the herd lives with no drover, the inbox lists `no drover` first, so `heelr status`, `heelr inbox`, and the panel say so. News is what the watcher sends the drover, and a lost drover can't take it, so the inbox is what tells the engineer. Decided on 2026-12-10, from [heelr#76](https://github.com/si618/heelr/issues/76): [the drover as built](docs/drover.md#the-drover).
- **The CLI ends a watcher it judges stuck:** a watcher can be live and do nothing, such as one waiting on a call that never answers, and the drover can't tell, because the watcher is what tells it. So the watcher records the time after each call to `hc` and at each event it reads, and `hc events` sends a heartbeat every 15 seconds. A command that finds every live watcher without a record for 90 seconds ends them through `hc` and starts another, under the lock and the name rule that keep one watcher a space. A working watcher records more often: each call ends within 30 seconds, or 75 for a template's start, a silent stream ends after 45 seconds, and a wait to follow again is at most 30 seconds. So a slow core, and the backoff after a core restarts, don't make a working watcher look stuck. The time counts from a watcher's start until it has a record of its own. Ending a stuck watcher loses nothing, because a new one catches up from the logs, and a reviewer a failed start left is taken on in place of a second. Decided on 2026-12-10: [the drover as built](docs/drover.md#the-drover).
- **News waits for the engineer's draft:** `hc` holds a line for the drover while the engineer has an unfinished draft there, and the watcher leaves it with `hc` and works on. `hc` gives up the hold once `draft_wait` has passed since the last key, and reports no draft, so Heelr can't hold the news itself without reading the screen, which Principle 5 rules out. So the engineer sets `draft_wait = 1800` in herdr-core's settings, and `heelr doctor` warns when it's shorter. The cost is that a draft left in any terminal holds every `hc send` and parent note to it for up to half an hour. Decided on 2026-12-15, after news was submitted with a half-typed message: [heelr#107](https://github.com/si618/heelr/issues/107). [docs/hosts.md](docs/hosts.md#what-heelr-waits-on-from-herdr) says what to look for in Herdr that would replace the setting.
- **A session's tokens:** the reader adds to a session's `assistant` lines what each Claude Code process's last `cost-state` line counts beyond them, and keeps that apart as `unrecorded`. The last `cost-state` line alone would count too little for a resumed session, which starts again from 0, and a running one, whose lines after it aren't in it. The `assistant` lines alone miss requests that have no line: the two differed in 383 of 458 recent records: [Tokens and cost](#tokens-and-cost). Decided on 2026-12-11.
- **Reviewers:** every run is read by the reviewers its space's playbook names before the engineer looks, and the `default` playbook names `security`, `adversary`, and `standards`. A Markdown file says what each reads for: [Reviewers as files](#reviewers-as-files). A worker fixes what it must before the engineer looks, which `review.fix` turns off. A fresh reviewer reads each brief before its run starts, which `review.briefs` turns off. Decided on 2026-12-05.
- **Where a pull request is reviewed:** someone else's pull request, or one for other work, gets a space and a worktree of its own. The pull request a space's own work produced is reviewed in that space: [PR review](#pr-review).
- **Reavr and Heelr:** Reavr owns the providers, the pull request's state, pending comments, publishing, and the `reavr` mods. Heelr keeps the review engine and every run, and Reavr finds agent findings with Heelr's rounds. The two call each other's CLI, and each writes only its own state: [Reavr and Heelr](#reavr-and-heelr). Decided on 2026-12-10.
- **A space's own pull request:** a reviewer's comment reaches the worker only when the engineer routes it, as a submission. A worker that has ended is started again as for a round, and the local review and the pull request stay two panes: [A space's own pull request](#a-spaces-own-pull-request). Decided on 2026-12-10.
- **The hand-over:** whatever opens a run's pull request links it to the run by a key, and nothing else moves. The run leaves the inbox as `in PR` until Reavr reports comments, a merge, or a close: [The hand-over](#the-hand-over). Decided on 2026-12-10.
- **Work data:** nothing from the engineer's employer reaches this repository. It lives in state folders, tests use invented names, `just leaks` and the git hooks fail on a leak, and Reavr refuses another repository's pull request in a public one: [Work data](#work-data). Decided on 2026-12-10.
- **Reavr's own settings and debug:** Reavr's panel has `Reavr Debug` and `Reavr Settings` at its foot, as Heelr's has `Heelr Debug` and `Heelr Settings`. The deny list's public repositories are the engineer's list there, never a repository's word. The foot is drawn as icons with tooltips, as Heelr's is. Decided on 2026-12-11, the foot's names on 2026-12-12, and its icons and names on 2026-12-13: [Reavr's settings and debug](#reavrs-settings-and-debug).
- **Reavr's panel under Heelr's:** the `reavr` panel stays a panel of its own, and sits under the `heelr` panel in the same dock, split top and bottom. Heelr's shows one space, and Reavr's shows every repository's pull requests, with or without a drover: [Reavr's settings and debug](#reavrs-settings-and-debug). Decided by the engineer on 2026-12-12.
- **Reconciling Phase 4 with Reavr:** the drover's proposal of 2026-12-12, which the engineer reviews in its pull request. It fits the route's design of 2026-12-11 to Reavr owning the providers and the hand-over:
  - **Where a run's pull request is recorded:** by its key in `worktrees.jsonl` alone, which `heelr pr link` writes, and Heelr has no `pull-requests.jsonl`: [Opening a pull request](#opening-a-pull-request).
  - **A tree for a run with no approval:** `heelr route accept <id>` writes the step's `approved:` line and keeps the run live: [How a marker follows its run](#how-a-marker-follows-its-run).
  - **Heelr's provider calls:** `reavr find` finds a pull request by its head, `reavr create` opens it, `reavr show` gives its state as last fetched, and the base branch is git's `origin/HEAD`: [What a provider gives the route](#what-a-provider-gives-the-route).
  - **Azure DevOps in Phase 4:** `heelr pr open` opens a pull request on each provider Reavr has, and `reavr create` links Azure DevOps work items: [How the providers compare](#how-the-providers-compare).
  - **News of a merge or a failed check:** Reavr reports it through `heelr pr status` when its mod fetches, and Heelr reads no provider on a schedule: [Checks](#checks).
  - **Who writes the title and the description:** the drover, by the repository's conventions, with Heelr's text from the route as the fallback: [Opening a pull request](#opening-a-pull-request).
  - **A step's marker for a run in a pull request:** `pr-merged` makes it `[DONE]`, and the other `pr-*` news leave the marker the run's other news gave: [How a marker follows its run](#how-a-marker-follows-its-run).
- **Matching a run's pull request:** on the head's repository and branch both, by the provider's repository id and the remote the branch is pushed to: [The hand-over](#the-hand-over). Decided on 2026-12-11.
- **Providers without MCP:** Reavr reaches Azure DevOps through REST 7.1 and GitHub through `gh`, and never through an MCP server: [Providers](#providers). Decided by the engineer on 2026-12-12.
- **Agent profiles:** decided by the engineer on 2026-12-13, from [Agent findings](docs/findings.md#agent-findings):
  - **The order of agents:** Claude Code, then Pi, then Codex, then agy. Pi costs least to add and reaches other vendors' models, so it replaces Codex in Models step 3: [The order of agents](#the-order-of-agents).
  - **How a terminal starts its agent:** `heelr start`, with one template for each role and the profiles held by Heelr. Templates rendered for each agent were rejected, because they multiply the templates and write each agent's limits into Herdr's format, where an edit drifts from the profile: [How a terminal starts its agent](#how-a-terminal-starts-its-agent).
  - **Codex's denies:** Codex's sandbox has no network, so a worker's `git push` and `gh pr` fail, and Models step 4 tests it. A rule file applies to every Codex session or sits where the worker can change it: [Limits a role can't override](#limits-a-role-cant-override).
  - **An agent with no usage record is allowed,** shown as `not recorded`, with a `heelr doctor` warning. agy has no record Heelr can read: [An agent with no usage record](#an-agent-with-no-usage-record).
- **A reflection only suggests:** a reflector reads what the space's agents learned and records suggestions, each with a target and what it cites. Heelr posts nothing and starts no run from one, and the engineer decides what becomes an issue or a run: [docs/learnings.md: The reflector](docs/learnings.md#the-reflector). Decided by the engineer on 2026-12-10.
  - **`heelr down` starts one by default,** which Principle 3 allows for, and `reflect.on_down` turns it off. Decided by the engineer on 2026-12-10. No `heelr.json` sets it, because the engineer pays for the session.
  - **A suggestion isn't verified.** A verifier is a session for each suggestion, and the engineer reads every one anyway. Decided by the engineer on 2026-12-15.
  - **Learnings aren't a memory.** The plan has no store that an agent reads when it starts. Learnings stay in their space and are read once, by a reflection. What should last goes into the repository's own files or an issue, and the engineer puts it there.
  - **Recording is built in, for now.** `learn.record`, on by default, might be a setting later. Turning it off saves tokens only if the `heelr learn` line moves out of the templates and into the task Heelr writes when it starts an agent, because a template's text is read whatever a setting says. Decided by the engineer on 2026-12-12.
- **Playbooks:** the engineer chooses how a drover moves work for each space, and Heelr ships three playbooks to explore. A playbook guides the drover, and the CLI still enforces the checks and the review: [Playbooks](#playbooks). Decided on 2026-12-04.
- **The repository's conventions first:** by default, the herd works by the repository's instruction files, such as `AGENTS.md`, and its `REVIEW.md` and `DESIGN.md`. A playbook is for exploring, and what works belongs in the repository's own files: [The repository's conventions first](#the-repositorys-conventions-first). Decided on 2026-12-08.
- **Where actions go:** a view's actions are at its top, and the foot holds a few exceptions that each have a reason, such as settings. The app and heelr.dev share one `DESIGN.md`: [Design](#design). Decided on 2026-12-02.
- **The panel's news was at its foot until 2026-12-09:** the `heelr` panel drew the news as a row above `Logs`, closed until a click, with how many pieces it held and `clean up` on the row. Nearly all the news that waits on the engineer is in the inbox too: a failed run with no terminal for a day, and a run whose review ended until its verdict. The herd shows each live terminal, so the rest is history, which `DESIGN.md` puts at the foot. Open, its rows scroll in a box of their own, at most 220 px and a fifth of the panel tall. Decided on 2026-12-09, because the news took the space under a short herd and rarely held what the open terminals didn't.
- **The news and `Logs` are in a debug dialog:** from left to right, the panel's foot is `Heelr Clean up`, a broom, while there's something to clean up, then `Heelr Debug`, then `Heelr Settings` at the right edge. Each is an icon alone at the right of the panel's bottom edge, named in a tooltip. The engineer put `Heelr Settings` first on 2026-12-09. On 2026-12-13 the engineer made four decisions. The foot is drawn as icons, to match how Herdr 0.1.19 draws `Settings` under its spaces. The order is reversed, so `Heelr Settings` is at the right edge, where Herdr's `Settings` is. `Debug` and `Clean up` are renamed `Heelr Debug` and `Heelr Clean up`, to match `Heelr Settings`. Reavr's foot follows all three. `Heelr Debug` opens the `heelr-debug` dialog, laid out as Heelr Settings is. It shows an overview of the space's state, which `heelr state` prints, the news, the watcher's log, and the files of the state folder: [docs/debug.md](docs/debug.md). On 2026-12-10 the engineer named its sections `Overview`, `News`, `Logs`, and `State`, in that order, so the dialog opens on the overview and the state folder's files are under `State`. The engineer chose this on 2026-12-09, so the panel holds what waits on them and the herd, and what answers why something happened is in one place.
- **What an agent can get past:** an agent runs as the engineer's user, so it can write any file the engineer can, read the provider token, and forge any record a file-based guard keeps. Heelr's and Reavr's guards stop a mistake and an agent following text from a pull request, and make a deliberate change visible as news. They don't stop an agent set on getting past them, and the plan doesn't try to. A review finding that only restates this limit is answered `--wontfix` with a link here. Decided by the engineer on 2026-12-11, as an accepted risk. Two of the guards on a review's rules are among what it can get past. A worker that moved `main` sets the rules of a later run started from it, because the start commit Heelr records is the drover's `HEAD`. And a worker can append a record to `worktrees.jsonl` that names a commit of its own: [docs/review.md: The rules come from the base](docs/review.md#the-rules-come-from-the-base). The engineer accepted both on 2026-12-17: anything on the file system can be changed, so hardening these two against an agent that writes files on purpose would cost more than it stops.
- **No file-system notification:** the watcher learns of a write to the state folder from a label the writing command sets, and the mods from `heelr … --json`, so nothing watches the state folder. Notification works differently on each platform: inotify on Linux, `ReadDirectoryChangesW` on Windows, and FSEvents on macOS. inotify doesn't see a change Windows makes under `/mnt/c`, where `HEELR_STATE` can point. Heelr writes a whole file to a temporary name and renames it over the old one, so a watch has to be on the folder. Each platform's queue can drop or merge events under load, so a reader rereads everything anyway, and the heartbeat stays. The app's `watchFolder` sees only the app's own machine, and a space on an `hc` machine keeps its state on that machine. A mod that watched the folder would also read behind the CLI, which owns state. Decided on 2026-12-10.

## Decisions wanted

[Tokens and cost](#tokens-and-cost) and [Models](#models) each list the decisions they wait on, and [DESIGN.md: Not decided yet](DESIGN.md#not-decided-yet) lists the design's. The rest are here, by area. Link to a decision by its heading, which stays when another decision closes.

### Reviews and pull requests

#### A baseline in a child worktree

Rounds start from `--base` or the commit the branch started from. The [One engine](#one-engine) table plans a session baseline recorded at `SessionStart`, which isn't built. In a child worktree, a new session would record a new baseline and leave out the branch's earlier commits. Open: whether a review should ever start from a session and not from the branch.

#### CI's copy of the deny list

CI can't read the engineer's deny list, so it runs the patterns alone: [Work data](#work-data). The options:

- **No list in CI:** the hooks and `just verify` on the engineer's machine are the only check of real names. A commit made on a machine without the list, or with `--no-verify`, reaches the pull request unchecked by name.
- **A repository secret, `LEAK_DENY_LIST`, read only by main's code, recommended:** the `check` job never sees the secret. A pull request from a branch here runs that branch's own `scripts/leaks.mjs` and `checks.yml`, and a changed script could print the list past GitHub's masking, split or encoded. A separate workflow, `leaks-deny.yml`, runs on `pull_request_target`, which runs `main`'s copy of the workflow. It checks out `main` for `scripts/leaks.mjs` and the pull request's head into another folder as data, runs nothing from the head, and gives the script, which has no dependencies, the secret as `HEELR_DENY_LIST`. A change to the script or to the workflow takes effect only once it merges to `main`. `pull_request_target` gives secrets to a pull request from a fork too, so the job runs only when `github.event.pull_request.head.repo.full_name` equals `github.repository`, and skips a fork's. Otherwise anyone could open a pull request of guessed names, one a line, and read from the log which ones matched. A fork's author has no work data, so the skip loses nothing. This job prints only whether the check passed or failed, with no file, line, or entry. A file name would let a branch here put each guess in a file of its own and learn the list from the names that fail. The engineer finds the match with `just leaks`. `reavr deny export` prints the words `just leaks` reads, `deny/words.txt` without the entries `deny/allow.txt` dismissed. It reads `deny/dismissed.jsonl` as the hooks do, and refuses while an entry in `allow.txt` has no record, or a latest record that isn't an `add`, naming it as the engineer's to confirm. An entry deleted from `allow.txt` by hand and appended again keeps its old `add` as the latest record, so it passes, the gap that [Work data: Withdraw with the command, not by hand](#work-data) names. It refuses a terminal that carries `heelr.role`, as `reavr deny dismiss` does. The engineer copies that into the secret when the list grows and after each dismissal or withdrawal, and nothing does that for them. When the job fails and `just leaks` passes, the secret is older than the local lists, and copying it again clears the failure.
- **Hashes of the words in the repository:** ruled out. An organisation's name is short and can be guessed, and a public hash confirms a guess.

#### Azure DevOps Server

Reavr sends a token only to `dev.azure.com` and `*.visualstudio.com`, so a server on premises isn't reached, and its remotes stay unresolved. Decide it when the engineer needs one. It would take:

- **A provider host the engineer adds,** which is exactly what a review found unsafe on 2026-12-11: a setting a worker can write would choose where the token goes. So the host can't come from a setting alone. One answer is a host given on the command line of `reavr` each time, or kept where an agent's harness can't write and confirmed by the engineer in a way a file can't fake.
- **The server's own sign-in,** which isn't `az account get-access-token`, and the REST versions the server supports, which lag the service.
- **The patterns of the leak check,** which name only the service's hosts, so the server's host goes in the local deny list.

#### A token from `az` on Windows

On Windows the Azure CLI is `az.cmd`, a batch file, and Rust's `Command` runs a batch file only through `cmd.exe`. `AGENTS.md` says Rust code never calls a shell, and [Platforms](#platforms) says the CLI calls provider tools directly. Decide it before Phase 3's step 3 signs in on Windows. The options:

- **Accept `cmd.exe` for the one token call, recommended:** Reavr runs `az account get-access-token` with fixed arguments and no text from a pull request, so `cmd.exe` parses nothing a pull request wrote. The exception stays in the one module that runs `az`.
- **Run the Azure CLI's own Python:** `az.cmd` starts the `python.exe` the installer bundles. Reavr would call it directly, through a path the installer chooses and can change in a release.

#### Recording from a provider

[Work data](#work-data) records nothing from a real organisation, so the Azure DevOps provider's fixtures are written by hand from the REST reference. A hand-written response can miss a field or a shape a real one has. The options:

- **Hand-written only, recommended for Phase 3:** the provider is tested on what the reference documents, and a shape it misses is found by using Reavr, then written into a fixture by hand.
- **Recorded from an organisation made for fixtures:** the engineer makes an Azure DevOps organisation and project with invented names on the allow list, and `reavr record` refuses any other. Its comments and diffs are written for the fixtures, so nothing in them is work data. It costs an organisation to keep, and a test of the recorder's refusal.

#### Where Reavr's panel goes when it's installed

The `reavr` panel sits under the `heelr` panel in the same dock: [Reavr's settings and debug](#reavrs-settings-and-debug). Open: whether Reavr places it there when it's first installed, or adds it as a tab for the engineer to drag under Heelr's. Nobody has yet checked that the right dock splits top and bottom in practice. Check it in a test window once the `reavr` panel exists.

#### Reading a pull request without a review

For someone else's pull request, `reavr open` always starts a space, a worktree, and a round. The question is whether it shows such a pull request in the `reavr` pane alone, and starts them only when the engineer asks. A space's own pull request isn't part of it: the hand-over links it to its run and opens it in that space, as [The hand-over](#the-hand-over) says.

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
2. **The provider's checks,** such as GitHub's, read after the pull request opens. Reavr would report a failed check through `heelr pr status` when its mod fetches, as it reports a merge, which [Compared with firstmate](docs/comparisons.md#firstmate) also asks for.
3. **Branch health alone.** `heelr run deliver` already runs the checks, but a branch with several runs isn't checked as one before it's opened.

#### Who confirms a pull request

1. **Recommended: the drover runs `heelr pr open --yes`** after the engineer chooses it in a selector, so Phase 4's done-when holds: the engineer only answers selectors. Only the drover's template stops a drover that runs it unasked. [Rules an agent can't override](#rules-an-agent-cant-override) denies the agent's own `git push` and `gh pr`, and `heelr pr open` runs those itself, so a deny rule would have to name `heelr pr open --yes`, which also stops the drover when the engineer chose it.
2. **`--yes` is the engineer's alone,** refused in any terminal with a role, as `heelr review submit` is. The engineer types it, or a panel action runs it.

#### A pull request for the space's own branch

`heelr pr link` records a pull request's key on a recorded worktree, and a space's own branch, in the space's folder, has no worktree record. So nothing holds the key of the pull request `heelr pr open` opens for it with no run, and branch health can't read that pull request's state.

#### Steps from a playbook's stages

1. **Recommended: a step names its stage:** [Steps from a playbook](#steps-from-a-playbook).
2. **`heelr route set --from-playbook`** adds a step for each stage. A stage that makes several runs then needs its step split by hand.
3. **Nothing in Phase 4,** and the drover keeps the stage in its conversation, as it does today.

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

A reboot ends every terminal, and nothing says which runs could resume. The proposal: `heelr up` lists each run that has a brief and no terminal, and resumes one only when the engineer says so, with the session from [How Heelr learns a session](#how-heelr-learns-a-session). From [Compared with OpenRig](docs/comparisons.md#openrig). Pi and Codex also tell `hc` how to resume them through OSC 7577, which herdr-core reads, so a terminal `hc` keeps could take its agent up again: [Agent findings](docs/findings.md#agent-findings). Codex does it on Unix alone, and whether Claude Code or agy does isn't known.

#### A step's owner

`heelr run start` names no step, so the route can't say which run is doing one. Designed for Phase 4 on 2026-12-11: [A step's run](#a-steps-run), with the marker from [How a marker follows its run](#how-a-marker-follows-its-run). Open: [Where a marker comes from](#where-a-marker-comes-from) and [Whether next moves on its own](#whether-next-moves-on-its-own). From [Compared with OpenRig](docs/comparisons.md#openrig).

#### A run that delivers a report

A run's result is its diff, so a run that investigates and changes no file has nowhere to put what it found. `heelr run deliver --report <file>` could hand in a file as the run's result, with no round, and the inbox would open it. A report could recommend a change, and wouldn't start one. From [Compared with firstmate](docs/comparisons.md#firstmate). Until then a run delivered with no change is ready with no review, and the panel offers no `review` link for it, since 2026-12-17: [heelr#82](https://github.com/si618/heelr/issues/82).

#### A limit on the herd

Nothing caps the agents a space runs, and a review round starts four or more. The proposal is a count in the settings that `heelr run start` refuses to pass, naming the runs that hold the places. Whether reviewers and verifiers count is open. From [Compared with firstmate](docs/comparisons.md#firstmate).

#### A setup command for a run's worktree

A new worktree has none of the repository's installed tools, such as `node_modules/`, so each worker installs them before it can run the checks, if its brief or the repository's `AGENTS.md` says to. The proposal is a `setup` command in `heelr.json` that `heelr run start --worktree` runs in the new worktree before the worker starts, and a run that fails it doesn't start. Open: whether Heelr asks the engineer before it runs a command that's new or changed, as cockpit does, when `heelr run deliver` already runs the checks the same file names. From [Compared with cockpit](docs/comparisons.md#cockpit).

#### Removing declined work

Heelr refuses to remove a worktree with work that isn't pushed, and nothing is pushed without the engineer. So Heelr can't remove a branch the engineer declined in its review. A removal that the engineer confirms discards the work is one answer. `heelr run done` ends a declined run, and leaves its worktree and branch as they are. `heelr run done --worktree` refuses a branch with commits no remote holds, unless a remote branch holds its whole change, as after a squash merge. A declined branch's change is on no remote branch, so it doesn't remove declined work either, even after the remote copy of the branch is deleted.

#### Cleaning up after a closed space

`heelr clean` treats a space as closed when no terminal carries its label: [Cleaning up](docs/cleaning-up.md#cleaning-up). Two things are open:

- The rule can't tell a closed space from one whose terminals a reboot ended, so `clean.auto` waits `news.days` before it removes one. Reading the app's `herdr-app` document would be exact, and `hc` has no command that reads it.
- Heelr finds a round's refs only from a folder above the worktree's, so the refs of a worktree outside its repository's folder stay.

### Agents and sessions

#### How Heelr learns a session

Each template asks `heelr session` for `--session-id <id>`, and Heelr records the id. The id goes stale at the first `/clear`, which starts a new session that nothing reports. A `SessionStart` hook receives the new id and its record's path. It could come with the Phase 5 plugin, or with `--settings` on each template's command, which isn't tested. [Resuming after a reboot](#resuming-after-a-reboot) and [Tokens and cost](#tokens-and-cost) depend on the answer.

Codex and agy can't take an id up front, so Heelr learns theirs too. Recommended: Codex's from `CODEX_THREAD_ID` at the agent's first `heelr` command, once Models step 4 shows the variable is set, and from a `SessionStart` hook only if it isn't. For agy, wait for a documented id or hook. The same command that records a learnt id also records the session a `/clear` or a `/new` starts: [Learning a session Heelr can't choose](#learning-a-session-heelr-cant-choose).

#### Rules an agent can't override

Install the worker and drover templates with the agent's own deny rules for `git push`, `gh pr`, and `az repos pr`, and have `heelr doctor` check them. Today the rule is a line of prose in the worker's template. From [Compared with OpenRig](docs/comparisons.md#openrig). Since 2026-12-13 the rules are one list in Heelr that each [agent profile](#agent-profiles) renders, Codex relies on its sandbox having no network, and `heelr start` passes them, so no template holds them: [Limits a role can't override](#limits-a-role-cant-override).

Give every agent template a rule that denies reads of Reavr's state and config folders too: `heelr-worker.md`, `heelr-reviewer.md`, `heelr-verifier.md`, and `heelr-drover.md`. Have `heelr doctor` check each. Until then an agent can read `repos.jsonl`'s remote URLs and what Reavr fetched, as [Reavr's doctor](#reavrs-doctor) and [Work data](#work-data) say. An agent reads a pull request through `reavr`, so the rule denies the folders to the agent's own tools and leaves the `reavr` command able to read them. Which of each harness's rules do that is to be confirmed against its documentation, as the write denies in [Work data](#work-data) are.

Decide too whether the worker and reviewer templates turn on Claude Code's sandbox, so its write denies on Reavr's folders stop every shell command and not only the ones Claude Code recognises. The sandbox lets a command write only the worktree and the temporary folder unless `sandbox.filesystem.allowWrite` names more, so it would have to name Heelr's state folder, the clone's git folder, and each tool's cache. It runs on Linux, macOS, and WSL2, and not on Windows: [docs/leaks.md: Agents](docs/leaks.md#agents).

#### An effort for each role

[Models](#models) designs an agent and a model for each role, and no effort. firstmate passes an effort beside the agent and the model to each worker it starts. From [Compared with firstmate](docs/comparisons.md#firstmate).

Recommended: a separate `efforts.<role>` key, with the same roles and order of sources as `models.<role>`, and not a suffix on the model value, which already holds `/` and, for Pi, `:`. Heelr passes it through the profile's `effort` argument, and refuses a level that isn't in the profile's `effort_levels`. It's [Models: Steps](#steps) step 6.

#### Profiles in the binary or in files

Where Heelr keeps an [agent profile](#agent-profiles). Recommended: both. Heelr builds in a profile for each agent it supports, and a file `agents/<name>.toml` in Heelr's config folder replaces the built-in one of that name whole, as the planned `prices.json` is replaced. A profile only in the binary makes an engineer wait for a release to fix an argument an agent renamed. A profile only in files makes every install carry files that drift from the code that reads them.

#### Who decides a start-up trust dialog

Pi, Codex, and agy each ask whether to trust a folder when they start in one they haven't seen, and the agent waits, reporting `blocked`. Every worktree Heelr makes is new to them. Recommended: Heelr decides for the folders it made. A reading role starts with the profile's `trust` argument that loads no project code, such as Pi's `--no-approve`. A worker in a worktree Heelr made gets its agent's trust for that folder alone, once that's shown to be possible: Codex's waits on [Codex's rules and trust in a worktree](#codexs-rules-and-trust-in-a-worktree). Elsewhere the agent's own dialog stays, and its `blocked` status reaches the inbox.

#### An agent older than its profile

Each profile names the first version that reports OSC 7501. Recommended: `heelr doctor` warns of an agent below it, and `heelr up` and `heelr run start` refuse the role, because an agent that doesn't report status can't take part.

#### TypeScript for Pi

Pi has no permission system, so its limits come from an extension. Recommended: Heelr ships one file, `pi-guard.ts`, which reads the role's lists. In every role it blocks a `bash` call on the deny list, and a call of Pi's write or edit tool on a denied path: `agents/`, the two settings files, or Reavr's two folders. In a reading role it also blocks any call that isn't on the allow list, so the drover and a worker can still build and test. It's built into the binary, and `heelr start` writes it for each Pi terminal and passes it with `-e`, so an edit to a copy lasts until the next start at most: [What a profile holds](#what-a-profile-holds). Heelr installs nothing in Pi's folders, so the engineer's other Pi sessions don't load it. It's the one part of Heelr in another language than Rust and the mods' JavaScript, and [Language](#language) would say so.

#### Codex's rules and trust in a worktree

[Models: Steps](#steps) step 4 tests these before Codex's profile is built. The Codex documentation, read on 2026-12-13, has Codex load `.codex/rules/` from a trusted project's root. It doesn't say three things:

- **Whether a worktree is a project root,** when its `.git` is a file that names the repository's git folder.
- **Whether trust is kept for each path,** so that trusting one worktree trusts no other.
- **Whether `-c` can set trust for one run,** as `-c projects."<folder>".trust_level="trusted"`, which would leave the engineer's `config.toml` unchanged.

Two more follow from them:

- **A rule in each worktree:** recommended against. The worker can edit, delete, or commit the file, and trusting the worktree loads the repository's own `.codex/` config and hooks too. Rules are also experimental in Codex.
- **A Codex reviewer's `heelr` commands:** `--sandbox read-only` stops `heelr review finding` writing to Heelr's state folder unless an `allow` rule runs it outside the sandbox, and that rule has the same question of where it loads from. Whether `heelr` reaches `hc`'s socket from inside the sandbox is untested too. Recommended: test the `allow` rule and the socket in step 4, and keep Codex out of the reading roles until one works.
- **The writing roles' folders:** whether `writable_roots` lets a Codex drover start a run with `--worktree`, and a worker run `heelr run status`, while the drover still can't write the git folder's `hooks/` or `config`. `git worktree add` can also write `packed-refs` at the git folder's root, which no folder in `{writable}` covers.
- **A worker's git folder parts:** whether a Codex worker's `{writable}` needs the same parts of the repository's git folder as the drover's, `refs/`, `objects/`, `logs/`, and its own `worktrees/<name>/`, to commit in a linked worktree, whose index, `HEAD`, and objects live in the repository's git folder. Recommended: yes, with `worktrees/<name>/` for its own worktree alone, and never `hooks/` or `config`. Step 4 tests that a Codex worker can commit in a worktree Heelr made, and Codex takes no writing role until it works.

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
