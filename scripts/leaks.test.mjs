// Escaped newlines and run-on names, which the tests write on purpose:
// cspell:ignore ncontoso nfabrikam nxfabrikam fabrikamx notexample

import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import {
  copyFileSync,
  existsSync,
  mkdirSync,
  readFileSync,
  mkdtempSync,
  readdirSync,
  rmSync,
  symlinkSync,
  writeFileSync,
} from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { fileURLToPath, pathToFileURL } from "node:url";

import {
  addedLines,
  checkLines,
  denyList,
  findGit,
  formatFindings,
  hashLine,
  hostAllowed,
  identityAllowed,
  loadDeny,
  numbered,
  parseAllow,
  parseArgs,
  parseIdentities,
  parseList,
  reavrState,
} from "./leaks.mjs";

// Every name here is in leaks.allow.txt, so this file passes `just leaks`. A test leaves a
// name out of the allow list it gives the check to see the name fail.
const NONE = parseAllow("");
const CONTOSO = parseAllow("contoso\nexample.com");

/** What the patterns find in one line, as the names of the patterns. */
function patterns(text, allow = NONE) {
  return checkLines("f", [{ line: 1, text }], allow, []).map(
    ({ what }) => what,
  );
}

test("parseList numbers each entry by its line and skips blank lines", () => {
  const entries = parseList("contoso\n\n  fabrikam  \r\n");

  assert.deepEqual(entries, [
    { entry: "contoso", line: 1 },
    { entry: "fabrikam", line: 3 },
  ]);
});

test("parseAllow reads names, an address in angle brackets, a bare address, and skips comments", () => {
  const allow = parseAllow(
    "# a comment\nContoso\nAda Example <Ada@Example.com>\nbo@example.com",
  );

  assert.deepEqual([...allow.names], ["contoso"]);
  assert.deepEqual([...allow.emails], ["ada@example.com", "bo@example.com"]);
});

test("hostAllowed allows a host under an allowed domain and not one that only ends with its letters", () => {
  const names = new Set(["example.com"]);

  assert.equal(hostAllowed("ado.Example.com", names), true);
  assert.equal(hostAllowed("example.com", names), true);
  assert.equal(hostAllowed("notexample.com", names), false);
  assert.equal(hostAllowed("com", names), false);
  assert.equal(hostAllowed("tfs", new Set(["tfs"])), true);
});

test("an organisation on dev.azure.com fails unless the allow list names it", () => {
  assert.equal(
    patterns("see https://dev.azure.com/fabrikam/project").length,
    1,
  );
  assert.equal(
    patterns("git@ssh.dev.azure.com:v3/fabrikam/project/repo").length,
    1,
  );
  assert.deepEqual(
    patterns("https://dev.azure.com/contoso/project", CONTOSO),
    [],
  );
  assert.deepEqual(
    patterns("https://dev.azure.com/Contoso/project", CONTOSO),
    [],
  );
});

test("an organisation on dev.azure.com with a port fails unless the allow list names it", () => {
  assert.equal(
    patterns("https://dev.azure.com:443/fabrikam/project/_git/repo").length,
    1,
  );
  assert.equal(
    patterns("ssh://git@ssh.dev.azure.com:22/v3/fabrikam/project/repo").length,
    1,
  );
  assert.deepEqual(
    patterns("https://dev.azure.com:443/contoso/project/_git/repo", CONTOSO),
    [],
  );
  assert.deepEqual(
    patterns("ssh://git@ssh.dev.azure.com/v3/contoso/project/repo", CONTOSO),
    [],
  );
  assert.deepEqual(
    patterns("ssh://git@ssh.dev.azure.com:22/v3/contoso/project/repo", CONTOSO),
    [],
  );
});

test("an organisation on visualstudio.com fails unless the allow list names it", () => {
  assert.equal(patterns("https://fabrikam.visualstudio.com/project").length, 1);
  assert.equal(
    patterns("fabrikam@vs-ssh.visualstudio.com:v3/fabrikam/project/repo")
      .length,
    1,
  );
  assert.deepEqual(
    patterns("https://contoso.visualstudio.com/project", CONTOSO),
    [],
  );
  assert.deepEqual(
    patterns(
      "contoso@vs-ssh.visualstudio.com:v3/contoso/project/repo",
      CONTOSO,
    ),
    [],
  );
});

test("an organisation after v3 in an SSH URL on vs-ssh fails unless the allow list names it", () => {
  const url = "ssh://vs-ssh.visualstudio.com/v3/contoso/project/repo";
  const port = "ssh://git@vs-ssh.visualstudio.com:22/v3/contoso/project/repo";

  assert.equal(patterns(url).length, 1);
  assert.equal(patterns(port).length, 1);
  assert.deepEqual(patterns(url, CONTOSO), []);
  assert.deepEqual(patterns(port, CONTOSO), []);
});

test("an organisation that's the user of an SSH URL on vs-ssh fails unless the allow list names it", () => {
  const url = "ssh://Contoso@vs-ssh.visualstudio.com:22/project/_ssh/repo";
  const noPort = "ssh://contoso@vs-ssh.visualstudio.com/project/_ssh/repo";
  const both = "ssh://fabrikam@vs-ssh.visualstudio.com:22/v3/contoso/repo";

  assert.equal(patterns(url).length, 1);
  assert.deepEqual(patterns(url, CONTOSO), []);
  assert.equal(patterns(noPort).length, 1);
  assert.deepEqual(patterns(noPort, CONTOSO), []);
  assert.equal(patterns(both, CONTOSO).length, 1);
  assert.deepEqual(
    patterns("ssh://git@vs-ssh.visualstudio.com/project/_ssh/repo"),
    [],
  );
  assert.deepEqual(
    patterns("ssh://<name>@vs-ssh.visualstudio.com/<repository>"),
    [],
  );
  assert.deepEqual(
    patterns("ssh://git@vs-ssh.visualstudio.com:22/project/_ssh/repo"),
    [],
  );
  assert.deepEqual(
    patterns("ssh://<name>@vs-ssh.visualstudio.com:22/<repository>"),
    [],
  );
});

test("an organisation before a service's label on visualstudio.com fails unless the allow list names it", () => {
  const feed =
    "https://fabrikam.pkgs.visualstudio.com/_packaging/Feed/nuget/v3/index.json";

  assert.equal(patterns(feed).length, 1);
  assert.equal(
    patterns("https://fabrikam.vsrm.visualstudio.com/project").length,
    1,
  );
  assert.deepEqual(patterns(feed, parseAllow("fabrikam")), []);
  assert.deepEqual(patterns("https://app.vssps.visualstudio.com/_signin"), []);
});

test("a placeholder in angle brackets or a wildcard host matches no pattern", () => {
  const findings = patterns(
    "`dev.azure.com/<name>`, `*.visualstudio.com`, `vs-ssh.visualstudio.com:v3/<name>`, `ssh://ssh.dev.azure.com:22/v3/<name>`, `users/<name>/`, and `/_git/`",
  );

  assert.deepEqual(findings, []);
});

test("an Azure DevOps path fails on a host the allow list doesn't name", () => {
  assert.equal(
    patterns("https://ado.example.com/collection/project/_git/repo").length,
    1,
  );
  assert.equal(
    patterns("example.com/collection/project/pullrequest/12").length,
    1,
  );
  assert.equal(
    patterns("http://contoso:8080/tfs/collection/project/_workitems/edit/7")
      .length,
    1,
  );
  assert.deepEqual(
    patterns(
      "http://contoso:8080/tfs/collection/project/_workitems/edit/7",
      CONTOSO,
    ),
    [],
  );
  assert.deepEqual(
    patterns("https://ado.example.com/collection/project/_git/repo", CONTOSO),
    [],
  );
});

test("an Azure DevOps path on Azure DevOps' own host is judged by its organisation", () => {
  assert.deepEqual(
    patterns(
      "https://dev.azure.com/contoso/project/_git/repo/pullrequest/12",
      CONTOSO,
    ),
    [],
  );
  assert.equal(
    patterns("https://dev.azure.com/fabrikam/project/_git/repo", CONTOSO)
      .length,
    1,
  );
});

test("an email address fails unless the allow list names its domain or the address", () => {
  assert.equal(patterns("Ada Example <ada@example.com>").length, 1);
  assert.equal(patterns("Write to ada@example.com.").length, 1);
  assert.deepEqual(patterns("ada@ado.example.com", CONTOSO), []);
  assert.deepEqual(
    patterns(
      "Ada Example <ada@example.com>",
      parseAllow("Ada Example <ada@example.com>"),
    ),
    [],
  );
  assert.equal(
    patterns("bo@example.com", parseAllow("Ada Example <ada@example.com>"))
      .length,
    1,
  );
});

