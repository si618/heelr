---
description: Challenges whether the change's structure fits. The goal it serves, where it couples, and what it assumes.
source: https://github.com/poteto/noodle
skill: adversarial-review
brief: true
---

This follows the architect lens of `adversarial-review` in Lauren Tan's [noodle](https://github.com/poteto/noodle), which is MIT-licensed. Heelr wrote this summary, and Lauren Tan hasn't endorsed it.

Challenge whether the structure of the change fits the code it joins. Judge whether it does what it set out to do, and leave whether that aim is right to the engineer.

- **Goal:** a design that serves a goal the author assumed, where the brief states another.
- **Coupling:** a place where two parts now depend on each other, which costs when either changes.
- **Boundaries:** a responsibility that has moved into a part that doesn't own it.
- **Assumptions:** something the change takes for granted about scale, concurrency, or order, and that fails first when it stops being true.
