// Closing a review tab while Prism colours its file marks the file as too slow for Prism.
// Run: node --test mods-5.test.mjs
import assert from "node:assert/strict";
import { test } from "node:test";
import { App, all } from "./harness/app.mjs";
import { change, contoso, diff, file, row } from "./harness/review.mjs";

// Python: a language the mod's own lexer doesn't know, so it's drawn in one colour without Prism.
const code = file("src/site.py", [
  row("hunk", null, null, "@@ -1,1 +1,3 @@"),
  row("context", 1, 1, "import os"),
  row("added", null, 2, "def name():"),
  row("added", null, 3, '    return "contoso"'),
]);
const start = async (disk) => {
  const app = new App(disk);
  app.spaces = [contoso];
  app.answer = () => ({ stdout: JSON.stringify(diff([code])) });
  return app;
};
// The kinds of token drawn in colour on the page, from the runs `inked` holds.
const coloured = (tab) => [...tab.it.inked.values()].flat().filter((run) => run.kind).length;
const slow = (app) => app.disk.storage.get("heelr-review")?.get("slow");

test("a tab that closed as its file was coloured leaves the file's colours to the next tab", async () => {
  const app = await start();
  const first = await app.open("heelr-review", {});
  // The diff arrives, and the pane stores the file as slow before Prism's first job. The
  // engineer closes the tab, or the panel does as the run is done, before the job runs.
  const stop = app.at.bind(app);
  app.at = (ms, act, view) => stop(view === first && ms === 0 ? 5 : ms, act, view);
  await app.advance(21);
  console.log("while Prism works, the storage's slow files:", slow(app));
  await app.close(first);
  const later = await app.open("heelr-review", {});
  await app.advance(5000);
  console.log("closed. The storage's slow files:", slow(app), "· coloured runs in the next tab:", coloured(later));
  assert.ok(coloured(later) > 0, "docs/review-surface.md:85-86: the mod leaves to its lexer a file after a job that took over 250 ms or that the app stopped. No job of this file ran");
});

test("a tab that stays open colours the file, and so does the next", async () => {
  const app = await start();
  const first = await app.open("heelr-review", {});
  await app.advance(1000);
  assert.ok(coloured(first) > 0);
  await app.close(first);
  const later = await app.open("heelr-review", {});
  await app.advance(1000);
  assert.ok(coloured(later) > 0);
});