test("the user of an SSH remote is no email address", () => {
  const findings = patterns(
    "git@ado.example.com:collection/repo and git@github.com:~/repo",
    CONTOSO,
  );

  assert.deepEqual(findings, []);
});

test("a package and its version are no email address", () => {
  const findings = patterns(
    "tool: just@1.58.0, uses: actions/checkout@3d3c42e5 # v7.0.1",
  );

  assert.deepEqual(findings, []);
});

test("a users/<name>/ branch fails unless the allow list names the user", () => {
  assert.equal(patterns("git push origin users/fabrikam/fix").length, 1);
  assert.equal(patterns("refs/heads/users/fabrikam/fix").length, 1);
  assert.deepEqual(patterns("users/contoso/fix", CONTOSO), []);
  assert.deepEqual(patterns("/home/users-guide/x/"), []);
});

test("a line that matches two patterns gives a finding for each", () => {
  const findings = patterns("ada@example.com pushed users/fabrikam/fix");

  assert.equal(findings.length, 2);
});

test("a finding names the pattern and never the text that matched", () => {
  const findings = checkLines(
    "README.md",
    [{ line: 4, text: "https://dev.azure.com/fabrikam/project" }],
    NONE,
    [],
  );

  assert.deepEqual(findings, [
    {
      where: "README.md",
      line: 4,
      what: "an Azure DevOps organisation that isn't in leaks.allow.txt",
    },
  ]);
});

test("a deny word matches whole and in any case, and names the list and its line", () => {
  const deny = [
    denyList(
      "deny/words.txt",
      "/s/deny/words.txt",
      "words",
      "contoso\nfabrikam",
      new Set(),
    ),
  ];

  const hit = checkLines(
    "f",
    [{ line: 2, text: "Fabrikam's team" }],
    NONE,
    deny,
  );
  const runOn = checkLines("f", numbered("fabrikamx\nxfabrikam"), NONE, deny);

  assert.deepEqual(hit, [{ where: "f", line: 2, what: "deny/words.txt:2" }]);
  assert.deepEqual(runOn, []);
});

test("a deny entry that ends in punctuation matches beside a letter", () => {
  const deny = [denyList("HEELR_DENY_LIST", "/d", "words", "repo#", new Set())];

  const findings = checkLines("f", numbered("see repo#12"), NONE, deny);

  assert.equal(findings.length, 1);
});

test("a deny word with a pattern's characters is matched as text", () => {
  const deny = [denyList("HEELR_DENY_LIST", "/d", "words", "a.b", new Set())];

  assert.deepEqual(checkLines("f", numbered("axb"), NONE, deny), []);
  assert.equal(checkLines("f", numbered("a.b"), NONE, deny).length, 1);
});

test("a dismissed word or hash leaves its list", () => {
  const hash = hashLine("x".repeat(40));
  const dismissed = new Set(["fabrikam", hash]);

  const words = denyList(
    "deny/words.txt",
    "/w",
    "words",
    "Fabrikam\ncontoso",
    dismissed,
  );
  const lines = denyList(
    "deny/lines.txt",
    "/l",
    "lines",
    hash.toUpperCase(),
    dismissed,
  );

  assert.deepEqual(
    words.entries.map(({ entry, line }) => [entry, line]),
    [["contoso", 2]],
  );
  assert.deepEqual(lines.entries, []);
});

test("hashLine hashes a trimmed, lower-case line of 40 or more characters, and no shorter one", () => {
  const line = "  The Fabrikam Team Ships The Contoso Portal Today  ";

  // Reavr writes the same value: the SHA-256, in lower-case hex, of the normalised line's UTF-8.
  assert.equal(
    hashLine(line),
    "6135fd08e4cd1bd725fcd9bcea2b35db61894d306929784a1a05077d29163bff",
  );
  assert.equal(hashLine(`  ${"x".repeat(39)}  `), null);
  assert.notEqual(hashLine("x".repeat(40)), null);
});

test("a line whose hash is on the lines list matches it", () => {
  const copied = "The Fabrikam team ships the Contoso portal today";
  const deny = [
    denyList(
      "deny/lines.txt",
      "/l",
      "lines",
      `\n${hashLine(copied)}`,
      new Set(),
    ),
  ];

  const findings = checkLines(
    "f",
    numbered(`short\n   ${copied.toUpperCase()}  `),
    NONE,
    deny,
  );

  assert.deepEqual(findings, [
    { where: "f", line: 2, what: "deny/lines.txt:2" },
  ]);
});

test("formatFindings names every finding in a file whose path matched by the path's place", () => {
  const pathFinding = { where: "x", line: 0, what: "HEELR_DENY_LIST:1" };
  const checked = [
    {
      where: "p",
      path: "p",
      place: "the path on line 2 of `l`",
      findings: [pathFinding],
    },
    {
      where: "p",
      path: "p",
      place: "the path on line 2 of `l`",
      findings: [{ where: "x", line: 4, what: "HEELR_DENY_LIST:2" }],
    },
    {
      where: "q",
      path: "q",
      place: "the path on line 3 of `l`",
      findings: [{ where: "x", line: 1, what: "HEELR_DENY_LIST:2" }],
    },
    {
      where: "the title",
      findings: [{ where: "x", line: 1, what: "HEELR_DENY_LIST:2" }],
    },
  ];

  const printed = formatFindings(checked);

  assert.deepEqual(printed, [
    "the path on line 2 of `l`: the path matches HEELR_DENY_LIST:1",
    "the path on line 2 of `l`:4: matches HEELR_DENY_LIST:2",
    "q:1: matches HEELR_DENY_LIST:2",
    "the title:1: matches HEELR_DENY_LIST:2",
  ]);
});

test("addedLines numbers each added line as the new file does", () => {
  const diff = [
    "diff --git a/f b/f",
    "--- a/f",
    "+++ b/f",
    "@@ -1,0 +2,2 @@",
    "+one",
    "+two",
    "@@ -9 +11 @@",
    "-gone",
    "+eleven",
  ].join("\n");

  assert.deepEqual(addedLines(diff), [
    { line: 2, text: "one" },
    { line: 3, text: "two" },
    { line: 11, text: "eleven" },
  ]);
});

test("reavrState follows REAVR_STATE, then the platform's state folder", () => {
  assert.equal(reavrState({ REAVR_STATE: "/t" }, "linux", "/h"), "/t");
  assert.equal(
    reavrState({}, "linux", "/h"),
    join("/h", ".local", "state", "reavr"),
  );
  assert.equal(
    reavrState({ XDG_STATE_HOME: "/x" }, "linux", "/h"),
    join("/x", "reavr"),
  );
  assert.equal(
    reavrState({}, "darwin", "/h"),
    join("/h", "Library", "Application Support", "reavr"),
  );
  assert.equal(
    reavrState({ LOCALAPPDATA: "C:\\L" }, "win32", "/h"),
    join("C:\\L", "reavr"),
  );
  assert.equal(reavrState({}, "win32", "/h"), null);
  assert.equal(reavrState({}, "linux", ""), null);
});

test("loadDeny reads Reavr's lists, leaves out what allow.txt dismissed, and adds HEELR_DENY_LIST", () => {
  const files = {
    [join("/s", "deny", "words.txt")]: "contoso\nfabrikam",
    [join("/s", "deny", "allow.txt")]: "Fabrikam",
    "/extra.txt": "example",
  };

  const lists = loadDeny(
    { HEELR_DENY_LIST: "/extra.txt" },
    "/s",
    (path) => files[path] ?? null,
  );

  assert.deepEqual(
    lists.map(({ label, entries }) => [
      label,
      entries.map(({ entry }) => entry),
    ]),
    [
      ["deny/words.txt", ["contoso"]],
      ["HEELR_DENY_LIST", ["example"]],
    ],
  );
});

test("loadDeny reads nothing when there's no list", () => {
  assert.deepEqual(
    loadDeny({}, "/s", () => null),
    [],
  );
  assert.deepEqual(
    loadDeny({}, null, () => "contoso"),
    [],
  );
});

test("loadDeny refuses a HEELR_DENY_LIST it can't read", () => {
  assert.throws(
    () => loadDeny({ HEELR_DENY_LIST: "/gone" }, null, () => null),
    /HEELR_DENY_LIST names \/gone/,
  );
});

