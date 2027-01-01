# Testing

Most behaviour is in the CLI, so most tests are Rust. Each layer below catches what the one above it can't.

| Layer                   | What it covers                                                                                             | Runs with                                                                                                        | Gates a pull request |
| ----------------------- | ---------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------- | -------------------- |
| Rust unit tests         | Every verb and the review engine's anchoring                                                               | `cargo test`, against a fake `hc` in the test's own process, `hc/fake.rs`, that records calls and replays events | Yes                  |
| Provider contract tests | One suite run against every provider, on recorded responses                                                | Not built yet: it comes with the providers, in Phase 3                                                           | Not built yet        |
| CLI integration tests   | The CLI and the watcher against a real `hc` server, with a fake agent in place of Claude                   | `cargo test`, in a temporary `hc` home                                                                           | Yes                  |
| `unsafe` check          | heelr-fake-agent's one `unsafe` block, the Windows console call, against a `std` with debug assertions     | `just careful`, which runs cargo-careful on a pinned nightly, in CI's `careful` job on Windows                   | No                   |
| Mod logic tests         | The pure JavaScript in each mod: grouping a diff into hunks, ordering the inbox, keyboard navigation state | `node --test`, with no test framework, and a coverage gate on each `logic.js`                                    | Yes                  |
| Mod type check          | Each mod against `herdr.d.ts`, `gpui-kit.d.ts`, and the types generated from the CLI's JSON                | `tsc --checkJs`                                                                                                  | Yes                  |
| Mod lint                | Each mod's JavaScript, and the other scripts                                                               | `eslint`                                                                                                         | Yes                  |
| Mod load check          | Each mod loads and describes its first frame                                                               | `just check-mods`, which runs `herdr-app check`                                                                  | No: it needs the app |
| UI flow tests           | A few end-to-end flows through the real app                                                                | Not built yet: planned as `just ui-test`, on a developer's machine                                               | No                   |

A unit test that reads a folder Heelr ships, such as `playbooks/` or `reviewers/`, finds the checkout from the `CARGO_MANIFEST_DIR` that cargo sets when it runs the test. It doesn't use the folder the compiler fixed at build time. `just verify-windows` builds the tests in WSL, where that folder is a Linux path a Windows process can't open. The recipe sets the variable to the crate's folder as Windows sees it. Until 2026-12-08 three tests read the build-time folder, and on Windows they found only the playbook and reviewers Heelr builds in.

## How many git processes the tests start

Starting git is most of what the library's unit tests cost on Windows, so a change that starts it more often makes CI's Windows job slower. On 2026-12-28 the tests started 50,083 git processes, and the four changes below brought that to 31,941:

- **A test's repository is a copy.** `git::fixture::repository` has git make one for the test process, and writes its files to a new folder for each test. The first commit has the same id in every copy. `bare_clone` does the same, and has git add its worktree. Each copy's folder is where git says the temporary folder is, which the test process asks git once, so a test can compare a repository's path with the one git gives. On Windows and macOS, git can spell the temporary folder differently from the platform.
- **`.heelr.json` in a commit is read once for each process.** `checks::nearest_in` keeps the answer by the commit's full id and the folder, because a commit's content never changes and the read passes over `git replace`. It asks again for a name such as `HEAD`, and for a commit git couldn't read.
- **A folder's place in its worktree comes from the disk,** once Heelr knows which worktree holds the folder. The worktree's top is never kept, because a worktree can be made or removed while the watcher runs.
- **A round's first comparison is used again,** where opening the round asked git for the same one.

To count them, put a program called `git` first on `PATH` that adds its arguments to a file and then runs the real git, and run the library's test program with it.

## The two halves on Windows

CI runs the tests on two Windows machines at once, `just test-half first` on one and `just test-half second` on the other. The split was built on 2026-12-29, when one machine took over 12 minutes, 499 seconds of it in the library's unit tests.

