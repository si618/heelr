// Heelr Settings: a second click wipes why the first change wasn't made, and a change that
// wasn't made can stay on screen as made.
// Run: node --test mods-6.test.mjs
import assert from "node:assert/strict";
import { test } from "node:test";
import { App, find, text } from "./harness/app.mjs";

const start = async () => {
  const app = new App();
  app.spaces = [{ id: "wsl/sp1", name: "contoso", machine: "wsl", folder: "/work/contoso", active: true }];
  // The settings file on the machine `wsl`, and whether the machine answers.
  const kept = { "reflect.on_down": false, "clean.auto": false };
  const world = { reachable: true, kept };
  app.answer = ({ args }) => {
    if (!world.reachable) return { missing: true }; // `exec` "rejects when ... the machine is unreachable"
    const [, verb, key, value] = args;
    if (verb === "set") kept[key] = JSON.parse(value);
    if (verb === "unset") kept[key] = false;
    const settings = Object.entries(kept).map(([key, value]) => ({ key, label: key, about: key, value, default: false, choices: [], set: value }));
    return { stdout: JSON.stringify({ schema: 1, file: "/home/ada/.config/heelr/settings.json", settings }) };
  };
  const dialog = await app.open("heelr-settings", {});
  await app.advance(100);
  // The switch's tooltip is its value, `on` or `off`.
  const says = (key) => find(dialog.tree, (el) => el.calls.id?.[0] === `setting-turn-${key}`).calls.tooltip[0];
  return { app, dialog, world, says };
};

test("why a change wasn't made still shows after the next change", async () => {
  const { app, dialog, world, says } = await start();
  world.reachable = false;
  await app.click(dialog, "setting-turn-reflect.on_down");
  await app.click(dialog, "setting-turn-clean.auto"); // Waits for the first call.
  await app.advance(8); // Each of the two names of the CLI fails in turn.
  world.reachable = true; // The connection is back.
  await app.advance(3000);
  console.log("in the file:", JSON.stringify(world.kept), "· on screen: reflect", says("reflect.on_down"), "· clean", says("clean.auto"), "· error:", dialog.it.error);
  assert.equal(world.kept["reflect.on_down"], false, "the first change wasn't made");
  assert.ok(dialog.it.error, "docs/settings.md:49: when a change is refused, the mod shows why");
});

test("a switch doesn't stay on when nothing turned it on", async () => {
  const { app, dialog, world, says } = await start();
  world.reachable = false;
  await app.click(dialog, "setting-turn-reflect.on_down");
  await app.advance(3000);
  console.log("in the file:", JSON.stringify(world.kept), "· on screen: reflect", says("reflect.on_down"), "· error:", dialog.it.error);
  assert.equal(says("reflect.on_down"), "off", "the file never held `true`");
});