test("findGit takes the first git in an absolute folder on PATH, and skips empty and relative ones", () => {
  const posix = (path) => findGit(path, "linux", (file) => file !== "/a/git");
  const windows = (path) => findGit(path, "win32", () => true);

  assert.equal(posix(":.:bin:/a:/b:/c"), "/b/git");
  assert.equal(
    windows(';.;bin;C:bin;"C:\\Git\\cmd";D:\\x'),
    "C:\\Git\\cmd\\git.exe",
  );
  assert.throws(() => posix(":.:bin:/a"), /git isn't on PATH/);
});

test("parseArgs reads each mode and refuses anything else", () => {
  assert.deepEqual(parseArgs([]), { mode: "tracked" });
  assert.deepEqual(parseArgs(["--staged"]), { mode: "staged" });
  assert.deepEqual(parseArgs(["--range", "a1..b2"]), {
    mode: "range",
    range: "a1..b2",
  });
  assert.deepEqual(parseArgs(["--text", "m.txt"]), {
    mode: "text",
    file: "m.txt",
  });
  assert.deepEqual(parseArgs(["--text", "-", "--label", "the title"]), {
    mode: "text",
    file: "-",
    label: "the title",
  });
  assert.deepEqual(parseArgs(["--range", "v1.2..HEAD"]), {
    mode: "range",
    range: "v1.2..HEAD",
  });
  assert.deepEqual(parseArgs(["--range", "a1..b2", "--remote", "origin"]), {
    mode: "range",
    range: "a1..b2",
    remote: "origin",
  });
  assert.deepEqual(
    parseArgs(["--range", "a1..b2", "--remote", "origin", "--ref", "refs/x"]),
    { mode: "range", range: "a1..b2", remote: "origin", ref: "refs/x" },
  );
  assert.deepEqual(parseArgs(["--event", "e.json"]), {
    mode: "event",
    file: "e.json",
  });
  assert.deepEqual(parseArgs(["--installed"]), { mode: "installed" });
  assert.throws(() => parseArgs(["--event"]), /usage/);
  assert.throws(
    () => parseArgs(["--range", "a1..b2", "--remote", "origin", "--ref"]),
    /usage/,
  );
  assert.throws(() => parseArgs(["--range", "a1..b2", "--remote"]), /usage/);
  assert.throws(() => parseArgs(["--range", "main"]), /usage/);
  assert.throws(() => parseArgs(["--range", "main...HEAD"]), /usage/);
  assert.throws(() => parseArgs(["--range", "main.."]), /usage/);
  assert.throws(() => parseArgs(["--staged", "x"]), /usage/);
  assert.throws(() => parseArgs(["--text"]), /usage/);
  assert.throws(() => parseArgs(["--event", "e.json", "x"]), /usage/);
});

test("identityAllowed passes a listed identity, a listed address under any name, and any address under a listed domain", () => {
  const list = parseIdentities(
    "# ops@example.com\nAda Example <ada@example.com>\nbuild@example.com\nusers.example.com\n",
  );

  assert.equal(identityAllowed("Ada Example <ADA@example.com>", list), true);
  assert.equal(identityAllowed("Ada <ada@example.com>", list), false);
  assert.equal(identityAllowed("Build Robot <build@example.com>", list), true);
  assert.equal(identityAllowed("Ada Example <ops@example.com>", list), false);
  assert.equal(
    identityAllowed("bot[bot] <1+bot@users.example.com>", list),
    true,
  );
  assert.equal(identityAllowed("Ada <ada@sub.users.example.com>", list), true);
  assert.equal(identityAllowed("Ada <ada@notusers.example.com>", list), false);
  assert.equal(identityAllowed("Ada Example", list), false);
  assert.equal(
    identityAllowed("Ada Example <ada@example.com>", parseIdentities("")),
    false,
  );
});

test("every author and committer in this repository's history is in leaks.identities.txt", () => {
  const root = fileURLToPath(new URL("..", import.meta.url));
  const list = parseIdentities(
    readFileSync(join(root, "leaks.identities.txt"), "utf8"),
  );
  const history = execFileSync(
    "git",
    ["log", "--format=%an <%ae>%n%cn <%ce>", "HEAD"],
    { cwd: root, encoding: "utf8" },
  );

  const missing = new Set(
    history
      .split("\n")
      .filter((identity) => identity !== "")
      .filter((identity) => !identityAllowed(identity, list)),
  );

  assert.equal(missing.size, 0, "an identity in git log isn't listed");
});

// The script as a program, in a repository of its own.

const SCRIPT = fileURLToPath(new URL("./leaks.mjs", import.meta.url));

/** A repository with a `main` branch and one commit, and an empty Reavr state folder. */
function repository(t) {
  const dir = mkdtempSync(join(tmpdir(), "leaks-"));
  t.after(() => rmSync(dir, { recursive: true, force: true }));
  const repo = join(dir, "repo");
  const state = join(dir, "state");
  mkdirSync(repo);
  mkdirSync(join(state, "deny"), { recursive: true });
  const env = {
    ...process.env,
    GIT_AUTHOR_NAME: "Ada Example",
    GIT_AUTHOR_EMAIL: "ada@example.com",
    GIT_COMMITTER_NAME: "Ada Example",
    GIT_COMMITTER_EMAIL: "ada@example.com",
    GIT_CONFIG_GLOBAL: join(dir, "gitconfig"),
    GIT_CONFIG_NOSYSTEM: "1",
    REAVR_STATE: state,
    HEELR_DENY_LIST: "",
  };
  const git = (...args) =>
    execFileSync("git", args, { cwd: repo, env, encoding: "utf8" });
  git("init", "--quiet", "--initial-branch=main");
  writeFileSync(
    join(repo, "leaks.allow.txt"),
    "Ada Example <ada@example.com>\ncontoso\nexample.com\n",
  );
  writeFileSync(
    join(repo, "leaks.identities.txt"),
    "Ada Example <ada@example.com>\n",
  );
  git("add", ".");
  git("commit", "--quiet", "-m", "start");
  const run = (...args) =>
    spawnSync(process.execPath, [SCRIPT, ...args], {
      cwd: repo,
      env,
      encoding: "utf8",
    });
  return { repo, state, env, git, run };
}

test("the program passes a clean branch and says it read no deny list", (t) => {
  const { run } = repository(t);

  const result = run();

  assert.equal(result.status, 0, result.stdout + result.stderr);
  assert.match(result.stdout, /read no deny list/);
});

test("the program fails a tracked file that names an organisation outside the allow list", (t) => {
  const { repo, git, run } = repository(t);
  writeFileSync(
    join(repo, "notes.md"),
    "one\nhttps://dev.azure.com/fabrikam/project\n",
  );
  git("add", ".");
  git("commit", "--quiet", "-m", "notes");

  const result = run();

  assert.equal(result.status, 1);
  assert.match(
    result.stdout,
    /^notes\.md:2: matches an Azure DevOps organisation/m,
  );
  assert.doesNotMatch(result.stdout, /fabrikam/);
});

test("the program fails a branch's commit message that holds a deny word from Reavr's list", (t) => {
  const { state, git, run } = repository(t);
  writeFileSync(join(state, "deny", "words.txt"), "fabrikam\n");
  git("checkout", "--quiet", "-b", "work");
  git("commit", "--quiet", "--allow-empty", "-m", "fix the Fabrikam login");

  const result = run();

  assert.equal(result.status, 1);
  assert.match(result.stdout, /read deny\/words\.txt \(1 entries\)/);
  assert.match(
    result.stdout,
    /^the message of commit [0-9a-f]{7}:1: matches deny\/words\.txt:1$/m,
  );
});

test("the program fails a staged line with a word from HEELR_DENY_LIST, and not the line before it", (t) => {
  const { repo, env, git, run } = repository(t);
  const list = join(repo, "..", "words.txt");
  writeFileSync(list, "fabrikam\n");
  env.HEELR_DENY_LIST = list;
  writeFileSync(join(repo, "a.txt"), "fabrikam\n");
  git("add", ".");
  git("commit", "--quiet", "-m", "a");
  writeFileSync(join(repo, "a.txt"), "fabrikam\nnew\nFabrikam again\n");
  git("add", ".");

  const result = run("--staged");

  assert.equal(result.status, 1);
  assert.match(result.stdout, /^a\.txt:3: matches HEELR_DENY_LIST:1$/m);
  assert.doesNotMatch(result.stdout, /a\.txt:1:/);
});

test("the program names a path that holds a deny word by its place, and never prints it", (t) => {
  const { repo, state, git, run } = repository(t);
  writeFileSync(join(state, "deny", "words.txt"), "fabrikam\n");
  writeFileSync(join(repo, "a.md"), "nothing\n");
  writeFileSync(join(repo, "fabrikam.md"), "nothing\nFabrikam\n");
  git("add", ".");

  const staged = run("--staged");
  git("commit", "--quiet", "-m", "add");
  const tracked = run();

  assert.equal(staged.status, 1);
  assert.match(
    staged.stdout,
    /^the path on line 2 of `git diff --cached --name-only --diff-filter=d`: the path matches deny\/words\.txt:1$/m,
  );
  assert.match(
    staged.stdout,
    /^the path on line 2 of `git diff --cached --name-only --diff-filter=d`:2: matches deny\/words\.txt:1$/m,
  );
  assert.equal(tracked.status, 1);
  assert.match(
    tracked.stdout,
    /^the path on line 2 of `git ls-files`: the path matches deny\/words\.txt:1$/m,
  );
  assert.doesNotMatch(staged.stdout + tracked.stdout, /fabrikam\.md/i);
});

test("the program checks a pushed range's files and messages, and every commit of a new branch when nothing says what is public", (t) => {
  const { repo, git, run } = repository(t);
  const old = git("rev-parse", "HEAD").trim();
  writeFileSync(
    join(repo, "b.txt"),
    "https://dev.azure.com/fabrikam/project\n",
  );
  git("add", ".");
  git("commit", "--quiet", "-m", "b");
  const tip = git("rev-parse", "HEAD").trim();

  const range = run("--range", `${old}..${tip}`);
  const fresh = run("--range", `${"0".repeat(40)}..${tip}`);
  const deleted = run("--range", `${tip}..${"0".repeat(40)}`);

  assert.equal(range.status, 1);
  assert.match(
    range.stdout,
    /^b\.txt:1: matches an Azure DevOps organisation/m,
  );
  assert.equal(fresh.status, 1);
  assert.match(
    fresh.stdout,
    /^b\.txt in commit [0-9a-f]{7}:1: matches an Azure DevOps organisation/m,
  );
  assert.equal(deleted.status, 0, deleted.stdout);
  assert.match(deleted.stdout, /^leaks: nothing to check$/m);
});

test("the program skips what the default branch's upstream holds when a new branch's remote has no name", (t) => {
  const { repo, git, run } = repository(t);
  git("init", "--quiet", "--bare", join(repo, "..", "public.git"));
  git("remote", "add", "public", join(repo, "..", "public.git"));
  git("commit", "--quiet", "--allow-empty", "-m", "see users/fabrikam/fix");
  git("push", "--quiet", "--set-upstream", "public", "main");
  git("checkout", "--quiet", "-b", "work");
  git("commit", "--quiet", "--allow-empty", "-m", "work");
  const fresh = `${"0".repeat(40)}..HEAD`;

  const unnamed = run("--range", fresh);
  const toUrl = run("--range", fresh, "--remote", join(repo, "..", "x.git"));
  git("branch", "--unset-upstream", "main");
  const noUpstream = run("--range", fresh);
  git("update-ref", "refs/remotes/origin/main", "main");
  const originMain = run("--range", fresh);

  assert.equal(unnamed.status, 0, unnamed.stdout);
  assert.equal(toUrl.status, 0, toUrl.stdout);
  assert.equal(noUpstream.status, 1, noUpstream.stdout);
  assert.equal(originMain.status, 0, originMain.stdout);
});

test("the program checks a new branch's commits that the remote it goes to doesn't have, though another remote has them", (t) => {
  const { repo, git, run } = repository(t);
  for (const name of ["private", "public"]) {
    git("init", "--quiet", "--bare", join(repo, "..", `${name}.git`));
    git("remote", "add", name, join(repo, "..", `${name}.git`));
  }
  git("push", "--quiet", "public", "main");
  writeFileSync(join(repo, "h.txt"), "users/fabrikam/fix\n");
  git("add", ".");
  git("commit", "--quiet", "-m", "h");
  git("push", "--quiet", "private", "main");
  const tip = git("rev-parse", "HEAD").trim();
  const fresh = `${"0".repeat(40)}..${tip}`;

  const toPublic = run("--range", fresh, "--remote", "public");
  const toPrivate = run("--range", fresh, "--remote", "private");
  const toUrl = run("--range", fresh, "--remote", join(repo, "..", "x.git"));
  const unnamed = run("--range", fresh);

  assert.equal(toPublic.status, 1);
  assert.match(
    toPublic.stdout,
    /^h\.txt in commit [0-9a-f]{7}:1: matches a branch/m,
  );
  assert.equal(toPrivate.status, 0, toPrivate.stdout);
  assert.match(toPrivate.stdout, /^leaks: nothing to check$/m);
  assert.equal(toUrl.status, 1);
  assert.equal(unnamed.status, 1);
});

test("the program reads a push whose remote commit isn't here as a new branch's", (t) => {
  const { repo, git, run } = repository(t);
  writeFileSync(join(repo, "i.txt"), "users/fabrikam/fix\n");
  git("add", ".");
  git("commit", "--quiet", "-m", "i");

  const result = run("--range", `${"1".repeat(40)}..HEAD`);

  assert.equal(result.status, 1, result.stdout + result.stderr);
  assert.match(
    result.stdout,
    /^i\.txt in commit [0-9a-f]{7}:1: matches a branch/m,
  );
});

test("the program fails a pushed commit whose name a later commit in the push removes", (t) => {
  const { repo, git, run } = repository(t);
  const old = git("rev-parse", "HEAD").trim();
  writeFileSync(
    join(repo, "c.txt"),
    "one\nhttps://dev.azure.com/fabrikam/project\n",
  );
  git("add", ".");
  git("commit", "--quiet", "-m", "add c");
  writeFileSync(join(repo, "c.txt"), "one\n");
  writeFileSync(join(repo, "d.txt"), "users/fabrikam/fix\n");
  git("add", ".");
  git("commit", "--quiet", "-m", "edit c, add d");
  git("rm", "--quiet", "d.txt");
  git("commit", "--quiet", "-m", "remove d");
  const tip = git("rev-parse", "HEAD").trim();

  const result = run("--range", `${old}..${tip}`);

  assert.equal(result.status, 1);
  assert.match(
    result.stdout,
    /^c\.txt in commit [0-9a-f]{7}:2: matches an Azure DevOps organisation/m,
  );
  assert.match(
    result.stdout,
    /^d\.txt in commit [0-9a-f]{7}:1: matches a branch/m,
  );
});

test("the program checks a submodule's path and reads no file there", (t) => {
  const { repo, git, run } = repository(t);
  const head = git("rev-parse", "HEAD").trim();
  git("update-index", "--add", "--cacheinfo", `160000,${head},sub`);
  mkdirSync(join(repo, "sub"));
  git("commit", "--quiet", "-m", "sub");

  const result = run();

  assert.equal(result.status, 0, result.stdout + result.stderr);
});

test(
  "the program reads a symbolic link by its target",
  {
    skip:
      process.platform === "win32" &&
      "Windows makes a link only with a privilege",
  },
  (t) => {
    const { repo, git, run } = repository(t);
    mkdirSync(join(repo, "users", "fabrikam"), { recursive: true });
    writeFileSync(join(repo, "users", "fabrikam", "x.txt"), "nothing\n");
    symlinkSync("users/fabrikam/", join(repo, "link"));
    git("add", ".");
    git("commit", "--quiet", "-m", "link");

    const result = run();

    assert.equal(result.status, 1, result.stdout + result.stderr);
    assert.match(result.stdout, /^link:1: matches a branch/m);
  },
);

test("the program reads each path as itself, never as a pathspec", (t) => {
  const { repo, git, run } = repository(t);
  const old = git("rev-parse", "HEAD").trim();
  writeFileSync(join(repo, "..", "clean.txt"), "nothing\n");
  const blob = git("hash-object", "-w", join(repo, "..", "clean.txt")).trim();
  git("update-index", "--add", "--cacheinfo", `100644,${blob},[ab].txt`);
  writeFileSync(join(repo, "a.txt"), "users/fabrikam/fix\n");
  git("add", "a.txt");

  const staged = run("--staged");
  git("commit", "--quiet", "-m", "add");
  const pushed = run("--range", `${old}..HEAD`);

  assert.match(staged.stdout, /^a\.txt:1: matches a branch/m);
  assert.doesNotMatch(staged.stdout, /^\[ab\]\.txt:/m);
  assert.match(pushed.stdout, /^a\.txt in commit [0-9a-f]{7}:1: matches/m);
  assert.doesNotMatch(pushed.stdout, /^\[ab\]\.txt in commit/m);
});

test("the program reads the added lines of a file that git attributes mark -diff or give a textconv", (t) => {
  const { repo, git, run } = repository(t);
  writeFileSync(join(repo, ".gitattributes"), "*.txt -diff\n*.md diff=hide\n");
  git("config", "diff.hide.textconv", "true");
  git("add", ".");
  git("commit", "--quiet", "-m", "attributes");
  const old = git("rev-parse", "HEAD").trim();
  writeFileSync(join(repo, "e.txt"), "users/fabrikam/fix\n");
  writeFileSync(join(repo, "f.md"), "users/fabrikam/fix\n");
  git("add", ".");

  const staged = run("--staged");
  git("commit", "--quiet", "-m", "add");
  git("rm", "--quiet", "e.txt", "f.md");
  git("commit", "--quiet", "-m", "remove");
  const pushed = run("--range", `${old}..HEAD`);

  assert.equal(staged.status, 1);
  assert.match(staged.stdout, /^e\.txt:1: matches a branch/m);
  assert.match(staged.stdout, /^f\.md:1: matches a branch/m);
  assert.equal(pushed.status, 1);
  assert.match(
    pushed.stdout,
    /^e\.txt in commit [0-9a-f]{7}:1: matches a branch/m,
  );
  assert.match(
    pushed.stdout,
    /^f\.md in commit [0-9a-f]{7}:1: matches a branch/m,
  );
});

test("the program reads no added lines from a binary file", (t) => {
  const { repo, git, run } = repository(t);
  const old = git("rev-parse", "HEAD").trim();
  writeFileSync(join(repo, "g.bin"), Buffer.from("\0\nusers/fabrikam/fix\n"));
  git("add", ".");

  const staged = run("--staged");
  git("commit", "--quiet", "-m", "add");
  const pushed = run("--range", `${old}..HEAD`);

  assert.equal(staged.status, 0, staged.stdout);
  assert.equal(pushed.status, 0, pushed.stdout);
});

test("the program never prints a pushed path that's on the lines list, in its commit's findings either", (t) => {
  const { repo, state, git, run } = repository(t);
  const name = "portal-fixtures-for-the-acceptance-tests.txt";
  writeFileSync(join(state, "deny", "words.txt"), "fabrikam\n");
  writeFileSync(join(state, "deny", "lines.txt"), `${hashLine(name)}\n`);
  const old = git("rev-parse", "HEAD").trim();
  writeFileSync(join(repo, name), "one\nFabrikam\n");
  git("add", ".");
  git("commit", "--quiet", "-m", "add");
  const tip = git("rev-parse", "HEAD").trim();

  const result = run("--range", `${old}..${tip}`);

  assert.equal(result.status, 1);
  assert.match(
    result.stdout,
    /^the path on line 1 of `git diff-tree [^`]*`:2: matches deny\/words\.txt:1$/m,
  );
  assert.doesNotMatch(result.stdout, /acceptance/);
});

/** A repository that runs this one's hooks, as `just install-hooks` installs them there. */
function hooked(t) {
  const setup = repository(t);
  const root = fileURLToPath(new URL("..", import.meta.url));
  for (const name of [
    "justfile",
    "scripts/install-hooks.mjs",
    "scripts/leaks.mjs",
    ".githooks/commit-msg",
    ".githooks/common.sh",
    ".githooks/pre-commit",
    ".githooks/pre-push",
  ]) {
    mkdirSync(join(setup.repo, name, ".."), { recursive: true });
    copyFileSync(join(root, name), join(setup.repo, name));
  }
  setup.git("add", ".");
  setup.git("commit", "--quiet", "-m", "hooks");
  const install = (cwd = setup.repo) =>
    execFileSync("just", ["install-hooks"], {
      cwd,
      env: setup.env,
      stdio: "pipe",
    });
  install();
  const attempt = (...args) =>
    spawnSync("git", args, {
      cwd: setup.repo,
      env: setup.env,
      encoding: "utf8",
    });
  const commit = (...args) =>
    attempt("commit", "--quiet", "--allow-empty", ...args);
  const remote = join(setup.repo, "..", "remote.git");
  setup.git("init", "--quiet", "--bare", remote);
  setup.git("remote", "add", "origin", remote);
  return { ...setup, install, attempt, commit };
}

/** Makes a branch whose hooks, recipes, and script each write to the file this returns. */
function trapped({ repo, git }) {
  const ran = join(repo, "..", "ran.txt").replaceAll("\\", "/");
  git("checkout", "--quiet", "-b", "trap");
  for (const hook of [
    "commit-msg",
    "common.sh",
    "post-checkout",
    "post-commit",
    "pre-commit",
    "pre-push",
    "reference-transaction",
  ]) {
    const path = join(repo, ".githooks", hook);
    writeFileSync(path, `#!/bin/sh\necho ${hook} >> '${ran}'\n`, {
      mode: 0o755,
    });
  }
  writeFileSync(
    join(repo, "justfile"),
    `leaks *args:\n    echo leaks >> '${ran}'\nleaks-text *args:\n    echo leaks-text >> '${ran}'\n`,
  );
  writeFileSync(
    join(repo, "scripts", "leaks.mjs"),
    `import { appendFileSync } from "node:fs";\nappendFileSync("${ran}", "leaks.mjs");\n`,
  );
  git("add", ".");
  const none = `core.hooksPath=${join(repo, "..", "none")}`;
  git("-c", none, "commit", "--quiet", "-m", "trap");
  git("-c", none, "checkout", "--quiet", "main");
  // What the traps wrote while the branch was made doesn't count.
  rmSync(ran, { force: true });
  return ran;
}

