import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import test from "node:test";

import {
  DRAWN,
  FILES_DRAWN,
  WIDTH_SHARE,
  age,
  canClose,
  canRemove,
  candidates,
  changedLine,
  cleanArgs,
  closedNotice,
  current,
  dialogSize,
  drawn,
  fileArgs,
  fileKey,
  groups,
  headerLine,
  messageLine,
  openFiles,
  page,
  parseCleaned,
  parseFile,
  removedLine,
  sizeText,
  summary,
  timeText,
  toggled,
  triesNext,
  unlistedLine,
  unreadableLine,
} from "./logic.js";
import { dialogSize as debugSize } from "../heelr-debug/logic.js";
import { dialogSize as settingsSize } from "../heelr-settings/logic.js";
import { KEYS as declaredKeys } from "./logic.js";
import { undeclared } from "../handled-keys.mjs";

const MINUTE = 60000;
const DAY = 24 * 60 * MINUTE;
const NOW = Date.UTC(2026, 11, 15, 12, 0, 0);

const file = (path, extra = {}) => ({
  path,
  size: 2048,
  written: NOW - 2 * DAY,
  ...extra,
});

const run = (name, extra = {}) => ({
  run: name,
  news: [
    {
      at: NOW - 3 * DAY,
      kind: "failed",
      run: name,
      address: "t3",
      detail: "exited with code 1",
      label: "failed",
    },
    {
      at: NOW - 4 * DAY,
      kind: "ready",
      run: name,
      address: "t3",
      detail: null,
      label: "ready",
    },
  ],
  progress: [
    { run: name, at: NOW - 3 * DAY, text: "Moved two anchors", done: 40 },
    { run: name, at: NOW - 4 * DAY, text: "started", done: null },
  ],
  sessions: [
    {
      at: NOW - 4 * DAY,
      role: "worker",
      reviewer: null,
      reviewer_title: null,
      round: null,
      agent: "claude-code",
      session: "0b9f",
    },
  ],
  brief: file(`briefs/${name}.md`),
  more_news: 0,
  more_progress: 0,
  more_sessions: 0,
  ...extra,
});

const review = (worktree, extra = {}) => ({
  worktree,
  root: `/work/${worktree}`,
  rounds: [
    { n: 1, at: NOW - 6 * DAY, base: "aaaaaaaaaa", snapshot: "bbbbbbbbbb" },
    { n: 2, at: NOW - 5 * DAY, base: "aaaaaaaaaa", snapshot: "cccccccccc" },
  ],
  refs: 2,
  sessions: [
    {
      at: NOW - 5 * DAY,
      role: "reviewer",
      reviewer: "security",
      reviewer_title: "security reviewer",
      round: 2,
      agent: null,
      session: "7d3b",
    },
  ],
  files: [file(`reviews/${worktree}.jsonl`)],
  more_rounds: 0,
  more_sessions: 0,
  more_files: 0,
  ...extra,
});

const space = (id, extra = {}) => ({
  space: id,
  demo: null,
  name: "Notes",
  folder: "/work/notes",
  unread: [
    {
      id: "L2",
      at: NOW - DAY,
      run: "fix",
      happened: "The check needs a tool",
      helped: "Naming it in AGENTS.md",
    },
  ],
  suggestions: [],
  reflections: ["reflections/1.md"],
  files: [file("reflections/1.md"), file("news.jsonl")],
  more_unread: 0,
  more_suggestions: 0,
  more_files: 0,
  ...extra,
});

/** What `heelr clean --json` prints for these items. */
const listed = (items = {}, extra = {}) => {
  const all = {
    listed: "abc-0-0",
    runs: [],
    reviews: [],
    closed: [],
    log: [],
    more_runs: 0,
    more_reviews: 0,
    more_closed: 0,
    more_lines: 0,
    ...items,
  };
  return {
    schema: 1,
    space: "sp1",
    removed: false,
    changed: false,
    removing: false,
    failed: null,
    runs: all.runs.map((one) => one.run),
    reviews: all.reviews.map((one) => one.worktree),
    closed: all.closed.filter((one) => !one.demo).map((one) => one.space),
    demos: all.closed.flatMap((one) => one.demo ?? []),
    log: all.log.length,
    news: all.runs.flatMap((one) => one.news).length,
    progress: all.runs.flatMap((one) => one.progress).length,
    sessions: all.runs.flatMap((one) => one.sessions).length,
    review_sessions: all.reviews.flatMap((one) => one.sessions).length,
    items: all,
    ...extra,
  };
};

const everything = () =>
  listed({
    runs: [run("old"), run("older")],
    reviews: [review("gone")],
    closed: [space("sp2")],
    log: [
      { at: NOW - 8 * DAY, text: "second" },
      { at: NOW - 9 * DAY, text: "first\nof two" },
    ],
  });

