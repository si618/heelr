# Playbooks

A playbook is a Markdown file that says which stages a drover moves a space's work through, and what each stage asks of a worker. It guides the drover and enforces nothing: the checks, the review, and the engineer's gate stay Heelr's own. Built on 2026-12-04.

## The playbooks Heelr ships

Each is a starting point, written from an engineer's public, MIT-licensed skills. Heelr wrote each summary, and its author hasn't endorsed it. A playbook names the skill each stage comes from. It tells the drover to use that skill when it's installed, and to carry on from the summary when it isn't. `heelr up` doesn't check whether a skill is installed, so a playbook works with none of them.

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

## As built

- **`crates/heelr/src/playbook.rs`** lists, finds, and reads playbooks. A name is checked before any file is read, so `--playbook ../settings` names no file outside the folder.
- **The drover's template has one line for it:** when the task names a playbook, read it before planning, tell the engineer which stage the work is at, and let the engineer skip or change a stage.
- **Not built yet:**
  - No setting names a default playbook, in `settings.json` or in a repository's `heelr.json`. [Heelr's settings](settings.md#heelrs-settings) holds counts and switches alone, and a playbook's name is text.
  - Nothing removes a space's playbook. Until a command does, `heelr up --playbook` with another playbook replaces it.
  - `heelr doctor` doesn't check that the playbooks folder holds any.
  - The panel doesn't show a space's playbook or its stage. Heelr doesn't record the stage: the drover says it in its terminal.
  - A playbook doesn't choose a review's reviewers. [PLAN.md: Reviewers as files](../PLAN.md#reviewers-as-files) is the decided design, and it isn't built.
  - `heelr demo` uses no playbook.
  - No drover has moved real work by a playbook yet, so each one's wording is untested. Whether a stage goes as well from the summary as from the installed skill isn't tested either: items 22 and 23 of [PLAN.md: Decisions wanted](../PLAN.md#decisions-wanted).
