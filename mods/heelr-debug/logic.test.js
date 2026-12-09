import assert from "node:assert/strict";
import { test } from "node:test";

import {
  LOG_DRAWN,
  LOG_LINES,
  SCHEMA,
  SECTIONS,
  STATUS_SCHEMA,
  age,
  askArgs,
  candidates,
  current,
  dialogHeight,
  logSection,
  newsSection,
  parseReport,
  parseState,
  reviewLine,
  runStatus,
  seatLine,
  showTerminal,
  stateGroups,
} from "./logic.js";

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
    description: "Heelr's own review",
    reviewers: ["security", "standards"],
    demo: null,
  },
  drover: seat("t1", { role: "drover", status: "idle" }),
  watcher: seat("t0", { role: "watch", status: null, agent: "heelr" }),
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

test("the sections are the news, the log, and the state, in that order", () => {
  assert.deepEqual(
    SECTIONS.map((section) => [section.id, section.title, section.icon]),
    [
      ["news", "News", "mods/heelr-debug/news.svg"],
      ["logs", "Logs", "mods/heelr-debug/logs.svg"],
      ["state", "State", "mods/heelr-debug/state.svg"],
    ],
  );
});

test("current shows the section picked, or the first until one is", () => {
  assert.equal(current("state").id, "state");
  assert.equal(current(null).id, "news");
  assert.equal(current("gone").id, "news");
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
    "approved",
    "changes-requested",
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
      "done",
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
  assert.equal(value(space, "About"), "Heelr's own review");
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
  const others = [seat("t4", { role: "security" })];
  const shown = state({
    others,
    drover: null,
    watcher: null,
    space: { ...state().space, demo: "/state/demo", name: null },
  });

  const groups = stateGroups(shown, report(), 0);

  assert.deepEqual(group(groups, "others").lines, [
    { label: "security", value: "t4, working" },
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

test("dialogHeight is 620, or less in a short window", () => {
  assert.equal(dialogHeight(undefined, 1), 620);
  assert.equal(dialogHeight(1000, 1), 620);
  assert.equal(dialogHeight(400, 1), 338);
  assert.equal(dialogHeight(400, 2), 168);
  assert.equal(dialogHeight(400, undefined), 338);
  assert.equal(dialogHeight(1, 1), 1);
});