- **A test is in one half alone.** The first half runs the unit tests whose names contain a module in the `justfile`'s `first_half`, and the second passes the same names to `--skip`. A new or renamed test lands in a half without an edit.
- **The unit tests are split by git processes.** On 2026-12-29 the first half, which is `reviewing`, `review`, `reviewer`, and the watcher's tests of reviews, started 17,149 and the second 15,836.
- **The first half also has the mods' and the scripts' tests, and CI's Rust lint.** It alone saves the build cache on `main`, because the half that saves must also build what the lint reads.
- **The second half also has the integration programs,** which hold no test on Windows, and the doc tests.
- **Git processes alone don't balance the halves.** On 2026-12-29, without a build cache, the first half's unit tests took 123 seconds and the second's 240. Compiling the tests took 47 seconds in the first and 75 in the second, on a slower machine. The scripts' tests took 76 seconds and the lint 45. Both ran in the second half then, which took 525 seconds in all, and the first took 213. With both moved to the first half, the first took 346 seconds and the second 300, still without a build cache. When one half gets much slower, compare the time of each step before you change `first_half`.
- **`test (windows-latest)` is a job of its own,** which passes only when both halves passed. The main ruleset requires that name.

## The fake agent

The fake agent is a small Rust binary, `heelr-fake-agent`, that stands in for a coding agent, so it runs the same on every platform. It reads a scenario file and emits the status sequence a real agent would: working, blocked on a question, idle, done. The integration tests use it, so they need no model, network, or token budget, and each run is the same. `heelr demo --fake` uses it too, and so will the UI flow tests once they're built.

- **It's a crate of its own,** `crates/heelr-fake-agent`, and `just install-cli` installs it beside `heelr`. Five templates start it: `heelr-fake-drover`, `heelr-fake-worker`, `heelr-fake-reviewer`, `heelr-fake-verifier`, and `heelr-fake-reflector`.
- **It behaves as an agent does in a terminal.** It reports `idle` when it starts, so `hc` sends it the template's first message. It asks for bracketed paste, so a message of several lines arrives as one.
  - **It turns the terminal's echo off,** and prints each line of a message itself after a `>`, as a coding agent draws its own input. With the echo on, a message showed between the paste's marks, `^[[200~` and `^[[201~`.
