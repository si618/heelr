# Architecture

This file maps Heelr's code: where each part lives, and what must hold between the parts. For the design, its phases, and the decisions, see [PLAN.md](PLAN.md). For what each part does as built, see the files under [docs/](docs/).

## Bird's-eye view

Heelr gives a Herdr space one lead agent, the drover, that moves a herd of coding agents along a planned route. The `heelr` CLI is the single writer of Heelr's state. The drover, its workers, a review's reviewers and verifiers, and the Herdr app mods all call `heelr`, and none of them writes a state file. `hc` (herdr-core) runs every agent. One watcher for each space, `heelr watch`, follows the space's `hc` events, records each run's news, and moves each review on with no model turn. A mod is a view: it runs `heelr … --json` and draws what that prints.

## Code map

### The workspace

- **`crates/heelr/`:** The `heelr` CLI. Every file under `src/` belongs to the library, apart from `src/bin/heelr/`, so a test can call a command's behaviour without starting a process.
- **`crates/heelr-fake-agent/`:** A program that stands in for a coding agent. It plays a scenario for the tests and `heelr demo --fake`. Start at `src/lib.rs`.
- **`crates/reavr/`:** Reads a pull request from its provider. `src/link.rs` parses its link, `src/provider.rs` asks `gh` or the `fake` provider, and `src/error.rs` says what went wrong. It depends on nothing of Heelr's.

### The binary

`crates/heelr/src/bin/heelr/main.rs` parses the arguments with clap, calls `dispatch.rs`, and prints. The `Command` enum in `args.rs` lists the top-level commands in the order `heelr --help` gives them. `dispatch.rs` runs each command on the library, and the commands with subcommands of their own have a file each, such as `review.rs` and `run.rs`. `support.rs` holds what several share, and `tests.rs` checks the diagrams, the manual, and completion against the commands. `skill.md` is the manual `heelr --skill` prints for an agent.

### The library

Start at `crates/heelr/src/lib.rs`, which declares every module. Each module's `//!` comment says what it holds, and a file's second topic lives in a folder of the same name, such as `hc/event.rs`.

