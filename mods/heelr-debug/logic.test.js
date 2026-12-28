import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

import {
  JSON_LINES,
  plainMarkdown,
  LIST_WIDTH,
  TEXT_LINES,
  dragWidth,
  fileTarget,
  listWidth,
  marked,
  parseSearch,
  searchArgs,
  searchDue,
  searchGroups,
  watcherHead,
  LOG_DRAWN,
  LOG_LINES,
  SCHEMA,
  SECTIONS,
  listRows,
  STATUS_SCHEMA,
  age,
  askArgs,
  candidates,
  current,
  dialogSize,
  fileView,
  frontMatter,
  jsonRuns,
  pageShown,
  sourceActs,
  sourceControl,
  sourceOnOpen,
  wrapActs,
  wrapControl,
  wrapKept,
  wrapLines,
  wrapPieces,
  wrapStored,
  rootCopy,
  JSON_PIECES,
  WIDTH_SHARE,
  WRAP_KEY,
  logSection,
  newsSection,
  parseFile,
  parseFiles,
  parseReport,
  parseState,
  rawArgs,
  records,
  reviewLine,
  runStatus,
  seatLine,
  showTerminal,
  addressWidth,
  sizeText,
  stateGroups,
  timeText,
  toggled,
  treeRows,
  watcherNote,
} from "./logic.js";
import { addressWidth as panelAddressWidth } from "../heelr/logic.js";
import { KEYS as declaredKeys } from "./logic.js";
import { undeclared } from "../handled-keys.mjs";

const MINUTE = 60000;

const report = (extra = {}) => ({
  schema: 1,
  space: "sp1",
  terminals: [],
  inbox: [],
  news: [],
  leftovers: 0,
  log: [],
  ...extra,
});

const seat = (address, extra = {}) => ({
  address,
  live: true,
  role: "worker",
  agent: "claude-code",
  status: "working",
  session: `session-${address}`,
  folder: `/work/${address}`,
  ...extra,
});

const run = (name, extra = {}) => ({
  name,
  terminal: seat("t2"),
  worktree: null,
  folder: null,
  progress: null,
  brief: null,
  done: null,
  review: null,
  ...extra,
});

const state = (extra = {}) => ({
  schema: 1,
  space: {
    id: "sp1",
    name: "heelr",
    folder: "/work/main",
    state: "/state/spaces/sp1",
    playbook: "/state/spaces/sp1/playbook.md",
    description: "Heelr's standard review",
    reviewers: ["security", "standards"],
    demo: null,
  },
  drover: seat("t1", { role: "drover", status: "idle" }),
  watcher: seat("t0", { role: "watch", status: null, agent: "heelr" }),
  watching: { started: null, last: null },
  runs: [],
  others: [],
  cleaning: { auto: false, briefs: [] },
  ...extra,
});

const group = (groups, id) => groups.find((one) => one.id === id);
const value = (one, label) =>
  one.lines.find((line) => line.label === label)?.value;

test("candidates tries PATH first, then the one that last started", () => {
  assert.deepEqual(candidates(undefined), ["heelr", ".local/bin/heelr"]);
  assert.deepEqual(candidates(".local/bin/heelr"), [
    ".local/bin/heelr",
    "heelr",
  ]);
  assert.deepEqual(candidates("rm"), ["heelr", ".local/bin/heelr"]);
});

test("askArgs asks for the space's status and its state", () => {
  const args = askArgs("sp1");

  assert.deepEqual(args, {
    status: ["status", "--json", "--space", "sp1"],
    state: ["state", "--json", "--space", "sp1"],
  });
});

test("the sections are the overview, the state's files, the news, and the log, in that order", () => {
  assert.deepEqual(
    SECTIONS.map((section) => [section.id, section.title, section.icon]),
    [
      ["state", "Overview", "mods/heelr-debug/state.svg"],
      ["raw", "State", "mods/heelr-debug/raw.svg"],
      ["news", "News", "mods/heelr-debug/news.svg"],
      ["logs", "Logs", "mods/heelr-debug/logs.svg"],
    ],
  );
});

test("listRows puts the state folder's tree straight under State", () => {
  const rows = listRows().map((row) =>
    "section" in row ? row.section.title : "tree",
  );

  assert.deepEqual(rows, ["Overview", "State", "tree", "News", "Logs"]);
});

test("current shows the section picked, or the first until one is", () => {
  assert.equal(current("news").id, "news");
  assert.equal(current(null).id, "state");
  assert.equal(current("gone").id, "state");
});

test("parseReport and parseState read the schema each mod reads", () => {
  const status = parseReport(JSON.stringify(report()));
  const shown = parseState(JSON.stringify(state()));

  assert.equal(STATUS_SCHEMA, 1);
  assert.equal(SCHEMA, 1);
  assert.equal(status.ok, true);
  assert.equal(status.report.space, "sp1");
  assert.equal(shown.ok, true);
  assert.equal(shown.state.space.id, "sp1");
});

test("parseReport and parseState refuse another schema, and say which", () => {
  const status = parseReport(JSON.stringify(report({ schema: 2 })));
  const shown = parseState(JSON.stringify(state({ schema: 3 })));

  assert.deepEqual(status, {
    ok: false,
    error: "this mod reads status schema 1, and heelr printed schema 2",
  });
  assert.deepEqual(shown, {
    ok: false,
    error: "this mod reads state schema 1, and heelr printed schema 3",
  });
});

test("parseState refuses what isn't JSON", () => {
  const result = parseState("oops");

  assert.deepEqual(result, {
    ok: false,
    error: "heelr printed something that isn't JSON",
  });
});

test("age says how long ago, in the panel's words", () => {
  const now = 3 * 24 * 60 * MINUTE;

  const ages = [0, 5, 180, 2 * 24 * 60].map((minutes) =>
    age(now - minutes * MINUTE, now),
  );

  assert.deepEqual(ages, ["now", "5 min", "3 h", "2 d"]);
  assert.equal(age(null, now), "");
  assert.equal(age(now + MINUTE, now), "now");
});

test("newsSection says which run, what happened in heelr's words, how long ago, and how", () => {
  const news = [
    {
      at: 0,
      kind: "failed",
      label: "failed",
      run: "fix-anchors",
      address: "t2",
      detail: "exited with code 3",
    },
  ];

  const section = newsSection(report({ news }), 2 * MINUTE);

  assert.deepEqual(section, {
    rows: [
      {
        address: "t2",
        live: false,
        label: "failed",
        colour: "blocked",
        who: "fix-anchors",
        age: "2 min",
        detail: "exited with code 3",
      },
    ],
    note: "",
  });
});

