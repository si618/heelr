# Docking the panel

`heelr dock` puts Heelr's panel and its sidebar line into a layout of the Herdr app, and `heelr undock` takes them out. Both change one file, `layouts/<name>.json` in the app home, and the app applies the change at once.

```sh
heelr dock                      # into the layout the app shows
heelr dock --layout my-layout   # into a layout you name
heelr undock                    # out again
```

`--app-home <folder>` names the app home. Without it, both read `HERDR_APP_HOME`, then `.config/herdr-app` in your home folder. When the window is on Windows and the CLI is in WSL, pass the Windows folder, such as `/mnt/c/Users/<you>/.config/herdr-app`.

## What it adds

| Node id      | Where                                               | What it shows                                             |
| ------------ | --------------------------------------------------- | --------------------------------------------------------- |
| `heelr`      | Last in the row that holds the shown tab            | The panel, 400 px wide, between 300 and 900               |
| `heelr-line` | After the list of spaces, in the node that holds it | One line, 30 px tall, that counts what waits in the space |

- **It adds a block only when the layout has no node of that id.** Move or resize a block in the file and `heelr dock` leaves it there. A second run writes nothing.
- **Nothing else in the layout changes.** Your tab bar, your panels, and every other node keep their mods and their sizes. The keys keep the order the app wrote them in.
- **What you resized or hid stays.** The app keeps those in `layouts/.state/`, apart from the layout file, and drops one only for a field the file changed.
- **A layout with no place for a block is refused, and isn't written.** The panel needs a row that holds the block with `"tab": "active"`. The line needs a node with the id `spaces`, or one the mod `spaces` draws.
- **`heelr undock` removes the nodes with those two ids, wherever they are.** On a layout that `heelr dock` changed, the file is byte for byte what it was.

## A layout the app ships

The app replaces `main`, `terminals`, and `win98` on every start, and moves an edited one aside. So for a layout the app ships, `heelr dock` copies it to `layouts/heelr.json` and docks into the copy. It prints the command that shows it: `herdr-app do layout.switch --name heelr`.

- **A `heelr.json` that's already there is docked into as it is.** The app's layout isn't copied over it, so what you changed in it stays.
- **The app never updates a copy.** After an app update changes `main`, delete `layouts/heelr.json` and run `heelr dock --layout main` again to copy the new one.
- **`heelr undock` on a shipped layout takes the blocks out of `heelr.json`.** To go back, run `herdr-app do layout.switch --name main` and delete the file.

`heelr dock` reads which layouts the app ships from `installed.json` in the app home, where the app lists each as `layout:<name>`.

## Hiding and showing the panel

- **A click on the line** runs `layout.toggle` on the node `heelr`.
- **`Heelr: show or hide the panel` in the command palette** runs the same command. In a layout Heelr isn't docked into, the app answers `no node "heelr" in the shown layout`.
- **A key, when you want one.** Add `"ctrl-shift-h": "layout.toggle:heelr"` to `keys.json` yourself. Heelr doesn't write that file, because the app stops adding its new default keys to a `keys.json` that anything has edited.

Heelr adds no button to the tab bar. A layout has one tab bar mod, and the buttons for Files and Changes are written into it, so a button means a change to that mod's code. To have one in a tab bar mod of your own, add this to its `render`, before the window buttons:

<!-- cspell:disable -->

```js
.child((() => {
  const panel = find(root, "heelr"), on = panel && !panel.hidden;
  return h_flex().id("panel-heelr").h(26).px(8).gap(5).flex_none().items_center().rounded(6)
    .text_size(12).bg(on ? t.selected : t.chrome).text_color(on ? t.foreground : t.muted)
    .hover(s => s.bg(t.hover)).on_mouse_down("left", stop)
    .on_click(() => run("layout.toggle", { id: "heelr" }))
    .child(svg("mods/heelr/heelr.svg").size(14)).child("Heelr");
})())
```

<!-- cspell:enable -->

It uses `root`, `find`, `stop`, and `t` as the app's `tabs` mod defines them in herdr-app 0.1.18.

## The line in a space Heelr has nothing in

The line leaves a space that has no drover, watcher, worker, or reviewer, and nothing in the inbox or the news. It comes back when `heelr up` starts a drover there.

It leaves by giving its node no height, with `layout.resize`. It doesn't hide the node: the app starts a mod when its node first shows, so after a restart a hidden line would never run, and would never come back. A node with no height still runs. A line that something else hid is shown again for the same reason.

When the sidebar is narrower than 160 px, the line draws Heelr's icon in the line's colour, and a hover says the rest.

## What a Herdr update changes

- **A layout of your own:** nothing. The app never updates a clone, so the two blocks stay where they are.
- **The copy of a shipped layout:** nothing, until you delete it and dock again.
- **The places `heelr dock` looks for:** herdr-app 0.1.20 draws the sidebar with `sheet-side` and the tab bar with `sheet-tabs`. Its `main` still has a node with the id `spaces`, and a row that holds the shown tab, so `heelr dock` finds both. Read from herdr-app at `4db83ff`.

## History

- **2026-12-07:** `heelr dock` and `heelr undock` replace `just install-layouts`, which made a whole layout named `heelr` and a copy of the app's tab bar, `heelr-tabs`, with a `Heelr` button. That layout replaced an engineer's own Files, Changes, and tab bar, and its installer stopped at herdr-app 0.1.20, whose `main` has no `tabs` mod. The line now leaves a space by getting no height. Before, it hid its node, and the tab bar's button showed it once after each start.
- **An install from before 2026-12-07:** `layouts/heelr.json` and `mods/heelr-tabs/` in the app home still work, and nothing updates them. To move to a layout of your own, run `heelr dock --layout <name>`, switch to it, and delete both.
