import assert from "node:assert/strict";
import { test } from "node:test";

import {
  COLUMN,
  columnCommand,
  PULL_MS,
  holdsPulls,
  madeReavr,
  pullOutcome,
  madeTab,
  pullTab,
  reavrAt,
  about,
  ALL_SCHEMA,
  LONGEST_TEXT,
  heldAnswers,
  parseStation,
  stationKey,
  stationOf,
  CLEAN,
  CLEANED_KEY,
  CLOSE_AFTER,
  HOVER_KEY,
  KEYS,
  MENU_HOVER_KEY,
  MENU_OPEN_KEY,
  OPEN_AFTER,
  OPEN_KEY,
  SIGNAL_KEY,
  LABEL_WORD,
  UNNAMED,
  labelAnnounced,
  labelItems,
  spaceName,
  spaceTitle,
  statusTiming,
  machinesOf,
  menuStep,
  onMachine,
  overlay,
  parseAll,
  signalOf,
  modeOf,
  timeoutOf,
  age,
  askNow,
  FOOT,
  footItems,
  OPEN_DEBUG,
  OPEN_SETTINGS,
  banner,
  watcherNote,
  beginCall,
  canClean,
  candidates,
  DONE_KEPT,
  doneMerged,
  doneRead,
  doneStored,
  doneTabs,
  endCall,
  errorLine,
  headline,
  inboxRows,
  isReviewTab,
  staleFor,
  dropFor,
  newCalls,
  parseReport,
  rowIcon,
  reviewTab,
  reviewTabName,
  rows,
  shown,
  terminalsKey,
  showTerminal,
  isFocused,
  addressWidth,
  popupLines,
  popupAt,
  ranOf,
  resultLine,
  statusColour,
} from "./logic.js";
import { CLEANED_KEY as DIALOG_KEY } from "../heelr-clean/logic.js";
import { readFileSync as readSource } from "node:fs";
import { KEYS as declaredKeys } from "./logic.js";
import { undeclared } from "../handled-keys.mjs";

const terminal = (address, status, extra = {}) => ({
  address,
  agent: "claude-code",
  status,
  message: null,
  cwd: "/work",
  role: null,
  run: null,
  ...extra,
});

const report = (...terminals) => ({ schema: 1, space: "sp1", terminals });

test("parseReport reads a report with the schema it knows", () => {
  const stdout = JSON.stringify(report(terminal("t1", "idle")));

  const result = parseReport(stdout);

  assert.equal(result.ok, true);
  assert.equal(result.report.terminals[0].address, "t1");
});

test("parseReport rejects a newer schema and names both versions", () => {
  const stdout = JSON.stringify({ ...report(), schema: 4 });

  const result = parseReport(stdout);

  assert.equal(result.ok, false);
  assert.match(result.error, /schema 1.*schema 4/);
});

test("parseReport rejects output that isn't JSON", () => {
  const result = parseReport("heelr: couldn't start `hc`");

  assert.deepEqual(result, {
    ok: false,
    error: "heelr printed something that isn't JSON",
  });
});

test("parseReport rejects a report without terminals", () => {
  const result = parseReport(JSON.stringify({ schema: 1, space: "sp1" }));

  assert.equal(result.ok, false);
});

test("rows puts what needs the engineer first and keeps heelr's order within a status", () => {
  const input = report(
    terminal("t1", "idle"),
    terminal("t2", "working"),
    terminal("t3", null),
    terminal("t4", "blocked"),
    terminal("t5", "working"),
    terminal("t6", "done"),
  );

  const addresses = rows(input).map((row) => row.address);

  assert.deepEqual(addresses, ["t4", "t6", "t2", "t5", "t1", "t3"]);
});

test("rows leaves out the watcher, which the debug dialog's Logs shows", () => {
  const input = report(
    terminal("t1", "idle", { role: "drover" }),
    terminal("t2", null, { role: "watch" }),
    terminal("t3", "working", { role: "worker", run: "fix-anchors" }),
  );

  const addresses = rows(input).map((row) => row.address);

  assert.deepEqual(addresses, ["t3", "t1"]);
});

test("rows names the run whose review a reviewer or a verifier works on", () => {
  const security = { reviewer_title: "security reviewer", reviews: "alpha" };
  const input = report(
    terminal("t1", "working", { role: "reviewer", ...security }),
    terminal("t2", "working", { role: "verifier", reviews: "beta" }),
    terminal("t3", "working", { role: "verifier" }),
  );

  assert.deepEqual(
    rows(input).map((row) => row.role),
    ["security reviewer alpha", "verifier beta", "verifier"],
  );
});

test("about tells a space from another, and a demo from the next", () => {
  const demos = [undefined, null, { at: 1 }, { at: 2 }];
  const names = demos.map((demo) => about({ space: "sp1", demo }));

  assert.equal(names[0], names[1]);
  assert.equal(new Set(names).size, 3);
  assert.notEqual(about({ space: "sp2" }), names[0]);
});

test("rows turns missing fields into empty text", () => {
  const [row] = rows(report(terminal("t1", null, { agent: null })));

  assert.deepEqual(row, {
    address: "t1",
    agent: "",
    status: "",
    role: "",
    message: "",
    line: "",
  });
});

test("rows give the whole of what a row says last, for a hover", () => {
  const worker = terminal("t2", "working", {
    role: "worker",
    run: "fix-anchors",
    message: "Reading files",
  });
  const shell = terminal("t3", null, { message: "Listing" });
  const drover = terminal("t1", "idle", { role: "drover" });

  const lines = rows(report(worker, shell, drover)).map((row) => row.line);

  assert.deepEqual(lines, [
    "worker fix-anchors  Reading files",
    "drover",
    "Listing",
  ]);
});

test("rows carries the role and the agent's message", () => {
  const [row] = rows(
    report(
      terminal("t1", "working", {
        role: "worker",
        message: "Moving the anchors",
      }),
    ),
  );

  assert.equal(row.role, "worker");
  assert.equal(row.message, "Moving the anchors");
});

// The default playbook's three reviewers and one a playbook named, as heelr says them.
const reviewers = [
  ["security", "security reviewer"],
  ["adversary", "adversarial reviewer"],
  ["standards", "standards reviewer"],
  ["spec", "`spec` reviewer"],
].map(([reviewer, reviewer_title]) => ({
  role: "reviewer",
  reviewer,
  reviewer_title,
}));

test("rows tells a round's reviewers apart", () => {
  const terminals = reviewers.map((reviewer, at) =>
    terminal(`t${at}`, "working", reviewer),
  );

  const result = rows(report(...terminals));

  assert.deepEqual(
    result.map((row) => row.line),
    [
      "security reviewer",
      "adversarial reviewer",
      "standards reviewer",
      "`spec` reviewer",
    ],
  );
});

test("banner is the line a space in a demo reports", () => {
  const line = "space sp1 is running a demo: `heelr demo end` removes it";

  const shown = banner({ ...report(), demo: { line, left_behind: false } });

  assert.equal(shown, line);
});

test("banner is null for a space that runs no demo", () => {
  assert.equal(banner({ ...report(), demo: null }), null);
  assert.equal(banner(report()), null);
  assert.equal(banner({ ...report(), demo: { line: "" } }), null);
});

test("watcherNote is the line heelr status wrote when it started a watcher", () => {
  const line = "started the space's watcher in terminal t9";

  const note = watcherNote({ ...report(), watcher: { address: "t9", line } });

  assert.deepEqual(note, { line, failed: false });
});

test("watcherNote marks a start that failed", () => {
  const line = "couldn't start the space's watcher: the core stopped";

  const note = watcherNote({ ...report(), watcher: { address: null, line } });
  const unnamed = watcherNote({ ...report(), watcher: { line } });

  assert.deepEqual(note, { line, failed: true });
  assert.deepEqual(unnamed, { line, failed: true });
});

test("watcherNote is null when heelr status started no watcher", () => {
  assert.equal(watcherNote({ ...report(), watcher: null }), null);
  assert.equal(watcherNote(report()), null);
  assert.equal(
    watcherNote({ ...report(), watcher: { address: null, line: "" } }),
    null,
  );
});

test("headline counts terminals by status, the most urgent first", () => {
  const input = report(
    terminal("t1", "working"),
    terminal("t2", "blocked"),
    terminal("t3", "working"),
  );

  assert.equal(headline(input), "3 terminals: 1 blocked, 2 working");
});

test("headline uses the singular for one terminal", () => {
  assert.equal(headline(report(terminal("t1", "idle"))), "1 terminal: 1 idle");
});

test("headline leaves out the counts when nothing reports a status", () => {
  assert.equal(
    headline(report(terminal("t1", null), terminal("t2", null))),
    "2 terminals",
  );
});

test("headline leaves out the watcher, as the rows do", () => {
  const input = report(
    terminal("t1", "idle", { role: "drover" }),
    terminal("t2", "idle", { role: "watch" }),
  );

  assert.equal(headline(input), "1 terminal: 1 idle");
});

test("headline says when the watcher is the only live terminal", () => {
  const input = report(terminal("t2", null, { role: "watch" }));

  assert.equal(headline(input), "No live terminals but the watcher");
});

test("headline says when a space has no terminals", () => {
  assert.equal(headline(report()), "No live terminals");
});

test("statusColour names a theme colour for each status", () => {
  assert.equal(statusColour("blocked"), "blocked");
  assert.equal(statusColour("error"), "blocked");
  assert.equal(statusColour("working"), "working");
  assert.equal(statusColour(""), "dim");
});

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

test("shown is false only for a window the platform hides", () => {
  const hidden = shown({ visible: false });

  assert.equal(hidden, false);
});

test("shown counts a window that doesn't say, and no window, as shown", () => {
  const answers = [
    shown({ visible: true }),
    shown({}),
    shown(null),
    shown(undefined),
  ];

  assert.deepEqual(answers, [true, true, true, true]);
});

test("beginCall waits for a call that's still running for the same space", () => {
  const calls = newCalls();
  const first = beginCall(calls, "sp1");

  const second = beginCall(calls, "sp1");

  assert.equal(first, 1);
  assert.equal(second, null);
});

test("beginCall starts again for a space once its call ends", () => {
  const calls = newCalls();
  const first = beginCall(calls, "sp1");
  const shown = endCall(calls, first);

  const second = beginCall(calls, "sp1");

  assert.equal(shown, true);
  assert.equal(second, 2);
});

test("beginCall starts a call for another space while one is running", () => {
  const calls = newCalls();
  beginCall(calls, "sp1");

  const second = beginCall(calls, "sp2");

  assert.equal(second, 2);
});

