# Area `review`: implicit state machines (heelr c223404)

Paths are under `crates/heelr/src` unless they start with `docs/`. Eight bugs proven. Each `review-<n>.patch` adds one failing test, applies alone to c223404, and `review-<n>.out` has the command and the failure. `review-real.sh` runs the real binaries, a real `hc` 0.1.23 core, and `heelr demo --fake`, with the verifier's program swapped: `review-real-<mode>.out`.

    review-real.sh <folder with heelr and heelr-fake-agent> <repo>/templates control|exits|errors|early

## The one cause behind bugs 1, 2, 4, 6, and 8

A review agent has seven real states: starting, idle before its task, working, blocked or in error, turn ended, done, gone. No type holds them. Three places each work out a part:

- `reviewing/agents.rs:48` `Turn {Waiting, Working, Ended}`, kept from events. It drops `error`, `blocked`, a cleared status, and `finished` without a word (`:113-134`, `:211`).
- `reviewing/advance.rs:184,197,251,1049`: "a live terminal with the label" means the agent still reads or judges.
- A file, `round-<n>.<name>.md`, means "was started", and `done` and votes are in `threads.jsonl`.

And `Advanced::Done { closed: None }` (`advance.rs:139-146`) means two things: "nothing is owed" and "I trust an event to come". `advance.rs:420` returns it straight after starting agents, and `:239-249` while a verifier judges, so the watcher drops the review from `owed` and no heartbeat (`watch.rs:1449`) looks at it again. If the event never comes, the run's last news stays `reviewing`, the inbox leaves it out (`inbox.rs:317`, `:345`), and only a restarted watcher finds out.

**Explicit fix for all five:** one `ReviewAgent` state worked out by one function from the terminal, the record, and the brief, with every state matched; and a third outcome, `Advanced::Awaiting(agents)`, that stays in `owed` until each named agent is done, stopped, or gone.
**Smallest fix for 1 and 6:** return `Waiting { delivered: None }` while an agent the round started hasn't finished. The heartbeat's `close()` already gives the right news.

## Proven bugs

### 1. A verifier or reviewer that crashes leaves the review waiting for good, and nobody is told

- **What the person sees:** the run says "under review" for ever. It's in no inbox, and its findings reach neither the worker nor the engineer.
- **Events:** delivery; reviewers finish; the verifier starts; its program exits (a crash, an out-of-memory kill, a closed tab) before its turn ends; heartbeats go by.
- **Path:** `advance.rs:204-226` starts it, `:243` gives no `closed`, `Done` drops the review from `owed`; `agents.rs:130-135` forgets the terminal on `Finished`; `watch/tracker.rs:854` follows workers alone.
- **Promise:** docs/review.md:310 "A review also stops when nobody carries it on ... its reviewer's terminal went before `heelr review done`"; `:311` "A review stops while a `should` or a `must` that no verifier judged waits for you".
- **Proof:** `review-1.patch`; real run `exits`: `beta`'s verifier has `exit_code: 1`, `beta`'s only news is `reviewing`, and the inbox doesn't list it 3 minutes later.
- **Reviewers too:** probed with a delivery whose reviewers all end before one finishes: only `reviewing`, and a second watcher at once says "the security reviewer of round 1 ended before it finished". When another reviewer has already finished, the review is in `owed` and the heartbeat does report it.
- **Likely:** occasional. **Harm:** high, silent. Probably the answer to the last open question of #84 (reviewers gone after `hc server stop`), which isn't tested here. Not in #225.

### 2. A reviewer or verifier that reports an error, or is blocked, holds the review, and nobody is told

- **What the person sees:** the same silent "under review", with an agent sitting on an error or a dialog in a terminal nothing points to.
- **Events:** the agent works, then reports `error` or `blocked`; no turn end is ever told.
- **Path:** `agents.rs:211` returns false for both, so `advance` never runs. In a review that's still owed, `advance.rs:251-264` counts the terminal as reading at every heartbeat. `tracker.rs` and `inbox.rs:317` skip an agent with no `heelr.run`.
- **Promise:** `reviewing/stuck.rs:31-32` "A reviewer whose agent is blocked or reports an error does neither, and the news of it is the engineer's." No code makes that news. docs/review.md:278 repeats the first half only.
- **Proof:** `review-2.patch` (both states, a reviewer); real run `errors`: `beta`'s verifier is `live`, status `error`, no news, no inbox item.
- **Likely:** occasional; an API or limit error in one review often hits all its agents at once. How often Claude Code reports `error` or `blocked` in a reviewer wasn't measured. **Harm:** high, silent. A watcher restart doesn't help, because the terminal is still live.
- **Smallest fix:** make `review-stopped` news of an agent in `error` or `blocked`, once, through `stuck::of_round`, and give verifiers the same.

