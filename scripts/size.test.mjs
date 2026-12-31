import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";

import { testsStart } from "./size.mjs";

test("testsStart counts a whole file of tests, by its name or its folder", () => {
  const rust = ["tests.rs", "a/fixture.rs", "a/tests/b.rs", "tests/it/a.rs"];
  const scripts = ["mods/contoso/logic.test.js", "scripts/size.test.mjs"];

  for (const path of [...rust, ...scripts])
    assert.equal(testsStart(path, "a\n"), 1, path);
});

test("testsStart finds no test in the fake agent or a name that resembles one", () => {
  const files = ["crates/heelr-fake-agent/lib.rs", "contests.rs", "test.js"];

  for (const path of files) assert.equal(testsStart(path, "a\n"), Infinity);
});

test("testsStart finds a Rust file's own tests, and not the name of a file of them", () => {
  const own = "fn a() {}\n\n#[cfg(test)]\n#[allow(unused)]\nmod tests {\n}\n";
  const named = "#[cfg(test)]\nmod tests;\n\nfn a() {}\n";

  assert.equal(testsStart("a.rs", own), 3);
  assert.equal(testsStart("a.rs", own.replaceAll("\n", "\r\n")), 3);
  assert.equal(testsStart("a.rs", named), Infinity);
});

test("testsStart answers at once for a long line of attributes", () => {
  const started = performance.now();

  testsStart("a.rs", `#[cfg(test)]\n${"#[a] ".repeat(30)}`);

  assert.ok(performance.now() - started < 1000);
});

// The script as a program, in a repository of its own.

const SCRIPT = join(import.meta.dirname, "size.mjs");
const MOVED = "fn moved_with_its_words() {\n    contoso();\n    b();\n}\n";

/** A repository whose `main` has one Rust file, and a branch `work` checked out. */
function repository(t) {
  const dir = mkdtempSync(join(tmpdir(), "size-"));
  t.after(() => rmSync(dir, { recursive: true, force: true }));
  const env = {
    ...process.env,
    GIT_CONFIG_GLOBAL: join(dir, "gitconfig"),
    GIT_CONFIG_NOSYSTEM: "1",
  };
  const git = (...args) => execFileSync("git", args, { cwd: dir, env });
  for (const folder of ["crates/heelr-fake-agent", "mods/heelr-review"])
    mkdirSync(join(dir, folder), { recursive: true });
  const write = (name, text) => writeFileSync(join(dir, name), text);
  const commit = () => {
    git("add", ".");
    git("commit", "--quiet", "-m", "change");
  };
  const run = (...args) => {
    const options = { cwd: dir, env, encoding: "utf8" };
    const result = spawnSync(process.execPath, [SCRIPT, ...args], options);
    const numbers = result.stdout.match(/(?<=^(?:code|tests|moved) +)\d+/gm);
    return { ...result, numbers: numbers?.map(Number) };
  };
  git("init", "--quiet", "--initial-branch=main");
  write("gitconfig", "[user]\nname = Ada Example\nemail = ada@example.com\n");
  write("old.rs", `fn a() {}\n${MOVED}`);
  commit();
  git("checkout", "--quiet", "-b", "work");
  return { git, write, commit, run };
}

test("the program counts code and tests apart, and leaves out what's neither", (t) => {
  const { write, commit, run } = repository(t);
  const tests = "#[cfg(test)]\nmod tests {\n    // one\n}\n";
  write("old.rs", `fn a() {}\n${MOVED}fn b() {}\n${tests}`);
  write("crates/heelr-fake-agent/lib.rs", "fn c() {}\nfn d() {}\n");
  for (const path of ["a.md", "b.yaml", "c.svg", "d.css", "justfile"])
    write(path, "one\n");
  write("mods/heelr-review/prism.js", "one();\n");
  commit();

  const { numbers, stdout } = run();

  assert.deepEqual(numbers, [3, 4, 0]);
  assert.doesNotMatch(stdout, /uncommitted/);
});

test("the program counts moved lines apart, also when their indent changes", (t) => {
  const { write, commit, run } = repository(t);
  write("old.rs", "fn a() {}\n");
  write("new.rs", `mod b {\n${MOVED.replace(/^(?=.)/gm, "    ")}}\n`);
  commit();

  assert.deepEqual(run().numbers, [2, 0, 4]);
});

test("the program counts uncommitted work and new files, and says so", (t) => {
  const { write, run } = repository(t);
  write("old.rs", `fn a() {}\n${MOVED}fn b() {}\n`);

  const edited = run();
  write("new.rs", "fn c() {}\n\n#[cfg(test)]\nmod tests {\n}");
  const untracked = run();

  assert.deepEqual(edited.numbers, [1, 0, 0]);
  assert.match(edited.stdout, /counts uncommitted work/);
  assert.doesNotMatch(edited.stdout, /doesn't track/);
  assert.deepEqual(untracked.numbers, [3, 3, 0]);
  assert.match(untracked.stdout, /doesn't track/);
});

test("the program counts a named commit from its merge base, whatever is checked out", (t) => {
  const { git, write, commit, run } = repository(t);
  write("work.rs", "fn b() {}\n");
  commit();
  git("checkout", "--quiet", "main");
  write("old.rs", "");
  commit();

  assert.deepEqual(run("main", "work").numbers, [1, 0, 0]);
  assert.deepEqual(run("work", "work").numbers, [0, 0, 0]);
});

test("the program ignores the user's own colours and prefixes", (t) => {
  const { git, write, commit, run } = repository(t);
  git("config", "--global", "color.diff.meta", "cyan");
  git("config", "--global", "color.diff.new", "cyan");
  git("config", "--global", "diff.noPrefix", "true");
  write("a.test.js", "one();\n");
  commit();

  assert.deepEqual(run().numbers, [0, 1, 0]);
});

test("the program stops when there's no main, or an option it doesn't know", (t) => {
  const { git, run } = repository(t);
  git("branch", "--quiet", "-D", "main");

  const [absent, option] = [run(), run("--all")];

  assert.equal(absent.status, 2);
  assert.match(absent.stderr, /no main or origin\/main here/);
  assert.equal(option.status, 2);
  assert.match(option.stderr, /^usage: /);
});