test("endCall drops the answer of a call that another space replaced", () => {
  const calls = newCalls();
  const first = beginCall(calls, "sp1");
  const second = beginCall(calls, "sp2");

  const shown = endCall(calls, first);

  assert.equal(shown, false);
  assert.equal(endCall(calls, second), true);
});

test("endCall drops an older answer for the same space after the engineer comes back to it", () => {
  const calls = newCalls();
  const first = beginCall(calls, "sp1");
  beginCall(calls, "sp2");
  const third = beginCall(calls, "sp1");

  const shown = endCall(calls, first);

  assert.equal(shown, false);
  assert.equal(endCall(calls, third), true);
});

test("rows name a worker's run and show its last progress in place of its message", () => {
  const worker = terminal("t2", "working", {
    role: "worker",
    run: "fix-anchors",
    message: "Reading files",
    progress: { run: "fix-anchors", at: 1, text: "Moved two", done: 40 },
  });
  const drover = terminal("t1", "working", {
    role: "drover",
    message: "Planning",
  });

  const result = rows(report(worker, drover));

  assert.deepEqual(
    result.map((row) => [row.role, row.message]),
    [
      ["worker fix-anchors", "40% Moved two"],
      ["drover", "Planning"],
    ],
  );
});

test("rows show the agent's message for a worker that has only started", () => {
  const quiet = terminal("t3", "working", {
    role: "worker",
    run: "add-tests",
    message: "Reading files",
    progress: { run: "add-tests", at: 1, text: "started", done: null },
  });

  const [row] = rows(report(quiet));

  assert.equal(row.message, "Reading files");
});

test("rows show a report that says started once it gives a figure", () => {
  const worker = terminal("t3", "working", {
    role: "worker",
    run: "add-tests",
    message: "Reading files",
    progress: { run: "add-tests", at: 1, text: "started", done: 5 },
  });

  const [row] = rows(report(worker));

  assert.equal(row.message, "5% started");
});

test("rows show the agent's message for a report with nothing in it", () => {
  const worker = terminal("t3", "working", {
    role: "worker",
    run: "add-tests",
    message: "Reading files",
    progress: { run: "add-tests", at: 1, text: "", done: null },
  });

  const [row] = rows(report(worker));

  assert.equal(row.message, "Reading files");
});

test("age counts in minutes, then hours, then days", () => {
  const minute = 60000;
  const now = 1000 * minute;

  const ages = [0, 0.9, 1, 59, 60, 23 * 60 + 59, 24 * 60, 49 * 60].map(
    (minutes) => age(now - minutes * minute, now),
  );

  assert.deepEqual(ages, [
    "now",
    "now",
    "1 min",
    "59 min",
    "1 h",
    "23 h",
    "1 d",
    "2 d",
  ]);
});

test("age is empty without a time, and now for a time ahead of the clock", () => {
  assert.equal(age(null, 5), "");
  assert.equal(age(undefined, 5), "");
  assert.equal(age(10, 5), "now");
});

test("inboxRows keep heelr's order and say who waits, why, and how long", () => {
  const minute = 60000;
  const inbox = [
    {
      why: "needs-you",
      label: "needs you",
      address: "t1",
      role: "drover",
      run: null,
      since: null,
      detail: "question: Which repo?",
    },
    {
      why: "ready",
      label: "ready",
      address: "t2",
      role: "worker",
      run: "fix-anchors",
      since: 4 * minute,
      detail: null,
    },
  ];

  const result = inboxRows({ ...report(), inbox }, 9 * minute);

  assert.deepEqual(result, [
    {
      key: "drover-needs-you",
      address: "t1",
      label: "needs you",
      colour: "blocked",
      who: "drover",
      age: "",
      detail: "question: Which repo?",
      review: null,
    },
    {
      key: "fix-anchors-ready",
      address: "t2",
      label: "ready",
      colour: "done",
      who: "fix-anchors",
      age: "5 min",
      detail: "",
      review: null,
    },
  ]);
});

test("inboxRows give a delivery whose review hasn't started the colour of an idle run", () => {
  const waits = {
    why: "not-reviewed",
    address: "t2",
    since: 0,
    role: "worker",
  };
  const inbox = [{ ...waits, run: "alpha" }];

  const [row] = inboxRows({ ...report(), inbox }, 0);

  assert.equal(row.colour, "idle");
});

test("inboxRows give each row a key of its own, though two have no address", () => {
  const drafts = { why: "not-submitted", address: "", since: 0, role: null };
  const inbox = [
    { ...drafts, run: "alpha" },
    { ...drafts, run: "beta" },
    { ...drafts, run: "beta" },
  ];

  const keys = inboxRows({ ...report(), inbox }, 0).map((row) => row.key);

  assert.deepEqual(keys, [
    "alpha-not-submitted",
    "beta-not-submitted",
    "beta-not-submitted-2",
  ]);
});

test("dropFor drops another space's report and asks for a draw from a task or an event", () => {
  const step = dropFor({ asked: "sp1", shown: "sp2", rendering: false });

  assert.deepEqual(step, { drop: true, notify: true });
});

test("dropFor drops another space's report in a render without asking for a draw", () => {
  const step = dropFor({ asked: "sp1", shown: "sp2", rendering: true });

  assert.deepEqual(step, { drop: true, notify: false });
});

test("dropFor keeps the shown space's report and asks for nothing", () => {
  const step = dropFor({ asked: "sp1", shown: "sp1", rendering: false });

  assert.deepEqual(step, { drop: false, notify: false });
});

test("staleFor is true once the app shows another space than heelr was asked about", () => {
  assert.equal(staleFor("sp1", "sp2"), true);
  assert.equal(staleFor("sp1", "sp1"), false);
  assert.equal(staleFor(null, "sp1"), false);
});

test("inboxRows give a run with a live terminal the command that opens its review", () => {
  const inbox = [{ why: "ready", label: "ready", address: "t2", run: "fix" }];
  const live = report(terminal("t2", "done", { cwd: "/repos/fix" }));

  const [row] = inboxRows({ ...live, inbox }, 0, "win/sp1");

  assert.deepEqual(row.review, {
    name: "tab.new",
    args: {
      mod: "heelr-review",
      name: "🔍 fix",
      props: { folder: "/repos/fix", space: "win/sp1" },
    },
  });
});

test("inboxRows give a run whose terminal is gone the review of the folder heelr names", () => {
  const inbox = [
    {
      why: "ready",
      label: "ready",
      address: "t9",
      run: "fix",
      folder: "/repos/fix",
    },
  ];

  const [row] = inboxRows({ ...report(), inbox }, 0, "win/sp1");

  assert.deepEqual(row.review, {
    name: "tab.new",
    args: {
      mod: "heelr-review",
      name: "🔍 fix",
      props: { folder: "/repos/fix", space: "win/sp1" },
    },
  });
});

test("reviewTab shows the tab a run's review already has in the space", () => {
  const item = { address: "t2", run: "fix", folder: "/repos/fix" };
  const tabs = [
    { id: "tab-1", name: "1" },
    { id: "tab-7", name: "🔍 fix" },
    { id: "tab-8", name: "🔍 fix-anchors" },
  ];

  const tab = reviewTab(item, report(), "sp1", tabs);

  assert.deepEqual(tab, { name: "tab.select", args: { id: "tab-7" } });
});

test("reviewTab shows a run's review in a tab named as it was before the magnifier", () => {
  const item = { address: "t2", run: "fix", folder: "/repos/fix" };
  const tabs = [
    { id: "tab-1", name: "1" },
    { id: "tab-7", name: "review fix" },
  ];

  const tab = reviewTab(item, report(), "sp1", tabs);

  assert.deepEqual(tab, { name: "tab.select", args: { id: "tab-7" } });
});

test("reviewTabName is the magnifier, one space, then the run", () => {
  const name = reviewTabName("fix-anchors");

  assert.equal(name, "\u{1F50D} fix-anchors");
});

test("isReviewTab matches the new name and the old one of its own run alone", () => {
  const names = [
    "🔍 fix",
    "review fix",
    "🔍 fixes",
    "review fixes",
    "fix",
    "🔍fix",
  ];

  const matched = names.filter((name) => isReviewTab({ name }, "fix"));

  assert.deepEqual(matched, ["🔍 fix", "review fix"]);
});

test("reviewTab opens a new tab when only another run's review has one", () => {
  const item = { address: "t2", run: "fix", folder: "/repos/fix" };
  const tabs = [{ id: "tab-8", name: "🔍 fix-anchors" }];

  const tab = reviewTab(item, report(), "sp1", tabs);

  assert.equal(tab.name, "tab.new");
  assert.equal(tab.args.name, "🔍 fix");
});

test("inboxRows show a review's own tab from the tabs they're given", () => {
  const inbox = [
    { why: "ready", label: "ready", address: "t9", run: "fix", folder: "/f" },
  ];
  const tabs = [{ id: "tab-7", name: "🔍 fix" }];

  const [row] = inboxRows({ ...report(), inbox }, 0, "sp1", tabs);

  assert.deepEqual(row.review, { name: "tab.select", args: { id: "tab-7" } });
});

test("reviewTab takes the folder heelr names before the one its terminal is in", () => {
  const live = report(terminal("t2", "done", { cwd: "/repos/main" }));
  const item = { address: "t2", run: "fix", folder: "/repos/fix" };

  const tab = reviewTab(item, live, "sp1");

  assert.equal(tab.args.props.folder, "/repos/fix");
});

test("reviewTab offers no review of a run heelr says got none, and one for a run it doesn't", () => {
  const live = report(terminal("t2", "done", { cwd: "/repos/main" }));
  const item = { address: "t2", run: "research", folder: "/repos/main" };

  const none = reviewTab({ ...item, no_review: true }, live, "sp1");
  const some = reviewTab({ ...item, no_review: false }, live, "sp1");

  assert.equal(none, null);
  assert.equal(some.args.props.folder, "/repos/main");
});

test("reviewTab opens no review of a folder for an item that names no run", () => {
  const item = { address: "t1", run: null, folder: "/repos/main" };

  const tab = reviewTab(item, report(), "sp1");

  assert.equal(tab, null);
});

test("reviewTab is null without a run, a terminal, or a folder", () => {
  const live = report(
    terminal("t1", "blocked", { cwd: "/repos/main" }),
    terminal("t2", "done", { cwd: null }),
  );

  const results = [
    { address: "t1", run: null },
    { address: "t2", run: "fix" },
    { address: "t9", run: "gone" },
  ].map((item) => reviewTab(item, live, "sp1"));

  assert.deepEqual(results, [null, null, null]);
});

