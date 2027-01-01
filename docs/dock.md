# Docking the panel

`heelr dock` puts Heelr's panel, Reavr's panel, and a signal into a layout of the Herdr app, and `heelr undock` takes them out. Both change one file, `layouts/<name>.json` in the app home, and the app applies the change at once.

```sh
heelr dock                      # into the layout the app shows
heelr dock --layout my-layout   # into a layout you name
heelr undock                    # out again
```

`--app-home <folder>` names the app home. Without it, both read `HERDR_APP_HOME`, then `.config/herdr-app` in your home folder. When the window is on Windows and the CLI is in WSL, pass the Windows folder, such as `/mnt/c/Users/<you>/.config/herdr-app`.

## What it adds

| Node id        | Where                                               | What it shows                                                                                      |
| -------------- | --------------------------------------------------- | -------------------------------------------------------------------------------------------------- |
| `heelr-column` | Last in the row that holds the shown tab            | Both panels, one under the other, 400 px wide, between 300 and 900                                 |
| `heelr`        | First in that column, with half its height          | Heelr's panel                                                                                      |
| `reavr`        | Under it, with the other half                       | Reavr's panel, for the pull requests you opened                                                    |
| `heelr-signal` | After the list of spaces, in the node that holds it | Nothing: it has no height, and it works out what the tab bar's Heelr button shows, for every space |

- **It adds a block only when the layout has no node of that id.** Move or resize a block in the file and `heelr dock` leaves it there. A second run writes nothing.
- **Nothing else in the layout changes.** Your tab bar, your panels, and every other node keep their mods and their sizes. The keys keep the order the app wrote them in.
- **What you resized or hid stays.** The app keeps those in `layouts/.state/`, apart from the layout file, and drops one only for a field the file changed.
- **A layout with no place for a block is refused, and isn't written.** The panel needs a row that holds the block with `"tab": "active"`. The signal needs a node with the id `spaces`, or one the mod `spaces` draws.
- **A `heelr-line` node from before 2026-12-19 is left as it is.** Neither command knows that id any more, and `heelr doctor` says nothing of it. The `heelr` mod draws nothing in it and asks `heelr` nothing. The node keeps the last height the layout gave it. That's 30 pixels unless you dragged it, which shows as a blank strip under the list of spaces. It can also be 0 pixels and out of sight, because the mod before 2026-12-19 shrank the line to nothing in a space Heelr had nothing in. Either way, remove it from your layout by hand.
- **`heelr undock` removes the panels and the signal by their ids, wherever they are.** The column goes too, unless it holds a block of yours. When `heelr dock` made every one of them, a layout the app wrote comes back byte for byte.
- **The file is written the way the app writes one:** two spaces a level, with a line break at the end when the file had one. A layout you formatted another way by hand keeps its nodes and the order of its keys, and takes that format. The app does the same to a layout when it writes it.

### Reavr's panel

Built on 2027-01-01. The app splits a dock from the layout file: a `column` node draws its children one under the other, and you drag the border between them.

- **Reavr's panel goes in only when the app home holds its mod,** `mods/reavr/`. Without the mod, the app shows `main` in place of the layout at its next start. So until then there's no column, and Heelr's panel alone has the place and the width the table gives the column. `heelr dock` says when it leaves the panel out, and its `--json` has `reavr` as `false`. `heelr doctor` asks for the panel by the same rule.
- **A layout that had Heelr's panel gets Reavr's on the next `heelr dock`.** The column takes the place of Heelr's panel and the width you gave it, by hand in the file or by dragging. `heelr dock` reads a dragged width from `layouts/.state/<name>.json`, and never writes there. When you changed the size in the file after the drag, the file's wins, as it does in the app. When you hid Heelr's panel, it stays hidden.
- **When Heelr's panel is already in a column, Reavr's goes under it there,** and nothing else in that column changes.
- **After an undock that kept the column,** because it holds a block of yours, `heelr dock` puts both panels back in it.
- **With both panels hidden, the column is hidden too.** Heelr's signal hides `heelr-column` once neither panel shows, and shows it again with either, as [the Reavr button](#the-tab-bars-reavr-button) does. Otherwise its width would stay as an empty strip, because the app gives a column its width whatever is in it: `sized` in herdr-app's `src/window.rs`, read at `c42f0c05`.

## A layout the app ships

The app replaces `main`, `terminals`, and `win98` on every start, and moves an edited one aside. So for a layout the app ships, `heelr dock` copies it to `layouts/heelr.json` and docks into the copy. It prints the command that shows it: `herdr-app do layout.switch --name heelr`.

- **A `heelr.json` that's already there is docked into as it is.** The app's layout isn't copied over it, so what you changed in it stays.
- **The `heelr.json` that `just install-layouts` made is refused.** It names the tab bar `heelr-tabs` and already has Heelr's panel and signal, so `heelr dock` says to delete it and `mods/heelr-tabs/`, and writes nothing.
- **The app never updates a copy.** After an app update changes `main`, delete `layouts/heelr.json` and run `heelr dock --layout main` again to copy the new one.
- **`heelr undock` on a shipped layout takes the blocks out of `heelr.json`,** and does nothing when there's no such file. To go back, run `herdr-app do layout.switch --name main` and delete the file.

