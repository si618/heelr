import assert from "node:assert/strict";
import { test } from "node:test";

import {
  asked,
  bodyParts,
  candidates,
  changeArgs,
  changedNote,
  canExpand,
  commentArgs,
  commentDetail,
  commentKey,
  commentOf,
  composerAt,
  composerHint,
  DETAIL,
  detail,
  detailHeight,
  detailRows,
  diffArgs,
  digits,
  drawnSince,
  editLabel,
  extendPlace,
  fileAfter,
  fileOrder,
  filePage,
  fileRows,
  findingKey,
  findingOf,
  fold,
  focusesAfterMove,
  gapLabel,
  headline,
  grammarOf,
  inkJobs,
  inkLines,
  inkRows,
  pendingCount,
  inPlace,
  isSlow,
  isViewed,
  keyAction,
  languageOf,
  KEYS,
  lines,
  rowsWanted,
  refusedStill,
  refusedNote,
  awaitsRows,
  markViewed,
  middle,
  movedOn,
  nameRoom,
  needsWhole,
  noteAfter,
  noteKey,
  outside,
  overran,
  parseDiff,
  pendingComment,
  placeLabel,
  placeOfFile,
  placeOfRow,
  position,
  progress,
  raised,
  reviewFocused,
  renderedDoc,
  runRows,
  sendingLabel,
  ranOut,
  removable,
  reveal,
  rowAtOffset,
  samePlace,
  scrollTo,
  capShowing,
  pageKey,
  showsMore,
  shownFile,
  showsRendered,
  sideWidth,
  slowFiles,
  snapped,
  stamps,
  submitArgs,
  submitLabel,
  defaultVerdict,
  agreedCount,
  agreedWarning,
  HELD,
  submitHint,
  receipt,
  receiptLine,
  suggestion,
  target,
  threadRows,
  markRows,
  followRows,
  followable,
  followLabel,
  followUpArgs,
  followedUp,
  markAt,
  buttonAt,
  commentButtons,
  followButtons,
  composerButtons,
  COMPOSER_GAP,
  opensFollowUp,
  MARK_WIDTH,
  markArgs,
  tokens,
  tree,
  VERDICTS_TO_GIVE,
  withoutSlow,
  withSlow,
  withSuggestion,
  wrap,
} from "./logic.js";
import { readFileSync as readSource } from "node:fs";
import { KEYS as declaredKeys } from "./logic.js";
import { undeclared } from "../handled-keys.mjs";

const row = (kind, old, next, text, threads) => ({
  kind,
  old,
  new: next,
  text,
  ...(threads ? { threads } : {}),
});

const file = (path, rows, extra = {}) => ({
  path,
  old_path: null,
  added: rows.filter((r) => r.kind === "added").length,
  deleted: rows.filter((r) => r.kind === "removed").length,
  binary: false,
  rows,
  ...extra,
});

const thread = (id, extra = {}, finding = {}) => ({
  finding: {
    id,
    round: 1,
    at: 1,
    reviewer: "standards",
    file: "src/a.rs",
    line: 2,
    end_line: 2,
    severity: "must",
    summary: "two is never read",
    failure_scenario: "a caller that passes two gets nothing",
    evidence: null,
    instances: [],
    code: "two",
    key: "k",
    ...finding,
  },
  verdict: "confirmed",
  votes: [],
  merged: [],
  replies: [],
  ...extra,
});

const changed = file("src/a.rs", [
  row("hunk", null, null, "@@ -1,2 +1,2 @@"),
  row("context", 1, 1, "one"),
  row("removed", 2, null, "too"),
  row("added", null, 2, "two", ["F1"]),
]);

const diff = (files = [changed], threads = [thread("F1")], unplaced = []) => ({
  schema: 1,
  space: "sp1",
  worktree: "work",
  round: 2,
  base: "b",
  snapshot: "s",
  files,
  threads,
  unplaced,
});

const space = (id, extra = {}) => ({
  id,
  active: false,
  folder: `/repos/${id}`,
  machine: null,
  ...extra,
});

test("parseDiff reads a diff with the schema it knows", () => {
  const result = parseDiff(JSON.stringify(diff()));

  assert.equal(result.ok, true);
  assert.equal(result.diff.files[0].path, "src/a.rs");
});

test("parseDiff rejects a newer schema and names both versions", () => {
  const result = parseDiff(JSON.stringify({ ...diff(), schema: 4 }));

  assert.equal(result.ok, false);
  assert.match(result.error, /schema 1.*schema 4/);
});

test("parseDiff rejects output that isn't JSON", () => {
  const result = parseDiff("heelr: the review of work has no round 2");

  assert.deepEqual(result, {
    ok: false,
    error: "heelr printed something that isn't JSON",
  });
});

test("parseDiff rejects a diff without files or without findings", () => {
  const { files: _files, ...noFiles } = diff();
  const { threads: _threads, ...noThreads } = diff();

  const results = [noFiles, noThreads].map((d) => parseDiff(JSON.stringify(d)));

  assert.deepEqual(
    results.map((result) => result.ok),
    [false, false],
  );
});

test("target takes the space and the folder the props name", () => {
  const spaces = [
    space("sp1", { active: true }),
    space("win/sp2", { machine: "win" }),
  ];

  const result = target({ space: "win/sp2", folder: "/repos/fix" }, spaces);

  assert.deepEqual(result, {
    space: "win/sp2",
    machine: "win",
    folder: "/repos/fix",
  });
});

test("target falls back to the shown space and its folder", () => {
  const spaces = [space("sp1"), space("sp2", { active: true })];

  const result = target(undefined, spaces);

  assert.deepEqual(result, {
    space: "sp2",
    machine: null,
    folder: "/repos/sp2",
  });
});

test("target is null when the props name a space that is gone", () => {
  const spaces = [space("sp1", { active: true })];

  assert.equal(target({ space: "sp9", folder: "/repos/fix" }, spaces), null);
});

test("target names no folder for a space that starts at home", () => {
  const spaces = [space("sp1", { active: true, folder: "" })];

  assert.equal(target({}, spaces).folder, null);
});

test("diffArgs asks for the latest round of the target's folder", () => {
  const args = diffArgs({ space: "sp1", folder: "/repos/fix" }, null);

  assert.deepEqual(args, [
    "review",
    "diff",
    "--json",
    "--space",
    "sp1",
    "--folder",
    "/repos/fix",
  ]);
});

test("diffArgs names a round, and no folder when the target has none", () => {
  const args = diffArgs({ space: "sp1", folder: null }, 3);

  assert.deepEqual(args, [
    "review",
    "diff",
    "--json",
    "--space",
    "sp1",
    "--round",
    "3",
  ]);
});

test("fileRows splits a path and counts its lines and findings", () => {
  const rows = fileRows(
    diff(
      [changed, file("top.md", [row("context", 1, 1, "a")])],
      [thread("F1"), thread("F2"), thread("F3", {}, { file: "top.md" })],
    ),
  );

  assert.deepEqual(rows, [
    {
      path: "src/a.rs",
      folder: "src/",
      name: "a.rs",
      mark: "M",
      added: 1,
      deleted: 1,
      findings: 2,
      comments: 0,
    },
    {
      path: "top.md",
      folder: "",
      name: "top.md",
      mark: "M",
      added: 0,
      deleted: 0,
      findings: 1,
      comments: 0,
    },
  ]);
});

test("fileRows marks each file with what heelr says happened to it", () => {
  const files = [
    file("new.rs", [], { status: "added" }),
    file("gone.rs", [], { status: "deleted" }),
    file("moved.rs", [], { old_path: "was.rs", status: "renamed" }),
    file("logo.png", [], {
      binary: true,
      added: null,
      deleted: null,
      status: "added",
    }),
    file("src/a.rs", changed.rows, { status: "modified" }),
  ];

  const rows = fileRows(diff(files, []));

  assert.deepEqual(
    rows.map((r) => r.mark),
    ["A", "D", "R", "A", "M"],
  );
  assert.deepEqual([rows[3].added, rows[3].deleted], [0, 0]);
});

test("fileRows doesn't read a file's mark from its rows", () => {
  const added = [
    row("hunk", null, null, "@@ -0,0 +1 @@"),
    row("added", null, 1, "a"),
  ];
  const removed = [
    row("hunk", null, null, "@@ -1 +0,0 @@"),
    row("removed", 1, null, "a"),
  ];
  const files = [
    file("filled.txt", added, { status: "modified" }),
    file("emptied.txt", removed, { status: "modified" }),
    // A heelr from before `status` says nothing, so nothing is guessed.
    file("old-heelr.txt", added),
    file("moved.rs", [], { old_path: "was.rs" }),
  ];

  const rows = fileRows(diff(files, []));

  assert.deepEqual(
    rows.map((r) => r.mark),
    ["M", "M", "M", "R"],
  );
});

test("lines puts a finding under the row heelr placed it on", () => {
  const items = lines(diff(), "src/a.rs");

  assert.deepEqual(
    items.map((item) => item.key),
    ["row-0", "row-1", "row-2", "row-3", "finding-F1"],
  );
  assert.deepEqual(items[3], {
    key: "row-3",
    kind: "added",
    old: "",
    new: "2",
    text: "two",
  });
  assert.deepEqual(items[4], {
    key: "finding-F1",
    kind: "finding",
    id: "F1",
    label: "F1 must",
    verdict: "confirmed",
    colour: "blocked",
    summary: "two is never read",
    waits: false,
    emoji: "",
  });
});

test("lines colours a finding by its verdict and its severity", () => {
  const colour = (verdict, severity) =>
    lines(
      diff([changed], [thread("F1", { verdict }, { severity })]),
      "src/a.rs",
    )[4];

  assert.deepEqual(
    [
      colour("confirmed", "should").colour,
      colour("confirmed", "consider").colour,
      colour("rejected", "must").colour,
      colour("pre-existing", "must").colour,
      colour("unverified", "must").colour,
    ],
    ["blocked", "idle", "dim", "muted", "working"],
  );
  assert.equal(colour("unverified", "must").verdict, "not verified");
});

test("lines leaves out a finding the diff has no thread for", () => {
  const items = lines(diff([changed], []), "src/a.rs");

  assert.equal(items.length, 4);
});

test("lines widens a tab to the next stop and keeps an empty line a row", () => {
  const tabbed = file("a.go", [
    row("added", null, 1, "\tx"),
    row("added", null, 2, "ab\ty"),
    row("added", null, 3, ""),
  ]);

  const items = lines(diff([tabbed], []), "a.go");

  assert.deepEqual(
    items.map((item) => item.text),
    ["    x", "ab  y", " "],
  );
});

test("lines says why a file has no rows", () => {
  const files = [
    file("logo.png", [], { binary: true }),
    file("moved.rs", [], { old_path: "was.rs" }),
    file("mode.sh", []),
  ];

  const texts = files.map((f) => lines(diff(files, []), f.path)[0].text);

  assert.deepEqual(texts, [
    "A binary file, so it has no lines to show",
    "Renamed from was.rs, with no line changed",
    "No line changed",
  ]);
});

test("lines says heelr is asked for the lines of a file whose rows it held back", () => {
  const files = [file("big.rs", [], { held: true, binary: true })];

  const [item] = lines(diff(files, []), "big.rs");

  assert.equal(
    item.text,
    "The round is large, so heelr sends this file's lines when you open it. Asking for them",
  );
});

test("rowsWanted asks for the shown file when heelr held its rows back", () => {
  const held = file("big.rs", [], { held: true });

  assert.equal(rowsWanted(held, null), "big.rs");
  assert.equal(rowsWanted(held, "other.rs"), "big.rs");
});

test("rowsWanted keeps the file it asked for while that file is shown", () => {
  const sent = file("big.rs", [row("added", null, 1, "one")], { held: false });

  assert.equal(rowsWanted(sent, "big.rs"), "big.rs");
});

test("rowsWanted asks for no file once the one it asked for isn't shown", () => {
  assert.equal(rowsWanted(file("small.rs", []), "big.rs"), null);
  assert.equal(rowsWanted(undefined, "big.rs"), null);
  assert.equal(rowsWanted(undefined, null), null);
});

test("rowsWanted doesn't ask again for a held file heelr couldn't send", () => {
  const held = file("big.rs", [], { held: true });

  assert.equal(rowsWanted(held, null, "big.rs"), null);
  assert.equal(rowsWanted(held, null, "other.rs"), "big.rs");
});

test("rowsWanted keeps asking for a file heelr says is too large, so the answer stays the same", () => {
  const large = file("big.rs", [], { held: true, too_large: true });

  assert.equal(rowsWanted(large, "big.rs"), "big.rs");
});

test("refusedStill keeps the file heelr couldn't send until another file is shown", () => {
  const held = file("big.rs", [], { held: true });

  assert.equal(refusedStill(held, "big.rs"), "big.rs");
  assert.equal(refusedStill(undefined, "big.rs"), "big.rs");
  assert.equal(refusedStill(file("small.rs", []), "big.rs"), null);
  assert.equal(refusedStill(held, null), null);
});

test("awaitsRows is true for a held file heelr can still send", () => {
  const held = file("big.rs", [], { held: true });

  assert.equal(awaitsRows(held, null), true);
  assert.equal(awaitsRows(held, "other.rs"), true);
});

test("awaitsRows is false for a file with its rows, one too large, and one heelr couldn't send", () => {
  const held = file("big.rs", [], { held: true });
  const large = file("big.rs", [], { held: true, too_large: true });

  assert.equal(awaitsRows(file("small.rs", []), null), false);
  assert.equal(awaitsRows(undefined, null), false);
  assert.equal(awaitsRows(large, null), false);
  assert.equal(awaitsRows(held, "big.rs"), false);
});

test("refusedNote names the file and says what heelr answered", () => {
  assert.equal(
    refusedNote("src/big.rs", "the output is too large"),
    "heelr couldn't send the lines of src/big.rs: the output is too large",
  );
});

test("lines says a file is too large when heelr holds it though it was asked for", () => {
  const files = [file("big.rs", [], { held: true, too_large: true })];

  const [item] = lines(diff(files, []), "big.rs", "big.rs");

  assert.equal(
    item.text,
    "This file's lines are too large to show here. To read them, run heelr review diff in a terminal",
  );
});

test("lines says heelr couldn't send a held file's lines, and how to ask again", () => {
  const files = [
    file("big.rs", [], { held: true }),
    file("other.rs", [], { held: true }),
  ];

  const texts = files.map(
    (f) => lines(diff(files, []), f.path, "big.rs")[0].text,
  );

  assert.deepEqual(texts, [
    "heelr couldn't send this file's lines. To ask again, show another file, then this one",
    "The round is large, so heelr sends this file's lines when you open it. Asking for them",
  ]);
});

test("filePage gives the message of the file its view says heelr couldn't send", () => {
  const files = [file("big.rs", [], { held: true })];
  const view = { shown: {}, caps: {}, refused: "big.rs" };

  const page = filePage(diff(files, []), "big.rs", view);

  assert.equal(
    page.at(-1).text,
    "heelr couldn't send this file's lines. To ask again, show another file, then this one",
  );
});

test("lines is empty for a file the diff doesn't hold", () => {
  assert.deepEqual(lines(diff(), "other.rs"), []);
  assert.deepEqual(lines(diff(), null), []);
});

test("findingOf reads the id back from a finding's key alone", () => {
  assert.equal(findingKey("F12"), "finding-F12");
  assert.equal(findingOf(findingKey("F12")), "F12");
  assert.equal(findingOf("row-3"), null);
});

test("detail gives a finding with its votes and replies in order", () => {
  const full = thread(
    "F1",
    {
      verdict: "pre-existing",
      merged: ["F3"],
      votes: [
        {
          finding: "F1",
          at: 2,
          real: true,
          reason: "traced",
          pre_existing: true,
        },
        {
          finding: "F1",
          at: 3,
          real: false,
          reason: "guarded",
          pre_existing: false,
        },
        {
          finding: "F1",
          at: 4,
          real: true,
          reason: "seen",
          pre_existing: false,
        },
      ],
      replies: [
        { finding: "F1", at: 5, proposes: "wontfix", note: "by design" },
      ],
    },
    {
      evidence: "line 9 drops it",
      instances: ["src/b.rs:4"],
      reviewer: "adversary",
    },
  );

  const parts = detail(diff([changed], [full]), "F1");

  assert.deepEqual(parts, [
    {
      label: "F1 must · pre-existing · adversary",
      text: "two is never read",
      colour: "muted",
    },
    { label: "Where", text: "src/a.rs:2" },
    { label: "Fails when", text: "a caller that passes two gets nothing" },
    { label: "Evidence", text: "line 9 drops it" },
    { label: "Also at", text: "src/b.rs:4" },
    { label: "Stands for", text: "F3" },
    { label: "Verifier: real, and there before the change", text: "traced" },
    { label: "Verifier: not real", text: "guarded" },
    { label: "Verifier: real", text: "seen" },
    { label: "Worker proposes wontfix", text: "by design" },
  ]);
});

test("detail has only the finding's own parts when nobody answered it", () => {
  const parts = detail(diff(), "F1");

  assert.deepEqual(
    parts.map((part) => part.label),
    ["F1 must · confirmed · standards", "Where", "Fails when"],
  );
});

test("detail is empty for a finding the diff doesn't hold", () => {
  assert.deepEqual(detail(diff(), "F9"), []);
  assert.deepEqual(detail(diff(), null), []);
});

test("candidates tries the program that last started first", () => {
  assert.deepEqual(candidates(undefined), ["heelr", ".local/bin/heelr"]);
  assert.deepEqual(candidates(".local/bin/heelr"), [
    ".local/bin/heelr",
    "heelr",
  ]);
  assert.deepEqual(candidates("other"), ["heelr", ".local/bin/heelr"]);
});

const comment = (id, extra = {}) => ({
  id,
  round: 2,
  at: 1,
  file: "src/a.rs",
  side: "new",
  line: 2,
  end_line: 2,
  body: "name this",
  code: "two",
  ...extra,
});

// The diff with C1 on the added row, C2 on the removed one, and four comments off the rows.
const commented = () => {
  const rows = changed.rows.map((r) => ({ ...r }));
  rows[2].comments = ["C2"];
  rows[3].comments = ["C1", "C9"];
  return {
    ...diff([file("src/a.rs", rows)]),
    comments: [
      comment("C1", { body: "name this\n  and test it\n" }),
      comment("C2", { side: "old", code: "too" }),
      comment("C3", { line: null, end_line: null, code: null }),
      comment("C4", { file: null, line: null, end_line: null, code: null }),
      comment("C5", { file: "kept.rs", line: 4, end_line: 6 }),
      comment("C6", { file: "gone.rs", side: "old", line: 1, end_line: 1 }),
    ],
    unplaced_comments: ["C5", "C6"],
  };
};

// The review a submission was made in: the space and the worktree of `diff()`, and a
// round.
const review = (round) => ({ space: "sp1", worktree: "work", round });

const submission = (id, extra = {}) => ({
  id,
  round: 2,
  at: 3,
  verdict: "request-changes",
  body: null,
  comments: [],
  ...extra,
});

// The same diff after S1 sent C1 and C3, which leaves four comments pending.
const partlySent = () => ({
  ...commented(),
  submissions: [
    submission("S1", { comments: ["C1", "C3"], body: "tidy\n the names" }),
  ],
});

test("commentArgs names the round, the place, and the body as one argument", () => {
  const where = { space: "sp1", machine: null, folder: "/repos/work" };
  const start = ["review", "comment", "--json", "--space", "sp1"];
  const line = { file: "src/a.rs", line: 2, old: false };

  assert.deepEqual(commentArgs(where, 2, line, "-- why"), [
    ...start,
    "--folder",
    "/repos/work",
    "--round",
    "2",
    "--file",
    "src/a.rs",
    "--line",
    "2",
    "--body=-- why",
  ]);
  assert.deepEqual(
    commentArgs({ ...where, folder: null }, 3, { ...line, old: true }, "x"),
    [
      ...start,
      "--round",
      "3",
      "--file",
      "src/a.rs",
      "--line",
      "2",
      "--old",
      "--body=x",
    ],
  );
  assert.deepEqual(
    commentArgs({ ...where, folder: null }, 1, placeOfFile("src/a.rs"), "x"),
    [...start, "--round", "1", "--file", "src/a.rs", "--body=x"],
  );
  assert.deepEqual(
    commentArgs({ ...where, folder: null }, 1, placeOfFile(null), "x"),
    [...start, "--round", "1", "--body=x"],
  );
});

test("placeOfRow counts a removed line in the base and any other in the round", () => {
  const d = diff();

  assert.deepEqual(placeOfRow(d, "src/a.rs", "row-1"), {
    file: "src/a.rs",
    line: 1,
    old: false,
  });
  assert.deepEqual(placeOfRow(d, "src/a.rs", "row-2"), {
    file: "src/a.rs",
    line: 2,
    old: true,
  });
  assert.deepEqual(placeOfRow(d, "src/a.rs", "row-3"), {
    file: "src/a.rs",
    line: 2,
    old: false,
  });
});

test("placeOfRow is null for an item that holds no line", () => {
  const d = diff();

  assert.equal(placeOfRow(d, "src/a.rs", "row-0"), null);
  assert.equal(placeOfRow(d, "src/a.rs", "row-9"), null);
  assert.equal(placeOfRow(d, "src/a.rs", "finding-F1"), null);
  assert.equal(placeOfRow(d, "src/a.rs", "comment-C1"), null);
  assert.equal(placeOfRow(d, "src/a.rs", "row-1x"), null);
  assert.equal(placeOfRow(d, "other.rs", "row-1"), null);
});

test("placeOfRow names a renamed file's removed line by its old path", () => {
  const renamed = file("src/b.rs", changed.rows, { old_path: "src/a.rs" });
  const d = diff([renamed]);

  assert.equal(placeOfRow(d, "src/b.rs", "row-2").file, "src/a.rs");
  assert.equal(placeOfRow(d, "src/b.rs", "row-3").file, "src/b.rs");
});

test("placeLabel says what a comment is on", () => {
  const line = { file: "src/a.rs", line: 12, old: false };

  assert.equal(placeLabel(line, 2), "Comment on src/a.rs:12");
  assert.equal(
    placeLabel({ ...line, old: true }, 2),
    "Comment on src/a.rs:12 in the base",
  );
  assert.equal(placeLabel(placeOfFile("src/a.rs"), 2), "Comment on src/a.rs");
  assert.equal(placeLabel(placeOfFile(null), 2), "Comment on round 2");
});

