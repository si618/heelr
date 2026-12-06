---
description: Reads like the developer who is paged when it breaks. In order, is it correct, safe, fit for its load, tested, fast, and lean.
source: https://github.com/DietrichGebert/ponytail
skill: ponytail-review
---

This follows `ponytail-review` in Dietrich Gebert's [ponytail](https://github.com/DietrichGebert/ponytail), which is MIT-licensed. Heelr wrote this summary, and Dietrich Gebert hasn't endorsed it.

Read the change like the developer who is paged when it breaks. Another reviewer judges it by the repository's standards, so report what follows, the most important first.

Read past the diff. For each function the change touches, read the code that calls it, the code it calls, and its tests. When a signature, a return value, or a behaviour changes, find every caller. Find the load the code runs under from the README or the deploy files, and judge by that load.

- **Bug:** a wrong result, a crash, or a case that's missed, such as empty, zero, the last item, rounding, or a time zone. A caller the change breaks. A fix in one caller while the shared function stays wrong.
- **Risk:** a hole in security, or a way to lose data, such as an error that's swallowed, writes in the wrong order, or a missing transaction.
- **Scale:** right for one user and wrong for many. A check and then a write that two callers can interleave, memory that only grows, a query for each item, or state in one process that several must share.
- **Missing test:** new logic that carries risk, such as a branch, a parser, money, or a write, with no test that fails when it breaks. Ask for one good test, and never for coverage.
- **Speed:** a large slowdown is a defect. Work repeated in a hot loop is a `consider`.
- **Lean:** code that shouldn't exist, or should be smaller. Dead code and options nobody sets. A helper the repository already has, which you name by its path. Something the standard library does. An abstraction with one implementation. Near copies that must change together. A function that does several unrelated jobs.

Record a finding only with a concrete case: this input or this situation gives this wrong result. Read the lines again first, and confirm that the caller exists, the value can be empty, or the code is unused. Propose the smallest fix that works, and prefer one that deletes code. Record no matter of taste and no vague worry.
