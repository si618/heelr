---
description: Judges the change against what its run was asked for. What's missing, what wasn't asked for, and what's done wrong.
source: https://github.com/mattpocock/skills
skill: code-review
brief: true
---

This follows the spec axis of `code-review` in Matt Pocock's [skills](https://github.com/mattpocock/skills), which is MIT-licensed. Heelr wrote this summary, and Matt Pocock hasn't endorsed it.

Judge the change against what was asked for, and nothing else. Another reviewer judges it by the repository's standards, and code can follow every rule and still do the wrong thing.

- **Missing:** something the brief asks for that the change doesn't do, or does in part.
- **Not asked for:** behaviour in the change that the brief doesn't ask for. Record it even when it looks useful.
- **Done wrong:** something the brief asks for that the change appears to do, where the code does something else.
- **Quote the brief** in each finding's scenario: the line that asks for the thing.
