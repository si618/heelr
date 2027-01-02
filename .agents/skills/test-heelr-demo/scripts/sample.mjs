// Runs a sample window for a test of the demo: `node sample.mjs <command> <folder>`.

import { execFileSync, spawnSync } from "node:child_process";
import * as fs from "node:fs";
import { dirname, join, resolve } from "node:path";
import { fileURLToPath } from "node:url";

import { sampleEnv, stopUnlessRunning, stopWith } from "./env.mjs";

const USAGE = `node sample.mjs <command> <folder>, where the command is one of:
  start                      start a sample window whose every agent is fake
  demo [--live]              start a new fake demo, and hold its drover unless --live
  release                    let the drover go on
  wait [seconds]             wait until each run is ready, stopped, failed, or approved
  news                       print the news of each run, the oldest first
  shot <name>                save the window as <folder>/shots/<name>.png
  run [--drover <space>] [--in <run>] -- <command>...
                             run a command in the sample, as a space's drover, or in the
                             folder of a demo's run or of a lab
  lab <space> [--finds] [--unverified] [--rounds <n>] [--files <n>] [--lines <n>]
      [--sections <n>] [--no-brief]
                             start a space with one run, and play its review. In round 1,
                             --finds adds a finding to fix, and --unverified one that no
                             verifier judges. Each later round finds nothing. The run's
                             brief has two lines and <n> sections, 0 by default, and with
                             --no-brief it's gone after the review
  pr [--files <n>] [--sections <n>]
                             open a pull request of a stand-in for GitHub: number 1, or with
                             --sections, number 2, whose description is that long
  push [more|force|merged|closed|private|fails|works]
                             change what the stand-in says of number 1: push a commit to it,
                             or replace its latest one, end it, hide its repository, or have
                             each answer fail, or work again. The sample checks every 5 s
  every <seconds>            check both of them that often instead, from the next check on
  checks none|running|fails|steps|rerun|many|more|unread
                             change what it says of the checks of number 1's latest commit:
                             one that fails, three that name a step or say why, one that
                             was cancelled and then passed, 30 of them, more than it gives,
                             or an answer that can't be read
  look light|dark            change the app's colours
  links                      print each link the app opened
  end                        end the demo, the window, and every terminal of the sample`;

/** A pull request's description with what a stranger might write: an image, links, and HTML. */
const DESCRIPTION = `This changes the header, and moves two packages on.

| Package | Change | Age |
| --- | --- | --- |
| [example-kit](https://example.com/kit) | \`4.17.20\` → \`4.17.21\` | [![age](https://example.com/age.svg)](https://example.com/age) |
| [example-lint](https://example.com/lint) | \`9.1.0\` → \`9.2.0\` | [![age](https://example.com/age.svg)](https://example.com/age) |

![The header, before and after](https://example.com/header.png)

---

### Release notes

<details>
<summary>contoso/example-kit (example-kit)</summary>

- Fix a crash on an empty list, by [@&#8203;ada](https://example.com/ada)
- See <https://example.com/notes>, https://example.com/bare, or [the script](javascript:alert)

\`\`\`rust
let sizes = vec![1, 2];
\`\`\`

</details>

<!-- a comment that GitHub hides -->

- [x] The header is 44 high.
- [ ] A pointer over it is\u202e reversed.
`;

/** A long text's section, with a table, a list, and code. */
const section = (n) => `## Part ${n}

The header of \`<run>\` is 44 high, and [its page](https://example.com/part-${n}) says why. A reader who opens it sees the title, the author, and the branches on one line, and the rest wraps under them.

| Part | Height | Why |
| --- | --- | --- |
| Title | 20 | It's one line |
| Author | 16 | It's under the title |

1. Measure the header at each width.
2. Move the title, and leave the author where it is:
   - at 900 pixels
   - at 1,600 pixels

\`\`\`rust
let heights = vec![20, 16];
assert_eq!(heights.iter().sum::<u32>(), 36);
\`\`\`

![The header](https://example.com/header-${n}.png)
`;
const sections = (count) =>
  Array.from({ length: count }, (_, n) => section(n + 1)).join("\n");

