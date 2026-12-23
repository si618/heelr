// `just comments`: fails when a comment the branch adds or rewrites has over two lines of
// prose. docs/testing.md: The comment check says what counts.

import { execFileSync } from "node:child_process";
import { existsSync, readFileSync } from "node:fs";

import { Linter } from "eslint";

/** The most lines of prose a comment can have. */
export const LIMIT = 2;

/** The files whose comments are read, apart from the copy of Prism. */
const READ = /\.(?:rs|js|mjs)$|(?:^|\/)justfile$|^\.github\/.*\.ya?ml$/;
const PRISM = "mods/heelr-review/prism.js";

/** Rust's line comments, and what could hold a `//` that isn't one: strings, characters, and block comments. */
const RUST =
  /\/\/[^\n]*|\/\*[^]*?\*\/|r(#*)"[^]*?"\1|"(?:\\[^]|[^"\\])*"|'(?:\\(?:'|[^']+)|[^\\'])'/g;

/** A line for a tool: a directive, a link's address, or code that's commented out. */
const NOT_PROSE =
  /^(?:cspell:|eslint-|prettier-ignore|zizmor:|@ts-|\[[^\]]+\]: )|[;{}]$/;

/**
 * @typedef {{ line: number, kind: string, prose: string[], header?: boolean }} Comment
 * `line` is where it starts, `kind` is what opens it, `prose` is its lines that count, and
 * `header` is whether it describes the whole file from the first line
 */

/**
 * The lines of a comment that count: not a tag and what follows it, a Rust section, or code.
 * @param {string} kind
 * @param {string[]} lines without the comment's own marks
 */
