// What `just comments` and `just size` both ask git. leaks.mjs has its own, because the
// git hooks run a copy of that file alone.

import { execFileSync } from "node:child_process";

/** Runs git, and returns what it prints. @param {string[]} args */
export function git(...args) {
  return execFileSync("git", args, {
    encoding: "utf8",
    maxBuffer: 1 << 30,
    stdio: ["ignore", "pipe", "pipe"],
  });
}

/** Whether a revision names a commit here. @param {string} rev */
function hasCommit(rev) {
  try {
    git("rev-parse", "--verify", "--quiet", `${rev}^{commit}`);
    return true;
  } catch {
    return false;
  }
}

/**
 * The commit a change started from: its merge base with a branch, or with main.
 * @param {string} [commit]
 * @param {string} [base]
 */
export function mergeBase(commit = "HEAD", base) {
  // Both, because a local main can be behind the origin/main a branch started from.
  const bases = base ? [base] : ["main", "origin/main"].filter(hasCommit);
  if (bases.length === 0) throw new Error("no main or origin/main here");
  return git("merge-base", commit, ...bases).trim();
}
