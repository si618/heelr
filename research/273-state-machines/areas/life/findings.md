# life: a run's, a space's, a reflection's, and a demo's lifecycle

Commit c223404. Paths are under `crates/heelr/src/`. Each `life-N.patch` adds one test, applies alone with `git apply`, and fails with the output in `life-N.out`, whose first line is the command. All nine were seen to fail on their own assertion. Tests drive library functions with the crate's `FakeHc`, not the real binaries.

## Machines

### 1. A review's run
- **Where:** nowhere. `Round` has no run (`review.rs`, `run/included.rs:13`). It's worked out as "the last run delivered in this folder": `fixes::run_in` `fixes.rs:415`. A second answer, `fixes::delivery_of` `fixes.rs:437`, gives the run the round froze.
- **States:** round of the live run / of a done run / of an earlier run in the same folder / of an earlier worktree at the same path / by hand.
- **Transitions:** `run start`, `run deliver`, `run done`, and `worktree::make` each change the answer, and none touches the review.
- **Unhandled:** a second run in the folder, with or without a reused name.
- **Verdict:** BUG PROVEN three ways (life-1, life-2, life-3). Worth making explicit: yes, first of all here.

### 2. Is a run over, done, or open?
- **Where:** last line of `news.jsonl` is `done`, and no later line for the run in `progress.jsonl`, `run.rs:617`. The same rule again in `done_times` `run.rs:656`. `clean::kept` `clean.rs:569` has another definition: no terminal, not in the inbox, nothing waiting.
- **States:** never started, starting, didn't start, working, delivered, under review, done, cleaned.
- **Transitions:** `run start` `run.rs:296`, `report_progress`, `deliver`, `run_done::done` `run_done.rs:171`, `clean::forget_runs` `clean.rs:1020`.
- **Ambiguous:** "under review with its worker gone" isn't in `clean`'s definition. A start that `hc` refuses after `done` makes `done_at` say the earlier run isn't done.
- **Verdict:** BUG PROVEN (life-5). Suspects S1 and S2 below. Worth one function `state_of(run)` that gives an enum, asked by clean, inbox, route, waiting, and the watcher.

### 3. A start in flight
- **Where:** `run.rs:229-335`: lock, worktree, brief, `started` record, `hc.start`, then perhaps `didn't start`. `at` is read before the wait for the lock.
- **Transitions:** made by `heelr run start` alone, under `watcher.lock`. `heelr clean` reads and removes the same files under `clean.lock`, so the two don't exclude each other.
- **Verdict:** BUG PROVEN (life-8). Against pause, up, down, and a second start it's SOUND: all hold `watcher.lock`.

### 4. A run's worktree
- **Where:** `worktrees.jsonl` (never removed from), the folder, git's listing, the branch, and what `HEAD` is on.
- **States:** none, made and unused, holds work, listed but gone, branch left, removed.
- **Making** (`run/worktree.rs:make`) is SOUND: `left` and `plan` check each state, and there are tests for each. **Removing** (`run_done.rs:245`) takes for granted that the run's work folder is that worktree, and that the worktree is on that branch.
- **Verdict:** BUG PROVEN (life-6, life-7).

### 5. `run done`, twice or cut short
- **Where:** `run_done.rs:120`. News, then waiting submissions, label, kill, labels of ended terminals, worktree.
- **Verdict:** SOUND apart from 4. Each later step can be done again by a second run, and the result says which failed. A second `done` only makes the hour before clean start again.

### 6. Paused
- **Where:** `paused.json` (`at`, `agents` with `turns`, `stopped`), against each agent's live status and turn count. `pause.rs:36`.
- **States:** not paused, paused, partly resumed. For each agent: left, stopped, key failed, carried on, told, line waits, gone.
- **Transitions:** `heelr pause` and `heelr resume`, under `watcher.lock`. Pause records each agent before its key. Resume records nothing until the end.
- **Verdict:** pause twice, resume twice, pause after a partial resume, and an agent that ended or was given work are SOUND, with tests. Resume cut short: BUG PROVEN (life-9). Suspect S3.

