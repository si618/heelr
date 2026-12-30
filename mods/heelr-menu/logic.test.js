import assert from "node:assert/strict";
import { existsSync, readdirSync, readFileSync } from "node:fs";
import { test } from "node:test";

import {
  PULLS_KEY,
  PULL_ASK_KEY,
  NO_LINK,
  pullAsk,
  pullSays,
  CHECKING_FLOOR_MS,
  COMMANDS_SCHEMA,
  DOCTOR_SCHEMA,
  HEIGHT_FLOOR,
  KEYS,
  MENU_HOVER_KEY,
  MENU_OPEN_KEY,
  MENU_ROW,
  MOD_KEYS,
  OPEN_KEY,
  SECTIONS,
  SETTINGS_SCHEMA,
  SIGNAL_KEY,
  SITE,
  LOOK,
  ROW_WIDTH,
  AGENTS,
  MODEL_NAMES,
  formLayout,
  listKey,
  modelName,
  modelNote,
  folderGone,
  openFolders,
  spaceName,
  shortPath,
  folderLines,
  folderNote,
  modelValue,
  NOT_BUILT,
  modelChoices,
  refusal,
  roomBelow,
  sentForm,
  spaceSections,
  startBlock,
  startProblems,
  titleOn,
  changedFrom,
  changedWith,
  demoAgents,
  demoArgs,
  demoPress,
  demoForm,
  demoKnown,
  demoUnread,
  demoProblems,
  demoSettings,
  demoOutcome,
  DEMO_SCHEMA,
  effective,
  folderProblem,
  formKey,
  HELD_MS,
  buttonSays,
  letterPress,
  lateSpace,
  madeSpace,
  newSpaceArgs,
  parseDemoStatus,
  parseNewSettings,
  parsePlaybooks,
  modelBoxes,
  playbookChoices,
  columnWidth,
  playbookWidth,
  aboutRoom,
  shortened,
  settingSections,
  spaceForm,
  upArgs,
  upOutcome,
  waitingNote,
  answerAtLeastAfter,
  answerOf,
  capitalised,
  clockTime,
  dialogMachine,
  dialogSize,
  doctorLine,
  doctorRows,
  downArgs,
  downLead,
  downOutcome,
  downStart,
  isModal,
  briefArgs,
  briefLine,
  opensLink,
  parseBrief,
  HELP_SECTIONS,
  helpSection,
  keySections,
  menuRows,
  parseCommands,
  parseDoctor,
  rowDetail,
  STATION_KEY,
  STATION_OPEN_KEY,
  stationShown,
} from "./logic.js";
import * as heelr from "../heelr/logic.js";
import { KEYS as cleanKeys } from "../heelr-clean/logic.js";
import {
  KEYS as debugKeys,
  dialogSize as debugSize,
} from "../heelr-debug/logic.js";
import { KEYS as reviewKeys, MOUSE } from "../heelr-review/logic.js";
import {
  KEYS as settingsKeys,
  LOOK as settingsLook,
  ROW_WIDTH as settingsRowWidth,
  dialogSize as settingsSize,
  SECTIONS as settingsOwnSections,
} from "../heelr-settings/logic.js";
import { undeclared } from "../handled-keys.mjs";

test("MOD_KEYS is a copy of the keys each of Heelr's mods declares", () => {
  const own = {
    heelr: heelr.KEYS,
    "heelr-review": [...MOUSE, ...reviewKeys],
    "heelr-debug": debugKeys,
    "heelr-settings": settingsKeys,
    "heelr-clean": cleanKeys,
    "heelr-menu": KEYS,
  };

  const copied = Object.fromEntries(
    MOD_KEYS.map(({ mod, keys }) => [mod, keys]),
  );

  assert.deepEqual(copied, own);
});

test("MOD_KEYS names every mod in the repository", () => {
  const folder = new URL("../", import.meta.url);
  const mods = readdirSync(folder).filter((name) =>
    existsSync(new URL(`${name}/mod.json`, folder)),
  );

  const named = MOD_KEYS.map(({ mod }) => mod);

  assert.deepEqual([...named].sort(), [...mods].sort());
});

test("the help dialog has Commands, then Keys, each with an icon", () => {
  assert.deepEqual(
    HELP_SECTIONS.map(({ id, title, icon }) => [id, title, icon]),
    [
      ["commands", "Commands", "mods/workspace-chrome/terminal.svg"],
      ["keys", "Keys", "mods/heelr-menu/keyboard.svg"],
    ],
  );
  assert.ok(existsSync(new URL("./keyboard.svg", import.meta.url)));
});

test("helpSection is the picked one, and Commands before any is picked", () => {
  assert.equal(helpSection("keys").title, "Keys");
  assert.equal(helpSection("commands").title, "Commands");
  assert.equal(helpSection("space").title, "Commands");
});

test("keySections lists only the mods that handle a key, each with a title", () => {
  const sections = keySections();

  assert.deepEqual(
    sections.map(({ mod }) => mod),
    [
      "heelr-review",
      "heelr-debug",
      "heelr-settings",
      "heelr-clean",
      "heelr-menu",
    ],
  );
  assert.ok(sections.every(({ title, keys }) => title && keys.length > 0));
});

test("the shared keys and the row's height are copies of the heelr mod's", () => {
  assert.equal(SIGNAL_KEY, heelr.SIGNAL_KEY);
  assert.equal(MENU_HOVER_KEY, heelr.MENU_HOVER_KEY);
  assert.equal(MENU_OPEN_KEY, heelr.MENU_OPEN_KEY);
  assert.equal(OPEN_KEY, heelr.OPEN_KEY);
  assert.equal(MENU_ROW, heelr.MENU_ROW);
  assert.equal(STATION_KEY, heelr.STATION_KEY);
  assert.equal(STATION_OPEN_KEY, heelr.STATION_OPEN_KEY);
});

test("dialogSize is 80% of the window's width, up to the list beside the widest card", () => {
  const widths = [
    [680, 1],
    [1200, 1],
    [1210, 1],
    [1211, 1],
    [1920, 1],
    [3840, 1],
    [1920, 1.25],
    [1920, 2],
  ].map(([width, zoom]) => dialogSize({ width, height: 1080 }, zoom).width);

  assert.deepEqual(widths, [544, 960, 968, 968, 968, 968, 968, 768]);
});

test("dialogSize works out the height from the capped width, with the panel's dialogs' rules", () => {
  const heights = [
    [1920, 1080],
    [1920, 800],
    [1000, 2000],
    [600, 2000],
    [600, 400],
  ].map(([width, height]) => dialogSize({ width, height }, 1).height);

  assert.deepEqual(heights, [726, 640, 600, HEIGHT_FLOOR, 320]);
  assert.equal(dialogSize(undefined, 1).height, 640);
});

test("dialogSize is Heelr Settings's in every window, and Heelr Debug's until it's capped", () => {
  const windows = [300, 600, 699, 700, 1210, 1280, 1920, 3840].flatMap(
    (width) => [300, 480, 800, 1080, 2100].map((height) => ({ width, height })),
  );
  const sizesOf = (size) =>
    [undefined, ...windows].flatMap((window) =>
      [0.5, 1, 1.5, 2].map((zoom) => size(window, zoom)),
    );
  const capped = sizesOf(debugSize).map(({ width }) => width > 968);

  const sizes = sizesOf(dialogSize);

  assert.deepEqual(sizes, sizesOf(settingsSize));
  assert.deepEqual(
    sizes.filter((_, at) => !capped[at]),
    sizesOf(debugSize).filter((_, at) => !capped[at]),
  );
  assert.ok(sizes.every(({ width }, at) => !capped[at] || width === 968));
});

test("Heelr Settings opens as each of the heelr mod's dialogs does", () => {
  const { overlay } = JSON.parse(
    readFileSync(
      new URL("../heelr-settings/mod.json", import.meta.url),
      "utf8",
    ),
  );

  const {
    mod: _mod,
    props: _props,
    modal,
    ...doctor
  } = heelr.overlay("doctor");

  assert.deepEqual(overlay, doctor);
  assert.equal(modal, false);
});

test("frame.js is a copy of heelr-settings's, so all six dialogs have one frame", () => {
  const [menu, settings] = ["heelr-menu", "heelr-settings"].map((mod) =>
    readFileSync(new URL(`../${mod}/frame.js`, import.meta.url), "utf8"),
  );

  assert.equal(menu, settings);
});

test("briefArgs asks for the brief in the review's space", () => {
  assert.deepEqual(briefArgs("sp1", "briefs/a.md"), [
    ...["state", "--file", "briefs/a.md", "--json", "--space", "sp1"],
  ]);
});

test("parseBrief reads the file, and says why it can't", () => {
  const file = { schema: 1, text: "# Do it", cut: null };

  assert.deepEqual(parseBrief(JSON.stringify(file)), { ok: true, value: file });
  assert.deepEqual(parseBrief("no"), {
    ok: false,
    error: "heelr printed something that isn't JSON",
  });
  for (const other of [{ ...file, schema: 2 }, { schema: 1 }])
    assert.equal(parseBrief(JSON.stringify(other)).ok, false);
});

