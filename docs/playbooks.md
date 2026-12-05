# Playbooks

A playbook is a Markdown file that says which stages a drover moves a space's work through, and what each stage asks of a worker. It guides the drover and enforces nothing: the checks, the review, and the engineer's gate stay Heelr's own. Built on 2026-12-04. A playbook also names the reviewers of its review, which was built on 2026-12-05: [Reviewers](#reviewers).

## The playbooks Heelr ships

Each is a starting point, written from an engineer's public, MIT-licensed skills. Heelr wrote each summary, and its author hasn't endorsed it. A playbook names the skill each stage comes from. It tells the drover to use that skill when it's installed, and to carry on from the summary when it isn't. `heelr up` doesn't check whether a skill is installed, so a playbook works with none of them.

| Playbook      | Stages                                              | Written from                                                                                                        |
| ------------- | --------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------- |
| `addy-osmani` | Define, plan, build, verify, review, ship           | [addyosmani/agent-skills](https://github.com/addyosmani/agent-skills)                                               |
| `matt-pocock` | Grill, research, spec, tickets, implement, review   | [mattpocock/skills](https://github.com/mattpocock/skills)                                                           |
| `lauren-tan`  | Plan, execute, quality, adversarial review, reflect | [poteto/noodle](https://github.com/poteto/noodle) and [poteto/brainmaxxing](https://github.com/poteto/brainmaxxing) |

- **Which skills went in:** the ones that fit work in any language and any repository, from the first question to the review. Each repository was read on 2026-12-04.
- **Which stayed out:** skills for one stack, such as `frontend-ui-engineering` and `react-best-practices`. Skills for one tool, such as Noodle's `schedule`. Skills that keep a memory between sessions, such as `brain` and `ruminate`, because a route and a brief already carry a space's context.
- **A stage that reviews is Heelr's review.** Each shipped playbook names the reviewers that [a run's review](review.md) starts, and its review stage says what each one reads for: [Reviewers](#reviewers).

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

- **The front matter is optional.** Heelr reads its `description` line and its `reviewers` line, and nothing else. The drover reads the whole file, so the body can take any form.
- **The shipped playbooks use one form:** a numbered stage with `Who`, then `Do` for a stage the drover does itself or `Brief` for one a run does, then a `Gate` or a `Done-criterion`. Copying one is the fastest start.
- **Keep it short.** The drover reads the playbook in every session. The shipped ones are about 3 KB each.
- **The drover's template wins.** A playbook can't have the drover push, merge, or skip a review: the template says its own rules come first, and the CLI enforces the checks and the review whatever a playbook says.

## Reviewers

A reviewer is a Markdown file that says what one reader of a round reads for. A playbook names the reviewers its review starts, and Heelr still runs the round: it freezes the work, starts each reviewer with a fresh context, records the findings, and has a verifier vote on them.

| Reviewer     | Reads for                                                                       | Written from                                                          |
| ------------ | ------------------------------------------------------------------------------- | --------------------------------------------------------------------- |
| `rules`      | The repository's own rules, in `REVIEW.md`. It's built in and reads every round | Heelr                                                                 |
| `security`   | Secrets, permissions, input that reaches a query or a command, personal data    | Heelr                                                                 |
| `adversary`  | The case that shows the change is wrong, traced through the code                | Heelr                                                                 |
| `ponytail`   | In order: correct, safe, fit for its load, tested, fast, and lean               | [DietrichGebert/ponytail](https://github.com/DietrichGebert/ponytail) |
| `spec`       | What the run's brief asked for: missing, not asked for, or done wrong           | [mattpocock/skills](https://github.com/mattpocock/skills)             |
| `five-axes`  | Correctness, readability, architecture, security, and performance               | [addyosmani/agent-skills](https://github.com/addyosmani/agent-skills) |
| `sceptic`    | Inputs that break the change, errors nobody handles, claims nobody proved       | [poteto/noodle](https://github.com/poteto/noodle)                     |
| `architect`  | The goal the structure serves, where it couples, and what it assumes            | [poteto/noodle](https://github.com/poteto/noodle)                     |
| `minimalist` | What can be deleted, and what solves a problem nobody has yet                   | [poteto/noodle](https://github.com/poteto/noodle)                     |

- **A playbook names them in its front matter,** split by commas: `reviewers: rules, spec`. `rules` reads every round whether the line names it or not, and Heelr starts it last.
- **Without the line, a review has `security`, `adversary`, and `rules`.** That's every space with no playbook, and a playbook of your own that names none.
- **The shipped playbooks add theirs to Heelr's three.** `addy-osmani` adds `five-axes`, which makes four reviewers a round. `matt-pocock` adds `spec`, which makes four. `lauren-tan` adds `sceptic`, `architect`, and `minimalist`, which makes six. To start fewer, copy the playbook to a new name and shorten its `reviewers` line.
- **Nothing limits how many a playbook names, and `heelr up` says what the list costs.** Each reviewer is an agent session, in every round of every run's review. A review of three rounds with four reviewers is twelve reviewer sessions for one run, before its verifiers. When a space has a playbook, `heelr up` prints the reviewers each round starts and says so, and `--json` gives them as `reviewers`.
- **`heelr reviewer list`** lists each reviewer a playbook can name with what it reads for, and `heelr reviewer show <name>` prints one. Both take `--json`.
- **`just install-playbooks` installs the shipped reviewers too,** into `reviewers/` beside `playbooks/`, by the same rule: a file of yours with another name is left as it is.
- **`heelr up --playbook` copies each named reviewer into the space,** as `reviewers/<name>.md` in its state folder, before anything starts. A name that's no reviewer starts nothing, and the error lists the ones there are. A round reads the copies, so an edit in the config folder doesn't change a review that's under way, and the work under review can't change its own reviewers.
- **A repository can turn one off.** `"review": {"spec": false}` in the `heelr.json` of a round's base leaves `spec` out, as `security` and `adversary` already could be. Nothing turns `rules` off but turning reviews off.
- **A reviewer records under its name.** Its terminal has the role `reviewer` and the label `heelr.reviewer=<name>`, and its brief gives `heelr review finding --reviewer <name>` and `heelr review done --reviewer <name>`. `--reviewer` takes only a reviewer the space's reviews have. `--reader` still works as another spelling of the flag.

### Writing a reviewer

Add `<name>.md` to `reviewers/` in Heelr's config folder, with the same kind of name a playbook takes, and name it in a playbook.

```markdown
---
description: One line that `heelr reviewer list` shows.
brief: true
---

Read the change for one thing, and say what that is.

- **A kind of defect:** what it looks like, and when to record it.
```

- **The file is only what to read for.** Heelr puts it in the reviewer's brief under `What to read for`, between the files of the round and how to record a finding. The file can't change how a finding is recorded, so leave out a report format of your own.
- **`brief: true` gives the reviewer the brief of the run that made the work,** as what the change must do. Leave it out for a reviewer that judges the code alone.
- **`rules` has no file.** A file named `rules.md` is ignored. A file named `security.md` or `adversary.md` replaces the one Heelr builds in.
- **Keep it short.** Every reviewer of every round reads its file. The shipped ones are under 2 KB each.

## Comparing reviewers

The `compare-reviewers` skill, in `.agents/skills/compare-reviewers/`, has an agent give one change to several reviewers and compare what each found. It uses the commands Heelr has. Written on 2026-12-05.

- **An arm for each reviewer.** Each arm is a space, a worktree with the change squashed onto the base as one commit, and a playbook of one line, `reviewers: <name>`. A worker with nothing to do delivers, and the watcher opens the round. `rules` reads every arm, because nothing turns it off.
- **Why not one round with every reviewer:** Heelr merges the findings on one line into one thread, and `heelr review diff --json` names only the most serious one's reviewer. Two reviewers that find the same defect would show as one. In an arm of its own, a reviewer shares a line only with `rules`.
- **What it compares:** each reviewer's findings by severity, the verifiers' verdicts, which defects the engineer already knew of it found and missed, and what no other reviewer found.
- **The engineer grades the findings without the reviewers' names,** from one shuffled list, before the comparison names them.
- **Two files come of it,** `findings.md` and `comparison.md`, in a trial folder outside the repository. The arms' worktrees are in a folder beside it, so no reviewer is near the list of known defects.
- **What it doesn't do:**
  - It gives no tokens or cost. The comparison keeps both columns for when Heelr reports them.
  - It reads the change once with each reviewer, and a reviewer's findings vary from run to run.
  - It proves no finding. A verdict is a verifier's, on the same model as the reviewers.
  - It doesn't show a reviewer's own severity on a line `rules` also found.
  - It starts a drover and a worker in each arm that do nothing, because only a delivery starts a playbook's reviewers. `heelr review start --read` starts `rules` alone.
  - It leaves every space, worktree, branch, and `compare-<reviewer>.md` for the engineer to remove.
- **Tried on 2026-12-05 with fake agents,** on an `hc` core of its own. With `ponytail` and `minimalist` in one round, two findings on one line came back as one thread under `ponytail`. With an arm for each, `heelr up` gave each arm its reviewer and `rules`, each round's base was the trial's base, and a line that `rules` shared came back under `reviewer` with the other finding in `merged`. Not tried: a real reviewer, the known defects, the engineer's grades, and the two files.

## As built

- **`crates/heelr/src/reviewers.rs`** lists, finds, and reads reviewers, and says which a round in a space starts. `crates/heelr/src/reviewer.rs` writes each one's brief.
- **`crates/heelr/src/playbook.rs`** lists, finds, and reads playbooks. A name is checked before any file is read, so `--playbook ../settings` names no file outside the folder.
- **The drover's template has one line for it:** when the task names a playbook, read it before planning, tell the engineer which stage the work is at, and let the engineer skip or change a stage.
- **Not built yet:**
  - No setting names a default playbook, in `settings.json` or in a repository's `heelr.json`. [Heelr's settings](settings.md#heelrs-settings) holds counts and switches alone, and a playbook's name is text.
  - Nothing removes a space's playbook. Until a command does, `heelr up --playbook` with another playbook replaces it.
  - `heelr doctor` doesn't check that the playbooks folder holds any.
  - The panel doesn't show a space's playbook or its stage. Heelr doesn't record the stage: the drover says it in its terminal.
  - `heelr up` says how many reviewers a round starts, and nothing says what they cost in tokens or money until the token report does.
  - A reviewer of your own needs a playbook that names it. No setting adds one to the reviews of a space with no playbook.
  - Every reviewer starts from the one template, so none runs on another model, and every one reads every round whatever the size of the change. Item 19 of [PLAN.md: Decisions wanted](../PLAN.md#decisions-wanted) has both.
  - The plan and the other docs still say reader for a reviewer, and the state files still record `rules` as `reviewer`.
  - No reviewer a playbook names has read real work yet, so each one's wording is untested.
  - `heelr demo` uses no playbook.
  - No drover has moved real work by a playbook yet, so each one's wording is untested. Whether a stage goes as well from the summary as from the installed skill isn't tested either: items 22 and 23 of [PLAN.md: Decisions wanted](../PLAN.md#decisions-wanted).
