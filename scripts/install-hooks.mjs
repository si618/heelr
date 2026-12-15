// Copies the hooks in .githooks/, and the script they run, to a folder in the clone's common
// git folder, and points core.hooksPath at it. Git then runs the copy in every worktree, and
// never a file that the checked-out branch holds. `just install-hooks` runs it, and
// `just install` does with --if-missing. docs/leaks.md says more.

import { execFileSync } from "node:child_process";
import {
  chmodSync,
  copyFileSync,
  existsSync,
  mkdirSync,
  readdirSync,
  renameSync,
  rmSync,
} from "node:fs";
import { basename, join } from "node:path";

const git = (...args) =>
  execFileSync("git", args, { encoding: "utf8" }).trimEnd();

/** What core.hooksPath is here, or an empty string for none. */
function hooksPath() {
  try {
    return git("config", "--get", "core.hooksPath");
  } catch {
    return "";
  }
}

const common = git("rev-parse", "--path-format=absolute", "--git-common-dir");
// A folder of its own, so a hook of yours in the clone's hooks/ is never overwritten. Git
// takes the path with forward slashes on Windows too, as rev-parse prints it.
const installed = `${common}/heelr-hooks`;

if (
  process.argv[2] === "--if-missing" &&
  hooksPath() === installed &&
  existsSync(installed)
) {
  // `just install` runs in each new worktree, whose branch can hold hooks nobody has read.
  console.log(`install-hooks: kept the hooks in ${installed}`);
} else {
  const root = join(import.meta.dirname, "..");
  const hooks = join(root, ".githooks");
  const files = readdirSync(hooks).map((name) => join(hooks, name));
  // The new folder is whole before it takes the old one's place, so a copy that fails
  // leaves the old hooks on.
  const next = `${installed}.new`;
  rmSync(next, { recursive: true, force: true });
  mkdirSync(next);
  for (const file of [...files, join(root, "scripts", "leaks.mjs")]) {
    const copy = join(next, basename(file));
    copyFileSync(file, copy);
    chmodSync(copy, 0o755);
  }
  rmSync(installed, { recursive: true, force: true });
  renameSync(next, installed);
  git("config", "core.hooksPath", installed);
  console.log(`install-hooks: git runs the hooks in ${installed}`);
}
