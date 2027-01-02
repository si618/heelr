---
name: test-heelr-demo
description: Test Heelr's demo from start to finish in a hidden sample window, with fake agents and real clicks and keys, then report the faults with a shot of each. Covers reviews, decisions, stopped reviews, interruptions, each dialog, light and dark, the keyboard alone, several spaces, and a large change. Use when the engineer asks to test the demo or the app's views, before a release, or after a large change to the mods or to reviews.
compatibility: Needs Linux, Weston, the Herdr app, hc, just, Node, git, and the Rust toolchain. It needs no model.
---

# Test Heelr's demo

Use the demo as the engineer would, compare what you see with each checklist, and report what differs. Change no code and open no issue before the engineer has seen your list. A full pass takes under 30 minutes.

## Never

- **Never run `hc`, `heelr`, or `herdr-app` directly.** Run each through `sample.mjs run`, which gives it the sample's environment, so it can't reach a real space or the engineer's app.
- **Never start a real agent.** Leave `Run Demo` on fake agents.
- **Never click `Browse…` in New Space,** or anything that shows a file in its folder. Those open on the engineer's desktop.
- **Never stop a program by its name.** `sample.mjs end` stops what the sample started. When it fails, don't delete the folder: say so, because the folder holds what `end` needs.

## Set up

Run everything from the repository's root. Use a new folder with a short path, and give it to every command:

```sh
S=.agents/skills/test-heelr-demo/scripts F=/tmp/heelr-demo-test
node $S/sample.mjs start $F       # the window, maximised, with the Heelr and Reavr buttons in its tab bar
node $S/sample.mjs demo $F        # a fake demo whose drover is held, so both runs stay ready for you
node $S/sample.mjs wait $F        # until both runs are ready, about 40 seconds after `demo`
node $S/sample.mjs shot $F ready  # prints the path of the shot, and any error the app reports
node $S/window.mjs $F click 1541 178
node $S/window.mjs $F key n
node $S/sample.mjs end $F         # always, also after a failure
```

