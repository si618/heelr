---
name: compare-reviewers
description: Have several Heelr reviewers read one change, each in a space and a worktree of its own, then compare what each found, what the verifiers made of it, and which known defects each caught, in one comparison file. Use when the engineer asks to compare, trial, or grade reviewers, or to test a reviewer of their own against the ones Heelr ships.
compatibility: Needs heelr with `heelr reviewer`, hc, git, and the Herdr app with its window open, on one machine.
---

# Compare reviewers

A read is one reviewer's read of the change: a space, a worktree, and one round of review. Every read is of the same change from the same base.

Read status and results from the `--json` output of `heelr`, and from git. Never read a terminal's screen. Never push, merge, remove a worktree, close a space, or give a review's verdict.

## 1. Set up the trial

1. Get from the engineer: the repository, the base commit, the commit that holds the change, what the change must do, the reviewers, and a trial folder outside every repository. Resolve both commits to full hashes.
2. Ask for the defects the engineer knows the change has, each with its file, its lines, and what goes wrong. Write them to `defects.md`. With none, say in the comparison that it can't show what a reviewer missed.
3. Check each reviewer's name against `heelr reviewer list --json`, and stop at a name it doesn't list.
4. Read `heelr.json` at the base, with `git show <base>:heelr.json`. Stop when `review` is `false`, or `review.<reviewer>` is `false`: that reviewer wouldn't run. With no file at the base, every reviewer runs, so go on.
5. Write `brief.md` in the trial folder: what the change must do, in the engineer's words, then "The work is done and committed. Change no file. Run `heelr run deliver`, then stop. Fix no finding a review hands you, and answer none."
6. Give each reviewer's read a name, `<slug>-<n>`, with `<slug>` a short name for the trial and `<n>` counted from 1. Keep which reviewer has which name. For each, write `<name>.md` to the `folder` that `heelr playbook list --json` gives. Stop when that file exists, and ask for another slug:

   ```markdown
   ---
   description: One read of a reviewers trial.
   reviewers: <reviewer>
   ---

   Start no run and plan nothing. The engineer runs this trial.
   ```

## 2. Start the reads

For each reviewer:

1. In the repository: `git worktree add -b <name> <reads>/<name> <base>`, where `<reads>` is a folder beside the trial folder. Don't tell a read the trial folder's path, because that folder holds the known defects.
2. In the worktree: `git merge --squash <change>`, then `git commit -m "The change under test"`. A round's base is where its branch started, so the branch needs this commit of its own.
3. `herdr-app do space.new --name <name> --folder <worktree> --focus false`. It prints the space's id as `space`.
4. In the worktree: `heelr up --space <id> --playbook <name> --json`. Its `reviewers` must be the reviewer alone. When `task_sent` is `false`, give the engineer the `reason` and the read to clear, and go on once they have.
5. In the worktree: `heelr run start deliver --brief <trial>/brief.md --space <id> --json`. Treat a `task_sent` of `false` as in step 4. The worker's delivery runs the repository's checks and opens the round.

A read whose checks fail gets no review. Tell the engineer, and stop: the change has to pass the checks in the base's `heelr.json`.

## 3. Collect

Collect each read with `heelr review diff --round 1 --folder <worktree> --space <id> --json`, and its terminals with `heelr status --space <id> --json`. Only round 1 counts. Wait for the reviewer, then for the verifiers:

1. **The reviewer has finished** when `reading` is empty and `read_by` names it. A reviewer that couldn't read the round leaves `reading` too, with `heelr review done --not-reviewed`, and isn't in `read_by`: record its read as unfinished, tell the engineer, and leave it out of the comparison. A reviewer that ended early stays in `reading`. When `reading` names the reviewer and the status has no terminal with a `role` of `reviewer`, `security`, or `adversary`, or that terminal's `status` is `done`, record the read as unfinished, tell the engineer, and leave it out of the comparison.
2. **The verifiers have finished** when every finding has its votes. A finding is a thread's `finding.id` or one of its `merged` ids, and its votes are the thread's `votes` whose `finding` is that id. It needs as many as the round asked: `review.verifiers` in the base's `heelr.json`, else in the engineer's `settings.json`, else 1.
3. **A finding short of its votes** is `unverified` only once a verifier was started and has stopped: the status has a terminal with `role` `verifier`, and none has a `status` of `working` on two reads a minute apart. With no such terminal, wait, because the watcher starts the verifiers on its next tick after the reviewer finishes. When none appears in five minutes, tell the engineer, and count the finding as `unverified` if they say to go on.