test("inboxRows show the words heelr gives, not words of their own", () => {
  const inbox = [{ why: "ready", label: "ready for review", address: "t2" }];

  const waiting = inboxRows({ ...report(), inbox }, 0);

  assert.equal(waiting[0].label, "ready for review");
});

test("inboxRows are empty for a report without them", () => {
  assert.deepEqual(inboxRows(report(), 1), []);
});

test("canClean offers a clean-up unless heelr counts nothing to remove", () => {
  const results = [
    canClean({ ...report(), leftovers: 2 }),
    canClean({ ...report(), leftovers: 0 }),
    canClean(report()),
  ];

  assert.deepEqual(results, [true, false, true]);
});

test("inboxRows show a space with no drover as a blocked row with what to run", () => {
  const inbox = [
    {
      why: "no-drover",
      label: "no drover",
      address: "",
      role: null,
      run: null,
      since: null,
      detail: "run `heelr up`",
    },
  ];

  const [row] = inboxRows({ ...report(), inbox }, 0);

  assert.equal(row.colour, "blocked");
  assert.equal(row.label, "no drover");
  assert.equal(row.detail, "run `heelr up`");
  assert.equal(row.address, "");
});

test("inboxRows show a drover that hasn't been told its news as a blocked row", () => {
  const inbox = [
    {
      why: "untold",
      label: "not told",
      address: "t1",
      role: "drover",
      run: null,
      since: 0,
      detail: "`hc` hasn't sent the drover 1 piece of news",
    },
  ];

  const [row] = inboxRows({ ...report(), inbox }, 120000);

  assert.equal(row.colour, "blocked");
  assert.equal(row.label, "not told");
  assert.equal(row.who, "drover");
  assert.equal(row.age, "2 min");
  assert.equal(row.review, null);
});

test("showTerminal focuses a terminal that has a pane, and peeks at one that has none", () => {
  const panes = [{ terminal: null }, { terminal: "t2" }];

  const shown = showTerminal("t2", panes);
  const hidden = showTerminal("t3", panes);

  assert.deepEqual(shown, { name: "pane.focus", args: { terminal: "t2" } });
  assert.deepEqual(hidden, { name: "terminal.peek", args: { terminal: "t3" } });
});

const claude = { name: "Claude Code", icon: "icons/claude.svg", tint: false };
const shell = { name: "bash", icon: "icons/shell.svg", tint: true };

test("rowIcon is the icon of the program in the terminal's pane", () => {
  const panes = [{ terminal: null }, { terminal: "t2", program: shell }];

  const icon = rowIcon({ address: "t2", agent: "" }, panes, []);

  assert.deepEqual(icon, { path: "icons/shell.svg", tint: true, name: "bash" });
});

test("rowIcon is the icon of an agent whose terminal has no pane", () => {
  const agents = [{ address: "t3", program: claude }];

  const icon = rowIcon({ address: "t3", agent: "claude-code" }, [], agents);

  assert.deepEqual(icon, {
    path: "icons/claude.svg",
    tint: false,
    name: "Claude Code",
  });
});

test("rowIcon finds a terminal on another machine as the app names it", () => {
  // `t2` here is this machine's own terminal, and not the one heelr names on `wsl`.
  const panes = [
    { terminal: "t2", program: shell },
    { terminal: "wsl/t2", program: claude },
  ];

  const there = rowIcon({ address: "t2", agent: "" }, panes, [], "wsl");
  const here = rowIcon({ address: "t2", agent: "" }, panes, [], null);

  assert.equal(there.name, "Claude Code");
  assert.equal(here.name, "bash");
});

test("rowIcon is the app's icon for any agent or any program when the app gives none", () => {
  const panes = [
    { terminal: "t4", program: { name: "odd", icon: null, tint: false } },
    { terminal: "t5" },
  ];

  const agent = rowIcon({ address: "t4", agent: "fake-agent" }, panes, []);
  const mod = rowIcon({ address: "t5", agent: "" }, panes, []);
  const gone = rowIcon({ address: "t6", agent: "" }, panes, []);

  assert.deepEqual(agent, {
    path: "icons/agent.svg",
    tint: true,
    name: "fake-agent",
  });
  assert.deepEqual(mod, {
    path: "icons/program.svg",
    tint: true,
    name: "terminal",
  });
  assert.deepEqual(gone, mod);
});

test("showTerminal names a terminal on another machine as the app does", () => {
  // `t3` here is this machine's own terminal, and not the one heelr names on `wsl`.
  const panes = [{ terminal: "wsl/t2" }, { terminal: "t3" }];

  const shown = showTerminal("t2", panes, "wsl");
  const hidden = showTerminal("t3", panes, "wsl");
  const here = showTerminal("t4", panes, null);

  assert.deepEqual(shown, { name: "pane.focus", args: { terminal: "wsl/t2" } });
  assert.deepEqual(hidden, {
    name: "terminal.peek",
    args: { terminal: "wsl/t3" },
  });
  assert.deepEqual(here, { name: "terminal.peek", args: { terminal: "t4" } });
});

test("FOOT puts Heelr Debug first, then Heelr Settings at the right edge, each an icon labelled with its name", () => {
  assert.deepEqual(
    FOOT.map((item) => [item.id, item.icon, item.label, item.command]),
    [
      ["heelr-debug", "mods/heelr/bug.svg", "Heelr Debug", OPEN_DEBUG],
      [
        "heelr-settings",
        "mods/workspace-chrome/settings.svg",
        "Heelr Settings",
        OPEN_SETTINGS,
      ],
    ],
  );
});

test("footItems puts Clean up first, before Debug and Heelr Settings", () => {
  const items = footItems(true);

  assert.deepEqual(
    items.map((item) => item.id),
    ["heelr-clean", "heelr-debug", "heelr-settings"],
  );
});

test("footItems leaves Clean up out when there's nothing to clean up", () => {
  const items = footItems(false);

  assert.deepEqual(
    items.map((item) => item.id),
    ["heelr-debug", "heelr-settings"],
  );
});

test("CLEAN is drawn as a foot item, a broom labelled Heelr Clean up", () => {
  assert.deepEqual(CLEAN, {
    id: "heelr-clean",
    icon: "mods/heelr/brush-cleaning.svg",
    label: "Heelr Clean up",
    command: { name: "mod.open", args: { name: "heelr-clean" } },
  });
});

test("OPEN_DEBUG opens the debug mod as the app opens a mod", () => {
  assert.deepEqual(OPEN_DEBUG, {
    name: "mod.open",
    args: { name: "heelr-debug" },
  });
});

test("OPEN_SETTINGS opens the settings mod as the app opens a mod", () => {
  assert.deepEqual(OPEN_SETTINGS, {
    name: "mod.open",
    args: { name: "heelr-settings" },
  });
});

const doneNews = (run, at = 5) => ({
  at,
  kind: "done",
  run,
  address: "t2",
  detail: null,
  label: "done",
});

const close = (id) => ({ name: "tab.close", args: { id } });

test("doneTabs closes the review tab of a run whose news says it's done", () => {
  const withNews = {
    ...report(),
    news: [doneNews("fix"), { ...doneNews("other"), kind: "approved" }],
  };
  const tabs = [
    { id: "tab-1", name: "1" },
    { id: "tab-7", name: "🔍 fix" },
    { id: "tab-8", name: "🔍 other" },
  ];

  const done = doneTabs(withNews, tabs);

  assert.deepEqual(done, { seen: ["sp1/fix@5"], close: [close("tab-7")] });
});

test("doneTabs closes a review tab named as it was before the magnifier", () => {
  const withNews = { ...report(), news: [doneNews("fix")] };
  const tabs = [
    { id: "tab-1", name: "1" },
    { id: "tab-7", name: "review fix" },
  ];

  const done = doneTabs(withNews, tabs);

  assert.deepEqual(done, { seen: ["sp1/fix@5"], close: [close("tab-7")] });
});

test("doneTabs closes no tab for done news it has already seen", () => {
  const withNews = { ...report(), news: [doneNews("fix")] };
  const tabs = [
    { id: "tab-1", name: "1" },
    { id: "tab-9", name: "🔍 fix" },
  ];

  const done = doneTabs(withNews, tabs, new Set(["sp1/fix@5"]));

  assert.deepEqual(done, { seen: [], close: [] });
});

test("doneTabs sees done news when no tab holds the run's review, so a tab opened later stays", () => {
  const withNews = { ...report(), news: [doneNews("fix")] };

  const done = doneTabs(withNews, [
    { id: "tab-1", name: "1" },
    { id: "tab-2", name: "🔍 fixes" },
  ]);

  assert.deepEqual(done, { seen: ["sp1/fix@5"], close: [] });
});

test("doneTabs leaves a review tab when later news of the run follows done", () => {
  const reused = {
    ...report(),
    news: [{ ...doneNews("fix", 9), kind: "reviewing" }, doneNews("fix")],
  };
  const tabs = [
    { id: "tab-1", name: "1" },
    { id: "tab-7", name: "🔍 fix" },
  ];

  const done = doneTabs(reused, tabs);

  assert.deepEqual(done, { seen: [], close: [] });
});

test("doneTabs leaves the space's last tab, which would close the space", () => {
  const withNews = { ...report(), news: [doneNews("fix")] };

  const done = doneTabs(withNews, [{ id: "tab-7", name: "🔍 fix" }]);

  assert.deepEqual(done, { seen: ["sp1/fix@5"], close: [] });
});

test("doneTabs does nothing for a report with no news", () => {
  const done = doneTabs(report(), [
    { id: "tab-1", name: "1" },
    { id: "tab-7", name: "🔍 fix" },
  ]);

  assert.deepEqual(done, { seen: [], close: [] });
});

test("doneRead takes back what doneStored kept", () => {
  const handled = new Set(["sp1/fix@5", "sp1/other@6"]);

  const stored = doneStored(handled);

  assert.equal(stored, '["sp1/fix@5","sp1/other@6"]');
  assert.deepEqual(doneRead(stored), handled);
});

test("doneRead gives an empty set for nothing, for what isn't JSON, and for what isn't a list", () => {
  const read = [null, undefined, "not json", '{"a":1}', '[1, "sp1/fix@5"]'].map(
    (stored) => [...doneRead(stored)],
  );

  assert.deepEqual(read, [[], [], [], [], ["sp1/fix@5"]]);
});

test("doneStored keeps the newest keys when there are too many", () => {
  const handled = new Set(
    Array.from({ length: DONE_KEPT + 2 }, (_, at) => `sp1/fix@${at}`),
  );

  const kept = JSON.parse(doneStored(handled));

  assert.equal(kept.length, DONE_KEPT);
  assert.equal(kept[0], "sp1/fix@2");
  assert.equal(kept.at(-1), `sp1/fix@${DONE_KEPT + 1}`);
});