test("briefLine says when the run started, and that later instructions aren't there", () => {
  const ready = { busy: false, error: null, started: null, cut: null };
  const later = "What it was sent later isn't here.";

  assert.equal(briefLine({ ...ready, busy: true }), "Loading the brief");
  assert.equal(briefLine({ ...ready, error: "gone" }), "Gone");
  assert.equal(
    briefLine({ ...ready, started: Date.UTC(2026, 11, 26, 4, 5, 6) }),
    `The run started with this at 2026-12-26 04:05 UTC. ${later}`,
  );
  assert.equal(
    briefLine({ ...ready, cut: "the first 256 KiB" }),
    `The run started with this. ${later} This is the first 256 KiB.`,
  );
});

test("opensLink opens a web page and nothing else", () => {
  const opened = [
    "https://a.b",
    "HTTP://a.b",
    "file:///a",
    "#x",
    "x https://a",
  ];

  assert.deepEqual(opened.map(opensLink), [true, true, false, false, false]);
});

test("isModal says of each dialog what the overlay that opens it does", () => {
  const views = ["space", "demo", "doctor", "help", "down"];

  assert.deepEqual(
    views.map(isModal),
    views.map((view) => heelr.overlay(view).modal),
  );
});

test("the mod handles no key its KEYS leaves out", () => {
  const sources = ["main.js", "logic.js", "forms.js"].map((file) =>
    readFileSync(new URL(`./${file}`, import.meta.url), "utf8"),
  );

  assert.deepEqual(undeclared(sources, KEYS), []);
});

test("menuRows waits for the signal, says when no space has Heelr in it, and gives each row", () => {
  const rows = [{ id: "sp1" }];

  assert.deepEqual(menuRows(null), {
    rows: [],
    errors: [],
    said: "Checking every space",
  });
  assert.deepEqual(menuRows({ rows: [] }), {
    rows: [],
    errors: [],
    said: "No space has a drover, herd, or watcher",
  });
  assert.deepEqual(menuRows({ rows }), { rows, errors: [], said: null });
  assert.equal(menuRows({ colour: "muted" }).said, "Checking every space");
});

test("menuRows lists each failure, and says nothing more when every machine failed", () => {
  const errors = [
    "Couldn't ask heelr: error: unexpected argument '--all' found",
  ];
  const rows = [{ id: "sp1" }];

  assert.deepEqual(menuRows({ rows: [], errors }), {
    rows: [],
    errors,
    said: null,
  });
  assert.deepEqual(menuRows({ rows, errors }), { rows, errors, said: null });
});

test("rowDetail gives the drover's status and what waits, or that the space is paused, or why it couldn't be read", () => {
  const row = { drover: "working", waiting: 0, state: "up", error: null };

  assert.equal(rowDetail(row), "working");
  assert.equal(rowDetail({ ...row, waiting: 2 }), "working, 2 waiting");
  assert.equal(
    rowDetail({ ...row, state: "paused", waiting: 1 }),
    "paused, 1 waiting",
  );
  assert.equal(rowDetail({ ...row, error: "no state" }), "no state");
});

test("parseDoctor reads the checks, and refuses what isn't JSON or another schema", () => {
  const good = parseDoctor(
    JSON.stringify({ schema: DOCTOR_SCHEMA, ok: true, checks: [] }),
  );

  assert.deepEqual(good, {
    ok: true,
    value: { schema: 1, ok: true, checks: [] },
  });
  assert.deepEqual(parseDoctor("{"), {
    ok: false,
    error: "heelr printed something that isn't JSON",
  });
  assert.match(
    parseDoctor('{"schema": 2, "checks": []}').error,
    /doctor schema 1.*schema 2/,
  );
  assert.equal(parseDoctor('{"schema": 1}').ok, false);
});

test("parseCommands reads the engineer's commands", () => {
  const commands = [{ command: "heelr up", about: "Start it" }];

  const parsed = parseCommands(
    JSON.stringify({ schema: COMMANDS_SCHEMA, commands }),
  );

  assert.deepEqual(parsed.value.commands, commands);
  assert.match(
    parseCommands("null").error,
    /commands schema 1.*schema undefined/,
  );
});

test("doctorRows gives each check's outcome in its colour, its summary, and its fix", () => {
  const report = {
    schema: 1,
    ok: false,
    checks: [
      { id: "hc-found", outcome: "ok", summary: "found hc", fix: null },
      {
        id: "mods",
        outcome: "warn",
        summary: "old mod",
        fix: "just install-mods",
      },
      { id: "layout", outcome: "fail", summary: "no panel", fix: "heelr dock" },
      { id: "demo", outcome: "skipped", summary: "no demo", fix: null },
      { id: "new", outcome: "later", summary: "a new outcome" },
    ],
  };

  const { rows, headline } = doctorRows(report);

  assert.deepEqual(
    rows.map((row) => [row.id, row.word, row.colour, row.fix]),
    [
      ["layout", "Fail", "blocked", "heelr dock"],
      ["mods", "Warn", "ansi3", "just install-mods"],
      ["hc-found", "Ok", "ansi2", null],
      ["demo", "Skipped", "dim", null],
      ["new", "Later", "dim", null],
    ],
  );
  assert.deepEqual(
    rows.map((row) => row.icon.split("/").at(-1)),
    [
      "circle-x.svg",
      "triangle-alert.svg",
      "check.svg",
      "circle-slash.svg",
      "circle-slash.svg",
    ],
  );
  for (const { icon } of rows)
    assert.ok(existsSync(new URL(`../../${icon}`, import.meta.url)), icon);
  assert.equal(rows[1].summary, "Old mod");
  assert.equal(headline, "1 failed, 1 warning");
});

test("doctorRows keeps the order checks ran in within each outcome", () => {
  const checks = ["ok", "warn", "fail", "skipped", "warn", "fail", "ok"].map(
    (outcome, at) => ({ id: String(at), outcome, summary: "", fix: null }),
  );

  const { rows } = doctorRows({ checks });

  assert.deepEqual(
    rows.map((row) => row.id),
    ["2", "5", "1", "4", "0", "3", "6"],
  );
});

test("doctorRows says every check passed, or counts the warnings alone", () => {
  const check = (outcome) => ({ id: "x", outcome, summary: "", fix: null });

  assert.equal(
    doctorRows({ checks: [check("ok")] }).headline,
    "Every check passed",
  );
  assert.equal(
    doctorRows({ checks: [check("warn"), check("warn")] }).headline,
    "2 warnings",
  );
});

test("answerAtLeastAfter waits out the rest of the floor after a quick call", async () => {
  let at = 1000;
  const slept = [];
  const call = async () => {
    at += 150;
    return { ok: true, value: "report" };
  };

  const answer = await answerAtLeastAfter(call, {
    floor: CHECKING_FLOOR_MS,
    now: () => at,
    sleep: async (ms) => slept.push(ms),
  });

  assert.equal(CHECKING_FLOOR_MS, 600);
  assert.deepEqual(slept, [450]);
  assert.deepEqual(answer, { ok: true, value: "report" });
});

test("answerAtLeastAfter doesn't sleep when the call took the floor or longer", async () => {
  let at = 1000;
  const slept = [];
  const clock = {
    floor: 600,
    now: () => at,
    sleep: async (ms) => slept.push(ms),
  };

  await answerAtLeastAfter(async () => {
    at += 600;
    return { ok: true, value: 1 };
  }, clock);
  await answerAtLeastAfter(async () => {
    at += 700;
    return { ok: true, value: 2 };
  }, clock);

  assert.deepEqual(slept, []);
});

test("answerAtLeastAfter answers with the error when the call throws", async () => {
  const call = async () => {
    throw new Error("exec gave up");
  };

  const answer = await answerAtLeastAfter(call, {
    floor: 0,
    now: () => 0,
    sleep: async () => {},
  });

  assert.deepEqual(answer, { ok: false, error: "exec gave up" });
});

test("answerAtLeastAfter still answers when the wait throws", async () => {
  const call = async () => ({ ok: true, value: "report" });

  const answer = await answerAtLeastAfter(call, {
    floor: 600,
    now: () => 0,
    sleep: async () => {
      throw new Error("no host call in progress");
    },
  });

  assert.deepEqual(answer, { ok: true, value: "report" });
});

test("clockTime gives the local time of day in 24 hours, each part in two digits", () => {
  const at = new Date(2026, 11, 19, 14, 2, 31);

  const said = clockTime(at);

  assert.equal(said, "14:02:31");
  assert.equal(clockTime(new Date(2026, 11, 19, 9, 5, 7)), "09:05:07");
});

test("doctorLine says it's checking while busy, whatever the last check said", () => {
  const at = new Date(2026, 11, 19, 14, 2, 31);

  const line = doctorLine({
    busy: true,
    error: "boom",
    headline: "2 warnings",
    at,
  });

  assert.equal(line, "Checking the install");
});

test("doctorLine gives how the check went and when it ended", () => {
  const at = new Date(2026, 11, 19, 14, 2, 31);

  const line = doctorLine({
    busy: false,
    error: null,
    headline: "4 warnings",
    at,
  });

  assert.equal(line, "4 warnings, checked at 14:02:31");
});

