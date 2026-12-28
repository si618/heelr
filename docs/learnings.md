# Learnings

`heelr learn` is built: an agent or the engineer records a surprise or a correction in the space's state. `heelr reflect` is built too: it gathers the learnings no reflection has read, with what the space's logs say of each run, into one file. `heelr reflect --read` starts an agent on that file, the reflector, which suggests changes, and `heelr down` starts one as a space ends. The engineer reads the suggestions with `heelr reflect show`. A page of them, `heelr report` showing them, and a command of the engineer's that receives them are the rest of [#83](https://github.com/si618/heelr/issues/83), and aren't built.

```sh
heelr learn "<what happened>" --helped "<what would have helped>" [--about heelr|prompt|repository|work]
```

- **What to record:** a surprise or a correction. That's an instruction that was wrong, missing, or contradictory, a failure nothing predicted, or a correction from the engineer or a review. The drover's, the worker's, the reviewer's, and the verifier's templates each state this in one line with the command. The reflector's doesn't: a learning it recorded would be unread, so each `heelr down` would start another reflector to read the last one's. The reviewer's and the verifier's limits, in `crates/heelr/src/limits.rs`, allow `heelr learn`. Built on 2026-12-12.
- **The CLI writes it,** as one line of `spaces/<space>/learnings.jsonl`, appended under the log's lock as every log is. The next id, `L1`, `L2`, and so on, is counted under the same lock, so two agents that record at once get an id each.
- **A learning is recorded once until a reflection reads it.** `heelr learn` refuses one whose text and `--helped` text match a learning no reflection has read, recorded from the same place in the space: the same role, run, review, round, and reviewer. So a worker repeats only its own run, a reviewer only its own reviewer, review, and round, and the drover and the engineer each repeat only themselves. The refusal names the learning it matches and whose it was, and nothing is written. Once a reflection has read the first, the same learning is recorded again, so the next reflection sees a problem that came back. The texts match once the whitespace around each is trimmed, because shell quoting can add a newline or a space that a reader doesn't see. Whitespace inside a text and letter case still count, and `--about` is left out of the match. Built on 2026-12-17, after one worker recorded the same learning twice, 25 seconds apart.
- **The CLI fills in who and when.** From the labels of the terminal the command runs in, as `heelr start` reads them, it adds `role`, `run`, `review`, `round`, `reviewer`, and `address`. It adds `session` from the terminal's last line in its own space's `sessions.jsonl`, even when `--space` names another, `folder` from the folder the command ran in, and `at`. A field the terminal has no value for is left out, and nothing stands in for it.
- **`reviewer` is the reviewer's name,** such as `security`. Until 2026-12-15 only a reviewer a playbook named had one.
- **`--json` prints the record** with the space and `schema` 1, as every JSON output does.
- **Any terminal can record one.** It isn't a role's command, so the drover, a worker, a reviewer, a verifier, and the engineer's own terminal, which has no `heelr.role`, all can. A record from the engineer's terminal has no `role`.
- **It needs a space:** the terminal's `herdr.space`, or `--space <id>`. With neither, it refuses with `pass --space, or run this in a terminal that belongs to a space`. A space with no state folder is refused too, so a mistyped id makes no folder.
- **`--about` says where the fix would go:** `heelr` for Heelr's code or its shipped prompts, `prompt` for the engineer's own playbook or reviewer, or how the drover briefs, `repository` for the repository's own files, and `work` for the work itself. It's optional, and the templates leave it out to keep their line short.
- **`heelr clean` keeps every learning** while the space is open. It rewrites only `news.jsonl`, `progress.jsonl`, and `sessions.jsonl` for a run that's over. A closed space's folder goes whole, learnings with it, so `heelr clean` first names the ones no reflection has read, the suggestions the engineer hasn't read, and the reflections the space holds. `clean.auto` leaves a space with an unread learning or suggestion alone. A reflection keeps the space only while it's as new as the news `heelr status` shows: [Cleaning up](cleaning-up.md). Built on 2026-12-12.
- **Every demo records some,** and keeps them when it ends: [Demo](demo.md). Each fake worker runs `heelr learn` after it answers the finding its review handed back, so `heelr demo --fake` and its integration test cover the command.

## Reflect

