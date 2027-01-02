import assert from "node:assert/strict";
import { test } from "node:test";

import { KEY_OPACITY as MENU_KEY_OPACITY } from "../heelr-menu/logic.js";
import {
  linesShown,
  markdownMode,
  outcomeOf,
  pathShown,
  descriptionOf,
  linkAsked,
  linkShown,
  markdownShown,
  markFor,
  DOCUMENT_MARK,
  OVERVIEW,
  pullKeys,
  saysFor,
  unhidden,
  bodyParts,
  candidates,
  changeArgs,
  canExpand,
  cellAt,
  commentArgs,
  composerAt,
  DETAIL,
  detailHeight,
  detailRows,
  errorRows,
  diffArgs,
  digits,
  CODE_PAD,
  codeStart,
  columnsOf,
  fullColumns,
  drawnSince,
  extendPlace,
  fileAfter,
  follow,
  listRow,
  fileOrder,
  filePage,
  fileRows,
  fold,
  gapLabel,
  headline,
  grammarOf,
  inkJobs,
  inkLines,
  inkRows,
  inPlace,
  pairRows,
  changedWords,
  halfColumns,
  heldAt,
  isSplit,
  markOf,
  markRuns,
  marksOf,
  halvesOf,
  coloursOf,
  documentMark,
  letterColour,
  nextLayout,
  partners,
  rowHolding,
  sideButtons,
  splitPick,
  staleSuggestion,
  composerLine,
  KEY_OPACITY,
  answersOn,
  heldRow,
  briefArgs,
  briefShown,
  helpOverlay,
  dragEnd,
  dragPlace,
  dragAfter,
  dropAt,
  takesDrag,
  withinBox,
  openedLayout,
  restoredRow,
  stillWaits,
  grownSuggestion,
  linesOf,
  pressAt,
  rowUnder,
  asksOn,
  wordsOf,
  isSlow,
  isViewed,
  keyAction,
  letterOf,
  markdownControl,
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
  notReviewed,
  movedFrom,
  nextToDecide,
  nextToView,
  threadAfter,
  threadOf,
  toUndo,
  noteKey,
  outside,
  ownNote,
  overran,
  parseBrief,
  parseDiff,
  placeLabel,
  placeOfFile,
  placeOfRow,
  position,
  progress,
  raised,
  focusedReview,
  keysAfter,
  keysStep,
  NO_KEYS,
  openAbove,
  renderedDoc,
  runRows,
  runWidths,
  SAMPLE,
  ranOut,
  reveal,
  frontMark,
  frontPlace,
  startedAnew,
  startsOpen,
  frontRowAt,
  frontRowsOn,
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
  densityOf,
  snapAt,
  snapped,
  resized,
  composerStep,
  escapeCloses,
  roundLabel,
  roundRows,
  commitAfter,
  commitRows,
  COMMITS_SHOWN,
  roundsKey,
  roundToShow,
  stamps,
  stretches,
  STRIP,
  stripOf,
  suggests,
  followsText,
  typedHeight,
  receipt,
  letterOfSample,
  letterWidth,
  lineFits,
  receiptCloses,
  receiptLine,
  suggestion,
  target,
  buttonAt,
  composerButtons,
  tokens,
  tree,
  withoutSlow,
  withSlow,
  withSuggestion,
  wrap,
  askedNote,
  BUTTON_GAP,
  boxOf,
  chipsOf,
  composerArgs,
  composerLabel,
  decideArgs,
  afterSend,
  footText,
  asksPushes,
  canRefresh,
  openPlace,
  isFetching,
  spins,
  checkedSays,
  checkRows,
  checksSays,
  CHECKS_SHOWN,
  checkError,
  fetchArgs,
  pushedArgs,
  pushesLine,
  undoArgs,
  finishArgs,
  lastAnswer,
  leftOver,
  finishControl,
  finishStep,
  armedFor,
  finishRows,
  isMine,
  kindRow,
  openArgs,
  placeFor,
  rail,
  standsAt,
  summaryOf,
  threadButtons,
  tickArgs,
  wrapped,
  waitingDecision,
  withoutThread,
  writesIn,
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

// A thread that starts with a finding of the round on line 2 of `src/a.rs`.
const thread = (id, extra = {}, finding = {}, judged = {}) => ({
  id,
  from: "standards reviewer",
  round: 2,
  file: "src/a.rs",
  side: "new",
  line: 2,
  end_line: 2,
  claim: "two is never read",
  suggests: null,
  group: "decide",
  state: "to decide",
  decision: null,
  asking: false,
  unopened: false,
  said: [],
  finding: {
    finding: {
      severity: "must",
      failure_scenario: "a caller that passes two gets nothing",
      evidence: null,
      instances: [],
      code: "two",
      ...finding,
    },
    verdict: "confirmed",
    votes: [],
    merged: [],
    ...judged,
  },
  comment: null,
  ...extra,
});

// A thread that starts with a comment of yours, which waits to be sent.
const comment = (id, extra = {}, own = {}) =>
  thread(id, {
    from: "you",
    claim: "name this",
    group: "sending",
    state: "sent when you finish the review",
    finding: null,
    comment: { asked: false, action: "fix", code: "two", ...own },
    ...extra,
  });

const decision = (action, extra = {}) => ({
  action,
  at: 9,
  note: null,
  kind: null,
  sent: null,
  ...extra,
});

// F1 with a decision that waits to be sent.
const decided = (action, extra = {}) =>
  thread("F1", { group: "sending", decision: decision(action, extra) });

const turn = (who, did, body, at = 5) => ({ who, did, body, at });

const changed = file("src/a.rs", [
  row("hunk", null, null, "@@ -1,2 +1,2 @@"),
  row("context", 1, 1, "one"),
  row("removed", 2, null, "too"),
  row("added", null, 2, "two", ["F1"]),
]);

const finishList = (extra = {}) => ({
  round: 2,
  groups: [
    { to: "author", title: "For the worker", items: [] },
    { to: "not-included", title: "Not included", items: [] },
  ],
  button: { approves: true, label: "Approve round 2" },
  outcome: "the run is approved",
  stamp: "ab12",
  ...extra,
});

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
  standing: { line: "1 for you to decide", status: null },
  finish: finishList(),
  waiting: [],
  waited: [],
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

test("candidates tries the program that last started first", () => {
  assert.deepEqual(candidates(undefined), ["heelr", ".local/bin/heelr"]);
  assert.deepEqual(candidates(".local/bin/heelr"), [
    ".local/bin/heelr",
    "heelr",
  ]);
  assert.deepEqual(candidates("other"), ["heelr", ".local/bin/heelr"]);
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

test("placeLabel names the commit an old line is counted in after a merge", () => {
  const line = { file: "src/a.rs", line: 12, old: false };
  const commit = "5cf886d65c0123456789";

  assert.equal(
    placeLabel({ ...line, old: true }, 1, 2, commit),
    "Comment on src/a.rs:12 in 5cf886d65c · of round 1, and the pane shows 2",
  );
  assert.equal(placeLabel(line, 2, 2, commit), "Comment on src/a.rs:12");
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

test("notReviewed says what starts a review, for the error of a worktree with none", () => {
  const plain = "fix-anchors has no review round yet";
  const advice = `error: heelr failed\n  1: ${plain}\nstart a review with \`heelr review start\``;
  const said =
    "fix-anchors hasn't been reviewed yet. A review starts when its worker delivers.";

  assert.equal(notReviewed(plain), said);
  assert.equal(notReviewed(advice), said);
  assert.equal(notReviewed("cannot run heelr"), null);
  assert.equal(notReviewed(`${plain}, it says`), null);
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

test("lines shows a line whole up to 5,000 characters, and cuts a longer one to 2,000", () => {
  const shown = (/** @type {number} */ length, /** @type {number} */ rest) => {
    const rows = [length, rest].map((many, at) =>
      row("added", null, at + 1, "x".repeat(many)),
    );
    const diff = { files: [file("a.min.js", rows)], threads: [] };
    return lines(diff, "a.min.js")[0].text;
  };
  const cut = (/** @type {number} */ left) =>
    `${"x".repeat(2000)} … (${left} more characters)`;

  assert.equal(shown(2001, 0), "x".repeat(2001));
  assert.equal(shown(5000, 0), "x".repeat(5000));
  assert.equal(shown(5001, 0), cut(3001));
  // A file this large is cut as a whole, so a page of long lines still draws in time.
  assert.equal(shown(2001, 797_999), "x".repeat(2001));
  assert.equal(shown(2001, 798_000), cut(1));
});

test("lines keeps an emoji whole where it cuts a long line", () => {
  const cut = [1998, 1999, 2000].map((before) => {
    const text = `${"x".repeat(before)}🎉${"y".repeat(5000)}`;
    const diff = {
      files: [file("a.min.js", [row("added", null, 1, text)])],
      threads: [],
    };
    return lines(diff, "a.min.js")[0].text.slice(1998);
  });

  assert.deepEqual(cut, [
    "🎉 … (5000 more characters)",
    "x … (5002 more characters)",
    "xx … (5002 more characters)",
  ]);
});

test("digits is the width of the file's largest line number, and never under two", () => {
  const short = file("a", [row("context", 7, 7, "x")]);
  const long = file("b", [
    row("hunk", null, null, "@@"),
    row("removed", 12345, null, "x"),
    row("added", null, 99, "y"),
  ]);

  assert.deepEqual([undefined, short, long].map(digits), [2, 2, 5]);
});

test("digits counts the lines after the last change, on the side with more", () => {
  // Its last lines are 60 and 40, so the 39 or 40 after them end at 99 or 100.
  const [ends, passes] = [79, 80].map((lines) =>
    digits(file("a", [row("context", 60, 40, "x")], { lines })),
  );

  assert.deepEqual([ends, passes], [2, 3]);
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

test("fold keeps a line of a whole file that a thread sits on", () => {
  const far = whole({ 2: ["F1"] });
  far.rows[25].threads = ["C1"];
  const diff = { files: [far], threads: [thread("F1"), comment("C1")] };

  const items = fold(diff, "src/a.rs");

  assert.deepEqual(shape(items).slice(0, 4), [
    "gap 1-1 (1)",
    "context 2/2",
    "thread /",
    "gap 3-8 (6)",
  ]);
  assert.deepEqual(shape(items).slice(-4), [
    "gap 16-23 (8)",
    "context 24/24",
    "thread /",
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

  // A box 353 wide holds 50 characters a row.
  const laid = detailRows(parts, 353);

  assert.deepEqual(laid[0], {
    label: "On",
    text: "one\n  two",
    rows: ["one", "  two"],
  });
  assert.deepEqual(laid[1].rows, ["x".repeat(50), "x".repeat(50)]);
  assert.equal(laid[1].colour, "idle");
  assert.deepEqual(detailRows(parts, 366)[1].rows, [
    "x".repeat(52),
    "x".repeat(48),
  ]);
});

/** The rows of one part's text in a box that holds `columns` characters a row. */
const saidIn = (text, columns) =>
  detailRows([{ label: "On", text }], DETAIL.around + columns * 6.5)[0];

/** Each row as its mark, how far its text is from the left, and its text. */
const itemRows = ({ said }) =>
  said.map(({ mark, hang, runs }) => [
    mark,
    hang,
    runs.map((run) => (run.code ? `<${run.text}>` : run.text)).join(""),
  ]);

test("detailRows starts each row of an item under the item's text", () => {
  const text =
    "Fails.\n1. aaaa bbbb cccc dddd eeee ffff\n12) two\n- three\n  * four";

  const part = saidIn(text, 26);

  assert.deepEqual(itemRows(part), [
    ["", 0, "Fails."],
    ["1.", 22, "aaaa bbbb cccc dddd "],
    ["", 22, "eeee ffff"],
    ["12)", 30, "two"],
    ["•", 14, "three"],
    ["•", 22, "four"],
  ]);
  assert.equal(part.rows.length, 6);
  assert.equal(part.text, text);
});

test("detailRows starts an item's mark as far in as the item is nested", () => {
  const { said } = saidIn("- one\n  - two\n    12. three\nafter", 60);

  assert.deepEqual(
    said.map(({ mark, indent, hang }) => [mark, indent, hang]),
    [
      ["•", 0, 14],
      ["•", 8, 22],
      ["12.", 16, 46],
      ["", 0, 0],
    ],
  );
});

test("detailRows indents an item no further than eight spaces take it", () => {
  assert.equal(saidIn(`${" ".repeat(8)}- a`, 60).said[0].hang, 46);
  assert.equal(saidIn(`${" ".repeat(90)}- a`, 60).said[0].hang, 46);
});

test("detailRows keeps an item's text inside the box at any width", () => {
  const text = `10. ${"some words and `code.of(it)` ".repeat(12)}`;

  for (let columns = 26; columns < 200; columns += 7) {
    const { rows, said } = saidIn(text, columns);

    assert.equal(rows.length, said.length);
    for (const { hang, runs } of said) {
      const wide = runs.reduce(
        (sum, run) => sum + run.text.trimEnd().length * (run.code ? 7.7 : 6.5),
        hang,
      );
      assert.ok(wide <= columns * 6.5, `${wide} in ${columns * 6.5}`);
    }
    assert.equal(
      rows.join("").trimEnd(),
      text.slice(4).replaceAll("`", "").trimEnd(),
    );
  }
});

test("detailRows tells the code between backticks from the words around it", () => {
  const spans = (/** @type {string} */ text) =>
    itemRows(saidIn(text, 60))[0][2];

  assert.equal(spans("Read `a.b` and `c`."), "Read <a.b> and <c>.");
  assert.equal(spans("`` a`b `` ends"), "<a`b> ends");
  assert.equal(spans("- `x` is"), "<x> is");
  assert.equal(spans("`x` and a lone ` stays"), "<x> and a lone ` stays");
  assert.equal(spans("`x` and ``y` stays"), "<x> and ``y` stays");
  assert.equal(spans("`a``b` is one"), "<a``b> is one");
});

/** A line's words, each with a letter for each look, and the address of a link. */
const looks = (/** @type {string} */ text) => {
  const part = saidIn(text, 400);
  if (!part.said) return part.rows.join("");
  return part.said[0].runs
    .map(({ text, code, bold, italic, link }) => {
      const look = `${bold ? "b" : ""}${italic ? "i" : ""}${code ? "c" : ""}${link ? `@${link}` : ""}`;
      return look ? `<${look} ${text}>` : text;
    })
    .join("");
};

test("detailRows marks bold and italic words, and what's inside them", () => {
  assert.equal(looks("**Why Weston:** it"), "<b Why Weston:> it");
  assert.equal(looks("an *odd* _one_, (*so*)"), "an <i odd> <i one>, (<i so>)");
  assert.equal(looks("***both*** and"), "<bi both> and");
  assert.equal(looks("**a *b* `c*`**"), "<b a ><bi b><b  ><bc c*>");
  assert.equal(looks("*a **b** c*"), "<i a ><bi b><i  c>");
  assert.equal(looks("**a *b***"), "<b a ><bi b>");
  assert.equal(looks("- **x** y"), "<b x> y");
});

test("detailRows leaves a mark that nothing closes, a name, and a sum as they're typed", () => {
  for (const text of [
    "**open and *open and _open",
    "snake_case and _private and __init__",
    "2 * 3 * 4 and 2*3*4",
    "src/*.rs and lib/*.js",
    "*.rs,*.js and **/*.rs,**/*.js",
    "f(*args, **options) and int *a, *b",
    "** a ** and * b *",
    "\\*not\\* it",
    `**${"x".repeat(501)}**`,
    "a \uE000 b",
  ])
    assert.equal(looks(text), text);
  assert.equal(
    looks("\uE000 **b** `c`"),
    looks("x **b** `c`").replace("x", "\uE000"),
  );
  assert.equal(summaryOf(thread("C1", { claim: "a \uE000 b" })), "a \uE000 b");
});

test("detailRows links to a web page alone, and says where a link goes", () => {
  const at = "https://example.com";

  assert.equal(
    looks(`[the *docs*](${at}/a_(b)) x`),
    `<@${at}/a_(b) the ><i@${at}/a_(b) docs> x`,
  );
  assert.equal(looks(`See ${at}/a_b_c.`), `See <@${at}/a_b_c ${at}/a_b_c>.`);
  assert.equal(looks(`(${at}:80?q=1)`), `(<@${at}:80?q=1 ${at}:80?q=1>)`);
  assert.equal(looks(`<${at}>.`), `<@${at} ${at}>.`);
  assert.equal(looks(`**${at}**`), `<b@${at} ${at}>`);
  assert.equal(looks(`[http://a.com](${at})`), `<@${at} http://a.com>`);
  const held = `${at}/aZ09-._~!$&'*+,;=:@/%2f?q=/?#h/?z`;
  assert.equal(looks(`<${held}>`), `<@${held} ${held}>`);
  for (const bad of [...'\\^[]{}|"<>`', "%", "%2", "%zz", "\u00e9"]) {
    const cut = `<@${at}/a ${at}/a>${bad}`;
    assert.equal(looks(`${at}/a${bad}`), cut);
    assert.equal(looks(`[x](${at}/a${bad})`), `[x](${cut})`);
  }
  for (const text of [
    "[x](javascript:alert(1))",
    "[x](file:///etc/passwd)",
    "[x](/docs)",
    "[x](https://example.com@fabrikam.com)",
    "https://example.com@fabrikam.com",
    "[x](https://ex\u0430mple.com)",
    "https://",
    "[x](https:// a)",
  ])
    assert.equal(looks(text), text);
  assert.equal(looks(`\`${at}\``), `<c ${at}>`);
});

test("detailRows keeps a link that wraps a link on each of its rows", () => {
  const link = "https://example.com/a";

  const { said } = saidIn(`[${"word ".repeat(9).trim()}](${link})`, 20);

  assert.equal(said.length, 3);
  assert.ok(said.every(({ runs }) => runs.every((run) => run.link === link)));
});

test("detailRows reads a long line of marks that nothing closes in time", () => {
  const from = performance.now();

  saidIn("*a **b _c [d ".repeat(800), 100);

  assert.ok(performance.now() - from < 1000);
});

test("detailRows draws the list after a line that starts with a span of backticks", () => {
  const part = saidIn(
    "```` ``` ```` is never escaped.\n- `a` reads it.\n````",
    60,
  );

  assert.deepEqual(itemRows(part), [
    ["", 0, "<```> is never escaped."],
    ["•", 14, "<a> reads it."],
    ["", 0, "````"],
  ]);
});

test("detailRows keeps a fenced block as it's written, and draws the list after it", () => {
  for (const block of [
    "```js\n- a `b`\n```",
    "- ~~~js\n  - a `b`\n  ~~~",
    "2. ```rust\n   1. a\n   ```",
    "````\n```\n- a `b`\n```\n````",
    "~~~\n```\n- a\n~~~  ",
    "```\n- a\n````",
    "- ```\n\n  - a\n  ```",
    "```\n- ```\n- a\n```",
    "```\n```js\n- a\n```",
  ]) {
    const lines = block.split("\n");

    const rows = itemRows(saidIn(`${block}\n- \`c\` last`, 60));

    assert.deepEqual(rows, [
      ...lines.map((line) => ["", 0, line]),
      ["•", 14, "<c> last"],
    ]);
  }
});

test("detailRows draws the items after a fence that its own item doesn't close", () => {
  const marks = (/** @type {string} */ text) =>
    itemRows(saidIn(text, 60)).map(([mark]) => mark);

  assert.deepEqual(
    marks("1. ~~~ opens a block.\n2. `next` is code.\n3. Lost."),
    [...["1.", "2.", "3."]],
  );
  assert.deepEqual(marks("- ```js\n- b\n  ```\n- c"), ["•", "•", "", "•"]);
  assert.deepEqual(marks("- ```js\nlet a;\n```\n- c"), ["•", "", "", "•"]);
  assert.deepEqual(marks("```\n- a"), ["", "•"]);
  assert.deepEqual(marks("```\n- a\n```\n- b\n```\n- c\n```"), [
    ...["", "", "", "•", "", "", ""],
  ]);
});

test("detailRows cuts a row sooner when it holds code, which is wider", () => {
  const words = "x".repeat(24);

  assert.deepEqual(saidIn(words, 24).rows, [words]);
  assert.deepEqual(saidIn(`\`${words}\``, 24).rows, ["x".repeat(20), "xxxx"]);
  // The row after the code holds as many letters as a row of words does.
  assert.deepEqual(saidIn(`\`${"x".repeat(20)}\` ${words}`, 24).rows, [
    `${"x".repeat(20)} `,
    words,
  ]);
});

test("detailRows leaves text with no list and no code as it was", () => {
  for (const text of [
    "one\n  two",
    "-x and 1.5 s",
    "2026. ",
    "1234. a year",
    "-",
    "a - b",
    "a lone ` mark",
    "\n\nafter",
    "```\n- a `b`\n1. c\n```",
  ]) {
    const part = saidIn(text, 60);

    assert.deepEqual(part.rows, text.split("\n"));
    assert.equal(part.said, undefined);
  }
  assert.deepEqual(itemRows(saidIn("~~~\n- a\n~~~\n- b", 60)).slice(1), [
    ["", 0, "- a"],
    ["", 0, "~~~"],
    ["•", 14, "b"],
  ]);
});

test("errorRows puts what went wrong before what to do, cut to the width", () => {
  const error =
    "Error: ask in a round a run delivered\n\nCaused by:\n    nobody to ask";

  assert.deepEqual(errorRows(error, 650), [
    "nobody to ask",
    "ask in a round a run delivered",
  ]);
  assert.deepEqual(errorRows(error, 130), [
    ...["nobody to ask", "ask in a round a run ", "delivered"],
  ]);
  assert.deepEqual(errorRows("Say what", 650), ["Say what"]);
});

test("detailHeight adds up the box's padding, its gaps, and each part's label and rows", () => {
  const one = [{ rows: ["a"] }];
  const two = [{ rows: ["a"] }, { rows: ["b", "c", "d"] }];

  assert.equal(detailHeight([]), 8);
  assert.equal(detailHeight(one), 8 + 18 + 20);
  assert.equal(detailHeight(two), 8 + 8 + (18 + 20) + (18 + 60));
  assert.deepEqual(DETAIL, {
    around: 28,
    pad: 8,
    gap: 8,
    label: 18,
    row: 20,
  });
});

test("frontRowAt counts a row from under the description", () => {
  const rows = [0, 299, 300, 399, 400, 5000].map((offset) =>
    frontRowAt([100, 100, 100], 300, offset),
  );

  assert.deepEqual(rows, [0, 0, 0, 0, 1, 2]);
});

test("frontMark shows a row a third of the way down, and the foot of a page that grew", () => {
  const heights = [300, 300, 300, 300];
  const at = { offset: 500, viewport: 600 };
  const mark = (
    /** @type {number} */ row,
    /** @type {"top" | "center"} */ to,
  ) => frontMark({ row, at: to }, heights, 400, at);

  assert.equal(mark(0, "top"), 0);
  assert.equal(mark(0, "center"), 200);
  assert.equal(mark(2, "top"), 800 + 600 - DOCUMENT_MARK);
  assert.equal(mark(3, "top"), 1600 - DOCUMENT_MARK);
});

test("frontPlace holds the first row that starts on the screen", () => {
  const place = (/** @type {number} */ offset, above = 300) =>
    frontPlace([100, 100, 100], above, { offset, viewport: 200 });

  assert.equal(place(0, 100), null);
  assert.equal(place(100), null);
  assert.deepEqual(place(101), { row: 0, from: 199 });
  assert.deepEqual(place(400), { row: 1, from: 0 });
  assert.deepEqual(place(420), { row: 2, from: 80 });
  assert.deepEqual(place(550), { row: 2, from: -50 });
});

test("frontMark puts a row as far down the screen as it was", () => {
  const at = { offset: 900, viewport: 200 };
  const reveal = { row: 2, at: /** @type {const} */ ("center"), from: 80 };

  assert.equal(frontMark(reveal, [150, 150, 400], 300, at), 520);
});

test("frontRowsOn is the rows on screen, those cut off at its edges too", () => {
  const heights = [100, 100, 100, 100];
  const on = (/** @type {number} */ offset) =>
    frontRowsOn(heights, 300, { offset, viewport: 200 });

  assert.deepEqual(on(0), [0, 0]);
  assert.deepEqual(on(100), [0, 0]);
  assert.deepEqual(on(101), [0, 1]);
  assert.deepEqual(on(400), [1, 3]);
  assert.deepEqual(on(450), [1, 4]);
  assert.deepEqual(on(900), [4, 4]);
});

test("answersOn is the answers its rows were drawn with that aren't told yet", () => {
  /** @type {{ answer?: [string, number] }[]} */
  const rows = [{ answer: ["F1", 9] }, {}, { answer: ["F3", 5] }];
  const on = (/** @type {[string, number][]} */ ...told) =>
    answersOn(rows, new Map(told));

  assert.deepEqual(on(["F3", 5]), [["F1", 9]]);
  assert.deepEqual(on(["F1", 4], ["F3", 5]), [["F1", 9]]);
  assert.deepEqual(on(["F1", 9], ["F3", 5]), []);
});

test("heldRow is the row a place was at, else the nearest left under it, then above", () => {
  const was = ["a", "b", "c", "d"].map((key) => ({ key }));
  const back = (/** @type {string[]} */ ...left) =>
    heldRow(
      { was, row: 2, from: 80 },
      left.map((key) => ({ key })),
      300,
    );

  assert.deepEqual(back("a", "b", "c", "d"), {
    row: 2,
    at: "center",
    from: 80,
  });
  assert.equal(back("a", "b", "d")?.row, 2);
  assert.equal(back("a", "b", "new")?.row, 1);
  assert.equal(back("new"), null);
});

test("heldRow keeps the share of the text that was above the screen, at any height", () => {
  const from = (/** @type {number} */ share, /** @type {number} */ above) =>
    heldRow({ was: [{ key: "a" }], row: 0, share }, [{ key: "a" }], above)
      ?.from;

  assert.deepEqual(
    [from(0, 400), from(0.25, 400), from(0.25, 800)],
    [400, 300, 600],
  );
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

test("resized says whether the rows above the top one changed height", () => {
  assert.equal(resized([20, 20, 40], [20, 20, 20], 2), false);
  assert.equal(resized([20, 40, 40], [20, 20, 40], 2), true);
  assert.equal(resized([40, 20], [20, 20], 0), false);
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

test("documentMark puts the mark where showing it moves a page, a line, or to an end", () => {
  const to = (/** @type {string} */ key, /** @type {number} */ offset) =>
    documentMark(key, { offset, viewport: 100, content: 1000 }, 20);

  // Below the screen, the mark's own pixel ends where the screen's foot goes.
  assert.equal(to("pagedown", 0), 90 + 99);
  assert.equal(to("down", 50), 70 + 99);
  assert.equal(to("end", 50), 900 + 99);
  assert.equal(to("pageup", 500), 410);
  assert.equal(to("up", 50), 30);
  assert.equal(to("home", 500), 0);
  // It never goes past an end, which would make the document longer.
  assert.equal(to("pagedown", 850), 900 + 99);
  assert.equal(to("down", 900), 900);
  assert.equal(to("pageup", 30), 0);
  assert.equal(to("up", 0), 0);
});

test("documentMark keeps a document that fits on the screen, and takes no other key", () => {
  const short = { offset: 0, viewport: 100, content: 100 };

  assert.equal(documentMark("pagedown", short, 20), 0);
  assert.equal(documentMark("end", { ...short, content: 60 }, 20), 0);
  assert.equal(documentMark("n", short, 20), null);
  assert.equal(documentMark("toString", short, 20), null);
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

test("densityOf finds the screen's density from a page that's laid out", () => {
  const heights = [18, 18, 34, 28];

  assert.equal(densityOf(heights, 96.25, 0.8, 1.5), 1);
  assert.equal(densityOf(heights, 99.1667, 0.8, 1), 1.5);
});

test("densityOf keeps the density it knows for a page that has changed since", () => {
  assert.equal(densityOf([18, 18, 34, 28], 400, 0.8, 1), 1);
  assert.equal(densityOf([], 0, 0.8, 1.5), 1.5);
});

test("densityOf keeps the density it knows when another fits as well", () => {
  assert.equal(densityOf([20, 40], 60, 1, 2), 2);
});

test("a page that fits as the app draws it has no marks, whatever the mod stated", () => {
  const rows = Array(40).fill({ mark: ADDED });
  const heights = Array(40).fill(18);
  // At a zoom of 0.8, a row of 18 is drawn 17.5 high, and at 1.25, 18.4.
  const marks = (/** @type {number} */ zoom, /** @type {number} */ tall) => {
    const drawn = snapAt(heights, 1, zoom);
    const content = drawn.reduce((all, height) => all + height, 0);
    return stripOf(stretches(rows, drawn), content, tall, () => "muted");
  };

  assert.equal(marks(0.8, 705), null);
  assert.notEqual(marks(1.25, 730), null);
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
    hides: ADDED,
    path: "long.rs",
  });
  assert.equal(cut.at(-2).new, "400");
  assert.equal(raised(undefined), 1400);
  assert.equal(raised(1400), 2400);
  assert.equal(more.length, 450);
  assert.equal(more.at(-1).kind, "added");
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

const SKILL = ".claude/skills/planner/SKILL.md";

test("follow gives the row of the file the page goes to", () => {
  const closed = { "docs/meta/": true };

  const { row, closed: kept } = follow(scattered(), { closed }, "a", SKILL);

  assert.equal(row, `file|${SKILL}`);
  assert.deepEqual(kept, closed);
});

test("follow opens every folder the file is in, and no other", () => {
  const closed = {
    ".claude/": true,
    ".claude/agents/": true,
    ".claude/skills/planner/": true,
    "docs/meta/": true,
  };

  const to = follow(scattered(), { closed }, "a", SKILL);

  assert.equal(to.row, `file|${SKILL}`);
  assert.deepEqual(to.closed, { ".claude/agents/": true, "docs/meta/": true });
});

test("follow stays where it is for the same file, the overview, and one that's gone", () => {
  const closed = { ".claude/": true, "gone/": true };
  const stays = { closed, row: null };

  assert.deepEqual(follow(scattered(), { closed }, SKILL, SKILL), stays);
  assert.deepEqual(follow(scattered(), { closed }, SKILL, null), stays);
  assert.deepEqual(follow(scattered(), { closed }, SKILL, "gone/a"), stays);
});

test("follow keeps a hidden list's waiting row for the same file, and drops it for another page", () => {
  const goes = (/** @type {string | null} */ to) =>
    follow(scattered(), {}, SKILL, to, `file|${SKILL}`).row;

  assert.equal(goes(SKILL), `file|${SKILL}`);
  assert.equal(goes(null), null);
  assert.equal(goes(".gitignore"), "file|.gitignore");
});

test("listRow is the waiting row, else the top of another review's list", () => {
  const keys = ["general", "files", "file|a"];

  assert.equal(listRow(keys, "file|a", false), 2);
  assert.equal(listRow(keys, "file|a", true), 2);
  assert.equal(listRow(keys, null, true), 0);
  assert.equal(listRow(keys, "file|gone", true), 0);
  assert.equal(listRow(keys, null, false), -1);
  assert.equal(listRow(keys, "file|gone", false), -1);
});

test("follow leaves a filter's list alone unless it has the file", () => {
  const look = { filter: "planner", closed: { ".claude/": true } };

  const out = follow(scattered(), look, SKILL, ".gitignore");
  const held = follow(scattered(), look, ".gitignore", SKILL);

  assert.deepEqual(out, { closed: look.closed, row: null });
  assert.deepEqual(held, { closed: look.closed, row: `file|${SKILL}` });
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
  assert.equal(fileAfter(order, null), "a");
  assert.equal(fileAfter(order, null, true), null);
  assert.equal(fileAfter([], null), null);
});

test("fileAfter and nextToView keep to the files a filtered list shows", () => {
  const order = ["a.rs", "b.md", "c.rs", "d.md", "e.rs"];
  const listed = ["b.md", "d.md"];
  const stamps = { "a.rs": "1", "b.md": "2", "c.rs": "3", "d.md": "4" };

  assert.equal(fileAfter(order, null, false, listed), "b.md");
  assert.equal(fileAfter(order, "b.md", false, listed), "d.md");
  assert.equal(fileAfter(order, "d.md", false, listed), null);
  assert.equal(fileAfter(order, "c.rs", true, listed), "b.md");
  assert.equal(nextToView(order, stamps, {}, "b.md", listed), "d.md");
  assert.equal(
    nextToView(order, stamps, { "d.md": "4" }, "b.md", listed),
    null,
  );
});

test("fileOrder holds the files whose path has the filter's text", () => {
  const files = ["src/a.rs", "docs/b.md"].map((path) => ({ ...changed, path }));

  assert.deepEqual(fileOrder(diff(files)), ["docs/b.md", "src/a.rs"]);
  assert.deepEqual(fileOrder(diff(files), "A.RS"), ["src/a.rs"]);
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
  assert.equal(keyAction("h", {}), "list");
  assert.equal(keyAction("b", {}), "above");
  assert.equal(keyAction("o", {}), "rounds");
  assert.equal(keyAction("c", {}), "commit");
  assert.equal(keyAction("c", { shift: true }), "commit-back");
  assert.equal(keyAction("enter", {}), "press");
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

// F1 is on a row of a.rs, C2 on b.rs as a whole, and F3 on the overview.
const walked = () =>
  diff(
    [changed, file("src/b.rs", [])],
    [
      thread("F3", { file: null, line: null }),
      thread("F1"),
      thread("C2", { file: "src/b.rs", line: null }),
    ],
  );

test("threadAfter goes through every page's threads, and round at either end", () => {
  const order = ["src/a.rs", "src/b.rs"];
  const after = (id, back) =>
    threadAfter(walked(), order, "src/a.rs", id, back)?.id;

  assert.deepEqual(
    ["F3", "F1", "C2"].map((id) => after(id)),
    [...["F1", "C2", "F3"]],
  );
  assert.deepEqual(
    ["F3", "F1", "C2"].map((id) => after(id, true)),
    [...["C2", "F3", "F1"]],
  );
  assert.deepEqual(threadAfter(walked(), order, null, "F1"), {
    id: "C2",
    path: "src/b.rs",
    at: 2,
  });
});

test("threadAfter counts from the page shown when no thread is marked", () => {
  const order = ["src/a.rs", "src/b.rs", "src/c.rs"];
  const from = (path, back) =>
    threadAfter(walked(), order, path, null, back)?.id;

  assert.deepEqual([from("src/a.rs"), from("src/a.rs", true)], ["F1", "F1"]);
  assert.deepEqual([from("src/c.rs"), from("src/c.rs", true)], ["F3", "C2"]);
  assert.equal(
    threadAfter(diff([file("src/b.rs", [])], []), order, null, null),
    null,
  );
});

test("movedFrom is the thread just decided, for p on the one it moved on to", () => {
  const moved = { from: "F1", to: "row" };

  assert.equal(movedFrom(moved, "row", true), "F1");
  assert.equal(movedFrom(moved, "row", false), null);
  assert.equal(movedFrom(moved, "other", true), null);
  assert.equal(movedFrom(null, null, true), null);
});

test("nextToDecide is the next undecided thread, and goes on from the top", () => {
  const round = diff(
    [changed],
    [
      thread("F1"),
      thread("F2", { group: "settled" }),
      thread("F3", { file: null }),
      thread("F4", { group: "sending" }),
    ],
  );

  assert.deepEqual(nextToDecide(round, "F1"), { id: "F3", path: null });
  assert.deepEqual(nextToDecide(round, "F4"), { id: "F1", path: "src/a.rs" });
  assert.equal(nextToDecide(diff(), "F1"), null);
});

test("toUndo is the thread's own decision, and otherwise the last one that waits", () => {
  const waits = (id) => ({ ...decided("fix"), id });
  const sent = { ...decided("fix", { sent: "S1" }), id: "F3" };
  const round = diff([changed], [waits("F1"), waits("F2"), sent, thread("F4")]);
  const undone = (id, ids) =>
    toUndo(
      round,
      round.threads.find((it) => it.id === id),
      ids,
    )?.id;

  assert.equal(undone("F1", ["F2"]), "F1");
  assert.equal(undone("F4", ["F1", "F2", "F3", "gone"]), "F2");
  assert.equal(undone("F4", []), undefined);
});

test("threadOf finds a thread by the finding it shows, or by one it stands for", () => {
  const joined = thread("F2", {}, {}, { merged: ["F1"] });
  const round = diff([changed], [joined, comment("C1")]);
  const found = (id) => threadOf(round, id)?.id ?? null;

  assert.deepEqual(["F2", "F1", "C1", "F3", null].map(found), [
    "F2",
    "F2",
    "C1",
    null,
    null,
  ]);
});

test("nextToView passes the files already viewed, and is null when none is left", () => {
  const order = ["a", "b", "c"];
  const stamps = { a: "1", b: "2", c: "3" };

  assert.equal(nextToView(order, stamps, { a: "1", b: "2" }, "a"), "c");
  assert.equal(nextToView(order, stamps, { c: "3" }, "c"), "a");
  assert.equal(nextToView(order, stamps, { ...stamps }, "b"), null);
});

test("keyAction counts a key held down once, unless it only moves", () => {
  assert.deepEqual(
    ["f", "l", "a", "u", "v", "n", "p", "j", "k"].map((key) =>
      keyAction(key, {}, true),
    ),
    [
      ...[null, null, null, null, null],
      ...["note", "note-back", "file", "file-back"],
    ],
  );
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

test("inkJobs starts a job at a gap, and reads over a thread", () => {
  const items = [
    codeRow("row-0", "context", "/* open"),
    { key: "thread-F1", kind: "thread", id: "F1", path: "src/a.rs" },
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
    { name: "LegacyTotalsAndSumsTests.cs", depth: 2 },
  ];
  const long = [{ name: "x".repeat(60), depth: 0 }];

  assert.equal(sideWidth([]), 232);
  assert.equal(sideWidth(short), 232);
  // 58 around the name, 2 folders of 14, and 27 characters of 6.
  assert.equal(sideWidth(fits), 58 + 28 + 162);
  assert.equal(sideWidth(long), 360);
});

test("sideWidth leaves room for each count a row shows, by its digits", () => {
  const row = { name: "x".repeat(30), depth: 0 };

  assert.equal(sideWidth([row]), 58 + 180);
  assert.equal(sideWidth([{ ...row, threads: 0 }]), 58 + 180);
  assert.equal(sideWidth([{ ...row, threads: 3 }]), 58 + 180 + 13);
  assert.equal(sideWidth([{ ...row, threads: 12 }]), 58 + 180 + 20);
});

test("nameRoom counts the characters a row has for its name, and never under 5", () => {
  assert.equal(nameRoom(218, { depth: 2 }), 22);
  assert.equal(nameRoom(218, { depth: 0 }), 26);
  assert.equal(nameRoom(223, { depth: 2 }), 22);
  assert.equal(nameRoom(224, { depth: 2 }), 23);
  assert.equal(nameRoom(218, { depth: 2, threads: 3 }), 19);
  assert.equal(nameRoom(218, { depth: 2, threads: 12 }), 18);
  assert.equal(nameRoom(100, { depth: 3 }), 5);
});

test("a name as long as sideWidth allows for fits the room nameRoom gives it", () => {
  const row = {
    name: "OrderServiceLedgerTests.cs",
    depth: 3,
    threads: 2,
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

test("focusedReview gives the focused pane when it shows a review, whichever it is", () => {
  const terminal = { pane: "p1", focused: true, mod: null };
  const review = { pane: "p2", focused: true, mod: "heelr-review" };

  assert.equal(focusedReview([{ ...review, focused: false }, terminal]), null);
  assert.equal(focusedReview([terminal, review]), "p2");
  assert.equal(focusedReview([{ ...review, mod: "heelr" }]), null);
  assert.equal(focusedReview([]), null);
});

/**
 * Takes a review through ticks 300 ms apart, and says at each what it did. `above` is
 * what the app says is open.
 * @param {{ pane?: string | null, holds?: boolean, shown?: boolean, above?: boolean | null }[]} ticks
 */
function ticked(ticks) {
  let keys = NO_KEYS;
  let holds = false;
  /** @type {number | null} */
  let drawn = null;
  return ticks.map((tick, index) => {
    const now = 300 * (index + 1);
    holds = tick.holds ?? holds;
    const pane = tick.pane === undefined ? "p1" : tick.pane;
    const step = keysStep(keys, { pane, holds, drawn, now });
    keys = step.keys;
    if (step.act === "draw" && tick.shown !== false) drawn = now + 1;
    if (step.act !== "ask") return step.act;
    const after = keysAfter(
      keys,
      tick.above === undefined ? false : tick.above,
    );
    keys = after.keys;
    if (after.take) holds = true;
    return after.take ? "take" : "leave";
  });
}

test("a review takes the keys once when you arrive at it, and again when you come back", () => {
  const away = { pane: null, holds: false };

  assert.deepEqual(ticked([{}, {}, {}, away, {}, {}, {}]), [
    ...["draw", "take", null],
    ...[null, "draw", "take", null],
  ]);
  assert.deepEqual(ticked([{}, {}, { pane: "p2", holds: false }, {}, {}]), [
    ...["draw", "take", "draw", "draw", "take"],
  ]);
});

test("a review in a hidden tab never takes the keys", () => {
  const hidden = { shown: false };

  assert.deepEqual(ticked([hidden, hidden, hidden]), ["draw", "draw", "draw"]);
});

test("a review leaves the keys to what's open above it, and takes them once it closes", () => {
  const dialog = { above: true };

  assert.deepEqual(
    ticked([{}, {}, { ...dialog, holds: false }, dialog, dialog, {}, {}]),
    ["draw", "take", "leave", "leave", "leave", "take", null],
  );
  assert.deepEqual(ticked([{}, dialog, dialog, dialog, {}, {}]), [
    ...["draw", "leave", "draw", "leave", "draw", "take"],
  ]);
});

test("a review leaves the keys to a field beside it, and asks once", () => {
  assert.deepEqual(ticked([{}, {}, { holds: false }, {}, {}]), [
    ...["draw", "take", "leave", null, null],
  ]);
});

test("a review takes the keys only on arriving when the app can't say what's open", () => {
  const unknown = { above: null };

  assert.deepEqual(ticked([{}, unknown, { ...unknown, holds: false }, {}]), [
    ...["draw", "take", "leave", null],
  ]);
  assert.deepEqual(
    ticked([{}, {}, { above: true, holds: false }, unknown, {}]),
    ["draw", "take", "leave", "leave", null],
  );
});

test("openAbove counts what's open in the app's status, and no toast", () => {
  const status = (/** @type {unknown} */ overlays) =>
    JSON.stringify({ overlays });

  assert.equal(openAbove(status([])), false);
  assert.equal(openAbove(status(["toast"])), false);
  assert.equal(openAbove(status(["toast", "heelr-menu"])), true);
  assert.equal(openAbove(status([null])), true);
  assert.equal(openAbove(status(undefined)), null);
  assert.equal(openAbove("no app is running"), null);
});

test("drawnSince says a review was drawn after it asked, and not one in a hidden tab", () => {
  assert.equal(drawnSince(1000, 1000), true);
  assert.equal(drawnSince(1000, 1200), true);
  assert.equal(drawnSince(1000, 999), false);
  assert.equal(drawnSince(null, 1), false);
  assert.equal(drawnSince(0, null), false);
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
  assert.equal(marked(lost), "It works{-, and nothing depends on it-}.\n");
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

test("markdownControl says what a click does, and fills the half that shows", () => {
  const read = (mode) => {
    const { next, says, halves } = markdownControl(mode);
    return [next, says, ...halves.map(({ on }) => on)];
  };

  assert.deepEqual(read("source"), [
    "rendered",
    "Show the document (m)",
    true,
    false,
  ]);
  assert.deepEqual(read("rendered"), [
    "source",
    "Show the source (m)",
    false,
    true,
  ]);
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

test("the mod handles no key its KEYS leaves out", () => {
  const sources = ["main.js", "logic.js"].map((file) =>
    readSource(new URL(`./${file}`, import.meta.url), "utf8"),
  );
  // `composer` and `sides` are keys of rows in the page's list, and no keys on the keyboard.

  const left = undeclared(sources, declaredKeys, [
    "composer",
    "composer-buttons",
    "sides",
  ]);

  assert.deepEqual(left, []);
});

const where = { space: "sp1", folder: "/work" };
const on = (command) => [
  "review",
  command,
  "--json",
  "--space",
  "sp1",
  "--folder",
  "/work",
];

test("commentArgs names the round, the place, and what the comment asks for", () => {
  const range = { file: "a.rs", line: 2, end: 4, old: true };

  const fix = commentArgs(where, 2, range, " - name it ", "fix");
  const leave = commentArgs(where, 2, placeOfFile("a.rs"), "fine", "leave");
  const ask = commentArgs(where, 2, placeOfFile(null), "why?", "ask");

  assert.deepEqual(fix, [
    ...on("comment"),
    ...["--round", "2", "--file=a.rs", "--line", "2", "--end-line", "4"],
    ...["--old", "--body=- name it"],
  ]);
  assert.deepEqual(leave, [
    ...on("comment"),
    ...["--round", "2", "--file=a.rs", "--leave", "--body=fine"],
  ]);
  assert.deepEqual(ask, [...on("ask"), "--round", "2", "--body=why?"]);
});

test("changeArgs edits a comment of yours with its new text, or removes it", () => {
  assert.deepEqual(changeArgs(where, "C1", "more"), [
    ...on("comment"),
    ...["--edit", "C1", "--body=more"],
  ]);
  assert.deepEqual(changeArgs({ space: "sp1", folder: null }, "C1", null), [
    ...["review", "comment", "--json", "--space", "sp1", "--remove", "C1"],
  ]);
});

test("decideArgs gives each choice with what you add and the answer you read, and undoArgs takes it back", () => {
  const adds = { note: "and its test", kind: "names" };
  const said = [
    turn("worker", "answered", "a", 7),
    turn("worker", "answered", "b", 9),
    turn("you", "asked", "c", 11),
  ];
  const f1 = thread("F1", { said });

  assert.deepEqual(decideArgs(where, f1, "leave", adds), [
    ...on("decide"),
    ...[
      "F1",
      "--leave",
      "--answer",
      "9",
      "--note=and its test",
      "--kind=names",
    ],
  ]);
  assert.deepEqual(decideArgs(where, f1, "fix", { note: null }), [
    ...on("decide"),
    ...["F1", "--fix", "--answer", "9"],
  ]);
  assert.deepEqual(undoArgs(where, "F1"), [
    ...on("decide"),
    ...["F1", "--undo"],
  ]);
});

test("finishArgs runs what the list's button says, with the stamp you saw", () => {
  const fixes = finishList({ button: { approves: false, label: "Send" } });

  assert.deepEqual(finishArgs(where, finishList()), [
    ...on("approve"),
    ...["--seen", "ab12"],
  ]);
  assert.deepEqual(finishArgs(where, fixes), [
    ...on("send"),
    ...["--seen", "ab12"],
  ]);
  assert.deepEqual(finishArgs(where, finishList(), true), [
    ...on("approve"),
    ...["--seen", "ab12", "--anyway"],
  ]);
});

// A list whose approval leaves the worker with a change to make.
const owing = (extra = {}) =>
  finishList({
    button: { ...finishList().button, owed: "the worker still has F1 to fix" },
    ...extra,
  });

test("finishStep approves in one press when the worker has nothing to make", () => {
  const go = { label: "Approve round 2", press: "go", why: null };

  assert.deepEqual(finishStep(finishList(), finishList(), null, 5), go);
  assert.equal(
    finishStep(finishList({ button: null }), owing(), null, 5),
    null,
  );
});

test("finishStep takes a second press, that names what it does, while the worker has a change to make", () => {
  const why = "The worker still has F1 to fix";
  const first = armedFor(finishList(), owing(), 1000);
  const step = (armed, now) => finishStep(finishList(), owing(), armed, now);

  assert.deepEqual(step(null, 1000), {
    label: "Approve round 2",
    press: "arm",
    why: null,
  });
  // A double click's second press.
  assert.deepEqual(step(first, 1599), {
    label: "Approve anyway",
    press: "wait",
    why,
  });
  assert.deepEqual(step(first, 1600), {
    label: "Approve anyway",
    press: "anyway",
    why,
  });
});

test("finishStep takes both presses again once the list or what's owed changes", () => {
  const armed = armedFor(owing(), owing(), 1);
  const press = (list) => finishStep(list, list, armed, 5000)?.press;
  const button = { ...owing().button, owed: "the worker still has F2 to fix" };
  const lists = [owing(), owing({ stamp: "cd34" }), owing({ button })];

  const presses = [...lists, finishList()].map(press);

  assert.deepEqual(presses, ["anyway", "arm", "arm", "go"]);
});

test("finishStep sends fixes in one press, whatever the worker still has", () => {
  const fixes = finishList({
    button: { approves: false, label: "Send 1 fix" },
  });

  assert.deepEqual(finishStep(fixes, owing(), null, 5), {
    label: "Send 1 fix",
    press: "go",
    why: null,
  });
});

test("finishControl gives the status in the button's place, and the accent only when finishing is all that's left", () => {
  const status = "Sent · waiting for round 3";
  const settled = [thread("F1", { group: "settled" })];
  const control = (threads, extra = {}) =>
    finishControl({ ...diff([], threads), ...extra });

  assert.deepEqual(control(settled), {
    status: null,
    label: "Finish review",
    next: true,
  });
  assert.equal(control([thread("F1")]).next, false);
  assert.equal(control(settled, { finish: owing() }).next, false);
  assert.equal(
    control(settled, { standing: { line: "", status } }).status,
    status,
  );
  assert.equal(control(settled, { standing: undefined }).status, null);
});

test("openArgs names the answer you read, so a newer one stays new", () => {
  assert.deepEqual(openArgs(where, "F1", 7), [
    ...on("open"),
    ...["F1", "--answer", "7"],
  ]);
});

test("lastAnswer is 0 in a thread with no answer, and with no thread", () => {
  const said = [turn("you", "asked", "why?", 7)];

  assert.equal(lastAnswer(thread("F1", { said })), 0);
  assert.equal(lastAnswer(null), 0);
});

test("leftOver takes a question that went off the front of the box", () => {
  const ask = { kind: "ask", id: "F1" };
  const comment = { kind: "comment" };
  const left = (mode, name, sent, now) => leftOver(mode, name, sent, now, "{}");

  assert.deepEqual(left(ask, "ask", "Why X?\n", "Why X? And Y?"), {
    ...{ mode: ask, text: "And Y?", notice: null },
  });
  assert.deepEqual(left(comment, "ask", "Why X?", "Why X? And Y?"), {
    ...{ mode: comment, text: "And Y?", notice: null },
  });
  // An empty box asks for an explanation, so what's typed since is all new.
  assert.equal(left(ask, "ask", "", "And Y?").text, "And Y?");
});

test("leftOver keeps all of a question changed elsewhere, and says what it includes", () => {
  const ask = { kind: "ask", id: "F1" };

  assert.deepEqual(
    leftOver(ask, "ask", "Why X?", "Also: Why X? And Y?", "{}"),
    {
      mode: ask,
      text: "Also: Why X? And Y?",
      notice: "What's in the box includes what was sent",
    },
  );
});

test("leftOver goes on as an edit of the comment that was recorded", () => {
  const comment = { kind: "comment" };
  const left = (stdout) =>
    leftOver(comment, "fix", "Name it", "Name it total", stdout);

  assert.deepEqual(left('{"id":"C3"}'), {
    mode: { kind: "edit", id: "C3" },
    text: "Name it total",
    notice: "Saved, without what you typed since",
  });
  // With no id to edit, the box says that it holds what went.
  for (const stdout of ["{}", "not JSON"])
    assert.deepEqual(left(stdout), {
      mode: comment,
      text: "Name it total",
      notice: "What's in the box includes what was sent",
    });
});

test("leftOver keeps all the text of what the next send replaces", () => {
  for (const kind of ["edit", "note", "kind"])
    assert.deepEqual(leftOver({ kind, id: "C3" }, "save", "a", "a b", "{}"), {
      mode: { kind, id: "C3" },
      text: "a b",
      notice: "Saved, without what you typed since",
    });
});

test("leftOver is null when only spaces or line breaks are left", () => {
  const left = (kind, sent, now) =>
    leftOver({ kind, id: "F1" }, "ask", sent, now, '{"id":"C3"}');

  for (const kind of ["ask", "comment", "edit"]) {
    assert.equal(left(kind, "Why X?", "Why X?"), null);
    assert.equal(left(kind, "Why X?", "Why X? \n\n"), null);
    assert.equal(left(kind, "Why X?", " \n"), null);
  }
});

test("footText shows the pane's own message, then the settings' error, then the round's notes", () => {
  const diff = {
    settings_error: "couldn't read the settings",
    held_back_note: "1 new file is held back.",
    merged_note: "The branch merged main.",
  };
  const read = { ...diff, settings_error: null };

  assert.equal(footText("Saved", diff), "Saved");
  assert.equal(footText(null, diff), "couldn't read the settings");
  assert.equal(
    footText(null, read),
    "1 new file is held back. The branch merged main.",
  );
  assert.equal(
    footText(null, { ...read, held_back_note: null }),
    "The branch merged main.",
  );
  assert.equal(
    footText(null, { ...read, merged_note: null }),
    "1 new file is held back.",
  );
  assert.equal(
    footText(null, {
      settings_error: null,
      held_back_note: null,
      merged_note: null,
    }),
    null,
  );
  assert.equal(footText(null, null), null);
});

test("afterSend closes only the box that was sent, once nothing is left in it", () => {
  const nothing = { close: false, sendError: null, notice: null };
  const left = { notice: "includes" };

  assert.deepEqual(afterSend({ same: true }, null), {
    ...nothing,
    close: true,
  });
  assert.deepEqual(afterSend({ same: false }, null), nothing);
  assert.deepEqual(afterSend({ same: true, left, says: "Asked" }, null), {
    ...nothing,
    notice: "Asked · includes",
  });
  // The box that's open is another, so nothing is said of what's in it.
  assert.deepEqual(afterSend({ same: false, left, says: "Asked" }, null), {
    ...nothing,
    notice: "Asked",
  });
});

test("afterSend says an error in the box it's about, or at the foot when that has gone", () => {
  const nothing = { close: false, sendError: null, notice: null };

  assert.deepEqual(afterSend({ same: true }, "no"), {
    ...nothing,
    sendError: "no",
  });
  assert.deepEqual(afterSend({ same: false }, "no"), {
    ...nothing,
    notice: "no",
  });
});

test("writesIn finds the composer open in a thread, so removing a comment closes its own", () => {
  const after = (/** @type {any} */ mode, /** @type {string | null} */ error) =>
    afterSend({ same: writesIn(mode, "C1") }, error);
  const edit = { kind: "edit", id: "C1" };

  assert.equal(after(edit, null).close, true);
  assert.equal(after({ kind: "edit", id: "C10" }, null).close, false);
  assert.equal(after({ kind: "comment" }, null).close, false);
  assert.equal(after(null, null).close, false);
  assert.deepEqual(after(edit, "no"), {
    close: false,
    sendError: "no",
    notice: null,
  });
});

test("withoutThread forgets a removed comment's box and folds, and no other's", () => {
  const fold = (/** @type {string} */ id) => `code|${noteKey("a.rs", id)}`;
  const others = { C10: true, [fold("C10")]: true };

  const left = withoutThread({ C1: true, [fold("C1")]: true, ...others }, "C1");

  assert.deepEqual(left, others);
});

test("composerArgs sends each kind of text with the command it's for", () => {
  const thread = {
    ...decided("leave", { note: "old", kind: "names" }),
    said: [turn("worker", "answered", "a", 9)],
  };
  const place = placeOfFile("src/a.rs");
  const sends = (mode, name, body, over = {}) =>
    composerArgs(where, mode, name, body, { round: 2, place, thread, ...over });
  const inF1 = (kind) => ({ kind, id: "F1" });
  const place2 = ["--round", "2", "--file=src/a.rs"];

  assert.deepEqual(sends({ kind: "comment" }, "save", "x"), [
    ...on("comment"),
    ...[...place2, "--body=x"],
  ]);
  assert.deepEqual(sends({ kind: "comment" }, "leave", "x"), [
    ...on("comment"),
    ...[...place2, "--leave", "--body=x"],
  ]);
  assert.deepEqual(sends({ kind: "comment" }, "ask", " "), [
    ...on("ask"),
    ...place2,
  ]);
  assert.deepEqual(sends(inF1("ask"), "ask", ""), [
    ...on("ask"),
    ...["--on", "F1", "--answer", "9"],
  ]);
  assert.deepEqual(sends(inF1("edit"), "save", "x"), [
    ...on("comment"),
    ...["--edit", "F1", "--body=x"],
  ]);
  // The note and the kind each keep the other.
  assert.deepEqual(sends(inF1("note"), "save", "new").slice(-5), [
    ...["--leave", "--answer", "9", "--note=new", "--kind=names"],
  ]);
  assert.deepEqual(sends(inF1("kind"), "save", "tests").slice(-5), [
    ...["--leave", "--answer", "9", "--note=old", "--kind=tests"],
  ]);
});

test("composerArgs is null when a button needs words, a place, or a decision", () => {
  const at = { round: 2, place: placeOfFile(null), thread: thread("F1") };
  const sends = (mode, name, over = {}) =>
    composerArgs(where, mode, name, " ", { ...at, ...over });

  assert.equal(sends({ kind: "comment" }, "save"), null);
  assert.equal(sends({ kind: "comment" }, "ask"), null);
  assert.equal(sends({ kind: "comment" }, "ask", { place: null }), null);
  assert.equal(sends({ kind: "edit", id: "C1" }, "save"), null);
  assert.equal(sends({ kind: "note", id: "F1" }, "save"), null);
  assert.equal(
    sends({ kind: "kind", id: "F1" }, "save", { thread: null }),
    null,
  );
});

test("composerButtons offers all three actions on a comment, and one elsewhere", () => {
  const labels = (mode, suggest) =>
    composerButtons(mode, suggest).map((button) => button.label);

  assert.deepEqual(labels({ kind: "comment" }, true), [
    ...["Fix it", "Leave it", "Ask", "± Suggest a change", "Cancel"],
  ]);
  assert.deepEqual(
    ["edit", "ask", "note", "kind"].map(
      (kind) => labels({ kind, id: "F1" })[0],
    ),
    ["Save comment", "Ask", "Save note", "Save"],
  );
  assert.deepEqual(labels({ kind: "ask", id: "F1" }, false), ["Ask", "Cancel"]);
});

test("composerLabel says what the text is for", () => {
  const label = (kind) =>
    composerLabel({ kind, id: "C1" }, "Comment on src/a.rs:2");

  assert.equal(label("comment"), "Comment on src/a.rs:2");
  assert.equal(label("edit"), "Edit C1 on src/a.rs:2");
  assert.match(label("ask"), /^Ask in C1 · an empty box asks/);
  assert.match(label("note"), /^Your note on C1/);
  assert.match(label("kind"), /^The kind of finding not to raise again/);
});

test("buttonAt finds the button under the pointer, and none in a gap or beside them", () => {
  const buttons = [
    { name: "add", width: 100 },
    { name: "cancel", width: 50 },
  ];
  const at = (x) => buttonAt(buttons, x, 40)?.name ?? null;

  assert.equal(BUTTON_GAP, 8);
  assert.deepEqual(
    [at(40), at(139), at(148), at(197)],
    [...["add", "add", "cancel", "cancel"]],
  );
  assert.deepEqual(
    [at(39), at(140), at(147), at(198), at(null)],
    [...[null, null, null, null, null]],
  );
});

test("chipsOf gives a finding's severity and verdict, and what the thread waits for", () => {
  const chips = (thread) =>
    chipsOf(diff(), thread).map(({ text, colour }) => `${text}:${colour}`);
  const note = thread(
    "F1",
    { state: "a note, which nobody can check" },
    { severity: "note" },
    { verdict: "unverified" },
  );

  assert.deepEqual(chips(thread("F1")), ["must:blocked", "confirmed:muted"]);
  assert.deepEqual(chips(note), [
    "note:muted",
    "not verified:muted",
    "a note, which nobody can check:foreground",
  ]);
  assert.deepEqual(chips(decided("leave")).at(-1), "Leave it:accent");
  assert.deepEqual(chips(comment("C1", {}, { action: "leave" })), [
    "Leave it:accent",
  ]);
  assert.deepEqual(
    chips(thread("F1", { group: "settled", state: "fixed", round: 1 })).slice(
      2,
    ),
    ["fixed:muted", "round 1:muted"],
  );
});

test("chipsOf says a verdict once when the thread's state is the same words", () => {
  const unread = thread(
    "F1",
    { state: "not verified" },
    {},
    { verdict: "unverified" },
  );

  const texts = chipsOf(diff(), unread).map((chip) => chip.text);

  assert.deepEqual(texts, ["must", "not verified"]);
});

test("boxOf says what each kind of reply did in plain words", () => {
  const label = (/** @type {string} */ did) =>
    boxOf(thread("F1", { said: [turn("worker", did, "so", 1)] })).parts[1]
      .label;

  assert.deepEqual(
    ["fixed", "wontfix", "answered", "will-change", "later"].map((name) =>
      label(`replied \`${name}\``),
    ),
    [
      "The worker fixed it",
      "The worker won't fix it",
      "The worker answered",
      "The worker suggests a change",
      "The worker replied later",
    ],
  );
  assert.equal(
    label("replied `fixed` in abc1234"),
    "The worker fixed it in abc1234",
  );
});

test("boxOf shows the claim, the last two things said, and the suggestion, and folds the rest", () => {
  const f1 = thread(
    "F1",
    {
      suggests: "return an error",
      said: [
        turn("engineer", "asked", "why?", 1),
        turn("worker", "replied `answered`", "for speed", 2),
        turn("engineer", "asked", "and now?", 3),
        turn("worker", "replied `will-change`", "return an error", 4),
      ],
    },
    { evidence: "src/b.rs:4", instances: ["src/c.rs:1"] },
    {
      merged: ["F2"],
      votes: [
        { real: true, pre_existing: false, reason: "no caller checks" },
        { real: true, pre_existing: true, reason: "it was there" },
        { real: false, pre_existing: false, reason: "main checks" },
      ],
    },
  );

  const { parts, folds } = boxOf(f1);

  const said = (parts) => parts.map(({ label, text }) => `${label}: ${text}`);
  assert.deepEqual(said(parts), [
    "The standards reviewer · src/a.rs:2: two is never read",
    "The worker answered: for speed",
    "You asked: and now?",
    "The worker suggests: return an error",
  ]);
  assert.deepEqual(
    folds.map((fold) => [fold.label, said(fold.parts)]),
    [
      [
        "Fails when, and evidence",
        [
          "Fails when: a caller that passes two gets nothing",
          "Evidence: src/b.rs:4",
          "Also at: src/c.rs:1",
          "Stands for: F2",
          "The code it's on: two",
        ],
      ],
      [
        "Verifier: confirmed",
        [
          "Real: no caller checks",
          "Real, and there before the change: it was there",
          "Not real: main checks",
        ],
      ],
      ["Earlier in this thread · 1", ["You asked: why?"]],
    ],
  );
});

test("boxOf shows why a verifier couldn't tell in sight, and the other votes in a fold", () => {
  const votes = [
    { unsure: true, real: false, reason: "run it in fish" },
    { unsure: false, real: true, reason: "traced it" },
  ];
  const state = { state: "can't tell" };
  const unsettled = thread("F1", state, {}, { verdict: "cant-tell", votes });
  const confirmed = thread("F1", {}, {}, { votes });
  const verifier = (shown) =>
    boxOf(shown).folds.find((fold) => fold.name === "verifier");

  assert.deepEqual(
    chipsOf(diff(), unsettled).map((chip) => chip.text),
    ["must", "can't tell"],
  );
  assert.deepEqual(boxOf(unsettled).parts[1], {
    label: "A verifier couldn't tell",
    text: "run it in fish",
  });
  assert.equal(verifier(unsettled)?.label, "Verifier: can't tell");
  assert.deepEqual(verifier(unsettled)?.parts, [
    { label: "Real", text: "traced it" },
  ]);
  assert.equal(boxOf(confirmed).parts.length, 1);
  assert.deepEqual(
    verifier(confirmed)?.parts.map((part) => part.label),
    ["Can't tell", "Real"],
  );
});

test("boxOf shows what you add to a decision, and folds one that went", () => {
  const chose = turn("engineer", "chose `Fix it`", "", 9);
  const waits = decided("fix", { note: "and its test" });
  const went = decided("fix", { sent: "S1" });
  waits.said = [chose];
  went.said = [chose];

  const adds = boxOf(waits);
  const earlier = boxOf(went);

  assert.deepEqual(adds.parts.at(-1), {
    label: "You add",
    text: "and its test",
  });
  assert.deepEqual(
    adds.folds.map((fold) => fold.name),
    ["evidence"],
  );
  assert.equal(earlier.parts.length, 1);
  assert.deepEqual(earlier.folds.at(-1), {
    name: "earlier",
    label: "Earlier in this thread · 1",
    parts: [{ label: "You chose Fix it", text: "With no note" }],
  });
});

// F1 with a decision the drover recorded, which it passed on or left for you to send.
const relayed = (/** @type {boolean} */ passed_on, extra = {}) => ({
  ...decided("fix", {
    note: "y, fix F1",
    relayed: { round: 2, passed_on },
    ...extra,
  }),
  group: passed_on ? "waiting" : "sending",
  state: passed_on
    ? "the worker has it to fix"
    : "sent when you finish the review",
  said: [
    turn(
      "drover",
      `recorded \`Fix it\`${passed_on ? " and passed it on" : ""}`,
      "y, fix F1",
      9,
    ),
  ],
});

test("boxOf shows what the drover recorded as its quote of you, and not as what you add", () => {
  const waits = boxOf(relayed(false));
  const passed = boxOf(relayed(true));

  assert.deepEqual(waits.parts.slice(1), [
    {
      label: "The drover recorded Fix it, quoting you",
      text: "y, fix F1",
      typed: true,
    },
  ]);
  assert.deepEqual(passed.parts.slice(1), [
    {
      label: "The drover recorded Fix it and passed it on, quoting you",
      text: "y, fix F1",
      typed: true,
    },
  ]);
});

test("detailRows draws the drover's quote as it was given", () => {
  const text = "- **y** [fix](https://example.com) `F1`";
  const quoted = relayed(true);
  quoted.said[0].body = text;

  const [, words] = detailRows(boxOf(quoted).parts, 800);

  assert.deepEqual(words.rows, [text]);
  assert.equal(words.said, undefined);
});

test("a decision the drover passed on has nothing left to send or undo", () => {
  const passed = relayed(true);
  const names = (it) => threadButtons(it).map(({ name }) => name);

  assert.equal(waitingDecision(passed), null);
  assert.deepEqual(names(passed), ["fix", "leave", "ask"]);
  assert.deepEqual(names(relayed(false)), [
    "fix",
    "leave",
    "ask",
    "edit",
    "undo",
  ]);
  assert.equal(standsAt(passed), "");
  assert.equal(rail(diff([], [passed]))[0].rows[0].right, "to fix");
});

test("a decision the drover recorded says so wherever it waits", () => {
  const waits = relayed(false);

  assert.equal(
    standsAt(waits),
    "Recorded by the drover · sent when you finish the review",
  );
  assert.equal(rail(diff([], [waits]))[0].rows[0].right, "Fix it · drover");
  assert.equal(
    chipsOf(diff([], [waits]), waits).at(-1)?.text,
    "Fix it · drover",
  );
});

test("a decision you make in place of the drover's doesn't take on its quote", () => {
  const at = { round: 2, place: null, thread: relayed(false) };
  const where = { machine: null, space: "sp1", folder: "/work" };

  const kind = composerArgs(
    where,
    { kind: "kind", id: "F1" },
    "save",
    "naming",
    at,
  );

  assert.equal(ownNote(relayed(false)), null);
  assert.equal(ownNote(decided("fix", { note: "mine" })), "mine");
  assert.match(kind?.join(" ") ?? "", /naming/);
  assert.equal(kind?.join(" ").includes("y, fix F1"), false);
});

test("headline is heelr's line, and its tooltip says what came after the last round", () => {
  const since = (/** @type {string} */ work, /** @type {string[]} */ fixed) =>
    headline({ ...diff([], []), after: { round: 6, work, fixed } })
      .tooltip.split(" · ")
      .at(-1);

  assert.equal(since("1 commit", []), "since round 6: 1 commit");
  assert.deepEqual(
    headline({
      ...diff([], []),
      read_by: ["security"],
      after: { round: 6, work: "1 commit", fixed: [] },
    }),
    {
      line: "1 for you to decide",
      steady: "1 for you to decide",
      tooltip:
        "1 for you to decide · 0 files · since round 6: 1 commit · read by security",
    },
  );
  assert.equal(
    since("no change", ["F5"]),
    "since round 6: no change, and the worker says it fixed F5",
  );
  assert.equal(
    since("2 commits", ["F5", "F6", "C1"]),
    "since round 6: 2 commits, and the worker says it fixed F5, F6, and C1",
  );
});

test("boxOf draws a suggestion of yours as code, and the code it's on in a fold", () => {
  const claim = `use this\n${fenced("let two = 2;")}\nor that\n${fenced("two")}`;

  const { parts, folds } = boxOf(comment("C1", { claim }));

  assert.deepEqual(
    parts.map(({ label, text, code }) => [label, text, code]),
    [
      ["You · src/a.rs:2", "use this", undefined],
      ["You suggest", "let two = 2;", "added"],
      ["And say", "or that", undefined],
      ["You suggest", "two", "added"],
    ],
  );
  assert.deepEqual(
    folds.map((fold) => fold.label),
    ["The code it's on"],
  );
  assert.equal(folds[0].parts[0].language, "rust");
});

test("boxOf says where a thread is on a range, the base, a file, and the overview", () => {
  const at = (extra) => boxOf(comment("C1", extra)).parts[0].label;

  assert.equal(
    at({ end_line: 4, side: "old" }),
    "You · src/a.rs:2 to 4 in the base",
  );
  assert.equal(at({ line: null, end_line: null }), "You · src/a.rs");
  assert.equal(at({ file: null, line: null }), "You · overview");
});

test("boxOf names the commit a comment's old line is counted in after a merge", () => {
  const thread = comment("C1", { side: "old" });
  thread.comment = { ...thread.comment, old_commit: "5cf886d65c0123456789" };

  assert.equal(boxOf(thread).parts[0].label, "You · src/a.rs:2 in 5cf886d65c");
});

test("placeFor is the place the composer reopens a comment of yours on", () => {
  const range = comment("C1", { line: 2, end_line: 4, side: "old" });

  assert.deepEqual(placeFor(range), {
    file: "src/a.rs",
    line: 2,
    end: 4,
    old: true,
  });
});

test("summaryOf puts what a thread says on one line, with what it suggests", () => {
  const claim = `use\n  this\n${fenced("let two = 2;\nnext")}`;

  assert.equal(
    summaryOf(thread("C1", { claim })),
    "use this suggests: let two = 2;",
  );
  assert.equal(
    summaryOf(
      thread("C1", {
        claim: "**Fails:** on `x`,\nsee [it](https://example.com)",
      }),
    ),
    "Fails: on x, see it",
  );
});

test("threadButtons offers the three actions, and ticks the one that waits to be sent", () => {
  const labels = (thread) =>
    threadButtons(thread).map(({ label, key, on }) => [label, key, on]);

  assert.deepEqual(labels(thread("F1")), [
    ["Fix it", "f", false],
    ["Leave it", "l", false],
    ["Ask", "a", false],
  ]);
  assert.deepEqual(labels(decided("fix")), [
    ["✓ Fix it", "f", true],
    ["Leave it", "l", false],
    ["Ask", "a", false],
    ["Edit note", "e", false],
    ["Undo", "u", false],
  ]);
  assert.equal(threadButtons(decided("fix", { sent: "S1" })).length, 3);
});

test("threadButtons changes or removes a comment of yours, and asks again before it's gone", () => {
  const labels = (removing) =>
    threadButtons(comment("C1"), removing).map((button) => button.label);

  assert.deepEqual(labels(), ["Edit", "Remove"]);
  assert.deepEqual(labels(true), ["Edit", "Remove C1 for good"]);
  assert.ok(isMine(comment("C1")));
  assert.ok(!isMine(decided("fix")));
});

test("letterOf finds the letter that presses a button, and none for any other key", () => {
  assert.deepEqual(letterOf("✓ Fix it", "f"), ["✓ ", "F", "ix it"]);
  assert.equal(letterOf("Close", "Esc"), null);
  assert.equal(letterOf("Cancel"), null);
  assert.equal(letterOf("Description", "b"), null);
  assert.equal(letterOf("‹"), null);
});

test("threadButtons gives each button its label's first letter, and no letter twice", () => {
  const rows = [
    threadButtons(thread("F1")),
    threadButtons(decided("fix")),
    threadButtons(comment("C1")),
    threadButtons(comment("C1"), true),
  ];

  for (const row of rows) {
    const keys = row.map(({ key }) => key);
    const letters = row.map(({ label, key }) => letterOf(label, key)?.[1]);
    assert.deepEqual(
      keys,
      letters.map((letter) => letter?.toLowerCase()),
    );
    assert.equal(new Set(keys).size, keys.length);
    assert.deepEqual(
      row.map(({ name }) => name),
      keys.map((key) => keyAction(key, {})),
    );
  }
});

test("standsAt says when a decision goes, and nothing for one that waits for none", () => {
  assert.equal(standsAt(decided("fix")), "Sent when you finish the review");
  assert.equal(standsAt(thread("F1", { state: "answered" })), "");
});

test("kindRow offers the tick only under a decision to leave that hasn't gone", () => {
  assert.equal(kindRow(decided("fix")), null);
  assert.equal(kindRow(decided("leave", { sent: "S1" })), null);
  const mine = { ...decided("leave"), finding: null };
  assert.equal(kindRow(mine), null, "a thread you started");
  const shown = (extra) => {
    const row = kindRow(decided("leave", extra));
    return [row?.kind, row?.buttons.map(({ label }) => label)];
  };
  const label = "Don't raise this kind again in this run";
  assert.deepEqual(shown({ kind: null }), [null, [`☐ ${label}`]]);
  assert.deepEqual(shown({ kind: "names" }), ["names", [`☑ ${label}`, "Edit"]]);
});

test("tickArgs ticks a kind with the finding's own words, and takes the tick off", () => {
  const where = { space: "sp1", folder: "/work" };
  const off = decided("leave", { note: "too small", kind: null });
  const on = decided("leave", { note: "too small", kind: "names" });

  const ticks = tickArgs(where, off);
  const clears = tickArgs(where, on);

  assert.deepEqual(
    ticks,
    decideArgs(where, off, "leave", {
      note: "too small",
      kind: summaryOf(off),
    }),
  );
  assert.ok(ticks.some((arg) => arg.includes(summaryOf(off))));
  assert.deepEqual(
    clears,
    decideArgs(where, on, "leave", { note: "too small" }),
  );
});

test("wrapped starts a row for what the last has no room for, and loses nothing", () => {
  const things = [60, 70, 40, 200, 30].map((width) => ({ width }));
  const widths = (room, gap) =>
    wrapped(things, room, gap).map((row) => row.map(({ width }) => width));

  assert.deepEqual(widths(138), [[60, 70], [40], [200], [30]]);
  assert.deepEqual(widths(137), [[60], [70, 40], [200], [30]]);
  assert.deepEqual(widths(182, 6), [[60, 70, 40], [200], [30]]);
  assert.deepEqual(widths(1000), [[60, 70, 40, 200, 30]]);
  assert.deepEqual(wrapped([], 100), []);
});

test("a decided finding's buttons and a comment's all fit a narrow box", () => {
  const room = 285;
  const rows = [
    wrapped(threadButtons(decided("leave")), room),
    wrapped(composerButtons({ kind: "comment" }, true), room),
    wrapped(chipsOf(diff(), decided("leave")), room - 40, 6),
  ];

  for (const row of rows.flat()) {
    const wide = row.reduce((sum, { width }) => sum + width, 0);
    assert.ok(wide + BUTTON_GAP * (row.length - 1) <= room, `${wide}`);
  }
  assert.equal(rows[0].length, 2);
  assert.equal(rows[1].length, 2);
});

test("rail groups the threads by what each waits for, and leaves out an empty group", () => {
  const threads = [
    thread("F1", { unopened: true }),
    thread("F2", {}, { severity: "note" }),
    thread("F3", { group: "waiting" }),
    comment("C1"),
    comment("C2", { group: "waiting", asking: true }),
    thread("F4", { round: 1 }),
    thread("F5", { group: "marked", state: "the worker marked it fixed" }),
  ];

  const groups = rail(diff([changed], threads));

  assert.deepEqual(
    groups.map(({ title, rows }) => [
      title,
      rows.map((row) => `${row.id} ${row.colour} ${row.right} ${row.path}`),
    ]),
    [
      [
        "To decide",
        [
          "F1 blocked new answer src/a.rs",
          "F2 foreground  src/a.rs",
          "F4 blocked  null",
        ],
      ],
      ["Marked fixed by the worker", ["F5 foreground  src/a.rs"]],
      ["In your review", ["C1 accent Fix it src/a.rs"]],
      [
        "Waiting for an answer",
        ["F3 working to fix src/a.rs", "C2 working asked src/a.rs"],
      ],
    ],
  );
});

test("lines puts each thread under the row heelr placed it on", () => {
  const items = lines(diff(), "src/a.rs");

  assert.deepEqual(items.at(-1), {
    key: "thread-F1",
    kind: "thread",
    id: "F1",
  });
  assert.equal(items.length, 5);
});

test("outside lists the threads on no row, on their file's page or the overview", () => {
  const renamed = { ...changed, old_path: "src/old.rs" };
  const threads = [
    thread("F1"),
    comment("C1", { line: null }),
    comment("C2", { file: null, line: null }),
    comment("C3", { file: "src/old.rs" }),
    thread("F2", { file: "src/untouched.rs" }),
    thread("F3", { round: 1 }),
  ];
  const on = (path) =>
    outside(diff([renamed], threads), path).map((item) => item.id);

  assert.deepEqual(on("src/a.rs"), ["C1", "C3"]);
  assert.deepEqual(on(null), ["C2", "F2", "F3"]);
});

test("filePage puts a file's own threads first, and says when the overview has none", () => {
  const own = diff([changed], [thread("F1"), comment("C1", { line: null })]);

  assert.equal(filePage(own, "src/a.rs", view())[0].key, "thread-C1");
  assert.deepEqual(filePage(own, null, view()), [
    {
      key: "message",
      kind: "message",
      text: "No comments yet",
      path: "",
    },
  ]);
  const rounds = [
    { n: 1, fixed: 1, no_fix: 1 },
    { n: 2, fixed: 0, no_fix: 0 },
    { n: 3, fixed: 0, no_fix: 1 },
    { n: 4, fixed: 2, no_fix: 0 },
  ];
  const later = { ...diff([changed], []), round: 4, rounds };
  const said = filePage(later, null, view());
  assert.deepEqual(
    said.map((item) => item.text),
    [
      "Nothing is open on the overview",
      "Settled: 2 in round 1 and 1 in round 3",
      "To see them, choose the round above, or press o",
    ],
  );
  assert.equal(new Set(said.map((item) => item.key)).size, 3);
});

test("noteKey is the key of the row a page draws for a thread", () => {
  const [item] = outside(diff([], [comment("C1", { file: null })]), null);

  assert.equal(noteKey(null, "C1"), `${item.kind}||${item.key}`);
  assert.equal(noteKey("src/a.rs", "F1"), "thread|src/a.rs|thread-F1");
});

test("capShowing raises the rows a page draws until a thread past them is one of them", () => {
  const long = (at) => {
    const rows = Array.from({ length: 2000 }, (_, n) =>
      row("added", null, n + 1, "x", n + 1 === at ? ["F1"] : undefined),
    );
    return diff([file("src/a.rs", rows, { status: "added" })]);
  };
  const cap = (at, caps = {}) =>
    capShowing(long(at), "src/a.rs", view({ caps }), "F1");

  assert.equal(cap(10), null);
  assert.equal(cap(400), 1400);
  assert.equal(cap(401), 1400);
  assert.equal(cap(1500), 2400);
  assert.equal(cap(1500, { "src/a.rs": 1600 }), null);
  assert.equal(capShowing(long(10), "src/a.rs", view(), "F9"), null);
});

test("fileRows splits a path and counts its lines and the threads that aren't over", () => {
  const threads = [
    thread("F1"),
    comment("C1"),
    thread("F2", { group: "settled" }),
  ];

  assert.deepEqual(fileRows(diff([changed], threads)), [
    {
      path: "src/a.rs",
      folder: "src/",
      name: "a.rs",
      mark: "M",
      added: 1,
      deleted: 1,
      threads: 2,
    },
  ]);
});

test("finishRows offers to take back what goes, and to open or leave what doesn't", () => {
  const item = (id, note = null, relayed = false) => ({
    id,
    what: "",
    claim: "",
    place: "",
    note,
    relayed,
  });
  const list = finishList();
  list.groups[0].items = [
    item("F1", "y, fix F1", true),
    item("C1", "and this"),
  ];
  list.groups[1].items = [item("F2"), item("C2"), item("F9"), item("F3")];
  list.groups[1].items[0].claim = "**Fails:** on `x`";
  const threads = [
    decided("fix"),
    comment("C1"),
    thread("F2"),
    comment("C2", { group: "waiting" }),
    thread("F3", { group: "marked" }),
  ];

  const [goes, stays] = finishRows(diff([changed], threads), list);
  const [none, nothing] = finishRows(diff(), finishList());

  const buttons = (group) =>
    group.items.map((it) => it.buttons.map((button) => button.label).join());
  assert.deepEqual(buttons(goes), ["Undo", "Remove"]);
  assert.deepEqual(
    [...goes.items, stays.items[0]].map((it) => it.adds),
    ["The drover quotes you: y, fix F1", "You add: and this", null],
  );
  assert.deepEqual(buttons(stays), [
    ...["Leave it,Open", "Open", "", "Leave it,Open"],
  ]);
  assert.equal(stays.items[0].claim, "Fails: on x");
  const label = (finish) => finishControl({ ...diff(), finish }).label;
  assert.equal(label(list), "Finish review · 2");
  assert.equal(label(finishList()), "Finish review");
  assert.equal(none.empty, "No fix, and nothing to leave as it is");
  assert.equal(nothing.empty, "Nothing is left out");
});

const sent = (extra = {}) => ({
  run: "fix-anchors",
  address: "t3",
  reached: "live",
  line_sent: true,
  reason: null,
  ...extra,
});

test("finishRows calls the overview by the pane's name for it", () => {
  const item = (id, place) => ({ id, what: "", claim: "", place, note: null });
  const list = finishList();
  list.groups[0].items = [item("C1", "the round"), item("C2", "src/a.rs:2")];
  const threads = [comment("C1", { file: null, line: null }), comment("C2")];

  const [goes] = finishRows(diff([changed], threads), list);

  assert.deepEqual(
    goes.items.map((it) => it.place),
    ["overview", "src/a.rs:2"],
  );
});

test("askedNote says who was sent a question, and nothing for another command", () => {
  const note = (extra) =>
    askedNote(JSON.stringify({ id: "C3", sent: sent(extra) }));

  assert.equal(note(), "Asked in C3 · sent to run fix-anchors");
  assert.match(note({ reached: "resumed" }), /started again with the session/);
  assert.match(
    note({ line_sent: false }),
    /its line wasn't sent: hc gave no reason$/,
  );
  assert.equal(askedNote('{"on":"F1"}'), null);
  assert.equal(askedNote("not JSON"), null);
});

// What the line under the header says of S1, which asked for a fix of F1 at 9.
const receiptOf = (extra = {}, over = {}) => {
  const printed = JSON.stringify({
    id: "S1",
    round: 2,
    at: 9,
    finish: "send",
    comments: [],
    decisions: ["F1"],
    worktree: "work",
    path: "/s/S1.md",
    sent: null,
    waits: null,
    ...extra,
  });
  const review = { space: "sp1", worktree: "work", round: 2 };
  return receiptLine(receipt(printed, review), { ...diff(), ...over });
};

test("receiptLine says where the review went, and what happens next", () => {
  const live = receiptOf({ sent: sent() });
  const fresh = receiptOf({ sent: sent({ reached: "fresh" }) });
  const lost = receiptOf({
    sent: sent({ line_sent: false, reason: "it's shut" }),
  });
  const approved = receiptOf({
    finish: "approve",
    decisions: [],
    sent: sent(),
  });

  assert.deepEqual(live, {
    said: "Sent submission S1 to fix-anchors (t3) · it makes the fixes and delivers again",
    did: "S1 asked for fixes on round 2, with F1",
  });
  assert.match(fresh.said, /started again with a new session · it makes/);
  assert.match(lost.said, /its line didn't reach the worker: it's shut$/);
  assert.match(approved.said, /it changes nothing$/);
  assert.equal(approved.did, "S1 approved round 2");
});

test("receiptLine says what a review for no worker, or for nobody, came to", () => {
  assert.match(receiptOf().said, /no run was delivered in work/);
  assert.match(receiptOf({ path: null }).said, /nothing for a worker to read/);
});

test("receiptLine follows a review that waits for a blocked worker", () => {
  const waits = { run: "fix-anchors", address: "t3", watched: true };
  const became = (each) =>
    receiptOf({ waits }, { waited: [{ submission: "S1", ...each }] }).said;

  assert.match(receiptOf({ waits }).said, /the watcher sends it once/);
  assert.match(
    receiptOf({ waits: { ...waits, watched: false } }).said,
    /no watcher to send it later$/,
  );
  assert.match(became({ sent: sent(), ended: null }), /^Sent submission S1/);
  assert.match(
    became({ sent: null, ended: "fix-anchors" }),
    /went to nobody · run fix-anchors ended/,
  );
  assert.match(became({ sent: null, ended: null }), /run fix-anchors ended/);
  const still = {
    waiting: ["S1"],
    waited: [{ submission: "S1", sent: sent() }],
  };
  assert.match(receiptOf({ waits }, still).said, /waits for/);
});

test("receiptLine goes once it's answered, a later round opens, or another review shows", () => {
  const said = [turn("worker", "replied `fixed`", "done", 10)];
  const answered = (id, at) =>
    receiptOf({}, { threads: [thread(id, { said: [{ ...said[0], at }] })] });

  assert.equal(answered("F1", 10), null);
  assert.notEqual(answered("F1", 8), null);
  assert.notEqual(answered("F2", 10), null);
  assert.equal(receiptOf({}, { round: 3 }), null);
  assert.equal(receiptOf({}, { worktree: "other" }), null);
  assert.equal(receiptOf({}, { space: "sp2" }), null);
});

test("receiptLine goes once the answer is on a finding another now stands for", () => {
  const said = [turn("worker", "replied `fixed`", "done", 10)];
  const joined = thread("F2", { said }, {}, { merged: ["F1"] });

  assert.equal(receiptOf({}, { threads: [joined] }), null);
});

test("receiptLine says a review went when heelr didn't say where", () => {
  const review = { space: "sp1", worktree: "work", round: 2 };
  const said = (stdout) => receiptLine(receipt(stdout, review), diff()).said;

  assert.match(said("not JSON"), /^Finished round 2/);
  assert.match(said("{}"), /^Finished round 2/);
});

test("lineFits says whether the header's other words leave the line room", () => {
  const line = "1 fixed since round 1 · nothing for you to decide";
  const fits = (wide, label = "Finish review") =>
    lineFits(line, ["alpha", label], wide);

  assert.equal(fits(683), true);
  assert.equal(fits(682), false);
  assert.equal(fits(683, "Sent · waiting for round 2"), false);
  assert.equal(fits(0), false);
});

test("receiptCloses once the worker has the submission, or there was nothing to send", () => {
  const review = { space: "sp1", worktree: "work", round: 2 };
  const closes = (result, over = {}) =>
    receiptCloses({ ...review, result }, { ...diff(), ...over });
  const sent = { run: "fix", address: "t3", line_sent: true };
  const waits = { id: "S1", sent: null, waits: { run: "fix" } };
  const waited = (sent) => ({ waited: [{ submission: "S1", sent }] });

  assert.equal(closes({ id: "S1", sent, waits: null }), true);
  assert.equal(closes({ id: "S1", sent: null, waits: null }), true);
  assert.equal(closes(waits, waited(sent)), true);
  assert.equal(closes(waits), false);
  assert.equal(closes(waits, { waited: undefined }), false);
  assert.equal(closes(waits, waited(null)), false);
  assert.equal(
    closes({ id: "S1", sent: { ...sent, line_sent: false } }),
    false,
  );
  assert.equal(closes(null), false);
});

test("headline's tooltip gives the files, and who has read the round", () => {
  const says = (extra) =>
    headline({ ...diff([changed]), standing: undefined, ...extra }).tooltip;

  assert.equal(says({}), "1 file");
  assert.equal(says({ files: [] }), "0 files");
  assert.equal(
    says({ reading: [], ended: ["security"] }),
    "1 file · the security reviewer ended before it finished",
  );
  assert.equal(
    says({ ended: ["security", "adversary"] }),
    "1 file · the security reviewer and the adversarial reviewer ended before they finished",
  );
  assert.equal(
    says({ read_by: ["security", "spec"], reading: ["standards"] }),
    "1 file · read by security and spec · the standards reviewer hasn't finished",
  );
  assert.equal(
    says({
      read_by: ["a", "b", "c"],
      reading: ["security", "adversary", "constructor"],
    }),
    "1 file · read by a, b, and c · the security reviewer, the adversarial reviewer, and the `constructor` reviewer haven't finished",
  );
});

test("keyAction gives each action on a thread its key", () => {
  assert.deepEqual(
    ["f", "l", "a", "e", "u", "r"].map((key) => keyAction(key, {})),
    ["fix", "leave", "ask", "edit", "undo", "remove"],
  );
  assert.equal(keyAction("f", { control: true }), null);
});

const code = (kind, key) => ({ key, kind, path: "a.rs" });
const said = (id) => ({
  key: `thread-${id}`,
  kind: "thread",
  id,
  path: "a.rs",
});
const sides = (items) =>
  pairRows(items).map((item) =>
    item.kind === "pair"
      ? [item.left?.key ?? null, item.right?.key ?? null]
      : item.key,
  );

test("pairRows puts a run's removed lines beside its added ones, and leaves the rest of the longer side alone", () => {
  const items = [
    code("context", "row-0"),
    code("removed", "row-1"),
    code("removed", "row-2"),
    code("added", "row-3"),
    code("added", "row-4"),
    code("added", "row-5"),
    code("context", "row-6"),
  ];

  const paired = sides(items);

  assert.deepEqual(paired, [
    ["row-0", "row-0"],
    ["row-1", "row-3"],
    ["row-2", "row-4"],
    [null, "row-5"],
    ["row-6", "row-6"],
  ]);
});

test("pairRows starts a change anew at a removed line that follows an added one", () => {
  const items = [code("added", "row-0"), code("removed", "row-1")];

  const paired = sides(items);

  assert.deepEqual(paired, [
    [null, "row-0"],
    ["row-1", null],
  ]);
});

test("pairRows puts what was said on either line under the row that holds it", () => {
  const items = [
    code("removed", "row-0"),
    said("C1"),
    code("removed", "row-1"),
    code("added", "row-2"),
    said("F1"),
    code("context", "row-3"),
    said("F2"),
  ];

  const paired = sides(items);

  assert.deepEqual(paired, [
    ["row-0", "row-2"],
    "thread-C1",
    "thread-F1",
    ["row-1", null],
    ["row-3", "row-3"],
    "thread-F2",
  ]);
});

test("pairRows ends a change at a gap, and keeps the gap", () => {
  const items = [
    code("removed", "row-0"),
    { key: "gap-4", kind: "gap", path: "a.rs" },
    code("added", "row-9"),
  ];

  const paired = sides(items);

  assert.deepEqual(paired, [["row-0", null], "gap-4", [null, "row-9"]]);
});

const markedIn = (text, spans) =>
  spans.map(([from, to]) => text.slice(from, to));
const words = (old, next) => {
  const { removed, added } = changedWords(old, next);
  return { removed: markedIn(old, removed), added: markedIn(next, added) };
};

const PLAIN = "Prints a label.";
const LONGER = "Prints a label, with a postcode when the address has one.";

test("changedWords marks the words added to a line, and nothing on the removed one", () => {
  const marked = words(PLAIN, LONGER);

  assert.deepEqual(marked, {
    removed: [],
    added: [", with a postcode when the address has one"],
  });
});

test("changedWords marks the words removed from a line, and nothing on the added one", () => {
  const marked = words(LONGER, PLAIN);

  assert.deepEqual(marked, {
    removed: [", with a postcode when the address has one"],
    added: [],
  });
});

test("changedWords marks a word changed in the middle of a line, on both", () => {
  const marked = words(
    "let code = self.postcode.clone();",
    "let code = self.address.clone();",
  );

  assert.deepEqual(marked, { removed: ["postcode"], added: ["address"] });
});

const LONG =
  "A parcel for a country with no postcodes prints its name, its street, and its town, and the sorter reads all three of them before it leaves.";

test("changedWords marks one small change in a long line, where it wraps to", () => {
  const next = LONG.replace("three", "four");

  const marked = words(LONG, next);
  const rows = markRuns(
    wrap(next, 40).map((text) => [{ text, kind: null }]),
    changedWords(LONG, next).added,
  );

  assert.deepEqual(marked, { removed: ["three"], added: ["four"] });
  assert.deepEqual(
    rows.map((row) => row.filter((run) => run.mark).map((run) => run.text)),
    [[], [], ["four"], []],
  );
});

test("changedWords marks each of two changes apart", () => {
  const marked = words("send(a, parcel, b)", "send(x, parcel, y)");

  assert.deepEqual(marked, { removed: ["a", "b"], added: ["x", "y"] });
});

test("changedWords marks nothing where the shorter line keeps under half of itself", () => {
  const marked = words("let price = x;", "let weight = grams.max(one);");

  assert.deepEqual(marked, { removed: [], added: [] });
});

test("changedWords marks nothing where most of a line would be marked", () => {
  const marked = words("}", "} else { return the_price_of(parcel, grams) }");

  assert.deepEqual(marked, { removed: [], added: [] });
});

test("changedWords marks nothing for a line that differs in its spaces alone", () => {
  const marked = words("    return price;", "        return price;");

  assert.deepEqual(marked, { removed: [], added: [] });
});

test("markRuns cuts a run at the start and the end of a changed span, and keeps its colour", () => {
  const rows = [[{ text: "let code", kind: "keyword" }]];

  const marked = markRuns(rows, [[4, 6]]);

  assert.deepEqual(marked, [
    [
      { text: "let ", kind: "keyword", mark: false },
      { text: "co", kind: "keyword", mark: true },
      { text: "de", kind: "keyword", mark: false },
    ],
  ]);
});

test("markRuns carries a span over two rows and two runs", () => {
  const rows = [[{ text: "ab", kind: null }], [{ text: "cd", kind: null }]];

  const marked = markRuns(rows, [[1, 3]]);

  assert.deepEqual(
    marked.map((row) => row.map((run) => [run.text, run.mark])),
    [
      [
        ["a", false],
        ["b", true],
      ],
      [
        ["c", true],
        ["d", false],
      ],
    ],
  );
});

test("markRuns gives the rows as they are with no span", () => {
  const rows = [[{ text: "ab", kind: null }]];

  const marked = markRuns(rows, []);

  assert.equal(marked, rows);
});

const line = (kind, key, text = key) => ({ key, kind, text, path: "a.rs" });

test("partners gives each line of a change the two texts, removed first", () => {
  const found = partners([
    line("removed", "row-0", "old"),
    line("removed", "row-1", "alone"),
    line("added", "row-2", "new"),
    line("context", "row-3", "same"),
  ]);

  const both = {
    removed: { key: "row-0", text: "old" },
    added: { key: "row-2", text: "new" },
  };
  assert.deepEqual(
    [...found],
    [
      ["row-0", both],
      ["row-2", both],
    ],
  );
});

test("nextLayout goes through unified, split, and auto, and starts again", () => {
  const after = ["unified", "split", "auto"].map(nextLayout);

  assert.deepEqual(after, ["split", "auto", "unified"]);
});

test("isSplit splits a changed file when the layout is split, and not when it's unified", () => {
  const splits = ["split", "unified"].map((layout) =>
    isSplit(layout, "modified", 100, 30, 9),
  );

  assert.deepEqual(splits, [true, false]);
});

test("isSplit keeps a new and a deleted file unified in any layout", () => {
  const splits = ["added", "deleted"].map((status) =>
    isSplit("split", status, 3000, 30, 9),
  );

  assert.deepEqual(splits, [false, false]);
});

test("isSplit for auto splits once each half holds 80 columns", () => {
  // 80 columns of 9 with a gutter of 30: 2 * (720 + 62 + 13).
  const splits = [1589, 1590].map((width) =>
    isSplit("auto", "modified", width, 30, 9),
  );

  assert.deepEqual(splits, [false, true]);
});

test("halfColumns takes the gutter, the sign, and the edges from half the page", () => {
  const columns = halfColumns(1590, 30, 9);

  assert.equal(columns, 80);
});

test("fullColumns takes both gutters, the sign, and the scrollbar from the page", () => {
  const columns = fullColumns(842, 30, 9);

  assert.equal(columns, 80);
});

test("letterWidth is the measured one at any size, and a wider guess for another font", () => {
  const letter = letterOfSample("Mono", 14, SAMPLE.length * 8.4);

  const widths = [
    letterWidth(letter, "Mono", 14),
    letterWidth(letter, "Mono", 20),
    letterWidth(letter, "Other", 20),
    letterWidth(null, "Mono", 20),
  ].map((width) => Number(width.toFixed(6)));

  assert.deepEqual(widths, [8.4, 12, 12.8, 12.8]);
});

test("letterOfSample gives nothing for a sample that wasn't laid out", () => {
  const letter = letterOfSample("Mono", 14, 0);

  assert.equal(letter, null);
});

test("a measured letter fits more code in a row, and a width rounded up fits no more", () => {
  // The app rounds the sample's 1,681.6 pixels up to 1,682.
  const letter = letterOfSample("Mono", 14, 1682);
  const mono = letterWidth(letter, "Mono", 14);

  const columns = [mono, letterWidth(null, "Mono", 14)].map((width) =>
    Math.floor(fullColumns(1418, 34, width)),
  );

  assert.deepEqual(columns, [153, 143]);
  assert.ok(mono >= 8.408);
});

test("runWidths keeps each run where its letters start, however many are before it", () => {
  const runs = Array.from({ length: 50 }, () => ({ text: "abc" }));

  const widths = runWidths(runs, 8.4, 1);

  // The letters take 1,260 pixels, and 50 runs each rounded up from 25.2 would take 1,300.
  assert.deepEqual(widths.slice(0, 5), [25, 25, 26, 25, 25]);
  assert.equal(
    widths.reduce((all, width) => all + width, 0),
    1260,
  );
});

test("runWidths rounds to the window's pixels, which the zoom makes smaller", () => {
  const widths = runWidths([{ text: "abc" }, { text: "de" }], 8.4, 1.25);

  // The runs end at 31.5 and 52.5 of the window's pixels.
  assert.deepEqual(widths, [32 / 1.25, 21 / 1.25]);
});

test("runWidths leaves a run its own width when a letter might be wider", () => {
  const runs = ["ab", "注文", "cd"].map((text) => ({ text }));

  const widths = runWidths(runs, 10, 1);

  assert.deepEqual(widths, [20, null, 20]);
});

test("columnsOf counts over two for a wide letter, and nothing for a line without one", () => {
  const columns = ["a注✅b", "a🎉b", "a → é ─ b"].map(columnsOf);

  assert.deepEqual(columns, [[1, 2.1, 2.1, 1], [1, 2.1, 0, 1], undefined]);
});

test("a row never ends inside a letter of two characters, which the app refuses to draw", () => {
  const rows = ["🎉", "𝒳"].map((letter) => {
    const line = `a${letter.repeat(4)}`;
    return wrap(line, 5, 1, columnsOf(line));
  });

  assert.deepEqual(rows, [
    ["a🎉", "🎉🎉", "🎉"],
    ["a𝒳", "𝒳𝒳", "𝒳"],
  ]);
});

test("wrap keeps an emoji whole when it isn't told how wide each character is", () => {
  const rows = [18, 19, 20].map((before) =>
    wrap(`${"x".repeat(before)}🎉yy`, 20),
  );

  assert.deepEqual(rows, [
    [`${"x".repeat(18)}🎉`, "yy"],
    ["x".repeat(19), "🎉yy"],
    ["x".repeat(20), "🎉yy"],
  ]);
  assert.deepEqual(wrap("🎉🎉", 1, 1), ["🎉", "🎉"]);
});

test("detailRows keeps an emoji of a comment whole at the end of a row", () => {
  const [part] = detailRows([{ text: `${"x".repeat(19)}🎉yy` }], 100);

  assert.deepEqual(part.rows, ["x".repeat(19), "🎉yy"]);
});

test("middle keeps an emoji whole on each side of its cut", () => {
  const names = ["aaa🎉bbbbbbbb", "aaaaaaa🎉bbb", "aaaa🎉bbbbbbb"];

  assert.deepEqual(
    names.map((name) => middle(name, 9)),
    ["aaa…bbbb", "aaaa…bbb", "aaaa…bbbb"],
  );
});

test("wrap puts one wide letter in a row too narrow for it, so it always ends", () => {
  const line = "🎉注a ✅";

  const rows = [-5, 1, 2, 3].map((columns) =>
    wrap(line, columns, 1, columnsOf(line)),
  );

  assert.deepEqual(rows, [
    ["🎉", "注", "a ", "✅"],
    ["🎉", "注", "a ", "✅"],
    ["🎉", "注", "a ", "✅"],
    ["🎉", "注", "a ", "✅"],
  ]);
});

test("isSplit for auto splits at a page about 1,490 wide for a letter of 8.4", () => {
  const splits = [1485, 1486].map((width) =>
    isSplit("auto", "modified", width, 26, 8.4),
  );

  assert.deepEqual(splits, [false, true]);
});

test("detailRows cuts a part of code sooner when its letters are wide, and inside its padding", () => {
  const part = (text) => ({ text, code: "added", language: null });
  const width = DETAIL.around + 2 * CODE_PAD + 40 * 8;

  const rows = detailRows(
    [part("a".repeat(41)), part("注".repeat(40))],
    width,
    8,
  );

  assert.deepEqual(
    rows.map((part) => part.rows.map((row) => row.length)),
    [
      [40, 1],
      [19, 19, 2],
    ],
  );
});

test("codeStart adds up what a row draws before its code", () => {
  // The bar, an edge, each number, the gap between two, an edge, and the sign in its gaps.
  assert.equal(codeStart(1, 30, 8.96), 3 + 4 + 30 + 4 + 6 + 9 + 6);
  assert.equal(codeStart(2, 30, 8.96), 3 + 4 + 30 + 6 + 30 + 4 + 6 + 9 + 6);
});

const DIFF_FOR_SIDES = {
  files: [
    {
      path: "a.rs",
      old_path: null,
      rows: [
        { kind: "removed", old: 1, new: null, text: "a" },
        { kind: "added", old: null, new: 1, text: "b" },
        { kind: "context", old: 2, new: 2, text: "c" },
        { kind: "removed", old: 3, new: null, text: "d" },
        { kind: "added", old: null, new: 3, text: "e" },
      ],
    },
  ],
};
const at = (row) => line("context", `row-${row}`);
const pair = (left, right) => ({
  kind: "pair",
  path: "a.rs",
  left: left === null ? null : at(left),
  right: right === null ? null : at(right),
});
const onSide = (line, old) => ({ file: "a.rs", line, end: null, old });

test("splitPick asks which side for a row that changed on both", () => {
  const picked = splitPick(DIFF_FOR_SIDES, pair(0, 1), null);

  assert.deepEqual(picked, {
    ask: {
      old: { file: "a.rs", line: 1, old: true },
      new: { file: "a.rs", line: 1, old: false },
    },
  });
});

test("splitPick picks the one line of a row that changed on one side", () => {
  const picked = [pair(0, null), pair(null, 1)].map((row) =>
    splitPick(DIFF_FOR_SIDES, row, null),
  );

  assert.deepEqual(picked, [{ key: "row-0" }, { key: "row-1" }]);
});

test("splitPick asks nothing for a line both sides hold", () => {
  const picked = splitPick(DIFF_FOR_SIDES, pair(2, 2), null);

  assert.deepEqual(picked, { key: "row-2" });
});

test("splitPick keeps a range on the side the composer is on", () => {
  const picked = [true, false].map((old) =>
    splitPick(DIFF_FOR_SIDES, pair(3, 4), onSide(1, old)),
  );

  assert.deepEqual(picked, [{ key: "row-3" }, { key: "row-4" }]);
});

test("splitPick asks again when the composer's side has no line on the row", () => {
  const picked = splitPick(DIFF_FOR_SIDES, pair(3, 4), {
    file: "other.rs",
    line: 1,
    end: null,
    old: true,
  });

  assert.deepEqual([picked.ask?.old.line, picked.ask?.new.line], [3, 3]);
});

test("sideButtons names each side's line, and can cancel", () => {
  const buttons = sideButtons(3, 7).map(({ name, label }) => [name, label]);

  assert.deepEqual(buttons, [
    ["old", "Old line 3"],
    ["new", "New line 7"],
    ["cancel", "Cancel"],
  ]);
});

test("heldAt takes the lines of each row from the top down, without a pair's empty side", () => {
  const rows = [{ holds: ["row-0"] }, {}, { holds: ["", "row-2"] }];

  const held = [0, 1].map((top) => heldAt(rows, top));

  assert.deepEqual(held, [["row-0", "row-2"], ["row-2"]]);
});

test("heldAt is empty under the last row that holds a line", () => {
  const held = heldAt([{ holds: ["row-0"] }, {}], 1);

  assert.deepEqual(held, []);
});

test("rowHolding finds the first of the lines that a row still holds", () => {
  const rows = [{ holds: ["row-0"] }, {}, { holds: ["row-1", "row-2"] }];

  const found = [["row-9", "row-2", "row-0"], ["row-9"], []].map((keys) =>
    rowHolding(rows, keys),
  );

  assert.deepEqual(found, [2, -1, -1]);
});

test("keyAction gives layout for s", () => {
  assert.equal(keyAction("s", {}), "layout");
});

test("changedWords finds a change near either end of a line with too many words to compare whole", () => {
  const long = Array.from({ length: 600 }, (_, n) => `w${n}`).join(" ");

  const marked = ["w10 ", "w590 "].map((word) =>
    words(long, long.replace(word, "new ")),
  );

  assert.deepEqual(marked, [
    { removed: ["w10"], added: ["new"] },
    { removed: ["w590"], added: ["new"] },
  ]);
});

test("renderedDoc marks only the words added before the stop that ends a sentence", () => {
  const doc = renderedDoc(
    prose([row("removed", 1, null, PLAIN), row("added", null, 1, LONGER)]),
  );

  assert.equal(doc.source, `${LONGER}\n`);
  assert.deepEqual(
    doc.marks.map((m) => [m.kind, doc.source.slice(m.start, m.end)]),
    [["added", ", with a postcode when the address has one"]],
  );
});

test("wrap cuts to fewer than 20 columns where a half of the split view holds fewer", () => {
  const rows = wrap("/// Where a parcel goes.", 10, 1);

  assert.deepEqual(rows, ["/// Where ", "a parcel ", "goes."]);
});

test("wrap keeps at least one column, so a pane with no room still ends", () => {
  const rows = wrap("abc", -3, 1);

  assert.deepEqual(rows, ["a", "b", "c"]);
});

const numbered = (key, old, now) => ({
  ...line("context", key),
  old: String(old ?? ""),
  new: String(now ?? ""),
});
const asked = {
  path: "a.rs",
  old: { file: "a.rs", line: 7, end: null, old: true },
  new: { file: "a.rs", line: 8, end: null, old: false },
};
const changedRow = (left, right, old, now) => ({
  kind: "pair",
  path: "a.rs",
  left: numbered(left, old, null),
  right: numbered(right, null, now),
});

test("asksOn finds the row asked about by its lines, whatever keys the file's rows now have", () => {
  const found = [
    changedRow("row-20", "row-21", 7, 8),
    changedRow("row-5", "row-6", 2, 3),
    changedRow("row-5", "row-6", 7, 3),
    changedRow("row-5", "row-6", 2, 8),
    { ...changedRow("row-20", "row-21", 7, 8), path: "b.rs" },
  ].map((row) => asksOn(asked, row));

  assert.deepEqual(found, [true, false, false, false, false]);
});

test("asksOn is false with no question, and for a row that's no pair", () => {
  const found = [
    asksOn(null, changedRow("row-20", "row-21", 7, 8)),
    asksOn(asked, line("context", "row-1")),
  ];

  assert.deepEqual(found, [false, false]);
});

test("wordsOf works out both lines of a pair from one comparison", () => {
  const pairs = partners([
    line("removed", "row-0", "send(a)"),
    line("added", "row-1", "send(b)"),
  ]);
  const cache = new Map();

  const removed = wordsOf(pairs, cache, "row-0");

  assert.deepEqual(removed, [[5, 6]]);
  assert.deepEqual(
    [...cache],
    [
      ["row-0", [[5, 6]]],
      ["row-1", [[5, 6]]],
    ],
  );
});

test("wordsOf marks nothing on a line with no partner", () => {
  const spans = wordsOf(new Map(), new Map(), "row-0");

  assert.deepEqual(spans, []);
});

test("pairRows pairs a change across the note that the old file has no final newline", () => {
  const rows = pairRows([
    line("removed", "row-0"),
    line("note", "row-1"),
    line("added", "row-2"),
    line("note", "row-3"),
    line("context", "row-4"),
  ]);

  assert.deepEqual(
    rows.map((row) =>
      row.kind === "pair" ? [row.left?.key, row.right?.key] : row.key,
    ),
    [["row-0", "row-2"], "row-1", "row-3", ["row-4", "row-4"]],
  );
});

test("pairRows keeps a note that follows no change where it is", () => {
  const rows = pairRows([
    line("context", "row-0"),
    line("note", "row-1"),
    line("added", "row-2"),
  ]);

  assert.deepEqual(
    rows.map((row) => row.key),
    ["pair-row-0", "row-1", "pair-row-2"],
  );
});

test("renderedDoc keeps a renumbered step a step of its list", () => {
  const doc = renderedDoc(
    prose([
      row("removed", 1, null, "  3. Commit."),
      row("added", null, 1, "  4. Commit."),
    ]),
  );

  assert.equal(doc.source, "  3. 4. Commit.\n");
});

const noted = (...kinds) =>
  pairRows(
    kinds.map((kind, at) =>
      line(kind, `row-${at}`, kind === "note" ? "No newline" : kind),
    ),
  )
    .filter((row) => row.kind === "note")
    .map((row) => row.text);

test("pairRows says which version a note inside a change is about", () => {
  const notes = [
    noted("removed", "note", "added"),
    noted("removed", "added", "note"),
    noted("removed", "note", "added", "note"),
  ];

  assert.deepEqual(notes, [
    ["No newline, in the old version"],
    ["No newline, in the new version"],
    ["No newline, in the old version", "No newline, in the new version"],
  ]);
});

test("pairRows leaves a note about both versions as it is", () => {
  const notes = noted("context", "note");

  assert.deepEqual(notes, ["No newline"]);
});

const heldLine = (kind, old, now) => ({
  ...line(kind, "row-0"),
  old,
  new: now,
});

test("linesOf gives the line a row has on each side", () => {
  const found = [
    heldLine("removed", "7", ""),
    heldLine("added", "", "8"),
    heldLine("context", "9", "10"),
  ].map(linesOf);

  assert.deepEqual(found, [
    { path: "a.rs", old: 7, new: null, split: false },
    { path: "a.rs", old: null, new: 8, split: false },
    { path: "a.rs", old: 9, new: 10, split: false },
  ]);
});

test("linesOf gives a row of the split view the line on each half", () => {
  const context = heldLine("context", "9", "10");
  const pairs = [
    { left: context, right: context },
    { left: heldLine("removed", "7", ""), right: null },
  ];

  const found = pairs.map((halves) =>
    linesOf({ kind: "pair", path: "a.rs", ...halves }),
  );

  assert.deepEqual(found, [
    { path: "a.rs", old: 9, new: 10, split: true },
    { path: "a.rs", old: 7, new: null, split: true },
  ]);
});

test("linesOf finds no line on a row that isn't one", () => {
  const found = linesOf(heldLine("note", "", ""));

  assert.equal(found, undefined);
});

const unified = (old, now) => ({ path: "a.rs", old, new: now, split: false });
const halves = (old, now) => ({ path: "a.rs", old, new: now, split: true });

test("pressAt takes a removed line's old side, and an added or a kept line's new one", () => {
  const found = [unified(0, null), unified(null, 1), unified(2, 2)].map(
    (lines) => pressAt(lines, 100, 800),
  );

  assert.deepEqual(found, [
    { path: "a.rs", line: 0, to: 0, old: true },
    { path: "a.rs", line: 1, to: 1, old: false },
    { path: "a.rs", line: 2, to: 2, old: false },
  ]);
});

test("pressAt takes the side of the half pressed in the split view", () => {
  const found = [399, 400].map((x) => pressAt(halves(0, 1), x, 800));

  assert.deepEqual(
    found.map((press) => [press?.line, press?.old]),
    [
      [0, true],
      [1, false],
    ],
  );
});

test("pressAt starts nothing on an empty half, on the scrollbar, or off a line", () => {
  const found = [
    pressAt(halves(null, 1), 100, 800),
    pressAt(unified(null, 1), 790, 800),
    pressAt(undefined, 100, 800),
  ];

  assert.deepEqual(found, [null, null, null]);
});

const dragged = [
  { lines: unified(0, 0) },
  { lines: unified(1, null) },
  {},
  { lines: unified(null, 3) },
  { lines: unified(4, null) },
];

const dragFrom = (line, old) => ({ path: "a.rs", line, to: line, old });

test("dragEnd takes the line under the pointer on the side the press began", () => {
  const found = [
    dragEnd(dragged, dragFrom(0, false), 3),
    dragEnd(dragged, dragFrom(4, true), 0),
  ];

  assert.deepEqual(found, [3, 0]);
});

test("dragEnd takes the nearest line towards the press where the row has none on its side", () => {
  const found = [
    dragEnd(dragged, dragFrom(0, false), 4),
    dragEnd(dragged, dragFrom(0, false), 2),
    dragEnd(dragged, dragFrom(4, true), 3),
  ];

  assert.deepEqual(found, [3, 0, 4]);
});

test("dragEnd takes the last line for a pointer past the last row", () => {
  assert.equal(dragEnd(dragged, dragFrom(0, true), -1), 4);
});

test("dragEnd stays in the file the press was in", () => {
  const other = { lines: { ...unified(0, 9), path: "b.rs" } };

  const found = dragEnd([other, ...dragged, other], dragFrom(0, false), 6);

  assert.equal(found, 3);
});

test("dragEnd finds nothing once the page doesn't draw the line pressed", () => {
  assert.equal(dragEnd(dragged, dragFrom(7, false), 2), null);
});

test("withinBox puts a pointer outside the box on its nearest edge", () => {
  const found = [-5, 40, 100].map((y) => withinBox(y, 100));

  assert.deepEqual(found, [0, 40, 99]);
});

test("takesDrag takes a press with nothing open, or a comment's composer", () => {
  const idle = { finish: null, going: false, mode: null };

  const taken = [
    takesDrag(DIFF_FOR_SIDES, idle),
    takesDrag(DIFF_FOR_SIDES, { ...idle, mode: { kind: "comment" } }),
    takesDrag(null, idle),
    takesDrag(DIFF_FOR_SIDES, { ...idle, finish: {} }),
    takesDrag(DIFF_FOR_SIDES, { ...idle, going: true }),
    takesDrag(DIFF_FOR_SIDES, { ...idle, mode: { kind: "ask", id: "F1" } }),
  ];

  assert.deepEqual(taken, [true, true, false, false, false, false]);
});

test("dragAfter ends a drag when another round arrives, or no diff does", () => {
  const drag = dragFrom(1, false);

  const after = [{ round: 1 }, { round: 2 }, null].map((diff) =>
    dragAfter(drag, 1, diff),
  );

  assert.deepEqual(after, [drag, null, null]);
});

test("dropAt keeps the text of a composer that's open on a line of this round", () => {
  const diff = { ...DIFF_FOR_SIDES, round: 2 };
  const drag = { path: "a.rs", line: 1, to: 3, old: false };
  const open = { mode: { kind: "comment" }, place: onSide(9, true), round: 2 };

  const keeps = [
    open,
    { ...open, round: 1 },
    { ...open, place: placeOfFile("a.rs") },
    { mode: null, place: null, round: null },
  ].map((composer) => dropAt(diff, drag, true, composer));

  assert.deepEqual(
    keeps.map((drop) => [drop?.place.line, drop?.place.end, drop?.keeps]),
    [
      [1, 3, true],
      [1, 3, false],
      [1, 3, false],
      [1, 3, false],
    ],
  );
});

test("dropAt does nothing for a click, with no drag, or in a file that's gone", () => {
  const diff = { ...DIFF_FOR_SIDES, round: 1 };
  const closed = { mode: null, place: null, round: null };
  const drag = dragFrom(1, false);

  const drops = [
    dropAt(diff, drag, false, closed),
    dropAt(diff, null, true, closed),
    dropAt(null, drag, true, closed),
    dropAt(diff, { ...drag, path: "gone.rs" }, true, closed),
  ];

  assert.deepEqual(drops, [null, null, null, null]);
});

test("openedLayout waits for a diff whose settings can be read", () => {
  const refused = { layout: "unified", settings_error: "trailing comma" };

  const during = openedLayout(null, refused);
  const after = openedLayout(during, { layout: "split", settings_error: null });

  assert.equal(during, null);
  assert.equal(after, "split");
  assert.equal(openedLayout("split", refused), "split");
});

test("openedLayout takes the engineer's layout when only another file is refused", () => {
  const diff = { layout: "split", settings_error: "rounds is 0" };

  const opened = openedLayout(null, diff);

  assert.equal(opened, "split");
});

test("openedLayout keeps the first layout a diff gave the pane", () => {
  const first = openedLayout(null, { layout: "split" });
  const later = openedLayout(first, { layout: "unified" });

  assert.equal(first, "split");
  assert.equal(later, "split");
  assert.equal(openedLayout(null, null), null);
});

const SHOWING = { review: "r", round: 1, file: "a.rs", split: true };
const ELSEWHERE = [
  { ...SHOWING, review: "other" },
  { ...SHOWING, round: 2 },
  { ...SHOWING, file: "b.rs" },
];

test("restoredRow finds the kept row once the wait is over", () => {
  const rows = [{}, { holds: ["row-1"] }];
  const restore = { keys: ["row-1"], on: SHOWING, due: true };

  const found = [restore, { ...restore, due: false }, null].map((it) =>
    restoredRow(it, { ...SHOWING }, rows),
  );

  assert.deepEqual(found, [1, -1, -1]);
});

test("restoredRow leaves another review, round, file, or layout where it is", () => {
  const rows = [{ holds: ["row-1"] }];
  const restore = { keys: ["row-1"], on: SHOWING, due: true };

  const found = [...ELSEWHERE, { ...SHOWING, split: false }].map((on) =>
    restoredRow(restore, on, rows),
  );

  assert.deepEqual(found, [-1, -1, -1, -1]);
});

test("stillWaits keeps a scroll through another layout, and through nothing else", () => {
  const restore = { keys: ["row-1"], on: SHOWING, due: false };

  const kept = stillWaits(restore, { ...SHOWING, split: false });
  const left = ELSEWHERE.map((on) => stillWaits(restore, on));

  assert.equal(kept, restore);
  assert.deepEqual(left, [null, null, null]);
  assert.equal(stillWaits(null, SHOWING), null);
});

test("rowUnder finds the row at an offset, and none past the last", () => {
  const found = [0, 17, 18, 35, 36, -1].map((offset) =>
    rowUnder([18, 18], offset),
  );

  assert.deepEqual(found, [0, 0, 1, 1, -1, -1]);
});

test("dragPlace covers the lines between the two, on the side of the press", () => {
  const renamed = { files: [{ path: "a.rs", old_path: "was.rs", rows: [] }] };
  const drag = (line, to, old) => ({ path: "a.rs", line, to, old });

  const places = [drag(2, 5, false), drag(5, 2, true), drag(2, 2, true)].map(
    (dragged) => dragPlace(renamed, dragged),
  );

  assert.deepEqual(places, [
    { file: "a.rs", line: 2, end: 5, old: false, anchor: 2 },
    { file: "was.rs", line: 2, end: 5, old: true, anchor: 5 },
    { file: "was.rs", line: 2, end: null, old: true, anchor: 2 },
  ]);
});

test("dragPlace names the file when its old name is the same", () => {
  const drag = { path: "a.rs", line: 1, to: 1, old: true };

  assert.equal(dragPlace(DIFF_FOR_SIDES, drag)?.file, "a.rs");
});

test("dragPlace is null for a file the diff no longer holds", () => {
  const drag = { path: "gone.rs", line: 1, to: 2, old: false };

  assert.equal(dragPlace(DIFF_FOR_SIDES, drag), null);
});

test("grownSuggestion swaps an untouched block for the longer one and keeps the text around it", () => {
  const body = grownSuggestion(
    "Say $& why.\n\nBLOCK-1\nmore",
    "BLOCK-1",
    "BLOCK-$&",
  );

  assert.equal(body, "Say $& why.\n\nBLOCK-$&\nmore");
});

test("grownSuggestion leaves a block you edited, and a range with none to offer", () => {
  const bodies = [
    grownSuggestion("mine", "BLOCK-1", "BLOCK-2"),
    grownSuggestion("BLOCK-1", "BLOCK-1", null),
    grownSuggestion("text", null, "BLOCK-2"),
  ];

  assert.deepEqual(bodies, ["mine", "BLOCK-1", "text"]);
});

test("staleSuggestion is a suggestion put in for other lines than these", () => {
  const body = "```suggestion\nc\n```";

  const stale = [
    staleSuggestion(body, onSide(1, false), onSide(2, false)),
    staleSuggestion(body, onSide(1, false), onSide(1, false)),
    staleSuggestion("no block", onSide(1, false), onSide(2, false)),
    staleSuggestion(body, null, onSide(2, false)),
  ];

  assert.deepEqual(stale, [true, false, false, false]);
});

test("composerLine says what Ctrl+Enter does, before what the box is for", () => {
  const line = (/** @type {any} */ mode) =>
    composerLine(mode, "For F1", placeOfFile("a.rs"));

  assert.equal(
    line({ kind: "comment" }),
    "Ctrl+Enter chooses Fix it · Esc closes · For F1",
  );
  assert.equal(
    line({ kind: "ask", id: "F1" }),
    "Ctrl+Enter asks · Esc closes · For F1",
  );
  for (const kind of ["edit", "note", "kind"])
    assert.equal(
      line({ kind, id: "F1" }),
      "Ctrl+Enter saves · Esc closes · For F1",
    );
});

test("composerLine says more lines can be picked on a comment on a line, and on nothing else", () => {
  const more = "For it · drag or click for more lines";
  const lines = [
    composerLine({ kind: "comment" }, "For it", onSide(1, false)),
    composerLine({ kind: "comment" }, "For it", placeOfFile("a.rs")),
    composerLine({ kind: "ask", id: "F1" }, "For it", onSide(1, false)),
  ];

  assert.deepEqual(
    lines.map((line) => line.endsWith(more)),
    [true, false, false],
  );
});

test("composerLine warns that an edited suggestion replaces the lines picked now", () => {
  const line = composerLine({ kind: "comment" }, "At", onSide(1, false), true);

  assert.equal(
    line,
    "Ctrl+Enter chooses Fix it · Esc closes · your suggestion replaces all of these lines · At",
  );
});

test("KEY_OPACITY keeps a key readable on each fill, in the app's own themes", () => {
  // Each row lists `solid`, `solid_foreground`, `accent`, and `accent_foreground`, in that order.
  const themes = [
    ["#eeeeef", "#111215", "#96b2d7", "#17191d"],
    ["#eeeeef", "#0c1117", "#91b6ee", "#111720"],
    ["#eeeeef", "#0f1412", "#99b9cd", "#151c19"],
    ["#1b1b1e", "#ffffff", "#1f62d0", "#ffffff"],
    ["#eeeeef", "#181b1f", "#61afef", "#21252b"],
  ];
  const channels = (/** @type {string} */ hex) =>
    [1, 3, 5].map((at) => parseInt(hex.slice(at, at + 2), 16));
  const light = (/** @type {number[]} */ rgb) =>
    rgb
      .map((v) => v / 255)
      .map((v) => (v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4))
      .reduce((sum, v, at) => sum + v * [0.2126, 0.7152, 0.0722][at], 0);
  const contrast = (
    /** @type {string} */ fill,
    /** @type {string} */ ink,
    /** @type {number} */ opacity,
  ) => {
    const under = channels(fill);
    const over = channels(ink).map(
      (v, at) => v * opacity + under[at] * (1 - opacity),
    );
    const [low, high] = [light(under), light(over)].sort((a, b) => a - b);
    return (high + 0.05) / (low + 0.05);
  };

  for (const [solid, onSolid, accent, onAccent] of themes) {
    assert.ok(contrast(solid, onSolid, KEY_OPACITY.solid) >= 4.5, solid);
    assert.ok(contrast(accent, onAccent, KEY_OPACITY.accent) >= 4.5, accent);
  }
  assert.ok(KEY_OPACITY.solid < 1 && KEY_OPACITY.accent < 1);
  assert.equal(MENU_KEY_OPACITY, KEY_OPACITY.accent);
});

test("helpOverlay opens Heelr Help at its keys, in a review of no space too", () => {
  const here = helpOverlay({ machine: "ada" });
  const nowhere = helpOverlay(null);

  const props = { view: "help", section: "keys", machine: "ada" };
  assert.deepEqual(here, {
    ...{ mod: "heelr-menu", kind: "dialog", frame: "none" },
    ...{ width: 1, height: 1, props },
  });
  assert.deepEqual(nowhere.props, { ...props, machine: null });
});

const REMOVED = { removed: true, added: false };
const ADDED = { removed: false, added: true };
/** Rows of the page, each with what it is on the strip. */
const onStrip = (/** @type {any[]} */ ...marks) =>
  marks.map((mark) => ({ mark }));
/** A stretch of the page, from `top` to `foot`. */
const stretch = (
  /** @type {number} */ row,
  /** @type {number} */ top,
  /** @type {number} */ foot,
  /** @type {any} */ is,
) => ({
  row,
  top,
  foot,
  thread: typeof is === "string" ? is : null,
  kinds: typeof is === "string" ? { removed: false, added: false } : is,
});

test("markOf says which sides a row changes, in either layout", () => {
  const line = (/** @type {any} */ kind) =>
    /** @type {any} */ ({ key: kind, kind, path: "a.rs" });
  const pair = (/** @type {any} */ left, /** @type {any} */ right) =>
    /** @type {any} */ ({ key: "p", kind: "pair", path: "a.rs", left, right });

  assert.deepEqual(markOf(line("removed")), REMOVED);
  assert.deepEqual(markOf(line("added")), ADDED);
  assert.equal(markOf(line("context")), null);
  assert.equal(markOf(line("gap")), null);
  assert.deepEqual(markOf(pair(line("removed"), line("added"))), {
    removed: true,
    added: true,
  });
  assert.deepEqual(markOf(pair(null, line("added"))), ADDED);
  assert.equal(markOf(pair(line("context"), line("context"))), null);
});

test("markOf names a thread, and leaves a change open at git's note", () => {
  const item = (/** @type {any} */ kind) =>
    /** @type {any} */ ({ key: "k", kind, id: "F1", path: "a.rs" });

  assert.deepEqual(markOf(item("thread")), { thread: "F1" });
  assert.equal(markOf(item("note")), undefined);
});

test("markOf gives the row that shows more the changes it hides", () => {
  const cut = { key: "cut", kind: "cut", count: 3, path: "a.rs" };

  assert.deepEqual(markOf(/** @type {any} */ ({ ...cut, hides: ADDED })), {
    ...ADDED,
    cut: true,
  });
  assert.equal(markOf(/** @type {any} */ ({ ...cut, hides: null })), null);
});

test("stretches joins a change's rows, and says where they are in the page", () => {
  const rows = onStrip(null, REMOVED, ADDED, null, ADDED);

  const found = stretches(rows, [10, 20, 30, 40, 50]);

  assert.deepEqual(found, [
    stretch(1, 10, 60, { removed: true, added: true }),
    stretch(4, 100, 150, ADDED),
  ]);
});

test("stretches keeps a change's colours on both sides of a box in it", () => {
  const box = { thread: "F1" };
  const rows = onStrip(REMOVED, box, box, undefined, ADDED, null, ADDED);
  const both = { removed: true, added: true };

  const found = stretches(rows, [10, 10, 10, 10, 10, 10, 10]);

  assert.deepEqual(
    found.map(({ row, top, foot, thread }) => [row, top, foot, thread]),
    [
      [0, 0, 10, null],
      [1, 10, 30, "F1"],
      [4, 40, 50, null],
      [6, 60, 70, null],
    ],
  );
  assert.deepEqual(found[0].kinds, both);
  assert.deepEqual(found[2].kinds, both);
  assert.deepEqual(found[3].kinds, ADDED);
});

test("stretches keeps the changes a page hides out of the one drawn above them", () => {
  const hidden = { removed: true, added: true };
  const rows = onStrip(ADDED, ADDED, { ...hidden, cut: true });

  const found = stretches(rows, [10, 10, 10]);

  assert.deepEqual(found, [
    stretch(0, 0, 20, ADDED),
    { ...stretch(2, 20, 30, hidden), cut: true },
  ]);
});

test("stripOf gives the foot to the row that shows more, after a long change", () => {
  /** @type {any[]} */
  const found = [
    stretch(0, 0, 9000, ADDED),
    { ...stretch(400, 9000, 9010, ADDED), cut: true },
  ];

  const strip = stripOf(found, 9010, 30, () => "muted");

  assert.equal(strip?.changes.at(-1)?.row, 400);
  assert.equal(strip?.changes.at(-2)?.row, 0);
});

test("stretches keeps two threads on one line apart", () => {
  const found = stretches(
    onStrip({ thread: "F1" }, { thread: "F2" }),
    [10, 10],
  );

  assert.deepEqual(
    found.map(({ row, thread }) => [row, thread]),
    [
      [0, "F1"],
      [1, "F2"],
    ],
  );
});

const muted = () => "muted";

test("stripOf gives nothing for a page that fits on the screen", () => {
  const found = [stretch(0, 0, 10, ADDED)];

  assert.equal(stripOf(found, 301, 300, muted), null);
  assert.equal(stripOf(found, 900, 0, muted), null);
  assert.notEqual(stripOf(found, 302, 300, muted), null);
});

test("stripOf puts a change at its share of the page", () => {
  const found = [stretch(7, 400, 800, REMOVED)];

  const strip = stripOf(found, 1200, 30, muted);

  const cell = { row: 7, id: null, look: "removed" };
  assert.deepEqual(strip?.changes, [
    ...Array(3).fill(null),
    ...Array(4).fill(cell),
    ...Array(3).fill(null),
  ]);
  assert.deepEqual(strip?.threads, Array(10).fill(null));
});

test("stripOf gives one line of a long file a whole cell, at the foot too", () => {
  const found = [
    stretch(2100, 42000, 42020, ADDED),
    stretch(4199, 83980, 84000, ADDED),
  ];

  const strip = stripOf(found, 84000, 600, muted);

  assert.equal(strip?.changes.length, 600 / STRIP.cell);
  assert.deepEqual(marksOf(strip?.changes ?? []), [
    { from: 100, count: 1, look: "added" },
    { from: 199, count: 1, look: "added" },
  ]);
});

test("stripOf draws two changes in one cell as changed, and goes to the first", () => {
  const near = (/** @type {any} */ a, /** @type {any} */ b) =>
    stripOf([stretch(1, 0, 10, a), stretch(3, 20, 30, b)], 3000, 30, muted)
      ?.changes[0];

  assert.deepEqual(near(REMOVED, ADDED), { row: 1, id: null, look: "changed" });
  assert.deepEqual(near(ADDED, ADDED), { row: 1, id: null, look: "added" });
});

test("stripOf gives a cell two threads touch to the more urgent one", () => {
  const colour = (/** @type {string} */ id) =>
    id === "F1" ? "blocked" : "muted";
  const one = stretch(1, 0, 10, "F1");
  const two = stretch(3, 20, 30, "C1");

  const first = stripOf([one, two], 3000, 30, colour);
  const second = stripOf([{ ...two, row: 1 }, one], 3000, 30, colour);

  const cell = { row: 1, id: "F1", look: "blocked" };
  assert.deepEqual(first?.threads[0], cell);
  assert.deepEqual(second?.threads[0], cell);
  assert.deepEqual(first?.changes, Array(10).fill(null));
});

test("marksOf joins the cells beside each other that look the same", () => {
  const cell = (/** @type {string} */ look) => ({ row: 0, id: null, look });

  const marks = marksOf([
    cell("added"),
    cell("added"),
    cell("removed"),
    null,
    cell("removed"),
  ]);

  assert.deepEqual(marks, [
    { from: 0, count: 2, look: "added" },
    { from: 2, count: 1, look: "removed" },
    { from: 4, count: 1, look: "removed" },
  ]);
});

test("halvesOf keeps a removed side at the left and an added one at the right", () => {
  const removed = { side: "removed", left: 0 };
  const added = { side: "added", left: STRIP.half };

  assert.deepEqual(halvesOf("removed"), [removed]);
  assert.deepEqual(halvesOf("added"), [added]);
  assert.deepEqual(halvesOf("changed"), [removed, added]);
});

test("coloursOf gives the pair a diff names, at each strength", () => {
  const { added, removed } = coloursOf({ colours: "blue-orange" });

  assert.deepEqual(added, {
    full: "#0e8fb8",
    line: "#0e8fb826",
    gutter: "#0e8fb855",
    word: "#0e8fb866",
    letter: "#0e8fb8",
  });
  assert.deepEqual(removed, {
    full: "#d9730d",
    line: "#d9730d20",
    gutter: "#d9730d4a",
    word: "#d9730d59",
    letter: "#d9730d",
  });
});

test("coloursOf gives green and red for a diff that names no pair this mod has", () => {
  const { added, removed } = coloursOf({ colours: "green-red" });

  assert.deepEqual(added, {
    full: "#2ea043",
    line: "#2ea04326",
    gutter: "#2ea04355",
    word: "#2ea04366",
    letter: "ansi2",
  });
  assert.deepEqual(removed, {
    full: "#f85149",
    line: "#f8514920",
    gutter: "#f851494a",
    word: "#f8514959",
    letter: "ansi1",
  });
  for (const diff of [null, {}, { colours: "pink-grey" }])
    assert.deepEqual(coloursOf(diff), { added, removed });
});

test("letterColour takes the theme's green and red, or the pair's own colours", () => {
  /** @type {Record<string, `#${string}`>} */
  const theme = { ansi1: "#a1", ansi2: "#a2", blocked: "#b" };
  const letters = (/** @type {string} */ colours) =>
    ["A", "D", "M", undefined].map((mark) =>
      letterColour(mark, coloursOf({ colours }), theme),
    );

  assert.deepEqual(letters("green-red"), ["#a2", "#a1", "#b", "#b"]);
  assert.deepEqual(letters("blue-orange"), ["#0e8fb8", "#d9730d", "#b", "#b"]);
});

test("cellAt takes the side clicked first, and then the nearest mark", () => {
  const strip = {
    changes: Array(20).fill(null),
    threads: Array(20).fill(null),
  };
  strip.changes[4] = { row: 1, id: null, look: "added" };
  strip.changes[7] = { row: 2, id: null, look: "added" };
  strip.threads[5] = { row: 3, id: "F1", look: "blocked" };
  const at = (/** @type {number} */ x, /** @type {number} */ cell) =>
    cellAt(strip, x, cell * STRIP.cell + 1, 20 * STRIP.cell)?.row ?? null;

  assert.equal(at(0, 5), 1);
  assert.equal(at(0, 6), 2);
  assert.equal(at(STRIP.changes, 5), 3);
  assert.equal(at(STRIP.changes, 8), 2);
  assert.equal(at(0, 2), 1);
  assert.equal(at(0, 1), null);
  assert.equal(at(0, 10), null);
});

// A round heelr has a size for, with nothing found in it.
const summary = (n, extra = {}) => ({
  n,
  files: 3,
  grew: 12,
  must: 0,
  should: 0,
  consider: 0,
  note: 0,
  found_nothing: false,
  comments: 0,
  fixed: 0,
  no_fix: 0,
  marked: 0,
  open: 0,
  commits: null,
  ...extra,
});
const three = [summary(1), summary(2), summary(3)];

test("roundLabel names the round shown, and says when a later one is there", () => {
  assert.deepEqual(roundLabel(three, 3), {
    label: "On round 3 ▾",
    behind: false,
  });
  assert.deepEqual(roundLabel(three, 2), {
    label: "On round 2 ▾",
    behind: true,
  });
  assert.deepEqual(roundLabel(three, null), {
    label: "On round 3 ▾",
    behind: false,
  });
});

test("roundLabel names the diff's round when heelr lists none, and nothing before a diff", () => {
  assert.deepEqual(roundLabel([], 4), { label: "On round 4 ▾", behind: false });
  assert.equal(roundLabel([], null), null);
});

test("roundLabel starts with the key that opens the list", () => {
  const { label } = roundLabel(three, 1);

  assert.deepEqual(letterOf(label, "o"), ["", "O", "n round 1 ▾"]);
});

test("roundToShow follows the latest round once that's the one picked", () => {
  assert.equal(roundToShow(three, 3), null);
  assert.equal(roundToShow(three, 2), 2);
});

test("roundRows lists the newest round first", () => {
  assert.deepEqual(
    roundRows(three).map(({ n, key, name }) => [n, key, name]),
    [
      [3, "round|3", "Round 3"],
      [2, "round|2", "Round 2"],
      [1, "round|1", "Round 1"],
    ],
  );
});

test("roundRows says what a round found, what became of it, and what's open", () => {
  const counts = { must: 1, should: 2, consider: 3, note: 1, comments: 2 };
  const [row] = roundRows([
    summary(1, { ...counts, fixed: 4, marked: 1, no_fix: 3, open: 2 }),
  ]);

  assert.equal(row.found, "1 must, 2 should, 3 consider, 1 note, 2 comments");
  assert.equal(row.became, "4 fixed, 1 marked fixed, 3 no fix");
  assert.equal(row.open, "2 open");
});

test("roundRows leaves out what there's none of", () => {
  const [row] = roundRows([summary(1, { note: 2, comments: 1 })]);
  const [empty] = roundRows([summary(1)]);

  assert.equal(row.found, "2 notes, 1 comment");
  assert.deepEqual([empty.found, empty.became, empty.open], ["", "", ""]);
});

test("roundRows says a round found nothing only when heelr does, beside your comments", () => {
  const found = roundRows([
    summary(1, { found_nothing: true }),
    summary(2, { found_nothing: true, comments: 1 }),
    summary(3),
  ]).map((row) => row.found);

  assert.deepEqual(found, ["", "found nothing, 1 comment", "found nothing"]);
});

test("roundRows gives a round's size, and none for one heelr has no number for", () => {
  const sizes = roundRows([
    summary(1, { files: null, grew: null }),
    summary(2, { files: 1, grew: null }),
    summary(3, { grew: 1 }),
    summary(4, { grew: -40 }),
    summary(5, { grew: 0 }),
  ]).map(({ files, grew }) => [files, grew]);

  assert.deepEqual(sizes, [
    ["3 files", "same size"],
    ["3 files", "shrank 40 lines"],
    ["3 files", "grew 1 line"],
    ["1 file", ""],
    ["", ""],
  ]);
});

const brought = (
  /** @type {string[]} */ messages,
  /** @type {object} */ extra = {},
) => ({
  count: messages.length,
  rewritten: false,
  uncommitted: false,
  gone: 0,
  listed: messages.map((message, at) => ({
    id: `${at}`.repeat(40),
    message,
    cut: false,
  })),
  ...extra,
});
const ofCommits = (
  /** @type {(ReturnType<typeof brought> | null)[]} */ ...commits
) => ({
  ...diff([]),
  round: commits.length,
  rounds: commits.map((commits, at) => summary(at + 1, { commits })),
});
const closed = { all: false, open: {}, width: 400 };
const texts = (/** @type {{ text: string }[]} */ rows) =>
  rows.map(({ text }) => text);

test("roundRows counts a round's commits, or says what it holds without one", () => {
  const cells = roundRows([
    summary(1),
    summary(2, { commits: brought([]) }),
    summary(3, { commits: brought([], { uncommitted: true }) }),
    summary(4, { commits: brought(["a"], { uncommitted: true }) }),
  ]).map((row) => row.commits);

  assert.deepEqual(cells, ["1 commit", "uncommitted", "no commit", ""]);
});

test("commitRows lists the shown round's commits, then the earlier rounds', and no later one's", () => {
  const d = {
    ...ofCommits(brought(["a"]), brought(["b\n\nwhy", "c"]), brought(["d"])),
    round: 2,
  };

  assert.deepEqual(texts(commitRows(d, closed)), [
    "Round 2 · 2 commits",
    "b",
    "c",
    "Round 1 · 1 commit",
    "a",
  ]);
  assert.equal(commitRows(d, closed)[1].id, "0000000000");
});

test("commitRows says what a round without a plain list of commits is", () => {
  for (const [commits, ...says] of /** @type {const} */ ([
    [null, "Heelr kept no list of its commits"],
    [brought([]), "no commit"],
    [
      brought([], { uncommitted: true }),
      "no commit",
      "It holds work nobody had committed",
    ],
    [
      brought(["a"], { rewritten: true }),
      "the branch was rewritten · 1 new commit",
      "a",
    ],
    [
      brought(["a"], { count: 5, gone: 1 }),
      "5 commits",
      "a",
      "1 commit git no longer has",
      "3 commits older than these, not listed",
    ],
  ])) {
    const [heading, ...rest] = says;
    const rows = commitRows(ofCommits(commits), closed);
    assert.deepEqual(texts(rows), [`Round 1 · ${heading}`, ...rest]);
  }
});

test("commitRows opens what a row doesn't show: the rest of a message, and a title too long for it", () => {
  const long =
    "🎉 a good header changes when none has a name, so it can be seen";
  const said = [
    "a\u202eb\r\n\n\t**c** <b>\n\nd",
    long,
    "title\talone",
    "",
    "W".repeat(22),
    "left out",
    "x\ny",
  ];
  const d = ofCommits(brought(said));
  d.rounds[0].commits.listed.slice(5).forEach((commit) => (commit.cut = true));
  const keys = commitRows(d, closed).map(({ key }) => [key, true]);
  const drawn = (/** @type {Record<string, boolean>} */ open) =>
    commitRows(d, { all: true, open, width: 200 })
      .slice(1)
      .map(({ text, short, wraps, does }) =>
        [does?.slice(0, 4), wraps ? "wraps" : "cut", short ?? text].join(" "),
      );

  assert.deepEqual(drawn({}).slice(1, 5), [
    "Show cut 🎉 a good header changes…",
    " cut title   alone",
    " cut No message",
    `Show cut ${"W".repeat(16)}…`,
  ]);
  assert.deepEqual(drawn(Object.fromEntries(keys)), [
    "Hide wraps a\ufffdb",
    " wraps     **c** <b>\n\nd",
    `Hide wraps ${long}`,
    " wraps title   alone",
    " wraps No message",
    `Hide wraps ${"W".repeat(22)}`,
    "Hide wraps left out",
    " wraps (Heelr left out the rest of this message)",
    "Hide wraps x",
    " wraps y…\n(Heelr left out the rest of this message)",
  ]);
});

test("commitRows is short until you ask for all, and leaves no heading alone at its foot", () => {
  const many = Array.from({ length: COMMITS_SHOWN - 2 }, (_, at) => `m${at}`);
  const d = ofCommits(brought(["first", "second"]), brought(many));

  const short = texts(commitRows(d, closed));
  const all = texts(commitRows(d, { ...closed, all: true }));

  assert.deepEqual(short, [
    "Round 2 · 6 commits",
    ...many,
    "Show all: 8 commits in 2 rounds",
  ]);
  assert.deepEqual(all.slice(-4), [
    "Round 1 · 2 commits",
    "first",
    "second",
    "Show fewer commits",
  ]);

  const empty = ofCommits(brought(["first"]), brought([]), brought(many));
  assert.equal(commitRows(empty, closed).at(-2)?.text, "Round 2 · no commit");
});

test("commitAfter goes through each commit, stops at each end, and lets go of a held place", () => {
  const rows = commitRows(ofCommits(brought(["a", "b"])), closed);
  const [, a, b] = rows.map(({ key }) => key);

  const steps = [
    [null, false],
    [null, true],
    [a, false],
    [b, false],
    [b, true],
    [a, true],
  ].map(([at, back]) => commitAfter(rows, at, back)?.want);

  assert.deepEqual(steps, [a, a, b, b, a, a]);
  assert.equal(commitAfter([], null, false), null);
  const marked = { at: b, want: b, held: null, frontAt: null };
  assert.deepEqual(commitAfter(rows, a, false), marked);
});

test("roundsKey moves up to a newer round and down to an older one, and stops at each end", () => {
  assert.deepEqual(roundsKey("up", three, 2), { at: 3 });
  assert.deepEqual(roundsKey("down", three, 2), { at: 1 });
  assert.deepEqual(roundsKey("up", three, 3), { at: 3 });
  assert.deepEqual(roundsKey("down", three, 1), { at: 1 });
});

test("roundsKey shows the marked round, closes the list, and does nothing for another key", () => {
  assert.deepEqual(roundsKey("enter", three, 2), { show: 2 });
  assert.equal(roundsKey("escape", three, 2), "close");
  assert.equal(roundsKey("o", three, 2), "close");
  assert.equal(roundsKey("f", three, 2), null);
});

test("roundsKey ignores a held key, unless it moves the mark", () => {
  assert.equal(roundsKey("escape", three, 2, true), null);
  assert.equal(roundsKey("o", three, 2, true), null);
  assert.equal(roundsKey("enter", three, 2, true), null);
  assert.deepEqual(roundsKey("up", three, 2, true), { at: 3 });
  assert.deepEqual(roundsKey("down", three, 2, true), { at: 1 });
});

test("escapeCloses ignores a held Esc, so your text stays", () => {
  const pane = { open: true, sides: false, composing: true };
  const linked = { ...pane, linked: true };

  assert.equal(escapeCloses(pane, false), "all");
  assert.equal(escapeCloses(pane, true), null);
  assert.equal(escapeCloses({ ...pane, open: false }, false), null);
  assert.equal(escapeCloses(linked, true), null);
});

test("escapeCloses closes a link's bar first, and only while it's on screen", () => {
  const pane = { open: true, filtering: true, sides: true, composing: true };
  const from1 = { round: 1 };

  assert.equal(escapeCloses({ ...pane, linked: true }, false), "link");
  assert.equal(escapeCloses({ linked: true, open: false }, false), "link");
  assert.equal(linkShown(from1, true, 1), from1);
  assert.equal(linkShown(from1, true, 2), null);
  assert.equal(linkShown(from1, false, 1), null);
  assert.equal(linkShown(null, true, 1), null);
});

test("escapeCloses leaves the filter alone while a composer is open", () => {
  const pane = { open: true, filtering: true, sides: true, composing: true };

  assert.equal(escapeCloses(pane, false), "filter");
  assert.equal(escapeCloses({ ...pane, composing: false }, false), "all");
});

test("escapeCloses closes the question of a side before the composer", () => {
  const asks = { open: true, sides: true, composing: true };

  assert.equal(escapeCloses(asks, false), "sides");
  assert.equal(escapeCloses({ ...asks, composing: false }, false), "all");
});

const onLine2 = { file: "src/a.rs", line: 2, end: null, old: false };
const composing = (extra = {}) => ({
  mode: { kind: "comment" },
  place: onLine2,
  round: 2,
  text: "half typed",
  filled: "",
  ...extra,
});
const commentOn = (place, round) => ({
  mode: { kind: "comment" },
  place,
  round,
});

test("composerStep takes typed text to the same place in another round", () => {
  assert.equal(composerStep(composing(), commentOn(onLine2, 1)), "move");
});

test("composerStep takes typed text to another place, and keeps it on its own", () => {
  const line3 = { ...onLine2, line: 3 };

  assert.equal(composerStep(composing(), commentOn(line3, 2)), "move");
  assert.equal(composerStep(composing(), commentOn(onLine2, 2)), "keep");
});

test("composerStep closes an empty composer on its own place, and opens it on another", () => {
  const empty = composing({ text: " " });

  assert.equal(composerStep(empty, commentOn(onLine2, 2)), "close");
  assert.equal(composerStep(empty, commentOn(onLine2, 1)), "open");
  assert.equal(composerStep(empty, { mode: null }), "open");
});

test("composerStep opens a closed composer", () => {
  const closed = composing({ mode: null, place: null, text: "" });

  assert.equal(composerStep(closed, commentOn(onLine2, 2)), "open");
});

test("composerStep keeps typed text when a thread, or no composer, is asked for", () => {
  const ask = { mode: { kind: "ask", id: "F1" } };

  assert.equal(composerStep(composing(), ask), "keep");
  assert.equal(composerStep(composing(), { mode: null }), "keep");
  assert.equal(composerStep(composing(ask), commentOn(onLine2, 2)), "keep");
});

test("composerStep tells what you typed in a thread from what it opened with", () => {
  const edit = { mode: { kind: "edit", id: "C1" } };
  const opened = composing({ ...edit, place: null, filled: "half typed" });

  assert.equal(composerStep(opened, edit), "close");
  assert.equal(composerStep({ ...opened, text: "more" }, edit), "keep");
  assert.equal(
    composerStep(opened, { mode: { kind: "edit", id: "C2" } }),
    "open",
  );
  assert.equal(
    composerStep(opened, { mode: { kind: "ask", id: "C1" } }),
    "open",
  );
  assert.equal(composerStep(opened, { mode: null }), "open");
  assert.equal(composerStep(opened, commentOn(onLine2, 2)), "open");
});

test("typedHeight grows by whole rows from four, and shrinks again", () => {
  const heights = [0, 19, 76, 95, 190].map((text) => typedHeight(text, 1000));

  assert.deepEqual(heights, [94, 94, 94, 113, 208]);
});

test("typedHeight takes a text laid out a fraction of a pixel off as its rows", () => {
  assert.equal(typedHeight(95.4, 1000), 113);
  assert.equal(typedHeight(94.6, 1000), 113);
});

test("typedHeight stops inside half the pane, and never under four rows", () => {
  assert.equal(typedHeight(1200, 1000), 493);
  assert.equal(typedHeight(1200, 100), 94);
  assert.equal(typedHeight(1200, 0), 94);
});

test("suggests finds a suggestion's block, and no other", () => {
  assert.equal(suggests("why?\n\n```suggestion\n  a\n```"), true);
  assert.equal(suggests("why?\n\n```js\n  a\n```"), false);
  assert.equal(suggests(""), false);
});

test("followsText goes to the buttons for new text or a box that just opened", () => {
  const still = { asked: false, before: "a", text: "a" };

  assert.equal(followsText({ ...still, text: "a\n" }, 640, 640.4), true);
  assert.equal(followsText({ ...still, asked: true }, 640, 640), true);
  assert.equal(followsText(still, 640, 640), false);
});

test("followsText leaves the page alone when the pane's width changed", () => {
  const typed = { asked: true, before: "a", text: "ab" };

  assert.equal(followsText(typed, 640, 620), false);
  assert.equal(followsText(typed, 620, 640), false);
});

const pull = {
  repository: "contoso/site",
  number: 1,
  url: "https://github.com/contoso/site/pull/1",
  title: "Correct the header",
  author: "ada",
  base: "main",
  head: "fix",
  fork: false,
};
// What heelr gives of a pull request with one comment of yours.
const note = (extra = {}) =>
  comment("C1", { state: "only you see it", ...extra }, { action: null });
const pulled = (files = [changed], extra = {}) => ({
  ...diff(files, [note()]),
  space: "reavr",
  pull,
  standing: { line: "nothing for you to decide", status: null },
  finish: finishList({
    groups: [{ to: "you", title: "Your comments", items: [] }],
    button: null,
    outcome: "Nothing is posted yet",
  }),
  ...extra,
});
// Turns the text after it around, and draws nothing itself.
const RLO = "\u202e";

test("target takes a folder without a space as a pull request's, whatever is shown", () => {
  const where = target({ folder: "/pr" }, [space("sp1", { active: true })]);

  assert.deepEqual(where, { space: null, machine: null, folder: "/pr" });
});

test("a pull request's commands name its folder and no space", () => {
  const where = { space: null, folder: "/pr" };

  const read = diffArgs(where, 2);
  const gone = changeArgs(where, "C1", null);

  const named = ["--json", "--folder", "/pr"];
  assert.deepEqual(read, ["review", "diff", ...named, "--round", "2"]);
  assert.deepEqual(gone, ["review", "comment", ...named, "--remove", "C1"]);
});

test("unhidden marks what hides or turns text, as for_terminal does in the CLI", () => {
  const hidden =
    "\u00ad\u034f\u061c\u115f\u1160\u17b4\u17b5\u180b\u180f\u200b\u200f\u2028\u2029\u202e\u2060\u206f\u3164\ufe00\ufe0f\ufeff\uffa0\ufff0\ufff9\ufffb\u{1bca0}\u{1bca3}\u{1d173}\u{1d17a}\u{e0000}\u{e0fff}\u200c\u200d\u001b\u0000\r\u007f\u009b";

  for (const one of hidden)
    assert.equal(
      unhidden(`a${one}é`),
      "a\ufffdé",
      one.codePointAt(0)?.toString(16),
    );
  assert.equal(unhidden("\tlet a = 'é';"), "\tlet a = 'é';");
});

test("unhidden leaves an emoji whole, and marks what draws one anywhere else", () => {
  const emoji =
    "\u26a0\ufe0f \u2764\ufe0f\u200d\u{1f525} \u{1f469}\u200d\u2695\ufe0f";

  assert.equal(unhidden(emoji), emoji);
  assert.equal(unhidden("a\ufe0fb"), "a\ufffdb");
  assert.equal(unhidden("\u26a0\u200db"), "\u26a0\ufffdb");
  assert.equal(unhidden("a\u200d\u26a0"), "a\ufffd\u26a0");
});

test("parseDiff marks what hides in a pull request's lines, and keeps its paths", () => {
  const path = `src/safe${RLO}txt.sj`;
  const files = [file(path, [row("added", null, 1, `a ${RLO}b`)])];

  const read = parseDiff(JSON.stringify(pulled(files)));
  const run = parseDiff(JSON.stringify(diff(files)));

  assert.equal(read.diff.files[0].rows[0].text, "a \ufffdb");
  assert.equal(read.diff.files[0].path, path);
  assert.equal(run.diff.files[0].rows[0].text, `a ${RLO}b`);
});

test("a pull request's file is drawn without what hides in its name, and asked for by it", () => {
  const path = `a${RLO}/b${RLO}.md`;
  const place = `${path}:2`;
  const item = { id: "C1", what: "", claim: "x", place, buttons: [] };
  const shown = pulled([file(path, [])]);
  shown.finish.groups[0].items = [item];

  const [folder, listed] = tree(shown);
  const [group] = finishRows(shown, shown.finish);
  const { parts, folds } = boxOf(
    note({ file: path, comment: { asked: false, code: `x${RLO}` } }),
    pull,
  );

  assert.deepEqual([folder.name, listed.name], ["a\ufffd", "b\ufffd.md"]);
  assert.equal(listed.path, path);
  assert.equal(group.items[0].place, "a\ufffd/b\ufffd.md:2");
  assert.ok(JSON.stringify([parts, folds]).includes("b\ufffd.md:2"));
  assert.ok(!JSON.stringify([parts, folds]).includes(RLO));
  assert.equal(pathShown(null, path), path);
  assert.equal(
    composerLabel({ kind: "comment" }, `Comment on ${path}:2`, pull),
    "Comment on a\ufffd/b\ufffd.md:2",
  );
});

test("headline gives a pull request's details, and says when it comes from a fork", () => {
  const own = headline(pulled());
  const fork = headline(pulled([changed], { pull: { ...pull, fork: true } }));

  assert.equal(own.line, "contoso/site#1 · by ada · fix → main");
  assert.equal(fork.line, `${own.line} · from a fork`);
  assert.ok(own.tooltip.startsWith("Correct the header"));
});

test("a pull request's composer adds or saves a comment, and offers nothing for a worker", () => {
  const labels = (mode, of) =>
    composerButtons(mode, false, of).map(({ label }) => label);

  const added = labels({ kind: "comment" }, pull);
  const saved = labels({ kind: "edit", id: "C1" }, pull);
  const line = composerLine({ kind: "comment" }, "", "", false, pull);

  assert.deepEqual(added, ["Add comment", "Cancel"]);
  assert.deepEqual(saved, ["Save comment", "Cancel"]);
  assert.ok(!line.includes("chooses"), line);
  assert.equal(labels({ kind: "comment" }, null)[0], "Fix it");
});

test("descriptionOf gives a pull request's text, and says why there's none", () => {
  const of = (extra) => descriptionOf({ ...pulled(), rounds: [], ...extra });
  const later = [summary(1), summary(2)];

  assert.deepEqual(of({ description: "# Why" }), { markdown: "# Why" });
  assert.deepEqual(of({ description: " \n" }), { says: "No description" });
  assert.match(of({ description: null }).says, /open the pull request's link/);
  assert.equal(
    of({ description: null, round: 1, rounds: later }).says,
    "Heelr kept no description for this round",
  );
  assert.equal(of({ pull: null, description: null }), null);
});

test("descriptionOf takes the answer of a heelr that gives no description", () => {
  const { description: _, ...older } = { ...pulled(), rounds: [] };

  assert.match(descriptionOf(older).says, /open the pull request's link/);
  assert.equal(descriptionOf({ ...older, pull: null }), null);
});

test("briefArgs asks for the brief in the review's space", () => {
  assert.deepEqual(briefArgs("sp1", "briefs/a.md"), [
    ...["state", "--file", "briefs/a.md", "--json", "--space", "sp1"],
  ]);
});

test("parseBrief makes the brief safe to draw, and says why it can't read it", () => {
  const file = { schema: 1, text: "Do `<run>` ![a](u)", cut: "the start" };
  const { cut: _, ...whole } = file;
  const read = (/** @type {unknown} */ printed) =>
    parseBrief(JSON.stringify(printed));

  assert.deepEqual(read(file), {
    markdown: "Do `<run>` !\u2060[a](u)",
    cut: "the start",
  });
  assert.equal(read(whole).cut, null);
  assert.deepEqual(parseBrief("no"), {
    error: "heelr printed something that isn't JSON",
  });
  assert.match(read({ ...file, schema: 2 }).error, /printed schema 2$/);
  assert.match(read({ schema: 1 }).error, /reads state schema 1/);
});

test("briefShown gives the brief under when the run started with it", () => {
  const brief = { run: "a", path: "briefs/a.md", started: null };
  const started = Date.UTC(2026, 11, 26, 4, 5, 6);
  const later = "What it was sent later isn't here.";

  const shown = briefShown({ ...brief, started }, { markdown: "x", cut: null });
  const cut = briefShown(brief, { markdown: "x", cut: "the first 256 KiB" });

  assert.deepEqual(shown, {
    heading: "Brief",
    line: `The run started with this at 2026-12-26 04:05 UTC. ${later}`,
    markdown: "x",
  });
  assert.equal(
    cut.line,
    `The run started with this. ${later} This is the first 256 KiB.`,
  );
});

test("briefShown says when there's no brief, and when it's loading or can't be read", () => {
  const brief = { run: "a", path: "briefs/a.md", started: 7 };
  const says = (/** @type {any[]} */ ...of) => briefShown(of[0], of[1]).says;

  assert.equal(says(null, null), "Heelr kept no brief for this round");
  assert.equal(says(null, { error: "x" }), says(undefined, null));
  assert.equal(says(brief, null), "Loading the brief");
  assert.equal(
    says(brief, { error: "it's gone" }),
    "Heelr couldn't read the brief: it's gone",
  );
});

test("startsOpen opens a brief only over no finding and no comment", () => {
  const on = (/** @type {any[]} */ ...threads) =>
    startsOpen(diff([changed], threads));

  assert.equal(on(), true);
  assert.equal(on(thread("F1")), true);
  assert.equal(on(thread("F3", { file: null, line: null })), false);
  assert.equal(on(comment("C2", { file: null, line: null })), false);
});

test("markdownShown leaves no image, and keeps where each one is from as a link", () => {
  const shown = (text) => markdownShown(text).replaceAll("\u2060", "<J>");

  assert.equal(shown("![a](u)"), "!<J>[a](u)");
  assert.equal(shown("![](u) ![r][x] ![r]"), "!<J>[image](u) !<J>[r][x] ![r]");
  assert.equal(shown("\\\\![a](u)"), "\\\\!<J>[a](u)");
  assert.equal(shown("[![a](u)](v) [![](u)][w]"), "[a](v) [image][w]");
  assert.equal(
    shown("[![a][b]](v) [![a][]][w] [![a]](v)"),
    "[a](v) [a][w] [a](v)",
  );
  assert.equal(shown("![![a](u)](v)"), "!<J>[a](v)");
  assert.equal(shown("![A\n> b]\n\n[a B]: u"), "!<J>[A\n> b]\n\n[a B]: u");
  assert.equal(shown("![a `]` b](u)"), "!<J>[a `]` b](u)");
  assert.equal(shown("![a [b] c](u)"), "!<J>[a [b] c](u)");
});

test("markdownShown leaves code as its author wrote it, unless it holds an image", () => {
  for (const code of [
    "`vec![1, 2]`",
    "`vec![1, 2]` and [a link](v)",
    "```rust\nlet a = vec![0.5];\n```\n\n[a](v) [b][w]\n\n[w]: u",
    "`let r = &x;` `&my_var;`",
  ])
    assert.equal(markdownShown(code), code);
  assert.equal(markdownShown("`![a](u)`"), "`!\u2060[a](u)`");
});

test("markdownShown reads a long run of marks in one pass", () => {
  const marks = "![".repeat(32_000);

  for (const text of [marks, `${marks}](u)`, `[${"\\[".repeat(32_000)}`]) {
    const before = Date.now();
    markdownShown(text);
    assert.ok(Date.now() - before < 200, text.slice(0, 6));
  }
});

test("markdownShown shows what hides, as a character or as a reference to one", () => {
  const shown = (text) => markdownShown(text).replaceAll("\u2060", "<J>");

  assert.equal(shown("a\u202eb\r\n\tc\u{e0041}"), "a\ufffdb\n\tc\ufffd");
  assert.equal(shown("&#x202e;&rlm;&#8204;"), "&<J>#x202e;&<J>rlm;&<J>#8204;");
  assert.equal(shown("@&#8203;ada &#x200B;&#X0200b;b&#08203;"), "@ada b");
  assert.equal(shown("!&#8203;[a](u) &#82&#8203;04;"), "!<J>[a](u) &<J>#8204;");
  assert.equal(
    shown("&lt;b&gt; &amp; a && b; &x"),
    "&lt;b&gt; &amp; a && b; &x",
  );
});

test("linkAsked gives the whole address, and opens a web one alone", () => {
  const web = linkAsked("https://example.com:8080/a@b?b=%20#c");
  const hidden = linkAsked("http://ex\u0430mple.com/\u202egnp");

  assert.deepEqual(web, {
    address: "https://example.com:8080/a@b?b=%20#c",
    opens: true,
    says: "This link goes to example.com:8080",
  });
  assert.equal(hidden.address, "http://ex%D0%B0mple.com/%E2%80%AEgnp");
  for (const url of [
    "javascript:alert(1)",
    "file:///etc",
    "docs/x.md",
    "https://",
    " http://x",
  ])
    assert.equal(linkAsked(url).opens, false, url);
  assert.match(linkAsked("mailto:ada@example.com").says, /only http and https/);
  assert.match(linkAsked("").says, /doesn't say where/);
});

test("linkAsked names no host longer than one can be, so the bar keeps its height", () => {
  const of = (length) => linkAsked(`https://${"a".repeat(length)}:65535/x`);

  assert.equal(of(253).opens, true);
  assert.equal(of(254).opens, false);
  assert.equal(
    of(60_000).says,
    "Heelr doesn't open a link whose host is longer than a host can be",
  );
});

test("linkAsked opens no link that puts a user name before its host", () => {
  for (const url of [
    "https://contoso@example.com/x",
    "https://contoso:x@example.com",
    "https://contoso\\@example.com",
    "https://@example.com",
  ]) {
    assert.equal(linkAsked(url).opens, false, url);
    assert.match(linkAsked(url).says, /a user name before its host/, url);
  }
  assert.match(linkAsked("https://a.example?x@b").says, /goes to a\.example$/);
  assert.equal(
    linkAsked("https://a.example/\\").address,
    "https://a.example/%5C",
  );
});

test("the overview says when nobody has commented, in a run and a pull request", () => {
  const none = (diff) => filePage(diff, null, { shown: {}, caps: {} })[0].text;
  const empty = pulled([changed], { threads: [] });

  assert.equal(none(empty), "No comments yet");
  assert.equal(none({ ...empty, pull: null }), "No comments yet");
  assert.equal(saysFor(null).onChange, "Add comment");
  assert.equal(saysFor(null).above, "Brief");
  assert.equal(saysFor(pulled().pull).above, "Description");
  assert.equal(OVERVIEW, "Overview");
});

test("markFor puts the mark where showing it scrolls to a place, within the page", () => {
  const at = { offset: 100, viewport: 200, content: 1000 };

  assert.equal(markFor(40, at), 40);
  assert.equal(markFor(300, at), 300 + 200 - DOCUMENT_MARK);
  assert.equal(markFor(5000, at), 1000 - DOCUMENT_MARK);
  assert.equal(markFor(-10, at), 0);
});

test("a pull request's words say its comments are yours, and a run's stay as they are", () => {
  const list = pulled().finish;

  const [group] = rail(pulled());
  const [empty] = finishRows(pulled(), list);

  assert.equal(group.title, "Your comments");
  assert.equal(empty.empty, "You've written no comments");
  assert.equal(standsAt(note(), pull), "Only you see it");
  assert.equal(
    outcomeOf(list, pull),
    "Nothing is posted yet. Your comments stay here, where only you see them",
  );
  assert.equal(outcomeOf(list, null), "Nothing is posted yet");
  for (const says of [saysFor(null), saysFor(pull)]) {
    assert.equal(says.onFile, "Comment on file");
    assert.match(says.side, /^Which side is the comment on\?/);
  }
  assert.match(saysFor(pull).choose, /^Choose a comment first/);
});

test("finishing a pull request never takes the accent, because it does nothing yet", () => {
  const empty = pulled([changed], { threads: [] });

  assert.equal(finishControl(empty).next, false);
  assert.equal(finishControl({ ...empty, pull: null }).next, true);
});

test("the keys that decide do nothing in a pull request, and the rest work", () => {
  const does = (key) => keyAction(key, {}, false, pull);

  assert.deepEqual(["f", "l", "a", "u", "m"].map(does), Array(5).fill(null));
  for (const key of ["e", "r", "n", "p", "j", "v", "s"])
    assert.equal(does(key), keyAction(key, {}), key);
});

test("a pull request's help lists its keys, and no word of a worker", () => {
  const keys = pullKeys();
  const names = keys.map(([name]) => name);

  assert.deepEqual(helpOverlay(null, pull).props.keys, keys);
  assert.equal("keys" in helpOverlay(null).props, false);
  for (const gone of ["f / l", "a", "e / u", "m"])
    assert.ok(!names.includes(gone), gone);
  assert.ok(names.includes("e / r") && names.includes("j / k"));
  assert.match(keys.find(([name]) => name === "b")[1], /the description/);
  assert.match(keys.find(([name]) => name === "Esc")[1], /a link's address/);
  assert.doesNotMatch(
    JSON.stringify(keys),
    /worker|finding|note|thread|decision|send/i,
  );
});

test("roundRows counts a pull request's comments, and none as open", () => {
  const [one] = roundRows([summary(1, { comments: 1, open: 1 })], pull);
  const [two] = roundRows([summary(1, { comments: 2, open: 2 })], pull);

  assert.match(JSON.stringify(one), /1 comment"/);
  assert.match(JSON.stringify(two), /2 comments"/);
  assert.equal(one.open, "");
});

test("markdownMode shows a pull request's document as its source alone", () => {
  assert.equal(markdownMode("rendered", pull), "source");
  assert.equal(markdownMode("rendered", null), "rendered");
});

test("notReviewed says how to open a pull request again once its folder is gone", () => {
  const gone = "Error: no space given: pass --space, or run this in a terminal";

  assert.match(
    notReviewed(gone, true) ?? "",
    /Open it again from Review a pull/,
  );
  assert.equal(notReviewed("Error: disk full", true), null);
  assert.equal(notReviewed(gone), null);
});

test("a suggestion on a pull request's line keeps what the file has, and is drawn safely", () => {
  const code = `let a = "${RLO}\u200c";`;
  const read = parseDiff(
    JSON.stringify(pulled([file("a.rs", [row("added", null, 1, code)])])),
  ).diff;

  const block = suggestion(read, { file: "a.rs", line: 1, end: 1, old: false });
  const mine = note({ file: "a.rs", claim: block });
  read.threads = [mine];
  const item = { id: "C1", what: "", claim: block, place: "a.rs:1" };
  const list = {
    groups: [{ to: "you", title: "Your comments", items: [item] }],
  };
  const drawn = JSON.stringify([
    boxOf(mine, pull),
    rail(read),
    finishRows(read, list)[0].items[0].claim,
  ]);

  assert.equal(block, `\`\`\`suggestion\n${code}\n\`\`\``);
  assert.equal(drawn.includes(RLO) || drawn.includes("\u200c"), false);
  assert.equal(drawn.split("\ufffd\ufffd").length, 4);
});

test("a \\r at the end is dropped from a pull request's line, and shown in a file's name", () => {
  const files = [file("safe.rs\r", [row("added", null, 1, "a\r")])];
  const read = parseDiff(JSON.stringify(pulled(files))).diff;

  assert.equal(read.files[0].rows[0].text, "a");
  assert.equal(linesShown(pull, "a\r\nb\r"), "a\nb");
  assert.equal(tree(read)[0].name, "safe.rs\ufffd");
  assert.equal(pathShown(pull, "safe.rs\r"), "safe.rs\ufffd");
});

test("linesShown keeps a text's lines, and a run's text as it is", () => {
  assert.equal(linesShown(pull, `a\n${RLO}b`), "a\n\ufffdb");
  assert.equal(linesShown(null, `a\n${RLO}b`), `a\n${RLO}b`);
});

/** What heelr gives of a pull request's pushes, changed by `some`. */
const pushes = (some = {}) =>
  pulled([changed], {
    pushes: {
      asked: 1000,
      next: 5000,
      over: null,
      new: null,
      why: null,
      ...some,
    },
  });

test("asksPushes asks once the time heelr gave has come, or the clock was set back", () => {
  assert.equal(asksPushes(pushes(), 4999), false);
  assert.equal(asksPushes(pushes(), 5000), true);
  assert.equal(asksPushes(pushes(), 999), true);
});

test("asksPushes asks nothing of a run, of one that's over, or before the first diff", () => {
  assert.equal(asksPushes(pushes({ next: null }), 9000), false);
  assert.equal(asksPushes(diff([changed]), 9000), false);
  assert.equal(asksPushes(null, 9000), false);
});

test("pushedArgs and fetchArgs name the folder to check and the link to open again", () => {
  assert.deepEqual(pushedArgs("/r/pr-1/pr-1"), [
    "pr",
    "pushed",
    "--folder",
    "/r/pr-1/pr-1",
  ]);
  assert.deepEqual(fetchArgs(pull.url), ["pr", "review", "--json", pull.url]);
});

test("pushesLine counts new commits, and names a force-push, whose count isn't known", () => {
  const says = (commits, forced = false) =>
    pushesLine(pushes({ new: { commits, forced } }));

  assert.deepEqual(says(3), { text: "3 new commits", shows: true });
  assert.equal(says(1).text, "1 new commit");
  assert.equal(says(null).text, "New commits");
  assert.equal(says(null, true).text, "New commits, after a force-push");
});

test("pushesLine says why a check failed once, and never over a push to show", () => {
  const why = "gh is signed out";
  const pushed = { commits: 2, forced: false };

  assert.deepEqual(pushesLine(pushes({ why })), {
    text: "Can't look for new commits, and tries again later: gh is signed out",
    shows: false,
  });
  assert.equal(pushesLine(pushes({ why, new: pushed })).text, "2 new commits");
});

test("pushesLine says what stopped a check that heelr kept nothing of", () => {
  const { asked } = /** @type {any} */ (pushes().pushes);
  const result = { code: 1, stderr: "can't write the state\n" };
  const failed = checkError(result, asked, "a");
  const line = pushesLine(pushes(), failed, "a");
  const kept = pushesLine(pushes({ why: "gh is signed out" }), failed, "a");

  assert.ok(line?.text.endsWith(": can't write the state"), line?.text);
  assert.ok(kept?.text.endsWith(": gh is signed out"), kept?.text);
  assert.equal(pushesLine(pushes(), failed, "b"), null);
  assert.equal(checkError({ code: 0, stderr: "a warning" }, asked, "a"), null);
  assert.equal(checkError(null, asked, "a"), null);
});

test("pushesLine drops a check's error once GitHub was asked again", () => {
  const failed = checkError({ code: 1, stderr: "can't write" }, 500, "a");
  const line = (/** @type {number} */ asked) =>
    pushesLine(pushes({ over: "merged", next: null, asked }), failed, "a");

  assert.ok(line(500));
  assert.equal(line(501), null);
});

test("startedAnew says how to open a review that's in another folder, and no other", () => {
  const printed = JSON.stringify({ folder: "/prs/new" });

  assert.ok(startedAnew(printed, "/prs/old", pull.url)?.endsWith(pull.url));
  assert.equal(startedAnew(printed, "/prs/new", pull.url), null);
  assert.equal(startedAnew("not JSON", "/prs/old", pull.url), null);
});

test("pushesLine says why the checks stopped, beside a push to show", () => {
  const why = "contoso/site is private";
  const stopped = `Heelr no longer looks for new commits: ${why}`;
  const pushed = { commits: 2, forced: false };

  assert.deepEqual(pushesLine(pushes({ why, next: null })), {
    text: stopped,
    shows: false,
  });
  assert.equal(
    pushesLine(pushes({ why, next: null, new: pushed })).text,
    `2 new commits · ${stopped}`,
  );
  const over = pushesLine(pushes({ why, next: null, over: "merged" }));
  assert.equal(over?.text, `Can't ask GitHub: ${why}`);
});

test("pushesLine says nothing with no news, and nothing for a run", () => {
  assert.equal(pushesLine(pushes()), null);
  assert.equal(pushesLine(pushes({ next: null, over: "merged" })), null);
  assert.equal(pushesLine(diff([changed])), null);
});

test("headline says that a pull request is over, after its number", () => {
  const { line, steady } = headline(pushes({ over: "merged", next: null }));

  assert.equal(line, "contoso/site#1 · merged · by ada · fix → main");
  assert.equal(steady, headline(pushes()).line);
});

/** A diff with one check for each state, named by its place, as heelr sorts them. */
const checked = (/** @type {string[]} */ states, more = false, some = {}) =>
  pushes({
    checks: {
      list: states.map((state, at) => ({
        name: `check ${at}`,
        workflow: "CI (push)",
        state,
        says: state,
        url: `https://example.com/${at}`,
      })),
      more,
    },
    ...some,
  });
const many = (/** @type {string} */ state, /** @type {number} */ count) =>
  Array(count).fill(state);
/** The same diff with a round after the one it shows. */
const earlier = (/** @type {any} */ of) => ({
  ...of,
  rounds: [{ n: of.round }, { n: of.round + 1 }],
});

test("checksSays counts the most urgent state alone, and nothing with no checks", () => {
  const says = (/** @type {string[]} */ ...states) =>
    checksSays(checked(states));

  assert.deepEqual(says("failed", "failed", "running", "passed"), {
    state: "failed",
    text: "2 checks failed",
  });
  assert.equal(says("running", "unknown", "passed")?.text, "1 check running");
  assert.equal(says("unknown", "passed")?.text, "1 check unclear");
  assert.equal(says("passed", "skipped")?.text, "Checks passed");
  assert.equal(says("skipped")?.text, "Checks skipped");
  for (const none of [says(), checksSays(pushes()), checksSays(diff([]))])
    assert.equal(none, null);
});

test("checksSays says when it read a part, and nothing of another round's commit", () => {
  const part = checksSays(checked(["passed"], true));

  assert.equal(part?.text, "Checks passed in the first 100");
  assert.equal(checksSays(earlier(checked(["passed"]))), null);
});

/** The rows of the list of checks, with the ones in `open` open, for text 400 pixels wide. */
const rowsOf = (
  /** @type {any} */ of,
  all = false,
  /** @type {string[]} */ open = [],
) =>
  checkRows(of, {
    all,
    open: Object.fromEntries(open.map((key) => [key, true])),
    width: 400,
  });
/** A diff with these checks, each of which changes one that failed. */
const checksOf = (/** @type {object[]} */ ...some) => {
  const of = checked(some.map(() => "failed"));
  const { list } = /** @type {any} */ (of).pushes.checks;
  some.forEach((it, at) => Object.assign(list[at], it));
  return of;
};
/** What the one check of `some` shows once it's opened. */
const opened = (/** @type {object} */ some) => {
  const of = checksOf(some);
  return rowsOf(of, false, [rowsOf(of)[0].key])[1]?.part;
};

test("checkRows lists what failed or runs, and folds the rest under its counts", () => {
  const states = ["failed", "running", ...many("passed", 27), "skipped"];

  const rows = rowsOf(checked(states), false);
  const all = rowsOf(checked(states), true);

  const folded = "Show 28 checks: 27 passed, 1 skipped";
  assert.deepEqual(texts(rows), ["check 0", "check 1", folded]);
  assert.equal(rows[0].check?.says, "failed");
  assert.equal(new Set(all.map(({ key }) => key)).size, 31);
  assert.equal(all.at(-1)?.text, "Show fewer checks");
});

test("checkRows lists a few of many failures, and counts the others", () => {
  const rows = rowsOf(checked([...many("failed", 30), "unknown"]), false);

  assert.equal(rows.length, CHECKS_SHOWN + 1);
  assert.equal(rows.at(-1)?.text, "Show 23 checks: 22 failed, 1 unknown");
  assert.equal(rowsOf(checked(["failed"]), false).length, 1);
});

test("checkRows says why it lists none, and that there are more than heelr reads", () => {
  const only = (/** @type {any} */ of) => texts(rowsOf(of, false)).at(-1);

  assert.equal(only(checked([])), "This commit has none");
  assert.equal(only(pushes()), "Heelr hasn't read them yet");
  assert.equal(only(pushes({ checks_why: "no" })), "Heelr couldn't read them");
  assert.match(only(checked(["failed"], true)) ?? "", /more than the 100/);
  assert.deepEqual(rowsOf(earlier(checked(["failed"])), false), []);
  assert.deepEqual(rowsOf(diff([changed]), false), []);
});

test("canRefresh is false while GitHub is asked of this review, and while a push is fetched", () => {
  const refreshing = new Map([["one", false]]);
  const fetching = new Map([["two", null]]);
  const can = (/** @type {string} */ review) =>
    canRefresh({ refreshing, fetching }, review);

  assert.equal(can("one"), false);
  assert.equal(can("two"), false);
  assert.equal(can("three"), true);
});

test("isFetching is true of its own review alone, and until the fetch has ended", () => {
  const fetching = new Map([
    ["one", null],
    ["two", "GitHub gave no pull request"],
  ]);

  assert.equal(isFetching(fetching, "one"), true);
  assert.equal(isFetching(fetching, "two"), false);
  assert.equal(isFetching(fetching, "three"), false);
});

test("checkedSays gives the time of the last checks, or that it couldn't check, and why", () => {
  const read_at = new Date(2027, 0, 2, 9, 5, 7).getTime();
  const says = (/** @type {object} */ some, .../** @type {any[]} */ rest) =>
    Object.values(checkedSays(pushes({ read_at, ...some }), ...rest));
  const late = [{ why: "no home.", at: 1000, review: "one" }, "one"];

  const [good, last] = ["Checked at 09:05:07", "Last checked at 09:05:07"];
  const cant = "Couldn't check";
  assert.deepEqual(says({}, false), [good, null]);
  assert.deepEqual(says({ why: "a", checks_why: "b" }), [cant, `a. ${last}`]);
  assert.deepEqual(says({ checks_why: "b", read_at: null }), [cant, "b"]);
  assert.deepEqual(says({}, false, ...late), [cant, `no home. ${last}`]);
  assert.deepEqual(says({ why: "a" }, true), ["Checking", null]);
  assert.deepEqual(says({ read_at: null }), ["", null]);
});

test("pushesLine says the checks can't be read, beside a push and under no other failure", () => {
  const unread = { checks_why: "GitHub gave none" };
  const says = "Can't read the checks: GitHub gave none";
  const pushed = { commits: 2, forced: false };

  const alone = pushesLine(pushes(unread));
  const beside = pushesLine(pushes({ ...unread, new: pushed }));
  const under = pushesLine(pushes({ ...unread, why: "no" }));

  assert.deepEqual(alone, { text: says, shows: false });
  assert.deepEqual(beside, { text: `2 new commits · ${says}`, shows: true });
  assert.equal(under?.text.includes(says), false);
});

test("pushesLine says it's checking in place of a failure while you refresh", () => {
  const says = (/** @type {object} */ some, had = true) =>
    pushesLine(pushes({ checks_why: "a", ...some }), null, null, had)?.text;
  const pushed = { commits: 2, forced: false };

  assert.equal(says({}), "Checking");
  assert.equal(says({}, false), undefined);
  assert.equal(says({ checks_why: null }), "Checking");
  assert.equal(says({ new: pushed }), "2 new commits");
  assert.equal(says({ new: pushed, why: "b", next: null }), "2 new commits");
});

test("pushedArgs asks at once only when told to", () => {
  const due = ["pr", "pushed", "--folder", "/pr"];

  assert.deepEqual(pushedArgs("/pr"), due);
  assert.deepEqual(pushedArgs("/pr", true), [...due, "--now"]);
});

test("spins is true for a thread the worker has, and only while the worker works", () => {
  const fix = thread("F1", { group: "waiting" });
  const ask = thread("F2", { group: "waiting", asking: true });
  const fixing = { fixing: true, answering: false };
  const answering = { fixing: false, answering: true };

  assert.deepEqual([spins(fix, fixing), spins(ask, fixing)], [true, false]);
  assert.deepEqual(
    [spins(fix, answering), spins(ask, answering)],
    [false, true],
  );
  assert.equal(spins(fix, undefined), true);
  assert.equal(spins(thread("F3"), fixing), false);
});

test("spins is true for a question whose thread has a fix that the worker makes", () => {
  const both = thread("F1", { group: "waiting", asking: true, owed: true });
  const on = (
    /** @type {boolean} */ fixing,
    /** @type {boolean} */ answering,
  ) => spins(both, { fixing, answering });

  assert.deepEqual([on(true, false), on(false, true)], [true, true]);
  assert.equal(on(false, false), false);
});

test("checkRows names the step that failed after the check, and counts the others", () => {
  const text = (/** @type {object} */ some) => rowsOf(checksOf(some))[0].text;
  const step = "Run half";

  assert.equal(text({ name: "test", step, more_steps: 0 }), "test · Run half");
  assert.equal(
    text({ name: "test", step, more_steps: 2 }),
    "test · Run half and 2 more",
  );
  assert.equal(text({ name: "test", step: null, more_steps: 0 }), "test");
});

test("checkRows opens each check you opened, and one with nothing to show never", () => {
  const of = checksOf({}, {}, { url: null }, { url: null, message: "Why" });
  const keys = rowsOf(of).map(({ key }) => key);

  const rows = rowsOf(of, false, [keys[1], keys[2], keys[3]]);

  assert.deepEqual(
    rows.map(({ text, open, part }) => [text, open, part !== undefined]),
    [
      ["check 0", false, false],
      ["check 1", true, false],
      ["", undefined, true],
      ["check 2", undefined, false],
      ["check 3", true, false],
      ["", undefined, true],
    ],
  );
  assert.equal(new Set(rows.map(({ key }) => key)).size, 6);
  const [one, twin] = rowsOf(checksOf({ name: "a" }, { name: "a" }));
  assert.notEqual(one.key, twin.key);
});

test("checkRows keeps a check open once it ran again, and lists it once it passed", () => {
  const before = checksOf({ name: "build" });
  const open = [rowsOf(before)[0].key];
  const url = "https://example.com/again";
  const after = checksOf({ name: "build", url, state: "passed" }, {});

  const rows = rowsOf(after, false, open);

  assert.deepEqual(texts(rows), ["build", "", "check 1"]);
  assert.equal(rows[1].part?.opens, url);
  assert.deepEqual(texts(rowsOf(after)), ["check 1", "Show 1 check: 1 passed"]);
});

test("an opened check shows its message, then its address, with what opens it", () => {
  const url = "https://example.com/0";

  const both = opened({ message: "2 tests failed" });
  const alone = opened({ url: null, message: "2 tests failed" });

  const line = (/** @type {string} */ text, /** @type {boolean} */ muted) => ({
    rows: [text],
    tall: 18,
    muted,
  });
  assert.deepEqual(both, {
    said: [line("2 tests failed", false), line(url, true)],
    opens: url,
    height: 24 + 24 + 30,
  });
  assert.deepEqual(alone, {
    said: [line("2 tests failed", false)],
    opens: null,
    height: 24,
  });
});

test("an opened check says why its address can't be opened, and gives no button", () => {
  const part = opened({ url: "javascript:alert" });

  const [why, address] = part?.said ?? [];
  assert.match(why.rows.join(""), /^Heelr opens only http and https/);
  assert.deepEqual(address.rows, ["javascript:alert"]);
  assert.equal(part?.opens, null);
});

test("an opened check's long text keeps every word, and scrolls past 12 rows", () => {
  const message = "a header that is not formatted ".repeat(16).trim();
  const url = `https://example.com/${"a\u202e".repeat(200)}`;

  const part = opened({ message, url });

  const [words, address] = part?.said ?? [];
  assert.equal(words.rows.join(""), message);
  assert.equal(address.rows.join(""), url.replaceAll("\u202e", "%E2%80%AE"));
  assert.ok(words.rows.length > 6 && address.rows.length > 12);
  assert.deepEqual([words.tall, address.tall], [18 * words.rows.length, 216]);
});

test("openPlace is where the open check you read starts, and never one at the screen's edge", () => {
  const rows = ["a", "opened|a", "b", "opened|b"].map((key) => ({ key }));
  const place = (/** @type {number} */ offset, viewport = 100) =>
    openPlace(rows, [24, 48, 24, 48], 10, { offset, viewport });

  assert.deepEqual(place(0), { row: 1, from: 34 });
  assert.equal(place(50), null);
  assert.deepEqual(place(50, 60), { row: 1, from: -16 });
  assert.deepEqual(place(60), { row: 3, from: 46 });
  assert.equal(place(0, 30), null);
});