- **A message names its scenario.** The fake agent plays the first file a message names that holds a scenario, or that names a `.json` file that does. A brief that names another agent's brief doesn't count, because a reviewer's names the worker's. A drover's task names its route and a worker's names its brief, so the fake agent has no option of its own. Only a word that starts a path is tried as a file: `/`, `./`, `../`, or a drive such as `C:\`. A path can hold spaces, and a relative one is in the folder the agent started in.
- **A scenario is a JSON file,** `{"steps": [...]}`, or a Markdown file that holds one in its first fenced `json` block, as the fake reflector's brief does. Built on 2026-12-13. Since 2026-12-27 a Markdown file can name the JSON file instead, as the fake demo's route and its workers' briefs do. The steps are `say`, `title`, `status`, `sleep_ms`, `write`, `append`, `run`, `run_in`, `wait_for_message`, `answer_fixed`, and `wait_for_all`. The agent reports `working` while it plays a scenario. At the end it reports `idle`, unless the last `status` step said otherwise, so a scenario can end `blocked` or `done`.
  - **`run` and `run_in`:** a `run` step runs its program in the folder the agent started in, and `run_in` names another folder: `{"run_in": {"folder": "../alpha", "command": [...]}}`. The fake drover starts each worker that way, because a worker starts in the folder `heelr run start` runs in. A program a `run` step starts gets no input, so it can't take a message meant for the agent.
  - **Errors:** a `run` step that fails, a file that can't be written, or a status `hc` can't read ends the scenario with the status `error`.
- **`wait_for_message` ends the turn.** It reports `idle` first, unless a `status` step already said `blocked`, and `working` again when the message arrives. `wait_for_all` does the same until each text it lists has arrived in a message. The demo's fake drover waits that way for the news that each run is ready, so news that a run failed never makes it say the demo is finished.
- **`answer_fixed` answers what the engineer sent back.** It runs `heelr review reply <id> --fixed` for each finding and comment that the last message's submission names, with the step's text as the note. A submission that asks for no fix, such as an approval that leaves a thread as it is, doesn't end the wait, so the script changes nothing. Built on 2026-12-27.
- **It reads the news a nudge names.** A message that is the watcher's nudge and nothing more, `` run `heelr news read` ``, makes it read the news, so a brief or a piece of news that mentions the command doesn't. The fake agent runs `heelr news read`, prints what it printed, and takes that as the message, so `wait_for_all` matches the news itself. A nudge that arrives while no scenario waits is read the same way. Built on 2026-12-20, when the watcher stopped typing the news. Until then the typed line was the message. Until 2026-12-22 the nudge was any message that started `heelr news` and named the command.
- **It answers the engineer with an apology.** A message that names `heelr review read --ask <id>` is a question, and one that names `heelr review read --submission <id>` is a submitted round. After 3 seconds the fake agent runs `heelr review reply <id> --answered` with the note "Sorry, I'm a fake agent that stands in for a real one in this demo, so I can't give you a real answer." The engineer asked for it on 2026-12-01, so a comment made in a fake demo gets an answer. These two commands and `heelr news read` are all the fake agent knows of Heelr.
  - **For a submission,** it answers each comment and each thread the submission asks it to fix, which `heelr review read --submission <id> --json` lists.
  - **While a scenario waits for a message,** the fake agent answers a question that arrives, and the scenario keeps waiting. A submission that asks for a fix is the message the scenario waits for, because the demo's own engineer's round is one. After a submission that asks for no fix, the scenario keeps waiting.

## CLI integration tests

`crates/heelr/tests/it/` holds the integration tests as one program, with a module for each area, so the crate is linked once for all of them. `herd.rs` and `review.rs` run the built `heelr` against a real `hc` core, with the fake agent in place of every agent. `herd.rs` covers the herd, its news, and the demo, and `review.rs` covers a review. `complete.rs` covers shell completion and needs no core, and `common.rs` holds the harness.

`just test` runs them, so it needs `hc` on `PATH`, and they add about 50 seconds. On a CI runner, `just install-hc` installs the `hc` version the `justfile` pins.

- **Each test starts a core of its own.** It sets `HC_SESSION` to a name of its own, and `XDG_CONFIG_HOME`, `XDG_STATE_HOME`, `HEELR_STATE`, and `HEELR_CONFIG` to folders in a temporary one. `hc server start` starts a core for the session in about 100 ms, measured on `hc` 0.1.21, with the test's environment. `hc server stop` ends it with its terminals, and the tests never touch the engineer's own core and terminals.
  - **From `hc` 0.1.23, a core that another command starts takes the login shell's `PATH` first,** at herdr-core `c0a21b9`. Its terminals would then run the installed `heelr` and not the build under test.
- **The core's environment reaches every agent.** The core keeps the environment of the command that started it, and a terminal inherits it. So the test puts the folder cargo built `heelr` and `heelr-fake-agent` in at the front of `PATH`, and the templates need no paths written in.
- **A fake agent stands in for the real templates too.** The test installs the fake agent's template under the names `heelr-drover` and `heelr-worker`, so `heelr up` and `heelr run start` are tested outside a demo.
- **A test plays a review's reviewers.** The reviewer and the verifier are fake agents too, and a reviewer's brief is no scenario, so the agent waits. The test sends it one with `hc send`, which runs `heelr review finding`, `heelr review vote`, and `heelr review done` in the reviewer's terminal.
  - **Two tests run the Phase 2 "done when" review this way,** and no model reads a change in either. In one, the worker gets a finding, fixes it, and its second round ends the review with the run ready. In the other, the test ends the worker's terminal first, and the watcher starts the worker again to take the finding.
- **A test waits on the news, and never sleeps for a fixed time.** The inbox reads a live terminal's status, so it can show a change before the watcher has recorded it.
  - **A test that asserts the inbox waits for the news and the worker's status together.** `heelr status` reads the terminals before the news log, so an agent can report between the two reads. The inbox leaves out a worker whose status still says `working`, so a status can hold the `failed` news and no inbox item. On 2026-12-19 this failed the error flow in 4 of 12 runs of the whole suite, and none of 12 once the test waited for both. `heelr status` also takes each terminal's state from the same `hc get` as its message now, where it took it from the listing before.
- **The flows:**
  - The fake demo from start to `heelr demo end`, with each run's review of two rounds, the change its drover asks for in the engineer's place, the approval of the third round, and the reflector that outlives the demo
  - A worker that blocks and is answered
  - A worker that reports an error
  - `heelr run done` on a run whose worker's terminal had already ended, which it labels `heelr.done`
  - A drover that ends and is replaced while its worker lives
- **Heelr's own `git` and a repository's checks never inherit the variables that name a repository.** Git sets `GIT_DIR` for a hook, and a `git` that inherits it works on the hook's repository whatever folder it runs in. On 2026-11-19 a pre-push hook ran these tests, and the demo's first commit went to the branch being pushed and reached `main`. The CLI now removes the variables `git rev-parse --local-env-vars` lists from each program it runs in a folder, and so do the tests.
- **They run on Unix alone.** `just verify-windows` runs each test program on another machine, where the paths cargo gives don't exist.

## Mods

A mod's `main.js` only builds elements. Everything it decides goes in sibling files that import nothing from the app, which the app allows: its own shipped mods import siblings. Those files are what `node --test` runs. On the Rust side, the fake `hc` behind the `Hc` trait does the same job.

`herdr-app check` is shallow. It loads a mod once and checks its first description, and it doesn't lay the mod out or run later states. A mod can pass it and still show nothing useful, which is the gap the UI flow tests are planned to cover.

## UI flow tests

Not built yet: no `just ui-test` recipe exists, and this section is the plan for it. Heelr needs a few of these, because the product is the three pieces working together and nothing else tests the app's side of that. It doesn't need many, because the mods hold no logic.

- **What they do:** each test starts a space with fake agents, drives the app with `herdr-app do <command>`, and asserts on state: `heelr status --json`, `herdr-app ls`, and the files a review writes.
- **What they don't do:** compare screenshots. A theme or font change would fail every test. `herdr-app shot` saves a frame from each flow for the reviewer to look at, and the same frames become each mod's `preview.png`.
- **The flows:**
  - Start a drover and see two runs in the panel
  - A run blocks and appears in the inbox
  - Submit a two-round review and see the agent receive it
  - Publish a pull request review to a recorded provider
- **Where they run:** on a developer's machine before a pull request that touches a mod. They stay there, because they need the Herdr app, which a CI runner doesn't have.

## The comment check

`just comments`, which `just lint` runs, fails when a comment the branch adds or rewrites has over two lines of prose. It names the file, the line, and the count. Built on 2026-12-23, in `scripts/comment-length.mjs`.

- **What it reads:** Rust, JavaScript, the `justfile`, and the files under `.github/`. A comment is a run of lines with one mark at one indent, and a blank comment line doesn't end it. A comment after code on its line isn't read.
- **What doesn't count:** a JSDoc tag and what follows it, a Rust section such as `# Errors`, a code example, a directive such as `cspell:ignore`, a link's address, and a line that ends as code does, in `;`, `{`, or `}`.
- **What it leaves out:** `//!`, and a comment on a file's first line, which covers a licence header. Each describes a whole file. A `///` or a `/**` on the first line does count, because it describes the item under it. An old header that gets a line above it is an old comment with the same words, so it passes. A workflow's comment under its `name` does count.
- **What's new:** it compares the long comments in the files the branch changed with the merge base with `main` or `origin/main`, whichever is later. A comment passes when a comment anywhere in the base has the same words, so one that moves, is wrapped again, or is copied passes. It also passes as an edit, when a long comment in the base's copy of a changed file has at least as many lines and at least half its words.
- **What it misses:** a new comment, or an old one that grew, passes as an edit when an unrelated long comment in a changed file has half its words. Common words such as `the` count, so a very long old comment lets many pass. A false alarm costs more than a miss.
- **Why the merge base and not a list of old comments:** a list needs an edit each time an old comment moves, and two branches that shorten comments would conflict in it.
- **The old comments:** `just comments --all` lists them. On 2026-12-23 `main` had 772: 494 `///`, 167 JSDoc, 88 `//`, and 23 `#`. Another 81 files had a `//!` over two lines, which the check leaves out.

