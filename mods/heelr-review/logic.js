// Everything the review surface decides. This file imports nothing from the app, so
// `node --test` runs it. main.js only turns what these functions return into elements.
import Prism from "./prism.js";

// The types of what `heelr review diff --json` prints, which `just types` writes from the
// CLI's own. They're read by `just typecheck` alone: the installed mod has no such file.
/** @typedef {import("../types/heelr").ReviewDiff} ReviewDiff */
/** @typedef {import("../types/heelr").DiffFile} DiffFile */
/** @typedef {import("../types/heelr").DiffRow} DiffRow */
/** @typedef {import("../types/heelr").Thread} Thread */
/** @typedef {import("../types/heelr").Finding} Finding */
/** @typedef {import("../types/heelr").Comment} Comment */
/** @typedef {import("../types/heelr").Submission} Submission */
/** @typedef {import("../types/heelr").FollowUp} FollowUp */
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
 * One item of the diff pane: a row of the diff, with `text` and its line numbers, a
 * finding or a comment under its row, with `id`, `label`, `colour`, and `summary`, or a
 * message. `kind` says which. A finding or a comment that sits on no row the diff shows
 * says where it is in `place`.
 * @typedef {{ key: string, kind: DiffRow["kind"], text: string, old: string, new: string }} RowItem
 * @typedef {{ key: string, kind: "finding", id: string, label: string, verdict: string, colour: string, summary: string, waits: boolean, emoji: string, place?: string }} FindingItem
 * @typedef {{ key: string, kind: "comment", id: string, label: string, colour: string, summary: string, waits: boolean, emoji: string, place?: string }} CommentItem
 * @typedef {{ key: string, kind: "message", text: string }} MessageItem
 * @typedef {RowItem | FindingItem | CommentItem | MessageItem} Item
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
 * @typedef {{ key: string, kind: "cut", count: number }} CutItem
 * @typedef {(Item | GapItem | CutItem) & { path: string }} PageItem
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
  return { ok: true, diff };
}

/**
 * The review to show: the space, the machine it lives on, and a folder in the worktree.
 * The props name them when the panel opened this mod for a run. Without props it's the
 * shown space and the folder its terminals start in. `null` when no space fits.
 * @param {{ folder?: string, space?: string } | null | undefined} props
 * @param {{ id: string, active: boolean, folder: string, machine: string | null }[]} spaces
 */
export function target(props, spaces) {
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
 * @param {{ space: string, folder: string | null }} target
 * @param {number | null} round
 * @param {string[]} [expand]
 * @param {string[]} [rows]
 */
export function diffArgs(target, round, expand = [], rows = []) {
  const args = ["review", "diff", "--json", "--space", target.space];
  if (target.folder) args.push("--folder", target.folder);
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
 * The arguments that add a pending comment on the round the pane shows, or with `ask` send it
 * to the worker now as a question. The round is always named, because the place counts
 * lines in that round and a later one might have opened.
 * @param {{ space: string, folder: string | null }} target
 * @param {number} round
 * @param {Place} place
 * @param {string} body
 * @param {boolean} [ask]
 */
export function commentArgs(target, round, place, body, ask = false) {
  const command = ask ? "ask" : "comment";
  const args = ["review", command, "--json", "--space", target.space];
  if (target.folder) args.push("--folder", target.folder);
  args.push("--round", String(round));
  if (place.file) args.push("--file", place.file);
  if (place.file && place.line !== null) {
    args.push("--line", String(place.line));
    if (lastLine(place.line, place.end) > place.line)
      args.push("--end-line", String(place.end));
    if (place.old) args.push("--old");
  }
  // One argument, so a body that starts with a dash isn't read as a flag.
  args.push(`--body=${body}`);
  return args;
}

/**
 * The arguments that change a pending comment: with a `body`, they give
 * it that body, and with null they remove it.
 * @param {{ space: string, folder: string | null }} target
 * @param {string} id
 * @param {string | null} body
 */
export function changeArgs(target, id, body) {
  const args = ["review", "comment", "--json", "--space", target.space];
  if (target.folder) args.push("--folder", target.folder);
  // One argument, so a body that starts with a dash isn't read as a flag.
  if (body === null) args.push("--remove", id);
  else args.push("--edit", id, `--body=${body}`);
  return args;
}

/**
 * What the pane says after a comment was changed or removed: "Removed C3". Output that
 * isn't a comment gives a plain "Changed".
 * @param {string} stdout
 */
export function changedNote(stdout) {
  let result;
  try {
    result = JSON.parse(stdout);
  } catch {
    return "Changed";
  }
  if (typeof result?.id !== "string") return "Changed";
  return `${result.removed ? "Removed" : "Changed"} ${result.id}`;
}

/**
 * A comment the engineer can still change, with the place it's on: one of the round's,
 * or one pending on an earlier round, that isn't a question and that no submission
 * sent. Null for any other.
 * @param {ReviewDiff} diff
 * @param {string} id
 * @returns {{ comment: Comment, place: Place } | null}
 */
export function pendingComment(diff, id) {
  const all = [...(diff.comments ?? []), ...(diff.pending_before ?? [])];
  const comment = all.find((c) => c.id === id);
  if (!comment || comment.asked || sentIn(diff, id)) return null;
  return { comment, place: placeFor(comment) };
}

/**
 * Whether the engineer can remove a comment: one they can still change that the worker
 * hasn't answered. An answer, a mark, and a follow-up name the comment's id, which a
 * later comment could take, so heelr refuses to remove one with an answer.
 * @param {ReviewDiff} diff
 * @param {string} id
 */
export function removable(diff, id) {
  return pendingComment(diff, id) !== null && answers(diff, id).length === 0;
}

/**
 * The place a comment is on, as the composer takes it.
 * @param {Comment} comment
 * @returns {Place}
 */
function placeFor(comment) {
  const line = typeof comment.line === "number" ? comment.line : null;
  return {
    file: comment.file ?? null,
    line: comment.file ? line : null,
    end: comment.file && line !== null ? (comment.end_line ?? null) : null,
    old: line !== null && comment.side === "old",
  };
}

/**
 * A thread the engineer can follow up on, with its round, its place, and the follow-up
 * they still have pending on it: one of the round's findings, or one of its comments that
 * the worker has answered. A finding says something to answer at once, and a comment is
 * your own, so it waits for the worker. Null for any other.
 * @param {ReviewDiff} diff
 * @param {string} id
 * @returns {{ id: string, round: number, place: Place, pending: FollowUp | null } | null}
 */
export function followable(diff, id) {
  const pending = pendingFollowUp(diff, id);
  const thread = threadOf(diff, id);
  if (thread) {
    const { round, file, line, end_line: end } = thread.finding;
    const place = { file, line, end: end > line ? end : null, old: false };
    return { id, round, place, pending };
  }
  const comment = (diff.comments ?? []).find((c) => c.id === id);
  if (!comment || answers(diff, id).length === 0) return null;
  return { id, round: comment.round, place: placeFor(comment), pending };
}

/**
 * What the composer says while it follows up on a comment's or a finding's thread, where
 * [`placeLabel`] names a place: a follow-up has no place of its own.
 * @param {string} id
 * @param {boolean} pending Whether it changes your pending follow-up.
 */
export function followLabel(id, pending) {
  return pending
    ? `Edit your follow-up on ${id} · it goes on ${id}'s thread`
    : `Follow up on ${id} · it goes on ${id}'s thread`;
}

/**
 * The arguments that add a pending follow-up on a comment's or a finding's thread, or with `now` send
 * it to the worker at once. With a null `body`, they remove the pending one.
 * @param {{ space: string, folder: string | null }} target
 * @param {string} id
 * @param {string | null} body
 * @param {boolean} [now]
 */
export function followUpArgs(target, id, body, now = false) {
  const args = ["review", "follow-up", id, "--json", "--space", target.space];
  if (target.folder) args.push("--folder", target.folder);
  if (body === null) return [...args, "--remove"];
  // One argument, so a body that starts with a dash isn't read as a flag.
  args.push(`--body=${body}`);
  if (now) args.push("--now");
  return args;
}

/**
 * What the pane says after `heelr review follow-up --json` succeeds: the comment, and
 * who was sent it or that it's pending. Output that isn't a follow-up gives a plain
 * "Followed up".
 * @param {string} stdout
 */
export function followedUp(stdout) {
  let result;
  try {
    result = JSON.parse(stdout);
  } catch {
    return "Followed up";
  }
  if (typeof result?.on !== "string") return "Followed up";
  if (result.sent)
    return `Followed up on ${result.on} · ${sentTo(result.sent)}`;
  if (result.removed) return `Removed your follow-up on ${result.on}`;
  return `${result.replaced ? "Changed your pending" : "Added a pending"} follow-up on ${result.on} · it goes when you submit`;
}

/**
 * What the composer says while it changes a comment: [`placeLabel`]'s words, with
 * "Edit C3 on" in place of "Comment on".
 * @param {string} id
 * @param {string} label
 */
export function editLabel(id, label) {
  return label.replace(/^Comment on/, `Edit ${id} on`);
}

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
 * What the composer says it comments on: "Comment on src/a.rs:12 in the base", or
 * "Comment on src/a.rs:12 to 15" for a range. `round`
 * is the round the place was counted in. When the pane has since moved to `shown`, the
 * label names both, because the comment still goes to `round`.
 * @param {Place} place
 * @param {number} round
 * @param {number} [shown]
 */
export function placeLabel(place, round, shown = round) {
  const moved =
    shown === round ? "" : ` · of round ${round}, and the pane shows ${shown}`;
  if (!place.file) return `Comment on round ${round}${moved}`;
  if (place.line === null) return `Comment on ${place.file}${moved}`;
  const end =
    lastLine(place.line, place.end) > place.line ? ` to ${place.end}` : "";
  return `Comment on ${place.file}:${place.line}${end}${place.old ? " in the base" : ""}${moved}`;
}

/**
 * Whether the pane shows another round than `round`, the one a composer or a submit bar
 * was opened on. A refresh brings the next round when the worker delivers again.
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
 * What the composer says a click and its keys do. A place on a line offers a range.
 * @param {{ line: number | null } | null} place
 */
export function composerHint(place) {
  return typeof place?.line === "number"
    ? "A click on another line makes a range · Esc closes"
    : "Esc closes";
}

/** A comment's body on one line. */
const oneLine = (/** @type {string} */ body) =>
  body
    .split("\n")
    .map((line) => line.trim())
    .filter(Boolean)
    .join(" ");

/**
 * Where a comment is: `src/a.rs:12`, `src/a.rs`, or `the round`.
 * @param {Comment} comment
 */
function commentPlace(comment) {
  if (!comment.file) return "the round";
  if (typeof comment.line !== "number") return comment.file;
  const end =
    typeof comment.end_line === "number" && comment.end_line > comment.line
      ? ` to ${comment.end_line}`
      : "";
  const base = comment.side === "old" ? " in the base" : "";
  return `${comment.file}:${comment.line}${end}${base}`;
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
      findings: diff.threads.filter(
        (thread) => thread.finding.file === file.path,
      ).length,
      comments: (diff.comments ?? []).filter(
        (comment) =>
          comment.file === file.path ||
          (file.old_path && comment.file === file.old_path),
      ).length,
    };
  });
}