test("doctorLine says a check failed, and when, in the same place", () => {
  const at = new Date(2026, 11, 19, 14, 2, 31);

  const line = doctorLine({
    busy: false,
    error: "couldn't run heelr: not found",
    headline: null,
    at,
  });

  assert.equal(line, "Check failed at 14:02:31: couldn't run heelr: not found");
});

test("doctorLine gives the bare headline or error, or nothing, before any check has ended", () => {
  const blank = { busy: false, error: null, headline: null, at: null };

  assert.equal(doctorLine(blank), "");
  assert.equal(
    doctorLine({ ...blank, headline: "Every check passed" }),
    "Every check passed",
  );
  assert.equal(doctorLine({ ...blank, error: "boom" }), "Boom");
});

test("downArgs runs heelr down in the space, reflecting or not as ticked, and ends the drover only when ticked", () => {
  assert.deepEqual(downArgs("sp1", { reflect: true, drover: false }), [
    "down",
    "--space",
    "sp1",
    "--reflect",
  ]);
  assert.deepEqual(downArgs("sp1", { reflect: false, drover: true }), [
    "down",
    "--space",
    "sp1",
    "--no-reflect",
    "--drover",
  ]);
});

test("downStart ticks reflect as the setting says, never the drover, and says when there's nothing to read", () => {
  const on = downStart({ on_down: true, to_read: true });
  const off = downStart({ on_down: false, to_read: false });
  const unknown = downStart(null);

  assert.deepEqual(on.ticks, { reflect: true, drover: false });
  assert.deepEqual(off.ticks, { reflect: false, drover: false });
  assert.deepEqual(unknown.ticks, { reflect: true, drover: false });
  assert.match(on.notes.reflect, /^Starts an agent/);
  assert.match(off.notes.reflect, /^Nothing to read/);
  assert.match(on.notes.drover, /loses its conversation/);
});

test("downLead says what ends before it ends, as the space's state makes it", () => {
  const up = downLead("web", "up");
  const unknown = downLead("web", null);
  const paused = downLead("web", "paused");

  assert.equal(
    up,
    "Ends web's watcher until you run heelr up. The herd keeps running.",
  );
  assert.equal(unknown, up);
  assert.equal(
    paused,
    "Ends web's watcher. The space stays paused with its herd stopped, and heelr up starts nothing until you run heelr resume.",
  );
});

test("SITE is heelr.dev, over https, which the app opens", () => {
  assert.equal(SITE, "https://heelr.dev");
});

test("answerOf parses what heelr printed, whatever its exit code", () => {
  const parse = (/** @type {string} */ stdout) => ({
    ok: /** @type {const} */ (true),
    value: stdout.length,
  });

  const answer = answerOf(
    { ok: true, code: 1, stdout: "{}\n", stderr: "a check failed" },
    parse,
  );

  assert.deepEqual(answer, { ok: true, value: 3 });
});

test("answerOf says why when heelr printed nothing or couldn't run", () => {
  const parse = () => ({ ok: /** @type {const} */ (true), value: 0 });

  const said = answerOf(
    { ok: true, code: 2, stdout: " \n", stderr: "error: no space" },
    parse,
  );
  const silent = answerOf({ ok: true, code: 2, stdout: "", stderr: "" }, parse);
  const notRun = answerOf(
    { ok: false, error: "couldn't run heelr: gone" },
    parse,
  );

  assert.deepEqual(said, { ok: false, error: "error: no space" });
  assert.deepEqual(silent, { ok: false, error: "heelr exited 2" });
  assert.deepEqual(notRun, { ok: false, error: "couldn't run heelr: gone" });
});

test("downOutcome is what heelr down printed when it exited 0, and why it failed otherwise", () => {
  const ended = downOutcome({
    ok: true,
    code: 0,
    stdout: "ended the watcher\n",
    stderr: "",
  });
  const said = downOutcome({
    ok: true,
    code: 1,
    stdout: "half\n",
    stderr: "error: locked",
  });
  const silent = downOutcome({ ok: true, code: 1, stdout: "", stderr: "" });
  const notRun = downOutcome({ ok: false, error: "couldn't run heelr: gone" });

  assert.deepEqual(ended, { ended: "Ended the watcher", error: null });
  assert.deepEqual(said, { ended: null, error: "Error: locked" });
  assert.deepEqual(silent, { ended: null, error: "heelr exited 1" });
  assert.deepEqual(notRun, { ended: null, error: "Couldn't run heelr: gone" });
});

test("dialogMachine is this machine when its heelr answered, and else the first that did", () => {
  const here = dialogMachine({ answered: ["wsl", null] });
  const remote = dialogMachine({ answered: ["wsl", "box"] });
  const none = dialogMachine({ answered: [] });
  const waiting = dialogMachine(undefined);

  assert.equal(here, null);
  assert.equal(remote, "wsl");
  assert.equal(none, null);
  assert.equal(waiting, null);
});

const SETTINGS = [
  {
    key: "review.rounds",
    label: "Review rounds",
    about: "a",
    value: 5,
    from: "yours",
  },
  { key: "clean.auto", label: "Clean up", about: "b", value: false },
  { key: "models.drover", label: "Drover", about: "c", value: "" },
  {
    key: "models.worker",
    label: "Workers",
    about: "d",
    value: "sonnet",
    from: "repository",
  },
  { key: "models.reviewer", label: "Reviewers", about: "e", value: "" },
  { key: "models.verifier", label: "Verifiers", about: "f", value: "" },
  { key: "models.reviewers.sceptic", label: "Sceptic", about: "g", value: "" },
];

/** @param {Partial<import("./logic.js").SpaceForm>} part */
const form = (part) => ({ ...spaceForm(), folder: "/src/shop", ...part });

/** @param {unknown} value @param {number} [code] */
const printed = (value, code = 0) => ({
  ok: /** @type {const} */ (true),
  code,
  stdout: JSON.stringify(value),
  stderr: "",
});

test("a new space form sends nothing but the space and its folder", () => {
  const args = upArgs("sp1", form({}), []);

  assert.deepEqual(args, [
    "up",
    "--json",
    "--space",
    "sp1",
    "--folder=/src/shop",
  ]);
});

test("upArgs sends each field that was filled in, and only those", () => {
  const args = upArgs(
    "box/sp1",
    form({
      folder: " /src/shop ",
      playbook: "tdd",
      prompt: " - add a theme ",
      debug: true,
      changed: { "review.rounds": "4", "models.worker": " opus ", "x.y": " " },
    }),
    ["review.rounds", "models.worker", "x.y"].map((key) => ({ key })),
  );

  assert.deepEqual(args, [
    "up",
    "--json",
    "--space",
    "box/sp1",
    "--folder=/src/shop",
    "--playbook=tdd",
    "--prompt=- add a theme",
    "--debug",
    "--set",
    "review.rounds=4",
    "--set",
    "models.worker=opus",
  ]);
});

test("upArgs leaves out a change the folder's settings have no row for", () => {
  const args = upArgs(
    "sp1",
    form({ changed: { "models.reviewers.sceptic": "opus" } }),
    [{ key: "models.worker" }],
  );

  assert.equal(args.includes("--set"), false);
});

test("newSpaceArgs names the machine, this computer included, and a name only when typed", () => {
  assert.deepEqual(newSpaceArgs(form({ name: " " }), null), {
    folder: "/src/shop",
    machine: "",
  });
  assert.deepEqual(newSpaceArgs(form({ name: " Shop " }), "box"), {
    folder: "/src/shop",
    name: "Shop",
    machine: "box",
  });
});

/** @param {Partial<import("./logic.js").OpenSpace>} [over] */
const openSpace = (over = {}) => ({
  id: "new",
  name: "Shop",
  folder: "/src/shop",
  machine: /** @type {string | null} */ (null),
  ...over,
});
/** @param {Partial<import("./logic.js").Asked>} [over] */
const asked = (over = {}) => ({
  before: ["old"],
  folder: "/src/shop",
  name: "Shop",
  machine: /** @type {string | null} */ (null),
  ...over,
});

test("madeSpace takes a new space with the machine, folder, and name asked for", () => {
  const others = [
    openSpace({ id: "old" }),
    openSpace({ id: "box/far", machine: "box" }),
    openSpace({ id: "other", folder: "/src/else" }),
    openSpace({ id: "named", name: "Else" }),
  ];

  assert.equal(madeSpace(asked(), others), null);
  assert.equal(
    madeSpace(asked({ name: " Shop " }), [...others, openSpace()]),
    "new",
  );
  assert.equal(madeSpace(asked({ machine: "box" }), others), "box/far");
  assert.equal(madeSpace(asked({ name: "" }), others), "named");
});

test("madeSpace reads a folder with and without its last slash as one", () => {
  const made = [openSpace({ folder: "/src/shop/" })];

  assert.equal(madeSpace(asked(), made), "new");
  assert.equal(
    madeSpace(asked({ folder: " /src/shop// " }), [openSpace()]),
    "new",
  );
  assert.equal(madeSpace(asked({ folder: "/src/shop-2" }), made), null);
});

test("madeSpace takes none when two could be the one asked for", () => {
  const two = [openSpace(), openSpace({ id: "newer" })];

  assert.equal(madeSpace(asked(), two), null);
});

