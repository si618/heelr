---
name: compare-playbooks
description: Run one task under several Heelr playbooks, and once with none, each in a space and a worktree of its own from one commit. Then collect what Heelr recorded for each, have each diff graded against a rubric by an agent that isn't told which playbook made it, and write one comparison file. Use when the engineer asks to compare, trial, or grade playbooks, or to test a playbook of their own against the ones Heelr ships.
compatibility: Needs heelr, hc, git, and the Herdr app with its window open, on one machine.
---

# Compare playbooks

An arm is one playbook's attempt at the task: a space, a worktree, and a drover. The baseline is an arm with no playbook.

Read status and results from the `--json` output of `heelr`, and from git. Never read a terminal's screen. Never push, merge, remove a worktree, close a space, or give a review's verdict.

## 1. Set up the trial

1. Get from the engineer: the task, the repository, the base commit, the playbooks, and a trial folder outside every repository. Resolve the base to a full hash.
2. Check each playbook's name against `heelr playbook list --json`, and stop at a name it doesn't list.
3. Give each arm a letter, in an order you shuffle, the baseline too. A letter names the arm everywhere, so no branch, folder, or space names a playbook.
4. Write in the trial folder:
   - `task.md`: the task in the engineer's words, then "Commit all the work to this worktree's branch. Tell the engineer when it's finished."
   - `rubric.md`: the engineer's rubric, or the one under [Grade](#5-grade).
   - `key.json`: each letter with its playbook, or `null` for the baseline. Only you read it.

## 2. Write the answers down

A drover asks the engineer questions, and two arms then differ by their answers. So settle the answers before any arm starts.

1. Read each playbook with `heelr playbook show <name>`. List what a drover is likely to ask: the scope, what's out of scope, how the work is checked, and each stage whose gate is the engineer's approval.
2. Ask the engineer each question once, and write the answers to `answers.md`. Propose one answer for every gate: "Approved as you wrote it. Carry on."
3. The engineer answers each drover in its terminal, in the sheet's words. For a question the sheet lacks, they answer once, you add it, and later arms get the same words. Note in the comparison which arms had passed that point.

## 3. Start the arms

For each arm, with `<slug>` a short name for the trial:

1. In the repository: `git worktree add -b <slug>/<letter> <arms>/<letter>/<slug>-<letter> <base>`, where `<arms>` is a folder beside the trial folder. Copy `task.md` to `<arms>/<letter>/task.md`. No arm is told the trial folder, which holds the key and the answers.
2. `herdr-app do space.new --name <slug>-<letter> --folder <worktree> --focus false`. It prints the space's id as `space`.
3. In the worktree's folder, because the drover starts where the command runs: `heelr up --space <id> --playbook <name> --json`. Leave `--playbook` out for the baseline. It prints the drover's terminal as `address`. When `task_sent` is `false`, the drover hasn't had its opening task: give the engineer the `reason` and the arm to clear, and go on once they have.
4. `hc send <address> "Read ../task.md and do it."`, with the same words for every arm. Record the time in `key.json`.

Then follow each arm with `heelr status --space <id> --json`. An arm waits on the engineer when its `inbox` has an item, or when the terminal whose `role` is `drover` has a `status` of `idle` or `blocked`. The inbox lists no drover that ended its turn with a question, so read the drover's status too. Tell the engineer which arm waits.

An arm has finished when the engineer says so. It ends at `ready`: the engineer reviews no arm until every diff is graded, because a review's comments would change the work. An arm that stopped or failed is a result, so record it as it is.

## 4. Collect

For each arm:

- `heelr status --space <id> --json`. Its `news` holds only the five newest items, so count the arm's runs from the `run` of its `terminals` and of its `inbox` items. A run's checks passed if its worker's `progress.ready` is `true`, or its inbox item's `why` is `ready`. The arm's time runs from the task you sent to the `at` of its newest news.
- For each folder the arm's `inbox` items name, once: `heelr review diff --folder <folder> --space <id> --json`. A review belongs to a worktree, so runs that share a folder share one review. Its `round` is the number of rounds. Read each earlier round with `--round <n>`. Count each finding's `id` once by `finding.severity`, and leave out a `verdict` of `rejected` or `pre-existing`, because a pre-existing defect was in the base before the arm started.
- `git diff --shortstat <base>...<slug>/<letter>` for the size, and `git diff <base>...<slug>/<letter>` written to `<trial>/diffs/<letter>.diff`.
- Tokens and cost: write `not reported`. Heelr doesn't report them yet. When `heelr usage --space <id> --json` exists, fill both columns from it.

## 5. Grade

You know the key, so you don't grade. For each diff, start a fresh agent with no other context, and give it `task.md`, `rubric.md`, and that one diff. Don't give it the letter's playbook, a commit message, or another arm's diff. Ask for each score with one sentence of evidence that names a file and a line.

The default rubric scores each from 1 to 5:

- **Does the task:** everything the task asks, and nothing it doesn't.
- **Correct:** no defect you can trace from the code.
- **Tested:** new behaviour has a test that would fail without it.
- **Fits the code:** follows the repository's conventions, and reuses what's there.
- **Size:** no larger than the task needs.

## 6. Write the comparison

Write `<trial>/comparison.md`: the task, the base commit, the date, each limit below, then one row for each arm.

| Arm | Checks | Runs | Rounds | Findings: must, should, consider, note | Files, +, - | Minutes | Tokens | Cost | Judge | Engineer |
| --- | ------ | ---- | ------ | -------------------------------------- | ----------- | ------- | ------ | ---- | ----- | -------- |

Under the table, give the judge's scores and evidence for each arm, and what each arm asked that the sheet lacked.

Leave `Engineer` empty and name arms by letter. Ask the engineer to grade from `diffs/` first. When they have, or decline, add a `Playbook` column from `key.json`.

Finish by listing what the trial left: each space, worktree, and branch. The engineer removes them.

## Limits

State these in the comparison:

- **An arm isn't sealed off.** Git lists every arm's worktree and branch, so an agent that looks can read another arm's work.
- **No cost.** Heelr doesn't report token use yet, so an arm that scores higher might have cost several times more.
- **One run of each arm says little.** An agent's results vary from run to run. Treat a small difference as none, and repeat the trial before you act on one.
- **The judge might favour work its own model wrote.** Name the judge's model and each arm's model. Where you can, use a judge on another model.
- **The answers still differ a little.** A playbook that interviews asks more than the sheet holds.