test("newsSection says which news names a terminal that is still there", () => {
  const news = [
    { at: 0, kind: "ready", label: "ready", run: "fix", address: "t2" },
    { at: 0, kind: "failed", label: "failed", run: "old", address: "t9" },
  ];
  const terminals = [{ address: "t2" }];

  const section = newsSection(report({ news, terminals }), 0);

  assert.deepEqual(
    section.rows.map((row) => [row.address, row.live]),
    [
      ["t2", true],
      ["t9", false],
    ],
  );
});

test("newsSection gives each kind of news the panel's colour", () => {
  const kinds = [
    "ready",
    "turn-ended",
    "needs-you",
    "failed",
    "working-again",
    "reviewing",
    "review-stopped",
    "confirmed-late",
    "unsettled",
    "approved",
    "changes-requested",
    "work-sent",
    "done",
  ];
  const news = kinds.map((kind) => ({ at: 0, kind, label: kind, run: "a" }));

  const section = newsSection(report({ news }), 0);

  assert.deepEqual(
    section.rows.map((row) => row.colour),
    [
      "done",
      "idle",
      "blocked",
      "blocked",
      "working",
      "working",
      "blocked",
      "blocked",
      "blocked",
      "done",
      "working",
      "working",
      "done",
    ],
  );
});

test("newsSection shows a kind it doesn't know dimmed, by heelr's words or its name", () => {
  const news = [
    { at: 0, kind: "reviewed", label: "was reviewed", run: "a", address: "t2" },
    { at: 0, kind: "reviewed", address: "t3" },
  ];

  const [worded, named] = newsSection(report({ news }), 0).rows;

  assert.equal(worded.label, "was reviewed");
  assert.equal(worded.colour, "dim");
  assert.equal(named.label, "reviewed");
  assert.equal(named.who, "");
  assert.equal(named.detail, "");
});

test("newsSection says so when there's no news, or heelr is too old to say", () => {
  const none = newsSection(report(), 0);
  const old = newsSection({ ...report(), news: undefined }, 0);

  assert.deepEqual(none, { rows: [], note: "No recent news" });
  assert.deepEqual(old, none);
});

test("showTerminal focuses a terminal that has a pane, and peeks at one that has none", () => {
  const panes = [
    { terminal: null },
    { terminal: "t2" },
    { terminal: "wsl/t4" },
  ];

  const shown = showTerminal("t2", panes);
  const hidden = showTerminal("t3", panes);
  const away = showTerminal("t4", panes, "wsl");
  const awayHidden = showTerminal("t3", panes, "wsl");

  assert.deepEqual(shown, { name: "pane.focus", args: { terminal: "t2" } });
  assert.deepEqual(hidden, { name: "terminal.peek", args: { terminal: "t3" } });
  assert.deepEqual(away, { name: "pane.focus", args: { terminal: "wsl/t4" } });
  assert.deepEqual(awayHidden, {
    name: "terminal.peek",
    args: { terminal: "wsl/t3" },
  });
});

test("addressWidth draws an address as wide as the panel does, at each size the dialog uses", () => {
  const sizes = [12.5, 13];

  const widths = sizes.map(addressWidth);

  assert.deepEqual(widths, [38, 40]);
  assert.deepEqual(widths, sizes.map(panelAddressWidth));
});

const wrote = (at, text = `line ${at}`) => ({ at, text });

test("logSection gives each thing the watcher wrote its age and its lines, in heelr's order", () => {
  const log = [
    wrote(5 * MINUTE, "`clean.auto` is on: space sp1: removed\n  1 run"),
    wrote(0, "watching space sp1"),
  ];

  const section = logSection(report({ log }), 5 * MINUTE);

  assert.deepEqual(section, {
    rows: [
      {
        age: "now",
        lines: ["`clean.auto` is on: space sp1: removed", "  1 run"],
      },
      { age: "5 min", lines: ["watching space sp1"] },
    ],
    note: "",
  });
});

test("logSection draws no more than its cap, and keeps the newest", () => {
  const log = Array.from({ length: LOG_DRAWN + 5 }, (_, n) => wrote(n));

  const section = logSection(report({ log }), 0);

  assert.equal(section.rows.length, LOG_DRAWN);
  assert.deepEqual(section.rows[0].lines, ["line 0"]);
  assert.deepEqual(section.rows.at(-1).lines, [`line ${LOG_DRAWN - 1}`]);
});

test("logSection cuts a thing of many lines, and says how many it left out", () => {
  const lines = Array.from({ length: LOG_LINES + 3 }, (_, n) => `l${n}`);
  const exact = lines.slice(0, LOG_LINES);
  const one = lines.slice(0, LOG_LINES + 1);
  const log = [
    wrote(1, lines.join("\n")),
    wrote(2, exact.join("\n")),
    wrote(3, one.join("\n")),
  ];

  const section = logSection(report({ log }), 0);

  assert.deepEqual(section.rows[0].lines, [...exact, "and 3 more"]);
  assert.deepEqual(section.rows[1].lines, exact);
  assert.deepEqual(section.rows[2].lines, [...exact, "and 1 more"]);
});

test("logSection says so when the watcher wrote nothing, or heelr is too old to say", () => {
  const none = logSection(report(), 0);
  const old = logSection({ ...report(), log: undefined }, 0);
  const odd = logSection(report({ log: [{ at: 1 }] }), MINUTE);

  assert.deepEqual(none, { rows: [], note: "The watcher has written nothing" });
  assert.deepEqual(old, none);
  assert.deepEqual(odd.rows, [{ age: "now", lines: [""] }]);
});

test("seatLine says where a terminal is and what it reports, or that it's gone", () => {
  assert.equal(seatLine(seat("t2")), "t2, working");
  assert.equal(seatLine(seat("t0", { status: null })), "t0, live");
  assert.equal(seatLine(seat("t9", { live: false })), "t9, gone");
  assert.equal(
    seatLine(seat(null, { live: false, address: null })),
    "no address, gone",
  );
  assert.equal(seatLine(null), "none");
});

test("runStatus gives what the worker last reported, and whether it's delivered or done", () => {
  const progress = { run: "a", at: 0, text: "half way", done: 50 };

  const working = runStatus(run("a", { progress }), 0);
  const plain = runStatus(
    run("a", { progress: { ...progress, done: null } }),
    0,
  );
  const delivered = runStatus(
    run("a", { progress: { ...progress, ready: true } }),
    0,
  );
  const done = runStatus(run("a", { progress, done: 0 }), 3 * MINUTE);
  const nothing = runStatus(run("a"), 0);

  assert.equal(working, "50% half way");
  assert.equal(plain, "half way");
  assert.equal(delivered, "delivered: 50% half way");
  assert.equal(done, "done 3 min ago: 50% half way");
  assert.equal(nothing, "none");
});