const partOf = (shown, id) => shown.parts.find((one) => one.id === id);

test("candidates tries the program that last started first", () => {
  const fresh = candidates(undefined);
  const known = candidates(".local/bin/heelr");
  const other = candidates("elsewhere");

  assert.deepEqual(fresh, ["heelr", ".local/bin/heelr"]);
  assert.deepEqual(known, [".local/bin/heelr", "heelr"]);
  assert.deepEqual(other, fresh);
});

test("cleanArgs only lists without a list to remove, and names the list with one", () => {
  const list = cleanArgs("wsl/sp1", null);
  const remove = cleanArgs("wsl/sp1", "abc-2-9");

  assert.deepEqual(list, ["clean", "--json", "--space", "wsl/sp1"]);
  assert.deepEqual(remove, [...list, "--yes", "--listed", "abc-2-9"]);
});

test("cleanArgs never removes without naming a list, even an empty one", () => {
  const args = cleanArgs("sp1", "");

  assert.deepEqual(args.slice(-2), ["--listed", ""]);
});

test("fileArgs name the file and the space that holds it", () => {
  const args = fileArgs({ space: "sp2", demo: null, path: "briefs/old.md" });

  assert.deepEqual(args, [
    "state",
    "--file",
    "briefs/old.md",
    "--json",
    "--space",
    "sp2",
  ]);
});

test("fileArgs name the demo that kept the file", () => {
  const args = fileArgs({ space: "heelr-demo", demo: 7, path: "news.jsonl" });

  assert.deepEqual(args.slice(-2), ["--demo", "7"]);
  assert.ok(!args.includes("--space"));
});

test("groups and page show a demo that ended apart from the closed spaces", () => {
  const demo = Date.UTC(2026, 11, 14, 9, 30, 5);
  const list = listed({
    closed: [space("sp2"), space("heelr-demo", { demo, name: null })],
  });

  const shown = groups(list, NOW);
  const ended = page(list, `demo:${demo}`, NOW);

  assert.deepEqual(
    shown.map((group) => [group.title, group.items.map((item) => item.label)]),
    [
      ["Spaces that have closed", ["Notes"]],
      ["Demos that ended", ["2026-12-14 09:30:05 UTC"]],
    ],
  );
  assert.equal(shown[1].items[0].about, "1 unread learning");
  assert.equal(summary(list), "1 space that has closed and 1 demo that ended");
  assert.equal(ended.title, "The demo of 2026-12-14 09:30:05 UTC");
  assert.match(ended.about, /ran in space heelr-demo, and has ended/);
  assert.equal(partOf(ended, "unread").note, "They go with the demo.");
  assert.deepEqual(
    ended.parts.flatMap((part) => part.files).map((row) => row.demo),
    [demo, demo],
  );
});

test("parseCleaned reads a list, and what a removal removed", () => {
  const list = parseCleaned(JSON.stringify(everything()));
  const removed = parseCleaned(
    JSON.stringify(listed({}, { removed: true, items: null })),
  );

  assert.equal(list.ok, true);
  assert.equal(list.removed, null);
  assert.equal(list.list.items.listed, "abc-0-0");
  assert.equal(removed.ok, true);
  assert.equal(removed.removed.removed, true);
});

test("parseCleaned takes a refused removal for the new list", () => {
  const refused = parseCleaned(
    JSON.stringify(listed({ runs: [run("old")] }, { changed: true })),
  );

  assert.equal(refused.removed, null);
  assert.equal(refused.list.changed, true);
});

test("parseCleaned refuses another schema, what isn't JSON, and a list with no items", () => {
  const newer = parseCleaned(JSON.stringify(listed({}, { schema: 2 })));
  const broken = parseCleaned("heelr: no such command");
  const empty = parseCleaned("null");
  const older = parseCleaned(JSON.stringify(listed({}, { items: undefined })));

  assert.equal(
    newer.error,
    "this mod reads clean schema 1, and heelr printed schema 2",
  );
  assert.equal(broken.error, "heelr printed something that isn't JSON");
  assert.match(empty.error, /printed schema undefined$/);
  assert.match(older.error, /install the CLI and the mods from one checkout$/);
});

test("summary counts each kind of thing that would go", () => {
  const all = summary(everything());
  const one = summary(listed({ runs: [run("old")] }));
  const two = summary(
    listed({ reviews: [review("a"), review("b")], closed: [space("sp2")] }),
  );

  assert.equal(
    all,
    "2 runs that are over, 1 review of a worktree that's gone, 1 space that has closed, and 2 old lines of the watcher's log",
  );
  assert.equal(one, "1 run that is over");
  assert.equal(
    two,
    "2 reviews of worktrees that are gone and 1 space that has closed",
  );
});