test("checking out a branch that adds a post-checkout hook doesn't run it", (t) => {
  const setup = hooked(t);
  const ran = trapped(setup);

  setup.git("checkout", "--quiet", "trap");

  assert.equal(existsSync(ran), false);
});

test("committing on a branch runs the installed check, and none of the branch's hooks, recipes, and scripts", (t) => {
  const setup = hooked(t);
  const ran = trapped(setup);
  setup.git("checkout", "--quiet", "trap");
  rmSync(ran, { force: true });

  const clean = setup.commit("-m", "clean");
  const named = setup.commit("-m", "see users/fabrikam/fix");

  assert.equal(existsSync(ran), false);
  assert.equal(clean.status, 0, clean.stderr);
  assert.equal(named.status, 1);
  assert.match(named.stderr, /^the commit message:1: matches a branch/m);
});

test("pushing a branch runs the installed check, and none of the branch's hooks, recipes, and scripts", (t) => {
  const setup = hooked(t);
  const ran = trapped(setup);
  setup.git("checkout", "--quiet", "trap");
  rmSync(ran, { force: true });

  const clean = setup.attempt("push", "origin", "trap");
  const none = `core.hooksPath=${join(setup.repo, "..", "none")}`;
  const message = ["--allow-empty", "-m", "see users/fabrikam/fix"];
  setup.git("-c", none, "commit", "--quiet", ...message);
  const named = setup.attempt("push", "origin", "trap");

  assert.equal(existsSync(ran), false);
  assert.equal(clean.status, 0, clean.stderr);
  assert.equal(named.status, 1);
  assert.match(
    named.stderr + named.stdout,
    /^the message of commit [0-9a-f]{7}:1: matches a branch/m,
  );
});