// The words for each verdict. An unknown one is shown as heelr printed it.
/** @type {Record<string, string>} */
const VERDICTS = {
  confirmed: "confirmed",
  "pre-existing": "pre-existing",
  rejected: "rejected",
  unverified: "not verified",
  // Not a verdict heelr gives: a note with none, which no verifier judges.
  note: "no verifier",
};

/**
 * Whether a thread is a note with no verdict. heelr sends a note to no verifier, so it
 * waits for nobody, and stays for you to read.
 * @param {Thread} thread
 */
const noteWithoutVerdict = (thread) =>
  thread.verdict === "unverified" && thread.finding.severity === "note";

/**
 * The words for a thread's verdict.
 * @param {Thread} thread
 */
const verdictOf = (thread) =>
  noteWithoutVerdict(thread)
    ? VERDICTS.note
    : (VERDICTS[thread.verdict] ?? String(thread.verdict));

// The severities a worker is sent to fix.
const TO_FIX = ["must", "should"];

/**
 * The theme colour for a finding. One a verifier rejected is dimmed, one that waits for
 * its verifier shows as working, and a confirmed one the worker has to fix shows as
 * blocked. A note with no verdict waits for no verifier, so it shows as unknown.
 * @param {Thread} thread
 */
function colourOf(thread) {
  if (thread.verdict === "rejected") return "dim";
  if (thread.verdict === "pre-existing") return "muted";
  if (noteWithoutVerdict(thread)) return "unknown";
  if (thread.verdict === "unverified") return "working";
  return TO_FIX.includes(thread.finding.severity) ? "blocked" : "idle";
}

/**
 * A finding as one line: its id, severity, verdict, and summary. Its label goes on as a
 * comment's does: what the worker last proposed, your mark, and your follow-up. A mark
 * that goes on a finding the worker hasn't answered says what the worker then does. Once a
 * submission sent your mark or your follow-up, it has `waits` set and the eyes as its
 * `emoji`, until the worker's next answer. Otherwise its `emoji` is your mark, or nothing.
 * @param {ReviewDiff} diff
 * @param {Thread} thread
 */
function findingRow(diff, thread) {
  const { finding } = thread;
  const answer = answers(diff, finding.id).at(-1);
  const said = exchange(diff, finding.id);
  return {
    id: finding.id,
    label: `${finding.id} ${finding.severity}${
      answer ? ` · worker ${answer.proposes}` : ""
    }${said.marked}${said.follows}${said.waits ? " · waiting for the worker" : ""}`,
    verdict: verdictOf(thread),
    colour: colourOf(thread),
    summary: finding.summary,
    waits: said.waits,
    emoji: said.waits ? SEEN : (said.mark?.emoji ?? ""),
  };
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

// A line wraps in the pane, so one of a minified file would fill it.
const LONGEST = 2000;
const clip = (/** @type {string} */ text) =>
  text.length > LONGEST
    ? `${text.slice(0, LONGEST)} … (${text.length - LONGEST} more characters)`
    : text;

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
              ? `Renamed from ${file.old_path}, with no line changed`
              : "No line changed";
    return [{ key: "message", kind: /** @type {const} */ ("message"), text }];
  }
  const threads = new Map(diff.threads.map((t) => [t.finding.id, t]));
  const comments = new Map((diff.comments ?? []).map((c) => [c.id, c]));
  return file.rows.flatMap((row, index) => [
    {
      key: `row-${index}`,
      kind: row.kind,
      old: row.old === null ? "" : String(row.old),
      new: row.new === null ? "" : String(row.new),
      // An empty line still needs a character, or its row collapses.
      text: clip(widen(row.text)) || " ",
    },
    ...(row.threads ?? []).flatMap((id) => {
      const thread = threads.get(id);
      return thread
        ? [
            {
              key: findingKey(id),
              kind: /** @type {const} */ ("finding"),
              ...findingRow(diff, thread),
            },
          ]
        : [];
    }),
    ...(row.comments ?? []).flatMap((id) => {
      const comment = comments.get(id);
      return comment
        ? [
            {
              key: commentKey(id),
              kind: /** @type {const} */ ("comment"),
              ...commentRow(diff, comment),
            },
          ]
        : [];
    }),
  ]);
}

/**
 * The submission that sent a comment to the worker, or null while it's pending.
 * @param {ReviewDiff} diff
 * @param {string} id
 */
function sentIn(diff, id) {
  return (
    (diff.submissions ?? []).find((s) => (s.comments ?? []).includes(id)) ??
    null
  );
}

/**
 * The round's thread that shows the finding `id`, or null: for a comment's id, or a
 * finding the round doesn't hold.
 * @param {ReviewDiff} diff
 * @param {string | null} id
 */
function threadOf(diff, id) {
  return (diff.threads ?? []).find((t) => t.finding.id === id) ?? null;
}

/**
 * The thread of an earlier round's note that's still open, or null. A later round
 * doesn't record a note again, so heelr lists it in `notes_before`. You can mark it, and
 * a thumb up settles it, but you don't follow it up from here.
 * @param {ReviewDiff} diff
 * @param {string | null} id
 */
function noteBefore(diff, id) {
  return (diff.notes_before ?? []).find((t) => t.finding.id === id) ?? null;
}

/**
 * The thread that shows the finding `id`: one of the round's own, or an earlier round's
 * note the round lists. Null for a comment's id, or a finding the diff doesn't hold.
 * @param {ReviewDiff} diff
 * @param {string | null} id
 */
const shownFinding = (diff, id) => threadOf(diff, id) ?? noteBefore(diff, id);

/**
 * Whether `id` is a note's thread, which a thumb up settles in place of asking for a fix.
 * @param {ReviewDiff} diff
 * @param {string} id
 */
const isNote = (diff, id) =>
  shownFinding(diff, id)?.finding.severity === "note";

/**
 * What the worker answered to a comment or in a finding's thread, the earliest first. A
 * thread of findings is one thread, so an answer to a finding it stands for is in it.
 * @param {ReviewDiff} diff
 * @param {string} id
 */
