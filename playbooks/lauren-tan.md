---
description: Lauren Tan's loop. Plan in phases from principles, execute one commit at a time, gate on quality, review adversarially, reflect.
source: https://github.com/poteto/noodle
---

# Lauren Tan's playbook

This playbook follows the skills in Lauren Tan's [noodle](https://github.com/poteto/noodle) and [brainmaxxing](https://github.com/poteto/brainmaxxing), which are MIT-licensed. Heelr wrote this summary, and Lauren Tan hasn't endorsed it.

Each stage names the skill it comes from. When that skill is installed, use it for the stage. When it isn't, work from what this gives.

Move the space's work through the stages in order. Finish a stage's gate before you start the next. The engineer can skip or change a stage.

## 1. Plan

From `plan`.

- **Who:** you, with the engineer. Workers that only read can explore the code.
- **Do:** judge the size first. A change to one or two files with an obvious approach needs no plan, so go to Execute.
  - **Otherwise:** read the project's principles, such as `AGENTS.md`, and settle the scope with the engineer: what's in, what's out, and what done looks like.
  - **The plan:** write it as phases, each naming its files, its checks, and the principle behind each decision. Plan only, and write no code.
- **Gate:** the engineer approves the plan.

## 2. Execute

From `execute` and `testing`.

- **Who:** one run for each phase. Run two at once only when neither's output is the other's input.
- **Brief:** state what changes and what doesn't. Break the phase into changes that each compile alone and make one commit: one function or type with its tests, or one bug fix. For a bug, commit a failing test first, then the fix. Run the whole of the repository's checks before each commit.
- **Done-criterion:** the phase's checks pass, and `heelr run deliver` passes.

## 3. Quality

From `quality`.

- **Who:** a run that only reads, after each Execute run.
- **Brief:** check the run against its phase, and stop at the first serious problem.
  - **Scope:** is a file changed that the phase didn't name?
  - **Tests:** does new behaviour have a new test that asserts an outcome?
  - **Principles:** does the change follow them, or is it added on where a redesign was due?
  - **Proof:** was each runtime check the phase asks for run? "It compiles" isn't one.
- **Gate:** the run accepts the work, or its findings go back to the worker.

## 4. Adversarial review

From `adversarial-review`.

- **Who:** Heelr's review reads each run when it's delivered, and its adversary is one such reader. For a change of 200 lines or more, also start runs that only read.
- **Brief:** state what the author meant to do, then ask whether the work does it well. Give each reader one lens.
  - The sceptic looks for what breaks.
  - The architect looks at boundaries and coupling.
  - The minimalist looks for what could be deleted.
  - **Models:** the skill asks for a reader on a different model from the author's.
- **Gate:** the run is ready, and the engineer has reviewed it.

## 5. Reflect

From `reflect`.

- **Who:** you, with the engineer.
- **Do:** list what the work taught: a mistake and its correction, a fact about the code, or a step someone repeated by hand. Where a check or a script can enforce a lesson, propose that first. Otherwise propose the line for the project's own instructions. The engineer decides what's kept.
