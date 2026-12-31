// Two review tabs of one review overwrite each other's `Viewed` marks in the app's storage.
// Run: node --test mods-4.test.mjs
import assert from "node:assert/strict";
import { test } from "node:test";
import { App, text } from "./harness/app.mjs";
import { change, contoso, diff } from "./harness/review.mjs";

test("a mark made in one tab outlasts a mark made in the other", async () => {
  const app = new App();
  app.spaces = [contoso];
  const round = diff([change("src/a.rs"), change("src/b.rs"), change("src/c.rs")]);
  app.answer = () => ({ stdout: JSON.stringify(round) });
  const show = async (tab, other) => { tab.onScreen = true; if (other) other.onScreen = false; tab.dirty = true; await app.settle(); };

  // The palette's "Heelr: review this space's worktree", twice: mod.json runs `tab.new`,
  // which opens a tab each time.
  const first = await app.open("heelr-review", {});
  await app.advance(200);
  const second = await app.open("heelr-review", {}, false);
  await app.advance(200);

  await app.click(first, "push-☐ Viewed-"); // src/a.rs, and the pane shows src/b.rs
  await app.advance(200);
  console.log("tab 1 after its mark:", text(first.tree).match(/\d\/\d VIEWED/i)?.[0]);
  await show(second, first);
  await app.advance(6000); // Its refresh runs too.
  console.log("tab 2 shows:", text(second.tree).match(/\d\/\d VIEWED/i)?.[0]);
  await app.key(second, "heelr-review", "j"); // src/b.rs
  await app.click(second, "push-☐ Viewed-");
  await app.advance(200);
  await app.close(first);
  await app.close(second);

  const later = await app.open("heelr-review", {});
  await app.advance(200);
  const marks = Object.keys(JSON.parse([...app.disk.storage.get("heelr-review")].find(([key]) => key.startsWith("viewed|"))[1]));
  console.log("a tab opened later shows:", text(later.tree).match(/\d\/\d VIEWED/i)?.[0], marks);
  assert.deepEqual(marks.sort(), ["src/a.rs", "src/b.rs"], "docs/review-surface.md:35: the marks outlast the tab and a reload of the mod");
});
