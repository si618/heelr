// Copies the hooks in .githooks/, and the script they run, to a new folder in the clone's
// common git folder, and points core.hooksPath at it. Git then runs the copy in every worktree, and
// never a file that the checked-out branch holds. `just install-hooks` runs it, and
// `just install` does with --if-missing. docs/leaks.md says more.

import { execFileSync } from "node:child_process";
import { randomUUID } from "node:crypto";
import {
  chmodSync,
  copyFileSync,
  existsSync,
  mkdirSync,
  readdirSync,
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
// Apart from the clone's own hooks/, so a hook of yours there is never overwritten. Git
// takes the path with forward slashes on Windows too, as rev-parse prints it.
const copies = `${common}/heelr-hooks`;
const current = hooksPath();

if (
  process.argv[2] === "--if-missing" &&
  current.startsWith(`${copies}/`) &&
  existsSync(current)
) {
  // `just install` runs in each new worktree, whose branch can hold hooks nobody has read.
  console.log(`install-hooks: kept the hooks in ${current}`);
} else {
  const root = join(import.meta.dirname, "..");
  const hooks = join(root, ".githooks");
  const files = readdirSync(hooks).map((name) => join(hooks, name));
  // Each install copies to a new folder, and names it to git only once it's whole. Git
  // replaces its config file in one step, so an install that fails or is stopped leaves the
  // old hooks on, and installs at once can't touch each other's folders. An old folder
  // stays, because a commit that's waiting on its editor still runs hooks from it, and git
  // skips a hook that's gone without saying so.
  const installed = `${copies}/${randomUUID()}`;
  mkdirSync(installed, { recursive: true });
  for (const file of [...files, join(root, "scripts", "leaks.mjs")]) {
    const copy = join(installed, basename(file));
    copyFileSync(file, copy);
    chmodSync(copy, 0o755);
  }
  try {
    git("config", "core.hooksPath", installed);
    console.log(`install-hooks: git runs the hooks in ${installed}`);
  } catch {
    // Git has printed why, such as another install that holds the config's lock.
    console.error(
      "install-hooks: git couldn't change core.hooksPath, so the hooks are as they were. Run it again.",
    );
    process.exitCode = 1;
  }
}