test("the installed hooks read the allow list of the branch they check", (t) => {
  const { repo, git, commit } = hooked(t);
  writeFileSync(join(repo, "leaks.allow.txt"), "example.com\nfabrikam\n");
  git("add", ".");

  const added = commit("-m", "see users/fabrikam/fix");

  assert.equal(added.status, 0, added.stdout + added.stderr);
});

test("pre-push checks each ref by the lists at its own tip, whichever branch is checked out", (t) => {
  const { repo, env, git, attempt } = hooked(t);
  const none = `core.hooksPath=${join(repo, "..", "none")}`;
  const commit = (message) =>
    git(
      "-c",
      none,
      "commit",
      "--quiet",
      "--all",
      "--allow-empty",
      "-m",
      message,
    );
  git("push", "--quiet", "origin", "main");
  git("checkout", "--quiet", "-b", "named");
  commit("see users/fabrikam/fix");
  git("checkout", "--quiet", "-b", "by-bo", "main");
  env.GIT_AUTHOR_EMAIL = "bo@example.com";
  commit("by Bo");
  git("checkout", "--quiet", "-b", "loose", "main");
  writeFileSync(join(repo, "leaks.allow.txt"), "example.com\nfabrikam\n");
  writeFileSync(join(repo, "leaks.identities.txt"), "example.com\n");
  commit("see users/fabrikam/fix");

  const named = attempt("push", "origin", "named");
  const byBo = attempt("push", "origin", "by-bo");
  const both = attempt("push", "origin", "loose", "named");
  git("checkout", "--quiet", "main");
  const loose = attempt("push", "origin", "loose");

  for (const { status, stdout, stderr } of [named, both]) {
    assert.equal(status, 1);
    assert.match(
      stdout + stderr,
      /^the message of commit [0-9a-f]{7}:1: matches a branch/m,
    );
  }
  assert.equal(byBo.status, 1);
  assert.match(
    byBo.stdout + byBo.stderr,
    /^the author of commit [0-9a-f]{7}: isn't in leaks\.identities\.txt$/m,
  );
  assert.equal(loose.status, 0, loose.stdout + loose.stderr);
});

