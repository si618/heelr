# Playbooks

A playbook is a Markdown file that says which stages a drover moves a space's work through, and what each stage asks of a worker. It guides the drover and enforces nothing: the checks, the review, and the engineer's gate stay Heelr's own. Built on 2026-12-04. A playbook also names the reviewers of its review, which was built on 2026-12-05: [Reviewers](#reviewers).

## The playbooks Heelr ships

Each is one to explore, written from an engineer's public, MIT-licensed skills. Heelr wrote each summary, and its author hasn't endorsed it.

A playbook names the skill each stage comes from. It tells the drover to use that skill when it's installed, and to work from the summary when it isn't, so a playbook works with none of them. `heelr up` and `heelr doctor` warn of each skill the drover's agent can't load: [Checking a playbook's skills](#checking-a-playbooks-skills).

| Playbook      | Stages                                              | Written from                                                                                                        |
| ------------- | --------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------- |
| `addy-osmani` | Define, plan, build, verify, review, ship           | [addyosmani/agent-skills](https://github.com/addyosmani/agent-skills)                                               |
| `default`     | None: it names the reviewers of a review alone      | Heelr                                                                                                               |
| `lauren-tan`  | Plan, execute, quality, adversarial review, reflect | [poteto/noodle](https://github.com/poteto/noodle) and [poteto/brainmaxxing](https://github.com/poteto/brainmaxxing) |
| `matt-pocock` | Grill, research, spec, tickets, implement, review   | [mattpocock/skills](https://github.com/mattpocock/skills)                                                           |

- **Which skills went in:** the ones that fit work in any language and any repository, from the first question to the review. Each repository was read on 2026-12-04.
- **`addy-osmani` took five more on 2026-12-17,** read from its repository at `57d90c8`: `context-engineering` and `deprecation-and-migration` in Plan, `context-engineering` and `doubt-driven-development` in Build, and `security-and-hardening` and `performance-optimization` in Review, behind two of the axes `five-axes` judges. Each works in any language. Its skills for the front end alone stay out.
- **Which stayed out:** skills for one stack, such as `frontend-ui-engineering` and `react-best-practices`. Skills for one tool, such as Noodle's `schedule`. Skills that keep a memory between sessions, such as `brain` and `ruminate`, because a route and a brief already carry a space's context.
- **A stage that reviews is Heelr's review.** Each shipped playbook names the reviewers that [a run's review](review.md) starts, and its review stage says what each one reads for: [Reviewers](#reviewers).

## Using one

- **`just install-playbooks`** copies the shipped playbooks into `playbooks/` in Heelr's config folder, beside `settings.json`: [Heelr's settings](settings.md#heelrs-settings) says where that is on each platform. It leaves a playbook of yours with another name as it is, and replaces one with a shipped name. To change a shipped playbook, copy it to a new name and edit the copy.
- **`heelr playbook list`** lists each playbook in that folder with its description. `heelr playbook show <name>` prints one as a drover reads it. Both take `--json`. The list's JSON also has `reviewers`: the reviewers each round starts with each playbook, by the playbook's name, each once, with the default's for a playbook that names none.
- **A playbook lists the skills its stages come from,** split by commas in its front matter: `skills: to-spec, tdd`. `heelr playbook show` prints the line with the rest of the file, and `--json` gives the names as `skills`. Heelr refuses nothing without a skill. It warns of one the drover's agent can't load, and the drover uses each skill it has and the playbook's own words for the rest. A test keeps each shipped playbook's line the same as the skills its stages name.
- **`heelr up --playbook <name>`** starts the space's drover with that playbook. The command copies the file to `playbook.md` in the space's state folder, and the drover's task names the copy and says to read it before it plans.
- **Tab completes the name.** After `just install-completions`, Tab after `--playbook` offers the playbooks `heelr playbook list` lists, each with its description where the shell shows one. A config folder that can't be read offers none. Built on 2026-12-10.
- **The space keeps its playbook.** A later `heelr up` with no flag names the same copy, so a drover that takes over moves the work by the playbook the last one read. A change to the file in the config folder doesn't reach a space until `heelr up --playbook` names it again.
- **A live drover isn't given a new playbook.** A drover reads its playbook once, when it starts. So `heelr up --playbook` in a space with a live drover is refused, starts nothing, and names `heelr down --drover`.
- **A wrong name starts nothing.** The command reads the playbook before it starts the watcher, and its error lists the playbooks the folder holds.
- **A plain `heelr up` gives a space the `default` playbook,** when the space has none and its drover starts. `default` names the reviewers of a review and has no stages: `reviewers: security, adversary, standards`. A playbook with nothing after its front matter gives a drover nothing to read, so the drover isn't pointed at it and plans as its template says.
- **`default` is yours to change.** Edit `default.md` in the playbooks folder, for example to add a reviewer of your own to every space you start without a playbook. `just install-playbooks` installs it once and keeps yours after that. With no `default.md` there, Heelr uses the one it builds in, which `heelr playbook show default` prints.

## Checking a playbook's skills

`heelr up` and `heelr doctor` warn of each skill the space's playbook names that the drover's agent can't load, and name the fix. Built on 2026-12-17, after a space's drover couldn't load any of `addy-osmani`'s skills: all eight were in `~/.claude/skills/`, and `skillOverrides` in `~/.claude/settings.json` turned each one off.

- **A warning, never a refusal.** The drover works from the playbook's summary for a skill it can't load. `heelr up` prints `warning:` and its fix after it starts the drover, and `--json` gives them as `skills` and `skills_fix`. `heelr doctor` adds a `skills` check that warns, in a terminal of a space whose playbook names a skill.
- **It reads, and changes nothing.** Heelr never writes an agent's settings or installs a skill. The fix says what to do.
- **Claude Code alone.** The drover's agent is the program its template, `heelr-drover.md` in herdr-core's templates folder, runs: the word after `exec` in its `command:` line, which `just install-templates` writes, or else its first word. `heelr` there means `heelr start`, which runs Claude Code, the agent `heelr up` labels a drover with. For any program but `heelr` and `claude`, or with no template there, the check is skipped and says why.
- **Not installed:** no `<name>/SKILL.md` in `skills/` in Claude Code's config folder, which is `CLAUDE_CONFIG_DIR` or else `~/.claude`, or in `.claude/skills/` of the drover's folder or a folder above it, up to the repository's root, and no installed plugin provides it. That's where Claude Code loads a personal and a project skill. A name that holds a path, such as `../x`, counts as not installed.
- **From a plugin:** Claude Code records each plugin it installs in `installed_plugins.json` in its plugins root, which is `CLAUDE_CODE_PLUGIN_CACHE_DIR` or else `plugins/` in the config folder, with the plugin's `installPath`. A plugin provides a skill from `<installPath>/skills/<name>/SKILL.md`, or from a folder its manifest's `skills` field adds. That's enough, unless `enabledPlugins` sets the plugin, `<plugin>@<marketplace>`, to `false` in the highest settings file that names it, and the warning then names the plugin and the file. When the record is there and can't be read, the warning says a plugin might provide the skill, and the fix says to look in `/plugin` before installing it. With no record, no plugin is installed, and a missing skill gets the plain warning.
- **An install's scope:** a `user` install counts for every folder. A `project` or `local` install counts only for the repository it was installed for: the drover's folder is the install's `projectPath` or a folder below it, or `git rev-parse --git-common-dir` gives both the same folder, as it does for two worktrees of one repository. [Discover plugins](https://code.claude.com/docs/en/discover-plugins) says a project or local install is for one repository and doesn't name the field. `projectPath` is the one the record Claude Code 2.1.351 writes. An install with no `projectPath`, with another scope, or with a `projectPath` git can't answer for, gets the warning that it might not load here, with `/plugin` as the fix.
- **Turned off:** `skillOverrides` sets the skill to `off` or `user-invocable-only`, which both hide it from the agent. It doesn't apply to a skill from a plugin installed from a marketplace, so the check doesn't read it for one. `on` and `name-only` leave it to the agent. Each skill's value comes from the highest file that sets it: `.claude/settings.local.json` at the repository's root, then `.claude/settings.local.json` and `.claude/settings.json` of the drover's folder, then `settings.json` in the config folder. The root's local file is the main checkout's for a worktree, and isn't read on Windows, outside a repository, in a worktree of a bare repository, or when the root is the home folder, as Claude Code keeps the file in the start folder there. Claude Code's [settings page](https://code.claude.com/docs/en/settings) says so for version 2.1.211 and later, apart from the bare repository's case, which the docs don't cover and which was seen with Claude Code 2.1.352. It also keeps the file in the start folder when the root, its `.git`, or its `.claude` isn't the engineer's, which Heelr doesn't check. A file that isn't JSON is passed over. Managed settings aren't read.
- **Where it comes from:** Claude Code's [skills page](https://code.claude.com/docs/en/skills) and [settings page](https://code.claude.com/docs/en/settings), and its [plugin loading](https://code.claude.com/docs/en/plugins/loading) and [plugins reference](https://code.claude.com/docs/en/plugins-reference) pages, read on 2026-12-17 for Claude Code 2.1.351. [PLAN.md: Agent profiles](../PLAN.md#what-a-profile-holds) keeps it as the `skills` field of Claude Code's profile.
- **The drover's folder:** project skills and settings are read from the folder the space's live drover started in, which `hc ls` gives. With no live drover, they're read from the folder `heelr` runs in, which is where `heelr up` starts one.

## Checking a brief's skills

`heelr run start` warns when the space's playbook names skills that the worker's agent can load, and the run's brief names none of them. Built on 2026-12-28, after two runs on `addy-osmani` finished their build and verify stages without a playbook skill loaded: only the drover reads the playbook, and neither brief named one.

- **What it means:** the brief names no skill of the playbook, or only ones the worker can't load or might not. The warning says which, with the reason for each skill the brief names, lists the ones the worker can load, and gives the `hc send` command that names the ones its stage needs. It leaves the command out when the task never reached the worker, because the worker then has no brief, or its terminal has ended. The run has started all the same, and the command exits with 0. `--json` gives the same text as `skills_warning`, and leaves it out when there's nothing to warn of.
- **How a brief names a skill:** on a line that starts with `Skills to load first:`, with the names split by commas. Bold, backticks, a list's dash, and a plugin's name before the skill's, as in `agent-skills:tdd`, change nothing. A name anywhere else in the brief doesn't count, because `plan`, `testing`, and `research` are ordinary words. The drover's template gives the line.
- **How a brief says that no skill applies:** `Skills to load first: none`, for a stage with no skill or a run that only reads.
- **One name is enough.** Heelr doesn't know the run's stage, so it can't tell whether the skills a brief names are the right ones, or all of them.
- **It can't tell that the worker loaded a skill.** The worker's template tells it to load each skill the brief names, and to say when one won't load. Nothing checks that it did.
- **When it says nothing:** the space has no playbook, the playbook names no skill, or the worker can load none of them. A check that can't be made says nothing either, such as for a worker's template that's missing or runs an agent other than Claude Code.
- **Where it looks:** the same places as [the check of the drover's skills](#checking-a-playbooks-skills), for the agent the worker's template runs. Project skills are read from the folder the worker starts in, which is the run's own worktree with `--worktree`. A skill that only might load, such as one from a plugin whose install record names no repository, isn't among the ones it can load.
- **Not chosen:** Heelr doesn't give the worker the skills itself, because a skill belongs to a stage, and only the drover knows the run's stage.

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

- **The front matter is optional.** Heelr reads its `description` line, its `skills` line, and its `reviewers` line, and nothing else. The drover reads the whole file, so the body can take any form.
- **The shipped playbooks use one form:** a numbered stage with `Who`, then `Do` for a stage the drover does itself or `Brief` for one a run does, then a `Gate` or a `Done-criterion`. Copying one is the fastest start.
- **Keep it short.** The drover reads the playbook in every session. The shipped ones are about 3 KB each.
- **The drover's template wins.** A playbook can't have the drover push, merge, or skip a review: the template says its own rules come first, and the CLI enforces the checks and the review whatever a playbook says.

## Reviewers

A reviewer reads a round for one thing, and a Markdown file says what that is. A playbook names its reviewers, and Heelr still runs the round: it freezes the work, starts each reviewer with a fresh context, records the findings, and has a verifier vote on them.

| Reviewer     | Reads for                                                                    | Written from                                                          |
| ------------ | ---------------------------------------------------------------------------- | --------------------------------------------------------------------- |
| `standards`  | The standards of the repository under review, from its `REVIEW.md`           | Heelr, with a fallback drawn from the sources below                   |
| `security`   | Secrets, permissions, input that reaches a query or a command, personal data | Heelr                                                                 |
| `adversary`  | The case that shows the change is wrong, traced through the code             | Heelr                                                                 |
| `ponytail`   | In order: correct, safe, fit for its load, tested, fast, and lean            | [DietrichGebert/ponytail](https://github.com/DietrichGebert/ponytail) |
| `five-axes`  | Correctness, readability, architecture, security, and performance            | [addyosmani/agent-skills](https://github.com/addyosmani/agent-skills) |
| `sceptic`    | Inputs that break the change, errors nobody handles, claims nobody proved    | [poteto/noodle](https://github.com/poteto/noodle)                     |
| `architect`  | The goal the structure serves, where it couples, and what it assumes         | [poteto/noodle](https://github.com/poteto/noodle)                     |
| `minimalist` | What can be deleted, and what solves a problem nobody has yet                | [poteto/noodle](https://github.com/poteto/noodle)                     |
| `spec`       | What the run's brief asked for: missing, not asked for, or done wrong        | [mattpocock/skills](https://github.com/mattpocock/skills)             |

- **A playbook names them in its front matter,** split by commas: `reviewers: standards, spec`. The line is the whole list. A round starts each reviewer it names, once, in its order, and no other: Heelr adds none of its own. `standards` starts last, so its brief names only the reviewers that started.
- **Without the line, a review has the reviewers of the `default` playbook Heelr builds in:** `security`, `adversary`, and `standards`. That's a playbook of your own that has no line, and a space that has no copy of a playbook.
- **Each shipped playbook names the reviewers its own review skill asks for,** and none of the default's. `addy-osmani` names `five-axes`. `lauren-tan` names `sceptic`, `architect`, and `minimalist`. `matt-pocock` names `standards` and `spec`, the skill's two axes. To add `security` or `adversary` to one, copy the playbook to a new name and add it to its `reviewers` line.
- **Nothing limits how many a playbook names, and `heelr up` says what the list costs.** Each reviewer is an agent session, in every round of every run's review. A review of three rounds with three reviewers is nine reviewer sessions for one run, before its verifiers. When a space has a playbook, `heelr up` prints the reviewers each round starts and says so, and `--json` gives them as `reviewers`.
- **`heelr demo --playbook <name>` tries one** on the demo's sample repository: [docs/demo.md](demo.md). A demo without the option has the `default` playbook.
- **`heelr reviewer list`** lists each reviewer a playbook can name with what it reads for, and `heelr reviewer show <name>` prints one. Both take `--json`.
- **`just install-playbooks` installs the shipped reviewers too,** into `reviewers/` beside `playbooks/`, by the same rule: a file of yours with another name is left as it is.
- **`heelr up --playbook` copies each named reviewer into the space,** as `reviewers/<name>.md` in its state folder, before anything starts. A name that's no reviewer starts nothing, and the error lists the ones there are. A round reads the copies, so an edit in the config folder doesn't change a review that's under way, and the work under review can't change its own reviewers.
- **A round keeps the reviewers it started with,** in `reviews/<worktree>.round-<n>.reviewers` in the space's state folder, written before the first one starts. If `heelr up --playbook` changes the playbook while a round is being read, that round still waits for its own reviewers and takes their findings, and the new list starts with the next round. A reviewer of the old list that hadn't started yet can't start, because its copy went with the old playbook, and Heelr says which one.
- **A repository can turn one off.** `"review": {"spec": false}` in the `.heelr.json` of a round's base leaves `spec` out, and any reviewer's name works the same way, `standards` among them. A round needs a reviewer, so when the file turns off every one a round has, the first of the round's list reads it and the watcher says so. `"review": false` turns reviews off.
- **A reviewer records under its name.** Its terminal has the role `reviewer` and the label `heelr.reviewer=<name>`, as every reviewer's has since 2026-12-15, and its brief gives `heelr review finding --reviewer <name>` and `heelr review done --reviewer <name>`. `--reviewer` takes only a reviewer the round has. `--reader` still works as another spelling of the flag.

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
- **`skill:` names the published skill the file was written from,** beside `source:`, as each shipped one does. It's a record of where the text came from, and `heelr reviewer show --json` gives it as `skill`. A reviewer reads its file and never the skill, so a review reads the same on every machine, and the work under review can't change it by changing a skill in the repository.
- **`standards` judges by the standards of the repository under review, and its file says where they are.** `reviewers/standards.md` points the reviewer at that repository's `REVIEW.md`. Without one, it points at its `AGENTS.md` and any instruction file for one agent, such as `CLAUDE.md`. A repository can have none of them, or files that don't say how code is written or reviewed. Then the file lists what to read for in any codebase: correctness, edge cases, security and data, errors, tests, readability, consistency, complexity, and docs. A point the repository's files decide follows them. The list came on 2026-12-10, in place of one line. The standards themselves stay in the repository under review, so each repository sets its own. Heelr's own `REVIEW.md` is read only when Heelr is the repository under review. Heelr adds two lines to the reviewer's brief. The first says how to read the `REVIEW.md` the round froze, or that there isn't one. The second names the round's other reviewers that read it. `standards` reads for security and data only when no `security` reviewer reads the round.
  - A file named `rules.md` or `reviewer.md` is ignored, because each is a name `standards` had.
- **A file of yours can replace `standards`, `security`, or `adversary`,** when the space's playbook names it in a `reviewers:` line, as `default` does. A space with no copy of a playbook, or with one that has no such line, reads the three Heelr builds in, whatever the config folder holds.
- **`verifier` and `fixes` can't name a reviewer.** A round keeps a file of its own under each name, beside its reviewers' briefs, so Heelr refuses a playbook that names either and leaves the file out of the list.
- **Keep it short.** Every reviewer of every round reads its file. The shipped ones are under 2.5 KB each.

## Comparing playbooks

The `compare-playbooks` skill, in `.agents/skills/compare-playbooks/`, has an agent run one task under several playbooks and compare the results. It's the trial that [PLAN.md: Comparing playbooks on the same task](../PLAN.md#comparing-playbooks-on-the-same-task) proposes, done by hand with the commands Heelr has. Written on 2026-12-05.

- **An attempt for each playbook, and one with none.** Each attempt is a worktree from the same commit, a space that `herdr-app do space.new` makes, and a drover that `heelr up --space <id> --playbook <name>` starts in the worktree's folder. An attempt is named by a letter, so no branch, folder, or space names its playbook.
- **The answers are written first.** The agent lists what a drover is likely to ask, and the engineer answers each question once, in `answers.md`. The engineer then answers every drover in the sheet's words.
- **What it collects:** from `heelr status --json`, the attempt's runs, whether each one's checks passed, and when its newest news came. The status shows only the five newest items of news, so the skill counts runs from the terminals and the inbox. From `heelr review diff --json`, each worktree's rounds and its findings by severity. From git, the diff and its size.
- **A fresh agent grades each diff.** It reads the task, a rubric, and one diff, and isn't told the playbook. The engineer's own grade has a column beside it, and the playbooks' names are added once the engineer has graded.
- **One file comes of it,** `comparison.md` in a trial folder outside the repository, with the diffs and the key beside it.
- **Claude Code reads a skill from `.claude/skills/` alone,** so `.claude/skills/compare-playbooks/SKILL.md` is a few lines that say to read the skill in `.agents/skills/`. A file was chosen over a symbolic link because git on Windows checks a link out as a text file unless symbolic links are turned on. Read from [Claude Code's skills page](https://code.claude.com/docs/en/skills) on 2026-12-05, and checked on Claude Code 2.1.337, which listed the skill with that file and didn't without it.
- **The skill follows the [Agent Skills specification](https://agentskills.io/specification),** read on 2026-12-05: a folder named as the skill's `name`, and a `SKILL.md` with `name` and `description` in its front matter.
- **What it doesn't do:**
  - It gives no tokens or cost. The comparison keeps both columns for when Heelr reports them.
  - It runs each attempt once, and an agent's results vary, so a small difference between two attempts says nothing.
  - Its judge might favour work its own model wrote. The comparison names the judge's model and each attempt's.
  - It doesn't compare reviewers. Each attempt's review has the reviewers its playbook names, so the findings of two attempts differ by who read the work as well as by the work. The comparison names each attempt's reviewers beside its findings. Comparing reviewers on one change is a skill of its own: [Comparing reviewers](#comparing-reviewers).
  - It doesn't seal an attempt off. Each attempt's worktree is outside the trial folder, which holds the key and the answers, but git lists every attempt's worktree and branch.
  - It leaves every space, worktree, and branch for the engineer to remove.
- **Tried on 2026-12-05 with fake agents,** on an `hc` core of its own, with two attempts from one commit. `heelr up --space` started a drover and a watcher for each attempt, and copied the playbook into the one that named it. A fake worker delivered in each, and the status, the rounds, a confirmed `should` finding, and each diff's size were read as the skill says. `herdr-app do space.new` was run once in the app, and printed the space's id. Not tried: an attempt with a real drover, the answers, the judge, and the comparison file.

## Comparing reviewers

The `compare-reviewers` skill, in `.agents/skills/compare-reviewers/`, has an agent give one change to several reviewers and compare what each found. It uses the commands Heelr has. Written on 2026-12-05.

- **A read for each reviewer.** Each read is a space, a worktree with the change squashed onto the base as one commit, and a playbook of one line, `reviewers: <name>`, under a name the trial numbers. A worker with nothing to do delivers, and the watcher opens the round, which starts that reviewer alone. `standards` is compared like any other.
- **Why not one round with every reviewer:** Heelr merges two findings on one line that the verifiers say are one defect, and `heelr review diff --json` names only the most serious one's reviewer. Two reviewers that find the same defect would show as one. In a read of its own, every finding is the reviewer's.
- **What it compares:** each reviewer's findings by severity, the verifiers' verdicts, which of the engineer's known defects each reviewer found and missed, and what no other reviewer found. A finding matches a defect, or another read's finding, by its file, its lines, and its failure.
- **The engineer grades the findings without the reviewers' names,** from one shuffled list, before the comparison names them.
- **Two files come of it,** `findings.md` and `comparison.md`, in a trial folder outside the repository. The reads' worktrees are in a folder beside it, so no reviewer is near the list of known defects.
- **What it doesn't do:**
  - It gives no tokens or cost. The comparison keeps both columns for when Heelr reports them.
  - It reads the change once with each reviewer, and a reviewer's findings vary from run to run.
  - It proves no finding. A verdict is a verifier's, on the same model as the reviewers.
  - It doesn't show the text of a finding that the verifiers said is the same defect as a more serious one on its line. Heelr gives that finding's id and votes, so the skill counts it with a severity of `unknown`.
  - It starts a drover and a worker in each read that do nothing, because only a delivery starts a playbook's reviewers. `heelr review start --read` starts `standards` alone.
  - It leaves every space, worktree, branch, and playbook file for the engineer to remove.
- **Tried on 2026-12-05 with fake agents,** on an `hc` core of its own. With `ponytail` and `minimalist` in one round, two findings on one line came back as one thread under `ponytail`. With a read for each, each round's base was the trial's base. `standards` then read every round beside the read's reviewer. Since 2026-12-07 a round starts only the reviewers its playbook names, and the skill hasn't been tried since. Not tried: a real reviewer, the known defects, the engineer's grades, and the two files.

## As built

- **`crates/heelr/src/reviewers.rs`** lists, finds, and reads reviewers, and says which a round in a space starts. `crates/heelr/src/reviewer.rs` writes each one's brief.
- **`crates/heelr/src/skills.rs`** finds the skills a space's playbook names that Claude Code can't load. `crates/heelr/src/doctor/skills.rs` is doctor's check, and `crates/heelr/src/run/skills.rs` is the check of a run's brief.
- **`crates/heelr/src/playbook.rs`** lists, finds, and reads playbooks. A name is checked before any file is read, so `--playbook ../settings` names no file outside the folder.
- **The drover's template has two lines for it.** When the task names a playbook, read it before planning, tell the engineer which stage the work is at, and let them skip or change a stage. And a brief names the installed skills of the run's stage.
- **Not built yet:**
  - No setting names another playbook as the default, in `settings.json` or in a repository's `.heelr.json`. The default is the playbook named `default`. [Heelr's settings](settings.md#heelrs-settings) holds counts and switches alone, and a playbook's name is text.
  - Nothing removes a space's playbook. Until a command does, `heelr up --playbook` with another playbook replaces it.
  - `heelr doctor` doesn't check that the playbooks folder holds any.
  - The panel doesn't show a space's playbook or its stage. Heelr doesn't record the stage: the drover says it in its terminal.
  - `heelr up` says how many reviewers a round starts, and nothing says what they cost in tokens or money until the token report does.
  - A reviewer of your own needs a playbook that names it, which can be `default`.
  - Every reviewer starts from the one template, so none runs on another model, and every one reads every round whatever the size of the change. [PLAN.md: Models](../PLAN.md#models) designs a reviewer on another model, and [PLAN.md: Reviewers by the size of the change](../PLAN.md#reviewers-by-the-size-of-the-change) is open.
  - No reviewer a playbook names has read real work yet, so each one's wording is untested.
  - No command compares playbooks. A skill does it by hand: [Comparing playbooks](#comparing-playbooks).
  - No drover has moved real work by a playbook yet, so each one's wording is untested. Whether a stage goes as well from the summary as from the installed skill isn't tested either: [PLAN.md: Whether a playbook's summary is enough](../PLAN.md#whether-a-playbooks-summary-is-enough).
