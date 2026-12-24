import assert from "node:assert/strict";
import { test } from "node:test";

import {
  AGENTS,
  BOX_GAP,
  COLUMNS,
  listKey,
  CONTROLS,
  COUNT,
  MODEL_MIN,
  MODEL_NAMES,
  SCHEMA,
  SECTIONS,
  applied,
  candidates,
  current,
  dialogSize,
  formLayout,
  kept,
  keptCopy,
  modelName,
  modelBoxes,
  parseSettings,
  roomBelow,
  sections,
  settingsArgs,
  unsetNote,
} from "./logic.js";
import * as menu from "../heelr-menu/logic.js";
import { readdirSync, readFileSync as readSource } from "node:fs";
import { KEYS as declaredKeys } from "./logic.js";
import { undeclared } from "../handled-keys.mjs";

const setting = (extra = {}) => ({
  key: "news.days",
  label: "Days of news",
  about: "How many days of news the panel shows",
  value: 7,
  default: 7,
  set: false,
  ...extra,
});

const auto = (extra = {}) =>
  setting({
    key: "clean.auto",
    label: "Clean up automatically",
    about: "Whether the watcher cleans up",
    value: false,
    default: false,
    ...extra,
  });

const settings = (...all) => ({
  schema: SCHEMA,
  file: "/home/me/.config/heelr/settings.json",
  settings: all,
});

const rowsOf = (...all) =>
  sections(settings(...all)).flatMap((section) => section.rows);

test("candidates tries PATH first, then the install path under the home folder", () => {
  assert.deepEqual(candidates(undefined), ["heelr", ".local/bin/heelr"]);
});

test("candidates tries the one that last started first", () => {
  assert.deepEqual(candidates(".local/bin/heelr"), [
    ".local/bin/heelr",
    "heelr",
  ]);
});

test("candidates ignores a name it doesn't know", () => {
  assert.deepEqual(candidates("rm"), ["heelr", ".local/bin/heelr"]);
});

test("settingsArgs show the settings, set one, or remove one", () => {
  const show = settingsArgs(null);
  const set = settingsArgs({ key: "news.days", value: 8 });
  const unset = settingsArgs({ key: "news.days", value: null });
  const on = settingsArgs({ key: "clean.auto", value: true });
  const off = settingsArgs({ key: "clean.auto", value: false });

  assert.deepEqual(show, ["settings", "show", "--json"]);
  assert.deepEqual(set, ["settings", "set", "news.days", "8", "--json"]);
  assert.deepEqual(unset, ["settings", "unset", "news.days", "--json"]);
  assert.deepEqual(on, ["settings", "set", "clean.auto", "true", "--json"]);
  assert.deepEqual(off, ["settings", "set", "clean.auto", "false", "--json"]);
});

test("parseSettings reads what heelr settings prints", () => {
  const result = parseSettings(JSON.stringify(settings(setting())));

  assert.equal(result.ok, true);
  assert.equal(result.shown.settings[0].key, "news.days");
});

test("parseSettings refuses another schema, and what isn't JSON", () => {
  const newer = parseSettings(
    JSON.stringify({ ...settings(), schema: SCHEMA + 1 }),
  );
  const broken = parseSettings("heelr: no such command");
  const empty = parseSettings("null");

  assert.deepEqual(newer, {
    ok: false,
    error: "this mod reads settings schema 1, and heelr printed schema 2",
  });
  assert.deepEqual(broken, {
    ok: false,
    error: "heelr printed something that isn't JSON",
  });
  assert.equal(empty.ok, false);
});

const model = (key, value = "") =>
  setting({
    key: `models.${key}`,
    label: `Label of ${key}`,
    about: `The model of ${key}`,
    value,
    default: "",
    set: value !== "",
  });

test("a model's row is named for its role, and says what an unset one takes", () => {
  const rows = rowsOf(
    model("drover"),
    model("worker", "opus"),
    model("reviewer"),
    model("verifier"),
    model("reviewers.sceptic", "haiku"),
  );

  assert.deepEqual(
    rows.map((row) => [row.key, row.label, row.about]),
    [
      ["models.drover", "Drover", "Claude Code's default. New agents only."],
      ["models.worker", "Worker", "New agents only."],
      ["models.reviewer", "Reviewer", "Same as Worker: Opus. New agents only."],
      [
        "models.verifier",
        "Verifier",
        "Same as Reviewer: Opus. New agents only.",
      ],
      ["models.reviewers.sceptic", "Sceptic", "New agents only."],
    ],
  );
  assert.equal(rows[0].tip, "The model of drover.");
});