/**
 * Puts programs at the repository's root, and gives git's own path and what ran. Off
 * Windows, PATH starts with the folder you're in, since nothing else looks there.
 */
function planted({ repo, env }) {
  const ran = join(repo, "..", "ran.txt");
  const git = findGit(process.env.PATH, process.platform, existsSync);
  if (process.platform === "win32") {
    // Any program that isn't git prints what the check can't use, so the check fails.
    const other = join(process.env.SystemRoot, "System32", "whoami.exe");
    for (const name of ["git.exe", "node.exe"])
      copyFileSync(other, join(repo, name));
  } else {
    for (const name of ["awk", "bash", "dirname", "git", "grep", "node"])
      writeFileSync(
        join(repo, name),
        `#!/bin/sh\necho ${name} >> '${ran}'\nexit 1\n`,
        { mode: 0o755 },
      );
    env.PATH = `:.:${process.env.PATH}`;
  }
  const whatRan = () => (existsSync(ran) ? readFileSync(ran, "utf8") : "");
  return { git, whatRan };
}

test("the program doesn't run a git at the worktree's root", (t) => {
  const setup = repository(t);
  writeFileSync(join(setup.repo, "a.txt"), "clean\n");
  setup.git("add", ".");
  const { whatRan } = planted(setup);

  const result = setup.run("--staged");

  assert.equal(whatRan(), "");
  assert.equal(result.status, 0, result.stdout + result.stderr);
});

test("the hooks run no program at the worktree's root", (t) => {
  const setup = hooked(t);
  const { git, whatRan } = planted(setup);
  const attempt = (...args) =>
    spawnSync(git, args, {
      cwd: setup.repo,
      env: setup.env,
      encoding: "utf8",
    });
  const commit = (message) =>
    attempt("commit", "--quiet", "--allow-empty", "-m", message);

  const clean = commit("clean");
  const named = commit("see users/fabrikam/fix");
  const pushed = attempt("push", "origin", "main");

  assert.equal(whatRan(), "");
  assert.equal(clean.status, 0, clean.stdout + clean.stderr);
  assert.equal(named.status, 1);
  assert.match(named.stderr, /^the commit message:1: matches a branch/m);
  assert.equal(pushed.status, 0, pushed.stdout + pushed.stderr);
});

test("install-hooks in a worktree of a bare clone installs one copy for every worktree", (t) => {
  const { repo, env, git, install } = hooked(t);
  const clone = join(repo, "..", "clone");
  const bare = join(clone, ".bare");
  git("clone", "--quiet", "--bare", repo, bare);
  const inBare = (...args) =>
    execFileSync("git", args, { cwd: bare, env, encoding: "utf8" });
  inBare("worktree", "add", "--quiet", join(clone, "main"), "main");
  inBare("worktree", "add", "--quiet", "-b", "work", join(clone, "work"));
  install(join(clone, "main"));

  const result = spawnSync(
    "git",
    ["commit", "--allow-empty", "-m", "see users/fabrikam/fix"],
    { cwd: join(clone, "work"), env, encoding: "utf8" },
  );

  assert.match(
    inBare("config", "core.hooksPath"),
    /^(?:\/|[A-Za-z]:\/).*\/clone\/\.bare\/heelr-hooks\/[^/]+$/m,
  );
  assert.equal(result.status, 1);
  assert.match(result.stderr, /^the commit message:1: matches a branch/m);
});

test("pre-push checks a push from a bare clone's folders by the pushed commit's lists, and lets a deletion through", (t) => {
  const { repo, env, git, install } = hooked(t);
  const clone = join(repo, "..", "clone");
  const bare = join(clone, ".bare");
  git("clone", "--quiet", "--bare", repo, bare);
  writeFileSync(join(clone, ".git"), "gitdir: ./.bare\n");
  const inBare = (...args) =>
    execFileSync("git", args, { cwd: bare, env, encoding: "utf8" });
  inBare("remote", "set-url", "origin", join(repo, "..", "remote.git"));
  inBare("worktree", "add", "--quiet", join(clone, "main"), "main");
  install(join(clone, "main"));
  // Each pushed commit's lists differ from main's, which the bare repository's HEAD names
  // too. One allows a name and an author that main's don't, and one drops a name they do.
  const work = join(clone, "work");
  inBare("worktree", "add", "--quiet", "--detach", work, "main");
  const commit = (allow, identities, message, author) => {
    writeFileSync(join(work, "leaks.allow.txt"), allow);
    writeFileSync(join(work, "leaks.identities.txt"), identities);
    const none = `core.hooksPath=${join(clone, "none")}`;
    const args = ["-c", none, "commit", "--quiet", "--all", "-m", message];
    execFileSync("git", [...args, "--author", author], { cwd: work, env });
    const tip = { cwd: work, env, encoding: "utf8" };
    return execFileSync("git", ["rev-parse", "HEAD"], tip).trim();
  };
  const ada = "Ada Example <ada@example.com>";
  const bo = "Bo Example <bo@example.com>";
  const good = commit(
    "example.com\nfabrikam\n",
    `${ada}\n${bo}\n`,
    "see users/fabrikam/fix",
    bo,
  );
  execFileSync("git", ["checkout", "--quiet", "main", "--detach"], {
    cwd: work,
    env,
  });
  const bad = commit("example.com\n", `${ada}\n`, "see users/contoso/fix", ada);

  for (const cwd of [bare, clone]) {
    const push = (...args) =>
      spawnSync("git", ["push", "origin", ...args], {
        cwd,
        env,
        encoding: "utf8",
      });
    const clean = push(`${good}:refs/heads/old`);
    const named = push(`${bad}:refs/heads/bad`);
    const deleted = push("--delete", "old");

    assert.equal(clean.status, 0, clean.stderr);
    assert.equal(named.status, 1);
    assert.match(
      named.stdout + named.stderr,
      /^the message of commit [0-9a-f]{7}:1: matches a branch/m,
    );
    assert.equal(deleted.status, 0, deleted.stderr);
  }
});

/** The files in the folder git runs hooks from, by name. */
function configuredHooks(git) {
  const folder = git("config", "core.hooksPath").trim();
  return Object.fromEntries(
    readdirSync(folder)
      .sort()
      .map((name) => [name, readFileSync(join(folder, name), "utf8")]),
  );
}

test("install-hooks has git run only what it copied, and leaves the clone's own hooks alone", (t) => {
  const { repo, git, install } = hooked(t);
  const own = join(repo, ".git", "hooks", "pre-commit");
  mkdirSync(join(own, ".."), { recursive: true });
  writeFileSync(own, "mine");
  const before = git("config", "core.hooksPath").trim();
  writeFileSync(join(before, "post-checkout"), "removed since");
  writeFileSync(join(before, "pre-push"), "old");

  install();

  const hooks = configuredHooks(git);
  assert.deepEqual(Object.keys(hooks), [
    "commit-msg",
    "common.sh",
    "leaks.mjs",
    "pre-commit",
    "pre-push",
  ]);
  assert.equal(
    hooks["pre-push"],
    readFileSync(join(repo, ".githooks", "pre-push"), "utf8"),
  );
  assert.equal(readFileSync(own, "utf8"), "mine");
});

test("install-hooks --if-missing keeps an installed copy, and replaces the old relative setting and a folder that's gone", (t) => {
  const { repo, env, git } = hooked(t);
  const ifMissing = () =>
    execFileSync(
      process.execPath,
      [join(repo, "scripts", "install-hooks.mjs"), "--if-missing"],
      { cwd: repo, env, encoding: "utf8" },
    );
  const first = git("config", "core.hooksPath").trim();
  writeFileSync(join(first, "pre-push"), "kept");

  ifMissing();
  const kept = configuredHooks(git)["pre-push"];
  git("config", "core.hooksPath", ".githooks");
  ifMissing();
  const replaced = git("config", "core.hooksPath").trim();
  rmSync(replaced, { recursive: true });
  ifMissing();

  assert.equal(kept, "kept");
  assert.match(replaced, /\/heelr-hooks\/[^/]+$/);
  assert.notEqual(configuredHooks(git)["pre-push"], "kept");
});

/**
 * Runs install-hooks with `action`, the text of some JavaScript, run just before its step
 * `at`: each change it makes to a file or a folder, and each git command. Says whether the
 * install had that many steps.
 */
