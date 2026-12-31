# Area: the engineer's side of a review, the inbox, and status

Commit c223404. File paths are under `crates/heelr/src/` unless they start with `docs/`. Each patch applies alone with `git apply` and adds a test that fails there. Each `.out` file has the command and the failure.

## Proven bugs, worst first

### 5. One held send stops the review, the inbox, and the watcher (`engineer-5.sh`, `engineer-5.out`)

- **What the person sees:** they send a review while a draft sits in the worker's terminal, and then `heelr inbox`, `heelr status`, the review, the worker's own replies, and the watcher's news of every other run all hang until the draft goes.
- **Events:** the worker's terminal holds an unsent key. `heelr review send` records S1 and calls `hc send`, which waits for the draft. The command holds the threads log's exclusive lock all that time. Every reader of the log waits for the lock.
- **Code:** `submit.rs:183` and `ask.rs:113` call `Log::append_then` with the send inside it. `state.rs:876` takes the lock and `state.rs:890` runs the send under it. Reads take a shared lock. `status.rs:413` and `verdicts.rs:161` read that log, so the inbox, the status, and the watcher wait too. The foreground `hc send` has no time limit unless the caller sets one (`hc/cli.rs:621`).
- **Promise broken:** `docs/drover.md:113`, "The watcher works on while `hc` holds a line."
- **Likelihood:** occasional, perhaps common. The hold lasts `draft_wait`: 60 seconds by default, and 1800 if you follow `heelr doctor`. `docs/drover.md:122` says that a digit typed to answer a dialog counts as a draft, so answering a worker's permission prompt with `1` and then sending the review should do it. That exact path wasn't run; the proof types two letters.
- **Harm:** high. The whole space goes quiet, with nothing to say why.
- **Not known:** the pane gives a send 60 seconds (`mods/heelr-review/main.js:276`). If the app then ends the program, the lock goes with it. That wasn't tested in the app.
- **Smallest fix:** record S1 as `sending`, release the lock, send, then record `sent`, or take S1 out by its id.
- **Explicit state:** `Submission { state: Recorded | Sending | Held | Sent | TakenBack }`, with one function that moves it. A blocked worker's `Waiting` becomes `Held`.
- **Refuted on the way:** stopping the command with Ctrl+C while `hc` holds the line does not lose the line. The core still types it once the draft goes.

### 1. Two answers cancel a fix (`engineer-1`)

- **What the person sees:** they send a fix and ask two questions about it. Once the worker has answered both, the review says the fix is no longer owed, lets them approve, and can call the run ready with the fix missing.
- **Events:** send C1, ask in C1 twice, the worker replies `--answered` twice, and has changed nothing. With one question the same test passes. By reading, two replies to one question do the same.
- **Code:** `asking` is one bool for any number of questions (`threads.rs:155`). The first answer clears it (`threads.rs:210`). The second then counts as the worker's answer to the fix (`threads.rs:223-233`), so `owed` goes false. `reviewing/debt.rs:151-157` reads that as settled.
- **Promise broken:** `threads.rs:224`, "An answer to a question changes nothing about a fix the worker still has to make." Also `docs/review.md`, Finishing as built: "`heelr review approve` refuses while the worker has a change to make or to deliver".
- **Likelihood:** occasional. Asking again before the first answer is ordinary use.
- **Harm:** high. A run is called ready, or approved, without a change the engineer asked for.
- **Smallest fix (tried):** count the open questions, and let an answer close one: `areas/fixes-tried/engineer-1-fix.patch`. The first idea, that `Answered` never clears `owed`, broke two tests that hold a chosen behaviour, so don't do that.
- **Explicit state:** keep the fix (`None | Owed | Fixed | Declined | Left`) apart from the count of open questions, and have a reply name which it answers.

### 2. A permission prompt during a question loses the end of the review (`engineer-2`)

- **What the person sees:** they ask the worker something while the reviewers read, the worker needs a permission to answer, and the run then shows as `ended its turn`. The review's result is never news and never in the inbox.
- **Events:** last news `reviewing`; the worker goes working, blocked, working, done, with the work unchanged; the reviewer finishes and found nothing. Without `blocked` the same test gives `ready`.
- **Code:** `watch/tracker.rs` `report` holds the turn only while the last news outlasts a quiet turn (`watch/news.rs:95`). `needs-you` replaces that news, so the state from before is forgotten. The turn's end becomes `turn-ended`, and `Tracker::reviewed` (`watch/tracker.rs:557`) then drops the review's end, because the last news isn't `reviewing`.
- **Promise broken:** `docs/drover.md`, "A turn that leaves the delivered work as it was keeps the run where it was." It names three exceptions, and a prompt isn't one.
- **Likelihood:** common where workers ask for permissions. By reading, a run that was already `ready` falls to `ended its turn` the same way.
- **Harm:** medium to high. The run stays listed, but under the wrong reason. A review that stopped with findings would be lost the same way.
- **Smallest fix:** keep the news from before the prompt, as `sent_over` does for `work-sent`, and restore it when the turn ends with the work unchanged.
- **Explicit state:** the run's review phase and the worker's turn are two machines that share one "last news". Store them as two.
- **Overlap:** the cause is in the watcher's area, so a colleague may report it too.

