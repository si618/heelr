// `just benchmark <old> <new>`: measures what two checkouts' builds of Heelr cost to leave
// running, in a lab of its own with fake agents. docs/testing.md: Measuring performance says
// what it covers.

import { spawn } from "node:child_process";
import {
  accessSync,
  appendFileSync,
  constants as modes,
  cpSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  readdirSync,
  realpathSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { constants, cpus, tmpdir } from "node:os";
import { basename, delimiter, dirname, join, resolve } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";
import { pathToFileURL } from "node:url";

/** The workload. Changing any of these makes older results incomparable, so raise `SCHEMA` too. */
const SCHEMA = 1;
const RUNS = 5;
const REVIEWERS_A_RUN = 3;
const PAIRS = 5;
const TIMES = 15;
const RECORDS = 5000;
const IDLE_SECONDS = 60;

const SPACE = "lab";
const STATUS = ["status", "--json", "--space", SPACE];
const INBOX = ["inbox", "--all", "--json"];

/** What the app runs every 5 seconds, by the state of the space each is measured in. */
const CALLS = {
  empty: [STATUS, INBOX, ["status", "--all", "--json"]],
  busy: [
    STATUS,
    INBOX,
    ["status", "--all", "--json"],
    ["review", "diff", "--json", "--space", SPACE],
  ],
  "long logs": [STATUS, INBOX],
};

/** What each worker does: commit a change, report progress, and deliver. */
const SCENARIO = {
  steps: [
    { append: { path: "a.txt", text: "one\n" } },
    { run: ["git", "commit", "-qam", "add one"] },
    { run: ["heelr", "run", "status", "halfway", "--done", "50"] },
    { run: ["heelr", "run", "deliver", "added one"] },
  ],
};

/** The programs it runs, and how to install each. */
const TOOLS = {
  git: "install it from your system's packages",
  hc: "run `just install-hc`",
  cargo: "install Rust with rustup",
  strace: "install it from your system's packages",
  hyperfine: "run `just install-hyperfine`",
};

/** Ends the program that runs, and then the lab, when a signal asks the benchmark to stop. */
const interruption = new AbortController();

/**
 * Where `PATH` finds each tool. It throws when one is missing, before any work is done.
 * @param {string} path
 * @param {Record<string, string>} tools each tool's name, and how to install it
 */
export function findTools(path, tools) {
  const runs = (file) => {
    try {
      accessSync(file, modes.X_OK);
      return true;
    } catch {
      return false;
    }
  };
  const found = Object.keys(tools).map((name) => [
    name,
    path
      .split(delimiter)
      .map((folder) => join(folder, name))
      .find(runs),
  ]);
  const missing = found
    .filter(([, file]) => !file)
    .map(([name]) => `${name} isn't on PATH: ${tools[name]}`);
  if (missing.length > 0) throw new Error(missing.join("\n"));
  return Object.fromEntries(found);
}

/**
 * Throws when `hyperfine --version` names a release before 2, whose results have no `summary`.
 * @param {string} printed
 */
export function checkHyperfine(printed) {
  const major = /^hyperfine (\d+)\./.exec(printed)?.[1];
  if (Number(major) >= 2) return;
  throw new Error(
    `it needs hyperfine 2 or later, and found ${printed.trim()}: ${TOOLS.hyperfine}`,
  );
}

/**
 * The caller's environment, without what points `hc`, `git`, Heelr, or Reavr at the caller's
 * own core, repository, or state. `hc` uses `HC_SOCKET` ahead of `HC_SESSION`.
 * @param {Record<string, string | undefined>} inherited
 */
export function cleanEnvironment(inherited) {
  return Object.fromEntries(
    Object.entries(inherited).filter(
      ([name]) => !/^(HC|GIT|HEELR|REAVR)_/.test(name),
    ),
  );
}

/**
 * The environment of a lab in `root`, whose terminals find the programs in `programs` first.
 * @param {Record<string, string | undefined>} inherited
 * @param {string} root
 * @param {string} programs
 */
export function labEnvironment(inherited, root, programs) {
  return {
    ...cleanEnvironment(inherited),
    HC_SESSION: basename(root),
    XDG_CONFIG_HOME: join(root, "config"),
    XDG_STATE_HOME: join(root, "state"),
    HEELR_STATE: join(root, "heelr"),
    HEELR_CONFIG: join(root, "heelr-config"),
    HERDR_APP_HOME: join(root, "app"),
    GIT_CONFIG_GLOBAL: join(root, "gitconfig"),
    GIT_CONFIG_NOSYSTEM: "1",
    PATH: [programs, inherited.PATH].join(delimiter),
  };
}

/**
 * Whether a core with this `/proc/<pid>/environ` is the lab's own.
 * @param {string} environ
 * @param {Record<string, string>} env the lab's
 */
export function isOwnCore(environ, env) {
  const its = environ.split("\0");
  return ["HC_SESSION", "XDG_STATE_HOME"].every((name) =>
    its.includes(`${name}=${env[name]}`),
  );
}

/**
 * The `heelr` that cargo says it built, wherever a setting of the caller's put it.
 * @param {string} messages what `cargo build --message-format=json` printed
 */
export function builtProgram(messages) {
  const built = messages
    .split("\n")
    .filter((line) => line.startsWith("{"))
    .map((line) => JSON.parse(line))
    .find(({ target, executable }) => target?.name === "heelr" && executable);
  if (!built) throw new Error("cargo named no heelr that it built");
  return built.executable;
}

/**
 * Runs a program and gives what it printed. Stopping it stops the programs it started too,
 * because it leads a process group of its own.
 * @param {string} program @param {string[]} args
 * @param {{ cwd?: string, env: object, stderr?: "inherit", signal?: AbortSignal }} options
 * @returns {Promise<string>}
 */
export function run(program, args, { cwd, env, stderr = "pipe", signal }) {
  signal?.throwIfAborted();
  return new Promise((done, fail) => {
    const child = spawn(program, args, {
      cwd,
      env,
      detached: true,
      stdio: ["ignore", "pipe", stderr],
    });
    let printed = "";
    let complaint = "";
    child.stdout.setEncoding("utf8").on("data", (text) => (printed += text));
    child.stderr?.setEncoding("utf8").on("data", (text) => (complaint += text));
    const stop = () => {
      try {
        process.kill(-child.pid, "SIGTERM");
      } catch {
        // It has ended already.
      }
    };
    signal?.addEventListener("abort", stop, { once: true });
    child.on("error", fail);
    child.on("close", (code) => {
      signal?.removeEventListener("abort", stop);
      if (signal?.aborted) fail(signal.reason);
      else if (code === 0) done(printed);
      else fail(new Error(`${program} ${args.join(" ")} failed: ${complaint}`));
    });
  });
}

/**
 * The lines `strace -f` wrote, with each call that another process interrupted joined up.
 * @param {string} trace
 */
function wholeCalls(trace) {
  const begun = new Map();
  return trace.split("\n").flatMap((line) => {
    const cut = /^((\d+) .*?) *<unfinished \.\.\.>$/.exec(line);
    if (cut) {
      begun.set(cut[2], cut[1]);
      return [];
    }
    const rest = /^(\d+) +<\.\.\. \w+ resumed>(.*)$/.exec(line);
    return [rest ? `${begun.get(rest[1])}${rest[2]}` : line];
  });
}

/**
 * The `git` and `hc` programs a call started, from what `strace` wrote. It leaves out a `git`
 * that another `git` started, and the same for `hc`, so a wrapper on `PATH` counts once.
 * @param {string} trace
 */
export function countPrograms(trace) {
  const calls = wholeCalls(trace);
  // A child can run its program before its parent's call returns, so find every parent first.
  const parents = new Map();
  for (const line of calls) {
    const made = /^(\d+) +(?:clone3?|v?fork)\(.*\) += (\d+)$/.exec(line);
    if (made) parents.set(made[2], made[1]);
  }
  const folders = new Map();
  const seen = new Map();
  const counts = { git: 0, hc: 0 };
  const within = { git: new Set(), hc: new Set() };
  for (const line of calls) {
    const moved = /^(\d+) +chdir\("([^"]*)"\) += 0/.exec(line);
    if (moved) folders.set(moved[1], moved[2]);
    const ran = /^(\d+) +execve\("[^"]*", \["([^"]*)"(.*)\], .*\) += 0/.exec(
      line,
    );
    if (!ran) continue;
    const [, pid, program, args] = ran;
    const name = basename(program);
    if (name !== "hc" && name !== "git") continue;
    let above = pid;
    while (above && !within[name].has(above)) above = parents.get(above);
    if (above) continue;
    within[name].add(pid);
    counts[name] += 1;
    const command = `${name}${args.replaceAll(/, "([^"]*)"/g, " $1")}`;
    const key = JSON.stringify([command, folders.get(pid) ?? ""]);
    seen.set(key, (seen.get(key) ?? 0) + 1);
  }
  /** @type {Map<string, number>} */
  const repeated = new Map();
  for (const [key, times] of seen) {
    const [command] = JSON.parse(key);
    if (times > 1)
      repeated.set(command, (repeated.get(command) ?? 0) + times - 1);
  }
  return { ...counts, repeated: Object.fromEntries(repeated) };
}

