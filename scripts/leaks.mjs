// The leak check: fails when work data, a name from an employer's provider, reaches a file,
// a commit message, or a pull request's text here. PLAN.md: Work data designs it, and
// docs/leaks.md says what's built. `just leaks`, `just leaks-text`, and `just leaks-event`
// run it. The git hooks run the copy `just install-hooks` made, so it imports nothing but
// Node's own modules.
//
// A match prints the file, the line, and which pattern or which list entry matched, and
// never the text, so a CI log doesn't repeat it.

import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import {
  accessSync,
  constants,
  lstatSync,
  readdirSync,
  readFileSync,
  readlinkSync,
  statSync,
} from "node:fs";
import { homedir } from "node:os";
import { join, posix, resolve, win32 } from "node:path";

/** The file at the repository's root that holds the invented names and public domains. */
export const ALLOW_FILE = "leaks.allow.txt";

/**
 * The file at the repository's root that holds who may author, commit, or tag here. It's
 * apart from the allow list, so the addresses it holds pass nowhere in a file.
 */
export const IDENTITIES_FILE = "leaks.identities.txt";

/** A line shorter than this, trimmed, isn't hashed: too many short lines are shared. */
export const HASHED_LINE_LENGTH = 40;

/** What a pull request's `--range` gives as the old commit of a branch that's new. */
const NO_COMMIT = /^0+$/;

/** What a worker reads when the check fails. */
export const ON_MATCH =
  "leaks: work data might have reached this repository. Remove it from the file or the message. A match that isn't work data is the engineer's to dismiss: an agent ends its turn here and says so.";

/**
 * The entries of a list file, one a line, with their line numbers. Blank lines are skipped.
 * @param {string} text
 * @returns {{ entry: string, line: number }[]}
 */
export function parseList(text) {
  return text
    .split(/\r?\n/)
    .map((raw, index) => ({ entry: raw.trim(), line: index + 1 }))
    .filter(({ entry }) => entry !== "");
}

/**
 * The allow list: names, hosts, and domains, and the email addresses its lines hold, such as
 * the one in `Ada Example <ada@example.com>`. Each is lower case. A line that starts with `#`
 * is a comment.
 * @param {string} text
 * @returns {{ names: Set<string>, emails: Set<string> }}
 */
export function parseAllow(text) {
  const names = new Set();
  const emails = new Set();
  for (const { entry } of parseList(text)) {
    if (entry.startsWith("#")) continue;
    const lower = entry.toLowerCase();
    const email = /<([^<>\s]+@[^<>\s]+)>/.exec(lower);
    if (email) {
      emails.add(email[1]);
    } else if (lower.includes("@")) {
      emails.add(lower);
    } else {
      names.add(lower);
    }
  }
  return { names, emails };
}

/**
 * The identity list: each line a whole identity, such as `Ada Example <ada@example.com>`,
 * an address that may go with any name, or a domain whose addresses may. Each is lower
 * case. A line that starts with `#` is a comment.
 * @param {string} text
 * @returns {{ identities: Set<string>, emails: Set<string>, domains: Set<string> }}
 */
export function parseIdentities(text) {
  const list = { identities: new Set(), emails: new Set(), domains: new Set() };
  for (const { entry } of parseList(text)) {
    if (entry.startsWith("#")) continue;
    const identity = splitIdentity(entry);
    if (identity) list.identities.add(`${identity.name} <${identity.email}>`);
    else if (entry.includes("@")) list.emails.add(entry.toLowerCase());
    else list.domains.add(entry.toLowerCase());
  }
  return list;
}

/** The name and address of `Name <address>`, each lower case, or null. */
function splitIdentity(text) {
  const match = /^(.*?)\s*<([^<>\s]+@[^<>\s]+)>$/.exec(text.trim());
  return match
    ? { name: match[1].toLowerCase(), email: match[2].toLowerCase() }
    : null;
}

/**
 * Whether the identity list lets an author, a committer, or a tagger through.
 * @param {string} identity as `Name <address>`
 * @param {ReturnType<typeof parseIdentities>} list
 */
export function identityAllowed(identity, list) {
  const split = splitIdentity(identity);
  if (!split) return false;
  const { name, email } = split;
  return (
    list.identities.has(`${name} <${email}>`) ||
    list.emails.has(email) ||
    hostAllowed(email.slice(email.lastIndexOf("@") + 1), list.domains)
  );
}