`heelr dock` reads which layouts the app ships from `installed.json` in the app home, where the app lists each as `layout:<name>`.

## Hiding and showing the panel

- **A click on the tab bar's Heelr button,** when you've added it as [The tab bar's Heelr button](#the-tab-bars-heelr-button) says, runs `layout.toggle` on the node `heelr`.
- **`Heelr: show or hide the panel` in the command palette** runs the same command. In a layout Heelr isn't docked into, the app answers `no node "heelr" in the shown layout`.
- **For Reavr's panel,** there's [a button of its own](#the-tab-bars-reavr-button) and `Reavr: show or hide the panel` in the command palette. Both run `layout.toggle` on the node `reavr`.
- **A key, when you want one.** Add `"ctrl-shift-h": "layout.toggle:heelr"` to `keys.json` yourself. Heelr doesn't write that file, because the app stops adding its new default keys to a `keys.json` that anything has edited.

## The tab bar's Heelr button

A layout has one tab bar mod, and the buttons for Files and Changes are written into it, so Heelr can't add a button there. To have one in a tab bar mod of your own, add this to its `render`, before the window buttons:

<!-- cspell:disable -->

```js
.child((() => {
  const panel = findNode(root, "heelr"), on = panel && !panel.hidden;
  const signal = shared("heelr-signal") ?? { colour: "muted", label: "Heelr" };
  return h_flex().id("panel-heelr").h(26).px(8).gap(5).flex_none().items_center().rounded(6)
    .text_size(12).bg(on ? t.selected : t.chrome).text_color(on ? t.foreground : t.muted)
    .hover(s => s.bg(t.hover)).on_mouse_down("left", stop)
    .accessibility_label(signal.label)
    .on_hover(over => setShared("heelr-hover", over))
    .on_mouse_move(({ bounds: b }) => {
      const a = shared("heelr-anchor");
      if (a?.x !== b.x || a?.y !== b.y || a?.width !== b.width || a?.height !== b.height)
        setShared("heelr-anchor", { x: b.x, y: b.y, width: b.width, height: b.height });
    })
    .on_click(() => run("layout.toggle", { id: "heelr" }))
    .child(svg("mods/heelr/heelr.svg").size(14).text_color(t[signal.colour] ?? t.muted))
    .child("Heelr");
})())
```

<!-- cspell:enable -->

It uses `root`, `findNode`, `stop`, and `t` as the app's `sheet-tabs` mod defines them, and `shared` and `setShared`, which it imports from `herdr`, in herdr-app at `11ca88f`. A tab bar mod of another kind needs the same names.

- **The icon's colour says what Heelr needs, in every space.** It takes the theme's colour for the most urgent thing that waits in any space: `blocked` for what's blocked or failed, then `done` for a run that's ready, then `idle` for a turn that ended, a delivery whose review waits for `heelr up`, or a space you paused. With nothing waiting, it's the theme's `working` colour while any Heelr agent works, and muted otherwise. Its label for a screen reader says the same in words, such as `Heelr: 2 waiting on you, 3 agents working`. It has no tooltip, which opened over the popup and said what the popup's rows say: the engineer took it out on 2026-12-19.
- **A click hides or shows the panel,** as before.
- **Resting the pointer on it opens a popup under it,** after a quarter of a second, with the popup's right edge under the button's. The signal places it from `heelr-anchor`, and opens nothing until the button has shared it. Until 2026-12-19 the popup opened at the pointer, so one that opened after the pointer had moved, such as onto the panel's foot, opened there. It lists a row for each space with a live drover, herd, or watcher: the space's name, its drover's status or `paused`, and how many things wait there. A click on a row shows the space and focuses its drover, with `space.select` and then `agent.focus`. Under a divider are `Space Station`, `New Space`, `Review a pull request`, `Run Demo`, `Doctor`, and `Help`. [Space Station](#space-station), [New Space and Demo](#new-space-and-demo), and [Pull requests: In the app](pull-requests.md#in-the-app) say what the first four open. `Doctor` opens a dialog of every check `heelr doctor` makes, with an icon for its outcome, its summary, and its fix, and what to fix first. `Run again` runs the checks again, with a spinner beside it while they run, and the line under the title gives the time the last check ended: [Doctor](doctor.md). `Help` opens a dialog with a link to heelr.dev and two sections: `Commands`, shown first, has the commands you run, and `Keys` has the keys each of Heelr's views takes, under the view's name. Until 2026-12-24 both were on one page. Both run `heelr` on this machine when its `heelr` answered the signal, and otherwise on the first machine whose `heelr` did, so a window on a machine with `hc` alone opens both. A machine whose `heelr` couldn't answer gets one line under the rows, in the theme's `blocked` colour, with the first line of the error alone, such as `Couldn't ask heelr: error: unexpected argument '--all' found` from a `heelr` older than the mods. The popup closes on Esc, on a click beside it, and 0.4 seconds after the pointer leaves both it and the button.

The button reads one value the app shares between mods, `heelr-signal`, and sets two, `heelr-hover` and `heelr-anchor`. `heelr-anchor` holds the button's bounds in the window, from each move of the pointer over it, and it changes only when the bounds do, so a move redraws nothing. Heelr's mods do the rest: the signal writes the first and opens the popup, and the `heelr-menu` mod draws the popup and each dialog: [Space Station](#space-station) and [New Space and Demo](#new-space-and-demo) say what three of them do. The dialog for a pull request takes a number or a link, and sets `heelr-pull` to the link that `heelr` gives for it. The signal answers in `heelr-pulls`, and keeps where each review is in `heelr-reavr`.

## The tab bar's Reavr button

Built on 2027-01-01. For a button that hides and shows [Reavr's panel](#reavrs-panel), add this to the same tab bar mod, after the Heelr button's code:

<!-- cspell:disable -->

```js
.child((() => {
  const panel = findNode(root, "reavr"), on = panel && !panel.hidden;
  const column = findNode(root, "heelr-column"), empty = column?.children.every(n => n.hidden);
  if (column && empty !== !!column.hidden) run(empty ? "layout.hide" : "layout.show", { id: "heelr-column" });
  return h_flex().id("panel-reavr").h(26).px(8).gap(5).flex_none().items_center().rounded(6)
    .text_size(12).bg(on ? t.selected : t.chrome).text_color(on ? t.foreground : t.muted)
    .hover(s => s.bg(t.hover)).on_mouse_down("left", stop)
    .accessibility_label("Reavr")
    .on_click(() => run("layout.toggle", { id: "reavr" }))
    .child(svg("mods/heelr-menu/git-pull-request-arrow.svg").size(14).text_color(t.muted))
    .child("Reavr");
})())
```

<!-- cspell:enable -->

The two lines about `heelr-column` hide the column when neither panel shows, and show it again. Heelr's signal does the same, but it isn't drawn while the sidebar is hidden, and then it takes up to 5 seconds. [Pull requests: Reavr's panel](pull-requests.md#reavrs-panel) says what the panel shows.

## Letter keys

A button's first letter presses it in every dialog the menus open but New Space, `Review a pull request`, and Demo's form, where a letter types into a field. The letter is drawn bolder, and a screen reader's label names it while the button can be pressed.

| Dialog          | Keys                                                                          |
| --------------- | ----------------------------------------------------------------------------- |
| `Heelr Down`    | `D` for `Down` and `C` for `Cancel`, then `C` for `Close`                     |
| `Doctor`        | `R` for `Run again`, `C` for `Close`                                          |
| `Space Station` | `C` for `Close`                                                               |
| `Help`          | `O` for `Open heelr.dev`, `C` for `Close`                                     |
| `Run Demo`      | While a demo runs, `E` for `End the demo` and `C` for `Close`, else no letter |

A key does nothing on a greyed button, with a modifier held, or while a list is open, and a key that's held down counts once. `letterPress` in `mods/heelr-menu/logic.js` is the rule. The app doesn't say on X11 that a key is held, so a key pressed again within 1 second without a key-up counts as held. X11 repeats a held key after 660 ms by default. The limit is there because a key-up can go to another window, such as the browser that `Open heelr.dev` opens, and the key would otherwise count as held from then on. `Esc` closes every dialog. `Heelr Up`, `Heelr Pause`, and `Heelr Resume` open no dialog, so they have no keys. Built on 2026-12-23.

## Space Station

`Space Station` shows every space's drover in one dialog. While it's open, the signal runs `heelr status --all --json` on each machine: every 5 seconds, and when a terminal changes in any space, as [the panel](#when-the-panel-asks-heelr-again) does. `stationOf` in the `heelr` mod's `logic.js` works out what it shows with the panel's own functions, so the two agree, and `station.js` in `mods/heelr-menu` draws it.

- **`heelr status --all` lists each space with a live drover or herd, or with something in its inbox.** Each has the report `heelr status` gives it, from one listing of `hc`'s terminals and one `hc get` for each. A live space that can't be read has why in `error`, and one with no live drover or herd is left out. It only reads, so it starts no watcher and takes `news.days` from your own settings alone.
- **The rows are in the order of whose move it is,** and among equals the longest wait is first. A wait that heelr has no time for, such as a drover's question, comes after those with one.

  | A space is | When                                                                                                 |
  | ---------- | ---------------------------------------------------------------------------------------------------- |
  | Waiting    | Its inbox holds something                                                                            |
  | Blocked    | Its inbox is empty, and an agent such as a reviewer is blocked or failed, or the space can't be read |
  | Working    | An agent works                                                                                       |
  | Quiet      | None of these                                                                                        |

- **`quiet` doesn't mean that nothing waits on you.** A drover that asks in plain text ends its turn, `hc` reports it `idle`, and the inbox doesn't list it. So its row shows what the drover last said, and the first count is `In your inbox`.
- **A row says each thing once.** It has the space's name, its drover's status and last line, the first three things in its inbox, and the first three runs that aren't in the inbox, with a count of the rest. A question or a permission that a drover waits on shows only as what waits. Beside any other item, such as `not told`, the row shows what the drover last said. A run in the inbox has one line: why it waits, its worker's progress while the worker is live, and how long it has waited.
- **Any other run has** its progress and how its review stands, from `review_news`. That's the run's latest news, with two exceptions. A run keeps `changes requested` while its worker makes them, and one whose latest news is `ready` has none while its worker has a change to make. New work ends `approved` and `in review`, so neither stays once the worker's turn makes news. A worker that Heelr starts again in a new terminal keeps its run's state, but keeps `approved` only while the delivery stands.
- **The counts are** what's in your inbox, the agents blocked, the agents working, the runs in hand, and the longest wait. A blocked worker is in both of the first two.
- **A click on a row opens the space and closes the dialog.** It does nothing else. A space the app has closed takes no click, and its tooltip says so.
- **When a machine's `heelr` can't answer,** its rows stay, and the dialog's foot says why and how old they are.

Built on 2026-12-24 for [heelr#233](https://github.com/si618/heelr/issues/233). The order by whose move it is and the counts come from cockpit's Home: [cockpit](comparisons.md#cockpit).

## New Space and Demo

Two dialogs under the tab bar's Heelr button start a space or a demo without flags. Each has `Start` and a close button in its header, and says what failed at its foot. `Ctrl+Enter` starts and `Esc` closes in both. While a demo runs, Demo's buttons have [letter keys](#letter-keys).

- **New Space takes** a name, a folder, a playbook, the first request to the drover, `Debug`, and each setting `heelr settings show --folder` lists, which is all of them but `review.layout` and `review.colours`. `Start` makes the space with the app's `space.new`, then runs `heelr up --space <id> --folder <folder>` for it.
- **New Space lists its sections on the left,** as `Heelr Settings` does: `Space`, `General`, `Review`, `Models`, and `Pull request`. The middle three have the settings, names, icons, and order of [`Heelr Settings`](settings.md#heelrs-settings) from 2026-12-24, and a test compares the two. Until then `Models` was first of the three and `General` was `Other settings`, the last. Demo has `Demo`, `Review`, `Models`, and `Pull request`, drawn by the same code from 2026-12-23. A section with something to fix has a triangle, with why in its tooltip. It's red for what's wrong, such as a folder that isn't a full path or what `heelr` refused. While `Space` only lacks a folder, it's the warning colour. `Start` is greyed until `Folder` holds a full path, with the reason in its tooltip, and `Ctrl+Enter` then says it at the foot and moves to the field. A refused start opens its section, whose triangle stays until that value changes. What `heelr` says of a folder or refuses greys nothing, because the fix can be outside the dialog: `Start` asks `heelr` about the folder again before it makes a space. `startProblems` in `mods/heelr-menu/logic.js` is the rule. What you typed stays as you switch.
- **`Models` has a row for each role,** with its agent, model, and effort. The agent list has `Claude Code`, and `Pi`, `Codex`, and `Antigravity` greyed, so it sends nothing. The effort is greyed until [step 6 of Models](../PLAN.md#steps). Beside the role's name, the three stay on one line, and the model's box gives up what rounding to the screen's pixels adds. Until 2026-12-24 the row could wrap there, so at a scale such as 1.0667 the effort went to a second line. `modelBoxes` in each mod's `logic.js` has the widths.
- **`Folder` is a dropdown that also takes a typed path.** It lists the folders of the open spaces on the machine, the shown space's first, each with a space's name. A space at home isn't listed, because the app doesn't say where that is. A folder that's gone, such as a removed worktree's, is dropped from the list just after the dialog opens, from 2026-12-23. `git -C <folder> --version` says so on the space's machine. The folder stays when git can't tell, such as when the machine doesn't answer or git isn't in English. A typed path isn't checked this way: `heelr` says what's wrong with it. The box's tooltip has the whole path. An empty `Name` shows the name the app will give the space once the folder is chosen: its Git checkout's folder, or else the folder. In a folder that has a space, a note says `Heelr already works in this folder`, or that a space does, and `Start` still works.
- **Under `Reviewer`, an `Alternate reviews` switch is greyed and off.** A second reviewer on every other round is [designed](../PLAN.md#alternating-reviewers) and not built, so it sends nothing.
- **A role with no model of its own says whose it takes,** such as `Same as Worker: Sonnet`, and follows what you pick. A role's own setting wins at any level over the role it falls back to, as in `heelr`.
- **A model is a dropdown that also takes a typed name.** It lists what the space would get with none picked, then Claude Code's aliases, each under a readable name such as `Opus`. `Opus` typed in any case sends `opus`, and a full model name is sent as typed. The names are in `MODEL_NAMES` in `mods/heelr-menu/logic.js`, and they're suggestions.
- **New Space opens with the cursor in `Folder`,** the one field a start needs, with its list closed. While it's empty, `Choose a folder` shows under it in the warning colour. Until 2026-12-23 the cursor started in `Name`.
- **Each title names the machine it acts on** when that isn't this one, as `New Space on wsl`.
- **The keyboard keeps its place.** After you pick a playbook, the keyboard goes back to the field that had it. `Tab` moves through `Name`, `Folder`, and `First request`, where it indents, because the app's multi-line box takes it.
- **The playbook's box is as wide as a model's,** 198, at the right edge, and its description takes the rest of the row. A name too long for the box or its list is cut, and its tooltip gives it whole. The row is always as tall as the listed playbooks' longest description needs, and Demo's `Agents` row as its longest text, so a pick moves nothing. A description over about three lines is cut, and its tooltip gives it whole. Built on 2026-12-24. Until then the box was 440 wide.
- **Demo says how many agents a start brings,** under its title and beside `Agents`: a drover, for each task a worker and the playbook's reviewers, and since 2026-12-23 the reflector that the demo's end starts. It says `at least`, because a verifier starts only when a review finds something. The reviewers come from `heelr playbook list --json`.
- **The keyboard works in an open list:** `Up` and `Down` move, `Enter` picks, and `Esc` closes the list alone. The app's `Select` and `Combobox` draw nothing and leave the arrow keys to the mod, so each list is a `Popover` with its own highlight. The lists in `Heelr Settings` do the same, with a copy of `listKey`, and a test compares the two.
- **Both are laid out as `Heelr Settings` is,** with its sizes: cards of rows, and a list of sections with icons. `card.js` in `mods/heelr-menu` holds the card and the list.
- **The two dialogs are as tall as what's in them,** up to the height of the other dialogs, then scroll. Their top edge and width are the others'. Each lays its sections side by side, the shown one in view, so it's as tall as its tallest and doesn't change as you switch.
- **In a narrow window each row's controls sit under its label,** and the list of sections narrows. That's a dialog under 932 pixels wide, so a window under 1165 at the app's normal zoom. In `Models`, `Agent`, `Model`, and `Effort` then sit over each role's own boxes, so a name stays with its box where the boxes wrap. Until 2026-12-23 they stayed over the card, away from the boxes, and `Effort` was cut off in the narrowest windows.
- **Only what you change is sent.** Each setting shows the value the new space would get, and where it's from, from `heelr settings show --folder`. An edit to `.heelr.json` that you haven't committed shows for the drover alone. `--playbook`, `--prompt`, `--debug`, and a `--set` for each setting are left out until you fill them in, so a later change to your own setting still counts. `Reset` takes a change back. It's right before its control, as in `Heelr Settings`, from 2026-12-24. A count or a switch you put back to the value it started from counts as unchanged, from 2026-12-24, until the space is made.
- **The folder is a full path.** `Browse…` opens the system's picker, which is this machine's, so for another machine you type it. A reviewer's own model shows only when a file already sets it: set any other with `heelr settings set --space`.
- **When `heelr up` fails, the space stays** and the dialog keeps what you typed. `Try again` runs `heelr up` in that space, so `Name` and `Folder` are fixed once it's made. To use another folder, close the dialog. The app can also make the space after the dialog stopped waiting. The next `Start` goes on with that space if the form still has the folder, name, and machine asked for, and no other new space matches. Otherwise `Start` makes a new space, and the late one stays in the sidebar for you to close. A start uses the form as it was at the press, and the fields are dimmed and take no change until it ends. A setting or a playbook that the failed run had already written stays in the space, even if you then reset it. A count or a switch you put back by its control is sent, so it replaces what the failed run wrote.
- **Demo takes** fake or real agents, fake at first, a playbook, `Tasks`, `Artifact`, `Debug`, models, and three review settings, as [`heelr demo`](demo.md) does. `Tasks` is one task a line, and holds the demo's own two at first. With none or a fourth, `Start` is greyed and says why. Models start from your settings, and the review settings from Heelr's defaults. With fake agents `Models`, `Review`, `Tasks`, and `Artifact` are greyed, and nothing is sent for them. While a demo runs, which `heelr demo status` says, it shows that demo and `End the demo` instead. When `heelr` couldn't say that, or list the playbooks, nothing can start, and `Try again` asks again. Settings it can't read stop a demo with real agents alone, because fake ones read none.
- **A start might wait on a question,** such as Claude Code's [trust prompt](demo.md), and the dialog covers the terminal that asks. The command carries on when you close the dialog, and the foot says so.
- **What isn't built** is greyed, with `Not built yet` in its tooltip: the other agents, the effort on each model's row, and all of `Pull request`, whose rows are what [`heelr pr open`](../PLAN.md#opening-a-pull-request) will take. `PULL_REQUEST` in `mods/heelr-menu/logic.js` lists the rows, and `AGENTS` the agents.

## The signal

The node `heelr-signal` is a copy of the `heelr` mod with `props: { signal: true }` and no height, so it draws nothing. It runs `heelr inbox --all --json` on each machine the app shows a space on, when it starts and every 5 seconds while the window shows, and shares what the button shows as `heelr-signal`: the icon's colour, the label, a row for each space, a line for each machine whose `heelr` couldn't answer, and the machines whose `heelr` did. Since 2026-12-29, the call has run `hc get` once at most for each terminal, except in a space that runs a demo. To say whether the demo was left behind, `heelr` lists that space again, and runs `hc get` for each terminal until it finds a live one of the demo's. The call runs none for a terminal outside the spaces it lists, so one that `hc` can't describe there fails nothing.

- **It runs with the panel hidden.** The app starts a mod when its node first shows, so after a restart a hidden panel's mod isn't started. A node with no height still runs, so the button's colour is right before you open the panel.
- **It opens the popup, and each dialog the popup asks for.** `overlay` in the `heelr` mod's `logic.js` says how each of those opens. The review pane opens one dialog itself, Help at its keys, as `dialog` in its own `logic.js` says. The Down, New Space, Demo, and pull request dialogs are modal.
- **It opens each pull request's review,** in `pulls.js`, because that can outlast the dialog that asks: [Pull requests: In the app](pull-requests.md#in-the-app).
- **Each dialog is 80% of the window's width, up to 968,** as [`Heelr Settings`](settings.md#heelrs-settings) is. The app can't hold a dialog to a maximum width, so each overlay is the whole window with no frame, and `frame.js` draws the box in it, centred. That file also closes the dialog on a click beside the box, unless it's modal, and renders the mod again when the window is resized. `heelr-settings` has a copy, and a test fails when the two differ. Built on 2026-12-24. Until then each was as wide as `Heelr Debug`.

## The panel's label

The panel's header draws the brand's mark, in its own colours, left of the shown space's name, and the two are one button. A click opens a menu under it, and each item's tooltip names the space:

| The space                             | Items                        | What each does                                                                                                                                                                                                                    |
| ------------------------------------- | ---------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Has no drover, or its watcher is down | `Heelr Up`                   | Runs `heelr up --space <id> --folder <folder>` with the space's folder, so the drover starts where the space's new terminals start. It can take up to two minutes, because it holds the space's lock until the drover has started |
| Is up                                 | `Heelr Pause`, `Heelr Down`  | `heelr pause --space <id>`, and the Down dialog                                                                                                                                                                                   |
| Is paused                             | `Heelr Resume`, `Heelr Down` | `heelr resume --space <id>`, and the Down dialog. `Heelr Down` shows only while the space's watcher runs, because `heelr down` leaves the space paused                                                                            |

- **Each item names the product and the command it runs,** as the foot's `Heelr Clean up`, `Heelr Debug`, and `Heelr Settings` do, because the header draws no `Heelr` to give `Up` and `Down` their context. Decided by the engineer on 2026-12-19.
- **The name is the one Herdr shows for the space,** in the theme's text colour, followed by `on <machine>` for a space on another machine. Herdr names a space nobody named after its first terminal's repository or folder, so the label shows that name too. A name that's empty, or spaces alone, shows as `Unnamed space`, and with no space shown the label says `No space` and opens nothing.
- **A long name is cut to fit, with an ellipsis,** so it never wraps or pushes anything out of the header. The button keeps its content's width, and a press on the header right of it opens nothing. A screen reader announces the whole name, as `Heelr in <name>: start, pause, resume, or end this space`, and each item of the menu names the space in full in its tooltip. The label has no tooltip of its own: the mod API can't tell whether a name was cut, and one on every hover would open over the menu the click opens, as the tab bar's did over its popup until 2026-12-19.
- **The word `Heelr` isn't drawn.** The engineer took it out on 2026-12-20 to try the header without it. `LABEL_WORD` in the `heelr` mod's `logic.js` puts it back between the mark and the name: set it to `"Heelr"`.
- **The first line the command printed shows at the panel's foot,** because it names the space and says what happened, and the lines after it lean on it. For `heelr up`, that's `started the drover for space <name> in terminal t1`, or that the space already has one. For `heelr pause`, it's `paused space <name>` or that it's already paused, and for `heelr resume`, `resumed space <name>` or that it isn't paused. Each later line that starts with `warning:` shows under it in the theme's `blocked` colour, because the CLI starts a line that way when you have to act on it. The indented lines straight after it say what to do, such as the one that says to check the agent's screen with `hc read`, and show indented under it. That's `up`'s lines that the task or the prompt wasn't sent, or that the skills check found a skill the agent can't load, with its `fix:`, `pause`'s `couldn't stop`, and `resume`'s `press Enter there`. When other lines followed, a dim line says how many, such as `3 more lines, shown on hover`, and the tooltip shows every line. A command that failed shows why in the theme's `blocked` colour: what it printed on stderr, or else its last line, and no warnings. A `heelr resume` that couldn't tell an agent to carry on leaves the space paused and exits 1, so the foot shows its last line, which says the space is still paused and to run `heelr resume` again, and its `couldn't tell` and `press Enter there` lines don't show. Past 40% of the panel's height, the command's lines scroll, so a `heelr pause` with a warning for each of many agents leaves room for the inbox and the herd. In a panel too short for that, the lines shrink first, so the foot's icons stay on the card. A click on the foot's line dismisses it. While it runs, the label says so after the space's name. `heelr down` runs from its dialog, which shows all it printed.
- **It goes when the panel shows another space, or another demo,** because it says nothing of that one. Until 2026-12-28 only a click or another command removed it.
- **The foot's lines start where the rows above them do,** at the panel's 12 px padding, as the foot's `Status in 15 ms` does. That's the command's line and what `heelr status` did about the watcher.
- **The Down dialog says what ends before it ends.** In a space that's up, its lead says the watcher ends until `heelr up` and the herd keeps running. In a paused space, it says the space stays paused with its herd stopped, and `heelr up` starts nothing until `heelr resume`. It has two boxes. `Reflect on what the agents learned` starts ticked when `reflect.on_down` is on, and says when there's nothing to read, from what `heelr status` gives as `reflect`. `End the drover too` starts clear, and says it loses the drover's conversation. `Down` runs `heelr down` with `--reflect` or `--no-reflect`, and `--drover` when it's ticked, and then shows what it printed. `Cancel` and Esc end nothing, and a click beside the dialog doesn't close it.
- **The mark is the favicon without its tile.** It's `website/pages/assets/brand/panel-mark.svg`: the favicon's drawing with no fill behind the dog, so the dog draws on the panel's own background, still clipped to the tile's rounded shape. It keeps its own colours, so its navy outline has less contrast on a dark theme and its white fur less on a light one. The engineer looked at it on their dark theme and chose it. The site's favicon keeps its tile, because a browser's tab can be any colour. A test in `scripts/panel-mark.test.mjs` fails when the two drawings differ in more than the tile. The app draws an image only from a mod's own folder in the app home, so `just install-mods` copies the mark into the installed `heelr` mod, and the repository's `mods/heelr/` holds none. Until 2026-12-19 the panel drew the favicon, tile and all.

## The focused terminal's row

The panel's row for the terminal the app has focused takes the theme's `selected` colour. With the drover's tab selected, the drover's row has it. The app's `focused()` names the terminal, and is live, so the mark follows the focus as it moves. A pane that shows another terminal in place of its own, with `terminal.show`, marks the one it shows, which `focused()` gives as `shown`. No row has it while the focus is on a terminal outside the herd, a mod's pane, or nothing. A terminal on another machine matches by its machine's name in front, as a click on a row finds it.

The selected tab itself is drawn in the theme's `background`, unless its program paints its own background, and the panel's card is `background` too, so a row in the tab's exact colour wouldn't show. The engineer chose `selected` on 2026-12-19, the colour the app's `sheet-tabs` gives the chosen row of its menu of hidden tabs (`defaults/mods/sheet-tabs/main.js:210` at herdr-app `11ca88f`).

## A terminal's address

Each row of the inbox and the herd starts with its terminal's address, such as `t31x`, in a column 40 pixels wide, so the columns after it line up from row to row. The debug dialog's News rows and the watcher's line in Logs draw it the same way: [Debug](debug.md).

- **The column holds `tmmm`,** the widest address of four characters, in Geist, the app's interface font, at the panel's text size of 13. The mod API can't measure text, so `addressWidth` in the `heelr` mod's `logic.js` works the width out from the font's advances for `t` and `m`, read from `assets/fonts/Geist.ttf` in herdr-app at `11ca88f`.
- **A worker's row says where its review stands,** as [the review pane's header does](review.md#where-a-review-stands). It comes after the worker's last report while the worker works, and before it once its turn is over. Built on 2026-12-27.
- **A reviewer's and a verifier's row names the run it reads,** as `security reviewer alpha`, from `reviews` in `heelr status --json`. That's the run whose delivery its round froze, even when a later run was delivered in the worktree. A terminal with no `heelr.round` label names the run last delivered there. Built on 2026-12-28.
- **A worker's row counts the rounds your settings allow,** as the review does. Until 2026-12-28 `heelr status` read no `review.rounds`, so a review that stopped after fewer than three rounds said `nothing for you to decide` over a finding that waited.
- **An address never wraps.** One wider than the column, such as an address of five characters, or one in a wider interface font, is cut at the column's edge. A click on the row still shows its terminal. The column keeps its width, so it never takes the row's width from the role and the message.
- **A terminal on another machine shows as heelr gives it, `t7`,** without the machine's name in front. The panel shows one space, on one machine, which its header names, so the address takes no more room.
- **The address keeps the interface font.** The terminals' own font would draw every address of four characters at one width, but the engineer chooses that font, so the mod knows its advances no better, and the rows would mix two fonts.

## When the panel asks heelr again

The left of the panel's foot says how long the last call took, such as `Status in 15 ms`, in the theme's dim colour. It's empty until the first call answers. A call that failed or timed out still shows it, under the error. The panel shows the first line of the error alone, as the tab bar's popup does, so a `heelr` older than the mods shows what's wrong without the CLI's whole usage text. Until 2026-12-20 it showed the whole error, which could push the foot off the panel. Until 2026-12-20 it was at the right of the header, as `status in 15 ms`.

The panel runs `heelr status --json --space <id>` when it starts, when the shown space changes, when a terminal in the space changes, and every 5 seconds. The panel also runs it when the clean-up dialog has removed something, and after a command its label ran. It doesn't ask while the window is hidden, and one call ends before the next starts.

- **A terminal changes:** when a terminal joins or leaves the space, or its `hc` status or a `heelr.*` label changes. The app draws the panel again within 500 ms, and the panel compares each of the space's terminals with what they were when its last call started. The space's terminals carry `herdr.space=<id>` and run on the space's machine, because two machines can each have a space with the same id. The watcher carries `heelr.space=<id>` in its place, and doesn't count: `heelr status` can start a watcher, and one that ended at once would have each call start the next. A change of a title, a size, a foreground program, a turn, or a label the app sets, such as `herdr.seen`, starts no call.
- **The clean-up dialog removed something:** the dialog changes a value the app shares between mods, and the panel compares it as it does the terminals. So the broom goes at once when nothing is left to remove: [The clean-up dialog](cleaning-up.md#the-clean-up-dialog) says what it removes.
- **Every 5 seconds:** for what no label carries, such as the inbox, the news, the route, and a review to close once its run is done.
- **A call is still running:** the change waits for it. Its answer draws the panel again, and that draw asks once more.
- **The shown space changes:** the panel drops the last space's rows in the same frame and shows `Asking heelr`, so no click lands on them. The new space's rows follow when its call answers. Until 2026-12-20, the switch's render called `cx.notify()`, which the app refuses in a render: [What a mod's render may do](findings.md#what-a-mods-render-may-do). The panel kept the last space's rows, under the app's `This view could not be re-rendered` banner, until its 5-second timer asked again.

The app draws the panel again for every change in `terminals()`, in any space, at most twice a second while the panel shows. A panel that isn't open isn't drawn. Read from herdr-app at `97a21d5`.

## What a Herdr update changes

- **A layout of your own:** nothing. The app never updates a clone, so the two blocks stay where they are.
- **The tab bar's buttons:** the two snippets are in your own tab bar mod, so an update of the app's `sheet-tabs` doesn't carry them. Paste them again into a new copy.
- **The copy of a shipped layout:** nothing, until you delete it and dock again.
- **The places `heelr dock` looks for:** herdr-app 0.1.20 draws the sidebar with `sheet-side` and the tab bar with `sheet-tabs`. Its `main` still has a node with the id `spaces`, and a row that holds the shown tab, so `heelr dock` finds both. Read from herdr-app at `4db83ff`.

## History

- **2026-12-29:** The popup has `Review a pull request`: [Pull requests: In the app](pull-requests.md#in-the-app).
- **2026-12-24:** The popup has `Space Station`: [Space Station](#space-station).
- **2026-12-20:** The panel's foot shows the first line a label item's command printed, with each line that starts with `warning:`, the indented lines under it, and a count of the rest, and all of them on hover. `heelr up`, `pause`, and `resume` start each line you have to act on with `warning:`, and `up` indents the line under `the task wasn't sent` that says what to do. It showed the last line alone, such as `heelr up`'s `started its watcher in terminal t3`, which doesn't say what "its" is. The command's lines scroll past 40% of the panel's height, and shrink in a panel too short for that. The command's line and the watcher's line lost their 8 px indent, so they start where the rows above them do.
- **2026-12-20:** A terminal's address never wraps, in the panel or the debug dialog, and its column is 40 pixels wide: [A terminal's address](#a-terminals-address). The column was 32 wide, so an address with wide letters, such as `t3mg`, wrapped its last letter onto a second line.
- **2026-12-20:** The panel shows the space you switch to at once. It showed the last space's rows, under the app's `This view could not be re-rendered` banner, for up to 5 seconds.
- **2026-12-20:** The panel's header is the mark and the shown space's name, as one button, and the word `Heelr` is gone from it. The name was a line of its own under the header. How long the last status took moved from the header's right to the foot's left, as `Status in 15 ms`.
- **2026-12-19:** The label's items are `Heelr Up`, `Heelr Pause`, `Heelr Resume`, and `Heelr Down`, and run `heelr pause` and `heelr resume`. They were `Up`, `Stay`, `Heel`, and `Down`, which ran `heelr stay` and `heelr heel`. Neither old command is there any more.
- **2026-12-23:** The popup has `New Space` and `Run Demo`. New Space has its sections on the left and a dropdown for each model.
- **2026-12-19:** The snippet's button shares its bounds as `heelr-anchor`, and the popup opens under it. It opened at the pointer, wherever the pointer was when the signal opened it. Paste the snippet again.
- **2026-12-19:** The snippet's button has no tooltip, and a machine whose `heelr` couldn't answer has a line of its own in the popup, where it was in the tooltip with the CLI's whole usage text. The panel's focused row follows the terminal a pane shows in place of its own.
- **2026-12-19:** The panel marks the focused terminal's row in the theme's `selected` colour: [The focused terminal's row](#the-focused-terminals-row).
- **2026-12-19:** `heelr dock` adds the signal, `heelr-signal`, in place of the sidebar's line, `heelr-line`, and neither command knows the line's id any more. The line counted what waited in the shown space alone, and a click on it hid or showed the panel. The tab bar's Heelr button now takes its colour from every space, and opens a popup of each space's drover, `Doctor`, and `Help`. The panel's label became a button whose menu starts, pauses, resumes, or ends the space. [heelr#162](https://github.com/si618/heelr/issues/162).
- **2026-12-11:** The panel asks heelr again within about half a second of a status or a `heelr.*` label changing in the space, as [When the panel asks heelr again](#when-the-panel-asks-heelr-again) says. Before, it waited for its 5-second timer.
- **2026-12-07:** `heelr doctor` checks the layout each app home shows, and warns when Heelr isn't docked into it. [Doctor](doctor.md) says what it reads.
- **2026-12-07:** `heelr dock` and `heelr undock` replace `just install-layouts`, which made a whole layout named `heelr` and a copy of the app's tab bar, `heelr-tabs`, with a `Heelr` button. That layout replaced an engineer's own Files, Changes, and tab bar, and its installer stopped at herdr-app 0.1.20, whose `main` has no `tabs` mod. The line now leaves a space by getting no height. Before, it hid its node, and the tab bar's button showed it once after each start.
- **An install from before 2026-12-07:** `layouts/heelr.json` and `mods/heelr-tabs/` in the app home still work, and nothing updates them. To move, switch to another layout, delete both, and then run `heelr dock`. With the old `heelr.json` still there, `heelr dock` on a layout the app ships refuses it and says so.
