# Design

Heelr draws in four places: the Herdr app's mods, the progress report's page, the diagrams, and heelr.dev. This file holds the rules they share: where things go, what the colours are, and how things are worded. [PLAN.md](PLAN.md) says what Heelr does, and this file says how it looks and where things go. A view's section of the plan names only what departs from it.

This is the first version. It records what's decided and what's built, and [Not decided yet](#not-decided-yet) lists the rest.

## Where things go

- **Actions are at the top.** A view's actions go in its header or just under it, next to what they act on. A bar that an action opens appears under the header. In the review pane, `Finish review` is in the header and its list opens under it, which is GitHub's place for finishing a review.
- **A main action gives way to a status when the next step isn't the engineer's.** The status is muted text in the button's place, such as `Sent · waiting for round 5`, and a click on it still opens what the button did. The button comes back when there's something to do. Decided by the engineer for the review pane, and built on 2026-12-27.
- **An action that would cut off work in progress takes two presses.** The first says what's still being done, and the button then names what the second does, such as `Approve anyway`.
- **An action on one thing is beside that thing.** A thread's `Fix it`, `Leave it`, and `Ask` are in its box. The composer's buttons are on the row under its text.
- **A control that changes how a view draws what it shows sits beside its actions, ticked while it's on.** In the debug dialog, `Show source` and `Wrap lines` are left of `Copy`, above the file they change. Built on 2026-12-11 for `Wrap lines`, and on 2026-12-13 for `Show source`.
- **Messages are at the foot.** What an action did, and an error that isn't about a field you're filling in, show at the foot of the view, as Herdr shows its own. An error about a field shows beside that field.
- **What a bar's action did replaces the bar.** When the action of a bar under the header succeeds, the bar closes, and a line in its place says what happened and what happens next. The line closes itself after a few seconds when all went well, because the header then says whose turn it is. One that says why something didn't go stays while it's true. Both have a `Dismiss` button. A refusal keeps the bar open with the reason. The foot of a tall view is far from the button the engineer pressed, and on 2026-12-09 the engineer took a submission that had gone for a slow one.
- **A busy view says so where the action was taken.** It shows a spinner there, and dims what can't be changed until the action is done. An action that can end at once with nothing changed keeps its spinner for at least 0.6 seconds, so it's still seen, then says when it ended. Built on 2026-12-19 for the Doctor dialog's button that checks again alone, after the engineer couldn't tell whether it had run. `Refresh` in a pull request's review does the same from 2027-01-02. The other spinners of `heelr-review`, and those of `heelr-clean` and `reavr`, have no such floor.
- **A removal shows what would go before it goes.** The `heelr-clean` dialog lists each thing on the left and shows the picked one's content on the right. `Clean up` in its header removes everything listed, and `Cancel` and Esc remove nothing. A click beside the dialog doesn't close it. What can't be got back and nobody might have read, such as a learning no reflection has read, has the theme's colour for blocked. Built on 2026-12-15. Until then one line over the panel's foot said how many things there were, with `remove` and `cancel`.
- **A removal of one row asks under the row,** and names what goes with its count. `Delete` is in the theme's `blocked` colour, and `Cancel` beside it is in `muted`. A click on the row's `Remove` again closes the question. Reavr's panel does this from 2027-01-01.
- **The foot holds what's read rarely or set once.** Each thing there needs a reason, recorded below.

  | At the foot                     | Reason                                                                                               |
  | ------------------------------- | ---------------------------------------------------------------------------------------------------- |
  | `Heelr Settings`, in the panel  | It's set once, and the app draws its own `Settings` under its spaces                                 |
  | `Heelr Debug`, in the panel     | The inbox holds the news you act on. Its dialog's news, log, and state answer why something happened |
  | `Heelr Clean up`, in the panel  | It opens what's left of runs that are over, which only the news in `Heelr Debug` tells of            |
  | How long `heelr status` took    | It's read when the panel seems slow, and was at the header's right until 2026-12-20                  |
  | New commits, in a pull request  | A line under the header would move what you're reading. `Show them` is beside it                     |
  | The composer's bar, in a review | Only for a comment on a file, on the round, or on lines the page no longer shows, which have no row  |

- **`Heelr Clean up` and `Heelr Debug` are 80% of the window each way,** no taller than 4:3, with a floor of 480 high. The list on the left keeps its width, and the content takes the rest. Decided by the engineer on 2026-12-15. Until then `Heelr Debug` was 880 by 620.
- **Every other dialog has one maximum width, 968.** They're `Heelr Settings`, Space Station, New Space, Review a pull request, Demo, Doctor, Help, and Down. That's the list of sections, the page's padding, a card at its widest, which is 720, and the border. In a window where 80% of the width is less, each takes the 80%. The height follows the same rules as the two above, from the dialog's own width. New Space, Review a pull request, and Demo are as tall as what's in them, up to that height, then scroll, and keep the others' top edge. New Space and Demo are each as tall as its tallest section, so it doesn't change as you switch. In all eight, the room under the last thing on a page is at least the room at its sides, once it's scrolled to its end too, from 2026-12-24. Decided by the engineer on 2026-12-24, because a wide screen left most of each dialog empty. Until then they had the size of `Heelr Debug`.
- **Each of those eight draws its own frame,** because the app can't hold a dialog to a maximum width. `framed` in `frame.js` draws it as the app draws its own: the theme's `popover` and `border`, a radius of 8, and a shadow. A click beside the dialog closes it, except New Space, Review a pull request, Demo, and Down, which stay open.
- **A panel's foot is a row of icons at the right of its bottom edge,** as Herdr 0.1.19 draws `Settings` under its spaces. Each item is an icon alone. It names itself in a tooltip on hover, and to a screen reader. A message at the foot shows over the icons, and starts where the panel's rows and the foot's timing start, with no indent of its own. Each tooltip starts with the product's name. From left to right, the icons are `Heelr Clean up` while there's something to clean up, then `Heelr Debug`, then `Heelr Settings` at the right edge, where Herdr draws its own `Settings`. The plan has the `reavr` panel draw `Reavr Clean up`, `Reavr Debug`, and `Reavr Settings` the same way, which isn't built yet. Decided by the engineer on 2026-12-13. Until then each item was an icon and its name, from the left, and from 2026-12-09 to 2026-12-13 `Heelr Settings` was first, then `Debug`, then `Clean up`. Until 2026-12-13 the two were named `Debug` and `Clean up`. At the foot's left, the `heelr` panel says how long its last `heelr status` took, as `Status in 15 ms`, in the theme's dim colour. Decided by the engineer on 2026-12-20, when it moved from the header's right.
- **A dialog's list puts each group under a heading.** The heading takes the weight and colour of a section's heading in the content of `Heelr Clean up`, `Heelr Debug`, and `Heelr Settings`, semibold in the theme's text colour, at one size larger: 14 where that heading is 13. Its items are 13.5, as the items of every dialog's list are. It has 18 of space above it, or 4 for the first, and its items are indented 10 under it, in the muted colour. Decided by the engineer on 2026-12-18 for `Heelr Clean up`, whose group titles read as one more item. Until then a heading was 12 in the muted colour, smaller than its items, and lined up with them.
- **A path that a line is there to show has a copy icon at the line's end.** The line is the path alone, as `Heelr Debug` shows the state folder's, or says where something is kept, as the `Kept in` line of `Heelr Settings` does. The icon copies the full path alone, and shows a tick in the accent colour for 1.5 seconds. A path a sentence mentions in passing has none, and nor does one in a list. Decided by the engineer on 2026-12-24.
- **A dialog of settings is laid out as `Heelr Settings` is,** from 2026-12-23. It has a list of sections with an icon each, in the accent colour for the shown one. Under the section's name is a card of the darker colour with a thin line between rows. A row has its name and description at the left and its control at the right. A long text box takes the card's width under its name. A role's model has three columns, `Agent`, `Model`, and `Effort`, named once over the card. Where the card is too narrow for both, they go under the role's name, each with its own name over it. New Space and `Heelr Settings` draw them alike, and from 2026-12-24 both have their settings in `General`, `Review`, and `Models`, in that order. Help, which has no controls, has the same list and cards from 2026-12-24, for `Commands` and `Keys`. The sizes are `LOOK`, which each mod holds a copy of because a mod can't import another's file, and a test compares the copies.
- **A dialog marks what to fix, not what changed.** A list's item with something wrong has a triangle in the theme's `blocked` colour, and one with something still to choose has it in the warning colour, `ansi3`, each with the reason in its tooltip. A button that can't work is greyed, and its tooltip says why. New Space and Demo do this from 2026-12-23.
- **A dialog with no list of sections gives its cards the whole width.** Space Station does this from 2026-12-24, because its rows hold what agents say. `Review a pull request` does from 2026-12-30.
- **A terminal's address has a column of its own, which never wraps.** The column is wide enough for `tmmm`, a `t` and three of the interface font's widest characters, and a longer address is cut at its edge, so the columns after it line up from row to row. Built on 2026-12-20: [docs/dock.md: A terminal's address](docs/dock.md#a-terminals-address).
- **A row that opens has `▸` before it, and `▾` once it's open.** A thread's box and, from 2027-01-02, a pull request's check have it. What a check shows is under its row, with its button, and not in a bar at the top.
- **One click for each row of a list.** The app takes no click handler from an element inside a list, so a row is one target. A row that needs several actions puts them side by side and works out which was clicked from the pointer's place. Move them into the row's own elements when the app allows it.
- **What waits on you comes first.** The panel shows the inbox, then the herd, and at the right of its foot the icons of `Heelr Clean up` when there's something to clean up, then `Heelr Debug`, then `Heelr Settings`. Within the inbox, the most urgent item is first.

## Colour

### The brand

The mark and the lockups in `website/pages/assets/brand/` are traced from the blue heeler illustration. Five colours come from the dog, and three from what's around it. Every other surface takes its colours from them.

| Name       | Value     | Where the brand uses it                  |
| ---------- | --------- | ---------------------------------------- |
| Navy       | `#051737` | The dog's outline, and the wordmark      |
| Blue       | `#6079a4` | The coat, and the wordmark's `r`         |
| Light blue | `#adbcd5` | The coat's shading                       |
| Orange     | `#f1a85c` | The tan markings                         |
| White      | `#f0f0f1` | The fur, and the wordmark on a dark page |
| Slate      | `#4a5670` | The tagline                              |
| Cream      | `#f4efe6` | The background of a light page           |
| Night      | `#0e1626` | The background of a dark page            |

Orange is the one warm colour. Use it for a single point of emphasis, never for text on a light background, where its contrast is under 4.5 to 1.

Until 2026-12-03 the brand was drawn in six other colours, from ink `#0f1820` to cream `#f6eddd`. The third brand pack took its colours from the illustration, and the roles, the report, and the diagrams followed.

### Roles

A view names a colour by what it's for. The table gives each role's value where Heelr chooses the colours itself: the progress report today, and heelr.dev when it has pages of its own.

| Role          | Light     | Dark      | Used for                                        |
| ------------- | --------- | --------- | ----------------------------------------------- |
| `bg`          | `#f4efe6` | `#0e1626` | The page                                        |
| `surface`     | `#ffffff` | `#17223a` | A card or a table on the page                   |
| `text`        | `#051737` | `#f0f0f1` | Body text                                       |
| `muted`       | `#4a5670` | `#a7b2c8` | Labels, times, and other secondary text         |
| `line`        | `#d9dde6` | `#2a3b5d` | Borders, and the empty part of a progress bar   |
| `accent`      | `#6079a4` | `#6079a4` | The filled part of a progress bar, and a marker |
| `accent-text` | `#3f5687` | `#9db1d6` | Text that carries the accent, such as a kind    |
| `good`        | `#2f7a4d` | `#7fc79a` | Ready, approved, done                           |
| `warn`        | `#756000` | `#f0b85a` | Waiting on you                                  |
| `bad`         | `#b3312b` | `#f08a80` | Failed, stopped                                 |

- **Text keeps a contrast of at least 4.5 to 1** on `bg` and on `surface`, in both themes. Check a new value against both before you use it. `accent` is for fills and marks alone, because it doesn't reach 4.5 to 1 on the light backgrounds.
- **Every page has a light and a dark theme.** It follows the reader's `prefers-color-scheme`, and a page a reader keeps open, such as the progress report, also has an Auto, Dark, and Light toggle that it remembers.
- **A diagram uses the same roles.** `assets/architecture.svg` and `assets/reviews.svg` set them as custom properties in their `<style>`, for light and dark.
- **A diagram paints its own background.** GitHub can show a README in a theme other than the operating system's, and a transparent diagram would then put light text on a light page.

### In the Herdr app

- **A mod takes its colours from the app's theme.** The mods read `theme()`, so a Heelr view looks like the rest of the app in any theme. A mod names no brand colour.
- **A diff's added and removed lines are an exception.** The review pane fixes two pairs of colours, because a theme's own are too pale to tint a line with. [`review.colours`](docs/settings.md#heelrs-settings) picks the pair, from 2026-12-23: `green-red`, the default, or `blue-orange` for a colour-blind reader. The marks beside its scrollbar have the same colours, at full strength. A line's number is tinted more strongly than the line, and its changed words most. A line you pick keeps its tint, and a bar in the accent marks the pick.

  | Pair          | Added     | Removed   | Contrast on `catppuccin-mocha` | Contrast on `paper` |
  | ------------- | --------- | --------- | ------------------------------ | ------------------- |
  | `green-red`   | `#2ea043` | `#f85149` | 4.9 and 4.9                    | 3.4 and 3.4         |
  | `blue-orange` | `#0e8fb8` | `#d9730d` | 4.4 and 5.0                    | 3.7 and 3.3         |

  The first contrast of each cell is the added colour's, and the second the removed one's.

  - **The blue leans to cyan, away from the accent.** Most themes have a blue accent, and it marks a picked line and the thread the keys act on.
  - **Blue and orange stay apart in each simulated colour blindness.** Their distance in OKLab, times 100, is 20 with protanopia, 24 with deuteranopia, and 29 with tritanopia. Green and red have 10, 6, and 36. The simulation is Machado, Oliveira, and Fernandes's of 2009, at full severity.
  - **A sign or a place says the same as the colour.** A line has `+` or `−`, a file its letter, and a mark beside the scrollbar its half of the strip. A Markdown document has the colour alone.

- **The panel's label is the other exception.** It draws the brand's mark, `website/pages/assets/brand/panel-mark.svg`, as an image in its own colours, left of the space's name, so the panel's mark matches the one Herdr draws for itself. The mark is the favicon without its tile, so the dog draws on the panel's own background, and the favicon keeps its tile for a browser's tab. It keeps its own colours, so its navy outline has less contrast on a dark theme and its white fur less on a light one. The engineer looked at it on their dark theme and chose it on 2026-12-19. Every other icon a mod draws takes the theme's colours. Decided by the engineer on 2026-12-18.
- **A colour says one thing in every view.** A finding's colour says what happens to it, and an inbox item's colour says how urgent it is. Don't reuse either for decoration.
- **The tab bar's Heelr icon takes the colour of the most urgent inbox item in any space:** the theme's `blocked` for what's blocked or failed, then `done` for a run that's ready, then `idle` for a turn that ended, a delivery whose review waits for `heelr up`, or a space you paused. With nothing waiting, it takes `working` while any Heelr agent works, and is muted otherwise. An inbox item's colour wins over `working`, because it waits on you. Its label for a screen reader says the same in words. It has no tooltip, because the popup it opens shows the same, from 2026-12-19. Decided by the engineer on 2026-12-18.
- **The doctor shows each check's outcome as an icon.** A pass is a tick in the theme's ANSI green, `ansi2`. A warning is a triangle in its ANSI yellow, `ansi3`. A failure is a crossed circle in `blocked`, and a check that didn't run is a slashed circle in `dim`. The word is the icon's tooltip and its label for a screen reader. What to fix comes first: failures, then warnings, then the rest. `heelr doctor` keeps the words in a terminal, in green, yellow, and red, in the same order. Decided by the engineer on 2026-12-23, except the slashed circle, which the brief left open. Until then the dialog showed the words, and `ok` took `done`, which is blue in many themes.
- **A pull request's check has its state in words and in colour:** failed in `blocked`, running in `working`, passed in `ansi2`, skipped in `dim`, and one Heelr can't place in `ansi3`. Built on 2027-01-02. When GitHub couldn't be asked, the header's `Couldn't check` is in `ansi3` too, because what it shows might be out of date and nothing failed in the pull request itself. Its tooltip says why. Decided by the engineer on 2027-01-02.
- **Green and yellow are ANSI colours because the theme names neither.** `done` says a run is ready, and `idle` says a turn ended and is a grey. A theme loaded from a file takes `working` from ANSI yellow, `blocked` from ANSI red, and `done` from ANSI blue, as `src/settings.rs` in herdr-app at `11ca88f` sets them. So there a warning has `working`'s colour. The two share a view only in how a pull request's checks stand, where each has its word. The yellow was decided by the engineer on 2026-12-19.

## Words

- **Follow [AGENTS.md: Writing style](AGENTS.md#writing-style)** for every word a view shows: Australian English, plain words, and no filler.
- **An action has one name in every view.** `Fix it`, `Leave it`, `Ask`, `Finish review`, and `Clean up` read the same in the panel, the pane, and the CLI's output. A panel's foot puts the product's name before it in a tooltip, so the `heelr` panel's broom is `Heelr Clean up`. A new view uses the name that exists.
- **A label says what a click does or what a thing is.** A state that could surprise you is said in words, and not by colour or a mark alone. A decision goes only when the review is finished, so the box says `Sent when you finish the review`.
- **Write _Heelr_ for the product and `heelr` for the CLI,** as the app writes Herdr. The lockup's own lettering is lower case, and that belongs to the lockup alone.

## Sizes and parts

The review pane has these from 2026-12-22. A mod takes them when it next changes.

- **Type:** 11 pixels for a label or a chip, 12 for a control, 13 for text, and 15 for the run's name.
- **Spacing:** 4, 8, 12, and 16. **Radius:** 4 for a chip, 6 for a control, and 8 for a box.
- **A button** is 24 high with a border. A view has one main button, filled with the theme's `solid`, or with its accent once nothing else is left to do first. A chosen one has a tick.
- **A line that `heelr` printed starts with a capital in a dialog,** unless it starts with a command, a path, or a name in backticks. A status word that a view shows on its own, such as `needs you` or `in review`, stays in lower case. The CLI's own output keeps its lower case. The menu's dialogs do this from 2026-12-23, with `capitalised` in `mods/heelr-menu/logic.js`.
- **A button's first letter is its key.** Every label starts with a capital. When a letter key presses the button, it's that letter, drawn slightly bolder, with no separate letter after the label. A screen reader's label names the key, and no tooltip does, because the letter already shows it. The letter is drawn twice, 0.8 pixels apart, because the app's text font has one weight. A button whose key isn't its first letter has the key after its label, in `muted`: `Description` in a pull request's review has `b`, which is the key of a run's `Brief`. A button with no letter key has no bolder letter, as in `New Space` and the form of `Run Demo`, where a letter types into a field. The review pane and, from 2026-12-23, the `Down`, `Doctor`, and `Help` dialogs, and `Run Demo` while a demo runs, have letter keys. Two buttons that can be pressed at once never share a letter: reword one, or leave it without. A key that isn't a letter, such as `Ctrl+Enter`, follows the label in muted text. Decided by the engineer on 2026-12-22.
- **A key on a filled button is quieter than its label.** It has the label's colour at an opacity of 0.7 on `solid`, and 0.85 on an accent, where 0.7 would leave it under a contrast of 4.5 in some themes. A plain button's key is in `muted`. `KEY_OPACITY` in the `logic.js` of `heelr-review` and `heelr-menu` holds the numbers, from 2026-12-26.
- **A choice between two ways to show one thing is one control,** with its halves joined in one border and the one that shows filled in. A click anywhere on it switches, and its tooltip says what the click does, with its key. It's never two buttons side by side. The review pane's source and document of a Markdown file is one. Decided by the engineer on 2026-12-22.
- **The ends of a group of buttons follow the group's outline.** The app clips a child to a rectangle and never to a curve, so `overflow_hidden` leaves a filled or hovered end with square corners. Give each end a radius of its own, one less than the outline's, as for the first and last rows of a card that fill on hover. The review pane does this from 2026-12-23, and the other mods from 2026-12-24.
- **A button that shows or hides a part of a view is lit while the part shows,** with the accent for its border and `selected` for its fill. Its label stays the same. `Whole file`, and `Brief` on `Overview`, are drawn this way. A preview lights the button too, and doesn't change what it was set to: a click on the run's name, or a pull request's title, shows `Overview` with the brief or the description, and a second click goes back. The name's hint says which it does: `Show the brief`, then `Go back`.
- **A control that's an icon alone names itself and its key in its tooltip,** and to a screen reader, because it has no letter to draw bolder. The key is the first letter of what the tooltip says it does. An icon that turns something off and on again keeps one key, from what it says while the thing is on. The icon that hides the review pane's list is Herdr's own for its sidebar, 26 square with no border. It says `Hide the list`, then `Show the list`, and `h` presses both. What hides a part of a view leaves its icon in reach when that part is gone.
- **A key that decides moves on, and a click stays.** In the review pane, `f` and `l` show the next thread to decide, and a click on the same button moves nothing. `a` stays for the answer. A key that's held down counts once, except one that only moves. Decided by the engineer on 2026-12-22.
- **A chip** is 18 high with a border and no fill. Its colour and its words both say what happens.
- **A list row** is 28 high.
- **The marks beside a scrollbar** are a strip 12 wide at the page's right edge, outside the scrollbar. Changes take 7 of it and threads the last 4, so neither covers the other. A removed block's mark is in the left half of the 7, and an added one's in the right, and a thread's mark has the colour of its id in the list. A mark is at least 3 high. A page that fits on the screen has none, and the strip's room stays empty so the lines don't wrap again.
- **A thread's box, and the composer's,** is `raised` with a border and four round corners. The edge at its left is 2 pixels wide and follows the corners, in the accent for the box the keys act on and in the border's colour for any other. The composer in a thread is part of that thread's box.

## Not decided yet

- **Type, spacing, and radius elsewhere.** The other mods use the app's sizes, and the report uses the system font at 16 pixels.
- **The parts every view draws.** A header bar, a banner, and a dialog each need one look and one behaviour. Each mod draws its own, and only the review pane draws the parts above.
- **One source for the names and values.** [PLAN.md: Design](PLAN.md#design) plans one file that `just` writes out as a JavaScript module for the mods and as CSS custom properties for the site and the report. Until then, the table above is the source, and `crates/heelr/src/report.css` copies it by hand.
- **heelr.dev's theme.** The site uses Zensical's default palette. It takes the roles above when it gets pages beyond the landing page.
- **The panel's `Reviews` section.** [docs/review-surface.md: Finding a review again](docs/review-surface.md#finding-a-review-again) designs it, and it's the first new part to be built under this file.