export function proseOf(kind, lines) {
  const prose = [];
  let fenced = false;
  let section = false;
  for (const line of lines) {
    const text = line.trim();
    if (kind === "/**" && /^@\w/.test(text)) break;
    if (/^(?:```|~~~)/.test(text)) {
      fenced = !fenced;
      continue;
    }
    if (fenced) continue;
    if (kind === "///" && /^#+ /.test(text)) section = true;
    // Four spaces past the mark's own one are Markdown's code block.
    const code = /^ {5}/.test(line) && !/^(?:[-*]|\d+\.) /.test(text);
    if (section || code || NOT_PROSE.test(text)) continue;
    if (/\p{L}/u.test(text)) prose.push(text);
  }
  return prose;
}

/**
 * Each comment on lines of its own in a source, apart from Rust's `//!`. One on the first
 * line is the file's header, unless it's a `///` or a `/**`.
 * @param {string} path
 * @param {string} text
 * @returns {Comment[]}
 */
export function commentsIn(path, text) {
  /** @type {{ line: number, column: number, kind: string, lines: string[] }[]} */
  const found = [];
  const add = (/** @type {number} */ start, /** @type {string} */ comment) => {
    const before = text.slice(0, start).split("\n");
    const column = before[before.length - 1].length;
    if (before[before.length - 1].trim() !== "") return;
    const line = before.length;
    const kind = /^(?:\/\*\*?|\/\/[/!]?|#)/.exec(comment)[0];
    if (kind.startsWith("/*")) {
      const [first, ...rest] = comment.slice(kind.length, -2).split("\n");
      const bare = rest.filter((row) => /^\s*[^\s*]/.test(row));
      const least = Math.min(...bare.map((row) => row.search(/\S/)));
      // A line with no `*` keeps its indent past the least one, after the space a mark has.
      const lines = [
        first.trimStart(),
        ...rest.map((row) =>
          bare.includes(row)
            ? ` ${row.slice(least)}`
            : row.replace(/^\s*\*?/, ""),
        ),
      ];
      found.push({ line, column, kind, lines });
      return;
    }
    const last = found[found.length - 1];
    const follows =
      last?.kind === kind &&
      last.column === column &&
      last.line + last.lines.length === line;
    const row = comment.slice(kind.length);
    if (follows) last.lines.push(row);
    else found.push({ line, column, kind, lines: [row] });
  };
  if (path.endsWith(".rs")) {
    for (const match of text.matchAll(RUST))
      if (/^\/[/*]/.test(match[0])) add(match.index, match[0]);
  } else if (/\.m?js$/.test(path)) {
    const linter = new Linter();
    linter.verify(text, { linterOptions: { noInlineConfig: true } });
    // ESLint reads no comments from a file that doesn't parse, and `eslint` fails on it.
    for (const { range } of linter.getSourceCode()?.getAllComments() ?? [])
      add(range[0], text.slice(...range));
  } else {
    let start = 0;
    for (const row of text.split("\n")) {
      const mark = row.search(/\S/);
      if (row[mark] === "#" && row[mark + 1] !== "!")
        add(start + mark, row.slice(mark));
      start += row.length + 1;
    }
  }
  return found
    .filter(({ kind }) => kind !== "//!")
    .map(({ line, kind, lines }) => ({
      line,
      kind,
      prose: proseOf(kind, lines),
      header: line === 1 && kind !== "///" && kind !== "/**",
    }));
}

/** The words of a comment. @param {Comment} comment */
const wordsOf = ({ prose }) => prose.join(" ").split(/\s+/);

/**
 * Whether a comment reads as an edit of an old one: it has no more lines, and at least half
 * of its words now were in the old one.
 * @param {Comment} now
 * @param {Comment} old
 */
function isEditOf(now, old) {
  const left = wordsOf(old);
  const words = wordsOf(now);
  if (now.prose.length > old.prose.length) return false;
  const kept = words.filter((word) => {
    const at = left.indexOf(word);
    if (at !== -1) left.splice(at, 1);
    return at !== -1;
  });
  return kept.length * 2 >= words.length;
}

/**
 * The long comments, apart from a file's header, that have the words of no comment in the
 * base and read as an edit of no long one. A miss costs less than a false alarm.
 * @template {Comment} T
 * @param {T[]} now
 * @param {Comment[]} base every comment in the base
 * @param {Comment[]} [edited] the base's comments in the files the branch changed
 * @returns {T[]}
 */
export function added(now, base, edited = base) {
  const isLong = (/** @type {Comment} */ { prose }) => prose.length > LIMIT;
  const text = (/** @type {Comment} */ comment) => wordsOf(comment).join(" ");
  const old = new Set(base.map(text));
  const long = edited.filter(isLong);
  return now.filter(
    (comment) =>
      isLong(comment) &&
      !comment.header &&
      !old.has(text(comment)) &&
      !long.some((one) => isEditOf(comment, one)),
  );
}

/** Runs git, and returns what it prints. @param {string[]} args */
function git(...args) {
  return execFileSync("git", args, {
    encoding: "utf8",
    maxBuffer: 1 << 30,
    stdio: ["ignore", "pipe", "pipe"],
  });
}

/** The paths git prints with -z whose comments are read. @param {string[]} args */
function paths(...args) {
  return git(...args)
    .split("\0")
    .filter((path) => READ.test(path) && path !== PRISM);
}

/**
 * The text of each path in a commit, from one run of git.
 * @param {string} commit
 * @param {string[]} paths
 */
function textsAt(commit, paths) {
  const output = execFileSync("git", ["cat-file", "--batch"], {
    input: paths.map((path) => `${commit}:${path}\n`).join(""),
    maxBuffer: 1 << 30,
  });
  let at = 0;
  return paths.map((path) => {
    // `<id> blob <size>`, a new line, the file, and a new line.
    const start = output.indexOf("\n", at) + 1;
    const size = Number(output.toString("utf8", at, start).split(" ")[2]);
    at = start + size + 1;
    return { path, text: output.toString("utf8", start, start + size) };
  });
}

/** Whether a revision names a commit here. @param {string} rev */
function hasCommit(rev) {
  try {
    git("rev-parse", "--verify", "--quiet", `${rev}^{commit}`);
    return true;
  } catch {
    return false;
  }
}

/**
 * Runs the check, prints each long comment, and returns the exit code.
 * @param {string[]} args `--all` lists every long comment, old ones too, and passes
 */
export function main(args) {
  const all = args[0] === "--all";
  if (args.length > (all ? 1 : 0)) {
    console.error("usage: comment-length.mjs [--all]");
    return 2;
  }
  const read = (/** @type {string} */ path, /** @type {string} */ source) =>
    commentsIn(path, source).map((comment) => ({ ...comment, path }));
  let changed;
  let base = [];
  let edited = [];
  try {
    if (all) changed = paths("ls-files", "-z");
    else {
      // Both, because a local main can be behind the origin/main a branch started from.
      const mains = ["main", "origin/main"].filter(hasCommit);
      if (mains.length === 0) throw new Error("no main or origin/main here");
      const from = git("merge-base", "HEAD", ...mains).trim();
      const diff = ["diff", "--name-only", "--no-renames", "-z"];
      const before = new Set(paths(...diff, "--diff-filter=a", from));
      const tree = paths("ls-tree", "-r", "--name-only", "-z", from);
      base = textsAt(from, tree).flatMap(({ path, text }) => read(path, text));
      edited = base.filter(({ path }) => before.has(path));
      changed = [
        ...paths(...diff, from),
        ...paths("ls-files", "--others", "--exclude-standard", "-z"),
      ];
    }
  } catch (error) {
    console.error(`comments: can't tell what's new: ${error.message}`);
    return 2;
  }
  const now = [...new Set(changed)]
    .filter((path) => existsSync(path))
    .flatMap((path) => read(path, readFileSync(path, "utf8")));
  const long = added(now, base, edited);
  for (const { path, line, kind, prose } of long)
    console.log(
      `${path}:${line}: a ${kind} comment has ${prose.length} lines of prose, over the limit of ${LIMIT}`,
    );
  if (all) return 0;
  if (long.length === 0) {
    console.log("comments: the branch adds no comment over the limit");
    return 0;
  }
  console.log(
    "comments: say what the line can't in one or two lines, and put the rest in the commit message or a docs/ file. AGENTS.md: Comments has the rule.",
  );
  return 1;
}

if (import.meta.main) process.exitCode = main(process.argv.slice(2));