test("reviewLine counts the rounds and names the latest", () => {
  const round = (n, at) => ({
    n,
    at,
    base: "0123456789abcdef",
    snapshot: `fedcba987654321${n}`,
  });
  const one = run("a", {
    review: { worktree: "a", rounds: [round(1, 0)] },
  });
  const two = run("a", {
    review: { worktree: "a", rounds: [round(1, 0), round(2, MINUTE)] },
  });

  assert.equal(
    reviewLine(one, 2 * MINUTE),
    "1 round, the latest 2 min ago, 0123456 to fedcba9",
  );
  assert.equal(
    reviewLine(two, 2 * MINUTE),
    "2 rounds, the latest 1 min ago, 0123456 to fedcba9",
  );
  assert.equal(reviewLine(run("a"), 0), "none");
  assert.equal(
    reviewLine(run("a", { review: { worktree: "a", rounds: [] } }), 0),
    "none",
  );
});

test("stateGroups groups the space, the drover, the watcher, the inbox, and cleaning up", () => {
  const groups = stateGroups(state(), report({ leftovers: 2 }), 0);

  assert.deepEqual(
    groups.map((one) => one.title),
    ["Space", "Drover", "Watcher", "Runs", "Inbox", "Cleaning up"],
  );
  const space = group(groups, "space");
  assert.equal(value(space, "Id"), "sp1");
  assert.equal(value(space, "Name"), "heelr");
  assert.equal(value(space, "Folder"), "/work/main");
  assert.equal(value(space, "State"), "/state/spaces/sp1");
  assert.equal(value(space, "Playbook"), "/state/spaces/sp1/playbook.md");
  assert.equal(value(space, "About"), "Heelr's standard review");
  assert.equal(value(space, "Reviewers"), "security, standards");
  assert.equal(value(space, "Demo"), undefined);
  assert.deepEqual(group(groups, "drover").lines, [
    { label: "Terminal", value: "t1, idle" },
    { label: "Agent", value: "claude-code" },
    { label: "Session", value: "session-t1" },
    { label: "Folder", value: "/work/t1" },
  ]);
  assert.equal(value(group(groups, "runs"), "Runs"), "none");
  assert.equal(value(group(groups, "inbox"), "Waiting"), "none");
  assert.deepEqual(group(groups, "cleaning").lines, [
    { label: "clean.auto", value: "off" },
    { label: "To clean up", value: "2" },
    { label: "Briefs kept", value: "none" },
  ]);
});

test("stateGroups gives each run a group of its own", () => {
  const worktree = {
    run: "fix",
    at: 0,
    repository: "/repo",
    folder: "/work/fix",
    branch: "fix",
    commit: "abcdef0123",
  };
  const fix = run("fix", {
    worktree,
    folder: "/work/fix",
    brief: "/state/spaces/sp1/briefs/fix.md",
  });

  const groups = stateGroups(state({ runs: [fix] }), report(), 0);

  assert.equal(group(groups, "runs"), undefined);
  assert.deepEqual(group(groups, "run-fix"), {
    id: "run-fix",
    title: "Run fix",
    lines: [
      { label: "Terminal", value: "t2, working" },
      { label: "Session", value: "session-t2" },
      { label: "Worktree", value: "/work/fix on fix, from abcdef0" },
      { label: "Folder", value: "/work/fix" },
      { label: "Status", value: "none" },
      { label: "Brief", value: "/state/spaces/sp1/briefs/fix.md" },
      { label: "Review", value: "none" },
    ],
  });
});

test("stateGroups says none for what a run doesn't have", () => {
  const gone = run("gone", { terminal: null });

  const lines = group(
    stateGroups(state({ runs: [gone] }), null, 0),
    "run-gone",
  ).lines;

  assert.equal(value({ lines }, "Terminal"), "none");
  assert.equal(value({ lines }, "Session"), "none");
  assert.equal(value({ lines }, "Worktree"), "none");
});

test("stateGroups lists the other terminals, a demo, and a space with no drover", () => {
  const others = [
    seat("t4", {
      role: "reviewer",
      reviewer: "security",
      reviewer_title: "security reviewer",
    }),
    seat("t5", {
      role: "reviewer",
      reviewer: "spec",
      reviewer_title: "`spec` reviewer",
    }),
    seat("t6", { role: "verifier", reviewer: null, reviewer_title: null }),
  ];
  const shown = state({
    others,
    drover: null,
    watcher: null,
    space: { ...state().space, demo: "/state/demo", name: null },
  });

  const groups = stateGroups(shown, report(), 0);

  assert.deepEqual(group(groups, "others").lines, [
    { label: "security reviewer", value: "t4, working" },
    { label: "`spec` reviewer", value: "t5, working" },
    { label: "verifier", value: "t6, working" },
  ]);
  assert.equal(value(group(groups, "space"), "Demo"), "/state/demo");
  assert.equal(value(group(groups, "space"), "Name"), "none");
  assert.deepEqual(group(groups, "drover").lines, [
    { label: "Terminal", value: "none" },
  ]);
});

test("stateGroups takes the inbox and what to clean up from the status", () => {
  const inbox = [
    {
      why: "ready",
      label: "ready",
      run: "fix",
      role: "worker",
      address: "t2",
      detail: null,
    },
    {
      why: "needs-you",
      label: "needs you",
      run: null,
      role: "drover",
      address: "t1",
      detail: "permission",
    },
  ];
  const shown = state({ cleaning: { auto: true, briefs: ["a", "b"] } });

  const groups = stateGroups(shown, report({ inbox }), 0);
  const unknown = stateGroups(shown, null, 0);

  assert.deepEqual(group(groups, "inbox").lines, [
    { label: "ready", value: "fix, t2" },
    { label: "needs you", value: "drover, t1, permission" },
  ]);
  assert.equal(value(group(groups, "cleaning"), "clean.auto"), "on");
  assert.equal(value(group(groups, "cleaning"), "Briefs kept"), "a, b");
  assert.equal(value(group(unknown, "inbox"), "Waiting"), "heelr didn't say");
  assert.equal(
    value(group(unknown, "cleaning"), "To clean up"),
    "heelr didn't say",
  );
});

/**
 * The dialog's width and height in window pixels, rounded.
 * @param {number} width
 * @param {number} height
 * @param {number} zoom
 */
function dialogIn(width, height, zoom) {
  const size = dialogSize({ width, height }, zoom);
  return [Math.round(size.width * zoom), Math.round(size.height * zoom)];
}

