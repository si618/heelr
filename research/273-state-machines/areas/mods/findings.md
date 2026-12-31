# Area `mods`: implicit state machines in the Herdr mods

Commit c223404. Nothing here ran in the real Herdr app. Every proof loads the repository's real `main.js` in Node 22 against a stub of the app, in `harness/`, and plays what a person does.

- **Run one:** `cd areas/mods && MODS=<checkout>/mods node --test mods-<n>.test.mjs`. The output on c223404 is in `mods-<n>.out`.
- **What the stub takes from the app's typings** (`herdr.d.ts`, `gpui-kit.d.ts` at c915328): `shared()` is "persisted", a hidden tab isn't closed, a closed copy's calls never carry on, `exec` rejects when it can't start. That `exec` also rejects at its time limit, with `took longer than … and was stopped`, comes from what `ranOut` (heelr-review) and `triesNext` (heelr-clean) match. `cx.notify()` throws in a render (docs/findings.md:88).
- **Controls:** 1, 2, 3, and 5 each hold a case that passes on c223404. On a scratch copy with the small fixes named below, every test of 1 to 5, 7, and 9 passes, and the first of 6. I didn't try fixes for 8 and the second of 6.

## The machines

| Machine | Where | Verdict | One line |
| --- | --- | --- | --- |
| Panel: a label command and its result | heelr/main.js:165, 218, 478-487, 828 | BUG PROVEN (3) | One `busy` and one `said` for every space |
| Popup under the button: shut, waiting, open, held | heelr/main.js:384-420, logic.js:1375, heelr-menu/main.js:234 | BUG PROVEN (2) | "Open" is a stored id that only the popup's own `close()` clears |
| Space Station: open, asking | heelr/main.js:312, 435, 446 | BUG PROVEN (2) | The same stored id |
| A CLI call: can't start, ran out of time, answered | five copies of `heelr()` | BUG PROVEN (1) | The menu's copy takes "ran out of time" for "can't start" |
| Viewed marks: this tab's copy and the storage's | heelr-review/main.js:842, 1172-1183 | BUG PROVEN (4) | Read once, written whole, so the last tab wins |
| Prism: untried, trying, slow, coloured | heelr-review/main.js:1035-1085 | BUG PROVEN (5) | "Trying" is stored as "slow", and closing the tab leaves it so |
| Settings: a change shown, sent, refused | heelr-settings/main.js:131-160 | BUG PROVEN (6) | One `error` for a queue of calls |
| Lines asked for in a round | heelr-review/main.js:816-836 | BUG PROVEN (7) | Reset when `round` changes, but "latest" stays `null` as round 2 opens |
| Debug: what a match marked | heelr-debug/main.js:431, 956 | BUG PROVEN (8) | The mark is a row's number, and news arrives at the top |
| New Space: the folder and what heelr said of it | heelr-menu/forms.js:266-300 | BUG PROVEN (9) | The answer is compared with the folder last asked about, not the one typed |
| Panel: the label's menu, open or shut | heelr/main.js:162, 865 | SUSPECT | `labelOpen` isn't tied to a space |
| Review: the key that's down | heelr-review/main.js:473, 3700-3705 | SUSPECT | No time limit, where the menu has one |
| Panel: status calls | heelr/logic.js `beginCall`, `endCall`, `askNow` | SOUND | One ticket for each space, and a stale one is dropped |
| Panel: `done` news acted on | heelr/main.js:220-236 | SOUND | Read again and merged before each write |
| Pull request: asked, reading, opened, failed | heelr/pulls.js, heelr-menu/forms.js:1606-1640 | SOUND | One owner, a queue for the space, and the keys are cleared at a start |
| New Space: asked for, made, up | heelr-menu/forms.js:320-420 | SOUND | `asked` and `made` with `lateSpace`; exactly one match or none |
| Demo: unknown, none, running, starting, asking | heelr-menu/logic.js:1187, 1697 | SOUND | `demoPress` is one function of both facts |
| Down dialog: asking, running, ended | heelr-menu/main.js:872-990 | SOUND but for 1 | Buttons are off while busy |
| Clean up: list, remove, watch | heelr-clean/main.js:180-240 | SOUND | An explicit `Busy` type, and the list's stamp guards the removal |
| Review: the diff's calls | heelr-review/main.js:816-925 | SOUND | A key for what's shown and a call number |
| Review: the composer | heelr-review/main.js:1395-1995, logic.js `composerStep`, `leftOver` | SOUND | `placed` keeps the review and round it was opened in; text typed while sending is kept |
| Review: the finish list and its two presses | heelr-review/main.js:1888-1950, logic.js:856 | SOUND | The stamp goes to the CLI, and the first press names its list and reason |
| Review: the receipt line | logic.js:1538-1615 | SOUND | Worked out from the diff each time |
| Review: who has the keys | logic.js:3815 `keysStep` | SOUND | Explicit |
| Review: a drag, the split view's question, a removal's first click | heelr-review/main.js:1500-1650, 1735 | SOUND | Each is dropped with its round |
| Review: answers read | heelr-review/main.js:1798-1812 | SOUND | The CLI records nothing when a newer answer came |
| Review: a held file asked for, refused | heelr-review/main.js:893-905, 3881-3888 | SOUND | Asks again without the file |
| Review: a Markdown document being made | heelr-review/main.js:3909-3919 | SOUND in practice | See below |
| Debug: the search | heelr-debug/main.js:397-420 | SOUND | Compares the text with the answer's |