test("a model's list has Default to unset it, then each alias, with the set one on", () => {
  const [row] = rowsOf(model("worker", "sonnet"));

  assert.deepEqual(row.models.slice(0, 4), [
    {
      label: "Default",
      on: false,
      off: false,
      change: { key: "models.worker", value: null },
    },
    {
      label: "Best",
      on: false,
      off: false,
      change: { key: "models.worker", value: "best" },
    },
    {
      label: "Fable",
      on: false,
      off: false,
      change: { key: "models.worker", value: "fable" },
    },
    { label: "Sonnet", on: true, off: false, change: null },
  ]);
  assert.equal(row.models.length, 1 + Object.keys(MODEL_NAMES).length);
  assert.deepEqual(row.reset, { key: "models.worker", value: null });
});

test("a model nothing sets shows Default, and picking that changes nothing", () => {
  const [row] = rowsOf(model("worker"));

  assert.deepEqual(
    row.models.filter((one) => one.on),
    [{ label: "Default", on: true, off: false, change: null }],
  );
  assert.equal(row.reset, null);
});

test("a model written in the file that the list lacks shows under Default", () => {
  const [row] = rowsOf(model("worker", "claude-code/contoso-large"));

  assert.deepEqual(row.models[1], {
    label: "claude-code/contoso-large",
    on: true,
    off: false,
    change: null,
  });
  assert.equal(row.models.filter((one) => one.on).length, 1);
});

test("only the reviewers' row has Alternate reviews under it", () => {
  const rows = rowsOf(
    model("worker"),
    model("reviewer"),
    model("reviewers.sceptic"),
    setting(),
  );

  assert.deepEqual(
    rows.filter((row) => row.alternates).map((row) => row.key),
    ["models.reviewer"],
  );
});

test("the models and the agents are the ones New Space offers", () => {
  const theirs = menu.AGENTS.map(({ label, on, off }) => [label, on, off]);

  assert.deepEqual(
    Object.entries(MODEL_NAMES),
    Object.entries(menu.MODEL_NAMES),
  );
  assert.deepEqual(
    AGENTS.map(({ label, on, off }) => [label, on, off]),
    theirs,
  );
  assert.deepEqual(
    AGENTS.map((one) => one.change),
    [null, null, null, null],
  );
  assert.equal(modelName("constructor"), "constructor");
});

test("an unset model is worded as New Space words it", () => {
  const keys = [
    "drover",
    "worker",
    "reviewer",
    "verifier",
    "reviewers.sceptic",
  ];
  const files = [
    [],
    [model("worker", "opus")],
    [model("worker", "opus"), model("reviewer", "contoso")],
  ];

  for (const file of files)
    for (const key of keys.map((name) => `models.${name}`)) {
      const all = file.filter((one) => one.key !== key);
      const theirs = menu.modelNote(menu.effective(all, {}, key));
      assert.equal(unsetNote(all, key), theirs);
    }
});

test("a model's row lays out as New Space's does", () => {
  assert.equal(CONTROLS, menu.CONTROLS);
  assert.equal(BOX_GAP, menu.BOX_GAP);
  for (let width = 380; width < 1600; width += 20)
    for (const compact of [true, false]) {
      const layout = formLayout({ width, compact });
      assert.deepEqual(layout, menu.formLayout({ width, compact }));
      assert.deepEqual(modelBoxes(layout), menu.modelBoxes(layout));
      assert.equal(roomBelow(layout), menu.roomBelow(layout));
    }
});

test("a role's boxes have the names New Space gives them", () => {
  assert.deepEqual(COLUMNS, ["Agent", "Model", "Effort"]);
  assert.deepEqual(menu.COLUMNS, COLUMNS);
});

test("roomBelow is at least the sides' room, in each layout", () => {
  const layouts = [
    { width: 968, compact: false },
    { width: 560, compact: true },
  ].map(formLayout);

  const rooms = layouts.map((layout) => roomBelow(layout));

  assert.deepEqual(rooms, [28, 16]);
});

