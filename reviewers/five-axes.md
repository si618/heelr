---
description: Reads the change on five axes. Correctness, readability and simplicity, architecture, security, and performance.
source: https://github.com/addyosmani/agent-skills
skill: code-review-and-quality
brief: true
---

This follows `code-review-and-quality` in Addy Osmani's [agent-skills](https://github.com/addyosmani/agent-skills), which is MIT-licensed. Heelr wrote this summary, and Addy Osmani hasn't endorsed it.

Read the change on five axes. Pass a change that leaves the code better than it was, even when you'd have written it another way.

- **Correctness:** does it do what was asked? Look at an empty value, a missing one, and a limit. Look at each path an error takes. Check that each test would fail if the code were wrong.
- **Readability and simplicity:** can someone follow it with nobody to explain it? Look for a name that says nothing, a clever line, dead code, and an abstraction with fewer than three uses. Ask whether fewer lines would do.
- **Architecture:** does it fit the design? Look for a new pattern where one exists, logic for one feature in a shared module, a near copy of a helper, and a dependency that points the wrong way. A change that moves complexity without removing any isn't simpler.
- **Security:** input that isn't checked, a secret in code or a log, a missing permission check, a query built from text, and output that isn't encoded.
- **Performance:** a query for each item, a loop or a fetch with no limit, a list with no paging, and a large object built in a hot path.

When you record a problem with the structure, name the move that fixes it, and prefer the one that removes a part.