## The size of a change

`just size` counts the lines a branch adds since its merge base with `main`, as `code`, `tests`, and `moved`. Built on 2026-12-31, in `scripts/size.mjs`, because each worker counted a size limit in its own way. It's no check, and `just verify` leaves it out: a limit is where a worker stops to ask, and each brief sets its own.

- **What it reads:** Rust and JavaScript, blank lines and comments included. The copy of Prism, `justfile`, CSS, TypeScript typings, JSON, TOML, YAML, SVG, and Markdown count in none of the three.
- **What a test is:** a `tests.rs`, a `fixture.rs`, a file under a `tests/` folder, a `*.test.js`, a `*.test.mjs`, and a Rust file from its `#[cfg(test)]` and `mod tests {` on. All other Rust and JavaScript is code, `crates/heelr-fake-agent` too.
- **What moved is:** what `git diff --color-moved=blocks` marks as moved, with `allow-indentation-change`, so a block whose indent changed as a whole counts as moved. The lines of a renamed file do too. Git marks no block with fewer than 20 letters and digits, so a short one counts as new. A block that's deleted once and pasted in several places counts as moved in each, so the count can come out low.
- **Uncommitted work counts,** and the output says when there is some. Git's diff leaves out a file it doesn't track, so `just size` reads that file itself, and a line moved there counts as new until you run `git add`.
- **Another change:** `just size <base> <commit>` counts what a commit adds since its merge base with `<base>`, and leaves the working tree out. `just size <base>` counts the branch from another base, for a run that didn't start from `main`.

