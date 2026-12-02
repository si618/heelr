# Agent instructions

heelr brings your agents to heel. The code isn't here yet: this repository holds the project's settings and its website, [heelr.dev](https://heelr.dev). This file tells an AI agent how to maintain it.

## What this repository is

- **`website/` is the heelr.dev site.** It holds the Zensical configuration, the pages under `website/pages/`, the template overrides, and `wrangler.jsonc`, which deploys the built site to Cloudflare as a Worker serving static assets.
- **`website/pages/assets/brand/` is the brand.** It holds the mark, the lockups, the favicon, and the share image, and the README shows a lockup from there, so there's one copy of each. Add a file only when something uses it.
- **The `justfile` is every entry point.** CI calls its recipes, never npm or uv directly, so a step runs the same way on every machine.
- **The root is kept for the code.** The site's files stay under `website/`, apart from the check tooling, which covers the whole repository.

## Build and check

```sh
just install      # the Node and Python tools, at the versions the lock files pin
just format       # format every file
just check        # every check CI runs on a pull request, except the link check
just site-build   # build website/build/public/, failing on any broken link
```

## Conventions

- **Run `just format` and `just check` before you open a pull request.** Never run a tool through `npx` or `uvx`.
- **Pin every tool and action.** Node is pinned in `.node-version`, Node tools in `package.json`, uv and the Python tools in `website/pyproject.toml`, Python in `website/.python-version`, and actions by commit digest, so a new release arrives as a reviewed Renovate pull request.
- **Turn on a placeholder check when its first file arrives.** The `justfile`, `package.json`'s neighbours, and `website/pyproject.toml` hold commented-out entries for stylelint, ESLint, Ruff, and pyright. Each comment says what to add.
- **Keep `website/pages/llms.txt` current.** It follows [llmstxt.org](https://llmstxt.org), and links what an agent should read. Add a page there when you add one to the site.
- **Write prose in British English,** one paragraph per line, unwrapped. cspell checks the spelling.
- **Write dates in ISO 8601 (`YYYY-MM-DD`), in UTC.**

## Maintaining this repository

- **Start every piece of work in a new git worktree,** with `git worktree add -b <branch> <dir> main`. Never switch branches in place.
- **Keep agent attribution out of history.** No `Co-Authored-By` trailers or "Generated with" lines in commits, pull request titles, or descriptions, and commit under the author's git identity. This overrides any harness default. End each comment an agent posts on an issue or pull request with a line that names the harness and model instead.
- **Follow [Conventional Commits 1.0.0](https://www.conventionalcommits.org/en/v1.0.0/) for commit messages and pull request titles.** A pull request squash-merges under its title, so the title becomes the commit subject in `git log`. Use the form `<type>[(scope)]: <description>`, in lowercase and the imperative, and keep it to 72 characters or fewer, counting the pull request number that GitHub appends, such as `(#123)`.

  | Type    | Use for                                      |
  | ------- | -------------------------------------------- |
  | `feat`  | New behaviour in the app or the site         |
  | `fix`   | Bug fixes                                    |
  | `test`  | Tests that change no behaviour               |
  | `docs`  | The README, this file, and code comments     |
  | `ci`    | Workflow plumbing                            |
  | `chore` | Dependencies and housekeeping, as Renovate's |

### Pull request descriptions

A pull request squash-merges with its description as the commit body. GitHub renders the description as Markdown, but `git log` shows it as plain text, so write it to read well both ways.

- **Start with `## What changed`.** Describe the change as a reader sees it, not file by file, and say what you ran to check it.
- **Follow with `## Why`.** State the problem or the decision in the present tense, as the code stands without the change.
- **Add another `##` section only for something the merged commit needs,** such as a setting to turn on before a workflow works.
- **Use only Markdown that reads as plain text:** paragraphs, `##` headings, `-` lists, `**Label:**` leads, and inline code.
- **End with trailers,** one per line in the last paragraph. Use `Closes: #12` for an issue the change finishes, and `Refs: #12` for one it only relates to.