Run either script with no arguments for its other commands. [docs/testing.md: A sample window](../../../docs/testing.md#a-sample-window) says how the window behaves.

- **Read the whole shot.** The review says what an action did at its foot, and the panel says it at the right. Take a click's place from the latest shot, because rows move.
- **Take a shot after each decision, and after you open a dialog,** before the next key or text. A key sent sooner goes to the view that was there.
- **Give the review the keys** with a click on an empty part of its header. A click on a line of code opens a comment.
- **`run -- heelr status --space <space>` doesn't say that a run is ready.** `news` and `wait` do. The demo's space is `heelr-demo-fake`.
- **Open a dialog** with `hover` on `Heelr` in the tab bar, then a click in the popup under it. The panel's foot has `Heelr Debug` and `Heelr Settings`.

Do setup that takes time while you look at something else: `lab` runs beside a demo.

## 1. Nothing left to fix

Run `demo $F --live`, so the drover goes on by itself, and take a shot about every 10 seconds.

- [ ] The panel shows both workers' progress, then their reviewers, then `ready` with a `Review` link.
- [ ] The drover sends each run back once, approves each, and ends `alpha`. `news` ends with `approved` for both and `done` for `alpha`.
- [ ] At the end the panel says `Nothing to do`, and `beta` is its one worker.

## 2. Findings

Run `demo` and `wait`, then click `Review` on `alpha`.

- [ ] The header says what waits, and `F2` is under `To decide`. `F3` is under `Marked fixed by the worker`.
- [ ] `n` marks `F2`. `f` decides it, and `Finish review` counts 1. The mark stays, because no other thread is left to decide. `u` takes it back.
- [ ] `l` leaves `F2` instead. A click on `Don't raise this kind again in this run` ticks it, and the finding's words show under it, with `Edit` beside the tick. Another click takes the tick off.
- [ ] `f` again, then `Edit note`, type a note, and `Ctrl+Enter`: the note is in the thread.
- [ ] `a` on `F3`, type a question, `Ctrl+Enter`: the thread waits with a spinner, then shows the fake agent's apology.
- [ ] Drag over three lines of `alpha.txt`, type, and `Ctrl+Enter`: a comment stands under the last line, and in the list.
- [ ] `Finish review` lists `F2` and the comment under `For the worker`, and `F3` under `Not included`. Close it with `Esc`, and open it again.
- [ ] A click on the run's name shows `Overview`, with the run's brief under `Brief`, and the findings and comments under that. The name's hint is then `Go back`, and a second click goes back to the same line of the file, the document, or `Overview`, with the brief as `Brief` had it. It's the same line after `s` or `h` in the preview, and in a file whose lines a large round leaves out until you open it. A Markdown file's source keeps its line too when you press `s` or `h` while its document shows. From far down the comments on `Overview`, `h` in the preview keeps the comment at the top. `n`, a file, `Overview`, and another round each end the preview, and leave the brief as `Brief` had it. `b` in a preview hides the brief for good.
- [ ] `Ctrl+Enter` sends. The pane shows round 3 by itself, `wait` says `ready`, and `F2` and the comment are settled.

## 3. Decisions the drover records, and an approval

A fake demo's drover counts as the engineer, so record the decision in a lab:

```sh
node $S/sample.mjs lab $F lab-1 --finds --rounds 1
node $S/sample.mjs run $F --drover lab-1 --in lab-1 -- heelr review decide F1 --leave --note 'leave it, the caller checks'
```

- [ ] In `lab-1`, the thread says `The drover recorded Leave it, quoting you`, and its chip says `drover`.
- [ ] As the drover, `heelr review approve --seen 0 --space lab-1` is refused as the engineer's.
- [ ] In the demo, approve `alpha` with `F3` undecided. The list warns that `F3` isn't decided, the header then says `Approved`, and `alpha` leaves the inbox.

## 4. A stopped review

Run `demo`. Before the first round starts, about 20 seconds later, put a file named `.env` and one over 1 MiB in `$F/state/heelr/demo/alpha`. When `run -- heelr status --space heelr-demo-fake` lists `alpha`'s adversarial reviewer, end it with `run -- hc kill <its address>`. Then `wait`.

- [ ] `alpha` says `needs you`, that the reviewer ended before it finished, and names both files and why each is held back.
- [ ] After 30 seconds, the review's header says that the reviewer ended before it finished, and to send a fix or approve. The foot names the files, and `beta` still gets to `ready`.
- [ ] **No verifier judged it:** `lab $F lab-3 --unverified` ends as `review-stopped`, and never `ready`. The panel says `no verifier judged F1`. After 30 seconds, the header says `1 for you to decide, because no verifier judged it`.
- [ ] **The same with no rounds left:** a lab with `--finds --unverified --rounds 1`. The header says `2 for you to decide, 1 of them because no verifier judged it`. After `Leave it` on `F1`, the run still says `needs you`, and `Finish review` warns that `F2` is not verified yet.
- [ ] **Settled in an earlier round:** a lab with `--finds --unverified --rounds 2`. Leave `F2` and approve. `Overview` then says `Settled: 2 in round 1`.
- [ ] **No rounds left:** a new lab with `--finds --rounds 1` ends as `review-stopped`. The panel, the review, and `heelr status` agree on what's yours to decide. `Fix it` and `Ctrl+Enter` in the finish list start another round, whose reviewers then wait, because no script plays them.

## 5. Interruptions

Use `lab-1`, and take a shot after each command.

- [ ] `heelr pause --space lab-1`: the panel says `paused` and what to run. `heelr resume --space lab-1` takes it away.
- [ ] `heelr down --space lab-1 --no-reflect`, then `heelr up --space lab-1`: the drover and the worker keep their terminals, and the review keeps its decisions.
- [ ] In the demo, `heelr down --space heelr-demo-fake --no-reflect`, then `heelr up --space heelr-demo-fake`: the watcher starts again, and the drover stays the same.
- [ ] In the demo, `run -- hc kill` the terminal whose role is `watch`, as `heelr status` lists it: another replaces it within 20 seconds, and no news is lost or told twice.
- [ ] `release` lets the drover go on. It then reads the news it missed.

## 6. Look and keys

- [ ] Open each dialog: Space Station, New Space, Review a pull request, Run Demo, Doctor, Help, Heelr Settings, Heelr Debug, and `run -- herdr-app do mod.open --name heelr-clean`. `Heelr Down` is in the menu that a click on the space's name in the panel opens. Nothing is cut off, and `Esc` closes each.
- [ ] A button's bolder letter presses it. `o` in Help adds `https://heelr.dev` to what `links` prints.
- [ ] Doctor's warnings are only the sample's: `heelr` isn't in `~/.local/bin`, it has no stamp, and the templates are fake. `draft_wait` might be the fourth.
- [ ] After `look light`, the review, the panel, and each dialog can be read. Then `look dark`.
- [ ] At `size 900 700`, after `run -- herdr-app do window.maximize`, the panel, the review, and two dialogs still fit. The buttons in the review's header and in a thread go to the next row, and each can be clicked. Maximise again after.
- [ ] From `Overview`, `j` shows the first file, then the next, and `k` goes back. With text in `Filter the files`, both go only to the files it keeps.
- [ ] Do checklist 2 on `beta` with keys alone once its review is open, except the click on `Finish review`, which no key opens yet. No key does something other than Help says.

## 7. Larger work

- [ ] **Several spaces:** with the demo and two labs, the popup and Space Station list each space, what waits first. A click on one shows it.
- [ ] **A very large change:** `lab $F lab-2 --files 400 --lines 250`, then open its review. It draws within 3 seconds, `wheel` and `j` don't lag, and the filter narrows the list.
- [ ] **Briefs:** `lab $F short`, `lab $F long --sections 40`, and `lab $F none --no-brief`. Each review's `Overview` starts with the brief shown and `Brief` lit, and `none` says that Heelr kept no brief. After eight comments on `long`, the brief still shows, and in a review opened anew it's hidden. `Brief` and `b` show it and hide it. `n`, `p`, and a click on a comment in the list go to each comment with the brief shown or hidden. `b` and `h` keep the comments where they are on the screen, and hiding a brief that fills it shows `Commits`.
- [ ] **Commits:** in a lab's worktree, commit, merge `main`, and rebase, with `heelr review start` after each. `Overview` lists each round's commits under the brief, a merge as one row, and says that the branch was rewritten. `c` and Shift+`c` mark one, and Enter and a click show the rest of its message, or the whole of a title that was cut. A commit with a short title alone opens nothing. `o` shows each round's count, also at 900 pixels wide.
- [ ] **New Space:** make `$F/work/fresh`, type its path in `Folder`, and press `Ctrl+Enter`. The space shows with a drover, and the dialog closes by itself.
- [ ] **A pull request by its number:** after `pr $F` and `lab $F lab-4`, run `run -- git -C $F/work/lab-4 remote add origin https://github.com/contoso/site.git`. With `lab-4` shown, the line under the box names `contoso/site`, and `1`, `#1`, and the link open one tab. After `remote remove origin`, the line says a number needs a clone, and `1` is refused with what to type.
- [ ] **A pull request:** `pr $F` opens one of a stand-in for GitHub, and nothing is sent. `Review a pull request` in the popup opens `https://github.com/contoso/site/pull/1` as a tab. A click on its title previews `Overview` as a run's name does, with the description over `No comments yet`, and no image. `pr $F --sections 12` opens `https://github.com/contoso/docs/pull/2`, whose long description `Description` and `b` hide and show. A click on a link in it shows the address under the header, and `links` prints it only after `Open in browser`. `the script` has no such button. In the folder `pr` prints, `heelr review diff` lists its files: `run -- sh -c 'cd <folder> && heelr review diff'`.
- [ ] **New commits:** with the tab of `pr $F` open, run `push $F` twice. Within 10 seconds of each, a line at the foot says `1 new commit`, then `2 new commits`, and the page, the round, and a comment you're writing stay where they are. `Show them` opens round 2. After `push $F force` the line names the force-push. After `push $F fails` and `Show them`, the foot says why. With no commits to show, `fails` leaves one small line, which `push $F works` takes away within 40 seconds. `push $F merged` and `closed` each show in the header, and `push $F private` says that Heelr no longer looks. After each of those three, run `push $F works` and open the link again.
- [ ] **GitHub's checks:** with the same tab open, run `checks $F` with each of its words, and wait 10 seconds after each. The header and `Overview` agree each time, and `many` stays folded. After `unread`, the header says `Couldn't check`, its tooltip says why and when the checks were last read, and the foot says why. `push $F merged` ends the sample's own checks, and `Refresh` still asks. At `size 900 700`, no word in the header is cut or broken, `Couldn't check` included.
- [ ] **An open check:** run `checks $F steps`. `test` and `e2e` name the step that failed, and `e2e` counts one more. Open all three failures. `test` shows a message and its address, `e2e` its address alone, and `preview` a message and why its address can't be opened. Close `test` and `preview`, scroll until `e2e` is in the top half of the screen, run `checks $F many`, and press `Refresh`: `e2e` stays open at the same height, though two failures now come before it. Then run `checks $F steps`, press `Refresh`, and scroll until `e2e` is at the foot. Run `checks $F many` and press `Refresh` again: the description above it stays instead. `Open in browser` adds its address to what `links` prints. Look at `size 900 700` too, in light and dark.
- [ ] **`Refresh` alone:** after `push $F works` and opening the link again, run `every $F 600` and wait 20 seconds, so the sample's own checks are 10 minutes apart. Run `checks $F fails`, and wait 15 seconds: the header doesn't change. Press `Refresh`: it says `1 check failed` with a new time. Run `checks $F running` and press `Refresh` at once: nothing changes, because GitHub answered under 10 seconds ago. Press it again 10 seconds later, and it does. Run `every $F 5` and open the link again after.
- [ ] **Reavr's panel:** it lists what `pr` opened. A click on a row goes to the tab, or opens it again once it's closed. `Remove` names what goes, `Cancel` keeps it, and `Delete` closes the tab, and the `PR Reavr` space with its last one. The `Reavr` button hides the panel, and with Heelr's hidden too, no empty strip stays.

**Can't be tested here:** a pull request's review on GitHub. The words of a real agent, and how long one takes, need a model.

## Report

Look at a fault twice before you report it, and rule out your own keys and the fake agents. Then give the engineer:

1. The faults, the most serious first: what loses or misstates work, then what stops the engineer, then how it looks. For each, say what you did, what you saw, what you expected and where that's written, and the path of its shot.
2. What you didn't test, and why.
3. The commit you tested, and how long the pass took.

Then run `end`. It keeps the shots in `$F/shots`.