const CHECKOUT = resolve(
  dirname(fileURLToPath(import.meta.url)),
  "../../../..",
);
const DEMO = "heelr-demo-fake";
/** The kinds of news after which a run waits for the engineer or is over. */
const SETTLED = ["ready", "review-stopped", "failed", "approved", "done"];

const [command, folder, ...rest] = process.argv.slice(2);
const pause = (ms) => new Promise((done) => setTimeout(done, ms));

/** Reads a whole number from 1 up, or stops the script. */
function whole(name, text) {
  const value = Number(text);
  if (!Number.isInteger(value) || value < 1)
    stopWith(`${name} takes a whole number from 1 up`);
  return value;
}

/** The value after `--name`, or `otherwise`. */
function option(name, otherwise) {
  const at = rest.indexOf(`--${name}`);
  return at < 0 ? otherwise : whole(`--${name}`, rest[at + 1]);
}

/** A sample window that's running, and what the commands do in it. */
class Sample {
  constructor() {
    Object.assign(this, sampleEnv(folder));
    this.demo = join(this.env.HEELR_STATE, "demo");
  }

  /** Runs a program in the sample, and gives what it printed. */
  run(program, args, options = {}) {
    try {
      return execFileSync(program, args, {
        cwd: this.root,
        env: this.env,
        encoding: "utf8",
        stdio: ["ignore", "pipe", "pipe"],
        timeout: 50_000,
        ...options,
      });
    } catch (error) {
      const said = `${error.stdout ?? ""}${error.stderr ?? ""}`.trim();
      throw new Error(
        `${program} ${args.join(" ")}: ${said || error.message}`,
        {
          cause: error,
        },
      );
    }
  }

  heelr(...args) {
    return this.run("heelr", args);
  }

  /** The live terminals of a space with a role. */
  terminals(space, ...roles) {
    const status = JSON.parse(this.heelr("status", "--space", space, "--json"));
    return status.terminals.filter((it) => roles.includes(it.role));
  }

  /** Waits until `done` gives something, for `seconds` at most. */
  async until(what, seconds, done) {
    const end = Date.now() + seconds * 1000;
    for (;;) {
      const found = await done();
      if (found) return found;
      if (Date.now() > end) throw new Error(`waited ${seconds} s for ${what}`);
      await pause(300);
    }
  }

  /** The lines of a space's logs whose file name matches `name`. */
  log(space, name) {
    const state =
      space === DEMO
        ? join(this.demo, "state")
        : join(this.env.HEELR_STATE, "spaces", space);
    if (!fs.existsSync(state)) return [];
    return fs
      .readdirSync(state)
      .filter((file) => name.test(file))
      .flatMap((file) =>
        fs.readFileSync(join(state, file), "utf8").split("\n").filter(Boolean),
      )
      .map((line) => JSON.parse(line));
  }

  /** The news of a space, the oldest first. */
  news(space) {
    const news = this.log(space, /^news.*\.jsonl$/);
    return news.sort((one, other) => one.at - other.at);
  }

  /** Whether the watcher still has news to make of a review the engineer sent or approved. */
  untold(space) {
    const inbox = this.log(space, /^inbox\.jsonl$/);
    // The watcher records that it told a verdict just before it writes the news.
    const untold = new Set();
    for (const { kind, worktree, submission, at } of inbox) {
      const id = `${worktree} ${submission}`;
      // A failed send gives its id back, so only a told line after the decided one counts.
      if (kind === "decided") untold.add(id);
      if (kind === "told" && Date.now() - at >= 2000) untold.delete(id);
    }
    return untold.size > 0;
  }

  /** The latest news of each run of a space, once each of `runs` waits or is over. */
  settled(space, runs) {
    if (this.untold(space)) return false;
    const news = this.news(space);
    const last = runs.map((run) => news.findLast((it) => it.run === run));
    return last.every((it) => SETTLED.includes(it?.kind)) && last;
  }

