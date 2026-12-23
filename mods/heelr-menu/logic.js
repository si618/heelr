// Everything the Heelr menu decides: the popup under the tab bar's Heelr button, and a
// dialog each for Doctor, Help, and Down. This file imports nothing from the app, so `node --test`
// runs it. main.js only turns what these functions return into elements.

/** @typedef {import("../types/heelr").DoctorReport} DoctorReport */
/** @typedef {import("../types/heelr").Commands} Commands */
/** @typedef {import("../types/heelr").ReflectOutlook} ReflectOutlook */

// A mod can't import another's file, so these are copies of the names in the `heelr` mod's
// `logic.js`, and a test compares the two.

/** The shared value the `heelr` signal writes: `{ colour, label, rows }`. */
export const SIGNAL_KEY = "heelr-signal";

/** The shared value this popup sets while the pointer is on it. */
export const MENU_HOVER_KEY = "heelr-menu-hover";

/** The shared value that holds the open popup's overlay id, which this popup clears as it closes. */
export const MENU_OPEN_KEY = "heelr-menu-open";

/** The shared value this popup sets to ask the signal for a dialog, `{ view, at }`. */
export const OPEN_KEY = "heelr-open";

/** The height of one of the popup's rows, and of its divider, in px. */
export const MENU_ROW = 30;

/**
 * The keys this mod handles. It handles none: the app closes a dialog or the popup on Esc.
 * @type {[string, string][]}
 */
export const KEYS = [];

/**
 * The keys each of Heelr's mods handles, under its name, as the help dialog lists them. A
 * mod can't import another's file, so this is a copy of each mod's own `KEYS`, and a test
 * fails when one differs. A mod that handles no key has an empty list, and no section.
 * @type {{ mod: string, title: string, keys: [string, string][] }[]}
 */
export const MOD_KEYS = [
  { mod: "heelr", title: "The Heelr panel", keys: [] },
  {
    mod: "heelr-review",
    title: "The review pane",
    keys: [
      ["n / p", "The next thread, in whichever file, and the one before"],
      ["Shift+n", "The thread before, as p is"],
      ["f / l", "Fix it or leave it, then show the next thread to decide"],
      ["a", "Ask in the marked thread, and stay on it for the answer"],
      [
        "e / u",
        "Edit the note on your decision, and undo it, or your last one",
      ],
      ["e / r", "Edit or remove a comment of yours that hasn't gone"],
      ["j / k", "The next file, and the one before"],
      ["v", "Tick the file as viewed and show the next, or take the tick off"],
      ["m", "A Markdown file as its source, or as a document again"],
      ["s", "The next layout of the diff: unified, split, or auto"],
      ["h", "Hide the list on the left, or show it again"],
      [
        "Space / Page Down",
        "Scroll the file down by a screen, and at its foot show more of it",
      ],
      ["Shift+Space / Page Up", "Scroll the file up by a screen"],
      ["Up / Down", "Scroll the file by a row"],
      ["Home / End", "The file's top, and its foot, with Ctrl or without"],
      [
        "Ctrl+Enter",
        "Do what the finish list's button says, or the composer's first",
      ],
      ["Esc", "Close the composer or the finish list, or leave the filter"],
    ],
  },
  {
    mod: "heelr-debug",
    title: "Heelr Debug",
    keys: [
      ["Ctrl+F / Cmd+F", "Put the keyboard in the search box"],
      ["Esc", "Clear the search, and a second Esc closes the dialog"],
    ],
  },
  {
    mod: "heelr-settings",
    title: "Heelr Settings",
    keys: [["Esc", "Close the dialog"]],
  },
  {
    mod: "heelr-clean",
    title: "Heelr Clean up",
    keys: [["Esc", "Close the dialog and remove nothing"]],
  },
  { mod: "heelr-menu", title: "The Heelr menu", keys: [] },
];

/** The sections of the help dialog's `Keys`: each mod that handles a key. */
export function keySections() {
  return MOD_KEYS.filter((section) => section.keys.length > 0);
}