test("lateSpace goes on with a late space only while the form asks for the same", () => {
  const late = (
    /** @type {Partial<import("./logic.js").SpaceForm>} */ over,
    /** @type {string | null} */ machine = null,
  ) =>
    lateSpace(asked(), form({ name: "Shop", ...over }), machine, [openSpace()]);

  assert.equal(late({}), "new");
  assert.equal(late({ folder: "/src/shop/", name: " Shop" }), "new");
  assert.equal(late({ folder: "/src/else" }), null);
  assert.equal(late({ name: "Else" }), null);
  assert.equal(late({ name: "" }), null);
  assert.equal(late({}, "box"), null);
});

test("lateSpace takes nothing before a press has asked, nor a space of another folder", () => {
  const typed = form({ name: "" });

  assert.equal(lateSpace(null, typed, null, [openSpace()]), null);
  assert.equal(
    lateSpace(asked({ name: "" }), typed, null, [
      openSpace({ folder: "/src/else" }),
    ]),
    null,
  );
});

test("sentForm keeps the form of the press, whatever is edited after", () => {
  const typed = form({ name: "Shop", changed: { "models.worker": "opus" } });

  const sent = sentForm(typed);
  typed.name = "Shops";
  typed.changed["models.worker"] = "haiku";

  assert.equal(sent.name, "Shop");
  assert.deepEqual(sent.changed, { "models.worker": "opus" });
});

test("folderProblem takes a full path on any platform, and nothing else", () => {
  assert.equal(folderProblem(" "), "Choose a folder");
  assert.match(String(folderProblem("src/shop")), /full path/);
  assert.match(String(folderProblem("~/shop")), /full path/);
  assert.equal(folderProblem(" /src/shop"), null);
  assert.equal(folderProblem("C:\\src"), null);
  assert.equal(folderProblem("d:/src"), null);
  assert.equal(folderProblem("\\\\server\\share"), null);
});

test("effective gives what was changed, then the value the space would get and where it's from", () => {
  const at = (/** @type {string} */ key, changed = {}) =>
    effective(SETTINGS, changed, key);

  assert.deepEqual(at("review.rounds", { "review.rounds": " 2 " }), {
    value: "2",
    from: "this space",
    as: null,
  });
  assert.deepEqual(at("review.rounds", { "review.rounds": " " }), {
    value: "5",
    from: "your settings",
    as: null,
  });
  assert.deepEqual(at("clean.auto"), {
    value: "false",
    from: "Heelr's default",
    as: null,
  });
  assert.deepEqual(at("models.worker"), {
    value: "sonnet",
    from: ".heelr.json",
    as: null,
  });
  assert.deepEqual(at("models.drover"), {
    value: "",
    from: "the agent's own default",
    as: null,
  });
});

test("effective has an unset model follow the role it falls back to, as it stands in the dialog", () => {
  const changed = { "models.worker": "opus" };

  assert.deepEqual(effective(SETTINGS, changed, "models.reviewer"), {
    value: "opus",
    from: "this space",
    as: "Worker",
  });
  assert.deepEqual(effective(SETTINGS, changed, "models.verifier"), {
    value: "opus",
    from: "this space",
    as: "Reviewer",
  });
  assert.equal(
    effective(SETTINGS, { "models.reviewer": "haiku" }, "models.verifier")
      .value,
    "haiku",
  );
  assert.equal(
    effective(SETTINGS, changed, "models.reviewers.sceptic").value,
    "opus",
  );
});

test("modelName shows each alias by name, and anything else as written", () => {
  assert.deepEqual(
    ["opus", "opus[1m]", "opusplan", "claude-opus-4-1", "Opus", ""].map(
      modelName,
    ),
    ["Opus", "Opus (1M context)", "Opus plan", "claude-opus-4-1", "Opus", ""],
  );
});

test("modelValue sends the exact alias of a name typed in any case", () => {
  assert.deepEqual(
    [" Opus ", "HAIKU", "opus plan", "Sonnet (1M context)", "opus"].map(
      modelValue,
    ),
    ["opus", "haiku", "opusplan", "sonnet[1m]", "opus"],
  );
  assert.equal(modelValue(" Claude-Opus-4-1 "), "Claude-Opus-4-1");
});

test("AGENTS has Claude Code picked, and no other can be picked", () => {
  assert.deepEqual(
    AGENTS.map((one) => [one.label, one.on, one.off]),
    [
      ["Claude Code", true, false],
      ["Pi", false, true],
      ["Codex", false, true],
      ["Antigravity", false, true],
    ],
  );
});

test("capitalised gives each line of heelr's a capital first letter", () => {
  const lines = [
    ["ended the demo in space x", "Ended the demo in space x"],
    ["couldn't read it", "Couldn't read it"],
    ["error: invalid value", "Error: invalid value"],
    ["a first\nskipped it\n  tip: x", "A first\nSkipped it\n  tip: x"],
    ["Already so", "Already so"],
  ];

  for (const [line, shown] of lines) assert.equal(capitalised(line), shown);
});

test("capitalised leaves a program, a path, an option, and a name as they are", () => {
  const lines = [
    "heelr exited 1",
    "heelr's core didn't answer",
    "hc 0.4 is old",
    "just install-cli",
    "`models.worker` can't be x",
    "models.worker is set",
    "src/main.rs is gone",
    "notes.md isn't there",
    "~/shop is gone",
    "c:\\shop is gone",
    "--set needs a value",
    "herdr-app didn't start",
    "t7 ended",
    "",
  ];

  assert.deepEqual(lines.map(capitalised), lines);
});

test("every line of heelr's that the menu shows gets its capital", () => {
  const ran = { ok: /** @type {const} */ (true), stdout: "", stderr: "" };
  const checks = [
    { id: "x", outcome: "warn", summary: "no core runs", fix: "set HOME" },
  ];
  const { rows } = doctorRows(
    /** @type {any} */ ({ schema: 1, healthy: false, checks }),
  );
  const idle = { busy: false, headline: null, at: null };

  assert.deepEqual(
    [rows[0].summary, rows[0].fix],
    ["No core runs", "Set HOME"],
  );
  assert.equal(doctorLine({ ...idle, error: "no answer" }), "No answer");
  assert.equal(
    downOutcome({ ...ran, code: 0, stdout: "ended it\nskipped it\n" }).ended,
    "Ended it\nSkipped it",
  );
  assert.equal(
    downOutcome({ ...ran, code: 1, stderr: "no space" }).error,
    "No space",
  );
  assert.equal(
    downOutcome({ ok: false, error: "no answer" }).error,
    "No answer",
  );
  assert.equal(
    startProblems(form({}), "no folder", null)[0].reason,
    "No folder",
  );
  assert.deepEqual(menuRows({ rows: [], errors: ["couldn't ask"] }).errors, [
    "Couldn't ask",
  ]);
});

test("listKey moves past what can't be picked, and wraps", () => {
  const choices = [{}, { off: true }, {}];

  assert.deepEqual(listKey("down", choices, 0), { at: 2 });
  assert.deepEqual(listKey("down", choices, 2), { at: 0 });
  assert.deepEqual(listKey("up", choices, 0), { at: 2 });
  assert.deepEqual(listKey("down", AGENTS, 0), { at: 0 });
});

test("listKey with nothing highlighted goes to the first with Down, and the last with Up", () => {
  assert.deepEqual(listKey("down", [{}, {}, {}], -1), { at: 0 });
  assert.deepEqual(listKey("up", [{}, {}, {}], -1), { at: 2 });
  assert.deepEqual(listKey("up", [{}, {}, { off: true }], -1), { at: 1 });
});

test("listKey stays where it is in a list with nothing to pick", () => {
  assert.deepEqual(listKey("down", [], -1), { at: -1 });
  assert.deepEqual(listKey("up", [], -1), { at: -1 });
  assert.deepEqual(listKey("down", [{ off: true }], -1), { at: -1 });
});

test("listKey picks with Enter, closes with Esc, and leaves other keys", () => {
  const choices = [{}, { off: true }];

  assert.deepEqual(listKey("enter", choices, 0), { pick: 0 });
  assert.equal(listKey("enter", choices, 1), null);
  assert.equal(listKey("enter", choices, -1), null);
  assert.deepEqual(listKey("escape", choices, 0), { close: true });
  assert.equal(listKey("a", choices, 0), null);
});

test("formLayout stacks each row once the controls don't fit beside it in the card", () => {
  const sizes = [
    [1024, false],
    [932, false],
    [931, false],
    [862, true],
    [861, true],
    [560, false],
  ].map(([width, compact]) =>
    formLayout({ width: Number(width), compact: Boolean(compact) }),
  );

  const beside = { stacked: false, controls: 440 };
  const under = { stacked: true, nav: 148, x: 14, y: 16 };
  assert.deepEqual(sizes, [
    { ...beside, nav: 190, x: 28, y: 22 },
    { ...beside, nav: 190, x: 28, y: 22 },
    { ...under, controls: 440 },
    { ...beside, nav: 148, x: 14, y: 16 },
    { ...under, controls: 440 },
    { ...under, controls: 348 },
  ]);
});

test("roomBelow is the sides' room, unless the top's is more", () => {
  assert.equal(roomBelow({ x: 24, y: 18 }), 24);
  assert.equal(roomBelow({ x: 14, y: 16 }), 16);
});