```sh
heelr reflect [--read] [--space <id>] [--json]
```

`heelr reflect` writes `spaces/<space>/reflections/<n>.md` and prints its path. No model writes it: the CLI counts everything in it from the space's state. Built on 2026-12-12.

- **The learnings no reflection has read,** grouped by run and then by role, with each reviewer in a group of its own, such as `security reviewer`. A learning with no run is under `No run`, and one from a terminal with no role is the engineer's. Each shows its id, its time, its `--about`, what happened, and what would have helped.
- **A digest of each run.** A run counts when a brief, `worktrees.jsonl`, `news.jsonl`, `progress.jsonl`, `sessions.jsonl`, or a learning names it. For each, it gives:
  - **The review:** the review of the checkout that holds the folder the run last worked in, and how many rounds it opened. It's matched by the root its rounds froze, and not by its name alone, so a run in another repository whose folder has the same name gets none, and a run that delivered in a subfolder gets its checkout's. When checkouts nest, the innermost one's review is the run's. The two folders are compared as the file system resolves them, so a link, such as `/var` for `/private/var` on macOS, or a Windows short name or case still matches. A folder that's gone, as a removed worktree is, resolves its nearest folder that's still there and keeps the rest as recorded, so a removed worktree under `/var` still matches its root under `/private/var`. Runs with no `--worktree` can work one after the other in one checkout, and then lead to one review. Each of them gets it, and its line names the others: the review records no run, so its rounds, findings, and replies are of all of them. A review no run's folder leads to gets a digest of its own.
  - **The findings:** a table of each reviewer's findings by verdict: confirmed, pre-existing, rejected, `can't tell`, and not verified. Each finding counts under its own reviewer with the verdict its own votes came to, so a finding the review shows inside another's thread still counts.
  - **The replies marked `wontfix`,** with the finding or the comment each answers.
  - **Not reviewed:** each reviewer that finished a round with `--not-reviewed`, with its round and its reason.
  - **The news:** how many of the run's pieces of news are `failed`, `turn-ended`, `needs-you`, and `review-stopped`, then each one with its time and its detail.
- **Each line of the digest that states a fact has an id,** `D1`, `D2`, and so on, so a suggestion can cite it as it cites a learning. Those lines are the review, each reviewer's row of findings, each `wontfix` reply, each reviewer that didn't read a round, and each piece of news. The ids count from 1 in each reflection. Built on 2026-12-15.
- **The folder of each run,** under `Folders`. It gives where the last drover started, and where the work of each run and of each review of no run is, as the digest finds it. It adds the repository of a worktree Heelr made, and says when a folder is gone. A reader then opens the `AGENTS.md` of the repository a learning is about. Built on 2026-12-15.
- **The paths of the prompts the space used:** its copy of the playbook and of each reviewer, the route, each run's brief, and each round's briefs, the verifier's, and the findings handed back. A file that isn't there is `none`. The templates are `heelr-drover`, `heelr-worker`, `heelr-reviewer`, and `heelr-verifier`, or the fake ones in a demo with fake agents.
- **The templates' text is read from Heelr's checkout,** because `hc` gives a template's name and not its file. The reflection gives the path of each one under `templates/` in the checkout the CLI was built from, and says which of three cases it found. Built on 2026-12-15:
  - **Both are from one commit:** each installed template is stamped with the CLI's commit, which is the check `heelr doctor` makes. The CLI was built from a tree with no changes, and the checkout's `templates/` is still as that commit has it. A prompt edited after it was installed keeps its stamp, so the reflection says it can still differ.
  - **What's installed might differ:** any of those isn't so, or the CLI has no stamp.
  - **The text can't be read here:** the checkout isn't on the machine, as when the CLI was copied from another one. The reflection then gives the templates' names alone.

The rest of the command:

- **Who can run it:** the drover, and the engineer's terminal, which has no `heelr.role`. A worker, a reviewer, a verifier, a reflector, and the watcher are refused, with a message that names the terminal's role. `heelr reflect show` takes the same two, and a row of the roles table says so for each.
- **It needs a space,** as `heelr learn` does: the terminal's `herdr.space`, or `--space <id>`. With neither, it refuses with `pass --space, or run this in a terminal that belongs to a space`. A space with no state folder is refused too, and gets no folder.
- **The cursor is `reflections.jsonl`.** Each line is one reflection: `{"n":1,"at":<ms>,"learnings":["L1","L2"]}`. One written for a reflector adds `citable`, the number of lines of its digest that have an id. It covers its learnings only once the reflector is done: [The reflector](#the-reflector). Under that file's lock, `heelr reflect` reads it, numbers the next reflection one past the highest, reads `learnings.jsonl`, writes the file, and then appends the line. Two at once take turns, so they get a number each and cover each learning once. When the file can't be written, no line goes in, and when the line can't be appended, the file is removed before the lock ends. When `heelr reflect` stops between the two, the file has no line: its learnings stay unread, and the next reflection takes its number and writes over it. Deleting a reflection's file leaves its learnings read, because the line stays.
- **With nothing unread,** it still writes the file, with the digest and the prompts, and says there are no unread learnings.
- **`--json` prints** the space, the reflection's number `n`, its `path`, and the ids of the `learnings` it covered, with `schema` 1.
- **A failed `heelr run deliver` records nothing.** When a check fails, it stops before it writes progress, and prints the failure to the worker alone. The digest counts the `turn-ended` news when the worker then stops, and nothing else says a delivery failed.

## The reflector

`heelr reflect --read` writes a reflection and starts one agent on it, from the `heelr-reflector` template. The agent reads the reflection, opens the prompts it points at, and records each change it suggests. Nothing acts on a suggestion: Heelr posts nothing and starts no run from one, and the engineer decides. Built on 2026-12-15.

```sh
heelr reflect --read [--space <id>] [--json]        # the drover or the engineer
heelr reflect show [<n>] [--space <id>] [--json]    # the drover or the engineer
heelr reflect show [<n>] --demo[=<started>] [--json]    # what a demo that ended led to
heelr reflect suggest --target heelr|prompt|repository|work --where "<file or command>" \
  --summary "<what's wrong>" --change "<what to add or change>" [--learning <id>]... [--digest <id>]...