  /** The drover's process, by the terminal its environment names, in this session alone. */
  drover(space = DEMO) {
    const [drover] = this.terminals(space, "drover");
    if (!drover) throw new Error(`${space} has no live drover`);
    const wanted = [
      `HC_SESSION=${this.env.HC_SESSION}`,
      `HC_TERMINAL_ID=${drover.address}`,
    ];
    const pid = fs.readdirSync("/proc").find((name) => {
      if (!/^\d+$/.test(name)) return false;
      try {
        const program = fs.readFileSync(`/proc/${name}/comm`, "utf8");
        const its = fs
          .readFileSync(`/proc/${name}/environ`, "utf8")
          .split("\0");
        return (
          program.trim() === "heelr-fake-agent".slice(0, 15) &&
          wanted.every((it) => its.includes(it))
        );
      } catch {
        return false;
      }
    });
    if (!pid) throw new Error("found no process for that drover");
    return { ...drover, pid: Number(pid) };
  }

  /** Ends a demo when one runs. A held drover goes on first, so that it can end. */
  endDemo() {
    if (!fs.existsSync(join(this.demo, "demo.json"))) return;
    if (this.terminals(DEMO, "drover").length > 0)
      process.kill(this.drover().pid, "SIGCONT");
    this.heelr("demo", "end", "--no-reflect");
  }

  /** Makes a git repository with one commit. */
  repository(path) {
    fs.mkdirSync(path, { recursive: true });
    this.run("git", ["init", "--quiet", "--initial-branch", "main"], {
      cwd: path,
    });
    fs.writeFileSync(join(path, "README.md"), "# Site\n");
    this.commit(path, "first");
  }

  commit(path, message) {
    this.run("git", ["add", "--all"], { cwd: path });
    this.run("git", ["commit", "--quiet", "--message", message], { cwd: path });
    return this.run("git", ["rev-parse", "HEAD"], { cwd: path }).trim();
  }

  /** Writes `files` source files of `lines` lines each, for a change of any size. */
  change(path, files, lines) {
    for (let file = 1; file <= files; file++) {
      const place = join(path, "src", `part-${Math.ceil(file / 20)}`);
      fs.mkdirSync(place, { recursive: true });
      const text = Array.from(
        { length: lines },
        (_, line) => `export const value${line + 1} = ${file * (line + 1)};\n`,
      );
      fs.writeFileSync(join(place, `file-${file}.ts`), text.join(""));
    }
  }
}

