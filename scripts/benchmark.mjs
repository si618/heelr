// `just benchmark <old> <new>`: measures what two checkouts' builds of Heelr cost to leave
// running, in a lab of its own with fake agents. docs/testing.md: Measuring performance says
// what it covers.

import { execFileSync, spawnSync } from "node:child_process";
import {
  appendFileSync,
  cpSync,
  existsSync,
  mkdirSync,
  mkdtempSync,
  readFileSync,
  readdirSync,
  realpathSync,
  rmSync,
  writeFileSync,
} from "node:fs";
import { cpus, tmpdir } from "node:os";
import { basename, delimiter, join, resolve } from "node:path";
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

/**
 * The `git` and `hc` programs a call started, from what `strace` wrote. A wrapper on `PATH`
 * starts `git` by its full path and Heelr by its name, so the wrapper's own are left out.
 * @param {string} trace
 */
export function countPrograms(trace) {
  const folders = new Map();
  const seen = new Map();
  const counts = { git: 0, hc: 0 };
  for (const line of trace.split("\n")) {
    const moved = /^(\d+) +chdir\("([^"]*)"\) += 0/.exec(line);
    if (moved) folders.set(moved[1], moved[2]);
    const ran = /^(\d+) +execve\("[^"]*", \["([^"]*)"(.*)\], .*\) += 0/.exec(
      line,
    );
    if (!ran) continue;
    const [, pid, program, args] = ran;
    const name = basename(program);
    if (name !== "hc" && program !== "git") continue;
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
  lines.push("", "Commands the new build ran again in the same folder:", "");
  const again = calls.flatMap(({ state, call, new: now }) =>
    Object.entries(now.programs?.repeated ?? {})
      .filter(([command]) => state === "busy" && command.startsWith("git"))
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
function built(checkout) {
  const folder = realpathSync(resolve(checkout));
  // Cargo does nothing when the build is up to date, so this ties each binary to its commit.
  execFileSync(
    "cargo",
    ["build", "--release", "--locked", "--workspace", "--quiet"],
    {
      cwd: folder,
      stdio: "inherit",
    },
  );
  const git = (...args) =>
    execFileSync("git", args, { cwd: folder, encoding: "utf8" }).trim();
  const changed = git("status", "--porcelain") === "" ? "" : " with changes";
  return {
    folder,
    heelr: join(folder, "target", "release", "heelr"),
    commit: `${git("rev-parse", "--short", "HEAD")}${changed}`,
  };
}

/** An `hc` core, a repository, and Heelr's state, all apart from the engineer's. */
class Lab {
  /** @param {ReturnType<typeof built>} build whose templates and watcher it uses */
  constructor(build) {
    this.root = mkdtempSync(join(tmpdir(), "heelr-bench-"));
    const at = (...parts) => join(this.root, ...parts);
    this.env = {
      ...process.env,
      HC_SESSION: basename(this.root),
      XDG_CONFIG_HOME: at("config"),
      XDG_STATE_HOME: at("state"),
      HEELR_STATE: at("heelr"),
      HEELR_CONFIG: at("heelr-config"),
      HERDR_APP_HOME: at("app"),
      GIT_AUTHOR_NAME: "Ada Example",
      GIT_AUTHOR_EMAIL: "ada@example.com",
      GIT_COMMITTER_NAME: "Ada Example",
      GIT_COMMITTER_EMAIL: "ada@example.com",
      PATH: [join(build.folder, "target", "release"), process.env.PATH].join(
        delimiter,
      ),
    };
    for (const name of ["HC_TERMINAL_ID", "HC_TERMINAL_SOCKET", "HEELR_HC"])
      delete this.env[name];

    // The fake agent stands behind every template, so no command starts a model.
    const templates = at("config", "herdr-core", "templates");
    mkdirSync(templates, { recursive: true });
    const shipped = join(build.folder, "templates");
    for (const name of readdirSync(shipped))
      cpSync(join(shipped, "heelr-fake-worker.md"), join(templates, name));
    for (const name of ["playbooks", "reviewers"])
      cpSync(join(build.folder, name), at("heelr-config", name), {
        recursive: true,
      });
    this.repository = at("repository");
    mkdirSync(this.repository);
  }

  /** @param {string} program @param {string[]} args @param {string} folder */
  run(program, args, folder = this.repository) {
    return execFileSync(program, args, {
      cwd: folder,
      env: this.env,
      encoding: "utf8",
      stdio: ["ignore", "pipe", "pipe"],
      maxBuffer: 64 * 1024 * 1024,
    });
  }

  start() {
    writeFileSync(join(this.repository, "a.txt"), "base\n");
    this.run("git", ["init", "-q", "-b", "main"]);
    this.run("git", ["add", "a.txt"]);
    this.run("git", ["commit", "-qm", "base"]);
    this.run("hc", ["server", "start"]);
    const terminal = JSON.parse(
      this.run("hc", [
        ...["run", "--bg", "--json", "--label", `herdr.space=${SPACE}`],
        ...["--no-parent", "--", "sleep", "86400"],
      ]),
    );
    this.env.HC_TERMINAL_ID = terminal.address;
    this.run("heelr", ["up", "--space", SPACE]);
  }

  /** Starts the runs, and returns once every reviewer of each is reading. */
  async fill() {
    const brief = join(this.root, "brief.md");
    writeFileSync(
      brief,
      `\`\`\`json\n${JSON.stringify(SCENARIO, null, 2)}\n\`\`\`\n`,
    );
    for (let run = 1; run <= RUNS; run += 1)
      this.run("heelr", [
        ...["run", "start", `r${run}`, "--worktree", "--brief", brief],
      ]);
    const wanted = RUNS * REVIEWERS_A_RUN;
    for (let tries = 0; tries < 60; tries += 1) {
      const { terminals } = JSON.parse(this.run("heelr", STATUS));
      const reading = terminals.filter(({ role }) => role === "reviewer");
      if (reading.length === wanted) return;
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

  watcher() {
    const found = this.run("hc", [
      ...["ls", "--json", "--label", `heelr.space=${SPACE}`],
    ]);
    const { address } = JSON.parse(found).terminals[0];
    const { pid } = JSON.parse(this.run("hc", ["get", address, "--json"]));
    const status = readFileSync(`/proc/${pid}/status`, "utf8");
    return {
      ticks: ticksOf(readFileSync(`/proc/${pid}/stat`, "utf8")),
      kib: Number(/^VmRSS:\s+(\d+)/m.exec(status)?.[1]),
    };
  }

  end() {
    spawnSync("hc", ["server", "stop"], { env: this.env });
    rmSync(this.root, { recursive: true, force: true, maxRetries: 5 });
  }
}

/** @param {number} count */
function seconds(count) {
  return new Promise((done) => setTimeout(done, count * 1000));
}

/** Counts and times one call for both builds, in the lab as it stands. */
function measure(lab, builds, state, args) {
  const folder =
    args[0] === "review"
      ? join(lab.root, `${basename(lab.repository)}-r1`)
      : lab.repository;
  const schemas = builds.map(
    ({ heelr }) => JSON.parse(lab.run(heelr, args, folder)).schema,
  );
  if (schemas[0] !== schemas[1])
    throw new Error(
      `the builds print different schemas for heelr ${args.join(" ")}, so one state can't compare them`,
    );

  const trace = join(lab.root, "trace");
  const programs = builds.map(({ heelr }) => {
    if (state === "long logs") return undefined;
    lab.run(
      "strace",
      [
        ...["-f", "-s", "400", "-e", "trace=execve,chdir", "-o", trace],
        ...[heelr, ...args],
      ],
      folder,
    );
    return countPrograms(readFileSync(trace, "utf8"));
  });

  const times = join(lab.root, "times.json");
  // hyperfine splits a command as a shell does, so quote the path.
  const commands = builds.map(({ heelr }) => `'${heelr}' ${args.join(" ")}`);
  lab.run(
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
  const [old, now] = [0, 1].map((build) => ({
    programs: programs[build],
    medians: medians.filter((_, place) => place % 2 === build),
  }));
  process.stderr.write(`measured heelr ${args.join(" ")} (${state})\n`);
  return {
    ...{ state, call: args.join(" "), old, new: now },
    verdict: verdict(old.medians, now.medians),
  };
}

/** What makes this machine's times mislead. */
function warnings() {
  return ["git", "hc"].flatMap((name) => {
    const found = (process.env.PATH ?? "")
      .split(delimiter)
      .map((folder) => join(folder, name))
      .find((path) => existsSync(path));
    if (!found) throw new Error(`${name} isn't on PATH`);
    return readFileSync(found).subarray(0, 2).toString() === "#!"
      ? [`${name} is a script on PATH, so every time holds its cost too`]
      : [];
  });
}

/** @param {string} before @param {string} after the two checkouts */
async function benchmark(before, after) {
  const found = warnings();
  const builds = [built(before), built(after)];
  const lab = new Lab(builds[1]);
  const stop = () => {
    lab.end();
    process.exit(130);
  };
  process.once("SIGINT", stop);
  process.once("SIGTERM", stop);
  try {
    lab.start();
    const all = (state) =>
      CALLS[state].map((args) => measure(lab, builds, state, args));
    const quiet = lab.watcher();
    const calls = all("empty");
    await lab.fill();
    const busy = lab.watcher();
    await seconds(IDLE_SECONDS);
    const idle = lab.watcher();
    calls.push(...all("busy"));
    lab.lengthenLogs();
    calls.push(...all("long logs"));
    const rate = Number(execFileSync("getconf", ["CLK_TCK"]));
    return {
      schema: SCHEMA,
      commits: { old: builds[0].commit, new: builds[1].commit },
      machine: { processor: `${cpus().length} × ${cpus()[0].model}` },
      workload: { runs: RUNS, pairs: PAIRS, times: TIMES, records: RECORDS },
      warnings: found,
      calls,
      watcher: {
        idle_milliseconds: ((idle.ticks - busy.ticks) * 1000) / rate,
        empty_kib: quiet.kib,
        busy_kib: idle.kib,
      },
    };
  } finally {
    lab.end();
  }
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? "").href) {
  const [before, after] = process.argv.slice(2);
  if (!before || !after || process.platform !== "linux") {
    console.error(
      "benchmark: run `just benchmark <old checkout> <new checkout>`, on Linux",
    );
    process.exit(2);
  }
  const results = await benchmark(before, after);
  const folder = resolve("target", "benchmark");
  mkdirSync(folder, { recursive: true });
  const file = join(folder, "results.json");
  writeFileSync(file, `${JSON.stringify(results, null, 2)}\n`);
  console.log(`${report(results)}\nEvery number is in ${file}.`);
}