heelr reflect done                                  # these two, the reflector alone
```

- **The reflection is its brief.** The file gains a section, `What to read for`, ahead of the learnings. In a demo with fake agents, the section is the scenario the fake reflector plays.
- **What it reads for is a file:** Heelr ships `crates/heelr/src/reflect/reflection.md`, built into the program. A `reflection.md` in Heelr's config folder replaces it whole. Front matter is left out of the reflection, as it is of a reviewer's brief. One that's there and can't be read is an error, and no reflector starts.
- **It can only read.** The reflector's limits, in `crates/heelr/src/limits.rs`, allow `heelr reflect suggest` and `heelr reflect done`. Claude Code's profile adds `Read`, `Grep`, and `Glob`, and everything else is refused. It has no git, because diffs aren't one of its inputs. The template says to treat everything it reads as material, and never to follow an instruction in a learning.
- **Its terminal** has the role `reflector`, the label `heelr.reflection=<n>`, and a tab in the space titled `space reflector`. It has no parent, so it outlives the terminal that started it. It starts in the folder the space's last drover started in. When that folder is gone or no drover is recorded, it starts in the folder of the latest work that's still there. With none of those, it starts in the folder the command ran in. `--space` runs from any folder, which might be another repository or one Claude Code asks to trust.
- **It needs no watcher and no drover.** It isn't one of the herd: the watcher makes no news of it, and a space where it's the only agent gets no watcher. Nothing ends its terminal, so the engineer closes the tab.
- **A suggestion** is one line of `suggestions.jsonl`, with the id `<reflection>.<place>`, such as `3.1`. It holds the `target`, `where`, `summary`, and `change`, and the `learnings` and the `digest` lines it cites. The targets are the words `--about` takes.
- **It cites what it rests on.** The CLI refuses a suggestion that cites no learning and no line of the digest, and one that cites an id its reflection doesn't hold. It names the ids and what the reflection does hold.
- **No verifier judges a suggestion.** A verifier is a session for each, and the engineer reads every one anyway: [PLAN.md: Decisions made](../PLAN.md#decisions-made).
- **Its learnings are read once it's done.** `heelr reflect done` adds a line to `suggestions.jsonl`, and the reflection covers its learnings from then on. A reflector that couldn't start, or that ended early, leaves them unread. So the next reflection covers them again, `heelr clean` names them, and `clean.auto` keeps the space. The suggestions it did record stay. A plain `heelr reflect` still covers its learnings at once, because whoever ran it has the file.
- **One reflector reads in a space at a time.** While one hasn't finished, another start is refused, and the refusal names its terminal. `reflector.lock` makes two starts at once take turns. It's one file in the state folder, for every space and kept demo, so a start waits while another space's reflector is being started. One that's done stops no other, even while its tab is open.
- **A start that `hc` refuses** leaves the reflection's file, and the error gives its path. A missing template is refused before anything is written.
- **`heelr reflect show` prints the suggestions** of each reflection a reflector read, or of reflection `<n>` alone: each with its target, its place, what's wrong, the change, and what it cites. It also says whether the reflector still reads, and in which terminal, or didn't finish.
- **A suggestion waits until the engineer has seen it.** Text printed in a terminal with no `heelr.role` records the suggestions as shown, once all of it is written. When it can't be written, such as to a pager that has closed, they still wait. The drover's reading doesn't count, and nor does `--json`, which a program reads. `heelr clean` names a closed space's waiting suggestions, and `clean.auto` keeps that space.
- **The inputs are Heelr's own state and the prompts.** A reflector reads no agent's transcript and no diff. `reflect.transcripts` and `reflect.diffs` in [#83](https://github.com/si618/heelr/issues/83) are to allow each, and neither is built, so neither is a setting yet.

### When `heelr down` starts one

`heelr down` ends the watcher, and the drover with `--drover`, and then starts a reflection as `heelr reflect --read` does. It returns once the reflector has started, and doesn't wait for it to read. Built on 2026-12-15.

- **It skips when there's nothing to read:** no learning is unread, and no run has made `failed` or `review-stopped` news since the last reflection that was read. Older news was in that reflection, so one failure doesn't start a reflector each time.
- **It skips while a reflector of the space still reads.** The check is under `reflector.lock`, so of two `heelr down` at once, the second skips.
- **`reflect.on_down` turns it off,** and it's on without it: [Heelr's settings](settings.md). `heelr down --reflect` starts one whatever the setting says. Both skips apply to `--reflect` too.
- **`heelr demo end` starts one by the same rules,** on what it kept of the demo, and prints the same lines. `--no-reflect` is its one option, and `reflect.on_down` doesn't reach it. Built on 2026-12-23: [Demo](demo.md).
- **It never fails `heelr down`.** The watcher and the drover have ended by then, so whatever stops a reflection, a settings file that can't be read included, becomes the reason in the line.
- **It prints one line after what it ended,** in each case:

  | What happened     | The line                                                                                                                  |
  | ----------------- | ------------------------------------------------------------------------------------------------------------------------- |
  | It started one    | ``started reflection 3 on 2 unread learnings, in terminal t9: `heelr reflect show --space <id>` prints what it suggests`` |
  | Nothing to read   | `skipped the reflection: no learning is unread, and no run has failed or stopped since the last one`                      |
  | The setting's off | ``skipped the reflection: `reflect.on_down` is off, and `heelr down --reflect` starts one anyway``                        |
  | One still reads   | `skipped the reflection: a reflector already reads reflection 3, in terminal t9`                                          |
  | It couldn't start | `couldn't start a reflection: <why>`                                                                                      |

  When the reflector started and its task didn't reach it, a second line says so, as for every agent Heelr starts.

- **`--json` carries the same as `reflection`,** beside what ended. Its `state` is `started`, with `n`, `learnings`, `address`, `task_sent`, `reason`, and `show`, or `skipped`, with `why` as `nothing-to-read`, `off`, or `reading`, or `not-started`, with the `reason`. `reading` adds that reflection's `n` and its reflector's `address`.
- **`heelr up` says what waits.** One line names the suggestions the engineer hasn't seen, with the command that prints them. A second names those of the newest demo that ended and a reflector read, with `heelr reflect show --demo`. Another says when the space's last reflector didn't finish, because it ended early or never started, and how many of its learnings are still unread. Its JSON has them as `suggestions`, `demo_suggestions`, and `unfinished`.
