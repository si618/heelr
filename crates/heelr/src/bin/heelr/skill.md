# heelr manual

Heelr gives a Herdr space one lead agent, the drover, that moves worker agents through runs. Each run's work passes the repository's checks and a review before the engineer reads it. Its agents run in `hc` terminals: to read, message, or wait on one, read `hc --skill`.

- **Space:** a Herdr space. `heelr` finds it from the terminal `$HC_TERMINAL_ID` names, and `--space <id>` names another. `heelr inbox --all` lists the live spaces with their ids, and how many things wait on the engineer in each.
- **Drover route:** the space's plan: its steps in order, and which is next.
- **Run:** one unit of work that one worker finishes and checks alone.
- **Round:** a worktree's work as one review froze it, without a new file over 1 MiB or named like a secret. Reviewers record findings on it, and verifiers vote on each.
- **Watcher:** the program that follows a space, records news for the drover, and runs each review.
- **Ids:** in a review, `F1` is a finding, `C1` the engineer's comment or question, and `S1` what they sent when they finished a round.
- **Engineer:** the person you work for. Only they approve a run.

`heelr --help` lists the commands, and `heelr <command> --help` gives exact arguments. Most take `--json`. An error is text on stderr, with `--json` too, and exits with 1, or 2 for wrong arguments.

## Rules

- If Heelr started you, your first message names your commands. Follow it, and run no other role's.
- If Heelr didn't start you, `heelr` takes you for the engineer and refuses you none of their commands. Run these only when the engineer tells you to:
  - `heelr up`, `down`, `pause`, `resume`, `dock`, `undock`, `clean --yes`, `pr review`, `pr remove`, `settings set`, and `settings unset`.
  - `heelr route`, except `show` and `journal`.
  - `heelr review start` with `--read` or `--include`, `verify`, `decide`, `comment`, `ask`, `open`, `send`, and `approve`. Give the engineer's own words, in single quotes with an apostrophe as `'\''`, or `''` in PowerShell: a shell runs a backtick inside double ones.
  - `heelr reflect`, `heelr reflect show` without `--json`, `heelr demo` without `--fake`, and `heelr demo end` for a demo you didn't start.
- Never push, merge, or remove a worktree unless the engineer asks.
- Change Heelr's state and settings only with `heelr`. Never edit a file in its state folder, a settings file, or a profile file in `agents/` in its config folder.
- Take an agent's status from `heelr status`, never from its screen. To see what it said or asked, run `hc read <address>`.

## See what a space is doing

```sh
heelr status     # each terminal: address, agent, status, role, model when Heelr set one, run, last progress
heelr inbox      # what waits on the engineer, the most urgent first
heelr status --all  # `heelr status` for each space with a drover, a herd, or an inbox. Starts no watcher
heelr doctor     # check the install, with the fix for each fault. Exits with 1 when a check fails
heelr state      # what the state folder holds, for finding why something went wrong
```

`(this terminal)` is you. A status is the one `hc` reports: `working`, `blocked`, `idle`, `done`, or `error`, and `-` for none. `error` means a turn failed.

In the inbox, `ready` means that the review ended with nothing to fix and no `should` or `must` left unverified and undecided, or that the delivery gets no review. `not reviewed` is a delivery whose review waits for `heelr up`. A run under review isn't listed.

## Start and stop a space's drover

```sh
heelr up                      # start the drover and its watcher, unless they're live
heelr up --playbook <name>    # give a new drover a playbook: heelr playbook list
heelr up --prompt '<request>' # end a new drover's task with the engineer's first request
heelr down                    # end the watcher until heelr up, and keep the drover
heelr pause                   # stop each working agent's turn, and hold news and new runs
heelr resume                  # tell each stopped agent to carry on
```

- `heelr down` can also start a reflector, an agent session that reads what the space's agents learned. It prints whether it did, or why not. `--no-reflect` starts none.
- A run delivered after `heelr down` gets no review until `heelr up`, and the inbox shows it as `not reviewed`. `heelr inbox --all` says which spaces are `down`.
- `heelr down --drover` ends the drover too, and loses its conversation.
- When `heelr up` or `heelr doctor` warns that the drover's agent can't load a playbook's skill, tell the engineer. Change no agent's settings.

## Plan the work

The drover keeps the space's plan with these. The other agents only read it, with `show` and `journal`.

```sh
heelr route set --title '<title>' --about '<purpose>'  # make the route, or change its head
heelr route add <id> '<title>'     # add a step. --done-when '<text>' says what has to be true
heelr route next <id>              # say which step is next. It moves on when that step is done
heelr route done <id>              # mark a step done, once the engineer accepts its work
heelr route note '<text>'          # record a decision and why in the journal, but one on a finding with `heelr review decide`. --step <id> ties it to a step
heelr route show                   # how far it has got, each step, and which is next
```

`edit`, `move`, and `remove` change a step, and `journal` prints what changed and why. Every text but a note is one line. When `heelr route` can't read the file, it names the line and leaves the file alone: tell the engineer, and don't edit it. A demo's file is a script, so `heelr route` can't read it.

## Delegate a run

The drover does this, or an agent the engineer asks to start a worker.

1. Work out the brief: the unit of work, its done-criterion, the sections of the repository's instruction files that apply, named and not copied, and what to report back. In a space with a playbook, add the line `Skills to load first: <name>, <name>` with the installed skills its stage needs, or `none`: the start warns when the brief names none that the worker can load.
2. In the folder the worker should work in, run this, with each line at the left margin:

   ```sh
   heelr run start <name> --brief - <<'HEELR_BRIEF_END'
   <the brief>
   HEELR_BRIEF_END
   ```

   In PowerShell, put the brief between a line `@'` and a line `'@ | heelr run start <name> --brief -`. If the brief holds the line `HEELR_BRIEF_END`, use another word. In PowerShell, indent a line of it that starts with `'@`. When the start is refused, the error names the file that kept the brief: pass it to `--brief`. A name is 1 to 32 lowercase letters, digits, `-`, and `_`. When another worker writes there, add `--worktree`: the run gets a worktree and a branch of its own, from the last commit.

