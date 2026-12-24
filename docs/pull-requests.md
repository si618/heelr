# Pull requests

What's built of reading a pull request from GitHub with `heelr pr`. [PLAN.md: Reviewing any pull request](../PLAN.md#reviewing-any-pull-request) has the design, and [Review](review.md) has the engine that both a run and a pull request use. Built on 2026-12-24.

`heelr pr review <url>` opens a public GitHub pull request as a review, and prints where the review is. It posts nothing and starts no agent. `heelr pr list` lists each pull request opened on the machine, the latest first. Both take `--json`.

## Opening one

1. **`heelr` reads the link itself.** It takes `https://github.com/<owner>/<repository>/pull/<number>`, with or without a page of the pull request after it, and refuses any other. Letter case makes no difference to which pull request it is.
2. **`gh api` gives what git can't:** the title, the author, the base, the head, whether it comes from a fork, and whether the repository is public. It's one GET request. `heelr` refuses a private repository before it writes anything.
3. **An open space gives the clone.** One of the space's terminals has to be in a clone with a remote on that repository. With several, `heelr` takes the one that holds the pull request's review, then the terminal's own, and then the newest. `--space` names one instead, which then has a review of its own, and is refused when it works in no clone. With no clone, `heelr` says so and names `git clone`. A clone on the disk that no open space works in isn't found.
4. **Git fetches the change** into `refs/heelr/<space>/<key>/`, and the clone's branches, tags, and working files stay as they are.
5. **The review engine starts round 1,** from where the pull request left its base branch to its latest commit.

Run it again after a push, or a force-push, and it opens a new round with a base of its own. Notes and viewed marks carry over as they do in a run. When nothing changed, it says so. If you delete the checkout, the review goes on with your notes. If its clone is gone too, it goes on in a new clone that holds the commits of every round, as one does when the pull request's branch is in the repository itself and wasn't force-pushed. In any other clone, a new review starts, and so it does while the old checkout is still there without its clone. `heelr review start` refuses the folder in every space, because it holds the base branch and not the change. A pull request that's merged, or whose branch was deleted, opens too, because GitHub keeps `refs/pull/<number>/head`. When a merged one's base branch was deleted, `heelr` fetches the commit GitHub names as its base. `heelr` refuses a shallow clone and names `git fetch --unshallow`, because a history that's cut short can hide where the pull request left its base branch.

## Where it's kept

Reavr's state folder is `reavr/` beside Heelr's, or the one `REAVR_STATE` names:

- **`prs/<key>/pr.json`:** what GitHub said when it was last opened, with the space and the folder. The key is `pr-` and ten random characters.
- **`prs/<key>/<key>/`:** a worktree of the base branch, which gives the review its name. No file of the pull request is written outside git's own store.
- **`prs.lock`:** the lock one `heelr pr review` holds while it opens a pull request.

The rounds, the notes, and the viewed marks are in the space's folder with the reviews of its runs.

## What a stranger's pull request can't do

- **Sign in as you:** the fetch turns off git's credential helpers, its prompts, and any `http.extraHeader`, and allows no protocol but HTTPS. Git can still read `~/.netrc`, and uses it only when the server asks for a sign-in, which GitHub doesn't for a public repository.
- **Run anything:** the fetch and the checkout run with hooks off, and take no submodules.
- **Draw in your terminal:** control characters and those that hide or reverse text are removed from the title, the author, and the branch, and replaced with `�` in a diff's text. A base branch with one in its name is refused. In a diff, most emoji keep the two characters that draw them: U+FE0F after a symbol, and the joiner between two. `is_emoji` in `text.rs` lists the blocks of Unicode it goes by. An emoji whose symbol is outside them still shows a `�`, such as the information sign, the trade mark sign, or a digit drawn as a key. So does a flag spelt with tag characters, such as England's.

## Not built yet

- **The review pane doesn't know a pull request yet.** It still says `Fix it` and `Ask`, so `heelr pr review` opens no tab, and no mod lists a pull request. Until then, `heelr review diff` prints the diff in the folder `heelr pr review` names.
- **Nothing reaches GitHub,** and its checks and comments aren't read.
- **`heelr clean` doesn't remove a pull request's folder** in Reavr's state folder.
- **No reviewer reads one,** and there's no worktree to test one in.
