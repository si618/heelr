# Compared with other tools

What Heelr shares with other tools and methods for running coding agents, where it differs, and what it took from each. Each section says when its subject was read.

## OpenRig

[OpenRig](https://github.com/mvschwarz/openrig) runs a team of Claude Code and Codex agents as one rig: a TypeScript daemon with a SQLite store, a `rig` CLI, a terminal UI, and an MCP server, over tmux. A team is a YAML RigSpec of pods and members, booted with `rig up`. It can open its seats in Herdr, as `rig terminal open --provider herdr`, but its state and messages go through its own daemon and tmux. Read from its README, `ARCHITECTURE.md`, `ROADMAP.md`, the rig-spec reference, and the CLI reference at v0.7.21 on 2026-11-23.

### What Heelr has that OpenRig doesn't

- **Review.** OpenRig has no diff review, rounds, threads, verdicts, or pull request review. Its nearest feature is a shipped `code-review` team whose findings are messages. The local review and the PR review are what Heelr is for.
- **A gate before the engineer.** `heelr run deliver` runs the repository's checks and refuses on a failure. OpenRig's queue takes an `--evidence-ref`, and nothing runs it.
- **Status that's reported.** OpenRig reads status from Claude Code and Codex hooks, and also reads the pane: `rig capture`, and readiness checks in each runtime adapter. Heelr reads only `hc` status.
- **Windows.** OpenRig runs on macOS and Linux, and on Windows only through WSL2, where its tests don't run.
- **No background service.** OpenRig needs its daemon on port 7433. Heelr is a CLI and a watcher in a terminal.

### Gaps

Each gap is something OpenRig does that the plan doesn't cover. The ones marked as wanted are proposals, and [Decisions wanted](../PLAN.md#decisions-wanted) items 12 to 15 list them.

| Gap                                   | What OpenRig does                                                                                                                                  | Where Heelr stands                                                                                                                                   | Proposal                                                                                                                                                       |
| ------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Rules an agent can't override         | Each seat has a permission policy. `builtin:standard` asks a person before `create_pr`, `merge_or_release`, `force_push`, and destructive commands | "Never push, merge, or open a pull request" is a line in the worker's template. That's a rule in prose, which Principle 2 says belongs in code       | Wanted. Install the worker and drover templates with the agent's own deny rules for `git push`, `gh pr`, and `az repos pr`, and have `heelr doctor` check them |
| The agent for each role               | A member names its `runtime`, so the starter team pairs a Claude Code builder with a Codex reviewer                                                | Each template fixes `command: claude`. The setting that would change it has no design, and `review.template` depends on it                           | Wanted. Design the setting in [Decisions wanted](../PLAN.md#decisions-wanted) item 9 before Phase 2, so a different model can review                           |
| A reboot                              | `rig down --snapshot` and `rig up` restore each seat, and report each as resumed, fresh-primed, awaiting a decision, or failed                     | A drover restart keeps its herd, and `hc server restart` keeps its terminals. A reboot ends every terminal, and nothing says which runs could resume | Wanted. `heelr up` after a reboot lists each run with a brief and no terminal, and resumes it only when the engineer says so, with the session id from item 8  |
| Adopting an agent                     | `rig discover` and `rig adopt` bring a tmux session started by hand into a rig                                                                     | The watcher already follows a terminal labelled into the space, but only `hc label` does it, and the run has no brief                                | A small verb, `heelr run adopt <terminal> --brief <file>`, later                                                                                               |
| A step's owner                        | A queue item is claimed by a seat, handed off, and resolved with a reason                                                                          | `route.md` has markers and a `next` pointer, and `heelr run start` names no step. So the route can't say which run is doing a step                   | Wanted for Phase 4. `heelr run start --step <id>`, and the step's marker follows its run                                                                       |
| Context and cost                      | A status-line collector records each Claude seat's context fill and usage, and `rig usage cost` totals them                                        | "Not doing" excludes usage telemetry. The reviewer design starts four or more agents for each round, and the engineer can't see what that costs      | Planned, without a collector: [Tokens and cost](../PLAN.md#tokens-and-cost) reads each agent's own record. Context fill stays out                              |
| Reaching the engineer away from Herdr | A human gateway with Slack, quiet hours, and away modes                                                                                            | The web and mobile views under [Later](../PLAN.md#later) need reach from outside the machine, which item 11 leaves open                              | No change. OpenRig shows that pushing inbox items out needs a service, which is what item 11 decides                                                           |

### Left out on purpose

- **Agents messaging each other.** OpenRig has `rig send`, `rig broadcast`, and chatrooms between any seats. Heelr's workers talk only to the drover, through the CLI, because Principle 1 makes the drover the one point of contact.
- **Reading another agent's screen.** `rig capture` breaks Principle 5.
- **Holding a message while the engineer types.** OpenRig added a typing guard in 0.7.x. `hc send` already waits for a person's unfinished draft, for up to `draft_wait` seconds, so the watcher's news can't corrupt what the engineer is typing to the drover. Read from the herdr-core source at `300a455`.
- **Pools, watchdogs, and wake-ups.** OpenRig can scale a member from a pool and nudge idle seats on a timer. That's the autopilot loop that Principle 3 rules out.
- **A declarative team.** A RigSpec fixes the team before work starts. A drover picks its herd as the route needs it, so Heelr has no team file. The `review` settings in `heelr.json` are the only fixed part, and they cover only who reviews.

## The Elephant-Goldfish Model

[The Elephant-Goldfish Model](https://egm.dev/) names what this design depends on. An elephant is the assistant that holds the whole conversation. A goldfish is a fresh reader that has only the written document, and so reports what the document leaves out. The model reviews a plan before it's built, has the person decide what changes, and repeats until two rounds find nothing serious, or five rounds pass.

| The model                                        | Heelr                                                                                                                                                               |
| ------------------------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| The elephant drafts with the whole conversation  | The drover plans the route and writes each brief                                                                                                                    |
| The written plan is all a reviewer reads         | The brief is all a worker and a reviewer are given. Both are goldfish                                                                                               |
| Fresh reviewers report what's missing or unclear | Heelr's reviewers are fresh, and report defects in the code. A fresh reviewer also reads the brief before the run starts                                            |
| The person checks the findings and decides       | The engineer holds the gate. With `"fix": "worker"` a worker fixes what it must first, which the model leaves to the person. `"fix": "engineer"` is the model's way |
| Stops after two clean rounds, or five            | Stops at one clean round, or after three. `review.clean_rounds` and `review.rounds` set both, so `2` and `5` give the model's rule                                  |
| A drift report compares documents with the code  | Heelr has none. Branch health compares a branch with its upstream                                                                                                   |

The model shows one gap. A brief that a fresh reviewer can't follow is a brief a fresh worker can't follow, and Heelr finds that out only after the worker has built the wrong thing. So a brief gets a read of its own:

- **`heelr review start --brief <file>`** gives the brief to one fresh reviewer, with the repository's `AGENTS.md` and nothing else. It reports what a worker would have to guess: a term that isn't defined, a done-criterion that can't be checked, a file the brief names that doesn't exist.
- **Its findings go to the drover,** which wrote the brief and holds the context to fix it. They don't reach the engineer unless the drover can't answer one.
- **`heelr run start` runs it first, by default.** The worker starts when the read finds nothing the drover has to fix. A short read is one reviewer's turn. A brief that left something out costs a worker's run, and up to three rounds of three reviewers. `"briefs": false` under `review` turns it off, and `heelr run start --no-brief-review` skips it for one run, and the news records either.

Heelr doesn't embed the model's plugin. An engineer can use it beside Heelr to draft a route, and Heelr's reviewers follow the same rule for what comes after.

## Shepherdr

[Shepherdr](https://github.com/afogel/shepherdr) is a plugin for the terminal `herdr`. It runs the subagents a lead agent delegates to as panes the engineer can watch, resume, and take over, where they'd otherwise run inside the lead's own process. It's a Rust program, at version 0.1.0, for macOS, and its README states no licence.

`shepherdr dispatch` splits a pane, runs Claude Code, Codex, or Cursor's agent headless on a prompt it writes to a file, and reads the agent's result from a second file. With its `superpowers` overlays it's one pipeline: shape a specification, breadboard it, write a plan, and execute the plan with a fresh subagent for each task. Read from its README, `superpowers/README.md`, and `herdr-plugin.toml` at `a502f14` on 2026-12-03.

Shepherdr and Heelr start from the same wish: delegated work that's seen, and not hidden in one session. They differ in what they're built on and in where the work goes next. Shepherdr puts agents in the terminal `herdr`'s panes and hands each result back to the lead. Heelr runs agents with `hc` and takes each run through a review to the engineer.

### What Heelr has that Shepherdr doesn't

- **A review with a record.** Shepherdr's review is a second opinion: Codex reads the focused worktree's diff, or a plan, and its answer is text for the lead. It has no rounds, findings, verifier, threads, or verdict. The execute step keeps the review its stock workflow has, between tasks.
- **A gate before the engineer.** `heelr run deliver` runs the repository's checks and refuses on a failure. A Shepherdr dispatch is done when its agent writes the last line it was told to write.
- **Status that's reported.** Shepherdr knows an agent has finished by polling the result file for that line, and on a timeout it reads the pane's scrollback to say what happened. Heelr reads only `hc` status, and a worker says it's finished with a command.
- **An inbox and news.** Shepherdr's board lists the dispatches and which can be resumed. Nothing in it says what waits on the engineer, or tells the lead when a dispatch changes.
- **Reviewers that can't write.** Heelr's reviewer and verifier run with the few commands their templates allow. Every agent Shepherdr dispatches runs with its permission checks and sandbox off, which its README says is deliberate.
- **Windows and Linux.** Shepherdr's manifest names macOS alone.

### What Shepherdr has that the plan doesn't cover

| What Shepherdr does                                                                                                                                | Where Heelr stands                                                                                                                                 | Proposal                                                                                                                                            |
| -------------------------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------- |
| Each role has a chain of agents: Claude Code then Cursor to implement, Codex then Cursor to review. `--unavailable` skips one that's out of tokens | Each template fixes `command: claude`. Item 13 of [Decisions wanted](../PLAN.md#decisions-wanted) asks for a setting, and names no second choice   | Wanted, with item 13: the setting takes a list for each role, and Heelr starts the next agent when one can't start                                  |
| A different model gives a second opinion on a plan before any of it is built, when the engineer says yes                                           | A fresh reviewer of each brief is designed and not built, and it's the same agent as the worker                                                    | Wanted once the brief's read is built: `review.template` already names another agent for the reviewers, and the brief's reviewer should take it too |
| One key asks for a second opinion on the diff in front of the engineer                                                                             | `heelr review start --read` starts a reviewer by hand, from a terminal. The panel has no action for a worktree no run was delivered in             | A small action in the panel, later                                                                                                                  |
| A method for the plan itself: shaping, then breadboarding, then a written plan, each a skill the lead follows                                      | The route's planning is one line, "a selector dialogue, recommendation first", and waits for Phase 4                                               | No change now. Look at shaping when the route is designed: Heelr's drover could follow a method like it without Heelr carrying one                  |
| `resume-last` reopens the newest finished dispatch as a session the engineer drives                                                                | A stopped worker is started again with its session when a review has something for it. Nothing reopens a finished run for the engineer to carry on | Covered by item 14 of [Decisions wanted](../PLAN.md#decisions-wanted), which resumes a run only when the engineer says so                           |

### Where Heelr goes another way

- **The terminal `herdr`.** Shepherdr is a `herdr` plugin, and splits `herdr` panes. Principle 4 builds Heelr on `hc` and the Herdr app's mods, and rules the terminal `herdr` out.
- **A result that's a file with a last line.** Shepherdr tells the agent to end its result with `DONE::<task-id>` and waits for that. It's a convention the agent has to keep, and Principle 5 has Heelr take status from `hc` and from the CLI's own commands.
- **Agents with every check off.** Shepherdr's agents skip their permission prompts and sandbox so that they can work unattended. Heelr's workers run as the engineer set their agent up, and a blocked worker is an item in the inbox.
- **The lead reads each result.** A dispatch's result goes back into the lead's conversation. Heelr's drover is sent news of a run and not the run's output, so its prompt stays short, as Principle 2 asks.