test("mod.json gives the width dialogSize works from, and leaves the height to the mod", () => {
  const { overlay } = JSON.parse(
    readFileSync(new URL("./mod.json", import.meta.url), "utf8"),
  );

  assert.equal(overlay.width, WIDTH_SHARE);
  assert.equal(overlay.height, undefined);
});

test("dialogSize is 80% of a landscape window each way", () => {
  assert.deepEqual(dialogIn(1920, 1080, 1), [1536, 864]);
  assert.deepEqual(dialogIn(2560, 1440, 1), [2048, 1152]);
});

test("dialogSize is no taller than 4:3 in a tall or a square window", () => {
  assert.deepEqual(dialogIn(1476, 2100, 1), [1181, 886]);
  assert.deepEqual(dialogIn(1200, 1200, 1), [960, 720]);
});

test("dialogSize keeps a floor of 480 in a narrow window", () => {
  assert.deepEqual(dialogIn(600, 1200, 1), [480, 480]);
});

test("dialogSize never passes 80% of a short window's height for the floor", () => {
  assert.deepEqual(dialogIn(600, 400, 1), [480, 320]);
  assert.deepEqual(dialogIn(1280, 300, 1), [1024, 240]);
});

test("dialogSize keeps its shape at a zoom, and its floor grows with it", () => {
  assert.deepEqual(dialogIn(1476, 2100, 0.5), [1181, 886]);
  assert.deepEqual(dialogIn(1476, 2100, 2), [1181, 960]);
  assert.deepEqual(dialogIn(1920, 1080, 2), [1536, 864]);
});

test("dialogSize is compact in a window under 700 wide in the app's own pixels", () => {
  assert.equal(dialogSize({ width: 699, height: 800 }, 1).compact, true);
  assert.equal(dialogSize({ width: 700, height: 800 }, 1).compact, false);
  assert.equal(dialogSize({ width: 1399, height: 800 }, 2).compact, true);
  assert.equal(dialogSize({ width: 1400, height: 800 }, 2).compact, false);
});

test("dialogSize takes a common window when there's none to measure", () => {
  assert.deepEqual(dialogSize(undefined, 1), {
    width: 1024,
    height: 640,
    compact: false,
  });
});

test("rawArgs lists the state folder, or prints one file of it", () => {
  assert.deepEqual(rawArgs("sp1", null), [
    "state",
    "--files",
    "--json",
    "--space",
    "sp1",
  ]);
  assert.deepEqual(rawArgs("sp1", "briefs/a.md"), [
    "state",
    "--file",
    "briefs/a.md",
    "--json",
    "--space",
    "sp1",
  ]);
});

test("parseFiles and parseFile read the state schema, and refuse another", () => {
  const files = parseFiles(JSON.stringify({ schema: 1, entries: [] }));
  const file = parseFile(JSON.stringify({ schema: 1, path: "a.md" }));
  const old = parseFile(JSON.stringify({ schema: 2 }));

  assert.equal(files.ok, true);
  assert.deepEqual(files.files.entries, []);
  assert.equal(file.ok, true);
  assert.equal(file.file.path, "a.md");
  assert.deepEqual(old, {
    ok: false,
    error: "this mod reads state schema 1, and heelr printed schema 2",
  });
});

const entry = (path, kind = "file", children = []) => ({
  name: path.split("/").at(-1),
  path,
  kind,
  size: 0,
  children,
});

test("treeRows shows a closed folder alone, and an open one with what it holds", () => {
  const tree = [
    entry("briefs", "folder", [
      entry("briefs/old", "folder", [entry("briefs/old/x.md")]),
      entry("briefs/a.md"),
    ]),
    entry("news.jsonl"),
  ];

  const closed = treeRows(tree, new Set());
  const open = treeRows(tree, new Set(["briefs"]));
  const deep = treeRows(tree, new Set(["briefs", "briefs/old"]));

  assert.deepEqual(
    closed.map((row) => [row.path, row.depth, row.open]),
    [
      ["briefs", 0, false],
      ["news.jsonl", 0, false],
    ],
  );
  assert.deepEqual(
    open.map((row) => [row.path, row.depth, row.open]),
    [
      ["briefs", 0, true],
      ["briefs/old", 1, false],
      ["briefs/a.md", 1, false],
      ["news.jsonl", 0, false],
    ],
  );
  assert.deepEqual(
    deep.map((row) => row.path),
    ["briefs", "briefs/old", "briefs/old/x.md", "briefs/a.md", "news.jsonl"],
  );
  assert.equal(deep[2].depth, 2);
  assert.equal(deep[2].name, "x.md");
  assert.equal(deep[2].kind, "file");
});

test("treeRows doesn't open a file that shares an open folder's path", () => {
  const rows = treeRows([entry("a.md")], new Set(["a.md"]));

  assert.equal(rows[0].open, false);
});

test("toggled opens what's closed and closes what's open, and leaves the set it was given", () => {
  const before = new Set(["a"]);

  const opened = toggled(before, "b");
  const closed = toggled(before, "a");

  assert.deepEqual([...opened].sort(), ["a", "b"]);
  assert.deepEqual([...closed], []);
  assert.deepEqual([...before], ["a"]);
});

test("sizeText words a size as heelr does", () => {
  assert.equal(sizeText(812), "812 B");
  assert.equal(sizeText(1024), "1 KiB");
  assert.equal(sizeText(256 * 1024), "256 KiB");
  assert.equal(sizeText(1024 * 1024 - 1), "1023 KiB");
  assert.equal(sizeText(1024 * 1024), "1.0 MiB");
  assert.equal(sizeText(1.25 * 1024 * 1024), "1.2 MiB");
});

test("frontMatter splits off the lines between the first two rules", () => {
  const split = frontMatter(
    "---\ndescription: x\nreviewers: a\n---\n\n# Title\n",
  );
  const none = frontMatter("# Title\n---\n");
  const open = frontMatter("---\ndescription: x\n");

  assert.deepEqual(split, {
    front: "description: x\nreviewers: a",
    body: "# Title\n",
  });
  assert.deepEqual(none, { front: null, body: "# Title\n---\n" });
  assert.deepEqual(open, { front: null, body: "---\ndescription: x\n" });
});

test("timeText gives a time in UTC to the second, and nothing for no time", () => {
  assert.equal(
    timeText(Date.UTC(2026, 11, 9, 10, 41, 5, 900)),
    "2026-12-09 10:41:05",
  );
  assert.equal(timeText(undefined), "");
  assert.equal(timeText("1"), "");
  assert.equal(timeText(Number.NaN), "");
});

