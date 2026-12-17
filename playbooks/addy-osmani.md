---
description: Addy Osmani's lifecycle. Define a spec, plan small tasks, build in slices, verify, review on five axes, ship.
source: https://github.com/addyosmani/agent-skills
skills: spec-driven-development, idea-refine, planning-and-task-breakdown, context-engineering, deprecation-and-migration, incremental-implementation, test-driven-development, doubt-driven-development, debugging-and-error-recovery, code-review-and-quality, security-and-hardening, performance-optimization, shipping-and-launch
reviewers: five-axes
---

# Addy Osmani's playbook

This playbook follows the lifecycle of Addy Osmani's [agent-skills](https://github.com/addyosmani/agent-skills), which is MIT-licensed: define, plan, build, verify, review, ship. Heelr wrote this summary, and Addy Osmani hasn't endorsed it.

Each stage names the skill it comes from. When that skill is installed, use it for the stage. When it isn't, work from what this gives.

Move the space's work through the stages in order. Finish a stage's gate before you start the next. The engineer can skip or change a stage.

## 1. Define

From `spec-driven-development` and `idea-refine`.

- **Who:** you, with the engineer. Start no run.
- **Do:** write a spec before any code: the objective, what's in scope, what's out of scope, and acceptance criteria that a test can check. When the idea is vague, offer a few options first, then settle on one.
- **Gate:** the engineer approves the spec.

## 2. Plan

From `planning-and-task-breakdown`, `context-engineering`, and `deprecation-and-migration`.

- **Who:** you, with the engineer. A worker that only reads can map the code first.
- **Do:** break the spec into small tasks, in the order their dependencies need. Give each task its acceptance criteria and the command that verifies it. Point each task's brief at the sections of the spec it needs, and no more. When the work removes or replaces something, plan how its users move over before it goes.
- **Gate:** the engineer approves the task list.

## 3. Build

From `incremental-implementation`, `test-driven-development`, `context-engineering`, and `doubt-driven-development`.

- **Who:** one run for each task.
- **Brief:** build the task as thin slices that each work end to end. For each slice, write a failing test, make it pass, then tidy the code, and commit. Keep the build passing between slices. Touch nothing outside the task. Read the spec sections the brief names, and load nothing else. Before a decision that's hard to undo, have a fresh context argue against it.
- **Done-criterion:** the task's acceptance criteria pass, shown by its verifying command.

## 4. Verify

From `test-driven-development` and `debugging-and-error-recovery`.

- **Who:** the run that built the task.
- **Brief:** tests are the proof, so report the command you ran and what it printed. For a bug, write a test that reproduces it before you fix it.
- **Gate:** `heelr run deliver` passes the repository's checks.

## 5. Review

From `code-review-and-quality`, `security-and-hardening`, and `performance-optimization`.

- **Who:** Heelr's review reads each run when it's delivered, with one reviewer. `five-axes` reads for correctness, readability and simplicity, architecture, security, and performance. Its security and performance axes are what `security-and-hardening` and `performance-optimization` cover, so a run that fixes a finding on either uses that skill.
- **Brief:** none to write. Give each run's brief what the task asked for, because `five-axes` judges the change against it.
- **Gate:** the run is ready, and the engineer has reviewed it.

## 6. Ship

From `shipping-and-launch`.

- **Who:** you, with the engineer.
- **Do:** go through what a release needs: the checks pass, the change has a way back, and the engineer knows what to watch afterwards. The engineer pushes and merges.