### 7. Up, held down, paused
- **Where:** `watcher-down`, `paused.json`, and live terminals, ranked by `State::of` `pause.rs:169`.
- **Verdict:** SOUND. An enum and one function. `up`, `down`, and `revive` take the lock and look again under it. `down` in a paused space leaves it paused on purpose (docs/drover.md:34).

### 8. A lost drover or one that was ended
- **Where:** `heelr.done` on its terminal, `drover-ended` news.
- **Verdict:** SOUND. `down.rs:94-103` takes the label back when the kill fails, and `up` clears it.

### 9. A reflection
- **Where:** a line of `reflections.jsonl`, `citable` present or not, a `done` line in `suggestions.jsonl`, and a live terminal with `heelr.reflection`.
- **States:** none, written for a person (read at once), written for a reflector, being read, finished, unfinished.
- **Transitions:** `reflect::write` under the log's lock, `suggestions::done` under its own, start under `reflector.lock`.
- **Verdict:** SOUND for learnings: an unfinished one leaves them unread, `done` twice is refused, and two starts take turns. Suspect S4 for a reflector that never got its task. `show::Progress` is already an enum; `reading`, `unfinished`, and `is_read` could give the same one.

### 10. A learning: unread, read. A suggestion: waiting, shown
- **Verdict:** SOUND. Ids are counted under the lock. An unreadable line in `learnings.jsonl` would let an id be given twice (`learn.rs:184` counts readable lines, where reflections take the highest number plus one). I know no way for that to happen that a person would see.

### 11. The demo a machine runs
- **Where:** `demo/demo.json`, each demo space's `demo.json`, the folder `demo/`, `heelr.demo` labels, and the memory of the `heelr demo` that's still waiting.
- **States:** none, claimed, being made, waiting for an answer, running, ending, kept, left behind.
- **Transitions:** `start` `demo.rs:297`, `end` `demo/end.rs:77`, and `start`'s own clean-up `demo.rs:362`.
- **Unhandled:** the demo that `start` is making has been ended and replaced.
- **Verdict:** BUG PROVEN (life-4). `end` twice or cut short is SOUND: one rename, the record goes last, and `mark` keeps what an earlier end stopped.

### 12. A kept demo
- **Where:** `demos/<started>/demo.json` with `stopped`, and its reflector.
- **Verdict:** SOUND. `ReflectorLock` is held from before it can be found until the reflector has started, and `clean` takes it too.

### 13. A removal by `heelr clean`
- **Where:** `clean.lock`, held or not, and its text.
- **States:** never, running, ended, failed, stopped.
- **Verdict:** SOUND, and explicit (`UnderWay`). `clean.auto` doesn't take the lock, which docs/cleaning-up.md says; both rewrite logs under each log's lock.

### 14. A closed space
- **Verdict:** SOUND. Guessed from the absence of `herdr.space` terminals; a reboot looks the same, and the docs accept it.

### 15. A session
- **Verdict:** SOUND. Append only; new or resumed comes from one label.

### 16. A fake agent
- **Where:** `crates/heelr-fake-agent/src/lib.rs`: the last state it reported, and the fixes of the last submission.
- **Verdict:** SOUND for what it's for.

## Proven bugs, ranked

### life-1: a dropped run's findings go to the next run's worker
- **What the person sees:** the worker of a new run is told "Round 1 of the review of your work confirmed 1 finding for you to fix", about work that an earlier, dropped run did.
- **Sequence:** `fix-anchors` delivers in the space's folder and gets round 1. The engineer drops it with `heelr run done` while its verifier judges. The verifier confirms F1, and nothing goes back, as designed. `tidy-docs` starts in the same folder and delivers. The watcher hands F1 to `tidy-docs`.
- **Path:** `reviewing/advance.rs:578` loops over every round of the folder; `fixes::hand_back` `fixes.rs:120` asks `run_in`, which is now `tidy-docs`, so the `done_at` check at `fixes.rs:124` asks about the wrong run.
- **Promise:** docs/drover.md, "Nothing starts a done run's worker again": "A review still going when the run ended hands no findings back."
- **Likelihood:** occasional. It needs a run ended while its review is under way, then another run in the same folder. Runs without `--worktree` share the space's folder by default. **Harm:** medium to high: a worker changes code nobody asked it to.
- **Smallest fix:** in `advance::hand_back`, skip a round whose `delivery_of(round).run` isn't `run_in(round)`, or is done. **Explicit:** record the run and its start on each `Round`.

