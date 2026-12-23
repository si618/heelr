# heelr manual

The manual for Heelr's CLI, `heelr`. Heelr gives a Herdr space one lead agent, the drover, that moves worker agents through runs. Each run's work passes the repository's checks and a review before the engineer reads it. Heelr runs its agents in `hc` terminals: to read, message, or wait on a terminal, read `hc --skill`.

- **Space:** a Herdr space. `heelr` finds it from the terminal `$HC_TERMINAL_ID` names, and `--space <id>` names another.
- **Run:** one unit of work that one worker finishes and checks alone.
- **Round:** a worktree's work as one review froze it. Reviewers record findings on it, and verifiers vote on each finding.
- **Ids:** in a review, `F1` is a finding, `C1` a comment or a question of the engineer's, and `S1` a submission: what the engineer sent when they finished a review of a round.
- **Engineer:** the person you work for. Only they approve a run.

For a command's exact arguments, run `heelr <command> --help`. `heelr --help` lists the commands. Most take `--json`.

## Rules for every agent

- Never push, merge, or remove a worktree unless the engineer asks.
- Change Heelr's state only with `heelr`. Never edit a file in its state folder.
- Read an agent's status from `heelr status` or `hc get <address>`. Don't read its screen to guess it.
- A line that says to run `heelr news read`, or that starts `heelr report`, comes from the space's watcher. Don't reply to it.
- `heelr review decide`, `comment`, `ask`, `open`, `send`, and `approve` speak for the engineer. They refuse a terminal Heelr started. In any other, run one only when the engineer tells you to, with their words.
- If Heelr started you as a drover, a worker, a reviewer, a verifier, or a reflector, your own instructions name your commands. Follow them, and run no other role's commands.
- A command for one role refuses a terminal of any other, and one Heelr didn't start. The error names the role it needs.

## See what a space is doing

```sh
heelr status     # each terminal: address, agent, status, role, model when Heelr set one, run, last progress
heelr inbox      # what waits on the engineer, the most urgent first
heelr doctor     # check the install, with the fix for each fault
```

The line `heelr status` marks `(this terminal)` is you. A status is the one `hc` reports: `working`, `blocked`, `idle`, or `done`.

## Start and stop a space's drover

```sh
heelr up                      # start the drover and its watcher, unless they're live
heelr up --playbook <name>    # give the drover a playbook: heelr playbook list
heelr up --prompt "<request>" # end a new drover's task with the engineer's first request
heelr down                    # end the watcher until heelr up, and keep the drover
heelr pause                   # pause the space: stop each working agent's turn, hold news
heelr resume                  # resume it: each stopped agent gets a line to carry on, except a worker that already has
```

Only the engineer pauses and resumes a space: `heelr pause` and `heelr resume` refuse a terminal Heelr started. While it's paused, `heelr up` and `heelr run start` refuse and name `heelr resume`. When a line says the engineer resumed the space, carry on where the pause stopped you, and run again a command it cancelled.

`heelr down` then starts an agent that reads what the space's agents learned and suggests changes, unless there's nothing to read, a reflector still reads, or the engineer turned `reflect.on_down` off. `--reflect` starts one whatever that setting says. `--no-reflect` starts none.

`heelr up` and `heelr doctor` warn of each skill the space's playbook names that the drover's agent can't load, with the fix. The drover then works from the playbook's summary for that skill. Tell the engineer, and change no agent's settings.

`heelr down --drover` ends the drover too and loses its conversation, so run it only when the engineer asks. The engineer talks to the drover in its terminal. Don't start a second drover in a space.

## Delegate a run

The drover does this, or an agent the engineer asks to start a worker by hand.

1. Write a brief to a file outside the repository: the unit of work, its done-criterion, the sections of the repository's instruction files that apply, and what to report back. Name those sections, and don't copy them.
2. Run `heelr run start <name> --brief <file>`. A name is 1 to 32 lowercase letters, digits, `-`, and `_`.
3. If you're the drover, wait for news, and don't poll. The watcher records news in the space's state and types the drover alone a line that says to run `heelr news read`. Run it: it prints each piece with an id, and records it as taken. When your instructions say to, keep `heelr news wait --held 60` running in the background: it ends once news has gone unread for 60 seconds, and prints and records it as `heelr news read` does. Act on it, and start the wait again. Any other agent waits with `hc wait <address>`, on the address `heelr run start` prints, which returns when the worker's turn ends. Then read `heelr inbox`: it lists the run once its review ends, as ready or as needing the engineer.

