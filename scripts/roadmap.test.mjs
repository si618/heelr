import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { cpSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

import { load } from "js-yaml";

import { idsIn, problemsIn, unknownIn } from "./roadmap.mjs";

const SCRIPT = fileURLToPath(new URL("./roadmap.mjs", import.meta.url));

/** An item's YAML, from a whole one with these fields changed, or left out when null. */
function item(changes = {}) {
  const fields = {
    id: "mend-fences",
    title: "Fences mend themselves",
    why: "Ada mends them by hand",
    when: "next",
    "done-when": "A broken fence is whole by morning",
    ...changes,
  };
  const lines = Object.entries(fields)
    .filter(([, value]) => value !== null)
    .map(([name, value]) => `${name}: ${value}`);
  return `- ${lines.join("\n  ")}\n`;
}

const problems = (text) => problemsIn(text, load);

/** A folder with the script and a roadmap, and no npm package, as the pr-text job has. */
function bare(t, roadmap) {
  const folder = mkdtempSync(join(tmpdir(), "heelr-roadmap-"));
  t.after(() => rmSync(folder, { recursive: true, force: true }));
  mkdirSync(join(folder, "scripts"));
  cpSync(SCRIPT, join(folder, "scripts", "roadmap.mjs"));
  writeFileSync(join(folder, "roadmap.yaml"), roadmap);
  return (content) => {
    writeFileSync(join(folder, "event.json"), content);
    return spawnSync(
      process.execPath,
      [join("scripts", "roadmap.mjs"), "--event", "event.json"],
      { cwd: folder, encoding: "utf8" },
    );
  };
}

test("problemsIn passes an item of each when with the fields it needs", () => {
  const text = [
    item({ id: "a", when: "now", issue: 12 }),
    item({ id: "b2-c" }),
    item({ id: "d", when: "later", "done-when": null }),
    item({ id: "e", when: "done", finished: "2028-02-29" }),
    item({
      id: "f",
      when: "dropped",
      "done-when": null,
      finished: "2026-12-30",
    }),
  ].join("\n");

  assert.deepEqual(problems(text), []);
});

for (const [name, changes, expected] of [
  ["an id with a capital", { id: "Mend" }, /^item 1, Mend: give it an id of/],
  ["an id with two hyphens", { id: "a--b" }, /^item 1, a--b: give it an id of/],
  ["an id that's a number", { id: 15 }, /^item 1, 15: give it an id of/],
  ["no id", { id: null }, /^item 1: give it an id of/],
  ["an unknown when", { when: "soon" }, /mend-fences: set when to one of now,/],
  ["no when", { when: null }, /mend-fences: set when to one of now,/],
  ["no title", { title: null }, /mend-fences: add title$/],
  ["no why", { why: null }, /mend-fences: add why$/],
  ["an empty why", { why: '" "' }, /mend-fences: write why as one line/],
  ["a title of two lines", { title: '"a\\nb"' }, /write title as one line/],
  ["a title that's a number", { title: 5 }, /write title as one line/],
  ["a next with no done-when", { "done-when": null }, /that's next needs$/],
  [
    "a now with no done-when",
    { when: "now", "done-when": null },
    /that's now needs$/,
  ],
  [
    "a done with no done-when",
    { when: "done", finished: "2026-12-30", "done-when": null },
    /that's done needs$/,
  ],
  ["a done with no date", { when: "done" }, /add finished, .* is done$/],
  ["a dropped with no date", { when: "dropped" }, /add finished, .* dropped$/],
  ["a next with a date", { finished: "2026-12-30" }, /remove finished, /],
  [
    "a day that isn't in its month",
    { when: "done", finished: "2026-02-29" },
    /write finished as a real date/,
  ],
  [
    "a month that isn't in the year",
    { when: "done", finished: "2026-13-01" },
    /write finished as a real date/,
  ],
  [
    "a date in another form",
    { when: "done", finished: "30/12/2026" },
    /write finished as a real date/,
  ],
  ["an issue with a mark", { issue: '"#12"' }, /write issue as the issue's/],
  ["an issue of 0", { issue: 0 }, /write issue as the issue's/],
  ["an issue that isn't whole", { issue: 1.5 }, /write issue as the issue's/],
  ["an unknown field", { owner: "Ada" }, /remove the unknown field "owner"/],
])
  test(`problemsIn refuses ${name}, and names the item`, () => {
    const found = problems(item(changes));

    assert.equal(found.length, 1, found.join("\n"));
    assert.match(found[0], /^item 1/);
    assert.match(found[0], expected);
  });

test("problemsIn refuses an id that an earlier item has", () => {
  assert.deepEqual(problems(item() + item({ id: "other" }) + item()), [
    "item 3, mend-fences: change its id, which an earlier item has",
  ]);
});

test("problemsIn refuses a file that isn't a list of items, or isn't YAML", () => {
  assert.match(problems("[]\n")[0], /one list of items/);
  assert.match(problems("now: []\n")[0], /one list of items/);
  assert.match(problems("- fence\n")[0], /^item 1: write it as fields/);
  assert.match(problems("- id: [\n")[0], /^fix the YAML: /);
});

test("problemsIn refuses an id the plain pattern would read differently", () => {
  const rest = "title: a\n  why: b\n  when: later\n";
  for (const text of [
    `- id: "mend"\n  ${rest}`,
    `- id: mend # soon\n  ${rest}`,
    `-  id: mend\n   ${rest.replaceAll("\n  ", "\n   ")}`,
    `- ${rest}  id: mend\n`,
    `  - id: mend\n    ${rest.replaceAll("\n  ", "\n    ")}`,
  ]) {
    assert.equal(load(text)[0].id, "mend");
    assert.match(problems(text).join(), /^item 1, mend: start it with/, text);
  }
});

test("idsIn and the YAML parser read the same ids, with either line end", () => {
  const text = item({ id: "a" }) + "\n# - id: no\n" + item({ id: "b-2" });

  for (const file of [text, text.replaceAll("\n", "\r\n")]) {
    assert.deepEqual(idsIn(file), ["a", "b-2"]);
    assert.deepEqual(
      load(file).map(({ id }) => id),
      ["a", "b-2"],
    );
  }
});

test("unknownIn finds each Roadmap line that names no item", () => {
  const ids = ["mend-fences", "a"];

  assert.deepEqual(unknownIn("Why\n\nRefs: #12\nSee Roadmap: x", ids), []);
  assert.deepEqual(unknownIn("Roadmap: mend-fences \r\nRoadmap: a", ids), []);
  assert.deepEqual(
    unknownIn("one\r\nRoadmap: mend\r\nroadmap: b", ids),
    [2, 3],
  );
  assert.deepEqual(unknownIn("Roadmap: Mend-Fences\nRoadmap:b-", ids), [1]);
});

test("unknownIn passes a Roadmap line that isn't one word shaped as an id", () => {
  for (const value of ["we plan to mend", "gates, a", "gates.", "b--a", ""])
    assert.deepEqual(unknownIn(`Roadmap: ${value}`, ["a"]), [], value);
});

test("the event check needs no npm package, and never prints the description", (t) => {
  const run = bare(t, item());
  const event = (body) => run(JSON.stringify({ pull_request: { body } }));

  const known = event("Closes: #12\nRoadmap: mend-fences");
  const unknown = event("one\nRoadmap: fabrikam");
  const none = event(null);
  const byHand = run("{}");

  assert.equal(known.status, 0, known.stderr);
  assert.equal(unknown.status, 1, unknown.stderr);
  assert.match(unknown.stdout, /^the pull request's description:2: name an/);
  assert.doesNotMatch(unknown.stdout + unknown.stderr, /fabrikam/);
  assert.equal(none.status, 0, none.stderr);
  assert.equal(byHand.status, 0, byHand.stderr);
});

test("the event check exits with 2 on an event it can't parse, and doesn't print it", (t) => {
  const broken = bare(t, item())("fabrikam");

  assert.equal(broken.status, 2);
  assert.match(broken.stderr, /can't read the event file/);
  assert.doesNotMatch(broken.stdout + broken.stderr, /fabrikam/);
});