## The roadmap check

Built on 2026-12-30, in `scripts/roadmap.mjs`, as two recipes:

- **`just roadmap`,** which `just check` runs, checks `roadmap.yaml`. It names each item that's wrong and what to change: an id that's repeated or isn't in lowercase words joined by hyphens, an unknown `when` or field, a missing field, or a date that isn't real.
- **`just roadmap-event`** checks that each `Roadmap: <id>` line of a pull request's description names an item. A line counts only when one word shaped as an id follows `Roadmap:`, in lowercase or capitals. So prose passes, and so does an id with a slip that breaks the shape, such as `round_commits` or a full stop after it. A mistyped id that keeps the shape, such as `round-comits`, fails. The `pr-text` job runs it, and it prints the line's number and never the text. That job installs no npm packages, so it finds the ids with a plain pattern. `just roadmap` fails on an id the pattern would read differently.

## The mods' checks

Mods are plain JavaScript, run by the app's embedded QuickJS engine. `just check` type-checks them against the app's `herdr.d.ts` and `gpui-kit.d.ts`, and against types generated from the CLI's JSON output. A change to the CLI's output then fails the check before it breaks a panel.

- **`just typecheck` runs `tsc` on each mod's `logic.js` and `main.js`,** with the settings the app writes to a mod's `jsconfig.json`, except that `strictNullChecks` is on. It's part of `just check`.
- **A mod has to handle a field the CLI can leave out.** The generated types mark such a field `| null`, and with `strictNullChecks` on, `tsc` refuses a mod that reads it as if it were always there. The app turns the check off because a view sets its fields in `init` and not in a constructor, so a field with no type reads as possibly undefined. A view here gives each such field a JSDoc type where `init` sets it.
- **The app's typings come from the app each machine has.** The app writes `herdr.d.ts` and `gpui-kit.d.ts` to its home for the version that runs, and says a committed copy would go stale. `just app-types` copies them to `mods/types/herdr/`, which git ignores, and `just typecheck` runs it first. It looks in `HERDR_APP_HOME`, in `~/.config/herdr-app`, and from WSL in the Windows profile. With no app home and no copy, the check fails and names the recipe.
  - **A CI runner has no app,** so it runs `just app-types-released` first, which fetches the typings herdr-app has released at the commit the `justfile` pins.
