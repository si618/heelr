// Everything the review surface decides. This file imports nothing from the app, so
// `node --test` runs it. main.js only turns what these functions return into elements.
import Prism from "./prism.js";

// The types of what `heelr review diff --json` prints, which `just types` writes from the
// CLI's own. They're read by `just typecheck` alone: the installed mod has no such file.
/** @typedef {import("../types/heelr").RunBrief} RunBrief */
/** @typedef {import("../types/heelr").ReviewDiff} ReviewDiff */
/** @typedef {import("../types/heelr").DiffFile} DiffFile */
/** @typedef {import("../types/heelr").DiffRow} DiffRow */
/** @typedef {import("../types/heelr").Thread} Thread */
/** @typedef {import("../types/heelr").FinishList} FinishList */
/** @typedef {import("../types/heelr").Action} Action */
/** @typedef {import("../types/heelr").Comment} Comment */
/** @typedef {import("../types/heelr").Sent} Sent */
/** @typedef {import("../types/heelr").Submitted} Submitted */

/**
 * What a comment is about: a line of a file or a range of them on one side of the diff,
 * a whole file, or with no file the round. `end` is the last line of a range, and
 * `anchor` the line of it that was clicked first.
 * @typedef {{ file: string | null, line: number | null, end?: number | null, old: boolean, anchor?: number }} Place
 */

/**
 * A place on a line of a file, or on a range of them.
 * @typedef {Place & { file: string, line: number }} LinePlace
 */

/**
 * What a command takes to name the review: its space, and a folder in its worktree. A
 * pull request has no space.
 * @typedef {{ space: string | null, folder: string | null }} Target
 */

/**
 * A short word in a border, with the theme colour it's drawn in.
 * @typedef {{ text: string, colour: string }} Chip
 */

/**
 * One item of the diff pane: a row of the diff, with `text` and its line numbers, a
 * thread under its row, or a message. `kind` says which.
 * @typedef {{ key: string, kind: DiffRow["kind"], text: string, old: string, new: string }} RowItem
 * @typedef {{ key: string, kind: "thread", id: string }} ThreadItem
 * @typedef {{ key: string, kind: "message", text: string }} MessageItem
 * @typedef {RowItem | ThreadItem | MessageItem} Item
 */

/**
 * A run of lines a file's diff doesn't show. `from` and `to` are its first and last line
 * in the round's snapshot. `to` and `count` are null after a file's last row, where only
 * heelr knows how many lines follow. `text` is what git says the lines after it are in.
 * @typedef {{ key: string, kind: "gap", from: number, to: number | null, count: number | null, text: string }} GapItem
 */

/**
 * One item of the page, which holds one file of the round, or the comments on the round:
 * a gap, what [`lines`] gives for a row, or `cut`, the rows of a long file that aren't
 * drawn yet. Each names its file in `path`, which is empty on the round's page, and a
 * `key` that is its own within that file.
 * @typedef {{ key: string, kind: "cut", count: number, hides: PageMark }} CutItem
 * @typedef {(Item | GapItem | CutItem) & { path: string }} PageItem
 * @typedef {RowItem & { path: string }} PageLine
 * @typedef {{ key: string, kind: "pair", path: string, left: PageLine | null, right: PageLine | null }} PairItem
 * @typedef {[number, number]} Span
 * @typedef {{ removed: { key: string, text: string }, added: { key: string, text: string } }} Partners
 */

/**
 * What the engineer has asked to see of each file. `shown` holds, for a file, the lines
 * of its gaps they asked for, and `caps` how many of a long file's items are drawn. `all`
 * holds each file they asked for every line of, and `refused` is the held file heelr
 * couldn't send the rows of.
 * @typedef {{ shown: Record<string, number[]>, caps: Record<string, number>, all?: Record<string, boolean>, refused?: string | null }} PageView
 */

/**
 * A row of the list of files: a folder, which a click opens and closes, or a file.
 * `depth` counts the folders it's drawn under.
 * @typedef {{ key: string, kind: "folder", path: string, name: string, depth: number, open: boolean }} FolderRow
 * @typedef {ReturnType<typeof fileRows>[number] & { key: string, kind: "file", depth: number, viewed: boolean }} FileRow
 * @typedef {FolderRow | FileRow} TreeRow
 */

/**
 * What the list of files shows: the text files are filtered by, the folders the
 * engineer closed, for each file they marked as viewed what [`stamp`] gave for it then,
 * and what [`stamps`] gives for the round now.
 * @typedef {{ filter?: string, closed?: Record<string, boolean>, viewed?: Record<string, string>, stamps?: Record<string, string> }} TreeLook
 */

/** @typedef {import("../types/heelr").PullRequest | null | undefined} Pull Null for a run. */

/** What the pane says for a run, then what it says otherwise for a pull request. */
const RUN_SAYS = {
  add: "Fix it",
  save: "Save comment",
  sending: "Sending",
  keep: "Send what you're writing first, or cancel it",
  choose: "Choose a thread first: n goes to the next one",
  onFile: "Comment on file",
  onChange: "Add comment",
  above: "Brief",
  none: "No comments yet",
  mine: "In your review",
  stands: "Sent when you finish the review",
  count: "comment",
  side: "Which side is the comment on? · Esc closes",
};
const PULL_SAYS = {
  ...RUN_SAYS,
  add: "Add comment",
  sending: "Saving",
  keep: "Save what you're writing first, or cancel it",
  choose: "Choose a comment first: n goes to the next one",
  mine: "Your comments",
  above: "Description",
  stands: "Only you see it",
};

/** @param {Pull} pull */
export const saysFor = (pull) => (pull ? PULL_SAYS : RUN_SAYS);

// What draws an emoji, and what `is_unseen` in the CLI's `text.rs` lists: Unicode's ignorable
// characters and separators, with the control characters but a tab.
const EMOJI =
  "[\\u2190-\\u21ff\\u2300-\\u23ff\\u25a0-\\u27bf\\u2900-\\u297f\\u2b00-\\u2bff\\u{1f000}-\\u{1faff}]";
const UNSEEN = new RegExp(
  `((?<=${EMOJI})\\ufe0f|(?<=${EMOJI}\\ufe0f?)\\u200d(?=${EMOJI}))|(?!\\t)\\p{Cc}|\\p{DI}|[\\u2028\\u2029\\ufff9-\\ufffb]`,
  "gu",
);

/**
 * A stranger's text with a `�` for each character that hides or turns the text around it,
 * as `heelr review diff` prints it in a terminal.
 * @param {string} text
 */
export const unhidden = (text) =>
  text.replace(UNSEEN, (_, draws) => draws ?? "\ufffd");

/** The page of the round as a whole, at the top of the list. */
export const OVERVIEW = "Overview";

/** {@link unhidden} for a line, without the `\r` that Windows ends one with. @param {string} line */
const lineShown = (line) => unhidden(line.replace(/\r$/, ""));

/**
 * Text that holds a file's path, as the pane draws it. A command takes the path itself.
 * @param {Pull} pull
 * @param {string} text
 */
export const pathShown = (pull, text) => (pull ? unhidden(text) : text);

/**
 * Text of several lines, as the pane draws it, such as a comment that suggests a stranger's code.
 * @param {Pull | boolean} pull
 * @param {string} text
 */
export const linesShown = (pull, text) =>
  pull ? text.split("\n").map(lineShown).join("\n") : text;

/** The version of `heelr review diff --json` this mod reads. */
export const SCHEMA = 1;

/**
 * Reads the output of `heelr review diff --json`.
 * @param {string} stdout
 * @returns {{ ok: true, diff: ReviewDiff } | { ok: false, error: string }}
 */
export function parseDiff(stdout) {
  let diff;
  try {
    diff = JSON.parse(stdout);
  } catch {
    return { ok: false, error: "heelr printed something that isn't JSON" };
  }
  if (diff?.schema !== SCHEMA) {
    return {
      ok: false,
      error: `this mod reads review schema ${SCHEMA}, and heelr printed schema ${diff?.schema}`,
    };
  }
  if (!Array.isArray(diff.files) || !Array.isArray(diff.threads)) {
    return { ok: false, error: "the diff has no list of files or of findings" };
  }
  // Each line is drawn from `text`, and a suggestion takes what the file has from `raw`.
  if (diff.pull)
    for (const row of diff.files.flatMap((/** @type {DiffFile} */ f) => f.rows))
      Object.assign(row, { raw: row.text, text: lineShown(row.text) });
  return { ok: true, diff };
}

/**
 * The review the props name, where a folder alone is a pull request's. Without props it's the
 * shown space's, in the folder its terminals start in, and `null` when no space fits.
 * @param {{ folder?: string, space?: string } | null | undefined} props
 * @param {{ id: string, active: boolean, folder: string, machine: string | null }[]} spaces
 */
export function target(props, spaces) {
  if (props?.folder && !props.space)
    return { space: null, machine: null, folder: props.folder };
  const space = props?.space
    ? spaces.find((s) => s.id === props.space)
    : spaces.find((s) => s.active);
  if (!space) return null;
  return {
    space: space.id,
    machine: space.machine ?? null,
    folder: props?.folder || space.folder || null,
  };
}

/**
 * The arguments that ask heelr for a round's diff. The folder is an argument, because the
 * CLI runs in the machine's home folder. `round` is null for the latest.
 * `expand` names each file to print every line of, for the gaps the engineer opened.
 * `rows` names each file to print the rows of whatever the diff weighs: heelr leaves the
 * largest files' rows out of a large diff, and marks each `held`.
 * @param {Target} target
 * @param {number | null} round
 * @param {string[]} [expand]
 * @param {string[]} [rows]
 */
export function diffArgs(target, round, expand = [], rows = []) {
  const args = reviewArgs(target, "diff");
  if (round !== null) args.push("--round", String(round));
  // One argument each, so a path that starts with a dash isn't read as a flag.
  for (const path of expand) args.push(`--expand=${path}`);
  for (const path of rows) args.push(`--rows=${path}`);
  return args;
}

/**
 * The file to ask heelr for the rows of: the shown one when heelr held its rows back, and
 * the one already asked for while it's still the one shown, so its rows stay. No other
 * file's rows are asked for, so a large file isn't read again once you leave it. A file
 * heelr couldn't send the rows of isn't asked for again while it's shown: the call that
 * names it fails, and takes the files' tree with it.
 * @param {DiffFile | undefined} shown
 * @param {string | null} asked
 * @param {string | null} [refused]
 */
export function rowsWanted(shown, asked, refused = null) {
  if (shown?.held) return shown.path === refused ? null : shown.path;
  return shown !== undefined && shown.path === asked ? asked : null;
}

/**
 * The file heelr couldn't send the rows of, until another file is shown. Showing the
 * file again then asks for its rows again.
 * @param {DiffFile | undefined} shown
 * @param {string | null} refused
 */
export function refusedStill(shown, refused) {
  return shown !== undefined && shown.path !== refused ? null : refused;
}

/**
 * Whether the page waits for the shown file's rows: heelr held them back, and can still
 * send them.
 * @param {DiffFile | undefined} shown
 * @param {string | null} refused
 */
export function awaitsRows(shown, refused) {
  return shown?.held === true && !shown.too_large && shown.path !== refused;
}

/**
 * What the foot says when heelr couldn't send a held file's rows.
 * @param {string} path
 * @param {string} error
 */
export const refusedNote = (path, error) =>
  `heelr couldn't send the lines of ${path}: ${error}`;

/**
 * The place a comment on an item of the diff pane is about, or null for an item that
 * holds no line: a hunk's heading, a finding, or a comment. A removed line is counted in
 * the base, under the name the file had there.
 * @param {ReviewDiff} diff
 * @param {string | null} path
 * @param {string} key
 */
export function placeOfRow(diff, path, key) {
  const at = rowAt(diff, path, key);
  if (!at || !isLine(at.row)) return null;
  const { file, row } = at;
  return row.kind === "removed"
    ? { file: file.old_path ?? file.path, line: row.old, old: true }
    : { file: file.path, line: row.new, old: false };
}

/**
 * The row an item of the diff pane draws, with its file, or null for an item that draws
 * none: a finding, a comment, a message, or a row of a file the diff doesn't have.
 * @param {ReviewDiff} diff
 * @param {string | null} path
 * @param {string} key
 */
function rowAt(diff, path, key) {
  const file = diff.files.find((f) => f.path === path);
  const index = /^row-(\d+)$/.exec(key)?.[1];
  const row =
    file && index !== undefined ? file.rows[Number(index)] : undefined;
  return file && row ? { file, row } : null;
}

/**
 * The last line a place on `line` covers, which is that line unless it has a later `end`.
 * @param {number} line
 * @param {number | null | undefined} end
 */
const lastLine = (line, end) =>
  typeof end === "number" && end > line ? end : line;

/** The last line a place covers, or null for a place on a whole file or on the round. */
const lastOf = (/** @type {Place} */ place) =>
  place.line === null ? null : lastLine(place.line, place.end);

/**
 * Whether a place is on a line of a file. A place on a whole file or on the round isn't.
 * @param {Place | null} place
 * @returns {place is LinePlace}
 */
const onLine = (place) =>
  Boolean(place?.file) && typeof place?.line === "number";

// The line a row holds on one side of the diff, or null when it holds none there: a
// hunk's heading holds none, and a line the change kept is on both sides.
const lineOn = (/** @type {DiffRow} */ row, /** @type {boolean} */ old) =>
  (old ? row.old : row.new) ?? null;

/**
 * The line of each side that a row of the page holds. They're numbers and not the row's
 * key, because a refresh that brings more of the file gives its rows other keys.
 * @typedef {{ path: string, old: number | null, new: number | null, split: boolean }} Lines
 */

/**
 * The line an item of the diff pane holds on the side `place` is on, or null: for an
 * item that holds no line, a line of the other side alone, or another file.
 * @param {ReviewDiff} diff
 * @param {string | null} path
 * @param {string} key
 * @param {LinePlace} place
 */
function lineBeside(diff, path, key, place) {
  const at = rowAt(diff, path, key);
  if (!at) return null;
  const { file, row } = at;
  const name = place.old ? (file.old_path ?? file.path) : file.path;
  return name === place.file ? lineOn(row, place.old) : null;
}

/**
 * The place the composer is on after a click on another item while it's open on a line:
 * every line from the one clicked first to the one clicked now, in either direction. The
 * place keeps the first as `anchor`, so a later click counts from it again, and a click
 * on that line gives the one line back. Null when the item holds no line on the place's
 * side, so the click starts a comment of its own. A place on a whole file or on the
 * round has no side.
 * @param {ReviewDiff} diff
 * @param {string | null} path
 * @param {string} key
 * @param {Place | null} place
 * @returns {LinePlace | null}
 */
export function extendPlace(diff, path, key, place) {
  if (!onLine(place)) return null;
  const line = lineBeside(diff, path, key, place);
  if (line === null) return null;
  const anchor = place.anchor ?? place.line;
  const first = Math.min(anchor, line);
  const last = Math.max(anchor, line);
  return {
    file: place.file,
    line: first,
    end: last > first ? last : null,
    old: place.old,
    anchor,
  };
}

/**
 * Whether an item of the diff pane is one of the lines `place` covers, on its side.
 * @param {ReviewDiff} diff
 * @param {string | null} path
 * @param {string} key
 * @param {Place | null} place
 */
export function inPlace(diff, path, key, place) {
  if (!onLine(place)) return false;
  const line = lineBeside(diff, path, key, place);
  return (
    line !== null &&
    line >= place.line &&
    line <= lastLine(place.line, place.end)
  );
}

/**
 * A comment on a whole file, or on the round when `path` is null.
 * @param {string | null} path
 * @returns {Place}
 */
export function placeOfFile(path) {
  return { file: path, line: null, old: false };
}

/**
 * How a line of the old side names what it's counted in: the commit the branch merged in,
 * when the diff compares with one, or the review's base.
 * @param {string | null | undefined} commit
 */
const inOld = (commit) =>
  commit ? ` in ${commit.slice(0, 10)}` : " in the base";

/**
 * What the composer says it comments on: "Comment on src/a.rs:12 in the base", or
 * "Comment on src/a.rs:12 to 15" for a range. `round`
 * is the round the place was counted in. When the pane has since moved to `shown`, the
 * label names both, because the comment still goes to `round`. `commit` is the merged one
 * its old lines are counted in, if any.
 * @param {Place} place
 * @param {number} round
 * @param {number} [shown]
 * @param {string | null} [commit]
 */
export function placeLabel(place, round, shown = round, commit = null) {
  const moved =
    shown === round ? "" : ` · of round ${round}, and the pane shows ${shown}`;
  if (!place.file) return `Comment on round ${round}${moved}`;
  if (place.line === null) return `Comment on ${place.file}${moved}`;
  const end =
    lastLine(place.line, place.end) > place.line ? ` to ${place.end}` : "";
  return `Comment on ${place.file}:${place.line}${end}${place.old ? inOld(commit) : ""}${moved}`;
}

/**
 * Whether the pane shows another round than `round`, the one a composer's place was counted
 * in. A refresh brings the next round when the worker delivers again.
 * @param {number | null} round
 * @param {ReviewDiff | null} diff
 */
export function movedOn(round, diff) {
  return round !== null && diff !== null && diff.round !== round;
}

/**
 * Whether two places cover the same lines of the same side. Either can be null.
 * @param {Place | null} a
 * @param {Place | null} b
 */
export function samePlace(a, b) {
  if (!a || !b) return false;
  return (
    a.file === b.file &&
    a.line === b.line &&
    lastOf(a) === lastOf(b) &&
    a.old === b.old
  );
}

/**
 * What asking for the composer does, when it can be open for something else already. Text
 * you typed is never lost: `keep` leaves it where it is, and `move` takes it along.
 * @param {{ mode: Mode | null, place: Place | null, round: number | null, text: string, filled: string }} open
 *   `filled` is the text it opened with, which you didn't type.
 * @param {{ mode: Mode | null, place?: Place | null, round?: number }} to No `mode` for what
 *   closes the composer, such as the finish list.
 * @returns {"open" | "close" | "move" | "keep"}
 */
export function composerStep({ mode, place, round, text, filled }, to) {
  if (!mode) return "open";
  const typed = text.trim() !== "" && text !== filled;
  const comments = mode.kind === "comment" && to.mode?.kind === "comment";
  const same = comments
    ? samePlace(place, to.place ?? null) && round === to.round
    : "id" in mode &&
      to.mode !== null &&
      "id" in to.mode &&
      mode.kind === to.mode.kind &&
      mode.id === to.mode.id;
  if (!typed) return same ? "close" : "open";
  return comments && !same ? "move" : "keep";
}

/**
 * What Esc closes: a link's bar first, then one thing at a time. While a composer is open,
 * Esc in the filter only leaves the filter. A held Esc closes nothing more.
 * @param {{ linked: boolean, open: boolean, filtering: boolean, sides: boolean, composing: boolean }} pane
 * @param {boolean} again Whether the key was already down.
 * @returns {"link" | "filter" | "sides" | "all" | null}
 */
export function escapeCloses(pane, again) {
  const { linked, open, filtering, sides, composing } = pane;
  if (again) return null;
  if (linked) return "link";
  if (!open) return null;
  if (filtering && composing) return "filter";
  return sides && composing ? "sides" : "all";
}

// A row that holds a line of the file, on one side or both.
const isLine = (/** @type {DiffRow} */ row) =>
  row.kind === "context" || row.kind === "added" || row.kind === "removed";

// The letter for each thing heelr says happened to a file.
/** @type {Record<string, string>} */
const MARKS = { added: "A", deleted: "D", renamed: "R", modified: "M" };

/**
 * One letter for what happened to a file, as heelr's `status` says. The rows can't say:
 * a file the round emptied has only removed lines, and it's still there. A heelr from
 * before `status` gives `R` for a file with an old path, and `M` for any other.
 * @param {DiffFile} file
 */
function mark(file) {
  return MARKS[file.status] ?? (file.old_path ? "R" : "M");
}

/**
 * The files of a diff as rows for the list, in the order heelr gave them.
 * @param {ReviewDiff} diff
 */
export function fileRows(diff) {
  return diff.files.map((file) => {
    const cut = file.path.lastIndexOf("/") + 1;
    return {
      path: file.path,
      folder: file.path.slice(0, cut),
      name: file.path.slice(cut),
      mark: mark(file),
      added: file.added ?? 0,
      deleted: file.deleted ?? 0,
      threads: diff.threads.filter(
        (thread) =>
          homeOf(diff, thread) === file.path && thread.group !== "settled",
      ).length,
    };
  });
}

// The app's text draws a tab as nothing, so each is padded to the next 4-column stop. It
// reads a line once: a pattern that looked for the next tab from each character took
// seconds in the app for a file of long lines with no tab, and the app stopped the task.
const widen = (/** @type {string} */ text) => {
  if (!text.includes("\t")) return text;
  const runs = text.split("\t");
  const rest = runs.pop();
  return (
    runs.map((run) => run.padEnd(run.length - (run.length % 4) + 4)).join("") +
    rest
  );
};

// Whether a cut at `at` would halve a letter that JavaScript holds as two characters, such
// as an emoji. The app refuses half of one, and draws the whole page blank.
const halves = (/** @type {string} */ text, /** @type {number} */ at) =>
  at > 0 && /^[\ud800-\udbff][\udc00-\udfff]$/.test(text.slice(at - 1, at + 1));

// The most characters of a line that's shown whole, and how many of a longer one are shown.
// docs/review-surface.md has the times that the first and FILE_WHOLE are from.
const LONGEST = 5000;
const CUT_TO = 2000;
// In a file with more characters than this, every line over CUT_TO is cut, because each
// render wraps all of them.
const FILE_WHOLE = 800_000;
const clip = (/** @type {string} */ text, /** @type {number} */ longest) => {
  if (text.length <= longest) return text;
  const cut = halves(text, CUT_TO) ? CUT_TO - 1 : CUT_TO;
  return `${text.slice(0, cut)} … (${text.length - cut} more characters)`;
};

/**
 * What the diff pane draws for a file: each row of its diff, and under a row each
 * finding heelr placed on it. Every item has a `key` that stays the same between
 * refreshes, so the list keeps its place. A file with no rows gives one message.
 * `refused` is the held file heelr couldn't send the rows of.
 * @param {ReviewDiff} diff
 * @param {string | null} path
 * @param {string | null} [refused]
 * @returns {Item[]}
 */
export function lines(diff, path, refused = null) {
  const file = diff.files.find((f) => f.path === path);
  if (!file) return [];
  if (file.rows.length === 0) {
    const text = file.too_large
      ? "This file's lines are too large to show here. To read them, run heelr review diff in a terminal"
      : file.held && file.path === refused
        ? "heelr couldn't send this file's lines. To ask again, show another file, then this one"
        : file.held
          ? "The round is large, so heelr sends this file's lines when you open it. Asking for them"
          : file.binary
            ? "A binary file, so it has no lines to show"
            : file.old_path
              ? `Renamed from ${pathShown(diff.pull, file.old_path)}, with no line changed`
              : "No line changed";
    return [{ key: "message", kind: /** @type {const} */ ("message"), text }];
  }
  const size = file.rows.reduce((sum, { text }) => sum + text.length, 0);
  const longest = size > FILE_WHOLE ? CUT_TO : LONGEST;
  return file.rows.flatMap((row, index) => [
    {
      key: `row-${index}`,
      kind: row.kind,
      old: row.old === null ? "" : String(row.old),
      new: row.new === null ? "" : String(row.new),
      // An empty line still needs a character, or its row collapses.
      text: clip(widen(row.text), longest) || " ",
    },
    ...(row.threads ?? []).map((id) => ({
      key: threadKey(id),
      kind: /** @type {const} */ ("thread"),
      id,
    })),
  ]);
}

/**
 * The arguments of a `heelr review` command on the review `target` names.
 * @param {Target} target
 * @param {string} command
 * @param {string[]} rest
 */
function reviewArgs(target, command, ...rest) {
  const args = ["review", command, "--json"];
  if (target.space) args.push("--space", target.space);
  if (target.folder) args.push("--folder", target.folder);
  return [...args, ...rest];
}

// What the engineer typed is one argument, so text that starts with a dash isn't read as
// a flag, and text of spaces alone isn't passed.
const flag = (/** @type {string} */ name, /** @type {string} */ text) =>
  text.trim() ? [`--${name}=${text.trim()}`] : [];

/**
 * The arguments that say something at a place: a comment that asks for a fix or leaves
 * the code as it is, which goes when you finish the review, or a question, which goes at
 * once. The round is always named, because the place counts lines in that round and a
 * later one might have opened.
 * @param {Target} target
 * @param {number} round
 * @param {Place} place
 * @param {string} body
 * @param {"fix" | "leave" | "ask"} action
 */
export function commentArgs(target, round, place, body, action) {
  const rest = ["--round", String(round)];
  if (place.file) rest.push(`--file=${place.file}`);
  if (place.file && place.line !== null) {
    rest.push("--line", String(place.line));
    if (lastLine(place.line, place.end) > place.line)
      rest.push("--end-line", String(place.end));
    if (place.old) rest.push("--old");
  }
  if (action === "leave") rest.push("--leave");
  const command = action === "ask" ? "ask" : "comment";
  return reviewArgs(target, command, ...rest, ...flag("body", body));
}

/**
 * The arguments that give a comment of yours that hasn't gone the text `body`, or with
 * null remove it.
 * @param {Target} target
 * @param {string} id
 * @param {string | null} body
 */
export const changeArgs = (target, id, body) =>
  body === null
    ? reviewArgs(target, "comment", "--remove", id)
    : reviewArgs(target, "comment", "--edit", id, ...flag("body", body));

/**
 * When the latest answer a thread shows was made, or 0 with none.
 * @param {Thread | null} thread
 */
export const lastAnswer = (thread) =>
  thread?.said.filter((it) => it.who === "worker").at(-1)?.at ?? 0;

/** @param {number} at */
const answerFlag = (at) => ["--answer", String(at)];

/**
 * The arguments that take back a decision that hasn't gone.
 * @param {Target} target
 * @param {string} id
 */