test("placeLabel names both rounds once the pane shows a later one", () => {
  const line = { file: "src/a.rs", line: 12, old: true };
  const moved = " · of round 1, and the pane shows 2";

  assert.equal(placeLabel(line, 1, 1), "Comment on src/a.rs:12 in the base");
  assert.equal(
    placeLabel(line, 1, 2),
    `Comment on src/a.rs:12 in the base${moved}`,
  );
  assert.equal(
    placeLabel(placeOfFile("src/a.rs"), 1, 2),
    `Comment on src/a.rs${moved}`,
  );
  assert.equal(
    placeLabel(placeOfFile(null), 1, 2),
    `Comment on round 1${moved}`,
  );
});

test("movedOn is true only when the pane shows another round than the one opened on", () => {
  assert.equal(movedOn(1, { round: 2 }), true);
  assert.equal(movedOn(2, { round: 2 }), false);
  assert.equal(movedOn(null, { round: 2 }), false);
  assert.equal(movedOn(1, null), false);
});

test("ranOut tells a program stopped at its time limit from one that didn't start", () => {
  const local = "heelr took longer than 60 s and was stopped";
  const remote = "heelr took longer than 60 s on windows and was stopped";

  assert.equal(ranOut(new Error(local)), true);
  assert.equal(ranOut(new Error(remote)), true);
  assert.equal(ranOut(local), true);
  assert.equal(
    ranOut(new Error("cannot run heelr: No such file or directory")),
    false,
  );
  assert.equal(ranOut(undefined), false);
});

test("samePlace tells a line's two sides apart, and is false for no place", () => {
  const line = { file: "src/a.rs", line: 2, old: false };

  assert.equal(samePlace(line, { ...line }), true);
  assert.equal(samePlace(line, { ...line, old: true }), false);
  assert.equal(samePlace(line, { ...line, line: 3 }), false);
  assert.equal(samePlace(line, { ...line, file: "b" }), false);
  assert.equal(samePlace(null, null), false);
  assert.equal(samePlace(line, null), false);
});

test("lines puts a comment under its row, after the row's findings", () => {
  const items = lines(commented(), "src/a.rs");

  assert.deepEqual(
    items.map((item) => item.key),
    [
      "row-0",
      "row-1",
      "row-2",
      "comment-C2",
      "row-3",
      "finding-F1",
      "comment-C1",
    ],
  );
  assert.deepEqual(items[6], {
    key: "comment-C1",
    kind: "comment",
    id: "C1",
    label: "C1 you · pending",
    waits: false,
    emoji: "",
    colour: "accent",
    summary: "name this and test it",
  });
});

test("lines gives a comment a submission sent the eyes until the worker answers", () => {
  const items = lines(partlySent(), "src/a.rs");
  const after = lines(answered(), "src/a.rs");

  assert.equal(items[6].label, "C1 you · sent in S1 · waiting for the worker");
  assert.equal(items[6].colour, "working");
  assert.equal(items[6].waits, true);
  assert.equal(items[6].emoji, "👀");
  assert.equal(items[3].label, "C2 you · pending");
  assert.equal(items[3].colour, "accent");
  assert.equal(items[3].emoji, "");
  assert.equal(after[6].colour, "muted");
  assert.equal(after[6].waits, false);
  assert.equal(after[6].emoji, "");
});

test("lines says a comment waits while its submission waits for a blocked worker", () => {
  const waiting = lines({ ...partlySent(), waiting: ["S1"] }, "src/a.rs");
  const another = lines({ ...partlySent(), waiting: ["S2"] }, "src/a.rs");

  assert.equal(waiting[6].label, "C1 you · waiting in S1");
  assert.equal(waiting[6].colour, "muted");
  assert.equal(waiting[6].emoji, "");
  assert.equal(waiting[3].label, "C2 you · pending");
  assert.equal(
    another[6].label,
    "C1 you · sent in S1 · waiting for the worker",
  );
});

test("commentOf and findingOf each read only their own keys", () => {
  assert.equal(commentOf(commentKey("C3")), "C3");
  assert.equal(commentKey("C3"), "comment-C3");
  assert.equal(commentOf("row-3"), null);
  assert.equal(commentOf(findingKey("F1")), null);
  assert.equal(findingOf(commentKey("C3")), null);
});

test("commentDetail gives the whole body, the place, and the code", () => {
  assert.deepEqual(commentDetail(commented(), "C1"), [
    {
      label: "C1 · your comment",
      text: "name this\n  and test it",
      colour: "idle",
    },
    { label: "Where", text: "src/a.rs:2" },
    { label: "On", text: "two", code: "context", language: "rust" },
    { label: "Pending", text: "It goes to the worker when you submit" },
  ]);
  assert.deepEqual(
    commentDetail(commented(), "C4").map((part) => part.label),
    ["C4 · your comment", "Where", "Pending"],
  );
  assert.deepEqual(commentDetail(commented(), "C8"), []);
  assert.deepEqual(commentDetail(diff(), "C1"), []);
});

test("commentDetail names the submission that sent a comment, with its body on one line", () => {
  assert.deepEqual(commentDetail(partlySent(), "C1").at(-1), {
    label: "Sent",
    text: "S1 asked for changes on round 2, with C1, C3: tidy the names",
  });
  assert.equal(commentDetail(partlySent(), "C2").at(-1).label, "Pending");
});

// The same diff after the worker answered C1 twice and C3 once.
const answered = () => ({
  ...partlySent(),
  replies: [
    { on: "C1", at: 4, proposes: "wontfix", note: "the name is public" },
    { on: "C3", at: 5, proposes: "answered", note: "it counts rows" },
    { on: "C1", at: 6, proposes: "fixed", note: "renamed it" },
  ],
});

test("a comment's row names what the worker last proposed", () => {
  const items = lines(answered(), "src/a.rs");

  assert.equal(items[6].label, "C1 you · sent in S1 · worker fixed");
  assert.equal(items[3].label, "C2 you · pending");
  assert.equal(
    outside(answered(), "src/a.rs")[0].label,
    "C3 you · sent in S1 · worker answered",
  );
});

test("commentDetail gives each of the worker's answers to the comment, in order", () => {
  assert.deepEqual(commentDetail(answered(), "C1").slice(-3), [
    {
      label: "Sent",
      text: "S1 asked for changes on round 2, with C1, C3: tidy the names",
    },
    { label: "Worker proposes wontfix", text: "the name is public" },
    { label: "Worker proposes fixed", text: "renamed it" },
  ]);
  assert.equal(commentDetail(answered(), "C2").at(-1).label, "Pending");
});

// The same diff after you marked the worker's latest answer to C1.
const withMark = (
  /** @type {string} */ mark,
  /** @type {string | null} */ sent = null,
) => ({
  ...answered(),
  marks: [{ on: "C1", at: 7, mark, sent }],
});

test("a thumb down or a question mark says it goes when you submit, and a thumb up doesn't", () => {
  const label = (/** @type {string} */ mark) =>
    lines(withMark(mark), "src/a.rs")[6].label;

  assert.equal(label("up"), "C1 you · sent in S1 · worker fixed");
  assert.equal(
    label("down"),
    "C1 you · sent in S1 · worker fixed · 👎 goes when you submit",
  );
  assert.equal(
    label("question"),
    "C1 you · sent in S1 · worker fixed · ❓ goes when you submit",
  );
  assert.equal(lines(withMark("down"), "src/a.rs")[6].waits, false);
});

test("a mark a submission sent gives the comment the eyes again until the worker answers", () => {
  const sent = lines(withMark("down", "S2"), "src/a.rs")[6];
  const blocked = lines(
    { ...withMark("down", "S2"), waiting: ["S2"] },
    "src/a.rs",
  )[6];

  assert.equal(
    sent.label,
    "C1 you · sent in S1 · worker fixed · 👎 sent in S2 · waiting for the worker",
  );
  assert.deepEqual(
    [sent.waits, sent.emoji, sent.colour],
    [true, "👀", "working"],
  );
  assert.equal(
    blocked.label,
    "C1 you · sent in S1 · worker fixed · 👎 waiting in S2",
  );
  assert.deepEqual(
    [blocked.waits, blocked.emoji, blocked.colour],
    [false, "👎", "muted"],
  );
});

test("submitLabel counts the marks the submission sends, on any round's comments", () => {
  const marking = (/** @type {string[]} */ ids) => ({
    ...answered(),
    marks_to_send: ids,
  });

  assert.equal(
    submitLabel(marking(["C1"])),
    "Submit round 2 · 4 comments pending on it · 1 mark to send · you asked for changes on it in submission S1",
  );
  assert.equal(
    submitLabel(marking(["C1", "C7"])),
    "Submit round 2 · 4 comments pending on it · 2 marks to send · you asked for changes on it in submission S1",
  );
  assert.equal(
    submitLabel(marking([])),
    "Submit round 2 · 4 comments pending on it · you asked for changes on it in submission S1",
  );
});
test("a submission's line names the comments whose marks it sent", () => {
  const line = (/** @type {object} */ over) =>
    commentDetail(
      { ...partlySent(), submissions: [submission("S1", over)] },
      "C1",
    ).at(-1).text;

  assert.equal(
    line({ comments: ["C1"], marks: ["C3"], body: "tidy" }),
    "S1 asked for changes on round 2, with C1, and your marks on C3: tidy",
  );
  assert.equal(
    line({ comments: ["C1"], marks: [] }),
    "S1 asked for changes on round 2, with C1",
  );
});

test("a comment's row shows the mark you gave the worker's answer", () => {
  const emoji = (/** @type {string} */ mark) => [
    lines(withMark(mark), "src/a.rs")[6].emoji,
    outside(withMark(mark), "src/a.rs")[0].emoji,
  ];

  assert.deepEqual(emoji("up"), ["👍", ""]);
  assert.deepEqual(emoji("down"), ["👎", ""]);
  assert.deepEqual(emoji("question"), ["❓", ""]);
  assert.deepEqual(emoji("a mark this pane doesn't know"), ["", ""]);
});

test("commentDetail says which mark you gave the answer, last", () => {
  assert.deepEqual(commentDetail(withMark("down"), "C1").at(-1), {
    label: "You marked it",
    text: "👎 The answer doesn't settle it · it goes to the worker when you submit",
  });
  assert.equal(
    commentDetail(withMark("question", "S2"), "C1").at(-1).text,
    "❓ I can't tell what the answer means · sent in submission S2",
  );
  assert.equal(
    commentDetail(withMark("up"), "C1").at(-1).text,
    "👍 The answer settles it",
  );
  assert.equal(
    commentDetail(withMark("down"), "C3").at(-1).label,
    "Worker proposes answered",
  );
});

test("markRows offers the three marks once the worker answered, and says which is given", () => {
  const none = markRows(answered(), "C1");
  const down = markRows(withMark("down"), "C1");

  assert.deepEqual(none, [
    {
      name: "up",
      emoji: "👍",
      given: false,
      label: "The answer settles it",
    },
    {
      name: "down",
      emoji: "👎",
      given: false,
      label: "The answer doesn't settle it",
    },
    {
      name: "question",
      emoji: "❓",
      given: false,
      label: "I can't tell what the answer means",
    },
  ]);
  assert.deepEqual(
    down.map((row) => row.given),
    [false, true, false],
  );
  assert.deepEqual(markRows(answered(), "C2"), []);
  assert.deepEqual(markRows(partlySent(), "C1"), []);
});

test("markAt finds the mark under the pointer, and none beside the marks", () => {
  const marks = ["up", "down", "question"];
  const at = (/** @type {number | null} */ x) => markAt(marks, x, 40);

  assert.equal(MARK_WIDTH, 48);
  assert.deepEqual(
    [at(40), at(87), at(88), at(135), at(136), at(183)],
    ["up", "up", "down", "down", "question", "question"],
  );
  assert.deepEqual([at(39), at(184), at(null)], [null, null, null]);
});

test("composerButtons offers to add, ask, suggest, and cancel, in that order", () => {
  const names = (
    /** @type {Parameters<typeof composerButtons>[0]} */ options,
  ) => composerButtons(options).map((button) => button.name);

  assert.deepEqual(names({ editing: false, pending: false, suggest: true }), [
    "add",
    "ask",
    "suggest",
    "cancel",
  ]);
  assert.deepEqual(names({ editing: false, pending: false, suggest: false }), [
    "add",
    "ask",
    "cancel",
  ]);
  assert.deepEqual(names({ editing: true, pending: false, suggest: true }), [
    "add",
    "suggest",
    "cancel",
  ]);
});

test("composerButtons names the first button for what it saves", () => {
  const first = (
    /** @type {Parameters<typeof composerButtons>[0]} */ options,
  ) => composerButtons(options)[0];

  assert.deepEqual(
    [
      first({ editing: false, pending: false, suggest: false }).label,
      first({ editing: true, pending: false, suggest: false }).label,
      first({ editing: false, pending: true, suggest: false }).label,
    ],
    ["Add to review", "Save comment", "Save follow-up"],
  );
  assert.equal(
    first({ editing: false, pending: false, suggest: false }).go,
    true,
  );
});

test("buttonAt finds the button under the pointer, and none in a gap or beside them", () => {
  const buttons = [
    { name: "add", width: 100 },
    { name: "cancel", width: 50 },
  ];
  const at = (/** @type {number | null} */ x) =>
    buttonAt(buttons, x, 40)?.name ?? null;

  assert.equal(COMPOSER_GAP, 8);
  assert.deepEqual(
    [at(40), at(139), at(148), at(197)],
    ["add", "add", "cancel", "cancel"],
  );
  assert.deepEqual(
    [at(39), at(140), at(147), at(198), at(null)],
    [null, null, null, null, null],
  );
});

// The same diff after you followed up on the worker's latest answer to C1.
const followed = (/** @type {object} */ over = {}) => ({
  ...answered(),
  follow_ups: [
    {
      on: "C1",
      at: 8,
      body: "renamed\nto what?",
      asked: false,
      sent: null,
      after: 2,
      ...over,
    },
  ],
});

test("a comment's row says its follow-up goes when you submit, and waits once it went", () => {
  const row = (/** @type {object} */ diff) => lines(diff, "src/a.rs")[6];
  const pending = row(followed());
  const asked = row(followed({ asked: true }));
  const sent = row(followed({ sent: "S2" }));
  const blocked = row({ ...followed({ sent: "S2" }), waiting: ["S2"] });

  assert.equal(
    pending.label,
    "C1 you · sent in S1 · worker fixed · follow-up goes when you submit",
  );
  assert.deepEqual(
    [pending.waits, pending.emoji, pending.colour],
    [false, "", "muted"],
  );
  assert.equal(
    asked.label,
    "C1 you · sent in S1 · worker fixed · follow-up asked · waiting for the worker",
  );
  assert.deepEqual(
    [asked.waits, asked.emoji, asked.colour],
    [true, "👀", "working"],
  );
  assert.equal(
    sent.label,
    "C1 you · sent in S1 · worker fixed · follow-up sent in S2 · waiting for the worker",
  );
  assert.equal(sent.waits, true);
  assert.equal(
    blocked.label,
    "C1 you · sent in S1 · worker fixed · follow-up waiting in S2",
  );
  assert.equal(blocked.waits, false);
});

test("a follow-up the worker has answered since leaves the comment's row as it was", () => {
  const row = lines(followed({ asked: true, after: 1 }), "src/a.rs")[6];
  const other = outside(followed({ asked: true }), "src/a.rs")[0];

  assert.equal(row.label, "C1 you · sent in S1 · worker fixed");
  assert.equal(row.waits, false);
  assert.equal(other.label, "C3 you · sent in S1 · worker answered");
});

test("a comment's row says it waits once, with a mark and a follow-up both sent", () => {
  const row = (/** @type {object} */ follow, /** @type {object} */ given) =>
    lines(
      {
        ...followed(follow),
        marks: [{ on: "C1", at: 7, mark: "question", ...given }],
      },
      "src/a.rs",
    )[6];
  const together = row({ sent: "S2" }, { sent: "S2", asked: false });
  const now = row({ asked: true }, { sent: null, asked: true });

  assert.equal(
    together.label,
    "C1 you · sent in S1 · worker fixed · ❓ sent in S2 · follow-up sent in S2 · waiting for the worker",
  );
  assert.equal(
    now.label,
    "C1 you · sent in S1 · worker fixed · ❓ sent with your follow-up · follow-up asked · waiting for the worker",
  );
  assert.deepEqual([now.waits, now.emoji], [true, "👀"]);
});

test("commentDetail gives a comment's thread in the order it was said", () => {
  const thread = {
    ...answered(),
    marks: [{ on: "C1", at: 9, mark: "down", sent: null, asked: false }],
    follow_ups: [
      {
        on: "C1",
        at: 5,
        body: "why public?",
        asked: false,
        sent: "S2",
        after: 1,
      },
      {
        on: "C3",
        at: 6,
        body: "which rows?",
        asked: true,
        sent: null,
        after: 1,
      },
      { on: "C1", at: 8, body: "to what?", asked: false, sent: null, after: 2 },
    ],
  };

  assert.deepEqual(commentDetail(thread, "C1").slice(-5), [
    { label: "Worker proposes wontfix", text: "the name is public" },
    {
      label: "You followed up · sent in submission S2",
      text: "why public?",
      colour: "idle",
    },
    { label: "Worker proposes fixed", text: "renamed it" },
    {
      label: "You marked it",
      text: "👎 The answer doesn't settle it · it goes to the worker when you submit",
    },
    { label: "You followed up · pending", text: "to what?", colour: "idle" },
  ]);
  assert.deepEqual(commentDetail(thread, "C3").at(-1), {
    label: "You followed up · asked",
    text: "which rows?",
    colour: "idle",
  });
});

test("commentDetail says a mark went with your follow-up", () => {
  const diff = {
    ...followed({ asked: true }),
    marks: [{ on: "C1", at: 7, mark: "question", sent: null, asked: true }],
  };

  assert.equal(
    commentDetail(diff, "C1").at(-2).text,
    "❓ I can't tell what the answer means · sent with your follow-up",
  );
});

test("followRows offers a follow-up on an answered comment, and to change one you hold", () => {
  assert.deepEqual(followRows(answered(), "C1"), [
    { act: "follow", mark: "↩", label: "Follow up on C1" },
  ]);
  assert.deepEqual(followRows(followed(), "C1"), [
    { act: "follow", mark: "✎", label: "Edit your follow-up on C1" },
    { act: "remove", mark: "✕", label: "Remove your follow-up on C1" },
  ]);
  assert.equal(
    followRows(followed(), "C1", true)[1].label,
    "Click again to remove your follow-up on C1 for good",
  );
  assert.equal(followRows(followed({ sent: "S2" }), "C1").length, 1);
  assert.equal(followRows(followed({ asked: true }), "C1").length, 1);
  assert.deepEqual(followRows(answered(), "C2"), []);
});

test("followable gives an answered comment's place and the follow-up you hold on it", () => {
  const thread = followable(followed(), "C1");

  assert.deepEqual([thread?.id, thread?.round], ["C1", 2]);
  assert.deepEqual(thread?.place, pendingComment(commented(), "C1")?.place);
  assert.equal(thread?.pending?.body, "renamed\nto what?");
  assert.equal(followable(answered(), "C1")?.pending, null);
  assert.equal(followable(answered(), "C2"), null);
  assert.equal(followable(answered(), "C9"), null);
  assert.equal(followable(diff(), "C1"), null);
});

test("followLabel names the comment, and says whether it changes the one you hold", () => {
  assert.equal(
    followLabel("C2", false),
    "Follow up on C2 · it goes on C2's thread",
  );
  assert.equal(
    followLabel("C2", true),
    "Edit your follow-up on C2 · it goes on C2's thread",
  );
});

// A round whose finding F1 the worker hasn't answered, with what you made of it.
const found = (/** @type {object} */ over = {}) => ({ ...diff(), ...over });

// The same round after the worker answered F1, and a finding F1 stands for.
const fixedFinding = (/** @type {object} */ over = {}) => ({
  ...diff(
    [changed],
    [
      thread("F1", {
        merged: ["F3"],
        replies: [
          { on: "F3", at: 4, proposes: "wontfix", note: "the same as F1" },
          { on: "F1", at: 5, proposes: "fixed", note: "read two" },
        ],
      }),
    ],
  ),
  ...over,
});

const markedFinding = (
  /** @type {string} */ mark,
  /** @type {string | null} */ sent = null,
) => ({ marks: [{ on: "F1", at: 7, mark, sent, asked: false }] });

const followedFinding = (/** @type {object} */ over = {}) => ({
  follow_ups: [
    {
      on: "F1",
      at: 8,
      body: "main reads two",
      asked: false,
      sent: null,
      after: 0,
      ...over,
    },
  ],
});

test("markRows offers the three marks on a finding at once, and says what each tells the worker", () => {
  const unanswered = markRows(found(markedFinding("down")), "F1");
  const answeredNow = markRows(fixedFinding(), "F1");

  assert.deepEqual(unanswered, [
    {
      name: "up",
      emoji: "👍",
      given: false,
      label: "I agree with the finding · the worker fixes F1",
    },
    {
      name: "down",
      emoji: "👎",
      given: true,
      label: "I dispute the finding · the worker won't fix F1",
    },
    {
      name: "question",
      emoji: "❓",
      given: false,
      label: "I can't tell what the finding means · the worker explains F1",
    },
  ]);
  assert.deepEqual(
    answeredNow.map((row) => row.label),
    [
      "The answer settles it",
      "The answer doesn't settle it",
      "I can't tell what the answer means",
    ],
  );
  assert.deepEqual(markRows(found(), "F9"), []);
});

test("an answer to a finding that F1 stands for is an answer in F1's thread", () => {
  const merged = diff(
    [changed],
    [
      thread("F1", {
        merged: ["F3"],
        replies: [{ on: "F3", at: 4, proposes: "wontfix", note: "as F1" }],
      }),
    ],
  );

  assert.equal(markRows(merged, "F1")[1].label, "The answer doesn't settle it");
  assert.equal(lines(merged, "src/a.rs")[4].label, "F1 must · worker wontfix");
});

