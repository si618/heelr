// Everything the Heelr menu decides: the popup under the tab bar's Heelr button, and a
// dialog each for Space Station, New Space, Demo, Doctor, Help, and Down.
// This file imports nothing from the app, so `node --test` runs it. main.js only turns
// what these functions return into elements.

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

/** The shared value that holds what Space Station shows, which the signal works out. */
export const STATION_KEY = "heelr-station";

/** The shared value that holds Space Station's overlay id, which the dialog clears as it closes. */
export const STATION_OPEN_KEY = "heelr-station-open";

/** The height of one of the popup's rows, and of its divider, in px. */
export const MENU_ROW = 30;

/**
 * The keys this mod handles in its dialogs. The app closes the popup on Esc.
 * @type {[string, string][]}
 */
export const KEYS = [
  [
    "A button's bolder letter",
    "Press that button, in any dialog but New Space, Review a pull request, and Demo's form",
  ],
  ["Ctrl+Enter / Cmd+Enter", "Start the space, or the demo"],
  ["Up / Down", "Move in an open list"],
  ["Enter", "Pick from an open list, or open the pull request you typed"],
  ["Esc", "Close an open list, or the dialog"],
];

/**
 * The keys each of Heelr's mods handles, under its name, as the help dialog lists them. A
 * mod can't import another's file, so this is a copy of each mod's own `KEYS`, after the review pane's `MOUSE`, and a test
 * fails when one differs. A mod that handles no key has an empty list, and no section.
 * @type {{ mod: string, title: string, keys: [string, string][] }[]}
 */
