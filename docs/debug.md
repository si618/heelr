# The debug dialog

`Debug` at the `heelr` panel's foot opens the `heelr-debug` mod, a dialog that shows the news, the watcher's log, and what the shown space's state holds. A second click closes it. The command palette has `Heelr: debug`, which runs the same command. Built on 2026-12-09.

- **It's laid out as Heelr Settings is.** Its `mod.json` asks for a dialog 880 wide, and the mod draws the sections down the left, with the shown section on the right. Esc closes it, and a page taller than the dialog scrolls with a bar that always shows. [Heelr's settings](settings.md#heelrs-settings) says why the settings dialog took that form.
- **It has three sections:**
  - **News:** the news `heelr status --json` carries, the newest first, each with its run, what happened in heelr's words, how long ago, and the detail. A kind of news has the colour the panel gave it. With no news it says `No recent news`.
  - **Logs:** what the watcher wrote, from the `log` that `heelr status --json` carries, the newest first. It draws at most 40 records and 8 lines of each, because a mod has 50 ms to render. [The watcher's log as built](review.md#the-watchers-log-as-built) says what the watcher writes there.
  - **State:** what `heelr state --json` prints, as a card for each group. The groups are the space, its drover, its watcher, each run, the other live terminals, the inbox, and cleaning up. The inbox and the count of what `heelr clean` would list come from the status, so they read as the panel's do.
- **It asks on the machine the shown space is on,** when it opens and every 5 seconds while it's open. It runs `heelr status` and then `heelr state`, one at a time, and doesn't start another pair while one runs. An error from either shows at the foot of the section.
- **A news row whose terminal is live shows it on a click,** as the panel's news row did. The dialog closes, and the terminal's pane takes the focus, or the terminal opens as a peek when it has no pane. Nothing else in the dialog acts.

## `heelr state`

`heelr state` prints what a space's state folder holds, grouped by what it's about, and writes nothing. It takes `--space`, and `--json` for the dialog. Without `--json` it prints a line for each part. Its JSON carries `schema: 1`, which the mod checks, and `just types` writes its types as `SpaceState` in `mods/types/heelr.d.ts`.

| Key        | What it holds                                                                                                                                                                                                         |
| ---------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `space`    | `id`, `name`, `folder` (where the drover last started), `state` (the space's state folder), `playbook` (its copy, or `null`), `description` (from the playbook's front matter), `reviewers`, and `demo`               |
| `drover`   | The drover's terminal as a seat: live, else as `sessions.jsonl` last recorded it. `null` when none was ever started                                                                                                   |
| `watcher`  | The watcher's terminal as a seat, or `null` when none is live                                                                                                                                                         |
| `runs`     | Each run any of `worktrees.jsonl`, `sessions.jsonl`, `progress.jsonl`, the briefs, or a live terminal names, by name: its `terminal`, `worktree`, `folder`, `progress`, `brief`, `done`, and `review` with its rounds |
| `others`   | The live terminals that are neither the drover, the watcher, nor a run's worker, such as a round's reviewers                                                                                                          |
| `cleaning` | `auto`, which `clean.auto` sets, and `briefs`, the runs whose briefs the space still holds                                                                                                                            |

- **A seat** has `address`, `live`, `role`, `agent`, `status`, `session`, and `folder`. A seat that isn't live has no `status`.
- **A run's review is the one of its folder:** the review whose name `heelr review` gives the run's work folder. A run whose worker works in a folder another run shares shows that folder's review.
- **A run's `done`** is when `heelr run done` recorded that the run is over, as the watcher reads it.
- **`heelr state` isn't drawn in the architecture diagram,** as `heelr settings` isn't: only its dialog calls it.

## Not built yet

- `heelr doctor` doesn't compare the schemas the mod reads with the ones the CLI prints, as it does for the panel and the review pane.
- The state doesn't show a round's findings, threads, or submissions. `heelr review show` prints those for one worktree.
