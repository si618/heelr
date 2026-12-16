# What a terminal host must give Heelr

Heelr reads every terminal through `hc`, behind the `Hc` trait in `crates/heelr/src/hc.rs`. A second host would have to give each signal below for Heelr to work with its terminals as it does with `hc`'s. [PLAN.md: Other hosts](../PLAN.md#other-hosts) has the decisions about other hosts.

Each signal says what Heelr uses it for, where the code reads it, and what Heelr does without it. Paths are under `crates/heelr/src/`. Written on 2026-12-10, from the code at the merge of `main` after #75.

- **Labels on a terminal, each a key and a value, set when it starts and changed later (`hc run --label`, `hc label`)**
  - **Used for:** The role, the run, the review, the round, the space, the agent session, and the labels that announce a write: `heelr.progress`, `heelr.done`, and `heelr.verdict`.
  - **Read in:** `hc/launch.rs` `Launch::args`, `hc/cli.rs` `HcCli::label`, `run.rs` `Worker::record`, `run_done.rs` `label_ended`, `submit.rs` `tell_drover`.
  - **Without it:** Heelr can't tell a drover from a worker, or which run a terminal does. Nothing else works.
- **Discovery by label: the live terminals that carry a label, and the finished ones too (`hc ls --label`, `--all`)**
  - **Used for:** The space's terminals, its drover, a run's worker, and the finished workers `heelr run done` labels.
  - **Read in:** `hc.rs` `live_terminals` and `find_labelled`, `hc/cli.rs` `terminals_in_space` and `run_terminals`, `run_done.rs` `label_ended`.
  - **Without it:** Heelr would keep its own list of addresses, which goes out of date. A drover that restarts couldn't re-adopt its herd.
- **One terminal's record: its labels, status, count of turns, whether it finished, its exit code and reason, its name, and when it started (`hc get`)**
  - **Used for:** `heelr status`, whether a terminal is live, and a turn count no event carries.
  - **Read in:** `hc/cli.rs` `HcCli::terminal`, `status.rs` `live`, `reviewing/agents.rs` `Agents::apply`.
  - **Without it:** `heelr status` has nothing to show, and every command that looks for a live terminal fails.
- **An event when a terminal's labels change, carrying all of them**
  - **Used for:** A worker's progress and its run being done, the engineer's verdict, a terminal taking or losing a role, and a terminal leaving the space.
  - **Read in:** `watch/tracker.rs` `Tracker::relabel` and `note_verdicts`, `watch.rs` `in_space`.
  - **Without it:** The watcher hears of progress and verdicts only at a heartbeat, and would have to poll `progress.jsonl`.
- **Status: `working`, `blocked`, `idle`, `done`, or `error`, with a line on the step and what a blocked agent waits for**
  - **Used for:** The run's news, the inbox's reasons, and whether a worker can take a line.
  - **Read in:** `watch/tracker.rs` `report`, `inbox.rs` `reported` and `items`, `waiting.rs` `blocked`.
  - **Without it:** Heelr makes no news of a run. Principle 5 rules out reading the screen in its place.
- **An event when a status changes, or is cleared**
  - **Used for:** News as it happens. A cleared status on a busy worker is failed news two heartbeats later, when no event explains it.
  - **Read in:** `watch/tracker.rs` `Tracker::take`, `settle`.
  - **Without it:** The watcher would poll each terminal's status.
- **The end of a turn, as a count of turns that only grows**
  - **Used for:** A worker ready after `heelr run deliver`, a reviewer or verifier that finished, and a drover that has its task.
  - **Read in:** `reviewing/agents.rs` `Agents::apply` and `step`, `watch/tracker.rs` `has_a_task`.
  - **Without it:** Heelr can't tell an agent idle after a turn from one waiting for its task, so a round never moves on.
- **A terminal finishing, with its exit code and reason**
  - **Used for:** Failed news for a run that hadn't ended, and a review that stops when its reviewer goes.
  - **Read in:** `watch/tracker.rs` `Tracker::take` and `end`, `hc/terminal.rs` `Detail::is_finished`.
  - **Without it:** A worker that ends looks like one that's still working.
- **A terminal leaving the space: the label change that takes it out of the stream, sent once to the stream it left**
  - **Used for:** Following it no more.
  - **Read in:** `watch.rs` `in_space`, `watch/tracker.rs` `forget`.
  - **Without it:** The watcher keeps following a terminal another space's watcher now follows.
- **A terminal being removed**
  - **Used for:** Forgetting it, and failed news for a worker whose end the watcher missed.
  - **Read in:** `watch/tracker.rs` `Tracker::take`.
  - **Without it:** A worker removed while the watcher missed its end stays `working`.
- **A snapshot of every matching terminal when the stream starts, and again after it drops events**
  - **Used for:** The watcher's start, and catching up after a gap.
  - **Read in:** `watch/tracker.rs` `take_snapshot`, `watch/shown.rs` `Shown::changed`.
  - **Without it:** The watcher would list the space itself, and miss what changes between the list and the stream.
- **A heartbeat on the stream, every 15 seconds**
  - **Used for:** Failing a worker whose status went, trying a review's owed step again, the verdicts and submissions a label or status didn't bring, ending the watcher once its space closes, and telling a dead stream from a quiet one.
  - **Read in:** `watch.rs` `watch` and `has_closed`, `watch/tracker.rs` `settle`, `hc/event.rs` `SILENCE`.
  - **Without it:** The watcher would need a timer of its own. A stream that died would look quiet for ever.
