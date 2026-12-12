# Learnings

`heelr learn` is built: an agent or the engineer records a surprise or a correction in the space's state. Nothing reads the learnings yet. A reflection that reads them and suggests changes is the rest of [#83](https://github.com/si618/heelr/issues/83), and isn't built.

```sh
heelr learn "<what happened>" --helped "<what would have helped>" [--about heelr|prompt|repository|work]
```

- **What to record:** a surprise or a correction. That's an instruction that was wrong, missing, or contradictory, a failure nothing predicted, or a correction from the engineer or a review. Each of the four templates states this in one line with the command. The reviewer's and the verifier's templates allow `Bash(heelr learn:*)`. Built on 2026-12-12.
- **The CLI writes it,** as one line of `spaces/<space>/learnings.jsonl`, appended under the log's lock as every log is. The next id, `L1`, `L2`, and so on, is counted under the same lock, so two agents that record at once get an id each.
- **The CLI fills in who and when.** From the labels of the terminal the command runs in, as `heelr session` reads them, it adds `role`, `run`, `review`, `round`, `reviewer`, and `address`. It adds `session` from the terminal's last line in its own space's `sessions.jsonl`, even when `--space` names another, `folder` from the folder the command ran in, and `at`. A field the terminal has no value for is left out, and nothing stands in for it.
- **`--json` prints the record** with the space and `schema` 1, as every JSON output does.
- **Any terminal can record one.** It isn't a role's command, so the drover, a worker, a reviewer, a verifier, and the engineer's own terminal, which has no `heelr.role`, all can. A record from the engineer's terminal has no `role`.
- **It needs a space:** the terminal's `herdr.space`, or `--space <id>`. With neither, it refuses with `pass --space, or run this in a terminal that belongs to a space`. A space with no state folder is refused too, so a mistyped id makes no folder.
- **`--about` says where the fix would go:** `heelr` for Heelr's code or its shipped prompts, `prompt` for the engineer's own playbook or reviewer, or how the drover briefs, `repository` for the repository's own files, and `work` for the work itself. It's optional, and the templates leave it out to keep their line short.
- **`heelr clean` keeps every learning** while the space is open. It rewrites only `news.jsonl`, `progress.jsonl`, and `sessions.jsonl` for a run that's over. A closed space's folder goes whole, learnings with it.
- **The fake demo records one.** Each fake worker runs `heelr learn` after it answers the finding its review handed back, so `heelr demo --fake` and its integration test cover the command.