function answers(diff, id) {
  const thread = shownFinding(diff, id);
  if (thread) return thread.replies ?? [];
  return (diff.replies ?? []).filter((reply) => reply.on === id);
}

/**
 * What you said next on a comment's thread, the earliest first.
 * @param {ReviewDiff} diff
 * @param {string} id
 */
function followUps(diff, id) {
  return (diff.follow_ups ?? []).filter((said) => said.on === id);
}

/**
 * Whether the next submission still has to send a follow-up.
 * @param {FollowUp} said
 */
const isPending = (said) => !said.asked && !said.sent;

/**
 * Your pending follow-up on a comment, or null.
 * @param {ReviewDiff} diff
 * @param {string} id
 */
function pendingFollowUp(diff, id) {
  return followUps(diff, id).find(isPending) ?? null;
}

/**
 * How a follow-up went, or that it hasn't: `pending`, `asked`, or `sent in S2`.
 * @param {FollowUp} said
 */
const wentAs = (said) =>
  said.sent ? `sent in ${said.sent}` : said.asked ? "asked" : "pending";

// The emoji and the words for each mark the engineer can give, in the order the pane
// offers them. `name` is the CLI's word for it, and `goes` says whether the next
// submission sends it to the worker wherever it is. `says` is what it means on an answer
// of the worker's, and `finding` what it means on a finding the worker hasn't answered.
const MARKS_TO_GIVE = [
  {
    name: "up",
    emoji: "👍",
    says: "The answer settles it",
    finding: "I agree with the finding",
    goes: false,
  },
  {
    name: "down",
    emoji: "👎",
    says: "The answer doesn't settle it",
    finding: "I dispute the finding",
    goes: true,
  },
  {
    name: "question",
    emoji: "❓",
    says: "I can't tell what the answer means",
    finding: "I can't tell what the finding means",
    goes: true,
  },
];

/**
 * Whether a mark is on a finding itself: the round holds the finding, or lists it as an
 * earlier round's note, and the worker hasn't answered in its thread. Any other mark is
 * on the worker's latest answer.
 * @param {ReviewDiff} diff
 * @param {string} id
 */
const onFinding = (diff, id) =>
  shownFinding(diff, id) !== null && answers(diff, id).length === 0;

/**
 * Whether heelr handed a finding to the run's worker to fix.
 * @param {ReviewDiff} diff
 * @param {string} id
 */
const handedBack = (diff, id) => (diff.handed_back ?? []).includes(id);

/**
 * What the worker does about a mark on a finding it hasn't answered. A thumb up tells it
 * to fix a finding it wasn't handed, and settles a note, which goes to nobody. A thumb
 * down stops a fix, and when the worker already has the finding, only a follow-up sent
 * now reaches it before it fixes it.
 * @param {string} name The mark, as the CLI names it.
 * @param {string} id
 * @param {boolean} handed Whether heelr handed the finding to the worker to fix.
 * @param {boolean} note Whether the finding is a note.
 */
function toldOf(name, id, handed, note) {
  if (name === "up" && note)
    return `settles ${id}, so later rounds don't list it`;
  if (name === "up")
    return handed
      ? `the worker already has ${id} to fix`
      : `the worker fixes ${id}`;
  if (name === "down")
    return handed
      ? `the worker already has ${id} · follow up now to stop the fix`
      : `the worker won't fix ${id}`;
  return `the worker explains ${id}`;
}

/**
 * What a mark means where it's given, for a hover and for the box: on a finding the
 * worker hasn't answered, what the worker does as well.
 * @param {ReviewDiff} diff
 * @param {typeof MARKS_TO_GIVE[number]} mark
 * @param {string} id
 */
const meaning = (diff, mark, id) =>
  onFinding(diff, id)
    ? `${mark.finding} · ${toldOf(mark.name, id, handedBack(diff, id), isNote(diff, id))}`
    : mark.says;

/**
 * Whether a click on a mark opens the composer on its thread, so you can say why: a thumb
 * down or a question mark, which go to the worker. The mark is recorded either way. Not
 * when a mark is taken off, with a null `mark`, and not while the composer holds a
 * `draft` you'd lose.
 * @param {string | null} mark
 * @param {string} [draft] What the composer holds for another place.
 */
export function opensFollowUp(mark, draft = "") {
  const goes = MARKS_TO_GIVE.some((known) => known.name === mark && known.goes);
  return goes && draft.trim() === "";
}

// What a comment shows while the worker has it and hasn't answered.
const SEEN = "👀";

/**
 * The mark on the latest thing said in a comment's or a finding's thread, with the
 * submission that sent it to the worker in `sent`, or null. `asked` says a follow-up that
 * went at once took it to the worker. `goes` is what heelr says of it: a thumb up goes
 * too, on a finding the worker wasn't handed. `means` is what it says where it is, and
 * `told` what the worker does about a finding it hasn't answered, or null on an answer.
 * @param {ReviewDiff} diff
 * @param {string} id
 */
function markOn(diff, id) {
  const made = (diff.marks ?? []).find((made) => made.on === id);
  const mark = MARKS_TO_GIVE.find((known) => known.name === made?.mark);
  if (!mark) return null;
  return {
    ...mark,
    goes: made?.goes ?? mark.goes,
    sent: made?.sent ?? null,
    asked: made?.asked === true,
    means: meaning(diff, mark, id),
    told: onFinding(diff, id)
      ? toldOf(mark.name, id, handedBack(diff, id), isNote(diff, id))
      : null,
  };
}

/**
 * How many marks the next submission sends to the worker: each thumb down and question
 * mark that none has sent, on this round's comments or another's.
 * @param {ReviewDiff} diff
 */
function marksToSend(diff) {
  return (diff.marks_to_send ?? []).length;
}

/**
 * How many follow-ups the next submission sends to the worker, on this round's comments
 * or another's.
 * @param {ReviewDiff} diff
 */
function followUpsToSend(diff) {
  return (diff.follow_ups_to_send ?? []).length;
}

/**
 * What a thread's row says of your mark and your latest follow-up, for a comment or a
 * finding. `marked` and `follows` are the label's parts: whether each goes when you
 * submit, went, or waits for a blocked worker. `again` says a submission sent the mark,
 * and `followed` that the follow-up went, so the worker has the thread again, and
 * `waits` says either. A mark on a comment needs an answer to be on.
 * @param {ReviewDiff} diff
 * @param {string} id
 */
function exchange(diff, id) {
  const count = answers(diff, id).length;
  const mark = count > 0 || shownFinding(diff, id) ? markOn(diff, id) : null;
  const blocked = (/** @type {string | null | undefined} */ sent) =>
    !!sent && (diff.waiting ?? []).includes(sent);
  const back = mark?.sent ?? null;
  const again = back !== null && !blocked(back);
  // The latest follow-up, while the worker hasn't answered since.
  const open = followUps(diff, id)
    .filter((said) => said.after >= count)
    .at(-1);
  const followed = !!open && !isPending(open) && !blocked(open.sent);
  const went = !mark?.goes
    ? ""
    : mark.asked
      ? ` · ${mark.emoji} sent with your follow-up`
      : again
        ? ` · ${mark.emoji} sent in ${back}`
        : back
          ? ` · ${mark.emoji} waiting in ${back}`
          : ` · ${mark.emoji} goes when you submit`;
  const marked = went && mark?.told ? `${went} · ${mark.told}` : went;
  const follows = !open
    ? ""
    : followed
      ? ` · follow-up ${wentAs(open)}`
      : open.sent
        ? ` · follow-up waiting in ${open.sent}`
        : " · follow-up goes when you submit";
  return { mark, again, followed, marked, follows, waits: again || followed };
}

/**
 * A comment as one line: its id, whether it's pending, asked, or which submission sent
 * it, what the worker last proposed, and its body. A pending one takes the accent colour,
 * because it still waits on you. One the worker has and hasn't answered, a question or a
 * comment a submission sent, shows as working, says that it waits for the worker, and
 * has `waits` set, so the pane draws a spinner beside it. Its `emoji` is then the eyes,
 * and once the worker answers, the mark you gave the answer, or nothing. A thumb down or
 * a question mark that a submission sent gives the worker the comment again, so it
 * waits and has the eyes until the worker's next answer.
 * A submission that waits for a blocked worker hasn't sent its comments yet.
 * @param {ReviewDiff} diff
 * @param {Comment} comment
 */