export const undoArgs = (target, id) =>
  reviewArgs(target, "decide", id, "--undo");

/**
 * The arguments that decide a thread. `note` is what you add, and `kind` what not to raise again in this run. A newer answer
 * than the thread shows stays unread.
 * @param {Target} target
 * @param {Thread} thread
 * @param {Action} action
 * @param {{ note?: string | null, kind?: string | null }} [adds]
 */
export const decideArgs = (target, thread, action, { note, kind } = {}) =>
  reviewArgs(
    target,
    "decide",
    thread.id,
    `--${action}`,
    ...answerFlag(lastAnswer(thread)),
    ...flag("note", note ?? ""),
    ...flag("kind", kind ?? ""),
  );

/**
 * The arguments that ask in a thread. With no words, heelr asks for an explanation and a
 * suggested fix. A newer answer than the one made at `answer` stays unread.
 * @param {Target} target
 * @param {string} id
 * @param {string} body
 * @param {number} answer
 */
export const askArgs = (target, id, body, answer) =>
  reviewArgs(
    target,
    "ask",
    "--on",
    id,
    ...answerFlag(answer),
    ...flag("body", body),
  );

/**
 * The arguments that record that you read the answer in a thread that was made at `answer`.
 * @param {Target} target
 * @param {string} id
 * @param {number} answer
 */
export const openArgs = (target, id, answer) =>
  reviewArgs(target, "open", id, ...answerFlag(answer));

/**
 * What the composer goes on with when you typed while the text `sent` was on its way, or
 * null when nothing is left to send. A question can't be changed once it went, so it comes
 * off the front. A new comment can, so the box goes on as an edit of it. A note, a kind,
 * and an edit each replace what went.
 * @param {Mode} mode
 * @param {string} name The button that sent it.
 * @param {string} sent
 * @param {string} now What the box holds.
 * @param {string} stdout What the command printed.
 * @returns {{ mode: Mode, text: string, notice: string | null } | null}
 */
export function leftOver(mode, name, sent, now, stdout) {
  const body = now.trim();
  if (body === "" || body === sent.trim()) return null;
  const repeats = {
    mode,
    text: now,
    notice: "What's in the box includes what was sent",
  };
  if (mode.kind === "ask" || (mode.kind === "comment" && name === "ask")) {
    const went = sent.trimEnd();
    return now.startsWith(went)
      ? { mode, text: now.slice(went.length).trimStart(), notice: null }
      : repeats;
  }
  const notice = "Saved, without what you typed since";
  if (mode.kind !== "comment") return { mode, text: now, notice };
  const id = recordedId(stdout);
  return id === null
    ? repeats
    : { mode: { kind: "edit", id }, text: now, notice };
}

/**
 * The id of the comment a command recorded, or null when it printed none.
 * @param {string} stdout
 * @returns {string | null}
 */
function recordedId(stdout) {
  try {
    return JSON.parse(stdout)?.id ?? null;
  } catch {
    return null;
  }
}

/**
 * What the strip at the foot says: the pane's own message, why the settings can't be read, or
 * which new files the round holds back and that the diff can hold merged work.
 * @param {string | null} notice
 * @param {Pick<ReviewDiff, "settings_error" | "held_back_note" | "merged_note"> | null} diff
 */
export const footText = (notice, diff) =>
  notice ??
  diff?.settings_error ??
  ([diff?.held_back_note, diff?.merged_note].filter(Boolean).join(" ") || null);

/** How long fetching a push may take, in ms: the longest the app lets a program run. */
export const FETCH_MS = 600000;

/** How long asking GitHub may take, in ms: `ANSWERS_WITHIN` in the CLI's `pushes.rs`. */
export const CHECK_MS = 60000;

/**
 * Whether to have `heelr` ask GitHub at `now` if the pull request was pushed to. `heelr` decides
 * too, because another window might have asked since this diff.
 * @param {Pick<ReviewDiff, "pushes"> | null} diff
 * @param {number} now
 */
export function asksPushes(diff, now) {
  const { next = null, asked = 0 } = diff?.pushes ?? {};
  return next !== null && (now >= next || now < asked);
}

/** How long a refresh shows its spinner at least, in ms, as `CHECKING_FLOOR_MS` in `heelr-menu`. */
export const REFRESHING_MS = 600;

/**
 * Whether `Refresh` can ask GitHub about `review`. Fetching a push to it asks too, so a press then
 * would do nothing.
 * @param {{ refreshing: Map<string | null, boolean>, fetching: Map<string | null, string | null> }} pane
 * @param {string | null} review
 */
export const canRefresh = ({ refreshing, fetching }, review) =>
  !refreshing.has(review) && !isFetching(fetching, review);

/**
 * Whether a push to `review` is being fetched. One that ended while another review showed leaves
 * what it came to, until its own review shows again.
 * @param {Map<string | null, string | null>} fetching
 * @param {string | null} review
 */
export const isFetching = (fetching, review) => fetching.get(review) === null;

/**
 * The arguments that ask GitHub about the pull request whose checkout is `folder`, when it's due
 * or at once.
 * @param {string} folder
 * @param {boolean} [atOnce]
 */
export const pushedArgs = (folder, atOnce = false) => [
  ...["pr", "pushed", "--folder", folder],
  ...(atOnce ? ["--now"] : []),
];

/**
 * Why a check ended with nothing kept of it, such as a state folder that can't be written, or
 * null. heelr itself keeps what GitHub said, and that it gave no answer in time.
 * @param {{ code: number | null, stderr: string } | null} result
 * @param {number} at When the check ended.
 * @param {string} review The review it was for, as the pane names it.
 */
export const checkError = (result, at, review) =>
  result && result.code !== 0
    ? { why: result.stderr.trim(), at, review }
    : null;

/**
 * The arguments that fetch what was pushed, as opening the link again does.
 * @param {string} url
 */
export const fetchArgs = (url) => ["pr", "review", "--json", url];

// Whether the round shown is the latest, whose commit the checks are of.
const isLatest = (/** @type {ReviewDiff} */ { round, rounds }) =>
  !(rounds ?? []).some(({ n }) => n > round);

/**
 * What the header says of the checks, by the most urgent of them. Null with none to speak of.
 * @param {ReviewDiff} diff
 */
export function checksSays(diff) {
  const { list = [], more = false } = diff.pushes?.checks ?? {};
  if (list.length === 0 || !isLatest(diff)) return null;
  // heelr puts the most urgent first.
  const { state } = list[0];
  const alike = list.filter((check) => check.state === state).length;
  const says = {
    failed: `${plural(alike, "check")} failed`,
    running: `${plural(alike, "check")} running`,
    unknown: `${plural(alike, "check")} unclear`,
    passed: "Checks passed",
    skipped: "Checks skipped",
  }[state];
  return { state, text: more ? `${says} in the first 100` : says };
}

/**
 * Why the last request failed, for the pull request or else for its checks, or null.
 * @param {NonNullable<ReviewDiff["pushes"]>} pushes
 * @param {ReturnType<typeof checkError>} failed What `checkError` gave for the last check.
 * It's out of date once GitHub was asked later, as opening the link again does.
 * @param {string | null} review The review shown. Another's error says nothing of it.
 */
function whyFailed({ why, checks_why: unread, asked }, failed, review) {
  const stands = failed?.review === review && asked <= failed.at;
  const pull = why ?? (stands ? failed.why : null);
  return { pull, last: pull ?? unread ?? null };
}

/**
 * When the checks were last read, by your clock, or that GitHub is being asked. After a request
 * that failed, that it did, and in `tip` why, with that time.
 * @param {ReviewDiff} diff
 * @param {boolean} asking
 * @param {ReturnType<typeof checkError>} [failed]
 * @param {string | null} [review]
 * @returns {{ text: string, tip: string | null }}
 */
export function checkedSays({ pushes }, asking, failed = null, review = null) {
  if (asking || !pushes) return { text: asking ? "Checking" : "", tip: null };
  const at = pushes.read_at ? new Date(pushes.read_at) : null;
  const time = at && [at.getHours(), at.getMinutes(), at.getSeconds()];
  const clock = time?.map((part) => `${part}`.padStart(2, "0")).join(":");
  const why = whyFailed(pushes, failed, review).last;
  if (why === null)
    return { text: clock ? `Checked at ${clock}` : "", tip: null };
  const last = clock ? `. Last checked at ${clock}` : "";
  return { text: "Couldn't check", tip: why.replace(/\.$/, "") + last };
}

/** The most checks the overview lists before you ask for the rest. */
export const CHECKS_SHOWN = 8;

/** How high a row of an opened check's text is, how many show before it scrolls, and the gap under it. */
export const CHECK_PART = { row: 18, most: 12, gap: 6, button: 24 };

/**
 * What an opened check shows, in `width` pixels: its message, why its address can't be opened, and
 * the address, each as its rows and the height they get. `opens` is the address a button opens.
 * @param {import("../types/heelr").Check} check
 * @param {number} width
 */
function checkPart({ url, message }, width) {
  const link = url ? linkAsked(url) : null;
  const { row, most, gap, button } = CHECK_PART;
  const texts = [message, link?.opens ? null : link?.says, link?.address];
  const said = texts.flatMap((text, at) => {
    if (!text) return [];
    const rows = titleRows(text, width);
    return [{ rows, tall: Math.min(rows.length, most) * row, muted: at > 0 }];
  });
  const opens = link?.opens ? link.address : null;
  const tall = said.reduce((all, { tall }) => all + tall + gap, 0);
  return { said, opens, height: tall + (opens ? button + gap : 0) };
}

/**
 * A row of the list of checks. One whose check has more to show says whether it's `open`, and an
 * open one has a row with its `part` under it.
 * @typedef {{ key: string, text: string, check?: import("../types/heelr").Check, open?: boolean, part?: ReturnType<typeof checkPart>, folds?: boolean }} CheckRow
 */

// A check by its name and workflow, which a new run of it keeps. Two that share both have their
// addresses too.
const checkKeys = (/** @type {import("../types/heelr").Check[]} */ list) => {
  const names = list.map((it) => JSON.stringify([it.name, it.workflow]));
  return new Map(
    list.map((check, at) => {
      const alone = names.indexOf(names[at]) === names.lastIndexOf(names[at]);
      return [check, `check|${names[at]}${alone ? "" : check.url}`];
    }),
  );
};

/**
 * The checks on the overview. The ones that passed or were skipped are folded until `all`, but for
 * the open ones.
 * @param {ReviewDiff} diff
 * @param {{ all: boolean, open: Record<string, boolean>, width: number }} view `width` is the
 * text's, and `open` has the key of each open check.
 * @returns {CheckRow[]}
 */
export function checkRows(diff, { all, open, width }) {
  if (!diff.pull || !isLatest(diff)) return [];
  const { checks, checks_why: why } = diff.pushes ?? {};
  const line = (/** @type {string} */ text) => ({ key: "checks-line", text });
  if (!checks)
    return [
      line(`Heelr ${why ? "couldn't read them" : "hasn't read them yet"}`),
    ];
  const { list, more } = checks;
  if (list.length === 0) return [line("This commit has none")];
  const urgent = list.filter((it) => !/^(passed|skipped)$/.test(it.state));
  const keys = checkKeys(list);
  const first = new Set(urgent.slice(0, CHECKS_SHOWN));
  const isOpen = (/** @type {typeof list[0]} */ check) =>
    open[keys.get(check) ?? ""] === true;
  const shown = list.filter((check) => first.has(check) || isOpen(check));
  const rest = list.filter((check) => !shown.includes(check));
  const held = ["failed", "running", "unknown", "passed", "skipped"].map(
    (state) =>
      /** @type {[number, string]} */ ([
        rest.filter((check) => check.state === state).length,
        state,
      ]),
  );
  const folds = all
    ? "Show fewer checks"
    : `Show ${plural(rest.length, "check")}: ${counts(held)}`;
  return [
    ...(all ? list : shown).flatMap(
      /** @returns {CheckRow[]} */ (check) => {
        const key = keys.get(check) ?? "";
        const { name, step, more_steps: more, url, message } = check;
        const others = more > 0 ? ` and ${more} more` : "";
        const text = step ? `${name} · ${step}${others}` : name;
        if (!url && !message) return [{ key, text, check }];
        const row = { key, text, check, open: isOpen(check) };
        const part = checkPart(check, width);
        return row.open
          ? [row, { key: `opened|${key}`, text: "", part }]
          : [row];
      },
    ),
    ...(rest.length > 0
      ? [{ key: "checks-more", text: folds, folds: true }]
      : []),
    ...(more ? [line("GitHub has more than the 100 that Heelr reads")] : []),
  ];
}

/**
 * What to say when that started a new review in another folder, as it does when commits of this
 * one are gone, or null when this review goes on.
 * @param {string} stdout
 * @param {string | null} folder The folder of the review shown.
 * @param {string} url
 */
export function startedAnew(stdout, folder, url) {
  let opened;
  try {
    opened = JSON.parse(stdout).folder;
  } catch {
    return null;
  }
  if (opened === folder) return null;
  return `Commits of this review are gone, so Heelr started a new one. To read it, choose Review a pull request in the Heelr menu, and open ${url}`;
}

/**
 * What the line over the foot says of a push that isn't a round yet, or of a check that didn't
 * work, and whether there's a push to show. Null when there's nothing to say.
 * @param {Pick<ReviewDiff, "pushes">} diff
 * @param {ReturnType<typeof checkError>} [failed]
 * @param {string | null} [review]
 * @param {boolean} [had] While you refresh this review, whether the line showed as you pressed.
 * A failure then says `Checking`, or nothing where there was no line, so the page doesn't jump.
 */
export function pushesLine(
  { pushes },
  failed = null,
  review = null,
  had = undefined,
) {
  if (!pushes) return null;
  const { new: pushed, next, over } = pushes;
  const asking = had !== undefined;
  if (asking && !pushed) return had ? { text: "Checking", shows: false } : null;
  const why = asking ? null : whyFailed(pushes, failed, review).pull;
  const unread = asking ? null : pushes.checks_why;
  const count = pushed?.commits ?? null;
  const says = [
    ...(!pushed
      ? []
      : count !== null
        ? [`${count} new commit${count === 1 ? "" : "s"}`]
        : [`New commits${pushed.forced ? ", after a force-push" : ""}`]),
    ...(why && next === null
      ? [
          `${over ? "Can't ask GitHub" : "Heelr no longer looks for new commits"}: ${why}`,
        ]
      : // A check that fails is no news while there's a push to show.
        why && !pushed
        ? [`Can't look for new commits, and tries again later: ${why}`]
        : []),
    ...(unread && !why ? [`Can't read the checks: ${unread}`] : []),
  ];
  return says.length === 0
    ? null
    : { text: says.join(" · "), shows: pushed !== null };
}

/**
 * What follows when the command a box sent has run. `same` is whether that box is still
 * open, `left` what it goes on with, and `says` what the command did. An error shows in
 * the box it's about, or at the foot.
 * @param {{ same: boolean, left?: { notice: string | null } | null, says?: string | null }} box
 * @param {string | null} error
 */
export function afterSend({ same, left = null, says = null }, error) {
  if (error !== null)
    return {
      close: false,
      sendError: same ? error : null,
      notice: same ? null : error,
    };
  const notes = [says, same ? left?.notice : null].filter(Boolean);
  return {
    close: same && left === null,
    sendError: null,
    notice: notes.join(" · ") || null,
  };
}

/**
 * The arguments that finish the review as a finish list's button says. heelr refuses them when the
 * list isn't the one its stamp names. `anyway` approves while the worker has a change to make.
 * @param {Target} target
 * @param {FinishList} list
 * @param {boolean} [anyway]
 */
export const finishArgs = (target, list, anyway = false) =>
  reviewArgs(
    target,
    list.button?.approves ? "approve" : "send",
    "--seen",
    list.stamp,
    ...(anyway ? ["--anyway"] : []),
  );

// How soon after the first press a second one doesn't count, so a double click approves nothing.
const ARMED_MS = 600;

/**
 * The first press of an approval: when it was, and the list and the reason it was given for.
 * @typedef {{ at: number, stamp: string, owed: string | null | undefined }} Armed
 */

/**
 * @param {FinishList} list The list you opened.
 * @param {FinishList} latest The latest diff's.
 * @param {number} at
 * @returns {Armed}
 */
export const armedFor = (list, latest, at) => ({
  at,
  stamp: list.stamp,
  owed: latest.button?.owed,
});

/**
 * What the finish list's button says and does. While the worker has a change to make, an approval's
 * first press only says so in `why`, and the button then names what the second does.
 * @param {FinishList} list The list you opened.
 * @param {FinishList} latest The latest diff's, which says what the worker still owes.
 * @param {Armed | null} armed The first press, which counts only for the list it was given for.
 * @param {number} now
 * @returns {{ label: string, press: "go" | "arm" | "anyway" | "wait", why: string | null } | null}
 */
export function finishStep(list, latest, armed, now) {
  if (!list.button) return null;
  const { label, approves } = list.button;
  const owed = approves ? latest.button?.owed : null;
  if (!owed) return { label, press: "go", why: null };
  if (armed?.stamp !== list.stamp || armed.owed !== owed)
    return { label, press: "arm", why: null };
  return {
    label: "Approve anyway",
    press: now - armed.at < ARMED_MS ? "wait" : "anyway",
    why: `${owed[0].toUpperCase()}${owed.slice(1)}`,
  };
}

/**
 * What the composer is open for: a new comment on a place, new text for a comment of
 * yours, a question in a thread, or what you add to a decision, which is a note or the
 * kind not to raise again. All but the first name a thread.
 * @typedef {{ kind: "comment" } | { kind: "edit" | "ask" | "note" | "kind", id: string }} Mode
 */

/**
 * The arguments that send what the composer holds with its button `name`, or null when
 * the button needs words and there are none. A question needs them only on the whole
 * change.
 * @param {Target} target
 * @param {Mode} mode
 * @param {string} name
 * @param {string} body
 * @param {{ round: number, place: Place | null, thread: Thread | null }} at
 */
export function composerArgs(
  target,
  mode,
  name,
  body,
  { round, place, thread },
) {
  const empty = body.trim() === "";
  if (mode.kind === "ask")
    return askArgs(target, mode.id, body, lastAnswer(thread));
  if (mode.kind === "edit")
    return empty ? null : changeArgs(target, mode.id, body);
  if (mode.kind !== "comment") {
    const made = thread?.decision;
    return made
      ? decideArgs(target, thread, made.action, {
          kind: made.kind,
          note: ownNote(thread),
          [mode.kind]: body,
        })
      : null;
  }
  const action = name === "ask" || name === "leave" ? name : "fix";
  if (!place || (empty && (action !== "ask" || !place.file))) return null;
  return commentArgs(target, round, place, body, action);
}

/**
 * The composer's buttons, left to right. `suggest` offers the lines a comment is on to
 * change. The first has `go`, for the button the text is most often for.
 * @param {Mode} mode
 * @param {boolean} suggest
 * @param {Pull} [pull]
 */
export function composerButtons(mode, suggest, pull) {
  const firsts = {
    comment: saysFor(pull).add,
    edit: saysFor(pull).save,
    ask: "Ask",
    note: "Save note",
    kind: "Save",
  };
  return sized([
    {
      name: mode.kind === "ask" ? "ask" : "save",
      label: firsts[mode.kind],
      go: true,
    },
    ...(mode.kind === "comment" && !pull
      ? [
          { name: "leave", label: "Leave it", go: false },
          { name: "ask", label: "Ask", go: false },
        ]
      : []),
    ...(suggest
      ? [{ name: "suggest", label: "± Suggest a change", go: false }]
      : []),
    { name: "cancel", label: "Cancel", go: false },
  ]);
}

/**
 * What the composer says it's for. A comment names its place, as [`placeLabel`] does.
 * @param {Mode} mode
 * @param {string} place
 * @param {Pull} [pull]
 * @returns {string}
 */
export function composerLabel(mode, place, pull) {
  if (pull) return pathShown(pull, composerLabel(mode, place));
  if (mode.kind === "comment") return place;
  if (mode.kind === "edit")
    return place.replace(/^Comment on/, `Edit ${mode.id} on`);
  if (mode.kind === "ask")
    return `Ask in ${mode.id} · an empty box asks for an explanation and a suggested fix`;
  return mode.kind === "note"
    ? `Your note on ${mode.id} goes with your decision`
    : "The kind of finding not to raise again in this run, in your words";
}

/**
 * Whether `id` names a thread: the finding or comment it shows, or a finding it stands for.
 * @param {Thread} thread
 * @param {string | null} id
 */
export const isNamed = (thread, id) =>
  thread.id === id ||
  (id !== null && thread.finding?.merged.includes(id) === true);

/**
 * The thread `id` names, or null when the diff holds no such thread.
 * @param {ReviewDiff | null} diff
 * @param {string | null} id
 */
export const threadOf = (diff, id) =>
  diff?.threads.find((thread) => isNamed(thread, id)) ?? null;

/**
 * Whether a thread is a comment of yours that hasn't gone. You change or remove it, and
 * don't decide it, because it already says what you want.
 * @param {Thread} thread
 */
export const isMine = (thread) =>
  thread.group === "sending" && thread.decision === null;

/**
 * What's decided in a thread while it waits to be sent, or null. One the drover passed on
 * doesn't wait.
 * @param {Thread} thread
 */
export const waitingDecision = ({ decision }) =>
  decision && !decision.sent && !decision.relayed?.passed_on ? decision : null;

/**
 * What you added to a decision that waits, or null. The drover's quote of you isn't that, so
 * a decision you make in its place doesn't take it on.
 * @param {Thread} thread
 */
export function ownNote(thread) {
  const waits = waitingDecision(thread);
  return waits && !waits.relayed ? waits.note : null;
}

// What you want done about a thread and haven't sent, or null.
const chosen = (/** @type {Thread} */ thread) =>
  waitingDecision(thread)?.action ??
  (isMine(thread) ? (thread.comment?.action ?? "fix") : null);

const NAMES = { fix: "Fix it", leave: "Leave it" };

// What's chosen in a thread and hasn't gone, and that the drover recorded it. "" for none.
const choiceOf = (/** @type {Thread} */ thread, /** @type {Pull} */ pull) => {
  const action = chosen(thread);
  if (!action || pull) return "";
  const by = waitingDecision(thread)?.relayed ? " · drover" : "";
  return `${NAMES[action]}${by}`;
};

/**
 * Where a thread is: `src/a.rs:12`, `src/a.rs:12 to 15`, `src/a.rs`, or `overview`.
 * @param {Thread} thread
 */
function placeOf(thread) {
  if (!thread.file) return "overview";
  if (thread.line === null) return thread.file;
  const last = lastLine(thread.line, thread.end_line);
  const end = last > thread.line ? ` to ${last}` : "";
  const base = thread.side === "old" ? inOld(thread.comment?.old_commit) : "";
  return `${thread.file}:${thread.line}${end}${base}`;
}

/**
 * The place a comment of yours is on, as the composer takes it.
 * @param {Thread} thread
 * @returns {Place}
 */
export const placeFor = (thread) => ({
  file: thread.file,
  line: thread.line,
  end: thread.end_line,
  old: thread.side === "old",
});

/**
 * The file of the round whose page shows a thread. Null for the overview:
 * for a thread on it, on a file the round didn't change, or of an earlier round, whose
 * lines are counted in its own.
 * @param {ReviewDiff} diff
 * @param {Thread} thread
 */
function homeOf(diff, thread) {
  if (!thread.file || thread.round !== diff.round) return null;
  const { file: name } = thread;
  const file = diff.files.find((f) => f.path === name || f.old_path === name);
  return file?.path ?? null;
}

// The words for each verdict.
const VERDICTS = {
  confirmed: "confirmed",
  "pre-existing": "there before this run",
  rejected: "rejected",
  "cant-tell": "can't tell",
  unverified: "not verified",
};

// The theme colour of what a thread waits for. One you have to decide takes `blocked` when
// it's a finding a worker has to fix.
const COLOURS = {
  decide: "foreground",
  sending: "accent",
  marked: "foreground",
  waiting: "working",
  settled: "muted",
};

const isSerious = (/** @type {Thread} */ thread) =>
  thread.finding !== null && thread.finding.finding.severity !== "note";

/**
 * Whether a thread's box has a spinner: while the worker answers its question or fixes it. A heelr
 * that doesn't say whether the worker works leaves the spinner on.
 * @param {Thread} thread
 * @param {Partial<ReviewDiff["standing"]>} [standing]
 */
export const spins = ({ group, asking, owed }, standing) =>
  group === "waiting" &&
  ((asking && standing?.answering !== false) ||
    ((owed || !asking) && standing?.fixing !== false));

/** The theme colour of a thread's id in the rail, and of its mark beside the scrollbar. */
export const colourOf = (/** @type {Thread} */ thread) =>
  thread.group === "decide" && isSerious(thread)
    ? "blocked"
    : COLOURS[thread.group];

/**
 * The words in borders at the top of a thread's box: a finding's severity and verdict, and
 * what the thread waits for, unless the verdict or the buttons already say it.
 * @param {ReviewDiff} diff
 * @param {Thread} thread
 * @returns {(Chip & { width: number })[]}
 */
export function chipsOf(diff, thread) {
  const { finding, state } = thread;
  const verdict = finding ? VERDICTS[finding.verdict] : null;
  const says =
    choiceOf(thread, diff.pull) ||
    (state === verdict || state === "to decide" ? null : state);
  return [
    ...(finding
      ? [
          {
            text: finding.finding.severity,
            colour: isSerious(thread) ? "blocked" : "muted",
          },
        ]
      : []),
    ...(verdict ? [{ text: verdict, colour: "muted" }] : []),
    ...(says ? [{ text: says, colour: COLOURS[thread.group] }] : []),
    ...(thread.round === diff.round
      ? []
      : [{ text: `round ${thread.round}`, colour: "muted" }]),
  ].map((chip) => ({ ...chip, width: chip.text.length * 6 + 12 }));
}

/**
 * What a thread says on one line, without the marks its box draws.
 * @param {Thread} thread
 */