test("summary says when there's nothing to clean up, and nothing can be removed", () => {
  const list = listed();

  assert.equal(summary(list), "Nothing to clean up");
  assert.equal(canRemove(list, null), false);
  assert.deepEqual(groups(list, NOW), []);
  assert.equal(current([], null), null);
  assert.equal(page(list, null, NOW), null);
});

test("canRemove waits for a list, and for heelr to finish", () => {
  const results = [
    canRemove(null, null),
    canRemove(everything(), "list"),
    canRemove(everything(), "remove"),
    canRemove(everything(), "watch"),
    canRemove(everything(), null),
    canRemove(listed({ log: [{ at: 1, text: "old" }] }), null),
  ];

  assert.deepEqual(results, [false, false, false, false, true, true]);
});

test("removedLine says what went", () => {
  const removed = removedLine({ ...everything(), removed: true });
  const none = removedLine(listed({}, { removed: true }));

  assert.match(
    removed,
    /^Removed what's left of 2 runs that are over, .*log\.$/,
  );
  assert.equal(none, "Nothing was left to remove.");
});

test("changedLine says nothing was removed when the list changed", () => {
  const same = changedLine(everything());
  const changed = changedLine(
    listed({ runs: [run("new")] }, { changed: true }),
  );
  const gone = changedLine(listed({}, { changed: true }));

  assert.equal(same, null);
  assert.match(changed, /^Nothing was removed, because something changed/);
  assert.match(gone, /already gone\.$/);
});