test("doneTabs keeps one tab open when a batch of done news would close them all", () => {
  const withNews = {
    ...report(),
    news: [doneNews("alpha", 6), doneNews("beta")],
  };
  const tabs = [
    { id: "tab-1", name: "🔍 alpha" },
    { id: "tab-2", name: "🔍 beta" },
  ];

  const done = doneTabs(withNews, tabs);

  assert.deepEqual(done.close, [close("tab-1")]);
  assert.deepEqual(done.seen, ["sp1/alpha@6", "sp1/beta@5"]);
});

test("doneMerged adds what another copy of the panel stored to this copy's own", () => {
  const own = new Set(["sp1/fix@5"]);

  const merged = doneMerged(own, '["sp1/other@6"]');

  assert.deepEqual(merged, new Set(["sp1/fix@5", "sp1/other@6"]));
  assert.deepEqual(own, new Set(["sp1/fix@5"]), "this copy's own set changed");
});

const listed = (
  /** @type {string} */ address,
  /** @type {Record<string, string>} */ labels,
  /** @type {Record<string, unknown>} */ more = {},
) => ({ address, status: "working", labels, ...more });
const worker = (/** @type {string} */ address, extra = {}) =>
  listed(address, {
    "herdr.space": "sp1",
    "heelr.role": "worker",
    "heelr.run": "fix",
    ...extra,
  });
const sp1 = { id: "sp1", machine: null };
const watcher = listed("t9", { "heelr.space": "sp1", "heelr.role": "watcher" });

test("terminalsKey holds each terminal's address, status, and heelr labels", () => {
  const key = terminalsKey([worker("t2", { "herdr.seen": "4" })], sp1);

  assert.equal(
    key,
    '["sp1",[["t2","working",[["heelr.role","worker"],["heelr.run","fix"]]]]]',
  );
});

test("terminalsKey changes when a terminal's status changes", () => {
  const before = terminalsKey([worker("t2")], sp1);

  const after = terminalsKey([{ ...worker("t2"), status: "blocked" }], sp1);

  assert.notEqual(after, before);
});

test("terminalsKey changes when the clean-up dialog has removed something", () => {
  const before = terminalsKey([worker("t2")], sp1);
  const never = terminalsKey([worker("t2")], sp1, null);

  const after = terminalsKey([worker("t2")], sp1, 5);
  const again = terminalsKey([worker("t2")], sp1, 6);

  assert.equal(never, before);
  assert.notEqual(after, before);
  assert.notEqual(again, after);
});

test("CLEANED_KEY is the key the clean-up dialog changes", () => {
  assert.equal(CLEANED_KEY, DIALOG_KEY);
});

test("terminalsKey changes when a heelr label changes", () => {
  const before = terminalsKey(
    [worker("t2", { "heelr.verdict": "changes" })],
    sp1,
  );

  const after = terminalsKey([worker("t2", { "heelr.verdict": "ready" })], sp1);

  assert.notEqual(after, before);
});

test("terminalsKey changes when a terminal gains a heelr label", () => {
  const before = terminalsKey([worker("t2")], sp1);

  const after = terminalsKey([worker("t2", { "heelr.verdict": "ready" })], sp1);

  assert.notEqual(after, before);
});

test("terminalsKey changes when a terminal joins or leaves the space", () => {
  const before = terminalsKey([worker("t2")], sp1);

  const after = terminalsKey([worker("t2"), worker("t3")], sp1);

  assert.notEqual(after, before);
});

test("terminalsKey ignores a change of title, size, foreground, turn, or app label", () => {
  const before = terminalsKey(
    [worker("t2", { "herdr.seen": "3", where: "a / 1" })],
    sp1,
  );

  const after = terminalsKey(
    [
      worker("t2", { "herdr.seen": "4", where: "b / 2", "herdr.pinned": "1" }),
    ].map((t) => ({
      ...t,
      title: "new",
      size: { rows: 9, cols: 9 },
      foreground: "vim",
      turn: 7,
    })),
    sp1,
  );

  assert.equal(after, before);
});

test("terminalsKey leaves out another space's terminals and those with no space", () => {
  const other = listed("t5", { "herdr.space": "sp2", "heelr.run": "x" });
  const loose = listed("t6", {}, { labels: undefined });

  const key = terminalsKey([worker("t2"), other, loose], sp1);

  assert.equal(key, terminalsKey([worker("t2")], sp1));
});

test("terminalsKey leaves out the space's watcher", () => {
  const without = terminalsKey([worker("t2")], sp1);

  const withWatcher = terminalsKey([worker("t2"), watcher], sp1);

  assert.equal(withWatcher, without);
});

test("terminalsKey is the same whatever order the app lists terminals in", () => {
  const list = [worker("t3"), worker("t1"), worker("t2"), worker("t2")];

  const key = terminalsKey(list, sp1);

  assert.equal(key, terminalsKey([...list].reverse(), sp1));
  assert.match(key, /"t1".*"t2".*"t3"/);
});

test("terminalsKey tells a shell with no status from an agent's", () => {
  const shell = listed("t2", { "herdr.space": "sp1" }, { status: undefined });

  const key = terminalsKey([shell], sp1);

  assert.equal(key, '["sp1",[["t2",null,[]]]]');
});

test("terminalsKey differs between two spaces with no terminals", () => {
  const first = terminalsKey([], sp1);

  const second = terminalsKey([], { id: "sp2", machine: null });

  assert.notEqual(first, second);
});

test("terminalsKey is the same whatever order a terminal's labels come in", () => {
  const first = listed("t2", {
    "herdr.space": "sp1",
    "heelr.run": "fix",
    "heelr.role": "worker",
  });

  const key = terminalsKey([first], sp1);

  assert.equal(key, terminalsKey([worker("t2")], sp1));
});

test("terminalsKey finds a space on another machine by the id its labels hold", () => {
  const remote = { ...worker("t2"), address: "wsl/t2" };

  const key = terminalsKey([remote], { id: "wsl/sp1", machine: "wsl" });

  assert.equal(
    key,
    '["sp1",[["wsl/t2","working",[["heelr.role","worker"],["heelr.run","fix"]]]]]',
  );
});

test("terminalsKey keeps a space id that doesn't start with its machine's name", () => {
  const remote = { ...worker("t2"), address: "wsl/t2" };

  const key = terminalsKey([remote], { id: "sp1", machine: "wsl" });

  assert.equal(key, terminalsKey([remote], { id: "wsl/sp1", machine: "wsl" }));
});

const asking = {
  shown: "sp1",
  asked: "sp1",
  key: "k1",
  keyAsked: "k1",
  running: null,
};

test("askNow asks nothing when the key is the last call's", () => {
  const now = askNow(asking);

  assert.equal(now, false);
});

test("askNow asks when the key has changed since the last call started", () => {
  const now = askNow({ ...asking, key: "k2" });

  assert.equal(now, true);
});

test("askNow waits for a running call when the key changes during it", () => {
  const during = askNow({ ...asking, key: "k2", running: "sp1" });

  const after = askNow({ ...asking, key: "k2", running: null });

  assert.equal(during, false);
  assert.equal(after, true);
});

test("askNow asks nothing while a call runs when the key hasn't changed", () => {
  const now = askNow({ ...asking, running: "sp1" });

  assert.equal(now, false);
});

test("askNow asks for a space the panel hasn't asked about, whatever its key", () => {
  const now = askNow({ ...asking, shown: "sp2" });

  assert.equal(now, true);
});

test("askNow asks for a new space while a call for the space before it runs", () => {
  const now = askNow({ ...asking, shown: "sp2", running: "sp1" });

  assert.equal(now, true);
});

test("terminalsKey keeps each machine's terminals to its own space with the same id", () => {
  const local = worker("t2");
  const remote = { ...worker("t3"), address: "wsl/t3" };
  const other = { ...worker("t4"), address: "mac/t4" };

  const here = terminalsKey([local, remote, other], sp1);
  const there = terminalsKey([local, remote, other], {
    id: "wsl/sp1",
    machine: "wsl",
  });

  assert.equal(here, terminalsKey([local], sp1));
  assert.equal(
    there,
    terminalsKey([remote], { id: "wsl/sp1", machine: "wsl" }),
  );
});

const summary = (space, extra = {}) => ({
  space,
  space_name: `name of ${space}`,
  state: "up",
  paused_since: null,
  drover: { address: "t1", status: "idle" },
  working: 0,
  inbox: [],
  error: null,
  ...extra,
});
const answer = (machine, ...spaces) => ({
  machine,
  ok: true,
  all: { schema: ALL_SCHEMA, spaces },
});
const waits = (why) => ({ why, address: "t2", label: why });

test("parseAll reads every space, and refuses what isn't JSON or another schema", () => {
  const good = parseAll(
    JSON.stringify({ schema: 1, spaces: [summary("sp1")] }),
  );

  assert.equal(good.ok, true);
  assert.equal(good.all.spaces[0].space, "sp1");
  assert.equal(parseAll("{").ok, false);
  assert.match(
    parseAll('{"schema": 2, "spaces": []}').error,
    /schema 1.*schema 2/,
  );
  assert.equal(parseAll('{"schema": 1}').ok, false);
});

test("machinesOf gives this machine first, then each other machine once", () => {
  const spaces = [
    { machine: "wsl" },
    { machine: null },
    { machine: "wsl" },
    { machine: "mac" },
  ];

  assert.deepEqual(machinesOf(spaces), [null, "wsl", "mac"]);
  assert.deepEqual(machinesOf([]), [null]);
});

test("onMachine puts another machine in front, as the app names it", () => {
  assert.equal(onMachine("wsl", "sp1"), "wsl/sp1");
  assert.equal(onMachine(null, "sp1"), "sp1");
});

test("signalOf takes the most urgent colour across spaces, over work", () => {
  const signal = signalOf([
    answer(null, summary("sp1", { working: 2, inbox: [waits("ready")] })),
    answer("wsl", summary("sp2", { inbox: [waits("needs-you")] })),
  ]);

  assert.equal(signal.colour, "blocked");
  assert.equal(signal.label, "Heelr: 2 waiting on you, 2 agents working");
});

test("signalOf is a ready run's colour when that's the most urgent, and paused counts as waiting", () => {
  const ready = signalOf([
    answer(null, summary("sp1", { inbox: [waits("ready")] })),
  ]);
  const paused = signalOf([
    answer(null, summary("sp1", { state: "paused", inbox: [waits("paused")] })),
  ]);

  assert.equal(ready.colour, "done");
  assert.equal(paused.colour, "idle");
  assert.equal(paused.label, "Heelr: 1 waiting on you");
});