/**
 * What the popup lists: a row for each space from the signal, then a short line for each
 * machine whose heelr couldn't answer, or nothing while the signal hasn't answered. `said`
 * is the line the popup shows when it has neither.
 * @param {any} signal What the `heelr` signal shared, or nothing yet.
 * @returns {{ rows: any[], errors: string[], said: string | null }}
 */
export function menuRows(signal) {
  if (!signal || !Array.isArray(signal.rows))
    return { rows: [], errors: [], said: "Checking every space" };
  const errors = Array.isArray(signal.errors) ? signal.errors : [];
  if (signal.rows.length === 0 && errors.length === 0)
    return {
      rows: [],
      errors,
      said: "No space has a drover, herd, or watcher",
    };
  return { rows: signal.rows, errors, said: null };
}

/**
 * What a row of the popup says after the space's name: its drover's status, and how many
 * things wait there.
 * @param {{ drover: string, waiting: number, state: string, error: string | null }} row
 */
export function rowDetail(row) {
  if (row.error) return row.error;
  const parts = [row.state === "paused" ? "paused" : row.drover];
  if (row.waiting > 0) parts.push(`${row.waiting} waiting`);
  return parts.join(", ");
}

/** The version of `heelr doctor --json` this mod reads. */
export const DOCTOR_SCHEMA = 1;

/** The version of `heelr --commands --json` this mod reads. */
export const COMMANDS_SCHEMA = 1;

/**
 * Reads JSON a `heelr` command printed, of the schema `schema`, which has the list `list`.
 * @param {string} stdout
 * @param {number} schema
 * @param {string} list
 * @param {string} what What it is, as an error says it.
 * @returns {{ ok: true, value: any } | { ok: false, error: string }}
 */
function parseList(stdout, schema, list, what) {
  let value;
  try {
    value = JSON.parse(stdout);
  } catch {
    return { ok: false, error: "heelr printed something that isn't JSON" };
  }
  if (value?.schema !== schema || !Array.isArray(value[list])) {
    return {
      ok: false,
      error: `this mod reads ${what} schema ${schema}, and heelr printed schema ${value?.schema}`,
    };
  }
  return { ok: true, value };
}

/**
 * Reads the output of `heelr doctor --json`.
 * @param {string} stdout
 * @returns {{ ok: true, value: DoctorReport } | { ok: false, error: string }}
 */
export const parseDoctor = (stdout) =>
  parseList(stdout, DOCTOR_SCHEMA, "checks", "doctor");

/**
 * Reads the output of `heelr --commands --json`.
 * @param {string} stdout
 * @returns {{ ok: true, value: Commands } | { ok: false, error: string }}
 */
export const parseCommands = (stdout) =>
  parseList(stdout, COMMANDS_SCHEMA, "commands", "commands");

/**
 * What a dialog shows from a `heelr` command it ran: what `parse` reads from its output,
 * or why there's none. `heelr doctor` exits 1 when a check fails and still prints its
 * report, so the exit code alone says nothing. An empty output does: then stderr says
 * why, or the exit code when stderr is empty too.
 * @template T
 * @param {{ ok: true, code: number, stdout: string, stderr: string } | { ok: false, error: string }} ran
 * @param {(stdout: string) => { ok: true, value: T } | { ok: false, error: string }} parse
 * @returns {{ ok: true, value: T } | { ok: false, error: string }}
 */
export function answerOf(ran, parse) {
  if (ran.ok !== true) return { ok: false, error: ran.error };
  if (ran.stdout.trim() === "")
    return { ok: false, error: ran.stderr || `heelr exited ${ran.code}` };
  return parse(ran.stdout);
}

/**
 * What the Down dialog shows once `heelr down` has run: what it printed when it exited 0,
 * which replaces the dialog's boxes, or why it failed.
 * @param {{ ok: true, code: number, stdout: string, stderr: string } | { ok: false, error: string }} ran
 * @returns {{ ended: string, error: null } | { ended: null, error: string }}
 */
