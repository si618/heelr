# Playbooks

A playbook is a Markdown file that says which stages a drover moves a space's work through, and what each stage asks of a worker. It guides the drover and enforces nothing: the checks, the review, and the engineer's gate stay Heelr's own. Built on 2026-12-04.

## The playbooks Heelr ships

Each is a starting point, written from an engineer's public, MIT-licensed skills. Heelr wrote each summary, and its author hasn't endorsed it.

A playbook names the skill each stage comes from. It tells the drover to use that skill when it's installed, and to work from the summary when it isn't. `heelr up` doesn't check whether a skill is installed, so a playbook works with none of them.

| Playbook      | Stages                                              | Written from                                                                                                        |
| ------------- | --------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------- |
| `addy-osmani` | Define, plan, build, verify, review, ship           | [addyosmani/agent-skills](https://github.com/addyosmani/agent-skills)                                               |
| `matt-pocock` | Grill, research, spec, tickets, implement, review   | [mattpocock/skills](https://github.com/mattpocock/skills)                                                           |
| `lauren-tan`  | Plan, execute, quality, adversarial review, reflect | [poteto/noodle](https://github.com/poteto/noodle) and [poteto/brainmaxxing](https://github.com/poteto/brainmaxxing) |

- **Which skills went in:** the ones that fit work in any language and any repository, from the first question to the review. Each repository was read on 2026-12-04.
- **Which stayed out:** skills for one stack, such as `frontend-ui-engineering` and `react-best-practices`. Skills for one tool, such as Noodle's `schedule`. Skills that keep a memory between sessions, such as `brain` and `ruminate`, because a route and a brief already carry a space's context.
- **A stage that reviews adds to Heelr's review.** It tells the drover what a run that only reads judges by. The readers of [a run's review](review.md) don't change with the playbook.

## Using one

- **`just install-playbooks`** copies the shipped playbooks into `playbooks/` in Heelr's config folder, beside `settings.json`: [Heelr's settings](settings.md#heelrs-settings) says where that is on each platform. It leaves a playbook of yours with another name as it is, and replaces one with a shipped name. To change a shipped playbook, copy it to a new name and edit the copy.
- **`heelr playbook list`** lists each playbook in that folder with its description. `heelr playbook show <name>` prints one as a drover reads it. Both take `--json`.
- **`heelr up --playbook <name>`** starts the space's drover with that playbook. The command copies the file to `playbook.md` in the space's state folder, and the drover's task names the copy and says to read it before it plans.
- **The space keeps its playbook.** A later `heelr up` with no flag names the same copy, so a drover that takes over moves the work by the playbook the last one read. A change to the file in the config folder doesn't reach a space until `heelr up --playbook` names it again.
- **A live drover isn't given a new playbook.** A drover reads its playbook once, when it starts. So `heelr up --playbook` in a space with a live drover is refused, starts nothing, and names `heelr down --drover`.
- **A wrong name starts nothing.** The command reads the playbook before it starts the watcher, and its error lists the playbooks the folder holds.
- **No playbook is the default.** A space started with a plain `heelr up`, and no copy from before, has a drover that plans as its template says.

## Writing your own

Add `<name>.md` to the playbooks folder. The name takes 1 to 64 lowercase letters, digits, `-`, and `_`, and a file with another kind of name isn't listed.

```markdown
---
description: One line that `heelr playbook list` shows.
---

# My playbook

## 1. Plan

- **Who:** you, with the engineer.
- **Do:** what the drover does at this stage.
- **Gate:** what has to be true before the next stage.

## 2. Build

- **Who:** one run for each task.
- **Brief:** what each worker's brief asks for.
- **Done-criterion:** what the run has to show.
```

- **The front matter is optional.** Heelr reads its `description` line and nothing else. The drover reads the whole file, so the body can take any form.
- **The shipped playbooks use one form:** a numbered stage with `Who`, then `Do` for a stage the drover does itself or `Brief` for one a run does, then a `Gate` or a `Done-criterion`. Copying one is the fastest start.
- **Keep it short.** The drover reads the playbook in every session. The shipped ones are about 3 KB each.
- **The drover's template wins.** A playbook can't have the drover push, merge, or skip a review: the template says its own rules come first, and the CLI enforces the checks and the review whatever a playbook says.

## Comparing playbooks

The `compare-playbooks` skill, in `.agents/skills/compare-playbooks/`, has an agent run one task under several playbooks and compare the results. It's the trial that item 23 of [PLAN.md: Decisions wanted](../PLAN.md#decisions-wanted) proposes, done by hand with the commands Heelr has. Written on 2026-12-05.

- **An arm for each playbook, and one with none.** Each arm is a worktree from the same commit, a space that `herdr-app do space.new` makes, and a drover that `heelr up --space <id> --playbook <name>` starts in the worktree's folder. An arm is named by a letter, so no branch, folder, or space names its playbook.
- **The answers are written first.** The agent lists what a drover is likely to ask, and the engineer answers each question once, in `answers.md`. The engineer then answers every drover in the sheet's words.
- **What it collects:** from `heelr status --json`, the arm's runs, whether each one's checks passed, and when its newest news came. The status shows only the five newest items of news, so the skill counts runs from the terminals and the inbox. From `heelr review diff --json`, each worktree's rounds and its findings by severity. From git, the diff and its size.
- **A fresh agent grades each diff.** It reads the task, a rubric, and one diff, and isn't told the playbook. The engineer's own grade has a column beside it, and the playbooks' names are added once the engineer has graded.
- **One file comes of it,** `comparison.md` in a trial folder outside the repository, with the diffs and the key beside it.
- **Claude Code reads a skill from `.claude/skills/` alone,** so `.claude/skills/compare-playbooks/SKILL.md` is a few lines that say to read the skill in `.agents/skills/`. A file was chosen over a symbolic link because git on Windows checks a link out as a text file unless symbolic links are turned on. Read from [Claude Code's skills page](https://code.claude.com/docs/en/skills) on 2026-12-05, and checked on Claude Code 2.1.337, which listed the skill with that file and didn't without it.
- **The skill follows the [Agent Skills specification](https://agentskills.io/specification),** read on 2026-12-05: a folder named as the skill's `name`, and a `SKILL.md` with `name` and `description` in its front matter.
- **What it doesn't do:**
  - It gives no tokens or cost. The comparison keeps both columns for when Heelr reports them.
  - It runs each arm once, and an agent's results vary, so a small difference between two arms says nothing.
  - Its judge might favour work its own model wrote. The comparison names the judge's model and each arm's.
  - It doesn't compare reviewers. Every arm gets the same three today, so the findings compare. Once a playbook names its reviewers they won't, and comparing reviewers on one diff is a skill of its own, which isn't written: item 23 of [PLAN.md: Decisions wanted](../PLAN.md#decisions-wanted).
  - It doesn't seal an arm off. Each arm's worktree is outside the trial folder, which holds the key and the answers, but git lists every arm's worktree and branch.
  - It leaves every space, worktree, and branch for the engineer to remove.
- **Tried on 2026-12-05 with fake agents,** on an `hc` core of its own, with two arms from one commit. `heelr up --space` started a drover and a watcher for each arm, and copied the playbook into the one that named it. A fake worker delivered in each, and the status, the rounds, a confirmed `should` finding, and each diff's size were read as the skill says. `herdr-app do space.new` was run once in the app, and printed the space's id. Not tried: an arm with a real drover, the answers, the judge, and the comparison file.

## As built

- **`crates/heelr/src/playbook.rs`** lists, finds, and reads playbooks. A name is checked before any file is read, so `--playbook ../settings` names no file outside the folder.
- **The drover's template has one line for it:** when the task names a playbook, read it before planning, tell the engineer which stage the work is at, and let them skip or change a stage.
- **Not built yet:**
  - No setting names a default playbook, in `settings.json` or in a repository's `heelr.json`. [Heelr's settings](settings.md#heelrs-settings) holds counts and switches alone, and a playbook's name is text.
  - Nothing removes a space's playbook. Until a command does, `heelr up --playbook` with another playbook replaces it.
  - `heelr doctor` doesn't check that the playbooks folder holds any.
  - The panel doesn't show a space's playbook or its stage. Heelr doesn't record the stage: the drover says it in its terminal.
  - A playbook doesn't choose a review's reviewers. [PLAN.md: Reviewers as files](../PLAN.md#reviewers-as-files) is the decided design, and it isn't built.
  - `heelr demo` uses no playbook.
  - No command compares playbooks. A skill does it by hand: [Comparing playbooks](#comparing-playbooks).
  - No drover has moved real work by a playbook yet, so each one's wording is untested. Whether a stage goes as well from the summary as from the installed skill isn't tested either: items 22 and 23 of [PLAN.md: Decisions wanted](../PLAN.md#decisions-wanted).
