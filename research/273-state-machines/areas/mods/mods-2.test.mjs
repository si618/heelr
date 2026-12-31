// The popup under the tab bar's Heelr button never opens again once the app went down with it open.
// Run: node --test mods-2.test.mjs
import assert from "node:assert/strict";
import { test } from "node:test";
import { App, text } from "./harness/app.mjs";
import { setShared, als, shared } from "./harness/herdr-for-tests.mjs";

const inbox = { schema: 1, spaces: [] };
const answer = ({ args }) => ({ stdout: JSON.stringify(args[0] === "status" ? { schema: 1, spaces: [] } : inbox) });
const spaces = [{ id: "sp1", name: "contoso", machine: null, folder: "/work/contoso", active: true }];

// What the tab bar's button does as the pointer comes onto it (docs/dock.md, the button's code).
const pointer = async (app, over) => {
  if (over) setShared("heelr-anchor", { x: 900, y: 0, width: 80, height: 26 });
  setShared("heelr-hover", over);
  await app.settle();
};
const start = async (app) => {
  app.spaces = spaces;
  app.answer = answer;
  const signal = await app.open("heelr", { signal: true });
  await app.advance(100);
  return signal;
};

test("resting the pointer on the button opens the popup after the app went down with it open", async () => {
  let app = new App();
  await start(app);
  await pointer(app, true);
  await app.advance(500);
  assert.ok(await app.overlayOf("menu"), "the popup opens the first time");

  // The app or the machine goes down while the pointer rests on the popup.
  app = app.kill();
  await start(app);
  await pointer(app, false);
  await app.advance(2000);
  for (let tries = 0; tries < 3; tries++) {
    await pointer(app, true);
    await app.advance(3000);
    console.log(`try ${tries + 1}: popup open: ${(await app.overlayOf("menu")) !== null}, heelr-menu-open: ${JSON.stringify(shared("heelr-menu-open"))}`);
    if (await app.overlayOf("menu")) break;
    await pointer(app, false);
    await app.advance(3000);
  }
  assert.ok(await app.overlayOf("menu"), "docs/dock.md: resting the pointer on it opens a popup under it, after a quarter of a second");
});

test("a normal close leaves nothing behind, so the popup opens again", async () => {
  const app = new App();
  await start(app);
  await pointer(app, true);
  await app.advance(500);
  await pointer(app, false);
  await app.advance(1000);
  assert.equal(await app.overlayOf("menu"), null);
  await pointer(app, true);
  await app.advance(500);
  assert.ok(await app.overlayOf("menu"));
});

test("Space Station isn't asked about while it's closed, after the app went down with it open", async () => {
  let app = new App();
  await start(app);
  setShared("heelr-open", { view: "station", props: { machine: null }, at: 1 });
  await app.advance(6000);
  assert.ok(await app.overlayOf("station"));
  app = app.kill();
  await start(app);
  app.execs.length = 0;
  await app.advance(60_000);
  const asked = app.execs.filter(({ args }) => args.join(" ") === "status --all --json").length;
  console.log(`Space Station open: ${(await app.overlayOf("station")) !== null}, \`heelr status --all --json\` ran ${asked} times in a minute`);
  assert.equal(asked, 0, "docs/dock.md: while it's open, the signal runs `heelr status --all --json`");
});
