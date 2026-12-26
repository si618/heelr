# Pull requests

What's built of reading a pull request from GitHub with `heelr pr`. [PLAN.md: Reviewing any pull request](../PLAN.md#reviewing-any-pull-request) has the design, and [Review](review.md) has the engine that both a run and a pull request use. Built on 2026-12-24. Since 2026-12-26 a pull request needs no Heelr space, and no clone of yours: until then its review was in an open space that worked in a clone.

`heelr pr review <url>` opens a public GitHub pull request as a review, and prints where the review is. It posts nothing and starts no agent. `heelr pr list` lists each pull request opened on the machine, the latest first. Both take `--json`.

## Opening one

1. **`heelr` reads the link itself.** It takes `https://github.com/<owner>/<repository>/pull/<number>`, with or without a page of the pull request after it, and refuses any other. Letter case makes no difference to which pull request it is.
2. **`gh api` gives what git can't:** the title, the author, the base, the head, whether it comes from a fork, and whether the repository is public. It's one GET request. `heelr` refuses a private repository before it writes anything.
3. **Reavr's own clone holds the commits.** The first pull request of a repository makes it, and each later one uses it. When the command runs in a clone of yours, or a live terminal is in one, Reavr's [starts from it](#starting-from-a-clone-of-yours). Otherwise the first fetch downloads the whole history, and prints nothing while it runs.
4. **Git fetches the change** into `refs/heelr/reavr/<key>/` in that clone.
5. **The review engine starts round 1,** from where the pull request left its base branch to its latest commit.

Run it again after a push, or a force-push, and it opens a new round with a base of its own. Notes and viewed marks carry over as they do in a run. When nothing changed, it says so. A pull request that's merged, or whose branch was deleted, opens too, because GitHub keeps `refs/pull/<number>/head`. When a merged one's base branch was deleted, `heelr` fetches the commit GitHub names as its base.

If you delete the checkout or the clone, the next `heelr pr review` makes it again, and the review goes on with your notes. When the new clone lacks a commit of an earlier round, as it can after a force-push, a new review starts instead.

Two commands at once for one repository take turns, and commands for different repositories don't wait for each other after GitHub has answered.

## Reading one

Run a `heelr review` command in the folder `heelr pr review` names, or give that folder with `--folder` where the command takes it. The command finds the review from the folder, so it needs no `--space`, and ignores one you give.

- **Work as they do in a run:** `diff`, `show`, `comment` with `--edit` and `--remove`, `open`, and `finish`. `decide` finds the review too, but a pull request has no thread to decide yet.
- **Refused:** `start`, because the folder holds the base branch and not the change. `ask`, `send`, and `approve`, because there's no worker to reach.

`crates/heelr/tests/it/pr.rs` runs each of these with no `hc` and no space.

## Where it's kept

Reavr's state folder is `reavr/` beside Heelr's, or the one `REAVR_STATE` names. Every role's [limits](drover.md#the-limits) deny its agent writes to the whole folder.

- **`repos/<key>/`:** one for each repository. `clone/` is the clone, `repo.json` names the repository, and `lock` is held by the one `heelr pr review` that works in the clone.
- **`repos.lock`:** held while `heelr pr review` finds or makes a repository's folder.
- **`prs/<key>/pr.json`:** what GitHub said when the pull request was last opened, with the folder.
- **`prs/<key>/reviews/`:** the rounds, the notes, and the viewed marks, in the files a space's `reviews/` has.
- **`prs/<key>/<key>/`:** a worktree of the base branch, which gives the review its name. No file of the pull request is written outside git's own store.

A key is `repo-` or `pr-` and ten random characters, so no path names the work. The review's JSON and its refs have `reavr` where a run's have the space's id.

**The clone is a full one,** because a partial clone can't show a diff offline. Measured with git 2.98.0 on 2026-12-26, with `--filter=blob:none` for the partial one:

| Repository              | Full clone    | Partial clone | Diff with no network              |
| ----------------------- | ------------- | ------------- | --------------------------------- |
| `si618/heelr`           | 2.5 s, 8 MB   | 0.8 s, 1 MB   | Full prints it, and partial fails |
| `rust-lang/rust-clippy` | 6.5 s, 107 MB | 3.5 s, 45 MB  | Full prints it, and partial fails |

A partial clone also fetches from whichever git command reads a missing file, without the settings that keep the fetch below from signing in as you.

### Starting from a clone of yours

Since 2026-12-26, the first pull request of a repository reads a clone of yours once, when it finds one, so only what it lacks is downloaded. `git/lent.rs` never writes to your clone, and Reavr's stands alone afterwards: you can move or delete yours.

- **Which clone:** the one the command runs in, or else one that a live terminal on this machine is in, whatever its space. It needs a remote on the pull request's repository, and the base branch from that remote or the commit GitHub names as the base. A remote that also fetches from or pushes to another address counts for the second alone, because its branch might hold a commit GitHub was never sent.
- **What it costs:** git links the files on one disk, and copies them to another. For `rust-clippy`, linking took 0.01 s and 0.1 MB, against 6.5 s and 107 MB for the download.
- **What it takes:** the objects alone, and one ref, `refs/heelr/reavr/lent`, at a commit GitHub has. None of your branches, tags, hooks, or settings come with them. The objects of a commit you never pushed do, with no ref that reaches them, and the fetch doesn't tell GitHub of them.
- **What it passes over:** a shallow or partial clone, and one that borrows objects from another repository through `objects/info/alternates`.
- **When there's none, or it fails:** Reavr downloads. That covers no space open, a folder that was removed, an `hc` that doesn't answer, and a local clone that fails part-way. It's built in `clone.partial/` and then moved, so a failure leaves no half-made clone. A download that fails leaves an empty one, and the next `heelr pr review` looks for yours again.

## What a stranger's pull request can't do

- **Sign in as you:** the fetch turns off git's credential helpers, its prompts, and any `http.extraHeader`, and allows no protocol but HTTPS. Git can still read `~/.netrc`, and uses it only when the server asks for a sign-in, which GitHub doesn't for a public repository.
- **Run anything:** the clone takes no template of yours, and the fetch and the checkout run with hooks off. They take no submodules, and Git LFS downloads nothing.
- **Draw in your terminal:** control characters and those that hide or reverse text are removed from the title, the author, and the branch, and replaced with `�` in a diff's text. A base branch with one in its name is refused. In a diff, most emoji keep the two characters that draw them: U+FE0F after a symbol, and the joiner between two. `is_emoji` in `text.rs` lists the blocks of Unicode it goes by. An emoji whose symbol is outside them still shows a `�`, such as the information sign, the trade mark sign, or a digit drawn as a key. So does a flag spelt with tag characters, such as England's.

## Not built yet

- **The review pane doesn't know a pull request yet.** It still says `Fix it` and `Ask`, so `heelr pr review` opens no tab, and no mod lists a pull request. Until then, `heelr review diff` prints the diff in the folder `heelr pr review` names.
- **Nothing reaches GitHub,** and its checks and comments aren't read.
- **`heelr clean` removes nothing in Reavr's state folder,** neither a pull request's folder nor a clone.
- **No reviewer reads one,** and there's no worktree to test one in.