export const MOD_KEYS = [
  { mod: "heelr", title: "The Heelr panel", keys: [] },
  {
    mod: "heelr-review",
    title: "The review pane",
    keys: [
      ["Drag", "Comment on the lines you drag over, on one side"],
      ["Click, click", "Comment on a line, then stretch the range to another"],
      ["Click a mark", "Go to the change or the thread it stands for"],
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
      ["b", "On Overview, show the run's brief, or hide it"],
      ["c / Shift+c", "The next commit on Overview, and the one before"],
      ["Enter", "Show the marked commit's message, or hide it"],
      ["o", "The list of rounds, where Up, Down, and Enter choose one"],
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
      ["Esc", "Close the composer or an open list, or leave the filter"],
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
    keys: [
      ["Up / Down", "Move in an open list"],
      ["Enter", "Pick from an open list"],
      ["Esc", "Close an open list, and a second Esc closes the dialog"],
    ],
  },
  {
    mod: "heelr-clean",
    title: "Heelr Clean up",
    keys: [["Esc", "Close the dialog and remove nothing"]],
  },
  {
    mod: "heelr-menu",
    title: "The Heelr menu",
    keys: [
      [
        "A button's bolder letter",
        "Press that button, in any dialog but New Space, Review a pull request, and Demo's form",
      ],
      ["Ctrl+Enter / Cmd+Enter", "Start the space, or the demo"],
      ["Up / Down", "Move in an open list"],
      ["Enter", "Pick from an open list, or open the pull request you typed"],
      ["Esc", "Close an open list, or the dialog"],
    ],
  },
  { mod: "reavr", title: "The Reavr panel", keys: [] },
];

/**
 * The help dialog's sections. The first shows as it opens.
 * @type {{ id: string, title: string, icon: string, mark: null }[]}
 */
export const HELP_SECTIONS = [
  {
    id: "commands",
    title: "Commands",
    icon: "mods/workspace-chrome/terminal.svg",
    mark: null,
  },
  {
    id: "keys",
    title: "Keys",
    icon: "mods/heelr-menu/keyboard.svg",
    mark: null,
  },
];

/** The help dialog's section with this id, or the first. @param {string | undefined} id */
export const helpSection = (id) =>
  HELP_SECTIONS.find((one) => one.id === id) ?? HELP_SECTIONS[0];

/**
 * The groups of the help dialog's `Keys`: each mod that handles a key.
 * @param {[string, string][]} [pull] The review pane's keys, when a pull request's pane asks.
 */
export function keySections(pull) {
  return MOD_KEYS.filter((section) => section.keys.length > 0).map((section) =>
    pull && section.mod === "heelr-review"
      ? { ...section, keys: pull }
      : section,
  );
}

/** What this dialog last asked for, and each link's state. The `heelr` mod names the same keys. */
export const PULL_ASK_KEY = "heelr-pull";
export const PULLS_KEY = "heelr-pulls";

/**
 * The folder whose repository a typed number is in: the shown space's, or null for a space on
 * another machine, because `heelr pr review` runs on this one.
 * @param {{ folder: string, machine: string | null, active: boolean }[]} spaces
 * @param {string} home The home folder, where a space with an empty folder is.
 */
export function pullFolder(spaces, home) {
  const shown = spaces.find((space) => space.active);
  return shown && shown.machine === null ? shown.folder || home : null;
}

/** The command that says what `typed` names, and where a number is. @param {string | null} folder @param {string | null} typed */
export const whichPull = (folder, typed) => [
  "pr",
  "which",
  ...(folder === null ? [] : [`--folder=${folder}`]),
  ...(typed === null ? [] : ["--", typed]),
];

/**
 * Reads the output of `heelr pr which`.
 * @param {string} stdout
 * @returns {{ ok: true, value: import("../types/heelr.d.ts").Which } | { ok: false, error: string }}
 */
export function parseWhich(stdout) {
  try {
    const value = JSON.parse(stdout);
    if (value?.schema === 1) return { ok: true, value };
  } catch {
    // It's told the same way as a schema this mod doesn't read.
  }
  return { ok: false, error: "This mod can't read what heelr printed" };
}

/** What the dialog last asked for, or why not. @typedef {null | "naming" | { key: string } | { error: string }} PullAsked */

/**
 * What the dialog last asked for once heelr has read its text, and what it shares, if anything.
 * @param {ReturnType<typeof parseWhich>} read
 * @param {string | null | undefined} shown The repository the line under the box named.
 * @returns {{ asked: PullAsked, ask: { link: string, key: string } | null }}
 */
export function pullNamed(read, shown) {
  if (read.ok !== true)
    return { asked: { error: read.error.replace(/^Error: /, "") }, ask: null };
  const { repository, needs_repository, url } = read.value;
  if (needs_repository && repository !== shown) {
    const error = `A number opens in ${repository}. Press Enter again to open it there`;
    return { asked: { error }, ask: null };
  }
  const link = url ?? "";
  // GitHub ignores letter case, so one pull request has one key however it's typed.
  const key = link.toLowerCase();
  return { asked: { key }, ask: { link, key } };
}

/** Where a number opens, or what it needs. @param {string | null | undefined} repository Undefined until heelr has said. */
export const pullHint = (repository) =>
  repository === undefined
    ? " "
    : repository === null
      ? "A number needs a space in a clone of a GitHub repository. A link works anywhere"
      : `271 or #271 opens it in ${repository}`;

/**
 * What the dialog says of what it asked for: that heelr reads it, or why it failed.
 * @param {any} states What `PULLS_KEY` holds.
 * @param {PullAsked} asked
 * @returns {{ busy: boolean, error: string | null, said: string[] }}
 */
export function pullSays(states, asked) {
  if (asked === null || asked === "naming")
    return { busy: asked !== null, error: null, said: [] };
  if ("error" in asked) return { busy: false, error: asked.error, said: [] };
  const state = states?.[asked.key];
  const busy = state === null;
  return {
    busy,
    error: state ?? null,
    said: busy
      ? [
          "The first one from a repository downloads all of it, which can take minutes. You can close this: a notification says when it's ready.",
        ]
      : [],
  };
}

// What a line can start with that's typed in lower case.
const PROGRAMS = ["heelr", "hc", "just", "git", "gh", "cargo", "claude"];

/**
 * What `heelr` printed, as a dialog shows it: each line with a capital first letter. A line
 * keeps its start when that's a program, a path, an option, or anything but a plain word.
 * @param {string} text
 */
export function capitalised(text) {
  return text.replace(/^[a-z]+(?=(?:'[a-z]+)?[,.:;]?(?:\s|$))/gm, (word) =>
    PROGRAMS.includes(word) ? word : word[0].toUpperCase() + word.slice(1),
  );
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
  const errors = Array.isArray(signal.errors)
    ? signal.errors.map(capitalised)
    : [];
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

/**
 * What Space Station draws: what the signal shared, or that it's still asking.
 * @param {any} station
 * @returns {ReturnType<typeof import("../heelr/logic.js").stationOf>}
 */
export function stationShown(station) {
  if (!station || !Array.isArray(station.rows))
    return { counts: [], rows: [], errors: [], said: "Checking every space" };
  const rows = station.rows.map((/** @type {any} */ row) => ({
    ...row,
    error: row.error && capitalised(row.error),
  }));
  return { ...station, rows, errors: station.errors.map(capitalised) };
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
  if (ran.ok !== true) return { ended: null, error: capitalised(ran.error) };
  if (ran.code === 0)
    return { ended: capitalised(ran.stdout.trim()), error: null };
  const error = ran.stderr || `heelr exited ${ran.code}`;
  return { ended: null, error: capitalised(error) };
}

/**
 * The machine the Doctor, Help, New Space, and Demo views run `heelr` on: this one when its `heelr`
 * answered the signal, else the first machine whose `heelr` did, so a window on a machine
 * with `hc` alone opens them all. `null`, this machine, until the signal has answered, and
 * when no machine's `heelr` did, so the dialog says why this one can't run it.
 * @param {any} signal What the signal shared, or nothing yet.
 * @returns {string | null}
 */
export function dialogMachine(signal) {
  const answered = Array.isArray(signal?.answered) ? signal.answered : [];
  if (answered.length === 0 || answered.includes(null)) return null;
  return answered[0];
}

// How each outcome of a check is drawn, and its place in the list: what to fix comes first,
// as in `heelr doctor`'s text. DESIGN.md says why a pass and a warning take ANSI colours.
/** @type {Record<string, { icon: string, colour: string, rank: number }>} */
const OUTCOMES = {
  fail: { icon: "mods/heelr-menu/circle-x.svg", colour: "blocked", rank: 0 },
  warn: {
    icon: "mods/heelr-menu/triangle-alert.svg",
    colour: "ansi3",
    rank: 1,
  },
  ok: { icon: "mods/heelr-debug/check.svg", colour: "ansi2", rank: 2 },
  skipped: {
    icon: "mods/heelr-menu/circle-slash.svg",
    colour: "dim",
    rank: 2,
  },
};

/**
 * The doctor's checks as rows, failures first, then warnings, then the rest, each in the
 * order they ran. `headline` says how it went, as the dialog's header does.
 * @param {DoctorReport} report
 */
export function doctorRows(report) {
  const drawn = (/** @type {{ outcome: string }} */ { outcome }) =>
    OUTCOMES[outcome] ?? OUTCOMES.skipped;
  const rows = [...report.checks]
    .sort((a, b) => drawn(a).rank - drawn(b).rank)
    .map((check) => ({
      id: check.id,
      outcome: check.outcome,
      word: capitalised(check.outcome),
      icon: drawn(check).icon,
      colour: drawn(check).colour,
      summary: capitalised(check.summary),
      fix: check.fix ? capitalised(check.fix) : null,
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
  if (error !== null)
    return when ? `Check failed at ${when}: ${error}` : capitalised(error);
  if (headline === null) return "";
  return when ? `${headline}, checked at ${when}` : headline;
}

/** How strong the key on a button filled with the accent is, as the review pane has it. */
export const KEY_OPACITY = 0.85;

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

// Each dialog is sized as Heelr Settings is. A mod can't import another's file, so these are
// copies of the names in `heelr-settings`'s `logic.js`, and a test compares the two.

/** The dialog's share of the window's width, up to `WIDEST`. */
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
 * The sizes a dialog of settings is laid out with, in the app's own pixels, as `DESIGN.md`
 * rules. They're `heelr-settings`'s, copied, because a mod can't
 * import another's file, and a test compares the two.
 */
export const LOOK = {
  nav: { wide: 190, compact: 148, pad: 10, between: 2, gap: 10, x: 10, y: 7 },
  item: { round: 7, icon: 15, text: 13.5 },
  page: { x: 28, y: 22, compactX: 14, compactY: 16 },
  heading: { x: 2, below: 8, text: 13 },
  card: { round: 11, x: 16, y: 12, gap: 12, min: 52 },
  words: {
    gap: 3,
    label: 13.5,
    about: 12,
    line: /** @type {`${number}px`} */ ("17px"),
  },
};

/** The widest a card is drawn, as `heelr-settings` draws its own. */
export const ROW_WIDTH = 720;

/** A dialog's border, both sides together. */
const BORDER = 2;

/** The widest the dialog is drawn: the list of sections beside the widest card. */
export const WIDEST = LOOK.nav.wide + 2 * LOOK.page.x + ROW_WIDTH + BORDER;

/**
 * Whether a click beside `view`'s dialog leaves it open, as `overlay` in the `heelr` mod says.
 * @param {string} view
 */
export const isModal = (view) =>
  ["space", "pull", "demo", "down"].includes(view);

/** The width of New Space's and Demo's column of controls. */
export const CONTROLS = 440;

// The widths of a role's boxes, which `Heelr Settings` shares, and a test compares the two.

/** The width of the list of agents. */
export const AGENT = 130;

/** The width of the effort's box. */
export const EFFORT = 96;

/** The narrowest a model's box is drawn. */
export const MODEL_MIN = 96;

/** The width of a count's number between `−` and `+`, for three digits. */
export const COUNT = 34;

/** The room between two controls of a row. */
export const BOX_GAP = 8;

/** What each of a role's boxes is called: over the card, or over the box in a narrow dialog. */
export const COLUMNS = ["Agent", "Model", "Effort"];

// The narrowest a row's label is drawn beside the controls.
const LABEL_MIN = 200;

/**
 * A role's agent, model, and effort, each `width` wide, which with their gaps fill the column.
 * Beside the label, the model's box `gives` up what rounding to the screen's pixels adds.
 * @param {Pick<ReturnType<typeof formLayout>, "stacked" | "controls">} layout
 */
export const modelBoxes = ({ stacked, controls }) => [
  { width: AGENT, gives: false },
  {
    width: Math.max(MODEL_MIN, controls - AGENT - EFFORT - 2 * BOX_GAP),
    gives: !stacked,
  },
  { width: EFFORT, gives: false },
];

/**
 * The width of a setting's controls, or null for the control's own, which leaves the label
 * the rest and puts `Reset` right before it. A model's line up with the headings over them.
 * @param {ReturnType<typeof formLayout>} layout
 * @param {string} kind
 */
export const columnWidth = ({ stacked, controls }, kind) =>
  !stacked && kind !== "model" ? null : controls;

/**
 * The width of the playbook's box: the model's, or the whole row under its label.
 * @param {ReturnType<typeof formLayout>} layout
 */
export const playbookWidth = (layout) =>
  layout.stacked ? layout.controls : modelBoxes(layout)[1].width;

/**
 * How New Space and Demo lay out in a dialog of `size`. When a row's label and controls don't fit
 * side by side in the card, the controls go under the label. The list of sections and the
 * padding are then the narrow window's, which leaves the controls more room.
 * @param {{ width: number, compact: boolean }} size
 */
export function formLayout({ width, compact }) {
  const { nav, page, card } = LOOK;
  // What the card takes from the body: the page's padding, its own, and its border.
  const inside = (/** @type {number} */ x) => 2 * x + 2 * card.x + 2;
  const list = compact ? nav.compact : nav.wide;
  const x = compact ? page.compactX : page.x;
  const y = compact ? page.compactY : page.y;
  if (width - list - inside(x) >= CONTROLS + card.gap + LABEL_MIN)
    return { stacked: false, nav: list, x, y, controls: CONTROLS };
  // Less the dialog's own border.
  const room = width - BORDER - nav.compact - inside(page.compactX);
  return {
    stacked: true,
    nav: nav.compact,
    x: page.compactX,
    y: page.compactY,
    controls: Math.floor(Math.min(CONTROLS, room)),
  };
}

/**
 * The width of a row's words beside the playbook's box, or over it in a stacked row.
 * @param {{ width: number, compact: boolean }} size The dialog's.
 */
export function aboutRoom(size) {
  const layout = formLayout(size);
  const card = Math.min(
    ROW_WIDTH,
    size.width - BORDER - layout.nav - 2 * layout.x,
  );
  // Less the card's border and padding.
  const inside = card - 2 - 2 * LOOK.card.x;
  return layout.stacked
    ? inside
    : inside - LOOK.card.gap - playbookWidth(layout);
}

/** The most lines a playbook's description takes. */
export const ABOUT_LINES = 3;

// The room to allow a character of a description, with what a line loses at its end. The
// app's own font takes about 5.5 at that size.
const CHARACTER = 6;

// The most characters of a tooltip's line, because the app draws a longer one past the window.
const TIP = 80;

/** `text` with a line break wherever a tooltip needs one. @param {string} text */
const tipLines = (text) =>
  text
    .split(" ")
    .reduce((/** @type {string[]} */ lines, word) => {
      const line = `${lines.at(-1)} ${word}`;
      return lines.length > 0 && line.length <= TIP
        ? [...lines.slice(0, -1), line]
        : [...lines, word];
    }, [])
    .join("\n");

/**
 * A description cut to about {@link ABOUT_LINES} lines, because the app can't cut one at a
 * number of lines, with the whole of a cut one for its tooltip.
 * @param {string} text
 * @param {number} width
 * @returns {{ text: string, tip: string | null }}
 */
export function shortened(text, width) {
  const most = ABOUT_LINES * Math.floor(width / CHARACTER);
  const characters = [...text];
  if (characters.length <= most) return { text, tip: null };
  const kept = characters.slice(0, most - 1).join("");
  const space = kept.lastIndexOf(" ");
  return {
    text: `${space > 0 ? kept.slice(0, space) : kept}…`,
    tip: tipLines(text),
  };
}

/**
 * The room under the last thing on a page, never less than at its sides.
 * @param {{ x: number, y: number }} pad The room at the page's sides and at its top.
 */
export const roomBelow = ({ x, y }) => Math.max(x, y);

/**
 * The dialog's size in a window, in the app's own pixels, and whether it's compact.
 * @param {{ width: number, height: number } | undefined} window The window's size, before
 *   the zoom. `herdr-app check` has none, so it gets a common one.
 * @param {number} zoom
 */
export function dialogSize(window = { width: 1280, height: 800 }, zoom) {
  const width = Math.min((window.width * WIDTH_SHARE) / zoom, WIDEST);
  const height = Math.min(
    (window.height * HEIGHT_SHARE) / zoom,
    Math.max(HEIGHT_FLOOR, width / TALLEST_SHAPE),
  );
  return { width, height, compact: window.width / zoom < COMPACT_UNDER };
}

// New Space and Demo.

/** The version of `heelr settings show --json` New Space and Demo read. */
export const SETTINGS_SCHEMA = 1;

/** The version of `heelr demo status --json` the Demo dialog reads. */
export const DEMO_SCHEMA = 1;

/** The tooltip of what is greyed because Heelr lacks it. */
export const NOT_BUILT = "Not built yet";

/**
 * The rows of `Pull request`, from `heelr pr open` in `PLAN.md`, and whether each is a switch.
 * @type {[string, string, boolean][]}
 */
export const PULL_REQUEST = [
  ["Title", "The worker drafts it", false],
  ["Description", "The worker drafts it", false],
  ["Draft", "Open it as a draft", true],
  ["Push", "Push the branch when the remote doesn't hold it", true],
  ["Work items", "The Azure DevOps work items to link", false],
];

/** @typedef {{ key: string, label: string, about: string, value: number | boolean | string, from?: string | null }} NewSetting */

/**
 * @typedef {object} SpaceForm What New Space holds. Demo shares `playbook`, `debug`, and `changed`.
 * @property {string} name
 * @property {string} folder
 * @property {string | null} playbook Null while nobody picked one.
 * @property {string} prompt
 * @property {boolean} debug
 * @property {Record<string, string>} changed Each setting someone changed, by its key.
 */

/** @returns {SpaceForm} */
export const spaceForm = () => ({
  name: "",
  folder: "",
  playbook: null,
  prompt: "",
  debug: false,
  changed: {},
});

/**
 * Reads the output of `heelr settings show --folder <folder> --json`.
 * @param {string} stdout
 * @returns {{ ok: true, value: { settings: NewSetting[] } } | { ok: false, error: string }}
 */
export const parseNewSettings = (stdout) =>
  parseList(stdout, SETTINGS_SCHEMA, "settings", "settings");

/**
 * Reads the output of `heelr playbook list --json`, which has no schema.
 * @param {string} stdout
 * `reviewers` has each playbook's by its name, and nothing from a `heelr` older than it.
 * @returns {{ ok: true, value: { playbooks: { name: string, description: string }[], reviewers: Record<string, string[]> } } | { ok: false, error: string }}
 */
export function parsePlaybooks(stdout) {
  try {
    const { playbooks, reviewers = {} } = JSON.parse(stdout);
    if (Array.isArray(playbooks))
      return { ok: true, value: { playbooks, reviewers } };
  } catch {
    // The error below says it.
  }
  return { ok: false, error: "heelr printed no list of playbooks" };
}

/**
 * The playbooks to pick from, `default` first, which is what a space gets when nobody
 * picks one, so its `name` is null and it adds no `--playbook`.
 * @param {{ name: string, description: string }[]} listed
 * @param {string | null} picked
 */
export function playbookChoices(listed, picked) {
  const plain = listed.find((one) => one.name === "default");
  const rest = listed.filter((one) => one.name !== "default");
  return [
    {
      name: null,
      label: "default",
      about:
        plain?.description ||
        "Heelr's standard review, with no set stages. Used unless you pick another playbook.",
    },
    ...rest.map((one) => ({
      name: one.name,
      label: one.name,
      about: one.description,
    })),
  ].map((one) => ({ ...one, on: one.name === picked }));
}

const FROM = /** @type {Record<string, string>} */ ({
  yours: "your settings",
  repository: ".heelr.json",
  default: "Heelr's default",
});

/**
 * The setting a role's model falls back to when nothing sets it: a named reviewer to the
 * reviewers', a reviewer to the workers', and a verifier to the reviewers'.
 * @param {string} name The setting's key.
 */
function fallback(name) {
  if (name === "models.reviewer") return "models.worker";
  if (name === "models.verifier" || name.startsWith("models.reviewers."))
    return "models.reviewer";
  return null;
}

/**
 * The value the space would get for the setting `key`, as the dialog stands, and where it's
 * from. An empty model is the agent's own default. `as` names the role whose model an unset
 * one takes.
 * @param {NewSetting[]} settings
 * @param {Record<string, string>} changed
 * @param {string} key
 * @returns {{ value: string, from: string, as: string | null }}
 */
export function effective(settings, changed, key) {
  if (changed[key]?.trim())
    return { value: changed[key].trim(), from: "this space", as: null };
  const setting = settings.find((one) => one.key === key);
  const value = setting ? String(setting.value) : "";
  if (value !== "")
    return { value, from: FROM[setting?.from ?? "default"] ?? "", as: null };
  const next = fallback(key);
  if (next === null)
    return { value: "", from: "the agent's own default", as: null };
  const other = effective(settings, changed, next);
  const role = next === "models.worker" ? "Worker" : "Reviewer";
  return { value: other.value, from: other.from, as: role };
}

/**
 * Claude Code's model aliases, which each model's dropdown suggests, and the name each is
 * shown under. Any other name typed is passed on as written.
 * @type {Record<string, string>}
 */
export const MODEL_NAMES = {
  best: "Best",
  fable: "Fable",
  sonnet: "Sonnet",
  opus: "Opus",
  haiku: "Haiku",
  "sonnet[1m]": "Sonnet (1M context)",
  "opus[1m]": "Opus (1M context)",
  opusplan: "Opus plan",
};

/** What a model is shown as: an alias's name, or the value as written. @param {string} value */
export const modelName = (value) =>
  Object.hasOwn(MODEL_NAMES, value) ? MODEL_NAMES[value] : value;

/**
 * What a typed model sends: the exact alias when it's one or its name, in any case, and
 * otherwise what was typed.
 * @param {string} typed
 */
export function modelValue(typed) {
  const text = typed.trim();
  const lower = text.toLowerCase();
  const alias = Object.entries(MODEL_NAMES).find(
    ([value, name]) => value === lower || name.toLowerCase() === lower,
  );
  return alias ? alias[0] : text;
}

/** The agents a role could run on. Heelr runs Claude Code alone, so this sends nothing. */
export const AGENTS = [
  { value: "claude-code", label: "Claude Code", on: true, off: false },
  ...["Pi", "Codex", "Antigravity"].map((name) => ({
    value: name.toLowerCase(),
    label: name,
    on: false,
    off: true,
  })),
];

/**
 * What a key does in an open list with `at` highlighted: move the highlight past what
 * can't be picked, pick it, or close the list. Null for any other key.
 * @param {string} key
 * @param {{ off?: boolean }[]} choices
 * @param {number} at
 * @returns {{ at: number } | { pick: number } | { close: true } | null}
 */
export function listKey(key, choices, at) {
  if (key === "escape") return { close: true };
  if (key === "enter")
    return choices[at] && !choices[at].off ? { pick: at } : null;
  const step = key === "down" ? 1 : key === "up" ? -1 : 0;
  if (step === 0) return null;
  if (choices.every((one) => one.off)) return { at };
  // With nothing highlighted, Up starts from the end, as Down does from the start.
  let next = at < 0 && step < 0 ? 0 : at;
  do next = (next + step + choices.length) % choices.length;
  while (choices[next].off && next !== at);
  return { at: next };
}

/** A setting's row name. A model's is its role, without the words the heading says. */
function rowName(/** @type {NewSetting} */ { key, label }) {
  const [part, role, named] = key.split(".");
  if (part !== "models") return label;
  const name = named ?? role;
  return name.charAt(0).toUpperCase() + name.slice(1);
}

/** What a model's value is and where it's from. @param {ReturnType<typeof effective>} model */
export function modelNote({ value, from, as }) {
  if (as) return value ? `Same as ${as}: ${modelName(value)}` : `Same as ${as}`;
  return value ? `${modelName(value)}, from ${from}` : "Claude Code's default";
}

/**
 * What the dropdown of the model `key` lists: what the space would get with none picked,
 * whose `value` is null, then each alias.
 * @param {NewSetting[]} settings
 * @param {Record<string, string>} changed
 * @param {string} key
 */
export function modelChoices(settings, changed, key) {
  const picked = changed[key]?.trim() ?? "";
  const unset = effective(settings, changedWith(changed, key, null), key);
  return [
    { value: null, label: modelNote(unset), on: picked === "" },
    ...Object.keys(MODEL_NAMES).map((alias) => ({
      value: alias,
      label: modelName(alias),
      on: alias === picked,
    })),
  ];
}

/** The id of the section that has the setting `key`. @param {string} key */
function sectionOf(key) {
  const part = key.split(".")[0];
  return SECTIONS.some((one) => one.id === part) ? part : SECTIONS[0].id;
}

/**
 * @typedef {{ section: string, field: string, value: string, reason: string }} Refused
 * What `heelr` refused: the field, and the value it was sent.
 */

/**
 * @typedef {{ section: string, field: string, reason: string, empty: boolean, stops: boolean }} Problem
 * What's to fix. An `empty` field has nothing wrong typed in it. One that `stops` greys
 * `Start`, and the rest only mark their section.
 */

/** What the form holds for `field`. @param {SpaceForm} form @param {string} field */
function heldBy(form, field) {
  if (field === "folder") return form.folder.trim();
  if (field === "playbook") return form.playbook ?? "";
  return form.changed[field]?.trim() ?? "";
}

/**
 * Everything the dialog knows is to fix, without asking `heelr`, the first to fix first.
 * What `heelr` said of the folder or refused is marked until its value changes. It stops no
 * start, because the fix can be outside the dialog, and a start asks `heelr` again first.
 * @param {SpaceForm} form
 * @param {string | null} folderError What `heelr` said of the folder as typed.
 * @param {Refused | null} refused
 * @returns {Problem[]}
 */
export function startProblems(form, folderError, refused) {
  /** @type {Problem[]} */
  const problems = [];
  const space = { section: "space", field: "folder" };
  const mistyped = folderProblem(form.folder);
  if (form.folder.trim() === "") {
    const reason = "Choose a folder";
    problems.push({ ...space, reason, empty: true, stops: true });
  } else if (mistyped) {
    problems.push({ ...space, reason: mistyped, empty: false, stops: true });
  } else if (folderError) {
    const reason = capitalised(folderError);
    problems.push({ ...space, reason, empty: false, stops: false });
  }
  return [...problems, ...stillRefused(form, refused)];
}

/** What `heelr` refused, while the form still holds it. @param {SpaceForm} form @param {Refused | null} refused @returns {Problem[]} */
function stillRefused(form, refused) {
  if (!refused || heldBy(form, refused.field) !== refused.value) return [];
  const { section, field, reason } = refused;
  return [{ section, field, reason, empty: false, stops: false }];
}

/** Why `Start` is greyed, or null while it can be pressed. @param {Problem[]} problems */
export function startBlock(problems) {
  return problems.find((one) => one.stops)?.reason ?? null;
}

/**
 * The field a start was refused for, or null when `heelr` names none.
 * @param {string | null} error What `heelr` said.
 * @param {NewSetting[]} settings
 * @param {SpaceForm} sent
 * @param {string} [first] The dialog's first section, which has the playbook.
 * @returns {Refused | null}
 */
export function refusal(error, settings, sent, first = "space") {
  if (!error) return null;
  // A failed `hc` command is printed whole, with the drover's task and the first request
  // in it, so nothing from there on names what heelr refused.
  const [said] = error.split("`hc ");
  // As heelr names a setting: `key`, or the `--set` it refused.
  const named = settings.find(
    ({ key }) => said.includes(`'${key}=`) || said.includes(`\`${key}\``),
  );
  const field = named
    ? named.key
    : /no playbook `|can't name a playbook/.test(said)
      ? "playbook"
      : said.includes("can't start a drover in ")
        ? "folder"
        : null;
  if (!field) return null;
  const section = named ? sectionOf(field) : first;
  // Short, for a tooltip: the foot shows all that heelr said.
  const value = heldBy(sent, field);
  const label = named
    ? rowName(named)
    : field === "folder"
      ? "Folder"
      : "Playbook";
  const reason = `heelr refused ${label}${value ? `: ${value}` : ""}`;
  return { section, field, value, reason };
}

const FAKE_READS_NONE =
  "Fake agents use no model, and play a script that needs the default review settings";

const SPACE_ICON = "mods/workspace-chrome/folder.svg";
// The mark the tab bar draws for Heelr.
const DEMO_ICON = "mods/heelr/heelr.svg";
export const PULL_ICON = "mods/heelr-menu/git-pull-request-arrow.svg";

/**
 * A dialog's sections. `mark` is the triangle beside one, red for what's wrong and the
 * warning colour for what's still to choose. `off` is why all of one is greyed.
 * @param {NewSetting[]} settings
 * @param {Record<string, string>} changed
 * @param {Problem[]} problems
 * @param {{ fake: boolean } | null} [demo] What the Demo dialog holds, or null in New Space.
 */
export function spaceSections(settings, changed, problems, demo = null) {
  return [
    demo
      ? { id: "demo", title: "Demo", icon: DEMO_ICON, rows: [] }
      : { id: "space", title: "Space", icon: SPACE_ICON, rows: [] },
    ...settingSections(settings, changed),
    { id: "pull", title: "Pull request", icon: PULL_ICON, rows: [] },
  ].map(({ id, title, icon, rows }) => {
    const unread = demo?.fake && rows.length > 0 ? FAKE_READS_NONE : null;
    const off = id === "pull" ? NOT_BUILT : unread;
    const here = problems.filter((one) => one.section === id);
    const wrong = here.filter((one) => !one.empty);
    const why = (wrong.length ? wrong : here).map((one) => one.reason);
    const colour = /** @type {"blocked" | "ansi3"} */ (
      wrong.length ? "blocked" : "ansi3"
    );
    const mark = why.length ? { colour, why: why.join("\n") } : null;
    return { id, title, icon, rows, mark, off };
  });
}

/**
 * The Demo dialog's main button: what it says, what a press does, and why it's greyed.
 * While `heelr` hasn't said whether a demo runs, a press asks again.
 * @param {"starts" | "asks" | null} doing What the dialog waits for `heelr` to do.
 * @param {unknown} running The demo that runs, null for none, and undefined until known.
 * @returns {{ label: string, does: "starts" | "asks" | null, why: string | null }}
 */
export function demoPress(doing, running) {
  if (doing) {
    const why = doing === "starts" ? "Starting the demo" : "Asking heelr";
    return { label: "Start", does: null, why };
  }
  return running === undefined
    ? { label: "Try again", does: "asks", why: null }
    : { label: "Start", does: running === null ? "starts" : null, why: null };
}

// The model a second one is designed to take turns with.
const ALTERNATES = "models.reviewer";

/**
 * The dialog's sections of settings, in order, by the part of a key before its first dot. The
 * first takes a setting of any other part. They're a copy of `heelr-settings`'s.
 */
export const SECTIONS = [
  {
    id: "general",
    title: "General",
    icon: "mods/workspace-chrome/settings.svg",
  },
  { id: "review", title: "Review", icon: "mods/heelr-settings/review.svg" },
  { id: "models", title: "Models", icon: "mods/heelr-settings/bot.svg" },
];

/**
 * A row for each setting a space can have of its own, by section. A count has `less` and
 * `more`, and a switch `turn`: the text each would set. A model has none, and takes text.
 * `shown` is what the row's control shows, and `note` says where that's from.
 * @param {NewSetting[]} settings
 * @param {Record<string, string>} changed
 */
export function settingSections(settings, changed) {
  const rows = settings.map((setting) => {
    const { value, from, as } = effective(settings, changed, setting.key);
    const kind =
      typeof setting.value === "number"
        ? "count"
        : typeof setting.value === "boolean"
          ? "switch"
          : "model";
    const count = Number(value);
    const on = value === "true";
    return {
      key: setting.key,
      label: rowName(setting),
      about: setting.about,
      kind,
      shown: kind === "switch" ? (on ? "on" : "off") : value,
      on,
      changed: Boolean(changed[setting.key]?.trim()),
      note: kind === "model" ? modelNote({ value, from, as }) : `From ${from}`,
      less: kind === "count" && count > 1 ? String(count - 1) : null,
      more: kind === "count" ? String(count + 1) : null,
      turn: kind === "switch" ? String(!on) : null,
      // PLAN.md designs a second reviewer to take every other round, and it isn't built.
      alternates: setting.key === ALTERNATES,
    };
  });
  return SECTIONS.map((section) => ({
    ...section,
    rows: rows.filter((row) => sectionOf(row.key) === section.id),
  })).filter((section) => section.rows.length > 0);
}

/**
 * `changed` with `key` set to `value`, or without it when `value` is null or blank, so the
 * space takes what it would have.
 * @param {Record<string, string>} changed
 * @param {string} key
 * @param {string | null} value
 */
export function changedWith(changed, key, value) {
  const next = { ...changed };
  if (value === null || value.trim() === "") delete next[key];
  else next[key] = value;
  return next;
}

/**
 * {@link changedWith} for a row's control: a count or a switch put back to the value its row
 * started from is unchanged. A model's row starts at `Default`, which is null.
 * @param {NewSetting[]} settings
 * @param {Record<string, string>} changed
 * @param {string} key
 * @param {string | null} value
 * @param {boolean} [made] Whether the space is made. A failed `heelr up` may have written
 *   another value in it, so the one put back is kept, and sent.
 */
export function changedFrom(settings, changed, key, value, made = false) {
  const start = settings.find((one) => one.key === key)?.value;
  const back = !made && typeof start !== "string" && String(start) === value;
  return changedWith(changed, key, back ? null : value);
}

/**
 * The arguments of the app's `space.new` for the form. The app names a space with no name
 * after its folder.
 * @param {SpaceForm} form
 * @param {string | null} machine
 */
export function newSpaceArgs(form, machine) {
  const name = form.name.trim();
  return {
    folder: form.folder.trim(),
    ...(name ? { name } : {}),
    // Empty is this computer: with none, the app takes the shown space's machine.
    machine: machine ?? "",
  };
}

/**
 * @typedef {{ id: string, name: string, folder: string, machine: string | null, active: boolean }} OpenSpace
 * A space, as `spaces()` gives it. `folder` is empty for one at home.
 */

/** A folder as two spaces would both write it. @param {string} folder */
const plainFolder = (folder) => folder.trim().replace(/(?<=.)[\\/]+$/, "");

/**
 * The folders of the open spaces on `machine`, the shown space's first, each once, with the
 * name of a space there. A space at home has none, because the app doesn't say where that is.
 * @param {OpenSpace[]} spaces
 * @param {string | null} machine
 * @param {Set<string>} [gone] The folders to leave out, as this function gave them.
 */
export function openFolders(spaces, machine, gone = new Set()) {
  /** @type {Map<string, string>} */
  const found = new Map();
  const shown = [...spaces].sort((a, b) => Number(b.active) - Number(a.active));
  for (const space of shown) {
    const folder = plainFolder(space.folder);
    if (space.machine === machine && folder && !found.has(folder))
      found.set(folder, space.name);
  }
  for (const folder of gone) found.delete(folder);
  return [...found].map(([folder, name]) => ({ folder, name }));
}

/**
 * Whether `git -C <folder> --version` says the folder is gone. Any other failure can't tell,
 * such as a machine that doesn't answer, a locked folder, or a git in another language.
 * @param {{ code: number, stderr: string } | null} ran Null when git didn't run.
 */
export const folderGone = (ran) =>
  ran?.code === 128 &&
  /: (No such file or|Not a) directory\s*$/.test(ran.stderr);

/**
 * The name the Herdr app gives a space nobody named: the last part of its folder's Git
 * checkout, or of the folder outside Git. The app's `space_name` in `src/model.rs` is the
 * rule. It says `~` for the home folder, which a mod can't tell.
 * @param {string} folder
 * @param {string} checkout What `git rev-parse --show-toplevel` prints there, or empty.
 */
export function spaceName(folder, checkout) {
  const path = plainFolder(checkout || folder);
  return path.split(/[\\/]/).filter(Boolean).at(-1) ?? path;
}

/**
 * A path short enough to show beside a space's name: as it is, or `…` and as many of its
 * last parts as fit in `most` characters, the last one whatever its length.
 * @param {string} path
 * @param {number} [most]
 */
export function shortPath(path, most = 36) {
  if (path.length <= most) return path;
  const starts = [...path.matchAll(/[\\/]/g)].map((found) => found.index);
  const fits = starts.find((at) => path.length - at < most);
  return `…${path.slice(fits ?? starts.at(-1) ?? 0)}`;
}

/**
 * What to say of a folder that already has a space, or null. It stops nothing.
 * @param {string} folder
 * @param {OpenSpace[]} spaces
 * @param {string | null} machine
 * @param {string[]} run The ids of the spaces Heelr runs.
 */
export function folderNote(folder, spaces, machine, run) {
  const path = plainFolder(folder);
  const there = spaces.filter(
    (space) => space.machine === machine && plainFolder(space.folder) === path,
  );
  if (path === "" || there.length === 0) return null;
  return there.some((space) => run.includes(space.id))
    ? "Heelr already works in this folder"
    : "A space already works in this folder";
}

/**
 * What's said under `Folder`: what's to fix in it, or else the note about it, then that it's
 * fixed once the dialog's space is made.
 * @param {string | null} made The space's id.
 * @param {{ reason: string, empty: boolean } | undefined} problem
 * @param {string | null} note
 * @returns {{ text: string, colour: "ansi3" | "muted" | "foreground" }[]}
 */
export function folderLines(made, problem, note) {
  const fixed =
    "The space is already made here. Close this to use another folder.";
  const first = problem?.reason ?? (made ? null : note);
  return [
    ...(first
      ? [
          {
            text: first,
            colour: /** @type {"ansi3" | "muted"} */ (
              problem?.empty ? "ansi3" : "muted"
            ),
          },
        ]
      : []),
    ...(made
      ? [{ text: fixed, colour: /** @type {const} */ ("foreground") }]
      : []),
  ];
}

/**
 * @typedef {{ before: string[], folder: string, name: string, machine: string | null }} Asked
 * What a press asked the app for, with the ids of the spaces there were before it.
 */

/**
 * The id of the space the app made for `asked`, or null unless exactly one could be it.
 * The app gives a space's folder as it was asked for, so only a last slash can differ.
 * @param {Asked} asked
 * @param {Omit<OpenSpace, "active">[]} now
 */
export function madeSpace(asked, now) {
  const name = asked.name.trim();
  const made = now.filter(
    (space) =>
      !asked.before.includes(space.id) &&
      space.machine === asked.machine &&
      plainFolder(space.folder) === plainFolder(asked.folder) &&
      (name === "" || space.name === name),
  );
  return made.length === 1 ? made[0].id : null;
}

/**
 * The space a press goes on with: the one the last press asked for, made after the dialog
 * stopped waiting, while the form still asks for the same. Null makes a new one, because
 * taking somebody else's space is worse than leaving one to close.
 * @param {Asked | null} asked
 * @param {SpaceForm} form
 * @param {string | null} machine
 * @param {Omit<OpenSpace, "active">[]} now
 */
export function lateSpace(asked, form, machine, now) {
  const same =
    asked !== null &&
    asked.machine === machine &&
    asked.name.trim() === form.name.trim() &&
    plainFolder(asked.folder) === plainFolder(form.folder);
  return same ? madeSpace(asked, now) : null;
}

/** The form as `Start` was pressed, which the whole start uses. @param {SpaceForm} form */
export function sentForm(form) {
  return { ...form, changed: { ...form.changed } };
}

/**
 * What `heelr up` runs as for the space the app made. A field nobody changed adds nothing.
 * @param {string} space The space's id, as `spaces()` gives it.
 * @param {SpaceForm} form
 * @param {{ key: string }[]} settings The rows the folder has, as `settings show` lists them.
 */
export function upArgs(space, form, settings) {
  const prompt = form.prompt.trim();
  return [
    "up",
    "--json",
    "--space",
    space,
    `--folder=${form.folder.trim()}`,
    ...(form.playbook ? [`--playbook=${form.playbook}`] : []),
    ...(prompt ? [`--prompt=${prompt}`] : []),
    ...(form.debug ? ["--debug"] : []),
    ...setArgs(form, settings),
  ];
}

/**
 * A `--set` for each changed setting. A change to a row that `settings` lacks is shown
 * nowhere, so it isn't sent.
 * @param {SpaceForm} form
 * @param {{ key: string }[]} settings
 */
const setArgs = (form, settings) =>
  settings.flatMap(({ key }) => {
    const value = form.changed[key]?.trim();
    return value ? ["--set", `${key}=${value}`] : [];
  });

/** @typedef {{ ok: true, code: number, stdout: string, stderr: string } | { ok: false, error: string }} Ran */

/**
 * The JSON of a command that starts something, or why it failed.
 * @param {Ran} ran
 * @returns {{ ok: true, value: any } | { ok: false, error: string }}
 */
function started(ran) {
  if (ran.ok !== true) return { ok: false, error: ran.error };
  if (ran.code !== 0)
    return { ok: false, error: ran.stderr || `heelr exited ${ran.code}` };
  try {
    return { ok: true, value: JSON.parse(ran.stdout) };
  } catch {
    return { ok: false, error: "heelr printed something that isn't JSON" };
  }
}

/**
 * What New Space makes of `heelr up`: why it failed, or what the engineer still has to
 * read. With nothing to read, the dialog closes.
 * @param {Ran} ran
 * @returns {{ error: string, notes: string[] } | { error: null, notes: string[] }}
 */
export function upOutcome(ran) {
  const up = started(ran);
  if (up.ok !== true)
    return {
      error: `The space is made, but heelr up failed: ${up.error}`,
      notes: [],
    };
  const { address, task_sent, reason, prompt, prompt_sent, skills_fix } =
    up.value;
  const notes = [];
  if (up.value.started === false)
    notes.push(`The space already had a drover, in terminal ${address}.`);
  if (task_sent === false)
    notes.push(
      `The drover has no task yet: answer it in terminal ${address}.${reason ? ` ${reason}` : ""}`,
    );
  if (prompt && !prompt_sent)
    notes.push(
      `The first request wasn't sent: type it in terminal ${address}.`,
    );
  if (skills_fix) notes.push(skills_fix);
  notes.push(...(up.value.settings ?? []));
  return { error: null, notes };
}

/**
 * A dialog's title, with the machine it acts on when that isn't this one, as Heelr Debug's
 * header says it.
 * @param {string} title
 * @param {string | null} machine
 */
export const titleOn = (title, machine) =>
  machine ? `${title} on ${machine}` : title;

/** The demo's own tasks. A test compares them with `TASKS` in `demo/script.rs`. */
export const DEMO_TASKS = [
  "Stop the ledger overdrawing an account.",
  "Refuse an order with no lines.",
];

/** The most tasks a demo takes, as `MOST_TASKS` in `demo/options.rs` says. */
export const MOST_TASKS = 3;

/**
 * What the Demo dialog holds beside what it shares with New Space's form. It starts on fake
 * agents, which cost nothing.
 */
export const demoForm = () => ({
  fake: true,
  artifact: false,
  tasks: DEMO_TASKS.join("\n"),
});

/** The tasks a demo would do: fake agents do its own alone. @param {ReturnType<typeof demoForm>} demo */
const tasksOf = ({ fake, tasks }) =>
  fake
    ? DEMO_TASKS
    : tasks
        .split("\n")
        .map((task) => task.trim())
        .filter(Boolean);

/**
 * The settings a demo takes, with what each is when nobody changes it. A demo starts from
 * Heelr's own review settings, and leaves out how the engineer reads a diff.
 * @param {(NewSetting & { default?: NewSetting["value"], set?: boolean })[]} settings
 *   As `heelr settings show` lists them.
 * @returns {NewSetting[]}
 */
export const demoSettings = (settings) =>
  settings.flatMap((one) => {
    if (one.key.startsWith("models."))
      return [{ ...one, from: one.set ? "yours" : "default" }];
    if (!one.key.startsWith("review.") || typeof one.value !== "number")
      return [];
    return [{ ...one, value: one.default ?? one.value, from: "default" }];
  });

/**
 * What's to fix in the Demo dialog, as {@link startProblems} says it for New Space.
 * @param {SpaceForm} form
 * @param {ReturnType<typeof demoForm>} demo
 * @param {Refused | null} refused
 * @returns {Problem[]}
 */
export function demoProblems(form, demo, refused) {
  const count = tasksOf(demo).length;
  const tasks = { section: "demo", field: "tasks", stops: true };
  if (count === 0) return [{ ...tasks, reason: "Write a task", empty: true }];
  if (count > MOST_TASKS) {
    const reason = `A demo takes ${MOST_TASKS} tasks at most, and this has ${count}`;
    return [{ ...tasks, reason, empty: false }];
  }
  // Fake agents are sent no setting, so a refused one is nothing to fix.
  return stillRefused(form, refused).filter(
    (one) => !demo.fake || one.section === "demo",
  );
}

/**
 * What `heelr demo` runs as. What fake agents can't take is greyed, so it isn't sent.
 * @param {ReturnType<typeof demoForm>} demo
 * @param {SpaceForm} form
 * @param {{ key: string }[]} settings
 */
export function demoArgs(demo, form, settings) {
  const tasks = tasksOf(demo);
  const own = tasks.join("\n") === DEMO_TASKS.join("\n");
  return [
    "demo",
    "--json",
    ...(form.playbook ? [`--playbook=${form.playbook}`] : []),
    ...(form.debug ? ["--debug"] : []),
    ...(demo.fake
      ? ["--fake"]
      : [
          ...(demo.artifact ? ["--artifact"] : []),
          ...(own ? [] : tasks.map((task) => `--task=${task}`)),
          ...setArgs(form, settings),
        ]),
  ];
}

/**
 * How many agents a demo starts, with the reflector its end starts, and what they cost. The
 * verifiers aren't counted, because they start only for what a review finds.
 * @param {ReturnType<typeof demoForm>} demo
 * @param {string[] | undefined} reviewers The playbook's, or undefined until `heelr` lists them.
 */
export function demoAgents(demo, reviewers) {
  const tasks = tasksOf(demo).length;
  const count = reviewers && 2 + tasks * (1 + reviewers.length);
  const of = (/** @type {number} */ n, /** @type {string} */ what) =>
    `${n} ${what}${n === 1 ? "" : "s"}`;
  const cost = demo.fake
    ? "They're fake, so they use no model."
    : "They use your Claude allowance.";
  if (!count)
    return { short: "heelr hasn't said how many agents start", long: cost };
  return {
    short: `Starts at least ${of(count, demo.fake ? "fake agent" : "real agent")}`,
    long: `At least ${of(count, "agent")}: a drover, for each of ${of(tasks, "task")} a worker and ${of(reviewers.length, "reviewer")}, and one that starts as the demo ends and reads what they learned. A review that finds something adds verifiers. ${cost}`,
  };
}

/**
 * What the foot says while a start waits on an agent that might ask something first. The
 * dialog covers that agent's terminal, and the command carries on without the dialog.
 * @param {"space" | "demo"} view
 * @param {boolean} fake Whether the demo's agents are fake, which ask nothing.
 */
export function waitingNote(view, fake) {
  if (view === "space")
    return "If the drover asks something, such as to trust the folder, close this and answer in its terminal. The start carries on.";
  return fake
    ? null
    : "Claude Code might ask you to trust the demo's repository. Close this, and answer in the drover's terminal in space heelr-demo. The demo carries on.";
}

/**
 * Reads the output of `heelr demo status --json`.
 * @param {string} stdout
 * @returns {{ ok: true, value: { line: string } | null } | { ok: false, error: string }}
 */
export function parseDemoStatus(stdout) {
  let status;
  try {
    status = JSON.parse(stdout);
  } catch {
    return { ok: false, error: "heelr printed something that isn't JSON" };
  }
  if (status?.schema !== DEMO_SCHEMA)
    return {
      ok: false,
      error: `this mod reads demo schema ${DEMO_SCHEMA}, and heelr printed schema ${status?.schema}`,
    };
  return { ok: true, value: status.demo };
}

/**
 * The demo that runs, null for none, or undefined while `heelr` hasn't said, or listed the
 * playbooks, so that nothing starts. A demo that runs shows whatever is `missing`.
 * @param {ReturnType<typeof parseDemoStatus>} status
 * @param {string | null} missing Why the playbooks are missing.
 */
export function demoKnown(status, missing) {
  if (status.ok !== true) return { running: undefined, error: status.error };
  if (status.value || !missing) return { running: status.value, error: null };
  return { running: undefined, error: missing };
}

/** Why unread settings stop a demo, or null: fake agents read none. @param {string | null} unread @param {{ fake: boolean }} demo @param {unknown} running */
export const demoUnread = (unread, demo, running) =>
  demo.fake || running ? null : unread;

/**
 * What the Demo dialog makes of `heelr demo`: the space to show, or why it failed.
 * @param {Ran} ran
 * @returns {{ error: string, space: null, notes: string[] } | { error: null, space: string, notes: string[] }}
 */
export function demoOutcome(ran) {
  const demo = started(ran);
  if (demo.ok !== true) return { error: demo.error, space: null, notes: [] };
  const { space, drover, task_sent } = demo.value;
  const notes =
    task_sent === false
      ? [
          `The drover has no task yet: answer it in terminal ${drover}, then end the demo and start it again.`,
        ]
      : [];
  return { error: null, space, notes };
}

/**
 * How long a key that was pressed again counts as held, in ms: docs/dock.md, "Letter keys".
 */
export const HELD_MS = 1000;

/**
 * The button on screen that a letter key presses, or null. A greyed one takes no key, a
 * modifier stops every key, and a held key counts once.
 * @template {{ label: string, act: unknown }} T
 * @param {{ key: string, modifiers: object, is_held?: boolean }} event
 * @param {{ key: string, at: number } | null} last The key that's down, and when it was last
 *   seen to be.
 * @param {number} now
 * @param {T[]} buttons
 * @returns {T | null}
 */
export function letterPress({ key, modifiers, is_held }, last, now, buttons) {
  const held = is_held || (last?.key === key && now - last.at < HELD_MS);
  if (held || Object.values(modifiers).some(Boolean)) return null;
  return (
    buttons.find(({ label, act }) => act && label[0].toLowerCase() === key) ??
    null
  );
}

/**
 * What a button says to a screen reader, which names its key while it can be pressed, and
 * its tooltip: why a greyed one can't be, or nothing.
 * @param {string} label
 * @param {boolean} live
 * @param {string | null} why
 * @returns {{ announced: string, tip: string | null }}
 */
export function buttonSays(label, live, why) {
  return live
    ? { announced: `${label}, key ${label[0]}`, tip: null }
    : { announced: label, tip: why };
}

/**
 * What a key that's no letter does in a dialog: `Ctrl+Enter` or `Cmd+Enter` starts, and Esc
 * closes.
 * @param {{ key: string, modifiers: { control?: boolean, platform?: boolean } }} event
 */
export function formKey({ key, modifiers }) {
  if (key === "escape") return "close";
  if (key === "enter" && (modifiers.control || modifiers.platform))
    return "start";
  return null;
}

/**
 * Why the folder can't be used, before anything is asked of `heelr`, or null. A relative
 * path would mean one folder to the app and another to `heelr`.
 * @param {string} folder
 */
export function folderProblem(folder) {
  const path = folder.trim();
  if (path === "") return "Choose a folder";
  return /^(\/|[A-Za-z]:[\\/]|\\\\)/.test(path)
    ? null
    : "Type the folder's full path, such as /home/you/project";
}