### 3. Raising `review.rounds` after a review stopped hides the finding it stopped for

- **What the person sees:** the review stops with "round 3 still has 1 finding to fix". The engineer raises `review.rounds`. The finding now reads "the worker has it to fix" and the pane says "nothing for you to decide". The worker was never told of it.
- **Events:** rounds 1 and 2 go back; round 3's F3 is confirmed and kept for the engineer; `review.rounds` goes from 3 to 5; anyone reads the review.
- **Path:** `fixes.md` is written both for findings that went (`fixes.rs:110`) and for ones kept (`fixes.rs:324`). Which it was is worked out again at each read, from today's setting: `advance.rs:753` `ran_out`, `:779-804` `handed_back`. After the change F3 counts as handed back, `hand_back` skips it as already written (`:606-613`), and `threads.rs:244` calls it owed. `.handed` is a second record that says it never went, and `debt.rs` reads that one, so the two disagree.
- **Promise:** docs/review.md:302 "sends the worker nothing ... `needs you`"; `:301` "Findings a stopped review kept for the engineer don't count, because no worker has them".
- **Proof:** `review-3.patch`: `(Waiting, "the worker has it to fix")` with 0 lines sent for round 3. A probe of `finish::read`: "1 for you to decide" became "nothing for you to decide". One guard is left: the finish list still warns "F3 is confirmed and not decided".
- **Likely:** occasional: it's the natural answer to that news, and docs/settings.md:27 uses 3 to 5 as its example. Lowering the setting has the mirror fault, read and not tested. **Harm:** high: a confirmed `must` drops out of what to decide, and nobody has it.
- **Smallest fix:** in `handed_back`, take the ids from `.handed` when the round has that file, or was written after the file existed. **Explicit:** record on each finding `Handed(at)` or `Kept(at)` when it's decided, and never derive it from a setting.

### 4. A worker that delivers again wipes the news that a reviewer is stuck

- **What the person sees:** "needs you: the reviewer ended its turn without `heelr review done`" disappears from the inbox when the worker delivers, and the new work is never reviewed.
- **Events:** a reviewer ends its turn with no `done`; `review-stopped`; the worker delivers changed work; the news is `reviewing`; the reviewer's idle terminal holds the round up; heartbeats go by.
- **Path:** `agents.rs:209` tells a turn's end once; `advance.rs:251-264` counts the idle terminal as reading, prints "still reads round 1", which is false, and waits. `stuck::of_round` is asked only from `turn_ended`, never from `of_run` or `retry`.
- **Promise:** docs/review.md:278 "so the inbox lists the run as `needs you`". Holding the delivery is chosen (`:276`, `:277`); losing the news isn't.
- **Proof:** `review-4.patch`: one agent launched, last news `reviewing`. A watcher that restarts should tell the end again, by `agents.rs:166-168`; not tested.
- **Likely:** occasional. **Harm:** medium to high, silent.
- **Smallest fix:** when `advance` waits on reviewers and none still reads by `stuck::of_round`, give its news again.

### 5. A verifier that can never start is said only in the watcher's log

- **What the person sees:** the run stays "under review" with its findings unjudged. The reason, such as a refused `models.verifier` or a missing template, is in `watch.jsonl` alone.
- **Path:** `verifier::judge` fails before it writes a brief (`verifier.rs:140-144`); `advance.rs:75-97` `not_begun` gives news only when no reviewer was started, so `stuck` is `None` at every heartbeat.
- **Promise:** docs/review.md:321 "A review that can't start for a minute is news"; #225's rule "every run that isn't done is in the inbox, or something running will put it there".
- **Proof:** `review-5.patch`: ten heartbeats, a minute apart, and only `reviewing`.
- **Known?** The verifier's side of F18 in #225, which names reviewers alone. F18 itself still looks open: same `not_begun` check, read and not run. By reading, findings that can't go to a worker `hc` can't start have the same gap.
- **Likely:** rare to occasional (a wrong setting hits every review). **Harm:** medium to high.
- **Smallest fix:** `not_begun` returns news for any step that has failed for a minute, naming the step.

