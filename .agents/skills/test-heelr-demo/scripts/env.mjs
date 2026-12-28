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
  const source = '. "$1/env" && env -0';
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
