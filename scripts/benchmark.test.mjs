import assert from "node:assert/strict";
import { test } from "node:test";

import { countPrograms, report, ticksOf, verdict } from "./benchmark.mjs";

/** One traced start of a program, as `strace -f` writes it. */
function started(pid, path, args, result = "0") {
  const listed = args.map((arg) => `"${arg}"`).join(", ");
  return `${pid} execve("${path}", [${listed}], 0x7ffc /* 21 vars */) = ${result}`;
}

test("countPrograms counts each git and hc that started", () => {
  const trace = [
    started(1, "/build/heelr", ["heelr", "status"]),
    started(2, "/home/ada/bin/hc", ["/home/ada/bin/hc", "ls"]),
    started(3, "/usr/bin/git", ["git", "diff"]),
    started(4, "/usr/bin/git", ["git", "write-tree"]),
  ].join("\n");

  const { git, hc } = countPrograms(trace);

  assert.deepEqual({ git, hc }, { git: 2, hc: 1 });
});

test("countPrograms leaves out a start that failed", () => {
  const trace = [
    started(2, "/opt/bin/git", ["git", "diff"], "-1 ENOENT (No such file)"),
    started(2, "/usr/bin/git", ["git", "diff"]),
  ].join("\n");

  assert.equal(countPrograms(trace).git, 1);
});

test("countPrograms leaves out the git that a wrapper starts", () => {
  const trace = [
    started(2, "/opt/wrapper/git", ["git", "diff"]),
    started(3, "/usr/bin/git", ["/usr/bin/git", "diff"]),
  ].join("\n");

  assert.equal(countPrograms(trace).git, 1);
});

test("countPrograms calls a command repeated only in the same folder", () => {
  const inFolder = (pid, folder) => [
    `${pid} chdir("${folder}")  = 0`,
    started(pid, "/usr/bin/git", ["git", "rev-parse", "HEAD"]),
  ];
  const trace = [
    ...inFolder(2, "/work/r1"),
    ...inFolder(3, "/work/r1"),
    ...inFolder(4, "/work/r2"),
  ].join("\n");

  assert.deepEqual(countPrograms(trace).repeated, { "git rev-parse HEAD": 1 });
});

test("verdict calls a build slower only when none of its medians overlaps", () => {
  assert.equal(verdict([10, 11, 12], [13, 14, 15]), "slower");
  assert.equal(verdict([13, 14, 15], [10, 11, 12]), "faster");
  assert.equal(verdict([10, 11, 13], [12, 14, 15]), "no difference");
  assert.equal(verdict([10, 11, 12], [12, 14, 15]), "no difference");
});

test("ticksOf adds a process's time to its children's, whatever its name holds", () => {
  const before = "S 1 2 3 4 5 6 7 8 9 10";
  const stat = `42 (a) b (c) ${before} 100 20 3 4 20 0 1`;

  assert.equal(ticksOf(stat), 127);
});

test("report gives each build's counts, its middle time, and the verdict", () => {
  const programs = (hc) => ({
    git: 25,
    hc,
    repeated: { "git diff": 5, "hc ls": 1 },
  });
  const results = {
    commits: { old: "aaa1111", new: "bbb2222" },
    machine: { processor: "4 × Example" },
    warnings: ["git is a script"],
    calls: [
      {
        ...{ state: "busy", call: "status --json", verdict: "slower" },
        old: { programs: programs(25), medians: [0.012, 0.01, 0.011] },
        new: { programs: programs(48), medians: [0.021, 0.022, 0.02] },
      },
    ],
    watcher: { idle_milliseconds: 30, empty_kib: 8000, busy_kib: 9000 },
  };

  const text = report(results);

  assert.match(text, /^Old aaa1111, new bbb2222, on 4 × Example\.$/m);
  assert.match(text, /^Warning: git is a script$/m);
  assert.match(
    text,
    /^\| busy \| `heelr status --json` \| 25 to 25 \| 25 to 48 \| 11\.0 \(10\.0 to 12\.0\) \| 21\.0 \(20\.0 to 22\.0\) \| slower \|$/m,
  );
  assert.match(text, /^- `heelr status --json`: 5 × git diff$/m);
  assert.doesNotMatch(text, /hc ls/);
});