3. Check that it doesn't print `the task wasn't sent`. It exits with 0 all the same, and the worker has neither its instructions nor its brief. Read its screen with `hc read <address>`, and tell the engineer what holds it. Once they've cleared it, send the task yourself: `hc send <address> "Follow <folder>/heelr-worker.md. Your run is <name>. Read your brief at <file>."`, with the folder `hc templates --help` names and the file it printed as the brief. Don't end the terminal, because Heelr then reports the run as failed.
4. Wait for the worker with `hc wait <address>`. It returns when the turn ends, when the worker is blocked, or after 180 seconds with `reason: timeout`: then wait again. A drover doesn't: the watcher types it a line that says to run `heelr news read`.
5. Read `heelr inbox`. A worker that ended its turn without delivering has a question or stopped early, or its run only reads and its report is ready. After a delivery, its review can take several rounds and no command waits for it, so check the inbox again later.

A run is ready when its worker ran `heelr run deliver`, the checks in `.heelr.json` passed, and its review left the worker nothing to fix. No `should` or `must` can be left without a verdict or a decision either.

Only a drover's terminal can end a run, with `heelr run done <name>`, once the engineer says its work was accepted, merged, or dropped. It refuses uncommitted changes. When the engineer asks, `--worktree` also removes the run's own worktree and branch, and refuses while the branch has commits no remote holds. In a space with no drover, tell the engineer: the run stays in the inbox until they have you run `heelr up` and the new drover ends it.

A worker's own commands are `heelr run status`, `heelr run deliver`, and `heelr review reply`. `deliver` lists the new files no reviewer will read: commit one the work needs, unless it holds a secret. A worker that can't commit one says so when it ends its turn.

## Read a review

Run these in the worktree the review is of, which `heelr inbox --json` gives as the run's `folder`.

```sh
heelr review show    # the latest round, as it was frozen, and what each earlier one came to
heelr review diff    # its diff, with each finding and comment on its line
heelr review read    # the findings the latest round handed back to the worker
heelr review finish  # what finishing the review would send, and what it leaves out
```

`heelr review finish` warns of each reviewer that still reads or that ended before it finished. It warns of each finding that isn't verified or decided, or that a verifier couldn't tell on. It also warns of each thread the drover left with `--passed-on`, until the engineer decides it in the review. `approve` still works, so show the engineer the warnings first. It refuses while the worker has a change to make or to deliver: tell the engineer what it names, and add `--anyway` only when they still want it approved. A finding confirmed after an approval puts the run back in the inbox as `needs you`. When the engineer tells you what they decided:

1. Record each decision: `heelr review decide <id> --fix` or `--leave`, with `--note '<their words>'`. Leave out `--passed-on`, which is the drover's.
2. Record each change they ask for that no finding covers: `heelr review comment --body '<their words>' --file <path> --line <n>`.
3. Show them what `heelr review finish` prints. Once they agree, run the `send` or `approve` command on its last line. A review that stopped, `needs you` in the inbox, goes on the same way.

When a round, or the news that a review stopped, says that a new file is held back, tell the engineer. To have it reviewed, they run `heelr review start --include <path> --read`, which refuses the terminal of any agent Heelr started.

The watcher opens a round for each delivery. For work no run delivered, `heelr review start --read` opens one and starts its `standards` reviewer. The inbox never lists that round, so follow it with `heelr status`, which also starts the watcher it needs. In a space that's down it starts none, and findings stay `not verified`: tell the engineer the round needs `heelr up`. A `heelr` you built yourself doesn't replace an installed one's watcher, and says so: run `heelr status` with the installed `heelr`. The round has ended when `heelr status` lists no reviewer or verifier, and `heelr review show` says `read by` and marks no finding `not verified`.

## Record a learning

When an instruction was wrong, missing, or contradictory, something failed that nothing predicted, or the engineer or a review corrected you, record it once:

```sh
heelr learn '<what happened>' --helped '<what would have helped>'
```

- **`heelr state --file learnings.jsonl`** prints the learnings and changes nothing.
- **`heelr reflect`** writes the unread ones and a digest of each run to a file, and marks them read, so no reflector sees them. `heelr reflect --read` starts a reflector, which reads them itself.
- **`heelr reflect show --json`** gives what the reflectors suggested, and `--demo` what the last demo's did. Act on one only when the engineer says so.

## Other commands

- **`heelr playbook list` and `heelr reviewer list`:** the playbooks a drover can follow, and the reviewers a playbook can name. `show <name>` prints one.
- **`heelr pr review <number or link>`:** opens a public GitHub pull request for the engineer to read, with private comments. A number, or `<repository>#<number>`, needs a folder in a clone of a GitHub repository. It needs no space, posts nothing, and starts no agent. Run it again after a push. `heelr review diff` in the folder it names prints the change. `heelr pr list` lists those opened. `heelr pr remove <number or link>` says what it would delete, and with `--yes` deletes it for good, the engineer's comments included.
- **`heelr settings show`:** the engineer's settings. `--folder <folder>` gives what a new space there would start with.
- **`heelr report render`:** writes a page that shows the space's progress, and prints its path.
- **`heelr clean`:** lists what a space still holds about runs that are over, and what's kept of closed spaces and ended demos.
- **`heelr dock` and `heelr undock`:** put Heelr's panel into the Herdr app's layout, with Reavr's under it when the app home has the mod `reavr`, and take them out.
- **`heelr demo --fake`:** shows the features with no model, and `--playbook <name>` chooses its playbook. `heelr demo end` removes it, keeps what its agents learned, and starts a reflector on that unless you give `--no-reflect`. The reflector's terminal stays: end it with `hc kill <address>` once it's done.
- **`heelr news` and `heelr watch`:** the drover's and the watcher's own.
- **`heelr start`:** the command of the template a terminal starts from, so don't run it.