test("a thumb up tells the worker to fix a finding it wasn't handed, and goes when you submit", () => {
  const up = { marks: [{ ...markedFinding("up").marks[0], goes: true }] };
  const row = lines(found(up), "src/a.rs")[4];
  const handed = found({ ...markedFinding("up"), handed_back: ["F1"] });

  assert.equal(
    row.label,
    "F1 must · 👍 goes when you submit · the worker fixes F1",
  );
  assert.equal(
    markRows(found(), "F1")[0].label,
    "I agree with the finding · the worker fixes F1",
  );
  assert.equal(
    detail(found(up), "F1").at(-1)?.text,
    "👍 I agree with the finding · the worker fixes F1 · it goes to the worker when you submit",
  );
  assert.equal(lines(handed, "src/a.rs")[4].label, "F1 must");
  assert.equal(
    markRows(handed, "F1")[0].label,
    "I agree with the finding · the worker already has F1 to fix",
  );
});

test("a thumb down on a finding the worker already has says to follow up now", () => {
  const handed = found({ ...markedFinding("down"), handed_back: ["F1"] });

  assert.equal(
    markRows(handed, "F1")[1].label,
    "I dispute the finding · the worker already has F1 · follow up now to stop the fix",
  );
  assert.equal(
    lines(handed, "src/a.rs")[4].label,
    "F1 must · 👎 goes when you submit · the worker already has F1 · follow up now to stop the fix",
  );
  assert.equal(
    markRows(handed, "F1")[2].label,
    "I can't tell what the finding means · the worker explains F1",
  );
});

test("a finding's row says a thumb down means the worker won't fix it", () => {
  const row = (/** @type {object} */ over) => lines(found(over), "src/a.rs")[4];

  assert.equal(
    row(markedFinding("down")).label,
    "F1 must · 👎 goes when you submit · the worker won't fix F1",
  );
  assert.equal(
    row(markedFinding("question")).label,
    "F1 must · ❓ goes when you submit · the worker explains F1",
  );
  assert.equal(row(markedFinding("up")).label, "F1 must");
  assert.deepEqual(
    ["up", "down", "question"].map((mark) => row(markedFinding(mark)).emoji),
    ["👍", "👎", "❓"],
  );
  assert.equal(row(markedFinding("down")).waits, false);
});

test("a finding's row waits for the worker once a submission sent your mark or your follow-up", () => {
  const row = (/** @type {object} */ over) => lines(found(over), "src/a.rs")[4];
  const sent = row(markedFinding("down", "S2"));
  const blocked = row({ ...markedFinding("down", "S2"), waiting: ["S2"] });
  const pending = row(followedFinding());
  const asked = row(followedFinding({ asked: true }));

  assert.equal(
    sent.label,
    "F1 must · 👎 sent in S2 · the worker won't fix F1 · waiting for the worker",
  );
  assert.deepEqual(
    [sent.waits, sent.emoji, sent.colour],
    [true, "👀", "blocked"],
  );
  assert.equal(
    blocked.label,
    "F1 must · 👎 waiting in S2 · the worker won't fix F1",
  );
  assert.deepEqual([blocked.waits, blocked.emoji], [false, "👎"]);
  assert.equal(pending.label, "F1 must · follow-up goes when you submit");
  assert.equal(
    asked.label,
    "F1 must · follow-up asked · waiting for the worker",
  );
  assert.deepEqual([asked.waits, asked.emoji], [true, "👀"]);
});

test("a finding's row names what the worker last proposed, and a mark on that answer", () => {
  const plain = lines(fixedFinding(), "src/a.rs")[4];
  const marked = lines(fixedFinding(markedFinding("down")), "src/a.rs")[4];
  const listed = threadRows(fixedFinding(markedFinding("down")))[0];

  assert.equal(plain.label, "F1 must · worker fixed");
  assert.equal(
    marked.label,
    "F1 must · worker fixed · 👎 goes when you submit",
  );
  assert.equal(listed.label, marked.label);
});

test("followRows and followable take a finding the worker hasn't answered", () => {
  const ranged = diff([changed], [thread("F1", {}, { line: 2, end_line: 4 })]);

  assert.deepEqual(followRows(found(), "F1"), [
    { act: "follow", mark: "↩", label: "Follow up on F1" },
  ]);
  assert.deepEqual(followRows(found(followedFinding()), "F1"), [
    { act: "follow", mark: "✎", label: "Edit your follow-up on F1" },
    { act: "remove", mark: "✕", label: "Remove your follow-up on F1" },
  ]);
  assert.deepEqual(followable(found(followedFinding()), "F1"), {
    id: "F1",
    round: 1,
    place: { file: "src/a.rs", line: 2, end: null, old: false },
    pending: followedFinding().follow_ups[0],
  });
  assert.deepEqual(followable(ranged, "F1")?.place, {
    file: "src/a.rs",
    line: 2,
    end: 4,
    old: false,
  });
  assert.equal(followable(found(), "F9"), null);
  assert.equal(
    followLabel("F1", false),
    "Follow up on F1 · it goes on F1's thread",
  );
});

test("detail puts your mark on an unanswered finding before your follow-ups", () => {
  const parts = detail(
    found({ ...markedFinding("down"), ...followedFinding() }),
    "F1",
  );

  assert.deepEqual(parts.slice(-2), [
    {
      label: "You marked the finding",
      text: "👎 I dispute the finding · the worker won't fix F1 · it goes to the worker when you submit",
    },
    {
      label: "You followed up · pending",
      text: "main reads two",
      colour: "idle",
    },
  ]);
  assert.equal(
    detail(found(markedFinding("up")), "F1").at(-1)?.text,
    "👍 I agree with the finding · the worker fixes F1",
  );
});

test("detail puts your mark under the worker's latest answer to the finding, then what you said next", () => {
  const parts = detail(
    fixedFinding({
      ...markedFinding("question", "S2"),
      ...followedFinding({ after: 2, sent: "S2" }),
    }),
    "F1",
  );

  assert.deepEqual(parts.slice(-4), [
    { label: "Worker proposes wontfix", text: "the same as F1" },
    { label: "Worker proposes fixed", text: "read two" },
    {
      label: "You marked it",
      text: "❓ I can't tell what the answer means · sent in submission S2",
    },
    {
      label: "You followed up · sent in submission S2",
      text: "main reads two",
      colour: "idle",
    },
  ]);
  assert.equal(parts[0].label, "F1 must · confirmed · standards");
});

test("opensFollowUp opens the composer for a thumb down or a question mark, and keeps a draft", () => {
  assert.deepEqual(
    ["up", "down", "question", null, "a mark this pane doesn't know"].map(
      (mark) => opensFollowUp(mark),
    ),
    [false, true, true, false, false],
  );
  assert.equal(opensFollowUp("down", "  "), true);
  assert.equal(opensFollowUp("down", "half a comment"), false);
});

test("followUpArgs names the comment and the worktree, and holds, sends now, or removes", () => {
  const here = { space: "sp1", folder: "/work/fix" };
  const start = [
    "review",
    "follow-up",
    "C1",
    "--json",
    "--space",
    "sp1",
    "--folder",
    "/work/fix",
  ];

  assert.deepEqual(followUpArgs(here, "C1", "-- why?"), [
    ...start,
    "--body=-- why?",
  ]);
  assert.deepEqual(followUpArgs(here, "C1", "why?", true), [
    ...start,
    "--body=why?",
    "--now",
  ]);
  assert.deepEqual(followUpArgs(here, "C1", null, true), [
    ...start,
    "--remove",
  ]);
  assert.deepEqual(followUpArgs({ space: "sp1", folder: null }, "C1", null), [
    "review",
    "follow-up",
    "C1",
    "--json",
    "--space",
    "sp1",
    "--remove",
  ]);
});

test("followedUp says who was sent a follow-up, or that heelr holds it", () => {
  const said = (/** @type {object} */ result) =>
    followedUp(JSON.stringify({ on: "C1", ...result }));
  const sent = { run: "fix", reached: "live", line_sent: true, reason: null };

  assert.equal(said({ sent }), "Followed up on C1 · sent to run fix");
  assert.equal(said({ removed: true }), "Removed your follow-up on C1");
  assert.equal(
    said({ removed: false, replaced: true }),
    "Changed your pending follow-up on C1 · it goes when you submit",
  );
  assert.equal(
    said({ removed: false, replaced: false }),
    "Added a pending follow-up on C1 · it goes when you submit",
  );
  assert.equal(followedUp("not JSON"), "Followed up");
  assert.equal(followedUp('{"id":"C1"}'), "Followed up");
  assert.equal(followedUp("null"), "Followed up");
});

test("the submit bar counts the follow-ups a submission sends, and they make it a comment", () => {
  const following = (/** @type {string[]} */ ids) => ({
    ...followed(),
    follow_ups_to_send: ids,
  });
  const only = (/** @type {string[]} */ ids) => ({
    ...diff(),
    follow_ups_to_send: ids,
  });

  assert.equal(
    submitLabel(following(["C1"])),
    "Submit round 2 · 4 comments pending on it · 1 follow-up to send · you asked for changes on it in submission S1",
  );
  assert.equal(
    submitLabel(following(["C1", "C7"])),
    "Submit round 2 · 4 comments pending on it · 2 follow-ups to send · you asked for changes on it in submission S1",
  );
  assert.equal(
    submitLabel(following([])),
    "Submit round 2 · 4 comments pending on it · you asked for changes on it in submission S1",
  );
  // One pending on an earlier round's comment has no row here, and still goes.
  assert.equal(defaultVerdict(only(["C7"])), "comment");
  assert.equal(defaultVerdict(only([])), null);
});
test("a submission's line names the comments whose follow-ups it sent", () => {
  const line = (/** @type {object} */ over) =>
    commentDetail(
      { ...partlySent(), submissions: [submission("S1", over)] },
      "C1",
    ).at(-1).text;

  assert.equal(
    line({ comments: ["C1"], marks: ["C3"], follow_ups: ["C3", "C4"] }),
    "S1 asked for changes on round 2, with C1, and your marks on C3, and your follow-ups on C3, C4",
  );
  assert.equal(
    line({ comments: ["C1"], marks: [], follow_ups: ["C3"] }),
    "S1 asked for changes on round 2, with C1, and your follow-ups on C3",
  );
  assert.equal(
    receiptLine(
      receipt(
        JSON.stringify({
          ...submission("S2", { comments: [], follow_ups: ["C1"] }),
          path: null,
        }),
        review(2),
      ),
      diff(),
    )?.did,
    "S2 asked for changes on round 2, with your follow-ups on C1",
  );
  assert.equal(
    receiptLine(
      receipt(
        JSON.stringify({
          ...submission("S2", {
            comments: [],
            marks: ["C1"],
            follow_ups: ["C1"],
          }),
          path: null,
        }),
        review(2),
      ),
      diff(),
    )?.did,
    "S2 asked for changes on round 2, with your marks on C1, and your follow-ups on C1",
  );
});

test("markArgs names the comment, the worktree, and the mark or none", () => {
  const here = { space: "sp1", folder: "/work/fix" };

  assert.deepEqual(markArgs(here, "C1", "question"), [
    "review",
    "mark",
    "C1",
    "--json",
    "--space",
    "sp1",
    "--folder",
    "/work/fix",
    "--question",
  ]);
  assert.deepEqual(markArgs({ space: "sp1", folder: null }, "C1", null), [
    "review",
    "mark",
    "C1",
    "--json",
    "--space",
    "sp1",
    "--none",
  ]);
});

// The same diff with C2 asked and waiting, and C3 asked and answered.
const questioned = () => {
  const d = answered();
  d.comments = d.comments.map((c) =>
    c.id === "C2" || c.id === "C3" ? { ...c, asked: true } : c,
  );
  d.submissions = [submission("S1", { comments: ["C1"] })];
  return d;
};

test("a question's row says it was asked, and shows as working until it's answered", () => {
  const items = lines(questioned(), "src/a.rs");
  const loose = [
    ...outside(questioned(), "src/a.rs"),
    ...outside(questioned(), null),
  ];

  assert.equal(items[3].label, "C2 you · asked · waiting for the worker");
  assert.equal(items[3].colour, "working");
  assert.equal(items[3].waits, true);
  assert.equal(items[3].emoji, "👀");
  assert.equal(loose[0].emoji, "");
  assert.equal(loose[0].label, "C3 you · asked · worker answered");
  assert.equal(loose[0].colour, "muted");
  assert.equal(loose[0].waits, false);
  assert.equal(loose[1].colour, "accent");
  assert.equal(loose[1].waits, false);
});

test("commentDetail says a question went when it was asked", () => {
  assert.deepEqual(commentDetail(questioned(), "C2").at(-1), {
    label: "Asked",
    text: "It went to the worker when you asked it",
  });
  assert.equal(commentDetail(questioned(), "C3").at(-2).label, "Asked");
});

test("pendingCount leaves out a question", () => {
  assert.equal(pendingCount(questioned()), 3);
  assert.equal(
    submitLabel(questioned()),
    "Submit round 2 · 3 comments pending on it · you asked for changes on it in submission S1",
  );
});

test("commentArgs asks with the arguments a comment takes", () => {
  const where = { space: "sp1", machine: null, folder: "/repos/work" };
  const place = { file: "src/a.rs", line: 2, old: true };

  const added = commentArgs(where, 2, place, "why?");
  const question = commentArgs(where, 2, place, "why?", true);

  assert.deepEqual(question.slice(0, 2), ["review", "ask"]);
  assert.deepEqual(question.slice(2), added.slice(2));
  assert.equal(added[1], "comment");
});

test("asked says who was sent the question", () => {
  const sent = {
    run: "fix",
    address: "t1",
    reached: "live",
    line_sent: true,
    reason: null,
  };
  const result = (extra) =>
    JSON.stringify({
      schema: 1,
      ...comment("C3", { asked: true }),
      sent,
      ...extra,
    });

  assert.equal(asked(result({})), "Asked C3 · sent to run fix");
  assert.equal(
    asked(result({ sent: { ...sent, reached: "fresh", line_sent: false } })),
    "Asked C3 · sent to run fix, which heelr started again with a new session · its line wasn't sent: hc gave no reason",
  );
  assert.equal(asked(result({ sent: null })), "Asked");
  assert.equal(asked("asked C3"), "Asked");
  assert.equal(asked("null"), "Asked");
});

test("pendingCount leaves out each comment a submission sent", () => {
  assert.equal(pendingCount(commented()), 6);
  assert.equal(pendingCount(partlySent()), 4);
  assert.equal(pendingCount(diff()), 0);
});

test("submitArgs names the round and the verdict, and a body only when it says something", () => {
  const where = { space: "sp1", machine: null, folder: "/repos/work" };
  const start = ["review", "submit", "--json", "--space", "sp1"];

  assert.deepEqual(submitArgs(where, 2, "approve", "  "), [
    ...start,
    "--folder",
    "/repos/work",
    "--round",
    "2",
    "--verdict",
    "approve",
  ]);
  assert.deepEqual(
    submitArgs({ ...where, folder: null }, 1, "request-changes", " -x "),
    [...start, "--round", "1", "--verdict", "request-changes", "--body=-x"],
  );
});

test("VERDICTS_TO_GIVE names the verdicts as the CLI takes them", () => {
  assert.deepEqual(
    VERDICTS_TO_GIVE.map((verdict) => verdict.name),
    ["request-changes", "comment", "approve"],
  );
});

test("defaultVerdict follows what the submission sends", () => {
  const suggesting = comment("C9", {
    body: "use this\n```suggestion\nlet total = 0;\n```",
  });
  const only = (/** @type {object[]} */ comments) => ({ ...diff(), comments });
  const sent = {
    ...only([suggesting]),
    submissions: [submission("S1", { comments: ["C9"] })],
  };

  assert.equal(defaultVerdict(only([suggesting])), "request-changes");
  assert.equal(
    defaultVerdict({ ...diff(), pending_before: [suggesting] }),
    "request-changes",
  );
  assert.equal(defaultVerdict(only([comment("C1")])), "comment");
  assert.equal(defaultVerdict({ ...sent, marks_to_send: ["C9"] }), "comment");
});

test("defaultVerdict chooses none when the submission sends nothing, so Enter approves nothing", () => {
  const suggesting = comment("C9", {
    body: "use this\n```suggestion\nlet total = 0;\n```",
  });
  const sent = {
    ...diff(),
    comments: [suggesting],
    submissions: [submission("S1", { comments: ["C9"] })],
  };

  assert.equal(defaultVerdict(diff()), null);
  assert.equal(defaultVerdict(sent), null);
  assert.equal(defaultVerdict({ ...sent, marks_to_send: [] }), null);
  assert.equal(
    defaultVerdict({ ...diff(), comments: [{ ...suggesting, asked: true }] }),
    null,
  );
});

test("submitHint says to choose a verdict until one is chosen", () => {
  assert.equal(
    submitHint(null),
    "Choose a verdict, then Enter submits it · Esc closes",
  );
  assert.equal(submitHint("approve"), "Enter submits it · Esc closes");
});

test("submitLabel names the verdict the round already has", () => {
  const with_ = (/** @type {object[]} */ submissions) =>
    submitLabel({ ...diff(), submissions });
  const approved = submission("S2", { verdict: "approve" });

  assert.equal(
    with_([approved]),
    "Submit round 2 · no comment pending on it · you approved it in submission S2",
  );
  assert.equal(
    with_([approved, submission("S3")]),
    "Submit round 2 · no comment pending on it · you asked for changes on it in submission S3",
  );
  // A comment decides nothing, and a verdict on another round isn't this round's.
  assert.equal(
    with_([approved, submission("S3", { verdict: "comment" })]),
    "Submit round 2 · no comment pending on it · you approved it in submission S2",
  );
  assert.equal(
    with_([submission("S1", { verdict: "approve", round: 1 })]),
    "Submit round 2 · no comment pending on it",
  );
});

test("submitLabel counts the comments pending on the round", () => {
  assert.equal(
    submitLabel(partlySent()),
    "Submit round 2 · 4 comments pending on it · you asked for changes on it in submission S1",
  );
  assert.equal(
    submitLabel({ ...diff(), comments: [comment("C1")] }),
    "Submit round 2 · 1 comment pending on it",
  );
  assert.equal(
    submitLabel(diff()),
    "Submit round 2 · no comment pending on it",
  );
});

// Round 2's diff while C7 is still pending on round 1.
const pendingBefore = () => ({
  ...diff(),
  comments: [comment("C8")],
  pending_before: [comment("C7", { round: 1, line: 9, end_line: 9 })],
});

test("submitLabel counts the comments still pending on an earlier round apart", () => {
  assert.equal(
    submitLabel(pendingBefore()),
    "Submit round 2 · 1 comment pending on it · 1 pending on an earlier round",
  );
  assert.equal(
    submitLabel({ ...pendingBefore(), comments: [] }),
    "Submit round 2 · no comment pending on it · 1 pending on an earlier round",
  );
});

test("commentDetail finds a comment pending on an earlier round and says which", () => {
  const parts = commentDetail(pendingBefore(), "C7");

  assert.deepEqual(
    parts.map((part) => [part.label, part.text]),
    [
      ["C7 · your comment", "name this"],
      ["Where", "src/a.rs:9, as round 1 froze it"],
      ["On", "two"],
      ["Pending", "It goes to the worker when you submit"],
    ],
  );
  assert.equal(
    commentDetail(pendingBefore(), "C8")[1].text,
    "src/a.rs:2",
    "a comment of the round itself names no round",
  );
});

// What `heelr review submit --json` printed for S2, which asked for changes on round 2
// with C2 at time 3, and the receipt the pane keeps of it.
const printed = (extra = {}) =>
  JSON.stringify({
    schema: 1,
    worktree: "work",
    ...submission("S2", { comments: ["C2"] }),
    path: "/state/reviews/work.submission-S2.md",
    sent: null,
    waits: null,
    ...extra,
  });
const sentTo = (extra = {}) => ({
  sent: {
    run: "alpha",
    address: "t177",
    reached: "live",
    line_sent: true,
    reason: null,
    ...extra,
  },
});
const blocked = (watched) => ({
  waits: { run: "alpha", address: "t177", watched },
});
const said = (extra, d = diff()) =>
  receiptLine(receipt(printed(extra), review(2)), d)?.said;

test("receiptLine says where a sent submission went and that its reply is awaited", () => {
  assert.equal(
    said(sentTo()),
    "Sent submission S2 to alpha (t177) · waiting for its reply",
  );
  assert.equal(
    receiptLine(receipt(printed(sentTo()), review(2)), diff())?.did,
    "S2 asked for changes on round 2, with C2",
  );
});

test("receiptLine says when heelr started the worker again", () => {
  assert.equal(
    said(sentTo({ reached: "resumed" })),
    "Sent submission S2 to alpha (t177), which heelr started again with the session it had · waiting for its reply",
  );
  assert.equal(
    said(sentTo({ reached: "fresh" })),
    "Sent submission S2 to alpha (t177), which heelr started again with a new session · waiting for its reply",
  );
});

test("receiptLine says when the line didn't reach the worker, and why", () => {
  assert.equal(
    said(sentTo({ line_sent: false, reason: "busy" })),
    "Sent submission S2 to alpha (t177) · its line didn't reach the worker: busy",
  );
  assert.equal(
    said(sentTo({ line_sent: false })),
    "Sent submission S2 to alpha (t177) · its line didn't reach the worker: hc gave no reason",
  );
});

test("receiptLine awaits no reply to an approval that carries nothing to answer", () => {
  const approved = { ...sentTo(), verdict: "approve", body: "ship it" };

  assert.equal(
    said({ ...approved, comments: [], body: null }),
    "Sent submission S2 to alpha (t177) · it has nothing to answer",
  );
  assert.equal(
    said(approved),
    "Sent submission S2 to alpha (t177) · waiting for its reply",
    "an approval with a comment awaits its answer",
  );
  assert.equal(
    said({ ...approved, comments: [], marks: ["F1"] }),
    "Sent submission S2 to alpha (t177) · waiting for its reply",
  );
  assert.equal(
    said({ ...approved, comments: [], follow_ups: ["C1"] }),
    "Sent submission S2 to alpha (t177) · waiting for its reply",
  );
});

test("receiptLine says the watcher sends a blocked worker's submission later", () => {
  assert.equal(
    said(blocked(true)),
    "Submission S2 waits for alpha (t177), which is blocked · the watcher sends it once alpha isn't",
  );
  assert.equal(
    said(blocked(false)),
    "Submission S2 waits for alpha (t177), which is blocked · the space has no watcher to send it later",
  );
});

