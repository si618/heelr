# Area `watch`: implicit state machines (c223404)

Paths are under `crates/heelr/src/`. Each patch adds a test alone and applies by itself to c223404. Each was seen to fail on its own assertion. `.out` holds the command and the output.

## The machines

| # | Name | Where its state lives | States | Verdict |
| --- | --- | --- | --- | --- |
| 1 | A run's phase in a running watcher | `watch/tracker.rs:79` `Tracked`: `phase: Option<Phase>`, `progressed`, `held`, `turns`, `working`, and the maps `cleared` and `stopped` | not started, working, ready, turn ended, needs you, failed, done, each with "held", "cleared", or "stopped by a pause" beside it | BUG PROVEN: 1, 7 |
| 2 | A run's phase rebuilt after a restart | `tracker.rs:44` `From<Kind> for Phase`, from the last line of `news.jsonl` for the run | 15 news kinds folded into 7 phases | BUG PROVEN: 2. #225 F47 and F48 still fail |
| 3 | A run being over | the last `done` line in `news.jsonl`, the `heelr.done` label, and the tracker's own `recorded` copy | open, done | BUG PROVEN: 3, 4 |
| 4 | Which terminals the tracker follows | `workers`, `drover`, `last_drover`, `drover_settled`, `drovers_ended` in `Tracker` | never seen, live, finished, removed, left | BUG PROVEN: 5, 6 |
| 5 | A delivery on its way to a review | `reviewing::expected`, the news' `kind` and empty `detail`, `owed`, `Owing.failing`, `held_deliveries` in `watch.rs` | delivered, under review, couldn't start, held by a pause, no review | BUG PROVEN: 8 |
| 6 | A nudge | `outbox.held`, `waits` in `watch.rs`, and `nudged`, `read`, `waited` in `drover-taken.json` | nothing waits, owed, held by `hc`, typed and unanswered, answered | BUG PROVEN: 9 |
| 7 | The watcher's life | live terminals with `heelr.role=watch`, `watcher-heartbeat`, `watcher-down`, `watcher-build`, `watcher-debug`, the terminal's name | none, live, stuck, held down, refused | BUG PROVEN: 10. The rest is sound: one lock, the name, and a second check under the lock |
| 8 | News taken by the drover | `drover-taken.json`, `watch/taken.rs` | waits, taken | SOUND, but for one race of milliseconds (suspects) |
| 9 | News not written yet | `Unwritten` in `watch.rs:366` | queued, written | SOUND: one queue, in order, tried at each event and at the end. The docs say what an ending watcher loses |
| 10 | The pause | `paused.json`, `paused` in `watch.rs`, `Tracker::stopped` | running, paused, resumed, partly resumed | SOUND for news. A held delivery isn't checked for `done` (same cause as 4) |
| 11 | The line `hc` holds | `watch/outbox.rs` | none, nudge, request to publish | SOUND: one slot, an enum, cancelled for each case the docs name. The time it records is bug 9 |
| 12 | The report's page | `stale`, `copy_due`, `ask_refused`, `expiries` | clean, stale, copy due, request owed | SOUND: each flag is cleared only by success and tried again at a heartbeat |
| 13 | What the page shows of a terminal | `watch/shown.rs` | on the page, off | SOUND: it ignores labels for a terminal it dropped, which the tracker should do too |
| 14 | A space that has closed | `empty` in `watch.rs`, then `has_closed` | open, empty once, closed | SOUND: two heartbeats, then `hc` is asked |
| 15 | A lost drover | `drovers_ended`, `DONE_LABEL` | live, ended and said, ended and unsaid | SOUND from snapshots, wrong after a label (6). Two live drovers: suspect |
| 16 | The doctor's `herds` and `watchers` checks | none kept: read from `hc` each time | | SOUND |
| 17 | `heelr news wait` | `noted`, `waited` | waiting, took | SOUND |