### 3. Approving round 1 hides how round 2 ends (`engineer-3`)

- **What the person sees:** they approve a round just as the worker delivers again. The next round is read, and its result never shows in the inbox while the worker's terminal lives.
- **Events:** the engineer reads the finish list; the worker delivers at 12; the engineer approves round 1 at 13, with the stamp they read; the worker's turn ends; round 2 opens and ends. The news says `ready`, and the inbox is empty. Without the approval it lists `ready`.
- **Code:** `inbox.rs:286` keeps the time of the approval's news. `inbox.rs:339-344` says the approval counts when the delivery is no later than that. `inbox.rs:363` then drops `ready`, `review-stopped`, and `turn-ended`. Nothing says which round was approved. The finish list's stamp doesn't cover a delivery.
- **Promise broken:** `verdicts.rs:147-149`, "one of a round that isn't the review's latest approves nothing: the worker has delivered since."
- **Likelihood:** rare to occasional. The window runs from the delivery to the end of the worker's turn. By reading, an approval made before the delivery but told after it does the same, because the news has the watcher's time.
- **Harm:** high when it happens. An early version of the test ended round 2 as `review-stopped`, and that was hidden too. The drover is still told.
- **Smallest fix:** drop the approval from the map when `reviewing` news comes after it.
- **Explicit state:** put the round in the `approved` news, and compare rounds, not times.

### 4. An older submission reaches the worker after a newer one (`engineer-4`)

- **What the person sees:** they ask for a fix, change their mind, and approve with `Leave it`. The worker is then told to make the fix.
- **Events:** S1 (`Fix it` on C1) waits for a blocked worker; the space is paused; the worker's prompt is answered; S2 (approve, `Leave it` on C1) goes at once; `heelr resume`; the watcher sends S1. The review says `left as it is`.
- **Code:** `submit.rs:265` asks only whether the worker is blocked now, and never whether something already waits. `watch.rs` skips `send_waiting` while paused. `waiting.rs:256` sends without looking for a newer submission.
- **Promise broken:** `docs/review.md`, Decisions as built: "It stands until the engineer changes it", and "A second `decide` replaces the first."
- **Likelihood:** rare. It needs a wait that outlasts the block: a pause, no watcher, or a send that keeps failing.
- **Harm:** high. The worker changes what the engineer said to leave, after an approval, and nothing says so.
- **Smallest fix:** when the run has a submission waiting, the new one waits behind it.
- **Explicit state:** one queue for each run, which every send goes through.

### 7. A done run's fixes go to a new run with its name (`engineer-7`)

- **What the person sees:** the new run's inbox item says `1 decision to send`, and sending it gives the new run's worker the old run's comment.
- **Events:** a comment waits on run `fix-anchors`; `heelr run done`; a new run takes the name for other work; the engineer finishes the old review.
- **Code:** `fixes.rs:433` `open_run` asks `run::done_at` by name, and a new start with that name makes it `None` (`run.rs:617`). `inbox.rs:721` `note_unsent` matches by name too.
- **Promise broken:** `docs/drover.md:134`, "A submission the engineer makes after that writes its file and goes to no worker", and of a submission that waits, "a new run that takes the name doesn't get it".
- **Likelihood:** rare. It needs a reused name and an old worktree that's still there.
- **Harm:** medium. The worker is sent work in another folder.
- **Smallest fix:** compare the delivery's time with the name's last start.
- **Explicit state:** give each run an id that isn't its name.

### 6. A verdict can be lost when its id is used twice (`engineer-6`)

- **What the person sees:** the drover never hears that they sent the round, and the run stays as it was in the inbox.
- **Events:** S1 fails to send, and its record stays in `inbox.jsonl`; the watcher reads it; the engineer sends again, which takes the id S1; the watcher records the first S1 as told, and that takes out both.
- **Code:** `verdicts.rs:91-95` matches by worktree and id. `announce` (`verdicts.rs:167`) also checks the time, and `told` doesn't.
- **Promise broken:** `verdicts.rs:81`, "The verdicts in the space that the watcher hasn't made news of".
- **Likelihood:** very rare. The second send has to land between the watcher's read and its write. The test runs the watcher's own calls in that order and does not race two processes.
- **Smallest fix:** record and match the verdict's time as well.
- **Explicit state:** never use a submission's id again.

