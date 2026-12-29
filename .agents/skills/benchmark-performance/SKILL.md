---
name: benchmark-performance
description: Measure what Heelr costs to leave running, and compare two builds. Counts the programs that the app's repeated calls start, times those calls, and measures the watcher's processor time and memory, with fake agents, in an empty space, a busy one, and one with long logs. Use when the engineer asks to benchmark or profile Heelr, asks whether a change made it slower, or says that the panel or the inbox is slow.
compatibility: Needs just, Node, hc, git, strace, hyperfine from `just install-hyperfine`, and the Rust toolchain, on Linux. It needs no model for the fake agents.
---

# Benchmark Heelr

The Herdr app runs these again and again while its window shows, so a small cost in one is paid all day:

| Call                                    | Who repeats it                   | How often       |
| --------------------------------------- | -------------------------------- | --------------- |
| `heelr status --json --space <id>`      | The panel                        | Every 5 seconds |
| `heelr inbox --all --json`              | The tab bar's button             | Every 5 seconds |
| `heelr status --all --json`             | Space Station, while it's open   | Every 5 seconds |
| `heelr review diff --json --space <id>` | A review's pane, while it's open | Every 5 seconds |

The app also runs both `status` calls when a terminal changes. The watcher, `heelr watch`, runs for as long as its space is up.

`just benchmark` measures these the same way each time. Your part is what it can't do: choose the commits, find the cause, and say what matters. Report what you find, and change the code only when the engineer asks.

## 1. Choose the commits

Settle which two to compare: the change under test, and the commit it started from. With no change to test, use `main` and the commit the engineer names. Give each a worktree of its own.

## 2. Run it

End every build and test of your own, because anything that uses the processor changes the times. Then, in a checkout that has the recipe:

```sh
just benchmark <old worktree> <new worktree>
```

It took 6 minutes on a fast desktop with both builds from nothing, so run it in the background and start nothing else until it ends. To stop it early, send it SIGTERM or Ctrl+C, never SIGKILL, which leaves its core running. It builds each worktree, and makes an `hc` core, a repository, and Heelr's state of its own, which it removes. No model runs. It prints a table, and writes every number to `target/benchmark/results.json`.

- **The spaces:** an empty one, a busy one with five runs under review, and the busy one with 5,000 more records in its progress log.
- **The counts:** how many `git` and `hc` programs each call starts, and which commands it runs again in the same folder.
- **The times:** five medians for each build, taken in turn. It calls a build slower only when none of its medians reaches the other's.
- **The watcher:** the new build's processor time in an idle minute after the busy space's calls, and its memory. To measure the old one's, run it again with the worktrees swapped.

Don't edit the script to suit one comparison. When it lacks something you need, measure that by hand, and say so in the report.

## 3. Read the results

1. **Trust a count over a time.** A count is the same on each run, so a higher one is slower, even when the times show no difference.
2. **Run it again before you report a difference that only the times show.** Report one that both runs find.
3. **Look for a cost that grows.** Compare the empty and the busy counts, and give the difference for each run or terminal. Compare the busy times with the long logs' in the same way.
4. **Take a warning seriously.** A `git` or `hc` that's a script on `PATH` adds its own cost to every time, so rely on the counts.
5. **Find the cause.** Read the diff between the commits, and name the file and the line that starts the extra program or repeats the work.

## 4. Report

Lead with the answer: which build is slower, at what, and by how much, or that you found no difference. Then give:

- the table, as the recipe printed it
- each cause, with its file and line
- each cost that grows, and what it grows with, whichever build has it
- any call that takes over a second in the busy space, even when the old build took as long, because the app asks every 5 seconds and ends a `heelr status` at 10
- what you measured by hand, if anything

Leave the worktrees you made, and end the report with their paths. Remove them only when the engineer asks.

## Limits

State these in the report:

- **It measures no drawing.** The app and the mods' own time need a window: [docs/testing.md: A sample window](../../../docs/testing.md#a-sample-window).
- **The repository is tiny,** so `git` answers sooner than in the engineer's.
- **It says nothing of Windows or macOS,** where starting a program costs a different amount.
- **A time compares only with another from the same run,** because machines differ, and one machine differs from day to day.