- **The CLI's types are generated.** A test in `crates/heelr/src/mod_types.rs` writes each Rust type a mod reads as TypeScript, with [ts-rs](https://github.com/Aleph-Alpha/ts-rs), and fails when `mods/types/heelr.d.ts` differs. `just types` writes the file again. A mod names the types in JSDoc comments, so a field the CLI renames fails `just typecheck` in every place a mod reads it.
- **A checkout's mods read the schemas its CLI prints.** Tests beside that one compare the `SCHEMA` each mod's `logic.js` sets with the CLI's: `status::SCHEMA`, `review::SCHEMA`, `settings::SCHEMA`, `space_state::SCHEMA`, `clean::SCHEMA`, and `pr::SCHEMA`, and the `heelr` mod's `ALL_SCHEMA` and the `heelr-menu` mod's `DOCTOR_SCHEMA`, `COMMANDS_SCHEMA`, `SETTINGS_SCHEMA`, `DEMO_SCHEMA`, and `STATE_SCHEMA` with `inbox::all::SCHEMA`, `doctor::SCHEMA`, `commands::SCHEMA`, `settings::SCHEMA`, `demo::SCHEMA`, and `space_state::SCHEMA`. `heelr doctor` makes the same comparison for the `heelr`, `heelr-review`, and `reavr` mods that are installed.
- **Each mod declares the keys it handles, and the help dialog keeps a copy.** Each mod's `logic.js` exports `KEYS`, and `heelr-menu`'s `MOD_KEYS` holds a copy of every list, with the review pane's `MOUSE` before its keys, because a mod can't import another's file. A test under `mods/heelr-menu/` imports each mod's list and fails when the copy differs, or names a mod the repository doesn't have. Each mod's own test reads its `main.js` and `logic.js`, finds each key it compares with, as `event.key === "escape"` or `keystroke: "escape"`, with `mods/handled-keys.mjs`, and fails when `KEYS` doesn't declare it. Built on 2026-12-19.
- **`just lint` runs ESLint on every JavaScript file,** with its recommended rules and three more: `eqeqeq`, `no-var`, and `prefer-const`. It's part of `just check`.
- **`just test` gates the coverage of each mod's `logic.js`:** every line, every function, and 95% of the branches. On 2026-11-26 the tests ran 97.8% of the branches.
- **`just check-mods` runs `herdr-app check` on each mod.** It finds the app on `PATH`, or from WSL under the Windows profile. It isn't part of `just verify`, because it needs the app.
- **The first run found 257 errors on 2026-11-26.** Most were parameters with no type. Two were faults: the `heelr-review` view had a method named `close`, which the app calls when a copy closes, and the installed app's typings had no `window().visible`, which the mod read.
- **Not built yet:** the test files aren't type-checked, because their fixtures leave fields out on purpose. `theme()` and `settings()` are typed too loosely in the app to pass as they are, so each mod narrows them in one place.

## A sample window

`just sample-window <folder>` starts the Herdr app with this branch's mods where nothing real is reached, so you can look at a mod and send it keys. It runs on Linux only, and needs Weston, `herdr-app`, and `hc`. Built on 2026-12-24. The display is a headless Weston from 2026-12-25, as in herdr-app's own `scripts/sandbox`, read at `3178841`. Until then it was `gamescope`.

