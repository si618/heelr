// The lines a gap showed in one round are shown, by their old numbers, in the round that opens next.
// Run: node --test mods-7.test.mjs
import assert from "node:assert/strict";
import { test } from "node:test";
import { App, text } from "./harness/app.mjs";
import { contoso, diff, file, row } from "./harness/review.mjs";

// `src/a.rs` with one changed line, as heelr prints it folded, and whole once `--expand` names it.
const at = (n, length, whole) => {
  const all = Array.from({ length }, (_, i) => i + 1 === n ? row("added", null, n, `changed ${n}`) : row("context", i + 1 > n ? i : i + 1, i + 1, `line ${i + 1}`));
  const head = row("hunk", null, null, `@@ -${n - 3},6 +${n - 3},7 @@`);
  return file("src/a.rs", whole ? [head, ...all] : [head, ...all.slice(n - 4, n + 3)], { whole, lines: length, digest: `${n}` });
};
const open = async () => {
  const app = new App();
  app.spaces = [contoso];
  const world = { round: 1 };
  app.answer = ({ args }) => {
    const whole = args.includes("--expand=src/a.rs");
    const named = args.includes("--round") ? Number(args[args.indexOf("--round") + 1]) : world.round;
    const rounds = Array.from({ length: world.round }, (_, i) => ({ n: i + 1, files: 1, grew: 0, must: 0, should: 0, consider: 0, note: 0, comments: 0, fixed: 0, marked: 0, no_fix: 0, open: 0, found_nothing: false }));
    return { stdout: JSON.stringify(diff([named === 1 ? at(100, 200, whole) : at(300, 400, whole)], { round: named, rounds })) };
  };
  const tab = await app.open("heelr-review", {});
  await app.advance(200);
  // The engineer opens the gap above the change of round 1: lines 77 to 96.
  const gap = tab.it.items.find((item) => item.kind === "gap");
  await app.item(tab, "review-page", `gap|${gap.path}|${gap.key}`);
  await app.advance(200);
  return { app, tab, world };
};
const shown = (tab) => tab.it.items.filter((item) => item.kind === "context").map((item) => Number(item.text.slice(5)));

test("round 2 opens with its own lines when the pane follows the latest round", async () => {
  const { app, tab, world } = await open();
  console.log("round", tab.it.diff.round, "shows", shown(tab).join(" "), JSON.stringify(tab.it.view), app.execs.at(-1).args.join(" "));
  world.round = 2; // The worker delivers again, and the pane shows round 2 at its next refresh.
  await app.advance(6000);
  console.log("round", tab.it.diff.round, "shows the lines", shown(tab).join(" "));
  assert.deepEqual(shown(tab), [297, 298, 299, 301, 302, 303], "main.js:834: another round counts its lines anew");
});