- **State:** `state.rs` finds the state folder and holds `Space`, which names each file in a space's folder, or in what's kept of a demo, `Log`, the append-only JSON lines log, which appends under a file lock, and `write_whole`, which replaces a whole file such as `demo.json` by writing a copy and moving it into place, with no lock of its own. `space_state.rs` reads the folder for `heelr state` and the debug dialog, and never writes.
- **herdr-core:** `hc.rs` defines the `Hc` trait, and every call to `hc` goes through it. `hc/cli.rs` runs the real `hc`, and `hc/fake.rs` gives tests a fixed set of terminals. `hc/event.rs` parses `hc events`, `hc/terminal.rs` reads a terminal's labels and status, and `hc/launch.rs` starts a template in a new terminal.
- **git and checks:** `git.rs` holds the git helpers, including the commit a round freezes with a temporary index. `git/worktree.rs` adds and removes a run's worktree, and `git/merges.rs` finds what a branch merged in. `demo::init_repo` also runs `git`, to create the demo's repository. `checks.rs` runs the checks in a repository's `.heelr.json`, and its `in_folder` starts `git` and each check with git's repository variables cleared.
- **A space's life:** `up.rs` starts the drover and the watcher, and `up/watcher.rs` starts the watcher again with `revive` when it ends while the drover or the herd lives. `down.rs` ends them and starts the reflector. `pause.rs` holds `heelr pause` and `heelr resume`, and `clean.rs` lists and removes what finished runs left.
- **Runs:** `run.rs` starts a worker, records its progress, and delivers its run, which runs the checks. `run_done.rs` ends a run once the engineer says its work was accepted, merged, or dropped.
- **The watcher, news, and the inbox:** `watch.rs` holds `heelr watch`. `watch/tracker.rs` turns events into news and `watch/outbox.rs` holds the line on its way to the drover. `news_wait.rs` holds `heelr news read` and `heelr news wait`. `inbox.rs` works out what waits on the engineer from the live terminals and the news, and stores nothing. `inbox/unopened.rs` says what a delivery with no review yet waits for. `status.rs` lists a space's terminals and what each reports, and `status/all.rs` does so for every space from one listing.
- **The review engine:** Start at `review.rs`, which freezes a worktree's work as a round. `review/summary.rs` sums up each round for the pane's list, and the earlier rounds for `heelr review show`. `reviewing.rs` and its folder hold what the watcher does for a review: `reviewing/delivery.rs` opens a round, `reviewing/advance.rs` picks the next step and writes the news that ends a review, and `reviewing/late.rs` finds what was confirmed after an approval. `reviewer.rs` and `verifier.rs` start a round's agents, and `reviewer/declared.rs` reads the `.heelr.json` in the round's base. `text.rs` puts what someone wrote into a file an agent reads. `findings.rs` records findings and votes, and works out each verdict when it's read. `fixes.rs` hands the confirmed findings back to the worker.
- **Pull requests:** `pr.rs` holds `heelr pr`, and is the one module that uses `reavr`. It finds the clone, opens the pull request as a round, and keeps `pr.json`. `git/pull.rs` fetches the change without signing in, and checks out its base.
- **The engineer's side of a review:** `threads.rs` works out each thread and what it waits for from the threads log. `diff.rs` gives the review pane its rows and threads. `comments.rs`, `ask.rs`, and `decisions.rs` record what the engineer says, as the lines `record.rs` holds. `finish.rs` makes the finish list, and `change.rs` says what finishing does for each kind of change. `unsent.rs` lists what hasn't gone. `submit.rs` sends or approves a round, `verdicts.rs` turns that into news, `reach.rs` records where the work found its worker, and `waiting.rs` holds a submission for a blocked worker.
- **Playbooks and reviewers:** `playbook.rs` and `reviewers.rs` find, list, and copy the Markdown files in Heelr's config folder. `skills.rs` warns when the drover's agent can't load the skills a playbook names.
- **Agents:** `limits.rs` holds what each role may run, and what it may not run or write, as lists that name no agent's syntax. `profile.rs` holds what Heelr knows of each agent it starts. Claude Code's is the one profile, and `profile/claude_code.rs` renders the limits as its arguments. `start.rs` holds `heelr start`, the command of each real agent's template, `session.rs` records the session it begins, and `process.rs` gives the terminal to the agent. `roles.rs` holds the role check.
- **Learnings:** `learn.rs` records a learning. `reflect.rs` gathers a reflection with no model, `reflect/reflector.rs` starts the reflector, and `reflect/suggestions.rs` and `reflect/show.rs` record and print what it suggests.
- **Settings:** `settings.rs` reads each level's `settings.json` and a repository's `.heelr.json`. `settings/levels.rs` resolves a setting from every place that sets it, `settings/models.rs` picks and checks what a role's terminal runs, `settings/seen.rs` makes a change written by hand into news, and `settings/profiles.rs` does the same for a profile file in `agents/`.
- **The progress report:** `report.rs` renders the page. `publish_file.rs` and `publish_artifact.rs` are its two publishers.
- **The install and the app:** `doctor.rs` checks the install, with a module for each check under `doctor/`. `stamp.rs` holds the commit `heelr` was built from, which the doctor compares. `colour.rs` says whether the doctor prints colour, and owns what a Windows console needs for it. `dock.rs` edits the app's layout for `heelr dock` and `heelr undock`. `mod_types.rs` is test-only and writes `mods/types/heelr.d.ts`.
- **The demo:** `demo.rs` runs the demo in a space of its own. `demo/options.rs` holds its options and refuses the ones it can't take, `demo/script.rs` holds what its agents are told, `demo/end.rs` ends it, and `demo/kept.rs` keeps what it learned.

### Outside the crate

