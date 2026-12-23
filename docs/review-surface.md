# The review pane

The `heelr-review` mod, which draws a round for the engineer to read, decide, and finish. [Review](review.md) has the commands it runs.

## The review surface as built

The `heelr-review` mod draws what `heelr review diff --json` prints, records what you decide with `heelr review decide`, and finishes a round with `heelr review send` or `heelr review approve`. It's the first part of stage 1 under [The review surface](#the-review-surface). The three actions, the finish list, the list of threads, and a thread's box were built on 2026-12-22, in place of marks, follow-ups, and the submit bar.

- **A run's review has one tab.** The tab is named `🔍 <run>`. `review` on a run that already has that tab in the space shows it, in place of opening another. In the Phase 2 test on 2026-11-27, ten clicks had opened ten tabs. Until 2026-12-10 the tab was named `review <run>`, and the long names overflowed the tab bar. A tab still named that way is found as the review of its run, so it's shown and closed as a new one is.
- **The panel closes the review tab of a run that's done.** When `heelr status` carries `done` news for a run, the `heelr` panel runs the app's `tab.close` on the space's `🔍 <run>` tab, once for each piece of news. It acts on a piece of `done` news the first time it sees it, open tab or not, and only while it's the run's newest news. So a tab the engineer opens later stays open, and so does the review of a later run that reuses the name. The app's storage keeps which news the panel has acted on, at most 200 pieces, so a restart or a new copy of the panel doesn't close a tab again. Each copy reads it again before it acts, and writes what it read with its own, so two copies don't close the same tab or lose each other's record. It leaves a space's last tab, because closing it asks to close the space, and keeps one tab open when one batch of news would close them all. Only the panel's copy closes it, not the sidebar's line, so the two don't close the same tab. The panel must be in a layout to close it, and the news must still be among the latest `heelr status` carries. `heelr clean` keeps a done run for an hour after its `done` news, so the panel sees it: [Cleaning up](cleaning-up.md#cleaning-up). Read from herdr-app at `68723d0`. Built on 2026-12-09.
- **It's a pane mod, opened as a tab.** The `heelr` panel's inbox has a `review` link on each run whose item names a folder, which opens the review of the worktree that folder is in. A run whose last news is that it got no review, because no file differs from the base, has none: its item carries `no_review` in the inbox's JSON, since 2026-12-17. A run whose terminal has ended keeps its link, so a stopped worker's review opens from the panel. The command palette's "Heelr: review this space's worktree" opens the review of the folder the shown space starts its terminals in. A review whose run has left the inbox, and whose tab is closed, can't be opened from the panel yet: [Finding a review again](#finding-a-review-again).
- **It names the worktree with `--folder`.** A mod runs the CLI in the machine's home folder, so `heelr review diff` takes a folder in the worktree as an option.
- **It shows one file at a time, beside the round's threads and a tree of its files.** The tree is on the left, under the threads, with each folder before the files beside it, both in the order of their names. A folder that holds one folder and no file is joined with it, as `crates/heelr`. A click on a folder closes it, and the box at the top filters the files by a text in their path. While it holds text, the list shows files alone. Each file has a letter for the `status` Heelr gives it, and how many of its threads aren't settled.
  - **The filter keeps the keys while you type in it.** Until 2026-12-22 a press on it also reached the pane, which took the focus back, so typing went nowhere. Esc gives the keys back and leaves the text.
  - **The bar over the file's rows** has its path, its lines added and removed, `‹` and `›` for the file before and after, and where it is among the files, such as `6 / 22`.
  - **From 2026-11-30 to 2026-12-01,** the pane was one page of every file, each under a heading. The engineer preferred a tree and one file.
- **The tree is as wide as its widest name needs,** between 232 and 360 pixels. The mod counts the width from the round's files with every folder open, so the tree keeps its width while you filter it or close a folder. A row has room for its name, for each count it shows, and for the tick of a viewed file. It was 280 pixels wide whatever it held.
  - **A name too long for it is cut in its middle,** as `ledger-…test.rs`, so its start and its end both show. A hover on a row shows its whole path.
  - **A drag of its edge** makes it from 150 to 520 pixels wide, until a round brings names of another width.
- **The icon right of the filter hides the list on the left,** and `h` does too, so the diff takes the pane's whole width. The icon is then at the left of the file's header, and brings the list back at the width it had. Built on 2026-12-23.
  - **Every key and button works while it's hidden.** `Auto` measures the new width, so hiding the list can split the diff. The line at the top of the page stays there when the lines wrap again.
  - **A filter keeps its text,** and has it when the list is back. It doesn't limit `j` and `k`, hidden or not.
  - **The header still counts what's left to decide.** How many files are viewed shows only in the list.
  - **It lasts while the pane is open,** and the next pane shows the list. To keep it, the mod would store it in the app's storage, as it does the viewed marks, under one key for every review.