test("a count's number is as wide in both mods, and holds three digits", () => {
  assert.equal(COUNT, 34);
  assert.equal(COUNT, menu.COUNT);
});

test("listKey moves past what can't be picked, and wraps", () => {
  const choices = [{}, { off: true }, {}];

  assert.deepEqual(listKey("down", choices, 0), { at: 2 });
  assert.deepEqual(listKey("down", choices, 2), { at: 0 });
  assert.deepEqual(listKey("up", choices, -1), { at: 2 });
  assert.deepEqual(listKey("down", AGENTS, 0), { at: 0 });
});

test("listKey picks with Enter, closes with Esc, and leaves other keys", () => {
  const choices = [{}, { off: true }];

  assert.deepEqual(listKey("enter", choices, 0), { pick: 0 });
  assert.equal(listKey("enter", choices, 1), null);
  assert.deepEqual(listKey("escape", choices, 0), { close: true });
  assert.equal(listKey("a", choices, 0), null);
});

test("listKey does what New Space's does, in every list of up to four lines", () => {
  const keys = ["up", "down", "enter", "escape", "tab", "a"];

  for (let length = 0; length <= 4; length += 1)
    for (let greyed = 0; greyed < 2 ** length; greyed += 1) {
      const choices = Array.from({ length }, (_, index) => ({
        off: Boolean(greyed & (1 << index)),
      }));
      for (let at = -1; at < length; at += 1)
        for (const key of keys)
          assert.deepEqual(
            listKey(key, choices, at),
            menu.listKey(key, choices, at),
            `${key} at ${at} of ${JSON.stringify(choices)}`,
          );
    }
});

test("modelBoxes fill the column, and the model's gives way beside its label", () => {
  const boxes = modelBoxes({ stacked: false, controls: CONTROLS });

  assert.deepEqual(boxes, [
    { width: 130, gives: false },
    { width: 198, gives: true },
    { width: 96, gives: false },
  ]);
  const widths = boxes.reduce((sum, one) => sum + one.width, 0);
  assert.equal(widths + 2 * BOX_GAP, CONTROLS);
});

test("modelBoxes under a label keep their widths, with a floor for the model's", () => {
  const boxes = modelBoxes({ stacked: true, controls: 300 });

  assert.deepEqual(boxes, [
    { width: 130, gives: false },
    { width: MODEL_MIN, gives: false },
    { width: 96, gives: false },
  ]);
});

test("applied sets the changed setting alone, and marks it as set", () => {
  const before = settings(setting(), auto());

  const after = applied(before, { key: "news.days", value: 8 });

  assert.deepEqual(after, {
    ...before,
    settings: [setting({ value: 8, set: true }), auto()],
  });
});

test("applied gives a setting that was reset its default again", () => {
  const before = settings(
    setting({ value: 14, set: true }),
    auto({ value: true, set: true }),
  );

  const after = applied(before, { key: "clean.auto", value: null });

  assert.deepEqual(after.settings, [
    setting({ value: 14, set: true }),
    auto({ value: false, set: false }),
  ]);
});

test("applied leaves what it was given as it was", () => {
  const before = settings(setting());

  applied(before, { key: "news.days", value: 8 });

  assert.deepEqual(before, settings(setting()));
});

test("applied changes nothing when heelr lists no settings", () => {
  const after = applied({ schema: 1, file: "f" }, { key: "a.b", value: 1 });

  assert.deepEqual(after, { schema: 1, file: "f", settings: [] });
});

test("sections are General, Review, and Models, whatever order heelr lists settings in", () => {
  const all = sections(
    settings(
      setting({ key: "models.drover", value: "", default: "" }),
      setting({ key: "review.rounds", label: "Review rounds" }),
      setting(),
      auto(),
      setting({ key: "review.clean_rounds", label: "Clean review rounds" }),
      setting({ key: "reflect.on_down", value: true, default: true }),
    ),
  );

  assert.deepEqual(
    all.map((section) => [
      section.id,
      section.title,
      section.icon,
      section.rows.map((row) => row.key),
    ]),
    [
      [
        "general",
        "General",
        "mods/workspace-chrome/settings.svg",
        ["news.days", "clean.auto", "reflect.on_down"],
      ],
      [
        "review",
        "Review",
        "mods/heelr-settings/review.svg",
        ["review.rounds", "review.clean_rounds"],
      ],
      ["models", "Models", "mods/heelr-settings/bot.svg", ["models.drover"]],
    ],
  );
  assert.equal(current(all, null)?.id, "general");
});