test("signalOf finds a blocked item behind a paused space's paused item, in its row too", () => {
  const signal = signalOf([
    answer(
      null,
      summary("sp1", {
        state: "paused",
        inbox: [waits("paused"), waits("turn-ended"), waits("needs-you")],
      }),
    ),
  ]);

  assert.equal(signal.colour, "blocked");
  assert.equal(signal.rows[0].colour, "blocked");
});

test("signalOf dims a space whose only item is a kind the mod doesn't know", () => {
  const signal = signalOf([
    answer(null, summary("sp1", { inbox: [waits("something-new")] })),
  ]);

  assert.equal(signal.rows[0].colour, "dim");
});

test("signalOf is the working colour while an agent works and nothing waits, and muted otherwise", () => {
  const working = signalOf([answer(null, summary("sp1", { working: 1 }))]);
  const quiet = signalOf([answer(null, summary("sp1"))]);
  const none = signalOf([answer(null)]);

  assert.equal(working.colour, "working");
  assert.equal(working.label, "Heelr: nothing waits on you, 1 agent working");
  assert.equal(quiet.colour, "muted");
  assert.equal(quiet.rows[0].colour, "muted");
  assert.equal(none.colour, "muted");
  assert.deepEqual(none.rows, []);
});

test("signalOf says why a machine couldn't be asked, and keeps the others", () => {
  const signal = signalOf([
    { machine: "wsl", ok: false, error: "no heelr" },
    answer(null, summary("sp1")),
    { machine: "mac", ok: false },
  ]);

  assert.equal(signal.rows.length, 1);
  assert.deepEqual(signal.errors, [
    "couldn't ask heelr on wsl: no heelr",
    "couldn't ask heelr on mac: no answer",
  ]);
  assert.equal(
    signal.label,
    "Heelr: nothing waits on you, couldn't ask heelr on wsl: no heelr, couldn't ask heelr on mac: no answer",
  );
});

test("signalOf keeps the first line of an error alone, without the usage text after it", () => {
  const signal = signalOf([
    {
      machine: null,
      ok: false,
      error:
        "  \nerror: unexpected argument '--all' found\n\nUsage: heelr inbox [OPTIONS]\n\nFor more information, try '--help'.",
    },
  ]);

  assert.deepEqual(signal.errors, [
    "couldn't ask heelr: error: unexpected argument '--all' found",
  ]);
});

test("popupLines counts a row for each space and a line for each failure", () => {
  const signal = signalOf([
    { machine: "wsl", ok: false, error: "no heelr" },
    answer(null, summary("sp1"), summary("sp2")),
  ]);

  assert.equal(popupLines(signal), 3);
  assert.equal(popupLines(undefined), 0);
  assert.equal(popupLines({ rows: [] }), 0);
});

test("signalOf gives each space a row that shows the space and focuses its drover", () => {
  const signal = signalOf([
    answer(
      "wsl",
      summary("sp1", { inbox: [waits("turn-ended"), waits("ready")] }),
    ),
  ]);

  const [row] = signal.rows;
  assert.equal(row.id, "wsl/sp1");
  assert.equal(row.name, "name of sp1");
  assert.equal(row.drover, "idle");
  assert.equal(row.waiting, 2);
  assert.equal(row.colour, "done");
  assert.deepEqual(row.commands, [
    { name: "space.select", args: { id: "wsl/sp1" } },
    { name: "agent.focus", args: { terminal: "wsl/t1" } },
  ]);
});

test("signalOf gives a space with no drover a row that only shows the space", () => {
  const signal = signalOf([
    answer(null, summary("sp1", { drover: null, space_name: null })),
  ]);

  const [row] = signal.rows;
  assert.equal(row.name, "sp1");
  assert.equal(row.drover, "no drover");
  assert.deepEqual(row.commands, [
    { name: "space.select", args: { id: "sp1" } },
  ]);
});

test("signalOf says on its row that a space couldn't be read", () => {
  const signal = signalOf([
    answer(
      null,
      summary("sp1", { drover: null, error: "no state", inbox: [] }),
    ),
  ]);

  const [row] = signal.rows;
  assert.equal(row.drover, "unknown");
  assert.equal(row.error, "no state");
  assert.equal(row.waiting, 0);
  assert.equal(signal.colour, "muted");
});

const pointer = (extra) => ({
  button: false,
  menu: false,
  open: false,
  was: false,
  held: false,
  since: null,
  ...extra,
});

test("menuStep opens the popup once the pointer has rested on the button", () => {
  const first = menuStep(pointer({ button: true }), 1000);
  const early = menuStep(pointer({ button: true, since: 1000 }), 1100);
  const rested = menuStep(
    pointer({ button: true, since: 1000 }),
    1000 + OPEN_AFTER,
  );

  assert.deepEqual(first, {
    act: null,
    since: 1000,
    wait: OPEN_AFTER,
    held: false,
  });
  assert.deepEqual(early, {
    act: null,
    since: 1000,
    wait: OPEN_AFTER - 100,
    held: false,
  });
  assert.deepEqual(rested, {
    act: "open",
    since: null,
    wait: null,
    held: false,
  });
});

test("menuStep keeps the popup while the pointer is on it or the button, and closes it after it leaves both", () => {
  const onMenu = menuStep(
    pointer({ menu: true, open: true, was: true, since: 5 }),
    1000,
  );
  const left = menuStep(pointer({ open: true, was: true }), 1000);
  const gone = menuStep(
    pointer({ open: true, was: true, since: 1000 }),
    1000 + CLOSE_AFTER,
  );
  const shut = menuStep(pointer({ since: 7 }), 1000);

  assert.deepEqual(onMenu, { act: null, since: null, wait: null, held: false });
  assert.deepEqual(left, {
    act: null,
    since: 1000,
    wait: CLOSE_AFTER,
    held: false,
  });
  assert.deepEqual(gone, {
    act: "close",
    since: null,
    wait: null,
    held: false,
  });
  assert.deepEqual(shut, { act: null, since: null, wait: null, held: false });
});

test("menuStep keeps a popup that closed under the pointer shut until the pointer leaves the button", () => {
  const closed = menuStep(pointer({ button: true, was: true }), 1000);
  const still = menuStep(pointer({ button: true, held: true }), 5000);
  const away = menuStep(pointer({ held: true }), 6000);
  const back = menuStep(pointer({ button: true }), 7000);

  assert.deepEqual(closed, { act: null, since: null, wait: null, held: true });
  assert.deepEqual(still, { act: null, since: null, wait: null, held: true });
  assert.equal(away.held, false);
  assert.equal(back.since, 7000);
});

test("overlay opens the popup where it's told, tall enough for its lines", () => {
  const menu = overlay("menu", {}, 2, { x: 900, y: 40 });
  const empty = overlay("menu");

  assert.deepEqual(menu, {
    mod: "heelr-menu",
    props: { view: "menu" },
    kind: "popup",
    width: 320,
    height: 9 * 30 + 12,
    at: { x: 900, y: 40 },
  });
  assert.equal(empty.height, 8 * 30 + 12);
  assert.equal("at" in empty, false);
});

test("popupAt puts the popup under the button, its right edge under the button's", () => {
  const at = popupAt({ x: 1180.4, y: 6, width: 80, height: 26 });

  assert.deepEqual(at, { x: 1180 + 80 - 320, y: 6 + 26 + 4 });
});

test("popupAt keeps the popup off the window's left edge", () => {
  const at = popupAt({ x: 10, y: 6, width: 80, height: 26 });

  assert.deepEqual(at, { x: 4, y: 36 });
});

test("popupAt waits while the button hasn't shared whole bounds", () => {
  assert.equal(popupAt(undefined), null);
  assert.equal(popupAt({ x: 10, y: 6, width: 80 }), null);
  assert.equal(popupAt({ x: 10, y: 6, width: 80, height: "26" }), null);
});

test("overlay gives each dialog the whole window with no frame, and keeps what a click would lose", () => {
  const doctor = overlay("doctor");
  const help = overlay("help");
  const kept = [
    overlay("space"),
    overlay("demo"),
    overlay("pull"),
    overlay("down", { space: "sp1" }),
  ];

  assert.deepEqual(doctor, {
    mod: "heelr-menu",
    props: { view: "doctor" },
    kind: "dialog",
    width: 1,
    height: 1,
    modal: false,
    frame: "none",
  });
  assert.deepEqual({ ...help, props: doctor.props }, doctor);
  for (const dialog of kept)
    assert.deepEqual(
      { ...dialog, props: doctor.props },
      { ...doctor, modal: true },
    );
  assert.deepEqual(kept[3].props, { view: "down", space: "sp1" });
});

test("errorLine keeps the first line that isn't blank, and says no answer when there's none", () => {
  const usage = errorLine(
    "\n  error: unexpected argument '--space' found\n\nUsage: heelr status [OPTIONS]\n",
  );
  const none = errorLine("  \n");
  const missing = errorLine(null);

  assert.equal(usage, "error: unexpected argument '--space' found");
  assert.equal(none, "no answer");
  assert.equal(missing, "no answer");
});

test("errorLine puts each cause that heelr lists after the line that says what failed", () => {
  const one = errorLine(
    "Error: couldn't use the state file\n\nCaused by:\n    permission denied\n",
  );
  const several = errorLine(
    "Error: close the tab first\n\nCaused by:\n    0: couldn't end the run\n    1: not found\n",
  );

  assert.equal(one, "Error: couldn't use the state file: permission denied");
  assert.equal(
    several,
    "Error: close the tab first: couldn't end the run: not found",
  );
});

test("spaceName keeps a space's name, and calls an empty or blank one Unnamed space", () => {
  const named = spaceName({ name: "web" });
  const empty = spaceName({ name: "" });
  const blank = spaceName({ name: "  " });

  assert.equal(named, "web");
  assert.equal(empty, "Unnamed space");
  assert.equal(blank, UNNAMED);
});

test("spaceTitle adds the machine of a space on another machine, and says when no space is shown", () => {
  const here = spaceTitle({ name: "web", machine: null });
  const there = spaceTitle({ name: "web", machine: "box" });
  const unnamed = spaceTitle({ name: "", machine: "box" });
  const none = spaceTitle(undefined);

  assert.equal(here, "web");
  assert.equal(there, "web on box");
  assert.equal(unnamed, "Unnamed space on box");
  assert.equal(none, "No space");
});

test("labelAnnounced names the product and the whole space, which the label might cut", () => {
  const shown = labelAnnounced({ name: "web", machine: "box" });
  const none = labelAnnounced(undefined);

  assert.equal(
    shown,
    "Heelr in web on box: start, pause, resume, or end this space",
  );
  assert.equal(none, "Heelr: no space is shown");
});

