# Implicit state machines in Heelr

Research for si618/heelr#273, read and run at `c223404` (`main`, 2026-12-30). None of Heelr's code was changed. This folder is for whoever fixes a bug: its test moves into that fix, and the branch is not for merging.

An implicit state machine here is a lifecycle the code has but never spells out: its state is spread over flags, times, files, labels, or the last line of a log, and several places move it.

- **116 found** across the CLI, the mods, and the state kept on disk. A few were met from two sides. About 70 are sound.
- **50 bugs reproduced,** each with a test or script that fails on `c223404`. Many share a cause, so there are eight groups below. Two of the 50 have no everyday trigger I could find, and three needed the timing forced.
- **2 more behaviours reproduced that might be your choice,** listed apart.
- **25 suspicions not proven,** listed apart. They aren't bugs until someone shows one.

## How it was proven

I ran every proof a second time, apart from the run that found it: all 38 Rust tests, the 9 tests of the mods, and the scripts that use the real programs. Each failed on the assertion it names. `reruns/` holds that output.

- **Rust tests** drive Heelr's own functions with the repository's stand-in for `hc`. To rerun: `bash run-proofs.sh <heelr clone> [review-1 life-5 …]`. It works in a temporary worktree. Set `COMMIT` to a branch to see whether a fix there clears a proof.
- **Real programs:** `engineer-5`, `watch-5`, `watch-10`, `review-1`, `review-2`, `review-8`, `base-7`, `base-8`, and `base-9` also run the built `heelr`, most with a real `hc` 0.1.23.
- **Mods:** each test loads the real `main.js` in Node against a stub of the app. Nothing ran in the Herdr app. To rerun: `cd areas/mods && MODS=<clone>/mods node --test mods-3.test.mjs`.
- **Not run:** real coding agents, Windows, macOS.

`areas/<area>/findings.md` has each bug's event sequence, code lines, the promise it breaks, and fixes. The fixes there are suggestions. I tried three:

- **`engineer-1`:** counting open questions fixes it, and all 121 tests of that part pass.
- **`watch-2`:** treating a worker that ended on sent work as failed fixes it, and 470 of 471 watcher tests pass. The other fails here without the fix too, probably because I run as root.
- **`base-4`:** `checkout --force` fixes it, and the other pull request tests pass.

The obvious one-line fix for the first two broke tests of behaviour you chose, which shows how easily these change something else.

## Fix these first

Ranked by how often it should happen and how much it costs. How often is my judgement from the code, not a measurement.

| | What goes wrong | How often | Proof |
| --- | --- | --- | --- |
| 1 | A reviewer or verifier crashes, reports an error, or is blocked, and the run says "under review" for good. It's in no inbox. In the real run, one of two crashed verifiers was reported and the other never was. | Occasional | `review-1`, `review-2` |
| 2 | You send a review while a draft sits in the worker's terminal. Until the draft goes, `heelr status`, `heelr inbox`, the review, the worker's replies, and all the space's news hang. `heelr doctor` recommends a wait of 30 minutes. | Occasional | `engineer-5` |
| 3 | The worker hits a permission prompt or a model error mid-turn, and Heelr forgets what the run was. A delivered run is told as not delivered, or its review's result never arrives. | Common if workers ask for permissions | `watch-1`, `engineer-2` |
| 4 | You drop a run during its review, and its findings go to the next run's worker in that folder. | Occasional | `life-1` |
| 5 | `heelr clean`, or the broom, during a review whose worker's tab is closed throws away the run's brief, delivery, and session, and the findings reach nobody. | Occasional | `life-5` |
| 6 | You send changes, and a restart ends the worker and the watcher. The run is then in no list. | Occasional | `watch-2` |
| 7 | You send a fix and ask two questions about it. After two answers Heelr no longer counts the fix as owed, and the review can end as ready without it. | Occasional | `engineer-1` |
| 8 | A review stops with a finding for you. You raise `review.rounds`, and the finding changes to "the worker has it to fix". The worker was never sent it. | Occasional | `review-3` |
| 9 | A run is called ready although an error kept its review from starting. | Rare | `watch-8` |
| 10 | A run you ended comes back as under review. | Rare | `watch-3`, `watch-4` |

## Every proven bug, by cause

### A. Nobody holds a review agent's state (6 bugs)
A live terminal is taken as "still working", and "nothing is owed" and "waiting for an event" are the same value (`reviewing/advance.rs:139`). If the event never comes, nothing looks again.