/**
 * Whether the allow list holds a host or a domain, or a domain it's under.
 * @param {string} host
 * @param {Set<string>} names
 */
export function hostAllowed(host, names) {
  const parts = host.toLowerCase().split(".");
  // The host, then each domain it's under, down to the one above the top level.
  for (let i = 0; i < Math.max(parts.length - 1, 1); i++) {
    if (names.has(parts.slice(i).join("."))) return true;
  }
  return false;
}

/** The first labels of visualstudio.com hosts that are Microsoft's, and name no organisation. */
const MICROSOFT_LABELS = new Set(["app", "www", "marketplace"]);

/** Whether a host is Azure DevOps Services', whose path names the organisation. */
function isAzureDevOps(host) {
  const lower = host.toLowerCase();
  return (
    lower === "dev.azure.com" ||
    lower === "ssh.dev.azure.com" ||
    lower.endsWith(".visualstudio.com")
  );
}

/**
 * The patterns a line can match without any list of real names. Each finds the name or host
 * it judges, and says whether the allow list lets it through.
 * @type {{ name: string, regex: RegExp, allowed: (match: RegExpExecArray, allow: { names: Set<string>, emails: Set<string> }) => boolean }[]}
 */
export const PATTERNS = [
  {
    name: "an Azure DevOps organisation that isn't in leaks.allow.txt",
    // A port can follow the host. An SSH remote names the organisation only after `v3`, as
    // in `ssh.dev.azure.com:v3/<name>` and `ssh://ssh.dev.azure.com:22/v3/<name>`.
    regex:
      /(?:(?<![\w-])ssh\.dev\.azure\.com(?::v3|(?::\d+)?\/v3)|(?<![\w.-])dev\.azure\.com(?::\d+)?)\/([A-Za-z0-9][\w.-]*)/gi,
    allowed: (match, allow) => allow.names.has(match[1].toLowerCase()),
  },
  {
    name: "an Azure DevOps organisation that isn't in leaks.allow.txt",
    // The host's first label is the organisation, also before a service's label, as in
    // `<name>.pkgs.visualstudio.com`. The SSH host `vs-ssh` names it after the host, as
    // `vs-ssh.visualstudio.com:v3/<name>`, and Microsoft's own hosts name none.
    regex:
      /(?<![\w.-])([A-Za-z0-9][A-Za-z0-9-]*)(?:\.[A-Za-z0-9-]+)*\.visualstudio\.com(?::v3\/([A-Za-z0-9][\w.-]*))?/gi,
    allowed: (match, allow) => {
      const label = match[1].toLowerCase();
      if (label === "vs-ssh")
        return !match[2] || allow.names.has(match[2].toLowerCase());
      return MICROSOFT_LABELS.has(label) || allow.names.has(label);
    },
  },
  {
    name: "an Azure DevOps organisation that isn't in leaks.allow.txt",
    // An SSH URL on `vs-ssh` names the organisation after `v3`, as in
    // `ssh://vs-ssh.visualstudio.com/v3/<name>/<repository>`, or as the user, as in
    // `ssh://<name>@vs-ssh.visualstudio.com:22/<repository>`, with or without the port. `git`
    // is no organisation there, and a user such as `<name>` or `$USER` is a placeholder.
    regex:
      /ssh:\/\/(?:([^\s@/:]*)(?::[^\s@/]*)?@)?vs-ssh\.visualstudio\.com(?::\d+)?\/(?:v3\/([A-Za-z0-9][\w.-]*))?/gi,
    allowed: ([, user, name], allow) => {
      const named = name ? [name] : [];
      if (/^[a-z0-9]/i.test(user ?? "") && user.toLowerCase() !== "git")
        named.push(user);
      return named.every((one) => allow.names.has(one.toLowerCase()));
    },
  },
  {
    name: "an Azure DevOps path on a host that isn't in leaks.allow.txt",
    // A host after `//` or a user's `@` can be a bare name on a network, such as a server on
    // premises. Elsewhere it needs a dot. Azure DevOps Services' own hosts are judged by their
    // organisation, above.
    regex:
      /(?:\/\/(?:[^\s@/]+@)?([A-Za-z0-9][\w.-]*)|(?<![\w.-])((?:[A-Za-z0-9-]+\.)+[A-Za-z]{2,}))(?::\d+)?(?:\/[^\s/]+)*?\/(?:_git\/|pullrequest\/\d+|_workitems\/edit\/\d+)/gi,
    allowed: (match, allow) => {
      const host = match[1] ?? match[2];
      return isAzureDevOps(host) || hostAllowed(host, allow.names);
    },
  },
  {
    name: "an email address on a domain that isn't in leaks.allow.txt",
    // A user before an SSH remote's `:path`, as in `git@<host>:<path>`, or a URL's host, as
    // in `ssh://git@<host>/`, is no address. The domain runs to its end, so a shorter one
    // can't stand in for it.
    regex:
      /(?<![\w.%+-]|:\/\/)([A-Za-z0-9][\w.%+-]*)@((?:[A-Za-z0-9-]+\.)+[A-Za-z]{2,})(?![\w-]|\.[A-Za-z0-9]|:[\w~/])/g,
    allowed: (match, allow) =>
      allow.emails.has(`${match[1]}@${match[2]}`.toLowerCase()) ||
      hostAllowed(match[2], allow.names),
  },
  {
    name: "a branch of the form users/<name>/ whose name isn't in leaks.allow.txt",
    regex: /(?<![\w.-])users\/([A-Za-z0-9][\w.-]*)\//g,
    allowed: (match, allow) => allow.names.has(match[1].toLowerCase()),
  },
];

