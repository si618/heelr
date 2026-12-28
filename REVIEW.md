# Review instructions

These instructions guide any review of a change in this repository. Heelr's `standards` reviewer reads them as its rules in each round of a run's review, where the change is a run's branch and has no pull request yet. The agent reviewer reads them on a pull request, and a person reviewing here can follow them too. They add review-specific guidance, such as what each severity means, to [AGENTS.md](AGENTS.md), which stays the source of every other rule.

## What Important means here

Reserve Important for these. Everything else is Nit at most.

- **A correctness bug** in the CLI, a mod, the site, a `justfile` recipe, or a workflow. Give the input or state that fails, and what happens.
- **A broken design rule.** A mod or an agent that writes state instead of calling the `heelr` CLI, status inferred from a terminal's screen instead of read from `hc`, or anything that pushes, merges, or removes a worktree without the engineer asking. [PLAN.md: Principles](PLAN.md#principles) lists the rest.
- **A platform hazard.** Rust code that calls a shell, builds a path by joining strings, or puts a platform difference outside the one module that owns it.
- **A workflow hazard.** An action that isn't pinned by digest, a permission wider than the job needs, a secret that a pull request from a fork could reach, or untrusted input pasted into a script.
- **A deploy hazard.** A deploy that could reach heelr.dev from anything but `main`, or a preview that could replace the live site.
- **An unpinned tool.** A tool or dependency that isn't pinned, or a step that runs one outside the `justfile`'s recipes.
- **A test that can't fail.** An assertion that holds whatever the code does, or a round trip that never checks the intermediate value. [AGENTS.md: Seeing tests fail](AGENTS.md#seeing-tests-fail) gives the example.
- **A stale record.** A change to a command, a mod, a label, or a state file that leaves its `docs/` file, [PLAN.md](PLAN.md), or the diagram AGENTS.md names out of date.
- **Work data.** A name, a URL, or text from a provider that isn't this repository's own, in a file, a fixture, a commit message, or a pull request's description: [AGENTS.md: Work data](AGENTS.md#work-data). So is a change to `leaks.allow.txt` or `scripts/leaks.mjs` that lets more through, because a real name in the allow list is itself a leak.
- **Weaker review rules.** A change to `REVIEW.md`, `greptile.json`, or `AGENTS.md` that drops an Important item, raises the nit cap, or skips a path or a class of finding, without saying why. The agent reviewer reads all three from the pull request's own branch, so such a change can soften its own review there. Heelr's rounds read `REVIEW.md` and `.heelr.json`'s `review` section from the commit the run's worktree started at, which Heelr recorded before the worker could act, so a run's own worker can't change its rules. That commit is the drover's `HEAD` when the run starts, though, so an earlier worker that moved `main` can change a later run's rules: [PLAN.md: What an agent can get past](PLAN.md#decisions-made). And a reviewer starts in the run's worktree, and its harness loads that worktree's `AGENTS.md` and `CLAUDE.md` as instructions, so a change to those can still soften a Heelr round.

## Severity in a Heelr review

A Heelr reviewer records each finding as `must`, `should`, `consider`, or `note`. Heelr sends the confirmed findings of `should` or `must` back to the run's worker to fix, and a round with none of them is clean (`crates/heelr/src/findings.rs`, `MUST_FIX`). The engineer reads the rest. Use these words as follows:

| Severity   | Use it for                                                                                                                                | What it causes                                         |
| ---------- | ----------------------------------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------ |
| `must`     | An Important finding                                                                                                                      | The worker fixes it, and the round isn't clean         |
| `should`   | A record the change makes wrong that "A stale record" doesn't cover, such as a code comment, a help text, or a doc that item doesn't name | The worker fixes it, and the round isn't clean         |
| `consider` | A Nit, such as a writing-style finding                                                                                                    | It stays open for the engineer, and the round is clean |
| `note`     | Something the engineer needs to know that nobody changes in this work, such as a check you couldn't make                                  | It stays open for the engineer, and the round is clean |

In a Heelr round, the cap on nits counts `consider` and `note` together, and a `should` is outside it: report every `should`, because one left out leaves the round clean and the worker never fixes it. On a pull request, report a `should` as a Nit and a `note` as a comment with no severity. There all three count toward the cap together, with each `should` ahead of the rest, so the cap stays at five.

## Cap the nits

Report at most five Nits per review, the ones a reader would notice first. In a Heelr round a `should` doesn't count toward the five, and on a pull request it does: [Severity in a Heelr review](#severity-in-a-heelr-review) says why. Writing-style findings, from [AGENTS.md: Writing style](AGENTS.md#writing-style), are Nit at most. They include a comment that breaks the Comments rules in AGENTS.md, and on a pull request a description over about 250 words. Quote the words and give the plain rewrite.

## Rust

Judge a change in Rust by [the Awesome Humans of Rust conventions](https://awesome-humans.net/rust/llms-simon-mckenna.txt) too, reading each opinion that covers it. Include the house opinions of the `simon-mckenna` profile, which this repository follows. Where this repository's rules differ, they win. A departure is Nit at most, so `consider` in a Heelr round, unless it's also an item under [What Important means here](#what-important-means-here). Quote the opinion's rule.

Read the opinions, and don't judge from memory:

- **With `follow-rust-opinions` installed in your home folder,** read its files under `references/opinions/`, such as `~/.claude/skills/follow-rust-opinions/references/opinions/rust.citation-free.md`. Open each by its full path, under `~/.agents/skills/` when it isn't under `~/.claude/skills/`, and don't search for it, because a search can skip a linked folder. You don't need to run the skill.
- **Otherwise,** fetch the link above and the opinions it links.
- **When you can do neither,** say so once: as a `note` in a Heelr round, or in your summary on a pull request.

## Don't report

- Anything CI already enforces: formatting, ESLint, `tsc`, cspell, the length of a comment that `just comments` fails, Clippy, the tests and their coverage gate, links, and the site's strict build.
- Generated files, and the copy of Prism: `Cargo.lock`, `package-lock.json`, `website/uv.lock`, `mods/types/heelr.d.ts`, and `mods/heelr-review/prism.js`.
- Wording, spelling, or titles inside a third party's quotation, title, or identifier.
- An issue the change didn't introduce or make worse. Report one as pre-existing only when the changed lines depend on it.

## Always check

- A page added to the site has an entry in `website/pages/llms.txt`.
- A change that contradicts the plan changes the plan in the same change.

## On a pull request

Skip this section when the change has no pull request, as in a round of a Heelr run's review.

- The title follows Conventional Commits, and the description follows [AGENTS.md: Pull request descriptions](AGENTS.md#pull-request-descriptions), including its limit of about 250 words before the trailers.
- A change that contradicts the plan says why under `## Why`.
- A change that touches a mod says in its description whether `just check-mods` passed.

## Evidence

Cite `file:line` for every finding about this repository's behaviour. Don't infer behaviour from a name. A finding about how Herdr behaves names the herdr-app or herdr-core source it relies on.
