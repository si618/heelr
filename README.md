<h1 align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="website/pages/assets/brand/heelr-lockup-tagline-dark.svg">
    <img src="website/pages/assets/brand/heelr-lockup-tagline.svg" alt="Heelr: bring your agents to heel" width="520">
  </picture>
</h1>

Heelr gives a [Herdr](https://herdr.dev) space one lead agent, the drover, that moves a herd of coding agents through a piece of work. By default, the drover and its workers follow the conventions of the repository they work in. To explore another way of working, you choose a playbook, which defines the stages the work moves through. Heelr always checks and reviews each agent's work before it reaches you, and nothing is pushed or merged unless you ask.

Heelr is named after the Blue Heeler, an [Australian Cattle Dog](https://en.wikipedia.org/wiki/Australian_Cattle_Dog) that helps a drover move a herd along a stock route. It's built with the help of [awesome humans](https://awesome-humans.net).

> [!NOTE]
> Heelr is in development, and it has no releases yet.

![Heelr architecture: the Herdr app and the agents in herdr-core terminals call the heelr CLI, which alone writes state and publishes the progress report](assets/architecture.svg)

The drover, its workers, the inbox, the progress report, the review of a run, and reading a pull request from GitHub are built. The drover route, the space's plan, is built as far as its file and `heelr route`. The [roadmap](roadmap.yaml) says what comes next, and why. [PLAN.md](PLAN.md) has the design, the files under [docs/](docs/) say what each part does as built, and [DESIGN.md](DESIGN.md) says how a view looks.

## Trying it

You need the Herdr app, `hc`, Rust, [just](https://just.systems), and Node.js.

```bash
just install-cli                          # build the CLI and the fake agent, and copy them beside hc
just install-mods <your Herdr app home>   # for example /mnt/c/Users/<you>/.config/herdr-app
just install-templates                    # the agent templates, where herdr-core reads them
just install-playbooks                    # optional: the playbooks and reviewers Heelr ships
heelr dock                                # optional: the panels and a signal, in the layout the app shows
just install-completions                  # optional: Tab completes heelr's commands in your shell
```

`just install-cli` copies the CLI to `~/.local/bin` when you can't write to the folder `hc` is in, as when a package installed `hc`. It says so when the folder it copied to isn't on your `PATH`.

`heelr --version` prints the commit `just install-cli` built from, such as `heelr 0.0.0 (d5ce815)`. It adds `dirty` when the tree had uncommitted changes, and prints `(unknown)` for a build without the recipe.

Run `heelr doctor` to check the install. It names the command that fixes each fault it finds. After you update Heelr, run the first three again. `heelr doctor` warns when `main` in the checkout has commits the CLI doesn't, the templates come from another commit, or a space's watcher still runs an older `heelr`.

A live watcher keeps the `heelr` it started with, so update in this order: `heelr down` in each space, then `just install-cli` and the rest, then `heelr up` in each space. `heelr down` also starts an agent that reads what the space's agents learned, when there's something to read. `just install-cli` ends by naming any watcher still on another build, and restarts none.

To see all of it without a model, run `heelr demo --fake` in any terminal. It takes about 50 seconds, and `heelr demo end` removes it and keeps what its agents learned. [The demo](#the-demo) says more.

## Using it

### The drover and its workers

- **`heelr up`** in a terminal of a space starts the space's drover, which asks what the space is for, and its watcher, which runs with no tab. `--playbook <name>` gives the drover a [playbook](#playbooks).
- **`heelr pause`** pauses every Heelr agent in the space: it stops each working turn, and the watcher holds its news until **`heelr resume`** resumes them.
- **`heelr down`** ends the watcher, and `heelr down --drover` ends both. It then starts an agent that reads what the space's agents learned and suggests changes, when there's something to read: [docs/learnings.md](docs/learnings.md#the-reflector). When news goes missing, `heelr up --debug` starts a watcher that prints each event it reads.
- **`heelr run start <name> --brief <file>`** starts a worker by hand, and `--brief -` reads the brief from standard input. The drover does the same for each piece of its plan. `--worktree` first makes the run a worktree and a branch of its own, so writers can work alongside each other.
- **`heelr reflect show`** prints those suggestions. Nothing acts on one until you do.
- **`heelr status`** lists the space's terminals and what each last reported.
- **`heelr --skill`** prints the manual an agent reads to use `heelr`, as `hc --skill` does for `hc`. Point an agent that Heelr didn't start at it.

The `heelr` panel shows what waits on you, then the herd. A click on a row goes to its terminal. `Heelr Debug` at its foot opens a dialog with the news of the last 7 days, what the watcher did, and what the space's state holds.

To dock the panel, run `heelr dock`. It adds the panel to the layout the app shows, and a signal with no height under the list of spaces. When Reavr's mod is installed, its panel for pull requests goes under Heelr's. The rest of the layout stays as it is. `heelr undock` takes them out again. `Heelr: show or hide the panel` in the command palette hides and shows the panel. A Heelr button in your own tab bar mod does too, and takes its colour from what waits in every space. Resting the pointer on it lists each space's drover, with `Space Station`, `New Space`, `Review a pull request`, `Run Demo`, `Doctor`, and `Help`: [docs/dock.md](docs/dock.md#the-tab-bars-heelr-button) has the snippet. The panel's label starts, pauses, resumes, or ends the space. In a layout without them, `herdr-app do mod.open --name heelr` opens the panel as a dialog. For the details, see [docs/dock.md](docs/dock.md).

### Playbooks

![Three playbooks, each a row of stages the drover moves a space's work through, with Heelr's checks and review under every one](assets/playbooks.svg)

A repository's own conventions come first. A mature project keeps its way of working in its `AGENTS.md`, or a file for one agent such as `CLAUDE.md` or `GEMINI.md`, with files such as `REVIEW.md` and `DESIGN.md` beside them. Heelr works by them. The `default` playbook adds no stages, and its `standards` reviewer judges a change by the repository's `REVIEW.md`, then its instruction files. The drover reads them before it plans, and a worker before it changes anything. Where a playbook's stage conflicts with them, the drover follows the repository and tells you: [PLAN.md: The repository's conventions first](PLAN.md#the-repositorys-conventions-first).

Playbooks are for exploring. Use one to try another engineer's skills, or to compare ways of working on one task, especially when a project is new and has no conventions of its own. When a way of working suits a project, write it into the project's `AGENTS.md`, so every agent and engineer follows it, with Heelr or without. A team with one playbook for all its repositories can point to it from each `AGENTS.md`, and the playbook is then one of the repository's conventions.

A playbook is a Markdown file that tells the drover which stages to move the work through, and what each stage asks of a worker. Without one, a space gets the `default` playbook, which has no stages: the drover plans as its own instructions say, and a review has the three reviewers that `default` names.

- **`heelr playbook list`** lists the playbooks you have, and `heelr playbook show <name>` prints one.
- **`heelr up --playbook <name>`** starts the space's drover with one. The space keeps a copy, so a drover you start later reads the same playbook.

Heelr ships three to explore, each written from an engineer's public skills:

| Playbook      | Stages                                              | Written from                                                                                                        |
| ------------- | --------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------- |
| `addy-osmani` | Define, plan, build, verify, review, ship           | [addyosmani/agent-skills](https://github.com/addyosmani/agent-skills)                                               |
| `lauren-tan`  | Plan, execute, quality, adversarial review, reflect | [poteto/noodle](https://github.com/poteto/noodle) and [poteto/brainmaxxing](https://github.com/poteto/brainmaxxing) |
| `matt-pocock` | Grill, research, spec, tickets, implement, review   | [mattpocock/skills](https://github.com/mattpocock/skills)                                                           |

To write your own, add `<name>.md` to `playbooks/` in Heelr's config folder. A playbook guides the drover and turns nothing off: the checks and the review run whatever it says. [docs/playbooks.md](docs/playbooks.md) has the form and the rules.

A playbook also names its reviewers. A reviewer reads a round for one thing, and a Markdown file says what that is.

- **`heelr reviewer list`** lists the reviewers you have, and `heelr reviewer show <name>` prints one. Heelr builds in `standards`, `security`, and `adversary`, and ships six more, such as `spec` and `ponytail`. `standards` judges a change by the standards of the repository under review: its own `REVIEW.md` when it has one, and else its `AGENTS.md` and any instruction file for one agent, such as `CLAUDE.md`.
- **To use one,** name it in a playbook's front matter: `reviewers: standards, spec`. The line is the whole list: a round starts the reviewers it names and no other. Without the line, a review has the three that `default` names. To change the reviewers of every space you start without a playbook, edit the `default` playbook.
- **To write your own,** add `<name>.md` to `reviewers/` in Heelr's config folder, beside `playbooks/`, and name it in a playbook. The file holds only what to read for: Heelr still freezes the round, records the findings, and has a verifier vote on them.
- **Each reviewer is an agent session** in every round of a review, and `heelr up` says how many your playbook starts.

[docs/playbooks.md: Reviewers](docs/playbooks.md#reviewers) lists them all, and [Writing a reviewer](docs/playbooks.md#writing-a-reviewer) has the form.

### The inbox

`heelr inbox` lists what waits on you, the most urgent first: each blocked agent, each run that failed, ended its turn, or is ready, each delivery whose review waits for `heelr up`, and each review that holds a comment you haven't submitted. A run under review isn't listed until its review ends, and a run you gave a verdict on leaves the list. A finding confirmed after you approved a run puts it back.

### Checks

To have a run checked before you look at it, add a `.heelr.json` at the root of the repository:

```json
{
  "checks": [["just", "verify"]]
}
```

Each check is a program and its arguments, and no shell reads it. A worker ends its run with `heelr run deliver`, which runs each check and stops at the first that fails. A repository with no `.heelr.json` has no checks.

### Reviews

![A run's review: a worker delivers, the watcher opens a round, its reviewers and a verifier judge it, and the findings go back to the worker until a round is clean or three have run](assets/reviews.svg)

When a worker delivers a run, the watcher starts its review, with no command from you:

1. The watcher freezes the worktree as a round, and starts three fresh agents to read it: a reviewer, a security reviewer, and an adversarial reviewer.
2. A verifier tries to refute each finding, and votes.
3. The confirmed findings of `should` or `must` go back to the worker.
4. The worker fixes or declines each, and delivers again, which opens the next round.

A round leaves out a new file over 1 MiB, or one named like a secret, such as `.env`, until it's committed. The review names each one, and `heelr review start --include <path> --read` opens a round with it in and has it read.

The review ends when a round leaves nothing to fix, and the run is then ready for you. After three rounds in a row with findings, or with a finding of `should` or `must` that no verifier judged, it stops and waits for you. `Fix it` and `Send` give the worker up to three more.

You review a run in the Herdr app: click `Review` on the run in the panel's inbox. The pane shows the round's files as a tree, and the file you choose as a diff, with each finding and comment under its line. The list on the left says what you still have to decide.

- **Decide:** `Fix it` asks for the change, `Leave it` asks for none, and `Ask` sends a question at once. No answer changes code until you choose `Fix it`.
- **Comment:** click a line and type. A click on another line makes a range.
- **Finish:** `Finish review` lists what goes to the worker, and what isn't included. Its one button is `Send 2 fixes`, or `Approve round 4` when there's nothing to fix. While the worker is still fixing something, approving takes a second press.
- **Keys:** `?` in the header opens Heelr Help, which lists them.

Every action is also a command, such as `heelr review show`, `heelr review decide`, and `heelr review finish`. `heelr review --help` lists them, and [docs/review.md](docs/review.md) says what each does.

### Settings

A repository's `.heelr.json` can turn parts of a review off, and set its numbers:

| Setting                          | What it does                                          | Default |
| -------------------------------- | ----------------------------------------------------- | ------- |
| `"review": false`                | Turns reviews off                                     | On      |
| `"review": {"security": false}`  | Turns the security reviewer off                       | On      |
| `"review": {"adversary": false}` | Turns the adversarial reviewer off                    | On      |
| `"review": {"rounds": 2}`        | Rounds in a row with findings before a review stops   | 3       |
| `"review": {"clean_rounds": 2}`  | Rounds in a row with nothing to fix that end a review | 1       |
| `"review": {"verifiers": 3}`     | Verifiers that vote on each finding                   | 1       |

The watcher reads the file from the commit the work started from, so a change can't turn its own review off.

Your own settings are in `settings.json` in Heelr's config folder: `~/.config/heelr/` on Linux, `%APPDATA%\heelr\` on Windows, and `~/Library/Application Support/heelr/` on macOS. They hold the three numbers above, which a repository's `.heelr.json` overrides, and the ones below. A space can have its own values too, which win over both: `heelr up --set review.rounds=5` or `heelr settings set --space <id> review.rounds 5` sets one.

| Setting           | What it sets                                                                            | Default           |
| ----------------- | --------------------------------------------------------------------------------------- | ----------------- |
| `news.days`       | `heelr status` hides news older than this many days                                     | 7                 |
| `clean.auto`      | Removes finished runs and other leftovers once they're older than `news.days`           | `false`           |
| `reflect.on_down` | At `heelr down`, an agent reads what the space's agents learned and suggests changes    | `true`            |
| `review.layout`   | How a review's diff opens: `unified`, `split`, or `auto`, which splits a wide pane      | `unified`         |
| `review.colours`  | The colours of a review's diff: `green-red`, or `blue-orange` for a colour-blind reader | `green-red`       |
| `models.drover`   | The model the drover starts on, such as `opus`                                          | Claude Code's own |
| `models.worker`   | The model a worker starts on                                                            | Claude Code's own |
| `models.reviewer` | The model each reviewer starts on, and `models.reviewers.<name>` the model of one       | `models.worker`   |
| `models.verifier` | The model each verifier starts on                                                       | `models.reviewer` |

A repository's `.heelr.json` overrides a model too. An agent that's running keeps the model it started on.

To change one, click `Heelr Settings` at the foot of the panel, or run `heelr settings set news.days 14`. The dialog lists Claude Code's model aliases, such as `sonnet`. For any other model, or a named reviewer's first one, use the command. `heelr settings show` lists each with its value. Heelr records each change it makes, and a change written into a `settings.json` by hand is news in each space, saying the change log doesn't record it. Only you can change a setting, because each of these commands refuses an agent's terminal.

### The progress report

`heelr report render` writes one HTML page that shows the space's runs and news, for someone outside Herdr.

- **`heelr report on`** has the watcher render it again at each change, until `heelr report off`.
- **`heelr report file <path>`** copies the page to a path you choose after each render.
- **`heelr report artifact`** has the drover publish it as an artifact, which needs an agent that can publish one. Today that's Claude Code. The artifact is private until you share it.

### Cleaning up

A space keeps what every run and review left. `heelr clean` lists what's left of runs that are over, and of spaces that have closed, and removes nothing. `heelr clean --yes` removes it, and `Heelr Clean up` in the panel opens a dialog that shows each thing with its content, and removes it when you click `Clean up`. With `clean.auto` on, the watcher does it for you.

### The demo

`heelr demo` runs a drover, two workers that each do one small task unless you name others, and the review of each. It runs them in a space of its own, `heelr-demo`, or `heelr-demo-fake` with `--fake`, on a small repository it makes with no remote. `heelr demo end` stops it, keeps what its agents learned, and removes everything else it wrote. It then starts an agent that reads what they learned: `heelr reflect show --demo` prints what it suggests, and `--no-reflect` starts none.

- **With real agents,** it costs their model turns, and Claude Code asks once whether you trust the new repository. The drover asks you to review each run, and the demo is finished once you've approved them all. `--playbook` chooses a playbook, `--set` a model or a review setting, and `--task` what a run does, once for each of up to three.
- **With `--fake`,** every agent is `heelr-fake-agent`, which plays a script. It costs nothing, takes a playbook's reviewers, and plays your part of the review too.

## Privacy

Heelr has no account and no usage telemetry, and it keeps what it stores in plain files on your machine. The programs it starts do send data: your coding agents send what they read to their provider, and `heelr pr review` asks GitHub, as an open review of a pull request does every 2 minutes. [docs/privacy.md](docs/privacy.md) says what's stored, what leaves your machine, and how to remove it.

## Repository layout

| Path                       | Holds                                                                                                |
| -------------------------- | ---------------------------------------------------------------------------------------------------- |
| `.agents/skills/`          | The agent skills for work on Heelr, such as `compare-playbooks`, which trials playbooks on one task. |
| `.claude/skills/`          | A pointer to each of those skills, because Claude Code reads skills from this folder alone.          |
| `assets/`                  | The diagrams this README shows.                                                                      |
| `crates/heelr/`            | The `heelr` CLI, in Rust. It alone writes Heelr's state.                                             |
| `crates/heelr-fake-agent/` | A program that stands in for a coding agent, for the tests and `heelr demo --fake`.                  |
| `crates/reavr/`            | Reavr: raid your pull requests for faults. It reads one from GitHub, for `heelr pr review`.          |
| `DESIGN.md`                | Where things go in a view, the colours, and the wording.                                             |
| `docs/`                    | What each part does as built, with its history.                                                      |
| `justfile`                 | Every local and CI entry point. Run `just` to list the recipes.                                      |
| `mods/`                    | The Herdr app mods: the `heelr` panel, the review pane, and the settings dialog.                     |
| `PLAN.md`                  | The design and the decisions.                                                                        |
| `playbooks/`               | The playbooks Heelr ships, which `just install-playbooks` copies to your config folder.              |
| `reviewers/`               | The reviewers a playbook can name, which `just install-playbooks` copies too.                        |
| `templates/`               | The `hc` agent templates for the drover, the worker, the reviewer, the verifier, and the reflector.  |
| `website/`                 | The heelr.dev site: Zensical pages and configuration, and the Cloudflare deployment.                 |

## Working here

For the workflow, the checks, and the writing style, see [AGENTS.md](AGENTS.md). You need [just](https://just.systems), [uv](https://docs.astral.sh/uv/), Node.js, and Rust.

```sh
just install      # the Node and Python tools, at the versions the lock files pin
just check        # formatting, lint, types, and spelling
just verify       # just check, the Rust lint, and the tests
just site-serve   # serve the site locally, rebuilding on each change
just site-build   # build website/build/public/, failing on any broken link
```

A pull request that changes `website/` deploys a preview, and GitHub links it from the pull request. A merge to `main` that changes `website/` deploys to heelr.dev.

## Licence

Heelr is licensed under the [Apache License 2.0](LICENSE).