Stop at a read whose `base` isn't the base the engineer gave: its reviewer read another diff. Heelr works out a round's base from the other branches, so the base has to be on one.

Each of `threads` shows one finding, with its `finding.severity` and its `verdict`, and every one is the read's reviewer's. Stop at a thread whose `finding.reviewer` is another's: the read started a reviewer its playbook didn't name.

Heelr merges the findings that start on one line of a file into one thread, whether or not they're the same defect, and shows only the most serious. So each id in a thread's `merged` is a finding of its own, with no text and no severity in the JSON. Count it with a severity of `unknown`. Work out its verdict from its own votes, with `n` the number the round asked: `confirmed` when more than half of `n` have `real` `true`, or `pre-existing` when most of those have `pre_existing` `true`. `rejected` when more than half of `n` have `real` `false`. Else `unverified`.

For each reviewer, work out:

- **Findings:** by severity, with the merged ones as `unknown`, and by verdict: `confirmed`, `rejected`, `pre-existing`, and `unverified`.
- **Known defects found:** a finding counts when it's on the defect's file, its lines overlap the defect's, and its `failure_scenario` is the same failure. Quote the finding beside each defect. List the defects it missed. Where a merged finding's thread is on a defect's file and lines and the shown finding isn't that failure, write `unknown` for that defect: the merged finding might be it.
- **Only this reviewer:** its confirmed findings that no other read matches, by the same three tests.
- **Tokens and cost:** write `not reported`. When `heelr usage --space <id> --json` exists, fill both from it.

## 4. Write the comparison

Write `<trial>/findings.md` first: every finding of every read in one shuffled list, with its file and lines, severity, summary, failure scenario, and verdict, and no reviewer's name. A merged finding has its thread's file and line, its verdict, and `text hidden` for the rest. Give each a `Useful?` column, and ask the engineer to fill it in. One finding that several reads made is one row.

Then write `<trial>/comparison.md`: the change, the base, the date, each limit below, then one row for each reviewer.

| Reviewer | Findings: must, should, consider, note, unknown | Confirmed | Rejected | Pre-existing | Unverified | Known defects found | Only this reviewer | Useful | Tokens | Cost |
| -------- | ----------------------------------------------- | --------- | -------- | ------------ | ---------- | ------------------- | ------------------ | ------ | ------ | ---- |

Fill `Useful` from `findings.md` once the engineer has graded, or leave it empty when they decline. Under the table, give each known defect with the reviewers that found it.

Finish by listing what the trial left: each space, worktree, and branch, and each read's playbook file. The engineer removes them.

## Limits

State these in the comparison:

- **No cost.** Heelr doesn't report token use yet, so a reviewer that finds more might have cost several times more.
- **One read says little.** A reviewer's findings vary from run to run. Repeat the trial before you drop a reviewer for what it missed once.
- **A verdict is another agent's opinion.** The verifier runs on the same model as the reviewers, so `confirmed` isn't proof, and it might favour how its own model writes.
- **A second finding on one line is hidden.** Heelr shows the most serious finding that starts on a line, and gives only the id and the votes of another. The trial counts the hidden one with a severity of `unknown`, and can't say whether it was a known defect.
- **Known defects flatter a reviewer.** A defect put there on purpose is easier to find than one nobody knows of.
- **Each read also starts a drover and a worker** that do nothing, so a trial costs two sessions for each reviewer beyond the review.