### life-4: `heelr demo` that was still waiting deletes the next demo
- **What the person sees:** they end a demo that waits on the trust prompt, start another, and within 2 seconds the new demo's folder is gone while its agents still run.
- **Sequence:** `heelr demo` waits, looking every 2 seconds. In another terminal: `heelr demo end`, then `heelr demo`. The first one looks, finds its drover ended, fails, and cleans up.
- **Path:** `demo.rs:562` returns the error; `demo.rs:362-371` takes `demo/`, writes `watcher-down` in the new demo's state, and `remove` `demo.rs:620` deletes the folder and the pointer without checking whose they are. Only `stop` checks the label.
- **Promise:** docs/demo.md: "It stops the terminals it started and removes what it wrote."
- **Likelihood:** occasional: the new demo has to be claimed before the first one's next look, so a script or quick hands. docs/demo.md tells people whose drover never got its task to end the demo and start again. **Harm:** medium: the new demo is lost, and its live terminals refuse the next one until `heelr demo end`.
- **Smallest fix:** clean up only when `recorded(root)` still has this demo's `at`. **Explicit:** a claim that owns the folder and is checked by every write and removal.

### life-5: cleaning up during a review loses the review's findings
- **What the person sees:** they close the tab of a worker that has delivered, click the broom or run `heelr clean --yes` while reviewers read, and the confirmed findings then go to nobody, with no news.
- **Path:** a run under review with no live worker is left out of the inbox because the watcher has it, so `clean::kept` `clean.rs:569` counts it as over. `forget_runs` removes its delivery, session, and brief. `run_in` then finds no delivery, and `hand_back` treats the review as started by hand. The test also shows the watcher keeps retrying the review with nothing to do.
- **Control:** the same test without the `clean` call passes: the worker is started again with F1.
- **Promise:** docs/review.md:496: "One that has stopped is started again with the session it had." `clean.rs:1`: "removes what a space still holds about runs that are over." docs/cleaning-up.md does define "over" as no live terminal and not in the inbox, so the definition is what's wrong. Related to #225's missing inbox entries, and not listed there.
- **Likelihood:** occasional; `heelr status` counts the run in `leftovers`, so the panel offers the broom. **Harm:** high: news, brief, and session are gone.
- **Smallest fix:** add to `kept` each run whose last news is `reviewing`, or whose review has a round still open. **Explicit:** the run state of machine 2.

### life-2: a reused run name is reviewed against the old run's base
- **What the person sees:** the second run called `docs` gets round 2, and its diff shows the first run's merged work and other people's commits as its own.
- **Sequence:** `docs` with `--worktree` is reviewed, merged, and ended with `run done --worktree`. Another `run start docs --worktree` makes the worktree at the same path from today's `main`.
- **Path:** `review::start_with` `review.rs:401` finds the old rounds, because `rounds` `review.rs:344` compares only the path, and keeps `last.base`. The new round's brief lists old findings too.
- **Promise:** docs/review.md:129: without `--base`, the base is "where the branch left the others". A review "goes when its worktree's folder is gone" (docs/cleaning-up.md), but only when someone cleans in between.
- **Likelihood:** occasional; `heelr run start` accepts the name on purpose. **Harm:** medium: costly, misleading reviews.
- **Smallest fix:** when `worktree::made_at` gives a worktree newer than the last round, start the review again. **Explicit:** as life-1, a review names its run and worktree record.

### life-6: `run done --worktree` can lose commits made on a detached HEAD
- **What the person sees:** the worktree is removed as if everything was pushed, and a commit in it is held by no branch.
- **Path:** `run_done.rs:255` counts only the commits of the recorded branch. `git worktree remove` doesn't object to a clean worktree with a detached `HEAD`, and its reflog goes with it.
- **Promise:** `run_done.rs:9`: "refuses first while either holds work that would be lost."
- **Likelihood:** rare: the worker has to commit with no branch. **Harm:** high: the commit is found only with `git fsck`.
- **Smallest fix:** in `removable`, refuse when the worktree's `HEAD` has commits that no branch or remote holds.