test("records lists a log the newest first, each with its time, kind, and fields", () => {
  const log = [
    JSON.stringify({ at: 0, kind: "done", run: "fix", detail: null }),
    JSON.stringify({ at: 60000, text: "watching", n: 2 }),
  ].join("\n");

  const rows = records(log);

  assert.deepEqual(rows[0], {
    key: "record-1",
    bad: false,
    time: "1970-01-01 00:01:00",
    kind: "round 2",
    text: log.split("\n")[1],
    fields: [
      { name: "at", value: "60000" },
      { name: "text", value: "watching" },
      { name: "n", value: "2" },
    ],
  });
  assert.equal(rows[1].kind, "done");
  assert.deepEqual(rows[1].fields.at(-1), { name: "detail", value: "null" });
});

test("records names a record's kind by kind, why, role, round, then run", () => {
  const kinds = [
    { kind: "ready", why: "x", role: "y", n: 1, run: "r" },
    { why: "needs-you", role: "y", n: 1, run: "r" },
    { kind: "", role: "worker", n: 1, run: "r" },
    { n: 3, run: "r" },
    { run: "fix" },
    { run: "", at: 1 },
  ].map((record) => records(JSON.stringify(record))[0].kind);

  assert.deepEqual(kinds, [
    "ready",
    "needs-you",
    "worker",
    "round 3",
    "fix",
    "record",
  ]);
});

test("records leads a reviewer's record with which reviewer it is", () => {
  const kinds = [
    { role: "reviewer", reviewer: "security", round: 1 },
    { role: "reviewer", reviewer: "spec", round: 1 },
    { role: "reviewer", round: 1 },
    { role: "security", round: 1 },
    { role: "worker", reviewer: "security" },
  ].map((record) => records(JSON.stringify(record))[0].kind);

  assert.deepEqual(kinds, [
    "security",
    "spec",
    "reviewer",
    "security",
    "worker",
  ]);
});

test("records marks a line that isn't a JSON object, and skips blank lines", () => {
  const rows = records('{"a":1}\n\nnot json\n[1]\n"text"\n');

  assert.deepEqual(
    rows.map((row) => [row.bad, row.text]),
    [
      [true, '"text"'],
      [true, "[1]"],
      [true, "not json"],
      [false, '{"a":1}'],
    ],
  );
  assert.deepEqual(rows[0].fields, []);
});

test("jsonRuns tells keys from strings, and colours numbers, literals, and punctuation", () => {
  const runs = jsonRuns('  "a\\"b": [-1.5e3, true, null, "x"],');

  assert.deepEqual(runs, [
    { text: "  ", kind: "space" },
    { text: '"a\\"b"', kind: "key" },
    { text: ":", kind: "punctuation" },
    { text: " ", kind: "space" },
    { text: "[", kind: "punctuation" },
    { text: "-1.5e3", kind: "number" },
    { text: ",", kind: "punctuation" },
    { text: " ", kind: "space" },
    { text: "true", kind: "literal" },
    { text: ",", kind: "punctuation" },
    { text: " ", kind: "space" },
    { text: "null", kind: "literal" },
    { text: ",", kind: "punctuation" },
    { text: " ", kind: "space" },
    { text: '"x"', kind: "string" },
    { text: "]", kind: "punctuation" },
    { text: ",", kind: "punctuation" },
  ]);
});

const opened = (kind, text, extra = {}) => ({
  schema: 1,
  path: "f",
  kind,
  size: text.length,
  text,
  cut: null,
  ...extra,
});

test("fileView splits a Markdown file's front matter from its body", () => {
  const view = fileView(opened("markdown", "---\na: 1\n---\n# T"));

  assert.deepEqual(view, {
    path: "f",
    kind: "markdown",
    front: "a: 1",
    body: "# T",
    note: "",
  });
});

test("fileView reads a log's records, and says what part of it heelr cut", () => {
  const view = fileView(
    opened("jsonl", '{"kind":"done"}', {
      cut: "the last 500 records of 2.1 MiB",
    }),
  );

  assert.equal(view.note, "Shows the last 500 records of 2.1 MiB.");
  assert.equal(view.records.length, 1);
  assert.equal(view.records[0].kind, "done");
});

test("fileView indents JSON and colours it, line by line", () => {
  const view = fileView(opened("json", '{"a":[1]}'));

  assert.equal(view.kind, "json");
  assert.deepEqual(view.wrapped, [
    { indent: "", pieces: [{ text: "{", kind: "punctuation" }] },
    {
      indent: "  ",
      pieces: [
        { text: '"a"', kind: "key" },
        { text: ": ", kind: "punctuation" },
        { text: "[", kind: "punctuation" },
      ],
    },
    { indent: "    ", pieces: [{ text: "1", kind: "number" }] },
    { indent: "  ", pieces: [{ text: "]", kind: "punctuation" }] },
    { indent: "", pieces: [{ text: "}", kind: "punctuation" }] },
  ]);
  assert.deepEqual(
    view.lines.map((runs) => runs.map((one) => one.text).join("")),
    ["{", '  "a": [', "    1", "  ]", "}"],
  );
  assert.equal(view.note, "");
});

test("fileView colours no more than JSON_LINES lines of JSON, and says so", () => {
  const many = JSON.stringify(
    Array.from({ length: JSON_LINES + 10 }, (_, n) => n),
  );

  const view = fileView(opened("json", many));

  assert.equal(view.lines.length, JSON_LINES);
  assert.equal(
    view.note,
    `Colours the first ${JSON_LINES} of ${JSON_LINES + 12} lines.`,
  );
});

test("fileView shows a .json file that isn't JSON as text, and says so", () => {
  const view = fileView(opened("json", "{oops"));

  assert.deepEqual(view, {
    path: "f",
    kind: "text",
    text: "{oops",
    rows: ["{oops"],
    rest: false,
    note: "It isn't JSON, so it's shown as text.",
  });
});

test("fileView shows any other file as text, and a binary one by its size", () => {
  const text = fileView(
    opened("text", "security", { cut: "the first 256 KiB of 1.2 MiB" }),
  );
  const binary = fileView(opened("binary", "", { size: 2048 }));

  assert.deepEqual(text, {
    path: "f",
    kind: "text",
    text: "security",
    rows: ["security"],
    rest: false,
    note: "Shows the first 256 KiB of 1.2 MiB.",
  });
  assert.deepEqual(binary, {
    path: "f",
    kind: "binary",
    note: "A binary file of 2 KiB.",
  });
});

test("fileView keeps an HTML file's kind, with its lines for its source", () => {
  const page = fileView(opened("html", "<h1>Runs</h1>\n<p>alpha</p>"));

  assert.deepEqual(page, {
    path: "f",
    kind: "html",
    text: "<h1>Runs</h1>\n<p>alpha</p>",
    rows: ["<h1>Runs</h1>", "<p>alpha</p>"],
    rest: false,
    note: "",
  });
});