Worth making explicit: 1, 2, 3, and 4. The rest are fine with their small fix.

## Proven bugs, most worth fixing first

### 3. A command's result is lost, and shows in the wrong space, if you look at another space while it runs
- **What you see:** you press `Heelr Up`, look at another space, and come back. If it failed, nothing says so. Meanwhile the other space's label reads `heelr up…`, its menu is gone for as long as the command runs, and the first space's error flashes there.
- **Events:** `Heelr Up` in contoso → show fabrikam → `heelr up` exits 1 → show contoso.
- **Path:** heelr/main.js:478 sets one `busy` for the panel. :828 and the check before the popover draw it in any space. :485 sets `said`, then `refresh` asks about the shown space, and :218 drops `said` because that space isn't `saidOf`.
- **Promise:** DESIGN.md:16, "A busy view says so where the action was taken." docs/dock.md:168, "A command that failed shows why". :169 drops a result when you move on "because it says nothing of that one". It doesn't say that a result which arrives after you moved on is never shown.
- **Likely:** occasional to common. `heelr up` "can take up to two minutes" (dock.md:160), and a person works in several spaces. **Harm:** medium: a space you think is up isn't, and a `warning:` about an unsent task is lost too.
- **Smallest fix:** keep `{ busy, said, of }` in a map by space id. **Explicit:** a type `Ran = running | said`, held for each space.

