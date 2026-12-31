# Area `base`: state machines in the foundations (c223404)

Paths are under `crates/heelr/src/` unless they say otherwise. Each `base-<n>.patch` applies alone. `base-<n>.out` holds the command and its failing output. 7, 8, and 9 are scripts that run the real `heelr`, with no hc core and no network.

## Machines

| Machine | Where its state lives | States and who moves it | Illegal, unhandled, or ambiguous | Verdict | Make it explicit? |
| --- | --- | --- | --- | --- | --- |
| A pull request's checkout | The folder `prs/<key>/<key>/`, git's `worktrees/<key>/` in the clone, and `index.lock` there. Read only by `git/pull.rs:114-137` | none, whole at a commit, half-moved, locked, orphaned (its clone is gone). Moved by `check_out` alone | Only "its clone is this clone" is asked. Half-moved, dirty, and locked all count as whole | BUG PROVEN (4, 8) | Yes. One function that gives `Checkout::{Missing, Whole, Broken}`, and rebuilds a broken one |
| A pull request's review | `pr.json`, `reviews/`, and the rounds' refs in the clone. `pr.rs:349-383`, `goes_on` `pr.rs:418` | new, goes on, replaced (new key), orphan folder (stopped before `pr.json`). Moved by `open` | A replaced review keeps a `pr.json` that looks current | BUG PROVEN (5) | Yes, small: a `replaced_by` in `Record` |
| Reavr's clone | `repos/<key>/clone/`, `clone.partial/`, "has no ref" as the sign of empty. `pull::make`, `pull::is_empty`, `git/lent.rs:20` | missing, empty, lent, fetched | None found | SOUND: built beside and moved, one lock for each repository, and `goes_on` names the refs oldest first, so the last ref being there means they all are | No |
| Last-seen copy of a settings file | `settings.seen.json`, `user-settings.seen.json`. `settings/seen.rs:27-112` | none, empty, holds settings, holds text that isn't settings. Moved by `compare` | "Not settings" is read back as "none", so the next change is no news | BUG PROVEN (1) | Yes: keep the last good `Set` beside the text, or `Seen::{None, Good, Bad}` |
| Whether a change is recorded | The last line of `settings-changes.jsonl` for the key. `settings/levels.rs:157` | recorded, outside | Goes by the value it ends at, not the change made | BUG PROVEN (2) | No. Compare the old value too |
| A settings level's file and its log | `settings.json` and its log, under the log's lock. `settings/levels.rs:297`, `settings.rs:688` | absent, valid, invalid, written afresh | The file can be a link, and a write ends the link | BUG PROVEN (6). Otherwise SOUND: the file is written under the log's lock and undone when the record fails | No |
| Last-seen copy of the profile files | `agents.seen.json`. `settings/profiles.rs` | none, held, and unread for each file | None found. Heelr writes its own JSON there, so it can't become "not JSON" as the settings copy can | SOUND | No |
| Kinds of news on the page | `Kind`. `report.rs:381-405`, `549` | shown, not shown | `Setting` is meant never to show, and nothing filters it | BUG PROVEN (3) | Yes: one `Kind::is_on_page` |
| The artifact publisher | Last line of `report-artifact.jsonl`: `on` and `url` in one record. `publish_artifact.rs:168-187` | off or on, with or without a URL. Moved by the engineer and the drover | Read, then append, with no lock over both | BUG PROVEN (7) | Use `Log::append_after`, which is there for this |
| The request to publish | `Asker` in memory. `publish_artifact.rs:259-351` | owed, too soon, just checked, sent, sent for a new artifact | None found | SOUND: one owner, a restart owes one, and `unwanted` takes back a stale one | Optional |
| The report's switch and the copy's place | Last line of `report.jsonl` and `report-file.jsonl` | on or off, set or cleared | Two at once: the last wins, and each line is whole | SOUND | No |
| The route and its journal | `route.md` and `journal.jsonl`, under `route.lock`. `route.rs:209-266` | the same, or the route ahead by one change | The route is written first, so a stop between the two leaves the journal short for good | BUG PROVEN (9), rare | Optional |
| A step's marker and `next` | `Marker` and `next:` in `route.md`. `route/file.rs`, `route.rs` `apply` | none, active, ready, blocked, done. Only `[DONE]` is written | `next` can't name a marked or missing step, in a write or a read | SOUND | It is |
| Heelr's blocks in a layout | Two node ids in the app's JSON. `dock.rs:98-160`, `279-360` | neither, one, both, old copy | A copy doesn't say which shipped layout it came from. `docs/dock.md` chose that | SOUND. An app that writes the layout in the same instant could lose one write: not proven | No |
| A log's last line | A line with no end. `state.rs` `Log` | whole, cut short | None found: the next append starts a new line, and readers count what they skip | SOUND | No |
| A private comparison folder | `compare/` and `compare.lock`. `state.rs:1357` | in use, left behind | None found: a shared lock for users, and a tried exclusive one to clean | SOUND | No |
| `hc` calls and the event stream | `Call`, `EventStream`. `hc/cli.rs:27,230` | running, ended, silent, over its limit | A second `ended` after the answer gives a parse error, and no caller asks twice | SOUND | No |
| The install | Stamps in the binary, `heelr.checkout`, each template, and the watcher's label. `stamp.rs`, `doctor/`, the justfile's install recipes | same commit, mixed, dirty, no stamp | Two dirty builds of one commit look the same, which the doctor says of the build | SOUND: read only, and each mix is named | It is |
| The hooks | A new folder, then `core.hooksPath`. `scripts/install-hooks.mjs` | none, installed, half-copied | None: git learns of the folder once it's whole | SOUND | No |
| Files held back, merges, worktrees, checks | Worked out from git each time. `git/*`, `checks.rs` | stateless, apart from a cache by full commit id | None found | SOUND | No |