/**
 * Says whether the new build is slower. The two differ only when no median of one reaches
 * the other's, so a machine that slows part-way through doesn't look like a change.
 * @param {number[]} before the old build's medians
 * @param {number[]} after the new build's
 */
export function verdict(before, after) {
  if (Math.min(...after) > Math.max(...before)) return "slower";
  if (Math.max(...after) < Math.min(...before)) return "faster";
  return "no difference";
}

/**
 * A process's own ticks and those of the programs it started that have ended, from its
 * `/proc/<pid>/stat`. Its name is in brackets and can hold a space or a bracket.
 * @param {string} stat
 */
export function ticksOf(stat) {
  const fields = stat
    .slice(stat.lastIndexOf(")") + 2)
    .trim()
    .split(" ");
  return fields.slice(11, 15).reduce((sum, field) => sum + Number(field), 0);
}

/**
 * Processor time in milliseconds between two readings of a process's ticks.
 * @param {number} before @param {number} after
 * @param {number} rate ticks a second, from `getconf CLK_TCK`
 */
export function idleMilliseconds(before, after, rate) {
  return ((after - before) * 1000) / rate;
}

/**
 * Gives each build its own counts and medians. hyperfine timed the builds in turn, the old first.
 * @template T
 * @param {T[]} programs the old build's counts, then the new build's
 * @param {number[]} medians
 */