test("a dialog of settings has the sizes Heelr Settings draws with", () => {
  assert.deepEqual(LOOK, settingsLook);
  assert.equal(ROW_WIDTH, settingsRowWidth);
});

test("the sections of settings are Heelr Settings's, with its names, icons, and order", () => {
  const shown = spaceSections(SETTINGS, {}, []).slice(1, -1);

  assert.deepEqual(SECTIONS, settingsOwnSections);
  assert.deepEqual(
    shown.map(({ id, title, icon }) => ({ id, title, icon })),
    settingsOwnSections,
  );
});

test("the first and last sections of New Space and Demo have icons that fit them", () => {
  const icons = (demo) => {
    const all = spaceSections(SETTINGS, {}, [], demo);
    return [all[0].icon, all.at(-1)?.icon];
  };

  const pull = "mods/heelr-menu/git-pull-request-arrow.svg";
  assert.deepEqual(icons(null), ["mods/workspace-chrome/folder.svg", pull]);
  assert.deepEqual(icons({ fake: true }), ["mods/heelr/heelr.svg", pull]);
  assert.ok(existsSync(new URL(`../../${pull}`, import.meta.url)));
});

test("a model row is named for its role, and says what it takes in few words", () => {
  const settings = [
    "models.drover",
    "models.worker",
    "models.reviewer",
    "models.reviewers.sceptic",
  ].map((key) => ({ key, label: key, about: "", value: "" }));
  const changed = { "models.worker": "opus" };

  const [models] = settingSections(settings, changed);

  assert.deepEqual(
    models.rows.map((row) => [row.label, row.note]),
    [
      ["Drover", "Claude Code's default"],
      ["Worker", "Opus, from this space"],
      ["Reviewer", "Same as Worker: Opus"],
      ["Sceptic", "Same as Reviewer: Opus"],
    ],
  );
});

test("modelChoices lists what the space would get first, then each alias", () => {
  const choices = modelChoices([], {}, "models.worker");

  assert.deepEqual(
    choices.map((one) => one.value),
    [null, ...Object.keys(MODEL_NAMES)],
  );
  assert.deepEqual(choices[0], {
    value: null,
    label: "Claude Code's default",
    on: true,
  });
});

test("modelChoices names the unset model, whatever is picked for the space", () => {
  const settings = [{ key: "models.worker", value: "opus", from: "yours" }].map(
    (one) => ({ label: one.key, about: "", ...one }),
  );

  const choices = modelChoices(
    settings,
    { "models.worker": " haiku " },
    "models.worker",
  );

  assert.equal(choices[0].label, "Opus, from your settings");
  assert.deepEqual(
    choices.filter((one) => one.on).map((one) => one.value),
    ["haiku"],
  );
});

test("spaceSections lists Space first, with no row of its own", () => {
  const sections = spaceSections(SETTINGS, {}, []);

  assert.deepEqual(
    sections.map((one) => [one.id, one.title]),
    [
      ["space", "Space"],
      ["general", "General"],
      ["review", "Review"],
      ["models", "Models"],
      ["pull", "Pull request"],
    ],
  );
  assert.deepEqual(sections[0].rows, []);
});

const held = () => form({ changed: { "models.reviewer": "bad model" } });
const REFUSED = {
  section: "models",
  field: "models.reviewer",
  value: "bad model",
  reason: "`models.reviewer` can't be `bad model`",
};

test("startProblems asks for a folder, as a field that's only empty", () => {
  const problems = startProblems(form({ folder: " " }), null, null);

  assert.deepEqual(problems, [
    {
      section: "space",
      field: "folder",
      reason: "Choose a folder",
      empty: true,
      stops: true,
    },
  ]);
});

test("startProblems says what's wrong with a folder as typed, or as heelr read it", () => {
  const relative = startProblems(form({ folder: "shop" }), null, null);
  const unread = startProblems(form({}), "no such folder", null);

  assert.match(relative[0].reason, /full path/);
  assert.equal(relative[0].empty, false);
  assert.deepEqual(
    unread.map((one) => [one.reason, one.empty]),
    [["No such folder", false]],
  );
  assert.deepEqual(startProblems(form({}), null, null), []);
});

test("startProblems holds a refusal until its value changes", () => {
  const same = startProblems(held(), null, REFUSED);
  const changed = startProblems(
    form({ changed: { "models.reviewer": "opus" } }),
    null,
    REFUSED,
  );

  assert.deepEqual(
    same.map((one) => [one.section, one.field, one.empty]),
    [["models", "models.reviewer", false]],
  );
  assert.deepEqual(changed, []);
});

test("a start is stopped by a folder to choose or retype, and never by what heelr said", () => {
  const block = (
    /** @type {string} */ folder,
    /** @type {string | null} */ error,
  ) => startBlock(startProblems({ ...held(), folder }, error, REFUSED));

  assert.equal(block("", null), "Choose a folder");
  assert.match(block("shop", null) ?? "", /full path/);
  assert.equal(block("/src/shop", null), null);
  assert.equal(block("/src/shop", "couldn't read .heelr.json"), null);
});

test("spaceSections marks a section red for something wrong, and warns for an empty field", () => {
  const marks = (/** @type {ReturnType<typeof startProblems>} */ problems) =>
    spaceSections(SETTINGS, {}, problems).map((one) => one.mark);
  const empty = startProblems(form({ folder: "" }), null, null);
  const wrong = startProblems(held(), null, REFUSED);
  const both = [...empty, { ...wrong[0], section: "space", reason: "bad" }];

  assert.deepEqual(marks(empty), [
    { colour: "ansi3", why: "Choose a folder" },
    ...[null, null, null, null],
  ]);
  assert.deepEqual(marks(wrong), [
    ...[null, null, null],
    { colour: "blocked", why: REFUSED.reason },
    null,
  ]);
  assert.deepEqual(marks(both)[0], { colour: "blocked", why: "bad" });
});

test("spaceName is the checkout's own folder, or else the folder's", () => {
  assert.equal(spaceName("/src/courier-rates/", ""), "courier-rates");
  assert.equal(spaceName("/src/shop/web", "/src/shop"), "shop");
  assert.equal(spaceName("C:\\work\\shop", ""), "shop");
  assert.equal(spaceName("/", ""), "/");
});

test("refusal finds the field heelr names, and the value it was sent", () => {
  const settings = [
    "models.reviewer",
    "models.reviewers.sceptic",
    "review.rounds",
    "news.days",
  ].map((key) => ({ key, label: key, about: "", value: "" }));
  const sent = form({ playbook: "x", changed: { "review.rounds": " 0 " } });
  const of = (/** @type {string} */ error) => {
    const found = refusal(error, settings, sent);
    return found && [found.section, found.field, found.value];
  };

  assert.deepEqual(of("invalid value 'review.rounds=0' for"), [
    "review",
    "review.rounds",
    "0",
  ]);
  assert.equal(of("`models.reviewers.sceptic` can't be `x`")?.[0], "models");
  assert.equal(of("`news.days` is too big")?.[0], "general");
  assert.deepEqual(of("no playbook `x` in /p: it's empty"), [
    "space",
    "playbook",
    "x",
  ]);
  assert.equal(
    of("can't start a drover in /src/shop: it isn't a folder")?.[1],
    "folder",
  );
  assert.equal(of("hc didn't answer"), null);
  assert.equal(refusal(null, settings, sent), null);
  assert.equal(
    refusal("`review.rounds` can't be 0", settings, sent)?.reason,
    "heelr refused review.rounds: 0",
  );
  assert.equal(
    refusal("`news.days` is too big", settings, sent)?.reason,
    "heelr refused news.days",
  );
  assert.equal(
    refusal("no playbook `x` in /p: it's empty", settings, sent)?.reason,
    "heelr refused Playbook: x",
  );
  assert.equal(refusal("no playbook `x`", [], sent, "demo")?.section, "demo");
  assert.equal(
    refusal(
      "can't start a drover in /src/shop: it isn't a folder",
      settings,
      form({}),
    )?.reason,
    `heelr refused Folder: ${form({}).folder}`,
  );
});

test("refusal takes no failure that only mentions a field for a refused one", () => {
  const settings = [{ key: "models.worker", label: "", about: "", value: "" }];
  const sent = form({ playbook: "x" });
  const errors = [
    "no reviewer `y` in /r: a playbook can name `standards`",
    "couldn't read /state/playbook.md in the folder /state",
    "`hc run Its playbook is in /p. no playbook `x` for `models.worker`, can't start a drover in /a` failed: busy",
  ];

  assert.deepEqual(
    errors.map((error) => refusal(error, settings, sent)),
    [null, null, null],
  );
  assert.equal(
    refusal("`B@d` can't name a playbook, which takes", settings, sent)?.field,
    "playbook",
  );
});

test("demoPress starts a demo, once heelr has said that none runs", () => {
  assert.deepEqual(demoPress(null, null), {
    label: "Start",
    does: "starts",
    why: null,
  });
  assert.equal(demoPress(null, { space: "sp1" }).does, null);
});

test("demoPress asks again when heelr couldn't say whether a demo runs", () => {
  assert.deepEqual(demoPress(null, undefined), {
    label: "Try again",
    does: "asks",
    why: null,
  });
});