test("sections put a setting this mod doesn't know in General", () => {
  const keys = ["route.steps", "constructor.x", "reviewers.x", "plain"];

  const all = sections(settings(...keys.map((key) => setting({ key }))));

  assert.deepEqual(
    all.map((section) => [section.id, section.rows.map((row) => row.key)]),
    [["general", keys]],
  );
});

test("each section's icon that the mod holds is there, with no other left in its folder", () => {
  const folder = new URL("./", import.meta.url);
  const held = SECTIONS.map(({ icon }) => icon)
    .filter((icon) => icon.startsWith("mods/heelr-settings/"))
    .map((icon) => icon.split("/").at(-1));

  const files = readdirSync(folder).filter((name) => name.endsWith(".svg"));

  assert.deepEqual(files.sort(), held.sort());
});

test("sections are none when heelr lists no settings", () => {
  assert.deepEqual(sections({ schema: 1, file: "f" }), []);
});

test("a count's row offers one less and one more, and no reset for a default", () => {
  const rows = rowsOf(setting());

  assert.deepEqual(rows, [
    {
      key: "news.days",
      label: "Days of news",
      about: "How many days of news the panel shows. Default: 7.",
      value: "7",
      on: false,
      less: { key: "news.days", value: 6 },
      more: { key: "news.days", value: 8 },
      turn: null,
      picks: [],
      tip: null,
      models: [],
      alternates: false,
      reset: null,
    },
  ]);
});

test("a row offers a reset for a setting the engineer set, and still names its default", () => {
  const [row] = rowsOf(setting({ value: 14, set: true }));

  assert.equal(row.value, "14");
  assert.equal(row.about, "How many days of news the panel shows. Default: 7.");
  assert.deepEqual(row.reset, { key: "news.days", value: null });
});

test("a count's row offers nothing less than 1", () => {
  const [row] = rowsOf(setting({ value: 1, set: true }));

  assert.equal(row.less, null);
  assert.deepEqual(row.more, { key: "news.days", value: 2 });
});

test("a switch's row that is off offers to turn it on, and no less or more", () => {
  const [row] = rowsOf(auto());

  assert.equal(row.value, "off");
  assert.equal(row.on, false);
  assert.equal(row.about, "Whether the watcher cleans up. Default: off.");
  assert.deepEqual([row.less, row.more, row.reset], [null, null, null]);
  assert.deepEqual(row.turn, { key: "clean.auto", value: true });
});

test("a switch's row that is on offers to turn it off, and its reset", () => {
  const [row] = rowsOf(auto({ value: true, set: true }));

  assert.equal(row.value, "on");
  assert.equal(row.on, true);
  assert.deepEqual(row.turn, { key: "clean.auto", value: null });
  assert.deepEqual(row.reset, { key: "clean.auto", value: null });
});

test("a count stepped back to its default is removed from the file", () => {
  const [above] = rowsOf(setting({ value: 8, set: true }));
  const [below] = rowsOf(setting({ value: 6, set: true }));

  assert.deepEqual(above.less, { key: "news.days", value: null });
  assert.deepEqual(above.more, { key: "news.days", value: 9 });
  assert.deepEqual(below.more, { key: "news.days", value: null });
  assert.deepEqual(below.less, { key: "news.days", value: 5 });
});

test("a choice picked back to its default is removed from the file", () => {
  const [row] = rowsOf(
    setting({
      key: "review.layout",
      value: "split",
      default: "unified",
      choices: ["unified", "split"],
      set: true,
    }),
  );

  assert.deepEqual(
    row.picks.map((pick) => pick.change),
    [
      { key: "review.layout", value: null },
      { key: "review.layout", value: "split" },
    ],
  );
  assert.deepEqual(row.reset, { key: "review.layout", value: null });
});

test("a row has no reset when the file sets the default itself", () => {
  const rows = rowsOf(
    setting({ set: true }),
    auto({ set: true }),
    setting({
      key: "review.layout",
      value: "unified",
      default: "unified",
      choices: ["unified", "split"],
      set: true,
    }),
    { ...model("worker"), set: true },
  );

  assert.deepEqual(
    rows.map((row) => row.reset),
    [null, null, null, null],
  );
});