test("LABEL_WORD draws no word between the mark and the space's name", () => {
  assert.equal(LABEL_WORD, "");
});

test("statusTiming is empty until the first status answers, then says how long it took", () => {
  const before = statusTiming(null);
  const after = statusTiming(15);
  const instant = statusTiming(0);

  assert.equal(before, "");
  assert.equal(after, "Status in 15 ms");
  assert.equal(instant, "Status in 0 ms");
});

test("labelItems offers Heelr Up in a space with no drover or that is down", () => {
  const none = labelItems(null, "web");
  const down = labelItems({ state: "down", terminals: [] }, "web");
  const watcherOnly = labelItems(
    { state: "up", terminals: [{ role: "watch" }] },
    "web",
  );

  for (const items of [none, down, watcherOnly]) {
    assert.deepEqual(items, [
      {
        id: "up",
        label: "Heelr Up",
        tooltip: "Start web's drover and watcher",
        act: "run",
        args: ["up"],
      },
    ]);
  }
});

test("labelItems has Heelr Up start the drover in the space's folder, and runs pause and resume without it", () => {
  const down = labelItems(null, "web", "/work/web");
  const up = labelItems(
    { state: "up", terminals: [{ role: "drover" }] },
    "web",
    "/work/web",
  );
  const paused = labelItems(
    { state: "paused", terminals: [{ role: "watch" }] },
    "web",
    "/work/web",
  );

  assert.deepEqual(down[0].args, ["up", "--folder", "/work/web"]);
  assert.deepEqual(up[0].args, ["pause"]);
  assert.deepEqual(paused[0].args, ["resume"]);
});

test("labelItems offers Heelr Pause and Heelr Down in a space that is up, and Heelr Resume and Heelr Down in one that is paused with its watcher", () => {
  const up = labelItems(
    { state: "up", terminals: [{ role: "drover" }] },
    "web",
  );
  const paused = labelItems(
    { state: "paused", terminals: [{ role: "watch" }] },
    "web",
  );

  assert.deepEqual(
    up.map((item) => [item.id, item.label, item.tooltip, item.act, item.args]),
    [
      [
        "pause",
        "Heelr Pause",
        "Pause every Heelr agent in web",
        "run",
        ["pause"],
      ],
      ["down", "Heelr Down", "End web's watcher", "down", []],
    ],
  );
  assert.deepEqual(
    paused.map((item) => [
      item.id,
      item.label,
      item.tooltip,
      item.act,
      item.args,
    ]),
    [
      [
        "resume",
        "Heelr Resume",
        "Resume every Heelr agent in web",
        "run",
        ["resume"],
      ],
      ["down", "Heelr Down", "End web's watcher", "down", []],
    ],
  );
});

test("labelItems offers Heelr Resume alone in a paused space whose watcher heelr down ended", () => {
  const paused = labelItems(
    { state: "paused", terminals: [{ role: "drover" }, { role: "worker" }] },
    "web",
  );

  assert.deepEqual(
    paused.map((item) => item.label),
    ["Heelr Resume"],
  );
});

test("timeoutOf gives heelr up longer than the other commands", () => {
  assert.equal(timeoutOf(["up"]), 120000);
  assert.equal(timeoutOf(["pause"]), 10000);
});

test("the shared keys are Heelr's own, and the panel handles no key", () => {
  const keys = [SIGNAL_KEY, HOVER_KEY, MENU_HOVER_KEY, MENU_OPEN_KEY, OPEN_KEY];

  assert.equal(new Set(keys).size, keys.length);
  assert.ok(keys.every((key) => key.startsWith("heelr-")));
  assert.deepEqual(KEYS, []);
});

test("the mod handles no key its KEYS leaves out", () => {
  const sources = ["main.js", "logic.js"].map((file) =>
    readSource(new URL(`./${file}`, import.meta.url), "utf8"),
  );

  const left = undeclared(sources, declaredKeys);

  assert.deepEqual(left, []);
});

test("modeOf tells the signal, a leftover line, and the panel apart", () => {
  assert.equal(modeOf({ signal: true }), "signal");
  assert.equal(modeOf({ line: true }), "line");
  assert.equal(modeOf({}), "panel");
  assert.equal(modeOf(undefined), "panel");
});

test("isFocused marks the row of the terminal the app has focused, on its machine", () => {
  assert.equal(isFocused("t31x", { terminal: "t31x" }), true);
  assert.equal(isFocused("t2", { terminal: "t31x" }), false);
  assert.equal(isFocused("t31x", { terminal: "wsl/t31x" }, "wsl"), true);
  assert.equal(isFocused("t31x", { terminal: "t31x" }, "wsl"), false);
});

test("isFocused marks the terminal a pane shows in place of its own", () => {
  const showing = { terminal: "t2", shown: "t31x" };

  assert.equal(isFocused("t31x", showing), true);
  assert.equal(isFocused("t2", showing), false);
  assert.equal(isFocused("t2", { terminal: "t2", shown: null }), true);
});

test("isFocused marks no row while the focus names no terminal", () => {
  assert.equal(isFocused("t31x", null), false);
  assert.equal(isFocused("t31x", { terminal: null }), false);
});

test("addressWidth fits tmmm, the widest four-character address, at the panel's size", () => {
  // `tmmm` is 39.3 pixels in Geist at 13, and `t3mg`, which wrapped at 32, is 32.2.
  const width = addressWidth(13);

  assert.equal(width, 40);
});

test("addressWidth scales with the text size", () => {
  const width = addressWidth(12.5);

  assert.equal(width, 38);
});

test("signalOf names each machine whose heelr answered, this one as null", () => {
  const signal = signalOf([
    { machine: null, ok: false, error: "no heelr" },
    answer("wsl", summary("sp1")),
    { machine: "mac", ok: true },
    answer("box", summary("sp2")),
  ]);

  assert.deepEqual(signal.answered, ["wsl", "box"]);
});

test("resultLine shows the first line a command printed, which stands alone", () => {
  const said = resultLine({
    ok: true,
    stdout:
      "started the drover for space sp1 in terminal t1\nstarted its watcher in terminal t3\n",
  });

  assert.equal(said.line, "started the drover for space sp1 in terminal t1");
  assert.equal(said.failed, false);
});

test("resultLine counts the lines after the first, and holds them all in the tooltip", () => {
  const said = resultLine({
    ok: true,
    stdout:
      "started the drover for space sp1 in terminal t1\nits playbook is in /p\nstarted its watcher in terminal t3\n",
  });

  assert.equal(said.more, "2 more lines, shown on hover");
  assert.equal(
    said.tooltip,
    "started the drover for space sp1 in terminal t1\nits playbook is in /p\nstarted its watcher in terminal t3\n\nClick to dismiss",
  );
});

test("resultLine shows each later warning, and leaves it out of the count", () => {
  const said = resultLine({
    ok: true,
    stdout:
      "paused space sp1: run `heelr resume` to resume it\nstopped the turn of t2\nwarning: couldn't stop t3: gone\nwarning: couldn't stop t4: gone\n",
  });

  assert.deepEqual(said.warnings, [
    "warning: couldn't stop t3: gone",
    "warning: couldn't stop t4: gone",
  ]);
  assert.equal(said.more, "1 more line, shown on hover");
});

test("resultLine keeps the indented lines after a warning with it, and counts the rest", () => {
  const said = resultLine({
    ok: true,
    stdout:
      "started the drover for space sp1 in terminal t1\nwarning: the task wasn't sent: busy\n  check its screen with `hc read t1`\nstarted its watcher in terminal t3\n  an indented line after it\nwarning: skills\n  fix: install them\n",
  });

  assert.deepEqual(said.warnings, [
    "warning: the task wasn't sent: busy",
    "  check its screen with `hc read t1`",
    "warning: skills",
    "  fix: install them",
  ]);
  assert.equal(said.more, "2 more lines, shown on hover");
});

test("resultLine has no count when every later line is a warning, and still a tooltip", () => {
  const said = resultLine({
    ok: true,
    stdout:
      "resumed space sp1\nwarning: typed the line into t2: press Enter there\n",
  });

  assert.equal(said.more, null);
  assert.equal(
    said.tooltip,
    "resumed space sp1\nwarning: typed the line into t2: press Enter there\n\nClick to dismiss",
  );
});

test("resultLine takes a warning only from the start of a later line", () => {
  const said = resultLine({
    ok: true,
    stdout:
      "warning: the headline\nleft t4, which weren't working: no warning: here\n",
  });

  assert.equal(said.line, "warning: the headline");
  assert.deepEqual(said.warnings, []);
});

test("resultLine says one more line in the singular, and skips blank lines", () => {
  const said = resultLine({
    ok: true,
    stdout:
      "\npaused space sp1: run `heelr resume` to resume it\n\nleft t3, which weren't working\n",
  });

  assert.equal(said.line, "paused space sp1: run `heelr resume` to resume it");
  assert.equal(said.more, "1 more line, shown on hover");
});

test("resultLine has nothing more to say for a command that printed one line", () => {
  const said = resultLine({ ok: true, stdout: "space sp1 isn't paused\n" });

  assert.deepEqual(said, {
    line: "space sp1 isn't paused",
    warnings: [],
    more: null,
    tooltip: "Dismiss",
    failed: false,
  });
});

test("resultLine shows why a command couldn't run, as failed", () => {
  const said = resultLine({ ok: false, error: "couldn't run heelr: gone" });

  assert.deepEqual(said, {
    line: "couldn't run heelr: gone",
    warnings: [],
    more: null,
    tooltip: "Dismiss",
    failed: true,
  });
});

test("ranOf gives the output of a command that exited 0, and else stderr, its last line, or its code", () => {
  const ran = ranOf({ code: 0, stdout: "resumed space sp1\n", stderr: "" });
  const said = ranOf({ code: 1, stdout: "half\n", stderr: " error: locked\n" });
  const printed = ranOf({
    code: 1,
    stdout:
      "couldn't tell drover in t1 to carry on: blocked\nspace sp1 is still paused\n",
    stderr: "",
  });
  const silent = ranOf({ code: 2, stdout: "", stderr: "" });

  assert.deepEqual(ran, { ok: true, stdout: "resumed space sp1\n" });
  assert.deepEqual(said, { ok: false, error: "error: locked" });
  assert.deepEqual(printed, { ok: false, error: "space sp1 is still paused" });
  assert.deepEqual(silent, { ok: false, error: "heelr exited 2" });
});

