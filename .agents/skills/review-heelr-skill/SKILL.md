---
name: review-heelr-skill
description: Review the manual that `heelr --skill` prints for what's missing, inaccurate, or too wordy. Run each claim against a build with fake agents, and look for side effects it doesn't mention. Have an agent that knows only the manual answer situations from it. Report each finding with its evidence and new wording. Use when the engineer asks to review, check, or shorten Heelr's manual, or after several changes to what `heelr` commands do.
compatibility: Needs hc on PATH, git, jq, and the Rust toolchain, on Linux. It needs no model for the fake agents, and one agent session for each cold read.
---

# Review heelr --skill

The manual is `crates/heelr/src/bin/heelr/skill.md`. Its reader is an agent Heelr didn't start: the agents Heelr starts get their instructions from `templates/`. A test checks that it names each command, and nothing checks what it says of them.

Report what you find. Change the manual or the code only when the engineer asks.

## 1. Set up a lab

The lab has an `hc` core and state of its own, so nothing here changes the engineer's. Set these variables in every shell you use, and run no `hc` or `heelr` command without them. `heelr doctor` still reads each Herdr app home on the machine, and changes none.

1. Build the commit under review: `cargo build --release --locked --workspace`. Record its hash.
2. Write this to a file outside the repository, with `<checkout>` and `<hc folder>` filled in, and source it in each shell. Give `LAB` a folder that isn't there yet, because an earlier review's state would mislead this one:

   ```sh
   export LAB=/tmp/heelr-lab HC_SESSION=heelr-lab
   export XDG_CONFIG_HOME=$LAB/config XDG_STATE_HOME=$LAB/state
   export HEELR_STATE=$LAB/heelr HEELR_CONFIG=$LAB/heelr-config
   export HERDR_APP_HOME=$LAB/app
   export GIT_AUTHOR_NAME="Ada Example" GIT_AUTHOR_EMAIL=ada@example.com
   export GIT_COMMITTER_NAME="Ada Example" GIT_COMMITTER_EMAIL=ada@example.com
   export PATH=<checkout>/target/release:<hc folder>:$PATH
   unset HC_TERMINAL_ID HC_TERMINAL_SOCKET HEELR_HC
   if [ -f "$LAB/act" ]; then export HC_TERMINAL_ID="$(cat "$LAB/act")"; fi
   ```

3. Give every template the fake agent, so no command starts a model, then start the core:

   ```sh
   mkdir -p "$XDG_CONFIG_HOME/herdr-core/templates" "$HEELR_CONFIG"
   for name in <checkout>/templates/*.md; do
     cp <checkout>/templates/heelr-fake-worker.md "$XDG_CONFIG_HOME/herdr-core/templates/$(basename "$name")"
   done
   cp -r <checkout>/playbooks <checkout>/reviewers "$HEELR_CONFIG/"
   hc server start
   ```

4. Start a terminal to act from, which has a space and no `heelr.role`, as the manual's reader has: `hc run --bg --json --label herdr.space=lab --no-parent -- sleep 7200`. Write its `address` to `$LAB/act`, and source step 2's file again, which reads it. To act as another role, start one with `--label heelr.role=<role>` too.
5. Under `$LAB`, make a git repository for the workers with one commit that holds `a.txt`. Copy it with `git clone --bare`, add the copy as the remote `origin`, and fetch from it. `heelr run done --worktree` refuses a branch no remote holds.