function commentRow(diff, comment) {
  const sent = sentIn(diff, comment.id);
  const answer = answers(diff, comment.id).at(-1);
  const waiting = sent && (diff.waiting ?? []).includes(sent.id);
  const state = comment.asked
    ? "asked"
    : waiting
      ? `waiting in ${sent.id}`
      : sent
        ? `sent in ${sent.id}`
        : "pending";
  const reached = comment.asked === true || (sent !== null && !waiting);
  const { mark, again, followed, marked, follows } = exchange(diff, comment.id);
  const waits = (reached && !answer) || again || followed;
  const said = answer
    ? ` · worker ${answer.proposes}${marked}${follows}${
        again || followed ? " · waiting for the worker" : ""
      }`
    : waits
      ? " · waiting for the worker"
      : "";
  return {
    id: comment.id,
    label: `${comment.id} you · ${state}${said}`,
    waits,
    emoji: waits ? SEEN : (mark?.emoji ?? ""),
    colour: waits ? "working" : comment.asked || sent ? "muted" : "accent",
    summary: oneLine(
      bodyParts(comment.body)
        .map((part) =>
          part.suggests ? `suggests: ${part.text.split("\n")[0]}` : part.text,
        )
        .join("\n"),
    ),
  };
}

/**
 * How many of the round's comments wait for a submission. A question went when asked.
 * @param {ReviewDiff} diff
 */
export function pendingCount(diff) {
  return (diff.comments ?? []).filter(
    (comment) => !comment.asked && !sentIn(diff, comment.id),
  ).length;
}

/**
 * How many threads hold a change the worker agreed to make, which it makes when the
 * round is submitted with `request changes`. None from a CLI from before it said.
 * @param {ReviewDiff} diff
 */
export function agreedCount(diff) {
  return (diff.agreed ?? []).length;
}

/**
 * What the submit bar warns of under a verdict that lets go of a change the worker agreed
 * to make: every verdict but `request changes`. Null when there's nothing to warn of.
 * @param {ReviewDiff} diff
 * @param {string | null} verdict
 */
export function agreedWarning(diff, verdict) {
  const ids = diff.agreed ?? [];
  if (ids.length === 0 || !verdict || verdict === "request-changes")
    return null;
  const change = ids.length === 1 ? "a change" : "changes";
  const it = ids.length === 1 ? "it" : "them";
  return `The worker agreed to ${change} on ${ids.join(", ")}, and makes ${it} only when you request changes. This verdict lets ${it} go.`;
}

/**
 * The line under a worker's answer that holds a change: when the change is made. Heelr
 * says it, so it reads the same whatever the worker wrote.
 */
export const HELD = {
  label: "Held",
  text: "Applied when you submit with request changes",
};

/**
 * A worker's reply as a part of a thread, and under it the line that says when a change
 * it holds is made. The line is only under the thread's latest reply, while it's held.
 * `id` is the thread's: a reply can be on a finding that the thread's finding stands for.
 * @param {ReviewDiff} diff
 * @param {string} id
 * @param {{ on: string, proposes: string, note: string }} reply
 * @param {boolean} latest
 */
function replyParts(diff, id, reply, latest) {
  const part = {
    label:
      reply.proposes === "will-change"
        ? "Worker will change this"
        : `Worker proposes ${reply.proposes}`,
    text: reply.note,
  };
  const held =
    latest &&
    reply.proposes === "will-change" &&
    (diff.agreed ?? []).includes(id);
  return held ? [part, HELD] : [part];
}

/**
 * The verdict the submit bar opens on, from what the submission sends. A pending
 * comment that suggests a change asks for changes. Any other pending comment, a mark on one of the
 * worker's answers, or a follow-up, comments. With nothing to send it opens on none, so
 * Enter approves nothing until the engineer chooses `approve`.
 * @param {ReviewDiff} diff
 * @returns {string | null}
 */
export function defaultVerdict(diff) {
  // A change the worker agreed to make is made only when the submission asks for changes.
  if (agreedCount(diff) > 0) return "request-changes";
  const pending = [
    ...(diff.comments ?? []),
    ...(diff.pending_before ?? []),
  ].filter((comment) => !comment.asked && !sentIn(diff, comment.id));
  const suggests = pending.some((comment) =>
    bodyParts(comment.body).some((part) => part.suggests),
  );
  if (suggests) return "request-changes";
  const more = marksToSend(diff) + followUpsToSend(diff);
  return pending.length > 0 || more > 0 ? "comment" : null;
}

/**
 * What the submit bar says beside its label: what Enter does with the verdict chosen, or
 * that one has to be chosen first.
 * @param {string | null} verdict
 */
export function submitHint(verdict) {
  return verdict
    ? "Enter submits it · Esc closes"
    : "Choose a verdict, then Enter submits it · Esc closes";
}

/**
 * The verdict that stands on the round the pane shows: the submission that last approved
 * it or asked for changes on it. One that only comments decides nothing, and one that sent
 * this round's comment with a verdict on another round isn't of this round.
 * @param {ReviewDiff} diff
 */
function standing(diff) {
  const decided = (diff.submissions ?? []).filter(
    (submission) =>
      submission.round === diff.round && submission.verdict !== "comment",
  );
  return decided.length > 0 ? decided[decided.length - 1] : null;
}

// What each verdict did to a round, to go before `round <n>`. The CLI says the same.
/** @type {Record<string, string>} */
const DID = {
  "request-changes": "asked for changes on",
  comment: "commented on",
  approve: "approved",
};

/**
 * A submission as one line: "S1 asked for changes on round 2, with C1, C2: the body".
 * One that sent marks on the worker's answers, or follow-ups, names their comments
 * too.
 * @param {Submission} submission
 */
function submissionLine(submission) {
  const did = DID[submission.verdict] ?? `gave ${submission.verdict} on`;
  const comments = submission.comments?.length
    ? `, with ${submission.comments.join(", ")}`
    : "";
  const marks = submission.marks?.length
    ? `, ${comments ? "and" : "with"} your marks on ${submission.marks.join(", ")}`
    : "";
  const follows = submission.follow_ups?.length
    ? `, ${comments || marks ? "and" : "with"} your follow-ups on ${submission.follow_ups.join(", ")}`
    : "";
  const body = submission.body ? `: ${oneLine(submission.body)}` : "";
  return `${submission.id} ${did} round ${submission.round}${comments}${marks}${follows}${body}`;
}

/** The verdicts the submit bar offers, in the CLI's words and in the pane's. */
export const VERDICTS_TO_GIVE = [
  { name: "request-changes", label: "request changes" },
  { name: "comment", label: "comment" },
  { name: "approve", label: "approve" },
];

/**
 * The arguments that submit the round the pane shows with a verdict. The round is always
 * named, as it is for a comment. A body of spaces alone isn't passed.
 * @param {{ space: string, folder: string | null }} target
 * @param {number} round
 * @param {string} verdict
 * @param {string} body
 */
export function submitArgs(target, round, verdict, body) {
  const args = ["review", "submit", "--json", "--space", target.space];
  if (target.folder) args.push("--folder", target.folder);
  args.push("--round", String(round), "--verdict", verdict);
  // One argument, so a body that starts with a dash isn't read as a flag.
  if (body.trim()) args.push(`--body=${body.trim()}`);
  return args;
}

/**
 * What the submit bar says it submits: the round, how many comments are pending on it,
 * how many are still pending on an earlier round, which heelr sends with them, how many
 * marks on the worker's answers and follow-ups go too, and the verdict the round already
 * has.
 * @param {ReviewDiff} diff
 */