test("fileView draws a long text file's first lines one by one, then the rest as one", () => {
  const lines = Array.from({ length: TEXT_LINES + 2 }, (_, at) => `l${at}`);

  const view = fileView(opened("text", lines.join("\n")));

  assert.equal(view.rows.length, TEXT_LINES + 1);
  assert.equal(view.rows[TEXT_LINES - 1], `l${TEXT_LINES - 1}`);
  assert.equal(view.rows[TEXT_LINES], `l${TEXT_LINES}\nl${TEXT_LINES + 1}`);
  assert.equal(view.rest, true);
  const whole = fileView(opened("text", lines.slice(0, TEXT_LINES).join("\n")));
  assert.equal(whole.rest, false);
  assert.equal(whole.rows.length, TEXT_LINES);
});

test("listWidth reads the stored width, keeps it in bounds, and starts at 190", () => {
  assert.equal(listWidth(null), LIST_WIDTH.first);
  assert.equal(listWidth("oops"), 190);
  assert.equal(listWidth("250.4"), 250);
  assert.equal(listWidth("250.6"), 251);
  assert.equal(listWidth("20"), LIST_WIDTH.least);
  assert.equal(listWidth("9000"), LIST_WIDTH.most);
  assert.deepEqual(LIST_WIDTH, { least: 140, most: 360, first: 190 });
});

test("wrapStored wraps unless the storage holds off, which wrapKept writes", () => {
  assert.equal(wrapStored(null), true);
  assert.equal(wrapStored("oops"), true);
  assert.equal(wrapStored("on"), true);
  assert.equal(wrapStored("off"), false);
  assert.equal(wrapKept(true), "on");
  assert.equal(wrapKept(false), "off");
  assert.equal(wrapStored(wrapKept(false)), false);
  assert.equal(WRAP_KEY, "wrap");
});

test("wrapActs is true for the kinds drawn a line at a time", () => {
  assert.equal(wrapActs("json", false), true);
  assert.equal(wrapActs("text", false), true);
  assert.equal(wrapActs("markdown", false), false);
  assert.equal(wrapActs("jsonl", false), false);
  assert.equal(wrapActs("binary", false), false);
});

test("wrapActs acts on a page's source, and not on the page rendered", () => {
  assert.equal(wrapActs("html", true), true);
  assert.equal(wrapActs("html", false), false);
});

test("pageShown renders an HTML file until the engineer asks for its source", () => {
  assert.equal(pageShown("html", false), true);
  assert.equal(pageShown("html", true), false);
  assert.equal(pageShown("text", false), false);
  assert.equal(pageShown("markdown", false), false);
});

test("sourceActs shows the source control for an HTML file alone", () => {
  assert.equal(sourceActs("html"), true);
  assert.equal(sourceActs("text"), false);
  assert.equal(sourceActs("markdown"), false);
});

test("sourceOnOpen opens a file on its source when a match names a line", () => {
  assert.equal(sourceOnOpen({ line: 3 }), true);
  assert.equal(sourceOnOpen({ line: null }), false);
  assert.equal(sourceOnOpen({}), false);
  assert.equal(sourceOnOpen(null), false);
});

test("sourceControl ticks its label while the source shows, and says what a click does", () => {
  assert.deepEqual(sourceControl(true), {
    label: "Show source",
    ticked: true,
    tooltip: "Shows the page's HTML. Click to show the page rendered",
  });
  assert.deepEqual(sourceControl(false), {
    label: "Show source",
    ticked: false,
    tooltip:
      "Shows the page rendered, without its styles or scripts. Click to show its HTML",
  });
});

test("wrapControl ticks its label while lines wrap, and says what a click does", () => {
  assert.deepEqual(wrapControl(true), {
    label: "Wrap lines",
    ticked: true,
    tooltip:
      "Lines wrap. Click to draw each on one line, and scroll sideways to read a long one",
  });
  assert.deepEqual(wrapControl(false), {
    label: "Wrap lines",
    ticked: false,
    tooltip: "Lines don't wrap. Click to wrap each long line",
  });
});

test("wrapPieces takes the indent off a line, and cuts the rest by word", () => {
  const runs = jsonRuns('    "detail": "asked  the drover, twice",');

  const line = wrapPieces(runs, Infinity);

  assert.equal(line.indent, "    ");
  assert.deepEqual(line.pieces, [
    { text: '"detail"', kind: "key" },
    { text: ": ", kind: "punctuation" },
    { text: '"asked  ', kind: "string" },
    { text: "the ", kind: "string" },
    { text: "drover, ", kind: "string" },
    { text: 'twice"', kind: "string" },
    { text: ",", kind: "punctuation" },
  ]);
});

test("wrapPieces keeps every character of the line, in order", () => {
  const text = '  "a b": [1, "c  d e", true]';

  const line = wrapPieces(jsonRuns(text), Infinity);

  assert.equal(line.indent + line.pieces.map((one) => one.text).join(""), text);
});

test("wrapPieces keeps a run whole when it has no room to cut by word", () => {
  const runs = jsonRuns('  "detail": "asked the drover"');

  const line = wrapPieces(runs, 0);

  assert.equal(line.indent, "  ");
  assert.deepEqual(line.pieces, [
    { text: '"detail"', kind: "key" },
    { text: ": ", kind: "punctuation" },
    { text: '"asked the drover"', kind: "string" },
  ]);
});

test("wrapPieces gives a line that starts at the left edge no indent", () => {
  const line = wrapPieces(jsonRuns('"a b"'), Infinity);

  assert.equal(line.indent, "");
  assert.deepEqual(line.pieces, [
    { text: '"a ', kind: "string" },
    { text: 'b"', kind: "string" },
  ]);
  assert.deepEqual(wrapPieces([], Infinity), { indent: "", pieces: [] });
});

test("wrapPieces leaves the runs it was given as they were", () => {
  const runs = jsonRuns('"a": 1');

  wrapPieces(runs, 0);

  assert.deepEqual(runs, jsonRuns('"a": 1'));
});

test("wrapPieces stops cutting inside a string once the line has its room", () => {
  const runs = jsonRuns('  "k": "a b c d e", "f g"');

  const line = wrapPieces(runs, 4);

  assert.deepEqual(line.pieces, [
    { text: '"k"', kind: "key" },
    { text: ": ", kind: "punctuation" },
    { text: '"a ', kind: "string" },
    { text: "b ", kind: "string" },
    { text: 'c d e"', kind: "string" },
    { text: ", ", kind: "punctuation" },
    { text: '"f g"', kind: "string" },
  ]);
});

