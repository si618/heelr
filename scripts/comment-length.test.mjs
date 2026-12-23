import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import { mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { fileURLToPath } from "node:url";

import { added, commentsIn } from "./comment-length.mjs";

/** The line, the kind, and the count of prose lines of each comment but a file's header. */
function counts(path, source) {
  return commentsIn(path, source)
    .filter(({ header }) => !header)
    .map(({ line, kind, prose }) => [line, kind, prose.length]);
}

/** A comment with these lines of prose. */
const comment = (...prose) => ({ line: 1, kind: "//", prose });

test("commentsIn counts each Rust comment apart and leaves out a module's", () => {
  const source =
    "//! One\n//! two\n//! three\n\n/// One\n/// two\n///\n/// three\nfn a() {\n    // one\n    // two\n\n    // apart\n    b(); // trailing\n}\n";

  assert.deepEqual(counts("a.rs", source), [
    [5, "///", 3],
    [10, "//", 2],
    [13, "//", 1],
  ]);
});

test("commentsIn starts a comment where the mark or the indent changes", () => {
  const source = "\n//! One\n/// two\n  /// three\n  // four\n";

  assert.deepEqual(counts("a.rs", source), [
    [3, "///", 1],
    [4, "///", 1],
    [5, "//", 1],
  ]);
});

test("commentsIn marks a licence on the first line as a header, and not an item's comment there", () => {
  const headers = (source, path = "a.rs") =>
    commentsIn(path, source).map(({ header }) => header);

  assert.deepEqual(headers("// One\n// two\n"), [true]);
  assert.deepEqual(headers("/// One\n/// two\n"), [false]);
  assert.deepEqual(headers("/** One */\na();\n", "a.js"), [false]);
});

test("commentsIn reads no comment inside a Rust string", () => {
  const source =
    'fn a() {\n    let a = r#"\n// one "quoted"\n"#;\n    let b = "\\"\n// two\n";\n    let c = (\'"\', \'\\\'\', \'\\\\\');\n    // real\n    let d: &\'static str = "";\n}\n';

  assert.deepEqual(counts("a.rs", source), [[9, "//", 1]]);
});

test("commentsIn leaves out a Rust section, an example, and a link's address", () => {
  const source =
    "\n/// One\n/// ```\n/// let a = b\n/// ```\n/// two\n///\n///     indented code\n/// [`a`]: crate::a\n///\n/// # Errors\n///\n/// When it fails\n";

  assert.deepEqual(counts("a.rs", source), [[2, "///", 2]]);
});

test("commentsIn reads JavaScript's comments and stops at a JSDoc tag", () => {
  const source =
    "// The file\n// has\n// a header\n\n/**\n * One\n * two\n * @param {string} a which\n * goes on\n */\nconst b = `\n// text\n`;\nconst c = /[\"'`]/;\n// one\n// two\n// three\n";

  assert.deepEqual(counts("a.js", source), [
    [5, "/**", 2],
    [15, "//", 3],
  ]);
});

test("commentsIn leaves out an indented example in a block comment with no stars", () => {
  const source =
    "a();\n/* One\n   two\n\n       b();\n       c()\n\n   three\n*/\n";

  assert.deepEqual(counts("a.js", source), [[2, "/*", 3]]);
});

test("commentsIn counts prose that a block comment with no stars indents", () => {
  const source = "a();\n/*\n        One\n        two\n        three\n*/\n";

  assert.deepEqual(counts("a.js", source), [[2, "/*", 3]]);
});

test("commentsIn leaves out a directive and code that's commented out", () => {
  const source = "a();\n// cspell:ignore abc\n// One\n// b();\n// ----\n";

  assert.deepEqual(counts("a.mjs", source), [[2, "//", 1]]);
});

test("commentsIn reads a justfile's and a workflow's comments, with either line ending", () => {
  const source =
    "a: b\r\n# One\r\n# two\r\n# three\r\nc: d # trailing\r\n  #!/bin/sh\r\n  # inner\r\n";

  for (const path of ["justfile", ".github/workflows/a.yml"])
    assert.deepEqual(counts(path, source), [
      [2, "#", 3],
      [7, "#", 1],
    ]);
});

test("added passes two lines and fails three", () => {
  const long = comment("one", "two", "three");

  assert.deepEqual(added([comment("one", "two"), long], []), [long]);
});

test("added passes an old comment's words, however they're wrapped or often they appear", () => {
  const old = comment("one two", "three four", "five six");
  const wrapped = comment("one", "two three", "four five", "six");

  assert.deepEqual(added([old, old, wrapped], [old]), []);
});

test("added passes each edit that adds no line and has half its words from an old comment", () => {
  const old = comment("one two three", "four five six", "seven eight");
  const edited = comment("one two three", "four five six", "seven nine");
  const cut = comment("one", "two", "three");

  assert.deepEqual(added([edited, cut, old], [old]), []);
});

test("added compares a comment with every old one", () => {
  const first = comment("a b", "c d", "e f");
  const second = comment("one two", "three four", "five six");
  const edited = comment("one two", "three four", "five seven");

  assert.deepEqual(added([second, edited], [first, second]), []);
});

test("added passes a copy from an unchanged file, and no edit of one", () => {
  const old = comment("one two", "three four", "five six");
  const edited = comment("one two", "three four", "five seven");

  assert.deepEqual(added([old, edited], [old], []), [edited]);
});

test("added fails an old comment that grew, was rewritten, or was filled with new words", () => {
  const old = comment("one two", "three four", "five six");
  const grown = comment("one two", "three four", "five six", "seven");
  const rewritten = comment("one two", "a b", "c d");
  const filled = comment("one two a b c", "three four d e", "five six f g");

  for (const long of [grown, rewritten, filled])
    assert.deepEqual(added([long], [old]), [long]);
});

test("added passes a file's header, and an old one with code added above it", () => {
  const source = "// one\n// two\n// three\na();\n";
  const old = commentsIn("a.js", source);

  assert.deepEqual(added(old, []), []);
  assert.deepEqual(added(commentsIn("a.js", `b();\n${source}`), old), []);
});

test("added fails a short comment that grew past the limit", () => {
  const grown = comment("one", "two", "three");

  assert.deepEqual(added([grown], [comment("one", "two")]), [grown]);
});

// The script as a program, in a repository of its own.

const SCRIPT = fileURLToPath(new URL("./comment-length.mjs", import.meta.url));
const LONG = "\n// one\n// two\n// three\n";

/** A repository whose `main` has one long comment, and a branch `work` checked out. */
function repository(t) {
  const dir = mkdtempSync(join(tmpdir(), "comments-"));
  t.after(() => rmSync(dir, { recursive: true, force: true }));
  const env = {
    ...process.env,
    GIT_AUTHOR_NAME: "Ada Example",
    GIT_AUTHOR_EMAIL: "ada@example.com",
    GIT_COMMITTER_NAME: "Ada Example",
    GIT_COMMITTER_EMAIL: "ada@example.com",
    GIT_CONFIG_GLOBAL: join(dir, "gitconfig"),
    GIT_CONFIG_NOSYSTEM: "1",
  };
  const git = (...args) => execFileSync("git", args, { cwd: dir, env });
  const write = (name, text) => writeFileSync(join(dir, name), text);
  const commit = () => {
    git("add", ".");
    git("commit", "--quiet", "-m", "change");
  };
  const run = (...args) =>
    spawnSync(process.execPath, [SCRIPT, ...args], {
      cwd: dir,
      env,
      encoding: "utf8",
    });
  git("init", "--quiet", "--initial-branch=main");
  write("old.rs", LONG);
  commit();
  git("checkout", "--quiet", "-b", "work");
  return { git, write, commit, run };
}

test("the program passes a branch whose long comments are all old", (t) => {
  const { git, write, commit, run } = repository(t);
  git("mv", "old.rs", "moved.rs");
  commit();
  write("moved.rs", `fn a() {}\n${LONG}`);

  const result = run();

  assert.equal(result.status, 0, result.stdout + result.stderr);
});

test("the program passes a copy from a file the branch leaves alone", (t) => {
  const { git, write, commit, run } = repository(t);
  git("checkout", "--quiet", "main");
  write("a.js", "a('é');\n// é\n");
  commit();
  git("checkout", "--quiet", "-B", "work");
  write("new.rs", `fn a() {}\n${LONG}`);

  const result = run();

  assert.equal(result.status, 0, result.stdout + result.stderr);
});

test("the program fails a long comment, whether it's committed or in a new file", (t) => {
  const { write, commit, run } = repository(t);
  const long = "\n// new one\n// new two\n// new three\n";
  write("a.rs", `${long}// new four\n`);
  commit();
  write("b.js", `a();${long}`);
  write("justfile", long.replaceAll("//", "#"));

  const result = run();

  assert.equal(result.status, 1, result.stdout + result.stderr);
  assert.match(result.stdout, /^a\.rs:2: a \/\/ comment has 4 lines of prose/m);
  assert.match(result.stdout, /^b\.js:2: a \/\/ comment has 3 lines of prose/m);
  assert.match(result.stdout, /^justfile:2: a # comment has 3 lines of prose/m);
});

test("the program compares with origin/main when there's no main, or an older one", (t) => {
  const { git, write, commit, run } = repository(t);
  write("theirs.rs", `${LONG}// four\n`);
  commit();
  git("update-ref", "refs/remotes/origin/main", "HEAD");

  const behind = run();
  git("branch", "--quiet", "-D", "main");
  const absent = run();

  assert.equal(behind.status, 0, behind.stdout + behind.stderr);
  assert.equal(absent.status, 0, absent.stdout + absent.stderr);
});

test("the program stops when there's no main to compare with", (t) => {
  const { git, run } = repository(t);
  git("branch", "--quiet", "-D", "main");

  const result = run();

  assert.equal(result.status, 2);
  assert.match(result.stderr, /no main or origin\/main here/);
});

test("the program lists every long comment with --all, and passes", (t) => {
  const { run } = repository(t);

  const result = run("--all");

  assert.equal(result.status, 0, result.stderr);
  assert.match(result.stdout, /^old\.rs:2: /);
});