- **Sending a line to a terminal (`hc send`), refused for a blocked program, held while a person has an unfinished draft there, saying whether the agent started a turn**
  - **Used for:** News for the drover, findings and submissions for a worker, and a reviewer's task.
  - **Read in:** `watch.rs` `deliver`, `watch/outbox.rs` `Outbox`, `fixes.rs` `send`, `reviewer.rs` `read`.
  - **Without it:** Nothing reaches an agent after it starts. Without the hold, a line is submitted with whatever the engineer has half typed.
- **Starting a template with a task, labels, a name, and a folder, under a parent it outlives (`--parent`, `--outlive-parent`, `--no-notify`), saying whether the task reached the agent, and the list of templates**
  - **Used for:** Workers, reviewers, verifiers, and the drover.
  - **Read in:** `hc/launch.rs` `Launch::args`, `run.rs` `start`, `reviewer.rs` `read`, `verifier.rs` `judge`, `reflect/reflector.rs` `start`, `up.rs` `up_with`, `hc.rs` `require_template`.
  - **Without it:** Without a parent to outlive, a drover that ends takes its workers with it, and the app lists a reviewer under nobody.
- **Starting a program with no parent**
  - **Used for:** The watcher.
  - **Read in:** `up/watcher.rs` `start_watcher`.
  - **Without it:** Heelr has no watcher, so the drover hears no news.
- **Ending a terminal's program (`hc kill`)**
  - **Used for:** `heelr run done`, and ending a round's verifiers when one of them doesn't start, so the watcher can start them all again.
  - **Read in:** `run_done.rs` `done`, `verifier.rs` `judge`.
  - **Without it:** A done run's agent keeps running until someone ends it, and a round can be left with only some of its verifiers.
- **The terminal a command runs in (`HC_TERMINAL_ID`)**
  - **Used for:** Refusing a command in a terminal of the wrong role, finding a worker's own run, and a watcher not counting itself.
  - **Read in:** `hc/cli.rs` `HcCli::from_env`, `roles.rs` `check`, `run.rs` `Worker::own`.
  - **Without it:** An agent's command can't find its run, and any terminal can run any command.
- **A terminal on another machine, addressed `<machine>/t7`, whose labels and events reach the stream as a local terminal's do**
  - **Used for:** A drover or a worker on another machine. The space's id is the same on each.
  - **Read in:** `hc.rs` `space_of`, `hc/cli.rs` `run_limited`.
  - **Without it:** A space lives on one machine. `hc` refuses a parent on another machine, so a remote drover's reviewers don't start today.
- **The host's version, its machines, and a command run on another machine (`hc --version`, `hc machine ls`, `hc exec --on`)**
  - **Used for:** `heelr doctor`.
  - **Read in:** `hc/cli.rs` `version`, `machines`, and `heelr_on`.
  - **Without it:** `heelr doctor` can't check the host.

## What Heelr waits on from Herdr

Each entry is something herdr-core doesn't do yet that would let Heelr drop a part of its own. Look at an entry when you move Heelr to a new `hc` version, and say in it which commit you read.

- **A draft that `hc` reports, or a send with no time limit.** Last read in herdr-core at `74d904e`, on 2026-12-15, which has neither.
  - **What to look for:** either one is enough.
    - **A draft it reports:** a field in `hc get --json` or an event in `hc events` that says a terminal has an unfinished draft. The core already counts a draft's characters, as `draft` in `Gate` in `crates/herdr-core/src/input.rs`, and shows the count to nobody.
    - **A send that holds:** an option of `hc send` that waits until the draft is sent or cleared, however long that takes, or one that refuses at once while there's a draft. Look at `hc send --help`, and at `terminal.send` in `hc schema`.
  - **What Heelr could then drop:** the `draft_wait` setting it asks for, the `draft-wait` check in `heelr doctor`, and `hc/draft.rs`, which reads the setting. With a reported draft, or a refusal, the watcher could keep the news itself, and `watch/outbox.rs` could go too.
  - **What to check first:** whether a line that ends with a backslash and Enter, and a prompt recalled with the up arrow, count as a draft by then. Neither does at `74d904e`.
  - **Why it's here:** [heelr#107](https://github.com/si618/heelr/issues/107). Nothing is open in herdr-core for it.
- **An event when `hc` types a held line.** Last read in herdr-core at `74d904e`, on 2026-12-16, which has none.
  - **What to look for:** an event in `hc events` that names the terminal a held send was typed into, at the moment it's typed.
  - **What Heelr could then drop:** the gap in which a watcher that ends sends held news again. Today the watcher learns that a held line went at the drover's next status change, or at the next event, up to 15 seconds later: [The drover](drover.md#the-drover), under "What `hc` typed is recorded at the drover's next status change, or at the next event".
  - **Why it's here:** [heelr#128](https://github.com/si618/heelr/issues/128). Nothing is open in herdr-core for it.
- **A draft that ends when a dialog takes the keys.** Last read in herdr-core at `0a7e36a`, on 2026-12-17, which counts every printable key as a draft until Enter, Ctrl+C, or Ctrl+U.
  - **What to look for:** a draft that `Gate` in `crates/herdr-core/src/input.rs` sets to nothing when the program leaves `blocked`, or when it starts a turn, so keys that answered a dialog hold no send.
  - **What Heelr could then drop:** the wait for `draft_wait` after the engineer answers the drover's question dialog with a digit, and the panel's line that the drover hasn't been told, in that case: [The drover](drover.md#the-drover), under "A key typed into a dialog counts as a draft".
  - **Why it's here:** [heelr#82](https://github.com/si618/heelr/issues/82). Nothing is open in herdr-core for it.