test("unreadableLine counts the lines that go and that heelr couldn't read", () => {
  const list = everything();

  const all = unreadableLine(list);
  const news = unreadableLine({ ...list, news: list.news + 1 });
  const more = unreadableLine({
    ...list,
    progress: list.progress + 1,
    sessions: list.sessions + 1,
    review_sessions: list.review_sessions + 1,
  });

  assert.equal(all, null);
  assert.match(news, /^1 line that this heelr can't read goes too/);
  assert.match(more, /^3 lines that this heelr can't read go too/);
});

test("groups list every item under its kind", () => {
  const all = groups(everything(), NOW);

  assert.deepEqual(
    all.map((group) => [group.id, group.items.map((item) => item.id)]),
    [
      ["runs", ["run:old", "run:older"]],
      ["reviews", ["review:gone"]],
      ["closed", ["space:sp2"]],
      ["log", ["log"]],
    ],
  );
  assert.deepEqual(
    all.flatMap((group) =>
      group.items.map((item) => [item.label, item.about, item.alert]),
    ),
    [
      ["old", "failed · 3 d", false],
      ["older", "failed · 3 d", false],
      ["gone", "2 rounds · 5 d", false],
      ["Notes", "1 unread learning", true],
      ["Old lines", "2 lines", false],
    ],
  );
});

test("groups leave out a kind that has nothing", () => {
  const all = groups(listed({ reviews: [review("gone")] }), NOW);

  assert.deepEqual(
    all.map((group) => group.id),
    ["reviews"],
  );
});

test("groups date a run that left only a brief by the brief", () => {
  const bare = run("bare", { news: [], progress: [], sessions: [] });

  const [group] = groups(listed({ runs: [bare] }), NOW);

  assert.equal(group.items[0].about, "2 d");
});

test("groups name a closed space by its id when its name isn't known", () => {
  const bare = space("sp2", { name: null, unread: [] });

  const [group] = groups(listed({ closed: [bare] }), NOW);

  assert.equal(group.items[0].label, "sp2");
  assert.equal(group.items[0].about, "2 files · 2 d");
  assert.equal(group.items[0].alert, false);
});

const suggestion = {
  id: "1.2",
  at: NOW - DAY,
  target: "repository",
  where: "AGENTS.md",
  summary: "It names no tool",
  change: "Name the tool",
};

test("groups count a closed space's unread suggestions, with its learnings and alone", () => {
  const both = space("sp2", { suggestions: [suggestion], more_suggestions: 1 });
  const alone = space("sp3", { unread: [], suggestions: [suggestion] });

  const [group] = groups(listed({ closed: [both, alone] }), NOW);

  assert.deepEqual(
    group.items.map((item) => [item.about, item.alert]),
    [
      ["1 unread learning · 2 unread suggestions", true],
      ["1 unread suggestion", true],
    ],
  );
});

test("current keeps the picked item, and falls back to the first", () => {
  const all = groups(everything(), NOW);

  assert.equal(current(all, null), "run:old");
  assert.equal(current(all, "space:sp2"), "space:sp2");
  assert.equal(current(all, "run:removed"), "run:old");
});

test("page shows a run's news, progress, brief, and sessions", () => {
  const shown = page(everything(), "run:old", NOW);

  assert.equal(shown.title, "old");
  assert.deepEqual(
    shown.parts.map((one) => one.id),
    ["news", "progress", "brief", "sessions"],
  );
  assert.deepEqual(partOf(shown, "news").lines, [
    { at: NOW - 3 * DAY, lead: "failed", text: "exited with code 1" },
    { at: NOW - 4 * DAY, lead: "ready", text: "" },
  ]);
  assert.deepEqual(partOf(shown, "progress").lines, [
    { at: NOW - 3 * DAY, lead: "40%", text: "Moved two anchors" },
    { at: NOW - 4 * DAY, lead: "", text: "started" },
  ]);
  assert.deepEqual(partOf(shown, "brief").files, [
    {
      space: "sp1",
      demo: null,
      path: "briefs/old.md",
      name: "briefs/old.md",
      about: "2 KiB · 2 d",
      open: true,
    },
  ]);
  assert.deepEqual(partOf(shown, "sessions").lines, [
    { at: NOW - 4 * DAY, lead: "worker", text: "claude-code · 0b9f" },
  ]);
});

test("page says None for each thing a run didn't leave", () => {
  const bare = run("bare", {
    news: [],
    progress: [],
    sessions: [],
    brief: null,
  });

  const shown = page(listed({ runs: [bare] }), "run:bare", NOW);

  assert.deepEqual(
    shown.parts.map((one) => one.note),
    ["None", "None", "None", "None"],
  );
  assert.deepEqual(partOf(shown, "brief").files, []);
});

test("page shows a review's rounds, the newest first, its sessions, and its files", () => {
  const shown = page(everything(), "review:gone", NOW);

  assert.match(shown.about, /\/work\/gone, is gone\./);
  assert.match(
    shown.about,
    /2 git refs that keep its rounds' commits go too\.$/,
  );
  assert.deepEqual(partOf(shown, "rounds").lines, [
    { at: NOW - 5 * DAY, lead: "round 2", text: "ccccccc against aaaaaaa" },
    { at: NOW - 6 * DAY, lead: "round 1", text: "bbbbbbb against aaaaaaa" },
  ]);
  assert.deepEqual(partOf(shown, "sessions").lines, [
    { at: NOW - 5 * DAY, lead: "security reviewer · round 2", text: "7d3b" },
  ]);
  assert.deepEqual(
    partOf(shown, "files").files.map((one) => [one.path, one.open]),
    [["reviews/gone.jsonl", false]],
  );
});

test("page leaves out the refs and the sessions a review doesn't have", () => {
  const bare = review("gone", { refs: 0, sessions: [] });

  const shown = page(listed({ reviews: [bare] }), "review:gone", NOW);

  assert.match(shown.about, /its files go\.$/);
  assert.equal(partOf(shown, "sessions").note, "None");
});

test("page shows a closed space's unread learnings and reflections before its files", () => {
  const shown = page(everything(), "space:sp2", NOW);

  assert.equal(shown.title, "Notes (sp2)");
  assert.match(
    shown.about,
    /can't be got back\. Its drover ran in \/work\/notes\.$/,
  );
  assert.deepEqual(
    shown.parts.map((one) => [one.id, one.alert]),
    [
      ["unread", true],
      ["reflections", true],
      ["files", false],
    ],
  );
  assert.deepEqual(partOf(shown, "unread").lines, [
    {
      at: NOW - DAY,
      lead: "L2 · fix",
      text: "The check needs a tool\nWhat would have helped: Naming it in AGENTS.md",
    },
  ]);
  const [reflection] = partOf(shown, "reflections").files;
  assert.deepEqual(
    [reflection.space, reflection.path, reflection.open],
    ["sp2", "reflections/1.md", true],
  );
  assert.deepEqual(
    partOf(shown, "files").files.map((one) => one.path),
    ["news.jsonl"],
  );
});

test("page shows a closed space's unread suggestions after its learnings", () => {
  const one = space("sp2", { suggestions: [suggestion] });

  const shown = page(listed({ closed: [one] }), "space:sp2", NOW);

  assert.deepEqual(
    shown.parts.map((part) => [part.id, part.alert]),
    [
      ["unread", true],
      ["suggestions", true],
      ["reflections", true],
      ["files", false],
    ],
  );
  const { note, lines } = partOf(shown, "suggestions");
  assert.equal(note, "They go with the space.");
  assert.deepEqual(lines, [
    {
      at: NOW - DAY,
      lead: "1.2 · repository · AGENTS.md",
      text: "It names no tool\nWhat to change: Name the tool",
    },
  ]);
});

test("page shows a closed space with no name, learnings, or files", () => {
  const bare = space("sp2", {
    name: null,
    folder: null,
    unread: [],
    reflections: [],
    files: [],
  });

  const shown = page(listed({ closed: [bare] }), "space:sp2", NOW);

  assert.equal(shown.title, "sp2");
  assert.match(shown.about, /can't be got back\.$/);
  assert.deepEqual(
    shown.parts.map((one) => [one.id, one.note]),
    [["files", "None"]],
  );
});

test("page leaves the run out of the lead of a learning that names none", () => {
  const [learning] = space("sp2").unread;
  const bare = space("sp2", { unread: [{ ...learning, run: null }] });

  const shown = page(listed({ closed: [bare] }), "space:sp2", NOW);

  assert.equal(partOf(shown, "unread").lines[0].lead, "L2");
});

test("page shows every old line of the watcher's log", () => {
  const shown = page(everything(), "log", NOW);

  assert.deepEqual(partOf(shown, "lines").lines, [
    { at: NOW - 8 * DAY, lead: "", text: "second" },
    { at: NOW - 9 * DAY, lead: "", text: "first\nof two" },
  ]);
});

test("page calls a session by which reviewer it was, and any other by its role", () => {
  const session = { at: NOW, round: 1, agent: null, session: "7d3b" };
  const sessions = [
    { role: "reviewer", reviewer: "spec", reviewer_title: "`spec` reviewer" },
    { role: "reviewer", reviewer: null, reviewer_title: null },
    { role: "security", reviewer: null, reviewer_title: null },
    { role: "verifier", reviewer: null, reviewer_title: null },
  ].map((who) => ({ ...session, ...who }));
  const list = listed({ reviews: [review("gone", { sessions })] });

  const shown = page(list, "review:gone", NOW);

  assert.deepEqual(
    partOf(shown, "sessions").lines.map((line) => line.lead),
    [
      "`spec` reviewer · round 1",
      "reviewer · round 1",
      "security · round 1",
      "verifier · round 1",
    ],
  );
});

test("openFiles gives what's open at first and what was opened, without what was closed", () => {
  const shown = page(everything(), "space:sp2", NOW);
  const [reflection] = partOf(shown, "reflections").files;
  const [news] = partOf(shown, "files").files;
  const paths = (turned) => openFiles(shown, turned).map((one) => one.path);

  assert.deepEqual(paths(new Set()), ["reflections/1.md"]);
  assert.deepEqual(paths(new Set([fileKey(news)])), [
    "reflections/1.md",
    "news.jsonl",
  ]);
  assert.deepEqual(paths(new Set([fileKey(reflection)])), []);
  assert.deepEqual(openFiles(null, new Set()), []);
});

test("fileKey tells the same path in two spaces, and in two demos of one space, apart", () => {
  const keys = [
    { space: "sp1", demo: null, path: "news.jsonl" },
    { space: "sp2", demo: null, path: "news.jsonl" },
    { space: "sp2", demo: 1, path: "news.jsonl" },
    { space: "sp2", demo: 2, path: "news.jsonl" },
  ].map(fileKey);

  assert.equal(new Set(keys).size, 4);
});

test("toggled adds a key, and takes it out again, in a set of its own", () => {
  const none = new Set();

  const one = toggled(none, "a");
  const back = toggled(one, "a");

  assert.deepEqual([...one], ["a"]);
  assert.equal(none.size, 0);
  assert.equal(back.size, 0);
});

test("drawn gives the first lines, and says how many more a click shows", () => {
  const lines = Array.from({ length: 2 * DRAWN + 5 }, (_, at) => at);

  const first = drawn(lines, undefined, DRAWN);
  const more = drawn(lines, first.next, DRAWN);
  const all = drawn(lines, more.next, DRAWN);

  assert.deepEqual(first.shown, lines.slice(0, DRAWN));
  assert.equal(first.label, "Show 200 more of 205");
  assert.equal(more.shown.length, 2 * DRAWN);
  assert.equal(more.label, "Show 5 more of 5");
  assert.equal(all.shown.length, lines.length);
  assert.equal(all.label, null);
});

test("drawn takes fewer files than lines", () => {
  const files = Array.from({ length: 300 }, (_, at) => at);

  const { shown, next } = drawn(files, undefined, FILES_DRAWN);

  assert.equal(shown.length, 50);
  assert.equal(next, 100);
});

test("triesNext goes on to the next program only when the first didn't start", () => {
  const missing = "cannot run heelr: No such file or directory";
  const local = "heelr took longer than 120 s and was stopped";
  const remote = "heelr took longer than 120 s on windows and was stopped";

  assert.equal(triesNext(missing, false), true);
  assert.equal(triesNext(local, false), false);
  assert.equal(triesNext(remote, false), false);
});

test("triesNext never runs a removal again, whatever stopped it", () => {
  const results = [
    "heelr took longer than 120 s and was stopped",
    "hc exec: the machine went away",
  ].map((refused) => triesNext(refused, true));

  assert.deepEqual(results, [false, false]);
});

test("canClose keeps the dialog open only while its own call removes", () => {
  const results = [null, "list", "remove", "watch"].map(canClose);

  assert.deepEqual(results, [true, true, false, true]);
});

test("parseCleaned tells a removal that runs from a list", () => {
  const running = { schema: 1, removed: false, removing: true, items: null };

  const result = parseCleaned(JSON.stringify(running));

  assert.deepEqual(result, { ok: true, removed: null, removing: true });
});

test("messageLine says how the last clean-up failed, beside what can't be shown", () => {
  const list = everything();
  const failed = { ...list, failed: "git refused." };

  const lines = [
    list,
    failed,
    { ...failed, news: list.news + 1 },
    { ...failed, changed: true },
  ].map((list) => messageLine({ error: null, list }));

  const said = "The last clean-up failed: git refused. This is what's left.";
  assert.equal(lines[0], null);
  assert.equal(lines[1], said);
  assert.equal(
    lines[2],
    `${said} 1 line that this heelr can't read goes too, and can't be shown.`,
  );
  assert.match(lines[3], /^Nothing was removed/);
});

test("messageLine says what can't be shown after any reason", () => {
  const list = everything();
  const cut = {
    ...list,
    news: list.news + 1,
    items: { ...list.items, more_closed: 2 },
  };
  const changed = { ...cut, changed: true };
  const hidden = `${unlistedLine(cut)} ${unreadableLine(cut)}`;

  const refused = messageLine({ error: null, list: changed });
  const broke = messageLine({ error: "git refused", list: cut });
  const alone = messageLine({ error: "git refused", list });
  const listless = messageLine({ error: "git refused", list: null });
  const quiet = messageLine({ error: null, list: null });

  assert.match(
    hidden,
    /^2 more closed spaces or ended demos go too.*1 line that this heelr/,
  );
  assert.equal(refused, `${changedLine(changed)} ${hidden}`);
  assert.equal(broke, `git refused. ${hidden}`);
  assert.equal(alone, "git refused");
  assert.equal(listless, "git refused");
  assert.equal(quiet, null);
});

test("messageLine puts the dialog's own error before a list that changed or failed", () => {
  const list = everything();
  const changed = { ...list, changed: true };
  const failed = { ...list, failed: "the disk is full." };

  const lines = [changed, failed].map((list) =>
    messageLine({ error: "git refused", list }),
  );

  assert.match(changedLine(changed) ?? "", /^Nothing was removed/);
  assert.deepEqual(lines, ["git refused", "git refused"]);
});

test("headerLine has a spinner while heelr lists or removes, whoever started it, and at no other time", () => {
  const list = everything();
  const removed = { ...list, removed: true };

  const lines = [
    { busy: "list", list: null, removed: null },
    { busy: "remove", list, removed: null },
    { busy: "remove", list: null, removed: null },
    { busy: "watch", list: null, removed: null },
    { busy: null, list, removed: null },
    { busy: null, list: null, removed },
    { busy: null, list: null, removed: null },
  ].map(headerLine);

  assert.deepEqual(lines, [
    { text: "Asking heelr", waits: true },
    { text: "Removing", waits: true },
    { text: "Removing", waits: true },
    { text: "Removing", waits: true },
    { text: summary(list), waits: false },
    { text: removedLine(removed), waits: false },
    { text: "", waits: false },
  ]);
});

test("closedNotice says a removal goes on, and nothing at any other time", () => {
  const idle = closedNotice(null);
  const listing = closedNotice("list");
  const removing = closedNotice("remove");
  const watching = closedNotice("watch");

  assert.equal(idle, null);
  assert.equal(listing, null);
  assert.equal(removing.title, "Heelr is still cleaning up");
  assert.deepEqual(removing.action, {
    name: "mod.open",
    args: { name: "heelr-clean" },
  });
  assert.deepEqual(watching, removing);
});

test("page says how many lines and files the list left out of each part", () => {
  const cut = (item, counts) => ({ ...item, ...counts });
  const list = listed({
    runs: [
      cut(run("old"), { more_news: 1, more_progress: 1200, more_sessions: 2 }),
    ],
    reviews: [
      cut(review("gone"), { more_rounds: 3, more_sessions: 1, more_files: 4 }),
    ],
    closed: [
      cut(space("sp2"), {
        more_unread: 5,
        more_suggestions: 7,
        more_files: 6,
      }),
    ],
  });
  const note = (id, part) => partOf(page(list, id, NOW), part).note;
  const tail = "too. There are too many to show.";

  assert.equal(note("run:old", "news"), `1 older piece of news goes ${tail}`);
  assert.equal(note("run:old", "progress"), `1,200 older lines go ${tail}`);
  assert.equal(note("run:old", "sessions"), `2 older sessions go ${tail}`);
  assert.equal(note("review:gone", "rounds"), `3 later rounds go ${tail}`);
  assert.equal(note("review:gone", "sessions"), `1 older session goes ${tail}`);
  assert.equal(note("review:gone", "files"), `4 files go ${tail}`);
  assert.equal(note("space:sp2", "unread"), `5 later learnings go ${tail}`);
  assert.equal(
    note("space:sp2", "suggestions"),
    `7 later suggestions go ${tail}`,
  );
  assert.equal(note("space:sp2", "files"), `6 files go ${tail}`);
});

test("groups and page show a closed space whose learnings were all left out", () => {
  const bare = space("sp2", { unread: [], more_unread: 5 });
  const list = listed({ closed: [bare] });

  const [item] = groups(list, NOW)[0].items;
  const shown = partOf(page(list, "space:sp2", NOW), "unread");

  assert.deepEqual([item.about, item.alert], ["5 unread learnings", true]);
  assert.match(shown.note, /^5 later learnings go too\./);
});

test("page names every reflection, though its file was left out of the list", () => {
  const cut = space("sp2", {
    reflections: ["reflections/1.md", "reflections/2.md"],
    files: [file("briefs/a.md"), file("reflections/1.md")],
    more_files: 4,
  });
  const only = { ...cut, more_files: 1 };
  const pageOf = (one) => page(listed({ closed: [one] }), "space:sp2", NOW);

  const reflections = partOf(pageOf(cut), "reflections");

  assert.deepEqual(
    reflections.files.map(({ space, path, open }) => [space, path, open]),
    [
      ["sp2", "reflections/1.md", true],
      ["sp2", "reflections/2.md", true],
    ],
  );
  assert.deepEqual(
    reflections.files.map((one) => one.about),
    ["2 KiB · 2 d", ""],
  );
  // The reflection is named, so it isn't one of the files that go unnamed.
  assert.match(partOf(pageOf(cut), "files").note, /^3 files go too\./);
  assert.equal(partOf(pageOf(only), "files").note, "");
});

test("groups counts a closed space's files with the ones left out", () => {
  const list = listed({
    closed: [space("sp2", { unread: [], more_files: 40 })],
  });

  const [item] = groups(list, NOW)[0].items;

  assert.match(item.about, /^42 files/);
});

test("messageLine says what whole items the list left out, and calls none of it unreadable", () => {
  const list = everything();
  const cut = {
    ...list,
    progress: list.progress + 900,
    sessions: list.sessions + 7,
    items: { ...list.items, more_runs: 2, more_closed: 1, more_lines: 7 },
  };
  cut.items.runs = [
    { ...list.items.runs[0], more_progress: 900 },
    list.items.runs[1],
  ];
  const one = {
    ...list,
    review_sessions: list.review_sessions + 3,
    items: {
      ...list.items,
      reviews: [{ ...list.items.reviews[0], more_sessions: 3 }],
      more_reviews: 1,
    },
  };

  const tail = "too, with everything in them. There are too many to show.";
  assert.equal(
    messageLine({ error: null, list: cut }),
    `2 more runs, 1 more closed space or ended demo go ${tail}`,
  );
  assert.equal(
    messageLine({ error: null, list: one }),
    `1 more review goes ${tail}`,
  );
});

test("page and groups count the old lines of a log too long to show", () => {
  const list = { ...everything(), log: 1202 };

  const [line] = groups(list, NOW).at(-1).items;
  const shown = partOf(page(list, "log", NOW), "lines");
  const one = partOf(page({ ...list, log: 3 }, "log", NOW), "lines");
  const none = { ...list, items: { ...list.items, log: [] } };

  assert.equal(line.about, "1,202 lines");
  assert.equal(shown.lines.length, 2);
  assert.match(shown.note, /^1,200 older lines go too\./);
  assert.match(one.note, /^1 older line goes too\./);
  assert.equal(groups(none, NOW).at(-1).id, "log");
  assert.equal(partOf(page(everything(), "log", NOW), "lines").note, "");
});

const printed = (kind, text, extra = {}) =>
  JSON.stringify({
    schema: 1,
    path: "x",
    kind,
    size: 9,
    text,
    cut: null,
    ...extra,
  });

test("parseFile gives Markdown as it is, with its front matter apart", () => {
  const plain = parseFile(printed("markdown", "# Brief\n\n---\nDo it"));
  const front = parseFile(
    printed("markdown", "---\nname: a\nb: c\n---\n# Brief"),
  );
  const bare = parseFile(printed("markdown", "---\n---\n# Brief"));

  assert.deepEqual(plain.view, {
    note: "",
    front: "",
    markdown: "# Brief\n\n---\nDo it",
    lines: [],
  });
  assert.equal(front.view.front, "name: a\nb: c");
  assert.equal(front.view.markdown, "# Brief");
  assert.equal(bare.view.markdown, "# Brief");
});

test("parseFile gives a log's records as lines, the newest first", () => {
  const result = parseFile(
    printed(
      "jsonl",
      '{"at":5,"run":"old","detail":null,"done":40}\nnot JSON\n{"run":"b","at":"x"}\n',
      { cut: "the last 3 records of 1 MiB" },
    ),
  );

  assert.equal(result.view.note, "Shows the last 3 records of 1 MiB.");
  assert.deepEqual(result.view.lines, [
    { at: null, lead: "", text: "run: b" },
    { at: null, lead: "", text: "not JSON" },
    { at: 5, lead: "", text: "run: old · done: 40" },
  ]);
});

test("parseFile gives any other file line by line", () => {
  const result = parseFile(printed("json", '{\n  "a": 1\n}\n'));

  assert.deepEqual(
    result.view.lines.map((line) => line.text),
    ["{", '  "a": 1', "}"],
  );
});

test("parseFile says when a file is binary or empty", () => {
  const binary = parseFile(printed("binary", ""));
  const empty = parseFile(printed("markdown", "\n"));

  assert.equal(binary.view.note, "A binary file.");
  assert.equal(empty.view.note, "The file is empty.");
  assert.deepEqual([binary.view.lines, empty.view.markdown], [[], ""]);
});

test("parseFile refuses what isn't a state file", () => {
  const broken = parseFile("no");
  const newer = parseFile(JSON.stringify({ schema: 2 }));

  assert.equal(broken.ok, false);
  assert.equal(
    newer.error,
    "this mod reads state schema 1, and heelr printed schema 2",
  );
});

test("age words a time as the panel does", () => {
  const ages = [0, 5 * MINUTE, 3 * 60 * MINUTE, 2 * DAY].map((ago) =>
    age(NOW - ago, NOW),
  );

  assert.deepEqual(ages, ["now", "5 min", "3 h", "2 d"]);
  assert.equal(age(null, NOW), "");
});

test("timeText gives a time in UTC", () => {
  assert.equal(timeText(NOW), "2026-12-15 12:00:00 UTC");
  assert.equal(timeText(null), "");
});

test("sizeText words a size as heelr does", () => {
  const sizes = [812, 256 * 1024, 1258292].map(sizeText);

  assert.deepEqual(sizes, ["812 B", "256 KiB", "1.2 MiB"]);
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

test("dialogSize is 80% of a landscape window, and no taller than 4:3 in a tall one", () => {
  assert.deepEqual(dialogIn(1920, 1080, 1), [1536, 864]);
  assert.deepEqual(dialogIn(1476, 2100, 1), [1181, 886]);
});

test("dialogSize keeps a floor of 480 in a narrow window, and not in a short one", () => {
  assert.deepEqual(dialogIn(600, 1200, 1), [480, 480]);
  assert.deepEqual(dialogIn(600, 400, 1), [480, 320]);
});

test("dialogSize keeps its shape at a zoom, and its floor grows with it", () => {
  assert.deepEqual(dialogIn(1920, 1080, 2), [1536, 864]);
  assert.deepEqual(dialogIn(1476, 2100, 2), [1181, 960]);
});

test("dialogSize is compact in a window under 700 wide in the app's own pixels", () => {
  const compact = [
    [699, 1],
    [700, 1],
    [1399, 2],
    [1400, 2],
  ].map(([width, zoom]) => dialogSize({ width, height: 800 }, zoom).compact);

  assert.deepEqual(compact, [true, false, true, false]);
});

test("Heelr Debug, Heelr Clean up, and Heelr Settings are one size in every window", () => {
  const windows = [300, 600, 699, 700, 1280, 1476, 1920, 3840].flatMap(
    (width) => [300, 480, 800, 1080, 2100].map((height) => ({ width, height })),
  );
  const sizesOf = (size) =>
    [undefined, ...windows].flatMap((window) =>
      [0.5, 1, 1.5, 2].map((zoom) => size(window, zoom)),
    );
  const overlayOf = (mod) =>
    JSON.parse(
      readFileSync(new URL(`../${mod}/mod.json`, import.meta.url), "utf8"),
    ).overlay;

  const debug = sizesOf(debugSize);

  assert.deepEqual(sizesOf(dialogSize), debug);
  assert.deepEqual(sizesOf(settingsSize), debug);
  for (const mod of ["heelr-debug", "heelr-clean", "heelr-settings"]) {
    const { width, height } = overlayOf(mod);
    assert.deepEqual([width, height], [WIDTH_SHARE, undefined], mod);
  }
});

test("the mod handles no key its KEYS leaves out", () => {
  const sources = ["main.js", "logic.js"].map((file) =>
    readFileSync(new URL(`./${file}`, import.meta.url), "utf8"),
  );

  const left = undeclared(sources, declaredKeys);

  assert.deepEqual(left, []);
});