export function submitLabel(diff) {
  const pending = pendingCount(diff);
  const comments =
    pending === 0
      ? "no comment pending on it"
      : `${pending} comment${pending === 1 ? "" : "s"} pending on it`;
  const before = (diff.pending_before ?? []).length;
  const earlier =
    before === 0 ? "" : ` · ${before} pending on an earlier round`;
  const marks = marksToSend(diff);
  const marked =
    marks === 0 ? "" : ` · ${marks} mark${marks === 1 ? "" : "s"} to send`;
  const follows = followUpsToSend(diff);
  const followed =
    follows === 0
      ? ""
      : ` · ${follows} follow-up${follows === 1 ? "" : "s"} to send`;
  const agreed = agreedCount(diff);
  const waiting =
    agreed === 0
      ? ""
      : ` · ${agreed} change${agreed === 1 ? "" : "s"} the worker agreed to`;
  const held = standing(diff);
  const decided = held
    ? ` · you ${held.verdict === "approve" ? "approved it" : "asked for changes on it"} in submission ${held.id}`
    : "";
  return `Submit round ${diff.round} · ${comments}${earlier}${marked}${followed}${waiting}${decided}`;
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
 * What a submission that succeeded left for the line under the header: the review it was
 * submitted in, and what `heelr review submit --json` printed, or null for output that
 * isn't a submission.
 * @typedef {Submitting & { result: Submitted | null }} Receipt
 */

/**
 * The receipt of a submission made in `review`, from what `heelr review submit --json`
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
 * What the line under the header says about a submission while the pane shows `diff`:
 * where it went and what happens next in `said`, and what it carried in `did`. null once
 * it stops being true: a later round opened, or the worker answered on the round after
 * the submission. null on another review's diff.
 * @param {Receipt} receipt
 * @param {ReviewDiff} diff
 * @returns {{ said: string, did: string } | null}
 */
export function receiptLine({ space, worktree, round, result }, diff) {
  // The pane follows the active space, so it can show another review than the one the
  // submission was made in.
  if (diff.space !== space || diff.worktree !== worktree) return null;
  if (diff.round > round) return null;
  if (!result)
    return {
      said: `Submitted round ${round} · heelr didn't say where it went`,
      did: "",
    };
  const did = submissionLine(result);
  const here = diff.round === result.round;
  // A comment's answers are the diff's own, a finding's are on its thread, and those on
  // an earlier round's threads are in `replies_before`. Only an answer on what the
  // submission carried counts: the watcher sends a round's findings to the worker
  // without one. A thread stands for the findings merged into it, so an answer on any
  // of them answers each.
  const carried = carriedBy(result);
  const later = (/** @type {{ at: number }} */ reply) => reply.at > result.at;
  const threads = [
    ...(diff.threads ?? []).map((thread) => ({
      ids: [thread.finding.id, ...(thread.merged ?? [])],
      replies: thread.replies ?? [],
    })),
    ...(diff.replies_before ?? []),
  ];
  const answered =
    (diff.replies ?? []).some(
      (reply) => carried.has(reply.on) && later(reply),
    ) ||
    threads.some(
      (thread) =>
        thread.ids.some((id) => carried.has(id)) && thread.replies.some(later),
    );
  if (here && answered) return null;
  // Once a blocked worker's submission waits no longer, the diff says what became of
  // it: the worker the watcher sent it to, or the run that ended. A log from before the
  // watcher recorded the worker says neither. An id the diff lists as waiting still
  // waits, because a new review under the same name counts its submissions from S1 again.
  // Both lists are the worktree's, so any round's diff says it.
  const waits = (diff.waiting ?? []).includes(result.id);
  const waited = !waits
    ? (diff.waited ?? []).find((each) => each.submission === result.id)
    : undefined;
  if (result.waits && waited?.sent)
    return { said: sentLine(result, waited.sent), did };
  if (result.waits && waited?.ended)
    return {
      said: `Submission ${result.id} went to nobody · heelr run done ended ${waited.ended} while it waited`,
      did,
    };
  if (result.waits && waited)
    return {
      said: `Submission ${result.id} no longer waits for ${result.waits.run} · it was sent, or its run ended`,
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
 * What the line says of a submission sent to a worker: the worker, whether heelr started
 * it again, and what happens next, or why its line didn't reach it.
 * @param {Submitted} result
 * @param {Sent} sent
 */
function sentLine(result, sent) {
  const then = sent.line_sent
    ? next(result)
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
 * The ids a worker replies on once it has a submission: its comments, marks, and
 * follow-ups. A request for changes has the worker make each change it held, and any
 * other verdict lets them go.
 * @param {Submitted} result
 */
function carriedBy(result) {
  return new Set([
    ...result.comments,
    ...(result.marks ?? []),
    ...(result.follow_ups ?? []),
    ...(result.verdict === "request-changes" ? (result.agreed ?? []) : []),
  ]);
}

/**
 * What happens once a worker has a submission. It replies on what the submission
 * carried. With nothing to reply on, it answers a request for changes by delivering the
 * next round. It answers what you said about the round in its terminal, which the pane
 * doesn't read, and delivers again if that changes anything.
 * @param {Submitted} result
 */
function next(result) {
  if (carriedBy(result).size > 0) return "waiting for its reply";
  if (result.verdict === "request-changes") return "waiting for its next round";
  return result.body
    ? "it answers in its terminal, and delivers again if it changes anything"
    : "it has nothing to answer";
}

/**
 * Who a file went to: the run, and whether heelr had to start its worker again.
 * @param {Sent} sent
 */
function sentTo(sent) {
  const missed = sent.line_sent ? "" : ` · its line wasn't sent: ${why(sent)}`;
  return `sent to run ${sent.run}${again(sent)}${missed}`;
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
 * What the composer says while heelr adds a comment or sends a question. A question
 * can take a minute, because heelr starts a stopped worker again first.
 * @param {boolean} ask
 */
export function sendingLabel(ask) {
  return ask ? "Asking the worker, which can take a minute" : "Sending";
}

/**
 * What the pane says after `heelr review ask --json` succeeds: the question's id, and
 * who was sent it. Output that isn't a question gives a plain "Asked".
 * @param {string} stdout
 */
export function asked(stdout) {
  let result;
  try {
    result = JSON.parse(stdout);
  } catch {
    return "Asked";
  }
  if (typeof result?.id !== "string" || !result.sent) return "Asked";
  return `Asked ${result.id} · ${sentTo(result.sent)}`;
}

const COMMENT = "comment-";

/**
 * The key of a comment's item in the diff pane.
 * @param {string} id
 */
export function commentKey(id) {
  return `${COMMENT}${id}`;
}

/**
 * The comment an item's key names, or null for any other item.
 * @param {string} key
 */
export function commentOf(key) {
  return key.startsWith(COMMENT) ? key.slice(COMMENT.length) : null;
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

/**
 * One part of a finding's or a comment's box: a label over its text. `code` says the
 * text is lines of the file, drawn in the file's `language`: `added` for lines the
 * engineer suggests, and `context` for the lines a comment is on.
 * @typedef {{ label: string, text: string, colour?: string, code?: "added" | "context", language?: string | null }} DetailPart
 */

/**
 * Everything heelr holds about one comment, as labelled paragraphs for the detail pane,
 * with its thread last: each of the worker's answers, the mark on the latest, and each
 * follow-up of yours, in the order they were said. Each suggestion in its body is a part of its
 * own, drawn as code. The comment is one of the round's own, or one still pending on an
 * earlier round. Empty when the diff has no such comment.
 * @param {ReviewDiff} diff
 * @param {string | null} id
 * @returns {DetailPart[]}
 */
export function commentDetail(diff, id) {
  const all = [...(diff.comments ?? []), ...(diff.pending_before ?? [])];
  const comment = all.find((c) => c.id === id);
  if (!comment) return [];
  const sent = sentIn(diff, comment.id);
  const frozen =
    comment.round === diff.round ? "" : `, as round ${comment.round} froze it`;
  const language = languageOf(comment.file);
  const replies = answers(diff, comment.id);
  const marked = markPart(diff, comment.id);
  const followed = (/** @type {number} */ count) =>
    followUpParts(diff, comment.id, count);
  /** @type {DetailPart[]} */
  const body = bodyParts(comment.body).map((part, at) => {
    const first = at === 0 ? `${comment.id} · your comment` : null;
    return part.suggests
      ? {
          label: first ? `${first} suggests` : "Suggests",
          text: part.text,
          code: "added",
          language,
        }
      : { label: first ?? "And says", text: part.text, colour: "idle" };
  });
  return saying([
    ...body,
    { label: "Where", text: `${commentPlace(comment)}${frozen}` },
    { label: "On", text: comment.code, code: "context", language },
    comment.asked
      ? { label: "Asked", text: "It went to the worker when you asked it" }
      : sent
        ? { label: "Sent", text: submissionLine(sent) }
        : { label: "Pending", text: "It goes to the worker when you submit" },
    // The thread in the order it was said: each answer, and after it what you said
    // next. The mark is on the latest answer, so it comes straight after that one.
    ...replies.flatMap((reply, at) => [
      ...replyParts(diff, comment.id, reply, at + 1 === replies.length),
      ...(at + 1 === replies.length ? [marked] : []),
      ...followed(at + 1),
    ]),
  ]);
}

/**
 * Your mark in a thread, as a part of its box: what it means where it is, and whether it
 * went. On a finding the worker hasn't answered, it's on the finding. Its text is null
 * with no mark, so [`saying`] leaves it out.
 * @param {ReviewDiff} diff
 * @param {string} id
 */
function markPart(diff, id) {
  const mark = markOn(diff, id);
  return {
    label: onFinding(diff, id) ? "You marked the finding" : "You marked it",
    text: mark
      ? `${mark.emoji} ${mark.means}${
          mark.sent
            ? ` · sent in submission ${mark.sent}`
            : mark.asked
              ? " · sent with your follow-up"
              : mark.goes
                ? " · it goes to the worker when you submit"
                : ""
        }`
      : null,
  };
}

/**
 * What you said in a thread after the worker's answer number `count`, as parts of its box.
 * @param {ReviewDiff} diff
 * @param {string} id
 * @param {number} count
 */
function followUpParts(diff, id, count) {
  return followUps(diff, id)
    .filter((said) => said.after === count)
    .map((said) => ({
      // The box has room for the word, which the row's label leaves out.
      label: `You followed up · ${said.sent ? `sent in submission ${said.sent}` : wentAs(said)}`,
      text: said.body,
      colour: "idle",
    }));
}

/** How wide the pane draws each mark it offers, so a click's place says which one. */
export const MARK_WIDTH = 48;

/**
 * The marks the pane offers under a finding, or under a comment the worker answered, each
 * with whether it's the one given. They're drawn side by side on one row, each
 * [`MARK_WIDTH`] wide, as the emoji alone: `label` is what a hover says it means. A mark
 * is on the latest thing said, so on a finding the worker hasn't answered the hover says
 * what the worker does: a thumb up asks for a fix of a finding it wasn't handed, and a
 * thumb down stops one. A click on the one that's
 * given takes it off. Empty for a comment until the worker answers.
 * @param {ReviewDiff} diff
 * @param {string} id
 */
export function markRows(diff, id) {
  if (!onFinding(diff, id) && answers(diff, id).length === 0) return [];
  const current = markOn(diff, id);
  return MARKS_TO_GIVE.map((mark) => {
    const given = mark.name === current?.name;
    return {
      name: mark.name,
      emoji: mark.emoji,
      given,
      label: meaning(diff, mark, id),
    };
  });
}

/**
 * The rows the pane offers under the marks of a finding, or of a comment the worker
 * answered: one that opens the composer on the thread, and while a follow-up is pending,
 * one that changes it and one that removes it. `removing` says the second was clicked
 * once. Empty for a comment until the worker answers.
 * @param {ReviewDiff} diff
 * @param {string} id
 * @param {boolean} [removing]
 */
export function followRows(diff, id, removing = false) {
  const thread = followable(diff, id);
  if (!thread) return [];
  if (!thread.pending)
    return [{ act: "follow", mark: "↩", label: `Follow up on ${id}` }];
  return [
    { act: "follow", mark: "✎", label: `Edit your follow-up on ${id}` },
    {
      act: "remove",
      mark: "✕",
      label: removing
        ? `Click again to remove your follow-up on ${id} for good`
        : `Remove your follow-up on ${id}`,
    },
  ];
}

/** The space between two of the composer's buttons. */
export const COMPOSER_GAP = 8;

// How wide a button of a thread's row is drawn for its label: its text at 11 pixels, and
// what's around it.
const buttonWidth = (/** @type {string} */ label) =>
  Math.ceil(label.length * 6.5) + 26;

/**
 * A row's buttons, left to right, each as wide as its label needs. [`buttonAt`] says
 * which one a click on the row is on.
 * @template {string} Name
 * @param {{ name: Name, label: string }[]} buttons
 */
const sized = (buttons) =>
  buttons.map((button) => ({
    ...button,
    width: buttonWidth(button.label),
    go: false,
  }));

/**
 * The buttons under a comment of yours that no submission has sent, side by side on one
 * row: one that changes it, and one that removes it until the worker answers it.
 * `removing` says the second was clicked once. Empty for any other comment.
 * @param {ReviewDiff} diff
 * @param {string} id
 * @param {boolean} [removing]
 */
export function commentButtons(diff, id, removing = false) {
  return sized([
    ...(pendingComment(diff, id)
      ? [{ name: /** @type {const} */ ("edit"), label: `✎ Edit ${id}` }]
      : []),
    ...(removable(diff, id)
      ? [
          {
            name: /** @type {const} */ ("remove"),
            label: removing
              ? `Click again to remove ${id} for good`
              : `✕ Remove ${id}`,
          },
        ]
      : []),
  ]);
}

/**
 * What [`followRows`] offers, as buttons side by side on one row.
 * @param {ReviewDiff} diff
 * @param {string} id
 * @param {boolean} [removing]
 */
export function followButtons(diff, id, removing = false) {
  return sized(
    followRows(diff, id, removing).map((row) => ({
      name: /** @type {"follow" | "remove"} */ (row.act),
      // The words say what a second click does, so they need no mark before them.
      label:
        removing && row.act === "remove"
          ? row.label
          : `${row.mark} ${row.label}`,
    })),
  );
}

/**
 * The composer's buttons, on the row under its text, left to right, each as wide as
 * `width`. A row of the page takes one click, so the pointer's place says which button
 * was clicked, as it does for the marks. A comment that's being changed can't be asked
 * now, and `suggest` offers the lines the comment is on to change.
 * @param {{ editing: boolean, pending: boolean, suggest: boolean }} options
 */
export function composerButtons({ editing, pending, suggest }) {
  return [
    {
      name: "add",
      label: editing
        ? "Save comment"
        : pending
          ? "Save follow-up"
          : "Add to review",
      width: 120,
      go: true,
    },
    ...(editing
      ? []
      : [{ name: "ask", label: "Ask the worker now", width: 140, go: false }]),
    ...(suggest
      ? [
          {
            name: "suggest",
            label: "± Suggest a change",
            width: 140,
            go: false,
          },
        ]
      : []),
    { name: "cancel", label: "Cancel", width: 72, go: false },
  ];
}

/**
 * Which of the composer's `buttons` a click on their row is on, or null for a click in a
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
    start += button.width + COMPOSER_GAP;
  }
  return null;
}

/**
 * Which of `marks` a click on their row is on, or null for a click beside them. The app
 * tells a list which row was clicked and not where, so the pane keeps the pointer's last
 * place: `x` counts from the row's left edge, where `indent` is before the first mark.
 * Null too when the pointer's place isn't known.
 * @template T
 * @param {T[]} marks
 * @param {number | null} x
 * @param {number} indent
 * @returns {T | null}
 */
export function markAt(marks, x, indent) {
  if (x === null || x < indent) return null;
  return marks[Math.floor((x - indent) / MARK_WIDTH)] ?? null;
}

/**
 * The arguments that mark the latest thing said in a comment's or a finding's thread, or
 * with a null `mark` take the mark off.
 * @param {{ space: string, folder: string | null }} target
 * @param {string} id
 * @param {string | null} mark
 */
export function markArgs(target, id, mark) {
  const args = ["review", "mark", id, "--json", "--space", target.space];
  if (target.folder) args.push("--folder", target.folder);
  args.push(`--${mark ?? "none"}`);
  return args;
}

/**
 * The parts of a detail pane that say something. A part with no text is left out.
 * @param {(Omit<DetailPart, "text"> & { text: string | null | undefined })[]} parts
 */
const saying = (parts) =>
  parts.flatMap((part) => (part.text ? [{ ...part, text: part.text }] : []));

const FINDING = "finding-";

/**
 * The key of a finding's item in the diff pane.
 * @param {string} id
 */
export function findingKey(id) {
  return `${FINDING}${id}`;
}

/**
 * The finding an item's key names, or null for a row of the diff.
 * @param {string} key
 */
export function findingOf(key) {
  return key.startsWith(FINDING) ? key.slice(FINDING.length) : null;
}

/**
 * How many digits the diff's largest line number has, which is never fewer than 3, so
 * every file's line numbers take the same width.
 * @param {ReviewDiff} diff
 */
export function digits(diff) {
  let largest = 0;
  for (const file of diff.files)
    for (const row of file.rows)
      largest = Math.max(largest, row.old ?? 0, row.new ?? 0);
  return Math.max(3, String(largest).length);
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
    if (row.threads?.length || row.comments?.length) return true;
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
 * The findings and the comments a page lists above its rows, because they sit on no row
 * the diff shows: a comment on the file as a whole, and a comment or a finding on a line
 * of it too far from a change. Each says where it is. With no `path`, they're the ones
 * on the round's page: a comment on the round, a comment or a finding on a file the
 * round didn't change, and each comment still pending on an earlier round, with its
 * round. Comments come before findings, and last come the notes of earlier rounds that no
 * verifier judged, each with its round.
 * @param {ReviewDiff} diff
 * @param {string | null} path
 * @returns {(FindingItem | CommentItem)[]}
 */
export function outside(diff, path) {
  const here = (/** @type {string | null | undefined} */ name) =>
    homeOf(diff, name) === path;
  const placed = new Set(
    diff.files.flatMap((file) =>
      file.rows.flatMap((row) => row.comments ?? []),
    ),
  );
  const comments = (diff.comments ?? [])
    .filter((comment) => !placed.has(comment.id) && here(comment.file))
    .map((comment) => ({
      key: commentKey(comment.id),
      kind: /** @type {const} */ ("comment"),
      ...commentRow(diff, comment),
      place: commentPlace(comment),
    }));
  const before = (path === null ? (diff.pending_before ?? []) : []).map(
    (comment) => ({
      key: commentKey(comment.id),
      kind: /** @type {const} */ ("comment"),
      ...commentRow(diff, comment),
      place: `${commentPlace(comment)} · round ${comment.round}`,
    }),
  );
  const unplaced = diff.unplaced ?? [];
  const findings = diff.threads
    .filter(
      (thread) =>
        unplaced.includes(thread.finding.id) && here(thread.finding.file),
    )
    .map((thread) => ({
      key: findingKey(thread.finding.id),
      kind: /** @type {const} */ ("finding"),
      ...findingRow(diff, thread),
      place: placeOf(thread.finding),
    }));
  const notes = (path === null ? (diff.notes_before ?? []) : []).map(
    (thread) => ({
      key: findingKey(thread.finding.id),
      kind: /** @type {const} */ ("finding"),
      ...findingRow(diff, thread),
      place: `${placeOf(thread.finding)} · round ${thread.finding.round}`,
    }),
  );
  return [...comments, ...before, ...findings, ...notes];
}

/**
 * The file of the round whose page shows what's said about `name`, a path in the
 * snapshot or in the base. Null for the round's page: for no name, and for a file the
 * round didn't change.
 * @param {ReviewDiff} diff
 * @param {string | null | undefined} name
 */
function homeOf(diff, name) {
  if (!name) return null;
  const file = diff.files.find((f) => f.path === name || f.old_path === name);
  return file?.path ?? null;
}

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
        : [
            {
              key: "message",
              kind: "message",
              text: "Nothing is said about the round as a whole yet",
            },
          ];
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
    items.push({ key: "cut", kind: "cut", count: all.length - cap, path });
  return items;
}

/**
 * How many of a file's items the page has to draw for a finding or a comment to be one of
 * them, or null when it already is, or isn't on a row of the file. A long file's page
 * draws its first 400 items, so one chosen under `THREADS` can be past them.
 * @param {ReviewDiff} diff
 * @param {string} path
 * @param {{ shown: Record<string, number[]>, caps: Record<string, number>, all?: Record<string, boolean> }} view
 * @param {string} id
 * @param {boolean} finding Whether it's a finding, and not a comment.
 */
export function capShowing(diff, path, view, id, finding) {
  const key = finding ? findingKey(id) : commentKey(id);
  const at = fold(
    diff,
    path,
    view.shown[path],
    view.all?.[path] === true,
  ).findIndex((item) => item.key === key);
  const cap = view.caps[path] ?? FILE_CAP;
  if (at < cap) return null;
  let enough = cap;
  while (at >= enough) enough = raised(enough);
  return enough;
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
 * The key of the row the page draws for a finding or a comment, on the page of `path`.
 * @param {string | null} path
 * @param {string} id
 * @param {boolean} finding Whether it's a finding, and not a comment.
 */
export function noteKey(path, id, finding) {
  return finding
    ? `finding|${path ?? ""}|${findingKey(id)}`
    : `comment|${path ?? ""}|${commentKey(id)}`;
}

/**
 * Every finding and comment the pane holds, as rows for the list under the files: the
 * round's findings, its comments, and the comments still pending on an earlier round. Each
 * names in `path` the file whose page draws it, or null for the round's page.
 * @param {ReviewDiff} diff
 */
export function threadRows(diff) {
  return [
    ...diff.threads.map((thread) => ({
      key: `thread|${thread.finding.id}`,
      ...findingRow(diff, thread),
      finding: true,
      path: homeOf(diff, thread.finding.file),
    })),
    ...(diff.comments ?? []).map((comment) => ({
      key: `thread|${comment.id}`,
      ...commentRow(diff, comment),
      finding: false,
      path: homeOf(diff, comment.file),
    })),
    ...(diff.pending_before ?? []).map((comment) => ({
      key: `thread|${comment.id}`,
      ...commentRow(diff, comment),
      finding: false,
      path: null,
    })),
    ...(diff.notes_before ?? []).map((thread) => ({
      key: `thread|${thread.finding.id}`,
      ...findingRow(diff, thread),
      finding: true,
      path: null,
    })),
  ];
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
        name: sub.name,
        depth,
        open,
      });
      if (open) add(sub, depth + 1);
    }
    for (const file of folder.files)
      rows.push({
        ...file,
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
  least: 150,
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
 * @param {{ depth: number, comments?: number, findings?: number }} row
 */
function beside(row) {
  const counts = [row.comments ?? 0, row.findings ?? 0]
    .filter((count) => count > 0)
    .map((count) => SIDE.count + String(count).length * SIDE.digit);
  return counts.reduce(
    (width, count) => width + count,
    SIDE.around + row.depth * SIDE.indent,
  );
}

/**
 * How wide the list of files is made: as wide as its widest row needs, and between
 * `SIDE.least` and `SIDE.most`. Give it the tree with every folder open and no filter,
 * so the list keeps its width while the engineer filters it or closes a folder.
 * @param {{ name: string, depth: number, comments?: number, findings?: number }[]} rows What [`tree`] gives.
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
 * @param {{ depth: number, comments?: number, findings?: number }} row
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
  return `${name.slice(0, head)}…${name.slice(name.length - tail)}`;
}

/**
 * The round's files in the order the tree lists them, which is the order Prev and Next
 * go through them, whatever folder is closed.
 * @param {ReviewDiff} diff
 */
export function fileOrder(diff) {
  return tree(diff).flatMap((row) => (row.kind === "file" ? [row.path] : []));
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
 * when there's none: at either end, and from the round's page.
 * @param {string[]} order
 * @param {string | null} path
 * @param {boolean} [back]
 */
export function fileAfter(order, path, back = false) {
  const at = path === null ? -1 : order.indexOf(path);
  if (at < 0) return null;
  return order[at + (back ? -1 : 1)] ?? null;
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
    .map((row) => row.text);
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
    if (item.kind === "finding" || item.kind === "comment") continue;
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
 * Whether the pane the app calls focused shows a review. The app gives a tab's mod no
 * pane of its own to compare, so every open review gets the same answer.
 * @param {{ focused: boolean, mod?: string | null }[]} panes
 */
export function reviewFocused(panes) {
  return panes.some((pane) => pane.focused && pane.mod === "heelr-review");
}

/**
 * Whether the task a move leaves still gives the pane the keys. A move to another space
 * or round closes the composer and the submit bar, and the app refuses the focus in a
 * render, so a task takes it. Something you open before it runs keeps the keys.
 * @param {Place | null} place Where the composer is open, or null.
 * @param {boolean | undefined} submitting Whether the submit bar is open.
 */
export function focusesAfterMove(place, submitting) {
  return !place && !submitting;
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
 * A line's runs cut into the rows the line is drawn on, which [`wrap`] gives: a run
 * that crosses the end of a row is cut in two there.
 * @param {Run[]} runs
 * @param {string[]} rows
 * @returns {Run[][]}
 */
export function runRows(runs, rows) {
  const left = runs.map((run) => ({ ...run }));
  return rows.map((row) => {
    /** @type {Run[]} */
    const cut = [];
    let room = row.length;
    while (room > 0 && left.length > 0) {
      const [first] = left;
      const text = first.text.slice(0, room);
      cut.push({ text, kind: first.kind });
      first.text = first.text.slice(text.length);
      if (first.text === "") left.shift();
      room -= text.length;
    }
    return cut;
  });
}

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
  const a = old.match(/\S+|\s+/g) ?? [];
  const b = next.match(/\S+|\s+/g) ?? [];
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
 * What a key does on the page, or null for a key that does nothing there: `n` goes to
 * the next finding or comment, and `p` or Shift+`n` to the one before. `j` shows the
 * next file and `k` the one before. `v` marks the file as viewed and shows the next. `m`
 * shows a Markdown file as its source, or as a document again.
 * @param {string} key The key's name, as the app gives it.
 * @param {{ control?: boolean, alt?: boolean, platform?: boolean, shift?: boolean }} held
 * @returns {"note" | "note-back" | "file" | "file-back" | "viewed" | "markdown" | null}
 */
export function keyAction(key, held) {
  if (held.control || held.alt || held.platform) return null;
  if (key === "n") return held.shift ? "note-back" : "note";
  if (held.shift) return null;
  if (key === "p") return "note-back";
  if (key === "j") return "file";
  if (key === "k") return "file-back";
  if (key === "m") return "markdown";
  return key === "v" ? "viewed" : null;
}

/** What the `?` in the header shows: each key, and what it does. */
export const KEYS = [
  ["j / k", "The next file, and the one before"],
  ["v", "Mark the file as viewed, and show the next"],
  ["m", "A Markdown file as its source, or as a document again"],
  ["n / p", "The next finding or comment in the file, and the one before"],
  ["Shift+n", "The finding or comment before, as p is"],
  [
    "Space / Page Down",
    "Scroll the file down by a screen, and at its foot show more of it",
  ],
  ["Shift+Space / Page Up", "Scroll the file up by a screen"],
  ["Up / Down", "Scroll the file by a row"],
  ["Home / End", "The file's top, and its foot, with Ctrl or without"],
  ["Esc", "Close the composer, or the submit bar"],
];

/**
 * A line of the diff cut into the rows it's drawn on, each at most `columns` characters.
 * It's cut after the last space that fits, and in the middle of a word that's longer
 * than a row. The mod wraps a line itself, because the page's list is told each row's
 * height before it draws one.
 * @param {string} text
 * @param {number} columns
 */
export function wrap(text, columns) {
  const width = Math.max(20, Math.floor(columns));
  const rows = [];
  let rest = text;
  while (rest.length > width) {
    const space = rest.lastIndexOf(" ", width);
    // A cut in the indentation would leave a row of nothing but spaces.
    const cut = space > 0 && rest.slice(0, space).trim() ? space + 1 : width;
    rows.push(rest.slice(0, cut));
    rest = rest.slice(cut);
  }
  rows.push(rest);
  return rows;
}

// How a finding's or a comment's box is drawn, in pixels: the padding and the border
// around its parts, the gap between two parts, a part's label with the space under it,
// and one row of a part's text.
export const DETAIL = { around: 22, gap: 8, label: 20, row: 20 };

/**
 * The parts of a finding's or a comment's box, each with its text cut into the rows
 * it's drawn on, for a box `width` pixels wide. The mod cuts the text itself, as it does
 * a line of the diff, so the box is exactly as high as [`detailHeight`] says. A row
 * holds as many characters as fit when each is wider than most are. A part of code is
 * cut for a font whose characters are each `mono` pixels wide, and has in `inked` each
 * row's runs of colour.
 * @template {{ text: string, code?: string, language?: string | null }} Part
 * @param {Part[]} parts
 * @param {number} width
 * @param {number} [mono]
 * @returns {(Part & { rows: string[], inked?: Run[][] })[]}
 */
export function detailRows(parts, width, mono = 7.5) {
  const room = width - DETAIL.around;
  return parts.map((part) => {
    if (!part.code)
      return {
        ...part,
        rows: part.text.split("\n").flatMap((line) => wrap(line, room / 6.5)),
      };
    const lines = part.text.split("\n").map((line) => {
      const text = widen(line);
      const rows = wrap(text, room / mono);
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
 * How high the box that holds what [`detailRows`] gives is drawn, in pixels.
 * @param {{ rows: string[] }[]} parts
 */
export function detailHeight(parts) {
  return parts.reduce(
    (height, part) => height + DETAIL.label + DETAIL.row * part.rows.length,
    DETAIL.around + DETAIL.gap * Math.max(0, parts.length - 1),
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
    const by = density * zoom;
    const tried = heights.map((height) => Math.round(height * by) / by);
    const miss = Math.abs(sum(tried) - content);
    if (miss < off) [best, off] = [tried, miss];
  }
  if (off <= 2) return best;
  const by = content / sum(heights);
  return heights.map((height) => height * by);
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
  // A pixel of slack, because the app snaps each row's height to the screen's pixels.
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
 * The row of the next finding or comment after row `from` of a page whose rows have
 * these `keys`, or with `back` the one before it. Past the last it's the first again,
 * and before the first the last. Null for a page with none. With `from` on a row of the
 * box a finding's parts are in, the next is counted from that finding.
 * @param {string[]} keys
 * @param {number} from
 * @param {boolean} [back]
 */
export function noteAfter(keys, from, back = false) {
  const notes = keys.flatMap((key, index) =>
    /^(finding|comment)\|/.test(key) ? [index] : [],
  );
  if (notes.length === 0) return null;
  const next = back
    ? notes.filter((index) => index < from).at(-1)
    : notes.find((index) => index > from);
  return next ?? (back ? notes[notes.length - 1] : notes[0]);
}

/**
 * Where a finding is: `src/a.rs:12`, or `src/a.rs:12 to 15` for a range.
 * @param {Finding} finding
 */
function placeOf(finding) {
  const end =
    typeof finding.end_line === "number" && finding.end_line > finding.line
      ? ` to ${finding.end_line}`
      : "";
  return `${finding.file}:${finding.line}${end}`;
}

/**
 * Everything heelr holds about one finding, as labelled paragraphs for the detail pane:
 * the finding, its failure scenario, each verifier's answer, and then its thread in the
 * order it was said. That's each of the worker's replies, your mark under the latest, and
 * each follow-up of yours. Your mark on a finding the worker hasn't answered comes before
 * your follow-ups. Empty when the diff has no such finding.
 * @param {ReviewDiff} diff
 * @param {string | null} id
 * @returns {{ label: string, text: string, colour?: string }[]}
 */
export function detail(diff, id) {
  const thread = threadOf(diff, id) ?? noteBefore(diff, id);
  if (!thread) return [];
  const { finding } = thread;
  const verdict = verdictOf(thread);
  /** @type {{ label: string, text: string | null, colour?: string }[]} */
  const parts = [
    {
      label: [`${finding.id} ${finding.severity}`, verdict, finding.reviewer]
        .filter(Boolean)
        .join(" · "),
      text: finding.summary,
      colour: colourOf(thread),
    },
    { label: "Where", text: placeOf(finding) },
    { label: "Fails when", text: finding.failure_scenario },
    { label: "Evidence", text: finding.evidence },
    { label: "Also at", text: (finding.instances ?? []).join(", ") },
    { label: "Stands for", text: (thread.merged ?? []).join(", ") },
  ];
  for (const vote of thread.votes ?? []) {
    const answer = !vote.real
      ? "not real"
      : vote.pre_existing
        ? "real, and there before the change"
        : "real";
    parts.push({ label: `Verifier: ${answer}`, text: vote.reason });
  }
  // The mark is on the latest answer in the thread, and on the finding with none.
  const replies = answers(diff, finding.id);
  const marked = markPart(diff, finding.id);
  if (replies.length === 0) parts.push(marked);
  parts.push(...followUpParts(diff, finding.id, 0));
  replies.forEach((reply, at) => {
    parts.push(
      ...replyParts(diff, finding.id, reply, at + 1 === replies.length),
    );
    if (at + 1 === replies.length) parts.push(marked);
    parts.push(...followUpParts(diff, finding.id, at + 1));
  });
  return saying(parts);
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
  const names = (diff.reading ?? []).map(
    // A reviewer can be named `constructor`, which every object has without owning it.
    (reviewer) =>
      `the ${Object.hasOwn(REVIEWERS, reviewer) ? REVIEWERS[reviewer] : `\`${reviewer}\` reviewer`}`,
  );
  if (names.length === 0) return "";
  const last = names.pop();
  const who =
    names.length === 0
      ? last
      : `${names.join(", ")}${names.length > 1 ? "," : ""} and ${last}`;
  return `${who} ${names.length === 0 ? "hasn't" : "haven't"} finished`;
}

/**
 * The reviewers that read a round, as a clause: "read by security, adversary, and
 * standards". Empty when none has finished, or the CLI is one from before it said.
 * @param {ReviewDiff} diff
 */
function readBy(diff) {
  const names = [...(diff.read_by ?? [])];
  if (names.length === 0) return "";
  const last = names.pop();
  const who =
    names.length === 0
      ? last
      : `${names.join(", ")}${names.length > 1 ? "," : ""} and ${last}`;
  return `read by ${who}`;
}

/**
 * What the header counts in a diff: "3 files · 4 findings". While a reviewer of the round
 * hasn't finished, the findings are the ones "so far", and it names the reviewer, so no
 * finding yet doesn't read as a round that found nothing. It counts the comments when
 * the round has some, and how many of them are still pending.
 * @param {ReviewDiff} diff
 */
export function headline(diff) {
  const count = (/** @type {number} */ n, /** @type {string} */ noun) =>
    `${n} ${noun}${n === 1 ? "" : "s"}`;
  const reading = stillReading(diff);
  const read = readBy(diff);
  return [
    count(diff.files.length, "file"),
    `${count(diff.threads.length, "finding")}${reading ? " so far" : ""}`,
    ...(read ? [read] : []),
    ...(reading ? [reading] : []),
    ...(agreedCount(diff) > 0
      ? [`${count(agreedCount(diff), "change")} waiting on your submission`]
      : []),
    ...(diff.comments?.length
      ? [
          `${count(diff.comments.length, "comment")}, ${pendingCount(diff)} pending`,
        ]
      : []),
  ].join(" · ");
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