A fake agent plays the scenario its brief holds, and [docs/testing.md: The fake agent](../../../docs/testing.md#the-fake-agent) says what each step does. This one commits and delivers:

```json
{
  "steps": [
    { "append": { "path": "a.txt", "text": "one\n" } },
    { "run": ["git", "commit", "-qam", "add one"] },
    { "run": ["heelr", "run", "deliver", "added one"] }
  ]
}
```

Other steps have these forms:

- `{ "say": "Which port?" }`, which ends the turn on a question that only the screen shows
- `{ "status": { "state": "idle", "msg": "Which port?" } }`, which reports the question too, so try both
- `{ "status": { "state": "blocked", "kind": "permission", "msg": "run rm" } }`
- `{ "status": { "state": "error", "msg": "overloaded" } }`
- `{ "sleep_ms": 60000 }`, and `"wait_for_message"` with no braces

A brief whose steps don't parse leaves the worker `idle` with nothing done, which looks like a fault in Heelr. `hc read <address>` then says the message names no scenario.

## 2. List the claims

Print the manual with `heelr --skill`. Write one row for each claim: its line, the claim, how you'll check it, and what you saw. A claim is anything that could be false, such as a flag, a status word, who a command refuses, what it prints, and what happens next.

Then read what changed since the manual did: `git log --oneline <last commit that changed skill.md>..`, and the open pull requests that touch it, when you can read them. A change to a command that left the manual alone is the first place to look. Do the claims that tell the reader to act before those that only describe.

## 3. Run each claim

Follow each workflow in the manual word for word, from the terminal with no role. Reading the code says why something happens, and running it says what the reader sees. Use the code alone only for what the lab can't show, and say so in the row.

Run at least these, and look at `heelr status`, `heelr inbox`, and `hc get` after each:

- A worker that delivers, one that ends its turn on a question, one that reports `error`, and one that's `blocked`.
- Three workers that deliver at once. Log `heelr inbox` to a file in the background from before they start. The times in the space's `progress.jsonl` and `news.jsonl` say how long a state was wrong.
- A worker whose agent never becomes ready: give the `heelr-worker` template the command `sleep 600`, and put the template back after. `heelr run start` takes 60 seconds to give up.
- A space with no drover, a paused one, and one that's down. Deliver a run in each.
- Each command of a review while its reviewers still read, not only once they're done.
- A drover that's told of each run. Outside a demo, the watcher holds a fake drover's news until it has played a scenario, because its first task names none. Send it one, such as `{ "steps": [{ "say": "ready" }] }`, with `hc send <address> "Play $LAB/<file>"`. The fake agent plays nothing when the name has no path. An inbox that says `not told` before that is the lab's fault, and one that says it later is a finding.
- A whole review, with `heelr demo --fake`. Its worktrees are `$HEELR_STATE/demo/alpha` and `beta`, and its space is `heelr-demo-fake`. Outside a demo, a fake reviewer waits, because its brief is no scenario. Send it one with `hc send <address> "Play $LAB/<file>"`, whose `run` steps are `heelr review finding`, `heelr review vote`, or `heelr review done`.

`heelr --help` says whether a flag exists. It doesn't show these, which is where the manual goes wrong:

- **An early answer:** a command that shows a state before it's true. Read it in a loop from the moment before the event, and not once after it.
- **A quiet effect:** copy `$HEELR_STATE` before a command that only seems to read, and `diff -r` it after. Give the command something to change first, such as an unread learning or a waiting suggestion. `watcher-heartbeat` and `watch.jsonl` change all the time. Check what each change does to the engineer or another agent.
- **A quiet failure:** a command that prints a warning and exits with 0. Record every exit code.
- **An end that isn't one:** a wait that returns on a timeout or a block.
- **A message with no reader:** news or an item the manual says to act on. Find the command that prints it to this reader.
- **A missing guard:** a command of the engineer's that the reader's terminal isn't refused, and the manual doesn't warn of.

## 4. Look for what's missing and what's extra

Missing:

- A command or an option the reader needs and can't guess, and a form such as `comment` that it names without its arguments.
- A step with no next step: how to wait, how to finish, and what to do when it's refused.
- A value the reader has to have and isn't told how to get, such as a space's id or a run's folder.
- A word used before it's defined, or never defined.

Extra:

- What `--help`, an error, or a role's template already says.
- A rule stated in more than one place.
- How Heelr works inside, where the reader does nothing about it.

## 5. Have it read cold

You know the answers by now, so you can't tell what the manual leaves out.

1. Write 10 to 12 situations, each with what a terminal shows or what the engineer says, and ask for the exact next command. Take half from claims that held, so the reader isn't tested only on faults.
2. Start a fresh agent with the manual and the situations, and nothing else: no repository, no `--help`. Ask it to mark each answer `sure`, or `guess` with what the manual left out, and to quote each sentence it read twice.
3. Compare each answer with what you saw in the lab. An answer that's `sure` and wrong is the worst fault the manual has.

When you've written new wording, give a second fresh agent the same situations and the new text.

## 6. Report

Group the findings under Missing, Inaccurate, and Too wordy, with the most harmful first: what loses something or misleads the engineer, then what sends the reader the wrong way, then what slows it. For each, give:

- the manual's line, quoted
- the command and its output, or the file and line
- the new wording, or the cut

Say when the fault is in the code and the manual is right about what should happen. Give the manual's length in words now and with your changes, and list what you didn't check.

Then source step 2's file and end the lab in one command: `if [ "$HC_SESSION" = heelr-lab ]; then heelr demo end; hc server stop; fi`. In another session, `hc server stop` ends the engineer's terminals. Run no `hc` command after it, because any of them starts the core again.

## Limits

State these in the report:

- **Fake agents answer at once and never misread a prompt.** A delay you measured is longer with real ones.
- **One cold read shows that wording can fail,** and not how often it does.
- **The lab has no Herdr app,** and says nothing of the platform you didn't run on.
