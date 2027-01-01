import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

import * as heelr from "../heelr/logic.js";
import { unhidden as inReview } from "../heelr-review/logic.js";
import { undeclared } from "../handled-keys.mjs";
import {
  KEYS,
  PULLS_KEY,
  REAVR_KEY,
  SHOW_KEY,
  answerOf,
  closing,
  question,
  rowOf,
  unhidden,
  without,
} from "./logic.js";

/** @param {number} number @param {object} [more] @returns {any} */
const pull = (number, more = {}) => ({
  key: `pr-${number}`,
  folder: `/reavr/${number}`,
  repository: "contoso/site",
  number,
  url: `https://github.com/contoso/site/pull/${number}`,
  title: "Fix the header",
  author: "ada",
  comments: 0,
  ...more,
});

test("the keys are the ones the heelr mod reads and writes", () => {
  const { PULLS_KEY: pulls, REAVR_KEY: reavr, SHOW_KEY: show } = heelr;
  assert.deepEqual([PULLS_KEY, REAVR_KEY, SHOW_KEY], [pulls, reavr, show]);
});

test("rowOf gives the title, then the number, the author, and the comments", () => {
  assert.deepEqual(rowOf(pull(271, { comments: 1 })), {
    title: "Fix the header",
    line: "site#271 · ada · 1 comment",
    tooltip: "Fix the header\ncontoso/site#271",
  });
  assert.match(rowOf(pull(271)).line, /0 comments$/);
});

test("rowOf marks what hides or turns a stranger's text", () => {
  const row = rowOf(pull(1, { title: "a\u202eb", author: "a\u200bda" }));

  assert.equal(row.title, "a\ufffdb");
  assert.equal(row.tooltip, "a\ufffdb\ncontoso/site#1");
  assert.match(row.line, /a\ufffdda/);
});

test("unhidden marks the characters that the review pane does", () => {
  const differ = [];
  for (let code = 0; code <= 0x10ffff; code += 1)
    for (const text of [
      `a${String.fromCodePoint(code)}`,
      `⚠${String.fromCodePoint(code)}⚠`,
    ])
      if (unhidden(text) !== inReview(text)) differ.push(code);

  assert.deepEqual(differ, []);
});

test("answerOf reads the schema it knows, and says why it can't read another", () => {
  const ran = (/** @type {string} */ stdout) =>
    answerOf({ code: 0, stdout, stderr: "" });
  const unread = { ok: false, error: "This mod can't read what heelr printed" };

  assert.deepEqual(ran('{"schema":1,"pulls":[]}'), {
    ok: true,
    answer: { schema: 1, pulls: [] },
  });
  assert.deepEqual(ran('{"schema":2}'), unread);
  assert.deepEqual(ran("no JSON"), unread);
});

test("answerOf gives heelr's own words for a failure", () => {
  const failed = (/** @type {string} */ stderr) =>
    answerOf({ code: 1, stdout: "", stderr });

  assert.deepEqual(failed("Error: it isn't open\n\nCaused by: x"), {
    ok: false,
    error: "it isn't open",
  });
  assert.deepEqual(failed(""), { ok: false, error: "heelr exited 1" });
});

test("question names the comments, and the clone that no other pull request uses", () => {
  const one = pull(1, { comments: 2 });
  const other = pull(2, { repository: "Contoso/Site" });
  const elsewhere = pull(3, { repository: "contoso/docs" });

  assert.equal(
    question([one, elsewhere], one, []),
    "Delete your 2 comments, the viewed marks, Heelr's copy of it, and the clone of contoso/site? Nothing brings them back.",
  );
  assert.equal(
    question([one, other], other, []),
    "Delete the viewed marks and Heelr's copy of it? Nothing brings them back.",
  );
});

test("question names the clone once each other pull request that uses it is being removed", () => {
  const [one, two, three] = [pull(1), pull(2), pull(3)];
  const removing = new Set([two.url.toUpperCase()]);

  assert.match(question([one, two], one, removing), /the clone of contoso/);
  assert.doesNotMatch(question([one, two, three], one, removing), /clone/);
});

test("question and closing take each review of one pull request", () => {
  const one = pull(1, { comments: 2 });
  const older = pull(1, { key: "pr-old", folder: "/old", comments: 1 });
  const record = {
    space: "s1",
    tabs: { "/reavr/1": "t1", "/old": "t2", "/reavr/2": "t3" },
  };

  const { close, record: kept } = closing(record, [one, older, pull(2)], one);

  assert.match(question([one, older], one, []), /your 3 comments.*clone/);
  assert.deepEqual(close, ["t1", "t2"]);
  assert.deepEqual(kept, { space: "s1", tabs: { "/reavr/2": "t3" } });
  assert.deepEqual(closing(null, [one], one), { close: [], record: null });
});

test("without leaves out each review of the pull request, whatever its link's letter case", () => {
  const [one, two] = [pull(1), pull(2)];
  const older = pull(1, { key: "pr-old", url: one.url.toUpperCase() });

  assert.deepEqual(without([one, two, older], one), [two]);
});

test("the mod handles no key its KEYS leaves out", () => {
  const sources = ["main.js", "logic.js"].map((file) =>
    readFileSync(new URL(`./${file}`, import.meta.url), "utf8"),
  );

  const left = undeclared(sources, KEYS);

  assert.deepEqual(left, []);
});
