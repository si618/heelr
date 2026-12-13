# Review instructions

These instructions guide automated pull request reviews in this repository. The agent reviewer (currently Greptile, on trial until 2026-12-20) reads them, and so can any other agent asked to review a pull request here. They add review-specific guidance, such as what each severity means, to [AGENTS.md](AGENTS.md), which stays the source of every other rule.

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
- **Weaker review rules.** A change to `REVIEW.md`, `greptile.json`, or `AGENTS.md` that drops an Important item, raises the nit cap, or skips a path or a class of finding, without saying why. The agent reviewer reads these files from the pull request's own branch, so such a change can soften its own review.

## Cap the nits

Report at most five Nits per review, the ones a reader would notice first. Writing-style findings, from [AGENTS.md: Writing style](AGENTS.md#writing-style), are Nit at most. Quote the words and give the plain rewrite.

## Don't report

- Anything CI already enforces: formatting, ESLint, `tsc`, cspell, Clippy, the tests and their coverage gate, links, and the site's strict build.
- Generated files, and the copy of Prism: `Cargo.lock`, `package-lock.json`, `website/uv.lock`, `mods/types/heelr.d.ts`, and `mods/heelr-review/prism.js`.
- Wording, spelling, or titles inside a third party's quotation, title, or identifier.
- An issue the pull request didn't introduce or make worse. Report one as pre-existing only when the changed lines depend on it.

## Always check

- A pull request title follows Conventional Commits, and its description follows [AGENTS.md: Pull request descriptions](AGENTS.md#pull-request-descriptions).
- A page added to the site has an entry in `website/pages/llms.txt`.
- A change that touches a mod says in its description whether `just check-mods` passed, and one that touches `crates/` names the commit `just verify-windows` passed at.
- A change that contradicts the plan changes the plan in the same pull request, and says why under `## Why`.

## Evidence

Cite `file:line` for every finding about this repository's behaviour. Don't infer behaviour from a name. A finding about how Herdr behaves names the herdr-app or herdr-core source it relies on.
