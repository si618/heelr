---
name: benchmark-performance
description: Measure what Heelr costs to leave running, and compare two builds. Counts the programs the calls the app repeats start, times those calls, and measures the watcher's processor time and memory, with fake agents, in an empty space, a busy one, and one with long logs. Use when the engineer asks to benchmark or profile Heelr, asks whether a change made it slower, or says that the panel or the inbox is slow.
compatibility: Needs hc on PATH, git, jq, strace, hyperfine from `just install-hyperfine`, and the Rust toolchain, on Linux. It needs no model.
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

Report what you measure. Change the code only when the engineer asks.

## 1. Set up

1. Settle which commits to compare: the change under test, and the commit it started from. With no change to test, use `main` and the commit the engineer names.
2. Give each commit a worktree of its own, and build each with `cargo build --release --locked --workspace`. A debug build's times say nothing about a release. Record which commit each path holds, because `heelr --version` might not say.
3. Follow [review-manual: Set up a lab](../review-manual/SKILL.md#1-set-up-a-lab), where `<checkout>` is the newer build's worktree. In the repository for the workers, run `heelr up --space lab`.
4. Run `type -a git hc`. When the first of either is a wrapper, its cost is in every time you measure, and the programs it starts are in the trace. Say so in the report.
5. End every build and test of your own before you time anything, and start none until you've finished. Anything that uses the processor changes every time you take.
6. Take the watcher's first reading, as [Measure the watcher](#3-measure-the-watcher) says.

Call the builds by their full paths, `<old>` and `<new>`. Run both on the same state, because the state decides most of the cost. Stop when either prints an error or another `schema`: the two can't be compared on one state.

## 2. Measure an empty space, then a busy one

Do this section with no runs, then again with five that each have an open review. Write review-manual's scenario that commits and delivers to a brief, with the step `{ "run": ["heelr", "run", "status", "halfway", "--done", "50"] }` before the one that delivers. Start each with `heelr run start r<n> --worktree --brief <file>`. A fake reviewer waits, so the rounds stay open. Go on once `heelr status` lists 15 reviewers, which takes a minute or two.

Measure each call in the table, with `lab` as the space. Run `heelr review diff` in a run's worktree, and only in the busy space.

### Count

A count is the same on any machine, so take it first. For each call and each build:

```sh
strace -f -s 200 -e trace=execve -o "$LAB/calls" <build> status --json --space lab > /dev/null
grep 'execve(.*= 0' "$LAB/calls" | grep -oE '\["([^"]*/)?(git|hc)", .*\]' | sort | uniq -c | sort -rn
```

`heelr` starts `git` by its name, so with a wrapper on `PATH`, leave out the lines that start `["/usr/bin/git"`. Look for:

- **A count that differs between the builds.** A higher one is slower, even when the times can't show it.
- **A count that grows with the runs or the terminals.** Give it as programs for each run or terminal, from the empty and the busy count.
- **The same command more than once.** `git` runs in each run's worktree, and the trace doesn't show the folder, so divide by the runs first.

### Time

Time the builds in turn, three times each:

```sh
hyperfine -N --warmup 3 --runs 25 --export-json "$LAB/times.json" \
  '<old> status --json --space lab' '<new> status --json --space lab' \
  '<old> status --json --space lab' '<new> status --json --space lab' \
  '<old> status --json --space lab' '<new> status --json --space lab'
jq -r '.results[] | [.command, .summary.time_wall_clock.median, .summary.time_cpu.median, .summary.memory_peak_resident.max] | @tsv' "$LAB/times.json"
```

The times are in seconds, and cover the programs the call starts. The memory is in bytes, and is the largest single program's, which can be `git`'s and not Heelr's.

Call a build slower only when all three of its medians are above all three of the other's. Otherwise say that you found no difference, and give the range of one build's medians, because a smaller change than that wouldn't show.

## 3. Measure the watcher

`heelr up` started it from the build on `PATH`, so this measures one build. Compare two only when the change reaches the watcher, or the engineer asks. To do that, end the lab, set `LAB` to a new folder with the other build first on `PATH`, and repeat only the setup, the five runs, and these readings.

Find it with `pgrep -f 'heelr watch --space lab'`. Its processor time is the sum of fields 14 to 17 of `/proc/<pid>/stat`, in ticks of `getconf CLK_TCK` a second. That covers the programs it started that have ended, and not `hc events`, which it keeps running. Its memory is `VmRSS` in `/proc/<pid>/status`.

Read both in the empty space, in the busy one, and again after 60 seconds in which you run nothing. Report the processor time of that idle minute, and the memory at each reading.

## 4. Measure long logs

Do this last, because it changes the lab's state. Every status reads the space's logs, and only `heelr clean` shortens them.

1. In the busy space, time `status` and `inbox --all` once more, for a baseline.
2. Copy one `"done":50` line of `$HEELR_STATE/spaces/lab/progress.jsonl`, and append it 5,000 times. Don't copy a line with `"ready":true`, because that's a delivery.
3. Time both again, and report what each 1,000 records add.

## 5. Report

Lead with the answer: which build is slower, at what, and by how much, or that you found no difference. Then give:

- a table with a row for each call and state, and each build's count of `git` and `hc`, median time, and peak memory
- the watcher's idle minute and its memory
- each cost that grows, with what it grows with, and the file and line that causes it
- both commits, the processor, how far one build's medians were apart, and anything on `PATH` that wraps `git` or `hc`

Flag any call that takes over a second in the busy space, even when the older build took as long, because the app asks every 5 seconds and ends a `heelr status` at 10.

Then source the lab's file and run `if [ "$HC_SESSION" = heelr-lab ]; then hc server stop; fi`. Run no `hc` command after it, because any of them starts the core again. Remove `$LAB` and the worktrees you made.

## Limits

State these in the report:

- **It measures no drawing.** The app and the mods' own time need a window: [docs/testing.md: A sample window](../../../docs/testing.md#a-sample-window).
- **The repository is tiny,** so `git` answers sooner than in the engineer's.
- **It says nothing of Windows or macOS,** where starting a program costs a different amount.
