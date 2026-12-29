// The environment of a sample window, which every script here runs its commands in, so none
// of them reaches the engineer's own core, app, or state.

import { execFileSync } from "node:child_process";
import { existsSync, readFileSync, realpathSync, statSync } from "node:fs";
import { join } from "node:path";

/** @param {string} why */
export function stopWith(why) {
  console.error(why);
  process.exit(1);
}

/**
 * The full path and the environment of the sample window in `folder`. It stops the script
 * when the folder holds none or isn't yours alone, or when its `env` names another session.
 * @param {string} folder
 */
export function sampleEnv(folder) {
  if (!existsSync(folder)) stopWith(`${folder} isn't there`);
  const root = realpathSync(folder);
  // The folder's `env` runs as you, so nobody else may own the folder or write in it.
  const { uid, mode } = statSync(root);
  if (uid !== process.getuid()) stopWith(`${folder} belongs to another user`);
  if (mode & 0o022) stopWith(`other users can write to ${folder}`);
  const mark = join(root, ".heelr-sample-window");
  if (!existsSync(mark))
    stopWith(`${folder} holds no sample window: run sample.mjs start first`);
  // The names are git's own, so a caller's GIT_DIR can't point a command at their repository.
  const source =
    'names=$(git rev-parse --local-env-vars) && . "$1/env" && unset $names && env -0';
  const printed = execFileSync("bash", ["-c", source, "bash", root], {
    encoding: "utf8",
  });
  const env = Object.fromEntries(
    printed
      .split("\0")
      .filter(Boolean)
      .map((line) => {
        const at = line.indexOf("=");
        return [line.slice(0, at), line.slice(at + 1)];
      }),
  );
  if (env.HC_SESSION !== readFileSync(mark, "utf8").trim())
    stopWith(`${folder}/env doesn't name its own session`);
  if (
    !env.HEELR_STATE?.startsWith(root) ||
    !env.HERDR_APP_HOME?.startsWith(root)
  )
    stopWith(`${folder}/env names state outside ${folder}`);
  // What the sample commits is nobody's work, so it carries nobody's name.
  for (const who of ["AUTHOR", "COMMITTER"]) {
    env[`GIT_${who}_NAME`] = "Ada Example";
    env[`GIT_${who}_EMAIL`] = "ada@example.com";
  }
  // `heelr pr` then reads the stand-in that `sample.mjs pr` makes, and never GitHub.
  env.REAVR_FAKE = join(root, "github");
  return { root, env };
}

/**
 * Stops the script unless the sample's display and app both run. Its `env` outlives them, and
 * another sample can get the same display.
 * @param {{ root: string, env: Record<string, string> }} sample
 */
export function stopUnlessRunning({ root, env }) {
  const live = (program, ...wanted) => {
    try {
      const pid = readFileSync(join(root, `${program}.pid`), "utf8").trim();
      const its = readFileSync(`/proc/${pid}/environ`, "utf8").split("\0");
      return wanted.every((name) => its.includes(`${name}=${env[name]}`));
    } catch {
      return false;
    }
  };
  if (
    !live("weston", "HC_SESSION") ||
    !live("herdr-app", "HC_SESSION", "DISPLAY")
  )
    stopWith(`the sample in ${root} isn't running, so nothing was sent`);
}
