import assert from "node:assert/strict";
import { existsSync, readdirSync, readFileSync } from "node:fs";
import { test } from "node:test";

import {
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
  SIGNAL_KEY,
  SITE,
  WIDTH_SHARE,
  answerAtLeastAfter,
  answerOf,
  clockTime,
  dialogMachine,
  dialogSize,
  doctorLine,
  doctorRows,
  downArgs,
  downLead,
  downOutcome,
  downStart,
  keySections,
  menuRows,
  parseCommands,
  parseDoctor,
  rowDetail,
} from "./logic.js";
import * as heelr from "../heelr/logic.js";
import { KEYS as cleanKeys } from "../heelr-clean/logic.js";
import {
  KEYS as debugKeys,
  dialogSize as debugSize,
} from "../heelr-debug/logic.js";
import { KEYS as reviewKeys } from "../heelr-review/logic.js";
import { KEYS as settingsKeys } from "../heelr-settings/logic.js";
import { undeclared } from "../handled-keys.mjs";

test("MOD_KEYS is a copy of the keys each of Heelr's mods declares", () => {
  const own = {
    heelr: heelr.KEYS,
    "heelr-review": reviewKeys,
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

test("keySections lists only the mods that handle a key, each with a title", () => {
  const sections = keySections();

  assert.deepEqual(
    sections.map(({ mod }) => mod),
    ["heelr-review", "heelr-debug", "heelr-settings", "heelr-clean"],
  );
  assert.ok(sections.every(({ title, keys }) => title && keys.length > 0));
});

test("the shared keys and the row's height are copies of the heelr mod's", () => {
  assert.equal(SIGNAL_KEY, heelr.SIGNAL_KEY);
  assert.equal(MENU_HOVER_KEY, heelr.MENU_HOVER_KEY);
  assert.equal(MENU_OPEN_KEY, heelr.MENU_OPEN_KEY);
  assert.equal(OPEN_KEY, heelr.OPEN_KEY);
  assert.equal(MENU_ROW, heelr.MENU_ROW);
});

test("each dialog is sized as the panel's other dialog is, at the width the heelr mod opens it", () => {
  const sizes = (size) =>
    [
      [{ width: 1280, height: 800 }, 1],
      [{ width: 2560, height: 1440 }, 2],
      [{ width: 600, height: 1000 }, 1],
    ].map(([window, zoom]) => size(window, zoom));

  assert.deepEqual(sizes(dialogSize), sizes(debugSize));
  assert.equal(heelr.overlay("help").width, WIDTH_SHARE);
  assert.equal(dialogSize(undefined, 1).height, 640);
  assert.equal(
    dialogSize({ width: 600, height: 2000 }, 1).height,
    HEIGHT_FLOOR,
  );
});

test("the mod handles no key its KEYS leaves out", () => {
  const sources = ["main.js", "logic.js"].map((file) =>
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
    "couldn't ask heelr: error: unexpected argument '--all' found",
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
    rows.map((row) => [row.id, row.colour, row.fix]),
    [
      ["hc-found", "done", null],
      ["mods", "ansi3", "just install-mods"],
      ["layout", "blocked", "heelr dock"],
      ["demo", "dim", null],
      ["new", "dim", null],
    ],
  );
  assert.equal(rows[1].summary, "old mod");
  assert.equal(headline, "1 failed, 1 warning");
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
  assert.equal(doctorLine({ ...blank, error: "boom" }), "boom");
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

  assert.deepEqual(ended, { ended: "ended the watcher", error: null });
  assert.deepEqual(said, { ended: null, error: "error: locked" });
  assert.deepEqual(silent, { ended: null, error: "heelr exited 1" });
  assert.deepEqual(notRun, { ended: null, error: "couldn't run heelr: gone" });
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