- **Marks beside the scrollbar show where the changes and the threads are in the whole page.** A removed block is red, an added one green, and a changed one has both side by side. A thread has a mark of its own right of those, in the colour of its id in the list. The marks are in both layouts, for a whole file and a folded one, and move with the lines as they wrap and as a box or the composer opens. Built on 2026-12-23.
  - **A click on a mark shows that change or thread in the middle of the screen.** A thread is then the one the keys act on, as after `n`. A click within 6 pixels of a mark counts as on it.
  - **A mark is at least 3 pixels high,** so one line of a 4,200-line file shows. The strip is cut into cells of that height, and a change or a thread has each cell it touches. Where two changes share a cell, it has both colours when they differ, and a click goes to the first, or to the `Show more of this file` row when that is one of them. Where two threads share one, it's the more urgent one's: to decide, then a note, then decided, waiting, and settled.
  - **A long file's page draws 400 rows at first.** The changes in the rest have one mark, at the `Show more of this file` row, and a click goes to that row. A thread in the rest has no mark until its row is drawn.
  - **A page that fits on the screen has no marks,** and neither has a Markdown file shown as a document. The mod counts each row at the height the app draws it, which at a zoom of 0.8 or 1.25 isn't the one the mod stated.
  - **The marks don't slow a scroll.** The app scrolls the list without a render of the mod. Over the 4,200-line file on 2026-12-23, frames came a median of 6 ms apart with the marks and 5 to 6 ms without, and a render took a median of 25 ms and 23 to 24 ms.
- **`Viewed` ticks the file and shows the next one that isn't viewed,** by a click or `v`, and stays when none is left. Taking the tick off stays on the file. The tree ticks a viewed file and dims its name, and counts them, as `3/22 VIEWED`. A mark holds a hash of the file's added and removed lines, so a later round that changes the file again takes the mark off, and one that leaves it alone keeps it. The marks are kept in the app's storage for the mod, under the review's space, machine, and folder, so they outlast the tab and a reload of the mod. Heelr's state has no record of them, so they're on the machine with the window and nowhere else.
  - **Until 2026-12-03,** they were in the pane alone, and each install of a new build of the mod took every mark off: 222 marks went that way before round 4.
- **A file draws 400 rows,** and a row under them shows 1,000 more.
- **The pane asks `heelr` for a held file's rows when the file is shown.** The pane names the shown file with `--rows` in each call while it's shown, and until the rows arrive the page says it's asking `heelr` for them. Once you show another file, no call names it, so its rows aren't read again at each refresh. Until 2026-12-03 the pane kept naming it until you showed another held file. Across the machines that took about 0.3 seconds on 2026-12-03.
  - **What shows before its rows:** its place in the tree, its counts, and its threads come from the round's `threads`, so they're there before its rows. A viewed mark reads `heelr`'s `digest`, so a held file keeps its mark.
  - **A file `heelr` marks `too_large`** has no rows to wait for, and its page says to read it with `heelr review diff` in a terminal.
  - **When a call that names a held file fails,** the pane keeps the diff it has, says what `heelr` answered at the foot, and asks again without the file. The file's page then says `heelr` couldn't send its lines, and showing another file and then this one asks again. Before 2026-12-03 the failed call emptied the pane, tree included, and each refresh made the same call.
  - **Not tried in the app yet:** either of those two pages, and a click on a thread in a held file, which has no row to scroll to until the rows arrive.
