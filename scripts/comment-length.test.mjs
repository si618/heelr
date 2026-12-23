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
  const headers = (source) =>
    commentsIn("a.rs", source).map(({ header }) => header);

  assert.deepEqual(headers("// One\n// two\n"), [true]);
  assert.deepEqual(headers("/// One\n/// two\n"), [false]);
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

test("added passes an old comment that moved, was wrapped again, or had a word changed", () => {
  const old = comment("one two", "three four", "five six");
  const wrapped = comment("one", "two three", "four five", "six");
  const edited = comment("one two", "three four", "five seven");

  assert.deepEqual(added([old], [old]), []);
  assert.deepEqual(added([wrapped], [old]), []);
  assert.deepEqual(added([edited], [old]), []);
});

test("added measures an edit by the words the comment has after it", () => {
  const old = comment("one two three", "four five six", "seven eight");
  const cut = comment("one", "two", "three");
  const filled = comment("one two three a b c", "four five six d e f", "g h i");

  assert.deepEqual(added([cut], [old]), []);
  assert.deepEqual(added([filled], [old]), [filled]);
});

test("added fails an old comment that grew, was rewritten, or was copied", () => {
  const old = comment("one two", "three four", "five six");
  const grown = comment("one two", "three four", "five six", "seven");
  const rewritten = comment("one two", "a b", "c d");
  const copy = { ...old, line: 9 };

  assert.deepEqual(added([grown], [old]), [grown]);
  assert.deepEqual(added([rewritten], [old]), [rewritten]);
  assert.deepEqual(added([old, copy], [old]), [copy]);
});

test("added passes a file's header, and an old one with code added above it", () => {
  const source = "// one\n// two\n// three\na();\n";
  const old = commentsIn("a.js", source);

  assert.deepEqual(added(old, []), []);
  assert.deepEqual(added(commentsIn("a.js", `b();\n${source}`), old), []);
});

test("added fails a copy of a header that's still there", () => {
  const source = "// one\n// two\n// three\na();\n";
  const old = commentsIn("a.js", source);

  const long = added(commentsIn("a.js", source + source), old);

  assert.deepEqual(
    long.map(({ line }) => line),
    [5],
  );
});

test("added fails a copy of a header listed before it, whether or not the header is edited", () => {
  const prose = ["one two", "three four", "five six"];
  const header = { ...comment(...prose), header: true, path: "z.js" };
  const edited = { ...header, prose: ["one two", "three four", "five seven"] };
  const copy = { ...comment(...prose), path: "a.js" };
  const editedCopy = { ...edited, header: false, path: "a.js" };

  assert.deepEqual(added([copy, header], [header]), [copy]);
  assert.deepEqual(added([editedCopy, edited], [header]), [editedCopy]);
  assert.deepEqual(added([copy, edited], [header]), [copy]);
});

test("added passes an old comment when a new file's header is like it", () => {
  const old = { ...comment("one two", "three four", "five six"), path: "z.js" };
  const edited = { ...old, prose: ["one two", "three four", "five seven"] };
  const oldHeader = { ...old, header: true };
  const header = { ...oldHeader, path: "a.js" };

  assert.deepEqual(added([header, old], [old]), []);
  assert.deepEqual(added([header, edited], [old]), []);
  assert.deepEqual(added([header, old], [oldHeader]), []);
});

test("added matches an unchanged comment before an edited one that's like it", () => {
  const kept = comment("one two", "three four", "five six", "seven eight");
  const old = comment("one two", "three four", "nine ten");
  const edited = comment("one two", "three four", "nine eleven");

  assert.deepEqual(added([edited, kept], [kept, old]), []);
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

test("the program fails a long comment, whether it's committed or in a new file", (t) => {
  const { write, commit, run } = repository(t);
  write("a.rs", `${LONG}// four\n`);
  commit();
  write("b.js", `a();${LONG}`);
  write("justfile", LONG.replaceAll("//", "#"));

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