Worth making explicit: 1 to 5 as one thing (a run's state, with one function that takes a news line or an event), and 6. The others are fine as they are.

## Proven bugs, the worst first

### 2. A run disappears when its worker and the watcher end while the worker acts on what you sent (watch-2.patch)
**What you see:** you ask for changes or send work, the core restarts, and the run is in no list. Nothing says its worker is gone.
**Sequence:** a run is ready. `heelr review send` types its line, the worker reports `working`, and at that same event the watcher records `changes-requested` or `work-sent`. The turn is "held", so no `working-again` line is written. `hc server stop` ends the worker and the watcher. A new watcher starts, and `hc` lists the worker as finished. No news. I checked with the real `hc` 0.1.23 that a stopped core still lists both terminals as finished, with the reason `server_stop`.
**Path:** `tracker.rs:44-60` maps both kinds to `Phase::Ready`, and `see_finished` (`tracker.rs:1207`) returns nothing for a phase that `is_over`. `inbox.rs:446-470` leaves both kinds out for a run with no live terminal. The same end under a watcher that kept running gives `failed`, which the test shows first.
**Promise:** `tracker.rs:1172` "A worker that ended before its run was ready is news, because the watcher wasn't following when it ended." `watch/news.rs` on both kinds: "the run waits on its worker".
**Related:** #225 F17 is the same accident with the last news `reviewing`. These two kinds aren't in it.
**Likelihood:** occasional. The log stays in this state for the whole turn, each time work goes to a run that's ready, approved, or stopped. It takes a core restart, a reboot, or an update in that time. **Harm:** high.
**Smallest fix (tried):** in `see_finished`, a worker that ended while the last news is one of these two isn't over: `areas/fixes-tried/watch-2-fix.patch`. The first idea, changing `From<Kind>`, broke five tests of what the design chose, so don't do that. The inbox was then checked too: it lists the run as `Failed` when the watcher kept running, and lists nothing after a restart. **Explicit fix:** phases that say whose turn it is (`WaitsOnWorker { since }`), and one `end` rule for live and rebuilt runs.

### 3. A run you ended comes back when its review can start again (watch-3.patch)
**What you see:** a review can't start, you say to merge without it, and the drover runs `heelr run done`. When the cause goes, Heelr starts the reviewers for the finished run and writes that its review starts. It's no longer done.
**Path:** `watch.rs` tries `owed` at each heartbeat and never asks `done_at`. `keep` (`watch.rs:465`) pushes the run to `started`, and `started_after_all` (`tracker.rs:356`) reads the tracker's own last news, which is still `review-stopped`. `run::done_at` (`run.rs:617`) goes by the last line, so it's `None` from then on. By reading, not tested: `fixes::hand_back`'s guard (`fixes.rs:124`) is the same `done_at`, so findings would then go to the run's worker, which Heelr starts again.
**Promise:** `docs/drover.md:134` "Nothing starts a done run's worker again." `watch.rs:541` "`heelr run done` is the engineer's last word on a run". `reviewed`, `confirmed_late`, and `unsettled` each check for it. `started_after_all` doesn't.
**Likelihood:** rare: it needs a review that failed to start for a minute, such as a missing template. **Harm:** high.
**Smallest fix:** call `takes_done` in `started_after_all`, and drop an owed review whose run is done. **Explicit fix:** one function that appends a run's news and refuses any line after `done` except a new start.

### 1. A delivered run is told as "ended its turn without `heelr run deliver`", and gets no review (watch-1.patch)
**What you see:** the worker delivers, then asks for a permission or meets an error from its model, carries on, and stops. The drover hears that it didn't deliver.
**Path:** `Tracker::apply` (`tracker.rs:505`) sets `progressed` to `No` after any news. `needs-you` and `failed` are news, so the delivery earlier in the same turn is forgotten, and `declared_ready` (`tracker.rs:311`) says no.
**Promise:** `watch/news.rs`, `TurnEnded`: "The worker ended its turn without `heelr run deliver`", and `Ready`: "Its worker ended its turn after `heelr run deliver`". The comment on `declared_ready` chose to drop a delivery from an earlier turn. This is the same turn.
**Likelihood:** occasional. Delivering is usually a worker's last command, so it takes a prompt or an error after it. **Harm:** medium: no review, until someone has the worker deliver again.
**Smallest fix:** reset `progressed` only when a turn ends or a new one starts. **Explicit fix:** keep the delivery in the state, `Working { delivered: Option<u64> }`, and carry it through `NeedsYou` and `Failed`.

### 5. A run that was ready, approved, or failed fails again a day later (watch-5.patch, watch-5-real.sh)
**What you see:** "run `x` failed: its terminal is gone" for a run whose worker had ended in the usual way.
**Sequence:** the worker's terminal finishes. Something sets a label on it. `hc` removes it, after a day or with `hc rm`.
**Path:** `relabel` (`tracker.rs:1099`) follows any terminal whose labels name a run. `Finished` had dropped it, so it comes back with no phase, and `Removed` then calls `end`, which makes `failed`.
**Proof with the real programs:** `watch-5-real.sh` runs `hc` 0.1.23 and `heelr`. The news has two `failed` lines, and one without the label. `hc` does send `labels` for a finished terminal.
**Promise:** `tracker.rs:872` "`hc` removes a terminal after its program ended, and that end was news already."
**Likelihood:** no ordinary trigger found. The Herdr app labels only terminals it holds as live (herdr-app 51704c8, `src/window.rs:2003` and `:2354`), and Heelr's own label on a finished worker is `heelr.done`, which the tracker handles. `hc label` by hand does it. **Harm:** high when it happens: an approved run turns to failed, and the drover is nudged.
**Smallest fix:** ignore labels for an address that has finished, as `Shown` does. **Explicit fix:** keep a terminal's own state, live or finished, and let only `Created` or a snapshot make one live.

### 6. The drover gets no nudges after a label on the last drover's finished terminal (watch-6.patch)
Same cause as 5, for `Role::Drover` (`tracker.rs:1075`, `set_drover` at 1061). The watcher takes the dead terminal for the drover, writes "holding the nudge for drover t1 until it has its task", and nudges the live drover for nothing until that one's labels change or a snapshot comes. When the dead terminal is removed, its end is told a second time. `heelr news wait` and the inbox's `not told` soften it. Likelihood as 5: no ordinary trigger found. Harm: medium. The fix for 5 covers it.

### 7. A fix is never reviewed when the worker's whole turn was among the events `hc` dropped (watch-7.patch)
**What you see:** the run stays under review, or as it was, though its worker delivered.
**Sequence:** the watcher falls behind, `hc` drops events and sends a fresh snapshot (`docs/findings.md:20`, `missed`). In between, the worker started a turn, delivered, and ended it.
**Path:** `see` notes the new `heelr.progress` label and sets `progressed` to `Yes`. `report` then finds the phase already settled and returns (`tracker.rs:1451`), because the check for a newer delivery at 1404 runs only for `Unknown`. The new count of turns is stored and not compared.
**Promise:** `see`: "Events were dropped, and the label says whether a report was among them."
**Proof:** the test runs the same turn twice, heard and dropped: 2 rounds against 1.
**Likelihood:** rare: it needs a turn that fits in one gap. #225's F47 and F48 are the restart forms of it. **Harm:** high.
**Smallest fix:** at a settled phase, a progress label or a turn count that moved means a turn ended. That fixes F48 too if `ChangesRequested` is let through.

### 8. A run is called ready when an error kept its review from starting (watch-8.patch)
**What you see:** "run `x` is ready". No reviewer read it, and only the watcher's log says why.
**Sequence:** the base's `.heelr.json` has a mistake, and the run fixes it. The worker delivers.
**Path:** `reviewing::expected` (`reviewing/delivery.rs:79`) takes an error for "gets no review", so the news stays `ready` (`watch.rs:1374`). `of_run` then meets the same error and returns `not_started`, whose news `Tracker::reviewed` drops, because the last news isn't `reviewing`.
**Promise:** `reviewing/delivery.rs:17` "so a run is never left unreviewed without a word", and line 62, "so the engineer hears of it".
**Likelihood:** rare. Any `git` failure at that moment does the same. **Harm:** high: unreviewed work called ready.
**Smallest fix:** make the news `reviewing` unless `reviewed_in` says `Ok(Err(why))`. **Explicit fix:** `expected` returns three answers: reviewed, no review because, couldn't tell.

### 4. A delivery heard after `heelr run done` starts a review of the finished run (watch-4.patch)
The worker delivers and ends its turn while the watcher waits on a slow call (up to 75 seconds for a template's start). The drover ends the run before the watcher reads that event. The watcher writes `reviewing` after `done` and starts three reviewers. `hear_status` (`tracker.rs:764`) never asks `done`, though `end` and `see_finished` do. Promise: `docs/drover.md:128` "The watcher makes no news of its own for it". By reading, a delivery held by a pause has the same gap (`watch.rs:1414`), for reviewers and not for news. Rare, medium harm. The fix for 3 covers it.

### 10. Closing a laptop's lid ends a healthy watcher (watch-10.sh)
**What you see:** after the computer sleeps for over 90 seconds, `heelr status` says "the space's watcher stopped answering, so heelr started another".
**Path:** `stuck` (`up/watcher.rs:159`) compares the wall clock with `watcher-heartbeat`. The panel runs `heelr status` often, and `hc`'s next heartbeat can be 15 seconds away.
**Proof:** the script freezes the core and everything under it for 95 seconds, thaws them, and runs `heelr status`. With 5 seconds it says nothing. It imitates a suspend and isn't one.
**Promise:** `docs/drover.md`, "A stuck watcher is replaced": "A working watcher writes more often than that". No doc mentions sleep.
**Likelihood:** common on a laptop, if the real suspend behaves as the script. **Harm:** low by itself, but each one is a restart, which is what 2 and #225's cases need.
**Smallest fix:** when a heartbeat is old, wait past one of `hc`'s heartbeats and look again before ending anything.

### 9. The drover is nudged twice for a nudge that was held over ten minutes (watch-9.patch)
**What you see:** you leave a draft in the drover's prompt for over ten minutes and clear it. "run `heelr news read`" is typed twice in a row.
**Path:** `settle_held` records the nudge by when it was asked for (`watch.rs:322`), and `due` counts ten minutes from then (`watch/taken.rs:84`). So the nudge is overdue the moment it's typed, and the same event sends another.
**Promise:** `docs/drover.md:117` "A held line is sent once", which lists the two cases left for a second nudge. This isn't one. The ten minutes are for a nudge "left unanswered".
**Likelihood:** common: Heelr asks for `draft_wait = 1800`, and one digit typed into a dialog counts as a draft. **Harm:** low: a turn that reads nothing.
**Smallest fix:** record two times: asked, for `read_since`, and typed, for the ten minutes.

## Known cases checked
- #225 F47 (the watcher starts during the turn that delivered) and F48 (the last news is `changes-requested`) both still give no news at c223404, checked with a throwaway test on `Tracker`. F48 is likelier than the issue says: `changes-requested` is written as the fixing turn starts, and stays the last line until the turn ends.

## Suspects, not proven
- **Two live drovers.** The tracker holds one. When the second ends, `drover` is `None` though the first lives, so nudges stop until that one's labels change. Only a drover started by hand gives two (#84). Read, not tested.
- **A worker's tab moved to another space and back.** `Created` gives it no phase and its old count of turns, so a ready run would be told as `turn-ended`. Read, not tested.
- **One piece of news printed twice.** `heelr news read` reads `news.jsonl` before it takes the lock. If a wait takes news in between, and two pieces share a millisecond, the read could take the first again. A window of milliseconds. Not tried.
- **A new drover at a removed one's address** would count as settled, and be nudged before its task. Not known whether `hc` reuses an address so soon.
- **A record that can't be read at a watcher's start** leaves `waits` at `Nothing`, so heartbeats don't try again until other news. Not tried.

## Not read
`up.rs`'s tests and most of the existing watch tests, `hc/cli.rs`, `publish_artifact.rs`. `reviewing/` only where the watcher calls it.