test("wrapLines cuts a file's lines by word into the most pieces, then by run", () => {
  const lines = ['"a b c"', '"d e f"', '"g h"'].map(jsonRuns);

  const wrapped = wrapLines(lines, 5);

  assert.deepEqual(
    wrapped.map((line) => line.pieces.map((one) => one.text)),
    [['"a ', "b ", 'c"'], ['"d ', "e ", 'f"'], ['"g h"']],
  );
  assert.equal(wrapLines(lines)[2].pieces.length, 2);
  assert.equal(JSON_PIECES, 12000);
});

test("wrapLines keeps one long string's line near the most pieces", () => {
  const prose = Array.from({ length: 500 }, () => "word").join(" ");
  const lines = ["{", `  "detail": "${prose}"`, "}"].map(jsonRuns);

  const wrapped = wrapLines(lines, 100);

  assert.equal(wrapped[1].pieces.length, 100);
  assert.equal(
    wrapped[1].indent + wrapped[1].pieces.map((one) => one.text).join(""),
    `  "detail": "${prose}"`,
  );
});

test("dragWidth moves the width as far as the pointer moved, at the app's zoom", () => {
  assert.equal(dragWidth(190, 400, 460, 2), 220);
  assert.equal(dragWidth(190, 400, 340, 1), 140);
  assert.equal(dragWidth(190, 400, 100, 1), 140);
  assert.equal(dragWidth(300, 0, 400, 1), 360);
});

test("searchArgs asks heelr to search the space's state folder", () => {
  assert.deepEqual(searchArgs("sp1", "fix"), [
    "state",
    "--search",
    "fix",
    "--json",
    "--space",
    "sp1",
  ]);
});

test("parseSearch reads a search, and refuses one with no list of matches", () => {
  const good = { schema: 1, text: "a", matches: [], cut: null, unread: [] };

  assert.deepEqual(parseSearch(JSON.stringify(good)), {
    ok: true,
    found: good,
  });
  assert.deepEqual(parseSearch(JSON.stringify({ schema: 1, text: "a" })), {
    ok: false,
    error: "the search has no list of matches",
  });
  assert.equal(parseSearch("{").ok, false);
});

test("watcherHead gives a live watcher's terminal and how long since it started", () => {
  const live = state({ watching: { started: 0, last: 9 * MINUTE } });

  assert.deepEqual(watcherHead(live, 5 * MINUTE), {
    address: "t0",
    live: true,
    label: "Watcher live",
    since: "started 5 min ago",
  });
  assert.equal(watcherHead(live, 0).since, "started just now");
  assert.equal(watcherHead(state(), 0).since, "its start isn't in its log");
  assert.equal(
    watcherHead(state({ watching: { started: null, last: 0 } }), 0).since,
    "its start isn't in its log",
  );
});

test("watcherHead says when the watcher was last seen when none is live", () => {
  const gone = state({
    watcher: null,
    watching: { started: 0, last: 2 * MINUTE },
  });

  assert.deepEqual(watcherHead(gone, 3 * 60 * MINUTE), {
    address: "",
    live: false,
    label: "No watcher is live",
    since: "last seen 2 h ago",
  });
  assert.equal(
    watcherHead(state({ watcher: null }), 0).since,
    "it has written nothing in this space",
  );
  assert.equal(
    watcherHead(state({ watcher: seat("t0", { live: false }) }), 0).live,
    false,
  );
  assert.equal(watcherHead(null, 0), null);
});

test("watcherHead reads a state from a CLI too old to give the watcher's times", () => {
  const old = state();
  delete old.watching;

  assert.equal(watcherHead(old, 0).since, "its start isn't in its log");
});

test("searchDue searches new text once no search runs", () => {
  assert.equal(searchDue("fix", null, false), true);
  assert.equal(searchDue(" fix ", "fix", false), false);
  assert.equal(searchDue("fix", "fi", true), false);
  assert.equal(searchDue("  ", null, false), false);
});

test("marked marks each place the text is, ignoring case", () => {
  assert.deepEqual(marked("Fix the fix.", "FIX"), [
    { text: "Fix", hit: true },
    { text: " the ", hit: false },
    { text: "fix", hit: true },
    { text: ".", hit: false },
  ]);
  assert.deepEqual(marked("a.b", "."), [
    { text: "a", hit: false },
    { text: ".", hit: true },
    { text: "b", hit: false },
  ]);
  assert.deepEqual(marked("abc", " "), [{ text: "abc", hit: false }]);
});

const searched = (matches, extra = {}) => ({
  schema: 1,
  text: "fix",
  matches,
  cut: null,
  unread: [],
  ...extra,
});

test("searchGroups finds the text in the news, the logs, and the state, ignoring case", () => {
  const status = report({
    news: [
      {
        at: 0,
        kind: "ready",
        label: "ready",
        run: "Fix-anchors",
        address: "t2",
      },
      { at: 0, kind: "ready", label: "ready", run: "other", address: "t3" },
    ],
    log: [
      { at: 0, text: "nothing" },
      { at: 0, text: "sent the FIX" },
    ],
  });
  const space = state({ runs: [run("fix-anchors")] });

  const groups = searchGroups("fix", status, space, searched([]), 0);

  assert.deepEqual(
    groups.map((one) => [one.id, one.title, one.count]),
    [
      ["state", "Overview", String(groups[0].matches.length)],
      ["files", "State", "0"],
      ["news", "News", "1"],
      ["logs", "Logs", "1"],
    ],
  );
  assert.deepEqual(groups[2].matches, [
    {
      key: "news-0",
      section: "news",
      item: 0,
      text: "Fix-anchors · ready · t2",
    },
  ]);
  // The watcher's line heads the Logs section, so the second record is its third item.
  assert.deepEqual(groups[3].matches, [
    { key: "log-1", section: "logs", item: 2, text: "sent the FIX" },
  ]);
  const card = stateGroups(space, status, 0).findIndex(
    (one) => one.title === "Run fix-anchors",
  );
  assert.notEqual(groups[0].matches.length, 0);
  for (const one of groups[0].matches) {
    assert.equal(one.item, card);
    assert.equal(one.section, "state");
    assert.match(one.text, /^Run fix-anchors · /);
  }
});

test("searchGroups gives what heelr found in the files, and what it cut", () => {
  const found = searched(
    [
      { path: "briefs", kind: "folder", line: null, text: "briefs" },
      { path: "news.jsonl", kind: "file", line: 3, text: "a fix" },
    ],
    { cut: "the first 200 matches", unread: ["big.jsonl"] },
  );

  const groups = searchGroups("fix", null, null, found, 0);
  const files = groups[1];

  assert.equal(files.count, "2+");
  assert.equal(groups[2].count, "0");
  assert.equal(
    files.note,
    "Shows the first 200 matches. Didn't search the lines of big.jsonl: each is over 4 MiB.",
  );
  assert.deepEqual(files.matches[1], {
    key: "file-1",
    section: "raw",
    item: 0,
    text: "a fix",
    path: "news.jsonl",
    line: 3,
    kind: "file",
  });
});

