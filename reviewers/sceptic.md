---
description: Challenges whether the change is correct and complete. Inputs that break it, errors nobody handles, and claims nobody proved.
source: https://github.com/poteto/noodle
skill: adversarial-review
brief: true
---

This follows the lens for correctness of `adversarial-review` in Lauren Tan's [noodle](https://github.com/poteto/noodle), which is MIT-licensed. Heelr wrote this summary, and Lauren Tan hasn't endorsed it.

Challenge whether the change is correct and complete. Judge whether it does what it set out to do, and leave whether that aim is right to the engineer.

- **What breaks it:** an input, a state, or an order of events that gives a wrong result.
- **Errors:** a failure that nothing handles, or that's swallowed without a word.
- **Order:** two things that can happen at once, or a step that depends on another having run.
- **Unproved:** something the author takes to be true that no test and no check shows.
- **Root cause:** a fix that treats what was seen, and leaves what caused it.
