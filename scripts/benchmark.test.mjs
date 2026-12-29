import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import {
  existsSync,
  mkdirSync,
  mkdtempSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { delimiter, join } from "node:path";
import { test } from "node:test";
import { setTimeout as sleep } from "node:timers/promises";
import { fileURLToPath } from "node:url";

import {
  builtProgram,
  checkHyperfine,
  cleanEnvironment,
  countPrograms,
  findTools,
  idleMilliseconds,
  isOwnCore,
  Lab,
  labEnvironment,
  pairUp,
  report,
  run,
  ticksOf,
  verdict,
} from "./benchmark.mjs";

const script = fileURLToPath(new URL("./benchmark.mjs", import.meta.url));

/** Skips a test on Windows, where the benchmark never runs. @param {string} why */
const notOnWindows = (why) => ({ skip: process.platform === "win32" && why });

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

test("countPrograms counts a program that a wrapper runs in its place once", () => {
  const trace = [
    started(2, "/opt/wrapper/hc", ["/opt/wrapper/hc", "ls"]),
    started(2, "/usr/bin/hc", ["/usr/bin/hc", "ls"]),
    started(3, "/opt/wrapper/hc", ["/opt/wrapper/hc", "get"]),
    started(3, "/usr/bin/hc", ["/usr/bin/hc", "get"]),
  ].join("\n");

  assert.equal(countPrograms(trace).hc, 2);
});

test("countPrograms counts a program that a wrapper's child runs once", () => {
  const trace = [
    started(1, "/opt/wrapper/git", ["git", "diff"]),
    "1 vfork( <unfinished ...>",
    "2 clone3({flags=CLONE_THREAD} => {parent_tid=[3]}, 88) = 3",
    "3 clone(child_stack=NULL, flags=SIGCHLD) = 4",
    "4 fork() = 5",
    started(5, "/usr/bin/git", ["git", "diff"]),
    "1 <... vfork resumed>) = 2",
    started(6, "/usr/bin/git", ["git", "diff"]),
  ].join("\n");

  assert.equal(countPrograms(trace).git, 2);
});

test("countPrograms counts programs whose starts interrupt each other", () => {
  const cut = (pid, command) =>
    `${pid} execve("/usr/bin/git", ["git", "${command}"], 0x7ffd /* 9 vars */ <unfinished ...>`;
  const trace = [
    '2 chdir("/work/r1" <unfinished ...>',
    '3 chdir("/work/r1") = 0',
    "2 <... chdir resumed>) = 0",
    cut(2, "diff"),
    cut(3, "diff"),
    cut(4, "log"),
    "3 <... execve resumed>)           = 0",
    "4 <... execve resumed>)           = -1 ENOENT (No such file or directory)",
    "2 <... execve resumed>)           = 0",
  ].join("\n");

  const counted = countPrograms(trace);

  assert.deepEqual(counted, { git: 2, hc: 0, repeated: { "git diff": 1 } });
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
  assert.match(text, /^- `heelr status --json`: 1 × hc ls$/m);
});

/** A folder of the test's own, which goes when the test ends. */
function folderFor(t) {
  const folder = mkdtempSync(join(tmpdir(), "heelr-bench-test-"));
  t.after(() => rmSync(folder, { recursive: true }));
  return folder;
}

test(
  "findTools gives the first of each on PATH that can run",
  notOnWindows("it has no mode bits"),
  (t) => {
    const [first, second] = [folderFor(t), folderFor(t)];
    writeFileSync(join(first, "strace"), "", { mode: 0o644 });
    writeFileSync(join(second, "strace"), "", { mode: 0o755 });

    const found = findTools([first, second].join(delimiter), { strace: "" });

    assert.deepEqual(found, { strace: join(second, "strace") });
  },
);

test("findTools names every missing tool and how to install it", (t) => {
  const tools = { strace: "use your packages", hyperfine: "run just" };

  assert.throws(() => findTools(folderFor(t), tools), {
    message:
      "strace isn't on PATH: use your packages\nhyperfine isn't on PATH: run just",
  });
});

test("checkHyperfine refuses a release whose results have no summary", () => {
  checkHyperfine("hyperfine 2.0.0\n");
  checkHyperfine("hyperfine 10.1.0\n");

  assert.throws(() => checkHyperfine("hyperfine 1.20.0\n"), {
    message:
      "it needs hyperfine 2 or later, and found hyperfine 1.20.0: run `just install-hyperfine`",
  });
  assert.throws(() => checkHyperfine("something else"), /found something else/);
});

test("Lab leaves no folder when the build's checkout lacks one it copies", async (t) => {
  const folder = folderFor(t);
  mkdirSync(join(folder, "templates"));

  const lab = new Lab({ folder, heelr: join(folder, "heelr"), commit: "" });

  assert.ok(existsSync(lab.root));
  await assert.rejects(lab.start(), /ENOENT.*playbooks/);
  await lab.end();
  assert.ok(!existsSync(lab.root));
});

test("cleanEnvironment drops what names the caller's core, repository, or state", () => {
  const inherited = {
    HC_SOCKET: "/real.sock",
    GIT_DIR: "/real/.git",
    HEELR_HC: "/real/hc",
    REAVR_STATE: "/real/reavr",
    HOME: "/home/ada",
    DIGIT_COUNT: "3",
  };

  assert.deepEqual(cleanEnvironment(inherited), {
    HOME: "/home/ada",
    DIGIT_COUNT: "3",
  });
});

test(
  "labEnvironment keeps everything in the lab, whatever the caller has",
  notOnWindows("the paths are Linux's"),
  () => {
    const inherited = {
      HC_SOCKET: "/real.sock",
      HC_SESSION: "real",
      HEELR_STATE: "/real/heelr",
      GIT_CONFIG_GLOBAL: "/real/gitconfig",
      XDG_STATE_HOME: "/real/state",
      PATH: "/usr/bin",
    };

    const env = labEnvironment(inherited, "/tmp/lab-1", "/new/release");

    assert.deepEqual(env, {
      HC_SESSION: "lab-1",
      XDG_CONFIG_HOME: "/tmp/lab-1/config",
      XDG_STATE_HOME: "/tmp/lab-1/state",
      HEELR_STATE: "/tmp/lab-1/heelr",
      HEELR_CONFIG: "/tmp/lab-1/heelr-config",
      HERDR_APP_HOME: "/tmp/lab-1/app",
      GIT_CONFIG_GLOBAL: "/tmp/lab-1/gitconfig",
      GIT_CONFIG_NOSYSTEM: "1",
      PATH: `/new/release${delimiter}/usr/bin`,
    });
  },
);

test("isOwnCore refuses a core with another session or another state folder", () => {
  const env = { HC_SESSION: "lab-1", XDG_STATE_HOME: "/tmp/lab-1/state" };
  const environ = (session, state) =>
    `HOME=/home/ada\0HC_SESSION=${session}\0XDG_STATE_HOME=${state}\0`;

  assert.equal(isOwnCore(environ("lab-1", "/tmp/lab-1/state"), env), true);
  assert.equal(isOwnCore(environ("lab-12", "/tmp/lab-1/state"), env), false);
  assert.equal(isOwnCore(environ("lab-1", "/home/ada/state"), env), false);
  assert.equal(isOwnCore("HOME=/home/ada\0", env), false);
});

test("builtProgram gives the heelr that cargo names, not the library or another program", () => {
  const artifact = (name, executable) =>
    JSON.stringify({
      reason: "compiler-artifact",
      target: { name },
      executable,
    });
  const messages = [
    artifact("heelr", null),
    artifact("heelr-fake-agent", "/elsewhere/heelr-fake-agent"),
    artifact("heelr", "/elsewhere/triple/release/heelr"),
    JSON.stringify({ reason: "build-finished", success: true }),
    "",
  ].join("\n");

  assert.equal(builtProgram(messages), "/elsewhere/triple/release/heelr");
  assert.throws(() => builtProgram(""), /cargo named no heelr/);
});

test("run gives what a program printed, and what it complained of when it fails", async () => {
  const env = process.env;

  assert.equal(await run("sh", ["-c", "echo $0", "one"], { env }), "one\n");
  await assert.rejects(
    run("sh", ["-c", "echo no core >&2; exit 3"], { env }),
    /failed: no core/,
  );
});

test(
  "run ends what a program started when it's stopped, and starts nothing after",
  notOnWindows("it has no process groups"),
  async (t) => {
    const started = join(folderFor(t), "started");
    const stopping = new AbortController();
    const options = { env: process.env, signal: stopping.signal };
    const forks = 'sleep 8 & touch "$0"; wait';

    const running = run("sh", ["-c", forks, started], options);
    while (!existsSync(started)) await sleep(10);
    const stoppedAt = Date.now();
    stopping.abort(new Error("stopped by SIGHUP"));

    await assert.rejects(running, /stopped by SIGHUP/);
    // The sleep holds the output open, so a run that ends the shell alone waits 8 seconds.
    assert.ok(Date.now() - stoppedAt < 4000, "the sleep outlived its shell");
    assert.throws(() => run("true", [], options), /stopped by SIGHUP/);
  },
);

test("idleMilliseconds turns ticks into milliseconds", () => {
  assert.equal(idleMilliseconds(100, 103, 100), 30);
  assert.equal(idleMilliseconds(100, 103, 250), 12);
});

test("pairUp gives each build its own counts and medians", () => {
  const [before, after] = [{ git: 25 }, { git: 6 }];

  const paired = pairUp([before, after], [10, 1, 11, 2, 12, 3]);

  assert.deepEqual(paired, {
    old: { programs: before, medians: [10, 11, 12] },
    new: { programs: after, medians: [1, 2, 3] },
    verdict: "faster",
  });
});

const refused = process.platform !== "linux" && "the script refuses to run";
test(
  "a relative checkout is in its caller's folder",
  { skip: refused },
  (t) => {
    const [caller, elsewhere] = [join(folderFor(t), "my work"), folderFor(t)];
    mkdirSync(caller);
    const tool = "#!/bin/sh\necho hyperfine 2.0.0\n";
    for (const name of ["git", "hc", "cargo", "strace", "hyperfine"])
      writeFileSync(join(caller, name), tool, { mode: 0o755 });
    const said = (checkout) =>
      spawnSync(process.execPath, [script, checkout, checkout, caller], {
        env: { PATH: caller },
      }).stderr.toString();

    assert.ok(said("../old").includes(`'${join(caller, "..", "old")}'`));
    assert.ok(said(join(elsewhere, "old")).includes(`'${elsewhere}/old'`));
  },
);
