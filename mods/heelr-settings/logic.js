// Everything the settings dialog decides. This file imports nothing from the app, so
// `node --test` runs it. main.js only turns what these functions return into elements.

// The types of what `heelr settings show --json` prints, which `just types` writes from the
// CLI's own. They're read by `just typecheck` alone: the installed mod has no such file.
/** @typedef {import("../types/heelr").SettingsShown} SettingsShown */
/** @typedef {import("../types/heelr").Setting} Setting */
/** @typedef {{ key: string, value: number | boolean | string | null }} Change */

/** The version of `heelr settings show --json` this mod reads. */
export const SCHEMA = 1;

/**
 * The dialog's sections, in order, by the part of a setting's key before its first dot. The
 * first takes a setting of any other part. `heelr-menu` has a copy, and a test compares them.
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

// What the dialog calls a value of a setting that has choices, where it isn't the value's
// own word with a capital.
/** @type {Record<string, string>} */
const CHOICES = {
  "green-red": "Green and red",
  "blue-orange": "Blue and orange",
};

/** What the dialog calls a choice, on its button and as a default. @param {string} choice */
const choiceName = (choice) =>
  CHOICES[choice] ?? choice.charAt(0).toUpperCase() + choice.slice(1);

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
 * Claude Code's model aliases, and the name each is shown under. `heelr-menu`'s New Space
 * lists the same ones, and a test compares the two.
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
 * One line of a list. `off` is one that can't be picked, because it isn't built, and
 * `change` is what a pick asks for, or null when it changes nothing.
 * @typedef {{ label: string, on: boolean, off: boolean, change: Change | null }} Choice
 */

/**
 * The agents a role could run on. Heelr runs Claude Code alone, so a pick changes nothing.
 * @type {Choice[]}
 */
export const AGENTS = ["Claude Code", "Pi", "Codex", "Antigravity"].map(
  (label, index) => ({
    label,
    on: index === 0,
    off: index > 0,
    change: null,
  }),
);

/**
 * What a key does in an open list with `at` highlighted, or null for a key it doesn't take.
 * `heelr-menu` has a copy for New Space's lists, and a test compares the two.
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

/** Whether a setting is a role's model. @param {string} key */
const isModel = (key) => key.startsWith("models.");

/** A role's name, from its model's key. @param {string} key */
function roleName(key) {
  const name = key.slice(key.lastIndexOf(".") + 1);
  return name.charAt(0).toUpperCase() + name.slice(1);
}

/**
 * The setting a role's model comes from when nothing sets it, or null for the agent's own
 * default.
 * @param {string} key
 */
function fallback(key) {
  if (key === "models.reviewer") return "models.worker";
  if (key === "models.verifier" || key.startsWith("models.reviewers."))
    return "models.reviewer";
  return null;
}

/**
 * The model a role starts on, its own or the one it falls back to, or none for the agent's.
 * @param {Setting[]} all
 * @param {string | null} key
 * @returns {string}
 */
function modelOf(all, key) {
  if (key === null) return "";
  const own = String(all.find((one) => one.key === key)?.value ?? "");
  return own || modelOf(all, fallback(key));
}

/**
 * What a role with no model of its own starts on.
 * @param {Setting[]} all
 * @param {string} key
 */
export function unsetNote(all, key) {
  const from = fallback(key);
  if (from === null) return "Claude Code's default";
  const model = modelOf(all, from);
  const same = `Same as ${roleName(from)}`;
  return model ? `${same}: ${modelName(model)}` : same;
}

/**
 * What a model's list offers: `Default`, which removes the setting, then each alias. A model
 * written in the file that isn't an alias comes before them, in view as the list opens.
 * @param {Setting} setting
 * @returns {Choice[]}
 */
function modelChoices({ key, value }) {
  const names = Object.keys(MODEL_NAMES);
  const other = value === "" || names.includes(String(value)) ? [] : [value];
  return ["", ...other, ...names].map((model) => ({
    label: model === "" ? "Default" : modelName(String(model)),
    on: model === value,
    off: false,
    change: model === value ? null : { key, value: model || null },
  }));
}

/**
 * A setting as a row. Its control is `turn`, `less` and `more`, `picks`, or `models`, by the
 * kind of its value, and each change is null when it can't be made.
 * @param {Setting} setting
 * @param {Setting[]} all
 */