## Every machine

| Name | Where | States, and who moves them | Verdict |
| --- | --- | --- | --- |
| A thread | `threads.rs:151-282` | 8 bools and 5 Options, read in order into 5 groups. The engineer, the drover, the worker, and submissions each move it | BUG 1. Worth an enum |
| A submission on its way | `submit.rs:183-318`, `inbox.jsonl` | recorded, held, sent, taken out, ended. The command and the watcher move it | BUGS 4 and 5. Worth one queue and one owner |
| A question on its way | `ask.rs:113` | recorded, sent, taken out | BUG 5, by reading: it's the same call |
| A verdict to tell | `verdicts.rs:44-100` | decided, told | BUG 6. Fine once the time is matched |
| What a run shows as | `inbox.rs:265-474` | an ordered chain over status, last news, approval, late finding, and delivery | BUG 3. Worth keeping the round |
| A run's last news, through a turn | `watch/tracker.rs`, read by `inbox.rs` and `status.rs:319` | one record for the review's phase and the worker's turn | BUG 2. Worth two records |
| Which run a review belongs to | `fixes.rs:422-438`, `unsent.rs:175`, `inbox.rs:721` | open, done, reused, worked out by name | BUG 7 |
| A decision that waits | `decisions.rs:63-79`, `104` | none, waits, sent. A later one replaces it | SOUND: removed and added under one lock, and `threads.rs` agrees |
| A decision the drover relays | `decisions/relay.rs:250-326` | waits, passed on, failed send, stands | SOUND: `held` covers a blocked worker, and an answer stops a take-back |
| A comment | `comments.rs:346-440` | pending, sent, asked, removed | SOUND: `pending` refuses the rest |
| An answer read | `threads.rs:180`, `decisions.rs:153` | unopened, opened | SOUND: the pane names the answer it drew |
| The finish list | `finish.rs:230-318` | send, approve, nothing left | SOUND for threads: the stamp is checked under the lock. It doesn't cover a delivery (bug 3) |
| Is the change owed | `reviewing/debt.rs`, used by approve, status, and inbox | waits, claimed, settled | SOUND apart from bug 1's input |
| What isn't sent | `unsent.rs:156` | reads `threads.rs` | SOUND apart from bug 7 |
| A delivery with no review | `inbox/unopened.rs:55` | watcher, worker, up, engineer | Known: #225 |
| Where work found its worker | `reach.rs` | reached, ended by later work | SOUND by reading |
| A diff's files | `diff.rs` | held, too large, whole | SOUND: worked out afresh on each call |
| `status --all` and `inbox --all` | `status/all.rs`, `inbox/all.rs` | read, unread, left out | SOUND: both use `of_gathered` |

## Suspects not proven

- **The thread and the debt can disagree.** A worker that answers `fixed` to an earlier request while a newer submission is held leaves the thread `fixed` and settled, while `reviewing/debt.rs:153` still says the change is owed. Read, not tested. The approval is still refused, so the harm is a wrong word in the list.
- **"Ended its turn with C1 not fixed" for a change it never got.** With no watcher or in a pause, a held submission counts as owed and the worker as having stopped short of it. Read, not tested.
- **A reply of `--fixed` closes an open question.** `asking` goes false on any reply. The docs don't say which is meant.
- **A command that ends between the log and `hc`.** S1 would stand with no line sent. The window is about 0.1 seconds. Tried with Ctrl+C on the real `hc` while the line was held, and the line still arrived.

## Known issues met

- #241, a change asked for in a comment isn't owed: fixed. `reviewing/debt.rs` has a test.
- #241, a finding with no verifier's answer, and a delivery that began before the findings went: both have tests now.
- #225 F47, F48, F50: not tested here. Bug 3 is near F50 and isn't the same: there the news is replaced, and here it's right and hidden.

## Not read

- `reviewing/advance.rs`, `turn.rs`, `retry.rs`, `resume.rs`, and `delivery.rs`, other than their tests' fixtures.
- The test modules of my files, other than the parts I built on.
- `docs/review.md` and `docs/review-surface.md` in full: read the opening parts and the sections on asking, deciding, finishing, and the inbox.
- The mod's code, other than its time limits and its header's status.