// Space Station. A minute in ms, and the time each test calls now.
const MIN = 60000;
const NOW = 600 * MIN;

const agent = (role, status, extra = {}) => ({
  address: "t1",
  agent: "claude-code",
  status,
  message: null,
  role,
  reviewer_title: null,
  run: null,
  progress: null,
  review_news: null,
  ...extra,
});
const runner = (run, status, extra = {}) =>
  agent("worker", status, { run, ...extra });
const item = (why, extra = {}) => ({
  why,
  label: `label of ${why}`,
  address: "t2",
  role: null,
  run: null,
  since: null,
  detail: null,
  ...extra,
});
const space = (id, extra = {}) => ({
  space: id,
  space_name: `name of ${id}`,
  state: "up",
  terminals: [agent("drover", "idle")],
  inbox: [],
  error: null,
  ...extra,
});
const stationFor = (...all) =>
  stationOf(
    [{ machine: null, ok: true, at: NOW, all: { schema: 1, spaces: all } }],
    NOW,
    all.map((one) => one.space),
  );
const movesOf = (station) => station.rows.map(({ id, move }) => [id, move]);
const countsOf = (station) =>
  Object.fromEntries(station.counts.map(({ id, value }) => [id, value]));

test("parseStation reads every space, and refuses another schema by the command's name", () => {
  const good = parseStation(JSON.stringify({ schema: 1, spaces: [] }));
  const other = parseStation('{"schema": 2, "spaces": []}');

  assert.deepEqual(good, { ok: true, all: { schema: 1, spaces: [] } });
  assert.match(other.error, /status --all schema 1.*schema 2/);
});

test("stationOf orders the spaces by whose move it is: waiting, blocked, working, quiet", () => {
  const station = stationFor(
    space("quiet"),
    space("working", { terminals: [runner("a", "working")] }),
    space("unread", { terminals: [], error: "no access" }),
    space("blocked", {
      terminals: [agent("reviewer", "blocked"), runner("b", "working")],
    }),
    space("waiting", {
      terminals: [runner("c", "working")],
      inbox: [item("ready")],
    }),
  );

  assert.deepEqual(movesOf(station), [
    ["waiting", "waiting"],
    ["unread", "blocked"],
    ["blocked", "blocked"],
    ["working", "working"],
    ["quiet", "quiet"],
  ]);
});

test("stationOf puts the longest wait first among equals, by a space's oldest item", () => {
  const station = stationFor(
    space("no-time", { inbox: [item("needs-you")] }),
    space("new", { inbox: [item("ready", { since: NOW - 2 * MIN })] }),
    space("old", {
      inbox: [
        item("needs-you", { since: NOW - MIN }),
        item("ready", { since: NOW - 90 * MIN }),
      ],
    }),
    space("no-time-too", { inbox: [item("needs-you")] }),
  );

  assert.deepEqual(
    station.rows.map(({ id }) => id),
    ["old", "new", "no-time", "no-time-too"],
  );
  assert.equal(countsOf(station).longest, "1 h");
});

test("stationOf counts what waits, the agents blocked and working, and the runs, across spaces", () => {
  const station = stationFor(
    space("sp1", {
      terminals: [
        agent("drover", "working"),
        agent("watch", "working"),
        agent(null, "working"),
        runner("a", "blocked"),
        runner("b", "error"),
      ],
      inbox: [item("needs-you", { run: "a" }), item("failed", { run: "gone" })],
    }),
    space("sp2", { terminals: [runner("a", "working")] }),
  );

  assert.deepEqual(countsOf(station), {
    waiting: "2",
    blocked: "2",
    working: "2",
    runs: "4",
    longest: "None",
  });
  assert.deepEqual(
    station.counts.map(({ colour }) => colour),
    ["foreground", "blocked", "working", "foreground", "dim"],
  );
});

test("stationOf dims each count of nothing, and says there's no space", () => {
  const station = stationFor();

  assert.deepEqual(countsOf(station), {
    waiting: "0",
    blocked: "0",
    working: "0",
    runs: "0",
    longest: "None",
  });
  assert.ok(station.counts.every(({ colour }) => colour === "dim"));
  assert.match(station.said, /^No space has a drover, a herd, or/);
  assert.equal(stationFor(space("sp1")).said, null);
});

test("stationOf shows the drover's status and what it last said", () => {
  const drover = agent("drover", "blocked", { message: "May I start it?" });
  const station = stationFor(
    space("a", { terminals: [drover] }),
    space("b", { terminals: [agent("drover", null)] }),
    space("c", { terminals: [drover], state: "paused" }),
  );

  assert.deepEqual(
    station.rows.map((row) => row.drover),
    [
      { status: "blocked", colour: "blocked", said: "May I start it?" },
      { status: "paused", colour: "idle", said: "May I start it?" },
      { status: "no status", colour: "dim", said: "" },
    ],
  );
});

test("stationOf shows a drover's question only as what waits", () => {
  const drover = agent("drover", "blocked", { message: "CSV or JSON?" });
  const asks = item("needs-you", { role: "drover", detail: "CSV or JSON?" });
  const station = stationFor(
    space("sp1", { terminals: [drover], inbox: [asks] }),
  );

  const [row] = station.rows;
  assert.deepEqual(row.drover, {
    status: "blocked",
    colour: "blocked",
    said: "",
  });
  assert.equal(row.waits[0].detail, "CSV or JSON?");
});

// What the drover's row says, for a drover that last said `message` beside `inbox`.
const saidBeside = (message, inbox, extra = {}) =>
  stationFor(
    space("sp1", {
      terminals: [agent("drover", "idle", { message })],
      inbox,
      ...extra,
    }),
  ).rows[0].drover.said;
const waitsOn = (detail) => item("needs-you", { role: "drover", detail });

test("stationOf leaves out what a drover said while an item shows it as a question or permission", () => {
  const message = "May I run\nthe tests?";

  assert.equal(saidBeside(message, [waitsOn(`question: ${message}`)]), "");
  assert.equal(saidBeside(message, [waitsOn(`permission: ${message}`)]), "");
  assert.equal(
    saidBeside(message, [waitsOn(`question: ${message}; not nudged`)]),
    "",
  );
});

test("stationOf shows what a drover said beside news it wasn't told, a pause, and a run's item", () => {
  const message = "Shall I run `heelr news read`?";
  const untold = item("untold", {
    role: "drover",
    detail: `ask it: ${message}`,
  });
  const same = item("needs-you", { run: "a", role: "worker", detail: message });
  const others = [item("paused"), same];

  assert.equal(saidBeside(message, [untold]), message);
  assert.equal(saidBeside(message, others, { state: "paused" }), message);
  assert.equal(saidBeside(message, []), message);
});

test("stationOf shows what a drover said when no item in sight holds the same message", () => {
  const message = "May I start it?";
  const runs = ["a", "b", "c"].map((run) => item("needs-you", { run }));
  const asks = waitsOn(`question: ${message}`);

  assert.equal(saidBeside(message, [waitsOn("permission")]), message);
  assert.equal(saidBeside(message, [...runs, asks]), message);
  assert.equal(saidBeside(message, [...runs.slice(1), asks]), "");
});

test("stationOf says nothing for a drover that's gone, beside its item", () => {
  const herd = { terminals: [runner("a", "working", { message: "Busy" })] };

  assert.equal(saidBeside("Busy", [item("no-drover")], herd), "");
});

test("stationOf calls an idle drover's space quiet, and keeps what the drover last said", () => {
  const message = "Shall I start the tests?";
  const station = stationFor(
    space("sp1", { terminals: [agent("drover", "idle", { message })] }),
  );

  const [row] = station.rows;
  assert.equal(row.move, "quiet");
  assert.deepEqual(row.drover, {
    status: "idle",
    colour: "idle",
    said: message,
  });
});

test("stationOf says a space has no drover, as urgent only while its herd lives", () => {
  const station = stationFor(
    space("herd", {
      terminals: [runner("a", "working")],
      inbox: [item("no-drover")],
    }),
    space("closed", { terminals: [], inbox: [item("failed", { run: "a" })] }),
  );

  assert.deepEqual(
    station.rows.map(({ drover }) => [drover.status, drover.colour]),
    [
      ["no drover", "blocked"],
      ["no drover", "dim"],
    ],
  );
});

test("stationOf shows a space that can't be read with why, and the others as they are", () => {
  const station = stationFor(
    space("bad", { space_name: null, terminals: [], error: "no\naccess" }),
    space("good"),
  );

  const [bad, good] = station.rows;
  assert.equal(bad.name, "bad");
  assert.equal(bad.error, "no access");
  assert.equal(bad.drover.status, "unknown");
  assert.equal(good.error, null);
});

test("stationOf shows what waits in the panel's words and colours, with how long", () => {
  const since = NOW - 5 * MIN;
  const station = stationFor(
    space("sp1", {
      inbox: [item("ready", { run: "a", since, detail: "read\n it" })],
    }),
  );

  assert.deepEqual(station.rows[0].waits, [
    {
      key: "a-ready",
      label: "label of ready",
      colour: "done",
      who: "a",
      age: "5 min",
      detail: "read it",
      progress: "",
    },
  ]);
});

test("stationOf shows a run in the inbox as one line, with its progress, and counts it once", () => {
  const progress = { done: 30, text: "Reading\nthe rows" };
  const station = stationFor(
    space("sp1", {
      terminals: [
        runner("a", "error", { progress, message: "exited with code 1" }),
        runner("b", "working"),
      ],
      inbox: [
        item("failed", { run: "a", detail: "exited with code 1" }),
        item("failed", { run: "gone" }),
      ],
    }),
  );

  const [row] = station.rows;
  assert.deepEqual(
    row.waits.map(({ who, detail, progress }) => [who, detail, progress]),
    [
      ["a", "exited with code 1", "30% Reading the rows"],
      ["gone", "", ""],
    ],
  );
  assert.deepEqual(
    row.runs.map(({ name }) => name),
    ["b"],
  );
  assert.equal(countsOf(station).runs, "3");
});

test("stationOf shows a run's progress, and how its review stands", () => {
  const news = (kind) => ({
    review_news: { kind, label: `label of ${kind}` },
  });
  const station = stationFor(
    space("sp1", {
      terminals: [
        runner("a", "working", {
          progress: { done: 40, text: "Moved two" },
          ...news("changes-requested"),
        }),
        runner("b", "idle", { ...news("reviewing"), message: "Waiting" }),
      ],
    }),
  );

  assert.deepEqual(station.rows[0].runs, [
    {
      name: "a",
      done: 40,
      text: "40% Moved two",
      state: { label: "label of changes-requested", colour: "working" },
    },
    {
      name: "b",
      done: null,
      text: "Waiting",
      state: { label: "label of reviewing", colour: "working" },
    },
  ]);
});