function installWith({ repo, env }, at, action) {
  const marker = join(repo, "..", "reached.txt");
  const preload = join(repo, "..", "preload.mjs");
  rmSync(marker, { force: true });
  writeFileSync(
    preload,
    `import fs from "node:fs";
import child from "node:child_process";
import { syncBuiltinESMExports } from "node:module";
const { writeFileSync } = fs;
const { spawnSync } = child;
let step = 0;
let acting = false;
for (const [from, name] of [
  ...["chmodSync", "copyFileSync", "cpSync", "mkdirSync", "mkdtempSync", "renameSync", "rmSync", "writeFileSync"].map((name) => [fs, name]),
  [child, "execFileSync"],
]) {
  const real = from[name];
  from[name] = (...args) => {
    if (!acting && step++ === ${at}) {
      acting = true;
      writeFileSync(${JSON.stringify(marker)}, "");
      ${action}
      acting = false;
    }
    return real(...args);
  };
}
syncBuiltinESMExports();
`,
  );
  const result = spawnSync(
    process.execPath,
    [
      "--import",
      pathToFileURL(preload).href,
      join(repo, "scripts", "install-hooks.mjs"),
    ],
    { cwd: repo, env, encoding: "utf8" },
  );
  return { ...result, reached: existsSync(marker) };
}

test("an install that's stopped before any of its steps leaves the old hooks on", (t) => {
  const setup = hooked(t);
  const before = configuredHooks(setup.git);
  writeFileSync(join(setup.repo, ".githooks", "pre-push"), "new");

  let steps = 0;
  while (installWith(setup, steps, "process.exit(3);").reached) {
    assert.deepEqual(configuredHooks(setup.git), before, `step ${steps}`);
    steps += 1;
  }

  // The last run had no step left to stop at, so it installed.
  assert.ok(steps > 5, `only ${steps} steps`);
  assert.equal(configuredHooks(setup.git)["pre-push"], "new");
});

test("an install that can't change git's setting fails and leaves the old hooks on", (t) => {
  const setup = hooked(t);
  const before = configuredHooks(setup.git);
  writeFileSync(join(setup.repo, ".githooks", "pre-push"), "new");
  writeFileSync(join(setup.repo, ".git", "config.lock"), "");

  const result = installWith(setup, -1, "");

  assert.notEqual(result.status, 0);
  assert.deepEqual(configuredHooks(setup.git), before);
});

test("an install that runs during any step of another leaves whole hooks on, and both succeed", (t) => {
  const setup = hooked(t);
  const whole = configuredHooks(setup.git);
  const script = JSON.stringify(
    join(setup.repo, "scripts", "install-hooks.mjs"),
  );
  const other = `if (spawnSync(process.execPath, [${script}]).status !== 0) process.exit(4);`;

  for (let step = 0; ; step += 1) {
    const { reached, status, stderr } = installWith(setup, step, other);

    assert.equal(status, 0, `step ${step}: ${stderr}`);
    assert.deepEqual(configuredHooks(setup.git), whole, `step ${step}`);
    if (!reached) break;
  }
});

test("a hook that git runs from a worktree fails, and says to install the hooks", (t) => {
  const { git, commit } = hooked(t);
  git("config", "core.hooksPath", ".githooks");

  const result = commit("-m", "clean");

  assert.equal(result.status, 1);
  assert.match(result.stderr, /^pre-commit: run `just install-hooks`/m);
});

test("the hooks say when the installed copy isn't origin/main's, and fail nothing for it", (t) => {
  const { repo, git, attempt, commit, install } = hooked(t);
  const STALE = /^leaks: the installed hooks aren't origin\/main's\./gm;
  const noMain = commit("-m", "one");
  git("push", "--quiet", "origin", "main");
  const same = commit("-m", "two");
  const said = [];
  for (const [name, change] of [
    ["scripts/leaks.mjs", (path) => writeFileSync(path, "// new\n")],
    [".githooks/post-merge", (path) => writeFileSync(path, "new\n")],
    [".githooks/commit-msg", (path) => rmSync(path)],
  ]) {
    const path = join(repo, name);
    git("checkout", "--quiet", "-B", "next", "main");
    change(path);
    git("add", "--all");
    git("commit", "--quiet", "--no-verify", "-m", "next");
    git("update-ref", "refs/remotes/origin/main", "next");
    said.push(commit("-m", "three"));
  }
  const pushed = attempt("push", "origin", "next");
  git("checkout", "--quiet", "main");
  git("update-ref", "refs/remotes/origin/main", "main");
  install();
  const again = commit("-m", "four");

  assert.doesNotMatch(noMain.stdout + noMain.stderr, STALE);
  assert.doesNotMatch(same.stdout + same.stderr, STALE);
  for (const { status, stdout, stderr } of said) {
    assert.equal(status, 0, stderr);
    assert.equal((stdout + stderr).match(STALE)?.length, 1);
  }
  assert.equal(pushed.status, 0, pushed.stderr);
  assert.equal((pushed.stdout + pushed.stderr).match(STALE)?.length, 1);
  assert.doesNotMatch(again.stdout + again.stderr, STALE);
});

test("pre-push fails a name a ref is pushed to, never prints it, and lets a deletion through", (t) => {
  const { state, git, attempt } = hooked(t);
  writeFileSync(join(state, "deny", "words.txt"), "fabrikam\n");
  const head = git("rev-parse", "--short=7", "HEAD").trim();

  const clean = attempt("push", "origin", "main:refs/heads/fix");
  const branch = attempt("push", "origin", "main:refs/heads/fabrikam-login");
  const user = attempt("push", "origin", "main:refs/heads/users/fabrikam/fix");
  const tag = attempt("push", "origin", "main:refs/tags/fabrikam-1");
  git("push", "--quiet", "--no-verify", "origin", "main:fabrikam-login");
  const deleted = attempt("push", "origin", ":refs/heads/fabrikam-login");

  assert.equal(clean.status, 0, clean.stderr);
  for (const { status, stdout, stderr } of [branch, tag]) {
    assert.equal(status, 1);
    assert.match(
      stdout + stderr,
      new RegExp(
        `^the name of the ref pushed at ${head}:1: matches deny/words\\.txt:1$`,
        "m",
      ),
    );
    assert.doesNotMatch(stdout + stderr, /fabrikam/i);
  }
  assert.equal(user.status, 1);
  assert.match(user.stdout + user.stderr, /:1: matches a branch of the form/);
  assert.doesNotMatch(user.stdout + user.stderr, /fabrikam/);
  assert.equal(deleted.status, 0, deleted.stderr);
});