export function downOutcome(ran) {
  if (ran.ok !== true) return { ended: null, error: ran.error };
  if (ran.code === 0) return { ended: ran.stdout.trim(), error: null };
  return { ended: null, error: ran.stderr || `heelr exited ${ran.code}` };
}

/**
 * The machine the Doctor and Help views run `heelr` on: this one when its `heelr`
 * answered the signal, else the first machine whose `heelr` did, so a window on a machine
 * with `hc` alone opens both. `null`, this machine, until the signal has answered, and
 * when no machine's `heelr` did, so the dialog says why this one can't run it.
 * @param {any} signal What the signal shared, or nothing yet.
 * @returns {string | null}
 */
export function dialogMachine(signal) {
  const answered = Array.isArray(signal?.answered) ? signal.answered : [];
  if (answered.length === 0 || answered.includes(null)) return null;
  return answered[0];
}

// The theme colour of each outcome of a check: a failure is blocked, and a warning is the
// theme's ANSI yellow, `ansi3`, as the review pane takes an ANSI colour. The theme has no
// warning colour, and `idle` already says a turn ended, and is grey in some themes.
/** @type {Record<string, string>} */
const OUTCOMES = { ok: "done", warn: "ansi3", fail: "blocked", skipped: "dim" };

/**
 * The doctor's checks as rows: each check's outcome in its colour, its summary, and its
 * fix. `headline` says how it went, as the dialog's header does.
 * @param {DoctorReport} report
 */
export function doctorRows(report) {
  const rows = report.checks.map((check) => ({
    id: check.id,
    outcome: check.outcome,
    colour: OUTCOMES[check.outcome] ?? "dim",
    summary: check.summary,
    fix: check.fix ?? null,
  }));
  const failed = rows.filter((row) => row.outcome === "fail").length;
  const warned = rows.filter((row) => row.outcome === "warn").length;
  const headline =
    failed + warned === 0
      ? `Every check passed`
      : [
          ...(failed > 0 ? [`${failed} failed`] : []),
          ...(warned > 0
            ? [`${warned} ${warned === 1 ? "warning" : "warnings"}`]
            : []),
        ].join(", ");
  return { rows, headline };
}

// The shortest time the Doctor dialog shows that it's checking. `heelr doctor --json` can
// end in under a second, and a spinner that shows for one frame looks like a flicker, so
// the engineer can't tell whether a check ran. 600 ms is about seven of the spinner's
// 90 ms frames: long enough to see it turn, and short enough not to slow the dialog down.
export const CHECKING_FLOOR_MS = 600;

/**
 * Runs a dialog's call, and waits out the rest of `floor` ms after it when there's any left.
 * It always settles with an answer, whatever throws, so the dialog's busy state always
 * ends: a call that throws gives its error, and a wait that throws is skipped. With nothing
 * left to wait, it doesn't sleep at all.
 * @template T
 * @param {() => Promise<{ ok: true, value: T } | { ok: false, error: string }>} call
 * @param {{ floor: number, now: () => number, sleep: (ms: number) => Promise<unknown> }} clock
 * @returns {Promise<{ ok: true, value: T } | { ok: false, error: string }>}
 */
export async function answerAtLeastAfter(call, { floor, now, sleep }) {
  const started = now();
  /** @type {{ ok: true, value: T } | { ok: false, error: string }} */
  let answer;
  try {
    answer = await call();
  } catch (error) {
    answer = {
      ok: false,
      error: String(/** @type {Error} */ (error)?.message ?? error),
    };
  }
  const left = Math.max(0, floor - (now() - started));
  if (left > 0) {
    try {
      await sleep(left);
    } catch {
      // The wait only keeps the spinner on screen. Without it the answer is still true.
    }
  }
  return answer;
}

/**
 * A time of day as the engineer's clock shows it, in 24 hours: `14:02:31`. The seconds make
 * a second check that ends with the same rows read differently from the first.
 * @param {Date} at
 */
export function clockTime(at) {
  const two = (/** @type {number} */ n) => String(n).padStart(2, "0");
  return `${two(at.getHours())}:${two(at.getMinutes())}:${two(at.getSeconds())}`;
}