- `review-1`: a crashed or closed reviewer or verifier leaves the run under review. Probably the last open question of #84.
- `review-2`: one that reports an error or is blocked does the same. A restart doesn't help.
- `review-4`: the worker delivers again, and the news that a reviewer is stuck is wiped.
- `review-5`: a verifier that can never start is only in the watcher's log. This is the verifier's side of F18 in #225.
- `review-6`: `hc kill` fails on a finished verifier, and its confirmed findings never go to the worker. Rare.
- `review-8`: a verifier that ends a turn before its task arrives is ended while it judges. `reviewing/stuck.rs:33` says agents do this. I haven't seen a real one do it.

**Make explicit:** one `ReviewAgent` state worked out in one place, and a step result that says "waiting on these agents" and is checked at each heartbeat.

### B. One "last news" line stands for both the review and the worker's turn (5 bugs)
`watch/tracker.rs:44` and `:79`. Any news overwrites what the run was.

- `watch-1`: a prompt or error after `heelr run deliver` makes a delivered run "ended its turn without `heelr run deliver`".
- `engineer-2`: a prompt while the reviewers read loses the review's result.
- `watch-2`: after a restart, "has changes to make" is read back as "ready", so its end is no news.
- `watch-7`: a worker's whole turn falls among events `hc` dropped, and its fix gets no round. Rare. F47 and F48 in #225 are the restart forms, and both still happen at `c223404`.
- `watch-8`: an error reads as "gets no review", so the run is ready. Rare.

**Make explicit:** two records, the run's phase and the worker's turn, and one function that moves the phase, used live and after a restart.

### C. A run is known by its name or folder, and "done" isn't final (6 bugs)
A review's round doesn't say which run it's for (`fixes.rs:415`), and at least four places work out "over" their own way.

- `life-1`: a dropped run's findings go to the next run's worker.
- `life-2`: a reused run name is reviewed against the old run's base, so it shows other people's commits as its own.
- `life-5`: `heelr clean` counts a run under review as over.
- `engineer-7`: a done run's unsent comments go to a new run with its name. Rare.
- `watch-3`, `watch-4`: a done run gets a review and is open again. Rare.

**Make explicit:** give each start of a run an id, keep it on each round and submission, and ask one function whether a run is open, under review, or done.

### D. What you send has no state of its own (7 bugs)
- `engineer-5`: the threads log stays locked while `hc` waits (`submit.rs:183`), so everything that reads it waits.
- `engineer-1`: one flag stands for any number of open questions (`threads.rs:155`).
- `engineer-3`: you approve round 1 just after the worker delivers, and round 2's result is hidden, because an approval counts by time and not by round.
- `engineer-4`: an older "fix it" that waited goes out after a newer "leave it". Rare.
- `engineer-6`: a failed send is retried between the watcher's read and its write, and the retry is never told. Very rare. The test forces the order.
- `review-3`: whether a finding was handed over is worked out from today's setting.
- `review-7`: raising `review.verifiers` and running `heelr review verify` reopens confirmed findings. Rare.

**Make explicit:** a submission that is recorded, sending, held, sent, or taken back, with the lock released before `hc` is called, and one queue for each run.

### E. The watcher, the space, and the demo (5 bugs)
- `watch-10`: a computer that sleeps over 90 seconds has its healthy watcher replaced as "stopped answering". The script freezes the processes, which imitates sleep. Harmless alone, but each is a restart, and `watch-2` needs one.
- `watch-9`: a nudge held over ten minutes behind a draft is typed twice.
- `life-9`: a `heelr resume` cut short tells the same agents again.
- `life-4`: a `heelr demo` that was still waiting deletes the next demo.
- `life-8`: `heelr clean --yes` can remove the brief of a run that's starting. Rare. The test forces the order.

### F. A finished terminal isn't remembered as finished (2 bugs, no everyday trigger found)
- `watch-5`: a label on a finished worker makes the run fail a second time. Shown with the real `hc`.
- `watch-6`: a label on the last drover's finished terminal stops the live drover's nudges.

Neither Heelr nor the Herdr app (herdr-app `51704c8`, read) sets such a label. `hc label` by hand does.