test("receiptLine says which worker the watcher sent a blocked worker's submission", () => {
  const went = (sent) => ({
    ...diff(),
    waiting: [],
    waited: [{ submission: "S2", sent, ended: null }],
  });
  const to = (extra = {}) => ({
    run: "alpha",
    address: "t178",
    reached: "fresh",
    line_sent: true,
    reason: null,
    ...extra,
  });

  assert.equal(
    said(blocked(true), went(to())),
    "Sent submission S2 to alpha (t178), which heelr started again with a new session · waiting for its reply",
    "the terminal is the one the watcher sent it to",
  );
  assert.equal(
    said(blocked(true), went(to({ line_sent: false, reason: "busy" }))),
    "Sent submission S2 to alpha (t178), which heelr started again with a new session · its line didn't reach the worker: busy",
  );
});

test("receiptLine says a blocked worker's submission went to nobody when its run ended", () => {
  const ended = {
    ...diff(),
    waiting: [],
    waited: [{ submission: "S2", sent: null, ended: "alpha" }],
  };

  assert.equal(
    said(blocked(true), ended),
    "Submission S2 went to nobody · heelr run done ended alpha while it waited",
  );
});

test("receiptLine says what became of a waiting submission on an earlier round's diff too", () => {
  const sent = {
    run: "alpha",
    address: "t178",
    reached: "live",
    line_sent: true,
    reason: null,
  };
  const earlier = (waited) => ({
    ...diff(),
    round: 1,
    waiting: [],
    waited: [{ submission: "S2", ...waited }],
  });

  assert.equal(
    said(blocked(true), earlier({ sent, ended: null })),
    "Sent submission S2 to alpha (t178) · waiting for its reply",
    "waited is the worktree's, whichever round the pane shows",
  );
  assert.equal(
    said(blocked(true), earlier({ sent: null, ended: "alpha" })),
    "Submission S2 went to nobody · heelr run done ended alpha while it waited",
  );
});

test("receiptLine claims no delivery for a submission a log from before says only went", () => {
  const old = {
    ...diff(),
    waiting: [],
    waited: [{ submission: "S2", sent: null, ended: null }],
  };

  assert.equal(
    said(blocked(false), old),
    "Submission S2 no longer waits for alpha · it was sent, or its run ended",
    "it names no watcher, which the space might not have",
  );
});

test("receiptLine keeps a blocked worker's submission waiting until the diff says what became of it", () => {
  const waits =
    "Submission S2 waits for alpha (t177), which is blocked · the watcher sends it once alpha isn't";
  const other = { submission: "S1", sent: null, ended: "alpha" };

  assert.equal(said(blocked(true), { ...diff(), waiting: ["S2"] }), waits);
  assert.equal(
    said(blocked(true), {
      ...diff(),
      waiting: ["S2"],
      waited: [{ submission: "S2", sent: null, ended: "alpha" }],
    }),
    waits,
    "an id the diff lists as waiting still waits, whatever an earlier review's S2 did",
  );
  assert.equal(
    said(blocked(true), { ...diff(), waiting: [], waited: [other] }),
    waits,
    "another submission's end isn't this one's",
  );
  assert.equal(
    said(blocked(true), {
      ...diff(),
      round: 1,
      waiting: ["S2"],
      waited: [{ submission: "S2", sent: null, ended: "alpha" }],
    }),
    waits,
    "an earlier round's diff lists the review's waiting submissions too, so an earlier review's S2 isn't taken for it",
  );
});

test("receiptLine goes once the worker answers on an earlier round's thread the submission carried", () => {
  const line = receipt(
    printed({ ...sentTo(), comments: [], follow_ups: ["C1"] }),
    review(2),
  );
  const before = (ids, at) => ({
    ...diff(),
    replies_before: [
      { ids, replies: [{ on: ids[0], at, proposes: "answered", note: "x" }] },
    ],
  });

  assert.equal(receiptLine(line, before(["C1"], 4)), null);
  assert.notEqual(
    receiptLine(line, before(["C1"], 3)),
    null,
    "an answer from before the submission isn't its reply",
  );
  assert.notEqual(
    receiptLine(line, before(["C7"], 4)),
    null,
    "a thread it didn't carry",
  );
  assert.equal(
    receiptLine(line, before(["F1", "C1"], 4)),
    null,
    "a thread is matched on any of its ids",
  );
});

test("receiptLine says when no worker was sent the submission", () => {
  assert.equal(
    said({}),
    "Recorded submission S2 · no run was delivered in work, so no worker was sent it",
  );
  assert.equal(
    said({ path: null }),
    "Recorded submission S2 · it had nothing for a worker to read, so it went to nobody",
  );
});

test("receiptLine goes once a later round opens", () => {
  const line = receipt(printed(sentTo()), review(2));

  assert.equal(receiptLine(line, { ...diff(), round: 3 }), null);
  assert.notEqual(receiptLine(line, { ...diff(), round: 1 }), null);
});

test("receiptLine goes once the worker answers on the round after the submission", () => {
  const line = receipt(printed(sentTo()), review(2));
  const reply = (at) => ({ on: "C2", at, proposes: "fixed", note: "done" });

  assert.equal(receiptLine(line, { ...diff(), replies: [reply(4)] }), null);
  assert.notEqual(
    receiptLine(line, { ...diff(), replies: [reply(3)] }),
    null,
    "an answer from before the submission isn't its reply",
  );
  assert.notEqual(
    receiptLine(line, { ...diff(), round: 1, replies: [reply(4)] }),
    null,
    "an answer on another round isn't its reply",
  );
});

test("receiptLine goes once the worker answers a finding's thread after the submission", () => {
  const line = receipt(
    printed({ ...sentTo(), verdict: "comment", comments: [], marks: ["F1"] }),
    review(2),
  );
  const answered = (at) => ({
    ...diff(),
    threads: [
      thread("F1", {
        replies: [{ on: "F1", at, proposes: "wontfix", note: "kept" }],
      }),
    ],
  });

  assert.equal(receiptLine(line, answered(4)), null);
  assert.notEqual(
    receiptLine(line, answered(3)),
    null,
    "an answer from before the submission isn't its reply",
  );
});

test("receiptLine stays when the worker answers something the submission didn't carry", () => {
  const line = receipt(
    printed({ ...sentTo(), marks: ["F2"], follow_ups: ["C3"] }),
    review(2),
  );
  const reply = (on) => ({ on, at: 4, proposes: "fixed", note: "done" });
  const answered = (on) => ({
    ...diff(),
    replies: on.startsWith("C") ? [reply(on)] : [],
    threads: on.startsWith("F") ? [thread(on, { replies: [reply(on)] })] : [],
  });

  assert.notEqual(
    receiptLine(line, answered("F1")),
    null,
    "a finding the watcher sent the worker isn't the submission's",
  );
  assert.notEqual(receiptLine(line, answered("C9")), null);
  assert.equal(receiptLine(line, answered("C2")), null, "its comment");
  assert.equal(receiptLine(line, answered("F2")), null, "its mark");
  assert.equal(receiptLine(line, answered("C3")), null, "its follow-up");
});

test("receiptLine goes once the worker answers a held change that a request for changes had it make", () => {
  const held = (verdict) =>
    receipt(
      printed({ ...sentTo(), verdict, comments: [], agreed: ["F2"] }),
      review(2),
    );
  const answered = {
    ...diff(),
    threads: [
      thread("F2", {
        replies: [{ on: "F2", at: 4, proposes: "fixed", note: "made it" }],
      }),
    ],
  };

  assert.equal(receiptLine(held("request-changes"), answered), null);
  assert.notEqual(
    receiptLine(held("comment"), answered),
    null,
    "another verdict lets the change go, so the worker's answer isn't to it",
  );
});

test("receiptLine waits for a reply only when the submission carried something to reply on", () => {
  const next = (extra) =>
    said({ ...sentTo(), comments: [], body: "tidy it", ...extra });

  assert.equal(
    next({ verdict: "comment", agreed: ["F2"], body: null }),
    "Sent submission S2 to alpha (t177) · it has nothing to answer",
    "a comment lets a held change go, so the worker has nothing to reply on",
  );
  assert.equal(
    next({ verdict: "comment" }),
    "Sent submission S2 to alpha (t177) · it answers in its terminal, and delivers again if it changes anything",
    "the worker acts on what you said about the round",
  );
  assert.equal(
    next({ verdict: "approve" }),
    "Sent submission S2 to alpha (t177) · it answers in its terminal, and delivers again if it changes anything",
  );
  assert.equal(
    next({ verdict: "comment", body: null }),
    "Sent submission S2 to alpha (t177) · it has nothing to answer",
  );
  assert.equal(
    next({ verdict: "request-changes" }),
    "Sent submission S2 to alpha (t177) · waiting for its next round",
    "a request with nothing to reply on is answered by a delivery",
  );
  assert.equal(
    next({ verdict: "request-changes", agreed: ["F2"] }),
    "Sent submission S2 to alpha (t177) · waiting for its reply",
    "a request has the worker reply on each held change it makes",
  );
});

test("receiptLine goes once the worker answers a thread through a finding it stands for", () => {
  const line = receipt(
    printed({ ...sentTo(), comments: [], agreed: ["F1"] }),
    review(2),
  );
  const answered = (on, merged, at = 4) => ({
    ...diff(),
    threads: [
      thread("F1", {
        merged,
        replies: [{ on, at, proposes: "fixed", note: "made it" }],
      }),
    ],
  });

  assert.equal(receiptLine(line, answered("F3", ["F3"])), null);
  assert.notEqual(
    receiptLine(line, answered("F3", ["F3"], 3)),
    null,
    "an answer from before the submission isn't its reply",
  );
  assert.equal(
    receiptLine(
      receipt(printed({ ...sentTo(), comments: [], marks: ["F3"] }), review(2)),
      answered("F1", ["F3"]),
    ),
    null,
    "a mark on a merged finding is answered on the thread's main id",
  );
  assert.notEqual(
    receiptLine(line, {
      ...answered("F3", []),
      threads: [
        thread("F3", {
          replies: [{ on: "F3", at: 4, proposes: "fixed", note: "x" }],
        }),
      ],
    }),
    null,
    "another thread's answer isn't the submission's",
  );
});

test("receiptLine shows nothing on another review's diff", () => {
  const line = receipt(printed(sentTo()), review(2));

  assert.notEqual(receiptLine(line, diff()), null);
  assert.equal(
    receiptLine(line, { ...diff(), space: "sp2" }),
    null,
    "another space, which the pane follows when the space changes",
  );
  assert.equal(
    receiptLine(line, { ...diff(), worktree: "other" }),
    null,
    "another worktree in the same space",
  );
  assert.equal(
    receiptLine(receipt("{}", review(2)), { ...diff(), space: "sp2" }),
    null,
    "output that isn't a submission is still the submitting review's",
  );
});

test("receipt keeps only output that is a submission", () => {
  assert.equal(receipt(printed(), review(2)).result?.id, "S2");
  assert.deepEqual(receipt("submitted S1", review(2)), {
    ...review(2),
    result: null,
  });
  assert.deepEqual(receipt("{}", review(2)), { ...review(2), result: null });
  assert.deepEqual(receipt("null", review(2)), { ...review(2), result: null });
});

test("receiptLine says a submission went when heelr didn't say where", () => {
  assert.deepEqual(receiptLine(receipt("{}", review(2)), diff()), {
    said: "Submitted round 2 · heelr didn't say where it went",
    did: "",
  });
});

test("fileRows counts a file's comments, under either name of a renamed file", () => {
  const renamed = file("src/b.rs", [], { old_path: "src/a.rs" });
  const d = { ...commented(), files: [changed, renamed, file("kept.rs", [])] };

  assert.deepEqual(
    fileRows(d).map((row) => row.comments),
    [3, 3, 1],
  );
  assert.equal(fileRows(diff())[0].comments, 0);
});

// A file with a kept line, a removed one, two added, and a kept one: rows 1 to 5.
const ranged = file("src/a.rs", [
  { kind: "hunk", old: null, new: null, text: "@@ -1,3 +1,4 @@" },
  row("context", 1, 1, "one"),
  row("removed", 2, null, "two"),
  row("added", null, 2, "second"),
  row("added", null, 3, "third"),
  row("context", 3, 4, "three"),
]);

test("extendPlace covers every line from the first clicked to the one clicked now", () => {
  const d = diff([ranged]);
  const first = { file: "src/a.rs", line: 4, old: false };

  const up = extendPlace(d, "src/a.rs", "row-3", first);
  const further = extendPlace(d, "src/a.rs", "row-1", up);

  assert.deepEqual(up, {
    file: "src/a.rs",
    line: 2,
    end: 4,
    old: false,
    anchor: 4,
  });
  assert.deepEqual(further, {
    file: "src/a.rs",
    line: 1,
    end: 4,
    old: false,
    anchor: 4,
  });
});

test("extendPlace counts down from the first line clicked", () => {
  const d = diff([ranged]);
  const first = { file: "src/a.rs", line: 2, old: false };

  const down = extendPlace(d, "src/a.rs", "row-5", first);

  assert.deepEqual(down, {
    file: "src/a.rs",
    line: 2,
    end: 4,
    old: false,
    anchor: 2,
  });
});

test("extendPlace gives the first line back for a click on it", () => {
  const d = diff([ranged]);
  const range = { file: "src/a.rs", line: 2, end: 4, old: false, anchor: 4 };

  const back = extendPlace(d, "src/a.rs", "row-5", range);

  assert.deepEqual(back, {
    file: "src/a.rs",
    line: 4,
    end: null,
    old: false,
    anchor: 4,
  });
  assert.equal(
    samePlace(back, { file: "src/a.rs", line: 4, old: false }),
    true,
  );
});

test("extendPlace counts a kept line in the base for a place in the base", () => {
  const d = diff([ranged]);
  const removed = { file: "src/a.rs", line: 2, old: true };

  const range = extendPlace(d, "src/a.rs", "row-5", removed);

  assert.deepEqual(range, {
    file: "src/a.rs",
    line: 2,
    end: 3,
    old: true,
    anchor: 2,
  });
});

test("extendPlace is null for an item with no line on the place's side", () => {
  const d = diff([ranged, file("src/b.rs", ranged.rows)]);
  const added = { file: "src/a.rs", line: 2, old: false };
  const removed = { file: "src/a.rs", line: 2, old: true };

  assert.equal(extendPlace(d, "src/a.rs", "row-2", added), null);
  assert.equal(extendPlace(d, "src/a.rs", "row-3", removed), null);
  assert.equal(extendPlace(d, "src/a.rs", "row-0", added), null);
  assert.equal(extendPlace(d, "src/a.rs", "finding-F1", added), null);
  assert.equal(extendPlace(d, "src/b.rs", "row-5", added), null);
  assert.equal(extendPlace(d, "src/a.rs", "row-5", null), null);
  assert.equal(
    extendPlace(d, "src/a.rs", "row-5", placeOfFile("src/a.rs")),
    null,
  );
  assert.equal(extendPlace(d, "src/a.rs", "row-5", placeOfFile(null)), null);
});

test("extendPlace names a renamed file's base by its old path", () => {
  const d = diff([file("src/b.rs", ranged.rows, { old_path: "src/a.rs" })]);

  const base = extendPlace(d, "src/b.rs", "row-5", {
    file: "src/a.rs",
    line: 2,
    old: true,
  });
  const round = extendPlace(d, "src/b.rs", "row-5", {
    file: "src/a.rs",
    line: 2,
    old: false,
  });

  assert.equal(base.end, 3);
  assert.equal(round, null);
});

test("inPlace is true for each line a place covers on its side", () => {
  const d = diff([ranged]);
  const range = { file: "src/a.rs", line: 2, end: 4, old: false };
  const inside = (place) =>
    [1, 2, 3, 4, 5].filter((n) => inPlace(d, "src/a.rs", `row-${n}`, place));

  assert.deepEqual(inside(range), [3, 4, 5]);
  assert.deepEqual(inside({ file: "src/a.rs", line: 2, old: false }), [3]);
  assert.deepEqual(inside({ file: "src/a.rs", line: 2, old: true }), [2]);
  assert.deepEqual(
    inside({ file: "src/a.rs", line: 1, end: 3, old: true }),
    [1, 2, 5],
  );
  assert.deepEqual(inside(placeOfFile("src/a.rs")), []);
  assert.deepEqual(inside(null), []);
  assert.equal(inPlace(d, "src/a.rs", "comment-C1", range), false);
});

test("commentArgs names the last line of a range", () => {
  const where = { space: "sp1", machine: null, folder: null };
  const range = { file: "src/a.rs", line: 2, end: 4, old: true, anchor: 4 };

  const args = commentArgs(where, 1, range, "x");
  const single = commentArgs(where, 1, { ...range, end: null }, "x");

  assert.deepEqual(args, [
    "review",
    "comment",
    "--json",
    "--space",
    "sp1",
    "--round",
    "1",
    "--file",
    "src/a.rs",
    "--line",
    "2",
    "--end-line",
    "4",
    "--old",
    "--body=x",
  ]);
  assert.equal(single.includes("--end-line"), false);
});

test("placeLabel names both ends of a range", () => {
  const range = { file: "src/a.rs", line: 12, end: 15, old: false };

  assert.equal(placeLabel(range, 2), "Comment on src/a.rs:12 to 15");
  assert.equal(
    placeLabel({ ...range, old: true }, 1, 2),
    "Comment on src/a.rs:12 to 15 in the base · of round 1, and the pane shows 2",
  );
  assert.equal(
    placeLabel({ ...range, end: null }, 2),
    "Comment on src/a.rs:12",
  );
});

test("samePlace tells a range from its first line", () => {
  const range = { file: "src/a.rs", line: 2, end: 4, old: false };

  assert.equal(samePlace(range, { ...range, anchor: 4 }), true);
  assert.equal(samePlace(range, { ...range, end: 5 }), false);
  assert.equal(samePlace(range, { ...range, end: null }), false);
  assert.equal(samePlace({ ...range, end: null }, { ...range, end: 2 }), true);
});

test("diffArgs names each file to expand as one argument", () => {
  const args = diffArgs({ space: "sp1", folder: null }, null, [
    "src/a.rs",
    "-odd.rs",
  ]);

  assert.deepEqual(args.slice(-2), ["--expand=src/a.rs", "--expand=-odd.rs"]);
});

test("diffArgs names each file to send the rows of as one argument, after the files to expand", () => {
  const args = diffArgs(
    { space: "sp1", folder: null },
    null,
    ["src/a.rs"],
    ["big.rs", "-odd.rs"],
  );

  assert.deepEqual(args.slice(-3), [
    "--expand=src/a.rs",
    "--rows=big.rs",
    "--rows=-odd.rs",
  ]);
});

test("lines pads each tab to the next stop of 4, and keeps what follows the last tab", () => {
  const diff = {
    files: [file("a.go", [row("added", null, 1, "\tab\tabcd\tend")])],
    threads: [],
  };

  const [item] = lines(diff, "a.go");

  assert.equal(item.text, "    ab  abcd    end");
});

test("lines reads a long line with no tab once, and not once from each character", () => {
  const long = "x".repeat(400_000);
  const diff = {
    files: [file("a.md", [row("added", null, 1, long)])],
    threads: [],
  };

  const from = performance.now();
  const [item] = lines(diff, "a.md");
  const took = performance.now() - from;

  assert.equal(item.text.startsWith("x".repeat(2000)), true);
  // Reading it from each character is 80 billion steps, which takes minutes.
  assert.equal(took < 1000, true, `it took ${took} ms`);
});

test("lines cuts a line of more than 2,000 characters and says how much it left out", () => {
  const diff = {
    files: [file("a.min.js", [row("added", null, 1, "x".repeat(2010))])],
    threads: [],
  };

  const [item] = lines(diff, "a.min.js");

  assert.equal(item.text, `${"x".repeat(2000)} … (10 more characters)`);
});

test("digits is the width of the largest line number, and never under three", () => {
  const short = { files: [file("a", [row("context", 7, 7, "x")])] };
  const long = {
    files: [
      file("a", [
        row("hunk", null, null, "@@"),
        row("removed", 12345, null, "x"),
      ]),
      file("b", [row("added", null, 99, "y")]),
    ],
  };

  assert.equal(digits(short), 3);
  assert.equal(digits(long), 5);
  assert.equal(digits({ files: [] }), 3);
});

// A file of 30 lines with line 12 changed, as heelr prints it with three lines around.
const inHunks = () =>
  file(
    "src/a.rs",
    [
      row("hunk", null, null, "@@ -9,7 +9,7 @@ fn outer() {"),
      row("context", 9, 9, "nine"),
      row("context", 10, 10, "ten"),
      row("context", 11, 11, "eleven"),
      row("removed", 12, null, "twelve"),
      row("added", null, 12, "TWELVE"),
      row("context", 13, 13, "thirteen"),
      row("context", 14, 14, "fourteen"),
      row("context", 15, 15, "fifteen"),
    ],
    { status: "modified" },
  );

// The same file as heelr prints it whole.
const whole = (extra = {}) =>
  file(
    "src/a.rs",
    [
      row("hunk", null, null, "@@ -1,30 +1,30 @@"),
      ...Array.from({ length: 30 }, (_, n) => n + 1).flatMap((n) =>
        n === 12
          ? [
              row("removed", 12, null, "twelve"),
              row("added", null, 12, "TWELVE"),
            ]
          : [row("context", n, n, `line ${n}`, extra[n])],
      ),
    ],
    { status: "modified", whole: true },
  );

const shape = (items) =>
  items.map((item) =>
    item.kind === "gap"
      ? `gap ${item.from}-${item.to} (${item.count})`
      : `${item.kind} ${item.old ?? ""}/${item.new ?? ""}`.trim(),
  );

test("fold puts a gap where a hunk starts and one after the last row", () => {
  const diff = { files: [inHunks()], threads: [] };

  const items = fold(diff, "src/a.rs");

  assert.deepEqual(shape(items), [
    "gap 1-8 (8)",
    "context 9/9",
    "context 10/10",
    "context 11/11",
    "removed 12/",
    "added /12",
    "context 13/13",
    "context 14/14",
    "context 15/15",
    "gap 16-null (null)",
  ]);
  assert.equal(items[0].key, "gap-1");
  assert.equal(items[0].text, "fn outer() {");
  assert.equal(items[1].key, "row-1");
  assert.equal(items.at(-1).key, "gap-16");
});

