import assert from "node:assert/strict";
import { mkdirSync, mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";

import { install, withButton, withPanel } from "./install.mjs";

// The parts of the app's `main` layout that the panel's place depends on.
const main = () => ({
  id: "root",
  type: "row",
  children: [
    {
      id: "sidebar",
      type: "column",
      children: [
        { id: "spaces", type: "block", content: { mod: "spaces" } },
        { id: "agents", type: "block", content: { mod: "agents" } },
      ],
    },
    {
      id: "work",
      type: "column",
      children: [
        { id: "tabs", type: "block", content: { mod: "tabs" } },
        {
          id: "work-body",
          type: "row",
          children: [
            { id: "main", type: "block", content: { tab: "active" } },
            { id: "panel", type: "column", hidden: true, children: [] },
          ],
        },
      ],
    },
  ],
});

// The lines of the app's tab bar that the button reads and sits before.
const TAB_BAR = `function find(node, id) {}
    const stop = (_e, cx) => cx.stop_propagation();
    const root = layout(), sidebar = find(root, "sidebar"), w = window();
        }).child(svg(icon).size(14)).child(label);
      .when(enabled.includes("changes"), el => el.child(panelButton("changes")))
      .when(w?.buttons, el => el.child(button("minimize")));
`;

test("withPanel docks the panel last in the row that holds the shown tab", () => {
  const layout = withPanel(main());

  const body = layout.children[1].children[1];
  assert.deepEqual(
    body.children.map((/** @type {any} */ node) => node.id),
    ["main", "panel", "heelr"],
  );
  assert.deepEqual(body.children[2], {
    id: "heelr",
    type: "block",
    size: { px: 400 },
    min: 300,
    max: 900,
    content: { mod: "heelr" },
  });
});

test("withPanel puts one line of the panel between the spaces and the agents", () => {
  const layout = withPanel(main());

  assert.deepEqual(layout.children[0].children, [
    { id: "spaces", type: "block", content: { mod: "spaces" } },
    {
      id: "heelr-line",
      type: "block",
      size: { px: 30 },
      content: { mod: "heelr", props: { line: true } },
    },
    { id: "agents", type: "block", content: { mod: "agents" } },
  ]);
});

test("withPanel gives the layout Heelr's copy of the tab bar, and leaves the app's layout as it was", () => {
  const given = main();

  const layout = withPanel(given);

  assert.equal(layout.children[1].children[0].content.mod, "heelr-tabs");
  assert.deepEqual(given, main());
});

test("withPanel refuses a layout with no row for the shown tab, no tab bar, or no spaces", () => {
  const column = main();
  column.children[1].children[1].type = "column";
  const bare = main();
  bare.children[1].children[0].content.mod = "other";

  assert.throws(() => withPanel(column), /no row with the shown tab/);
  const listless = main();
  listless.children[0].children.shift();

  assert.throws(() => withPanel(bare), /no tab bar/);
  assert.throws(() => withPanel(listless), /no list of spaces/);
});

test("withButton puts the Heelr button between Changes and the window's buttons", () => {
  const bar = withButton(TAB_BAR);

  const changes = bar.indexOf('panelButton("changes")');
  const button = bar.indexOf(
    '.child(svg("mods/heelr/heelr.svg").size(14)).child("Heelr")',
  );
  const hidden = bar.indexOf(
    'const panel = find(root, "heelr"), on = panel && !panel.hidden;',
  );
  const buttons = bar.indexOf(".when(w?.buttons,");
  const started = bar.indexOf(
    'if (!this.heelrLine) { this.heelrLine = true; run("layout.show", { id: "heelr-line" }); }',
  );
  assert.ok(changes !== -1 && changes < started, bar);
  assert.ok(started < hidden, bar);
  assert.ok(hidden < button, bar);
  assert.ok(button < buttons, bar);
  assert.equal(bar.split(".when(w?.buttons,").length, 2);
});

test("withButton refuses a tab bar that lacks what the button reads", () => {
  for (const gone of [
    ".when(w?.buttons,",
    "function find(",
    "const stop = ",
    "const root = layout()",
    "svg(",
  ]) {
    const changed = TAB_BAR.replace(gone, "something else");

    assert.throws(
      () => withButton(changed),
      (/** @type {Error} */ error) =>
        error.message.includes("the app's tab bar has changed") &&
        error.message.includes(gone),
      gone,
    );
  }
});

test("withButton refuses a tab bar that draws the window's buttons twice", () => {
  const twice = `${TAB_BAR}      .when(w?.buttons, el => el);\n`;

  assert.throws(() => withButton(twice), /the app's tab bar has changed/);
});

test("install writes the layout and the tab bar beside the app's own", () => {
  const home = mkdtempSync(join(tmpdir(), "heelr-layout-"));
  mkdirSync(join(home, "layouts"));
  mkdirSync(join(home, "mods", "tabs"), { recursive: true });
  writeFileSync(join(home, "layouts", "main.json"), JSON.stringify(main()));
  writeFileSync(join(home, "mods", "tabs", "main.js"), TAB_BAR);
  writeFileSync(join(home, "mods", "tabs", "mod.json"), '{ "place": "none" }');

  install(home);

  const read = (/** @type {string[]} */ ...path) =>
    readFileSync(join(home, ...path), "utf8");
  assert.deepEqual(
    JSON.parse(read("layouts", "heelr.json")),
    withPanel(main()),
  );
  assert.equal(read("mods", "heelr-tabs", "main.js"), withButton(TAB_BAR));
  assert.equal(read("mods", "heelr-tabs", "mod.json"), '{ "place": "none" }');
  assert.equal(read("mods", "tabs", "main.js"), TAB_BAR);
  assert.deepEqual(JSON.parse(read("layouts", "main.json")), main());
});