export function pairUp(programs, medians) {
  const [old, now] = [0, 1].map((build) => ({
    programs: programs[build],
    medians: medians.filter((_, place) => place % 2 === build),
  }));
  return { old, new: now, verdict: verdict(old.medians, now.medians) };
}

/** @param {number[]} values */
function middle(values) {
  return [...values].sort((a, b) => a - b)[Math.floor(values.length / 2)];
}

/** @param {number} seconds */
function milliseconds(seconds) {
  return (seconds * 1000).toFixed(1);
}

/** The results as Markdown, which the skill's report starts from. */
export function report(results) {
  const { commits, machine, calls, watcher } = results;
  const lines = [
    `Old ${commits.old}, new ${commits.new}, on ${machine.processor}.`,
    ...results.warnings.map((warning) => `Warning: ${warning}`),
    "",
    "| Space | Call | `git` | `hc` | Old, ms | New, ms | New build's time |",
    "| --- | --- | --- | --- | --- | --- | --- |",
  ];
  for (const { state, call, old, new: now, verdict: said } of calls) {
    const count = (name) =>
      old.programs
        ? `${old.programs[name]} to ${now.programs[name]}`
        : "not counted";
    const time = ({ medians }) =>
      `${milliseconds(middle(medians))} (${milliseconds(Math.min(...medians))} to ${milliseconds(Math.max(...medians))})`;
    lines.push(
      `| ${state} | \`heelr ${call}\` | ${count("git")} | ${count("hc")} | ${time(old)} | ${time(now)} | ${said} |`,
    );
  }
  lines.push(
    "",
    "Commands the new build ran again in the same folder, in the busy space:",
    "",
  );
  const again = calls.flatMap(({ state, call, new: now }) =>
    Object.entries(now.programs?.repeated ?? {})
      .filter(() => state === "busy")
      .map(([command, times]) => `- \`heelr ${call}\`: ${times} × ${command}`),
  );
  lines.push(...(again.length > 0 ? again : ["- None"]));
  lines.push(
    "",
    `The new build's watcher used ${watcher.idle_milliseconds} ms of processor time in ${IDLE_SECONDS} idle seconds. Its memory was ${watcher.empty_kib} KiB in the empty space and ${watcher.busy_kib} KiB in the busy one.`,
  );
  return `${lines.join("\n")}\n`;
}