### life-9: a resume cut short tells the same agents again
- **What the person sees:** after `heelr resume` from the panel stops at its limit, the space is still paused, and the next resume tells the drover to carry on a second time.
- **Path:** `resume` `pause.rs:474-494` writes `stopped` only after the last send. The panel gives it 10 seconds (`mods/heelr/logic.js:1556`), and one send can take 5 seconds to see a turn, or as long as an unsent draft holds it. `pause` records each agent as it goes.
- **Promise:** docs/drover.md:35: "`paused.json` stays with that agent alone", and "The agents it reached carry on". The case of a killed resume isn't written down.
- **Likelihood:** occasional: a few agents, or a draft in the drover's prompt. With a draft, each try from the panel stops at the same agent. That last sentence is from reading, not a test. **Harm:** low to medium.
- **Smallest fix:** write `paused.json` without each agent once it's told.

### life-3: a new run inherits the rounds a done run used
- **What the person sees:** a run's first round has a finding, and the review stops at once "because run `tidy-docs` has had 3 rounds". It had one.
- **Path:** `ran_out` `reviewing/advance.rs` counts earlier rounds in the folder, whoever's they are.
- **Promise:** the message itself, and docs/review.md, "so the worker gets up to `review.rounds`". PLAN has one review for each worktree, so the engineer might call the shared count intended; the false message isn't.
- **Likelihood:** rare to occasional. **Harm:** low. **Fix:** as life-1.

### life-7: `run done --worktree` checks the folder of the last delivery, not the worktree it removes
- **What the person sees:** the run is done and its worker ended, and then git refuses to remove the worktree because it holds uncommitted work.
- **Path:** `run_done.rs:147` checks `work_folders`, which a delivery made from another folder changes. The comment at `run_done.rs:242` says the two are the same.
- **Promise:** docs/drover.md, "`--worktree` removes the worktree with the run": "Before it records anything, it refuses … a worktree with uncommitted or untracked changes".
- **Likelihood:** rare. **Harm:** low: nothing is lost, because git refuses, and the result says so. **Smallest fix:** check `made.folder` as well.

### life-8: `heelr clean --yes` removes the brief of a run that's starting
- **What the person sees:** a new worker is told to read a brief that isn't there.
- **Path:** `run::start` took its time, then waited for `watcher.lock` or git. `clean` listed terminals before the worker had one, then read the logs after the start wrote them. `forget_runs` keeps only lines from its own start on.
- **Promise:** `clean.rs:1017`: "a run started since it listed them keeps its lines".
- **Likelihood:** rare: the start's writes must land in the moment between clean's listing and its read, or just before the terminal appears. The dialog's `--listed` and `clean.auto` aren't affected. **Harm:** medium. The test makes the interleaving with an `hc` that runs the start after its listing.
- **Smallest fix:** `clean` takes `watcher.lock` while it lists and removes, or `start` reads its time under the lock and `clean` lists terminals after the logs.

## Suspects, not proven

- **S1. A failed start undoes `done`.** `run::start` that `hc` refuses writes progress after the `done` news, so `done_at` gives `None` for the earlier run. From reading. I found no harm beyond a submission on the old review being able to start its worker again, and one could say the name now belongs to the new run.
- **S2. Progress in the moment between `done` news and the kill.** A report from the worker there makes the run not done. The gap is tens of milliseconds. Not tried.
- **S3. Pause while the watcher starts a reviewer.** The watcher doesn't hold `watcher.lock` for that, so a pause can find an agent that reports nothing yet, leave it as "not working", and it then reads in a paused space. From reading; the watcher is another area.
- **S4. A live reflector that never got its task** counts as reading, so every later reflection is skipped until its tab is closed. Reviewers get their task again; it doesn't. docs/learnings.md says the tab is named and is the engineer's to close, so it's perhaps by design.

## Not read
The bodies of `demo/script.rs` and `demo/sample.rs`, `reflect/prompts.rs`, most of `heelr-fake-agent/src/main.rs` and `echo.rs`, and most existing tests. #225, #241, #175, and #84 weren't tested again.