```sh
just sample-window /tmp/sample       # start it, in a new or empty folder
. /tmp/sample/env                    # in bash or zsh, before any hc, heelr, or herdr-app command
heelr dock && herdr-app do layout.switch --name heelr
heelr demo --fake
herdr-app shot /tmp/sample/shot.png
just sample-window /tmp/sample stop  # end the window, its core, and its terminals
```

- **What's its own:** the X display, the app home, the `hc` session, Heelr's state and settings, and the `hc` templates, which are this branch's. `heelr` is `target/debug/heelr`, and `claude` is a stub that starts nothing.
- **Its git is its own,** from 2026-12-29. `env` drops the variables that name a repository, such as `GIT_DIR`, which a git hook sets. `GIT_CONFIG_GLOBAL` names a `gitconfig` in the folder that replaces your own settings: it commits as Ada Example and signs nothing. It isn't `GIT_CONFIG_COUNT`, because Heelr drops that before it runs git.
- **`heelr pr` there never reaches GitHub,** from 2026-12-29. `env` sets `REAVR_FAKE` to `github` in the folder, so the window, its terminals, and your own shell read a pull request from there with no sign-in. For a pull request that isn't there, `heelr pr review` says that the stand-in for GitHub has none.
- **What it refuses:** a folder that holds something it didn't make, one that you don't own or that others can write to, your own app home, a window that's already running, a process it can't tell is its own, a path too long for the app's socket, and one with an apostrophe or another character that breaks the sample's commands. It makes a new folder with mode 700 before anything else, and gives nobody else access to the files it writes there.
- **A terminal runs `/bin/sh`,** because your own shell's start files can put `~/.local/bin`, with the installed `heelr` and the real `claude`, first on `PATH`.
- **An agent's terminal still has your desktop's `DISPLAY`,** because herdr-core gives each program the desktop's, read at `cd34039`. A program that opens a window there opens it on your desktop. A shell that a new tab starts has the sample's.
- **Source `env` again after each start,** because the display's number can change.
- **To send clicks and keys,** run `node .agents/skills/test-heelr-demo/scripts/window.mjs <folder> <action>`. It needs Node alone, and its places are the pixels of a shot. It sends nothing once the sample has ended, because the next sample can get the same display number. Built on 2026-12-28.
  - **Modifiers:** XTEST's Shift and Ctrl are dropped there, so the script sets them with XKB's lock request, and clears them after the key, also when a signal ends the script.
  - **Places:** Weston doesn't put the window at 0,0, and won't move it. The script adds the window's place to each position, and refuses one that's off the display. `herdr-app do window.maximize` brings the whole window onto it.
  - **Focus:** the hidden window is never active, so the app sends no focus event, and a letter typed in a box runs as the pane's key. The script sends a `FocusIn` event first, and each key with `SendEvent`.
- **A key sent to a terminal's tab stays there as a draft,** and `hc` holds each send to that agent for up to a minute. Take a shot before you type.
- **A link opens nothing on your desktop,** from 2026-12-28. `xdg-open` is a stub that adds the address to `opened` in the folder. A file picker, as `Browse…` in New Space opens, isn't stubbed and would open on your desktop, and neither is showing a file in its folder.
- **`appearance` in `app/settings.json`** is `light` or `dark`, and the app reads a change at once. `app.theme` sets the theme of one of the two alone.
- **Try each key both before any click and after one.** A click moves the focus, so a test that clicks first misses a view that starts with none, and one that never clicks misses a view that loses it.

## Reviewing the manual

The `review-manual` skill, in `.agents/skills/review-manual/`, has an agent run each claim of the manual `heelr --skill` prints. It uses a build, a core of its own, and fake agents. An agent that has only the manual then answers situations from it. Written on 2026-12-23, after a review found 9 claims that didn't hold, most of them about what happens once a command has run. No test covers those: `skill_names_every_command` checks only that the manual names each command. The skill was named `review-heelr-skill` until 2026-12-28.

