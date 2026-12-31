// A command the Heelr menu's dialogs run is started a second time when it runs out of time.
// Run: node --test mods-1.test.mjs
import assert from "node:assert/strict";
import { test } from "node:test";
import { App, text } from "./harness/app.mjs";

const spaces = [
  { id: "sp1", name: "contoso", machine: null, folder: "/work/contoso", active: true },
];
const signal = { colour: "muted", label: "Heelr", rows: [], errors: [], answered: [null] };

test("Heelr Down: a `heelr down` that outlasts 60 s is run once", async () => {
  const app = new App();
  app.spaces = spaces;
  // `heelr down` waits for the lock that `heelr up` holds, or for a slow machine.
  app.answer = ({ args }) => (args[0] === "down" ? { after: 90_000 } : {});
  const dialog = await app.open("heelr-menu", {
    view: "down", space: "sp1", name: "contoso", state: "up", reflect: null,
  });
  await app.click(dialog, "down-down");
  await app.advance(150_000);
  const downs = app.execs.filter(({ args }) => args[0] === "down");
  console.log(downs.map(({ command, args, at }) => `${(at - downs[0].at) / 1000} s: ${command} ${args.join(" ")}`).join("\n"));
  console.log("the dialog says:", text(dialog.tree).slice(0, 160));
  assert.equal(downs.length, 1, "`heelr down` might have done its work, so it isn't run again");
});

test("Demo: a `heelr demo end` that outlasts 60 s is run once", async () => {
  const app = new App();
  app.spaces = spaces;
  let ends = 0;
  app.answer = ({ args }) => {
    if (args.join(" ") === "demo status --json")
      return { stdout: JSON.stringify({ schema: 1, demo: ends > 0 ? null : { line: "this space runs a Heelr demo" } }) };
    // The first has removed the demo, and is stopped as it starts the reflector, which
    // docs/demo.md:31 says comes last. The second finds no demo, and says so as `Error::NoDemo` does (error.rs:875).
    if (args[1] === "end") return ++ends === 1 ? { after: 70_000 } : { code: 1, stderr: "Error: no demo runs on this machine" };
    if (args[0] === "playbook") return { stdout: JSON.stringify({ schema: 1, playbooks: [] }) };
    return { stdout: JSON.stringify({ schema: 1, settings: [] }) };
  };
  const dialog = await app.open("heelr-menu", { view: "demo" });
  await app.advance(100);
  await app.click(dialog, "demo-end");
  await app.advance(62_000);
  const runs = app.execs.filter(({ args }) => args[1] === "end");
  console.log(runs.map(({ command, args, at }) => `${(at - runs[0].at) / 1000} s: ${command} ${args.join(" ")}`).join("\n"));
  console.log("the dialog says:", dialog.it.error);
  assert.equal(runs.length, 1, "`heelr demo end` might have done its work, so it isn't run again");
});

test("the review pane and the panel run such a command once, so this is what's expected", async () => {
  const app = new App();
  app.spaces = spaces;
  const report = { schema: 1, space: "sp1", state: "down", terminals: [], inbox: [], news: [], leftovers: 0 };
  app.answer = ({ args }) => (args[0] === "up" ? { after: 300_000 } : { stdout: JSON.stringify(report) });
  const panel = await app.open("heelr", {});
  await app.advance(100);
  panel.it.labelOpen = true; // The app opens the popover through on_open_change.
  app.changed();
  await app.settle();
  await app.click(panel, "heelr-label-up");
  await app.advance(260_000);
  assert.equal(app.execs.filter(({ args }) => args[0] === "up").length, 1);
});