### 2. The popup never opens again after the app goes down with it open
- **What you see:** resting the pointer on the Heelr button does nothing, for good. The popup is the way to Space Station, New Space, Review a pull request, Run Demo, Doctor, and Help.
- **Events:** the popup is open → the app crashes, is killed, or the machine loses power → start the app → rest the pointer on the button.
- **Path:** heelr/main.js:404 stores the overlay's id in a shared value. Only `close()` in heelr-menu/main.js:234 clears it. `initSignal` clears the pull request's two values (:298-299), and not `heelr-menu-open` or `heelr-station-open`. `menuStep` then sees `open` and has nothing to do, or closes an overlay that isn't there.
- **Promise:** docs/dock.md, "Resting the pointer on it opens a popup under it, after a quarter of a second".
- **Space Station:** left open the same way, `heelr status --all` runs on every machine every 5 seconds with the dialog closed (12 times in the test's minute), until it's next opened and closed. dock.md says it runs "while it's open".
- **Likely:** rare for the popup, which closes 0.4 seconds after the pointer leaves, and more likely for Space Station, which people leave open. The typings say that at a normal quit "other commands may not run", so a normal quit might leave it too. Not tried. **Harm:** high for the popup, since nothing in the app clears it.
- **Not known:** how soon the app writes a shared value to disk.
- **Smallest fix:** clear both in `initSignal`, two lines. **Explicit:** keep "open" in the signal's memory, and share only what other mods read.

### 4. Two review tabs of one review lose each other's `Viewed` marks
- **What you see:** files you ticked are unticked when you open the review again, and one tab doesn't show the other's ticks.
- **Events:** the palette's "Heelr: review this space's worktree" twice, which opens a tab each time (heelr-review/mod.json) → tick a file in one → tick another in the other → close both → open again.
- **Path:** heelr-review/main.js:842 reads the storage once for each review, and :1175-1182 writes this tab's whole copy.
- **Promise:** docs/review-surface.md:35, "so they outlast the tab and a reload of the mod". The panel's `done` record has the guard this lacks: "Each copy reads it again before it acts" (:10).
- **Likely:** occasional. A run's own review has one tab, but the palette's doesn't. **Harm:** low to medium: you read files again. The list of slow files has the same shape, for every review at once (`SLOW_KEY`).
- **Smallest fix:** read the storage again in `setViewed`, and in `keepSlow`. **Explicit:** one function that reads, changes, and writes.

### 1. The menu's dialogs run a command again when it runs out of time
- **What you see:** `End the demo` takes over a minute, and the dialog says `no demo runs on this machine` in place of what `heelr demo end` had to say. `Heelr Down` runs `heelr down` twice, for up to two minutes, and shows the second's answer.
- **Path:** heelr-menu/main.js:256-272 tries `.local/bin/heelr` after any rejection. The panel (heelr/main.js:262), Clean up (`triesNext`), and the review pane (`ranOut`) each stop there.
- **Promise:** none names the menu. docs/review-surface.md:156 says of the review pane that such a command "isn't run again under the CLI's other path, because it might have done its work", and heelr/main.js:261 says the same.
- **Likely:** rare: a slow machine, or `heelr down` waiting on the lock of a `heelr up`. `heelr demo` gives up at 8 minutes on purpose, before the app's 10, so a start isn't likely to meet it. **Harm:** low to medium. Heelr Settings and Heelr Debug do the same, which only doubles the wait.
- **Smallest fix:** `if (ranOut(error)) break;`. **Explicit:** a result with `ran-out` as its own case.

### 7. The lines you opened in one round show in the next
- **What you see:** you open a gap in round 1. When round 2 arrives, the same line numbers show there, 20 to 40 lines that have nothing to do with its changes.
- **Path:** heelr-review/main.js:816-836 resets `view` when its key changes. The key holds `this.round`, which is `null` for the latest, so it's the same as round 2 opens.
- **Promise:** heelr-review/main.js:834, "Another round counts its lines anew". Choosing a round by hand does reset it.
- **Likely:** common: any gap opened, then a new delivery. **Harm:** cosmetic.
- **Smallest fix:** reset `shown` and `caps` where `dragAfter` compares the rounds (:909). **Explicit:** key the view by `diff.round`.

### 9. New Space marks a good folder with what heelr said of the last one
- **What you see:** you fix a mistyped folder before heelr answers, and the new folder shows the old one's error and a red triangle until the keyboard leaves the box.
- **Path:** heelr-menu/forms.js:280 compares with `readFolder`, the folder last asked about, not the one in the box.
- **Promise:** heelr-menu/logic.js:1070, "What `heelr` said of the folder or refused is marked until its value changes."
- **Likely:** rare here, more likely on a remote machine. **Harm:** low: `Start` still works.
- **Smallest fix:** compare with `form.folder` too.

### 8. Heelr Debug's mark moves to other news
- **What you see:** you click a match, and at the next refresh the mark is on another row.
- **Path:** heelr-debug/main.js:431 keeps `news-<row number>`, and news comes newest first every 5 seconds.
- **Promise:** docs/debug.md:49, "opens its section at that item, scrolled to it and marked".
- **Likely:** occasional, in a busy space. **Harm:** low. Logs have the same shape.
- **Smallest fix:** key the row by its run and time.

### 6. Heelr Settings can lose why a change wasn't made, or show it as made
- **What you see:** two quick clicks while the machine doesn't answer: the first switch goes back and nothing says why. With no answer at all, the switch stays on beside the error, though the file never held it.
- **Path:** heelr-settings/main.js:150 sets `error` to the last call's, so a good second call wipes the first's. :152 keeps the switch as `applied` set it when the file can't be read again.
- **Promise:** docs/settings.md:49, "When `heelr` refuses a change, the mod shows why and asks for the settings again."
- **Likely:** rare: a connection that drops. **Harm:** low.
- **Smallest fix:** keep the first refusal until the queue is empty, and take the change back when the file can't be read.

### 5. Closing a review as Prism colours its file marks the file as too slow
- **What you see:** the file is never coloured by Prism again until a round changes it. A language the mod's own lexer doesn't know, such as Python, stays one colour.
- **Path:** heelr-review/main.js:1052 stores the file as slow before the first job, :1071 takes it off after the last, and the mod has no `close()`.
- **Promise:** docs/review-surface.md:85, only a file "after a job of its that took over 250 ms or that the app stopped".
- **Likely:** rare: the window is 20 to 75 ms for most files, each time a file is shown. **Harm:** low.
- **Smallest fix:** a `close()` that takes the mark off when no job is running. **Explicit:** store `trying` and `slow` apart.

## Suspects, not proven
- **The label's menu opens by itself in another space.** With the menu open, a change of space by a key leaves `labelOpen` true, and the harness then draws the menu again with the new space's items. The real popover might close itself first, which a stub can't say.
- **A key swallowed in the review pane.** heelr-review/main.js:3704 has no time limit on the key that's down, so a key-up that goes to another window would make the next press count as held. The menu has a 1 second limit for this (docs/dock.md, "Letter keys"). I found no key in the pane that itself moves the focus away.
- **A Markdown document stuck on `Getting the document ready`.** If the app stopped the task that makes one, `docOf` would never clear. I ran `renderedDoc` in QuickJS built for WebAssembly, whose Prism times match the app's table: 7,000 lines took 56 ms of the 500 a task has. So it isn't reached in practice.

## Checked, and chosen on purpose
- A move to another space discards the composer's text, in the palette's review too: docs/review-surface.md:153 and 174.
- A space's last tab stays open when its run is done: docs/review-surface.md:10.

## Not read in full
- `heelr-review/logic.js` (5,235 lines): only the functions the machines above use. The laying out, colouring, and wording functions weren't read.
- The parts of `heelr-review/main.js` and `heelr-debug/main.js` that only draw rows, the drawing half of `heelr-menu/station.js`, and `card.js`.
- `mods/types/heelr.d.ts`, `PLAN.md`, and `DESIGN.md`: searched, not read through.