/**
 * The SHA-256 that `deny/lines.txt` holds for a line, or null for a line too short to hash.
 * @param {string} line
 * @returns {string | null}
 */
export function hashLine(line) {
  const normal = line.trim().toLowerCase();
  if (normal.length < HASHED_LINE_LENGTH) return null;
  return createHash("sha256").update(normal, "utf8").digest("hex");
}

/**
 * A word from a list, to match whole: an end that's a letter or a digit mustn't run on into one.
 * @param {string} word
 */
function wordRegex(word) {
  const escaped = word.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  const before = /^[\p{L}\p{N}]/u.test(word) ? "(?<![\\p{L}\\p{N}])" : "";
  const after = /[\p{L}\p{N}]$/u.test(word) ? "(?![\\p{L}\\p{N}])" : "";
  return new RegExp(`${before}${escaped}${after}`, "iu");
}

/**
 * A list of words or line hashes, as the check reads it.
 * @typedef {{ label: string, path: string, kind: "words" | "lines", entries: { entry: string, line: number, regex?: RegExp }[] }} DenyList
 */

/**
 * Builds a deny list from a file's text, leaving out what `deny/allow.txt` dismissed.
 * @param {string} label what a match names, such as `deny/words.txt`
 * @param {string} path
 * @param {"words" | "lines"} kind
 * @param {string} text
 * @param {Set<string>} dismissed lower-case words and hashes
 * @returns {DenyList}
 */
export function denyList(label, path, kind, text, dismissed) {
  const entries = parseList(text)
    .filter(({ entry }) => !dismissed.has(entry.toLowerCase()))
    .map(({ entry, line }) =>
      kind === "words"
        ? { entry, line, regex: wordRegex(entry) }
        : { entry: entry.toLowerCase(), line },
    );
  return { label, path, kind, entries };
}

/**
 * A matched line: where it is, and what matched, which is a pattern or a list entry. A line
 * of null is a whole unit, such as an identity.
 * @typedef {{ where: string, line: number | null, what: string }} Finding
 */

/**
 * The findings in some lines.
 * @param {string} where a file's path, or what the text is, such as a commit's message
 * @param {{ line: number, text: string }[]} lines
 * @param {{ names: Set<string>, emails: Set<string> }} allow
 * @param {DenyList[]} deny
 * @param {typeof PATTERNS} [patterns] the patterns to run, all of them unless given
 * @returns {Finding[]}
 */
export function checkLines(where, lines, allow, deny, patterns = PATTERNS) {
  /** @type {Finding[]} */
  const findings = [];
  for (const { line, text } of lines) {
    for (const pattern of patterns) {
      for (const match of text.matchAll(pattern.regex)) {
        if (!pattern.allowed(match, allow)) {
          findings.push({ where, line, what: pattern.name });
          break;
        }
      }
    }
    const hash = deny.some((list) => list.kind === "lines")
      ? hashLine(text)
      : null;
    for (const list of deny) {
      for (const entry of list.entries) {
        const hit =
          list.kind === "words" ? entry.regex.test(text) : entry.entry === hash;
        if (hit)
          findings.push({ where, line, what: `${list.label}:${entry.line}` });
      }
    }
  }
  return findings;
}

