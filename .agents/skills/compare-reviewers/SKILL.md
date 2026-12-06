---
name: compare-reviewers
description: Have several Heelr reviewers read one change, each in a space and a worktree of its own, then compare what each found, what the verifiers made of it, and which known defects each caught, in one comparison file. Use when the engineer asks to compare, trial, or grade reviewers, or to test a reviewer of their own against the ones Heelr ships.
compatibility: Needs heelr with `heelr reviewer`, hc, git, and the Herdr app with its window open, on one machine.
---

# Compare reviewers

An arm is one reviewer's read of the change: a space, a worktree, and one round of review. Every arm reads the same change from the same base.

Read status and results from the `--json` output of `heelr`, and from git. Never read a terminal's screen. Never push, merge, remove a worktree, close a space, or give a review's verdict.

## 1. Set up the trial

1. Get from the engineer: the repository, the base commit, the commit that holds the change, what the change must do, the reviewers, and a trial folder outside every repository. Resolve both commits to full hashes.
2. Ask for the defects the engineer knows the change has, each with its file, its lines, and what goes wrong. Write them to `defects.md`. With none, say in the comparison that it can't show what a reviewer missed.
3. Check each reviewer's name against `heelr reviewer list --json`, and stop at a name it doesn't list. Leave `standards` out: it reads every arm.
4. Read `heelr.json` at the base, with `git show <base>:heelr.json`. Stop when `review` is `false`, or `review.<reviewer>` is `false`: that reviewer wouldn't run.
5. Write `brief.md` in the trial folder: what the change must do, in the engineer's words, then "The work is done and committed. Change no file. Run `heelr run deliver`, then stop. Fix no finding a review hands you, and answer none."
6. Give each reviewer an arm name, `<slug>-<n>`, with `<slug>` a short name for the trial and `<n>` counted from 1. Keep which reviewer has which name. For each, write `<arm>.md` to the `folder` that `heelr playbook list --json` gives. Stop when that file exists, and ask for another slug:

   ```markdown
   ---
   description: One arm of a reviewers trial.
   reviewers: <reviewer>
   ---

   Start no run and plan nothing. The engineer runs this trial.
   ```

## 2. Start the arms

For each reviewer:

1. In the repository: `git worktree add -b <arm> <arms>/<arm> <base>`, where `<arms>` is a folder beside the trial folder. No arm is told the trial folder, which holds the known defects.
2. In the worktree: `git merge --squash <change>`, then `git commit -m "The change under test"`. A round's base is where its branch started, so the branch needs this commit of its own.
3. `herdr-app do space.new --name <arm> --folder <worktree> --focus false`. It prints the space's id as `space`.
4. In the worktree: `heelr up --space <id> --playbook <arm> --json`. Its `reviewers` must be the reviewer and `standards`. When `task_sent` is `false`, give the engineer the `reason` and the arm to clear, and go on once they have.
5. In the worktree: `heelr run start deliver --brief <trial>/brief.md --space <id> --json`. Treat a `task_sent` of `false` as in step 4. The worker's delivery runs the repository's checks and opens the round.

An arm whose checks fail gets no review. Tell the engineer, and stop: the change has to pass the checks in the base's `heelr.json`.

## 3. Collect

Read each arm with `heelr review diff --round 1 --folder <worktree> --space <id> --json`. Only round 1 counts. It has finished when `reading` is empty, and either no thread's `verdict` is `unverified` or `heelr status --space <id> --json` has no terminal with `role` `verifier` and `status` `working`. A thread still `unverified` then stays so.

Stop at an arm whose `base` isn't the base the engineer gave: its reviewer read another diff. Heelr works out a round's base from the other branches, so the base has to be on one.

Each of `threads` is one finding, with its `finding.severity` and its `verdict`. Heelr merges the findings on one line into one thread, and `finding.reviewer` names only the most serious one's reviewer. So in an arm:

- A thread whose `finding.reviewer` is the arm's reviewer is the reviewer's.
- A thread whose `finding.reviewer` is `standards` and whose `merged` isn't empty is `shared with standards`. Its severity, text, and verdict are those of the `standards` finding, and a merged finding might be a second one from `standards`. Count it as shared and as nothing else.
- Any other thread is `standards` alone. Leave it out.

For each reviewer, work out:

- **Findings:** by severity, and by verdict: `confirmed`, `rejected`, `pre-existing`, and `unverified`.
- **Shared with standards:** how many.
- **Known defects found:** a finding counts when it's on the defect's file, its lines overlap the defect's, and its `failure_scenario` is the same failure. Quote the finding beside each defect. List the defects it missed. Where a shared thread overlaps a defect, write `unknown` for that defect.
- **Only this reviewer:** its confirmed findings that no other arm matches, by the same three tests.
- **Tokens and cost:** write `not reported`. When `heelr usage --space <id> --json` exists, fill both from it.

## 4. Write the comparison

Write `<trial>/findings.md` first: every counted finding of every arm in one shuffled list, with its file and lines, severity, summary, failure scenario, and verdict, and no reviewer's name. Give each a `Useful?` column, and ask the engineer to fill it in. One finding that several arms made is one row.

Then write `<trial>/comparison.md`: the change, the base, the date, each limit below, then one row for each reviewer.

| Reviewer | Findings: must, should, consider, note | Confirmed | Rejected | Pre-existing | Unverified | Shared with standards | Known defects found | Only this reviewer | Useful | Tokens | Cost |
| -------- | -------------------------------------- | --------- | -------- | ------------ | ---------- | --------------------- | ------------------- | ------------------ | ------ | ------ | ---- |

Fill `Useful` from `findings.md` once the engineer has graded, or leave it empty when they decline. Under the table, give each known defect with the reviewers that found it.

Finish by listing what the trial left: each space, worktree, and branch, and each arm's playbook file. The engineer removes them.

## Limits

State these in the comparison:

- **No cost.** Heelr doesn't report token use yet, so a reviewer that finds more might have cost several times more.
- **One read says little.** A reviewer's findings vary from run to run. Repeat the trial before you drop a reviewer for what it missed once.
- **A verdict is another agent's opinion.** The verifier runs on the same model as the reviewers, so `confirmed` isn't proof, and it might favour how its own model writes.
- **A line shared with `standards` hides the reviewer's finding:** its severity, its text, and its verdict. The trial can't say whether the reviewer found a known defect there.
- **Known defects flatter a reviewer.** A defect put there on purpose is easier to find than one nobody knows of.
- **Each arm also starts a drover and a worker** that do nothing, so a trial costs two sessions for each reviewer beyond the review.