test("fold counts a gap between two hunks in the snapshot's lines", () => {
  const rows = [
    row("hunk", null, null, "@@ -1,2 +1,3 @@"),
    row("context", 1, 1, "one"),
    row("added", null, 2, "new"),
    row("context", 2, 3, "two"),
    row("hunk", null, null, "@@ -10,2 +11,1 @@ mod later"),
    row("context", 10, 11, "ten"),
    row("removed", 11, null, "eleven"),
  ];
  const diff = { files: [file("a", rows)], threads: [] };

  const items = fold(diff, "a");

  // The first hunk starts at line 1, so nothing is hidden before it. Lines 3 to 9 of
  // the base are lines 4 to 10 of the snapshot.
  assert.deepEqual(shape(items), [
    "context 1/1",
    "added /2",
    "context 2/3",
    "gap 4-10 (7)",
    "context 10/11",
    "removed 11/",
    "gap 12-null (null)",
  ]);
  assert.equal(items[3].text, "mod later");
});

test("fold gives a file that was added or deleted no gap, for it has no more lines", () => {
  const added = file(
    "new.rs",
    [
      row("hunk", null, null, "@@ -0,0 +1,2 @@"),
      row("added", null, 1, "a"),
      row("added", null, 2, "b"),
    ],
    { status: "added" },
  );
  const deleted = file(
    "gone.rs",
    [row("hunk", null, null, "@@ -1,1 +0,0 @@"), row("removed", 1, null, "a")],
    { status: "deleted" },
  );
  const diff = { files: [added, deleted], threads: [] };

  assert.deepEqual(shape(fold(diff, "new.rs")), ["added /1", "added /2"]);
  assert.deepEqual(shape(fold(diff, "gone.rs")), ["removed 1/"]);
});

test("fold gives what lines gives for a file with no rows, and nothing for no file", () => {
  const diff = { files: [file("pic.png", [], { binary: true })], threads: [] };

  assert.deepEqual(fold(diff, "pic.png"), lines(diff, "pic.png"));
  assert.deepEqual(fold(diff, "none"), []);
});

test("fold keeps three lines around a change of a whole file and folds the rest", () => {
  const diff = { files: [whole()], threads: [] };

  const items = fold(diff, "src/a.rs");

  assert.deepEqual(shape(items), [
    "gap 1-8 (8)",
    "context 9/9",
    "context 10/10",
    "context 11/11",
    "removed 12/",
    "added /12",
    "context 13/13",
    "context 14/14",
    "context 15/15",
    "gap 16-30 (15)",
  ]);
  assert.equal(items[0].text, "");
  // A row keeps the key of its place in the file heelr printed.
  assert.equal(items[1].key, "row-9");
});

test("fold shows the lines of a whole file that were asked for, and splits a gap around them", () => {
  const diff = { files: [whole()], threads: [] };

  const items = fold(diff, "src/a.rs", [7, 8, 20, 30]);

  assert.deepEqual(shape(items), [
    "gap 1-6 (6)",
    "context 7/7",
    "context 8/8",
    "context 9/9",
    "context 10/10",
    "context 11/11",
    "removed 12/",
    "added /12",
    "context 13/13",
    "context 14/14",
    "context 15/15",
    "gap 16-19 (4)",
    "context 20/20",
    "gap 21-29 (9)",
    "context 30/30",
  ]);
});

test("fold keeps a line of a whole file that a finding or a comment sits on", () => {
  const far = whole({ 2: ["F1"] });
  far.rows[25].comments = ["C1"];
  const diff = {
    files: [far],
    threads: [thread("F1")],
    comments: [comment("C1")],
  };

  const items = fold(diff, "src/a.rs");

  assert.deepEqual(shape(items).slice(0, 4), [
    "gap 1-1 (1)",
    "context 2/2",
    "finding /",
    "gap 3-8 (6)",
  ]);
  assert.deepEqual(shape(items).slice(-4), [
    "gap 16-23 (8)",
    "context 24/24",
    "comment /",
    "gap 25-30 (6)",
  ]);
});

test("reveal shows all of a short gap, and 20 lines at each end of a long one", () => {
  const short = reveal({ from: 5, to: 44 });
  const long = reveal({ from: 5, to: 45 });
  const top = reveal({ from: 1, to: 100 });
  const open = reveal({ from: 50, to: null });

  assert.deepEqual([short[0], short.at(-1), short.length], [5, 44, 40]);
  assert.deepEqual(long.slice(0, 20).at(-1), 24);
  assert.deepEqual(
    [long[0], long[20], long.at(-1), long.length],
    [5, 26, 45, 40],
  );
  assert.deepEqual([top[0], top.at(-1), top.length], [81, 100, 20]);
  assert.deepEqual([open[0], open.at(-1), open.length], [50, 69, 20]);
});

test("gapLabel counts the lines and says what they're in", () => {
  assert.equal(gapLabel({ count: 1, text: "" }), "1 unmodified line");
  assert.equal(
    gapLabel({ count: 12, text: "fn outer() {" }),
    "12 unmodified lines · fn outer() {",
  );
  assert.equal(gapLabel({ count: null, text: "" }), "Show more lines");
});

const view = (extra = {}) => ({ shown: {}, caps: {}, ...extra });

test("wrap cuts a line after the last space that fits, and loses no character", () => {
  const text = "alpha beta gamma delta epsilon zeta";

  const rows = wrap(text, 20);

  assert.deepEqual(rows, ["alpha beta gamma ", "delta epsilon zeta"]);
  assert.equal(rows.join(""), text);
  assert.deepEqual(wrap("short", 20), ["short"]);
  assert.deepEqual(wrap("", 20), [""]);
});

test("wrap cuts a word longer than a row, and never in the indentation", () => {
  const long = "x".repeat(45);
  const indented = `${" ".repeat(8)}${"y".repeat(30)}`;

  assert.deepEqual(wrap(long, 20), ["x".repeat(20), "x".repeat(20), "xxxxx"]);
  assert.deepEqual(wrap(indented, 20), [
    `${" ".repeat(8)}${"y".repeat(12)}`,
    "y".repeat(18),
  ]);
});

test("wrap takes no row narrower than 20 characters, and a whole number of columns", () => {
  assert.deepEqual(wrap("x".repeat(30), 3), ["x".repeat(20), "x".repeat(10)]);
  assert.deepEqual(wrap("x".repeat(30), 25.9), ["x".repeat(25), "xxxxx"]);
});

test("detailRows cuts each line of a part's text to the box, and keeps the part", () => {
  const parts = [
    { label: "On", text: "one\n  two" },
    { label: "Long", text: "x".repeat(100), colour: "idle" },
  ];

  // A box 347 wide holds 50 characters a row.
  const laid = detailRows(parts, 347);

  assert.deepEqual(laid[0], {
    label: "On",
    text: "one\n  two",
    rows: ["one", "  two"],
  });
  assert.deepEqual(laid[1].rows, ["x".repeat(50), "x".repeat(50)]);
  assert.equal(laid[1].colour, "idle");
  assert.deepEqual(detailRows(parts, 360)[1].rows, [
    "x".repeat(52),
    "x".repeat(48),
  ]);
});

test("detailHeight adds up the box's padding, its gaps, and each part's label and rows", () => {
  const one = [{ rows: ["a"] }];
  const two = [{ rows: ["a"] }, { rows: ["b", "c", "d"] }];

  assert.equal(detailHeight([]), 22);
  assert.equal(detailHeight(one), 22 + 20 + 20);
  assert.equal(detailHeight(two), 22 + 8 + (20 + 20) + (20 + 60));
  assert.deepEqual(DETAIL, { around: 22, gap: 8, label: 20, row: 20 });
});

test("rowAtOffset is the row that holds an offset, and the last row past the end", () => {
  const heights = [10, 20, 30];

  assert.deepEqual(
    [0, 9, 10, 29, 30, 59, 60, 999].map((offset) =>
      rowAtOffset(heights, offset),
    ),
    [0, 0, 1, 1, 2, 2, 2, 2],
  );
  assert.equal(rowAtOffset([], 5), 0);
});

test("pageKey reads Space as Page Down, Shift+Space as Page Up, and any other key as itself", () => {
  assert.equal(pageKey("space", {}), "pagedown");
  assert.equal(pageKey("space", { shift: false }), "pagedown");
  assert.equal(pageKey("space", { shift: true }), "pageup");
  assert.equal(pageKey("pagedown", { shift: true }), "pagedown");
  assert.equal(pageKey("j", {}), "j");
});

test("showsMore is true for a page down at the foot of a file the page draws part of", () => {
  const keys = ["added|a.rs|row-1", "added|a.rs|row-2", "cut|a.rs|cut"];
  const heights = [100, 100, 28];

  // The foot is on screen once the page has scrolled 128 of its 228 pixels.
  assert.equal(showsMore("pagedown", keys, heights, 128, 100), true);
  assert.equal(showsMore("pagedown", keys, heights, 127, 100), true);
  assert.equal(showsMore("pagedown", keys, heights, 126, 100), false);
  // A page shorter than the screen is at its foot from the start.
  assert.equal(showsMore("pagedown", keys, heights, 0, 500), true);
});

test("showsMore is false for any other key, and for a file the page draws all of", () => {
  const keys = ["added|a.rs|row-1", "cut|a.rs|cut"];
  const whole = ["cut|a.rs|cut", "added|a.rs|row-1"];

  assert.equal(showsMore("pageup", keys, [100, 28], 28, 100), false);
  assert.equal(showsMore("down", keys, [100, 28], 28, 100), false);
  assert.equal(showsMore("pagedown", whole, [28, 100], 28, 100), false);
  assert.equal(showsMore("pagedown", [], [], 0, 100), false);
});

test("scrollTo moves nine tenths of the screen for a page, and to either end", () => {
  const heights = Array.from({ length: 100 }, () => 10);
  const to = (key, offset) => scrollTo(key, heights, offset, 100);

  // The list shows the row it's asked for at the foot of the screen, so the row that
  // ends 90 pixels below the foot moves the page by 90.
  assert.equal(to("pagedown", 0), 18);
  assert.equal(to("pagedown", 5), 18);
  assert.equal(to("pagedown", 950), 99);
  // A row higher than a page is still the next one shown.
  assert.equal(scrollTo("pagedown", [50, 50, 300, 50], 0, 100), 2);
  assert.equal(scrollTo("pagedown", [50, 50, 30, 300], 0, 100), 2);
  assert.equal(to("pageup", 500), 41);
  assert.equal(to("pageup", 30), 0);
  assert.equal(to("home", 500), 0);
  assert.equal(to("end", 0), 99);
  // Rows 0 to 9 are on screen at the top, so Down shows row 10 and Up has nowhere to go.
  assert.equal(to("down", 0), 10);
  assert.equal(to("down", 5), 10);
  assert.equal(to("down", 900), 99);
  assert.equal(to("up", 0), 0);
  assert.equal(to("up", 50), 4);
  assert.equal(to("up", 55), 5);
  assert.equal(to("a", 0), null);
  assert.equal(scrollTo("end", [], 0, 100), null);
});

test("snapped gives each row the height the screen's pixels let it have", () => {
  const heights = [18, 18, 34, 28];
  // At a zoom of 0.8 on a screen of density 1, the rows are 17.5, 17.5, 33.75, and 27.5.
  const zoomed = snapped(heights, 96.25, 0.8);
  // At a zoom of 0.8 and a density of 1.5, a pixel is 1.2 of the screen's.
  const dense = snapped(heights, 18.3333 * 2 + 34.1667 + 28.3333, 0.8);

  assert.deepEqual(zoomed, [17.5, 17.5, 33.75, 27.5]);
  assert.deepEqual(
    dense.map((height) => Math.round(height * 100) / 100),
    [18.33, 18.33, 34.17, 28.33],
  );
  assert.deepEqual(snapped(heights, 98, 1), heights);
});

test("snapped shrinks every row alike when no density explains the list's height", () => {
  assert.deepEqual(snapped([10, 30], 20, 1), [5, 15]);
  assert.deepEqual(snapped([10, 30], 0, 1), [10, 30]);
  assert.deepEqual(snapped([], 20, 1), []);
});

test("headline counts the files and the findings, with a singular for one", () => {
  const many = diff([changed, file("b.rs", [])], []);

  assert.equal(headline(diff()), "1 file · 1 finding");
  assert.equal(headline(many), "2 files · 0 findings");
});

test("headline says which reviewers haven't finished the round, and counts the findings so far", () => {
  const read = (/** @type {string[]} */ reading) =>
    headline({ ...diff([changed], []), reading });

  assert.equal(
    read(["standards"]),
    "1 file · 0 findings so far · the standards reviewer hasn't finished",
  );
  assert.equal(
    read(["adversary", "standards"]),
    "1 file · 0 findings so far · the adversarial reviewer and the standards reviewer haven't finished",
  );
  assert.equal(
    read(["security", "adversary", "standards"]),
    "1 file · 0 findings so far · the security reviewer, the adversarial reviewer, and the standards reviewer haven't finished",
  );
  assert.equal(
    read(["spec"]).split(" · ")[2],
    "the `spec` reviewer hasn't finished",
  );
  assert.equal(
    read(["constructor", "__proto__"]).split(" · ")[2],
    "the `constructor` reviewer and the `__proto__` reviewer haven't finished",
  );
  assert.equal(read([]), "1 file · 0 findings");
  assert.equal(
    headline({ ...diff(), reading: ["standards"] }),
    "1 file · 1 finding so far · the standards reviewer hasn't finished",
  );
});

test("headline names the reviewers that read the round, before any that hasn't finished", () => {
  const read = (
    /** @type {string[]} */ read_by,
    /** @type {string[]} */ reading,
  ) => headline({ ...diff([changed], []), read_by, reading });

  assert.equal(
    read(["standards"], []),
    "1 file · 0 findings · read by standards",
  );
  assert.equal(
    read(["security", "adversary"], []),
    "1 file · 0 findings · read by security and adversary",
  );
  assert.equal(
    read(["security", "adversary", "standards"], []),
    "1 file · 0 findings · read by security, adversary, and standards",
  );
  assert.equal(
    read(["security"], ["standards"]),
    "1 file · 0 findings so far · read by security · the standards reviewer hasn't finished",
  );
  assert.equal(read([], []), "1 file · 0 findings");
});

test("headline counts the comments and the pending ones only when the round has some", () => {
  const one = { ...diff(), comments: [comment("C1")] };

  assert.equal(
    headline(commented()),
    "1 file · 1 finding · 6 comments, 6 pending",
  );
  assert.equal(
    headline(partlySent()),
    "1 file · 1 finding · 6 comments, 4 pending",
  );
  assert.equal(headline(one), "1 file · 1 finding · 1 comment, 1 pending");
  assert.equal(headline({ ...diff(), comments: [] }), headline(diff()));
});

test("composerHint offers a range only for a place on a line", () => {
  assert.equal(
    composerHint({ file: "src/a.rs", line: 2, old: false }),
    "A click on another line makes a range · Esc closes",
  );
  assert.equal(composerHint(placeOfFile("src/a.rs")), "Esc closes");
  assert.equal(composerHint(placeOfFile(null)), "Esc closes");
  assert.equal(composerHint(null), "Esc closes");
});

test("outside lists what's said about a file on no row of it, comments first", () => {
  const threads = [
    thread("F1"),
    thread("F2", {}, { line: 40, end_line: 44 }),
    thread("F3", {}, { file: "src/far.rs", line: 7, end_line: 7 }),
  ];
  const said = { ...partlySent(), threads, unplaced: ["F2", "F3"] };

  const items = outside(said, "src/a.rs");

  assert.deepEqual(items, [
    {
      key: "comment-C3",
      kind: "comment",
      id: "C3",
      label: "C3 you · sent in S1 · waiting for the worker",
      waits: true,
      emoji: "👀",
      colour: "working",
      summary: "name this",
      place: "src/a.rs",
    },
    {
      key: "finding-F2",
      kind: "finding",
      id: "F2",
      label: "F2 must",
      verdict: "confirmed",
      colour: "blocked",
      summary: "two is never read",
      waits: false,
      emoji: "",
      place: "src/a.rs:40 to 44",
    },
  ]);
  assert.deepEqual(outside(diff(), "src/a.rs"), []);
  assert.deepEqual(outside(said, "none.rs"), []);
});

test("outside puts on the round's page what's on the round or on a file it didn't change", () => {
  const threads = [
    thread("F1"),
    thread("F3", {}, { file: "src/far.rs", line: 7, end_line: 7 }),
  ];
  const said = { ...commented(), threads, unplaced: ["F3"] };

  const items = outside(said, null);

  assert.deepEqual(
    items.map((item) => `${item.key} · ${item.place}`),
    [
      "comment-C4 · the round",
      "comment-C5 · kept.rs:4 to 6",
      "comment-C6 · gone.rs:1 in the base",
      "finding-F3 · src/far.rs:7",
    ],
  );
});

test("outside lists a comment pending on an earlier round on the round's page, with its round", () => {
  const onRound = outside(pendingBefore(), null);
  const onFile = outside(pendingBefore(), "src/a.rs");

  assert.deepEqual(onRound, [
    {
      key: "comment-C7",
      kind: "comment",
      id: "C7",
      label: "C7 you · pending",
      waits: false,
      emoji: "",
      colour: "accent",
      summary: "name this",
      place: "src/a.rs:9 · round 1",
    },
  ]);
  assert.deepEqual(
    onFile.map((item) => `${item.id} · ${item.place}`),
    ["C8 · src/a.rs:2"],
  );
});

// Round 2's diff while F2, a note round 1 recorded, waits for the engineer.
const noteBefore = () => ({
  ...diff(),
  notes_before: [
    thread(
      "F2",
      { verdict: "unverified" },
      { severity: "note", line: 9, end_line: 9, summary: "nobody checked it" },
    ),
  ],
});

test("outside lists an earlier round's note on the round's page, last, with its round", () => {
  const onRound = outside(noteBefore(), null);
  const onFile = outside(noteBefore(), "src/a.rs");

  assert.deepEqual(
    onRound.map((item) => `${item.key} · ${item.label} · ${item.place}`),
    ["finding-F2 · F2 note · src/a.rs:9 · round 1"],
  );
  assert.deepEqual(onFile, []);
});

test("threadRows lists an earlier round's note on the round's page", () => {
  const rows = threadRows(noteBefore());

  assert.deepEqual(
    rows.map((r) => [r.key, r.finding, r.path]),
    [
      ["thread|F1", true, "src/a.rs"],
      ["thread|F2", true, null],
    ],
  );
});

test("detail gives an earlier round's note, and offers no follow-up on it", () => {
  const parts = detail(noteBefore(), "F2");

  assert.deepEqual(
    parts.map((part) => [part.label, part.text]),
    [
      ["F2 note · no verifier · standards", "nobody checked it"],
      ["Where", "src/a.rs:9"],
      ["Fails when", "a caller that passes two gets nothing"],
    ],
  );
  assert.deepEqual(followRows(noteBefore(), "F2"), []);
});

test("an earlier round's note shows the worker's answer", () => {
  const answered = noteBefore();
  answered.notes_before[0].replies = [
    { on: "F2", at: 5, proposes: "answered", note: "2.3 is current" },
  ];

  const parts = detail(answered, "F2");
  const [row] = outside(answered, null);

  assert.deepEqual(parts.at(-1), {
    label: "Worker proposes answered",
    text: "2.3 is current",
  });
  assert.equal(row.label, "F2 note · worker answered");
});

test("an earlier round's note takes a mark where General comments lists it, and a thumb up settles it", () => {
  const marked = {
    ...noteBefore(),
    marks: [
      {
        on: "F2",
        at: 6,
        mark: "down",
        goes: true,
        sent: null,
        asked: false,
      },
    ],
  };

  const offered = markRows(noteBefore(), "F2");
  const [row] = outside(marked, null);

  assert.deepEqual(
    offered.map((mark) => [mark.name, mark.label]),
    [
      [
        "up",
        "I agree with the finding · settles F2, so later rounds don't list it",
      ],
      ["down", "I dispute the finding · the worker won't fix F2"],
      [
        "question",
        "I can't tell what the finding means · the worker explains F2",
      ],
    ],
  );
  assert.equal(row.key, "finding-F2");
  assert.equal(row.emoji, "👎");
  assert.deepEqual(
    markRows(marked, "F2").map((mark) => [mark.name, mark.given]),
    [
      ["up", false],
      ["down", true],
      ["question", false],
    ],
  );
});

test("a note with no verdict looks apart from a finding that waits for its verifier", () => {
  const waiting = thread("F1", { verdict: "unverified" });
  const note = thread("F2", { verdict: "unverified" }, { severity: "note" });
  const judged = thread("F3", { verdict: "rejected" }, { severity: "note" });
  const said = { ...diff(), threads: [waiting, note, judged] };

  const rows = threadRows(said);
  const parts = detail(said, "F2");

  assert.deepEqual(
    rows.map((r) => [r.key, r.colour, r.verdict]),
    [
      ["thread|F1", "working", "not verified"],
      ["thread|F2", "unknown", "no verifier"],
      ["thread|F3", "dim", "rejected"],
    ],
  );
  assert.equal(parts[0].label, "F2 note · no verifier · standards");
  assert.equal(parts[0].colour, "unknown");
});

test("outside names a renamed file's comment in the base by the file's page", () => {
  const moved = file("new.rs", [row("added", null, 1, "x")], {
    old_path: "old.rs",
  });
  const said = {
    ...diff([moved], []),
    comments: [comment("C1", { file: "old.rs", side: "old", line: 30 })],
  };

  assert.deepEqual(
    outside(said, "new.rs").map((item) => item.id),
    ["C1"],
  );
  assert.deepEqual(outside(said, null), []);
});

test("filePage puts what's outside a file's rows over its folded rows", () => {
  const said = {
    ...diff(
      [inHunks()],
      [thread("F2", {}, { line: 90, end_line: 90 })],
      ["F2"],
    ),
  };

  const items = filePage(said, "src/a.rs", view());

  assert.deepEqual(
    items.map((item) => `${item.path} ${item.kind} ${item.key}`),
    [
      "src/a.rs finding finding-F2",
      "src/a.rs gap gap-1",
      ...[1, 2, 3].map((n) => `src/a.rs context row-${n}`),
      "src/a.rs removed row-4",
      "src/a.rs added row-5",
      ...[6, 7, 8].map((n) => `src/a.rs context row-${n}`),
      "src/a.rs gap gap-16",
    ],
  );
});