/**
 * What a run prints for its findings. A path that matched is work data itself, so every
 * finding in a unit with that path names it by its place in a listing instead.
 * @param {{ where: string, path?: string, place?: string, findings: Finding[] }[]} checked
 * @returns {string[]}
 */
export function formatFindings(checked) {
  const matched = new Set(
    checked
      .filter(
        ({ path, findings }) =>
          path !== undefined && findings.some(({ line }) => line === 0),
      )
      .map(({ path }) => path),
  );
  return checked.flatMap(({ where, path, place, findings }) => {
    const shown = path !== undefined && matched.has(path) ? place : where;
    return findings.map(({ line, what }) =>
      line === null
        ? `${shown}: ${what}`
        : line === 0
          ? `${shown}: the path matches ${what}`
          : `${shown}:${line}: matches ${what}`,
    );
  });
}

/**
 * The lines of a text, numbered from 1.
 * @param {string} text
 */
export function numbered(text) {
  return text
    .split(/\r?\n/)
    .map((line, index) => ({ line: index + 1, text: line }));
}

/**
 * The lines a diff with no context adds, numbered as they are in the new file.
 * @param {string} diff the output of `git diff -U0` for one file
 * @returns {{ line: number, text: string }[]}
 */
export function addedLines(diff) {
  const lines = [];
  let next = 0;
  let inHunk = false;
  for (const raw of diff.split("\n")) {
    const hunk = /^@@ -\d+(?:,\d+)? \+(\d+)(?:,\d+)? @@/.exec(raw);
    if (hunk) {
      next = Number(hunk[1]);
      inHunk = true;
    } else if (inHunk && raw.startsWith("+")) {
      lines.push({ line: next, text: raw.slice(1) });
      next += 1;
    }
  }
  return lines;
}

/**
 * Reavr's state folder, as PLAN.md: Reavr's state places it.
 * @param {Record<string, string | undefined>} env
 * @param {string} platform as `process.platform` gives it
 * @param {string} home
 * @returns {string | null}
 */
export function reavrState(env, platform, home) {
  if (env.REAVR_STATE) return env.REAVR_STATE;
  if (platform === "win32")
    return env.LOCALAPPDATA ? join(env.LOCALAPPDATA, "reavr") : null;
  if (!home) return null;
  if (platform === "darwin")
    return join(home, "Library", "Application Support", "reavr");
  return join(env.XDG_STATE_HOME || join(home, ".local", "state"), "reavr");
}

/**
 * The deny lists on this machine: Reavr's, and the file `HEELR_DENY_LIST` names.
 * @param {Record<string, string | undefined>} env
 * @param {string | null} state Reavr's state folder
 * @param {(path: string) => string | null} read a file's text, or null when there's none
 * @returns {DenyList[]}
 */
export function loadDeny(env, state, read) {
  // Step 2 of Phase 3 adds the check of deny/dismissed.jsonl: an entry in allow.txt whose
  // latest record isn't an `add` fails, as the engineer's to confirm.
  const dismissed = new Set();
  if (state) {
    const allow = read(join(state, "deny", "allow.txt"));
    for (const { entry } of parseList(allow ?? ""))
      dismissed.add(entry.toLowerCase());
  }
  /** @type {DenyList[]} */
  const lists = [];
  if (state) {
    for (const [name, kind] of /** @type {const} */ ([
      ["words.txt", "words"],
      ["lines.txt", "lines"],
    ])) {
      const path = join(state, "deny", name);
      const text = read(path);
      if (text !== null)
        lists.push(denyList(`deny/${name}`, path, kind, text, dismissed));
    }
  }
  if (env.HEELR_DENY_LIST) {
    const text = read(env.HEELR_DENY_LIST);
    if (text === null)
      throw new Error(
        `HEELR_DENY_LIST names ${env.HEELR_DENY_LIST}, which can't be read`,
      );
    lists.push(
      denyList(
        "HEELR_DENY_LIST",
        env.HEELR_DENY_LIST,
        "words",
        text,
        dismissed,
      ),
    );
  }
  return lists;
}

/**
 * Parses the command line.
 * @param {string[]} args
 * @returns {{ mode: "tracked" } | { mode: "staged" } | { mode: "installed" } | { mode: "event", file: string } | { mode: "range", range: string, remote?: string, ref?: string } | { mode: "text", file: string, label?: string }}
 */