/** @param {string} checkout */
async function built(checkout) {
  const cwd = realpathSync(resolve(checkout));
  const env = cleanEnvironment(process.env);
  const { signal } = interruption;
  // Cargo does nothing when the build is up to date, so this ties each binary to its commit.
  const messages = await run(
    "cargo",
    [
      ...["build", "--release", "--locked", "--workspace", "--quiet"],
      ...["--target-dir", join(cwd, "target")],
      "--message-format=json-render-diagnostics",
    ],
    { cwd, env, signal, stderr: "inherit" },
  );
  const git = async (...args) =>
    (await run("git", args, { cwd, env, signal })).trim();
  const changed =
    (await git("status", "--porcelain")) === "" ? "" : " with changes";
  return {
    folder: cwd,
    heelr: builtProgram(messages),
    commit: `${await git("rev-parse", "--short", "HEAD")}${changed}`,
  };
}

/** An `hc` core, a repository, and Heelr's state, all apart from the engineer's. */
export class Lab {
  /** @param {Awaited<ReturnType<typeof built>>} build whose templates and watcher it uses */
  constructor(build) {
    this.root = mkdtempSync(join(tmpdir(), "heelr-bench-"));
    this.env = labEnvironment(process.env, this.root, dirname(build.heelr));
    this.started = false;
    this.build = build;
    this.repository = join(this.root, "repository");
  }

  /** @param {string} program @param {string[]} args @param {string} cwd */
  run(program, args, cwd = this.repository) {
    const { signal } = interruption;
    return run(program, args, { cwd, env: this.env, signal });
  }

  /** Throws unless the core that `hc` reaches is the lab's. No signal stops the check. */
  async checkCore() {
    const status = await run("hc", ["server", "status", "--json"], {
      env: this.env,
    });
    const { pid } = JSON.parse(status);
    if (!isOwnCore(readFileSync(`/proc/${pid}/environ`, "utf8"), this.env))
      throw new Error(`hc reaches a core that isn't the lab's, process ${pid}`);
  }

  /** Fills the folder. It throws when the build's checkout lacks one of the folders it copies. */
  fillFolder() {
    const at = (...parts) => join(this.root, ...parts);
    // Replaces the engineer's git settings, which can sign commits.
    writeFileSync(
      this.env.GIT_CONFIG_GLOBAL,
      "[user]\n\tname = Ada Example\n\temail = ada@example.com\n[commit]\n\tgpgSign = false\n",
    );

    // The fake agent stands behind every template, so no command starts a model.
    const templates = at("config", "herdr-core", "templates");
    mkdirSync(templates, { recursive: true });
    const shipped = join(this.build.folder, "templates");
    for (const name of readdirSync(shipped))
      cpSync(join(shipped, "heelr-fake-worker.md"), join(templates, name));
    for (const name of ["playbooks", "reviewers"])
      cpSync(join(this.build.folder, name), at("heelr-config", name), {
        recursive: true,
      });
    mkdirSync(this.repository);
  }