test("filePage shows the lines of a gap that were asked for", () => {
  const said = { files: [whole()], threads: [] };

  const folded = filePage(said, "src/a.rs", view());
  const shown = filePage(
    said,
    "src/a.rs",
    view({ shown: { "src/a.rs": [1] } }),
  );

  assert.equal(folded[0].kind, "gap");
  assert.deepEqual(
    shown.slice(0, 2).map((item) => item.kind),
    ["context", "gap"],
  );
});

test("filePage cuts a long file at 400 items, or at the cap it was raised to", () => {
  const long = file(
    "long.rs",
    [
      row("hunk", null, null, "@@ -0,0 +1,450 @@"),
      ...Array.from({ length: 450 }, (_, n) => row("added", null, n + 1, "x")),
    ],
    { status: "added" },
  );
  const said = { files: [long], threads: [] };

  const cut = filePage(said, "long.rs", view());
  const more = filePage(
    said,
    "long.rs",
    view({ caps: { "long.rs": raised(undefined) } }),
  );

  assert.equal(cut.length, 401);
  assert.deepEqual(cut.at(-1), {
    key: "cut",
    kind: "cut",
    count: 50,
    path: "long.rs",
  });
  assert.equal(cut.at(-2).new, "400");
  assert.equal(raised(undefined), 1400);
  assert.equal(raised(1400), 2400);
  assert.equal(more.length, 450);
  assert.equal(more.at(-1).kind, "added");
});

// A file of `count` added lines, with comment `C1` on line `on` and finding `F1` on line 2.
const longWith = (count, on) => ({
  files: [
    file(
      "long.rs",
      [
        row("hunk", null, null, `@@ -0,0 +1,${count} @@`),
        ...Array.from({ length: count }, (_, n) => ({
          ...row("added", null, n + 1, "x", n + 1 === 2 ? ["F1"] : undefined),
          ...(n + 1 === on ? { comments: ["C1"] } : {}),
        })),
      ],
      { status: "added" },
    ),
  ],
  threads: [thread("F1", {}, { file: "long.rs", line: 2 })],
  comments: [comment("C1", { file: "long.rs", line: on, end_line: on })],
});

test("capShowing raises the rows a page draws until a comment past them is one of them", () => {
  // The comment's item follows line 1450's, after the finding's item under line 2.
  const said = longWith(1500, 1450);

  const cap = capShowing(said, "long.rs", view(), "C1", false);

  assert.equal(cap, 2400);
  const page = filePage(said, "long.rs", view({ caps: { "long.rs": cap } }));
  assert.equal(
    page.some((item) => item.key === "comment-C1"),
    true,
  );
  assert.equal(
    filePage(said, "long.rs", view()).some((item) => item.key === "comment-C1"),
    false,
  );
});

test("capShowing raises the rows once when that's enough, from the cap the page has", () => {
  const said = longWith(1500, 600);

  assert.equal(capShowing(said, "long.rs", view(), "C1", false), 1400);
  assert.equal(
    capShowing(
      said,
      "long.rs",
      view({ caps: { "long.rs": 500 } }),
      "C1",
      false,
    ),
    1500,
  );
});

test("capShowing is null for one the page already draws, and for one on no row of the file", () => {
  const said = longWith(1500, 600);
  const drawn = view({ caps: { "long.rs": 1400 } });

  assert.equal(capShowing(said, "long.rs", view(), "F1", true), null);
  assert.equal(capShowing(said, "long.rs", drawn, "C1", false), null);
  assert.equal(capShowing(said, "long.rs", view(), "C9", false), null);
  assert.equal(capShowing(said, "other.rs", view(), "C1", false), null);
  // A finding's key isn't a comment's.
  assert.equal(capShowing(said, "long.rs", view(), "C1", true), null);
});

test("filePage draws all of a file of exactly 400 items, with nothing cut", () => {
  const full = file(
    "full.rs",
    Array.from({ length: 400 }, (_, n) => row("added", null, n + 1, "x")),
    { status: "added" },
  );

  const items = filePage({ files: [full], threads: [] }, "full.rs", view());

  assert.equal(items.length, 400);
  assert.equal(items.at(-1).kind, "added");
});

test("filePage with no file is the round's page, which says when it holds nothing", () => {
  const empty = filePage(diff(), null, view());
  const said = filePage(commented(), null, view());

  assert.deepEqual(empty, [
    {
      key: "message",
      kind: "message",
      text: "Nothing is said about the round as a whole yet",
      path: "",
    },
  ]);
  assert.deepEqual(
    said.map((item) => `${item.kind} ${item.id} '${item.path}'`),
    ["comment C4 ''", "comment C5 ''", "comment C6 ''"],
  );
});

test("noteKey is the key of the row the page draws for a finding or a comment", () => {
  assert.equal(noteKey("src/a.rs", "F1", true), "finding|src/a.rs|finding-F1");
  assert.equal(noteKey("src/a.rs", "C1", false), "comment|src/a.rs|comment-C1");
  assert.equal(noteKey(null, "C4", false), "comment||comment-C4");
  assert.equal(noteKey(null, "F3", true), "finding||finding-F3");
});

test("threadRows lists every finding and comment with the page it's on", () => {
  const threads = [
    thread("F1"),
    thread("F3", {}, { file: "src/far.rs", line: 7, end_line: 7 }),
  ];
  const said = {
    ...commented(),
    threads,
    pending_before: [comment("C7", { round: 1 })],
  };

  const rows = threadRows(said);

  assert.deepEqual(
    rows.map((r) => [r.key, r.finding, r.path]),
    [
      ["thread|F1", true, "src/a.rs"],
      ["thread|F3", true, null],
      ["thread|C1", false, "src/a.rs"],
      ["thread|C2", false, "src/a.rs"],
      ["thread|C3", false, "src/a.rs"],
      ["thread|C4", false, null],
      ["thread|C5", false, null],
      ["thread|C6", false, null],
      ["thread|C7", false, null],
    ],
  );
  assert.equal(rows[0].colour, "blocked");
  assert.equal(rows[0].summary, "two is never read");
  assert.equal(rows[2].summary, "name this and test it");
  assert.deepEqual(threadRows(diff([changed], [])), []);
});

test("a thread's row and its page's row have one key", () => {
  const said = {
    ...commented(),
    threads: [thread("F1"), thread("F3", {}, { file: "src/far.rs" })],
    unplaced: ["F3"],
  };

  for (const row of threadRows(said)) {
    const keys = filePage(said, row.path, view()).map(
      (item) => `${item.kind}|${item.path}|${item.key}`,
    );
    assert.ok(
      keys.includes(noteKey(row.path, row.id, row.finding)),
      `${row.id} has no row on the page of ${row.path}`,
    );
  }
});

// The files of a round in the order heelr gives them, which isn't the tree's.
const scattered = () =>
  diff(
    [
      ".gitignore",
      "docs/meta/reference/plan.md",
      ".claude/skills/planner/SKILL.md",
      ".claude/skills/planner/tests/lib.sh",
      ".claude/agents/builder.md",
      ".claude/skills/planner/check.sh",
      "docs/meta/authoring/guide.md",
    ].map((path) => file(path, [row("added", null, 1, path)])),
    [],
  );

const drawn = (rows) =>
  rows.map(
    (r) => `${"  ".repeat(r.depth)}${r.name}${r.kind === "folder" ? "/" : ""}`,
  );

test("tree puts each folder before the files beside it, in the order of their names", () => {
  const rows = tree(scattered());

  assert.deepEqual(drawn(rows), [
    ".claude/",
    "  agents/",
    "    builder.md",
    "  skills/planner/",
    "    tests/",
    "      lib.sh",
    "    check.sh",
    "    SKILL.md",
    "docs/meta/",
    "  authoring/",
    "    guide.md",
    "  reference/",
    "    plan.md",
    ".gitignore",
  ]);
  assert.deepEqual(
    rows.slice(0, 4).map((r) => [r.key, r.path]),
    [
      ["folder|.claude/", ".claude/"],
      ["folder|.claude/agents/", ".claude/agents/"],
      ["file|.claude/agents/builder.md", ".claude/agents/builder.md"],
      ["folder|.claude/skills/planner/", ".claude/skills/planner/"],
    ],
  );
  assert.equal(rows[2].mark, "M");
  assert.equal(rows[2].added, 1);
});

test("tree leaves out what's under a folder the engineer closed", () => {
  const rows = tree(scattered(), {
    closed: { ".claude/": true, "docs/meta/reference/": true },
  });

  assert.deepEqual(drawn(rows), [
    ".claude/",
    "docs/meta/",
    "  authoring/",
    "    guide.md",
    "  reference/",
    ".gitignore",
  ]);
  assert.deepEqual(
    rows.filter((r) => r.kind === "folder").map((r) => r.open),
    [false, true, true, false],
  );
});

test("tree with a filter holds the files whose path has it, with every folder open", () => {
  const rows = tree(scattered(), {
    filter: " PLANNER/s ",
    closed: { ".claude/skills/planner/": true },
  });

  assert.deepEqual(drawn(rows), [".claude/skills/planner/", "  SKILL.md"]);
  assert.equal(rows[0].open, true);
  assert.deepEqual(tree(scattered(), { filter: "nothing has this" }), []);
});

test("fileOrder is the tree's order, whatever is closed", () => {
  assert.deepEqual(fileOrder(scattered()), [
    ".claude/agents/builder.md",
    ".claude/skills/planner/tests/lib.sh",
    ".claude/skills/planner/check.sh",
    ".claude/skills/planner/SKILL.md",
    "docs/meta/authoring/guide.md",
    "docs/meta/reference/plan.md",
    ".gitignore",
  ]);
  assert.deepEqual(fileOrder(diff([], [])), []);
});

test("stamps take heelr's digest of a file, so a held file's stamp is the one it has with its rows", () => {
  const of = (f) => stamps(diff([f]))["src/a.rs"];
  const held = file("src/a.rs", [], { held: true, digest: "0123" });
  const sent = file("src/a.rs", changed.rows, { digest: "0123" });
  const later = file("src/a.rs", changed.rows, { digest: "4567" });
  const moved = file("src/a.rs", [], { digest: "0123", old_path: "was.rs" });

  assert.equal(of(held), `${held.status}::0123`);
  assert.equal(of(held), of(sent));
  assert.notEqual(of(sent), of(later));
  assert.notEqual(of(held), of(moved));
});

test("stamps change with a file's changed lines, and not with the lines shown around them", () => {
  const of = (f) => stamps(diff([f]))["src/a.rs"];
  const more = file("src/a.rs", [
    ...changed.rows,
    row("context", 3, 3, "three"),
  ]);
  const other = file("src/a.rs", [
    ...changed.rows.slice(0, 3),
    row("added", null, 2, "TWO"),
  ]);
  const swapped = file("src/a.rs", [
    row("hunk", null, null, "@@ -1,2 +1,2 @@"),
    row("context", 1, 1, "one"),
    row("added", null, 2, "too"),
    row("removed", 2, null, "two"),
  ]);

  assert.equal(of(changed), of(more));
  assert.notEqual(of(changed), of(other));
  assert.notEqual(of(changed), of(swapped));
  assert.notEqual(of(changed), of({ ...changed, status: "added" }));
  assert.notEqual(of(changed), of({ ...changed, old_path: "src/b.rs" }));
  assert.match(of({ ...changed, status: "modified" }), /^modified::\d+$/);
  assert.deepEqual(Object.keys(stamps(diff([changed, file("b.rs", [])]))), [
    "src/a.rs",
    "b.rs",
  ]);
});

test("markViewed marks a file with what it holds, and takes the mark off", () => {
  const now = stamps(diff());

  const marked = markViewed(now, { "b.rs": "kept" }, "src/a.rs", true);
  const cleared = markViewed(now, marked, "src/a.rs", false);
  const unknown = markViewed(now, marked, "none.rs", true);

  assert.deepEqual(marked, { "b.rs": "kept", "src/a.rs": now["src/a.rs"] });
  assert.deepEqual(cleared, { "b.rs": "kept" });
  assert.deepEqual(unknown, marked);
});

test("a file is viewed until a round changes it again", () => {
  const before = diff();
  const viewed = markViewed(stamps(before), {}, "src/a.rs", true);
  const after = diff([
    file("src/a.rs", [...changed.rows, row("added", null, 3, "three")]),
  ]);
  const listed = (d, look) => tree(d, { stamps: stamps(d), ...look })[1].viewed;

  assert.equal(isViewed(stamps(before), viewed, "src/a.rs"), true);
  assert.equal(isViewed(stamps(after), viewed, "src/a.rs"), false);
  assert.equal(isViewed(stamps(before), {}, "src/a.rs"), false);
  assert.equal(isViewed(stamps(before), viewed, "none.rs"), false);
  assert.equal(isViewed(stamps(before), viewed, null), false);
  assert.equal(listed(before, { viewed }), true);
  assert.equal(listed(after, { viewed }), false);
  assert.equal(listed(before, {}), false);
  assert.equal(tree(before, { viewed })[1].viewed, false);
});

test("progress counts the files viewed among the round's", () => {
  const two = stamps(
    diff([changed, file("b.rs", [row("added", null, 1, "b")])], []),
  );
  const viewed = markViewed(two, {}, "b.rs", true);

  assert.equal(progress(two, {}), "0/2 viewed");
  assert.equal(progress(two, viewed), "1/2 viewed");
  assert.equal(progress(two, { "b.rs": "an older stamp" }), "0/2 viewed");
});

test("shownFile is the chosen file while the round has it, and otherwise the first", () => {
  assert.equal(shownFile(["a", "b"], "b"), "b");
  assert.equal(shownFile(["a", "b"], "gone"), "a");
  assert.equal(shownFile(["a", "b"], null), "a");
  assert.equal(shownFile([], "gone"), null);
  assert.equal(shownFile([], null), null);
});

test("fileAfter is the next file or the one before, and null at either end", () => {
  const order = ["a", "b", "c"];

  assert.equal(fileAfter(order, "a"), "b");
  assert.equal(fileAfter(order, "c"), null);
  assert.equal(fileAfter(order, "c", true), "b");
  assert.equal(fileAfter(order, "a", true), null);
  assert.equal(fileAfter(order, "gone"), null);
  assert.equal(fileAfter(order, null), null);
});

test("position says where a file is among the round's", () => {
  assert.equal(position(["a", "b", "c"], "b"), "2 / 3");
  assert.equal(position(["a", "b", "c"], "gone"), "");
  assert.equal(position(["a", "b", "c"], null), "");
});

test("suggestion fences the lines a place covers", () => {
  const said = diff([ranged]);

  assert.equal(
    suggestion(said, { file: "src/a.rs", line: 2, end: 3, old: false }),
    "```suggestion\nsecond\nthird\n```",
  );
  assert.equal(
    suggestion(said, { file: "src/a.rs", line: 4, old: false }),
    "```suggestion\nthree\n```",
  );
});

test("suggestion is null for a place with no lines of the snapshot the diff shows", () => {
  const said = diff([ranged]);

  assert.equal(
    suggestion(said, { file: "src/a.rs", line: 2, old: true }),
    null,
  );
  assert.equal(
    suggestion(said, { file: "src/a.rs", line: 3, end: 40, old: false }),
    null,
  );
  assert.equal(suggestion(said, { file: "b.rs", line: 1, old: false }), null);
  assert.equal(suggestion(said, placeOfFile("src/a.rs")), null);
  assert.equal(suggestion(said, placeOfFile(null)), null);
  assert.equal(suggestion(said, null), null);
});

test("suggestion takes a fence longer than any run of backticks in the lines", () => {
  const fenced = diff([
    file("a.md", [
      row("added", null, 1, "````js"),
      row("added", null, 2, "`x`"),
    ]),
  ]);

  assert.equal(
    suggestion(fenced, { file: "a.md", line: 1, end: 2, old: false }),
    "`````suggestion\n````js\n`x`\n`````",
  );
});

test("withSuggestion adds the block under what the composer says", () => {
  assert.equal(
    withSuggestion("", "```suggestion\nx\n```"),
    "```suggestion\nx\n```\n",
  );
  assert.equal(withSuggestion("  \n", "B"), "B\n");
  assert.equal(withSuggestion("use this \n\n", "B"), "use this\n\nB\n");
});

test("keyAction names what a key does on the page", () => {
  assert.equal(keyAction("n", {}), "note");
  assert.equal(keyAction("n", { shift: true }), "note-back");
  assert.equal(keyAction("p", {}), "note-back");
  assert.equal(keyAction("j", {}), "file");
  assert.equal(keyAction("k", {}), "file-back");
  assert.equal(keyAction("v", {}), "viewed");
});

test("keyAction leaves a key alone when it's held with another, or does nothing", () => {
  assert.equal(keyAction("x", {}), null);
  assert.equal(keyAction("j", { shift: true }), null);
  assert.equal(keyAction("v", { control: true }), null);
  assert.equal(keyAction("n", { alt: true }), null);
  assert.equal(keyAction("k", { platform: true }), null);
});

test("KEYS names every key keyAction takes", () => {
  const listed = KEYS.map(([keys]) => keys).join(" ");

  for (const key of ["j", "k", "v", "n", "p"])
    assert.ok(listed.split(/[ /]+/).includes(key), `${key} isn't listed`);
  assert.ok(KEYS.every(([keys, does]) => keys && does));
});

test("noteAfter is the next finding or comment, and the first again after the last", () => {
  const keys = [
    "comment|a|comment-C3",
    "added|a|row-1",
    "finding|a|finding-F1",
    "detail|finding|a|finding-F1",
    "comment|a|comment-C1",
    "gap|a|gap-9",
  ];

  assert.deepEqual(
    [-1, 0, 1, 2, 3, 4, 5].map((from) => noteAfter(keys, from)),
    [0, 2, 2, 4, 4, 0, 0],
  );
  assert.deepEqual(
    [0, 2, 3, 4, 99].map((from) => noteAfter(keys, from, true)),
    [4, 0, 2, 2, 4],
  );
  assert.equal(noteAfter(["added|a|row-1", "gap|a|gap-9"], 0), null);
});

const inked = (text, language) =>
  tokens(text, language)
    .map((run) => (run.kind ? `[${run.kind}:${run.text}]` : run.text))
    .join("");

test("languageOf reads a file's language from the end of its name", () => {
  assert.equal(languageOf("crates/ledger/src/lib.rs"), "rust");
  assert.equal(languageOf("src/Orders/OrderService.CS"), "csharp");
  assert.equal(languageOf("web/src/orders.ts"), "typescript");
  assert.equal(languageOf("mods/heelr/main.js"), "typescript");
  assert.equal(languageOf("docs/orders.md"), "markdown");
  assert.equal(languageOf("README.markdown"), "markdown");
  assert.equal(languageOf("alpha.txt"), null);
  assert.equal(languageOf("Makefile"), null);
  assert.equal(languageOf("src.rs/notes"), null);
  assert.equal(languageOf(null), null);
});

test("tokens reads a line of Rust as keywords, calls, types, strings, numbers, and a comment", () => {
  assert.equal(
    inked(
      "    pub fn post(&mut self, cents: i64) -> Result<i64, PostError> { // adds",
      "rust",
    ),
    "    [keyword:pub] [keyword:fn] [function:post](&[keyword:mut] [keyword:self], cents: i64) -> [type:Result]<i64, [type:PostError]> { [comment:// adds]",
  );
  assert.equal(
    inked('ledger.post("ca\\"sh", 1_250); let x = Some(1..=5) + 0.5;', "rust"),
    'ledger.[function:post]([string:"ca\\"sh"], [number:1_250]); [keyword:let] x = [type:Some]([number:1]..=[number:5]) + [number:0.5];',
  );
  assert.equal(inked("*balance += cents;", "rust"), "*balance += cents;");
  assert.equal(
    inked("fn f<'a>(c: char) { c == 'x' }", "rust"),
    "[keyword:fn] f<'a>(c: char) { c == [string:'x'] }",
  );
});

test("tokens reads a call before a type in C#, where a method starts with a capital", () => {
  assert.equal(
    inked(
      'throw new ArgumentException($"1 to {Max}", nameof(lines));',
      "csharp",
    ),
    '[keyword:throw] [keyword:new] [function:ArgumentException]($[string:"1 to {Max}"], [function:nameof](lines));',
  );
  assert.equal(
    inked("public List<Order> Lines { get; set; }", "csharp"),
    "[keyword:public] [type:List]<[type:Order]> [type:Lines] { [keyword:get]; [keyword:set]; }",
  );
  assert.equal(
    inked("    /// <summary>", "csharp"),
    "    [comment:/// <summary>]",
  );
});

test("tokens reads TypeScript, a string its line doesn't close, and a block comment's lines", () => {
  assert.equal(
    inked(
      "export const total = (order: Order): number => `a ${b}`;",
      "typescript",
    ),
    "[keyword:export] [keyword:const] total = (order: [type:Order]): [keyword:number] => [string:`a ${b}`];",
  );
  assert.equal(
    inked('const s = "never closed', "typescript"),
    '[keyword:const] s = [string:"never closed]',
  );
  assert.equal(
    inked("f(1) /* why */ + 2 /* open", "typescript"),
    "[function:f]([number:1]) [comment:/* why */] + [number:2] [comment:/* open]",
  );
  assert.equal(
    inked("   * a line of a block", "typescript"),
    "[comment:   * a line of a block]",
  );
  assert.equal(inked("   */", "typescript"), "[comment:   */]");
  assert.equal(inked("   *", "typescript"), "[comment:   *]");
});

test("tokens reads Markdown's headings, fences, quotations, and what's inside a line", () => {
  assert.equal(inked("## The ledger", "markdown"), "[keyword:## The ledger]");
  assert.equal(inked("#hashtag", "markdown"), "#hashtag");
  assert.equal(inked("```csharp", "markdown"), "[comment:```csharp]");
  assert.equal(
    inked("> **Note:** it throws", "markdown"),
    "[comment:> **Note:** it throws]",
  );
  assert.equal(
    inked("- `post` adds to **an account**, see [docs](a.md) | x", "markdown"),
    "[keyword:- ][string:`post`] adds to [type:**an account**], see [function:[docs](a.md)] [comment:|] x",
  );
  assert.equal(
    inked("12. __twelfth__ a * b", "markdown"),
    "[keyword:12. ][type:__twelfth__] a * b",
  );
});

