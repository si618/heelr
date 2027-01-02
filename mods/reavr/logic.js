// What Reavr's panel shows and asks, from what `heelr pr list --json` prints. main.js draws it.

/** @typedef {import("../types/heelr").ListedPull} ListedPull */

/** The version of `heelr pr list --json` this mod reads. */
export const SCHEMA = 1;

/** The keys this mod handles, which is none. `heelr-menu` holds a copy. @type {[string, string][]} */
export const KEYS = [];

/** The `PR Reavr` space and each review's tab in it by its folder, which the `heelr` mod keeps. */
export const REAVR_KEY = "heelr-reavr";

/** Each link the `heelr` mod is opening, which changes when a pull request has opened. */
export const PULLS_KEY = "heelr-pulls";

/** What asks the `heelr` mod to show a review that's on this machine. It names the same key. */
export const SHOW_KEY = "heelr-pull-show";

/** How long a removal may take, in ms. It waits for a review that's downloading the same clone. */
export const REMOVE_MS = 600000;

/** What the panel says when there's nothing to list. */
export const NONE =
  "No pull requests. To open one, choose Review a pull request in the Heelr menu.";

// What draws an emoji, and what hides or turns text, as `heelr-review` has them.
const EMOJI =
  "[\\u2190-\\u21ff\\u2300-\\u23ff\\u25a0-\\u27bf\\u2900-\\u297f\\u2b00-\\u2bff\\u{1f000}-\\u{1faff}]";
const UNSEEN = new RegExp(
  `((?<=${EMOJI})\\ufe0f|(?<=${EMOJI}\\ufe0f?)\\u200d(?=${EMOJI}))|(?!\\t)\\p{Cc}|\\p{DI}|[\\u2028\\u2029\\ufff9-\\ufffb]`,
  "gu",
);

/** A stranger's text, with a `�` for what hides or turns it. @param {string} text */
export const unhidden = (text) =>
  text.replace(UNSEEN, (_, draws) => draws ?? "\ufffd");

/**
 * Reads what `heelr` gave, or why there's nothing to show.
 * @param {{ code: number, stdout: string, stderr: string }} ran
 * @returns {{ ok: true, answer: any } | { ok: false, error: string }}
 */
export function answerOf(ran) {
  if (ran.code !== 0) {
    const [line] = ran.stderr.trim().split("\n");
    const error = line.replace(/^Error: /, "") || `heelr exited ${ran.code}`;
    return { ok: false, error };
  }
  try {
    const answer = JSON.parse(ran.stdout);
    if (answer?.schema === SCHEMA) return { ok: true, answer };
  } catch {
    // It's told the same way as a schema this mod doesn't read.
  }
  return { ok: false, error: "This mod can't read what heelr printed" };
}

const counted = (/** @type {number} */ comments) =>
  comments === 1 ? "1 comment" : `${comments} comments`;

/**
 * What a row shows of a pull request, which a stranger wrote.
 * @param {ListedPull} pull
 */
export function rowOf({ repository, number, title, author, comments }) {
  const name = repository.split("/").at(-1);
  return {
    title: unhidden(title),
    line: `${name}#${number} · ${unhidden(author)} · ${counted(comments)}`,
    tooltip: `${unhidden(title)}\n${repository}#${number}`,
  };
}

const sameText = (/** @type {string} */ one, /** @type {string} */ other) =>
  one.toLowerCase() === other.toLowerCase();

/**
 * Each review that removing `pull` takes. One that couldn't go on leaves an older one of the
 * same pull request.
 * @param {ListedPull[]} pulls
 * @param {ListedPull} pull
 */
const takenWith = (pulls, pull) =>
  pulls.filter((one) => sameText(one.url, pull.url));

/**
 * The rows that stay once `pull` is removed.
 * @param {ListedPull[]} pulls
 * @param {ListedPull} pull
 */
export function without(pulls, pull) {
  const taken = takenWith(pulls, pull);
  return pulls.filter((one) => !taken.includes(one));
}

/**
 * What the panel asks before it removes a pull request. One that's being removed doesn't keep
 * the clone, because this removal waits for it and then deletes the clone.
 * @param {ListedPull[]} pulls
 * @param {ListedPull} pull
 * @param {Iterable<string>} removing The URL of each pull request whose removal runs.
 */
export function question(pulls, pull, removing) {
  const taken = takenWith(pulls, pull);
  const comments = taken.reduce((sum, one) => sum + one.comments, 0);
  const going = [pull.url, ...removing];
  const shared = pulls.some(
    (one) =>
      sameText(one.repository, pull.repository) &&
      !going.some((url) => sameText(one.url, url)),
  );
  const goes = [
    ...(comments > 0 ? [`your ${counted(comments)}`] : []),
    "the viewed marks",
    "Heelr's copy of it",
    ...(shared ? [] : [`the clone of ${pull.repository}`]),
  ];
  const last = goes.pop();
  const comma = goes.length > 1 ? "," : "";
  return `Delete ${goes.join(", ")}${comma} and ${last}? Nothing brings them back.`;
}

/**
 * The tabs that removing `pull` closes, and what `REAVR_KEY` then holds.
 * @param {any} record What `REAVR_KEY` holds.
 * @param {ListedPull[]} pulls
 * @param {ListedPull} pull
 * @returns {{ close: string[], record: unknown }}
 */
export function closing(record, pulls, pull) {
  const folders = takenWith(pulls, pull).map((one) => one.folder);
  const tabs = Object.entries(record?.tabs ?? {});
  const goes = (/** @type {[string, any]} */ [folder]) =>
    folders.includes(folder);
  return {
    close: tabs.filter(goes).map(([, tab]) => tab),
    record: record && {
      ...record,
      tabs: Object.fromEntries(tabs.filter((tab) => !goes(tab))),
    },
  };
}