test("searchGroups waits for heelr's answer for the text the box holds", () => {
  const files = searchGroups(
    "fix",
    null,
    null,
    searched([], { text: "fi" }),
    0,
  )[1];
  const none = searchGroups("fix", null, null, null, 0)[1];

  assert.equal(files.note, "Asking heelr");
  assert.equal(files.count, "0");
  assert.equal(none.note, "Asking heelr");
  assert.equal(searchGroups("fix", null, null, searched([]), 0)[1].note, "");
});

const lineMatch = (line, text = "fix") => ({
  key: "file-0",
  section: "raw",
  item: 0,
  text,
  path: "f",
  line,
});

test("fileTarget opens the log record that holds the line it found", () => {
  const view = fileView(
    opened("jsonl", '{"at":1,"text":"a fix"}\n{"at":2,"text":"other"}'),
  );

  const target = fileTarget(view, lineMatch(1, '…"text":"a fix"}'), 0, "fix");

  // The log shows the newest record first.
  assert.deepEqual(target, { index: 1, key: "record-0" });
  assert.deepEqual(fileTarget(view, lineMatch(1, "gone"), 0, "fix"), {
    index: 0,
    key: null,
  });
});

test("fileTarget goes to the nth line of the JSON that holds the text", () => {
  const view = fileView(opened("json", '{"a":"fix","b":1,"c":"FIX"}'));

  assert.deepEqual(fileTarget(view, lineMatch(1), 0, "fix"), {
    index: 1,
    key: null,
  });
  assert.deepEqual(fileTarget(view, lineMatch(1), 1, "fix"), {
    index: 3,
    key: null,
  });
  assert.deepEqual(fileTarget(view, lineMatch(1), 5, "fix"), {
    index: 3,
    key: null,
  });
  assert.deepEqual(fileTarget(view, lineMatch(1), 0, "zzz"), {
    index: 0,
    key: null,
  });
});

test("fileTarget goes to a text file's line, and to the top past the lines it draws", () => {
  const short = fileView(opened("text", "a\nb fix\nc"));
  const lines = Array.from({ length: TEXT_LINES + 2 }, () => "fix");
  const long = fileView(opened("text", lines.join("\n")));

  assert.deepEqual(fileTarget(short, lineMatch(2), 0, "fix"), {
    index: 1,
    key: null,
  });
  assert.deepEqual(fileTarget(short, lineMatch(4), 0, "fix"), {
    index: 0,
    key: null,
  });
  assert.deepEqual(fileTarget(long, lineMatch(TEXT_LINES), 0, "fix"), {
    index: TEXT_LINES - 1,
    key: null,
  });
  assert.deepEqual(fileTarget(long, lineMatch(TEXT_LINES + 1), 0, "fix"), {
    index: 0,
    key: null,
  });
});

test("fileTarget goes to the top for a name, and for a Markdown file", () => {
  const text = fileView(opened("text", "a\nfix"));
  const markdown = fileView(opened("markdown", "a\nfix"));

  assert.deepEqual(fileTarget(text, lineMatch(null), 0, "fix"), {
    index: 0,
    key: null,
  });
  assert.deepEqual(fileTarget(markdown, lineMatch(2), 0, "fix"), {
    index: 0,
    key: null,
  });
});

test("plainMarkdown escapes each mark, keeps line breaks, and keeps leading spaces", () => {
  assert.equal(plainMarkdown("a_b *c* [d](e)"), "a\\_b \\*c\\* \\[d\\]\\(e\\)");
  assert.equal(plainMarkdown("1. x\n# y"), "1\\. x\\\n\\# y");
  assert.equal(plainMarkdown("    code"), "&#32;&#32;&#32;&#32;code");
  assert.equal(plainMarkdown("a\n  - b"), "a\\\n&#32;&#32;\\- b");
  assert.equal(
    plainMarkdown("a \\ b ~ `c` {d} |e| @f"),
    "a \\\\ b \\~ \\`c\\` \\{d\\} \\|e\\| \\@f",
  );
  assert.equal(plainMarkdown("plain words 42"), "plain words 42");
});

test("fileView gives a JSON file's whole indented text to copy", () => {
  const lines = Array.from({ length: JSON_LINES + 5 }, (_, at) => at);

  const view = fileView(opened("json", JSON.stringify(lines)));

  assert.equal(view.copy, JSON.stringify(lines, null, 2));
});

test("watcherNote is the line heelr status wrote when the poll started a watcher", () => {
  const line = "started the space's watcher in terminal t9";

  const note = watcherNote(report({ watcher: { address: "t9", line } }));

  assert.deepEqual(note, { line, failed: false });
});

test("watcherNote marks a start that failed", () => {
  const line = "couldn't start the space's watcher: the core stopped";

  const note = watcherNote(report({ watcher: { address: null, line } }));
  const unnamed = watcherNote(report({ watcher: { line } }));

  assert.deepEqual(note, { line, failed: true });
  assert.deepEqual(unnamed, { line, failed: true });
});

test("watcherNote is null when heelr status started no watcher", () => {
  assert.equal(watcherNote(report({ watcher: null })), null);
  assert.equal(watcherNote(report()), null);
  assert.equal(
    watcherNote(report({ watcher: { address: null, line: "" } })),
    null,
  );
});

test("the mod handles no key its KEYS leaves out", () => {
  const sources = ["main.js", "logic.js"].map((file) =>
    readFileSync(new URL(`./${file}`, import.meta.url), "utf8"),
  );

  const left = undeclared(sources, declaredKeys);

  assert.deepEqual(left, []);
});

test("rootCopy copies the state folder's path, and ticks once it's copied", () => {
  const tree = { root: "/home/me/.local/state/heelr/spaces/sp1" };

  assert.deepEqual(rootCopy(true, tree, false), {
    text: "/home/me/.local/state/heelr/spaces/sp1",
    says: "Copy the state folder's path",
    icon: "mods/heelr-debug/copy.svg",
  });
  assert.deepEqual(rootCopy(true, tree, true), {
    text: "/home/me/.local/state/heelr/spaces/sp1",
    says: "Copied",
    icon: "mods/heelr-debug/check.svg",
  });
});

test("rootCopy is null where the header shows no path", () => {
  assert.equal(rootCopy(false, { root: "/state" }, false), null);
  assert.equal(rootCopy(true, null, false), null);
});
