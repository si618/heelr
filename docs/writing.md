# Writing examples

This file gives a before and after for the rules in [AGENTS.md: Writing style](../AGENTS.md#writing-style) that need one. AGENTS.md states each rule, and an agent reads it at the start of every task, so its examples live here. Built on 2026-12-20.

## Sentences

| Rule                                                  | Write                                                                                         | Not                                                                                   |
| ----------------------------------------------------- | --------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------- |
| Give every pronoun a clear referent                   | The watcher holds the drover's news while the space is paused.                                | It holds them while the space is paused.                                              |
| Write out what an ellipsis or _either way_ leaves out | `heelr up` starts no drover when the space has one.                                           | `heelr up` starts none when there's one.                                              |
| Write out what an ellipsis or _either way_ leaves out | Whether the panel or a terminal runs `heelr up`, the drover starts in the space's folder.     | Either way, the drover starts in the space's folder.                                  |
| Write each clause in full                             | The run has ended, and the panel has nothing to show.                                         | The run has ended, and nothing for the panel.                                         |
| Attach a clause to the noun it describes              | `heelr clean` removes the review of a run whose worktree is gone.                             | `heelr clean` removes a run's review whose worktree is gone.                          |
| Keep the subject next to its verb                     | `heelr up` refuses to run in an agent's terminal, and so does `heelr run start`.              | `heelr up`, like `heelr run start` in an agent's terminal, refuses to run.            |
| State the claim outright                              | A skipped job satisfies a required check, so a skipped `check` can hide a failed one.         | A skipped job is the pass that hides a failure.                                       |
| Give a reason with _because_                          | A render doesn't call `cx.notify()`, because the app throws on it outside an event or a task. | A render doesn't call `cx.notify()`: the app throws on it outside an event or a task. |
| Make a bold lead say what to do                       | **Run `just check-mods` before you open the pull request.**                                   | **Mod checks.**                                                                       |
| Tie a claim to a date or a commit                     | The app refuses `cx.notify()` in a render, read from herdr-app `11ca88f`.                     | The app currently refuses `cx.notify()` in a render.                                  |
| Tie a claim to a date or a commit                     | Until 2026-12-13 the clean-up button showed `Clean up` beside its broom.                      | The clean-up button used to show `Clean up` beside its broom.                         |
| Use the perfect tense with _since_                    | The panel's header has shown the space's name since 2026-12-19.                               | The panel's header shows the space's name since 2026-12-19.                           |

## Comments

A comment says what the line does and why, in one or two lines. The history goes in the commit message.

Write:

```yaml
# Runs on each edit of the title or description, apart from checks.yml, so an edit
# doesn't repeat the Rust lint and the tests.
```

Not:

```yaml
# It's a workflow of its own so that editing the title or description runs this job
# alone. In checks.yml, an edit cancelled the run in progress and repeated the Rust
# lint and the tests, and a run cancelled before its matrix expanded reported a
# failed `test`.
```

## Pull request descriptions

A description of about 250 words says what changed as the reader sees it, what was run, what wasn't, and why. Leave out what another place holds:

- **Each part as built:** the area's `docs/` file. A list that repeats it, item by item, is the usual way past the limit.
- **Alternatives and the sources read:** the commit messages.
- **Background:** the issue that the trailers name.
