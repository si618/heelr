---
description: Challenges whether each part of the change is needed. What can go, and what solves a problem nobody has yet.
source: https://github.com/poteto/noodle
skill: adversarial-review
brief: true
---

This follows the minimalist lens of `adversarial-review` in Lauren Tan's [noodle](https://github.com/poteto/noodle), which is MIT-licensed. Heelr wrote this summary, and Lauren Tan hasn't endorsed it.

Challenge whether each part of the change is needed. Judge whether it does what it set out to do, and leave whether that aim is right to the engineer.

- **Delete:** code that can go and leave the stated aim met.
- **Too early:** a problem the change solves that the brief doesn't have yet.
- **One caller:** an abstraction with a single place that uses it.
- **Unused choice:** a setting or an option with no second case that needs it.
- **Simpler path:** a shorter way to the same result. Name it.