### 6. When `hc kill` fails on a finished verifier, its confirmed findings never go to the worker

- **Path:** `turn.rs:162-167` logs the failure and goes on; `advance.rs:197` sees the live terminal as judging; `hand_back` is skipped and the step is `Done`, so nothing tries again. For a reviewer the review stays owed and "still reads" for ever.
- **Promise:** docs/review.md:280 "Confirmed findings go back to the run's worker"; `:323` "What a review owes is tried again".
- **Proof:** `review-6.patch`: after "1 confirmed ... couldn't end terminal t6", `owed` is `None` and no line is sent.
- **Likely:** rare (a call past its 30 seconds, a core that's restarting). **Harm:** high when it happens, silent.
- **Smallest fix:** the shared one, and kill a done agent again at the heartbeat.

### 7. Asking for more verifiers reopens findings that already have a verdict

- **What the person sees:** F1 is confirmed. The engineer raises `review.verifiers` to 3 and runs `heelr review verify` for F2, which has no vote. F1 turns back to "not verified" and is judged again. A finding the worker has, or has fixed, can end up rejected.
- **Path:** `verifier.rs:146` records the new count for the whole round before it lists what waits, and `findings.rs:756` judges every finding against the round's latest count.
- **Promise:** `findings.rs:370-371` "so a setting that changes later doesn't judge the round again"; the test `start_leaves_out_a_finding_that_already_has_its_verdict`.
- **Proof:** `review-7.patch`: `Unverified`, expected `Confirmed`.
- **Likely:** rare. **Harm:** low to medium.
- **Smallest fix:** keep the count that applied when a finding got its votes, or keep the round's count once any finding has a verdict.

### 8. A verifier that ends a turn before its task arrives is killed as it judges

- **What the person sees:** "no verifier judged F1 and F2", though the verifier was working on them.
- **Events:** the verifier reports `working`, then `idle`, at start-up; `hc` sends its task; it works; the watcher, which was held in `hc run` meanwhile, reads the queued `idle`.
- **Path:** `agents.rs:208-210` calls the `idle` a turn's end; `turn.rs:162` ends the terminal without asking whether it works now. The same lag sits in `agents.rs:120-124`: an old `idle` event is judged with `hc`'s turn count of now.
- **Promise:** `stuck.rs:33` "an agent can end a turn before its task arrives". `untasked.rs:49` handles it for a task that wasn't sent, and `stuck.rs` for other reviewers. `agents.rs` doesn't.
- **Proof:** `review-8.patch`; real run `early`: both verifiers `killed` seconds after they start, each with 15 seconds of work left, and both reviews stop.
- **Likely:** unknown. It rests on the repo's own statement that agents do this; not seen here with real Claude Code. A reviewer gets false "ended its turn" news in place of the kill. **Harm:** medium: it's told, but costs a round.
- **Smallest fix:** before it acts on an end, ask `hc` whether the agent works now. **Explicit:** keep the turn at which the task went, as `Untasked.turn` does.

## Every machine

| # | Machine | Where its state lives | States, and who moves it | Illegal or unhandled | Verdict | Make explicit? |
| --- | --- | --- | --- | --- | --- | --- |
| A | Reviewer's life | label + live terminal, `round-n.<name>.md`, `Entry::Done`, `agents.rs:48`, `.untasked` | starting, waiting, working, ended, done, gone; `advance`, `turn_ended`, the reviewer | error, blocked, gone, and stuck with a new delivery have no move | BUG PROVEN 1, 2, 4 | Yes, first |
| B | Verifier's life | label + live terminal, `round-n.verifier.md`, votes | as A; `judge`, `turn_ended` | gone, error, kill failed, early turn, can't start | BUG PROVEN 1, 2, 5, 6, 8 | Yes, with A |
| C | What the watcher owes a review | `Advanced`, `Said`, `Owing` in memory (`watch.rs:404`) | owed, not owed | `Done{closed: None}` means both "nothing to do" and "waiting on an event" | BUG PROVEN 1, 6 | Yes: a third outcome |
| D | A finding's way to the worker | `fixes.md`, `.handed`, `.unstarted`, `.left`, submissions, `review.rounds` | found, confirmed, kept, handed, taken, answered | kept against handed is derived from a setting | BUG PROVEN 3 | Yes: record kept or handed |
| E | Finding's verdict | votes + `verifiers` record, `findings.rs:669` | unverified, confirmed, pre-existing, rejected, can't tell | a settled verdict can go back | BUG PROVEN 7 | A guard is enough; `Verdict` is an enum already |
| F | Hand-back's line | `.unstarted`, `unstarted.rs:61` `Look` | expected, waiting, taken, not taken; `hand_back` alone | none found | SOUND: written before the line, undone on failure, crash tests in `debt.rs:276-350` | No, a good model for A |
| G | Agent whose task wasn't sent | `.untasked`: `typed`, `told`, `turn` | untyped, typed, told, went, gone | `typed` with no `turn` is patched up at a later look | SOUND: one owner, `untasked::retry` | An enum would replace three fields; low value |
| H | What the worker owes | `debt.rs:47` `Change`, from `.handed`, submissions, deliveries' `began` | waits, claimed, settled | none found | SOUND: one rule, one owner, asked by all | No |
| I | Round's opening | `<worktree>.jsonl`, the ref, `review.rs:604` | none, opened | a second opener | SOUND: number checked under the lock, ref before record | No |
| J | Round's end | `advance.rs:874` `close`, an ordered chain of nine checks | goes on, ready, stopped | the order carries meaning; `None` has four meanings | SOUND in what was read; fragile | Yes: return why it goes on |
| K | Clean rounds in a row | `advance.rs:500` | count from equal snapshots | `again` freezes the live work, not the last snapshot | SUSPECT | Pass the snapshot in |
| L | Round's reviewers | `.reviewers` | unkept, kept, added | reviewer turned off or refused | SOUND: kept once; `lacks_reviewer` | No |
| M | Thread | `threads.rs:151`, ten flags folded from the log | sending, waiting, decide, settled, marked | many flag combinations mean nothing | SOUND by its tests; read only where this area uses it | Worth an enum, later |
| N | Late confirmation after an approval | `late.rs:52`, latest round only | none, late | a later clean round hides it | KNOWN, #225's last case; still so by reading, not run | Look at each approved round |
| O | Held-back and included files | `.held-back`, `.included`, `Round.held_back` | latest record wins | none found | SOUND | No |
| P | Where the review stands | `standing.rs:48` `Facts` | derived for display, writes nothing | can differ from the news: with bug 1 the pane reports the finding no verifier judged while the inbox is empty | SOUND as a view | Feed it from A and B |

## Suspects not proven

- **A watcher that ends while `hc run` waits up to 60 seconds on an agent behind a dialog.** The brief says "started", no `.untasked` is written, and the agent is idle with 0 turns, so the next watcher would wait on it for ever. I tried the common form with a real core, `hc-client-ends.sh`: I killed `hc run` at 2 seconds and the core still delivered the task. So only a task that never goes, at the same moment, would do it. Rare.
- **A verifier left by a start that failed.** Reviewers are taken on again (docs/review.md:272), verifiers aren't: `advance.rs:200` says it "still judges" and stops owing. From the run above it normally still gets its task, finds no brief, and ends its turn, which recovers. Not tested.
- **`review.clean_rounds` at 2 (machine K):** a worker that edits after its delivery gets unfinished work frozen as "the same work". Read, not tested.
- **A finding recorded after `heelr review done`:** a heartbeat can start the verifiers first (`advance.rs:198` runs before the check at `:251`), so nobody judges it. The review stops and says so, so I count it as sound.

## Known issues met

- #241: these look fixed, by their code and tests, which I read and didn't run: a delivery whose checks were already running, a watcher that ends as it sends findings, a change asked for in a comment, and a worker that claims a fix and changes nothing.
- docs/review.md's "Not built yet" item on a watcher that stops between a review's last step and its news looks out of date: `resume.rs:39` owes each open review again.