## Testing the demo

The `test-heelr-demo` skill, in `.agents/skills/test-heelr-demo/`, has an agent use the fake demo in a sample window as the engineer would, with clicks and keys, and report what's wrong. It has a checklist for each scenario and the scripts they need, which use only Node and what [A sample window](#a-sample-window) needs. Written on 2026-12-28, after such a test found faults that no other test covers.

- **Every agent is fake.** The skill's `sample.mjs start` puts the fake agent in all of Heelr's templates, so a space that isn't a demo starts no model either.
- **A space of its own shows what the demo can't.** A demo with fake agents reads no setting, and lets its drover act as the engineer. So the script starts another space for a review with no rounds left, a finding no verifier judged, a decision the drover records, and a very large change.
- **A pull request comes from a stand-in,** which `sample.mjs pr` makes in the folder `REAVR_FAKE` names.

## Measuring performance

`just benchmark <old> <new>` measures what two checkouts' builds of Heelr cost to leave running: the calls the app repeats every 5 seconds, and the watcher. It uses fake agents, in an empty space, a busy one, and one with a long progress log. The `benchmark-performance` skill, in `.agents/skills/benchmark-performance/`, has an agent choose the commits, run the recipe, and find the cause of what it shows. A relative path to a checkout starts at the folder you're in. Built on 2026-12-28, because no test covers performance.

- **`scripts/benchmark.mjs` holds the whole measurement,** so each run does the same work in the same order. An agent that followed a written procedure instead wrote scripts of its own, and two of those needn't measure the same thing.
- **It counts programs before it times anything.** A count is the same on each run, and a time isn't. On 2026-12-29, at `4e5893e`, `heelr status` started 5 `hc` and no `git` in an empty space, and 25 `hc` and 6 `git` with five runs under review. It read each run's `.heelr.json` once. At `30e385e`, which is several commits older, it started 25 `git` with five runs.
- **It counts what Heelr starts, once each,** from 2026-12-29. A wrapper on `PATH` and the program the wrapper runs count as one, and programs that start at the same moment all count. The report lists each repeated `git` and `hc` command. In the busy space at `4e5893e`, `heelr inbox --all` ran `hc get` twice for each of 22 terminals. That space runs no demo, so with one `hc get` for each, on 2026-12-29, the call went from 53 `hc` to 31, and from 44.8 ms to 28.4 ms. `heelr review diff`, which asked about the whole space, went from 25 `hc` to 4, and from 30.9 ms to 13.9 ms.
- **It needs hyperfine 2 or later,** and checks before it builds, because the results of 1.20 have no `summary` to read.
- **It reaches nothing of yours,** from 2026-12-29. It drops each `HC_`, `GIT_`, `HEELR_`, and `REAVR_` variable you have set, and uses a core, git settings, and state of its own. It checks that the core `hc` reaches is its own before it uses or stops it. Until then, `HC_SOCKET` made it stop your core, and `GIT_DIR` made it commit to your repository.
- **Ctrl+C, SIGTERM, and SIGHUP leave nothing behind,** from 2026-12-29. Each ends the program that runs, then the core and the folder. SIGKILL can't be handled, so it leaves the core running and its `heelr-bench-` folder in your temporary folder.
- **It times the program that cargo says it built.** A `CARGO_TARGET_DIR`, a `CARGO_BUILD_TARGET`, or a cargo config can't make it time an older one.
- **It took 5 minutes 44 seconds** on 2026-12-29, on an i9-13900KF, with both builds from nothing, and 3 minutes 42 seconds with both built already.
- **It takes five medians for each build, in turn.** When the builds don't differ, all five of one land above all five of the other about once in 125 tries. With three medians, it's once in 10.
- **It isn't a check in CI.** A shared runner's times vary by more than most changes make.