test("tokens gives a line of no known language as one run, and loses no character", () => {
  assert.deepEqual(tokens("step 1 // not code", null), [
    { text: "step 1 // not code", kind: null },
  ]);
  assert.deepEqual(tokens("x", "cobol"), [{ text: "x", kind: null }]);
  for (const [text, language] of [
    ["  let s = \"a\\\\\" + 'b' + `c`; // d /* e", "rust"],
    ["| a | `b` | **c** | [d](e) |", "markdown"],
    ["", "csharp"],
    ["", "markdown"],
  ])
    assert.equal(
      tokens(text, language)
        .map((run) => run.text)
        .join(""),
      text,
    );
});

test("tokens joins the runs of one kind that follow each other", () => {
  const runs = tokens("a + b", "rust");

  assert.deepEqual(runs, [{ text: "a + b", kind: null }]);
});

const prismInked = (text, grammar) =>
  inkLines(text, grammar).map((runs) =>
    runs
      .map((run) => (run.kind ? `[${run.kind}:${run.text}]` : run.text))
      .join(""),
  );

test("grammarOf reads a file's Prism grammar from the end of its name", () => {
  assert.equal(grammarOf("crates/ledger/src/lib.rs"), "rust");
  assert.equal(grammarOf("src/Orders/OrderService.CS"), "csharp");
  assert.equal(grammarOf("web/src/orders.ts"), "typescript");
  assert.equal(grammarOf("web/src/Orders.tsx"), "tsx");
  assert.equal(grammarOf("mods/heelr/main.js"), "javascript");
  assert.equal(grammarOf("web/src/Orders.jsx"), "jsx");
  assert.equal(grammarOf("docs/orders.md"), "markdown");
  for (const [path, grammar] of [
    ["web/index.html", "markup"],
    ["web/index.htm", "markup"],
    ["src/Orders/Orders.csproj", "markup"],
    ["Directory.Build.props", "markup"],
    ["Directory.Build.targets", "markup"],
    ["assets/logo.svg", "markup"],
    ["src/App.xaml", "markup"],
    ["feed.xml", "markup"],
    ["web/site.css", "css"],
    ["tools/run.py", "python"],
    ["package.json", "json"],
    ["cspell.jsonc", "json"],
    ["ci.yml", "yaml"],
    ["ci.yaml", "yaml"],
    ["Cargo.toml", "toml"],
    ["build.sh", "bash"],
    ["build.bash", "bash"],
    ["build.ps1", "powershell"],
    ["Build.psm1", "powershell"],
    ["schema.sql", "sql"],
  ])
    assert.equal(grammarOf(path), grammar, path);
  assert.equal(grammarOf("alpha.txt"), null);
  assert.equal(grammarOf("constructor"), null);
  assert.equal(grammarOf(null), null);
});

test("inkLines colours each line of a comment that runs over several, which a line read alone can't", () => {
  const lines = prismInked(
    "/* adds\n   cents */\nfn post(cents: i64) -> Vec<u8> { vec![1] }",
    "rust",
  );

  assert.deepEqual(lines, [
    "[comment:/* adds]",
    "[comment:   cents */]",
    "[keyword:fn] [function:post](cents: [keyword:i64]) -> [type:Vec]<[keyword:u8]> { [function:vec!][[number:1]] }",
  ]);
});

test("inkLines colours code inside a string as code, in C# and in TypeScript", () => {
  assert.deepEqual(prismInked('var s = $"a {b}"; Foo.Bar(1); // c', "csharp"), [
    '[keyword:var] s = [string:$"a ]{b}[string:"]; Foo.[function:Bar]([number:1]); [comment:// c]',
  ]);
  assert.deepEqual(
    prismInked("const a = `x ${y + 1}`;\nlet p: Promise<void>;", "typescript"),
    [
      "[keyword:const] a = [string:`x ]${y + [number:1]}[string:`];",
      "[keyword:let] p: [type:Promise]<[keyword:void]>;",
    ],
  );
});

test("inkLines reads JavaScript with its own grammar, and a tag in JSX and TSX", () => {
  assert.deepEqual(prismInked("const re = /a+/g;", "javascript"), [
    "[keyword:const] re = [string:/a+/g];",
  ]);
  for (const grammar of ["jsx", "tsx"])
    assert.deepEqual(prismInked('<Row name="x">{y}</Row>', grammar), [
      '[keyword:<][type:Row][keyword: ][type:name][string:="x"][keyword:>]{y}[keyword:</][type:Row][keyword:>]',
    ]);
});

test("inkLines reads Markdown's headings, lists, fences, and what's inside a line", () => {
  const lines = prismInked(
    "# Title\n\n- a **b** `c` [d](e)\n```js\nlet a = 1;\n```\n> q",
    "markdown",
  );

  assert.deepEqual(lines, [
    "[keyword:# Title]",
    "",
    "[keyword:-] a [type:**b**] [string:`c`] [function:[d](e)]",
    "[string:```js]",
    "[string:let a = 1;]",
    "[string:```]",
    "[comment:>] q",
  ]);
});

test("inkLines draws a key of a JavaScript object as plain code, and a quoted one as a string", () => {
  assert.deepEqual(prismInked('const o = { a: 1, "b": 2 };', "javascript"), [
    '[keyword:const] o = { a: [number:1], [string:"b"]: [number:2] };',
  ]);
});

test("inkLines draws a line of C# for the compiler as a keyword", () => {
  assert.deepEqual(prismInked("#if DEBUG\nvar x = 1;", "csharp"), [
    "[keyword:#if DEBUG]",
    "[keyword:var] x = [number:1];",
  ]);
});

test("inkLines reads HTML and XML: a tag, its attributes, a comment, and an entity", () => {
  const lines = prismInked(
    '<?xml version="1.0"?>\n<!DOCTYPE html>\n<!-- c\n  d -->\n<a href="x">t &amp; u</a>\n<![CDATA[z]]>',
    "markup",
  );

  assert.deepEqual(lines, [
    '[comment:<?xml version="1.0"?>]',
    "[comment:<!DOCTYPE html>]",
    "[comment:<!-- c]",
    "[comment:  d -->]",
    '[keyword:<a ][type:href][string:="x"][keyword:>]t [number:&amp;] u[keyword:</a>]',
    "[comment:<![CDATA[z]]>]",
  ]);
});

test("inkLines reads Python: a decorator, a definition, and a string over several lines", () => {
  const lines = prismInked(
    '@dec\ndef f(a: int = 1) -> str:\n    """doc\n    more"""\n    return f"x{a}" # c',
    "python",
  );

  assert.deepEqual(lines, [
    "[function:@dec]",
    "[keyword:def] [function:f](a: [type:int] = [number:1]) -> [type:str]:",
    '    [string:"""doc]',
    '[string:    more"""]',
    '    [keyword:return] [string:f"x]{a}[string:"] [comment:# c]',
  ]);
});

test("inkLines draws a key as a type in JSON, YAML, and TOML", () => {
  assert.deepEqual(prismInked('{ "a": [1, true, null, "s"] }', "json"), [
    '{ [type:"a"]: [[number:1], [keyword:true], [keyword:null], [string:"s"]] }',
  ]);
  assert.deepEqual(prismInked("# c\nkey: value\nflag: true", "yaml"), [
    "[comment:# c]",
    "[type:key]: value",
    "[type:flag]: [keyword:true]",
  ]);
  assert.deepEqual(prismInked('[table]\nkey = "v"\nd = 2026-12-01', "toml"), [
    "[[type:table]]",
    '[type:key] = [string:"v"]',
    "[type:d] = [number:2026-12-01]",
  ]);
});

test("inkLines reads CSS, shell, PowerShell, and SQL", () => {
  assert.deepEqual(
    prismInked(
      "@media (min-width: 1px) { .a > b { color: #fff !important; } }",
      "css",
    ),
    [
      "[keyword:@media (][type:min-width][keyword:: 1px)] { [function:.a > b] { [type:color]: #fff [keyword:!important]; } }",
    ],
  );
  assert.deepEqual(
    prismInked('#!/bin/sh\nfor f in *.rs; do echo "$f"; done # c', "bash"),
    [
      "[comment:#!/bin/sh]",
      '[keyword:for] f [keyword:in] *.rs; [keyword:do] [type:echo] [string:"$f"]; [keyword:done] [comment:# c]',
    ],
  );
  assert.deepEqual(
    prismInked(
      'function Get-X { param([string]$a) Write-Host "hi" } # c',
      "powershell",
    ),
    [
      '[keyword:function] [function:Get-X] { [keyword:param]([string]$a) [function:Write-Host] [string:"hi"] } [comment:# c]',
    ],
  );
  assert.deepEqual(
    prismInked("SELECT a, COUNT(*) FROM t WHERE b = 'x' -- c", "sql"),
    [
      "[keyword:SELECT] a, [function:COUNT](*) [keyword:FROM] t [keyword:WHERE] b = [string:'x'] [comment:-- c]",
    ],
  );
});

test("inkLines gives a list for each line, loses no character, and joins runs of one kind", () => {
  const text = "  let s = \"a\\\\\" + 'b'; // d /* e\n\n\tfoo(bar)?;\n";

  const lines = inkLines(text, "rust");

  assert.equal(lines.length, 4);
  assert.deepEqual(lines[1], []);
  assert.deepEqual(lines[3], []);
  assert.equal(
    lines.map((runs) => runs.map((run) => run.text).join("")).join("\n"),
    text,
  );
  for (const runs of lines)
    runs.forEach((run, at) => {
      assert.notEqual(run.text, "");
      if (at > 0) assert.notEqual(run.kind, runs[at - 1].kind);
    });
});

const codeRow = (key, kind, text) => ({
  key,
  kind,
  text,
  old: "",
  new: "",
  path: "src/a.rs",
});
const gapRow = (key) => ({
  key,
  kind: "gap",
  from: 1,
  to: 2,
  count: 2,
  text: "",
  path: "src/a.rs",
});

test("inkJobs gives one job for a run of rows with no removed line, or with no added one", () => {
  const added = [
    codeRow("row-0", "context", "fn a() {"),
    codeRow("row-1", "added", "}"),
  ];
  const removed = [
    codeRow("row-0", "removed", "fn a() {"),
    codeRow("row-1", "context", "}"),
  ];

  assert.deepEqual(inkJobs(added, "src/a.rs"), [
    { grammar: "rust", text: "fn a() {\n}", keys: ["row-0", "row-1"] },
  ]);
  assert.deepEqual(inkJobs(removed, "src/a.rs"), [
    { grammar: "rust", text: "fn a() {\n}", keys: ["row-0", "row-1"] },
  ]);
});

test("inkJobs reads the snapshot's lines and the base's apart when a run has both", () => {
  const items = [
    codeRow("row-0", "context", "/*"),
    codeRow("row-1", "removed", "old */"),
    codeRow("row-2", "added", "new */"),
    codeRow("row-3", "context", "fn a() {}"),
  ];

  const jobs = inkJobs(items, "src/a.rs");

  assert.deepEqual(jobs, [
    {
      grammar: "rust",
      text: "/*\nnew */\nfn a() {}",
      keys: ["row-0", "row-2", "row-3"],
    },
    {
      grammar: "rust",
      text: "/*\nold */\nfn a() {}",
      keys: [null, "row-1", null],
    },
  ]);
});

test("inkJobs starts a job at a gap, and reads over a finding and a comment", () => {
  const items = [
    codeRow("row-0", "context", "/* open"),
    { key: "finding-f1", kind: "finding", path: "src/a.rs" },
    { key: "comment-c1", kind: "comment", path: "src/a.rs" },
    codeRow("row-1", "context", "shut */"),
    gapRow("gap-2"),
    gapRow("gap-3"),
    codeRow("row-4", "context", "fn a() {}"),
    { key: "cut", kind: "cut", count: 9, path: "src/a.rs" },
  ];

  const jobs = inkJobs(items, "src/a.rs");

  assert.deepEqual(
    jobs.map((job) => [job.text, job.keys]),
    [
      ["/* open\nshut */", ["row-0", "row-1"]],
      ["fn a() {}", ["row-4"]],
    ],
  );
});

test("inkJobs leaves out a row that holds no line of the file, and starts a job after it", () => {
  const items = [
    codeRow("row-0", "added", "/* open"),
    codeRow("row-1", "note", "\\ No newline at end of file"),
    codeRow("row-2", "added", "fn a() {}"),
  ];

  const jobs = inkJobs(items, "src/a.rs");

  assert.deepEqual(
    jobs.map((job) => [job.text, job.keys]),
    [
      ["/* open", ["row-0"]],
      ["fn a() {}", ["row-2"]],
    ],
  );
});

test("inkJobs gives no job for a file with no grammar, or for a run of over 20,000 characters", () => {
  const long = [
    codeRow("row-0", "context", "x".repeat(10000)),
    codeRow("row-1", "context", "y".repeat(10000)),
  ];
  const fits = [
    codeRow("row-0", "context", "x".repeat(10000)),
    codeRow("row-1", "context", "y".repeat(9999)),
  ];

  assert.deepEqual(inkJobs([codeRow("row-0", "added", "x")], "notes.txt"), []);
  assert.deepEqual(inkJobs([], "src/a.rs"), []);
  assert.deepEqual(inkJobs(long, "src/a.rs"), []);
  assert.equal(inkJobs(fits, "src/a.rs").length, 1);
  assert.deepEqual(
    inkJobs(
      [...long, gapRow("gap-2"), codeRow("row-3", "added", "x")],
      "src/a.rs",
    ).map((job) => job.keys),
    [["row-3"]],
  );
});

test("inkRows gives each row's runs by its key, and none for a line another job colours", () => {
  const job = {
    grammar: "rust",
    text: "/*\nold */\nfn a() {}",
    keys: [null, "row-1", "row-3"],
  };

  const rows = inkRows(job);

  assert.deepEqual(rows, [
    ["row-1", [{ text: "old */", kind: "comment" }]],
    [
      "row-3",
      [
        { text: "fn", kind: "keyword" },
        { text: " ", kind: null },
        { text: "a", kind: "function" },
        { text: "() {}", kind: null },
      ],
    ],
  ]);
});

test("slowFiles reads what the pane stored, and gives no file for anything else", () => {
  assert.deepEqual(slowFiles('{"src/a.rs":"modified::7"}'), {
    "src/a.rs": "modified::7",
  });
  assert.deepEqual(slowFiles('{"src/a.rs":"modified::7","b":3,"c":null}'), {
    "src/a.rs": "modified::7",
  });
  for (const text of [null, "", "not json", "null", "[]", '["a"]', "7", '"a"'])
    assert.deepEqual(slowFiles(text), {}, String(text));
});

test("isSlow says Prism was too slow for a file until a round changes it", () => {
  const slow = { "src/a.rs": "modified::7" };

  assert.equal(isSlow(slow, "src/a.rs", "modified::7"), true);
  assert.equal(isSlow(slow, "src/a.rs", "modified::8"), false);
  assert.equal(isSlow(slow, "src/b.rs", "modified::7"), false);
  assert.equal(isSlow({}, "constructor", String(Object)), false);
});

test("withSlow adds a file as the newest, and withoutSlow takes one off", () => {
  const slow = { "src/a.rs": "modified::7", "src/b.rs": "added::1" };

  const again = withSlow(slow, "src/a.rs", "modified::8");
  const without = withoutSlow(slow, "src/a.rs");

  assert.deepEqual(Object.entries(again), [
    ["src/b.rs", "added::1"],
    ["src/a.rs", "modified::8"],
  ]);
  assert.deepEqual(without, { "src/b.rs": "added::1" });
  assert.deepEqual(withoutSlow(slow, "src/c.rs"), slow);
  assert.deepEqual(slow, { "src/a.rs": "modified::7", "src/b.rs": "added::1" });
});

test("withSlow keeps the newest 200 files", () => {
  let slow = {};
  for (let at = 0; at < 201; at++) slow = withSlow(slow, `f${at}.rs`, "s");

  assert.equal(Object.keys(slow).length, 200);
  assert.equal(Object.keys(slow)[0], "f1.rs");
  assert.equal(Object.keys(slow).at(-1), "f200.rs");
});

test("what withSlow gives is read back by slowFiles as it was stored", () => {
  const slow = withSlow({}, "src/a.rs", "modified::7");

  const stored = JSON.stringify(slow);

  assert.equal(stored, '{"src/a.rs":"modified::7"}');
  assert.deepEqual(slowFiles(stored), slow);
});

test("sideWidth is as wide as the widest row needs, between the least and the most", () => {
  const short = [{ name: "a.rs", depth: 0 }];
  const fits = [
    { name: "crates/ledger/src", depth: 0 },
    { name: "OrderService.cs", depth: 1 },
    { name: "LegacyTotalsAndSums.cs", depth: 2 },
  ];
  const long = [{ name: "x".repeat(60), depth: 0 }];

  assert.equal(sideWidth([]), 150);
  assert.equal(sideWidth(short), 150);
  // 58 around the name, 2 folders of 14, and 22 characters of 6.
  assert.equal(sideWidth(fits), 58 + 28 + 132);
  assert.equal(sideWidth(long), 360);
});

test("sideWidth leaves room for each count a row shows, by its digits", () => {
  const row = { name: "LegacyTotalsAndSums.cs", depth: 0 };

  assert.equal(sideWidth([row]), 58 + 132);
  assert.equal(sideWidth([{ ...row, comments: 0, findings: 0 }]), 58 + 132);
  assert.equal(sideWidth([{ ...row, comments: 3 }]), 58 + 132 + 13);
  assert.equal(sideWidth([{ ...row, findings: 12 }]), 58 + 132 + 20);
  assert.equal(
    sideWidth([{ ...row, comments: 3, findings: 12 }]),
    58 + 132 + 13 + 20,
  );
});

test("nameRoom counts the characters a row has for its name, and never under 5", () => {
  assert.equal(nameRoom(218, { depth: 2 }), 22);
  assert.equal(nameRoom(218, { depth: 0 }), 26);
  assert.equal(nameRoom(223, { depth: 2 }), 22);
  assert.equal(nameRoom(224, { depth: 2 }), 23);
  assert.equal(nameRoom(218, { depth: 2, comments: 3 }), 19);
  assert.equal(nameRoom(218, { depth: 2, comments: 3, findings: 12 }), 16);
  assert.equal(nameRoom(100, { depth: 3 }), 5);
});

test("a name as long as sideWidth allows for fits the room nameRoom gives it", () => {
  const row = {
    name: "OrderServiceLedgerTests.cs",
    depth: 3,
    comments: 2,
    findings: 1,
  };

  const room = nameRoom(sideWidth([row]), row);

  assert.equal(room, 26);
  assert.equal(middle(row.name, room), "OrderServiceLedgerTests.cs");
});

test("middle cuts a long name in its middle, and keeps its start and its end", () => {
  assert.equal(middle("OrderService.cs", 15), "OrderService.cs");
  assert.equal(
    middle("ledger-posting-overdraw-test.rs", 15),
    "ledger-…test.rs",
  );
  assert.equal(middle("ledger-posting-overdraw-test.rs", 14), "ledger-…est.rs");
  assert.equal(middle("abcdef", 5), "ab…ef");
  assert.equal(middle("abcdef", 3), "a…f");
  assert.equal(middle("ledger-posting-overdraw-test.rs", 15).length, 15);
});

test("reviewFocused says whether the focused pane shows a review, whichever review it is", () => {
  const terminal = { focused: true, mod: null };
  const review = { focused: true, mod: "heelr-review" };

  assert.equal(reviewFocused([{ ...review, focused: false }, terminal]), false);
  assert.equal(reviewFocused([terminal, review]), true);
  assert.equal(reviewFocused([{ focused: true, mod: "heelr" }]), false);
  assert.equal(reviewFocused([]), false);
});

test("focusesAfterMove takes the keys only while nothing is open again", () => {
  assert.equal(focusesAfterMove(null, false), true);
  assert.equal(
    focusesAfterMove({ file: "a.rs", line: 3, old: false }, false),
    false,
  );
  assert.equal(focusesAfterMove(null, true), false);
});

test("drawnSince says a review was drawn after it asked, and not one in a hidden tab", () => {
  assert.equal(drawnSince(1000, 1000), true);
  assert.equal(drawnSince(1000, 1200), true);
  assert.equal(drawnSince(1000, 999), false);
  assert.equal(drawnSince(null, 1), false);
  assert.equal(drawnSince(0, null), false);
});

test("sendingLabel says a question can take a minute, and a comment is only sent", () => {
  assert.equal(
    sendingLabel(true),
    "Asking the worker, which can take a minute",
  );
  assert.equal(sendingLabel(false), "Sending");
});

test("overran says a job of over 250 ms was too slow to give Prism another", () => {
  assert.equal(overran(250), false);
  assert.equal(overran(251), true);
});

test("runRows cuts a run in two at the end of a row, and keeps every character", () => {
  const runs = tokens('let name = "a long string";', "rust");

  const rows = runRows(runs, ["let name = ", '"a long ', 'string";']);

  assert.deepEqual(rows, [
    [
      { text: "let", kind: "keyword" },
      { text: " name = ", kind: null },
    ],
    [{ text: '"a long ', kind: "string" }],
    [
      { text: 'string"', kind: "string" },
      { text: ";", kind: null },
    ],
  ]);
  assert.deepEqual(runs[2], { text: '"a long string"', kind: "string" });
  assert.deepEqual(runRows(runs, [""]), [[]]);
});

const guide = (extra = {}) =>
  file(
    "docs/guide.md",
    [
      row("hunk", null, null, "@@ -1,4 +1,4 @@"),
      row("context", 1, 1, "# Guide"),
      row("context", 2, 2, ""),
      row("removed", 3, null, "Old words."),
      row("added", null, 3, "New words."),
      row("added", null, 4, ""),
      row("note", null, null, "\\ No newline at end of file"),
    ],
    { status: "modified", whole: true, ...extra },
  );

test("showsRendered is true for a Markdown file while the engineer hasn't chosen its source", () => {
  assert.equal(showsRendered(guide(), "rendered"), true);
  assert.equal(showsRendered(guide(), "source"), false);
  assert.equal(showsRendered(guide({ binary: true }), "rendered"), false);
  assert.equal(showsRendered(changed, "rendered"), false);
  assert.equal(showsRendered(undefined, "rendered"), false);
});

