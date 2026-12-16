# The leak check

The leak check keeps work data out of this public repository: a name, a URL, or text from an employer's provider that the engineer reviews with Reavr. [PLAN.md: Work data](../PLAN.md#work-data) designs it, and this is step 1 of [Phase 3's steps](../PLAN.md#phase-3s-steps). Built on 2026-12-13.

```sh
just leaks                       # every tracked file, and the messages and identities of the branch's commits since main
just leaks --staged              # the lines the next commit adds, and who it's by
just leaks --range <old>..<new>  # each commit's added lines, the files they change at <new>, their messages and identities, and a tag's message and tagger
just leaks --range <old>..<new> --remote <name>  # the same, for a push to that remote
just leaks-text <file> [label]   # one text, from a file or from stdin as -
just leaks-event <file>          # a pull request's title and description, from GitHub's event file
just install-hooks               # have git run the hooks in .githooks/
```

## What it matches

`scripts/leaks.mjs` does the matching, with no dependencies. Its tests are in `scripts/leaks.test.mjs`, and `just test` runs them with `node --test`.

- **Patterns, which need no list of real names.** Each is checked against `leaks.allow.txt`:
  - `dev.azure.com/<name>`, `ssh.dev.azure.com:v3/<name>`, `ssh://ssh.dev.azure.com/v3/<name>`, `<name>.visualstudio.com` with any service's label after the name, such as `<name>.pkgs.visualstudio.com`, and `vs-ssh.visualstudio.com:v3/<name>`, where the organisation isn't in the allow list. A port can follow the `dev.azure.com` hosts. `app`, `www`, and `marketplace` are Microsoft's own hosts, and pass.
  - `/_git/`, `/pullrequest/<number>`, or `/_workitems/edit/<number>` on a host that isn't in the allow list. On `dev.azure.com` and `*.visualstudio.com`, the organisation decides instead. A host after `//` can be a bare name, such as a server on premises, and anywhere else it needs a dot.
  - An email address whose domain isn't in the allow list, and that the allow list doesn't name whole. The user of an SSH remote, as in `git@<host>:<path>` or `ssh://git@<host>/<path>`, isn't an address.
  - A branch of the form `users/<name>/`, where the name isn't in the allow list.
- **`leaks.allow.txt`** holds one name, host, domain, or person a line, sorted case-insensitively, with `#` for a comment. A host is allowed when it, or a domain it's under, is listed. A line such as `Ada Example <ada@example.com>` allows that address. It holds the invented names the plan gives, `contoso`, `fabrikam`, `example.com`, and `Ada Example <ada@example.com>`, and nothing else: on 2026-12-13, the only match in the repository was that address, in the plan.
- **Identities against `leaks.identities.txt`:** each commit's author and committer, as `%an <%ae>` and `%cn <%ce>`, and a pushed annotated tag's tagger. `--staged` reads the next commit's from `git var GIT_AUTHOR_IDENT` and `GIT_COMMITTER_IDENT`. An identity passes only when the list holds it whole, as `Name <address>`, holds its address alone, which may go with any name, or holds a domain its address is under. A finding names whose identity it is, such as `the author of commit <sha>: isn't in leaks.identities.txt`, and never the identity.
- **`leaks.identities.txt`** holds the engineer's own identity, GitHub's `noreply` committer, and `users.noreply.github.com`, which Renovate and GitHub's private addresses use. It's kept apart from `leaks.allow.txt`, so its addresses pass nowhere in a file. The patterns would fail its own lines, so only the deny lists check it. A test fails when an author or committer in `git log` isn't on it. A commit by anyone else fails the check until the engineer adds them.
- **A pushed annotated tag's message** is checked as a text, as `the message of tag <sha>`.
- **The deny lists, which only the engineer's machine has:**
  - `deny/words.txt` in Reavr's state folder, and the file `HEELR_DENY_LIST` names: one word or phrase a line, matched in any case. An end that's a letter or a digit has to stand alone, so `fabrikam` matches `Fabrikam's` and not `fabrikamx`.
  - `deny/lines.txt` in Reavr's state folder: one SHA-256 a line, in hex, of a line that's 40 or more characters once trimmed and put in lower case. A checked line matches when its own hash, made the same way, is on the list.
  - `deny/allow.txt` in Reavr's state folder: words and hashes the check leaves out of the other two.
  - Reavr's state folder is `REAVR_STATE` when that's set, and otherwise `reavr/` in `XDG_STATE_HOME` or `~/.local/state` on Linux, `~/Library/Application Support/reavr/` on macOS, and `%LOCALAPPDATA%\reavr\` on Windows.
- **Paths too:** each path the check reads is checked as a line of its own. A path that matches is work data itself, so every finding in that file names it by its place in a listing instead, such as ``the path on line 3 of `git ls-files` ``.
- **A symbolic link** is checked by its target, as git stores it, and a submodule by its path alone.
- **Binary files** are checked by their path alone. A file is binary when its first 8000 bytes hold a NUL, as git decides. Git attributes don't change that: a file marked `-diff`, or given a `textconv`, still has its added lines checked.

## What it prints

- **The lists it read,** each with its entry count and its path. With none, it says `read no deny list, so only the patterns ran`, so a machine without a list never passes without saying so.
- **A match** as `<file>:<line>: matches <what>`, where `<what>` names the pattern or the list and its line, such as `deny/words.txt:3` or `HEELR_DENY_LIST:1`. It never prints the word or the text that matched, so a CI log doesn't repeat it. Then it says that a match that isn't work data is the engineer's to dismiss, and that an agent ends its turn there.
- **An identity that isn't listed** as `<whose>: isn't in leaks.identities.txt`, such as `the committer of commit <sha>`.
- **Exit codes:** 0 when nothing matched, 1 on a match, and 2 on a usage error, a `HEELR_DENY_LIST` it can't read, or a branch with no `main` or `origin/main` to find its commits from.

## Where it runs

| Where                                                | What it runs                                                               |
| ---------------------------------------------------- | -------------------------------------------------------------------------- |
| `.githooks/pre-commit`                               | `just leaks --staged`                                                      |
| `.githooks/commit-msg`                               | `just leaks-text - "the commit message"`, without git's scissors           |
| `.githooks/pre-push`                                 | `just leaks --range <remote>..<local> --remote <name>` for each ref pushed |
| `just check`, so `just verify`                       | `just leaks`                                                               |
| The `check` job in `.github/workflows/checks.yml`    | `just leaks`                                                               |
| The `pr-text` job in `.github/workflows/pr-text.yml` | `just leaks-event "$GITHUB_EVENT_PATH"`, on the title and description      |

- **`just install-hooks`** sets `core.hooksPath` to `.githooks` for the clone, and `just install` runs it. Each hook fails when `just` isn't on `PATH`, so a missing tool never passes a commit.
- **`commit-msg` checks the message as git will commit it.** It drops the text from a scissors line on only when git's own explanation, `# Do not modify or remove the line above.`, follows the line. Git writes that for `git commit -v` and `--cleanup=scissors`, and cuts the message there, so a commit that removes a matched line passes. A scissors line of the message's own, as with `-F` and `--cleanup=verbatim`, is checked with the rest. It drops the comment lines only when the message holds the line of git's editor template that says they'll be ignored. That template states the cleanup mode the commit uses, whether a `--cleanup` flag or `commit.cleanup` set it, so a status line such as `# deleted: <path>` doesn't fail the commit that removes the path. Every other message has its `#` lines checked: one from `-m` or `-F`, and one from an editor with `--cleanup=whitespace` or `verbatim`. With `commit.cleanup=strip`, that includes a `-m` or `-F` message's `#` lines, which git drops. One case can't be told apart: `-F` of a file that holds an old strip-mode template, such as `.git/COMMIT_EDITMSG`. Git keeps its comment lines, and a verbose diff below its scissors line, so the hook names each of those lines that matches by its line in the message, lets the commit through, and `pre-push` refuses the push. A template or scissors explanation in a language other than English isn't recognised. Its comment lines are then checked, and so is a verbose diff below the scissors line, so a commit that removes a matched line fails.
- **`pre-push` reads each commit's own added lines,** with a merge read against its first parent, and each changed file whole at the tip. A name that a later commit in the push removes still fails, because the earlier commit carries it to the remote. A finding in a commit's lines names the file as `<path> in commit <sha>`.
- **A branch that's new to the remote** reaches `pre-push` with an old commit of zeros. The check then reads the commits that the remote it goes to doesn't have, by that remote's branches here. Another remote's history doesn't count, since a commit on a private remote can go to a public one. A remote with no name has no branches here, so for a push to a URL, or a `--range` without `--remote`, the check leaves out what `main`'s upstream holds, or `origin/main` when `main` has none. With neither, every commit is checked, and history that's already public can fail the push. A named remote with no branches here yet checks every commit too. A remote commit that isn't in the clone, as when you force-push without fetching first, is read the same way. A deleted branch has a new commit of zeros, and nothing is checked.
- **CI** runs `check` on each pull request's push. Its checkout fetches the whole history, so `origin/main` is there for the branch's messages. `pr-text` runs on the same events and on `edited`, so a changed title or description is checked again without cancelling or repeating the other checks. Its step runs `just leaks-event`, which reads the title and description from the event file GitHub writes, at `GITHUB_EVENT_PATH`, so neither is in the step's environment, which GitHub prints in its public log: [#126](https://github.com/si618/heelr/issues/126). An event it can't read, or one with no pull request title, exits with 2, so the check fails and doesn't pass on nothing. CI reads no deny list: [PLAN.md: CI's copy of the deny list](../PLAN.md#cis-copy-of-the-deny-list) is open.

## Agents

- **`"public": true` in `heelr.json`** marks this repository public. Nothing reads it until Reavr's step 2 refuses to fetch another repository's pull request here.
- **The worker and reviewer templates** pass Claude Code `--settings` with `permissions.deny` rules: `Edit(...)` on Reavr's state and config folders, as each platform places them. An `Edit` rule covers every built-in tool that edits a file. It also covers a shell redirect, and the file commands Claude Code recognises, such as `sed` and `tee`, in a Bash command it can analyse. It doesn't cover a program that opens the file itself, such as a script, `cp`, or `reavr`. The templates don't turn on Claude Code's sandbox, which would limit what every shell command writes: a worker's own `heelr`, `git`, and `cargo` commands write outside its worktree. A folder that `REAVR_STATE`, `XDG_STATE_HOME`, or `XDG_CONFIG_HOME` moves isn't covered. Read from [Claude Code: Configure permissions](https://code.claude.com/docs/en/permissions) and [Claude Code: Sandboxing](https://code.claude.com/docs/en/sandboxing) on 2026-12-13.

## Not built yet

Step 2 of Phase 3 adds these, and the code marks where:

- The check of `deny/dismissed.jsonl`, which fails on an entry in `deny/allow.txt` whose latest record isn't an `add`.
- `reavr seen` in the hooks, and the check of Reavr's settings and their log.