## Proven bugs, worst first

### 8 and 4. A pull request that can't be opened again
- **What the person sees:** they stop `heelr pr review` with Ctrl-C, or a file on the base branch changes, and from then on every `heelr pr review` of that pull request fails with "Your local changes would be overwritten", though they changed nothing.
- **8, stopped part-way (`base-8.sh`, INT and KILL):** open the pull request. Its base branch moves. Open it again, and press Ctrl-C while git writes the files. Git leaves new files under an old index, so each later `git checkout` refuses. After a kill or a power cut, `index.lock` stays and gives the same end.
- **4, nobody stopped anything (`base-4.patch`):** the base branch holds a file that its `.gitattributes` would store another way, such as a CRLF `build.bat` committed before `*.bat text eol=crlf`. Git counts it as changed as soon as it's checked out. When the base branch changes or removes that file, the next open fails, and so does each one after.
- **Code path:** `pr.rs:370` to `git/pull.rs:119-122`: when the folder's clone is this clone, it runs `git checkout --detach` with no `--force`, and takes any failure as the end. The comment at `git/pull.rs:124` says that a command stopped while git made the checkout is handled below. It isn't: git writes `.git` first, so `common_dir` matches. The test for it (`open_replaces_a_checkout_that_git_did_not_finish`) removes `.git` by hand, which no stop leaves.
- **Promise:** `docs/pull-requests.md:15`: "Run it again after a push, or a force-push, and it opens a new round".
- **How likely:** occasional. Ctrl-C needs a base that moved and a checkout that takes a moment. 4 needs such a file, which is common in old Windows repositories, and that file to change. **Harm:** medium. The new push can't be read. The way out, deleting the checkout, is in the docs, and the error doesn't name it. I ran it after both stops, and it works.
- **A worse case, shown with git alone:** a kill while git makes the checkout leaves its worktree locked. For a pull request that has a `pr.json`, deleting the folder isn't enough then: git says "missing but locked worktree", because `worktree add` gets one `--force` and needs two.
- **Smallest fix:** `checkout --force` clears both 4 (with it the test passes, and so do the other `pr::tests`) and Ctrl-C (tried by hand in `base-8.sh`). For a lock too: when the checkout fails, remove the folder and git's entry for it, and add it again.
- **Explicit fix:** one `Checkout` state, and one function that takes any state to "whole at this commit".

### 1. A settings change that never becomes news
- **What the person sees:** nothing. A space's `review.rounds` goes from 5 to 1 by a hand edit, Heelr follows it, and the news never says so.
- **Events:** the engineer sets 5. An agent writes the space's `settings.json` with a slip in it. Any reader runs, posts "ignores the whole file", and copies the bad text as last seen. The agent writes valid JSON. The next reader can't parse its copy, so it takes the space as new and posts nothing.
- **Code path:** `settings/seen.rs:51-66` stores the bad text, and `:71-73` reads it as none.
- **Promise:** `docs/settings.md:29`: "Every change is news at the next read". `seen.rs:1-3` says why: a hand edit "gets past the refusal, so every change is news". The accepted gaps there are a change undone between reads, and a rewritten copy. This is neither.
- **How likely:** rare by accident, because it takes a broken write and a reader between. Easy on purpose. **Harm:** medium: news is the only guard on such an edit.
- **Smallest fix:** on a file that isn't settings, keep the last good copy, and note the bad text apart so it's news once. **Explicit fix:** `Seen::{None, Good(Set), Bad { text, last_good }}`.