/** Adds the Heelr button to the sample's tab bar, from the text docs/dock.md gives for it. */
function addButton(home) {
  const doc = fs.readFileSync(join(CHECKOUT, "docs/dock.md"), "utf8");
  const snippets = doc.matchAll(/^```js\n(\.child\(\(\(\) => \{\n.*?)^```$/gms);
  const buttons = [...snippets].map(([, button]) => button);
  const path = join(home, "mods/sheet-tabs/main.js");
  const bar = fs.readFileSync(path, "utf8");
  const windowButtons = /^ *\.when\(w\?\.buttons/m;
  if (buttons.length !== 2 || !windowButtons.test(bar))
    throw new Error("the tab bar or docs/dock.md changed, so no buttons");
  fs.writeFileSync(
    path,
    bar.replace(windowButtons, (at) => buttons.join("") + at),
  );
}

const commands = {
  async start() {
    const just = spawnSync("just", ["sample-window", resolve(folder)], {
      cwd: CHECKOUT,
      stdio: ["ignore", "inherit", "inherit"],
    });
    if (just.status !== 0) stopWith("the sample window didn't start");
    const sample = new Sample();
    // Heelr's own templates get the fake agent too, so no space here can start a model.
    const templates = join(sample.env.XDG_CONFIG_HOME, "herdr-core/templates");
    for (const name of fs.readdirSync(templates))
      if (!name.startsWith("heelr-fake-"))
        fs.copyFileSync(
          join(templates, "heelr-fake-worker.md"),
          join(templates, name),
        );
    addButton(sample.env.HERDR_APP_HOME);
    sample.heelr("dock");
    sample.run("herdr-app", ["do", "layout.switch", "--name", "heelr"]);
    // The window hangs off the display until it's maximised, and a click there would miss.
    sample.run("herdr-app", ["do", "window.maximize"]);
    console.log(`started: end it with \`node sample.mjs end ${folder}\``);
  },

  async demo(sample) {
    sample.endDemo();
    sample.heelr("demo", "--fake");
    await sample.until("both workers", 20, () => {
      const [drover] = sample.terminals(DEMO, "drover");
      const workers = sample.terminals(DEMO, "worker");
      // The drover's turn ends once it has started both and waits for news.
      return workers.length === 2 && drover?.status === "idle";
    });
    if (!rest.includes("--live")) {
      const { address, pid } = sample.drover();
      process.kill(pid, "SIGSTOP");
      console.log(`the drover in ${address} is held`);
    }
    sample.run("herdr-app", ["do", "space.select", "--id", DEMO]);
    console.log("the demo runs, and its first round starts in about 20 s");
  },

  async release(sample) {
    const { address, pid } = sample.drover();
    process.kill(pid, "SIGCONT");
    console.log(`the drover in ${address} goes on`);
  },

  async wait(sample) {
    const seconds = whole("wait", rest[0] ?? 60);
    // A review that a key just sent is recorded within about a second.
    await pause(1500);
    const settled = () => sample.settled(DEMO, ["alpha", "beta"]);
    for (const news of await sample.until("both runs", seconds, settled))
      console.log(`${news.run}: ${news.kind}, ${news.detail ?? "no detail"}`);
  },

  async news(sample) {
    for (const { at, run, kind, detail } of sample.news(rest[0] ?? DEMO))
      console.log(new Date(at).toISOString(), run, kind, detail ?? "");
  },

  async shot(sample) {
    if (!/^[\w-]+$/.test(rest[0] ?? ""))
      stopWith("name the shot, such as ready-1");
    const shots = join(sample.root, "shots");
    fs.mkdirSync(shots, { recursive: true });
    // A view draws what a click or a key did within about a second.
    await pause(1000);
    const path = join(shots, `${rest[0]}.png`);
    sample.run("herdr-app", ["shot", path]);
    const { errors } = JSON.parse(sample.run("herdr-app", ["status"]));
    console.log(path);
    for (const error of errors)
      console.log(`the app reports: ${JSON.stringify(error)}`);
  },

  async run(sample) {
    const at = rest.indexOf("--");
    const [program, ...args] = at < 0 ? [] : rest.slice(at + 1);
    if (!program) stopWith(USAGE);
    const flag = (name) => {
      const found = rest.slice(0, at).indexOf(name);
      return found < 0 ? null : rest[found + 1];
    };
    const env = { ...sample.env };
    const [drover, run] = [flag("--drover"), flag("--in")];
    if (drover) env.HC_TERMINAL_ID = sample.drover(drover).address;
    const folders = [
      join(sample.demo, run ?? ""),
      join(sample.root, "work", `${run}-run`),
    ];
    const cwd = run ? folders.find((path) => fs.existsSync(path)) : sample.root;
    if (!cwd) stopWith(`${run} is no run of the demo, and no lab`);
    const ran = spawnSync(program, args, { cwd, env, stdio: "inherit" });
    if (ran.error) stopWith(ran.error.message);
    process.exitCode = ran.status ?? 1;
  },

  async lab(sample) {
    const space = rest[0] ?? "";
    if (!/^[a-z][a-z0-9-]*$/.test(space))
      stopWith("name the space, such as lab-1");
    const unverified = rest.includes("--unverified");
    if (unverified && option("files", 3) < 2)
      stopWith(
        "--unverified needs --files 2 or more: its finding is on file-2.ts",
      );
    const repository = join(sample.root, "work", space);
    if (fs.existsSync(repository)) stopWith(`${space} is there already`);
    sample.repository(repository);
    const rounds = option("rounds", 3);
    const up = ["up", "--space", space, "--folder", repository];
    sample.heelr(...up, "--set", `review.rounds=${rounds}`);
    // The run's change is there before its worker, so it can be of any size.
    const work = join(sample.root, "work", `${space}-run`);
    const branch = ["worktree", "add", "--quiet", "-b", `${space}-run`, work];
    sample.run("git", branch, { cwd: repository });
    sample.change(work, option("files", 3), option("lines", 20));
    const scenario = (name, steps) => {
      const path = join(sample.root, "work", `${name}.json`);
      fs.writeFileSync(path, JSON.stringify({ steps }));
      return path;
    };
    // The watcher holds a fake drover's news until it has played a scenario.
    const [drover] = sample.terminals(space, "drover");
    const ready = scenario(`${space}-drover`, [{ say: "Ready." }]);
    sample.run("hc", ["send", drover.address, `Play ${ready}`]);
    const finds = rest.includes("--finds");
    const review = (...args) => ({ run: ["heelr", "review", ...args] });
    const found = (file, claim) => {
      const at = ["--file", `src/part-1/${file}.ts`, "--line", "1"];
      const why = ["--summary", claim, "--scenario", "A caller gets it."];
      return review("finding", ...at, "--severity", "must", ...why);
    };
    const deliver = { run: ["heelr", "run", "deliver", "made the change"] };
    const fix = [
      "wait_for_message",
      { append: { path: "README.md", text: "fix 1\n" } },
      review("reply", "F1", "--fixed", "--note", "fixed it"),
      deliver,
    ];
    const steps = [{ title: "work" }, deliver, ...(finds ? fix : [])];
    // The fake worker plays the .json file its brief names.
    const brief = join(sample.root, "work", `${space}.md`);
    const task = `# Correct the header\n\nThe steps are in ${scenario(space, steps)}.\n`;
    fs.writeFileSync(brief, `${task}\n${sections(option("sections", 0))}`);
    const start = ["run", "start", "work", "--brief", brief, "--space", space];
    sample.run("heelr", start, { cwd: work });
    const played = new Set();
    let isRead = false;
    const [news] = await sample.until("the review", 55, () => {
      for (const it of sample.terminals(space, "reviewer", "verifier")) {
        if (played.has(it.address) || it.status !== "idle") continue;
        played.add(it.address);
        const steps = [];
        if (it.role === "verifier") {
          steps.push({ say: "I judge what I can." });
          if (finds)
            steps.push(review("vote", "F1", "--real", "--reason", "true"));
        } else {
          // Heelr refuses the same finding again, so only round 1 has any.
          if (it.reviewer === "standards" && !isRead) {
            isRead = true;
            if (finds) steps.push(found("file-1", "The value is wrong."));
            if (unverified) steps.push(found("file-2", "The name is wrong."));
          }
          steps.push(review("done"));
        }
        const plays = scenario(`${space}-${it.address}`, steps);
        sample.run("hc", ["send", it.address, `Play ${plays}`]);
      }
      return sample.settled(space, ["work"]);
    });
    if (rest.includes("--no-brief"))
      fs.rmSync(
        join(sample.env.HEELR_STATE, "spaces", space, "briefs/work.md"),
      );
    console.log(`${space}: ${news.kind}, ${news.detail ?? "no detail"}`);
  },

  async pr(sample) {
    const parts = option("sections", 0);
    // Each is in a repository of its own, so that one leaves the other as it is.
    const [name, number] = parts > 0 ? ["docs", 2] : ["site", 1];
    const owner = join(sample.env.REAVR_FAKE, "contoso");
    const work = join(sample.root, `stand-in-${name}`);
    const mirror = join(owner, `${name}.git`);
    // The answer is written last, so without it an earlier try didn't finish.
    const answered = join(owner, `${name}/${number}.json`);
    if (!fs.existsSync(answered)) {
      for (const path of [work, mirror, join(owner, name)])
        fs.rmSync(path, { recursive: true, force: true });
      sample.repository(work);
      const git = (...args) => sample.run("git", args, { cwd: work }).trim();
      const base = git("rev-parse", "HEAD");
      sample.change(work, option("files", 3), 20);
      const head = sample.commit(work, "fix: correct the header");
      git("update-ref", `refs/pull/${number}/head`, head);
      git("reset", "--quiet", "--hard", base);
      fs.mkdirSync(join(owner, name), { recursive: true });
      git("clone", "--quiet", "--mirror", ".", mirror);
      const repo = {
        full_name: `contoso/${name}`,
        private: false,
        visibility: "public",
      };
      const answer = {
        title: "Correct the header",
        body: parts > 0 ? sections(parts) : DESCRIPTION,
        user: { login: "ada" },
        base: { ref: "main", sha: base, repo },
        head: { ref: "fix", sha: head, repo },
        commits: 1,
        state: "open",
        merged_at: null,
      };
      // Only a stand-in can shorten the 2 minutes between two checks.
      fs.writeFileSync(join(sample.env.REAVR_FAKE, "wait"), "5000");
      fs.writeFileSync(answered, JSON.stringify(answer));
    }
    const link = `https://github.com/contoso/${name}/pull/${number}`;
    console.log(sample.heelr("pr", "review", link).trim());
  },

  async push(sample) {
    const how = rest[0] ?? "more";
    const work = join(sample.root, "stand-in-site");
    const owner = join(sample.env.REAVR_FAKE, "contoso");
    const answered = join(owner, "site/1.json");
    // The last answer that worked, for `works` after `fails`.
    const kept = join(sample.root, "stand-in-site.json");
    if (!fs.existsSync(answered)) stopWith("run `pr` first");
    if (!fs.existsSync(kept)) fs.copyFileSync(answered, kept);
    const answer = JSON.parse(fs.readFileSync(kept, "utf8"));
    if (how === "fails") return fs.writeFileSync(answered, "{");
    if (how === "more" || how === "force") {
      const git = (...args) => sample.run("git", args, { cwd: work }).trim();
      const base = git("rev-parse", "HEAD");
      git("reset", "--quiet", "--hard", answer.head.sha);
      if (how === "more") {
        answer.commits += 1;
        const name = `push-${answer.commits}`;
        fs.writeFileSync(join(work, `${name}.md`), `# ${name}\n`);
        answer.head.sha = sample.commit(work, `docs: add ${name}`);
      } else {
        git("commit", "--quiet", "--amend", "--message", `fix: ${Date.now()}`);
        answer.head.sha = git("rev-parse", "HEAD");
      }
      const to = "+HEAD:refs/pull/1/head";
      git("push", "--quiet", join(owner, "site.git"), to);
      git("reset", "--quiet", "--hard", base);
    } else if (how === "merged" || how === "closed") {
      answer.state = "closed";
      answer.merged_at = how === "merged" ? "2027-01-01T00:00:00Z" : null;
    } else if (how === "private") answer.base.repo.private = true;
    else if (how === "works") {
      answer.base.repo.private = false;
      answer.state = "open";
      answer.merged_at = null;
    } else stopWith(USAGE);
    fs.writeFileSync(kept, JSON.stringify(answer));
    fs.writeFileSync(answered, JSON.stringify(answer));
  },

  async every(sample) {
    const wait = `${whole("every", rest[0]) * 1000}`;
    fs.writeFileSync(join(sample.env.REAVR_FAKE, "wait"), wait);
  },

  async checks(sample) {
    const kept = join(sample.env.REAVR_FAKE, "contoso/site");
    const answered = join(sample.root, "stand-in-site.json");
    const from = fs.existsSync(answered) ? answered : join(kept, "1.json");
    if (!fs.existsSync(from)) stopWith("run `pr` first");
    const { head } = JSON.parse(fs.readFileSync(from, "utf8"));
    const run = (name, conclusion, minute = 1, more = {}) => ({
      __typename: "CheckRun",
      name,
      status: conclusion ? "COMPLETED" : "IN_PROGRESS",
      conclusion,
      detailsUrl: `https://example.com/runs/${minute}`,
      startedAt: `2027-01-02T01:0${minute}:00Z`,
      checkSuite: { workflowRun: { event: "push", workflow: { name: "CI" } } },
      ...more,
    });
    // As GitHub gives the steps of a job, with what it says of a step that failed.
    const steps = (...names) => ({
      title: null,
      steps: {
        nodes: ["Set up job", ...names].map((name, at) => ({
          name,
          conclusion: at === 0 ? "SUCCESS" : "FAILURE",
          number: at + 1,
        })),
      },
      annotations: {
        nodes: [
          {
            message: "Process completed with exit code 101.",
            annotationLevel: "FAILURE",
          },
        ],
      },
    });
    const title = `2 of 41 tests failed: ${"the header is 48 high and not 44, ".repeat(9)}as ada\u202e said`;
    const deploy = {
      __typename: "StatusContext",
      context: "preview",
      state: "SUCCESS",
      targetUrl: "javascript:alert",
    };
    const passed = (count) =>
      Array.from({ length: count }, (_, at) => run(`test ${at}`, "SUCCESS"));
    const nodes = {
      none: [],
      running: [run("build", null), run("lint", "SUCCESS"), deploy],
      fails: [run("build", "FAILURE"), run("lint", "SUCCESS"), deploy],
      steps: [
        run("test", "FAILURE", 1, { ...steps("Run half of the tests"), title }),
        run("e2e", "FAILURE", 2, steps("Open the page", "Keep its shots")),
        run("lint", "SUCCESS", 3),
        { ...deploy, state: "ERROR", description: "The preview is gone" },
      ],
      rerun: [run("build", "CANCELLED"), run("build", "SUCCESS", 2), deploy],
      many: [
        ...[
          run("build", "FAILURE"),
          run("lint", "TIMED_OUT"),
          run("e2e", null),
        ],
        ...[run("docs", "SKIPPED"), ...passed(25), deploy],
      ],
      more: passed(100),
      unread: [],
    }[rest[0]];
    if (!nodes) stopWith(USAGE);
    const pageInfo = { hasNextPage: rest[0] === "more" };
    const object = { statusCheckRollup: { contexts: { pageInfo, nodes } } };
    const answer = { data: { repository: { visibility: "PUBLIC", object } } };
    fs.mkdirSync(join(kept, "checks"), { recursive: true });
    fs.writeFileSync(
      join(kept, "checks", `${head.sha}.json`),
      rest[0] === "unread" ? "{" : JSON.stringify(answer),
    );
  },

  async look(sample) {
    if (!["light", "dark"].includes(rest[0])) stopWith(USAGE);
    const path = join(sample.env.HERDR_APP_HOME, "settings.json");
    const settings = JSON.parse(fs.readFileSync(path, "utf8"));
    fs.writeFileSync(
      path,
      JSON.stringify({ ...settings, appearance: rest[0] }),
    );
  },

  async links(sample) {
    const opened = join(sample.root, "opened");
    if (fs.existsSync(opened)) process.stdout.write(fs.readFileSync(opened));
  },

  async end(sample) {
    try {
      sample.endDemo();
    } catch (error) {
      console.error(`the demo didn't end: ${error.message}`);
      process.exitCode = 1;
    }
    const stop = ["sample-window", sample.root, "stop"];
    const just = spawnSync("just", stop, { cwd: CHECKOUT, stdio: "inherit" });
    if (just.status !== 0)
      stopWith(`the sample didn't stop, so keep ${sample.root} and say so`);
    console.log(`ended: ${sample.root} keeps the shots until you delete it`);
  },
};

if (!folder || !Object.hasOwn(commands, command)) stopWith(USAGE);
try {
  const sample = command === "start" ? null : new Sample();
  // These three send nothing to the sample, or have to work after its window ended.
  if (sample && !["news", "links", "end"].includes(command))
    stopUnlessRunning(sample);
  await commands[command](sample);
} catch (error) {
  stopWith(`sample: ${error.message}`);
}