test("needsWhole asks for every line of a Markdown file the round changed part of", () => {
  assert.equal(needsWhole(guide({ whole: false }), "rendered"), true);
  assert.equal(needsWhole(guide(), "rendered"), false);
  assert.equal(needsWhole(guide({ whole: false }), "source"), false);
  assert.equal(
    needsWhole(guide({ whole: false, status: "added" }), "rendered"),
    false,
  );
  assert.equal(
    needsWhole(guide({ whole: false, status: "deleted" }), "rendered"),
    false,
  );
  assert.equal(needsWhole({ ...changed, whole: false }, "rendered"), false);
  assert.equal(needsWhole(undefined, "rendered"), false);
});

// A Markdown file whose rows are these, as heelr prints a file whole.
const prose = (rows) =>
  file("docs/guide.md", rows, { status: "modified", whole: true });

// A document's source with each mark's text in brackets: {-old-} and {+new+}.
const marked = (doc) => {
  let text = doc.source;
  for (const mark of [...doc.marks].reverse()) {
    const [open, close] = mark.kind === "added" ? ["{+", "+}"] : ["{-", "-}"];
    text = `${text.slice(0, mark.start)}${open}${text.slice(mark.start, mark.end)}${close}${text.slice(mark.end)}`;
  }
  return text;
};

test("renderedDoc draws a reworded line as one line, with the old and the new words marked", () => {
  const doc = renderedDoc(guide());

  assert.equal(doc.source, "# Guide\n\nOld New words.\n\n");
  assert.deepEqual(doc.marks, [
    { start: 9, end: 12, kind: "removed" },
    { start: 13, end: 16, kind: "added" },
  ]);
});

test("renderedDoc marks only the words a line gained, or only the ones it lost", () => {
  const gained = renderedDoc(
    prose([
      row("removed", 1, null, "- `post` takes from it."),
      row("added", null, 1, "- `post` takes from it. It gives back the"),
      row("added", null, 2, "  new balance."),
    ]),
  );
  const lost = renderedDoc(
    prose([
      row("removed", 1, null, "It works, and nothing depends on it."),
      row("added", null, 1, "It works."),
    ]),
  );

  assert.equal(
    marked(gained),
    "- `post` takes from it. {+It gives back the+}\n  {+new balance.+}\n",
  );
  assert.equal(
    marked(lost),
    "It {-works, and nothing depends on it.-} {+works.+}\n",
  );
});

test("renderedDoc leaves a table's rows unmarked when only their spaces changed", () => {
  const doc = renderedDoc(
    prose([
      row("context", 1, 1, "Fields:"),
      row("removed", 2, null, "| Field | Type |"),
      row("removed", 3, null, "| ----- | ---- |"),
      row("removed", 4, null, "| `Id`  | Guid |"),
      row("removed", 5, null, "| `At`  | Date |"),
      row("added", null, 2, "| Field | Type           |"),
      row("added", null, 3, "| ----- | -------------- |"),
      row("added", null, 4, "| `Id`  | Guid           |"),
      row("added", null, 5, "| `At`  | DateTimeOffset |"),
      row("added", null, 6, "| `By`  | string         |"),
    ]),
  );

  assert.equal(
    marked(doc),
    [
      "Fields:",
      "| Field | Type           |",
      "| ----- | -------------- |",
      "| `Id`  | Guid           |",
      "{-| `At`  | Date |-}",
      "{+| `At`  | DateTimeOffset |+}",
      "{+| `By`  | string         |+}",
      "",
    ].join("\n"),
  );
});

test("renderedDoc keeps an old line apart from the new one when one line can't hold both", () => {
  const doc = renderedDoc(
    prose([
      row("removed", 1, null, "## Old heading"),
      row("removed", 2, null, "Use `the first` here"),
      row("removed", 3, null, "Nothing alike."),
      row("removed", 4, null, "    gone, indented"),
      row("added", null, 1, "## New heading"),
      row("added", null, 2, "Use `the last` here"),
      row("added", null, 3, "Wholly different!"),
    ]),
  );

  assert.equal(
    marked(doc),
    [
      "{-## Old heading-}",
      "{+## New heading+}",
      "{-Use `the first` here-}",
      "{+Use `the last` here+}",
      "{-Nothing alike.-}",
      "{+Wholly different!+}",
      "    {-gone, indented-}",
      "",
    ].join("\n"),
  );
});

test("renderedDoc marks a whole word of code that changed inside a line", () => {
  const doc = renderedDoc(
    prose([
      row("removed", 1, null, "Use `First` here"),
      row("added", null, 1, "Use `FirstOrDefault` here"),
    ]),
  );

  assert.equal(marked(doc), "Use {-`First`-} {+`FirstOrDefault`+} here\n");
});

test("renderedDoc puts a space between an old word and the new one in its place", () => {
  const doc = renderedDoc(
    prose([
      row("removed", 1, null, "The time is local"),
      row("added", null, 1, "The time is UTC"),
      row("context", 2, 2, "kept"),
    ]),
  );

  assert.equal(marked(doc), "The time is {-local-} {+UTC+}\nkept\n");
});

test("renderedDoc doesn't compare the lines of a change too large to pair", () => {
  const lines = (kind, word) =>
    Array.from({ length: 501 }, (_, n) =>
      kind === "added"
        ? row(kind, null, n + 1, `${word} ${n}`)
        : row(kind, n + 1, null, `${word} ${n}`),
    );
  const doc = renderedDoc(
    prose([...lines("removed", "| same"), ...lines("added", "| same")]),
  );

  assert.equal(doc.marks.length, 1002);
  assert.equal(doc.source.split("\n").length, 1003);
});

test("renderedDoc marks nothing in a file the round added, and all of one it removed", () => {
  const lines = [
    row("added", null, 1, "# New"),
    row("added", null, 2, "Words."),
  ];
  const added = renderedDoc(file("new.md", lines, { status: "added" }));
  const removed = renderedDoc(
    file("old.md", [row("removed", 1, null, "# Old")], { status: "deleted" }),
  );

  assert.deepEqual(added, { source: "# New\nWords.\n", marks: [] });
  assert.deepEqual(removed, {
    source: "# Old\n",
    marks: [{ start: 0, end: 5, kind: "removed" }],
  });
});

test("renderedDoc is null until the file's rows hold every line", () => {
  assert.equal(renderedDoc(guide({ whole: false })), null);
});

test("keyAction switches a Markdown file between its source and a document", () => {
  assert.equal(keyAction("m", {}), "markdown");
  assert.equal(keyAction("m", { shift: true }), null);
  assert.ok(KEYS.some(([keys]) => keys === "m"));
});

test("renderedDoc marks a line added before one whose spaces alone changed", () => {
  const doc = renderedDoc(
    prose([
      row("removed", 1, null, "| a | b |"),
      row("added", null, 1, "New first."),
      row("added", null, 2, "| a   | b   |"),
    ]),
  );

  assert.equal(marked(doc), "{+New first.+}\n| a   | b   |\n");
});

test("composerAt is the last line of the place that the page shows", () => {
  const said = { files: [inHunks()], threads: [] };
  const items = filePage(said, "src/a.rs", view());
  const at = (place) => {
    const index = composerAt(said, items, place);
    return index < 0 ? index : `${items[index].kind} ${items[index].key}`;
  };

  assert.equal(
    at({ file: "src/a.rs", line: 10, end: 13, old: false }),
    "context row-6",
  );
  assert.equal(at({ file: "src/a.rs", line: 12, old: true }), "removed row-4");
  assert.equal(at({ file: "src/a.rs", line: 20, old: false }), -1);
  assert.equal(at({ file: "other.rs", line: 12, old: false }), -1);
  assert.equal(at(placeOfFile("src/a.rs")), -1);
  assert.equal(at(placeOfFile(null)), -1);
  assert.equal(at(null), -1);
});

test("fold draws every line of a whole file when all of it is asked for", () => {
  const said = { files: [whole()], threads: [] };

  const folded = fold(said, "src/a.rs");
  const all = fold(said, "src/a.rs", [], true);
  const page = filePage(said, "src/a.rs", view({ all: { "src/a.rs": true } }));

  assert.ok(folded.some((item) => item.kind === "gap"));
  assert.deepEqual(
    all
      .map((item) => item.kind)
      .filter((kind) => kind === "gap" || kind === "hunk"),
    [],
  );
  assert.equal(
    all.length,
    whole().rows.filter((r) => r.kind !== "hunk").length,
  );
  assert.deepEqual(
    page.map((item) => item.key),
    all.map((item) => item.key),
  );
});

test("fold still draws a file's hunks until heelr has printed it whole", () => {
  const said = { files: [inHunks()], threads: [] };

  assert.deepEqual(fold(said, "src/a.rs", [], true), fold(said, "src/a.rs"));
});

test("canExpand is true for a file with lines its diff doesn't show", () => {
  assert.equal(canExpand(file("a.rs", [], { status: "modified" })), true);
  assert.equal(canExpand(file("a.rs", [], { status: "renamed" })), true);
  assert.equal(canExpand(file("a.rs", [], { status: "added" })), false);
  assert.equal(canExpand(file("a.rs", [], { status: "deleted" })), false);
  assert.equal(
    canExpand(file("a.png", [], { status: "modified", binary: true })),
    false,
  );
  assert.equal(canExpand(undefined), false);
});

const fenced = (code, ticks = "```") => `${ticks}suggestion\n${code}\n${ticks}`;

test("bodyParts cuts a comment's body at each suggestion it holds", () => {
  const body = `Use the total.\n\n${fenced("let a = 1;\nlet b = 2;")}\n\nAnd then:\n${fenced("x", "````")}\n`;

  assert.deepEqual(bodyParts(body), [
    { text: "Use the total.", suggests: false },
    { text: "let a = 1;\nlet b = 2;", suggests: true },
    { text: "And then:", suggests: false },
    { text: "x", suggests: true },
  ]);
  assert.deepEqual(bodyParts(fenced("")), [{ text: "", suggests: true }]);
  assert.deepEqual(bodyParts("no code\n```js\nx\n```"), [
    { text: "no code\n```js\nx\n```", suggests: false },
  ]);
  assert.deepEqual(bodyParts("  \n"), []);
});

test("commentDetail draws each suggestion as code in the file's language", () => {
  const said = {
    ...diff(),
    comments: [
      comment("C1", { body: `Name it.\n${fenced("let two = 2;")}\nThanks.` }),
      comment("C2", { body: fenced("let two = 2;"), file: "notes.txt" }),
    ],
  };

  const first = commentDetail(said, "C1");
  const second = commentDetail(said, "C2");

  assert.deepEqual(first.slice(0, 3), [
    { label: "C1 · your comment", text: "Name it.", colour: "idle" },
    {
      label: "Suggests",
      text: "let two = 2;",
      code: "added",
      language: "rust",
    },
    { label: "And says", text: "Thanks.", colour: "idle" },
  ]);
  assert.deepEqual(
    first.find((part) => part.label === "On"),
    { label: "On", text: "two", code: "context", language: "rust" },
  );
  assert.deepEqual(second[0], {
    label: "C2 · your comment suggests",
    text: "let two = 2;",
    code: "added",
    language: null,
  });
});

test("a comment's row says what it suggests in place of the fence", () => {
  const said = {
    ...diff(),
    comments: [
      comment("C1", {
        body: `Name it.\n${fenced("let two = 2;\nlet three = 3;")}`,
      }),
    ],
  };

  assert.equal(
    threadRows(said).at(-1).summary,
    "Name it. suggests: let two = 2;",
  );
});

test("detailRows cuts a part of code for a fixed-width font, and colours its rows", () => {
  const parts = [
    {
      label: "Suggests",
      text: "let two = 2;\n\tlet a_long_name = two;",
      code: "added",
      language: "rust",
    },
    { label: "Says", text: "plain words" },
  ];

  const [code, plain] = detailRows(parts, DETAIL.around + 200, 10);

  assert.deepEqual(code.rows, [
    "let two = 2;",
    "    let a_long_name ",
    "= two;",
  ]);
  assert.deepEqual(code.inked[0], [
    { text: "let", kind: "keyword" },
    { text: " two = ", kind: null },
    { text: "2", kind: "number" },
    { text: ";", kind: null },
  ]);
  assert.equal(code.inked.length, code.rows.length);
  assert.deepEqual(
    code.inked[2].map((run) => run.text),
    ["= two;"],
  );
  assert.deepEqual(plain.rows, ["plain words"]);
  assert.equal(plain.inked, undefined);
  assert.equal(
    detailRows([{ label: "On", text: "x = 1", code: "context" }], 400).length,
    1,
  );
});

test("withSuggestion adds no second suggestion to a text that holds one", () => {
  const once = withSuggestion("Use this.", fenced("x"));

  assert.equal(withSuggestion(once, fenced("x")), once);
  assert.equal(withSuggestion(once, fenced("y")), once);
});

test("changeArgs edits a pending comment with its new body, or removes it", () => {
  const where = { space: "sp1", folder: "/repos/work" };

  assert.deepEqual(changeArgs(where, "C3", "-new body"), [
    "review",
    "comment",
    "--json",
    "--space",
    "sp1",
    "--folder",
    "/repos/work",
    "--edit",
    "C3",
    "--body=-new body",
  ]);
  assert.deepEqual(changeArgs({ space: "sp1", folder: null }, "C3", null), [
    "review",
    "comment",
    "--json",
    "--space",
    "sp1",
    "--remove",
    "C3",
  ]);
  assert.deepEqual(changeArgs(where, "C3", "").slice(-3), [
    "--edit",
    "C3",
    "--body=",
  ]);
});

test("changedNote says which comment was changed or removed", () => {
  assert.equal(
    changedNote(JSON.stringify({ id: "C3", removed: false })),
    "Changed C3",
  );
  assert.equal(
    changedNote(JSON.stringify({ id: "C3", removed: true })),
    "Removed C3",
  );
  assert.equal(changedNote(JSON.stringify({ removed: true })), "Changed");
  assert.equal(changedNote("heelr said something else"), "Changed");
});

test("pendingComment gives a comment that hasn't gone to the worker, with its place", () => {
  assert.deepEqual(pendingComment(partlySent(), "C2").place, {
    file: "src/a.rs",
    line: 2,
    end: 2,
    old: true,
  });
  assert.deepEqual(pendingComment(partlySent(), "C5").place, {
    file: "kept.rs",
    line: 4,
    end: 6,
    old: false,
  });
  assert.deepEqual(pendingComment(partlySent(), "C4").place, {
    file: null,
    line: null,
    end: null,
    old: false,
  });
  assert.equal(pendingComment(partlySent(), "C2").comment.id, "C2");
  assert.equal(pendingComment(pendingBefore(), "C7").comment.round, 1);
});

test("pendingComment gives a comment on a whole file a place with no line", () => {
  const onFile = {
    ...diff(),
    comments: [comment("C1", { line: null, end_line: null, side: "old" })],
  };

  assert.deepEqual(pendingComment(onFile, "C1").place, {
    file: "src/a.rs",
    line: null,
    end: null,
    old: false,
  });
});

test("removable is true for a pending comment until the worker answers it", () => {
  const pending = { ...diff(), comments: [comment("C1")] };
  const answeredPending = {
    ...pending,
    replies: [{ on: "C1", at: 4, proposes: "answered", note: "it counts" }],
  };

  assert.equal(removable(pending, "C1"), true);
  assert.equal(removable(answeredPending, "C1"), false);
  assert.equal(removable(partlySent(), "C1"), false);
});

test("commentButtons puts Edit and Remove side by side under a pending comment", () => {
  const pending = { ...diff(), comments: [comment("C1")] };

  const buttons = commentButtons(pending, "C1");

  assert.deepEqual(buttons, [
    { name: "edit", label: "✎ Edit C1", width: 85, go: false },
    { name: "remove", label: "✕ Remove C1", width: 98, go: false },
  ]);
  // The second button starts after the first and the gap between them.
  assert.equal(buttonAt(buttons, 40 + 84, 40)?.name, "edit");
  assert.equal(buttonAt(buttons, 40 + 85 + 4, 40), null);
  assert.equal(buttonAt(buttons, 40 + 85 + 8, 40)?.name, "remove");
});

test("commentButtons says a second click removes the comment, and makes the button wide enough to say so", () => {
  const pending = { ...diff(), comments: [comment("C1")] };

  const [, remove] = commentButtons(pending, "C1", true);

  assert.equal(remove.label, "Click again to remove C1 for good");
  assert.equal(remove.width, Math.ceil(33 * 6.5) + 26);
});

test("commentButtons offers no Remove once the worker answered, and nothing for a comment that was sent", () => {
  const answeredPending = {
    ...diff(),
    comments: [comment("C1")],
    replies: [{ on: "C1", at: 4, proposes: "answered", note: "it counts" }],
  };

  assert.deepEqual(
    commentButtons(answeredPending, "C1").map((button) => button.name),
    ["edit"],
  );
  assert.deepEqual(commentButtons(partlySent(), "C1"), []);
  assert.deepEqual(commentButtons(diff(), "C9"), []);
});

test("followButtons puts what followRows offers side by side, each with its mark", () => {
  assert.deepEqual(followButtons(answered(), "C1"), [
    { name: "follow", label: "↩ Follow up on C1", width: 137, go: false },
  ]);
  assert.deepEqual(
    followButtons(followed(), "C1").map((button) => [
      button.name,
      button.label,
    ]),
    [
      ["follow", "✎ Edit your follow-up on C1"],
      ["remove", "✕ Remove your follow-up on C1"],
    ],
  );
  assert.deepEqual(
    followButtons(followed(), "C1", true).map((button) => button.label),
    [
      "✎ Edit your follow-up on C1",
      "Click again to remove your follow-up on C1 for good",
    ],
  );
  assert.deepEqual(followButtons(diff(), "C1"), []);
});

test("pendingComment is null for a comment that went to the worker, or that isn't there", () => {
  assert.equal(pendingComment(partlySent(), "C1"), null);
  assert.equal(pendingComment(questioned(), "C2"), null);
  assert.equal(pendingComment(partlySent(), "C99"), null);
  assert.equal(pendingComment(diff(), "C1"), null);
});

test("editLabel names the comment the composer changes", () => {
  assert.equal(
    editLabel("C3", placeLabel({ file: "src/a.rs", line: 2, old: false }, 2)),
    "Edit C3 on src/a.rs:2",
  );
  assert.equal(
    editLabel("C4", placeLabel(placeOfFile(null), 1, 2)),
    "Edit C4 on round 1 · of round 1, and the pane shows 2",
  );
});

// A round whose comment C1 the worker answered with a change it holds until you submit.
const agreeing = (/** @type {object} */ over = {}) => ({
  ...diff(),
  comments: [{ ...comment("C1"), asked: true }],
  replies: [
    { on: "C1", at: 4, proposes: "answered", note: "which target?" },
    { on: "C1", at: 6, proposes: "will-change", note: "I'll call the helper" },
  ],
  agreed: ["C1"],
  ...over,
});

test("a change the worker agreed to is counted in the header and the submit bar, and opens the bar on request changes", () => {
  const two = agreeing({ agreed: ["C1", "F1"] });

  assert.equal(agreedCount(diff()), 0);
  assert.equal(agreedCount(two), 2);
  assert.match(headline(agreeing()), / · 1 change waiting on your submission/);
  assert.match(headline(two), / · 2 changes waiting on your submission/);
  assert.doesNotMatch(headline(diff()), /waiting on your submission/);
  assert.match(submitLabel(agreeing()), / · 1 change the worker agreed to/);
  assert.match(submitLabel(two), / · 2 changes the worker agreed to/);
  assert.doesNotMatch(submitLabel(diff()), /agreed/);
  assert.equal(defaultVerdict(agreeing()), "request-changes");
});

test("agreedWarning says a verdict other than request changes lets the change go", () => {
  const two = agreeing({ agreed: ["C1", "F1"] });

  assert.equal(
    agreedWarning(agreeing(), "approve"),
    "The worker agreed to a change on C1, and makes it only when you request changes. This verdict lets it go.",
  );
  assert.equal(
    agreedWarning(two, "comment"),
    "The worker agreed to changes on C1, F1, and makes them only when you request changes. This verdict lets them go.",
  );
  assert.equal(agreedWarning(agreeing(), "request-changes"), null);
  assert.equal(agreedWarning(agreeing(), null), null);
  assert.equal(agreedWarning(diff(), "approve"), null);
});

test("a thread says when a held change is made, under the worker's latest answer alone", () => {
  const labels = (/** @type {any} */ of) =>
    commentDetail(of, "C1").map((/** @type {any} */ part) => part.label);
  const held = commentDetail(agreeing(), "C1");
  const at = held.findIndex(
    (/** @type {any} */ part) => part.label === HELD.label,
  );

  assert.equal(held[at - 1].label, "Worker will change this");
  assert.equal(held[at - 1].text, "I'll call the helper");
  assert.equal(held[at - 2].label, "Worker proposes answered");
  assert.equal(
    labels(agreeing()).filter((label) => label === "Held").length,
    1,
  );
  // Submitted, so nothing holds it: the answer stays, and the line goes.
  assert.equal(labels(agreeing({ agreed: [] })).includes("Held"), false);
  assert.equal(labels(agreeing({ agreed: undefined })).includes("Held"), false);
  // An answer since replaces it.
  const since = agreeing({
    replies: [
      {
        on: "C1",
        at: 6,
        proposes: "will-change",
        note: "I'll call the helper",
      },
      { on: "C1", at: 7, proposes: "fixed", note: "called it" },
    ],
  });
  assert.equal(labels(since).includes("Held"), false);
});

test("a finding's thread says when a held change is made too", () => {
  const held = {
    ...diff(
      [changed],
      [
        // The reply is on F3, which F1 stands for.
        thread("F1", {
          merged: ["F3"],
          replies: [
            { on: "F3", at: 5, proposes: "will-change", note: "I'll guard it" },
          ],
        }),
      ],
    ),
    agreed: ["F1"],
  };

  const parts = detail(held, "F1");

  const at = parts.findIndex(
    (/** @type {any} */ part) => part.label === HELD.label,
  );
  assert.equal(parts[at - 1].label, "Worker will change this");
});

test("the mod handles no key its KEYS leaves out", () => {
  const sources = ["main.js", "logic.js"].map((file) =>
    readSource(new URL(`./${file}`, import.meta.url), "utf8"),
  );
  // `composer` is the key of the composer's row in the page's list, and no key on the keyboard.

  const left = undeclared(sources, declaredKeys, ["composer"]);

  assert.deepEqual(left, []);
});
