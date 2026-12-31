// What the panel's label says of a command belongs to the space it ran in, and the panel keeps
// one `busy` and one `said` for every space.
// Run: node --test mods-3.test.mjs
import assert from "node:assert/strict";
import { test } from "node:test";
import { App, ids, text } from "./harness/app.mjs";

const FAILED = "Error: couldn't start the drover: no template `heelr-drover`";
const status = (space) => ({ schema: 1, space, state: "down", terminals: [], inbox: [], news: [], leftovers: 0 });

const start = async () => {
  const app = new App();
  app.spaces = [
    { id: "sp1", name: "contoso", machine: null, folder: "/work/contoso", active: true },
    { id: "sp2", name: "fabrikam", machine: null, folder: "/work/fabrikam", active: false },
  ];
  app.answer = ({ args }) =>
    args[0] === "up" ? { after: 30_000, code: 1, stderr: FAILED } : { stdout: JSON.stringify(status(args.at(-1))) };
  const panel = await app.open("heelr", {});
  await app.advance(100);
  // The app opens the label's popover, and a click on its item runs `heelr up` in contoso.
  panel.it.labelOpen = true;
  app.changed();
  await app.settle();
  await app.click(panel, "heelr-label-up");
  return { app, panel };
};

test("why `heelr up` failed shows once you're back in its space", async () => {
  const { app, panel } = await start();
  app.show("sp2");
  await app.advance(10_000);
  await app.advance(30_000); // `heelr up` fails in contoso meanwhile.
  app.show("sp1");
  await app.advance(10_000);
  console.log("back in contoso, the panel says:", text(panel.tree));
  assert.match(text(panel.tree), /couldn't start the drover/, "docs/dock.md:168: a command that failed shows why");
});

test("another space's label isn't busy, and keeps its menu", async () => {
  const { app, panel } = await start();
  app.show("sp2");
  await app.advance(10_000);
  console.log("in fabrikam, the label says:", text(panel.tree).split(" | ").slice(0, 2).join(" "));
  assert.doesNotMatch(text(panel.tree), /heelr up…/, "DESIGN.md:16: a busy view says so where the action was taken");
  assert.ok([...ids(panel.tree)].includes("heelr-label"));
});

test("another space never shows contoso's failure as its own", async () => {
  const { app, panel } = await start();
  app.show("sp2");
  await app.advance(29_000);
  let seen = false;
  // Fabrikam's own status takes a moment, as any does.
  for (let step = 0; step < 200; step++) {
    await app.advance(10);
    if (panel.tree && /couldn't start the drover/.test(text(panel.tree))) seen = true;
  }
  assert.equal(seen, false, "docs/dock.md:169: it says nothing of that one");
});

test("with the same space shown throughout, the failure shows", async () => {
  const { app, panel } = await start();
  await app.advance(40_000);
  assert.match(text(panel.tree), /couldn't start the drover/);
});