/**
 * The line under the Doctor dialog's title: that it's checking, or how the last check went
 * and when it ended. A time of day, and not how long ago, because it changes with each check
 * whatever the rows say, and stays true without a timer to keep it current.
 * @param {{ busy: boolean, error: string | null, headline: string | null, at: Date | null }} state
 */
export function doctorLine({ busy, error, headline, at }) {
  if (busy) return "Checking the install";
  const when = at ? clockTime(at) : null;
  if (error !== null) return when ? `Check failed at ${when}: ${error}` : error;
  if (headline === null) return "";
  return when ? `${headline}, checked at ${when}` : headline;
}

/** The page the help dialog links to. */
export const SITE = "https://heelr.dev";

/**
 * What `heelr down` runs as from the Down dialog: in its space, with `--reflect` or
 * `--no-reflect` as the first box is ticked, and `--drover` when the second is.
 * @param {string} space The space's id, as heelr gives it.
 * @param {{ reflect: boolean, drover: boolean }} ticks
 */
export function downArgs(space, ticks) {
  return [
    "down",
    "--space",
    space,
    ticks.reflect ? "--reflect" : "--no-reflect",
    ...(ticks.drover ? ["--drover"] : []),
  ];
}

/**
 * The Down dialog's boxes as they start, and what each says under it. The first is ticked
 * when `reflect.on_down` is, and says when there's nothing to read. The second is never
 * ticked at first, because it loses the drover's conversation.
 * @param {ReflectOutlook | null | undefined} outlook What `heelr status` said about a reflection.
 */
export function downStart(outlook) {
  const reflect =
    outlook?.to_read === false
      ? "Nothing to read: no learning is unread, and no run has failed or stopped since the last reflection"
      : "Starts an agent that reads what the agents learned and suggests changes";
  return {
    ticks: { reflect: outlook?.on_down ?? true, drover: false },
    notes: {
      reflect,
      drover: "Also ends the drover, and loses its conversation",
    },
  };
}

/**
 * What the Down dialog says ends, before it ends. In a paused space the herd is already
 * stopped, the pause stays, and `heelr up` refuses until `heelr resume`, so it says that.
 * @param {string} name The space's name, as the app shows it.
 * @param {string | null | undefined} state The space's state, as `heelr status` gives it.
 */
export function downLead(name, state) {
  if (state === "paused")
    return `Ends ${name}'s watcher. The space stays paused with its herd stopped, and heelr up starts nothing until you run heelr resume.`;
  return `Ends ${name}'s watcher until you run heelr up. The herd keeps running.`;
}

// Each dialog is sized as the Heelr Debug dialog is. A mod can't import another's file, so
// these are copies of the names in `heelr-debug`'s `logic.js`, and a test compares the two.

/** The dialog's share of the window's width, which `overlay` in the `heelr` mod gives too. */
export const WIDTH_SHARE = 0.8;

/** The most of the window's height the dialog takes. */
export const HEIGHT_SHARE = 0.8;

/** The dialog's tallest shape, as its width over its height. */
export const TALLEST_SHAPE = 4 / 3;

/** The height, in the app's own pixels, that the shape alone never takes the dialog under. */
export const HEIGHT_FLOOR = 480;

/** The window's width under which the dialog is compact, in the app's own pixels. */
export const COMPACT_UNDER = 700;

/**
 * The dialog's size in a window, in the app's own pixels, and whether it's compact.
 * @param {{ width: number, height: number } | undefined} window The window's size, before
 *   the zoom. `herdr-app check` has none, so it gets a common one.
 * @param {number} zoom
 */
export function dialogSize(window = { width: 1280, height: 800 }, zoom) {
  const width = (window.width * WIDTH_SHARE) / zoom;
  const height = Math.min(
    (window.height * HEIGHT_SHARE) / zoom,
    Math.max(HEIGHT_FLOOR, width / TALLEST_SHAPE),
  );
  return { width, height, compact: window.width / zoom < COMPACT_UNDER };
}
