# Privacy

Heelr has no account, no usage telemetry, and no server of its own. Its website, heelr.dev, [counts visits](#the-heelrdev-site) through Cloudflare alone. The `heelr` CLI opens no internet connection itself: it starts `hc`, `git`, `gh`, your repository's checks, and your coding agents, and some of those do.

Written on 2026-12-26 from the code at `103f881`, and corrected on 2026-12-27. On 2026-12-26 `heelr demo --fake` ran under `strace` on Linux, and `heelr` and each `git` and `hc` it started connected to local sockets alone.

**Review by 2027-01-27,** or when Heelr's crates are published if that's sooner, because that changes how Heelr is installed.

## What leaves your machine

Your data can leave through the programs Heelr starts, as documented below. Whoever receives it has their own privacy terms.

- **Your coding agents send what they read to their provider.** Claude Code is the one agent Heelr starts, and it sends prompts, code, and output to the provider you've set it up with: [Claude Code: Data usage](https://code.claude.com/docs/en/data-usage). Besides the ones you start by name, such as with `heelr demo` or `heelr reflect --read`, these start agents:
  - **`heelr up`** starts the drover, which starts workers.
  - **A worker's delivery** starts a review: by default three reviewers for each round, and a verifier when they find something. `"review": false` in the repository's `.heelr.json` turns reviews off.
  - **Something to tell a worker that has stopped** starts it again: findings a round hands back, a fix you send with `heelr review send`, or a question you ask with `heelr review ask`.
  - **`heelr down`** starts the reflector when there's something to read. `heelr settings set reflect.on_down false` turns it off.
  - **`heelr demo end`** starts one too, on what the demo's workers learned. `--no-reflect` starts none.
- **`heelr pr review` asks GitHub about the pull request you name,** and so does `Review a pull request` in the Heelr menu, which runs it. `gh api` asks with your `gh` sign-in, and Heelr never sees the token. Heelr sets `GH_TELEMETRY=false` for it, so `gh` sends no usage telemetry for this command. It still does for one you or an agent runs, unless you turn it off: [GitHub CLI telemetry](https://docs.github.com/en/github-cli/github-cli/github-cli-telemetry). It doesn't look for a new version of itself, because `gh` 2.108.0 does that only when its output is a terminal, and here Heelr reads it. `git` then fetches the commits into a clone of Heelr's own, without signing in. It takes public repositories alone, and posts nothing: [Pull requests](pull-requests.md).
- **`heelr report artifact` publishes the progress report to claude.ai.** It's off until you run it. The drover's agent uploads the page, which starts private. The page shows the space's id, each run's name, status, and news, and the last line each worker reported about its progress. It holds no code, but read those lines before you share it. `heelr report file` copies the same page to a path you choose, so a synced or shared folder shares it.
- **A space on another machine is reached through `hc`.** The mods run `heelr` there and show what it prints, and `heelr doctor` asks each machine `hc machine ls` lists for its versions.
- **`git` can contact your remote on its own** when Heelr makes a worktree or a diff in a repository that uses Git LFS or a partial clone.
- **The repository's checks and your agents can do more.** A check in `.heelr.json` is any program, and it runs as you. The drover can push, or open a pull request, when you ask it to.

Heelr never looks for an update. Building it with `just install-cli` downloads its crates from crates.io.

Heelr runs in Herdr, which has its own terms. The Herdr app's releases send a daily usage report unless you turn it off, and check for updates: [Herdr app: Security and privacy](https://github.com/herdrdev/herdr-app/blob/master/docs/security.md). Heelr's mods make no network request.

## What Heelr stores

Everything is in ordinary files on the machine the space lives on, apart from the Herdr app home, which is on the machine that runs the app. Heelr doesn't encrypt them. It creates them with your default permissions, so other users of the machine might be able to read them.

| Where                                                                                                                               | What it holds                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                   |
| ----------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| State folder: `~/.local/state/heelr/` on Linux, `~/Library/Application Support/heelr/` on macOS, `%LOCALAPPDATA%\heelr\` on Windows | For each space: briefs, the route and its journal, news, progress, learnings, and reviews. A review holds findings, your comments, what the drover quotes you as deciding, and the lines of code they're about. It holds the ids of the commits each round brought, and not their messages or authors, which stay in git. It also holds each verifier's verdict with its reason, `can't tell` included, the commit a worker names for a fix, and whether anyone asked for that fix. Each agent session has its id, model, and folder, not its transcript. `watcher-build` holds the commit the last watcher's `heelr` was built from, or `none` |
| Config folder: `~/.config/heelr/` on Linux, the state folder on macOS, `%APPDATA%\heelr\` on Windows                                | Your settings, a log of changes to them, playbooks, and reviewers                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                                               |
| `reavr/` beside the state folder                                                                                                    | For each pull request you opened: its title, author, link, and branches, its description as of each round, in `prs/<key>/descriptions/`, your comments, and a checkout of its base branch. For each repository, a full clone, which can hold commits you never pushed when it starts from a clone of yours                                                                                                                                                                                                                                                                                                                                      |
| Your repository, under `refs/heelr/`                                                                                                | A commit of the worktree for each review round, without the new files it holds back. A run started with `--worktree` also gets a worktree and a branch                                                                                                                                                                                                                                                                                                                                                                                                                                                                                          |
| The Herdr app home, `~/.config/herdr-app/`                                                                                          | The mods, their view state, such as which files you marked as viewed, the panel's place in your layout, and in `shared.json`, what the mods last showed: your spaces' names, their runs, and what waits on you. It also holds the link of a pull request while its dialog is open, or until the signal takes it, but no other text you type there, the repository and number of one that failed to open with the error, and the folder of each one's tab                                                                                                                                                                                        |

`HEELR_STATE`, `HEELR_CONFIG`, `REAVR_STATE`, and `HERDR_APP_HOME` each name another folder, and so do `XDG_STATE_HOME` and `XDG_CONFIG_HOME` on Linux.

**Check that `.gitignore` covers your secrets before a review.** A round's commit holds every file git doesn't ignore, untracked ones included, apart from the new files it holds back: one over 1 MiB, or one named like a secret, such as `.env` or `id_rsa`. A new file is one that no commit holds yet. Heelr goes by a file's name alone, so a password in `notes.txt` goes in. A file it holds back goes in once it's committed, or once you add it with `heelr review start --include <path> --read`, which refuses an agent's terminal: [Review: Rounds](review.md#rounds).

**Git also keeps work that no round holds.** Delivering a run records its work, even when no round opens, and Heelr can record it again later to see whether it changed. Each time, git stores a copy of each changed or new file in the repository's `.git/objects`, apart from the new files a round holds back. So a password you save in a file and take out again can stay there, in no ref, until git prunes it.

**Heelr keeps no copy of your files when it shows a review.** It compares them with the latest round, and the open review pane does that every 5 seconds. Git writes what it reads to a folder under `compare/` in the space's state folder, which only you can open, and Heelr deletes the folder after each comparison. A command that's killed midway leaves its folder there, and the next comparison that runs alone in that space deletes it. In a repository that uses Git LFS, its filter still keeps a copy of each changed LFS file under `.git/lfs/objects`, until `git lfs prune` deletes it.

An ordinary `git push` leaves `refs/heelr/` out, and `git push --mirror` sends it. Before 2026-12-26, Heelr held nothing back, so an older round can hold such a file until [you remove it](#remove-it).

`hc` keeps each terminal's screen and history, and Claude Code keeps its own transcripts. Heelr removes neither.

## What Heelr reads

Besides its own files, Heelr reads your repositories. The first `heelr pr review` of a repository can copy the history of a clone you have open in a terminal, and never writes to that clone. `heelr pr review` reads the git remotes of the folder it runs in, and `Review a pull request` those of the shown space's folder, to tell which repository a number is in. A remote's address can hold a password: Heelr keeps and prints only the owner and the repository's name. What you type in that dialog is an argument of a `heelr` on this machine, so another program here can see it while that runs. Heelr gets each terminal's labels, status, and folder from `hc`. It also reads Herdr's settings and layouts, and looks in Claude Code's folders for the skills your playbook names, and in its `settings.json` and `settings.local.json` for whether those are turned off. Heelr reads no agent's transcript and no terminal's screen.

Heelr doesn't look for passwords or tokens, but a file it reads can hold one. Claude Code's settings can hold a key under `env`, which Heelr neither uses nor stores. A review stores what your files hold, as [What Heelr stores](#what-heelr-stores) says.

## Remove it

1. Run `heelr down --drover --no-reflect` in each space, and close the space in Herdr.
2. Run `heelr clean --space <id>`, with the id of any space, to list what's left. Then add `--yes` to remove it: [Cleaning up](cleaning-up.md). It removes a closed space's folder and its rounds' refs. While a space stays open, its learnings and any review whose worktree still exists stay too.
3. Remove any run's worktree you no longer need with `git worktree remove <folder>`, because `heelr clean` leaves them. `git worktree list` shows each one. Then delete each run's branch with `git branch -d <branch>`, which refuses to delete work that isn't merged. It also refuses a branch that was squash-merged, so check that one yourself.
4. To remove any ref that's left, run `git for-each-ref --format='delete %(refname)' refs/heelr | git update-ref --stdin` in each repository. Git deletes the commits themselves, and the copies that no round holds, when it next prunes, and `git gc --prune=now` does it at once, along with every other commit that nothing refers to.
5. Delete the state folder, the config folder, and `reavr/`. `heelr clean` never touches `reavr/`. On macOS the first two are one folder, so this step also deletes your settings and playbooks.
6. Take Heelr out of the Herdr app:
   - Run `heelr undock`. If the app shows the layout `heelr`, switch to another, such as with `herdr-app do layout.switch --name main`, because `shared.json` names the layout the app shows. Then quit the app, because it writes these files while it runs.
   - In the app home, delete `layouts/heelr.json`, which `heelr dock` made if you docked into one of the app's own layouts.
   - Delete the folders `heelr`, `heelr-clean`, `heelr-debug`, `heelr-menu`, `heelr-review`, and `heelr-settings` from `mods/`, and from `data/`, which holds what each mod saved.
   - In `shared.json`, remove each entry whose name starts with `heelr-`. The rest of the file is the app's, and your other mods'.
7. Delete what the `just` recipes installed. `XDG_CONFIG_HOME` and `XDG_DATA_HOME` replace `~/.config` and `~/.local/share` in these paths:
   - **`just install-templates`:** the `heelr-*.md` files in `~/.config/herdr-core/templates/`, or `%APPDATA%\herdr-core\templates\` on Windows.
   - **`just install-cli`:** `heelr`, `heelr-fake-agent`, and `heelr.checkout`, in the folder `hc` is in, in `~/.local/bin/` when you can't write to that one, or in the folder you named.
   - **`just install-completions`:** `~/.config/fish/completions/heelr.fish` and `~/.local/share/bash-completion/completions/heelr`, and the line you added to `~/.bashrc` or `~/.zshrc`.

Heelr can't delete a published artifact, so delete that on claude.ai.

## The heelr.dev site

On 2026-12-26, heelr.dev set no cookie. Cloudflare serves the site, so it sees each visitor's IP address and request. It also asks the browser to report a failed connection.

Cloudflare Web Analytics counts visits, and nothing else does: Zensical, which builds the site, has its own analytics setting, and it's off. Cloudflare adds its script, from `static.cloudflareinsights.com`, to the page it sends a browser, so the script isn't in this repository. It tells Cloudflare the page, the site that linked the visitor, their browser, operating system, and type of device, and how fast the page loaded. The maintainer can see those figures, and visits by country. Cloudflare says that it uses no cookies or local storage for them, and doesn't fingerprint visitors: [Cloudflare Web Analytics](https://www.cloudflare.com/web-analytics/). A content blocker that blocks the script stops it.

The page's header shows the repository's stars and forks, so the visitor's browser asks `api.github.com` for them, which gives GitHub their IP address. The browser keeps the answer for the session, and the page's light or dark theme until the visitor clears it.