test("demoPress is greyed while heelr works, and says at what", () => {
  const starting = demoPress("starts", null);
  const asking = demoPress("asks", undefined);

  assert.deepEqual([starting.does, starting.why], [null, "Starting the demo"]);
  assert.deepEqual([asking.does, asking.why], [null, "Asking heelr"]);
});

test("folderLines says a made space's folder is fixed, after what's wrong with it", () => {
  const note = "A space already works in this folder";

  const bad = { reason: "bad", empty: false };
  const fixed = folderLines("sp1", undefined, note);

  assert.deepEqual(folderLines(null, undefined, null), []);
  assert.deepEqual(folderLines(null, undefined, note), [
    { text: note, colour: "muted" },
  ]);
  assert.deepEqual(folderLines(null, bad, note), [
    { text: "bad", colour: "muted" },
  ]);
  assert.equal(fixed.length, 1);
  assert.match(fixed[0].text, /already made here/);
  assert.equal(folderLines("sp1", bad, null)[0].text, "bad");
  assert.match(folderLines("sp1", bad, null)[1].text, /another folder/);
});

test("folderLines asks for a folder in the warning colour while there's none", () => {
  const [problem] = startProblems(form({ folder: "" }), null, null);

  assert.deepEqual(folderLines(null, problem, null), [
    { text: "Choose a folder", colour: "ansi3" },
  ]);
});

test("only the reviewers' row has the Alternate reviews switch", () => {
  const rows = settingSections(SETTINGS, {}).flatMap((one) => one.rows);

  assert.deepEqual(
    rows.filter((row) => row.alternates).map((row) => row.key),
    ["models.reviewer"],
  );
});

test("settingSections puts General first, then Review, then Models", () => {
  const sections = settingSections(SETTINGS, {});

  assert.deepEqual(
    sections.map(({ title, rows }) => [title, rows.map((row) => row.key)]),
    [
      ["General", ["clean.auto"]],
      ["Review", ["review.rounds"]],
      [
        "Models",
        [
          "models.drover",
          "models.worker",
          "models.reviewer",
          "models.verifier",
          "models.reviewers.sceptic",
        ],
      ],
    ],
  );
  assert.deepEqual(settingSections([], {}), []);
});

test("settingSections gives each control what it shows and would set", () => {
  const row = (/** @type {string} */ key, changed = {}) =>
    settingSections(SETTINGS, changed)
      .flatMap((section) => section.rows)
      .find((one) => one.key === key);

  const count = row("review.rounds");
  const last = row("review.rounds", { "review.rounds": "1" });
  const off = row("clean.auto");
  const on = row("clean.auto", { "clean.auto": "true" });
  const model = row("models.worker");
  const unset = row("models.drover");

  assert.equal(count?.kind, "count");
  assert.equal(count?.shown, "5");
  assert.equal(count?.less, "4");
  assert.equal(count?.more, "6");
  assert.equal(count?.turn, null);
  assert.equal(count?.changed, false);
  assert.equal(count?.note, "From your settings");
  assert.equal(last?.less, null);
  assert.equal(last?.changed, true);
  assert.equal(off?.kind, "switch");
  assert.equal(off?.shown, "off");
  assert.equal(off?.turn, "true");
  assert.equal(off?.more, null);
  assert.equal(on?.shown, "on");
  assert.equal(on?.turn, "false");
  assert.equal(model?.kind, "model");
  assert.equal(model?.note, "Sonnet, from .heelr.json");
  assert.equal(unset?.note, "Claude Code's default");
  assert.equal(row("models.reviewer")?.note, "Same as Worker: Sonnet");
  assert.equal(
    settingSections([SETTINGS[4]], {})[0].rows[0].note,
    "Same as Worker",
  );
});

test("changedWith sets a value, and drops it for a blank or a reset", () => {
  const changed = { a: "1" };

  assert.deepEqual(changedWith(changed, "b", "2"), { a: "1", b: "2" });
  assert.deepEqual(changedWith(changed, "a", null), {});
  assert.deepEqual(changedWith(changed, "a", " "), {});
  assert.deepEqual(changed, { a: "1" });
});

test("changedFrom drops a count or a switch put back to where its row started", () => {
  const at = (/** @type {string} */ key, /** @type {string | null} */ value) =>
    changedFrom(SETTINGS, { [key]: "9", other: "1" }, key, value);

  assert.deepEqual(at("review.rounds", "5"), { other: "1" });
  assert.deepEqual(at("review.rounds", "4"), {
    "review.rounds": "4",
    other: "1",
  });
  assert.deepEqual(at("review.rounds", null), { other: "1" });
  assert.deepEqual(at("clean.auto", "false"), { other: "1" });
  assert.deepEqual(at("clean.auto", "true"), {
    "clean.auto": "true",
    other: "1",
  });
});

test("changedFrom keeps a value put back once the space is made, so a retry sends it", () => {
  const failed = { "review.rounds": "9", "clean.auto": "true" };

  const rounds = changedFrom(SETTINGS, failed, "review.rounds", "5", true);
  const both = changedFrom(SETTINGS, rounds, "clean.auto", "false", true);

  assert.deepEqual(both, { "review.rounds": "5", "clean.auto": "false" });
  const args = upArgs("sp1", { ...spaceForm(), changed: both }, SETTINGS);
  assert.ok(args.includes("review.rounds=5"));
  assert.ok(args.includes("clean.auto=false"));
  assert.deepEqual(changedFrom(SETTINGS, failed, "review.rounds", null, true), {
    "clean.auto": "true",
  });
});

test("changedFrom keeps a picked model, whose row starts at Default", () => {
  assert.deepEqual(changedFrom(SETTINGS, {}, "models.worker", "sonnet"), {
    "models.worker": "sonnet",
  });
  assert.deepEqual(
    changedFrom(SETTINGS, { "models.worker": "opus" }, "models.worker", null),
    {},
  );
});

test("columnWidth is the control's own for a count or a switch beside its label", () => {
  const wide = formLayout({ width: 968, compact: false });
  const narrow = formLayout({ width: 544, compact: true });
  const widths = (/** @type {typeof wide} */ layout) =>
    ["count", "switch", "model"].map((kind) => columnWidth(layout, kind));

  assert.deepEqual(widths(wide), [null, null, 440]);
  assert.deepEqual(widths(narrow), [332, 332, 332]);
});

test("playbookWidth is the model box's beside a label, and the row's under one", () => {
  const wide = formLayout({ width: 968, compact: false });
  const narrow = formLayout({ width: 560, compact: true });

  assert.equal(playbookWidth(wide), 198);
  assert.equal(playbookWidth(wide), modelBoxes(wide)[1].width);
  assert.equal(narrow.stacked, true);
  assert.equal(playbookWidth(narrow), narrow.controls);
});

test("aboutRoom is what a row's words have beside the playbook's box, or over it", () => {
  const wide = aboutRoom({ width: 968, compact: false });
  const between = aboutRoom({ width: 940, compact: false });
  const narrow = aboutRoom({ width: 544, compact: true });

  assert.equal(wide, 720 - 2 - 2 * 16 - 12 - 198);
  assert.equal(between, 940 - 2 - 190 - 2 * 28 - 2 - 2 * 16 - 12 - 198);
  assert.equal(narrow, 544 - 2 - 148 - 2 * 14 - 2 - 2 * 16);
});

test("shortened keeps a text that fits three lines, and has no tooltip for it", () => {
  assert.deepEqual(shortened("Tests first", 476), {
    text: "Tests first",
    tip: null,
  });
  const exact = "a".repeat(237);
  assert.deepEqual(shortened(exact, 476), { text: exact, tip: null });
});

test("shortened cuts a long text between words, and gives it whole in its tooltip", () => {
  const long = "word ".repeat(60).trim();

  const { text, tip } = shortened(long, 476);

  assert.equal(tip?.replaceAll("\n", " "), long);
  assert.deepEqual(
    tip?.split("\n").map((line) => line.length),
    [79, 79, 79, 59],
  );
  assert.equal(text, `${"word ".repeat(47).trim()}…`);
  assert.ok(text.length <= 237);
  assert.equal(shortened("a".repeat(300), 476).text, `${"a".repeat(236)}…`);
});

test("shortened cuts no character in two", () => {
  const { text } = shortened("🐕".repeat(300), 476);

  assert.equal(text, `${"🐕".repeat(236)}…`);
});

test("playbookChoices lists default first, which adds no flag, and marks the one picked", () => {
  const listed = [
    { name: "tdd", description: "Tests first" },
    { name: "default", description: "Mine" },
  ];

  assert.deepEqual(playbookChoices(listed, null), [
    { name: null, label: "default", about: "Mine", on: true },
    { name: "tdd", label: "tdd", about: "Tests first", on: false },
  ]);
  assert.deepEqual(
    playbookChoices([], "tdd").map((one) => [one.about, one.on]),
    [
      [
        "Heelr's standard review, with no set stages. Used unless you pick another playbook.",
        false,
      ],
    ],
  );
});