test("current is the section the engineer picked", () => {
  const all = sections(settings(setting(), setting({ key: "review.rounds" })));

  const section = current(all, "review");

  assert.equal(section.id, "review");
});

test("current is the first section while none is picked, or the picked one is gone", () => {
  const all = sections(settings(setting(), auto()));

  const first = current(all, null);
  const gone = current(all, "review");

  assert.equal(first.id, "general");
  assert.equal(gone.id, "general");
});

test("current is null when there are no sections", () => {
  assert.equal(current([], "news"), null);
});

test("keptCopy copies the file's path alone, and ticks once it's copied", () => {
  assert.deepEqual(keptCopy(settings(), false), {
    text: "/home/me/.config/heelr/settings.json",
    says: "Copy the settings file's path",
    icon: "mods/heelr-debug/copy.svg",
  });
  assert.deepEqual(keptCopy(settings(), true), {
    text: "/home/me/.config/heelr/settings.json",
    says: "Copied",
    icon: "mods/heelr-debug/check.svg",
  });
});

test("kept names the file, and the machine when the space is on another", () => {
  const here = kept(settings(), null);
  const there = kept(settings(), "wsl");

  assert.equal(here, "Kept in /home/me/.config/heelr/settings.json.");
  assert.equal(there, "Kept in /home/me/.config/heelr/settings.json on wsl.");
});

test("dialogSize is 80% of the window up to 968 wide, no taller than 4:3, with a floor of 480", () => {
  const sizes = [
    [{ width: 1920, height: 1080 }, 1],
    [{ width: 1476, height: 2100 }, 1],
    [{ width: 600, height: 1200 }, 1],
    [{ width: 600, height: 400 }, 1],
    [{ width: 1920, height: 1080 }, 2],
  ].map(([window, zoom]) => {
    const { width, height, compact } = dialogSize(window, zoom);
    return [Math.round(width), Math.round(height), compact];
  });

  assert.deepEqual(sizes, [
    [968, 726, false],
    [968, 726, false],
    [480, 480, true],
    [480, 320, true],
    [768, 432, false],
  ]);
});

test("the mod handles no key its KEYS leaves out", () => {
  const sources = ["main.js", "logic.js"].map((file) =>
    readSource(new URL(`./${file}`, import.meta.url), "utf8"),
  );

  // These are settings' names, which `key` also holds.
  const left = undeclared(sources, declaredKeys, [
    "models.reviewer",
    "models.verifier",
  ]);

  assert.deepEqual(left, []);
});

const layout = (extra = {}) =>
  setting({
    key: "review.layout",
    label: "Diff layout",
    about: "How a diff is laid out",
    value: "split",
    default: "unified",
    choices: ["unified", "split", "auto"],
    ...extra,
  });

test("sections offer each value of a setting that has choices, with the one in effect on", () => {
  const [row] = rowsOf(layout());

  assert.deepEqual(row.picks, [
    {
      label: "Unified",
      on: false,
      change: { key: "review.layout", value: null },
    },
    {
      label: "Split",
      on: true,
      change: { key: "review.layout", value: "split" },
    },
    {
      label: "Auto",
      on: false,
      change: { key: "review.layout", value: "auto" },
    },
  ]);
});

test("a setting that has choices names its default", () => {
  const [row] = rowsOf(layout());

  assert.equal(row.about, "How a diff is laid out. Default: Unified.");
});

test("sections offer nothing to pick for a setting with no choices", () => {
  const [row] = rowsOf(setting({ choices: [] }));

  assert.deepEqual(row.picks, []);
});

test("sections name each pair of colours in words, and the default", () => {
  const [row] = rowsOf(
    setting({
      key: "review.colours",
      about: "The colours of a diff",
      value: "blue-orange",
      default: "green-red",
      choices: ["green-red", "blue-orange"],
    }),
  );

  assert.deepEqual(row.picks, [
    {
      label: "Green and red",
      on: false,
      change: { key: "review.colours", value: null },
    },
    {
      label: "Blue and orange",
      on: true,
      change: { key: "review.colours", value: "blue-orange" },
    },
  ]);
  assert.equal(row.about, "The colours of a diff. Default: Green and red.");
});