### 3. Setting changes show on the progress page as the drover's news
- **What the person sees:** after `heelr settings set`, the page they may have published lists `drover: setting`.
- **Events:** the report is on, a setting changes, and any reader posts the news.
- **Code path:** `report.rs:381-405` takes all news and cuts it to 20 with no filter. `:548` says "it shows none", and `:549` gives it a colour.
- **Promise:** `docs/settings.md:31`: a `setting` line "isn't on the progress report's page, because it names no run".
- **How likely:** common, at each change with the report on. **Harm:** low. No value leaks. The rows can push runs' news out of the 20.
- **Smallest fix:** filter before the cut. **Explicit fix:** a `Kind::is_on_page` that every kind must answer.

### 6. Changing a setting cuts a linked `settings.json` loose
- **What the person sees:** their `settings.json` is a link into a dotfiles folder. After one click in Heelr Settings it's a plain file, and the dotfiles copy keeps the old values with no word said.
- **Code path:** `settings.rs:728` to `state.rs:1455`, which renames over the link. `heelr dock` writes a layout the same way (read, not run).
- **Promise:** weaker than the others. `docs/drover.md:218` takes a linked `settings.json` as a supported setup, and `heelr doctor` names it. `docs/report.md:23` says a link is replaced for the report's page alone. `docs/settings.md` says nothing.
- **How likely:** each time, for someone with that setup. **Harm:** medium: two files that should be one drift apart.
- **Smallest fix:** resolve the link before writing, or say it in the docs and in the output.

### 7. `heelr report artifact --off` can be lost
- **What the person sees:** they turn publishing off just as the drover records its URL. Both commands succeed, and the drover goes on being asked to publish. The other way round, the URL is lost, and the drover makes a second artifact.
- **Code path:** `publish_artifact.rs:176` reads, and `:187` appends the whole record, with no lock over both.
- **Promise:** `publish_artifact.rs:68`: "Turning it off keeps the URL". The command's help: `--off`: "Stop asking the drover to publish".
- **How likely:** rare: the two must land within a few milliseconds. Started together 300 times, "off" was lost 8 times and the URL 15. **Harm:** medium, because it's about what leaves the machine.
- **Smallest fix:** `Log::append_after`. **Explicit fix:** separate records for the switch and the URL.

### 5. `heelr pr list` lists one pull request twice, once with a dead folder
- **What the person sees:** two entries with one link. The older one's folder can't be read by any command.
- **Events:** the clone is deleted, the pull request is force-pushed, and it's opened again. Heelr rightly starts a new review with a new key, and leaves the old `pr.json`.
- **Code path:** `pr.rs:355-361` changes the key, and `pr.rs:238` lists every record.
- **Promise:** `docs/pull-requests.md:5`: it "lists each pull request opened on the machine".
- **How likely:** rare. **Harm:** low. The comments of the old review are out of reach too, though the docs chose the new review.
- **Smallest fix:** list the latest record for each link. **Explicit fix:** mark the old record as replaced.

### 2. A hand edit that passes as one made through Heelr
- **What the person sees:** the engineer sets 5, an agent writes 1 and then 5 again. The news of the second edit leaves out "outside `heelr`".
- **Code path:** `settings/levels.rs:157-160` compares the value alone. A change also holds `old`, which would tell.
- **Promise:** `docs/settings.md:30`: "A change the log doesn't record adds 'outside `heelr`'".
- **How likely:** rare. **Harm:** low, because the first edit was flagged.
- **Smallest fix:** compare `old` too.

### 9. A route change with no journal line
- **What the person sees:** a step is `[DONE]`, and the journal never says who marked it.
- **Events:** `heelr route done` is killed after it writes `route.md` and before it appends (`route.rs:254-255`). `base-9.sh` holds the journal's lock with `flock` to widen the gap. No later command repairs it.
- **Promise:** `docs/route.md:37`: "Each change adds a line".
- **How likely:** very rare. **Harm:** low.
- **Smallest fix:** append first, and take the line back when the route can't be written, as `Log::append_then` does. **Or** say in the docs that a killed command can leave it out.

## Suspects not proven
- **A change by Heelr called "outside `heelr`".** `compare` reads the file and then the log. A second `heelr settings set` between the two makes the first look unrecorded. Read from the code, and not run: the gap is one file read. A fix to 2 that looks at every record would cover it.
- **Two renders of the page at once.** `heelr report render` that started first can write last, over the watcher's newer page, until the next event. Read from the code, and not run.
- **A stopped `heelr` whose git lives on.** If only `heelr` is killed, its lock goes while git still works in the clone, so a second command can meet it. Not run.
- **An older-date record wins.** `pr.rs:349-352` picks the latest review by the clock, so a clock set back would pick a replaced one. Not run.

## Known issues met
None of 225, 241, 175, or 84 is in this area, and I checked none of their cases.
