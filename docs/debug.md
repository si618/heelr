# The debug dialog

`Heelr Debug` at the `heelr` panel's foot, before `Heelr Settings`, opens the `heelr-debug` mod. It's a dialog that shows an overview of the shown space's state, the news, the watcher's log, and the files of its state folder. A second click closes it. The command palette has `Heelr: debug`, which runs the same command. Built on 2026-12-09.

- **The panel's foot is a row of icons at the right of its bottom edge.** From left to right, `Heelr Clean up` is a broom while there's something to clean up, `Heelr Debug` a bug, and `Heelr Settings` the app's settings icon. `Heelr Settings` is at the right edge, where the app draws its own `Settings`. Each is a 26 px icon button, drawn as herdr-app's `sheet-side` mod draws `Settings` under its spaces, read on `master` at `3b155aa`. Each names itself in a tooltip on hover, and to a screen reader with `accessibility_label`. The foot is 8 px from the panel's sides and bottom, as the app's footer is, and the rest of the panel keeps its 12 px. The inbox and the herd scroll above the foot, so it stays at the bottom whatever the herd's height. A message at the foot, such as what `Heelr Clean up` found or what `heelr status` did about the watcher, shows over the icons. The `reavr` panel isn't built yet, and the plan has it draw its foot the same way: [PLAN.md: Reavr's settings and debug](../PLAN.md#reavrs-settings-and-debug). Built on 2026-12-13, as the engineer decided. Until then each item was an icon and its name, from the left, and `Clean up` went under the others in a narrow panel. From 2026-12-09 to 2026-12-13 `Heelr Settings` was first, then `Debug`, then `Clean up`. Until 2026-12-13 the two were named `Debug` and `Clean up`.

- **It's laid out as Heelr Settings is.** Its `mod.json` asks for a dialog 880 wide, and the mod draws the sections down the left, with the shown section on the right. Esc closes it, and a page taller than the dialog scrolls with a bar that always shows. [Heelr's settings](settings.md#heelrs-settings) says why the settings dialog took that form.
- **The list of sections is 190 wide until you drag the divider beside it.** A drag sets it between 140 and 360, and the app's storage keeps it under `list-width`, as the panel keeps the `done` news it acted on, so the dialog opens at that width again. A window under 700 wide draws the list at most 148 wide, as before. Built on 2026-12-10.
- **It has four sections,** each on a line of the list: `Overview`, `News`, `Logs`, and `State`. It opens on `Overview`. Until 2026-12-10 they were `News`, `Logs`, `State`, and `Raw`, and it opened on `News`: `Overview` was `State`, and `State` was `Raw`.
  - **Overview:** what `heelr state --json` prints, as a card for each group. The groups are the space, its drover, its watcher, each run, the other live terminals, the inbox, and cleaning up. The inbox and the count of what `heelr clean` would list come from the status, so they read as the panel's do.
  - **News:** the news `heelr status --json` carries, the newest first, each with its run, what happened in heelr's words, how long ago, and the detail. A kind of news has the colour the panel gave it. With no news it says `No recent news`.
  - **Logs:** the watcher, then what it wrote, from the `log` that `heelr status --json` carries, the newest first. It draws at most 40 records and 8 lines of each, because a mod has 50 ms to render. [The watcher's log as built](review.md#the-watchers-log-as-built) says what the watcher writes there.
    - **The watcher's line heads it,** with its terminal and how long since it started, from `heelr state --json`'s `watcher` and `watching`. With no watcher live, it says `No watcher is live` and when it was last seen: the time of the newest line of its log. The panel's herd has no row for the watcher since 2026-12-10, so this is where you see it.
    - **What the dialog's poll did about the watcher is under that line.** The dialog runs `heelr status` every 5 seconds, which starts a missing watcher or replaces a stuck one, so it shows the `watcher` line of that status's JSON, such as "started the space's watcher in terminal t1h2", as the panel shows its own. A start that failed is in the blocked colour, and shows until a start works. Built on 2026-12-10.
    - **Its start is the newest `watching space` line of its log,** which a watcher writes as it starts. Once `heelr clean` removes that line, the head says the start isn't in the log.
  - **State:** the files of the space's state folder as they are. [The State section](#the-state-section) has the details.
- **It asks on the machine the shown space is on,** when it opens and every 5 seconds while it's open. It runs `heelr status` and then `heelr state`, one at a time, and doesn't start another pair while one runs. An error from either shows at the foot of the section.
- **A news row's address shows its terminal on a click,** when the terminal is live. The address is drawn as a link. The dialog closes, and the terminal's pane takes the focus, or the terminal opens as a peek when it has no pane. Until 2026-12-10 the whole row did it, which a drag to select its text would have set off. Apart from the address, `State`, and the search, nothing else in the dialog acts.
- **Values are selectable with the mouse:** a drag selects, a double click selects a word, a triple click a line, and Ctrl+C, or Cmd+C on macOS, copies. That covers Overview's values, each news row's run and detail, each log record, a Markdown file, a file's front matter, and the fields and text of a log's records. The section list and the labels aren't. The app's `TextView` with `.selectable(true)` does it, so each value is drawn as Markdown with its marks escaped. Built on 2026-12-10.

## `heelr state`

`heelr state` prints what a space's state folder holds, grouped by what it's about, and writes nothing. It takes `--space`, and `--json` for the dialog. Without `--json` it prints a line for each part. Its JSON carries `schema: 1`, which the mod checks, and `just types` writes its types as `SpaceState` in `mods/types/heelr.d.ts`.

| Key        | What it holds                                                                                                                                                                                                          |
| ---------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `space`    | `id`, `name`, `folder` (where the drover last started), `state` (the space's state folder), `playbook` (its copy, or `null`), `description` (from the playbook's front matter), `reviewers`, and `demo`                |
| `drover`   | The drover's terminal as a seat: live, else as `sessions.jsonl` last recorded it. `null` when none was ever started                                                                                                    |
| `watcher`  | The watcher's terminal as a seat, or `null` when none is live                                                                                                                                                          |
| `watching` | `started`, the time of the newest line of the watcher's log that it wrote as it started, and `last`, the time of its newest line. Each is milliseconds since the Unix epoch, or `null` when the log holds no such line |
| `runs`     | Each run any of `worktrees.jsonl`, `sessions.jsonl`, `progress.jsonl`, the briefs, or a live terminal names, by name: its `terminal`, `worktree`, `folder`, `progress`, `brief`, `done`, and `review` with its rounds  |
| `others`   | The live terminals that are neither the drover, the watcher, nor a run's worker, such as a round's reviewers                                                                                                           |
| `cleaning` | `auto`, which `clean.auto` sets, and `briefs`, the runs whose briefs the space still holds                                                                                                                             |

- **A seat** has `address`, `live`, `role`, `reviewer`, `reviewer_title`, `agent`, `status`, `session`, and `folder`. A seat that isn't live has no `status`.
- **A run's review is the one of its folder:** the review whose name `heelr review` gives the run's work folder. A run whose worker works in a folder another run shares shows that folder's review.
- **A run's `done`** is when `heelr run done` recorded that the run is over, as the watcher reads it.
- **`heelr state` isn't drawn in the architecture diagram,** as `heelr settings` isn't: only its dialog calls it.

## The search

- **The search box is at the top of the list of sections.** Ctrl+F puts the keyboard in it, and Cmd+F on macOS. Esc clears it, and a second Esc closes the dialog.
- **While it holds text, the right shows what matches,** grouped by the section each opens, `News`, `Logs`, `Overview`, and `State`, each with how many it found, and with the text it found marked. Case is ignored.
  - **News, Logs, and Overview** are searched in what the dialog already holds: each news row, each record the Logs section draws, and each line of an Overview card.
  - **State** is what `heelr state --search` finds in the names of the state folder's folders and files, and in the lines of its files. A match shows its path and line, and the part of the line around the text.
- **A click on a match opens its section at that item,** scrolled to it and marked: the news row, the log record, or the Overview card. A file opens under `State`, with the folders above it open, scrolled to the line. A log's record opens to show its fields. A JSON file is indented by the dialog, so its match goes to the line of it that holds the text in the same order. A Markdown file and a match in a name open at the file's top. A line past the first 2,000 of a text file opens at the top, because the rest is drawn as one block.
- **`Back to the matches for "<text>"`** heads the section a match opened, and a click on it goes back. A click on a section in the list leaves the matches the same way, and typing shows them again.
- **It searches as you type,** 300 ms after the last change, and doesn't start a search while one runs. When one ends and the box changed while it ran, it asks again. Any change asks again, even back to the text it last searched for, so a search that failed is tried again and a file's matches come fresh. Esc forgets what the last search found. Until heelr answers for the text the box holds, the `State` group says `Asking heelr`.

### `heelr state --search`

`heelr state --search <text> --json` prints `StateSearch`: `schema`, `text`, `matches`, `cut`, and `unread`.

| Key       | What it holds                                                                                                                                                                                                                                                                                                                            |
| --------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `matches` | Each match as `StateFound`: `path`, as `--file` takes it, `kind` (`folder` or `file`), `line`, counted from 1, or `null` for a match in the name, and `text`, the name or at most 60 characters of the line before the match and 140 from it, with `…` where it was cut. In the order `--files` lists the entries, and by line in a file |
| `cut`     | `the first 200 matches` when there were more, else `null`. The dialog counts the group as `200+`                                                                                                                                                                                                                                         |
| `unread`  | The files over 4 MiB, whose lines it didn't search. Their names are still searched                                                                                                                                                                                                                                                       |

- **A file that goes while it searches is passed over,** such as the `.partial` file a write renames away, so the rest of the search still answers.
- **It reads only the state folder.** It walks the folder as `--files` lists it, and follows no link, so it reads nothing outside it. A binary file's lines aren't searched.
- **Text that's empty, or only spaces, matches nothing.**
- **Without `--json`,** it prints `path:line: text` for each match, and the path alone for a name.

## The State section

- **A click on `State` opens the state folder's tree in the list, under it,** and a second click closes it. The tree is folders first, then files, each by name, as `heelr state --files` gives them. A folder opens and closes on a click. A link is listed and never followed. The tree is asked for again every 5 seconds while it's open.
- **A click on a file shows it on the right,** by its kind:
  - **`.md`:** its front matter in a block above it, then the rest rendered as Markdown, with the app's `TextView.markdown`, as the review pane renders a document.
  - **`.jsonl`:** a row for each record, the newest first, led by its time in UTC and its kind. The kind is the record's `kind`, `why`, or `role`, with a reviewer's name in place of the role `reviewer`, else `round <n>`, else its `run`, else `record`. A click on a row shows each field under it. A line that isn't a JSON object shows as text, marked `Not a JSON record`.
  - **`.html` and `.htm`:** the page rendered, with the app's `TextView.html`, so the progress report, `report.html`, reads as a page. `Show source`, left of `Wrap lines`, shows its HTML as text, and is ticked while it does. Each file opens rendered, and a search match on a line opens it on its source, scrolled to the line. Built on 2026-12-13. Until then a page showed as its HTML.
    - **The app draws a page without its styles,** so the report shows its headings, lists, and words in the dialog's colours, without its bars and chips. The app has no web view a mod can use, as herdr-app [`3b155aa`](https://github.com/herdrdev/herdr-app/commit/3b155aa) stands.
    - **A page runs nothing and loads nothing.** The app drops its `<style>` and `<script>`, and loads no image without a network grant, which this mod doesn't have, so a page in the state folder that Heelr didn't write can't reach the network when it's shown. A link opens in the system browser on a click, and only an `http` or `https` one, as the app opens any link.
  - **`.json`:** indented and coloured, with the review pane's colours for code: keys `ansi4`, strings `ansi2`, numbers `ansi3`, and `true`, `false`, and `null` `ansi5`. It colours at most 2,000 lines, and says so when there are more. A `.json` file that isn't JSON shows as text, and says so.
  - **Anything else:** plain text in the terminals' font, a line at a time for its first 2,000 lines and the rest as one block. A binary file says it's binary and gives its size.
- **The file is read when it's picked,** and again when it's picked again. The dialog works out how to show it once, when heelr prints it, so a render only draws it.
- **`Copy` above a file copies its text** as heelr printed it, and a JSON file as the dialog indents it, all of it. A page copies its HTML. It shows `Copied` for a moment after. A JSON file keeps its colours and a text file its lines, each drawn on its own so a search can scroll to it, so neither is selectable: the app has no way to colour selectable text, or to scroll to a line inside it.
- **A long line wraps,** in a `.json` file, in a file shown as text, and in a page's source. `Wrap lines`, left of `Copy`, turns it off and on, and is ticked while lines wrap. It's one setting for every file, and the app's storage keeps it under `wrap`, as it keeps the list's width, so the dialog opens as you left it. Built on 2026-12-11. Until then a JSON file's line ran past the dialog's edge, where nothing scrolled sideways to it.
  - **A wrapped line of JSON keeps its colours,** and each line it wraps onto starts under the line's own indent. It breaks between words. The dialog cuts a file into 12,000 words, counted through a long string too. Past that, the rest of a string is one block that wraps on lines of its own, and a line breaks between its values.
  - **With wrapping off, each line is on one line,** and the file scrolls sideways to the end of its longest, with a bar along the foot. The bar above the file scrolls with it.
  - **The other views always wrap:** a Markdown file, a log's records, and the News and Logs sections draw their text with the app's `TextView`, which wraps to its width. A record's lead, and the watcher's line in Logs, show one line and end in `…`, and a record's fields open under it.
  - **`Copy` copies no line break that wrapping drew.**
- **What heelr cut shows above the file,** such as `Shows the last 500 records of 2.1 MiB.`
- **An error stays with what it's about.** Why heelr couldn't list the tree shows in the list under `State`, and why it couldn't print a file shows at the foot of that file. A tree that lists again clears no file's error.

### `heelr state --files` and `--file`

| Command                            | Prints                                                                                                                                                                                                                                              |
| ---------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `heelr state --files --json`       | `StateFiles`: `schema`, `space`, `root` (the state folder), and `entries`. Each entry has `name`, `path` (relative to the state folder, with `/` between its parts on every platform), `kind` (`folder`, `file`, or `link`), `size`, and `children` |
| `heelr state --file <path> --json` | `StateFile`: `schema`, `path`, `kind` (`markdown`, `jsonl`, `json`, `html`, `text`, or `binary`), `size` (the whole file's), `text`, and `cut`, which says what part of the file `text` holds, or is `null` when it's all of it                     |

- **The caps keep a render inside the app's 50 ms.** A log gives its newest 500 records from its last 256 KiB, and drops the record a read starts inside. The bytes up to the first line's end are dropped before they're read as text, so a read that starts inside a character isn't taken for binary. Any other file gives its first 256 KiB, without a character the cap cut in two.
- **A file is binary** when its first 8 KiB holds a NUL, or it isn't UTF-8.
- **Only a file in the space's state folder is read.** `--file` refuses a path that names nothing, one that isn't relative, one with `..` or `.` in it, one that a link takes outside the folder, one that's missing, and one that isn't a file. Each refusal says why. A link that stays in the folder is followed.
- **Without `--json`,** `--files` prints the tree, a line for each entry, and `--file` prints the text with what was cut.

## Not built yet

- `heelr doctor` doesn't compare the schemas the mod reads with the ones the CLI prints, as it does for the panel and the review pane.
- The state doesn't show a round's findings, threads, or submissions. `heelr review show` prints those for one worktree.