- **The list on the left groups the round's threads by what each waits for:** `To decide`, `In your review`, `Waiting for an answer`, and `Settled`, which starts closed. Then come the files. A row has the thread's id, what it says, and `new answer`, what you decided, `asked`, or `to fix`. A click shows the thread in the middle of the page.
- **A thread's box is under its line,** for a finding and a comment alike. It has the id with chips for the severity, the verifier's verdict, and what the thread waits for. Then it has the claim, the last two things said, the change the worker suggests, and the actions. A settled thread's box starts closed. An accent edge marks the box the keys act on.
  - **`Fix it`, `Leave it`, and `Ask` are its actions,** with the keys `f`, `l`, and `a`. The one you chose has a tick, and `Sent when you finish the review` is under it. `Edit note` and `Undo`, on `e` and `u`, are beside them until it's sent. Each button's first letter is its key and is drawn bolder, as [DESIGN.md](../DESIGN.md#sizes-and-parts) says.
  - **A key that decides moves on, and a click stays.** `f` and `l` show the next thread in `To decide`, going on from its top, and `p` then goes back to the one just decided. `a` stays on its thread once the question is sent, so the answer arrives in view. Moving on hid it when the engineer tried that on 2026-12-22. With none left, the page stays and `Finish review` takes the accent. On a thread with nothing to undo, `u` takes back the last decision made in this pane, and goes back to it. A key that's held down decides once.
  - **A box is drawn in pieces, one for each of its rows of the page.** The first has the top corners and the last the bottom ones. An element has one border colour in the app, so the edge at the left is a layer under the piece that shows 2 pixels. The composer is drawn the same way, as a box of its own under a line, or as rows of the thread's box it's open in. Until 2026-12-23 a box had round corners at its right alone, and the composer left a gap in a thread's box.
  - **Under `Leave it` is a tick, `Don't raise this kind again in this run`.** It opens a box that names the kind, filled with what the thread says, for you to edit.
  - **What's left is in closed folds:** when it fails and the evidence, each verifier's answer, and what was said earlier.
  - **A comment of yours that hasn't gone has `Edit` and `Remove`,** on `e` and `r`, and `Remove` asks for a second click.
- **A row stands for each run of lines the diff doesn't show:** `12 unmodified lines`, with what git says they're in. A click shows all of a run of 40 lines or fewer, and otherwise 20 at each end. The first click in a file asks for the diff again with `--expand <file>`, and the mod then folds that file itself. It keeps three lines around each change, each line with a thread, and the lines you asked for. `Show more lines` under a file's last row shows the 20 that follow, because only Heelr knows where the file ends.
- **`Whole file` in the file's header draws every line of the file,** and a second click folds the unchanged ones again. It asks for the file with `--expand`, as a gap does. A file the round added or removed has no such button, because its diff is all of it, and neither has a Markdown file shown as a document. Until 2026-12-23 it was an `Expand all lines` link.
- **A tab is padded to the next stop of 4,** because the app's text draws a tab as nothing. Until 2026-12-03 the mod looked for the next tab from each character of a line, which took seconds for the 1,169 long lines of `PLAN.md` as a new file. The app stopped the task, and the page stayed on the message that the file was asked for. A line is now read once: laying that file out went from 87 ms to 4 ms in Node.
- **A long line wraps,** and one over 2,000 characters is cut, so the page has no sideways scroll. The mod cuts a line into rows itself, after the last space that fits the page's width, which it takes as 0.64 of the font size for each character.
- **An added line is green and a removed one red,** in colours the mod fixes, `#2ea043` and `#f85149`, at three strengths: the line, its number, and its changed words. A theme's own green and red are too pale to tint a line with. A line you're commenting on keeps its colour and gains a bar in the accent at its left.
- **The changed words of a line are marked.** The removed and added lines of a change pair in order, and each side marks the words the other doesn't have. No words are marked when the shorter line keeps under half of its non-space characters, or when more than 80% of either line would be marked, because a line that's nearly all marked says nothing.
- **The diff is unified or split,** with the old lines on the left. `Unified`, `Split`, and `Auto` in the header, or `s`, change the open pane. A pane opens with [`review.layout`](settings.md#heelrs-settings), which is `unified` when it isn't set.
  - **`auto` splits once each half holds 80 columns of code,** which is a page about 1,600 pixels wide at a font size of 14.
  - **A new or a deleted file is unified in any layout,** and a Markdown file shown as a document is one document.
  - **A click on a row that changed on both sides asks which side the comment is on.** While the composer is open on a side, a click on another row takes that side's line, so a range stays on one side.
  - **Git's note about a missing final newline spans both columns too.** Where it falls inside a change, it says whether it's about the old version or the new one.
  - **A thread's box and the composer span both columns,** and a change of layout keeps the line at the top where it was.
  - **The split view is one list,** with both lines on each row, as [Herdr Power Tools](comparisons.md#what-herdr-power-tools-has-that-the-plan-doesnt-cover) does. Over 4,206 rows on 2026-12-23, a frame of a scroll rendered in a median of 16 to 17 ms, and 10 to 11 ms unified.
- **A file's header has its status, its path, and the lines it added and removed,** then what you can do with the file. It wraps onto a second row in a narrow pane.
- **The mod colours each part of a line of code by what it is:** a keyword, a string, a comment, a number, a type, and a call, each in one of the theme's `ansi` colours. It does this in Rust, C#, TypeScript, JavaScript, JSX, TSX, Markdown, HTML, XML, CSS, Python, JSON, YAML, TOML, shell, PowerShell, and SQL, and reads a file's language from the end of its name. The app has no highlighter a mod can call for a row of a list. The mod keeps a line's colours until the page is laid out again, because the list draws its rows at every frame of a scroll.
- **The code font's ligatures are drawn, and a mod can't turn them off.** A backtick before two hyphens draws as one glyph, `=>` as an arrow, and `==` as a double bar, so a reader can't tell `==` from `===` in a diff. The app's `font_ligatures` setting is off here and the terminals follow it, but text a mod draws doesn't, and gpui-kit gives an element `font_family` and nothing for a font's features. Seen on 2026-12-03 with Geist Mono.
  - **To ask Herdr for:** apply `font_ligatures` to a mod's text, or let a mod set it on an element.
  - **Not built:** a zero-width character between the characters of each such pair would stop the font joining them, but it would be in any text copied from the pane.
- **Two readers colour a line.** The mod's own lexer colours a row when it's first drawn. Then [Prism](https://prismjs.com/) 1.30.0 reads the page's rows together in a task, and its colours replace the lexer's. The lexer knows Rust, C#, TypeScript, and Markdown, and reads JavaScript, JSX, and TSX as TypeScript. A file of any other language Prism knows is drawn in one colour until Prism's colours arrive, and stays so when Prism is too slow for it.
  - **The lexer reads each line alone,** as a line-by-line highlighter does. So a comment or a string that began on an earlier line is coloured as code, except a block comment's line that starts with `*`. A comment's box is coloured by the lexer alone.
  - **Prism reads each run of rows between two gaps alone,** and in a run the snapshot's lines apart from the base's. It sees only the rows the diff shows, so a comment that opens above a hunk is still read as code.
- **Prism never runs in a render.** [Prism measured in the app](#prism-measured-in-the-app) takes 20 to 70 ms for 400 rows of code, and a render has 50 ms. A task has 500 ms each time it carries on, so the mod gives Prism one job, sleeps, and gives it the next.
  - **A run of over 20,000 characters stays with the lexer,** and so does a file after a job of its that took over 250 ms or that the app stopped.
  - **The mod keeps each such file in the app's storage for the review,** by its path and its changed lines. A tab opened later doesn't try it again, and a round that changes the file gives Prism another try. The mod stores a file as slow before its first job and takes it off after its last, because a task the app stops can store nothing afterwards.
- **Prism is one file, `mods/heelr-review/prism.js`,** because a mod has no package manager when it runs. `just vendor-prism` writes it from the `prismjs` package that `package.json` pins: the core and the grammars as one ES module, with Prism's MIT licence at its top. Prism's own files expect a global `Prism`, which a mod's module doesn't have. A test fails when the file differs from what the recipe writes.
- **A Markdown file opens as a document.** One control with two icons in the file's bar, or `m`, switches between its diff and the document, for every Markdown file at once. The document is the app's `TextView.markdown` of every line of the snapshot, with what the round removed where it was, and the colour of a change behind each changed part. The mod asks for the file with `--expand`, as it does for a gap.
  - **How a change is coloured:** an old line and the new one in its place are one line when they start or end with the same words. The old words are then red and the new ones green. A line whose spaces alone changed has no colour, so a table whose columns were lined up again shows only the rows that changed. A row of a table, a heading, and a fence are never joined, and the old one is drawn before the new. A file the round added has no colour, because all of it is new.
- **The pane makes a document once, in a task.** It keeps each file's document until the next diff, shows `Getting the document ready` until a task has made it, and counts the digits once for each diff.
  - **Until 2026-12-03,** each render made the shown file's document again, and counted the digits of the diff's largest line number from every row of every file. For `PLAN.md` as a new file of 1,169 lines, the render overran its 50 ms and the app showed `This view could not be re-rendered`.
  - **A large document is still slow,** as the engineer found on 2026-12-03. The app's `TextView.markdown` lays the whole document out. One answer is a window over it: the pane gives the app only the part near what's on screen, as the page's list draws only its rows on screen. It isn't built or designed, and how long the app takes for a document of a given length isn't measured.
- **A document shows no thread, and takes no comment.** A click on one in the list shows the file's source, where it has a row. `Comment on file` works in both.
- **The page is the app's `v_virtual_list`,** which draws only the rows on screen. A mod has 50 ms to render, and a page with an element for every row of a 16-file round overran it. A render that hashed every changed line overran the 50 ms on 2026-12-01, so the pane hashes a diff's files once, when the diff arrives.
  - **The mod tells the list each row's height before it draws one,** which is why the mod wraps a line itself, and cuts the text of a finding's box into rows too. The app's `list` measures its rows, and a mod can't scroll it. Read from herdr-app at `f166966`.
  - **The app takes no click handler from an element inside a list,** so a row is one target. That's why a line has no `+` of its own, and why the composer's buttons share one row under its text. The pane works out which was clicked from the pointer's place.
- **Space is Page Down, and Shift+Space is Page Up,** as in a browser. At the foot of a file the page draws part of, where a page down would scroll nothing, it does what a click on `Show more of this file` does. Built on 2026-12-03, and not yet tried in the app.
- **Page Down and Page Up scroll the page by about nine tenths of what's on screen,** and Home and End go to its top and its foot, with Ctrl or without. Up and Down move it by a row. While you type in the composer, the keys are the text's. [The keys, and what's open above the pane](#the-keys-and-whats-open-above-the-pane) says when the pane takes them.
  - **Each key asks for the row that brings the right amount on screen,** because the list shows a row it's asked for and scrolls no further. The app snaps each row's height to whole pixels of the screen, so at a zoom of 0.8 a row of 18 is 17.5 high. The mod works out the same heights, from the zoom and the height the list gives for all its rows. On 2026-11-30 they added up to that height exactly, 34,615 for 1,343 rows, where the heights it stated added up to 35,221.
- **A click on a thread in the list draws as many rows as it takes.** A long file's page draws its first 400 rows, so a finding or a comment past them had no row to show. On 2026-12-03 a click on `C15`, on line 741 of `PLAN.md`, showed the file's top and nothing else. The page now draws rows up to the one that's chosen, 1,000 more at a time, as a click on `Show more of this file` does. For a held file it does so when the file's rows arrive.
- **`n` goes to the next thread, in whichever file it is, and `p` or Shift+`n` to the one before.** It's put in the middle of the screen, and its box opens if you had closed it. The threads on the whole change come first, then each file's in the tree's order, and after the last comes the first again. `j` shows the next file and `k` the one before, and `v` does what `Viewed` does. `?` in the header lists the keys, and so does `Help`, in the popup under the tab bar's Heelr button. Until 2026-12-19 the list left out Shift+`n`, and Up and Down.
- **A thread with no line on the page is listed over the file's rows,** with its place: one on the file, or on a line of it the diff doesn't show. `The whole change`, at the top of the list, shows the ones on the whole change, those on a file the round didn't change, and those of earlier rounds that aren't settled, each with its round.
- **A click on a line opens the composer under that line.** The box you type in is a row of the page, under the last line the comment covers, and its text takes as many lines as you type. The mod counts a removed line in the base, with `--old`, under the name the file had there. The composer stays open while you show another file.
  - **The buttons are on the row under the box:**
    - `Fix it` adds a comment that asks for a change, and `Leave it` one that asks for none. Both go when you finish.
    - `Ask` sends it as a question at once.
    - `± Suggest a change` puts the lines in the text to change.
    - `Cancel` or Esc closes the composer.
  - **A row of the page takes one click,** so the pane works out which button was clicked from the pointer's place, as it does for a box's. The row also says what the composer is for or doing. Why it failed is on rows of its own between the text and the buttons.
  - **Until 2026-12-02,** the buttons were in a bar at the foot of the file, and the engineer found the distance bad to use. From 2026-12-01 the whole composer was at the foot for a few hours, until the engineer asked for the text beside the line.
  - **Ctrl+Enter or Cmd+Enter does the first button.** The page scrolls to the buttons when the composer opens. Built on 2026-12-22.
  - **Elsewhere:** `Comment on file` in the file's bar comments on the file, and `Comment on the whole change` on that page, or in the finish list, on the whole change. For those, and for lines the page no longer shows, the text is in the bar at the foot.
- **The composer's buttons are drawn with no handler of their own.** The app refuses `on_click` inside a row of a virtual list, and a row that fails to draw leaves the whole page empty. The buttons' row registered one from 2026-12-02 until 2026-12-03, so a click on a line emptied the page until Esc closed the composer. `herdr-app check` draws the first frame, which has no composer, so it passed. The page also goes to its top when a held file's rows arrive, and keeps a thread chosen in the list until then.
- **`Suggest a change` puts the lines the comment covers into the text,** in a fenced block marked `suggestion`, for you to edit into what you want. The worker reads it as part of the comment's body. It's offered for lines of the snapshot that the diff shows, and a second click adds no second block. When the range changes, a block you haven't edited is swapped for one of the new lines. A block you have edited stays as you typed it, and the composer says it replaces all of the lines it now covers. Heelr doesn't apply a suggestion itself.
- **A comment's box draws each suggestion as code,** in the file's colours, with the colour of an added line behind it. The lines the comment is on are drawn as code too. A closed box's line reads `suggests:` and the suggestion's first line, in place of its fence.
- **A drag over lines makes a range.** Press on a line, move, and release. The lines light up as the pointer moves, on the side the press began, and the composer opens on the release. In the split view that side is the half you pressed, so a drag asks no question. In the unified view it's the base for a press on a removed line, and the change otherwise.
  - **A press that starts on anything else starts no drag,** such as a button, a thread, an empty half, the scrollbar, or a mark beside it. A release outside the pane takes the last line the pointer reached.
  - **A drag doesn't scroll the page.** Scroll with the wheel while you hold the button, or click a line further on. The range ends at the line under the pointer when you release, and the lines light up again at the pointer's next move.
  - **A new round that arrives during a drag ends it,** because its lines are counted in the round it began in. More lines of the same file, as `Whole file` brings, leave the drag's first line where it was.
  - **While the composer is open on a line, a drag moves it to the new lines** and keeps your text. Added on 2026-12-23, after the engineer couldn't pick lines by dragging.
- **A click on another line also makes a range.** While the composer is open on a line, a click on another line of that side makes the comment cover every line from the first to the one clicked, up or down. The comment keeps its text, and the mod names the last line with `--end-line`. A click on the first line gives that one line back, and a second click there closes the composer.
  - **A range in the base counts removed and kept lines,** and a click on a line the place's side doesn't hold starts a comment there. A range isn't extended once a later round has opened, because the pane's lines are then counted in that round.
- **A comment goes to the round the pane showed when you clicked,** named with `--round`, because its line is counted in that round. When the worker delivers and a later round opens while the composer is open, the composer keeps its round and its text, and names both rounds. When the CLI refuses a comment, the composer shows the reason and keeps the text.
- **`Finish review` in the header opens the finish list under it,** with how many threads go to the worker. It shows [the finish list](review.md#the-finish-list-as-built): what goes, with `Undo` or `Remove`, and what doesn't, with `Leave it` and `Open`. At its foot is what happens next and the one button that fits, `Send 2 fixes` or `Approve round 4`, which Ctrl+Enter presses too.
  - **A list that changed after you opened it isn't replaced.** The button becomes `Show it`, with `The list changed after you opened it` beside it. A change you made yourself shows at once.
- **An answer counts as opened once its box was drawn.** The pane runs `heelr review open` for it within about 300 ms, only while the window is visible. Until then its row says `new answer`. It names the answer it drew, and so does a decision or a question, so an answer that came meanwhile is still new.
- **Text you're writing stays open when a command ends.** The pane closes only the box the command was sent from, and leaves the composer open when you typed more since. A question that went comes off the front of the text, so nothing is asked twice, and a new comment's box goes on as an edit of that comment. When you changed a question's text elsewhere, all of it stays, and the foot says that it includes what was sent. While the composer's text is on its way, Escape, another place, another round, and the finish list leave it open, because heelr can refuse it.
- **`Ask` opens the composer in the thread.** An empty box sends "Explain it, and suggest a fix." A line at the foot says which run was sent it. The thread then moves to `Waiting for an answer` with a spinner.
- **Only the review on screen takes the keys.** A review you arrive at asks to be drawn, and takes the keys at the next tick only if it was drawn since. It waits for the tick because the app refuses `focus()` in a render.
  - **Why it checks:** the app doesn't tell a tab's mod which pane is its own, read from herdr-app at `256acfa`. So two reviews in one window each took the other for itself, and the hidden one took the keys from the box you typed in.
- **A move to another space or round closes the composer and the finish list,** and discards their text. When you choose another round, the pane takes the keys at once, because the click's handler can take them.
- **A move to another space leaves the keys to the focus timer.** A review in a layout's block follows the shown space, and its render sees the move first. The app refuses the focus in a render, so the render only closes the two. When one of the two had the keys, the pane takes them 300 to 600 ms later, as it does when you arrive.
  - **Until 2026-12-20,** the render took the keys itself. The app refused it, and showed `This view could not be re-rendered` over the pane until its next frame. In two tries on 2026-12-20 it stayed about 1.1 seconds. [What a mod's render may do](findings.md#what-a-mods-render-may-do) lists what the app refuses.
- **The CLI decides what a send needs.** When it refuses, the finish list stays open with the reason. A send waits up to 60 seconds, because a stopped worker is started again first. A command that runs out of time isn't run again under the CLI's other path, because it might have done its work.
- **A line in the list's place says where the submission went,** and what happens next, such as `Sent submission S1 to alpha (t177) · it makes the fixes and delivers again`. A muted line under it says what it carried. [DESIGN.md: Where things go](../DESIGN.md#where-things-go) has the rule.
  - **When its worker is blocked,** it reads `Submission S1 waits for alpha (t177), which is blocked · the watcher sends it once alpha isn't`, then what became of it, from `waited` in the JSON.
  - **With no worker,** it says no run was delivered in the worktree, or that the approval held nothing for a worker to read.
  - **It stays until it stops being true, or until you press `Dismiss`.** A later round ends it, and so does the worker's answer in a thread the submission carried.
  - **The review tab stays open,** because the worker's answers and its next round come back to it.
- **The header counts what's to decide, and says when the round is still being read.** It reads `1 file · 1 to decide so far · the standards reviewer hasn't finished`, from `reading` in the JSON. Once each reviewer has finished, it reads `1 file · 1 to decide · read by security, adversary, and standards`, from `read_by`.
- **It asks again every 5 seconds while the window is visible,** because findings, votes, and replies arrive while a round is open. Only the latest call's answer is drawn, so a comment you just added isn't dropped by an older answer. `earlier` shows the round before, and `latest` goes back.
- **A thread's colour says what happens to it:** the theme's `blocked` for one to decide, its accent for one you decided, `working` for one that waits for the worker, and muted for one that's settled. A note to decide has the text's own colour. The words beside it say the same.
- **Not built yet:**
  - A map of the file's code beside its rows. The marks beside the scrollbar show the changes and the threads alone.
  - A comment on a block of a Markdown document.
  - A suggestion Heelr applies.
  - The banner for work changed since the round.
  - The inbox doesn't say whether a run has a review, so the link is on every run, and the mod says when a worktree has none.
  - The panel and `heelr inbox` don't count a question that waits for a worker's answer, so the panel can say `Nothing to do` while a review has questions open. A line such as "2 questions waiting for a worker" would say so.

### The keys, and what's open above the pane

The app gives a mod's pane no key until something in it takes them. The pane looks every 300 ms, and takes them in two cases:

- **You arrive at it:** its tab opens, or you come back to it. It takes them once.
- **What was open above it closes:** a dialog of Heelr's, or the app's settings, command search, or popups. An open composer gets them back in its text.

A press in the pane also gives it the keys. In every other case it leaves them where they are, such as in a file you edit beside it.

- **It never takes them while something is open above it.** The mod API doesn't say what's open, so the pane runs `herdr-app status`, which lists it: [Who has the keyboard](findings.md#who-has-the-keyboard). It asks only when it's about to take the keys, or has just lost them.
- **When `herdr-app` can't be run,** the pane takes the keys as you arrive, and after a dialog it waits for a press.
- **A window that a mod keeps open counts as open,** because the list doesn't say what kind each is. The pane then waits for a press.
- **A command that ends while a dialog is open,** such as a question being sent, closes the composer and leaves the keys to the dialog.
- **Until 2026-12-22,** the pane took the keys at every look when it was the focused one and lacked them. A dialog above it doesn't change which pane is focused, so it took them from the dialog's field. In New Space, one letter of `fix all labels` reached the field, and `a` opened a question box behind the dialog.

## The review surface

Herdr mods can't use HTML or a web view, so the review surface is built in gpui-kit in stages:

1. Unified diff, file list, line and range comments, and finishing a round. All of it is built: [The diff as built](review.md#the-diff-as-built) and [The review surface as built](#the-review-surface-as-built).
2. Split view, viewed tracking, rounds, suggestions with one-key apply. The split view and viewed tracking are built, and a suggestion as text in a comment.
3. Whole-file view with a code map, rendered markdown diff, keyboard-first navigation. The rendered Markdown diff is built, without comments on it.

The split view was number 4 of [the review refactor](../PLAN.md#the-review-refactor), built on 2026-12-23: [The review surface as built](#the-review-surface-as-built). It was on hold from 2026-12-01 to 2026-12-22, because a row of the page takes one click, so a row with an old line beside a new one can't say which side was clicked. Asking the side settled it, without the two lists side by side that were the other design.

Since 2026-12-01 the mod colours code with a library: [Prism](https://prismjs.com/), which is JavaScript alone, under the MIT licence, and whose `Prism.tokenize` gives tokens, which are what the page draws. [The review surface as built](#the-review-surface-as-built) says how the mod uses it.

highlight.js gives HTML that the mod would have to read back into tokens. Shiki and tree-sitter need WebAssembly or native code, which a mod can't load. The app colours code itself in its `Editor`, so a call from Herdr that colours a line would cost a mod nothing, and is worth asking Herdr for.

### Keys still to add

On 2026-12-03 the engineer compared the pane's keys with those of a browser review tool they use. `j`, `k`, and `m` match. The rest wait until the repository's move is done, and are built as one change:

| Key                | What it does there                              | The pane today                                  |
| ------------------ | ----------------------------------------------- | ----------------------------------------------- |
| `n` / `p`          | The next change in the file, and the one before | The next thread, and the one before             |
| `?`                | Opens the list of keys                          | No key: the `?` button in the header does       |
| `Esc`              | Closes a comment box that's empty               | Closes the composer and discards what was typed |
| `g`                | Shows the general comments                      | No key: a click on `The whole change` does      |
| `c`                | Comments on the shown file                      | No key: a click on `Comment on file` does       |
| `/`                | Puts the cursor in the box that finds a file    | No key: a click on the filter does              |
| `Ctrl+Enter`       | Adds the comment, from the box it's typed in    | The same, since 2026-12-22                      |
| `Ctrl+Shift+Enter` | Opens the submit dialog, from a comment box too | Nothing: a click on `Finish review` does        |
| `s`                | Switches between the unified and the split view | Goes through unified, split, and auto           |

- **`Esc` comes first.** One press loses a comment that was typed and not added, so it closes only an empty composer whatever else is decided.
- **`n` and `p` need a decision.** They walk what was said, and there they walk the changes. Either they change and the findings and comments get other keys, or the changes get other keys.
- **The one with Enter depends on the app.** The app's text box tells the pane of Ctrl+Enter, and whether it does so with Shift held isn't measured.
- **`v` keeps the tree on the shown file.** After `v`, or `j` and `k`, the file the page shows can be a row the tree has scrolled past, so nothing in the tree says where you are. The tree scrolls to the shown file's row whenever a key changes the file.

### Prism measured in the app

The first plan was to run Prism in a render if 400 rows fit in the 50 ms a render has. They don't, so Prism runs in a task. The table gives the time for the first 400 rows of a file, in herdr-app 0.1.18 on Windows, read from herdr-app at `256acfa`. Each time is the range of four runs, in a mod's module as the app loads it.

| File                                     | Characters | Prism           | The mod's lexer |
| ---------------------------------------- | ---------- | --------------- | --------------- |
| TypeScript, `mods/types/heelr.d.ts`      | 10,422     | 18 to 22 ms     | 10 to 17 ms     |
| TSX grammar, `mods/heelr-review/main.js` | 14,007     | 27 to 31 ms     | 15 to 22 ms     |
| JavaScript, `mods/heelr-review/logic.js` | 15,636     | 34 to 39 ms     | 17 to 24 ms     |
| Rust, `crates/heelr/src/status.rs`       | 14,080     | 32 to 41 ms     | 20 to 28 ms     |
| C#, a script from another repository     | 14,612     | 62 to 75 ms     | 25 to 40 ms     |
| Markdown, `README.md`                    | 26,128     | 185 ms, one run | 11 ms           |

- **C# overran a render:** the app stopped a render that read the 400 rows of C# with Prism and then with the lexer.
- **Markdown costs about as much for each character as C#,** from 4 to 7 ms for 1,000 characters, and its lines are longer. 100 rows of `PLAN.md` are 19,112 characters and took 77 ms. Its first 400 rows are 95,846 characters, over the 20,000 a job holds, so the lexer colours them.
- **The lexer takes up to 40 ms for 400 rows.** It has never overrun a render, because it reads only the rows on screen.
- **Not measured:** a job inside a task, because `herdr-app check` draws one frame and runs no task. The times above are the engine's, which a task shares.

Because the CLI serves the whole model as JSON, a web UI could later be pointed at it. That is on the roadmap under Phases, after Phase 5.

## Finding a review again

A review belongs to a worktree and lasts until the worktree's folder is gone, with every round, comment, and verdict. Every way to open one is shorter-lived:

- The inbox's `review` link goes when the run stops waiting on the engineer, which is when they finish it.
- The palette opens the space's own folder, so it can't reach a run's worktree.
- A tab goes when it's closed.

In the Phase 2 live test on 2026-12-02 the engineer closed the review of a run they had approved, and nothing in the panel could open it again. Two parts fix it. The first is built, and the second isn't.

- **What the engineer hasn't sent waits in the inbox.** A review with a decision or a comment to send is an item of its own, such as `alpha  not sent · 2 decisions to send`, below the items that are more urgent. It leaves the inbox when the engineer submits or removes them. A run already listed as `ready` gets the count in its detail, and no second item.
  - **The rule reads the review's threads log,** so it holds whether or not a tab is open: the CLI owns state, and a tab is a view. It covers the three gaps the inbox has today: a draft made after a verdict, one made while the worker is busy, and one on an earlier round. Closing a tab then can't lose the engineer's words, because they reach the worker only at a submission.
- **The panel lists the space's reviews.** A `Reviews` section has one row for each worktree with a review: its run, its state, which is `in review`, `ready`, `changes requested`, `approved`, or `stopped`, and its latest round. A click opens the review, or shows its tab when one is open. An approved review is listed after the others, dimmed, until `heelr clean` removes it with its worktree.
  - **`heelr status --json` carries the list as `reviews`,** read from `reviews/` in the space's state folder, so the CLI's status schema changes and `just types` runs. The inbox keeps its `review` link, because the inbox says what to do next and the section says where every review is.

The inbox item is the smaller change and protects the engineer's work, so it came first. As built:

- **What counts** is what the finish list has under `For the worker`: each thread with a decision to send, and each comment that hasn't gone. A question already went.
- **The item** has `why` set to `not-submitted` and the label `not sent`. Its detail counts what waits, such as `2 decisions to send`. Its time is when the engineer said the earliest of it, so the longest wait is first among them. Its `folder` is the worktree's top folder, so the panel's `review` link opens the review.
- **The run** is the one last delivered in the review's worktree, which is the run a submission goes to. The item names that run's live terminal, or the terminal its last news names. With neither, its address is empty.
- **A run that's already in the inbox** for any reason gets the count at the end of its item's detail, such as `nothing to fix; 1 decision to send`.
- **`heelr clean` keeps the run,** because a run in the inbox isn't over: [Cleaning up](cleaning-up.md#cleaning-up).
- **The panel needed no change.** It draws an item by the label the CLI gives, and dims a `why` it has no colour for.
- **Not built yet:** a review started by hand, in a worktree no run was delivered in, has no item, because an item names a run. Nothing has been run live.

The section is a new part of the panel, and the first to be built under [DESIGN.md](../DESIGN.md).
