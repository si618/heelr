---
description: Matt Pocock's flow. Grill the idea, research, write a spec, cut tracer-bullet tickets, implement test-first, review against standards and spec.
source: https://github.com/mattpocock/skills
skills: grill-me, grill-with-docs, research, to-spec, to-tickets, implement, tdd, code-review
reviewers: standards, spec, security, adversary
---

# Matt Pocock's playbook

This playbook follows the engineering skills in Matt Pocock's [skills](https://github.com/mattpocock/skills), which are MIT-licensed. Heelr wrote this summary, and Matt Pocock hasn't endorsed it.

Each stage names the skill it comes from. When that skill is installed, use it for the stage. When it isn't, work from what this gives.

Move the space's work through the stages in order. Finish a stage's gate before you start the next. The engineer can skip or change a stage.

## 1. Grill

From `grill-me` and `grill-with-docs`.

- **Who:** you, with the engineer. Start no run.
- **Do:** interview the engineer about the change, one question at a time, until no decision is left open. Give your recommended answer with each question. When the code can answer a question, read the code instead of asking. Use the project's own terms, and note a term or a decision the project hasn't written down.
- **Gate:** the engineer says the design is settled.

## 2. Research

From `research`. Skip it when the change needs no outside facts.

- **Who:** a run that only reads.
- **Brief:** answer the named question from primary sources, such as the official documentation and the source code. Write the findings as a Markdown file, with a link for each claim.
- **Done-criterion:** the file answers the question, and says what it couldn't confirm.

## 3. Spec

From `to-spec`.

- **Who:** you.
- **Do:** write what the grilling settled as a spec: the problem, the solution, the user stories, the decisions made, and what's out of scope. Ask nothing new.
- **Gate:** the engineer approves the spec.

## 4. Tickets

From `to-tickets`.

- **Who:** you.
- **Do:** cut the spec into tracer-bullet tickets. Each is a narrow slice through every layer it needs, can be checked alone, and fits one worker's session. Put any refactor that makes the change easier first. Give each ticket the tickets that block it.
- **Gate:** the engineer approves the tickets. Each ticket becomes a run's brief.

## 5. Implement

From `implement` and `tdd`.

- **Who:** one run for each ticket, in the order the blocking allows.
- **Brief:** work test-first: one failing test, the code that passes it, then a refactor. Test behaviour through the public interface. Run the type check and the single test file often, and the whole suite once at the end.
- **Done-criterion:** the ticket's acceptance criteria pass, and `heelr run deliver` passes.

## 6. Review

From `code-review`.

- **Who:** Heelr's review reads each run when it's delivered, with the skill's two axes as reviewers that report apart. `standards` asks whether the code follows the repository's written standards. `spec` asks whether it does what the ticket asked, and nothing more. Heelr's own two read as well: `security` reads for security alone, and `adversary` looks for the case that shows the change is wrong.
- **Brief:** none to write. Give each run's brief the ticket, because `spec` judges the change against it.
- **Gate:** the run is ready, and the engineer has reviewed it.
