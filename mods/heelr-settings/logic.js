// Everything the settings dialog decides. This file imports nothing from the app, so
// `node --test` runs it. main.js only turns what these functions return into elements.

// The types of what `heelr settings show --json` prints, which `just types` writes from the
// CLI's own. They're read by `just typecheck` alone: the installed mod has no such file.
/** @typedef {import("../types/heelr").SettingsShown} SettingsShown */
/** @typedef {import("../types/heelr").Setting} Setting */
/** @typedef {{ key: string, value: number | boolean | string | null }} Change */

/** The version of `heelr settings show --json` this mod reads. */
export const SCHEMA = 1;

// What the dialog calls each section, by the part of a setting's key before its first dot.
// Each of these has an icon of its own in the mod's folder.
/** @type {Record<string, string>} */
const TITLES = { news: "News", review: "Review", clean: "Cleaning up" };

// The icon of a section this mod doesn't know: the app's own for settings.
const OTHER_ICON = "mods/workspace-chrome/settings.svg";

/**
 * The programs to try for the CLI, in order. herdr-core runs a program with the PATH the
 * core started with, which on Linux and macOS leaves out `~/.local/bin`, where the CLI is
 * installed. A program runs in the machine's home folder, so the second candidate is the
 * install path relative to it.
 * @param {string | undefined} known The candidate that last started on this machine.
 */
export function candidates(known) {
  const all = ["heelr", ".local/bin/heelr"];
  return known && all.includes(known)
    ? [known, ...all.filter((name) => name !== known)]
    : all;
}

/**
 * The arguments that have heelr print the engineer's settings, or change one first. A
 * change with no value removes the setting, so it has its default again.
 * @param {Change | null} change
 */
export function settingsArgs(change) {
  if (change === null) return ["settings", "show", "--json"];
  return change.value === null
    ? ["settings", "unset", change.key, "--json"]
    : ["settings", "set", change.key, String(change.value), "--json"];
}

/**
 * Reads the output of `heelr settings show --json`, which `set` and `unset` print too.
 * @param {string} stdout
 * @returns {{ ok: true, shown: SettingsShown } | { ok: false, error: string }}
 */
export function parseSettings(stdout) {
  let shown;
  try {
    shown = JSON.parse(stdout);
  } catch {
    return { ok: false, error: "heelr printed something that isn't JSON" };
  }
  if (shown?.schema !== SCHEMA) {
    return {
      ok: false,
      error: `this mod reads settings schema ${SCHEMA}, and heelr printed schema ${shown?.schema}`,
    };
  }
  return { ok: true, shown };
}

/**
 * The settings as they are once heelr has made a change, so the dialog shows a click at
 * once and the next click counts from it. heelr's own answer replaces this when it comes.
 * @param {SettingsShown} shown
 * @param {Change} change
 * @returns {SettingsShown}
 */
export function applied(shown, change) {
  return {
    ...shown,
    settings: (shown.settings ?? []).map((setting) => {
      if (setting.key !== change.key) return setting;
      return change.value === null
        ? { ...setting, value: setting.default, set: false }
        : { ...setting, value: change.value, set: true };
    }),
  };
}

/**
 * A setting's value as the dialog words it: a count or text as it is, a switch as on or off,
 * and text that nothing sets as none.
 * @param {number | boolean | string} value
 */
function settingText(value) {
  if (value === "") return "none";
  if (typeof value !== "boolean") return String(value);
  return value ? "on" : "off";
}

/**
 * A setting as a row: what it's called and decides on the left, and what its control
 * shows and asks for on the right. A count has `less` and `more`, and `less` is null at
 * 1, which is the least it takes. A switch has `turn`, the change that turns it the other
 * way, and `on`. One of a few values has `picks`, one for each, with the one in effect
 * `on`. Other text has none of these. `reset` is null for a setting the engineer's file
 * doesn't set.
 * @param {Setting} setting
 */
function settingRow(setting) {
  const { key, value } = setting;
  const to = (/** @type {number | boolean | string} */ next) => ({
    key,
    value: next,
  });
  const choices = setting.choices ?? [];
  const count = typeof value === "number" ? value : null;
  const how =
    typeof value === "string" && choices.length === 0
      ? ` Set it with \`heelr settings set ${key} <model>\`.`
      : "";
  return {
    key,
    label: setting.label,
    about: `${setting.about}. Default: ${settingText(setting.default)}.${how}`,
    value: settingText(value),
    on: value === true,
    less: count !== null && count > 1 ? to(count - 1) : null,
    more: count !== null ? to(count + 1) : null,
    turn: typeof value === "boolean" ? to(!value) : null,
    picks: choices.map((choice) => ({
      label: choice.charAt(0).toUpperCase() + choice.slice(1),
      on: choice === value,
      change: to(choice),
    })),
    reset: setting.set ? { key, value: null } : null,
  };
}

/**
 * The dialog's sections, in the order heelr first lists a setting of each, with a row for
 * each of its settings. A setting belongs to the section its key names before the first
 * dot: `review.rounds` is under `review`. A section this mod has no name for takes its
 * key's, and the app's icon for settings.
 * @param {SettingsShown} shown
 */
export function sections(shown) {
  /** @type {{ id: string, title: string, icon: string, rows: ReturnType<typeof settingRow>[] }[]} */
  const all = [];
  for (const setting of shown.settings ?? []) {
    const id = setting.key.split(".")[0];
    let section = all.find((one) => one.id === id);
    if (!section) {
      const known = Object.hasOwn(TITLES, id);
      section = {
        id,
        title: known ? TITLES[id] : id.charAt(0).toUpperCase() + id.slice(1),
        icon: known ? `mods/heelr-settings/${id}.svg` : OTHER_ICON,
        rows: [],
      };
      all.push(section);
    }
    section.rows.push(settingRow(setting));
  }
  return all;
}

/**
 * The section the dialog shows: the one the engineer picked, or the first while they've
 * picked none, or picked one heelr no longer lists.
 * @param {ReturnType<typeof sections>} all
 * @param {string | null} picked
 */
export function current(all, picked) {
  return all.find((section) => section.id === picked) ?? all[0] ?? null;
}

/**
 * Where the shown settings are kept, for the line under them: each machine has a file of
 * its own.
 * @param {SettingsShown} shown
 * @param {string | null | undefined} machine The machine the shown space is on.
 */
export function kept(shown, machine) {
  return `Kept in ${shown.file}${machine ? ` on ${machine}` : ""}.`;
}

/**
 * The widest a setting's row is drawn, in the app's own pixels. In a wide dialog a control
 * at the far edge is hard to match with its label.
 */
export const ROW_WIDTH = 720;

/**
 * The sizes a dialog of settings is laid out with, in the app's own pixels, as `DESIGN.md`
 * rules. `heelr-menu` holds a copy, because a mod can't import
 * another's file, and a test compares the two.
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

// The dialog is sized as the Heelr Debug dialog is. A mod can't import another's file, so
// these are copies of the names in `heelr-debug`'s `logic.js`, and a test compares the two.

/**
 * The dialog's share of the window's width. The app sizes the width itself, from `width` in
 * `mod.json`, which a test compares with this too.
 */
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
 * The dialog's size in a window, in the app's own pixels, and whether it's compact: drawn
 * with a narrower list and less padding.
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

/**
 * The keys this mod handles, as the help dialog lists them: each key, and what it does.
 * Esc closes the dialog. `heelr-menu`'s `logic.js` holds a copy, and a test compares
 * them. A test fails when the mod handles a key this leaves out.
 * @type {[string, string][]}
 */
export const KEYS = [["Esc", "Close the dialog"]];
