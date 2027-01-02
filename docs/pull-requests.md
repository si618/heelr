# Pull requests

What's built of reading a pull request from GitHub with `heelr pr`. [PLAN.md: Reviewing any pull request](../PLAN.md#reviewing-any-pull-request) has the design, and [Review](review.md) has the engine that both a run and a pull request use. Built on 2026-12-24. A pull request needs no Heelr space, and no clone of yours. Until 2026-12-26, its review was in an open space that worked in a clone.

`heelr pr review <number or link>` opens a public GitHub pull request as a review, and prints where the review is. It posts nothing and starts no agent. `heelr pr list` lists each pull request opened on the machine, the latest first. `heelr pr remove` [takes one off it](#removing-one). Each takes `--json`. With it, `heelr pr list` gives how many comments you wrote on each, from 2027-01-01.

## Opening one

1. **`heelr` reads what you type itself,** as [Which pull request](#which-pull-request) says. Letter case makes no difference to which pull request it is.
2. **`gh api` gives what git can't:** the title, the description, the author, the base, the head, whether it comes from a fork, and whether the repository is public. It's one GET request. `heelr` refuses a private repository before it writes anything.
3. **Reavr's own clone holds the commits.** The first pull request of a repository makes it, and each later one uses it. When the command runs in a clone of yours, or a live terminal is in one, Reavr's [starts from it](#starting-from-a-clone-of-yours). Otherwise the first fetch downloads the whole history, and prints nothing while it runs.
4. **Git fetches the change** into `refs/heelr/reavr/<key>/` in that clone.
5. **The review engine starts round 1,** from where the pull request left its base branch to its latest commit.

An open tab [says when there are new commits](#new-commits). Run `heelr pr review` again after a push, or a force-push, and it opens a new round with a base of its own. Comments and viewed marks carry over as they do in a run. When nothing changed, it says so. A pull request that's merged, or whose branch was deleted, opens too, because GitHub keeps `refs/pull/<number>/head`. When a merged one's base branch was deleted, `heelr` fetches the commit GitHub names as its base.

If you delete the checkout or the clone, the next `heelr pr review` makes it again, and the review goes on with your comments. When the new clone lacks a commit of an earlier round, as it can after a force-push, a new review starts instead.

Two commands at once for one repository take turns, and commands for different repositories don't wait for each other after GitHub has answered.

### Which pull request

Built on 2027-01-01. Until then, `heelr` took a link alone. `Link::read` in `crates/reavr/src/link.rs` is the one place that reads these forms, for the command and for the dialog, and ignores spaces around them.

| Typed                                                          | Opens                                                 |
| -------------------------------------------------------------- | ----------------------------------------------------- |
| `271` or `#271`                                                | That number, in the repository you're in              |
| `site#271`                                                     | `site`, of the same owner as the repository you're in |
| `contoso/site#271`                                             | That repository, wherever you are                     |
| `https://github.com/contoso/site/pull/271`, or a page under it | That repository, wherever you are                     |

- **The repository you're in comes from git remotes:** those of the folder the command runs in, or of the shown space's folder for the dialog. `upstream` wins over `origin`, because a fork's pull requests are on the repository it was forked from. When neither is on GitHub, the other remotes count if they all name one GitHub repository. From 2027-01-01, `heelr` also reads `ssh.github.com` on port 443 as GitHub. A remote whose host is an alias in your SSH settings isn't read as GitHub, so `heelr` passes over it. For such a remote, check the repository the dialog names, or type `contoso/site#271`.
- **With no repository, `271`, `#271`, and `site#271` are refused,** with what to type instead. That covers a folder outside a clone, no remote on GitHub, and other remotes that name several repositories.
- **A remote's address is never printed,** because it can hold a password. `heelr` takes the owner and the name from it, and prints only those.
- **`#271` starts a comment in some shells,** so quote it there, or type `271`. `-5` is refused as an option.

## Reading one

Run a `heelr review` command in the folder `heelr pr review` names, or give that folder with `--folder` where the command takes it. The command finds the review from the folder, so it needs no `--space`, and ignores one you give.

- **Work as they do in a run:** `diff`, `show`, `comment` with `--edit` and `--remove`, `open`, and `finish`. `decide` finds the review too, but a pull request has no thread to decide yet.
- **Refused:** `start`, because the folder holds the base branch and not the change. `ask`, `send`, and `approve`, because there's no worker to reach.

`crates/heelr/tests/it/pr.rs` runs each of these with no `hc` and no space.

## Removing one

Built on 2027-01-01. `heelr pr remove <number or link>` takes what `heelr pr review` takes, and asks GitHub nothing. Without `--yes`, it says what would go and deletes nothing. With `--yes`, nothing brings back what it deletes. Only you can run it: in the terminal of an agent that Heelr started, it's refused with or without `--yes`.

**It deletes, all inside Reavr's state folder:**

- `prs/<key>/`, with your comments, the viewed marks, the rounds, the descriptions, and the checkout of the base branch. When a review couldn't go on and a new one started, both go, and the count of comments covers both.
- The clone's listing of that checkout, and each ref under `refs/heelr/reavr/<key>/`.
- `repos/<key>/`, with the clone, once no other pull request you opened is in that repository.

**It leaves:**

- **Anything outside Reavr's state folder.** It joins each path from that folder and the name of a folder in it, and never takes one from `pr.json`. It deletes a link and not what the link leads to. When a link puts a pull request's folder or the clone outside, it refuses and deletes nothing.
- **The commits, in a clone that stays.** No ref reaches them, and git deletes them when it next prunes.

**While another command works in the repository, it waits,** because it takes the lock that `heelr pr review` holds. A review that waits for a removal starts the repository's clone again. When a removal fails part-way, `pr.json` is still there, because it goes last. So `heelr pr list` still lists the pull request, and the same command finishes the removal. The repository's `repo.json` goes after that. If only the repository's folder is left, the same command says so and takes it. On Windows, a file that another program holds open can cause that.

## In the app

Built on 2026-12-29. `Review a pull request` in the [Heelr menu](dock.md#the-tab-bars-heelr-button) opens a dialog with one box for a number or a link. It runs `heelr pr review` on the machine the app runs on, then shows the review as a tab named `🔍 <owner>/<repository>#<number>`.

- **You can close the dialog while it works.** The docked signal runs the command, because a dialog's own code ends as it closes. A notification then says the review is ready, and a click on it goes to the tab. One that fails says why in a notification too.
- **The line under the box names the repository a number opens in,** such as `271 or #271 opens it in contoso/site`. When there's none, it says that a number needs a space in a clone, and that a link works anywhere. Built on 2027-01-01.
  - **The repository is the shown space's,** read once as the dialog opens and again as you press `Enter`, and never as you type. An empty folder is your home folder.
  - **When the repository has changed by the time you press `Enter`,** a number opens nothing. The line names the new repository, and a message says to press `Enter` again to open it there. A link and `contoso/site#271` open as usual. `pullNamed` in `heelr-menu` compares the two.
  - **A space on another machine has none,** because the review runs on this one. The `PR Reavr` space is in your home folder, so it has none either unless that's a clone.
- **`heelr pr which` says which pull request the text names,** and asks GitHub nothing. It's hidden from `--help`, and prints JSON for the dialog alone. The dialog runs it on this machine with the text as an argument.
- **A pull request that's still being read isn't read twice,** however it's written: `pullNamed` in `heelr-menu` compares the address `heelr` gives for it, in lower case.
- **Text that `heelr` refuses stays in the dialog,** which shares nothing of it with the other mods. For a pull request, it shares the address `heelr` gives, and not what you typed.
- **Closing the dialog before `heelr` has read the text opens nothing,** because the signal hasn't been asked yet.
- **An error shows at the dialog's foot,** and the text stays. When `heelr` reports the error, the words are its own. The mods word any other, such as a `heelr` that can't run.
- **It stops after 10 minutes,** the longest the app lets a program run. It then says to run `heelr pr review` in a terminal, which has no limit, and to open the link again.
- **A pull request that's open already goes to its tab.** `heelr` runs first, so a push since then is there as a new round.

### Reavr's panel

Built on 2027-01-01. The `reavr` mod's panel lists the pull requests you've opened on the machine the app runs on, the latest first. It needs no drover and no space. [Docking the panel](dock.md#reavrs-panel) says where it goes, and [the tab bar's Reavr button](dock.md#the-tab-bars-reavr-button) hides and shows it.

- **A row has the title,** then the repository's short name and the number, the author, and how many comments you've written. Its tooltip has the title in full, and the repository with its owner.
- **A click shows the review.** It goes to the tab, or opens the tab again when you've closed it. The `heelr` mod's signal does that, and neither asks GitHub anything. So a closed review opens on the round it had.
- **`Remove` asks first, under the row.** It names what goes: your comments with their count, the viewed marks, Heelr's copy, and the clone when no other pull request uses it. One whose removal is still running doesn't count, because this removal follows it. `Delete` runs [`heelr pr remove --yes`](#removing-one) and closes the tab. When that's the last tab of the `PR Reavr` space, the space closes too, without the app's own question. `Cancel` keeps everything.
- **A removal that fails says why at the panel's foot,** until you click the message. The row stays.
- **With none opened,** one line says to choose `Review a pull request` in the Heelr menu.
- **It runs `heelr pr list --json` every 5 seconds** while the window shows, and as soon as a review opens. On 2027-01-01, a call took 5 ms on Linux with 52 pull requests opened. The list is read from Reavr's state folder, so it asks GitHub nothing.

### The `PR Reavr` space

The tabs are in a Herdr space named `PR Reavr`, which the first review makes. It was named `Reavr` until 2027-01-02. Heelr finds it by its id, so one that's already open keeps the old name and still works. It has no drover and no terminal: Heelr closes the one the app starts in it. So `heelr status --all` and `heelr inbox --all` don't list it. The panel says it holds pull requests to review, and its label opens no menu, so nothing offers to start a drover there.

- **It's found by its id, and never by its name.** The app's shared values keep the id and each review's tab as `heelr-reavr`, so a space of your own named `Reavr` is left alone.
- **When you've closed it, or its record can't be read,** the next review makes another. Your comments and viewed marks are kept, because neither is in the space. After a lost record, the old space stays until you close it.

### What the pane shows

The [review pane](review-surface.md) is the one a run has, with the same three layouts, viewed marks, rounds, and filter. `diff.pull` alone decides what differs, in `heelr-review`'s `logic.js`.

- **The header** has the title, then the repository and number, the author, the branches, and `from a fork` for one. `Open on GitHub` opens it in your browser, at the address `heelr` writes from the link's parts.
- **`Overview` has the description at its top,** then [GitHub's checks](#githubs-checks) on the latest round, [the commits of each round](review-surface.md#the-commits-of-a-round), and your comments. Built on 2026-12-30, the commits on 2027-01-01, and the checks on 2027-01-02.
  - **`Description`, left of `Add comment`, shows the description or hides it,** and so does `b`. It starts, and keeps your place, as [a run's brief](review-surface.md#the-review-surface-as-built) does. A click on the title previews it, and a second click goes back, as on a run's name.
  - **The description and the comments scroll as one page.** However long the description is, a click on a comment in the list goes to it, and so do `n` and `p`, which go on from the top of the screen when no comment is marked. `End` goes to the foot, and `Add comment` stays in the bar over the page.
  - **Each round shows its own.** The latest round has what GitHub said when you last opened the link, so an edit with no push shows once you open it again. An earlier round keeps the last one read before the next round opened.
  - **The pane reads a description as the diff arrives, and not in a render,** which has 50 ms. On 2026-12-30, 65,400 characters in lines of one took 48 ms in the app.
  - **With none, a line says why:** `No description` when the author wrote none, and otherwise that Heelr hasn't read it yet, or kept none for that round.
- **Your comments are private:** each says `Only you see it`. Their buttons are `Add comment`, `Save comment`, `Edit`, and `Remove`. They were named notes until 2026-12-30. `Fix it`, `Leave it`, and `Ask` need a worker, so neither they nor their keys are there, and Help leaves them out.
- **`Finish review`** lists your comments, and says nothing is posted and that they stay.

### New commits

Built on 2027-01-01. While a pull request's tab is open and the window is visible, Heelr asks GitHub every 2 minutes whether it was pushed to, and [how its checks stand](#githubs-checks). A line at the pane's foot then says what it found, such as `3 new commits`, with `Show them`.

- **Nothing moves until you press `Show them`:** not the round, your place, or a comment you're writing. The button runs `heelr pr review`, as opening the link again does, and shows the round that opens. The comment keeps its text, and still goes to the round you wrote it in.
  - **When a new review starts instead,** as it can once [the clone was deleted](#opening-one), the tab stays on the old one. The pane says so, and to open the link with `Review a pull request` in the Heelr menu.
- **The count comes from the same answer.** It's how many more commits GitHub counts than when you opened the link, so it needs no other request and no fetch. When the count didn't grow, commits were replaced, and the line says `New commits, after a force-push`.
  - **After a force-push that also adds commits, the number can be too low,** because GitHub's answer doesn't say that commits were replaced. Once the new round shows, `Overview` says that the branch was rewritten.
  - **The line says `New commits` alone** when the base branch changed too, when a push landed while you opened the link, and for a review opened before 2027-01-01.
- **The header says `merged` or `closed`,** after the number. Heelr then doesn't ask again until you press `Refresh` or open the link.
- **An edited title or description isn't a push.** It shows once you open the link again.
- **A check that fails says why once, in a small line,** and hides nothing. Heelr ends a request that takes over 25 seconds, and the line says GitHub didn't answer in time. The next waits 4 minutes, then 8, and up to an hour, and goes back to 2 once one works. While there are commits to show, the line leaves out a failure that the next check might not have.
- **Heelr stops asking when the repository turns private or is gone.** The line says why, after any commits there are to show, and the review stays on your machine. `Refresh` still asks.
- **A renamed repository doesn't stop it,** whether it was renamed before you opened the link or after. GitHub sends a request for the old name on to the repository, and the review keeps the old name.
  - **A link with the new name starts a new review,** because a review goes by its link.
  - **Another repository that takes the old name ends that.** Heelr then reads that one's pull request with the same number, or says there's none.

`heelr pr pushed` makes the check, and `pushes` in `heelr review diff --json` has what it found. It's hidden from `--help`, and refuses an agent's terminal. However many windows or copies of the mod run it, one of them asks GitHub: it takes its turn in `pushes.json` under a lock before it asks, and reads the clock once it has the lock. Opening a link counts as a check. The pane runs it apart from its refresh, so a slow answer holds up neither that nor a render.

### GitHub's checks

Built on 2027-01-02. The header says how the checks of the commit you're reading stand, such as `2 checks failed`, `3 checks running`, or `Checks passed`. A failure comes before a check that runs. A click on it goes to the list on `Overview`.

- **`Overview` lists them between the description and the commits:** each one's state, name, and workflow with the event that started it. Failures come first, then the ones that run, the ones Heelr can't place, the ones that passed, and the ones that were skipped.
  - **A long list stays folded.** Up to 8 checks that failed, run, or can't be placed show. One line counts the rest, such as `Show 27 checks: 26 passed, 1 skipped`, and a click on it lists them all.
  - **A failed check names the step that failed** after its name, such as `test · Run half of the tests`. With several, it names the first to run and counts the others, such as `and 2 more`. In a row that's too narrow, the count is cut first, then the step, and the check's name last. The row's tooltip has all of it. Heelr reads a check's first 50 steps.
  - **A click on a check opens it under its row, and another closes it.** Several can be open. It shows the check's own message, its address in full, and `Open in browser`, by the same rules as [a link in the description](#strangers-text-in-the-pane). An address that Heelr doesn't open says why, and has no button. A check with no address and no message has no `▸`, and doesn't open. The rows take no key. Built on 2027-01-02, and until then a click showed the address in the bar under the header.
  - **The message is the check's title,** or else the first of its first 3 annotations that's an error and says more than an exit code. A commit status has its description. A warning is never the message, because it might not be why the check failed. Heelr keeps 500 characters of a message and 100 of a step's name, each as one plain line.
  - **A long message or address scrolls after 12 rows,** so the height of an open check is known before it's drawn.
  - **What's open stays open** when the checks are read again. Heelr goes by the check's name and workflow, so one that ran again shows its new run. One that now passes stays in the list until you close it. One that's gone takes its row with it, and is open if it comes back.
- **They're the checks of the latest round's commit.** A push that waits behind `Show them` brings its own checks with its round. An earlier round shows none, and the header says nothing of them there.
- **They're read with the check for a push,** as a second request, and when you open the link. A review opened before 2027-01-02 gets them at its next check. When the list changes over what you're reading, your place stays: the first open check that starts in the top half of the screen, or that starts above it and ends past its middle. Without one, the top row keeps its place.
- **`Refresh` in the header asks at once,** for commits and checks. It works after a merge or a close, and after failures made the next check wait longer or stop. The 2 minutes start again, and a failure waits 4 minutes as a first one does.
  - **It shows a spinner for at least 0.6 seconds,** then `Checked at` with the time the checks were read.
  - **Within 10 seconds of an answer about the checks it asks nothing,** even when that answer can't be read, and shows what it has. After a request with no answer, it asks again at once. Two presses at once, or two windows, make one check: the second waits for the first and shows what that came to, even a failure. It has no key.
  - **When a request fails, the header says `Couldn't check`** in the warning colour, in place of the time. That's so for `Refresh` and for the check every 2 minutes, for the pull request and for its checks, and for an answer that can't be read. Its tooltip gives the reason, then the last time the checks were read since you opened the link, such as `GitHub didn't answer in time. Last checked at 14:43:29`. The time comes back once a request works. The line at the foot gives the reason too: [New commits](#new-commits) has when it leaves one out. Decided by the engineer on 2027-01-02.
  - **While it asks, a failure at the foot gives way to `Checking`** in the same row, so the page doesn't move. The result then takes its place, or the row goes. New commits and `Show them` stay, without a failure beside them, and `Refresh` adds no row where there was none. The check every 2 minutes changes nothing there until it ends. Decided by the engineer on 2027-01-02.
  - **It's dimmed while it asks, and while `Show them` fetches,** because a press then does nothing.
- **What counts as failed** is a check that failed, was cancelled, timed out, couldn't start, needs action, or went stale, and a commit status of `ERROR` or `FAILURE`. None of them can pass without another run. Skipped and neutral ones aren't failures. A state that Heelr doesn't know shows by GitHub's name for it, and never counts as passed.
- **Only the latest run of a check counts,** by its name, workflow, and event, as `gh pr checks` has it. The latest is the one with the highest `databaseId`, so a run that was cancelled before it started replaces an older one that passed. `gh` goes by the start, and takes a run without one for the oldest. GitHub's schema of 2027-01-02 has the field, and doesn't say that it grows. Without it, a run that's still to start is the latest, then the last to start, or to end without a start.
- **Heelr reads the first 100.** With more, `Overview` says so, and the header says `in the first 100`.
- **When the checks can't be read,** the push is still reported. The line at the foot says why, `Overview` says Heelr couldn't read them, and no old ones show. Opening the link still works. When the pull request itself can't be read, the last checks stay, and the time they were read is in the tooltip of `Couldn't check`.

`heelr pr pushed --now` is what `Refresh` runs. `checks.rs` in `crates/reavr` reads GitHub's answer.

### Strangers' text in the pane

- **The title, the author, and the branches are drawn as plain text,** so a link or HTML in one is only its characters.
- **The description is drawn as Markdown,** by the app's `TextView.markdown` with `raw_html(false)`, so HTML and its comments show as typed. Built on 2026-12-30. Nothing in it loads or opens by itself:
  - **An image is a link to it,** with a `!` before its alternative text. One inside a link, such as a badge, is that link with the image's alternative text, whether the image is written with an address or by reference. `markdownShown` in `logic.js` puts an unseen character, U+2060, after the `!` of each `![` that could start an image: one with `(` or `[` after its label, or whose label the text defines.
  - **Code copies as its author wrote it, with two exceptions,** because `markdownShown` doesn't parse Markdown and so can't tell code from text. `vec![1, 2]` and `&x;` copy clean. Code that itself holds an image or a character reference, such as `![a](b)` or `&#8238;`, gets U+2060 and what you copy has it. A badge or a zero-width space written in code changes as it does outside. Some code only looks like a reference or an image, and gets U+2060 too. For a reference, that's `&` before a name of two or more letters and a `;`. For an image, it's an `![` that meets both of these conditions:
    - Its label holds a full stop, a colon, a backtick, a backslash, `<`, `@`, `$`, or a bracket.
    - `](` or `][` comes later in the paragraph.
  - **A click on a link opens nothing.** A bar under the header names the host, on a line that doesn't scroll, over the whole address, with `Open in browser` and `Cancel`, and Esc closes it. Only an `http` or `https` address has `Open in browser`. One with a user name before its host, such as `https://contoso@example.com`, has none, because the name can pass for the host. One whose host and port take over 259 characters has none either, so the bar stays short: a real host has at most 253, and a port 6 with its colon. A link that can't be opened has `Dismiss` in place of both buttons. A character outside ASCII is percent-encoded, so one that looks like another letter can't pass for it.
  - **A character reference shows as typed,** such as `&#8204;`, because it could hide text. The ones for `&`, `<`, `>`, `"`, `'`, and a fixed space are drawn. A zero-width space, `&#8203;` or `&#x200b;`, is left out: Renovate writes one in each name, and leaving it out hides nothing.
- **A character that hides or reverses text shows as `�`,** in the description, a line, a file's name, and the code a comment is on. `unhidden` in `logic.js` goes by the CLI's list. `Suggest a change` takes the line as the file has it, so the comment keeps the real character, and only the box you type in has no `�` for it. A command still gets the file's real name, joined to its option, so a name that starts with a dash isn't read as one.
- **A Markdown file shows as its source alone.** The app's document view opens a link in the browser unless a mod handles the click. [Findings](findings.md#what-a-markdown-view-loads-and-opens) has what it does with an image.

## Where it's kept

Reavr's state folder is `reavr/` beside Heelr's, or the one `REAVR_STATE` names. Every role's [limits](drover.md#the-limits) deny its agent writes to the whole folder.

- **`repos/<key>/`:** one for each repository. `clone/` is the clone, `repo.json` names the repository, and `lock` is held by the one `heelr pr review` or `heelr pr remove` that works in the clone.
- **`repos.lock`:** held while either command finds or makes a repository's folder.
- **`prs/<key>/pr.json`:** what GitHub said when the pull request was last opened, with the folder.
- **`prs/<key>/pushes.json`:** what GitHub said of its latest commit when it was last opened and last checked, when that was, when to check again, how many checks in a row failed, and why the last one did. From 2027-01-02 it also has when GitHub last answered about the checks, when they were last read, and the checks with the commit they're of, or why they couldn't be read. `unanswered` is true while a check has no answer. A check that was stopped leaves it true and adds no reason, so Heelr works out `GitHub didn't answer in time` as it reads the file. `pushes.lock` is held while a check or opening the link changes it. The diff reads it without the lock, because each write replaces the whole file.
- **`prs/<key>/descriptions/<n>.md`:** the description of round `n`, as its author wrote it with each line end as `\n`. One over 65,536 characters, which is the most GitHub takes, is cut there and ends with `…`. A review opened before 2026-12-30 has none until you open its link again. `heelr review diff --json` gives the shown round's as `description`, and no other command prints it.
- **`prs/<key>/reviews/`:** the rounds, the comments, and the viewed marks, in the files a space's `reviews/` has.
- **`prs/<key>/<key>/`:** a worktree of the base branch, which gives the review its name. No file of the pull request is written outside git's own store.

A key is `repo-` or `pr-` and ten random characters, so no path names the work. The review's JSON and its refs have `reavr` where a run's have the space's id.

**The clone is a full one,** because a partial clone can't show a diff offline. Measured with git 2.98.0 on 2026-12-26, with `--filter=blob:none` for the partial one:

| Repository          | Full clone    | Partial clone | Diff with no network              |
| ------------------- | ------------- | ------------- | --------------------------------- |
| `si618/heelr`       | 2.5 s, 8 MB   | 0.8 s, 1 MB   | Full prints it, and partial fails |
| A 107 MB repository | 6.5 s, 107 MB | 3.5 s, 45 MB  | Full prints it, and partial fails |

A partial clone also fetches from whichever git command reads a missing file, without the settings that keep the fetch below from signing in as you.

### Starting from a clone of yours

Built on 2026-12-26. The first pull request of a repository reads a clone of yours once, when it finds one, so only what it lacks is downloaded. `git/lent.rs` never writes to your clone, and Reavr's stands alone afterwards: you can move or delete yours.

- **Which clone:** the one the command runs in, or else one that a live terminal on this machine is in, whatever its space. It needs a remote on the pull request's repository, and the base branch from that remote or the commit GitHub names as the base. A remote that also fetches from or pushes to another address counts for the second alone, because its branch might hold a commit GitHub was never sent.
- **What it costs:** git links the files on one disk, and copies them to another. For the 107 MB repository above, linking took 0.01 s and 0.1 MB, against 6.5 s for the download.
- **What it takes:** the objects alone, and one ref, `refs/heelr/reavr/lent`, at a commit GitHub has. None of your branches, tags, hooks, or settings come with them. The objects of a commit you never pushed do, with no ref that reaches them, and the fetch doesn't tell GitHub of them.
- **What it passes over:** a shallow or partial clone, and one that borrows objects from another repository through `objects/info/alternates`.
- **When there's none, or it fails:** Reavr downloads. That covers no space open, a folder that was removed, an `hc` that doesn't answer, and a local clone that fails part-way. It's built in `clone.partial/` and then moved, so a failure leaves no half-made clone. A download that fails leaves an empty one, and the next `heelr pr review` looks for yours again.

## What a stranger's pull request can't do

- **Sign in as you:** the fetch turns off git's credential helpers, its prompts, and any `http.extraHeader`, and allows no protocol but HTTPS. Git can still read `~/.netrc`, and uses it only when the server asks for a sign-in, which GitHub doesn't for a public repository.
- **Run anything:** the clone takes no template of yours, and the fetch and the checkout run with hooks off. They take no submodules, and Git LFS downloads nothing.
- **Draw in your terminal:** control characters and those that hide or reverse text are removed from the title, the author, and the branch, and replaced with `�` in the diff and the comments `heelr review` prints. `--json` keeps them, so the pane [replaces them itself](#strangers-text-in-the-pane). A base branch with one in its name is refused. In a diff, most emoji keep the two characters that draw them: U+FE0F after a symbol, and the joiner between two. `is_emoji` in `text.rs` lists the blocks of Unicode it goes by. An emoji whose symbol is outside them still shows a `�`, such as the information sign, the trade mark sign, or a digit drawn as a key. So does a flag spelt with tag characters, such as England's.

## Not built yet

- **`heelr pr review` in a terminal opens no tab.** A click on its row in [Reavr's panel](#reavrs-panel) does.
- **Reavr's panel has no settings, debug, or clean-up at its foot.**
- **`heelr pr remove` in a terminal leaves the review's tab open.** The tab then says the review is gone.
- **Nothing reaches GitHub,** and its comments aren't read. Neither is a check's log.
- **`heelr clean` removes nothing in Reavr's state folder.** `heelr pr remove` removes one pull request at a time.
- **No reviewer reads one,** and there's no worktree to test one in.