test("stationOf gives a run no state while its worker has gone on from a ready run", () => {
  const ready = { review_news: { kind: "ready", label: "ready" } };
  const station = stationFor(
    space("sp1", { terminals: [runner("a", "working", ready)] }),
  );

  assert.equal(station.rows[0].runs[0].state, null);
});

test("stationOf gives a drover's question no progress from a run named drover", () => {
  const progress = { done: 30, text: "Reading the rows" };
  const station = stationFor(
    space("sp1", {
      terminals: [
        agent("drover", "blocked"),
        runner("drover", "blocked", { progress }),
      ],
      inbox: [
        item("needs-you", { role: "drover" }),
        item("needs-you", { role: "worker", run: "drover" }),
      ],
    }),
  );

  assert.deepEqual(
    station.rows[0].waits.map(({ who, progress }) => [who, progress]),
    [
      ["drover", ""],
      ["drover", "30% Reading the rows"],
    ],
  );
});

test("stationOf shows a space's first three runs and waiting things, and counts the rest", () => {
  const names = (count) =>
    Array.from({ length: count }, (_, at) => `run-${at}`);
  const many = (count) =>
    space(`sp${count}`, {
      terminals: names(count).map((name) => runner(name, "working")),
      inbox: names(count).map((name) => item("ready", { run: `my-${name}` })),
    });
  const station = stationFor(many(3), many(4), many(9));

  assert.deepEqual(
    station.rows.map((row) => [
      row.runs.length,
      row.moreRuns,
      row.waits.length,
      row.moreWaits,
    ]),
    [
      [3, null, 3, null],
      [3, "1 more run", 3, "1 more thing waits"],
      [3, "6 more runs", 3, "6 more things wait"],
    ],
  );
  assert.equal(countsOf(station).runs, "32");
});

test("stationOf keeps an agent's text to one line of the longest a row holds", () => {
  const message = `<b>one</b>\n\ttwo ${"x".repeat(LONGEST_TEXT)}`;
  const station = stationFor(
    space("sp1", {
      space_name: " my\nspace ",
      terminals: [agent("drover", "idle", { message })],
    }),
  );

  const [row] = station.rows;
  assert.equal(row.name, "my space");
  assert.ok(row.drover.said.startsWith("<b>one</b> two xxx"));
  assert.equal(row.drover.said.length, LONGEST_TEXT);
  assert.ok(row.drover.said.endsWith("x…"));
});

test("stationOf opens a space the app has open, by the app's id, and no other", () => {
  const all = { schema: 1, spaces: [space("sp1"), space("sp2")] };

  const { rows } = stationOf([{ machine: "wsl", ok: true, all }], NOW, [
    "wsl/sp1",
    "sp2",
  ]);

  assert.deepEqual(
    rows.map(({ command, tooltip }) => [command, tooltip]),
    [
      [{ name: "space.select", args: { id: "wsl/sp1" } }, "Open name of sp1"],
      [null, "name of sp2 isn't open in Herdr"],
    ],
  );
});

test("stationOf keeps a machine's last rows when it can't be asked, and says how old they are", () => {
  const all = { schema: 1, spaces: [space("sp1")] };
  const good = { machine: "wsl", ok: true, at: NOW, all };
  const bad = { machine: "wsl", ok: false, error: "no core" };
  const never = { machine: null, ok: false, error: "no heelr" };

  const held = heldAnswers([good], [never, bad]);
  const again = heldAnswers(held, [never, bad]);
  const soon = stationOf(held, NOW, []);
  const later = stationOf(again, NOW + 2 * MIN, []);
  const back = heldAnswers(again, [good]);

  assert.deepEqual(movesOf(later), [["wsl/sp1", "quiet"]]);
  assert.deepEqual(soon.errors, [
    "couldn't ask heelr: no heelr",
    "couldn't ask heelr on wsl: no core. What it shows is under 1 min old",
  ]);
  assert.match(later.errors[1], /What it shows is 2 min old$/);
  assert.deepEqual(back, [good]);
});

test("stationOf says nothing of there being no space when a machine couldn't be asked", () => {
  const station = stationOf([{ machine: null, ok: false }], NOW, []);

  assert.equal(station.said, null);
  assert.deepEqual(station.errors, ["couldn't ask heelr: no answer"]);
});

test("stationKey changes with a status in any space, and not with a title", () => {
  const spaces = [sp1, { id: "sp2", machine: null }];
  const other = { ...worker("t9"), labels: { "herdr.space": "sp2" } };

  const before = stationKey([worker("t2"), other], spaces);
  const titled = stationKey([worker("t2"), { ...other, title: "x" }], spaces);
  const moved = stationKey([worker("t2"), { ...other, status: "z" }], spaces);

  assert.equal(titled, before);
  assert.notEqual(moved, before);
});

test("rows gives where a worker's review stands, first once its turn is over", () => {
  const says = {
    message: "tests pass",
    review_line: "1 fixed since round 1 · nothing for you to decide",
  };
  const line = (status, extra) =>
    rows(report(terminal("t1", status, extra)))[0].line;

  assert.equal(
    line("working", says),
    "tests pass  1 fixed since round 1 · nothing for you to decide",
  );
  assert.equal(
    line("done", says),
    "1 fixed since round 1 · nothing for you to decide  tests pass",
  );
  assert.equal(line("done", { message: "tests pass" }), "tests pass");
});

const opened = { folder: "/pr/1", repository: "contoso/site", number: 1 };
const reavr = (extra = {}) => ({
  id: "sp1",
  name: "PR Reavr",
  machine: null,
  tabs: [{ id: "tb1" }],
  ...extra,
});

test("pullOutcome gives the review heelr opened", () => {
  const stdout = JSON.stringify({ schema: 1, ...opened });

  const outcome = pullOutcome({ ok: true, stdout }, 5);

  assert.deepEqual(outcome, { ok: true, pull: { schema: 1, ...opened } });
});

test("pullOutcome gives heelr's reason, or says the download took too long", () => {
  const failed = (error, took) => pullOutcome({ ok: false, error }, took).error;

  const refused = failed("Error: that isn't a link\n\nCaused by:\n  0: no", 5);
  const late = failed("couldn't run heelr: timeout", PULL_MS);

  assert.equal(refused, "that isn't a link: no");
  assert.match(late, /over 10 minutes.*heelr pr review/);
});

test("pullOutcome refuses output it can't read, and another schema", () => {
  for (const stdout of ["", "null", '{"schema":2}'])
    assert.deepEqual(pullOutcome({ ok: true, stdout }, 5), {
      ok: false,
      error: "This mod can't read what heelr printed",
    });
});

test("reavrAt finds the space and the tab by the ids heelr recorded", () => {
  const record = { space: "sp1", tabs: { "/pr/1": "tb1", "/pr/2": "gone" } };

  const found = reavrAt(record, [reavr()], "/pr/1");
  const named = reavrAt(record, [reavr({ name: "Reavr" })], "/pr/1");
  const closedTab = reavrAt(record, [reavr()], "/pr/2");

  assert.deepEqual(found, { space: "sp1", tab: "tb1" });
  // One that was made under the old name.
  assert.deepEqual(named, found);
  assert.deepEqual(closedTab, { space: "sp1", tab: null });
});

test("reavrAt finds nothing once the space is closed, though yours has its name", () => {
  const record = { space: "sp1", tabs: { "/pr/1": "tb1" } };

  const at = reavrAt(record, [reavr({ id: "sp2" })], "/pr/1");

  assert.deepEqual(at, { space: null, tab: null });
});

test("reavrAt reads a spoiled record as none, or keeps the space it names", () => {
  for (const record of [null, undefined, "junk", 5, [], {}, { space: 1 }])
    assert.deepEqual(reavrAt(record, [reavr()], "/pr/1"), {
      space: null,
      tab: null,
    });
  assert.deepEqual(reavrAt({ space: "sp1" }, [reavr()], "/pr/1"), {
    space: "sp1",
    tab: null,
  });
});

test("madeReavr is the one new space here with the name and a tab", () => {
  const made = reavr({ id: "sp2" });
  const others = [
    reavr(),
    reavr({ id: "sp3", name: "web" }),
    reavr({ id: "sp4", machine: "box" }),
    reavr({ id: "sp5", tabs: [] }),
    reavr({ id: "sp7", name: "Reavr" }),
  ];

  assert.equal(madeReavr(["sp1"], [...others, made]), made);
  assert.equal(madeReavr(["sp1"], others), undefined);
  assert.equal(madeReavr(["sp1"], [made, reavr({ id: "sp6" })]), undefined);
});

test("pullTab names the pull request and gives the pane a folder alone", () => {
  assert.deepEqual(pullTab("sp1", opened), {
    space: "sp1",
    mod: "heelr-review",
    name: "🔍 contoso/site#1",
    props: { folder: "/pr/1" },
    focus: false,
  });
});

test("madeTab is the new tab of that name, and no other that opened meanwhile", () => {
  const old = { id: "t1", name: "🔍 contoso/site#1" };
  const yours = { id: "t2", name: "2" };
  const made = { id: "t3", name: "🔍 contoso/site#1" };

  assert.equal(madeTab(["t1"], [old, yours, made], made.name), "t3");
  assert.equal(madeTab(["t1"], [old, yours], made.name), undefined);
});

test("holdsPulls is true of the recorded space alone, while it has no drover", () => {
  const down = { state: "down" };

  assert.equal(holdsPulls({ space: "sp1" }, { id: "sp1" }, down), true);
  assert.equal(holdsPulls({ space: "sp1" }, { id: "sp2" }, down), false);
  assert.equal(
    holdsPulls({ space: "sp1" }, { id: "sp1" }, { state: "up" }),
    false,
  );
  assert.equal(holdsPulls({}, undefined, down), false);
});

test("columnCommand hides the column once neither panel shows, and shows it again", () => {
  const layout = (/** @type {boolean[]} */ panels, hidden = false) => ({
    id: "root",
    children: [
      { id: "main" },
      { id: COLUMN, hidden, children: panels.map((hidden) => ({ hidden })) },
    ],
  });
  const command = (/** @type {string} */ name) => ({
    name,
    args: { id: COLUMN },
  });

  assert.deepEqual(columnCommand(layout([true, true])), command("layout.hide"));
  assert.deepEqual(
    columnCommand(layout([true, false], true)),
    command("layout.show"),
  );
  assert.equal(columnCommand(layout([true, false])), null);
  assert.equal(columnCommand(layout([true, true], true)), null);
  assert.equal(columnCommand(null), null);
});