function settingRow(setting, all) {
  const { key, value } = setting;
  // Going back to the default removes the setting, as `Reset` does.
  const to = (/** @type {number | boolean | string} */ next) => ({
    key,
    value: next === setting.default ? null : next,
  });
  const choices = setting.choices ?? [];
  const count = typeof value === "number" ? value : null;
  const model = isModel(key);
  const unset = model && value === "" ? `${unsetNote(all, key)}. ` : "";
  return {
    key,
    label: model ? roleName(key) : setting.label,
    about: model
      ? `${unset}New agents only.`
      : `${setting.about}. Default: ${choices.length > 0 ? choiceName(String(setting.default)) : settingText(setting.default)}.`,
    tip: model ? `${setting.about}.` : null,
    value: settingText(value),
    on: value === true,
    less: count !== null && count > 1 ? to(count - 1) : null,
    more: count !== null ? to(count + 1) : null,
    turn: typeof value === "boolean" ? to(!value) : null,
    picks: choices.map((choice) => ({
      label: choiceName(choice),
      on: choice === value,
      change: to(choice),
    })),
    models: model ? modelChoices(setting) : [],
    // The row under it is a second reviewer's, which isn't built.
    alternates: key === "models.reviewer",
    reset: value === setting.default ? null : { key, value: null },
  };
}

/** The id of the section that has the setting `key`. @param {string} key */
function sectionOf(key) {
  const part = key.split(".")[0];
  return SECTIONS.some((one) => one.id === part) ? part : SECTIONS[0].id;
}

/**
 * The dialog's sections, each with a row for each of its settings, in heelr's order. One
 * with no setting is left out.
 * @param {SettingsShown} shown
 */
export function sections(shown) {
  const settings = shown.settings ?? [];
  return SECTIONS.map((section) => ({
    ...section,
    rows: settings
      .filter(({ key }) => sectionOf(key) === section.id)
      .map((setting) => settingRow(setting, settings)),
  })).filter((section) => section.rows.length > 0);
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
 * The copy icon beside that line: the file's path alone, and what the icon says.
 * @param {SettingsShown} shown
 * @param {boolean} copied Whether it was just pressed.
 */
export function keptCopy(shown, copied) {
  return {
    text: shown.file,
    says: copied ? "Copied" : "Copy the settings file's path",
    icon: copied ? "mods/heelr-debug/check.svg" : "mods/heelr-debug/copy.svg",
  };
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

/** A dialog's border, both sides together. */
const BORDER = 2;

/** The widest the dialog is drawn: the list of sections beside the widest card. */
export const WIDEST = LOOK.nav.wide + 2 * LOOK.page.x + ROW_WIDTH + BORDER;

// The widths and the layout of a model's row are New Space's, in `heelr-menu`, and a test
// compares the two.

/** The width of the list of agents. */
export const AGENT = 130;

/** The width of the effort's box. */
export const EFFORT = 96;

/** The width of a count's number between `−` and `+`, for three digits. */
export const COUNT = 34;

/** The room between two controls of a row. */
export const BOX_GAP = 8;

/** What each of a role's boxes is called: over the card, or over the box in a narrow dialog. */
export const COLUMNS = ["Agent", "Model", "Effort"];

/** The narrowest a model's list is drawn. */
export const MODEL_MIN = 96;

/** The width of a model's column of controls. */
export const CONTROLS = 440;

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
 * How the dialog lays out at `size`: `stacked` puts a model's controls under its label,
 * where the two don't fit side by side.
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
 * The room under the last thing on a page, never less than at its sides.
 * @param {{ x: number, y: number }} pad The room at the page's sides and at its top.
 */
export const roomBelow = ({ x, y }) => Math.max(x, y);

// The dialog has the size of `heelr-menu`'s dialogs. A mod can't import another's file, so
// each has these names, and a test compares the two.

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
 * The dialog's size in a window, in the app's own pixels, and whether it's compact: drawn
 * with a narrower list and less padding.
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

/**
 * The keys this mod handles, as the help dialog lists them. Tests compare `heelr-menu`'s
 * copy, and fail when the mod handles a key this leaves out.
 * @type {[string, string][]}
 */
export const KEYS = [
  ["Up / Down", "Move in an open list"],
  ["Enter", "Pick from an open list"],
  ["Esc", "Close an open list, and a second Esc closes the dialog"],
];
