// `just size`: counts the lines a branch adds, as code, as tests, and as lines moved
// unchanged. docs/testing.md: The size of a change says what counts.

import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";
import { stripVTControlCharacters } from "node:util";

/** The files that count: Rust and JavaScript, apart from the copy of Prism. */
const COUNTED = [
  "*.rs",
  "*.js",
  "*.mjs",
  ":(exclude)mods/heelr-review/prism.js",
];

/** A file that holds tests alone. */
const TESTS = /(?:^|\/)(?:tests\/.*|tests\.rs|fixture\.rs|[^/]+\.test\.m?js)$/;

/** Where a Rust file's own tests start. `mod tests;` names another file, so it's no match. */
const INLINE_TESTS = /^#\[cfg\(test\)\]\s+(?:#\[.*\]\s+)*mod tests \{/m;

/** How git starts a new line and a moved one, with the colours `diffOf` sets. */
const NEW = "\x1b[32m+";
const MOVED = "\x1b[36m+";

/**
 * The first line of a file that's a test, or Infinity when none is.
 * @param {string} path
 * @param {string} text
 */
export function testsStart(path, text) {
  if (TESTS.test(path)) return 1;
  const at = path.endsWith(".rs") ? text.search(INLINE_TESTS) : -1;
  return at === -1 ? Infinity : text.slice(0, at).split("\n").length;
}

/**
 * Counts the added lines of a diff that git coloured for `diffOf`.
 * @param {string} diff
 * @param {(path: string) => string} read gives a file's text after the change
 */
function countDiff(diff, read) {
  const size = { code: 0, tests: 0, moved: 0 };
  let line = 0;
  let start = Infinity;
  for (const row of diff.split("\n")) {
    if (row.startsWith(NEW) || row.startsWith(MOVED)) {
      if (row.startsWith(MOVED)) size.moved += 1;
      else if (line >= start) size.tests += 1;
      else size.code += 1;
      line += 1;
      continue;
    }
    const plain = stripVTControlCharacters(row);
    const path = /^\+\+\+ b\/(.*?)\t?$/.exec(plain)?.[1];
    if (path) start = testsStart(path, read(path));
    const hunk = /^@@ -\S+ \+(\d+)/.exec(plain);
    if (hunk) line = Number(hunk[1]);
  }
  return size;
}

/** Runs git, and returns what it prints. @param {string[]} args */
function git(...args) {
  return execFileSync("git", args, {
    encoding: "utf8",
    maxBuffer: 1 << 30,
    stdio: ["ignore", "pipe", "pipe"],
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

/** The coloured diff between two commits, or from one to the working tree. @param {string[]} commits */
function diffOf(...commits) {
  return git(
    ...["-c", "color.diff.new=green", "-c", "color.diff.newMoved=cyan"],
    // A file's header would otherwise read as a line in the user's own colour for it.
    ...["-c", "color.diff.meta=normal", "-c", "core.quotePath=false"],
    ...["diff", "--color=always", "--no-ext-diff", "--no-textconv"],
    ...["--color-moved=blocks", "--color-moved-ws=allow-indentation-change"],
    // Without renames, a renamed file's lines are moved lines too.
    ...["--no-renames", "--unified=0", "--inter-hunk-context=0"],
    ...["--src-prefix=a/", "--dst-prefix=b/", ...commits, "--", ...COUNTED],
  );
}

/**
 * Prints the size of the change, and returns the exit code.
 * @param {string[]} args the branch to compare with, and a commit to count in place of the working tree
 */
export function main(args) {
  if (args.length > 2 || args.some((arg) => arg.startsWith("-"))) {
    console.error("usage: size.mjs [<base> [<commit>]]");
    return 2;
  }
  const [base, commit] = args;
  const onDisk = (/** @type {string} */ path) => readFileSync(path, "utf8");
  try {
    process.chdir(git("rev-parse", "--show-toplevel").trim());
    // Both, because a local main can be behind the origin/main a branch started from.
    const bases = base ? [base] : ["main", "origin/main"].filter(hasCommit);
    if (bases.length === 0) throw new Error("no main or origin/main here");
    const from = git("merge-base", commit ?? "HEAD", ...bases).trim();
    let size;
    if (commit) {
      const inCommit = (/** @type {string} */ path) =>
        git("show", `${commit}:${path}`);
      size = countDiff(diffOf(from, commit), inCommit);
    } else {
      size = countDiff(diffOf(from), onDisk);
      const others = ["ls-files", "--others", "--exclude-standard", "-z"];
      const added = git(...others, "--", ...COUNTED).split("\0");
      for (const path of added.filter(Boolean)) {
        const text = onDisk(path);
        const lines =
          text.split("\n").length - (/(?:^|\n)$/.test(text) ? 1 : 0);
        const code = Math.min(lines, testsStart(path, text) - 1);
        size.code += code;
        size.tests += lines - code;
      }
      if (git("status", "--porcelain", "--", ...COUNTED) !== "")
        console.log("This counts uncommitted work.");
      if (added.length > 1)
        console.log("A line moved to a file git doesn't track counts as new.");
    }
    console.log(`Lines added since ${from.slice(0, 7)}:`);
    console.log(`code   ${size.code}\ntests  ${size.tests}`);
    console.log(
      `moved  ${size.moved}, unchanged, and in neither of the others`,
    );
    return 0;
  } catch (error) {
    console.error(`size: can't count the change: ${error.message}`);
    return 2;
  }
}

if (import.meta.main) process.exitCode = main(process.argv.slice(2));