- **`crates/heelr/tests/it/`:** The one integration test program, with a module for each area declared in `main.rs`. `common.rs` starts a real `hc` core for each test, with `heelr-fake-agent` in place of each agent. It runs on Unix alone.
- **`mods/`:** The Herdr app mods: the `heelr` panel, `heelr-review`, `heelr-settings`, `heelr-debug`, `heelr-clean`, and `heelr-menu`. In each, `main.js` draws, `logic.js` decides, and `logic.test.js` tests `logic.js`. `heelr-menu` draws its New Space and Demo dialogs in `forms.js`, with the card and the list of sections from `card.js`, which Help uses too, and Space Station in `station.js`, from what the `heelr` mod's `stationOf` worked out. `heelr-menu` and `heelr-settings` each have a copy of `frame.js`, which draws a dialog's box. `mods/types/heelr.d.ts` types the CLI's JSON.
- **`templates/`:** The `hc` templates for the drover, the worker, the reviewer, the verifier, and the reflector, and a `heelr-fake-` copy of each for `heelr demo --fake`.
- **`playbooks/` and `reviewers/`:** The playbooks and reviewers Heelr ships. `just install-playbooks` copies them to the config folder.
- **`website/`:** The heelr.dev site: the Zensical configuration, the pages under `website/pages/`, and `wrangler.jsonc` for Cloudflare.
- **`scripts/`:** `leaks.mjs` is the leak check, `install-hooks.mjs` installs the git hooks that run it, and `comment-length.mjs` is the comment check.
- **`docs/`:** One file for each area as built, with its dated history. [PLAN.md: What's built](PLAN.md#whats-built) lists them.
- **`assets/`:** The architecture, review, and playbook diagrams, and `render-diagrams.mjs`, which `just diagrams` runs.

## Invariants and boundaries

[AGENTS.md: Design rules](AGENTS.md#design-rules) and [PLAN.md: Principles](PLAN.md#principles) give the reasons. This section says where each rule is enforced.

- **The CLI owns state:** Only `heelr` writes a space's state: a log through `state::Log`, under a file lock, and a whole file through `state::write_whole`, under any lock its caller holds. A mod reads `heelr … --json` through the app's `exec`, and no mod writes a file. `settings/seen.rs` makes a settings file changed by hand into news in each space. The limits in `limits.rs` deny each role's agent edits to the `settings.json` files and to `agents/`.
- **Status is reported, never guessed:** An agent's status comes from `hc` alone, as `hc/terminal.rs` reads it. The one limit on a wait is the 30 seconds that `reviewing/unstarted.rs` gives a live worker to start a turn on a hand-back.
- **The engineer sets the pace:** The library calls `git push` and `git merge` only in its tests. The limits in `limits.rs` deny `git push`, `gh pr`, and `az repos pr` to every role's agent but the drover's. `heelr run done` removes a worktree only with `--worktree`, and refuses a worktree with uncommitted changes or a branch with commits no remote holds. `heelr clean` removes nothing without `--yes`, and the watcher cleans only while the engineer's `clean.auto` is on.
- **A command checks its terminal's role:** `roles::check` refuses an agent's command in the engineer's terminal or another role's, and the engineer's command in any agent's terminal. `crates/heelr/tests/it/roles.rs` runs each command in the wrong terminal. The check catches a mistake and proves nothing, because the caller sets `HC_TERMINAL_ID`.
- **No shell, no path built from strings, one module for each platform difference:** `git.rs`, `hc/cli.rs`, and `checks.rs` start each program directly, and a check is a program and its arguments that no shell reads. `state.rs` owns the state folder and file locking, `process.rs` owns how `heelr` gives its place in a terminal to an agent, and which file can run, and `crates/heelr-fake-agent/src/echo.rs` owns the fake agent's echo. No lint enforces these rules: [REVIEW.md](REVIEW.md) has a reviewer read for them.
- **Only `pr.rs` uses `reavr`,** and `change.rs` alone says how a run's review and a pull request's differ. A test in `pr/tests.rs` holds the first, and nothing checks the second.
- **Work data never enters the repository:** `scripts/leaks.mjs` fails on work data in a file or a commit. `just check` runs it as `just leaks`. The hooks in `.githooks/` run it on each commit and push, and CI runs it on a pull request's text. A test takes every name from `leaks.allow.txt`.