  async start() {
    this.fillFolder();
    writeFileSync(join(this.repository, "a.txt"), "base\n");
    await this.run("git", ["init", "-q", "-b", "main"]);
    await this.run("git", ["add", "a.txt"]);
    await this.run("git", ["commit", "-qm", "base"]);
    // Starting a core that runs already changes nothing, and `hc server status` would start one
    // with the login shell's PATH, so the check comes second.
    this.started = true;
    await this.run("hc", ["server", "start"]);
    await this.checkCore();
    const terminal = JSON.parse(
      await this.run("hc", [
        ...["run", "--bg", "--json", "--label", `herdr.space=${SPACE}`],
        ...["--no-parent", "--", "sleep", "86400"],
      ]),
    );
    this.env.HC_TERMINAL_ID = terminal.address;
    await this.run("heelr", ["up", "--space", SPACE]);
  }

  /**
   * Starts the runs, and returns once every reviewer of each has a terminal. A reviewer can
   * still be starting, because the fake agent reports `idle` before its task arrives too.
   */
  async fill() {
    const brief = join(this.root, "brief.md");
    writeFileSync(
      brief,
      `\`\`\`json\n${JSON.stringify(SCENARIO, null, 2)}\n\`\`\`\n`,
    );
    for (let run = 1; run <= RUNS; run += 1)
      await this.run("heelr", [
        ...["run", "start", `r${run}`, "--worktree", "--brief", brief],
      ]);
    const wanted = RUNS * REVIEWERS_A_RUN;
    for (let tries = 0; tries < 60; tries += 1) {
      const { terminals } = JSON.parse(await this.run("heelr", STATUS));
      const started = terminals.filter(({ role }) => role === "reviewer");
      if (started.length === wanted) return;
      await seconds(5);
    }
    throw new Error(`${wanted} reviewers didn't start in 5 minutes`);
  }

  /** Makes the progress log far longer than a new space's. */
  lengthenLogs() {
    const log = join(this.env.HEELR_STATE, "spaces", SPACE, "progress.jsonl");
    const line = readFileSync(log, "utf8")
      .split("\n")
      .find((record) => record.includes('"halfway"'));
    if (!line) throw new Error(`${log} holds no progress report to repeat`);
    appendFileSync(log, `${line}\n`.repeat(RECORDS));
  }

  async watcher() {
    const found = await this.run("hc", [
      ...["ls", "--json", "--label", `heelr.space=${SPACE}`],
    ]);
    const { address } = JSON.parse(found).terminals[0];
    const { pid } = JSON.parse(
      await this.run("hc", ["get", address, "--json"]),
    );
    const status = readFileSync(`/proc/${pid}/status`, "utf8");
    return {
      ticks: ticksOf(readFileSync(`/proc/${pid}/stat`, "utf8")),
      kib: Number(/^VmRSS:\s+(\d+)/m.exec(status)?.[1]),
    };
  }

  /** Stops the core and removes the folder, which a signal doesn't cut short. */
  async end() {
    try {
      if (!this.started) return;
      await this.checkCore();
      await run("hc", ["server", "stop"], { env: this.env });
    } finally {
      rmSync(this.root, { recursive: true, force: true, maxRetries: 5 });
    }
  }
}

/** @param {number} count */
function seconds(count) {
  return sleep(count * 1000, undefined, { signal: interruption.signal });
}

/**
 * A path as one word of a command that hyperfine runs, which it splits as a shell does.
 * @param {string} path
 */
export function quoted(path) {
  return `'${path.replaceAll("'", "'\\''")}'`;
}