test("the New Space and Demo readers take what heelr prints, and say why they can't", () => {
  const settings = { schema: SETTINGS_SCHEMA, settings: [] };

  assert.deepEqual(parseNewSettings(JSON.stringify(settings)), {
    ok: true,
    value: settings,
  });
  assert.equal(parseNewSettings("{}").ok, false);
  assert.deepEqual(parsePlaybooks('{"playbooks":[{"name":"tdd"}]}'), {
    ok: true,
    value: { playbooks: [{ name: "tdd" }], reviewers: {} },
  });
  assert.equal(parsePlaybooks("{}").ok, false);
  assert.equal(parsePlaybooks("no").ok, false);
  assert.deepEqual(parseDemoStatus('{"schema":1,"demo":null}'), {
    ok: true,
    value: null,
  });
  assert.equal(DEMO_SCHEMA, 1);
  assert.match(
    String(Object.values(parseDemoStatus('{"schema":2}'))[1]),
    /schema 1, and heelr printed schema 2/,
  );
  assert.equal(parseDemoStatus("no").ok, false);
});

test("upOutcome says the space is made when heelr up fails", () => {
  const failed = upOutcome({
    ok: true,
    code: 1,
    stdout: "",
    stderr: "no template",
  });
  const silent = upOutcome(printed("", 2));
  const absent = upOutcome({ ok: false, error: "couldn't run heelr" });

  assert.deepEqual(failed, {
    error: "The space is made, but heelr up failed: no template",
    notes: [],
  });
  assert.match(String(silent.error), /heelr exited 2$/);
  assert.match(String(absent.error), /couldn't run heelr$/);
  assert.match(
    String(upOutcome({ ok: true, code: 0, stdout: "x", stderr: "" }).error),
    /isn't JSON/,
  );
});

test("upOutcome has nothing to say when the drover started with its task", () => {
  const outcome = upOutcome(
    printed({
      started: true,
      task_sent: true,
      prompt: "go",
      prompt_sent: true,
      settings: [],
    }),
  );

  assert.deepEqual(outcome, { error: null, notes: [] });
  assert.deepEqual(
    upOutcome(printed({ task_sent: true, prompt: null, prompt_sent: false })),
    { error: null, notes: [] },
  );
});

test("upOutcome keeps what the engineer still has to read", () => {
  const outcome = upOutcome(
    printed({
      started: false,
      address: "t4",
      task_sent: false,
      reason: "It asked.",
      prompt: "go",
      prompt_sent: false,
      skills_fix: "install tdd",
      settings: ["news.days changed"],
    }),
  );

  assert.deepEqual(outcome.notes, [
    "The space already had a drover, in terminal t4.",
    "The drover has no task yet: answer it in terminal t4. It asked.",
    "The first request wasn't sent: type it in terminal t4.",
    "install tdd",
    "news.days changed",
  ]);
});

const demo = (/** @type {Partial<ReturnType<typeof demoForm>>} */ part) => ({
  ...demoForm(),
  ...part,
});

test("a demo starts on fake agents, and sends them only what they can take", () => {
  const changed = { "review.rounds": "5", "news.days": "1" };
  const sent = form({ playbook: "mine", debug: true, changed });
  const settings = [{ key: "review.rounds" }];
  const asked = { artifact: true, tasks: " One. \n\nTwo." };
  const both = ["--playbook=mine", "--debug"];

  const plain = demoArgs(demoForm(), form({}), []);
  const fake = demoArgs(demo(asked), sent, settings);
  const real = demoArgs(demo({ ...asked, fake: false }), sent, settings);
  const own = demoArgs(demo({ fake: false }), form({}), []);

  assert.deepEqual(plain, ["demo", "--json", "--fake"]);
  assert.deepEqual(fake, ["demo", "--json", ...both, "--fake"]);
  const told = ["--artifact", "--task=One.", "--task=Two."];
  const set = ["--set", "review.rounds=5"];
  assert.deepEqual(real, ["demo", "--json", ...both, ...told, ...set]);
  assert.deepEqual(own, ["demo", "--json"]);
});

test("demoAgents counts a drover, the reflector at the end, and a worker and the playbook's reviewers a task", () => {
  const one = demo({ fake: false, tasks: "One." });

  const fake = demoAgents(demo({ tasks: "" }), ["a", "b", "c"]);
  const real = demoAgents(one, ["a"]);

  assert.equal(fake.short, "Starts at least 10 fake agents");
  assert.match(
    fake.long,
    /each of 2 tasks a worker and 3 reviewers, .* no model/,
  );
  assert.equal(real.short, "Starts at least 4 real agents");
  assert.match(
    real.long,
    /each of 1 task a worker and 1 reviewer, .*allowance/,
  );
  assert.match(real.long, /and one that starts as the demo ends/);
  assert.match(demoAgents(one, undefined).short, /^heelr hasn't said/);
});

test("demoKnown lets no demo start while the form lacks an answer, and shows one that runs", () => {
  const runs = { ok: /** @type {const} */ (true), value: { line: "It runs" } };
  const none = { ...runs, value: null };
  const failed = { ok: /** @type {const} */ (false), error: "no answer" };

  assert.deepEqual(demoKnown(none, null), { running: null, error: null });
  assert.deepEqual(demoKnown(none, "x"), { running: undefined, error: "x" });
  assert.deepEqual(demoKnown(runs, "x"), { running: runs.value, error: null });
  assert.equal(demoKnown(failed, null).running, undefined);
  assert.equal(demoKnown(failed, "x").error, "no answer");
});

test("demoProblems stops a start with no task or a fourth, from real agents alone", () => {
  const block = (/** @type {string} */ tasks, fake = false) =>
    startBlock(demoProblems(form({}), demo({ fake, tasks }), null));

  assert.equal(block(" \n"), "Write a task");
  assert.equal(block("a\nb\n\nc"), null);
  assert.equal(
    block("a\nb\nc\nd"),
    "A demo takes 3 tasks at most, and this has 4",
  );
  assert.equal(block("", true), null);
});

test("a refused setting is nothing to fix with fake agents, and a refused playbook is", () => {
  const sections = (fake = false, section = "models") =>
    demoProblems(held(), demo({ fake }), { ...REFUSED, section }).map(
      (one) => one.section,
    );

  assert.deepEqual(sections(), ["models"]);
  assert.deepEqual(sections(true), []);
  assert.deepEqual(sections(true, "demo"), ["demo"]);
});

test("settings that can't be read stop a demo with real agents alone", () => {
  const real = demo({ fake: false });

  assert.equal(demoUnread("bad", real, null), "bad");
  assert.equal(demoUnread("bad", demoForm(), null), null);
  assert.equal(demoUnread("bad", real, { line: "It runs" }), null);
});

test("demoSettings has the engineer's models, and Heelr's own review settings", () => {
  const listed = [
    { key: "models.worker", value: "opus", default: "", set: true },
    { key: "models.drover", value: "", default: "", set: false },
    { key: "review.rounds", value: 5, default: 3, set: true },
    { key: "review.verifiers", value: 1 },
    { key: "review.colours", value: "green-red", default: "green-red" },
    { key: "news.days", value: 9, default: 7 },
  ].map((one) => ({ label: "", about: "", ...one }));

  const settings = demoSettings(listed);

  assert.deepEqual(
    settings.map((one) => [one.key, one.value, one.from]),
    [
      ["models.worker", "opus", "yours"],
      ["models.drover", "", "default"],
      ["review.rounds", 3, "default"],
      ["review.verifiers", 1, "default"],
    ],
  );
});

test("the Demo dialog greys its settings with fake agents, and Pull request always", () => {
  const off = (/** @type {boolean} */ fake) =>
    spaceSections(SETTINGS.slice(0, -1), {}, [], { fake }).map((one) => [
      one.id,
      one.off?.split(" ")[0] ?? null,
    ]);

  assert.deepEqual(off(true).slice(0, -1), [
    ["demo", null],
    ["general", "Fake"],
    ["review", "Fake"],
    ["models", "Fake"],
  ]);
  assert.ok(
    off(false)
      .slice(0, -1)
      .every(([, why]) => why === null),
  );
  assert.equal(spaceSections([], {}, []).at(-1)?.off, NOT_BUILT);
});

test("demoOutcome gives the space to show, or why the demo didn't start", () => {
  const started = demoOutcome(
    printed({ space: "heelr-demo-fake", task_sent: true }),
  );
  const waiting = demoOutcome(
    printed({ space: "heelr-demo", drover: "t2", task_sent: false }),
  );
  const failed = demoOutcome({
    ok: true,
    code: 1,
    stdout: "",
    stderr: "a demo already runs",
  });

  assert.deepEqual(started, {
    error: null,
    space: "heelr-demo-fake",
    notes: [],
  });
  assert.match(waiting.notes[0], /answer it in terminal t2/);
  assert.deepEqual(failed, {
    error: "a demo already runs",
    space: null,
    notes: [],
  });
});

// A dialog's buttons, the last of them greyed.
const BUTTONS = [
  { label: "Close", act: () => {} },
  { label: "Down", act: () => {} },
  { label: "Start", act: null },
];

const press = (key, more = {}, last = null, now = 5000) =>
  letterPress({ key, modifiers: {}, ...more }, last, now, BUTTONS)?.label ??
  null;

test("letterPress presses the button whose label starts with the key", () => {
  assert.equal(press("d"), "Down");
  assert.equal(press("c"), "Close");
  assert.equal(press("o"), null);
});

test("letterPress presses no greyed button, and none with a modifier held", () => {
  assert.equal(press("s"), null);
  for (const held of ["control", "alt", "platform", "shift"])
    assert.equal(press("d", { modifiers: { [held]: true } }), null, held);
  assert.equal(press("d", { modifiers: { control: false } }), "Down");
});

test("letterPress counts a held key once, also where the app doesn't say it's held", () => {
  const down = (key, ago) => ({ key, at: 5000 - ago });

  assert.equal(press("d", { is_held: true }), null);
  assert.equal(press("d", {}, down("d", HELD_MS - 1)), null);
  assert.equal(press("d", {}, down("d", HELD_MS)), "Down");
  assert.equal(press("d", {}, down("c", 1)), "Down");
});

test("titleOn names the machine a dialog acts on when it isn't this one", () => {
  assert.equal(titleOn("New Space", "wsl"), "New Space on wsl");
  assert.equal(titleOn("New Space", null), "New Space");
});

test("buttonSays names a button's key only while it can be pressed", () => {
  assert.deepEqual(buttonSays("Run again", true, null), {
    announced: "Run again, key R",
    tip: null,
  });
  assert.deepEqual(buttonSays("Run again", false, null), {
    announced: "Run again",
    tip: null,
  });
  assert.equal(buttonSays("Start", false, "Asking heelr").tip, "Asking heelr");
});

test("formKey starts on Ctrl or Cmd with Enter, and closes on Esc", () => {
  const key = (/** @type {string} */ name, modifiers = {}) =>
    formKey({ key: name, modifiers });

  assert.equal(key("escape"), "close");
  assert.equal(key("enter", { control: true }), "start");
  assert.equal(key("enter", { platform: true }), "start");
  assert.equal(key("enter"), null);
  assert.equal(key("s", { control: true }), null);
});

test("waitingNote says to close the dialog and answer, when an agent might ask", () => {
  assert.match(String(waitingNote("space", true)), /close this and answer/);
  assert.match(
    String(waitingNote("demo", false)),
    /Close this, and answer in the drover's terminal in space heelr-demo/,
  );
  assert.equal(waitingNote("demo", true), null);
});

const SPACES = [
  { id: "a", name: "api", folder: "/src/api", machine: null, active: false },
  { id: "h", name: "home", folder: "", machine: null, active: false },
  { id: "s", name: "shop", folder: "/src/shop/", machine: null, active: true },
  {
    id: "s2",
    name: "shop two",
    folder: "/src/shop",
    machine: null,
    active: false,
  },
  { id: "r", name: "far", folder: "/src/far", machine: "box", active: false },
];

test("openFolders lists each folder of the machine once, the shown space's first", () => {
  assert.deepEqual(openFolders(SPACES, null), [
    { folder: "/src/shop", name: "shop" },
    { folder: "/src/api", name: "api" },
  ]);
  assert.deepEqual(openFolders(SPACES, "box"), [
    { folder: "/src/far", name: "far" },
  ]);
});

test("openFolders leaves out a folder that's gone, for every space there", () => {
  const gone = new Set(["/src/shop", "/src/other"]);

  assert.deepEqual(openFolders(SPACES, null, gone), [
    { folder: "/src/api", name: "api" },
  ]);
});

test("folderGone is true only when git says the folder isn't there", () => {
  const says = (/** @type {string} */ why, code = 128) =>
    folderGone({
      code,
      stderr: `fatal: cannot change to '/src/shop': ${why}\n`,
    });

  assert.equal(says("No such file or directory"), true);
  assert.equal(says("Not a directory"), true);
  assert.equal(says("Permission denied"), false);
  assert.equal(says("No such file or directory", 1), false);
  assert.equal(folderGone({ code: 0, stderr: "" }), false);
  assert.equal(folderGone(null), false);
});

test("folderNote says whether Heelr runs a space in the folder, or a space is there", () => {
  const of = (/** @type {string} */ folder, /** @type {string[]} */ run) =>
    folderNote(folder, SPACES, null, run);

  assert.equal(of("/src/shop/", ["s2"]), "Heelr already works in this folder");
  assert.equal(of("/src/api", ["s2"]), "A space already works in this folder");
  assert.equal(of("/src/far", ["r"]), null);
  assert.equal(of("/src/new", []), null);
  assert.equal(of(" ", []), null);
});

test("a role's line follows what's picked for the role it takes its model from", () => {
  const changed = { "models.worker": "sonnet" };
  const note = (/** @type {string} */ key) =>
    modelNote(effective(SETTINGS, changed, key));

  assert.equal(note("models.reviewer"), "Same as Worker: Sonnet");
  assert.equal(note("models.verifier"), "Same as Reviewer: Sonnet");
  assert.equal(
    modelChoices(SETTINGS, changed, "models.reviewer")[0].label,
    "Same as Worker: Sonnet",
  );
});

test("shortPath keeps a long path's last parts, and its last whatever its length", () => {
  assert.equal(shortPath("/src/shop", 36), "/src/shop");
  assert.equal(
    shortPath("/home/ada/work/contoso/shop", 20),
    "…/work/contoso/shop",
  );
  assert.equal(shortPath("C:\\work\\contoso\\shop", 14), "…\\contoso\\shop");
  assert.equal(
    shortPath("/a/a-very-long-folder-name", 10),
    "…/a-very-long-folder-name",
  );
});

test("stationShown says it's checking until the signal shares something", () => {
  const waiting = stationShown(null);

  assert.equal(waiting.said, "Checking every space");
  assert.deepEqual(
    [waiting.counts, waiting.rows, waiting.errors],
    [[], [], []],
  );
});

test("stationShown keeps what the signal shared, with a capital on each error", () => {
  const shared = {
    counts: [{ id: "runs" }],
    rows: [
      { id: "sp1", error: "couldn't use the state file" },
      { id: "sp2", error: null },
    ],
    errors: ["couldn't ask heelr on wsl: no core"],
    said: null,
  };

  const drawn = stationShown(shared);

  assert.deepEqual(drawn, {
    ...shared,
    rows: [
      { id: "sp1", error: "Couldn't use the state file" },
      { id: "sp2", error: null },
    ],
    errors: ["Couldn't ask heelr on wsl: no core"],
  });
});

test("a pull request's keys are names the heelr mod reads, and its dialog is modal there", () => {
  assert.equal(PULL_ASK_KEY, heelr.PULL_ASK_KEY);
  assert.equal(PULLS_KEY, heelr.PULLS_KEY);
  assert.equal(isModal("pull"), true);
  assert.equal(heelr.overlay("pull").modal, true);
});

test("pullAsk is one key and no more than the link, for each way to write it", () => {
  for (const typed of [
    "https://github.com/Contoso/Site.js/pull/12",
    " https://github.com/Contoso/Site.js/pull/12/files?w=1#top\n",
    "\u0085https://github.com/Contoso/Site.js/pull/12\u0085",
    "https://github.com/Contoso/Site.js/pull/12?token=secret words",
  ])
    assert.deepEqual(pullAsk(typed), {
      link: "https://github.com/Contoso/Site.js/pull/12",
      key: "contoso/site.js#12",
    });
});

test("pullAsk is one key for a number with zeros before it, which heelr takes too", () => {
  const keyOf = (number) =>
    pullAsk(`https://github.com/contoso/site/pull/${number}`)?.key;

  assert.equal(keyOf("01"), "contoso/site#1");
  assert.equal(keyOf("1"), keyOf("01"));
  assert.equal(keyOf("100"), "contoso/site#100");
});

test("pullAsk is null for what holds no pull request's link, which the dialog then says", () => {
  for (const typed of [
    "",
    "a password",
    "github.com/contoso/site/pull/1",
    "https://github.com/contoso/site/issues/1",
    "https://github.com/contoso/site/pull/1 a password",
    "a password https://github.com/contoso/site/pull/1",
    "https://github.com/a password/site/pull/1",
  ])
    assert.equal(pullAsk(typed), null, typed);

  const { busy, error } = pullSays({}, NO_LINK);
  assert.equal(busy, false);
  assert.match(error ?? "", /^That isn't a link to a GitHub pull request/);
});

test("pullSays tells a link that's being read from one that failed, or wasn't asked for", () => {
  const states = { a: null, b: "not found" };

  assert.equal(pullSays(states, "a").busy, true);
  assert.equal(pullSays(states, "a").said.length, 1);
  assert.deepEqual(pullSays(states, "b"), {
    busy: false,
    error: "not found",
    said: [],
  });
  for (const none of [pullSays(states, null), pullSays(null, "a")])
    assert.deepEqual(none, { busy: false, error: null, said: [] });
});

test("keySections shows a pull request's keys in place of the review pane's", () => {
  const sections = keySections([
    ["e / r", "Edit or remove the marked comment"],
  ]);

  const [review, debug] = sections;
  assert.equal(review.mod, "heelr-review");
  assert.deepEqual(review.keys, [
    ["e / r", "Edit or remove the marked comment"],
  ]);
  assert.deepEqual(debug, keySections()[1]);
});

test("Help says a letter presses no button in Review a pull request, where it's typed", () => {
  const [, does] = KEYS.find(([name]) => name.startsWith("A button")) ?? [];

  assert.match(
    does ?? "",
    /but New Space, Review a pull request, and Demo's form/,
  );
});
