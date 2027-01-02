# Agent instructions

Heelr brings your agents to heel. It gives a Herdr space one lead agent, the drover, that moves a herd of coding agents along a planned route and brings their work through review to a merged pull request. This repository holds the `heelr` CLI, the Herdr app mods, and the website, [heelr.dev](https://heelr.dev). This file tells an AI agent how to work in it.

## What this repository is

- **[PLAN.md](PLAN.md) is the design.** It holds the principles, the architecture, and the decisions. Read it before you propose a change.
- **[roadmap.yaml](roadmap.yaml) says what's done, what's next, and why.** [The roadmap](#the-roadmap) has its rules.
- **`docs/` says what's built.** Most files there are one area as built, with its dated history: [PLAN.md: What's built](PLAN.md#whats-built) lists them. When a change alters what a command or a mod does, update that area's file in the same pull request. When it changes the design or a decision, update the plan. When it stores, reads, or sends something new, update [docs/privacy.md](docs/privacy.md).
- **`crates/heelr/` is the `heelr` CLI, and `mods/` holds the Herdr app mods.** Both are built on `hc` and the app's mod API. Don't use the terminal `herdr` CLI, tmux, or a browser as a dependency. `crates/heelr-fake-agent/` stands in for a coding agent in the tests and the fake demo, `crates/reavr/` reads a pull request from its provider for `heelr pr`, `templates/` holds the `hc` agent templates, `playbooks/` holds the playbooks Heelr ships, and `reviewers/` holds the reviewers a playbook can name.
- **`.agents/skills/` holds the agent skills,** each a folder with a `SKILL.md` that follows the [Agent Skills specification](https://agentskills.io/specification). Claude Code reads `.claude/skills/` alone, so give each skill a `SKILL.md` there with the same `name` and `description`, whose body says to read the one in `.agents/skills/`. Don't use a symbolic link, which git on Windows checks out as a text file by default.
- **[ARCHITECTURE.md](ARCHITECTURE.md) is the code map.** It says where each part of the code lives and what holds between the parts. When a change adds, moves, or splits a module, update it in the same pull request.
- **[DESIGN.md](DESIGN.md) is how it looks.** It says where a view's actions and messages go, what the colours are, and how things are worded. When you change a mod, the report's page, a diagram, or the site, follow it.
- **One vocabulary.** Use the terms in [PLAN.md: Vocabulary](PLAN.md#vocabulary).
- **`website/` is the heelr.dev site.** It holds the Zensical configuration, the pages under `website/pages/`, the template overrides, and `wrangler.jsonc`, which deploys the built site to Cloudflare as a Worker serving static assets.
- **`website/pages/assets/brand/` is the brand.** It holds the mark, the lockups, the favicon, the panel's mark, and the share image, and the README shows a lockup from there, so there's one copy of each. Add a file only when something uses it.
- **The `justfile` is every entry point.** CI calls its recipes, never npm, uv, or cargo directly, so a step runs the same way on every machine.
- **Keep the root for the code.** The site's files stay under `website/`, apart from the check tooling, which covers the whole repository.

## Design rules

[PLAN.md: Principles](PLAN.md#principles) lists them all. Three decide most questions:

- **The `heelr` CLI owns state.** An agent or a mod calls the CLI and never writes state itself.
- **Status is reported, never guessed.** Read agent status from `hc`. Don't read a terminal's screen to infer it.
- **The engineer sets the pace.** Never push, merge, or remove a worktree unless the engineer asks.

When a change contradicts the plan, change the plan in the same pull request and say why under `## Why`.

When a change adds, removes, or renames a component, a label, or a state file, or builds something the diagram shows as planned, update [assets/architecture.svg](assets/architecture.svg) in the same pull request. The README shows it.

The SVG is hand-written: keep its light and dark colours and its own background, mark planned parts dashed with their phase, and look at it in both colour schemes before you commit: `just diagrams` renders each SVG under `assets/` in light and dark to `target/diagrams/`. The `heelr CLI` box draws only the commands that explain the architecture: the ones a mod or an agent calls, and the ones that start a space or a review. `heelr --help` lists the rest. When a change adds a top-level command, decide which it is: give it a chip, or add its name to `NOT_DRAWN` in `crates/heelr/src/bin/heelr/tests.rs`. Keep the chips in the order `heelr --help` lists the commands, which is the order of `Command` in `crates/heelr/src/bin/heelr/args.rs`. Two tests in `tests.rs` fail when a command has neither a chip nor a place in `NOT_DRAWN`, or has both, and when the two orders differ.

`heelr --skill` prints the manual an agent reads to use `heelr`, from [crates/heelr/src/bin/heelr/skill.md](crates/heelr/src/bin/heelr/skill.md). When a change adds, removes, or renames a `heelr` command or an option the manual names, or changes what one does, update the manual in the same pull request. A test in `crates/heelr/src/bin/heelr/tests.rs` fails when the manual names no top-level command, and nothing checks the rest, so read the manual against the change. The `review-manual` skill checks all of it against a build, for when the engineer asks. [Agent prompts](#agent-prompts) covers it: an agent reads all of it, so add a command's line and leave its detail to `--help`.

[assets/reviews.svg](assets/reviews.svg) draws a run's review, from `heelr run deliver` to ready or stopped, and the README shows it too. Update it the same way when a change adds a reviewer, a step of a review, or a way a review ends. Two tests beside the first fail when it names no box for a reviewer, or leaves out a `heelr review` command.

[assets/playbooks.svg](assets/playbooks.svg) draws the stages of each playbook Heelr ships. Update it when a change adds a playbook to `playbooks/`, or adds, removes, or renames a stage of one. A test beside the others fails when it leaves out a shipped playbook or one of its stages.

## Work data

Work data is anything from a provider, or from a repository the engineer reviews with Reavr, that isn't this repository's own. That's an organisation, project, or repository name, a URL, a person's user name, display name, or email, a pull request's number, and any title, description, comment, or diff text. This repository is public, so work data never reaches a file, a fixture, a commit message, an issue, a pull request, or a comment here. [PLAN.md: Work data](PLAN.md#work-data) has the design.

- **Take every name from `leaks.allow.txt`:** `contoso`, `fabrikam`, `example.com`, and `Ada Example <ada@example.com>`. Write a test's text for the test.
- **Run Reavr here only with the `fake` provider,** and with `REAVR_STATE` set to a temporary folder.
- **The git hooks check each commit and push for work data,** and `just check` runs the same check as `just leaks`. One installed copy serves every worktree of a clone, so a new worktree needs nothing. When a hook says the copy isn't `origin/main`'s, leave `just install-hooks` to the engineer, who runs it on `main`. [docs/leaks.md](docs/leaks.md) says what the check matches.
- **Never paste output from a space whose work isn't this repository's** into a file, an issue, a pull request, or a comment. No check sees a comment.
- **When the leak check fails,** remove what matched. If it isn't work data, end your turn and say so: dismissing a match is the engineer's.

## Build and check

```sh
just install      # the Node and Python tools, at the versions the lock files pin, and the git hooks
just format       # format every file
just check        # formatting, lint, types, and spelling
just verify       # just check, the dependency checks, the Rust lint, and the tests
just site-build   # build website/build/public/, failing on any broken link
```

`just` with no arguments lists the recipes. Each check also has its own: `just format-check`, `just lint`, `just typecheck`, `just spell`, `just clippy`, and `just test`. CI runs each on a pull request, and checks links with `just links`.

To run `just links` locally, install lychee first with `just install-lychee`. `just audit` and `just deny`, which `just verify` runs, need cargo-audit and cargo-deny, which `just install-rust-tools` installs. The Rust lint and the tests run on Linux and Windows, and the integration tests under `crates/heelr/tests/` on Linux alone, where CI installs `hc` for them with `just install-hc`.

- `just lint` also lints JavaScript with ESLint, configured in `eslint.config.mjs`. It catches what the type check doesn't: a name nothing reads, `==`, and `var`.
- `just lint` runs `just comments`, which fails when a comment the branch adds or rewrites has over two lines of prose. [docs/testing.md: The comment check](docs/testing.md#the-comment-check) says what counts.
- `just typecheck` checks each mod's JavaScript with `tsc`, against the Herdr app's typings and `mods/types/heelr.d.ts`. It copies the app's typings from your Herdr app home first, so it needs the app to have started once on the machine. CI has no app, so it runs `just app-types-released` first, which fetches the typings herdr-app has released at the commit the `justfile` pins. Give a function's parameters their types in a JSDoc comment.
- When a change alters what the CLI prints as JSON for a mod, run `just types` to write `mods/types/heelr.d.ts` again, and commit it. A test fails while the file is out of date. To let a mod read a type it doesn't yet, derive `ts_rs::TS` on it and add it to `crates/heelr/src/mod_types.rs`.
- `just test` fails when a test runs under 95% of the branches of a mod's `logic.js`, or leaves a line or a function of it out. Put a mod's decisions in `logic.js`, where a test reaches them. The mods' and the scripts' tests run on Linux and Windows. A test that needs Linux skips itself on Windows with a reason, as `notOnWindows` in `scripts/benchmark.test.mjs` does.
- Read a check's own exit code, because a pipe into `tail` hides a failure.
- A size limit means the code and tests that `just size` counts. Run it after each commit.
- When a change touches a mod, run `just check-mods` before you open the pull request. It loads each mod in the Herdr app with `herdr-app check`, which is the only check that runs `main.js`. It needs the app on your machine, so `just verify` leaves it out. Say in the description whether it passed.
- To look at a mod or send it keys, run `just sample-window <folder>`, which starts the app headless on Linux, apart from your own app, `hc` session, and state. Never start the app on the engineer's display. [docs/testing.md: A sample window](docs/testing.md#a-sample-window) says how to use it.
- CI runs `just clippy` and the tests on Windows for each pull request that touches `crates/`, with `just test-half` on two machines at once, and `test (windows-latest)` passes once both halves do. So a pull request needs no Windows run of its own. When a failure shows only on Windows, run `just verify-windows` to chase it on your own machine. From WSL, it lints the CLI for Windows, and runs its tests as Windows processes on the `hc` machine `windows`. It needs `mingw-w64` from `apt`, and Windows needs only `hc`.
- CI's `careful` job runs `just careful` on Windows: heelr-fake-agent's tests, under cargo-careful, which needs a nightly toolchain. `just verify` leaves it out, because the one `unsafe` block it covers runs only on Windows.
- Add a check as a `just` recipe, and add it to `just verify`. Don't put a check inline in a workflow.

## Conventions

- **Correct what a change makes false.** When you change a behaviour, a message, or a field, search `docs/`, `PLAN.md`, `mods/types/`, and the comments for the old words and the field's name before you deliver, and correct each statement that's no longer true. Check each sentence you added about what Heelr does against the code that does it.
- **Run `just format` and `just check` before you open a pull request.** Never run a tool through `npx` or `uvx`.
- **Pin every tool and action.** `.node-version` pins Node, `package.json` the Node tools, `website/pyproject.toml` the Python tools, `website/.python-version` Python, and each workflow its actions by commit digest and uv by exact version. A new release then arrives as a reviewed Renovate pull request. `required-version` in `website/pyproject.toml` is a floor at CI's version, which Renovate bumps with it, so a local uv may be newer.
- **Pin Rust too.** `rust-toolchain.toml` pins the toolchain, and `Cargo.lock` the crates.
- **Turn on a placeholder check when its first file arrives.** The `justfile` and `website/pyproject.toml` hold commented-out entries for stylelint, Ruff, and pyright. Each comment says what to add.
- **Keep `website/pages/llms.txt` current.** It follows [llmstxt.org](https://llmstxt.org), and links what an agent should read. Add a page there when you add one to the site.
- **Write prose in Australian English,** one paragraph per line, unwrapped. cspell checks the spelling. [Writing style](#writing-style) has the rest.
- **Write dates in ISO 8601 (`YYYY-MM-DD`), in UTC.**
- **End a YAML file in `.yaml`,** unless a tool reads only `.yml`.

## Code

The CLI is Rust, and the mods are JavaScript. [PLAN.md: Language](PLAN.md#language) gives the reasons.

Before you write or change Rust code, load the `follow-rust-opinions` skill. Without that skill, read [the Awesome Humans of Rust conventions](https://awesome-humans.net/rust/llms-simon-mckenna.txt), and each opinion it links that covers your change. Follow both the cited opinions and the house opinions of the `simon-mckenna` profile, which this repository uses. Where this repository's rules differ, they win.

Give a module one topic. When a file holds a second, give each topic a module in a folder named after the file, such as `hc/event.rs`, and re-export from the file so callers keep their paths. Split by what belongs together and not by size: a file past about 1,000 lines is a sign to look for a second topic, and no more than that. Sibling modules depend on each other one way, so when two need the same function, move it to a module both use.

Heelr runs on Windows, Linux, and macOS. [PLAN.md: Platforms](PLAN.md#platforms) lists what follows from that. Don't call a shell from Rust code, don't build a path by joining strings, and keep each platform difference in the one module that owns it.

## Tests

Write unit tests with the code they cover, in the same pull request. Follow Rust's conventions, as [The Rust Programming Language: Test Organization](https://doc.rust-lang.org/book/ch11-03-test-organization.html) describes them.

- **Unit tests:** Put them in the file they test, in a `#[cfg(test)] mod tests` block that opens with `use super::*;`. They can test private functions. The one exception is a file whose tests the next rule moves out.
- **Large test modules:** When a file's tests outgrow its code and make the file hard to read, move the `tests` module to `<file>/tests.rs` with a file for each topic under `<file>/tests/`, as `watch/tests/` does. Put what the topics share in `tests.rs`. Don't give a test module the name of a crate or of a module its parent uses, such as `core` or `news`, because `use super::*` then finds the test module.
- **Shared test helpers:** Put a helper that other modules' tests use in `<file>/fixture.rs`, declared as `#[cfg(test)] pub(crate) mod fixture;`, as `git/fixture.rs` is. A fixture exports its own helpers and nothing it imports. Keep every `tests` module private, and don't import from another module's `tests`.
- **Integration tests:** Put them in the one test program, `crates/heelr/tests/it/`, as a module for each area declared in `it/main.rs`, with shared helpers in `it/common.rs`. Don't add a file directly under `tests/`: each one is its own crate, linked against the library again. The tests see only the public API. Keep the binary's `main.rs` thin and the logic in the library crate, so an integration test can call it. The program's files are in `crates/heelr/src/bin/heelr/`, and every file in `crates/heelr/src/` belongs to the library.
- **Names:** Write a snake_case phrase that names the unit, then what it does: `parse_reads_a_mapping`, or `anchor_follows_its_line_when_lines_are_added_above`. Don't prefix a name with `test_`. The `#[test]` attribute and the `tests` module already say it.
- **Structure:** Set up, act, then assert, with a blank line between the three parts. Don't label them with comments. Test one behaviour in each test.
- **Assertions:** Use `assert_eq!` and `assert_ne!` instead of `assert!(a == b)`, because they print both values when they fail. When the two values don't explain the failure, add a message.
- **Errors:** `unwrap()` and `expect()` are fine in a test. A test can also return `Result` and use `?`.
- **Panics:** To test a panic, use `#[should_panic(expected = "...")]`. Without the expected text, any panic passes the test.
- **Doc tests:** An example in a public item's doc comment runs as a test. `just test` runs `cargo test`, which runs the doc tests with the rest. It isn't `cargo-nextest`, because that starts a process for each test, which is slow on Windows. [The testing opinion](https://github.com/awesome-humans/rust/blob/main/opinions/testing.md) makes an exception for that.
- **When a test fails after a deliberate change,** change the test to match the new behaviour. Don't change the code to match the old test.

### Seeing tests fail

- **See every test fail on its assertion before you trust it to pass.** A test that has never failed might assert a tautology or lock in a bug, and coverage and a green run can't tell it from a working test. Writing the test first isn't enough: a test that failed only because the function didn't exist might pass whatever the function does. After a test passes, break the code under test once for each assertion, and see the test fail on that assertion's line. Then revert, and see it pass.
- **Review a passing suite by trying to break it.** Write the simplest wrong implementation that passes every test, then add a test case that catches it. Stop when a wrong implementation takes real effort. Round trips are the usual gap: an encoder and a decoder that share a mistake pass any test that only compares output with input, so assert the intermediate value too. In the example, a label without the `heelr.run=` prefix would round-trip, and `hc` would never find the terminal.

  ```rust
  #[test]
  fn run_label_round_trip_returns_the_original_run() {
      let run = Run::new("fix-anchors");

      let label = run.to_label();
      let round_tripped = Run::from_label(&label).unwrap();

      // Fails if `to_label` and `from_label` agree with each other but not with `hc`.
      assert_eq!(label, "heelr.run=fix-anchors");
      assert_eq!(round_tripped, run);
  }
  ```

Both rules come from [awesome-humans/dotnet: Testing: Seeing tests fail](https://awesome-humans.net/dotnet/opinions/testing/#seeing-tests-fail), which cites the sources.

## Maintaining this repository

- **Start every piece of work in a new git worktree,** with `git worktree add -b <branch> <dir> main`. Never switch branches in place. A new worktree has no `node_modules/`, so run `just install` in it before `just check`.
- **Name a branch after its commit's type,** from the table below, then a slash and a short kebab-case slug, such as `docs/branch-names`. Name the worktree's folder the same, with a dash for the slash: `docs-branch-names`. When `heelr run start --worktree` makes the worktree, keep the branch and folder names it gives, because it names them after the run, and a run's name can't hold a slash. Settle the name before you open the pull request, because renaming the branch of an open one closes it.
- **Keep agent attribution out of history.** No `Co-Authored-By` trailers or "Generated with" lines in commits, pull request titles, or descriptions, and commit under the author's git identity. This overrides any harness default. End each comment an agent posts on an issue or pull request with a line that names the harness and model instead, in small italics: `<sub><i>Written by an agent: Claude Code, Fable 5.2.</i></sub>`, with the harness and model that wrote it. If a skill was driving the work, name it too: `<sub><i>Written by an agent: Claude Code, Fable 5.2, ship skill.</i></sub>`.
- **Follow [Conventional Commits 1.0.0](https://www.conventionalcommits.org/en/v1.0.0/) for commit messages and pull request titles.** A pull request squash-merges under its title, so the title becomes the commit subject in `git log`. Use the form `<type>[(scope)]: <description>`, in lowercase and the imperative, and keep it to 72 characters or fewer, counting the pull request number that GitHub appends, such as `(#123)`.

  | Type       | Use for                                            |
  | ---------- | -------------------------------------------------- |
  | `feat`     | New behaviour in the CLI, a mod, or the site       |
  | `fix`      | Bug fixes                                          |
  | `test`     | Tests that change no behaviour                     |
  | `docs`     | The plan, the README, this file, and code comments |
  | `refactor` | A change that keeps behaviour the same             |
  | `ci`       | Workflow plumbing                                  |
  | `chore`    | Dependencies and housekeeping, as Renovate's       |

- **Write a pull request's title for its reader.** Say what they'll notice, in plain words, without an internal name such as `turn-ended`.
- **Bring each open branch up to date after a pull request merges.** Merge `main` into it in its own worktree, and run `just verify` there before you call it ready, because two branches that merge without a conflict might not compile together.
- **Never run `gh pr update-branch`.** It makes a merge commit under the engineer's account, and the squash can then put their private email in a trailer on `main`. Before you merge a pull request, read the trailers of its squash message.

### The roadmap

[roadmap.yaml](roadmap.yaml) lists what Heelr has and what comes next, in the planned order. The comment at its top says what each field means, and `just roadmap`, which `just check` runs, checks it.

- **Only the engineer decides** what's on it, when an item moves, and the order. Ask them before each edit.
- **Move an item in the pull request that does its work,** and not in one of its own. The first pull request for an item moves it to `now`, and the one that finishes it moves it to `done`. A new idea can have a pull request of its own.
- **When only a person's trial can finish an item,** have them try it before the pull request that moves it to `done` merges.
- **Name the item in its pull request.** End the description of a pull request for an item with the trailer `Roadmap: <id>`. CI fails when an id isn't in the file, but passes a line it can't read as an id, such as one that ends in a full stop. A pull request for no item leaves the line out.
- **Write a title as what a user notices,** and not how it's built, because a design changes.
- **Don't confuse it with the drover route.** A route is one space's working order, which its drover keeps with `heelr route`. It's private to that space.

### Pull request descriptions

A pull request squash-merges with its description as the commit body. GitHub renders the description as Markdown, but `git log` shows it as plain text, so write it to read well both ways.

- **Keep a description to about 250 words, before the trailers.** Each change's detail is in its `docs/` file, the alternatives and the sources you read are in the commits, and the background is in the issue. Give each known risk, and each check you didn't run, one line.
- **Start with `## What changed`.** Describe the change as a reader sees it, not file by file, and say what you ran to check it.
- **Follow with `## Why`.** State the problem or the decision in the present tense, as the code stands without the change.
- **Add another `##` section only for something the merged commit needs,** such as a setting to turn on before a workflow works.
- **Use only Markdown that reads as plain text:** paragraphs, `##` headings, `-` lists, `**Label:**` leads, and inline code.
- **End with trailers,** one per line in the last paragraph. Use `Closes: #12` for an issue the change finishes, `Refs: #12` for one it only relates to, and `Roadmap: <id>` for an item of [the roadmap](#the-roadmap).

### Agent reviews

Any agent or person who reviews a change here, whatever tool runs the review, judges it by [REVIEW.md](REVIEW.md): what counts as Important, what each severity means, and its cap of five Nits. Read it before you review. This file stays the source of every other rule.

The agent reviewer, Greptile, reviews every pull request here except Renovate's and Dependabot's. Greptile reads [greptile.json](greptile.json) at the root of this repository. Claude is the second reviewer, and reviews only when you ask: comment `@claude review this pull request`, and `.github/workflows/claude.yaml` posts each finding as an inline comment on its line, with its own comment as the summary.

- **Check that the review started.** The agent reviewer reviews a new pull request when it opens, and not each push after that, because each review costs a credit. For a review of later commits, comment `@greptileai review`. For a second review, from Claude, comment `@claude review this pull request`.
- **Its findings are advisory.** The agent reviewer never blocks a merge: the engineer decides what merges. Still, answer every finding: fix it, or reply with the reason you didn't. End the reply with the agent attribution line, and don't resolve a thread without doing one or the other.

### Herdr's sources

herdr-app and herdr-core are still in development, and a change in either can break Heelr. Keep a local clone of each, [herdrdev/herdr-app](https://github.com/herdrdev/herdr-app) and [herdrdev/herdr-core](https://github.com/herdrdev/herdr-core). When the plan or the code depends on how Herdr behaves, read from the clone.

- **Keep each clone on its default branch, clean, and up to date.** On 2026-12-25 that was `master` in both, and neither had a `main`. Before you read from one, run `git status` and `git pull --ff-only` in it. Don't commit or leave edits there.
- **Leave a clone that's on another branch or has edits as it is.** Run `git fetch` and `git remote set-head origin --auto` in it, then read with `git show origin/HEAD:<path>` or `git grep <pattern> origin/HEAD`, which is the default branch whatever its name, and name the commit you read.
- **When a pull brings a change that Heelr depends on,** say so, and check what it breaks before you continue: `just verify`, and `heelr doctor` against the new build.
- **When you record a finding in the plan, name the commit you read from,** as [docs/findings.md: Phase 0 findings](docs/findings.md#phase-0-findings) does.

## Writing style

These rules cover all prose here: the plan, this file, the site's pages, skills, agent templates, recipes, code comments, commit messages, and pull request descriptions. Make it clear, concise, and technically accurate. Write one paragraph per line, unwrapped. Where they don't settle a question, follow the [Google developer documentation style guide](https://developers.google.com/style).

### Voice

- **Write for a working developer who uses coding agents.** Assume they know git worktrees, pull requests, and a terminal multiplexer. Don't assume they know Herdr's mod API, or any other project.
- **Address the reader as "you", and use the imperative for instructions.**
- **Use active voice and present tense.**
- **Use common contractions,** such as _don't_ and _isn't_. A reader scanning the page can miss _not_.
- **Use plain words.** Write _use_, not _utilize_, and _for example_, not _e.g._ Use _can_ for ability and _might_ for possibility. Reserve _must_ for a hard requirement.
- **Drop filler.** Don't write _please_, _simply_, _easy_, or _quickly_. Avoid exclamation marks.
- **Avoid idioms and figurative language.** They don't translate. Heelr's own vocabulary is the one exception, because the plan defines each term.

### Content

- **Lead with what matters.** Put the recommendation or the action first, and the reason after it.
- **Put a condition before the instruction it limits.** Write "For details, see `PLAN.md`", not "See `PLAN.md` for details".
- **Make link text say where the link goes.** Never use _here_ or a bare URL.
- **Make every sentence carry a fact the reader can act on or check.** Name the exact command, label, file, or version. A measured number beats an adjective.
- **Cut what doesn't add a fact.** Delete a sentence that restates the one before it, or that comments on the text instead of the subject.
- **Write the shortest piece that does the job.** Before you finish, cut each section to what its reader needs to act or check. Leave the rest where it lives: the code, the area's `docs/` file, the commit message, or the issue.
- **Keep sentences and paragraphs short.** Aim for about 20 words a sentence, and split one over 35. Three or four sentences is plenty for a paragraph. A bold lead on a list item is its label, so it doesn't count as one of them.
- **Help a reader scan.** Use a numbered list for steps in order, a bulleted list for items that aren't, and a table when the same attributes repeat across items. Use sentence-style capitalisation for headings.
- **Write a description-list line as `**Label:** definition`.** Don't use an em dash as the separator.
- **Use the serial comma,** and write a range with _to_, not an en dash.
- **Write dates as ISO 8601 (`2026-11-13`), in UTC.** To get today's date, run `date -u +%F`.

### Sentences

A reader should understand each sentence on the first pass. [docs/writing.md](docs/writing.md) gives a before and after for each rule.

- **Give every pronoun a clear referent.**
- **Write out what an ellipsis or _either way_ leaves out,** unless the rest of the sentence supplies it.
- **Write each clause in full,** with its own subject and verb.
- **Attach a clause to the noun it describes.**
- **Keep the subject next to its verb.**
- **State the claim outright.**
- **Give a reason with _because_.** A colon or a _which_ clause leaves the reader to find the link.
- **Make a bold lead say what to do.** A description list keeps its `**Label:**` instead.
- **Tie a claim to a date or a commit, never to _now_ or _currently_.** Heelr has no releases yet, so a `docs/` file dates its history and a finding about Herdr names the commit it read.
- **Use the perfect tense with _since_.**

### Comments

These rules cover comments in the code, the workflows, the `justfile`, and configuration files.

- **Say what the line can't.** Give a setting, a step, a recipe, or a documented item one or two lines: what it does, and why when the code doesn't show it. That covers `///` and JSDoc comments. It leaves out `//!`, and a comment on a file's first line that isn't `///` or `/**`, because each describes a whole file.
- **Put history, rejected alternatives, and the sources you read in the commit message.** A comment describes the code as it stands. The dated history of what's built goes in the area's `docs/` file, and a finding about Herdr goes in [docs/findings.md](docs/findings.md).
- **Move a reason longer than two lines to PLAN.md or a `docs/` file,** and name it in the comment.

### Rhythm

Agents write most of the prose here. Four patterns are fine occasionally and read as machine-written in bulk:

- **Em dashes:** Use at most one a sentence, and only for a real turn. A colon, a comma, or a full stop usually works better.
- **"X, not Y" contrasts:** Keep one only when a reader would otherwise choose the rejected option.
- **Parenthetical asides:** If an aside carries real content, make it a sentence. If it restates its sentence, delete it.
- **Lists of three:** Don't pad a list to three items because three sounds complete.

### Stock phrases

Agents bring a few idioms of their own. Replace each with the plain statement it stands for: the failure a check catches, the decision the plan rests on, or the cost a feature repays.

| Avoid                                              | Write instead                               |
| -------------------------------------------------- | ------------------------------------------- |
| load-bearing                                       | what depends on it                          |
| belt and braces                                    | the second check, and what it catches       |
| earns its keep, earns its place                    | the benefit, measured                       |
| escape hatch                                       | the setting, flag, or command that opts out |
| bites                                              | the failure, and when it happens            |
| for free                                           | without extra code, or what's included      |
| pull the other way                                 | the opposing claim, and who makes it        |
| reach for                                          | use                                         |
| worth noting                                       | (delete it, and state the fact)             |
| _honest_, _genuinely_, _quietly_ (as intensifiers) | (delete them)                               |

A literal use isn't an idiom. _Silently_ for a failure that raises no error stays, and so does _drift_ for two copies that diverge. Heelr's vocabulary, such as _drover_, _herd_, and _route_, isn't a stock phrase either.

### Spelling and terms

- **Use Australian spelling, except where a platform names the word.** Write _behaviour_ and _organise_. A Herdr command, an `hc` label, an Azure DevOps field, or a GitHub API name keeps its own spelling.
- **Write _Heelr_ for the product and `heelr` for the CLI.** The capital matches Herdr. Anything a machine reads stays lowercase: the command, a label such as `heelr.role`, a mod name, and a path.
- **Use Heelr's vocabulary.** Write _drover_, _herd_, and _route_ as [PLAN.md: Vocabulary](PLAN.md#vocabulary) defines them. Name another project's term only when you describe that project.
- **`just spell` checks spelling.** When it flags a correctly spelled name or term, add the word to `cspell.words.txt` in the same commit, sorted and ignoring case. Never add an American spelling there.

### Agent prompts

An agent reads a template or a skill in every session, so each sentence costs tokens every time. Cut what doesn't change the agent's behaviour.

### Scope

Checks enforce two rules: `just spell` the spelling, and `just comments` the length of a comment in Rust, JavaScript, the `justfile`, and the workflows. The others are review guidance: no count can tell whether a contrast or an aside is justified. A reviewer reads the prose a change adds against them, as [REVIEW.md](REVIEW.md) directs. They apply to prose written here, never to a third party's title, quotation, or identifier.