export const summaryOf = (thread) =>
  bodyParts(thread.claim)
    .map((part) =>
      part.suggests
        ? `suggests: ${part.text.split("\n")[0]}`
        : part.text.split("\n").map(unmarked).join(" "),
    )
    .join(" ")
    .replace(/\s+/g, " ");

// What each kind of reply says the worker did, for the line above its note.
/** @type {Record<string, string>} */
const REPLIED = {
  "replied `fixed`": "fixed it",
  "replied `wontfix`": "won't fix it",
  "replied `answered`": "answered",
  "replied `will-change`": "suggests a change",
};

// Who said something in a thread, at the start of the line above it.
const SPEAKERS = {
  engineer: "You",
  drover: "The drover",
  worker: "The worker",
};

/**
 * What a thread's box shows. `parts` are always there: what it says, the last two things
 * said in it, the change the worker suggests, and what you add to your decision. `folds`
 * are closed until you open each: the evidence, the verifiers' reasons, and what was said
 * before.
 * @param {Thread} thread
 * @param {Pull} [pull]
 * @returns {{ parts: DetailPart[], folds: { name: string, label: string, parts: DetailPart[] }[] }}
 */
export function boxOf(thread, pull) {
  const { finding, comment, suggests, said } = thread;
  const language = languageOf(thread.file);
  const mine = waitingDecision(thread);
  const turn = (/** @type {typeof said[number]} */ { who, did, body }) => ({
    label: `${SPEAKERS[who]} ${did.replace(/^replied `[^`]+`/, (reply) => REPLIED[reply] ?? reply).replaceAll("`", "")}${who === "drover" ? ", quoting you" : ""}`,
    text: body || "With no note",
    // What an agent says you said is shown as it gave it, with no link to click.
    ...(who === "drover" ? { typed: true } : {}),
  });
  // Your own decision shows on the buttons until it goes.
  const talk = said.filter(
    (it) => !(mine && it.at === mine.at && it.did.startsWith("chose")),
  );
  const latest = talk
    .filter((it) => !it.did.startsWith("chose") && it.body !== suggests)
    .slice(-2);
  const earlier = talk.filter(
    (it) => !latest.includes(it) && it.body !== suggests,
  );
  const votes = (finding?.votes ?? []).map((vote) => ({
    label: vote.unsure
      ? "Can't tell"
      : !vote.real
        ? "Not real"
        : vote.pre_existing
          ? "Real, and there before the change"
          : "Real",
    text: vote.reason,
  }));
  // Why nobody could tell is what you decide by, so it's in sight and not in a fold.
  const unsettled = votes.filter(
    (vote) => finding?.verdict === "cant-tell" && vote.label === "Can't tell",
  );
  const code = finding?.finding.code ?? comment?.code;
  const evidence = saying([
    { label: "Fails when", text: finding?.finding.failure_scenario },
    { label: "Evidence", text: finding?.finding.evidence },
    { label: "Also at", text: finding?.finding.instances?.join(", ") },
    { label: "Stands for", text: finding?.merged?.join(", ") },
    {
      label: "The code it's on",
      text: code && linesShown(pull, code),
      code: "context",
      language,
    },
  ]);
  const folds = [
    {
      name: "evidence",
      label: finding ? "Fails when, and evidence" : "The code it's on",
      parts: evidence,
    },
    {
      name: "verifier",
      label: `Verifier: ${finding ? VERDICTS[finding.verdict] : ""}`,
      parts: votes.filter((vote) => !unsettled.includes(vote)),
    },
    {
      name: "earlier",
      label: `Earlier in this thread · ${earlier.length}`,
      parts: earlier.map(turn),
    },
  ];
  return {
    parts: saying([
      ...bodyParts(linesShown(pull, thread.claim)).map((part, at) => ({
        label:
          at === 0
            ? `${thread.from === "you" ? "You" : `The ${thread.from}`} · ${pathShown(pull, placeOf(thread))}`
            : part.suggests
              ? "You suggest"
              : "And say",
        text: part.text,
        ...(part.suggests
          ? { code: /** @type {const} */ ("added"), language }
          : {}),
      })),
      ...unsettled.map(({ text }) => ({
        label: "A verifier couldn't tell",
        text,
      })),
      ...latest.map(turn),
      { label: "The worker suggests", text: suggests },
      { label: "You add", text: ownNote(thread) },
    ]),
    folds: folds.filter((fold) => fold.parts.length > 0),
  };
}

/**
 * The buttons of a thread's box, with the key of each and whether it's what you chose. A
 * comment of yours that hasn't gone is changed or removed, and `removing` says the second
 * was asked for once. Any other thread is decided, again if you like.
 * @param {Thread} thread
 * @param {boolean} [removing]
 */
export function threadButtons(thread, removing = false) {
  if (isMine(thread))
    return sized([
      { name: "edit", label: "Edit", key: "e", on: false },
      {
        name: "remove",
        label: removing ? `Remove ${thread.id} for good` : "Remove",
        key: "r",
        on: false,
      },
    ]);
  const made = waitingDecision(thread);
  const choice = (/** @type {Action} */ name, /** @type {string} */ key) => ({
    name,
    label: `${made?.action === name ? "✓ " : ""}${NAMES[name]}`,
    key,
    on: made?.action === name,
  });
  return sized([
    choice("fix", "f"),
    choice("leave", "l"),
    { name: "ask", label: "Ask", key: "a", on: false },
    ...(made
      ? [
          { name: "edit", label: "Edit note", key: "e", on: false },
          { name: "undo", label: "Undo", key: "u", on: false },
        ]
      : []),
  ]);
}

/**
 * What a thread's box says beside its buttons: when what was chosen goes, and that the drover
 * recorded it. The chips say where any other thread stands.
 * @param {Thread} thread
 * @param {Pull} [pull]
 */
export function standsAt(thread, pull) {
  if (thread.group !== "sending") return "";
  return waitingDecision(thread)?.relayed
    ? "Recorded by the drover · sent when you finish the review"
    : saysFor(pull).stands;
}

/**
 * The tick under a decision to leave a finding as it is: nothing of the kind it names is
 * raised again in this run. Null for any other thread, and for one you started.
 * @param {Thread} thread
 */
export function kindRow(thread) {
  const made = waitingDecision(thread);
  if (made?.action !== "leave" || !thread.finding) return null;
  const { kind } = made;
  const label = `${kind ? "☑" : "☐"} Don't raise this kind again in this run`;
  const tick = { name: "tick", label, width: Math.ceil(label.length * 5.3) };
  return {
    kind,
    buttons: kind
      ? [tick, ...sized([{ name: "kind", label: "Edit" }])]
      : [tick],
  };
}

/**
 * The arguments that tick a finding's kind with the finding's own words, or take the tick off.
 * @param {Target} target
 * @param {Thread} thread
 */
export const tickArgs = (target, thread) =>
  decideArgs(target, thread, "leave", {
    note: ownNote(thread),
    kind: thread.decision?.kind ? null : summaryOf(thread),
  });

/**
 * The rail's groups of threads, each with a row for a thread: those you have to decide,
 * those that go when you finish, those the worker has, and those that are over. A group
 * with none is left out.
 * @param {ReviewDiff} diff
 */
export function rail(diff) {
  const groups = /** @type {const} */ ([
    ["decide", "To decide"],
    ["marked", "Marked fixed by the worker"],
    ["sending", saysFor(diff.pull).mine],
    ["waiting", "Waiting for an answer"],
    ["settled", "Settled"],
  ]);
  const right = (/** @type {Thread} */ thread) => {
    const waits = choiceOf(thread, diff.pull);
    if (waits) return waits;
    if (thread.group === "waiting") return thread.asking ? "asked" : "to fix";
    return thread.unopened ? "new answer" : "";
  };
  return groups
    .map(([group, title]) => ({
      group,
      title,
      rows: diff.threads
        .filter((thread) => thread.group === group)
        .map((thread) => ({
          key: `rail|${thread.id}`,
          id: thread.id,
          path: homeOf(diff, thread),
          colour: colourOf(thread),
          summary: pathShown(diff.pull, summaryOf(thread)),
          right: right(thread),
        })),
    }))
    .filter(({ rows }) => rows.length > 0);
}

const THREAD = "thread-";

/**
 * The key of a thread's item on a page.
 * @param {string} id
 */
export const threadKey = (id) => `${THREAD}${id}`;

/**
 * The key of the row the page of `path` draws for a thread.
 * @param {string | null} path
 * @param {string} id
 */
export const noteKey = (path, id) => `thread|${path ?? ""}|${threadKey(id)}`;

/**
 * Whether the composer is open in the thread `id`, and not on a new comment.
 * @param {Mode | null} mode
 * @param {string} id
 */
export const writesIn = (mode, id) =>
  mode !== null && "id" in mode && mode.id === id;

/**
 * What the page keeps of its boxes or their folds, without those of a removed comment.
 * heelr can give the next comment the same id.
 * @param {Record<string, boolean>} kept By a thread's id, or by a name ending in `noteKey`.
 * @param {string} id
 */
export const withoutThread = (kept, id) =>
  Object.fromEntries(
    Object.entries(kept).filter(
      ([key]) => key !== id && !key.endsWith(`|${threadKey(id)}`),
    ),
  );

/**
 * The threads a page lists above its rows, because they sit on no row the diff shows: one
 * on the file as a whole, or on a line of it too far from a change. With no `path`,
 * they're the ones on the overview.
 * @param {ReviewDiff} diff
 * @param {string | null} path
 * @returns {ThreadItem[]}
 */
export function outside(diff, path) {
  const placed = new Set(
    diff.files.flatMap((file) => file.rows.flatMap((row) => row.threads ?? [])),
  );
  return diff.threads
    .filter((thread) => !placed.has(thread.id) && homeOf(diff, thread) === path)
    .map(({ id }) => ({ key: threadKey(id), kind: "thread", id }));
}

/**
 * How many of a file's items the page has to draw for a thread to be one of them, or null
 * when it already is, or isn't on a row of the file. A long file's page draws its first
 * 400 items, so one chosen in the rail can be past them.
 * @param {ReviewDiff} diff
 * @param {string} path
 * @param {PageView} view
 * @param {string} id
 */
export function capShowing(diff, path, view, id) {
  const at = fold(
    diff,
    path,
    view.shown[path],
    view.all?.[path] === true,
  ).findIndex((item) => item.key === threadKey(id));
  const cap = view.caps[path] ?? FILE_CAP;
  if (at < cap) return null;
  let enough = cap;
  while (at >= enough) enough = raised(enough);
  return enough;
}

/**
 * What the button that opens the finish list says, with how many threads go to the worker.
 * @param {FinishList} list
 */
export function finishLabel(list) {
  const goes = list.groups.find((group) => group.to === "author")?.items.length;
  return goes ? `Finish review · ${goes}` : "Finish review";
}

/**
 * The header's status, or else its button's label. `next` gives the button the accent when
 * finishing is all that's left, and never for a pull request, whose button does nothing yet.
 * @param {ReviewDiff} diff
 */
export function finishControl(diff) {
  const { finish, pull, standing, threads } = diff;
  return {
    // An older heelr gives no standing.
    status: standing?.status ?? null,
    label: finishLabel(finish),
    next:
      !pull &&
      threads.every((thread) => thread.group !== "decide") &&
      !finish.button?.owed,
  };
}

/**
 * The finish list as the pane draws it: each group with what it says when it's empty, and each
 * thread with its buttons. `adds` is the words that go with it, and says whose they are.
 * @param {ReviewDiff} diff
 * @param {FinishList} list
 */
export function finishRows(diff, list) {
  return list.groups.map((group) => ({
    title: group.title,
    empty:
      group.to === "author"
        ? "No fix, and nothing to leave as it is"
        : diff.pull
          ? "You've written no comments"
          : "Nothing is left out",
    items: group.items.map((item) => {
      const thread = threadOf(diff, item.id);
      const buttons = !thread
        ? []
        : group.to === "author"
          ? [
              isMine(thread)
                ? { name: "remove", label: "Remove" }
                : { name: "undo", label: "Undo" },
            ]
          : [
              ...(thread.group === "decide" || thread.group === "marked"
                ? [{ name: "leave", label: "Leave it" }]
                : []),
              { name: "open", label: "Open" },
            ];
      const by = item.relayed ? "The drover quotes you" : "You add";
      const adds = item.note === null ? null : `${by}: ${item.note}`;
      // The CLI calls the overview "the round", for a reader that has no pane.
      const place =
        thread && !thread.file
          ? placeOf(thread)
          : pathShown(diff.pull, item.place);
      return {
        ...item,
        claim: linesShown(diff.pull, unmarked(item.claim)),
        place,
        adds,
        buttons,
      };
    }),
  }));
}

/**
 * What the finish list says finishing leads to.
 * @param {FinishList} list
 * @param {Pull} pull
 */
export const outcomeOf = ({ outcome }, pull) =>
  pull
    ? `${outcome}. Your comments stay here, where only you see them`
    : outcome;

/**
 * What the pane says after a command that worked, or null when the page shows it: a
 * question says who was sent it.
 * @param {string} stdout
 */
export function askedNote(stdout) {
  let result;
  try {
    result = JSON.parse(stdout);
  } catch {
    return null;
  }
  if (!result?.sent?.run) return null;
  const { sent } = result;
  const missed = sent.line_sent ? "" : ` · its line wasn't sent: ${why(sent)}`;
  return `Asked in ${result.id} · sent to run ${sent.run}${again(sent)}${missed}`;
}

/**
 * What the line under the header says about a submission while the pane shows `diff`:
 * where it went and what happens next in `said`, and what it carried in `did`. null once
 * it stops being true: a later round opened, or the worker answered what it carried. null
 * on another review's diff too, because the pane follows the active space.
 * @param {Receipt} receipt
 * @param {ReviewDiff} diff
 * @returns {{ said: string, did: string } | null}
 */
export function receiptLine({ space, worktree, round, result }, diff) {
  if (diff.space !== space || diff.worktree !== worktree) return null;
  if (diff.round > round) return null;
  if (!result)
    return {
      said: `Finished round ${round} · heelr didn't say where it went`,
      did: "",
    };
  const carried = [...result.comments, ...result.decisions];
  const answered = diff.threads.some(
    (thread) =>
      carried.some((id) => isNamed(thread, id)) &&
      thread.said.some((it) => it.who === "worker" && it.at > result.at),
  );
  if (answered) return null;
  const verb = result.finish === "approve" ? "approved" : "asked for fixes on";
  const list = carried.length > 0 ? `, with ${carried.join(", ")}` : "";
  const did = `${result.id} ${verb} round ${result.round}${list}`;
  // Once a blocked worker's submission waits no longer, the diff says what became of it:
  // the worker the watcher sent it to, or the run that ended.
  const waits = (diff.waiting ?? []).includes(result.id);
  const waited = !waits
    ? (diff.waited ?? []).find((each) => each.submission === result.id)
    : undefined;
  if (result.waits && waited?.sent)
    return { said: sentLine(result, waited.sent), did };
  if (result.waits && waited)
    return {
      said: `Submission ${result.id} went to nobody · run ${waited.ended ?? result.waits.run} ended while it waited`,
      did,
    };
  if (result.waits) {
    const later = result.waits.watched
      ? `the watcher sends it once ${result.waits.run} isn't`
      : "the space has no watcher to send it later";
    return {
      said: `Submission ${result.id} waits for ${worker(result.waits)}, which is blocked · ${later}`,
      did,
    };
  }
  if (result.sent) return { said: sentLine(result, result.sent), did };
  return {
    said: result.path
      ? `Recorded submission ${result.id} · no run was delivered in ${result.worktree}, so no worker was sent it`
      : `Recorded submission ${result.id} · it had nothing for a worker to read, so it went to nobody`,
    did,
  };
}

/**
 * Whether the header has room for the text of `line` beside `others`, its other words, in a pane
 * `wide` pixels wide. The widths are the most an average letter takes, so a line isn't cut.
 * @param {string} line
 * @param {string[]} others
 * @param {number} wide
 */
export const lineFits = (line, others, wide) =>
  wide >= 330 + 5 * line.length + 6 * others.join("").length;

/**
 * Whether the line about a submission closes itself: the worker has it, or there was nothing to
 * send. One that couldn't be sent, or still waits, stays until you dismiss it.
 * @param {Receipt} receipt
 * @param {ReviewDiff} diff
 */
export function receiptCloses({ result }, diff) {
  if (!result) return false;
  const waited = (diff.waited ?? []).find(
    (each) => each.submission === result.id,
  );
  const sent = result.sent ?? (result.waits ? waited?.sent : null);
  return sent ? sent.line_sent : !result.waits;
}

/**
 * What the overview shows above the comments: Markdown that's safe to draw, or a line that says
 * why there's none. A run's brief has a heading, and a line under it.
 * @typedef {{ heading?: string } & ({ markdown: string, line?: string } | { says: string })} Above
 */

/**
 * What the overview shows above the comments: a pull request's description as Markdown that's
 * safe to draw, or a line that says why there's none. Null for a run.
 * @param {ReviewDiff} diff
 * @returns {Above | null}
 */
export function descriptionOf(diff) {
  const { pull, description } = diff;
  if (!pull) return null;
  if (typeof description === "string")
    return description.trim()
      ? { markdown: markdownShown(description) }
      : { says: "No description" };
  return {
    says: isLatest(diff)
      ? "Heelr hasn't read the description yet. To read it, open the pull request's link again"
      : "Heelr kept no description for this round",
  };
}

/** The schema of `heelr state --json` this mod reads. */
export const STATE_SCHEMA = 1;

/**
 * The arguments that print a run's brief, by the path the review's diff gave.
 * @param {string} space
 * @param {string} path
 */
export function briefArgs(space, path) {
  return ["state", "--file", path, "--json", "--space", space];
}

/** A brief as it's drawn, and what part of it that is, or why it can't be read. */
/** @typedef {{ markdown: string, cut: string | null } | { error: string }} BriefText */

/**
 * Reads a brief as `heelr state --file` printed it.
 * @param {string} stdout
 * @returns {BriefText}
 */
export function parseBrief(stdout) {
  /** @type {import("../types/heelr").StateFile} */
  let file;
  try {
    file = JSON.parse(stdout);
  } catch {
    return { error: "heelr printed something that isn't JSON" };
  }
  return file?.schema === STATE_SCHEMA && typeof file.text === "string"
    ? { markdown: markdownShown(file.text), cut: file.cut ?? null }
    : {
        error: `this mod reads state schema ${STATE_SCHEMA}, and heelr printed schema ${file?.schema}`,
      };
}

/**
 * What the overview of a run shows above its threads: its brief under a line that says when the
 * run started, because what it was sent after that isn't there, or why there's none.
 * @param {RunBrief | null | undefined} brief
 * @param {BriefText | null} read Null until heelr has printed it.
 * @returns {Above}
 */
export function briefShown(brief, read) {
  const heading = "Brief";
  if (!brief) return { heading, says: "Heelr kept no brief for this round" };
  if (!read) return { heading, says: "Loading the brief" };
  if ("error" in read)
    return { heading, says: `Heelr couldn't read the brief: ${read.error}` };
  const at = brief.started
    ? ` at ${new Date(brief.started).toISOString().slice(0, 16).replace("T", " ")} UTC`
    : "";
  const cut = read.cut ? ` This is ${read.cut}.` : "";
  const line = `The run started with this${at}. What it was sent later isn't here.${cut}`;
  return { heading, line, markdown: read.markdown };
}

/**
 * Whether a review starts with the text over the overview's comments open: only while no finding
 * or comment is under it.
 * @param {ReviewDiff} diff
 */
export const startsOpen = (diff) => outside(diff, null).length === 0;

// A link's label as one text for each way to write it: any case, and across lines of a quote.
const labelKey = (/** @type {string} */ label) =>
  label
    .replace(/[\s>]+/g, "")
    .toLowerCase()
    .toUpperCase();

/**
 * Markdown with a joiner after the `!` of each `![` that could start an image: one with an
 * address or a reference after it, or whose own label is defined. It reads code as text.
 * @param {string} text
 */
function imagesOff(text) {
  // An escaped `[` starts no label, and a search from each one would take quadratic time.
  const defined = new Set(
    [...text.matchAll(/\\[^]|\[((?:\\[^]|[^[\]\\])+)\]:/g)].map(
      ([, label]) => label && labelKey(label),
    ),
  );
  // An image never goes past a blank line.
  return text
    .split(/(\n[ \t]*(?=\n))/)
    .map((part) => {
      const last = Math.max(part.lastIndexOf("]("), part.lastIndexOf("]["));
      return part.replace(
        /!(?=\[(?:((?:\\[^]|[^[\]\\])*)\](.?))?)/g,
        (mark, label, next, at) => {
          // With none of these, the first `]` is the one that ends the label.
          const ends = label !== undefined && !/[`\\<:.@$]/.test(label);
          const could = ends ? /[([]/.test(next) : at < last;
          const named = label !== undefined && defined.has(labelKey(label));
          return could || named ? `${mark}\u2060` : mark;
        },
      );
    })
    .join("");
}

/**
 * A stranger's Markdown as the page draws it. An image is a link to it, or its alternative
 * text inside another link, and a character reference that could hide text shows as typed.
 * @param {string} text
 */
export const markdownShown = (text) =>
  text
    .split("\n")
    .map(lineShown)
    .join("\n")
    // A zero-width space, which a bot writes in a name so that it tells nobody.
    .replace(/&#(?:0*8203|x0*200b);/gi, "")
    .replace(
      /\[!\[([^[\]\n]*)\](?:\([^()\n]*\)|\[[^[\]\n]*\])?\](?=[([])/g,
      (_, alt) => `[${alt || "image"}]`,
    )
    .replaceAll("![](", "![image](")
    .replace(
      /&(?!(?:amp|lt|gt|quot|nbsp|#39);)(?=(?:#\d+|#x[\da-f]+|[a-z][a-z\d]+);)/gi,
      "$&\u2060",
    )
    .replace(/^[^]*$/, imagesOff);

// The most characters a host can have, with room for a port. A longer one could fill the pane.
const HOST_MOST = 253 + ":65535".length;

/**
 * What the pane asks before it opens a stranger's link: its host in `says`, and its address
 * with each character that could hide percent-encoded. A user name before the host stops it.
 * @param {string} url
 */
export function linkAsked(url) {
  const address = url.replace(/[^!-[\]-~]/gu, encodeURIComponent);
  const site = /^https?:\/\/([^/?#]+)/i.exec(address)?.[1];
  const named = site?.includes("@") === true;
  const long = (site?.length ?? 0) > HOST_MOST;
  const says = named
    ? "Heelr doesn't open a link with a user name before its host, which can pass for the host"
    : long
      ? "Heelr doesn't open a link whose host is longer than a host can be"
      : site
        ? `This link goes to ${site}`
        : address
          ? "Heelr opens only http and https links, and this one is"
          : "The app doesn't say where this link goes";
  return { address, opens: site !== undefined && !named && !long, says };
}

/**
 * The clicked link whose bar is on screen: one from the overview of the round shown.
 * @template {{ round: number }} T
 * @param {T | null | undefined} linked
 * @param {boolean} fronted Whether the overview of a pull request is on screen.
 * @param {number | undefined} round
 */
export const linkShown = (linked, fronted, round) =>
  linked && fronted && linked.round === round ? linked : null;

/**
 * What the overview says while no thread is on it. A settled thread shows in
 * its own round, so the page names the rounds that hold some.
 * @param {ReviewDiff} diff
 */
function nothingSaid(diff) {
  const settled = (diff.rounds ?? [])
    .map(({ n, fixed, no_fix }) => ({ n, count: fixed + no_fix }))
    .filter(({ n, count }) => n !== diff.round && count > 0)
    .map(({ n, count }) => `${count} in round ${n}`);
  return settled.length === 0
    ? [saysFor(diff.pull).none]
    : [
        "Nothing is open on the overview",
        `Settled: ${listed(settled)}`,
        "To see them, choose the round above, or press o",
      ];
}

/**
 * What the header says: heelr's line of where the review stands, or a pull request's details.
 * `tooltip` adds the round's size, what came after the last round, and who read it.
 * @param {ReviewDiff} diff
 */
export function headline(diff) {
  const files = diff.files.length;
  const { pull } = diff;
  const over = diff.pushes?.over;
  const line = pull
    ? [
        `${pull.repository}#${pull.number}`,
        ...(over ? [over] : []),
        `by ${pull.author}`,
        `${pull.head} → ${pull.base}`,
        ...(pull.fork ? ["from a fork"] : []),
      ].join(" · ")
    : (diff.standing?.line ?? "");
  const tooltip = [
    ...(pull ? [pull.title] : []),
    line,
    `${files} file${files === 1 ? "" : "s"}`,
    sinceRound(diff.after),
    readBy(diff),
    stillReading(diff),
    endedEarly(diff),
  ];
  return {
    line,
    // What decides the header's rows, so a pull request that's merged moves no page.
    steady: over ? line.replace(` · ${over}`, "") : line,
    tooltip: tooltip.filter(Boolean).join(" · "),
  };
}

/**
 * What a key does on the page, or null for a key that does nothing there. The last six
 * act on the thread the page marks. A key that's held down counts once, except one that
 * only moves, so nobody decides a thread they haven't seen.
 * @param {string} key The key's name, as the app gives it.
 * @param {{ control?: boolean, alt?: boolean, platform?: boolean, shift?: boolean }} held
 * @param {boolean} [again] Whether the key was already down.
 * @param {Pull} [pull] A pull request has no worker to decide for, and no document.
 * @returns {"note" | "note-back" | "file" | "file-back" | "viewed" | "markdown" | "layout" | "list" | "above" | "rounds" | "commit" | "commit-back" | "press" | "fix" | "leave" | "ask" | "edit" | "undo" | "remove" | null}
 */
export function keyAction(key, held, again = false, pull = null) {
  if (pull && ["f", "l", "a", "u", "m"].includes(key)) return null;
  if (again && !["n", "p", "j", "k", "c"].includes(key)) return null;
  if (held.control || held.alt || held.platform) return null;
  if (key === "n") return held.shift ? "note-back" : "note";
  if (key === "c") return held.shift ? "commit-back" : "commit";
  if (held.shift) return null;
  if (key === "p") return "note-back";
  if (key === "j") return "file";
  if (key === "k") return "file-back";
  if (key === "m") return "markdown";
  if (key === "s") return "layout";
  if (key === "h") return "list";
  if (key === "b") return "above";
  if (key === "o") return "rounds";
  if (key === "enter") return "press";
  if (key === "f") return "fix";
  if (key === "l") return "leave";
  if (key === "a") return "ask";
  if (key === "e") return "edit";
  if (key === "u") return "undo";
  if (key === "r") return "remove";
  return key === "v" ? "viewed" : null;
}

/** What the mouse does, which Heelr Help lists above the pane's keys. @type {[string, string][]} */
export const MOUSE = [
  ["Drag", "Comment on the lines you drag over, on one side"],
  ["Click, click", "Comment on a line, then stretch the range to another"],
  ["Click a mark", "Go to the change or the thread it stands for"],
];

/** Each key, and what it does, as Heelr Help lists it. */
export const KEYS = [
  ["n / p", "The next thread, in whichever file, and the one before"],
  ["Shift+n", "The thread before, as p is"],
  ["f / l", "Fix it or leave it, then show the next thread to decide"],
  ["a", "Ask in the marked thread, and stay on it for the answer"],
  ["e / u", "Edit the note on your decision, and undo it, or your last one"],
  ["e / r", "Edit or remove a comment of yours that hasn't gone"],
  ["j / k", "The next file, and the one before"],
  ["v", "Tick the file as viewed and show the next, or take the tick off"],
  ["m", "A Markdown file as its source, or as a document again"],
  ["s", "The next layout of the diff: unified, split, or auto"],
  ["h", "Hide the list on the left, or show it again"],
  ["b", "On Overview, show the run's brief, or hide it"],
  ["c / Shift+c", "The next commit on Overview, and the one before"],
  ["Enter", "Show the marked commit's message, or hide it"],
  ["o", "The list of rounds, where Up, Down, and Enter choose one"],
  [
    "Space / Page Down",
    "Scroll the file down by a screen, and at its foot show more of it",
  ],
  ["Shift+Space / Page Up", "Scroll the file up by a screen"],
  ["Up / Down", "Scroll the file by a row"],
  ["Home / End", "The file's top, and its foot, with Ctrl or without"],
  [
    "Ctrl+Enter",
    "Do what the finish list's button says, or the composer's first",
  ],
  ["Esc", "Close the composer or an open list, or leave the filter"],
];

// What the pane's help says otherwise for a pull request, and null for what it hasn't got.
/** @type {Record<string, string | null>} */
const PULL_KEYS = {
  "Click a mark": "Go to the change or the comment it stands for",
  "n / p": "The next comment, in whichever file, and the one before",
  "Shift+n": "The comment before, as p is",
  "f / l": null,
  a: null,
  "e / u": null,
  "e / r": "Edit or remove the marked comment",
  m: null,
  b: "On Overview, show the description, or hide it",
  "Ctrl+Enter": "Add or save the comment you're writing",
  Esc: "Close a link's address, the comment you're writing, or an open list, or leave the filter",
};

/** The mouse and the keys that do something in a pull request's pane. */
export const pullKeys = () =>
  [...MOUSE, ...KEYS].flatMap(([keys, does]) => {
    const says = keys in PULL_KEYS ? PULL_KEYS[keys] : does;
    return says === null ? [] : [[keys, says]];
  });

/** @typedef {import("../types/heelr").RoundSummary} RoundSummary */

/**
 * What the header's control for the rounds says: the round the pane shows, and whether a
 * later one is there. `round` is null until heelr has said which is the latest.
 * @param {RoundSummary[]} rounds
 * @param {number | null} round
 */
export function roundLabel(rounds, round) {
  const latest = rounds.at(-1)?.n ?? null;
  const shown = round ?? latest;
  if (shown === null) return null;
  return {
    label: `On round ${shown} ▾`,
    behind: latest !== null && shown < latest,
  };
}

/**
 * What `go` takes to show round `n`: null for the latest, so the pane follows the rounds
 * that open after it.
 * @param {RoundSummary[]} rounds
 * @param {number} n
 */
export const roundToShow = (rounds, n) => (n === rounds.at(-1)?.n ? null : n);

/** How many rows the list of commits has until you ask for the rest. */
export const COMMITS_SHOWN = 8;

/**
 * A row of the list of commits. Only one that says what a press `does` can be pressed.
 * `short` is a title that was cut, and one that `wraps` takes the height the app lays it out in.
 * @typedef {{ kind: "round" | "note" | "commit" | "message" | "more", key: string, text: string, id?: string, short?: string, wraps?: boolean, message?: string, does?: string }} CommitRow
 */

// A title as the rows it takes, with each letter over its width, so the pane cuts before the app.
const titleRows = (
  /** @type {string} */ title,
  /** @type {number} */ width,
) => {
  const sizes = columnsOf(title) ?? Array(title.length).fill(1);
  const wide = sizes.map((size, at) => {
    if (/[A-Zmw@%]/.test(title[at])) return 1.8;
    return /[ fi.,jl:;rt'!()|]/.test(title[at]) ? 0.7 : Math.max(size, 1.15);
  });
  return wrap(title, width / LETTER, 20, wide);
};

/** What a round brought. @param {RoundSummary["commits"]} commits */
const broughtSays = (commits) => {
  if (!commits) return "Heelr kept no list of its commits";
  const { count, rewritten } = commits;
  const name = rewritten ? "new commit" : "commit";
  const says = [count === 0 ? "no commit" : plural(count, name)];
  if (rewritten) says.unshift("the branch was rewritten");
  return says.join(" · ");
};

/**
 * The list of commits on the overview: the shown round's, then each earlier round's, newest first.
 * It's short until `all`, `open` has the key of each open commit, and `width` is the text's.
 * @param {ReviewDiff} diff
 * @param {{ all: boolean, open: Record<string, boolean>, width: number }} view
 * @returns {CommitRow[]}
 */
export function commitRows(diff, view) {
  const rounds = (diff.rounds ?? []).filter(({ n }) => n <= diff.round);
  const rows = rounds.reverse().flatMap(({ n, commits }) => {
    const { count = 0, gone = 0, listed = [] } = commits ?? {};
    const left = count - gone - listed.length;
    /** @type {CommitRow[]} */
    const of = listed.map(({ id, message, cut }) => {
      const key = `commit|${n}|${id}`;
      const shown = linesShown(true, message).trimEnd();
      const [first] = shown.split("\n");
      const text = widen(first) || "No message";
      // The blank line after the title goes, and the indent of the next one stays.
      const rest = shown.slice(first.length).replace(/^\s*\n/, "");
      const out = "(Heelr left out the rest of this message)";
      const said = cut ? `${rest && `${rest}…\n`}${out}` : rest;
      const [start, over] = titleRows(text, view.width);
      const open = view.open[key] === true;
      return {
        kind: "commit",
        key,
        id: id.slice(0, 10),
        text,
        short: over && !open ? `${start.trimEnd()}…` : undefined,
        wraps: open,
        message: said,
        does:
          said || over ? `${open ? "Hide" : "Show"} the message` : undefined,
      };
    });
    const heading = `Round ${n} · ${broughtSays(commits)}`;
    const loose = "It holds work nobody had committed";
    if (commits?.uncommitted)
      of.unshift({ kind: "note", key: `uncommitted|${n}`, text: loose });
    of.unshift({ kind: "round", key: `brought|${n}`, text: heading });
    const note = (/** @type {number} */ many, /** @type {string} */ says) => {
      const text = `${plural(many, "commit")} ${says}`;
      if (many > 0) of.push({ kind: "note", key: `${text}|${n}`, text });
    };
    note(gone, "git no longer has");
    note(left, "older than these, not listed");
    return of;
  });
  const shown = view.all ? rows : rows.slice(0, COMMITS_SHOWN);
  // A heading isn't left at the foot without its commits.
  const next = rows[shown.length];
  if (next && next.kind !== "round" && shown.at(-1)?.kind === "round")
    shown.pop();
  const drawn = shown.flatMap((row) => {
    const { key, message } = row;
    if (!view.open[key] || !message) return [row];
    const text = message.split("\n").map(widen).join("\n");
    return [
      row,
      { kind: "message", key: `message|${key}`, id: "", text, wraps: true },
    ];
  });
  if (rows.length > COMMITS_SHOWN) {
    const all = rows.filter((row) => row.kind === "commit").length;
    const does = view.all
      ? "Show fewer commits"
      : `Show all: ${plural(all, "commit")} in ${plural(rounds.length, "round")}`;
    drawn.push({ kind: "more", key: "commits-more", text: does, does });
  }
  return /** @type {CommitRow[]} */ (drawn);
}

/**
 * What the page takes to mark the row after the one at `at`, or with `back` the one before, and to
 * go to it from a held place. It stops at either end, and is null when no row can be marked.
 * @param {CommitRow[]} rows
 * @param {string | null} at
 * @param {boolean} back
 */
export function commitAfter(rows, at, back) {
  const keys = rows.filter(({ id, does }) => id || does).map(({ key }) => key);
  const from = keys.indexOf(at ?? "");
  const to = from < 0 ? 0 : from + (back ? -1 : 1);
  const key = keys[to] ?? keys[from];
  return key ? { at: key, want: key, held: null, frontAt: null } : null;
}

// "1 must, 2 should", without what there's none of.
const counts = (/** @type {[number, string][]} */ parts) =>
  parts
    .filter(([count]) => count > 0)
    .map(([count, name]) => `${count} ${name}`)
    .join(", ");

const plural = (/** @type {number} */ count, /** @type {string} */ name) =>
  `${count} ${name}${count === 1 ? "" : "s"}`;

/**
 * The rows of the list of rounds, newest first. A text is empty when heelr has no number for
 * it, as for the size of a round opened before heelr recorded one.
 * @param {RoundSummary[]} rounds
 * @param {Pull} [pull]
 */
export const roundRows = (rounds, pull) =>
  rounds
    .map((round) => {
      const { n, files, grew, commits } = round;
      return {
        n,
        key: `round|${n}`,
        name: `Round ${n}`,
        files: files === null ? "" : plural(files, "file"),
        commits: commits?.count
          ? plural(commits.count, "commit")
          : commits
            ? commits.uncommitted
              ? "uncommitted"
              : "no commit"
            : "",
        grew:
          grew === null
            ? ""
            : grew === 0
              ? "same size"
              : `${grew > 0 ? "grew" : "shrank"} ${plural(Math.abs(grew), "line")}`,
        found: [
          round.found_nothing ? "found nothing" : "",
          counts([
            [round.must, "must"],
            [round.should, "should"],
            [round.consider, "consider"],
            [round.note, round.note === 1 ? "note" : "notes"],
            [
              round.comments,
              `${saysFor(pull).count}${round.comments === 1 ? "" : "s"}`,
            ],
          ]),
        ]
          .filter(Boolean)
          .join(", "),
        became: counts([
          [round.fixed, "fixed"],
          [round.marked, "marked fixed"],
          [round.no_fix, "no fix"],
        ]),
        // A comment that only you see waits for nobody.
        open: pull ? "" : counts([[round.open, "open"]]),
      };
    })
    .reverse();

/**
 * What a key does while the list of rounds is open: mark another row, show the marked
 * round, or close the list. Null for any other key, and for a held one that doesn't move.
 * @param {string} key
 * @param {RoundSummary[]} rounds
 * @param {number} at The marked round.
 * @param {boolean} [again] Whether the key was already down.
 * @returns {{ at: number } | { show: number } | "close" | null}
 */
export function roundsKey(key, rounds, at, again = false) {
  if (again && key !== "up" && key !== "down") return null;
  if (key === "escape" || key === "o") return "close";
  if (key === "enter") return { show: at };
  if (key !== "up" && key !== "down") return null;
  const numbers = rounds.map((round) => round.n);
  const to = numbers[numbers.indexOf(at) + (key === "up" ? 1 : -1)];
  return { at: to ?? at };
}

/**
 * Whether an error of `exec` says the program started and was stopped at its time limit.
 * Such a program might have done its work, so it isn't run again under another name.
 * @param {unknown} error
 */
export function ranOut(error) {
  return /took longer than .* and was stopped/.test(
    String(/** @type {{ message?: unknown }} */ (error)?.message ?? error),
  );
}

/**
 * The review a submission was made in: its space, its worktree, and the round.
 * @typedef {{ space: string, worktree: string, round: number }} Submitting
 */

/**
 * What the pane says of a worktree with no review round yet, or null for any other error.
 * heelr names the worktree in the error that `heelr review diff` prints for one.
 * @param {string} error
 * @param {boolean} [isPull] Whether the pane was opened for a pull request.
 */
export function notReviewed(error, isPull = false) {
  // Without the pull request's folder, heelr takes the call for a run's.
  if (isPull)
    return error.includes("no space given")
      ? "This pull request's review is gone from this computer. Open it again from Review a pull request in the Heelr menu."
      : null;
  const name = /^\s*(?:\d+: )?(\S+) has no review round yet$/m.exec(error)?.[1];
  return name === undefined
    ? null
    : `${name} hasn't been reviewed yet. A review starts when its worker delivers.`;
}

/**
 * What a submission that succeeded left for the line under the header: the review it was
 * submitted in, and what the command printed, or null for output that
 * isn't a submission.
 * @typedef {Submitting & { result: Submitted | null }} Receipt
 */

/**
 * The receipt of a submission made in `review`, from what `heelr review send --json`
 * printed.
 * @param {string} stdout
 * @param {Submitting} review
 * @returns {Receipt}
 */
export function receipt(stdout, review) {
  let result;
  try {
    result = JSON.parse(stdout);
  } catch {
    return { ...review, result: null };
  }
  return {
    ...review,
    result: typeof result?.id === "string" ? result : null,
  };
}

/**
 * What the line says of a submission sent to a worker: the worker, whether heelr started
 * it again, and what happens next, or why its line didn't reach it.
 * @param {Submitted} result
 * @param {Sent} sent
 */
function sentLine(result, sent) {
  const then = sent.line_sent
    ? result.finish === "approve"
      ? "it changes nothing"
      : "it makes the fixes and delivers again"
    : `its line didn't reach the worker: ${why(sent)}`;
  return `Sent submission ${result.id} to ${worker(sent)}${again(sent)} · ${then}`;
}

/**
 * A worker as the line names it: its run, and its terminal.
 * @param {{ run: string, address: string }} to
 */
function worker(to) {
  return `${to.run} (${to.address})`;
}

/**
 * Whether heelr had to start a worker again to send it a file, and how.
 * @param {Sent} sent
 */
function again(sent) {
  return sent.reached === "resumed"
    ? ", which heelr started again with the session it had"
    : sent.reached === "fresh"
      ? ", which heelr started again with a new session"
      : "";
}

/**
 * Why a file's line didn't reach its worker.
 * @param {Sent} sent
 */
function why(sent) {
  return sent.reason ?? "hc gave no reason";
}

/**
 * A comment's body cut at its suggestions: what it says, and each fenced `suggestion`
 * block's lines, in order. A piece that says nothing is left out.
 * @param {string} body
 * @returns {{ text: string, suggests: boolean }[]}
 */
export function bodyParts(body) {
  /** @type {{ text: string, suggests: boolean }[]} */
  const parts = [];
  const said = (/** @type {string} */ text) => {
    if (text.trim()) parts.push({ text: text.trim(), suggests: false });
  };
  let from = 0;
  for (const block of body.matchAll(
    /^(`{3,})suggestion[^\n]*\n([\s\S]*?)\n?^\1[ \t]*$/gm,
  )) {
    said(body.slice(from, block.index));
    parts.push({ text: block[2], suggests: true });
    from = block.index + block[0].length;
  }
  said(body.slice(from));
  return parts;
}

/** Whether a comment's body holds a suggestion, which is code. @param {string} body */
export const suggests = (body) => bodyParts(body).some((it) => it.suggests);

/** The box a comment is typed in, in pixels: its fewest rows, a row, and its frame. */
export const TYPED = { rows: 4, line: 19, frame: 18 };

/**
 * How high the box a comment is typed in is, in whole rows. It holds all of its text until
 * it's half the pane high, and then scrolls.
 * @param {number} text How high the text is, with its long lines wrapped.
 * @param {number} pane How high the pane is, under its header.
 */
export function typedHeight(text, pane) {
  const { rows, line, frame } = TYPED;
  const most = Math.max(rows, Math.floor((pane / 2 - frame) / line));
  const takes = Math.max(rows, Math.round(text / line));
  return Math.min(takes, most) * line + frame;
}

/**
 * Whether the page goes to the composer's buttons once its text is another height. It does
 * when the last render asked for it or changed the text, unless the pane's width changed.
 * @param {{ asked: boolean, before: string, text: string }} render
 * @param {number} was How wide the pane was at the measure before.
 * @param {number} is
 */
export const followsText = ({ asked, before, text }, was, is) =>
  (asked || text !== before) && Math.abs(is - was) < 1;

/**
 * One part of a finding's or a comment's box: a label over its text. `code` says the
 * text is lines of the file, drawn in the file's `language`: `added` for lines the
 * engineer suggests, and `context` for the lines a comment is on. `typed` keeps its marks.
 * @typedef {{ label: string, text: string, typed?: boolean, colour?: string, code?: "added" | "context", language?: string | null }} DetailPart
 */

/** The space between two of the composer's buttons. */
export const BUTTON_GAP = 8;

// How wide a button of a thread's row is drawn for its label: its text at 11 pixels, and
// what's around it.
const buttonWidth = (/** @type {string} */ label) =>
  Math.ceil(label.length * 7) + 20;

/**
 * A row's buttons, left to right, each as wide as its label needs. [`buttonAt`]
 * says which one a click on the row is on.
 * @template {{ label: string }} B
 * @param {B[]} buttons
 */
const sized = (buttons) =>
  buttons.map((button) => ({
    ...button,
    width: buttonWidth(button.label),
  }));

/**
 * What's drawn beside each other, as the rows it takes in `room` pixels. One wider than
 * that has a row of its own.
 * @template {{ width: number }} T
 * @param {T[]} things
 * @param {number} room
 * @param {number} [gap] What's between two of them.
 * @returns {T[][]}
 */
export function wrapped(things, room, gap = BUTTON_GAP) {
  /** @type {T[][]} */
  const rows = [];
  let left = 0;
  for (const thing of things) {
    if (rows.length > 0 && thing.width <= left) rows.at(-1)?.push(thing);
    else {
      rows.push([thing]);
      left = room;
    }
    left -= thing.width + gap;
  }
  return rows;
}

/**
 * A button's label in three parts, so the letter that presses it can be drawn bolder: what's
 * before it, such as a tick, the letter, and the rest. Null when its first letter isn't the key.
 * @param {string} label
 * @param {string} [key]
 */
export function letterOf(label, key) {
  const at = label.search(/[A-Z]/);
  return key && label[at]?.toLowerCase() === key
    ? [label.slice(0, at), label[at], label.slice(at + 1)]
    : null;
}

/**
 * Which of a row's `buttons` a click on their row is on, or null for a click in a
 * gap or beside them. `x` counts from the row's left edge, where `indent` is before the
 * first button. Null too when the pointer's place isn't known.
 * @template {{ width: number }} T
 * @param {T[]} buttons
 * @param {number | null} x
 * @param {number} indent
 * @returns {T | null}
 */
export function buttonAt(buttons, x, indent) {
  if (x === null) return null;
  let start = indent;
  for (const button of buttons) {
    if (x >= start && x < start + button.width) return button;
    start += button.width + BUTTON_GAP;
  }
  return null;
}

/**
 * The parts of a detail pane that say something. A part with no text is left out.
 * @param {(Omit<DetailPart, "text"> & { text: string | null | undefined })[]} parts
 */
const saying = (parts) =>
  parts.flatMap((part) => (part.text ? [{ ...part, text: part.text }] : []));

/**
 * How many digits a file's largest line number has, and never fewer than 2. It counts the
 * lines after the last change too, so showing more of the file never moves its text.
 * @param {DiffFile | undefined} file
 */
export function digits(file) {
  let [old, next] = [0, 0];
  for (const row of file?.rows ?? []) {
    old = Math.max(old, row.old ?? 0);
    next = Math.max(next, row.new ?? 0);
  }
  // Both sides hold the lines after the last change.
  const after = Math.max(0, (file?.lines ?? 0) - next);
  return Math.max(2, String(Math.max(old, next) + after).length);
}

// How many lines a folded file keeps on each side of a change, as heelr's own diff does.
const CONTEXT = 3;

// How many lines a click on a gap shows at each of its ends.
const STEP = 20;

// How many of a file's items are drawn until the engineer asks for the rest.
const FILE_CAP = 400;

/** What git says the lines after a hunk's heading are in: the text after its numbers. */
const headingText = (/** @type {string} */ heading) =>
  /^@@[^@]*@@ ?(.*)$/.exec(heading)?.[1].trim() ?? "";

/** @returns {GapItem} */
const gap = (
  /** @type {number} */ from,
  /** @type {number | null} */ to,
  /** @type {string} */ text,
) => ({
  key: `gap-${from}`,
  kind: "gap",
  from,
  to,
  count: to === null ? null : to - from + 1,
  text,
});

/**
 * Which rows of a file that heelr printed whole are drawn: each changed line, the
 * lines within three of one, a line a finding or a comment sits on, and each line the
 * engineer asked for.
 * @param {DiffFile} file
 * @param {Set<number>} shown
 */
function kept(file, shown) {
  const changed = file.rows.map((row) => row.kind !== "context");
  return file.rows.map((row, index) => {
    if (changed[index]) return row.kind !== "hunk";
    if (row.threads?.length) return true;
    if (row.new !== null && shown.has(row.new)) return true;
    for (let near = index - CONTEXT; near <= index + CONTEXT; near++)
      if (near !== index && changed[near] && file.rows[near].kind !== "hunk")
        return true;
    return false;
  });
}

/**
 * What the page draws for a file: what [`lines`] gives, with a gap wherever lines of the
 * file aren't shown. A gap's key stays the same between refreshes. `shown` holds the
 * lines of gaps the engineer asked for.
 *
 * A file heelr printed three lines around each change of has a gap at each hunk's
 * heading, and one after its last row, because the file might go on. A file heelr
 * printed whole is folded here, so a gap is every run of lines far from a change.
 * @param {ReviewDiff} diff
 * @param {string} path
 * @param {number[]} [shown]
 * @param {boolean} [all] Whether every line of a file heelr printed whole is drawn.
 * @param {string | null} [refused] The held file heelr couldn't send the rows of.
 * @returns {(Item | GapItem)[]}
 */
export function fold(diff, path, shown = [], all = false, refused = null) {
  const file = diff.files.find((f) => f.path === path);
  const items = lines(diff, path, refused);
  if (!file || file.rows.length === 0) return items;
  // The items of each row, by the row's index.
  /** @type {Map<number, Item[]>} */
  const byRow = new Map();
  let index = -1;
  for (const item of items) {
    const row = /^row-(\d+)$/.exec(item.key)?.[1];
    if (row !== undefined) index = Number(row);
    byRow.set(index, [...(byRow.get(index) ?? []), item]);
  }
  const keep = !file.whole
    ? null
    : all
      ? file.rows.map((row) => row.kind !== "hunk")
      : kept(file, new Set(shown));
  /** @type {(Item | GapItem)[]} */
  const folded = [];
  // The last line drawn on each side, and the first line of a run that isn't drawn.
  let [old, next] = [0, 0];
  /** @type {number | null} */
  let hidden = null;
  file.rows.forEach((row, at) => {
    if (row.kind === "hunk") {
      if (keep) return;
      const first = file.rows
        .slice(at + 1)
        .find((later) => later.kind === "hunk" || later.old !== null);
      const before = first && first.old !== null ? first.old - old - 1 : 0;
      if (before > 0)
        folded.push(gap(next + 1, next + before, headingText(row.text)));
      return;
    }
    if (keep && !keep[at]) {
      hidden ??= row.new;
      [old, next] = [row.old ?? old, row.new ?? next];
      return;
    }
    if (hidden !== null) folded.push(gap(hidden, next, ""));
    hidden = null;
    [old, next] = [row.old ?? old, row.new ?? next];
    folded.push(...(byRow.get(at) ?? []));
  });
  if (hidden !== null) folded.push(gap(hidden, next, ""));
  const ends = file.status === "added" || file.status === "deleted";
  if (!keep && !ends) folded.push(gap(next + 1, null, ""));
  return folded;
}

/**
 * The lines a click on a gap shows: all of a gap of 40 lines or fewer, and otherwise 20
 * at each end. A gap at the top of a file shows the 20 above the change below it, and
 * one heelr gave no end for shows the 20 after the change above it.
 * @param {{ from: number, to: number | null }} gap
 */
export function reveal(gap) {
  const run = (/** @type {number} */ from, /** @type {number} */ to) =>
    Array.from({ length: to - from + 1 }, (_, n) => from + n);
  if (gap.to === null) return run(gap.from, gap.from + STEP - 1);
  if (gap.to - gap.from < 2 * STEP) return run(gap.from, gap.to);
  const above = run(gap.to - STEP + 1, gap.to);
  return gap.from === 1
    ? above
    : [...run(gap.from, gap.from + STEP - 1), ...above];
}

/**
 * What a gap's row says: "12 unmodified lines", with what git says they're in, or "Show
 * more lines" for one heelr gave no end for.
 * @param {{ count: number | null, text: string }} gap
 */
export function gapLabel(gap) {
  if (gap.count === null) return "Show more lines";
  const lines = `${gap.count} unmodified line${gap.count === 1 ? "" : "s"}`;
  return gap.text ? `${lines} · ${gap.text}` : lines;
}

/**
 * How many of a file's items are drawn after a click on its `cut` row: 1,000 more.
 * @param {number | undefined} cap
 */
export const raised = (cap) => (cap ?? FILE_CAP) + 1000;

/**
 * What the page draws for one file: what [`outside`] gives, then the file's folded rows.
 * It draws 400 of them until the engineer asks for more, and `cut` counts the rest. With
 * no `path`, it's the round's page, which says so when nothing is on it.
 * @param {ReviewDiff} diff
 * @param {string | null} path
 * @param {PageView} view
 * @returns {PageItem[]}
 */
export function filePage(diff, path, view) {
  const notes = outside(diff, path);
  if (path === null) {
    /** @type {Item[]} */
    const said =
      notes.length > 0
        ? notes
        : nothingSaid(diff).map((text, n) => ({
            key: `message${n || ""}`,
            kind: "message",
            text,
          }));
    return said.map((item) => ({ ...item, path: "" }));
  }
  const all = fold(
    diff,
    path,
    view.shown[path],
    view.all?.[path] === true,
    view.refused,
  );
  const cap = view.caps[path] ?? FILE_CAP;
  /** @type {PageItem[]} */
  const items = [...notes, ...all.slice(0, cap)].map((item) => ({
    ...item,
    path,
  }));
  if (all.length > cap)
    items.push({
      key: "cut",
      kind: "cut",
      count: all.length - cap,
      hides: changeIn(all.slice(cap)),
      path,
    });
  return items;
}

/**
 * The item of the page the composer's text is drawn under: the last line `place` covers
 * that the page shows. -1 for a place on a whole file or on the round, and for one the
 * page shows no line of, whose text is drawn at the foot of the page.
 * @param {ReviewDiff} diff
 * @param {PageItem[]} items
 * @param {Place | null} place
 */
export function composerAt(diff, items, place) {
  let last = -1;
  items.forEach((item, index) => {
    if (inPlace(diff, item.path, item.key, place)) last = index;
  });
  return last;
}

/**
 * Whether a file has lines its diff doesn't show, so the page can offer every line of
 * it: one the round changed part of, or renamed.
 * @param {DiffFile | undefined} file
 */
export function canExpand(file) {
  return (
    file !== undefined &&
    !file.binary &&
    file.status !== "added" &&
    file.status !== "deleted"
  );
}

/**
 * What a file's changed lines are, as a short string. A file the engineer marked as
 * viewed keeps the mark while this stays the same, so a later round that changes the
 * file again asks for another look. It reads the added and the removed lines alone, so
 * it's the same once the engineer shows more of the file. heelr gives it as the file's
 * `digest`, which is there when the file's rows aren't. A heelr from before `digest`
 * leaves the rows to read.
 * @param {DiffFile} file
 */
function stamp(file) {
  if (file.digest)
    return `${file.status}:${file.old_path ?? ""}:${file.digest}`;
  let hash = 5381;
  for (const row of file.rows) {
    if (row.kind !== "added" && row.kind !== "removed") continue;
    const text = `${row.kind}:${row.text}\n`;
    for (let at = 0; at < text.length; at++)
      hash = (hash * 33 + text.charCodeAt(at)) >>> 0;
  }
  return `${file.status}:${file.old_path ?? ""}:${hash}`;
}

/**
 * What [`stamp`] gives for each file of the round, by its path. The pane works them out
 * once for each diff it's given, because a render has 50 ms and a stamp reads every
 * changed line.
 * @param {ReviewDiff} diff
 * @returns {Record<string, string>}
 */
export function stamps(diff) {
  return Object.fromEntries(diff.files.map((file) => [file.path, stamp(file)]));
}

/**
 * The marks after the engineer marks a file as viewed, or with `on` false takes the
 * mark off. A file the round doesn't hold changes nothing.
 * @param {Record<string, string>} stamps What [`stamps`] gives for the round.
 * @param {Record<string, string>} viewed
 * @param {string} path
 * @param {boolean} on
 */
export function markViewed(stamps, viewed, path, on) {
  const { [path]: _was, ...rest } = viewed;
  return path in stamps && on ? { ...rest, [path]: stamps[path] } : rest;
}

/**
 * Whether the engineer marked a file as viewed, and it hasn't changed since.
 * @param {Record<string, string>} stamps
 * @param {Record<string, string>} viewed
 * @param {string | null} path
 */
export function isViewed(stamps, viewed, path) {
  return path !== null && path in stamps && viewed[path] === stamps[path];
}

/**
 * The next file after `path` that isn't viewed, going on from the first after the last.
 * Null when none is left.
 * @param {string[]} order
 * @param {Record<string, string>} stamps
 * @param {Record<string, string>} viewed
 * @param {string} path
 * @param {string[]} [listed] The files the list shows, when it's filtered.
 */
export function nextToView(order, stamps, viewed, path, listed = order) {
  const at = order.indexOf(path);
  return (
    [...order.slice(at + 1), ...order.slice(0, at)].find(
      (file) => listed.includes(file) && !isViewed(stamps, viewed, file),
    ) ?? null
  );
}

/**
 * What the list of files says of the engineer's progress: "3/22 viewed".
 * @param {Record<string, string>} stamps
 * @param {Record<string, string>} viewed
 */
export function progress(stamps, viewed) {
  const paths = Object.keys(stamps);
  const done = paths.filter((path) => viewed[path] === stamps[path]);
  return `${done.length}/${paths.length} viewed`;
}

/**
 * @typedef {ReturnType<typeof fileRows>[number]} Listed
 * @typedef {{ name: string, path: string, folders: Folder[], files: Listed[] }} Folder
 */

// Folders and files in the order of their names, whatever their case.
const byName = (
  /** @type {{ name: string }} */ a,
  /** @type {{ name: string }} */ b,
) => (a.name.toLowerCase() < b.name.toLowerCase() ? -1 : 1);

/**
 * A folder with its folders and files in order, and each folder under it that holds
 * one folder and no file joined with that folder, as `skills/planner`.
 * @param {Folder} folder
 * @returns {Folder}
 */
function tidy(folder) {
  const folders = folder.folders.map(tidy).sort(byName);
  const files = [...folder.files].sort(byName);
  if (folder.name && files.length === 0 && folders.length === 1) {
    const [only] = folders;
    return { ...only, name: `${folder.name}/${only.name}` };
  }
  return { ...folder, folders, files };
}

/**
 * Files as a tree of the folders they're in.
 * @param {Listed[]} files
 */
function nest(files) {
  /** @type {Folder} */
  const root = { name: "", path: "", folders: [], files: [] };
  for (const file of files) {
    let at = root;
    for (const part of file.path.split("/").slice(0, -1)) {
      const path = `${at.path}${part}/`;
      let next = at.folders.find((folder) => folder.path === path);
      if (!next) {
        next = { name: part, path, folders: [], files: [] };
        at.folders.push(next);
      }
      at = next;
    }
    at.files.push(file);
  }
  return tidy(root);
}

/**
 * The round's files as rows of a tree: each folder before the files beside it, both in
 * the order of their names. A folder is open unless the engineer closed it. With a
 * `filter`, the tree holds only the files whose path has that text, in any case, and
 * every folder is open. A file is `viewed` while its mark matches its stamp.
 * @param {ReviewDiff} diff
 * @param {TreeLook} [look]
 * @returns {TreeRow[]}
 */
export function tree(diff, look = {}) {
  const filter = (look.filter ?? "").trim().toLowerCase();
  const files = fileRows(diff).filter((file) =>
    file.path.toLowerCase().includes(filter),
  );
  const viewed = look.viewed ?? {};
  const marks = look.stamps ?? {};
  /** @type {TreeRow[]} */
  const rows = [];
  const add = (/** @type {Folder} */ folder, /** @type {number} */ depth) => {
    for (const sub of folder.folders) {
      const open = filter !== "" || !look.closed?.[sub.path];
      rows.push({
        key: `folder|${sub.path}`,
        kind: "folder",
        path: sub.path,
        name: pathShown(diff.pull, sub.name),
        depth,
        open,
      });
      if (open) add(sub, depth + 1);
    }
    for (const file of folder.files)
      rows.push({
        ...file,
        name: pathShown(diff.pull, file.name),
        key: `file|${file.path}`,
        kind: "file",
        depth,
        viewed: isViewed(marks, viewed, file.path),
      });
  };
  add(nest(files), 0);
  return rows;
}

/**
 * How the list of files is measured, in pixels: the narrowest and the widest it's made
 * to fit its names, what each folder a row is under moves it in by, how wide a
 * character of a name is, and what a row holds around its name. That's its padding, its
 * letter, and room for the tick of a viewed file. A count of comments or of findings
 * takes `count` and then `digit` for each of its digits.
 */
export const SIDE = {
  least: 232,
  most: 360,
  indent: 14,
  char: 6,
  around: 58,
  count: 6,
  digit: 7,
};

/**
 * What a row of the list of files holds beside its name, in pixels: what's around
 * every name, the folders it's under, and each count it shows.
 * @param {{ depth: number, threads?: number }} row
 */
function beside(row) {
  const { threads = 0 } = row;
  const count =
    threads > 0 ? SIDE.count + String(threads).length * SIDE.digit : 0;
  return SIDE.around + row.depth * SIDE.indent + count;
}

/**
 * How wide the list of files is made: as wide as its widest row needs, and between
 * `SIDE.least` and `SIDE.most`. Give it the tree with every folder open and no filter,
 * so the list keeps its width while the engineer filters it or closes a folder.
 * @param {{ name: string, depth: number, threads?: number }[]} rows What [`tree`] gives.
 */
export function sideWidth(rows) {
  const widest = Math.max(
    0,
    ...rows.map((row) => beside(row) + row.name.length * SIDE.char),
  );
  return Math.min(SIDE.most, Math.max(SIDE.least, Math.ceil(widest)));
}

/**
 * How many characters of a row's name fit in a list of files `width` pixels wide.
 * Never fewer than 5, which [`middle`] can still cut.
 * @param {number} width
 * @param {{ depth: number, threads?: number }} row
 */
export function nameRoom(width, row) {
  return Math.max(5, Math.floor((width - beside(row)) / SIDE.char));
}

/**
 * A name cut in its middle to `most` characters, so its start and its end both show:
 * `ledger-…test.rs`. A name that fits is given whole.
 * @param {string} name
 * @param {number} most At least 3.
 */
export function middle(name, most) {
  if (name.length <= most) return name;
  const tail = Math.floor((most - 1) / 2);
  const head = most - 1 - tail;
  const end = name.length - tail;
  return `${name.slice(0, halves(name, head) ? head - 1 : head)}…${name.slice(halves(name, end) ? end + 1 : end)}`;
}

/**
 * The round's files in the order the tree lists them, which is the order Prev and Next
 * go through them, whatever folder is closed. With a `filter`, only those it keeps.
 * @param {ReviewDiff} diff
 * @param {string} [filter]
 */
export function fileOrder(diff, filter = "") {
  return tree(diff, { filter }).flatMap((row) =>
    row.kind === "file" ? [row.path] : [],
  );
}

/**
 * The file the page shows: the one the engineer chose while the round still has it, and
 * otherwise the first. Null for a round with no file, which shows the round's page.
 * @param {string[]} order What [`fileOrder`] gives.
 * @param {string | null} chosen
 */
export function shownFile(order, chosen) {
  return chosen !== null && order.includes(chosen)
    ? chosen
    : (order[0] ?? null);
}

/**
 * The file after `path` in the tree's order, or with `back` the one before it. Null
 * when there's none, as at either end. The round's page is before the first file.
 * @param {string[]} order
 * @param {string | null} path
 * @param {boolean} [back]
 * @param {string[]} [listed] The files the list shows, when it's filtered.
 */
export function fileAfter(order, path, back = false, listed = order) {
  const at = path === null ? -1 : order.indexOf(path);
  if (path !== null && at < 0) return null;
  const on = back
    ? order.slice(0, Math.max(at, 0)).reverse()
    : order.slice(at + 1);
  return on.find((file) => listed.includes(file)) ?? null;
}

/**
 * The place in the list of the row it scrolls to when it's drawn: the one `waiting`, else
 * the first of another review's list, which is `anew`. -1 to stay where it is.
 * @param {string[]} keys
 * @param {string | null} waiting
 * @param {boolean} anew
 */
export function listRow(keys, waiting, anew) {
  const row = waiting === null ? -1 : keys.indexOf(waiting);
  return row < 0 && anew ? 0 : row;
}

/**
 * What the list of files does when the page goes from the file `from` to `to`: the folders
 * that stay closed, and the key of the row to scroll to, or null to stay where it is.
 * @param {ReviewDiff} diff
 * @param {TreeLook} look
 * @param {string | null} from
 * @param {string | null} to
 * @param {string | null} [waiting] The row a hidden list hasn't scrolled to yet.
 * @returns {{ closed: Record<string, boolean>, row: string | null }}
 */
export function follow(diff, look, from, to, waiting = null) {
  const { filter = "", closed = {} } = look;
  if (to === from) return { closed, row: waiting };
  if (to === null) return { closed, row: null };
  // A filter opens every folder itself, so the ones you closed stay closed under it.
  const kept = filter.trim()
    ? closed
    : Object.fromEntries(
        Object.entries(closed).filter(([path]) => !to.startsWith(path)),
      );
  const row = tree(diff, { filter, closed: kept }).find(
    (listed) => listed.kind === "file" && listed.path === to,
  );
  return row ? { closed: kept, row: row.key } : { closed, row: null };
}

/**
 * Where a file is among the round's: "6 / 22". Empty for the round's page.
 * @param {string[]} order
 * @param {string | null} path
 */
export function position(order, path) {
  const at = path === null ? -1 : order.indexOf(path);
  return at < 0 ? "" : `${at + 1} / ${order.length}`;
}

/**
 * The lines a place covers, as a fenced `suggestion` block for the composer, which the
 * engineer then edits to what they want. Null for a place that isn't on lines of the
 * snapshot, or that covers a line the diff doesn't show.
 * @param {ReviewDiff} diff
 * @param {Place | null} place
 */
export function suggestion(diff, place) {
  if (!onLine(place) || place.old) return null;
  const last = lastLine(place.line, place.end);
  const file = diff.files.find((f) => f.path === place.file);
  const texts = (file?.rows ?? [])
    .filter(
      (row) => row.new !== null && row.new >= place.line && row.new <= last,
    )
    .map((row) => /** @type {{ raw?: string }} */ (row).raw ?? row.text);
  if (texts.length !== last - place.line + 1) return null;
  const code = texts.join("\n");
  // A fence is longer than any run of backticks in what it holds.
  const longest = Math.max(
    2,
    ...(code.match(/`+/g) ?? []).map((run) => run.length),
  );
  const fence = "`".repeat(longest + 1);
  return `${fence}suggestion\n${code}\n${fence}`;
}

/**
 * The composer's text with a suggestion block added under what it already says. A text
 * that already holds a suggestion stays as it is, so a second click adds no second copy.
 * @param {string} body
 * @param {string} block
 */
export function withSuggestion(body, block) {
  if (bodyParts(body).some((part) => part.suggests)) return body;
  return body.trim() ? `${body.trimEnd()}\n\n${block}\n` : `${block}\n`;
}

/**
 * What a piece of a line is, for its colour. Null is text with no colour of its own.
 * @typedef {"keyword" | "string" | "comment" | "number" | "type" | "function"} TokenKind
 * @typedef {{ text: string, kind: TokenKind | null }} Run
 */

/** The language each file extension is highlighted as. */
/** @type {Record<string, string>} */
const LANGUAGES = {
  rs: "rust",
  cs: "csharp",
  csx: "csharp",
  ts: "typescript",
  tsx: "typescript",
  mts: "typescript",
  js: "typescript",
  jsx: "typescript",
  mjs: "typescript",
  cjs: "typescript",
  md: "markdown",
  markdown: "markdown",
  mdx: "markdown",
};

const words = (/** @type {string} */ list) => new Set(list.split(" "));

/** The words each language keeps for itself. */
/** @type {Record<string, Set<string>>} */
const KEYWORDS = {
  rust: words(
    "as async await break const continue crate dyn else enum extern false fn for if impl in let loop match mod move mut pub ref return self Self static struct super trait true type unsafe use where while",
  ),
  csharp: words(
    "abstract as async await base bool break byte case catch char class const continue decimal default do double else enum event false finally float for foreach get if in int interface internal is long namespace new null object out override params private protected public readonly ref return sealed set short static string struct switch this throw true try typeof uint ulong using var virtual void while",
  ),
  typescript: words(
    "abstract any as async await boolean break case catch class const continue default delete do else enum export extends false finally for from function if implements import in instanceof interface let new null number of private protected public readonly return static string super switch this throw true try type typeof undefined var void while",
  ),
};

/**
 * The language a file's lines are highlighted as, by the end of its name, or null for a
 * file the pane draws in one colour.
 * @param {string | null} path
 */
export function languageOf(path) {
  return LANGUAGES[extensionOf(path)] ?? null;
}

/**
 * The end of a file's name, in lowercase, or an empty string for a name without one.
 * @param {string | null} path
 */
function extensionOf(path) {
  return /\.([A-Za-z0-9]+)$/.exec(path ?? "")?.[1].toLowerCase() ?? "";
}

// A comment, a string, a number, a name, or anything else, in that order. A string that
// its line doesn't close runs to the line's end.
const CODE =
  /(\/\/.*|\/\*.*?(?:\*\/|$))|("(?:[^"\\]|\\.)*"?|'(?:[^'\\]|\\.)'|`(?:[^`\\]|\\.)*`?)|(\d[\d_]*(?:\.\d+)?\w*)|([A-Za-z_$][\w$]*)|(\s+|.)/gy;

// Inline code, a link, strong text, a list's marker, or a table's bar.
const MARKDOWN =
  /(`[^`]+`)|(\[[^\]]*\]\([^)]*\))|(\*\*[^*]+\*\*|__[^_]+__)|(^\s*(?:[-*+]|\d+\.)\s)|(\|)|([^`[*_|]+|.)/gy;

/**
 * A line of Markdown cut into runs. A heading, a fence, and a quotation are one run.
 * @param {string} text
 * @returns {Run[]}
 */
function markdownRuns(text) {
  if (/^\s{0,3}#{1,6}(\s|$)/.test(text)) return [{ text, kind: "keyword" }];
  if (/^\s*(```|~~~|>)/.test(text)) return [{ text, kind: "comment" }];
  /** @type {(TokenKind | null)[]} */
  const kinds = [null, "string", "function", "type", "keyword", "comment"];
  return [...text.matchAll(MARKDOWN)].map((match) => ({
    text: match[0],
    kind: kinds[match.findIndex((part, at) => at > 0 && part !== undefined)],
  }));
}

/**
 * A line of code cut into runs. A name is a keyword, a call when `(` follows it, or a
 * type when it starts with a capital. C# names a method with a capital, so there a call
 * is read first.
 * @param {string} text
 * @param {string} language
 * @returns {Run[]}
 */
function codeRuns(text, language) {
  // A line of a block comment after its first starts with a star.
  if (/^\s*\*(\s|\/|$)/.test(text)) return [{ text, kind: "comment" }];
  const keywords = KEYWORDS[language];
  return [...text.matchAll(CODE)].map((match) => {
    const [all, comment, string, number, name] = match;
    /** @type {TokenKind | null} */
    let kind = null;
    if (comment) kind = "comment";
    else if (string) kind = "string";
    else if (number) kind = "number";
    else if (name && keywords.has(name)) kind = "keyword";
    else if (name) {
      const called = /^\s*\(/.test(text.slice(match.index + all.length));
      const capital = /^[A-Z]/.test(name);
      const callFirst = language === "csharp";
      if (called && (callFirst || !capital)) kind = "function";
      else if (capital) kind = "type";
    }
    return { text: all, kind };
  });
}

/**
 * A line cut into the runs it's coloured in, for a language [`languageOf`] gives. The
 * runs hold every character of the line, in order, and no two that follow each other
 * are of one kind. A line is read alone, so a comment or a string that began on an
 * earlier line is read as code. Any other language gives the line as one run.
 * @param {string} text
 * @param {string | null} language
 * @returns {Run[]}
 */
export function tokens(text, language) {
  /** @type {Run[]} */
  const found =
    language === "markdown"
      ? markdownRuns(text)
      : language && KEYWORDS[language]
        ? codeRuns(text, language)
        : [{ text, kind: null }];
  /** @type {Run[]} */
  const runs = [];
  for (const run of found) {
    const last = runs.at(-1);
    if (last && last.kind === run.kind) last.text += run.text;
    else runs.push({ ...run });
  }
  return runs;
}

/** The Prism grammar each file extension is coloured with. prism.js holds each one. */
const GRAMMARS = new Map([
  ["rs", "rust"],
  ["cs", "csharp"],
  ["csx", "csharp"],
  ["ts", "typescript"],
  ["mts", "typescript"],
  ["tsx", "tsx"],
  ["js", "javascript"],
  ["mjs", "javascript"],
  ["cjs", "javascript"],
  ["jsx", "jsx"],
  ["md", "markdown"],
  ["markdown", "markdown"],
  ["mdx", "markdown"],
  ["html", "markup"],
  ["htm", "markup"],
  ["xml", "markup"],
  ["svg", "markup"],
  ["xaml", "markup"],
  ["csproj", "markup"],
  ["props", "markup"],
  ["targets", "markup"],
  ["css", "css"],
  ["py", "python"],
  ["json", "json"],
  ["jsonc", "json"],
  ["yml", "yaml"],
  ["yaml", "yaml"],
  ["toml", "toml"],
  ["sh", "bash"],
  ["bash", "bash"],
  ["ps1", "powershell"],
  ["psm1", "powershell"],
  ["sql", "sql"],
]);

/**
 * The colour of each name Prism gives a token. A token with no name here has the colour
 * of the token it's in, so the brackets of a Markdown link are drawn as the link is. One
 * whose name is here with null has no colour: a key of a JavaScript object is also known
 * as a `property`, and is drawn as plain code all the same.
 * @type {Map<string, TokenKind | null>}
 */
const KINDS = new Map([
  ["literal-property", null],
  ["string-property", "string"],
  ["prolog", "comment"],
  ["doctype", "comment"],
  ["cdata", "comment"],
  ["shebang", "comment"],
  ["entity", "number"],
  ["preprocessor", "keyword"],
  ["atrule", "keyword"],
  ["important", "keyword"],
  ["property", "type"],
  ["key", "type"],
  ["selector", "function"],
  ["decorator", "function"],
  ["comment", "comment"],
  ["blockquote", "comment"],
  ["hr", "comment"],
  ["string", "string"],
  ["char", "string"],
  ["regex", "string"],
  ["attr-value", "string"],
  ["code", "string"],
  ["code-snippet", "string"],
  ["number", "number"],
  ["keyword", "keyword"],
  ["boolean", "keyword"],
  ["tag", "keyword"],
  ["title", "keyword"],
  ["list", "keyword"],
  ["class-name", "type"],
  ["builtin", "type"],
  ["attr-name", "type"],
  ["bold", "type"],
  ["function", "function"],
  ["macro", "function"],
  ["url", "function"],
]);

/**
 * The Prism grammar a file's lines are coloured with, by the end of its name, or null
 * for a file Prism doesn't colour.
 * @param {string | null} path
 */
export function grammarOf(path) {
  return GRAMMARS.get(extensionOf(path)) ?? null;
}

/**
 * Lines of a file cut into the runs Prism colours them in, one list for each line of
 * `text`. Prism reads the lines together, so a comment or a string that runs over
 * several is coloured on each. A line's runs hold every character of it, in order, no
 * two that follow each other are of one kind, and an empty line has none.
 * @param {string} text
 * @param {string} grammar A name [`grammarOf`] gives.
 * @returns {Run[][]}
 */
export function inkLines(text, grammar) {
  /** @type {Run[][]} */
  const lines = [[]];
  const add = (
    /** @type {string} */ text,
    /** @type {TokenKind | null} */ kind,
  ) =>
    text.split("\n").forEach((piece, at) => {
      if (at > 0) lines.push([]);
      if (piece === "") return;
      const line = lines[lines.length - 1];
      const last = line.at(-1);
      if (last && last.kind === kind) last.text += piece;
      else line.push({ text: piece, kind });
    });
  /**
   * @param {string | import("./prism.js").Token | (string | import("./prism.js").Token)[]} part
   * @param {TokenKind | null} kind The colour of the token `part` is in.
   */
  const walk = (part, kind) => {
    if (typeof part === "string") add(part, kind);
    else if (Array.isArray(part)) part.forEach((inner) => walk(inner, kind));
    else {
      // A token's own name decides before the names it's also known by.
      const named = [part.type, part.alias ?? []].flat();
      const own = named.find((name) => KINDS.has(name));
      walk(part.content, own ? (KINDS.get(own) ?? null) : kind);
    }
  };
  walk(Prism.tokenize(text, Prism.languages[grammar]), null);
  return lines;
}

/**
 * Lines for Prism to read together: `text` holds one line for each of `keys`, which
 * names the row of the page each line is drawn on, or is null for a line that another
 * job colours.
 * @typedef {{ grammar: string, text: string, keys: (string | null)[] }} InkJob
 */

/**
 * The page's items as the split view draws them: a row with a line of the base on its
 * left and a line of the snapshot on its right. In a run of removed and added lines, the
 * first removed sits beside the first added, and so on, and the side that runs out is
 * empty. A line both hold is on both sides. What was said on either line follows its row.
 * Every other item stays as it is.
 * @param {PageItem[]} items
 * @returns {(PageItem | PairItem)[]}
 */
export function pairRows(items) {
  /** @type {(PageItem | PairItem)[]} */
  const paired = [];
  /** @typedef {{ line: PageLine, said: PageItem[] }} Held */
  /** @type {Held[]} */
  let old = [];
  /** @type {Held[]} */
  let next = [];
  /** @type {PageItem[] | null} */
  let said = null;
  // Git's note that a side has no final newline can sit inside a change, so it waits for
  // the change's end, and there says which version it's about.
  /** @type {PageItem[]} */
  let notes = [];
  const pair = (
    /** @type {PageLine | null} */ left,
    /** @type {PageLine | null} */ right,
  ) => {
    const line = /** @type {PageLine} */ (right ?? left);
    paired.push({
      key: `pair-${line.key}`,
      kind: "pair",
      path: line.path,
      left,
      right,
    });
  };
  const close = () => {
    for (let at = 0; at < Math.max(old.length, next.length); at++) {
      pair(old[at]?.line ?? null, next[at]?.line ?? null);
      paired.push(...(old[at]?.said ?? []), ...(next[at]?.said ?? []));
    }
    paired.push(...notes);
    [old, next, notes] = [[], [], []];
  };
  for (const item of items) {
    if (item.kind === "removed" || item.kind === "added") {
      const line = /** @type {PageLine} */ (item);
      // A removed line after an added one starts another change.
      if (item.kind === "removed" && next.length > 0) close();
      said = [];
      (item.kind === "removed" ? old : next).push({ line, said });
    } else if (item.kind === "thread" && said) said.push(item);
    else if (item.kind === "note" && (old.length > 0 || next.length > 0))
      notes.push({
        ...item,
        text: `${item.text}, in the ${next.length > 0 ? "new" : "old"} version`,
      });
    else {
      close();
      said = null;
      if (item.kind === "context") {
        const line = /** @type {PageLine} */ (item);
        pair(line, line);
      } else paired.push(item);
    }
  }
  close();
  return paired;
}

// The layouts, in the order the header lists them and `s` goes through them.
export const LAYOUTS = [
  { name: "unified", label: "Unified" },
  { name: "split", label: "Split" },
  { name: "auto", label: "Auto" },
];

/** The layout after `name`, and the first after the last. */
export function nextLayout(/** @type {string} */ name) {
  const at = LAYOUTS.findIndex((layout) => layout.name === name);
  return LAYOUTS[(at + 1) % LAYOUTS.length].name;
}

/**
 * The layout a pane opened with, which a later change to `review.layout` leaves alone. A
 * diff's `unified` beside an error might be only the default, so it isn't kept.
 * @param {string | null} opened
 * @param {ReviewDiff | null} diff
 */
export const openedLayout = (opened, diff) =>
  opened ??
  (diff?.settings_error && diff.layout === "unified" ? null : diff?.layout) ??
  null;

/**
 * The colours of one side of a change: at full strength, and tinting its line, the line's
 * number, and its changed words. `letter` is a file's letter in the list, or the theme's.
 * @typedef {`#${string}`} Hex
 * @typedef {{ full: Hex, line: Hex, gutter: Hex, word: Hex, letter: Hex | "ansi1" | "ansi2" }} Tone
 */

// The colours each value of `review.colours` names. They're fixed, because a theme's own
// are too pale to tint a line with. DESIGN.md has the contrast of each.
/** @type {Record<string, { added: Tone, removed: Tone }>} */
const DIFF_COLOURS = {
  "green-red": {
    added: toneOf("#2ea043", ["26", "55", "66"], "ansi2"),
    removed: toneOf("#f85149", ["20", "4a", "59"], "ansi1"),
  },
  "blue-orange": {
    added: toneOf("#0e8fb8", ["26", "55", "66"]),
    removed: toneOf("#d9730d", ["20", "4a", "59"]),
  },
};

/**
 * @param {Hex} full
 * @param {[string, string, string]} strengths How opaque each tint is, in hex.
 * @param {Tone["letter"]} [letter]
 * @returns {Tone}
 */
function toneOf(full, [line, gutter, word], letter = full) {
  return {
    full,
    line: `${full}${line}`,
    gutter: `${full}${gutter}`,
    word: `${full}${word}`,
    letter,
  };
}

/**
 * The colours the pane draws a change in, which follow `review.colours` at each refresh.
 * An older heelr names none, and a newer one might name a pair this mod doesn't have.
 * @param {{ colours?: string } | null} diff
 */
export const coloursOf = (diff) =>
  DIFF_COLOURS[diff?.colours ?? ""] ?? DIFF_COLOURS["green-red"];

/**
 * The colour of a file's letter in the list.
 * @param {string | undefined} mark
 * @param {ReturnType<typeof coloursOf>} colours
 * @param {Record<string, Hex>} theme
 * @returns {Hex}
 */
export function letterColour(mark, colours, theme) {
  if (mark !== "A" && mark !== "D") return theme.blocked;
  const { letter } = mark === "A" ? colours.added : colours.removed;
  return theme[letter] ?? letter;
}

/**
 * What the page draws: a file of a round of a review, and its layout. `split` is null for
 * a page that isn't a diff.
 * @typedef {{ review: string | null, round: number, file: string | null, split: boolean | null }} Showing
 */

/** @param {Showing} a @param {Showing} b */
const sameShowing = (a, b) =>
  a.review === b.review &&
  a.round === b.round &&
  a.file === b.file &&
  a.split === b.split;

/**
 * The scroll that a new layout waits to do: the items to put back at the top, the page
 * they're for, and whether the wait is over.
 * @typedef {{ keys: string[], on: Showing, due: boolean }} Restore
 */

/**
 * The row a waiting scroll goes to, or -1: while it waits, and on any other page than its
 * own.
 * @param {Restore | null} restore
 * @param {Showing} on
 * @param {{ holds?: string[] }[]} rows
 */
export const restoredRow = (restore, on, rows) =>
  restore?.due && sameShowing(restore.on, on)
    ? rowHolding(rows, restore.keys)
    : -1;

/**
 * The scroll still waiting once the page draws `on`: none for another file or round.
 * Another layout keeps it, because the list is still at its foot and can't say which row
 * was at the top.
 * @param {Restore | null} restore
 * @param {Showing} on
 */
export const stillWaits = (restore, on) =>
  restore && sameShowing({ ...restore.on, split: on.split }, on)
    ? restore
    : null;

/**
 * What a row of the diff spends beside its text, in pixels. `edge` is each side of the
 * numbers, and `right`, or `half` in a split half, is kept clear for the scrollbar.
 */
export const LINE = { bar: 3, edge: 4, gap: 6, right: 24, half: 13 };

// The letters measured at once for a letter's width. The app rounds a text's width up to a
// whole pixel, so each letter of 200 is at most 0.005 too wide, and never too narrow.
export const SAMPLE = "M".repeat(200);

/**
 * How wide a letter of a font is for each pixel of its size, once the app has measured one.
 * @typedef {{ font: string, each: number }} Letter
 */

/**
 * What the width of [`SAMPLE`] says of a font, or null for a text that wasn't laid out.
 * @param {string} font
 * @param {number} size
 * @param {number} width
 * @returns {Letter | null}
 */
export const letterOfSample = (font, size, width) =>
  width > 0 ? { font, each: width / SAMPLE.length / size } : null;

/**
 * The width of a letter of code. A font that isn't measured yet has a guess wider than most.
 * @param {Letter | null} letter The last font measured.
 * @param {string} font
 * @param {number} size
 */
export const letterWidth = (letter, font, size) =>
  size * (letter?.font === font ? letter.each : 0.64);

/**
 * The width to draw each run of a row of code at, so the pixel the app rounds each one up by
 * doesn't add up along the row. Null leaves a run its own width: its letters might be wider.
 * @param {{ text: string }[]} runs
 * @param {number} mono The width of a letter.
 * @param {number} zoom
 */
export function runWidths(runs, mono, zoom) {
  let letters = 0;
  const edge = () => Math.round(letters * mono * zoom);
  return runs.map(({ text }) => {
    const start = edge();
    letters += text.length;
    return /^[ -~]*$/.test(text) ? (edge() - start) / zoom : null;
  });
}

// Letters taken to be as wide as an emoji: Chinese, Japanese, and Korean ones, emoji, and
// any that JavaScript holds as two characters, because the app refuses half of one.
const WIDE =
  /[\u1100-\u115f\u2e80-\ua4cf\uac00-\ud7a3\uf900-\ufaff\ufe30-\ufe6f\uff00-\uff60\uffe0-\uffe6\u{10000}-\u{10ffff}]|\p{Emoji_Presentation}/u;

/**
 * How many columns each character of a line takes, or undefined when each takes one.
 * @param {string} text
 */
export const columnsOf = (text) =>
  WIDE.test(text)
    ? [...text].flatMap((letter) => {
        const columns = WIDE.test(letter) ? 2.1 : 1;
        return letter.length === 2 ? [columns, 0] : [columns];
      })
    : undefined;

/**
 * Where a line's code starts, from the left edge of its row or of its half.
 * @param {number} numbers How many line numbers are before it: 2 unified, and 1 split.
 * @param {number} gutter The width of a line number.
 * @param {number} mono The width of a character of code.
 */
export const codeStart = (numbers, gutter, mono) =>
  LINE.bar +
  2 * LINE.edge +
  numbers * (gutter + LINE.gap) +
  Math.ceil(mono) +
  LINE.gap;

/**
 * How many characters of code a row of the unified view holds.
 * @param {number} width The page's width.
 * @param {number} gutter
 * @param {number} mono
 */
export const fullColumns = (width, gutter, mono) =>
  (width - codeStart(2, gutter, mono) - LINE.right) / mono;

// `auto` splits a page whose halves each hold a line this long.
const AUTO_COLUMNS = 80;

/**
 * How many characters of code a half of the split view holds.
 * @param {number} width The page's width.
 * @param {number} gutter The width of a line number.
 * @param {number} mono The width of a character of code.
 */
export const halfColumns = (width, gutter, mono) =>
  (width / 2 - codeStart(1, gutter, mono) - LINE.half) / mono;

/**
 * Whether a file's page is split. A new or a deleted file has one side, so it's unified
 * in any layout.
 * @param {string} layout `unified`, `split`, or `auto`.
 * @param {string | undefined} status The file's.
 * @param {number} width
 * @param {number} gutter
 * @param {number} mono
 */
export function isSplit(layout, status, width, gutter, mono) {
  if (status === "added" || status === "deleted") return false;
  if (layout === "auto")
    return halfColumns(width, gutter, mono) >= AUTO_COLUMNS;
  return layout === "split";
}

/**
 * What a click on a row of the split view is on: the key of the line it picks, or the
 * places of the two to ask between, for a row with another line on each side. While the composer is open on
 * a side, a row with a line there picks that one, so a range stays on its side.
 * @param {ReviewDiff} diff
 * @param {PairItem} pair
 * @param {Place | null} place
 * @returns {{ key: string, ask?: undefined } | { key?: undefined, ask: { old: Place, new: Place } }}
 */
export function splitPick(diff, pair, place) {
  const { left, right, path } = pair;
  if (onLine(place)) {
    const beside = place.old ? left : right;
    if (beside && extendPlace(diff, path, beside.key, place))
      return { key: beside.key };
  }
  if (left && right && left.key !== right.key) {
    const old = placeOfRow(diff, path, left.key);
    const next = placeOfRow(diff, path, right.key);
    if (old && next) return { ask: { old, new: next } };
  }
  return { key: /** @type {PageLine} */ (right ?? left).key };
}

/**
 * Whether `item` is the row the split view is asking about. It's found by its two lines,
 * because a row's key changes when more of its file arrives.
 * @param {{ path: string, old: Place, new: Place } | null} asked
 * @param {PageItem | PairItem} item
 */
export const asksOn = (asked, item) =>
  asked !== null &&
  item.kind === "pair" &&
  item.path === asked.path &&
  item.left?.old === String(asked.old.line) &&
  item.right?.new === String(asked.new.line);

/**
 * The buttons that ask which side a comment is on, each with its line.
 * @param {number | null} old
 * @param {number | null} line
 */
export const sideButtons = (old, line) =>
  sized([
    { name: "old", label: `Old line ${old}` },
    { name: "new", label: `New line ${line}` },
    { name: "cancel", label: "Cancel" },
  ]);

// A word, or one character that's neither a word's nor a space.
const TOKEN = /[\p{L}\p{N}_]+|[^\s\p{L}\p{N}_]/gu;

// No words are marked where two lines share little: when the shorter keeps under this
// much of its characters, or more of either line than `MOST_MARKED` would be marked.
const LEAST_KEPT = 0.5;
const MOST_MARKED = 0.8;

/**
 * The words that differ between a removed line and the added line beside it, on each as
 * the start and the end of each run of them. Spaces don't count, so a line that differs
 * in its spaces alone has none, and nor have two lines that share little: a line that's
 * nearly all marked says nothing.
 * @param {string} old
 * @param {string} next
 * @returns {{ removed: Span[], added: Span[] }}
 */
export function changedWords(old, next) {
  const none = { removed: [], added: [] };
  const a = [...old.matchAll(TOKEN)];
  const b = [...next.matchAll(TOKEN)];
  // What both start and end with is matched first, so the longest common list is only
  // looked for between them.
  const most = Math.min(a.length, b.length);
  let head = 0;
  while (head < most && a[head][0] === b[head][0]) head++;
  let tail = 0;
  while (tail < most - head && a.at(-1 - tail)?.[0] === b.at(-1 - tail)?.[0])
    tail++;
  const middle = (/** @type {RegExpExecArray[]} */ all) =>
    all.slice(head, all.length - tail).map((match) => match[0]);
  const between = common(middle(a), middle(b));
  const sides = [a, b].map((all, side) => {
    const kept = new Set(between.map((pair) => pair[side] + head));
    for (let at = 0; at < head; at++) kept.add(at);
    for (let at = all.length - tail; at < all.length; at++) kept.add(at);
    /** @type {Span[]} */
    const spans = [];
    let [total, marked, open] = [0, 0, false];
    all.forEach((match, at) => {
      const end = match.index + match[0].length;
      total += match[0].length;
      if (kept.has(at)) {
        open = false;
        return;
      }
      marked += match[0].length;
      if (open) spans[spans.length - 1][1] = end;
      else spans.push([match.index, end]);
      open = true;
    });
    return { spans, total, marked };
  });
  const [was, now] = sides;
  const shared = was.total - was.marked;
  if (
    shared < LEAST_KEPT * Math.min(was.total, now.total) ||
    sides.some((side) => side.marked > MOST_MARKED * side.total)
  )
    return none;
  return { removed: was.spans, added: now.spans };
}

/**
 * The line beside each removed and each added line of a page, by key: the two of them.
 * A line with no other side is left out.
 * @param {PageItem[]} items
 * @returns {Map<string, Partners>}
 */
export function partners(items) {
  /** @type {Map<string, Partners>} */
  const found = new Map();
  for (const item of pairRows(items)) {
    if (item.kind !== "pair") continue;
    const { left, right } = item;
    if (!left || !right || left.key === right.key) continue;
    const both = {
      removed: { key: left.key, text: left.text },
      added: { key: right.key, text: right.text },
    };
    found.set(left.key, both);
    found.set(right.key, both);
  }
  return found;
}

/**
 * Where the line `key`'s changed words are. One comparison gives both lines of a pair
 * theirs, which `cache` keeps.
 * @param {Map<string, Partners>} pairs
 * @param {Map<string, Span[]>} cache
 * @param {string} key
 * @returns {Span[]}
 */
export function wordsOf(pairs, cache, key) {
  const known = cache.get(key);
  if (known) return known;
  const both = pairs.get(key);
  if (!both) return [];
  const { removed, added } = changedWords(both.removed.text, both.added.text);
  cache.set(both.removed.key, removed);
  cache.set(both.added.key, added);
  return cache.get(key) ?? [];
}

/**
 * A line's runs on each row it's drawn on, cut where its changed words start and end,
 * with `mark` on those.
 * @param {Run[][]} rows
 * @param {Span[]} spans
 * @returns {(Run & { mark?: boolean })[][]}
 */
export function markRuns(rows, spans) {
  if (spans.length === 0) return rows;
  let at = 0;
  return rows.map((row) =>
    row.flatMap((run) => {
      const from = at;
      at += run.text.length;
      const cuts = spans
        .flat()
        .filter((cut) => cut > from && cut < at)
        .map((cut) => cut - from);
      const ends = [...cuts, run.text.length];
      return ends.map((end, index) => {
        const start = index === 0 ? 0 : ends[index - 1];
        return {
          text: run.text.slice(start, end),
          kind: run.kind,
          mark: spans.some(([s, e]) => from + start >= s && from + start < e),
        };
      });
    }),
  );
}

/**
 * The lines that the row at the top of the screen and those under it hold, in order, so another
 * layout can put the first that's still there back at the top.
 * @param {{ holds?: string[] }[]} rows
 * @param {number} top
 */
export const heldAt = (rows, top) =>
  rows.slice(top).flatMap((row) => row.holds?.filter(Boolean) ?? []);

/**
 * The row that holds the first of `keys` that any row holds, or -1.
 * @param {{ holds?: string[] }[]} rows
 * @param {string[]} keys
 */
export const rowHolding = (rows, keys) => {
  const all = new Set(rows.flatMap((row) => row.holds ?? []));
  const first = keys.find((key) => all.has(key)) ?? "";
  return first ? rows.findIndex((row) => row.holds?.includes(first)) : -1;
};

// The rows of a diff that hold a line of the file.
const CODE_ROWS = new Set(["context", "added", "removed"]);

// The most characters Prism reads at once. A mod's task has 500 ms, and in the app Prism
// took up to 7 ms for 1,000 characters on 2026-12-01, so this is about 140 ms.
const INK_CAP = 20000;

/**
 * What Prism is to read to colour a page [`filePage`] gives. Each run of rows between
 * two gaps is read alone, so what a gap hides can't colour the rows after it. In a run,
 * the lines of the snapshot are one job and the lines of the base another, because a
 * removed line isn't code beside the lines that replaced it. A run with no added line,
 * or with no removed one, is one job. A file with no grammar gives no job, and neither
 * does a run of more than 20,000 characters: [`tokens`] colours those rows.
 * @param {PageItem[]} items
 * @param {string | null} path
 * @returns {InkJob[]}
 */
export function inkJobs(items, path) {
  const grammar = grammarOf(path);
  if (!grammar) return [];
  /** @type {InkJob[]} */
  const jobs = [];
  /** @type {RowItem[]} */
  let run = [];
  const close = () => {
    const has = (/** @type {string} */ kind) =>
      run.some((row) => row.kind === kind);
    // The side that colours the lines both sides hold is the snapshot's, when it has a
    // line of its own.
    const sides = !has("removed")
      ? [{ skip: "removed", shared: true }]
      : !has("added")
        ? [{ skip: "added", shared: true }]
        : [
            { skip: "removed", shared: true },
            { skip: "added", shared: false },
          ];
    for (const { skip, shared } of sides) {
      const rows = run.filter((row) => row.kind !== skip);
      const text = rows.map((row) => row.text).join("\n");
      if (rows.length === 0 || text.length > INK_CAP) continue;
      jobs.push({
        grammar,
        text,
        keys: rows.map((row) =>
          row.kind === "context" && !shared ? null : row.key,
        ),
      });
    }
    run = [];
  };
  for (const item of items) {
    if (item.kind === "thread") continue;
    if ("old" in item && CODE_ROWS.has(item.kind)) run.push(item);
    else close();
  }
  close();
  return jobs;
}

/**
 * The runs of each row a job colours, by the row's key. This is the call that runs
 * Prism, so main.js makes it in a task and never while it draws.
 * @param {InkJob} job
 * @returns {[string, Run[]][]}
 */
export function inkRows(job) {
  const lines = inkLines(job.text, job.grammar);
  return job.keys.flatMap((key, at) =>
    key === null ? [] : [/** @type {[string, Run[]]} */ ([key, lines[at]])],
  );
}

/**
 * Whether a job took so long that the next might not end inside the 500 ms a task has.
 * The app stops a task that runs over, so the pane leaves Prism alone for a file after
 * one this slow, and [`tokens`] colours the file's rows.
 * @param {number} ms
 */
export function overran(ms) {
  return ms > 250;
}

/**
 * The files Prism was too slow for, each by its path with what [`stamps`] gave for it
 * then. The pane keeps them in the app's storage for the review, so a tab opened later
 * doesn't try the file again.
 * @typedef {Record<string, string>} SlowFiles
 */

// The most files kept. A review seldom has this many, and the store has a size limit.
const SLOW_CAP = 200;

/**
 * The slow files the pane stored, from the text it stored them as. Text that isn't a
 * list of them, such as none at all, gives no file.
 * @param {string | null} text
 * @returns {SlowFiles}
 */
export function slowFiles(text) {
  let kept;
  try {
    kept = JSON.parse(text ?? "");
  } catch {
    return {};
  }
  if (kept === null || typeof kept !== "object" || Array.isArray(kept))
    return {};
  return Object.fromEntries(
    Object.entries(kept).filter(([, stamp]) => typeof stamp === "string"),
  );
}

/**
 * Whether Prism was too slow for a file as it is now. A round that changes the file
 * gives it another stamp, and Prism another try.
 * @param {SlowFiles} slow
 * @param {string} path
 * @param {string} stamp What [`stamps`] gives for the file.
 */
export function isSlow(slow, path, stamp) {
  return Object.hasOwn(slow, path) && slow[path] === stamp;
}

/**
 * The slow files with one more, which is the newest. Past 200, the oldest go.
 * @param {SlowFiles} slow
 * @param {string} path
 * @param {string} stamp
 * @returns {SlowFiles}
 */
export function withSlow(slow, path, stamp) {
  const rest = Object.entries(withoutSlow(slow, path));
  return Object.fromEntries([...rest, [path, stamp]].slice(-SLOW_CAP));
}

/**
 * The slow files without one, for a file Prism coloured in time after all.
 * @param {SlowFiles} slow
 * @param {string} path
 * @returns {SlowFiles}
 */
export function withoutSlow(slow, path) {
  return Object.fromEntries(
    Object.entries(slow).filter(([kept]) => kept !== path),
  );
}

/**
 * The id of the pane the app calls focused, when it shows a review. The app gives a tab's
 * mod no pane of its own to compare, so every open review gets the same answer.
 * @param {{ pane: string, focused: boolean, mod?: string | null }[]} panes
 */
export function focusedReview(panes) {
  const pane = panes.find((it) => it.focused && it.mod === "heelr-review");
  return pane?.pane ?? null;
}

/**
 * Whether a review was drawn since it asked to be, at `probed`. Only the review on
 * screen is drawn, so this says the review is the one the engineer sees. A review in a
 * tab that isn't shown was last drawn before it asked, or never.
 * @param {number | null} probed When the review asked to be drawn, in milliseconds.
 * @param {number | null} drawn When it was last drawn.
 */
export function drawnSince(probed, drawn) {
  return probed !== null && drawn !== null && drawn >= probed;
}

/**
 * Whether a review has the keys, and why it might take them: the engineer `arrived` at
 * it, it just `lost` them, or something open above it has `covered` it. `probed` is when it
 * last asked to be drawn.
 * @typedef {object} Keys
 * @property {string | null} pane The focused pane, when it's a review.
 * @property {boolean} had
 * @property {"arrived" | "lost" | "covered" | null} why
 * @property {number | null} probed
 */

/** @type {Keys} */
export const NO_KEYS = { pane: null, had: false, why: null, probed: null };

/**
 * What a review does about the keys at a tick. `draw` asks to be drawn, which only the
 * review on screen is. `ask` asks the app what's open above the pane, and [`keysAfter`]
 * says what follows. A review that lost the keys to a field beside it does neither.
 * @param {Keys} was
 * @param {{ pane: string | null, holds: boolean, drawn: number | null, now: number }} at
 *   `holds` is whether something in this review has the keys.
 * @returns {{ keys: Keys, act: "draw" | "ask" | null }}
 */
export function keysStep(was, { pane, holds, drawn, now }) {
  if (pane === null) return { keys: NO_KEYS, act: null };
  if (holds) return { keys: { ...NO_KEYS, pane, had: true }, act: null };
  const moved = pane !== was.pane;
  const why = moved ? "arrived" : was.had ? "lost" : was.why;
  const keys = { ...NO_KEYS, pane, why };
  if (why === null) return { keys, act: null };
  if (why !== "arrived" || (!moved && drawnSince(was.probed, drawn)))
    return { keys, act: "ask" };
  return { keys: { ...keys, probed: now }, act: "draw" };
}

/**
 * Whether a review that asked takes the keys. It never does while something is above it.
 * When the app can't say, it takes them only on arriving, which happens once.
 * @param {Keys} keys
 * @param {boolean | null} above What [`openAbove`] gives.
 * @returns {{ keys: Keys, take: boolean }}
 */
export function keysAfter(keys, above) {
  if (above) {
    const why = keys.why === "lost" ? "covered" : keys.why;
    return { keys: { ...keys, why }, take: false };
  }
  const take =
    keys.why === "arrived" || (keys.why === "covered" && above === false);
  return { keys: { ...keys, why: null, had: take }, take };
}

/**
 * Whether a dialog, a popup, or a window of the app is open, from what `herdr-app status`
 * prints. A toast takes no keys, so it doesn't count. null when the app didn't say.
 * @param {string} stdout
 */
export function openAbove(stdout) {
  try {
    const { overlays } = JSON.parse(stdout);
    if (!Array.isArray(overlays)) return null;
    return overlays.some((name) => name !== "toast");
  } catch {
    return null;
  }
}

/**
 * A line's runs cut into the rows the line is drawn on, which [`wrap`] gives: a run
 * that crosses the end of a row is cut in two there.
 * @template {{ text: string }} R
 * @param {R[]} runs
 * @param {string[]} rows
 * @returns {R[][]}
 */
export function runRows(runs, rows) {
  const left = runs.map((run) => ({ ...run }));
  return rows.map((row) => {
    /** @type {R[]} */
    const cut = [];
    let room = row.length;
    while (room > 0 && left.length > 0) {
      const [first] = left;
      const text = first.text.slice(0, room);
      cut.push({ ...first, text });
      first.text = first.text.slice(text.length);
      if (first.text === "") left.shift();
      room -= text.length;
    }
    return cut;
  });
}

/**
 * The control that switches a Markdown file between its source and the document: what a
 * click on it turns to and says it does, and its two halves, with the one that shows on.
 * @param {string} mode `rendered`, or `source`.
 */
export function markdownControl(mode) {
  const source = mode === "source";
  return {
    next: source ? "rendered" : "source",
    says: source ? "Show the document (m)" : "Show the source (m)",
    halves: [
      { icon: "mods/heelr-review/code.svg", on: source },
      { icon: "mods/workspace-chrome/file-text.svg", on: !source },
    ],
  };
}

/**
 * How a Markdown file is shown. A pull request's is always its source, because the app opens
 * a document's links, and might load its images from the web.
 * @param {string} chosen
 * @param {Pull} pull
 */
export const markdownMode = (chosen, pull) => (pull ? "source" : chosen);

/**
 * Whether the page shows a file as a formatted document: a Markdown file that isn't
 * binary, while the engineer hasn't chosen its source.
 * @param {DiffFile | undefined} file
 * @param {string} mode `rendered`, or `source`.
 */
export function showsRendered(file, mode) {
  return (
    file !== undefined &&
    !file.binary &&
    mode === "rendered" &&
    languageOf(file.path) === "markdown"
  );
}

// Whether a file's rows hold every line of it: heelr printed it whole, or the round
// added or removed all of it.
const holdsAll = (/** @type {DiffFile} */ file) =>
  file.whole || file.status === "added" || file.status === "deleted";

/**
 * Whether heelr has to print every line of a file before the page can show it as a
 * formatted document.
 * @param {DiffFile | undefined} file
 * @param {string} mode
 */
export function needsWhole(file, mode) {
  return file !== undefined && showsRendered(file, mode) && !holdsAll(file);
}

/**
 * A changed line of a document, and where its colour goes.
 * @typedef {{ start: number, end: number, kind: "added" | "removed" }} Mark
 */

// A line with its spaces and its rules of dashes made alike, so a table whose columns
// were only lined up again reads as unchanged.
const squash = (/** @type {string} */ text) =>
  text.replace(/-{3,}/g, "---").replace(/\s+/g, " ").trim();

// More pairs of lines than this aren't compared one by one.
const PAIRS = 250000;

/**
 * The lines two runs have in common, in order, as pairs of their places: the longest
 * such list. Empty for runs too long to compare.
 * @param {string[]} a
 * @param {string[]} b
 * @returns {[number, number][]}
 */
function common(a, b) {
  if (a.length * b.length > PAIRS) return [];
  const width = b.length + 1;
  const longest = new Array((a.length + 1) * width).fill(0);
  for (let i = a.length - 1; i >= 0; i--)
    for (let j = b.length - 1; j >= 0; j--)
      longest[i * width + j] =
        a[i] === b[j]
          ? longest[(i + 1) * width + j + 1] + 1
          : Math.max(longest[(i + 1) * width + j], longest[i * width + j + 1]);
  /** @type {[number, number][]} */
  const pairs = [];
  let [i, j] = [0, 0];
  while (i < a.length && j < b.length) {
    if (a[i] === b[j]) pairs.push([i++, j++]);
    else if (longest[(i + 1) * width + j] >= longest[i * width + j + 1]) i++;
    else j++;
  }
  return pairs;
}

// Whether a piece of a line can be coloured alone: it opens no code and no strong text
// that it doesn't close.
const whole = (/** @type {string} */ piece) =>
  (piece.split("`").length - 1) % 2 === 0 &&
  (piece.split("**").length - 1) % 2 === 0;

// Match spaces, list markers, sentence punctuation, and words separately. This keeps
// extended sentences and renumbered lists readable.
const PROSE =
  /\s+|(?<=^\s*)\d+[.)](?=\s)|[.,;:!?]+(?=\s|$)|(?:(?![.,;:!?]+(?:\s|$))\S)+/g;

/**
 * A reworded line as one line: the words both versions start with, the old words between,
 * the new words between, and the words both end with. Null for a row of a table, a
 * heading, or a fence, which would break in two, and for two lines with no word in
 * common at either end.
 * @param {string} old
 * @param {string} next
 * @returns {{ text: string, removed: [number, number] | null, added: [number, number] | null } | null}
 */
function merged(old, next) {
  if ([old, next].some((line) => /^\s*(\||#|```|~~~)/.test(line))) return null;
  const a = old.match(PROSE) ?? [];
  const b = next.match(PROSE) ?? [];
  const most = Math.min(a.length, b.length);
  let head = 0;
  while (head < most && a[head] === b[head]) head++;
  let tail = 0;
  while (tail < most - head && a.at(-1 - tail) === b.at(-1 - tail)) tail++;
  const kept = [...a.slice(0, head), ...a.slice(a.length - tail)];
  if (!kept.some((word) => /[\p{L}\p{N}]/u.test(word))) return null;
  const was = a.slice(head, a.length - tail).join("");
  const now = b.slice(head, b.length - tail).join("");
  if (!whole(was) || !whole(now)) return null;
  const start = a.slice(0, head).join("");
  // Two pieces with no space between them would read as one word.
  const gap = was.trim() && now.trim() && !/\s$/.test(was) && !/^\s/.test(now);
  const text = `${start}${was}${gap ? " " : ""}${now}${a.slice(a.length - tail).join("")}`;
  const at = start.length + was.length + (gap ? 1 : 0);
  /** @type {(from: number, piece: string) => [number, number] | null} */
  const span = (from, piece) => {
    const lead = piece.length - piece.trimStart().length;
    return piece.trim()
      ? [from + lead, from + lead + piece.trim().length]
      : null;
  };
  return { text, removed: span(start.length, was), added: span(at, now) };
}

/**
 * A Markdown file as one document with the round's changes in it: every line of the
 * snapshot, with what the round removed where it was. `marks` are the changes, as
 * offsets into `source`, for the colour behind each. A file the round added has no mark,
 * because all of it is new. Null until the file's rows hold every line.
 *
 * Where the round put new lines in place of old ones, a line that differs only in its
 * spaces is left unmarked. An old line and the new one in its place are drawn as one
 * line when they share words, with the old and the new words marked. Any other old line
 * is drawn before the new one in its place.
 * @param {DiffFile} file
 * @returns {{ source: string, marks: Mark[] } | null}
 */
export function renderedDoc(file) {
  if (!holdsAll(file)) return null;
  let source = "";
  /** @type {Mark[]} */
  const marks = [];
  const mark = (
    /** @type {[number, number] | null} */ span,
    /** @type {Mark["kind"]} */ kind,
  ) => {
    if (span && file.status !== "added")
      marks.push({
        start: source.length + span[0],
        end: source.length + span[1],
        kind,
      });
  };
  const line = (
    /** @type {string} */ text,
    /** @type {Mark["kind"] | null} */ kind,
  ) => {
    const lead = text.length - text.trimStart().length;
    if (kind && text.trim()) mark([lead, lead + text.trim().length], kind);
    source += `${text}\n`;
  };
  // The old lines and the new lines of one change, until a line the round kept.
  /** @type {string[]} */
  let before = [];
  /** @type {string[]} */
  let after = [];
  const change = (/** @type {string[]} */ was, /** @type {string[]} */ now) => {
    const pairs = Math.min(was.length, now.length);
    for (let at = 0; at < pairs; at++) {
      const one = merged(was[at], now[at]);
      if (one) {
        mark(one.removed, "removed");
        mark(one.added, "added");
        source += `${one.text}\n`;
      } else {
        line(was[at], "removed");
        line(now[at], "added");
      }
    }
    for (const text of was.slice(pairs)) line(text, "removed");
    for (const text of now.slice(pairs)) line(text, "added");
  };
  const flush = () => {
    let [i, j] = [0, 0];
    for (const [a, b] of common(before.map(squash), after.map(squash))) {
      change(before.slice(i, a), after.slice(j, b));
      line(after[b], null);
      [i, j] = [a + 1, b + 1];
    }
    change(before.slice(i), after.slice(j));
    before = [];
    after = [];
  };
  for (const row of file.rows) {
    if (row.kind === "removed") before.push(row.text);
    else if (row.kind === "added") after.push(row.text);
    else if (row.kind === "context") {
      flush();
      line(row.text, null);
    }
  }
  flush();
  return { source, marks };
}

/**
 * A line of the diff cut into the rows it's drawn on, each at most `columns` characters.
 * It's cut after the last space that fits, and in the middle of a word that's longer
 * than a row. The mod wraps a line itself, because the page's list is told each row's
 * height before it draws one.
 * @param {string} text
 * @param {number} columns
 * @param {number} [least] The fewest characters a row is cut to.
 * @param {number[]} [wide] How many columns each character takes. Left out, each takes one.
 */
export function wrap(text, columns, least = 20, wide) {
  const width = Math.max(least, Math.floor(columns));
  const rows = [];
  // A row takes a whole letter at least, so this always ends.
  const fit = (/** @type {number} */ start) => {
    const most = wide ? fitting(wide, start, width) : width;
    return halves(text, start + most) ? most + (most > 1 ? -1 : 1) : most;
  };
  let rest = text;
  let fits = fit(0);
  while (rest.length > fits) {
    const space = rest.lastIndexOf(" ", fits);
    // A cut in the indentation would leave a row of nothing but spaces.
    const cut = space > 0 && rest.slice(0, space).trim() ? space + 1 : fits;
    rows.push(rest.slice(0, cut));
    rest = rest.slice(cut);
    fits = fit(text.length - rest.length);
  }
  rows.push(rest);
  return rows;
}

// How many characters from `start` fit in `width` columns, and at least one whole letter, so
// `wrap` always ends. The second character of a letter takes no columns.
const fitting = (
  /** @type {number[]} */ wide,
  /** @type {number} */ start,
  /** @type {number} */ width,
) => {
  let end = start;
  for (let took = 0; end < wide.length; end++) {
    took += wide[end];
    if (took > width && end > start && wide[end] > 0) break;
  }
  return end - start;
};

// How a finding's or a comment's box is drawn, in pixels: the padding and the border
// around its parts, the gap between two parts, a part's label with the space under it,
// and one row of a part's text.
export const DETAIL = { around: 28, pad: 8, gap: 8, label: 18, row: 20 };

// The space at each side of a row of code in a box, inside its fill.
export const CODE_PAD = 6;

// How wide a character of a part's text is taken to be, in pixels, and one of the code in it.
const LETTER = 6.5;
const CODE_LETTER = 7.7;

/**
 * A row of text that holds a list or something `saidRuns` marks. `hang` is the pixels
 * before its text, and `indent` the ones before the item's `mark`, which is empty on the
 * rows its text wraps onto.
 * @typedef {{ mark: string, indent: number, hang: number, runs: SaidRun[] }} SaidRow
 */

/**
 * Words of a part's text that are drawn alike. `link` is the address a click on them opens.
 * @typedef {{ text: string, code: boolean, bold?: boolean, italic?: boolean, link?: string }} SaidRun
 */

// Code between backticks, and what hides it while the marks around it are looked for.
const SPAN = /(?<!`)(`+)(?!`)(.+?)(?<!`)\1(?!`)/g;
const HIDDEN = "\uE000";

// An address a link opens: `http` or `https`, a host with no user name before it, and
// printable ASCII alone, so its tooltip shows the address as it is.
const HOST =
  /https?:\/\/[a-z\d](?:[a-z\d.-]*[a-z\d])?(?::\d{1,5})?(?![\w@:\u0080-\uffff-]|\.\w)/;
// What the rest can hold as it is, with brackets only in pairs. An address has to have any
// other character percent-encoded.
const HELD = /(?:[a-z\d\-._~!$&'*+,;=:@/?#]|%[a-f\d]{2})/.source;
const PATH = `(?:[/?#](?:${HELD}|\\(${HELD}*\\))*)?`;
const ADDRESS = HOST.source + PATH;

// A mark opens after a space or a bracket, and closes before neither a word nor a path, so
// `snake_case`, `2 * 3 * 4`, and `src/*.rs` stay as they are.
const OPEN = /(?<![^\s([{"'])/.source;
const SHUT = /(?![\w*_]|[./][\w*])/.source;

// What a line can hold between its words. A pair of marks holds 500 characters at most, so
// a line of marks that nothing closes is read in time.
const INLINE = new RegExp(
  [
    `(?<code>${HIDDEN}+)`,
    `\\[(?<words>[^\\[\\]]+)\\]\\((?<url>${ADDRESS})\\)`,
    `<(?<angled>${ADDRESS})>`,
    `(?<!\\w)(?<bare>${ADDRESS})`,
    `${OPEN}\\*\\*\\*(?![\\s*])(?<both>.{1,500}?)(?<![\\s\\\\*])\\*\\*\\*${SHUT}`,
    `${OPEN}\\*\\*(?![\\s*])(?<bold>.{1,500}?)(?<![\\s\\\\])\\*\\*${SHUT}`,
    `${OPEN}\\*(?![\\s*])(?<star>.{1,500}?)(?<![\\s\\\\*])\\*${SHUT}`,
    `${OPEN}_(?![\\s_])(?<under>.{1,500}?)(?<![\\s\\\\_])_${SHUT}`,
  ].join("|"),
  "gi",
);

/**
 * A line's text cut at its code, its bold and italic words, and its links, without their
 * marks. A mark that nothing closes is text, and so is a link to anything but a web page.
 * @param {string} line
 * @param {Partial<SaidRun>} [within] What the words around it already are.
 * @returns {SaidRun[]}
 */
function saidRuns(line, within = {}) {
  /** @type {SaidRun[]} */
  const runs = [];
  const say = (/** @type {string} */ text, /** @type {object} */ look = {}) =>
    runs.push({ text, code: false, ...within, ...look });
  // The text can hold the hiding character itself, which isn't code.
  const shown = line
    .replaceAll(HIDDEN, "\uE001")
    .replace(SPAN, (span) => HIDDEN.repeat(span.length));
  let from = 0;
  for (const { 0: all, index, groups = {} } of shown.matchAll(INLINE)) {
    const { code, words, bare, both, bold, star, under } = groups;
    const url = groups.url ?? groups.angled;
    say(line.slice(from, index));
    from = index + all.length;
    if (code) {
      // A space at each end is there to hold a backtick apart from the ones around it.
      const [, , text] = [...line.slice(index, from).matchAll(SPAN)][0];
      say(text.replace(/^ (.*\S.*) $/, "$1"), { code: true });
    } else if (bare) {
      // What ends the sentence isn't the address's.
      const link = bare.replace(/[.,;:!?'*_~]+$/, "");
      from = index + link.length;
      say(link, { link: within.link ?? link });
    } else {
      const inner = words ?? groups.angled ?? both ?? bold ?? star ?? under;
      const at = index + all.indexOf(inner);
      const look = {
        ...(both || bold ? { bold: true } : {}),
        ...(both || star || under ? { italic: true } : {}),
        ...(url ? { link: within.link ?? url } : {}),
      };
      runs.push(
        ...saidRuns(line.slice(at, at + inner.length), { ...within, ...look }),
      );
    }
  }
  say(line.slice(from));
  return runs.filter((run) => run.text !== "");
}

// A line's words without their marks, for a place that draws words alone.
const unmarked = (/** @type {string} */ line) =>
  saidRuns(line)
    .map((run) => run.text)
    .join("");

// What opens a fenced block, after an item's mark or none, and what can close one. A line
// with a backtick after its first run holds code, and opens no block.
const OPENS = /^(\s*(?:[-*+]|\d{1,3}[.)])\s+)?\s*(`{3,}(?=[^`]*$)|~{3,})/;
const CLOSES = /^\s*(`{3,}|~{3,})\s*$/;

/**
 * Whether each line is in a fenced block, its fences included. A block that opens on an
 * item's line ends with the item, and a fence that nothing closes is text.
 * @param {string[]} lines
 */
function inBlocks(lines) {
  const inside = lines.map(() => false);
  for (let at = 0; at < lines.length; at++) {
    const [, mark = "", run] = OPENS.exec(lines[at]) ?? [];
    if (!run) continue;
    const leaves = (/** @type {string} */ line) =>
      line.trim() !== "" && line.search(/\S/) < mark.length;
    const closes = (/** @type {string} */ line) =>
      CLOSES.exec(line)?.[1].startsWith(run) ?? false;
    const end = lines.findIndex(
      (line, next) => next > at && (leaves(line) || closes(line)),
    );
    if (end < 0 || leaves(lines[end])) continue;
    inside.fill(true, at, end + 1);
    at = end;
  }
  return inside;
}

/**
 * A part's text as the rows it's drawn on, `room` pixels wide. An item's rows all start under
 * its text, after its number or bullet. The lines of a fenced block are kept as they are, and
 * so is every line of a `typed` text.
 * @param {string} text
 * @param {number} room
 * @param {boolean} [typed]
 * @returns {SaidRow[]}
 */
function saidRows(text, room, typed = false) {
  const lines = text.split("\n");
  const inside = inBlocks(lines);
  return lines.flatMap((line, index) => {
    const plain = typed || inside[index];
    const item = plain ? null : /^(\s*)([-*+]|\d{1,3}[.)])\s+(?=\S)/.exec(line);
    const mark = item ? item[2].replace(/^[-*+]$/, "•") : "";
    const indent = item ? 4 * Math.min(item[1].length, 8) : 0;
    const hang = item ? indent + 6 + 8 * mark.length : 0;
    const said = item ? line.slice(item[0].length) : line;
    const runs = plain ? [{ text: said, code: false }] : saidRuns(said);
    const wide = runs.flatMap((run) =>
      Array(run.text.length).fill(run.code ? CODE_LETTER / LETTER : 1),
    );
    const whole = runs.map((run) => run.text).join("");
    const rows = wrap(whole, (room - hang) / LETTER, 20, wide);
    return runRows(runs, rows).map((cut, at) => ({
      mark: at === 0 ? mark : "",
      indent,
      hang,
      runs: cut,
    }));
  });
}

/**
 * The parts of a finding's or a comment's box, each with its text cut into the rows
 * it's drawn on, for a box `width` pixels wide. The mod cuts the text itself, as it does
 * a line of the diff, so the box is exactly as high as [`detailHeight`] says. A row
 * holds as many characters as fit when each is wider than most are. A part of code is
 * cut for a font whose characters are each `mono` pixels wide, and has in `inked` each
 * row's runs of colour. Any other part that holds a list, code, bold, italics, or a link has each row in `said`.
 * @template {{ text: string, typed?: boolean, code?: string, language?: string | null }} Part
 * @param {Part[]} parts
 * @param {number} width
 * @param {number} [mono]
 * @returns {(Part & { rows: string[], inked?: Run[][], said?: SaidRow[] })[]}
 */
export function detailRows(parts, width, mono = 7.5) {
  const room = width - DETAIL.around;
  return parts.map((part) => {
    if (!part.code) {
      const said = saidRows(part.text, room, part.typed);
      const rows = said.map((row) => row.runs.map((run) => run.text).join(""));
      const plain = said.every(
        (row) =>
          row.hang === 0 &&
          row.runs.every(
            (run) => !run.code && !run.bold && !run.italic && !run.link,
          ),
      );
      return plain ? { ...part, rows } : { ...part, rows, said };
    }
    const columns = (room - 2 * CODE_PAD) / mono;
    const lines = part.text.split("\n").map((line) => {
      const text = widen(line);
      const rows = wrap(text, columns, 20, columnsOf(text));
      return {
        rows,
        inked: runRows(tokens(text, part.language ?? null), rows),
      };
    });
    return {
      ...part,
      rows: lines.flatMap((line) => line.rows),
      inked: lines.flatMap((line) => line.inked),
    };
  });
}

/**
 * An error of heelr's as the rows it's drawn on in `width` pixels, what went wrong before
 * what to do, without the words that only set out the two in a terminal.
 * @param {string} error
 * @param {number} width
 */
export function errorRows(error, width) {
  const [advice, ...causes] = error.replace(/^Error: /, "").split("Caused by:");
  return [...causes, advice]
    .flatMap((part) => part.split("\n"))
    .map((line) => line.trim())
    .filter((line) => line !== "")
    .flatMap((line) => wrap(line, width / 6.5));
}

/**
 * How high the box that holds what [`detailRows`] gives is drawn, in pixels.
 * @param {{ rows: string[] }[]} parts
 */
export function detailHeight(parts) {
  return parts.reduce(
    (height, part) => height + DETAIL.label + DETAIL.row * part.rows.length,
    DETAIL.pad + DETAIL.gap * Math.max(0, parts.length - 1),
  );
}

/**
 * The row at `offset` pixels down a list whose rows have these `heights`: the row that
 * holds that pixel, and the last row for an offset past the end.
 * @param {number[]} heights
 * @param {number} offset
 */
export function rowAtOffset(heights, offset) {
  let top = 0;
  for (let index = 0; index < heights.length; index++) {
    top += heights[index];
    if (offset < top) return index;
  }
  return Math.max(0, heights.length - 1);
}

// How many of the screen's pixels one of a window's can be, before its zoom.
const DENSITIES = [1, 1.25, 1.5, 1.75, 2, 2.25, 2.5, 2.75, 3, 3.5, 4];

/**
 * These heights with each snapped to whole pixels of a screen of this density.
 * @param {number[]} heights
 * @param {number} density
 * @param {number} zoom
 */
export function snapAt(heights, density, zoom) {
  const by = density * zoom;
  return heights.map((height) => Math.round(height * by) / by);
}

/**
 * The screen's density: the one whose snapped heights add up to `content`, how high the
 * app laid the page out. It's `known` while that one fits, or when none does.
 * @param {number[]} heights
 * @param {number} content
 * @param {number} zoom
 * @param {number} known
 */
export function densityOf(heights, content, zoom, known) {
  const miss = (/** @type {number} */ density) =>
    Math.abs(
      snapAt(heights, density, zoom).reduce((all, height) => all + height, 0) -
        content,
    );
  if (heights.length === 0 || miss(known) < 0.5) return known;
  let [best, off] = [known, 2];
  for (const density of DENSITIES) {
    const by = miss(density);
    if (by < off) [best, off] = [density, by];
  }
  return best;
}

/**
 * The rows' heights as the list draws them. The app snaps each row to whole pixels of
 * the screen, so at a zoom of 0.8 a row of 18 is drawn 17.5 high, and over a thousand
 * rows a sum of the heights the mod stated is hundreds of pixels past the row. The
 * screen's pixels for each of the mod's are the window's `zoom` times the screen's own
 * density, which the app doesn't give a mod. So this tries each density, and takes the
 * one whose heights add up to `content`, how high the list says all its rows are. When
 * none comes within 2 pixels, it shrinks every row alike to add up to that.
 * @param {number[]} heights
 * @param {number} content
 * @param {number} zoom
 */
export function snapped(heights, content, zoom) {
  const sum = (/** @type {number[]} */ all) =>
    all.reduce((total, height) => total + height, 0);
  if (!(content > 0) || heights.length === 0) return heights;
  let [best, off] = [heights, Math.abs(sum(heights) - content)];
  for (const density of DENSITIES) {
    const tried = snapAt(heights, density, zoom);
    const miss = Math.abs(sum(tried) - content);
    if (miss < off) [best, off] = [tried, miss];
  }
  if (off <= 2) return best;
  const by = content / sum(heights);
  return heights.map((height) => height * by);
}

/**
 * Whether the rows above row `top` are another height in all than they were, as they are
 * once a new width wraps their lines elsewhere.
 * @param {number[]} before
 * @param {number[]} after
 * @param {number} top
 */
export function resized(before, after, top) {
  const above = (/** @type {number[]} */ heights) =>
    heights.slice(0, top).reduce((all, height) => all + height, 0);
  return above(before) !== above(after);
}

/**
 * The key a press scrolls the page as: Space is Page Down and Shift+Space is Page Up, as
 * in a browser, and any other key is itself.
 * @param {string} key The key's name, as the app gives it.
 * @param {{ shift?: boolean }} held
 */
export function pageKey(key, held) {
  if (key !== "space") return key;
  return held.shift ? "pageup" : "pagedown";
}

/**
 * Whether a key shows more of the file, where it would scroll nothing: Page Down, with
 * the page's last row on screen, when that row is the one that says the file has more
 * rows than the page draws.
 * @param {string} key What [`pageKey`] gives.
 * @param {string[]} keys The key of each row of the page.
 * @param {number[]} heights
 * @param {number} offset How far the page has scrolled, in pixels.
 * @param {number} viewport How much of the page is on screen, in pixels.
 */
export function showsMore(key, keys, heights, offset, viewport) {
  if (key !== "pagedown" || !keys.at(-1)?.startsWith("cut|")) return false;
  // A pixel of slack, because [`snapped`]'s heights can add up to slightly more than the
  // list's own.
  const content = heights.reduce((all, height) => all + height, 0);
  return offset + viewport >= content - 1;
}

/**
 * The row a key scrolls the page to the top of, or null for a key that scrolls nothing.
 * Page Down and Page Up move by about nine tenths of what's on screen, and Home and End
 * go to the first row and the last, with Ctrl or without. Up and Down move by a row. The list shows a row above the
 * screen at its top and one below it at its foot, and moves no further.
 * @param {string} key The key's name, as the app gives it.
 * @param {number[]} heights
 * @param {number} offset How far the page has scrolled, in pixels.
 * @param {number} viewport How much of the page is on screen, in pixels.
 */
export function scrollTo(key, heights, offset, viewport) {
  if (heights.length === 0) return null;
  const page = viewport * 0.9;
  const foot = offset + viewport;
  if (key === "pagedown") {
    // The list scrolls only as far as it takes to show a row, and a row below the
    // screen shows at its foot. So the row to ask for is the last that ends within a
    // page below the foot, or the first below the foot when that one is higher.
    let [bottom, row] = [0, -1];
    for (
      let index = 0;
      index < heights.length && bottom < foot + page;
      index++
    ) {
      bottom += heights[index];
      if (bottom > foot && (row < 0 || bottom <= foot + page)) row = index;
    }
    return row < 0 ? heights.length - 1 : row;
  }
  if (key === "pageup") return rowAtOffset(heights, Math.max(0, offset - page));
  // An arrow shows the next row that's cut off or off the screen.
  if (key === "up") return rowAtOffset(heights, Math.max(0, offset - 1));
  if (key === "down") {
    let bottom = 0;
    const below = heights.findIndex((height) => (bottom += height) > foot + 1);
    return below < 0 ? heights.length - 1 : below;
  }
  if (key === "home") return 0;
  if (key === "end") return heights.length - 1;
  return null;
}

/**
 * Where to put the unseen mark that a key scrolls a document to, in pixels from its top, or
 * null for a key that scrolls nothing. The app scrolls only as far as shows the mark.
 * @param {string} key What [`pageKey`] gives.
 * @param {{ offset: number, viewport: number, content: number }} at How far the document
 *   has scrolled, how much of it is on screen, and how high it is, in pixels.
 * @param {number} line How far Up and Down move.
 */
export function documentMark(key, { offset, viewport, content }, line) {
  const page = viewport * 0.9;
  /** @type {Record<string, number>} */
  const moves = {
    pagedown: page,
    pageup: -page,
    down: line,
    up: -line,
    home: -offset,
    end: content,
  };
  if (!Object.hasOwn(moves, key)) return null;
  return markFor(offset + moves[key], { offset, viewport, content });
}

/**
 * Where to put the mark so that showing it scrolls a page to `wanted`, or as near as it goes.
 * @param {number} wanted
 * @param {{ offset: number, viewport: number, content: number }} at As [`documentMark`] has it.
 */
export function markFor(wanted, { offset, viewport, content }) {
  const last = Math.max(0, content - viewport);
  const to = Math.min(last, Math.max(0, wanted));
  // A mark below the screen shows at its foot, and one above it at its top.
  return to > offset ? to + viewport - DOCUMENT_MARK : to;
}

/**
 * The row of the overview's comments at the top of the screen: the first while its description is.
 * @param {number[]} heights
 * @param {number} above How high the description over them is, in pixels.
 * @param {number} offset How far the page has scrolled, in pixels.
 */
export function frontRowAt(heights, above, offset) {
  return rowAtOffset(heights, offset - above);
}

/**
 * The rows of the overview that are on screen, in part or whole: the first, and the one after
 * the last.
 * @param {number[]} heights
 * @param {number} above As [`frontRowAt`] has it.
 * @param {{ offset: number, viewport: number }} at As [`documentMark`] has it.
 * @returns {[number, number]}
 */
export function frontRowsOn(heights, above, { offset, viewport }) {
  let bottom = above;
  const ends = heights.map((height) => (bottom += height));
  const from = ends.filter((end) => end <= offset).length;
  const to = ends.filter((end, row) => end - heights[row] < offset + viewport);
  return [from, to.length];
}

/**
 * The answers you've now read on the overview: those that its rows on screen were drawn with, each
 * with its thread's id and when it was made, without the ones in `told`.
 * @param {{ answer?: [string, number] }[]} rows
 * @param {Map<string, number>} told
 */
export const answersOn = (rows, told) =>
  rows.flatMap(({ answer }) =>
    answer && told.get(answer[0]) !== answer[1] ? [answer] : [],
  );

/**
 * What holds your place on the overview: the first of its rows that starts on the screen, and how
 * far down it starts. Null at the page's top, and while only the text over the rows is on screen.
 * @param {number[]} heights
 * @param {number} above As [`frontRowAt`] has it.
 * @param {{ offset: number, viewport: number }} at As [`documentMark`] has it.
 */
export function frontPlace(heights, above, { offset, viewport }) {
  if (offset <= 0 || above >= offset + viewport) return null;
  let top = above;
  let row = 0;
  while (top < offset && row < heights.length - 1) top += heights[row++];
  return { row, from: top - offset };
}

/**
 * The place of the first open check you're reading, as [`frontPlace`] gives one, or null. That's one
 * that starts in the screen's top half, or starts above the screen and ends past its middle.
 * @param {{ key: string }[]} rows
 * @param {number[]} heights
 * @param {number} above As [`frontRowAt`] has it.
 * @param {{ offset: number, viewport: number }} at As [`documentMark`] has it.
 */
export function openPlace(rows, heights, above, at) {
  let foot = above - at.offset;
  const tops = heights.map((tall) => (foot += tall) - tall);
  const row = rows.findIndex(({ key }, n) => {
    const middle = at.viewport / 2;
    const read = tops[n] < 0 ? tops[n] + heights[n] > middle : tops[n] < middle;
    return /^opened/.test(key) && read;
  });
  return row < 0 ? null : { row, from: tops[row] };
}

/**
 * The row to show, and how far down the screen, to go back to a held place: the row it was at, or
 * the nearest left under it, or above. A place in the text over the rows is a `share` of its height.
 * @param {{ was: { key: string }[], row: number, from?: number, share?: number }} held
 * @param {{ key: string }[]} rows
 * @param {number} above As [`frontRowAt`] has it.
 */
export function heldRow({ was, row, from, share = 0 }, rows, above) {
  const all = rows.map(({ key }) => key);
  const near = [...was.slice(row), ...was.slice(0, row).reverse()];
  const back = all.indexOf(
    near.find(({ key }) => all.includes(key))?.key ?? "",
  );
  const at = /** @type {const} */ ("center");
  return back < 0 ? null : { row: back, at, from: from ?? above * (1 - share) };
}

/**
 * Where to put the mark that shows a row of the overview `from` below the screen's top. The page's
 * height is counted from its rows, because the app's own is from before a box opened.
 * @param {{ row: number, at: "top" | "center", from?: number }} reveal
 * @param {number[]} heights
 * @param {number} above As [`frontRowAt`] has it.
 * @param {{ offset: number, viewport: number }} at As [`documentMark`] has it.
 */
export function frontMark(
  { row, at, from },
  heights,
  above,
  { offset, viewport },
) {
  const sum = (/** @type {number[]} */ all) =>
    all.reduce((total, height) => total + height, above);
  const wanted =
    row === 0 && at === "top"
      ? 0
      : sum(heights.slice(0, row)) - (from ?? viewport / 3);
  return markFor(wanted, { offset, viewport, content: sum(heights) });
}

/** How high the mark is that a document scrolls to, in pixels. */
export const DOCUMENT_MARK = 1;

/**
 * The thread after `id` in the round's order, or with `back` the one before: the
 * overview, then each file's, going round at either end. When `id` is on no page,
 * it's counted from the page of `path`. Null for a round with no thread on a page.
 * @param {ReviewDiff} diff
 * @param {string[]} order What [`fileOrder`] gives.
 * @param {string | null} path
 * @param {string | null} id
 * @param {boolean} [back]
 */
export function threadAfter(diff, order, path, id, back = false) {
  const pages = [null, ...order];
  const all = pages.flatMap((page, at) => {
    const rows = diff.files.find((file) => file.path === page)?.rows ?? [];
    return [
      ...outside(diff, page).map((item) => item.id),
      ...rows.flatMap((row) => row.threads ?? []),
    ].map((id) => ({ id, path: page, at }));
  });
  const from = all.findIndex((thread) => thread.id === id);
  if (from >= 0) return all[(from + (back ? -1 : 1) + all.length) % all.length];
  const here = pages.indexOf(path);
  return (
    (back
      ? all.filter((thread) => thread.at <= here).at(-1)
      : all.find((thread) => thread.at >= here)) ??
    all.at(back ? -1 : 0) ??
    null
  );
}

/**
 * The thread `p` goes back to when a decision has just moved on to the one marked, because
 * `To decide` isn't in the order of the files. Null at any other time.
 * @template T
 * @param {{ from: T, to: string | null } | null} moved
 * @param {string | null} marked
 * @param {boolean} back
 */
export function movedFrom(moved, marked, back) {
  return back && moved && moved.to === marked ? moved.from : null;
}

/**
 * The thread to decide after `id`, in the order `To decide` lists them, going on from the
 * top after the last. Null when no other is left.
 * @param {ReviewDiff} diff
 * @param {string} id
 */
export function nextToDecide(diff, id) {
  const at = diff.threads.findIndex((thread) => thread.id === id);
  const next = [
    ...diff.threads.slice(at + 1),
    ...diff.threads.slice(0, at),
  ].find((thread) => thread.group === "decide" && thread.id !== id);
  return next ? { id: next.id, path: homeOf(diff, next) } : null;
}

/**
 * The thread whose decision `u` takes back: `thread` when it has one that waits to be sent,
 * and otherwise the last of the threads `decided` names that does. Null for none.
 * @param {ReviewDiff} diff
 * @param {Thread} thread
 * @param {string[]} decided The threads decided in this pane, the latest last.
 */
export function toUndo(diff, thread, decided) {
  const waits = [...decided, thread.id].filter((id) => {
    const known = threadOf(diff, id);
    return known !== null && waitingDecision(known) !== null;
  });
  const found = threadOf(diff, waits.at(-1) ?? null);
  return found ? { id: found.id, path: homeOf(diff, found) } : null;
}

// What a line for a person calls each reviewer Heelr builds in. One a playbook named is
// called by its name. The CLI says the same.
/** @type {Record<string, string>} */
const REVIEWERS = {
  standards: "standards reviewer",
  security: "security reviewer",
  adversary: "adversarial reviewer",
};

/**
 * The reviewers of a round that haven't finished it, as a clause: "the adversarial reviewer
 * and the reviewer haven't finished". Empty when every reviewer that was started has
 * finished.
 * @param {ReviewDiff} diff
 */
function stillReading(diff) {
  const names = titled(diff.reading);
  if (names.length === 0) return "";
  return `${listed(names)} ${names.length === 1 ? "hasn't" : "haven't"} finished`;
}

/**
 * The reviewers whose terminal ended before they finished the round, as a clause. Empty for
 * none.
 * @param {ReviewDiff} diff
 */
function endedEarly(diff) {
  const names = titled(diff.ended);
  if (names.length === 0) return "";
  return `${listed(names)} ended before ${names.length === 1 ? "it" : "they"} finished`;
}

// What a sentence calls each reviewer. A CLI from before a field was added gives none.
const titled = (/** @type {string[] | undefined} */ reviewers) =>
  (reviewers ?? []).map(
    // A reviewer can be named `constructor`, which every object has without owning it.
    (reviewer) =>
      `the ${Object.hasOwn(REVIEWERS, reviewer) ? REVIEWERS[reviewer] : `\`${reviewer}\` reviewer`}`,
  );

/**
 * Names as a list in a sentence: "a", "a and b", or "a, b, and c".
 * @param {string[]} names
 */
const listed = (names) =>
  names.length < 2
    ? names.join("")
    : `${names.slice(0, -1).join(", ")}${names.length > 2 ? "," : ""} and ${names.at(-1)}`;

/**
 * The reviewers that read a round, as a clause: "read by security, adversary, and
 * standards". Empty when none has finished, or the CLI is one from before it said.
 * @param {ReviewDiff} diff
 */
function readBy(diff) {
  const names = diff.read_by ?? [];
  return names.length === 0 ? "" : `read by ${listed(names)}`;
}

/**
 * What came after the last round, as a clause: "since round 6: 2 commits, and the worker says
 * it fixed F5". Empty when nothing did, or the CLI is one from before it said.
 * @param {ReviewDiff["after"] | undefined} after
 */
function sinceRound(after) {
  if (!after) return "";
  const { round, work, fixed } = after;
  const says =
    fixed.length === 0 ? "" : `, and the worker says it fixed ${listed(fixed)}`;
  return `since round ${round}: ${work}${says}`;
}

/**
 * The programs to try for the CLI, in order. herdr-core runs a program with the PATH the
 * core started with, which on Linux and macOS leaves out `~/.local/bin`, where the CLI is
 * installed. A program runs in the machine's home folder, so the second candidate is the
 * install path relative to it. The `heelr` mod keeps the same list, because a mod's
 * folder is installed on its own.
 * @param {string | undefined} known The candidate that last started on this machine.
 */
export function candidates(known) {
  const all = ["heelr", ".local/bin/heelr"];
  return known && all.includes(known)
    ? [known, ...all.filter((name) => name !== known)]
    : all;
}

// How wide a press at the page's right edge is left to the scrollbar.
const SCROLLBAR = 16;

/**
 * The line a row of the page holds on each side, or undefined for a row that holds no
 * line. A drag finds its lines by these.
 * @param {PageItem | PairItem} item
 * @returns {Lines | undefined}
 */
export function linesOf(item) {
  const number = (/** @type {string | undefined} */ text) =>
    text ? Number(text) : null;
  if (item.kind === "pair") {
    const { path, left, right } = item;
    return {
      path,
      old: number(left?.old),
      new: number(right?.new),
      split: true,
    };
  }
  if (
    item.kind !== "removed" &&
    item.kind !== "added" &&
    item.kind !== "context"
  )
    return undefined;
  return {
    path: item.path,
    old: number(item.old),
    new: number(item.new),
    split: false,
  };
}

/**
 * The drag a press starts, on its line and side: the half pressed in the split view,
 * and otherwise the new side wherever the line has one. Null off a line, on an empty
 * half, and on the scrollbar.
 * @param {Lines | undefined} lines
 * @param {number} x How far the press is from the page's left edge.
 * @param {number} width The page's width.
 */
export function pressAt(lines, x, width) {
  if (!lines || x >= width - SCROLLBAR) return null;
  const old = lines.split ? x < width / 2 : lines.new === null;
  const line = old ? lines.old : lines.new;
  return line === null ? null : { path: lines.path, line, to: line, old };
}

/**
 * Whether a press on the page can start a drag: not while the finish list is open, a
 * comment is being sent, or the composer is open on anything but a comment of its own.
 * @param {ReviewDiff | null} diff
 * @param {{ finish: unknown, going: boolean, mode: Mode | null }} pane
 */
export function takesDrag(diff, { finish, going, mode }) {
  return (
    diff !== null &&
    !finish &&
    !going &&
    (mode === null || mode.kind === "comment")
  );
}

/**
 * How far down the page's box a pointer counts as: one outside it is on its nearest edge.
 * @param {number} y
 * @param {number} height
 */
export const withinBox = (y, height) => Math.min(Math.max(y, 0), height - 1);

/**
 * The line a drag has reached, with the pointer on row `under`, or on none past the last
 * row when it's -1: that row's line on the drag's side, or the nearest one back towards
 * the row it began on. Null when the page no longer draws that row.
 * @param {{ lines?: Lines }[]} rows
 * @param {Drag} drag
 * @param {number} under
 */
export function dragEnd(rows, { path, line, old }, under) {
  const lineAt = (/** @type {number} */ at) => {
    const lines = rows[at]?.lines;
    return lines?.path === path ? (old ? lines.old : lines.new) : null;
  };
  const from = rows.findIndex((_, at) => lineAt(at) === line);
  if (from < 0) return null;
  const to = under < 0 ? rows.length - 1 : under;
  const back = to < from ? 1 : -1;
  for (let at = to; at !== from; at += back) {
    const reached = lineAt(at);
    if (reached !== null) return reached;
  }
  return line;
}

/**
 * The drag that goes on once a refresh has brought `diff`: none in another round than
 * `before`, because a drag's lines are counted in the round it began in.
 * @param {Drag | null} drag
 * @param {number | null} before
 * @param {ReviewDiff | null} diff
 */
export const dragAfter = (drag, before, diff) =>
  diff === null || movedOn(before, diff) ? null : drag;

/**
 * The row that holds the pixel `offset` down a list of these `heights`, or -1 for one
 * above the first row or past the last.
 * @param {number[]} heights
 * @param {number} offset
 */
export function rowUnder(heights, offset) {
  if (offset < 0) return -1;
  let top = 0;
  return heights.findIndex((height) => (top += height) > offset);
}

/**
 * A drag over the lines of a file: the line it began on, the one it has reached, and
 * whether they're lines of the base.
 * @typedef {{ path: string, line: number, to: number, old: boolean }} Drag
 */

/**
 * The place a drag covers, or null when the diff doesn't hold its file.
 * @param {ReviewDiff} diff
 * @param {Drag} drag
 * @returns {LinePlace | null}
 */
export function dragPlace(diff, { path, line, to, old }) {
  const file = diff.files.find((f) => f.path === path);
  if (!file) return null;
  const last = Math.max(line, to);
  return {
    file: old ? (file.old_path ?? path) : path,
    line: Math.min(line, to),
    end: line === to ? null : last,
    old,
    anchor: line,
  };
}

/**
 * What a release does: the place the composer goes to, and whether it keeps its text,
 * which it does when it's open on a line of the round shown. Null for a press that never
 * reached another line, which is a click.
 * @param {ReviewDiff | null} diff
 * @param {Drag | null} drag
 * @param {boolean} dragged Whether the drag has reached another line.
 * @param {{ mode: Mode | null, place: Place | null, round: number | null }} composer
 */
export function dropAt(diff, drag, dragged, { mode, place, round }) {
  if (!diff || !drag || !dragged) return null;
  const to = dragPlace(diff, drag);
  if (!to) return null;
  const keeps = mode !== null && onLine(place) && !movedOn(round, diff);
  return { place: to, keeps };
}

/**
 * The composer's text once its range changed: a suggestion you haven't edited is swapped
 * for one of the new lines, and anything you typed stays.
 * @param {string} body
 * @param {string | null} before The block `Suggest a change` put in.
 * @param {string | null} block The block for the lines the composer covers now.
 */
export function grownSuggestion(body, before, block) {
  if (!before || !block) return body;
  // A function, so a `$` in the code isn't read as a pattern.
  return body.replace(before, () => block);
}

/**
 * Whether the text holds a suggestion that was put in for other lines than the composer
 * now covers, because you edited it before the range changed.
 * @param {string} body
 * @param {Place | null} suggested Where `Suggest a change` last filled the block.
 * @param {Place | null} place
 */
export function staleSuggestion(body, suggested, place) {
  return (
    suggested !== null &&
    !samePlace(suggested, place) &&
    bodyParts(body).some((part) => part.suggests)
  );
}

/**
 * The composer's line beside its buttons: what its keys do, then what it's for. The keys come
 * first, because a narrow pane cuts the line's end.
 * @param {Mode} mode
 * @param {string} label What [`composerLabel`] gives.
 * @param {Place | null} place
 * @param {boolean} [stale] Whether the text suggests a change to other lines.
 * @param {Pull} [pull]
 */
export function composerLine(mode, label, place, stale = false, pull = null) {
  const [first] = composerButtons(mode, false, pull);
  const does =
    mode.kind === "ask"
      ? "asks"
      : mode.kind === "comment" && !pull
        ? `chooses ${first.label}`
        : "saves";
  const onLines = mode.kind === "comment" && onLine(place);
  return [
    `Ctrl+Enter ${does}`,
    "Esc closes",
    ...(onLines && stale
      ? ["your suggestion replaces all of these lines"]
      : []),
    label,
    ...(onLines && !stale ? ["drag or click for more lines"] : []),
  ].join(" · ");
}

// How strong the key on a filled button is beside its label: near the step on a plain one,
// and 4.5 to 1 on the accent in each theme the app ships.
export const KEY_OPACITY = { solid: 0.7, accent: 0.85 };

/** A dialog of `heelr-menu`, as the app's `openOverlay` takes it. @param {Record<string, unknown>} props */
const dialog = (props) => ({
  mod: "heelr-menu",
  props,
  kind: /** @type {const} */ ("dialog"),
  width: 1,
  height: 1,
  frame: /** @type {const} */ ("none"),
});

/** Heelr Help, at its keys. @param {{ machine: string | null } | null} where @param {Pull} [pull] */
export const helpOverlay = (where, pull) =>
  dialog({
    view: "help",
    section: "keys",
    machine: where?.machine ?? null,
    ...(pull ? { keys: pullKeys() } : {}),
  });

// How wide the changes' part of the strip is, with a pixel of space at its right.
const CHANGES = 8;

/**
 * The strip of marks beside the scrollbar, in pixels. `half` is the width of one side of a
 * change, and a click within `reach` cells of a mark is on it.
 */
export const STRIP = {
  width: 12,
  changes: CHANGES,
  half: (CHANGES - 1) / 2,
  cell: 3,
  reach: 2,
};

// The colours of a thread, the one that waits on you most first.
const URGENCY = ["blocked", "foreground", "accent", "working", "muted"];

/**
 * What a row is on the strip: a changed line, a thread's, or null for one that ends a
 * change. `cut` is the row that shows more, for the changes in the rows it hides.
 * @typedef {{ removed: boolean, added: boolean, cut?: true } | { thread: string } | null} PageMark
 */

/**
 * A change or a thread as the page draws it: its first row, and where it starts and ends,
 * in pixels. A box in the middle of a change cuts it into two of these, which share `kinds`.
 * @typedef {{ row: number, top: number, foot: number, thread: string | null, cut?: true, kinds: { removed: boolean, added: boolean } }} Stretch
 */

/**
 * A piece of the strip: the row a click on it goes to, the thread there, and its look,
 * which is `removed`, `added`, `changed`, or a thread's colour.
 * @typedef {{ row: number, id: string | null, look: string }} Cell
 */

/**
 * @param {PageItem | PairItem} item
 * @returns {PageMark | undefined}
 */
export function markOf(item) {
  if (item.kind === "thread") return { thread: item.id };
  // Git's note about the final newline can sit between a change's two sides.
  if (item.kind === "note") return undefined;
  // The changes in the rows a long file's page doesn't draw are at the row that shows more.
  if (item.kind === "cut") return item.hides && { ...item.hides, cut: true };
  return changeIn(item.kind === "pair" ? [item.left, item.right] : [item]);
}

/**
 * Whether any of these lines is removed, and any added, or null when neither is.
 * @param {({ kind: string } | null)[]} lines
 */
function changeIn(lines) {
  const removed = lines.some((line) => line?.kind === "removed");
  const added = lines.some((line) => line?.kind === "added");
  return removed || added ? { removed, added } : null;
}

/**
 * The changes and the threads of a page whose rows have these `heights`.
 * @param {{ mark?: PageMark }[]} rows
 * @param {number[]} heights
 */
export function stretches(rows, heights) {
  /** @type {Stretch[]} */
  const found = [];
  /** @type {Stretch["kinds"] | null} */
  let change = null;
  /** @type {Stretch | null} */
  let last = null;
  let top = 0;
  for (const [row, { mark }] of rows.entries()) {
    const foot = top + heights[row];
    if (mark === null) change = null;
    if (!mark) last = null;
    else {
      /** @type {string | null} */
      const thread = "thread" in mark ? mark.thread : null;
      const cut = "cut" in mark;
      // The hidden changes are no part of the one drawn above the row.
      if (cut) change = last = null;
      if ("removed" in mark) {
        change ??= { removed: false, added: false };
        change.removed ||= mark.removed;
        change.added ||= mark.added;
      }
      if (last && last.thread === thread) last.foot = foot;
      else {
        const kinds = change ?? { removed: false, added: false };
        last = { row, top, foot, thread, kinds, ...(cut && { cut: true }) };
        found.push(last);
      }
    }
    top = foot;
  }
  return found;
}

/**
 * The strip beside the page, as cells from its top to its foot, or null for a page that
 * fits on the screen. docs/review-surface.md says who gets a cell that two touch.
 * @param {Stretch[]} found
 * @param {number} content How high the page's rows are in all.
 * @param {number} tall How much of the page is on screen.
 * @param {(id: string) => string} colour A thread's colour.
 */
export function stripOf(found, content, tall, colour) {
  // A pixel of slack, because the pane keeps its old height for a change of under a pixel,
  // so `tall` can be that much short.
  if (tall <= 0 || content <= tall + 1) return null;
  const count = Math.max(1, Math.floor(tall / STRIP.cell));
  /** @type {(Cell | null)[]} */
  const changes = Array(count).fill(null);
  /** @type {(Cell | null)[]} */
  const threads = Array(count).fill(null);
  for (const { row, top, foot, thread, cut, kinds } of found) {
    const from = Math.floor((top / content) * count);
    const to = Math.min(count, Math.ceil((foot / content) * count));
    const look =
      thread !== null
        ? colour(thread)
        : kinds.removed && kinds.added
          ? "changed"
          : kinds.removed
            ? "removed"
            : "added";
    for (let at = from; at < to; at++) {
      const was = (thread === null ? changes : threads)[at];
      if (thread === null)
        changes[at] = {
          row: cut ? row : (was?.row ?? row),
          id: null,
          look: was && was.look !== look ? "changed" : look,
        };
      else if (!was || URGENCY.indexOf(look) < URGENCY.indexOf(was.look))
        threads[at] = { row, id: thread, look };
    }
  }
  return { changes, threads };
}

/**
 * The marks to draw for a side of the strip: each run of cells with one look, as shares of
 * the strip's height.
 * @param {(Cell | null)[]} cells
 */
export function marksOf(cells) {
  /** @type {{ from: number, count: number, look: string }[]} */
  const marks = [];
  cells.forEach((cell, at) => {
    const last = marks.at(-1);
    if (!cell) return;
    if (last && last.look === cell.look && last.from + last.count === at)
      last.count++;
    else marks.push({ from: at, count: 1, look: cell.look });
  });
  return marks;
}

/**
 * What a change's mark draws, as the side of the change and how far from the strip's left
 * it starts. A side keeps its place, so its colour isn't all that tells the two apart.
 * @param {string} look
 * @returns {{ side: "removed" | "added", left: number }[]}
 */
export function halvesOf(look) {
  /** @type {{ side: "removed" | "added", left: number }[]} */
  const halves = [
    { side: "removed", left: 0 },
    { side: "added", left: STRIP.half },
  ];
  return halves.filter(({ side }) => look === side || look === "changed");
}

/**
 * The cell a click on the strip is on, or null for one near no mark. The side clicked
 * comes first, and then the nearest mark.
 * @param {NonNullable<ReturnType<typeof stripOf>>} strip
 * @param {number} x How far the click is from the strip's left edge.
 * @param {number} y How far down the strip it is.
 * @param {number} tall The strip's height.
 */
export function cellAt({ changes, threads }, x, y, tall) {
  const at = Math.floor((y / tall) * changes.length);
  const sides = x < STRIP.changes ? [changes, threads] : [threads, changes];
  for (const side of sides)
    for (let off = 0; off <= STRIP.reach; off++) {
      const cell = side[at - off] ?? side[at + off];
      if (cell) return cell;
    }
  return null;
}