/** Counts and times one call for both builds, in the lab as it stands. */
async function measure(lab, builds, state, args) {
  const folder =
    args[0] === "review"
      ? join(lab.root, `${basename(lab.repository)}-r1`)
      : lab.repository;
  const schemas = [];
  for (const { heelr } of builds)
    schemas.push(JSON.parse(await lab.run(heelr, args, folder)).schema);
  if (schemas[0] !== schemas[1])
    throw new Error(
      `the builds print different schemas for heelr ${args.join(" ")}, so one state can't compare them`,
    );

  const trace = join(lab.root, "trace");
  const programs = [];
  for (const { heelr } of state === "long logs" ? [] : builds) {
    await lab.run(
      "strace",
      [
        ...["-f", "-s", "400", "-o", trace],
        ...["-e", "trace=execve,chdir,clone,?clone3,?fork,?vfork"],
        ...[heelr, ...args],
      ],
      folder,
    );
    programs.push(countPrograms(readFileSync(trace, "utf8")));
  }

  const times = join(lab.root, "times.json");
  const commands = builds.map(
    ({ heelr }) => `${quoted(heelr)} ${args.join(" ")}`,
  );
  await lab.run(
    "hyperfine",
    [
      ...["-N", "--warmup", "3", "--runs", String(TIMES)],
      ...["--export-json", times],
      ...Array.from({ length: PAIRS }, () => commands).flat(),
    ],
    folder,
  );
  const medians = JSON.parse(readFileSync(times, "utf8")).results.map(
    ({ summary }) => summary.time_wall_clock.median,
  );
  process.stderr.write(`measured heelr ${args.join(" ")} (${state})\n`);
  return { state, call: args.join(" "), ...pairUp(programs, medians) };
}

/**
 * What makes this machine's times mislead.
 * @param {Record<string, string>} tools where each is
 */
function warnings(tools) {
  return ["git", "hc"]
    .filter(
      (name) => readFileSync(tools[name]).subarray(0, 2).toString() === "#!",
    )
    .map(
      (name) => `${name} is a script on PATH, so every time holds its cost too`,
    );
}

/** @param {string} before @param {string} after the two checkouts */
async function benchmark(before, after) {
  const found = warnings(findTools(process.env.PATH ?? "", TOOLS));
  const { signal } = interruption;
  checkHyperfine(
    await run("hyperfine", ["--version"], { env: process.env, signal }),
  );
  const builds = [await built(before), await built(after)];
  const lab = new Lab(builds[1]);
  try {
    await lab.start();
    const calls = [];
    const all = async (state) => {
      for (const args of CALLS[state])
        calls.push(await measure(lab, builds, state, args));
    };
    const quiet = await lab.watcher();
    await all("empty");
    await lab.fill();
    await all("busy");
    // The reviewers have settled by here, because the busy calls take far longer than a start.
    const busy = await lab.watcher();
    await seconds(IDLE_SECONDS);
    const idle = await lab.watcher();
    lab.lengthenLogs();
    await all("long logs");
    const rate = Number(await lab.run("getconf", ["CLK_TCK"]));
    return {
      schema: SCHEMA,
      commits: { old: builds[0].commit, new: builds[1].commit },
      machine: { processor: `${cpus().length} × ${cpus()[0].model}` },
      workload: { runs: RUNS, pairs: PAIRS, times: TIMES, records: RECORDS },
      warnings: found,
      calls,
      watcher: {
        idle_milliseconds: idleMilliseconds(busy.ticks, idle.ticks, rate),
        empty_kib: quiet.kib,
        busy_kib: idle.kib,
      },
    };
  } finally {
    await lab.end();
  }
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? "").href) {
  // The recipe runs in the repository's root, so it names the folder its caller is in.
  const [before, after, caller = "."] = process.argv.slice(2);
  if (!before || !after || process.platform !== "linux") {
    console.error(
      "benchmark: run `just benchmark <old checkout> <new checkout>`, on Linux",
    );
    process.exit(2);
  }
  for (const name of ["SIGINT", "SIGTERM", "SIGHUP"])
    process.on(name, () => {
      interruption.abort(new Error(`stopped by ${name}`));
      process.exitCode = 128 + constants.signals[name];
    });
  try {
    const results = await benchmark(
      resolve(caller, before),
      resolve(caller, after),
    );
    const folder = resolve("target", "benchmark");
    mkdirSync(folder, { recursive: true });
    const file = join(folder, "results.json");
    writeFileSync(file, `${JSON.stringify(results, null, 2)}\n`);
    console.log(`${report(results)}\nEvery number is in ${file}.`);
  } catch (error) {
    process.exitCode ??= 1;
    console.error(`benchmark: ${(error.cause ?? error).message}`);
  }
}