export function parseArgs(args) {
  const [first, second, third, fourth, ...rest] = args;
  const usage =
    "usage: leaks.mjs [--staged | --range <old>..<new> [--remote <name or url> [--ref <the name it's pushed to>]] | --text <file, or - for stdin> [--label <what it is>] | --event <GitHub's event file> | --installed]";
  if (first === undefined) return { mode: "tracked" };
  if (first === "--staged" && second === undefined) return { mode: "staged" };
  if (first === "--installed" && second === undefined)
    return { mode: "installed" };
  if (first === "--event" && second && third === undefined)
    return { mode: "event", file: second };
  if (first === "--range" && second && /^(?!.*\.\.\.).+?\.\..+$/.test(second)) {
    if (third === undefined) return { mode: "range", range: second };
    if (third === "--remote" && fourth && rest.length === 0)
      return { mode: "range", range: second, remote: fourth };
    if (
      third === "--remote" &&
      fourth &&
      rest[0] === "--ref" &&
      rest[1] &&
      rest.length === 2
    )
      return { mode: "range", range: second, remote: fourth, ref: rest[1] };
  }
  if (first === "--text" && second && third === undefined)
    return { mode: "text", file: second };
  if (
    first === "--text" &&
    second &&
    third === "--label" &&
    fourth &&
    rest.length === 0
  ) {
    return { mode: "text", file: second, label: fourth };
  }
  throw new Error(usage);
}

/**
 * Git's path, from the first absolute folder on PATH that holds it. An empty or a relative
 * entry is a place in the worktree, where a branch can put a git of its own, and Windows
 * looks in the current folder before PATH when a program is started by its name alone.
 * @param {string} path PATH's value
 * @param {string} platform as `process.platform` gives it
 * @param {(file: string) => boolean} isProgram
 */
export function findGit(path, platform, isProgram) {
  const { delimiter, isAbsolute, join } = platform === "win32" ? win32 : posix;
  const found = path
    .split(delimiter)
    // Windows lets an entry stand in quotes.
    .map((entry) => (platform === "win32" ? entry.replaceAll('"', "") : entry))
    .filter((entry) => isAbsolute(entry))
    .map((entry) => join(entry, platform === "win32" ? "git.exe" : "git"))
    .find(isProgram);
  if (!found) throw new Error("git isn't on PATH");
  return found;
}

/** Whether a path is a file this user can run. */
function isProgram(file) {
  try {
    accessSync(file, constants.X_OK);
    return statSync(file).isFile();
  } catch {
    return false;
  }
}

/** @type {string | undefined} git's path, once it's found */
let gitPath;

/** Starts git by its path, and returns what it prints. */
function runGit(args, options) {
  gitPath ??= findGit(process.env.PATH ?? "", process.platform, isProgram);
  return execFileSync(gitPath, args, options);
}

/**
 * Runs git, and returns what it prints. Each path is read as itself, since a file's name
 * can hold a pathspec's wildcard or magic, such as `*` or `:(exclude)`.
 */
function git(args, options = {}) {
  return runGit(args, {
    encoding: "utf8",
    maxBuffer: 1 << 30,
    env: { ...process.env, GIT_LITERAL_PATHSPECS: "1" },
    ...options,
  });
}

/** The root of the worktree the check runs in, or null in a bare repository. */
function worktree() {
  if (git(["rev-parse", "--is-inside-work-tree"]).trim() !== "true")
    return null;
  return git(["rev-parse", "--show-toplevel"]).trim();
}

/** Whether a revision names a commit here. */
function hasCommit(rev) {
  try {
    git(["rev-parse", "--verify", "--quiet", `${rev}^{commit}`], {
      stdio: ["ignore", "pipe", "ignore"],
    });
    return true;
  } catch {
    return false;
  }
}

/** Whether bytes are text: a NUL in the first 8000 marks a binary file, as git decides. */
function isText(bytes) {
  return !bytes.subarray(0, 8000).includes(0);
}

/**
 * How a patch is asked for: as text whatever git attributes say, since `-diff` or a
 * `textconv` would hide the added lines. `blob` and `isText` decide what's binary instead.
 */
const PATCH = ["-U0", "--text", "--no-textconv", "--no-ext-diff", "--no-color"];