When the engineer says a run's work was accepted, merged, or dropped, the drover runs `heelr run done <name>`. It refuses a run with uncommitted changes, and leaves the worktree and the branch to the engineer. When the engineer asks for it, `--worktree` also removes the worktree that `--worktree` made and deletes its branch, and refuses while either holds work no commit or remote has.

Run one worker that writes to a worktree at a time. To run writers alongside each other, start each with `--worktree`: it makes the run a worktree and a branch of its own beside the repository's others, and starts the worker there. A run is ready when its worker ran `heelr run deliver`, the checks in the repository's `.heelr.json` passed, and its review left the worker nothing to fix. A worker that ended its turn without delivering has a question: `hc get <address>` shows it.

## Do a run

Only a worker that `heelr run start` started runs these, and they refuse any other terminal.

```sh
heelr run status "<one short line>" --done <0 to 100>    # after each step
heelr run deliver "<one line on what changed>"           # when the brief's done-criterion is met
heelr review read                                        # the findings a round handed back
heelr review reply <id> --fixed --note "<what you did>"  # answer each: heelr review reply --help
```

`heelr run deliver` runs the checks and refuses at the first that fails. Fix what it reports and run it again. Once it passes, don't run `heelr run status`: end your turn. After a review's findings, fix each, reply to each, and deliver again.

## Read a review

Run these in the worktree the review is of.

```sh
heelr review show    # the latest round, as it was frozen
heelr review diff    # its diff, with each finding and comment on its line
heelr review finish  # what finishing the review would send, and what it leaves out
```

When the engineer tells you what they decided, record it with their words: `heelr review decide <id> --fix` or `--leave` for each thread. `heelr review finish` then prints the list and the one command that fits it, `send` or `approve`: show the engineer the list before you run it. A review that stopped goes on the same way.

`heelr review start --read` opens a round by hand and starts its standards reviewer. The watcher already opens a round when a run is delivered, so use it only for work no run delivered.

## Record a learning

Record a surprise or a correction: an instruction that was wrong, missing, or contradictory, a failure nothing predicted, or a correction from the engineer or a review. Any terminal in the space can, the engineer's too.

```sh
heelr learn "<what happened>" --helped "<what would have helped>"
```

Heelr adds the time and, from your terminal's labels, your role and run or round. `--about heelr|prompt|repository|work` says where the fix would go. Record each once: one you already recorded with the same two texts, and no reflection has read, is refused.

`heelr reflect`, from the drover or the engineer, writes the learnings no reflection has read, a digest of each run, and the paths of the space's prompts to one file, and prints its path. `--read` also starts a reflector on it: an agent session that suggests changes, so run it only when the engineer asks. `heelr reflect show` prints the suggestions. Act on one only when the engineer says so. `heelr reflect suggest` and `heelr reflect done` are the reflector's own.

## Other commands

- **`heelr playbook list` and `heelr reviewer list`:** the playbooks a drover can move work by, and the reviewers a playbook can name. `show <name>` prints one.
- **`heelr settings show`:** the engineer's settings, or with `--folder <folder>` what a new space there would start with. Only the engineer changes one: `heelr settings set` and `unset`, at either level, `heelr up --set`, and `heelr demo --set` refuse an agent's terminal. Never edit a settings file, or a profile file in `agents/` in Heelr's config folder: the change is news to the engineer. News of kind `setting` says a setting or a profile file changed, so tell the engineer which.
- **`heelr report`:** the page that shows a space's progress outside Herdr.
- **`heelr state`:** what the space's state folder holds about the space, its drover and watcher, and each run. It's for finding why something went wrong. `--files` lists the folder, and `--file <path>` prints one file of it, and `--search <text>` finds a text in the names and lines of its files.
- **`heelr clean`:** lists what a space still holds about runs that are over. It keeps a run for an hour after `heelr run done`. It removes nothing without `--yes`, which is the engineer's to ask for.
- **`heelr dock` and `heelr undock`:** put Heelr's panel and its signal into a layout of the Herdr app, and take them out. They change what the engineer sees, so run one only when they ask.
- **`heelr demo --fake`:** shows the features in a space of the demo's own, `heelr-demo-fake`, with no model. Without `--fake` a demo costs the engineer's allowance, so start one only when they ask. `--playbook` chooses its playbook, and `--task` what a run does. `heelr demo status` says whether a demo runs, and `heelr demo end` removes it.
- **`heelr watch`:** the watcher itself. It runs only in the terminal Heelr starts it in. `heelr status`, `heelr run status`, and `heelr run deliver` start it again when the space's drover or any of its herd is live and its watcher isn't.
- **`heelr start`:** records an agent's session and runs the agent. It's the command of the template a terminal starts from, so don't run it.
