# Learnings

`heelr learn` is built: an agent or the engineer records a surprise or a correction in the space's state. `heelr reflect` is built too: it gathers the learnings no reflection has read, with what the space's logs say of each run, into one file. No agent reads that file yet. The reflector that reads it and suggests changes, and `heelr down` starting one, are the rest of [#83](https://github.com/si618/heelr/issues/83), and aren't built.

```sh
heelr learn "<what happened>" --helped "<what would have helped>" [--about heelr|prompt|repository|work]
```

- **What to record:** a surprise or a correction. That's an instruction that was wrong, missing, or contradictory, a failure nothing predicted, or a correction from the engineer or a review. Each of the four templates states this in one line with the command. The reviewer's and the verifier's templates allow `Bash(heelr learn:*)`. Built on 2026-12-12.
- **The CLI writes it,** as one line of `spaces/<space>/learnings.jsonl`, appended under the log's lock as every log is. The next id, `L1`, `L2`, and so on, is counted under the same lock, so two agents that record at once get an id each.
- **The CLI fills in who and when.** From the labels of the terminal the command runs in, as `heelr session` reads them, it adds `role`, `run`, `review`, `round`, `reviewer`, and `address`. It adds `session` from the terminal's last line in its own space's `sessions.jsonl`, even when `--space` names another, `folder` from the folder the command ran in, and `at`. A field the terminal has no value for is left out, and nothing stands in for it.
- **`reviewer` is the reviewer's name,** such as `security`. Until 2026-12-15 only a reviewer a playbook named had one.
- **`--json` prints the record** with the space and `schema` 1, as every JSON output does.
- **Any terminal can record one.** It isn't a role's command, so the drover, a worker, a reviewer, a verifier, and the engineer's own terminal, which has no `heelr.role`, all can. A record from the engineer's terminal has no `role`.
- **It needs a space:** the terminal's `herdr.space`, or `--space <id>`. With neither, it refuses with `pass --space, or run this in a terminal that belongs to a space`. A space with no state folder is refused too, so a mistyped id makes no folder.
- **`--about` says where the fix would go:** `heelr` for Heelr's code or its shipped prompts, `prompt` for the engineer's own playbook or reviewer, or how the drover briefs, `repository` for the repository's own files, and `work` for the work itself. It's optional, and the templates leave it out to keep their line short.
- **`heelr clean` keeps every learning** while the space is open. It rewrites only `news.jsonl`, `progress.jsonl`, and `sessions.jsonl` for a run that's over. A closed space's folder goes whole, learnings with it, so `heelr clean` names the ones no reflection has read and the reflections the space holds first, and `clean.auto` leaves a space with an unread learning alone. A reflection keeps the space only while it's as new as the news `heelr status` shows: [Cleaning up](cleaning-up.md). Built on 2026-12-12.
- **The fake demo records one.** Each fake worker runs `heelr learn` after it answers the finding its review handed back, so `heelr demo --fake` and its integration test cover the command.

## Reflect

```sh
heelr reflect [--space <id>] [--json]
```

`heelr reflect` writes `spaces/<space>/reflections/<n>.md` and prints its path. No model writes it: the CLI counts everything in it from the space's state. Built on 2026-12-12.

- **The learnings no reflection has read,** grouped by run and then by role, with each reviewer in a group of its own, such as `security reviewer`. A learning with no run is under `No run`, and one from a terminal with no role is the engineer's. Each shows its id, its time, its `--about`, what happened, and what would have helped.
- **A digest of each run.** A run counts when a brief, `worktrees.jsonl`, `news.jsonl`, `progress.jsonl`, `sessions.jsonl`, or a learning names it. For each, it gives:
  - **The review:** the review of the checkout that holds the folder the run last worked in, and how many rounds it opened. It's matched by the root its rounds froze, and not by its name alone, so a run in another repository whose folder has the same name gets none, and a run that delivered in a subfolder gets its checkout's. When checkouts nest, the innermost one's review is the run's. The two folders are compared as the file system resolves them, so a link, such as `/var` for `/private/var` on macOS, or a Windows short name or case still matches. A folder that's gone, as a removed worktree is, resolves its nearest folder that's still there and keeps the rest as recorded, so a removed worktree under `/var` still matches its root under `/private/var`. Runs with no `--worktree` can work one after the other in one checkout, and then lead to one review. Each of them gets it, and its line names the others: the review records no run, so its rounds, findings, and replies are of all of them. A review no run's folder leads to gets a digest of its own.
  - **The findings:** a table of each reviewer's findings by verdict: confirmed, pre-existing, rejected, and not verified. Each finding counts under its own reviewer with the verdict its own votes came to, so a finding the review shows inside another's thread still counts.
  - **The replies marked `wontfix`,** with the finding or the comment each answers.
  - **Not reviewed:** each reviewer that finished a round with `--not-reviewed`, with its round and its reason.
  - **The news:** how many of the run's pieces of news are `failed`, `turn-ended`, `needs-you`, and `review-stopped`, then each one with its time and its detail.
- **The paths of the prompts the space used:** its copy of the playbook and of each reviewer, the route, each run's brief, and each round's briefs, the verifier's, and the findings handed back. A file that isn't there is `none`. The templates are named, as `hc templates` lists them, because `hc` gives no template's file: `heelr-drover`, `heelr-worker`, `heelr-reviewer`, and `heelr-verifier`, or the fake ones in a demo with fake agents.

The rest of the command:

- **Who can run it:** the drover, and the engineer's terminal, which has no `heelr.role`. A worker, a reviewer, a verifier, and the watcher are refused, with a message that names the terminal's role. It's the one command either can run, so `heelr reflect` has a check of its own in the roles table.
- **It needs a space,** as `heelr learn` does: the terminal's `herdr.space`, or `--space <id>`. With neither, it refuses with `pass --space, or run this in a terminal that belongs to a space`. A space with no state folder is refused too, and gets no folder.
- **The cursor is `reflections.jsonl`.** Each line is one reflection: `{"n":1,"at":<ms>,"learnings":["L1","L2"]}`. Under that file's lock, `heelr reflect` reads it, numbers the next reflection one past the highest, reads `learnings.jsonl`, writes the file, and then appends the line. Two at once take turns, so they get a number each and cover each learning once. When the file can't be written, no line goes in, and when the line can't be appended, the file is removed before the lock ends. When `heelr reflect` stops between the two, the file has no line: its learnings stay unread, and the next reflection takes its number and writes over it. Deleting a reflection's file leaves its learnings read, because the line stays.
- **With nothing unread,** it still writes the file, with the digest and the prompts, and says there are no unread learnings.
- **`--json` prints** the space, the reflection's number `n`, its `path`, and the ids of the `learnings` it covered, with `schema` 1.
- **A failed `heelr run deliver` records nothing.** When a check fails, it stops before it writes progress, and prints the failure to the worker alone. The digest counts the `turn-ended` news when the worker then stops, and nothing else says a delivery failed.