/** The bytes of a blob, such as `<commit>:<path>`, or null when there's none. */
function blob(spec) {
  try {
    return runGit(["cat-file", "blob", spec], {
      stdio: ["ignore", "pipe", "ignore"],
      maxBuffer: 1 << 30,
    });
  } catch {
    return null;
  }
}

/** Whether a blob is there, and text. */
function isTextBlob(spec) {
  const bytes = blob(spec);
  return bytes !== null && isText(bytes);
}

/** The NUL-separated names git prints with -z. */
function names(output) {
  return output.split("\0").filter((name) => name !== "");
}

/** The commits `git rev-list` prints, one a line. */
function commitsOf(output) {
  return output.split("\n").filter((commit) => commit !== "");
}

/**
 * What one mode checks: each unit is a name and its lines.
 * @returns {{ where: string, lines: { line: number, text: string }[] }[]}
 */
function gather(options) {
  const units = [];
  // A path is checked as a line of its own. Its place in a listing names it in a finding,
  // since a path that matched is work data itself.
  // `where` can say more than the path, such as the commit its lines come from.
  const path = (name, place, lines, where = name) => {
    units.push({ where, path: name, place, lines: [{ line: 0, text: name }] });
    units.push({ where, path: name, place, lines });
  };
  const file = (where, place, bytes) =>
    path(where, place, isText(bytes) ? numbered(bytes.toString("utf8")) : []);
  // An identity is checked whole against its own list, and never printed.
  const identity = (where, text) =>
    units.push({ where, identity: text, lines: [] });
  const messages = (commits) => {
    for (const commit of commits) {
      const short = commit.slice(0, 7);
      const format = "--format=%an <%ae>%x00%cn <%ce>%x00%B";
      const [author, committer, message] = git([
        "log",
        "-1",
        format,
        commit,
      ]).split("\0");
      identity(`the author of commit ${short}`, author);
      identity(`the committer of commit ${short}`, committer);
      units.push({
        where: `the message of commit ${short}`,
        lines: numbered(message),
      });
    }
  };
  if (options.mode === "tracked") {
    // A symbolic link is read by its target, as git stores it. A submodule's folder has
    // only its path checked.
    names(git(["ls-files", "-z"])).forEach((name, index) => {
      const place = placeIn(index, "git ls-files");
      const stat = lstatOrNull(name);
      if (stat?.isSymbolicLink())
        file(name, place, Buffer.from(readlinkSync(name)));
      else if (stat?.isFile()) file(name, place, readFileSync(name));
      else if (stat) path(name, place, []);
    });
    const base = ["main", "origin/main"].find(hasCommit);
    if (!base)
      throw new Error(
        "no main or origin/main here, so the branch's commit messages can't be found",
      );
    messages(commitsOf(git(["rev-list", `${base}..HEAD`])));
  } else if (options.mode === "staged") {
    // `git var` gives who the next commit is by, as git will record it.
    for (const [who, variable] of [
      ["author", "GIT_AUTHOR_IDENT"],
      ["committer", "GIT_COMMITTER_IDENT"],
    ]) {
      const ident = git(["var", variable])
        .trim()
        .replace(/ \d+ [+-]\d{4}$/, "");
      identity(`the ${who} of the next commit`, ident);
    }
    const listing = ["diff", "--cached", "--name-only", "--diff-filter=d"];
    names(git([...listing, "-z"])).forEach((name, index) => {
      const diff = git(["diff", "--cached", ...PATCH, "--", name]);
      path(
        name,
        placeIn(index, `git ${listing.join(" ")}`),
        isTextBlob(`:${name}`) ? addedLines(diff) : [],
      );
    });
  } else if (options.mode === "range") {
    const at = options.range.indexOf("..");
    const [old, tip] = [
      options.range.slice(0, at),
      options.range.slice(at + 2),
    ];
    if (NO_COMMIT.test(tip)) return units;
    // The name the ref is pushed to is public too. A finding names it by its commit.
    if (options.ref !== undefined)
      units.push({
        where: `the name of the ref pushed at ${tip.slice(0, 7)}`,
        lines: numbered(options.ref.replace(/^refs\/(?:heads|tags)\//, "")),
      });
    // A branch that's new to the remote has no old commit: its commits are those the remote
    // it goes to doesn't have, by its branches here. Another remote's history is no guide,
    // since a commit on a private remote can go to a public one. A remote with no name has no
    // branches here, so the default branch's upstream stands for what's public, and with
    // none every commit is checked. An old commit that isn't here, as after a force push
    // without a fetch, is read the same way.
    const named =
      options.remote !== undefined &&
      git(["remote"]).split("\n").includes(options.remote);
    const upstream = ["main@{upstream}", "origin/main"].find(hasCommit);
    const listed =
      !NO_COMMIT.test(old) && hasCommit(old)
        ? [`${old}..${tip}`]
        : named
          ? [tip, "--not", `--remotes=${options.remote}`]
          : upstream
            ? [tip, "--not", upstream]
            : [tip];
    const commits = commitsOf(git(["rev-list", ...listed]));
    // Each commit's own added lines, so a name that a later commit in the push removes
    // still fails: the earlier commit carries it to the remote. A merge is read against
    // its first parent.
    const tree = ["diff-tree", "-r", "--root", "--diff-merges=first-parent"];
    /** @type {Map<string, string>} each path's place in the first commit that changed it */
    const changed = new Map();
    for (const commit of commits) {
      const listing = [
        ...tree,
        "--no-commit-id",
        "--name-only",
        "--diff-filter=d",
      ];
      names(git([...listing, "-z", commit])).forEach((name, index) => {
        const short = commit.slice(0, 7);
        const place = placeIn(index, `git ${listing.join(" ")} ${short}`);
        if (!changed.has(name)) changed.set(name, place);
        const diff = git([...tree, "-p", ...PATCH, commit, "--", name]);
        const lines = isTextBlob(`${commit}:${name}`) ? addedLines(diff) : [];
        path(name, place, lines, `${name} in commit ${short}`);
      });
    }
    // The whole of each file at the tip, as the push leaves it.
    for (const [name, place] of changed) {
      const bytes = blob(`${tip}:${name}`);
      if (bytes) file(name, place, bytes); // Else a later commit removed it.
    }
    messages(commits);
    // A pushed annotated tag carries a message and a tagger of its own.
    if (git(["cat-file", "-t", tip]).trim() === "tag") {
      const raw = git(["cat-file", "tag", tip]);
      const split = raw.indexOf("\n\n");
      const header = split === -1 ? raw : raw.slice(0, split);
      const short = git(["rev-parse", tip]).trim().slice(0, 7);
      const tagger = /^tagger (.*>) \d+ [+-]\d{4}$/m.exec(header);
      identity(`the tagger of tag ${short}`, tagger ? tagger[1] : "");
      units.push({
        where: `the message of tag ${short}`,
        lines: split === -1 ? [] : numbered(raw.slice(split + 2)),
      });
    }
  } else if (options.mode === "event") {
    const pull = JSON.parse(readFileSync(options.file, "utf8")).pull_request;
    // An event with no pull request, such as a run by hand, has nothing to check. GitHub
    // gives null for an empty description.
    if (pull) {
      for (const [where, text] of [
        ["the pull request's title", pull.title],
        ["the pull request's description", pull.body],
      ])
        units.push({ where, lines: numbered(text ?? "") });
    }
  } else {
    const text = readFileSync(options.file === "-" ? 0 : options.file, "utf8");
    units.push({ where: options.label ?? options.file, lines: numbered(text) });
  }
  return units;
}

/**
 * Whether the folder this copy of the script is in holds the hooks and the script that
 * `origin/main` does, by git's object ids. True with no `origin/main` to compare with.
 */
function installedIsMain() {
  if (!hasCommit("origin/main")) return true;
  const tree = ["ls-tree", "--full-tree", "-z", "origin/main", "--"];
  const onMain = names(git([...tree, ".githooks/", "scripts/leaks.mjs"])).map(
    (entry) => {
      // `<mode> <type> <id>`, a tab, then the path.
      const [about, path] = entry.split("\t");
      const id = about.split(" ")[2];
      return `${path.slice(path.lastIndexOf("/") + 1)} ${id}`;
    },
  );
  const files = readdirSync(import.meta.dirname);
  const paths = files.map((name) => join(import.meta.dirname, name));
  const ids = git(["hash-object", "--no-filters", "--", ...paths]).split("\n");
  const here = files.map((name, index) => `${name} ${ids[index]}`);
  return onMain.sort().join("\n") === here.sort().join("\n");
}

/** Where a path is in what a git command lists, one path a line. */
function placeIn(index, command) {
  return `the path on line ${index + 1} of \`${command}\``;
}

/** What `lstat` says of a path, or null when there's nothing there. */
function lstatOrNull(path) {
  try {
    return lstatSync(path);
  } catch {
    return null;
  }
}

/** Reads a file's text, or null when there's none. */
function readOrNull(path) {
  try {
    return readFileSync(path, "utf8");
  } catch {
    return null;
  }
}

/**
 * Runs the check, prints what it read and what matched, and returns the exit code.
 * @param {string[]} args
 */
export function main(args) {
  let options;
  try {
    options = parseArgs(args);
  } catch (error) {
    console.error(error.message);
    return 2;
  }
  if (options.mode === "installed") {
    // It only tells the engineer, so nothing here fails a commit or a push.
    let same = false;
    try {
      same = installedIsMain();
    } catch {
      // What can't be compared is reported as different.
    }
    if (!same)
      console.log(
        "leaks: the installed hooks aren't origin/main's. The engineer updates them: pull main, then run `just install-hooks` in its worktree.",
      );
    return 0;
  }
  // A push can start in a bare repository, which has no worktree. Every other check needs one.
  let root;
  try {
    root = worktree();
    if (root === null && options.mode !== "range")
      throw new Error("no worktree here, so run it in one");
  } catch (error) {
    console.error(`leaks: ${error.message}`);
    return 2;
  }
  // The lists are those of the repository the check runs in, wherever the file it reads is. A
  // range's come from its new commit, because a push can send a branch that isn't checked
  // out, and one branch's lists mustn't let another's names through.
  const list = (name) => {
    if (options.mode !== "range") return readOrNull(join(root, name)) ?? "";
    const tip = options.range.slice(options.range.indexOf("..") + 2);
    return blob(`${tip}:${name}`)?.toString("utf8") ?? "";
  };
  const allow = parseAllow(list(ALLOW_FILE));
  const identities = parseIdentities(list(IDENTITIES_FILE));
  let deny;
  try {
    deny = loadDeny(
      process.env,
      reavrState(process.env, process.platform, homedir()),
      readOrNull,
    );
  } catch (error) {
    console.error(`leaks: ${error.message}`);
    return 2;
  }
  if (deny.length === 0) {
    console.log(
      "leaks: read no deny list, so only the patterns ran. Reavr writes deny/words.txt in its state folder, and HEELR_DENY_LIST names a file of words.",
    );
  } else {
    for (const list of deny)
      console.log(
        `leaks: read ${list.label} (${list.entries.length} entries) from ${list.path}`,
      );
  }
  // Step 2 of Phase 3 adds `reavr seen` here, which reports a changed deny/allow.txt or
  // Reavr setting as news.
  let units;
  try {
    // A file given to --text is read from where the caller is, before the check moves to the root.
    if (options.mode === "text") {
      options.label ??= options.file === "-" ? "stdin" : options.file;
      if (options.file !== "-") options.file = resolve(options.file);
    }
    if (options.mode === "event") options.file = resolve(options.file);
    if (root !== null) process.chdir(root);
    units = gather(options);
  } catch (error) {
    console.error(`leaks: ${error.message}`);
    return 2;
  }
  const checked = units.map((unit) => ({
    ...unit,
    findings:
      unit.identity === undefined
        ? checkLines(
            unit.where,
            unit.lines,
            allow,
            deny,
            // The identity list holds addresses that pass nowhere else, so only the deny
            // lists read it.
            unit.path === IDENTITIES_FILE ? [] : PATTERNS,
          )
        : identityAllowed(unit.identity, identities)
          ? []
          : [
              {
                where: unit.where,
                line: null,
                what: `isn't in ${IDENTITIES_FILE}`,
              },
            ],
  }));
  const printed = formatFindings(checked);
  for (const line of printed) console.log(line);
  if (printed.length > 0) {
    console.log(ON_MATCH);
    return 1;
  }
  console.log(
    units.length === 0
      ? "leaks: nothing to check"
      : `leaks: no work data found in ${describe(options)}`,
  );
  return 0;
}

/** What a passing run checked, in words. */
function describe(options) {
  switch (options.mode) {
    case "tracked":
      return "the tracked files or the branch's commit messages";
    case "staged":
      return "the staged lines";
    case "range":
      return `the files and messages of ${options.range}`;
    case "event":
      return "the pull request's title or description";
    default:
      return options.label ?? options.file;
  }
}

if (import.meta.main) {
  process.exitCode = main(process.argv.slice(2));
}