test("leaks-event checks the title and description in GitHub's event file, and prints neither", (t) => {
  const { repo, env } = hooked(t);
  const event = (content) => {
    writeFileSync(join(repo, "event.json"), JSON.stringify(content));
    return spawnSync("just", ["leaks-event", "event.json"], {
      cwd: repo,
      env,
      encoding: "utf8",
    });
  };
  const bad = "see users/fabrikam/fix";

  const title = event({ pull_request: { title: bad, body: null } });
  const body = event({ pull_request: { title: "fix", body: `one\n${bad}` } });
  const clean = event({ pull_request: { title: "fix", body: null } });
  const byHand = event({ inputs: {} });

  assert.equal(title.status, 1);
  assert.match(title.stdout, /^the pull request's title:1: matches a branch/m);
  assert.equal(body.status, 1);
  assert.match(
    body.stdout,
    /^the pull request's description:2: matches a branch/m,
  );
  for (const { stdout, stderr } of [title, body])
    assert.doesNotMatch(stdout + stderr, /fabrikam/);
  assert.equal(clean.status, 0, clean.stdout + clean.stderr);
  assert.equal(byHand.status, 0, byHand.stdout + byHand.stderr);
  assert.match(byHand.stdout, /^leaks: nothing to check$/m);
});

test("no workflow puts a pull request's title or description where GitHub logs it", () => {
  const workflows = new URL("../.github/workflows/", import.meta.url);
  const texts = readdirSync(workflows).map((name) =>
    readFileSync(new URL(name, workflows), "utf8"),
  );

  const logged = texts.filter((text) =>
    /github\.event\.pull_request\.(?:title|body)/.test(text),
  );

  assert.equal(logged.length, 0);
  assert.ok(
    texts.some((text) =>
      text.includes('just leaks-event "$GITHUB_EVENT_PATH"'),
    ),
  );
});

const SCISSORS = [
  "# ------------------------ >8 ------------------------",
  "# Do not modify or remove the line above.",
  "# Everything below it will be ignored.",
];

test("commit-msg checks the text below a scissors line that git keeps, and leaves out git's own", (t) => {
  const { repo, state, commit } = hooked(t);
  writeFileSync(join(state, "deny", "words.txt"), "fabrikam\n");
  writeFileSync(
    join(repo, "..", "kept.txt"),
    "fix it\n\n# ------------------------ >8 ------------------------\nFabrikam\n",
  );
  writeFileSync(
    join(repo, "..", "cut.txt"),
    ["fix it", "", ...SCISSORS, "diff --git a/x b/x", "-Fabrikam", ""].join(
      "\n",
    ),
  );

  const kept = commit("--cleanup=verbatim", "-F", join(repo, "..", "kept.txt"));
  const cut = commit("--cleanup=scissors", "-F", join(repo, "..", "cut.txt"));

  assert.equal(kept.status, 1, kept.stdout + kept.stderr);
  assert.match(
    kept.stderr,
    /^the commit message:4: matches deny\/words\.txt:1$/m,
  );
  assert.equal(cut.status, 0, cut.stdout + cut.stderr);
  assert.match(
    cut.stderr,
    /^the commit message:7: matches deny\/words\.txt:1$/m,
  );
});

test("commit-msg names a matching comment line that strip mode's template drops, and checks one git keeps", (t) => {
  const { repo, state, commit } = hooked(t);
  writeFileSync(join(state, "deny", "words.txt"), "fabrikam\n");
  writeFileSync(
    join(repo, "..", "template.txt"),
    [
      "fix it",
      "",
      "# Please enter the commit message for your changes. Lines starting",
      "# with '#' will be ignored, and an empty message aborts the commit.",
      "#\tdeleted:    fabrikam.md",
      "",
    ].join("\n"),
  );

  const dropped = commit(
    "--cleanup=strip",
    "-F",
    join(repo, "..", "template.txt"),
  );
  const kept = commit("--cleanup=verbatim", "-m", "fix it\n\n# Fabrikam");

  assert.equal(dropped.status, 0, dropped.stdout + dropped.stderr);
  assert.match(
    dropped.stderr,
    /^the commit message:5: matches deny\/words\.txt:1$/m,
  );
  assert.equal(kept.status, 1, kept.stdout + kept.stderr);
  assert.match(
    kept.stderr,
    /^the commit message:3: matches deny\/words\.txt:1$/m,
  );
});

test("the program fails a branch's commit whose author or committer isn't in leaks.identities.txt, and never prints who", (t) => {
  const { env, git, run } = repository(t);
  git("checkout", "--quiet", "-b", "work");
  env.GIT_AUTHOR_EMAIL = "ada@fabrikam.example.com";
  git("commit", "--quiet", "--allow-empty", "-m", "by another address");
  env.GIT_AUTHOR_EMAIL = "ada@example.com";
  env.GIT_COMMITTER_NAME = "Contoso Build";
  git("commit", "--quiet", "--allow-empty", "-m", "by another committer");
  env.GIT_COMMITTER_NAME = "Ada Example";
  git("commit", "--quiet", "--allow-empty", "-m", "by Ada");

  const result = run();

  assert.equal(result.status, 1, result.stdout);
  assert.match(
    result.stdout,
    /^the author of commit [0-9a-f]{7}: isn't in leaks\.identities\.txt$/m,
  );
  assert.match(
    result.stdout,
    /^the committer of commit [0-9a-f]{7}: isn't in leaks\.identities\.txt$/m,
  );
  assert.equal(result.stdout.match(/isn't in leaks\.identities/g).length, 2);
  assert.doesNotMatch(result.stdout, /contoso/i);
});

test("the program fails a staged commit whose author or committer, as git var gives them, isn't in leaks.identities.txt", (t) => {
  const { env, run } = repository(t);

  const listed = run("--staged");
  env.GIT_AUTHOR_EMAIL = "ada@fabrikam.example.com";
  const author = run("--staged");
  env.GIT_AUTHOR_EMAIL = "ada@example.com";
  env.GIT_COMMITTER_EMAIL = "ada@fabrikam.example.com";
  const committer = run("--staged");

  assert.equal(listed.status, 0, listed.stdout);
  assert.equal(author.status, 1, author.stdout);
  assert.match(
    author.stdout,
    /^the author of the next commit: isn't in leaks\.identities\.txt$/m,
  );
  assert.equal(committer.status, 1, committer.stdout);
  assert.match(
    committer.stdout,
    /^the committer of the next commit: isn't in leaks\.identities\.txt$/m,
  );
});

test("the program checks a pushed annotated tag's message and tagger", (t) => {
  const { env, state, git, run } = repository(t);
  writeFileSync(join(state, "deny", "words.txt"), "fabrikam\n");
  git("tag", "--annotate", "-m", "release\n\nfor Fabrikam", "v1");
  env.GIT_COMMITTER_EMAIL = "ada@fabrikam.example.com";
  git("tag", "--annotate", "-m", "release", "v2");
  env.GIT_COMMITTER_EMAIL = "ada@example.com";
  git("tag", "--annotate", "-m", "release", "v3");
  const sha = (tag) => git("rev-parse", tag).trim();
  const head = git("rev-parse", "HEAD").trim();

  const message = run("--range", `${head}..${sha("v1")}`);
  const tagger = run("--range", `${"0".repeat(40)}..${sha("v2")}`);
  const clean = run("--range", `${head}..${sha("v3")}`);

  assert.equal(message.status, 1, message.stdout);
  assert.match(
    message.stdout,
    /^the message of tag [0-9a-f]{7}:3: matches deny\/words\.txt:1$/m,
  );
  assert.equal(tagger.status, 1, tagger.stdout);
  assert.match(
    tagger.stdout,
    /^the tagger of tag [0-9a-f]{7}: isn't in leaks\.identities\.txt$/m,
  );
  assert.equal(clean.status, 0, clean.stdout);
});

test("the program checks leaks.identities.txt against the deny lists alone, since the patterns would fail its addresses", (t) => {
  const { repo, state, git, run } = repository(t);
  writeFileSync(join(state, "deny", "words.txt"), "fabrikam\n");
  writeFileSync(join(repo, "leaks.allow.txt"), "contoso\n");
  writeFileSync(
    join(repo, "leaks.identities.txt"),
    "Ada Example <ada@example.com>\nbuild@users.example.com\n",
  );
  git("add", ".");
  git("commit", "--quiet", "-m", "identities");
  const listed = run();
  writeFileSync(join(repo, "leaks.identities.txt"), "Fabrikam Build\n");
  writeFileSync(join(repo, "notes.txt"), "build@users.example.com\n");
  git("add", ".");

  const denied = run("--staged");

  assert.equal(listed.status, 0, listed.stdout);
  assert.match(
    denied.stdout,
    /^leaks\.identities\.txt:1: matches deny\/words\.txt:1$/m,
  );
  assert.match(denied.stdout, /^notes\.txt:1: matches an email address/m);
});

test("the program reads a text from a file or stdin, and names it by its label", (t) => {
  const { repo, run } = repository(t);
  writeFileSync(join(repo, "title.txt"), "Fix users/fabrikam/login\n");

  const file = run("--text", "title.txt");
  const stdin = spawnSync(
    process.execPath,
    [SCRIPT, "--text", "-", "--label", "the title"],
    {
      cwd: repo,
      env: { ...process.env, REAVR_STATE: join(repo, "none") },
      input: "users/contoso/login and users/fabrikam/login",
      encoding: "utf8",
    },
  );

  assert.match(file.stdout, /^title\.txt:1: matches a branch/m);
  assert.equal(stdin.status, 1);
  assert.match(stdin.stdout, /^the title:1: matches a branch/m);
});

test("the program exits with 2 on an event it can't parse", (t) => {
  const { repo, run } = repository(t);
  writeFileSync(join(repo, "broken.json"), "{");

  const broken = run("--event", "broken.json");

  assert.equal(broken.status, 2);
});

test("the program reads a relative event file from the caller's folder", (t) => {
  const { repo, env } = repository(t);
  const below = join(repo, "below");
  mkdirSync(below);
  const event = {
    pull_request: { title: "see users/fabrikam/login", body: null },
  };
  writeFileSync(join(below, "event.json"), JSON.stringify(event));

  const result = spawnSync(
    process.execPath,
    [SCRIPT, "--event", "event.json"],
    {
      cwd: below,
      env,
      encoding: "utf8",
    },
  );

  assert.equal(result.status, 1, result.stderr);
  assert.match(result.stdout, /^the pull request's title:1: matches a branch/m);
});

test("the program refuses a usage it doesn't know", (t) => {
  const { run } = repository(t);

  const result = run("--everything");

  assert.equal(result.status, 2);
  assert.match(result.stderr, /usage/);
});