### G. Pull requests, settings, and records (10 bugs)
- `base-8`, `base-4`: a pull request's local copy left half-changed, by Ctrl-C or by a file its own `.gitattributes` rewrites, makes every later `heelr pr review` of it fail. Deleting the copy clears it, and the error doesn't say so.
- `base-1`: a hand-written settings change after a broken one never becomes news. That news is the guard on such edits.
- `base-7`: `heelr report artifact --off` is lost when the drover records its URL at the same moment. 11 of 300 forced tries.
- `life-6`: `heelr run done --worktree` removes a worktree whose newest commit no branch holds. Rare, but the commit is hard to find again.
- `life-7`: it also checks the last delivery's folder, not the worktree it removes. Git then refuses, so nothing is lost.
- `base-3`: setting changes show on the progress page. A missing filter more than a state fault.
- `base-2`: a hand edit back to the last recorded value isn't marked as outside Heelr.
- `base-5`: `heelr pr list` shows one pull request twice after its review starts again.
- `base-9`: `heelr route done` killed between its two writes leaves no journal line. Very rare. The script widens the gap.

### H. The mods (9 bugs)
- `mods-3`: press `Heelr Up`, look at another space, and why it failed is never shown. The other space shows as busy.
- `mods-2`: the app crashes with the Heelr popup open, and the popup never opens again. Rare, but nothing in the app clears it.
- `mods-4`: two review tabs of one review overwrite each other's `Viewed` ticks.
- `mods-1`: `heelr down` or `heelr demo end` runs twice when it passes 60 seconds.
- `mods-7`: lines you opened in round 1 show by number in round 2. Common, cosmetic.
- `mods-5`, `mods-6`, `mods-8`, `mods-9`: small faults in Prism's slow mark, a lost settings error, Debug's mark, and New Space's folder error.

## Reproduced, and maybe what you want

- **`life-3`:** a new run in a folder counts the rounds an earlier, done run had there, so it can stop after one round. `PLAN.md` has one review for each worktree. The message "run `tidy-docs` has had 3 rounds" is false whichever you choose.
- **`base-6`:** `heelr settings set` replaces a `settings.json` that's a link with a plain file. `docs/settings.md` doesn't say which you want.

## What to make explicit, and what to leave

- **Worth it, in this order:** A, B, C, D. They hold 24 of the 50 bugs and most of the costly ones.
- **A small fix is enough:** E to H.
- **Leave as they are:** the rest. The hand-back line (`reviewing/unstarted.rs`), `pause::State`, and `clean/under_way.rs` are good models to copy: one owner, written before the act, undone when it fails.
- **Conventions:** the awesome-humans Rust opinions say to take an enum and not a `bool` parameter. They have nothing on modelling a lifecycle.
- **#273's own rule:** its clean-up pull requests change no behaviour, so each fix needs a pull request of its own, before the clean-up of that area.

## Not proven

Read in the code and not shown. Each area's file says what was tried.

- **Watcher:** two live drovers; a worker's tab moved to another space and back; one piece of news printed twice; a new drover at an old address; a taken-news record that can't be read at a start.
- **Reviews:** the watcher ends while a start waits on a dialog (tried with a real core, and the task still arrived); a verifier left by a failed start; `review.clean_rounds` at 2 or more reading unfinished edits; lowering `review.rounds`.
- **Your side:** a thread and the owed list disagreeing on `fixed`; "ended its turn with C1 not fixed" for a change that never went; a `--fixed` reply closing an open question; a command that dies between the log and `hc` (tried, and the line still arrived).
- **Runs:** a failed start undoing `done`; progress reported between `done` and the end; a pause while the watcher starts a reviewer; a reflector that never got its task.
- **Settings and pull requests:** Heelr's own change called an outside one; two page renders finishing out of order; git outliving a killed `heelr`; a clock set back; a kill while git makes the copy, which was shown with git alone.
- **Mods:** the label's menu opening in another space; a swallowed key; a document stuck on "Getting the document ready" (tried, and not reached).

## Known issues met

- **#225:** F47 and F48 still happen (checked with a throwaway test). F18 looks still open, by reading.
- **#241:** several listed cases look fixed, by reading the code and its tests: a delivery whose checks were already running, a watcher that ends as it sends findings, a change asked for in a comment, a verifier that can't tell, and a claimed fix with nothing changed.
- The rest of both lists wasn't tested again.

## Not covered

Most of the existing tests, the parts of the mods that only draw, `scripts/leaks.mjs`, `roadmap.mjs`, `comment-length.mjs`, and `benchmark.mjs` beyond a look at what they do, the demo's scripts and sample text, `review/merged.rs`, and parts of `review/summary.rs`, `reviewers.rs`, and `fixes.rs` that build text. `PLAN.md` was searched, not read through. `mods/heelr-review/prism.js` is vendored and was left out.
