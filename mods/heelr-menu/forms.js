// The New Space, Review a pull request, and Demo dialogs. main.js opens them as it does
// the others. Each function takes that view, whose state they keep. Every decision is in
// logic.js; this file asks the CLI and builds elements.
import { div, svg } from "gpui-kit";
import {
  Input,
  InputState,
  Popover,
  Textarea,
  TextareaState,
  h_flex,
  v_flex,
} from "gpui-base";
import {
  closeOverlay,
  exec,
  home,
  pickFolder,
  props,
  run,
  setShared,
  shared,
  spaces,
} from "herdr";
import { card, heading, sectionList } from "./card.js";
import {
  LOOK,
  ROW_WIDTH,
  AGENTS,
  COLUMNS,
  COUNT,
  DEMO_TASKS,
  KEY_OPACITY,
  MOST_TASKS,
  NOT_BUILT,
  PULL_ASK_KEY,
  PULL_ICON,
  PULL_REQUEST,
  PULLS_KEY,
  BOX_GAP,
  answerOf,
  capitalised,
  changedFrom,
  changedWith,
  demoAgents,
  demoPress,
  demoArgs,
  demoKnown,
  demoUnread,
  demoOutcome,
  demoProblems,
  demoSettings,
  folderGone,
  folderLines,
  folderNote,
  folderProblem,
  menuRows,
  openFolders,
  shortPath,
  SIGNAL_KEY,
  formKey,
  formLayout,
  parseWhich,
  pullFolder,
  pullHint,
  pullNamed,
  listKey,
  lateSpace,
  madeSpace,
  modelChoices,
  modelBoxes,
  modelName,
  modelValue,
  newSpaceArgs,
  parseDemoStatus,
  parseNewSettings,
  parsePlaybooks,
  playbookChoices,
  pullSays,
  whichPull,
  columnWidth,
  playbookWidth,
  ABOUT_LINES,
  aboutRoom,
  shortened,
  refusal,
  sentForm,
  spaceName,
  spaceSections,
  startBlock,
  startProblems,
  titleOn,
  upArgs,
  upOutcome,
  waitingNote,
} from "./logic.js";

/** @typedef {import("gpui-kit").Context} Context */
/** @typedef {Record<string, import("gpui-kit").Color>} Theme */
/** @typedef {import("./main.js").default} Menu */
/** @typedef {ReturnType<typeof spaceSections>[number]["rows"][number]} Row */

const ASK_MS = 15000;
// `heelr up` and `heelr demo` wait for an agent that asks to be trusted. The app runs a
// program for 10 minutes at most.
const START_MS = 600000;
const ENDING_MS = 60000;
// How long the app has to make a space, in steps of 100 ms.
const MADE_STEPS = 50;
// The narrowest a list is drawn, so a narrow box's names don't wrap.
const LIST_MIN = 200;
// A five-row text box's height, for the one that only holds its place.
const PROMPT = 116;
/** What an empty `Name` says until its folder is chosen. */
const UNNAMED = "Its folder's name";

const machine = () => /** @type {string | null} */ (props()?.machine ?? null);

const close = () => closeOverlay(props()?.overlay);

/**
 * A text field that keeps `form[field]` as it's typed.
 * @template {InputState | TextareaState} T
 * @param {Menu} view
 * @param {T} input
 * @param {(value: string, cx: Context) => void} changed
 * @param {((cx: Context) => void) | null} left What to do as the keyboard leaves it.
 * @returns {T}
 */
function watched(view, input, changed, left = null) {
  input.on("change", (_event, cx) => {
    changed(input.value(), cx);
    cx.notify();
  });
  input.on("submit", (event, cx) => {
    if (event.secondary) view.submit?.(cx);
    else left?.(cx);
  });
  // A list that closes gives the keyboard back to the field that had it.
  input.on("focus", () => {
    view.field = input;
  });
  if (left) input.on("blur", (_event, cx) => left(cx));
  return input;
}

/** @param {Menu} view */
function nameInput(view) {
  return watched(
    view,
    InputState.new({ placeholder: view.placeholder }),
    (value) => {
      view.form.name = value;
      namePlaceholder(view);
    },
  );
}

/**
 * Shows `view.wanted` in an empty `Name`. The app can't change a placeholder, so a new
 * text box takes the old one's place, and its keyboard.
 * @param {Menu} view
 */
function namePlaceholder(view) {
  if (view.placeholder === view.wanted || view.form.name !== "") return;
  const old = view.name;
  view.placeholder = view.wanted;
  view.name = nameInput(view);
  if (view.field === old) {
    view.field = view.name;
    if (view.section === "space") view.name.focus();
  }
  old?.release();
}

/** Asks for the playbooks, and gives why `heelr` couldn't list them. @param {Menu} view */
async function askPlaybooks(view) {
  const ran = await view.heelr(["playbook", "list", "--json"], ASK_MS);
  const listed = answerOf(ran, parsePlaybooks);
  if (listed.ok !== true) return listed.error;
  ({ playbooks: view.playbooks, reviewers: view.reviewers } = listed.value);
  return null;
}

/** @param {Menu} view @param {Context} cx */
export function openSpace(view, cx) {
  cx.spawn(async (cx) => {
    view.error = (await askPlaybooks(view)) ?? view.error;
    cx.notify();
  });
  // The id of the space the app made, kept so that a second try makes no second one.
  view.made = null;
  view.asked = null;
  view.done = false;
  view.folderError = null;
  view.readFolder = null;
  view.gone = new Set();
  view.wanted = UNNAMED;
  view.placeholder = UNNAMED;
  view.name = nameInput(view);
  view.folder = watched(
    view,
    InputState.new({ placeholder: "The full path of a folder" }),
    (value) => {
      view.form.folder = value;
      view.folderError = null;
    },
    (cx) => readSettings(view, cx),
  );
  view.prompt = watched(
    view,
    TextareaState.new({
      placeholder: "What the drover should do first",
      rows: 5,
    }),
    (value) => {
      view.form.prompt = value;
    },
  );
  view.submit = (/** @type {Context} */ cx) => startSpace(view, cx);
  // The one field a start needs. A focused field opens no list: only its arrow does.
  view.folder?.focus();
  readSettings(view, cx);
  dropGone(view, cx);
}

/**
 * Drops each folder that's gone from `Folder`'s list, as git answers for it. The list shows
 * them all until then.
 * @param {Menu} view
 * @param {Context} cx
 */
function dropGone(view, cx) {
  for (const { folder } of openFolders(spaces(), machine()))
    cx.spawn(async (cx) => {
      const ran = await exec("git", ["-C", folder, "--version"], {
        on: machine(),
        timeout: ASK_MS,
      }).catch(() => null);
      if (!folderGone(ran)) return;
      view.gone.add(folder);
      // The rows move up, so a highlight kept by its place would be on another folder.
      if (view.picking === "space-folders") view.at = null;
      cx.notify();
    });
}

/**
 * Asks what a space in the typed folder would start with, or with none typed, what one in
 * the home folder would. It gives whether `heelr` could say.
 * @param {Menu} view
 * @param {string} folder
 */
async function askSettings(view, folder) {
  return answerOf(
    await view.heelr(
      ["settings", "show", "--json", `--folder=${folder || "."}`],
      ASK_MS,
    ),
    parseNewSettings,
  );
}

/** Shows `settings`, with a text box for each model. @param {Menu} view @param {import("./logic.js").NewSetting[]} settings */
function showSettings(view, settings) {
  view.settings = settings;
  for (const { key, value } of settings)
    if (typeof value === "string" && !view.models.has(key))
      view.models.set(key, modelInput(view, key));
}

/** @param {Menu} view @param {Context} cx */
function readSettings(view, cx) {
  const folder = view.form.folder.trim();
  if (folder === view.readFolder) return;
  view.wanted = UNNAMED;
  namePlaceholder(view);
  cx.notify();
  if (folder !== "" && folderProblem(folder)) return;
  view.readFolder = folder;
  cx.spawn(async (cx) => {
    const answer = await askSettings(view, folder);
    // A later folder's answer is on its way.
    if (folder !== view.readFolder) return;
    if (answer.ok === true) {
      showSettings(view, answer.value.settings);
      view.folderError = null;
    } else {
      view.folderError = answer.error;
      // Leaving the box asks again, since the cause can be fixed outside the dialog.
      view.readFolder = null;
    }
    cx.notify();
    if (answer.ok !== true || folder === "") return;
    // Outside a checkout git says nothing, and the folder's own name is the space's.
    const git = await exec(
      "git",
      ["-C", folder, "rev-parse", "--show-toplevel"],
      {
        on: machine(),
        timeout: ASK_MS,
      },
    ).catch(() => null);
    if (folder !== view.readFolder) return;
    view.wanted = spaceName(folder, git?.code === 0 ? git.stdout.trim() : "");
    namePlaceholder(view);
    cx.notify();
  });
}

/**
 * The text box of the model `key`. It sends the exact alias of a name typed in any case,
 * and shows the alias's name once the keyboard leaves.
 * @param {Menu} view
 * @param {string} key
 */
function modelInput(view, key) {
  const input = InputState.new({ placeholder: "Default" });
  return watched(
    view,
    input,
    (value) => {
      view.form.changed = changedWith(
        view.form.changed,
        key,
        modelValue(value),
      );
    },
    () => {
      const sent = view.form.changed[key];
      if (sent && modelName(sent) !== input.value())
        input.set_value(modelName(sent));
    },
  );
}

/** What's to fix in the dialog as it stands. @param {Menu} view */
const problemsOf = (view) =>
  view.view === "demo"
    ? demoProblems(view.form, view.demo, view.refused)
    : startProblems(view.form, view.folderError, view.refused);

/** @param {Menu} view @param {Context} cx */
function startSpace(view, cx) {
  if (view.busy || view.done) return;
  view.picking = null;
  const block = startBlock(problemsOf(view));
  if (block) {
    // Only a folder stops a start.
    view.nudge = block;
    view.section = "space";
    view.folder?.focus();
    return void cx.notify();
  }
  const where = machine();
  const sent = sentForm(view.form);
  // No field is there to type in until the start ends.
  view.handle?.focus();
  view.nudge = null;
  view.refused = null;
  view.busy = true;
  view.error = null;
  cx.notify();
  cx.spawn(async (cx) => {
    const stop = (/** @type {string | null} */ error) => {
      view.busy = false;
      view.error = error;
      view.refused = refusal(error, view.settings, sent);
      view.section =
        view.refused?.section ?? (view.folderError ? "space" : view.section);
      cx.notify();
    };
    // Asked first, so a folder heelr refuses makes no space, and only its rows are sent.
    const answer = await askSettings(view, sent.folder.trim());
    if (answer.ok !== true) {
      view.folderError = answer.error;
      return stop(null);
    }
    view.folderError = null;
    // Looked for only now, so one made while heelr answered counts, and a press that stopped
    // above forgets nothing.
    view.made ??= lateSpace(view.asked, sent, where, spaces());
    if (!view.made) {
      const before = spaces().map((space) => space.id);
      const asked = {
        before,
        folder: sent.folder,
        name: sent.name,
        machine: where,
      };
      view.asked = asked;
      run("space.new", newSpaceArgs(sent, where));
      for (let step = 0; step < MADE_STEPS && !view.made; step += 1) {
        await cx.sleep(100);
        view.made = madeSpace(asked, spaces());
      }
      if (!view.made)
        return stop(
          "Can't tell which space the app made, if any, so nothing started. Start makes another.",
        );
      cx.notify();
    }
    const outcome = upOutcome(
      await view.heelr(
        upArgs(view.made, sent, answer.value.settings),
        START_MS,
      ),
    );
    if (outcome.error === null) {
      if (outcome.notes.length === 0) return close();
      view.done = true;
      view.said = outcome.notes;
    }
    stop(outcome.error);
  });
}

/** @param {Menu} view @param {Context} cx */
export function openDemo(view, cx) {
  view.section = "demo";
  view.prompt = watched(
    view,
    TextareaState.new({ value: view.demo.tasks, rows: 3 }),
    (value) => {
      view.demo.tasks = value;
    },
  );
  view.submit = (/** @type {Context} */ cx) => pressDemo(view, cx);
  askDemo(view, cx);
}

/** Asks for all the form shows, so `Try again` does too. @param {Menu} view @param {Context} cx */
function askDemo(view, cx) {
  view.busy = true;
  cx.notify();
  cx.spawn(async (cx) => {
    const [status, shown, unlisted] = await Promise.all([
      view.heelr(["demo", "status", "--json"], ASK_MS),
      view.heelr(["settings", "show", "--json"], ASK_MS),
      askPlaybooks(view),
    ]);
    const settings = answerOf(shown, parseNewSettings);
    if (settings.ok === true)
      showSettings(view, demoSettings(settings.value.settings));
    view.unread = settings.ok === true ? null : settings.error;
    const answer = demoKnown(answerOf(status, parseDemoStatus), unlisted);
    view.busy = false;
    view.running = answer.running;
    view.error = answer.error ?? view.error;
    cx.notify();
  });
}

/** Why the settings stop the demo in the form, or null. @param {Menu} view */
const unreadOf = (view) => demoUnread(view.unread, view.demo, view.running);

/** The main button, which asks again while the settings stop it. @param {Menu} view */
const pressOf = (view) =>
  demoPress(demoDoing(view), unreadOf(view) ? undefined : view.running);

/** @param {Menu} view @param {Context} cx */
function pressDemo(view, cx) {
  const { does } = pressOf(view);
  if (does === "starts") startDemo(view, cx);
  if (does !== "asks") return;
  view.error = null;
  view.unread = null;
  askDemo(view, cx);
}

/** @param {Menu} view @param {Context} cx */
function startDemo(view, cx) {
  view.picking = null;
  view.nudge = startBlock(problemsOf(view));
  if (view.nudge) {
    // Only the tasks stop a start.
    view.section = "demo";
    view.prompt?.focus();
    return void cx.notify();
  }
  const sent = sentForm(view.form);
  // No field is there to type in until the start ends.
  view.handle?.focus();
  view.refused = null;
  view.busy = true;
  view.starting = true;
  view.error = null;
  view.said = [];
  cx.notify();
  cx.spawn(async (cx) => {
    const outcome = demoOutcome(
      await view.heelr(demoArgs(view.demo, sent, view.settings), START_MS),
    );
    view.busy = false;
    view.starting = false;
    if (outcome.error !== null) {
      view.error = outcome.error;
      view.refused = refusal(outcome.error, view.settings, sent, "demo");
      view.section = view.refused?.section ?? view.section;
      // A start that failed part way can leave a demo, which only `End the demo` removes.
      askDemo(view, cx);
      return;
    }
    const where = machine();
    run("space.select", {
      id: where ? `${where}/${outcome.space}` : outcome.space,
    });
    if (outcome.notes.length === 0) return close();
    view.said = outcome.notes;
    askDemo(view, cx);
  });
}

/** @param {Menu} view @param {Context} cx */
function endDemo(view, cx) {
  view.busy = true;
  view.error = null;
  view.said = [];
  cx.notify();
  cx.spawn(async (cx) => {
    const ran = await view.heelr(["demo", "end"], ENDING_MS);
    if (ran.ok !== true) view.error = ran.error;
    else if (ran.code !== 0)
      view.error = ran.stderr || `heelr exited ${ran.code}`;
    else view.said = ran.stdout.trim().split("\n");
    askDemo(view, cx);
  });
}

/**
 * A button of a dialog's header, with the keys that press it after its label.
 * @param {Theme} t
 * @param {string} id
 * @param {string} label
 * @param {string} keys
 * @param {boolean} main
 * @param {((cx: Context) => void) | null} act Null while it can't be pressed.
 * @param {string | null} [why] Why not, for its tooltip.
 */
function keyed(t, id, label, keys, main, act, why = null) {
  const on = main && Boolean(act);
  const base = h_flex()
    .id(id)
    .flex_none()
    .whitespace_nowrap()
    .gap(8)
    .items_center()
    .px(12)
    .py(5)
    .rounded(7)
    .border_1()
    .border_color(on ? t.accent : t.border)
    .bg(on ? t.accent : t.raised)
    .text_size(13)
    .text_color(act ? (on ? t.accent_foreground : t.foreground) : t.dim)
    .child(label)
    .child(
      div()
        .text_size(11.5)
        .text_color(on ? t.accent_foreground : t.muted)
        .when(on, (el) => el.opacity(KEY_OPACITY))
        .child(keys),
    );
  if (!act) return why ? base.tooltip(why) : base;
  return base
    .cursor_pointer()
    .hover((el) => (main ? el.opacity(0.88) : el.bg(t.hover)))
    .on_click((_event, cx) => act(cx));
}

/** A line under a row's label. @param {Theme} t @param {string} text @param {string} colour */
const said = (t, text, colour) =>
  div()
    .whitespace_normal()
    .text_size(LOOK.words.about)
    .line_height(LOOK.words.line)
    .text_color(t[colour])
    .child(text);

/**
 * A text that a pick changes, `among` every text it can be, each of `most` lines or fewer.
 * @typedef {{ text: string, tip?: string | null, among: string[], most?: number }} Steady
 */

/**
 * That text, as tall as the tallest it can be, so a pick moves nothing. They're side by side
 * with the shown one in view, as the sections are.
 * @param {Theme} t
 * @param {string} id
 * @param {Steady} line
 */
function steady(t, id, { text, tip, among, most }) {
  const tallest = most ? most * parseInt(LOOK.words.line, 10) : null;
  return h_flex()
    .id(id)
    .w_full()
    .items_start()
    .overflow_hidden()
    .when(Boolean(tip), (el) => el.tooltip(tip ?? ""))
    .children(
      [text, ...among.filter((one) => one !== text)].map((one) =>
        said(t, one, "muted")
          .flex_none()
          .w_full()
          .when(tallest !== null, (el) =>
            el.max_h(tallest ?? 0).overflow_hidden(),
          ),
      ),
    );
}

/**
 * A card's row: what it is on the left, and its controls in a column of one width on the
 * right.
 * @param {Theme} t
 * @param {string} id
 * @param {string} label
 * @param {(string | { text: string, colour: string } | Steady)[]} lines What's said under
 *   the label, in the muted colour unless it names one.
 * @param {number | null} width The column's, or null for as wide as the controls are.
 * @param {any[]} controls
 * @param {any[]} [aside] What sits before the column, such as `Reset`.
 * @param {boolean} [stacked] Whether the controls sit under the label, at its full width.
 * @param {boolean} [wrong]
 */
function field(
  t,
  id,
  label,
  lines,
  width,
  controls,
  aside = [],
  stacked = false,
  wrong = false,
) {
  const words = h_flex()
    .gap(LOOK.card.gap)
    .items_center()
    .child(
      v_flex()
        .flex_1()
        .min_w(0)
        .gap(LOOK.words.gap)
        .child(
          div()
            .text_size(LOOK.words.label)
            .when(wrong, (el) => el.text_color(t.blocked))
            .child(label),
        )
        .children(
          lines.map((line) =>
            typeof line === "string"
              ? said(t, line, "muted")
              : "among" in line
                ? steady(t, `${id}-about`, line)
                : said(t, line.text, line.colour),
          ),
        ),
    )
    .children(aside);
  const column = h_flex()
    .flex_none()
    // Boxes that fill the column can round up to a pixel over it, so only a stacked row wraps.
    .when(stacked, (el) => el.flex_wrap())
    .gap(BOX_GAP)
    .items_center()
    .children(controls);
  const row = stacked
    ? v_flex().gap(8)
    : h_flex().gap(LOOK.card.gap).items_center();
  return row
    .id(id)
    .w_full()
    .min_h(LOOK.card.min)
    .px(LOOK.card.x)
    .py(LOOK.card.y)
    .justify_center()
    .children(stacked ? [words] : [words.flex_1().min_w(0)])
    .child(
      stacked
        ? column.w_full()
        : width === null
          ? column
          : column.w(width).justify_end(),
    );
}

/** A bordered box as wide as what's left of its row. @param {Theme} t */
function boxed(t) {
  return h_flex()
    .flex_1()
    .min_w(0)
    .gap(6)
    .items_center()
    .px(8)
    .py(4)
    .rounded(7)
    .border_1()
    .border_color(t.border)
    .bg(t.raised)
    .text_size(13)
    .text_color(t.foreground);
}

/** @param {Theme} t @param {any} input */
function box(t, input) {
  return boxed(t).child(input.flex_1().min_w(0).text_color(t.foreground));
}

/** The mark of what opens a list. @param {Theme} t */
const arrow = (t) => div().flex_none().text_color(t.muted).child("▾");

/**
 * The list of an open dropdown. Up and Down move in it, Enter picks, and Esc closes it
 * alone.
 * @param {Menu} view
 * @param {Theme} t
 * @param {string} id
 * @param {{ value: string | null, label: string, on: boolean, off?: boolean, beside?: string, tip?: string }[]} choices
 *   One with a `tip` is cut where it's too long, and its tooltip gives the tip.
 * @param {(value: string | null, cx: Context) => void} pick
 * @param {number} width The box's that it opens from.
 */
function listed(view, t, id, choices, pick, width) {
  const at = view.at ?? choices.findIndex((one) => one.on);
  const take = (
    /** @type {string | null} */ value,
    /** @type {Context} */ cx,
  ) => {
    pick(value, cx);
    shut(view, cx);
  };
  return v_flex()
    .id(`${id}-list`)
    .track_focus(/** @type {NonNullable<Menu["list"]>} */ (view.list))
    .on_key_down((event, cx) => {
      const does = listKey(event.key, choices, at);
      if (does === null) return;
      cx.stop_propagation();
      if ("close" in does) shut(view, cx);
      else if ("pick" in does) take(choices[does.pick].value, cx);
      else {
        view.at = does.at;
        cx.notify();
      }
    })
    .w(width)
    .max_h(300)
    .overflow_y_scroll()
    .p(4)
    .rounded(8)
    .bg(t.background)
    .border_1()
    .border_color(t.border)
    .text_size(13)
    .text_color(t.foreground)
    .children(
      choices.map((one, index) => {
        const row = div()
          .id(`${id}-${index}`)
          .px(10)
          .py(4)
          .rounded(5)
          .when(index === at, (el) => el.bg(t.selected))
          .when(Boolean(one.tip), (el) => el.truncate().tooltip(one.tip ?? ""))
          .child(one.label);
        if (one.beside)
          row
            .flex()
            .gap(8)
            .justify_between()
            .child(
              div().min_w(0).truncate().text_color(t.muted).child(one.beside),
            );
        if (one.off) return row.text_color(t.dim).tooltip(NOT_BUILT);
        return row
          .cursor_pointer()
          .hover((el) => el.bg(t.hover))
          .on_click((_event, cx) => take(one.value, cx));
      }),
    );
}

/** Opens the list `id`, with its picked row highlighted. @param {Menu} view @param {string} id @param {Context} cx */
function show(view, id, cx) {
  view.picking = id;
  view.at = null;
  view.list?.focus();
  cx.notify();
}

/**
 * Closes the open list. The keyboard goes back to the first section's field that had it, or
 * to Folder in New Space, and to the dialog where there's no field to type in.
 * @param {Menu} view
 * @param {Context} cx
 */
function shut(view, cx) {
  view.picking = null;
  const typed =
    view.view === "demo"
      ? view.section === "demo" && !view.demo.fake && view.field === view.prompt
      : view.section === "space" && (!view.made || view.field === view.prompt);
  if (typed) (view.field ?? view.folder)?.focus();
  else view.handle?.focus();
  cx.notify();
}

/**
 * A text box with a list to pick from, under its left edge. A press on the text types in
 * it, so only the arrow opens the list. The popover's trigger is a strip of no height
 * under the box, which places the list, and the popover takes Esc from the dialog.
 * @param {Menu} view
 * @param {Theme} t
 * @param {string} id
 * @param {InputState} input
 * @param {number} width
 * @param {{ value: string | null, label: string, on: boolean }[]} choices
 * @param {(value: string | null, cx: Context) => void} pick
 * @param {string} [tip] What the arrow's tooltip says.
 * @param {string | null} [whole] The text in full, for a box too short to show it. A box
 * with one takes what's left of its row, and `width` is its list's alone.
 */
function combo(
  view,
  t,
  id,
  input,
  width,
  choices,
  pick,
  tip = "Pick a model",
  whole = null,
) {
  const opener = div()
    .id(`${id}-open`)
    .px(4)
    .cursor_pointer()
    .tooltip(tip)
    // The press that closes an open list must not open it again.
    .on_mouse_down("left", () => {
      view.skip = view.closed === id;
      view.closed = null;
    })
    .on_click((_event, cx) => {
      if (!view.skip) show(view, id, cx);
    })
    .child(arrow(t));
  const list = Popover.new(id)
    .open(view.picking === id)
    .on_open_change(
      (/** @type {boolean} */ open, /** @type {Context} */ cx) => {
        if (open) return;
        view.closed = id;
        shut(view, cx);
        cx.spawn(async (cx) => {
          await cx.sleep(0);
          view.closed = null;
        });
      },
    )
    .track_focus(/** @type {NonNullable<Menu["list"]>} */ (view.list))
    .trigger(
      div()
        .w(whole === null ? width : 1)
        .h(0),
    )
    .content(listed(view, t, id, choices, pick, Math.max(width, LIST_MIN)));
  const typed = box(t, Input.new(input)).child(opener);
  if (whole === null)
    return v_flex()
      .flex_none()
      .w(width)
      .child(typed.flex_none().w_full())
      .child(list);
  return v_flex()
    .flex_1()
    .min_w(0)
    .child(
      div()
        .id(`${id}-box`)
        .w_full()
        .flex()
        .when(whole !== "", (el) => el.tooltip(whole))
        .child(typed),
    )
    .child(list);
}

/**
 * A box that opens a list to pick from.
 * @param {Menu} view
 * @param {Theme} t
 * @param {string} id
 * @param {number} width
 * @param {{ value: string | null, label: string, on: boolean, off?: boolean, tip?: string }[]} choices
 * @param {(value: string | null, cx: Context) => void} pick
 */
function select(view, t, id, width, choices, pick) {
  const on = choices.find((one) => one.on);
  const box = boxed(t)
    .id(`${id}-open`)
    .cursor_pointer()
    .when(Boolean(on?.tip), (el) => el.tooltip(on?.tip ?? ""))
    .child(
      div()
        .flex_1()
        .truncate()
        .child(on?.label ?? ""),
    )
    .child(arrow(t));
  const list = Popover.new(id)
    .open(view.picking === id)
    .on_open_change(
      (/** @type {boolean} */ open, /** @type {Context} */ cx) => {
        if (open) show(view, id, cx);
        else shut(view, cx);
      },
    )
    .track_focus(/** @type {NonNullable<Menu["list"]>} */ (view.list))
    .trigger(box.w(width))
    .content(listed(view, t, id, choices, pick, width));
  return h_flex().flex_none().w(width).child(list);
}

/** @param {Theme} t @param {string} id @param {boolean} on @param {((cx: Context) => void) | null} act */
function toggle(t, id, on, act) {
  const track = div()
    .id(id)
    .flex_none()
    .w(36)
    .h(20)
    .rounded(10)
    .p(2)
    .flex()
    .tooltip(on ? "on" : "off")
    .bg(on ? t.accent : t.hover)
    .child(
      div()
        .w(16)
        .h(16)
        .rounded(8)
        .bg(on ? t.accent_foreground : t.muted),
    )
    .when(on, (el) => el.justify_end());
  if (!act) return track.opacity(0.4);
  return track.cursor_pointer().on_click((_event, cx) => act(cx));
}

/** A small button inside a row. @param {Theme} t @param {string} id @param {string} label @param {boolean} on @param {(cx: Context) => void} act */
function chip(t, id, label, on, act) {
  return div()
    .id(id)
    .flex_none()
    .whitespace_nowrap()
    .px(12)
    .py(5)
    .rounded(7)
    .text_size(13)
    .border_1()
    .border_color(on ? t.accent : t.border)
    .bg(on ? t.selected : t.raised)
    .cursor_pointer()
    .hover((el) => el.bg(t.hover))
    .on_click((_event, cx) => act(cx))
    .child(label);
}

/**
 * The switch for a second reviewer on every other round, which Heelr can't do yet. It
 * sends nothing.
 * @param {Theme} t
 * @param {ReturnType<typeof formLayout>} layout
 */
function alternate(t, layout) {
  return field(
    t,
    "space-alternate",
    "Alternate reviews",
    ["A second reviewer takes every other round"],
    layout.controls,
    [toggle(t, "space-turn-alternate", false, null)],
    [],
    layout.stacked,
  )
    .tooltip(NOT_BUILT)
    .text_color(t.dim);
}

/** A box with its name over it, which stays with the box where the row wraps. @param {Theme} t @param {string} name @param {any} box */
function named(t, name, box) {
  return v_flex()
    .flex_none()
    .gap(LOOK.words.gap)
    .child(div().text_size(LOOK.words.about).text_color(t.muted).child(name))
    .child(box);
}

/** @param {Menu} view @param {Theme} t @param {Row} row @param {ReturnType<typeof formLayout>} layout @param {boolean} live */
function setting(view, t, row, layout, live) {
  const set = (
    /** @type {string | null} */ value,
    /** @type {Context} */ cx,
  ) => {
    view.form.changed = changedFrom(
      view.settings,
      view.form.changed,
      row.key,
      value,
      view.made !== null,
    );
    view.models.get(row.key)?.set_value(modelName(value ?? ""));
    cx.notify();
  };
  const step = (
    /** @type {string} */ name,
    /** @type {string} */ label,
    /** @type {string | null} */ to,
  ) => {
    const side = div()
      .id(`space-${name}-${row.key}`)
      .w(28)
      .h(28)
      // The outline doesn't clip its corners, so each end fits inside its curve.
      .when(name === "less", (el) => el.rounded_l(6))
      .when(name === "more", (el) => el.rounded_r(6))
      .flex()
      .items_center()
      .justify_center()
      .text_size(15);
    return to === null
      ? side.text_color(t.dim).child(label)
      : side
          .cursor_pointer()
          .text_color(t.muted)
          .hover((el) => el.bg(t.hover).text_color(t.foreground))
          .on_click((_event, cx) => set(to, cx))
          .child(label);
  };
  const input = view.models.get(row.key);
  // Explicit, because a popover's trigger is only as wide as what's in it.
  const boxes = modelBoxes(layout);
  const [agent, wide, effort] = boxes.map((one) => one.width);
  const control =
    row.kind === "model"
      ? input
        ? [
            live
              ? select(
                  view,
                  t,
                  `space-agent-${row.key}`,
                  agent,
                  AGENTS,
                  () => {},
                )
              : boxed(t).flex_none().w(agent).child("Claude Code"),
            live
              ? combo(
                  view,
                  t,
                  `space-model-${row.key}`,
                  input,
                  wide,
                  modelChoices(view.settings, view.form.changed, row.key),
                  set,
                )
              : boxed(t)
                  .flex_none()
                  .w(wide)
                  .child(
                    modelName(view.form.changed[row.key] ?? "") || "Default",
                  ),
            // Heelr can't set an effort yet.
            boxed(t)
              .id(`space-effort-${row.key}`)
              .tooltip(NOT_BUILT)
              .flex_none()
              .w(effort)
              .text_color(t.dim)
              .child(div().flex_1().child("Default"))
              .child(arrow(t)),
          ].map((box, index) =>
            layout.stacked
              ? named(t, COLUMNS[index], box)
              : box.when(boxes[index].gives, (/** @type {any} */ el) =>
                  el.flex_shrink(1).min_w(0),
                ),
          )
        : []
      : row.kind === "switch"
        ? [
            toggle(t, `space-turn-${row.key}`, row.on, (cx) =>
              set(row.turn, cx),
            ),
          ]
        : [
            h_flex()
              .items_center()
              .rounded(7)
              .border_1()
              .border_color(t.border)
              .bg(t.raised)
              .child(step("less", "−", row.less))
              .child(
                div()
                  .w(COUNT)
                  .flex_none()
                  .flex()
                  .justify_center()
                  .child(row.shown),
              )
              .child(step("more", "+", row.more)),
          ];
  return field(
    t,
    `space-setting-${row.key}`,
    row.label,
    [row.note],
    columnWidth(layout, row.kind),
    control,
    row.changed
      ? [
          chip(t, `space-reset-${row.key}`, "Reset", false, (cx) =>
            set(null, cx),
          ),
        ]
      : [],
    layout.stacked,
  ).when(row.changed, (el) => el.font_semibold());
}

/** Draws a section's row, `under` its label or beside it. @param {Theme} t @param {{ stacked: boolean, controls: number | null }} layout */
const rowIn =
  (t, { controls, stacked }) =>
  (
    /** @type {string} */ id,
    /** @type {string} */ label,
    /** @type {Parameters<typeof field>[3]} */ lines,
    /** @type {any[]} */ boxes,
    wrong = false,
    under = stacked,
  ) =>
    field(t, id, label, lines, controls, boxes, [], under, wrong);

/** {@link rowIn} for a row whose control is a switch. @param {Theme} t @param {ReturnType<typeof formLayout>} layout */
const switchIn = (t, layout) =>
  rowIn(t, { ...layout, controls: columnWidth(layout, "switch") });

/** @param {Menu} view @param {Theme} t @param {{ width: number, compact: boolean }} size @param {boolean} live */
function playbookRow(view, t, size, live) {
  const layout = formLayout(size);
  const choices = playbookChoices(view.playbooks, view.form.playbook).map(
    (one) => ({ ...one, value: one.name, tip: one.label }),
  );
  const playbook = choices.find((one) => one.on);
  const pick = (/** @type {string | null} */ name) => {
    view.form.playbook = name;
  };
  const width = playbookWidth(layout);
  const label = playbook?.label ?? " ";
  const box = live
    ? select(view, t, "form-playbooks", width, choices, pick)
    : boxed(t)
        .id("form-playbook-box")
        .tooltip(label)
        .child(div().flex_1().truncate().child(label));
  const room = aboutRoom(size);
  const about = [
    {
      ...shortened(playbook?.about ?? "", room),
      among: choices.map((one) => shortened(one.about, room).text),
      most: ABOUT_LINES,
    },
  ];
  const row = rowIn(t, { ...layout, controls: width });
  return row("form-playbook", "Playbook", about, [box]);
}

/** @param {Menu} view @param {Theme} t @param {ReturnType<typeof formLayout>} layout */
function debugRow(view, t, layout) {
  const turn = toggle(t, "form-turn-debug", view.form.debug, (cx) => {
    view.form.debug = !view.form.debug;
    cx.notify();
  });
  const about = ["Start the watcher with --debug"];
  return switchIn(t, layout)("form-debug", "Debug", about, [turn]);
}

/**
 * What an action did or why it failed, at the dialog's foot.
 * @param {Menu} view
 * @param {Theme} t
 */
export function foot(view, t) {
  // New Space waits once the space is made, and Demo while it starts one.
  const waits =
    view.busy && (view.view === "space" ? view.made !== null : view.starting);
  const waiting = waits
    ? waitingNote(/** @type {"space" | "demo"} */ (view.view), view.demo.fake)
    : null;
  const nudge = startBlock(problemsOf(view)) === view.nudge ? view.nudge : null;
  const failed = [view.error, unreadOf(view), nudge].flatMap((line) =>
    line ? [line] : [],
  );
  const lines = [...failed, ...(waiting ? [waiting] : []), ...view.said];
  if (lines.length === 0) return [];
  return [
    v_flex()
      .id("form-foot")
      .flex_none()
      .w_full()
      .max_h(150)
      .overflow_y_scroll()
      .px(20)
      .py(10)
      .gap(3)
      .border_t(1)
      .border_color(t.border)
      .text_size(12.5)
      .children(
        lines.map((line, index) =>
          div()
            .id(`form-said-${index}`)
            .whitespace_normal()
            .text_color(index < failed.length ? t.blocked : t.foreground)
            .child(capitalised(line)),
        ),
      ),
  ];
}

/** @param {Menu} view @param {Theme} t @param {{ width: number, compact: boolean }} size */
export function spacePage(view, t, size) {
  const layout = formLayout(size);
  const column = layout.controls;
  const row = rowIn(t, layout);
  const problems = problemsOf(view);
  const sections = spaceSections(view.settings, view.form.changed, problems);
  const folderIs = problems.find((one) => one.field === "folder");
  const chose = (/** @type {string} */ folder, /** @type {Context} */ cx) => {
    view.folder?.set_value(folder);
    view.form.folder = folder;
    view.folderError = null;
    readSettings(view, cx);
    cx.notify();
  };
  const browse = (/** @type {Context} */ cx) =>
    cx.spawn(async (cx) => {
      const folder = await pickFolder({ prompt: "Choose" });
      // A start that began while the picker was open keeps its folder, and so does its space.
      if (folder !== null && !view.busy && !view.made) chose(folder, cx);
    });
  // The picker is this machine's, so another machine's folder is typed or picked.
  const browses = !machine();
  const open = openFolders(spaces(), machine(), view.gone);
  const note = folderNote(
    view.form.folder,
    // The space this dialog made is no one else's.
    spaces().filter((one) => one.id !== view.made),
    machine(),
    menuRows(shared(SIGNAL_KEY)).rows.map((one) => one.id),
  );
  // A made space keeps its name and folder. While a start runs, every row is dimmed.
  const fixed = view.made !== null && !view.busy;
  // Only the shown section has text boxes, so Tab reaches no hidden one, and none has any
  // while a start runs.
  const space = (/** @type {boolean} */ live) => [
    row(
      "space-name",
      "Name",
      [],
      [
        fixed || !live
          ? boxed(t).child(view.form.name || view.placeholder || UNNAMED)
          : box(t, Input.new(/** @type {InputState} */ (view.name))),
      ],
    ).when(fixed, (el) => el.opacity(0.5)),
    row(
      "space-folder",
      "Folder",
      folderLines(fixed ? view.made : null, folderIs, note),
      [
        fixed || !live
          ? boxed(t).child(
              div()
                .truncate()
                .child(view.form.folder || " "),
            )
          : combo(
              view,
              t,
              "space-folders",
              /** @type {InputState} */ (view.folder),
              column,
              open.map((one) => ({
                value: one.folder,
                label: shortPath(one.folder),
                beside: one.name,
                on: one.folder === view.form.folder.trim(),
              })),
              (folder, cx) => chose(String(folder), cx),
              "Pick an open space's folder",
              view.form.folder,
            ),
        ...(browses && !fixed
          ? [chip(t, "space-browse", "Browse…", false, browse)]
          : []),
      ],
      folderIs?.empty === false,
    ).when(fixed, (el) => el.opacity(0.5)),
    playbookRow(view, t, size, live),
    row(
      "space-prompt",
      "First request",
      [],
      [
        live
          ? box(t, Textarea.new(/** @type {TextareaState} */ (view.prompt)))
          : boxed(t)
              .h(PROMPT)
              .items_start()
              .overflow_hidden()
              .child(div().min_w(0).child(view.form.prompt)),
      ],
      false,
      true,
    ),
    debugRow(view, t, layout),
  ];
  return {
    ...spaceHead(view, t, problems),
    ...sectioned(view, t, layout, sections, space),
  };
}

/**
 * The list of sections, and the shown one's card.
 * @param {Menu} view
 * @param {Theme} t
 * @param {ReturnType<typeof formLayout>} layout
 * @param {ReturnType<typeof spaceSections>} sections
 * @param {(live: boolean) => any[]} first The first section's rows, which can take a change
 *   while `live`.
 */
function sectioned(view, t, layout, sections, first) {
  const { stacked, nav, controls: column } = layout;
  const section =
    sections.find((one) => one.id === view.section) ?? sections[0];
  // Over the card, each above its column: inside the card's padding and border.
  const columns = () =>
    h_flex()
      .w_full()
      .max_w(ROW_WIDTH)
      .px(LOOK.card.x + 1)
      .pb(6)
      .justify_end()
      .text_size(LOOK.words.about)
      .text_color(t.muted)
      .child(
        h_flex()
          .flex_none()
          .w(column)
          .gap(BOX_GAP)
          .children(
            modelBoxes(layout).map(({ width, gives }, index) =>
              div()
                .flex_none()
                .w(width)
                .when(gives, (el) => el.flex_shrink(1).min_w(0))
                .child(COLUMNS[index]),
            ),
          ),
      );
  const panes = [section, ...sections.filter((one) => one !== section)];
  const live = (/** @type {typeof section} */ pane) =>
    pane === section && !view.busy && !pane.off;
  // Over rows that are greyed, so a press changes nothing.
  const cover = () =>
    div()
      .absolute()
      .inset_0()
      .on_mouse_down("left", (_event, cx) => cx.stop_propagation());
  // Side by side, with the shown one in view, so the row is as tall as the tallest.
  const content = [
    h_flex()
      .id("space-sections")
      .w_full()
      .items_start()
      .overflow_x_hidden()
      .relative()
      .when(view.busy, (el) => el.opacity(0.5))
      .children(
        panes.map((pane) =>
          v_flex()
            .flex_none()
            .w_full()
            .relative()
            .when(pane.off !== null, (el) => el.opacity(0.5))
            .children([
              heading(t, pane.title),
              ...(pane.id === "models" && !stacked ? [columns()] : []),
              card(
                t,
                pane === sections[0]
                  ? first(live(pane))
                  : pane.id === "pull"
                    ? PULL_REQUEST.map(([label, about, turns]) =>
                        (turns ? switchIn : rowIn)(t, layout)(
                          `pull-${label}`,
                          label,
                          [about],
                          [
                            turns
                              ? toggle(t, `turn-${label}`, false, null)
                              : boxed(t).child(" "),
                          ],
                        ),
                      )
                    : pane.rows.flatMap((one) => [
                        setting(view, t, one, layout, live(pane)),
                        ...(one.alternates ? [alternate(t, layout)] : []),
                      ]),
              ),
              ...(pane.off
                ? [cover().id(`off-${pane.id}`).tooltip(pane.off)]
                : []),
            ]),
        ),
      )
      .when(view.busy, (el) => el.child(cover())),
  ];
  return {
    nav: sectionList(t, sections, section.id, nav, (id, cx) => {
      view.section = id;
      view.picking = null;
      cx.notify();
    }),
    pad: { x: layout.x, y: layout.y },
    content,
  };
}

/** New Space's title and buttons. @param {Menu} view @param {Theme} t @param {ReturnType<typeof startProblems>} problems */
function spaceHead(view, t, problems) {
  const why = view.busy
    ? view.made
      ? "Starting the drover"
      : "Making the space"
    : startBlock(problems);
  const start =
    why || view.done
      ? null
      : (/** @type {Context} */ cx) => startSpace(view, cx);
  return {
    title: titleOn("New Space", machine()),
    line: view.busy
      ? view.made
        ? "Starting the drover"
        : "Making the space"
      : view.done
        ? "The space has started"
        : "A space in the app, with its drover and watcher",
    buttons: [
      ...(view.busy ? [view.spinner(t)] : []),
      keyed(
        t,
        "space-close",
        view.done || view.made ? "Close" : "Cancel",
        "Esc",
        false,
        () => close(),
      ),
      ...(view.done
        ? []
        : [
            keyed(
              t,
              "space-start",
              view.made ? "Try again" : "Start",
              "Ctrl+Enter",
              true,
              start,
              why,
            ),
          ]),
    ],
  };
}

/** @param {Menu} view @returns {"starts" | "asks" | null} */
const demoDoing = (view) =>
  view.busy ? (view.starting ? "starts" : "asks") : null;

/** @param {Menu} view */
const agentsOf = ({ demo, form, reviewers }) =>
  demoAgents(demo, reviewers[form.playbook ?? "default"]);

/** @param {Menu} view @param {Theme} t @param {{ width: number, compact: boolean }} size */
export function demoPage(view, t, size) {
  const title = titleOn("Heelr Demo", machine());
  const press = pressOf(view);
  const spins = view.busy ? [view.spinner(t)] : [];
  const { running, busy } = view;
  if (running) {
    const end = (/** @type {Context} */ cx) => endDemo(view, cx);
    return {
      title,
      line: press.why ?? "A demo is running",
      buttons: [
        ...spins,
        view.closeButton(t),
        view.button(t, "demo-end", "End the demo", true, busy ? null : end),
      ],
      content: [div().whitespace_normal().child(capitalised(running.line))],
    };
  }
  const { demo, form } = view;
  const layout = formLayout(size);
  const problems = problemsOf(view);
  const why =
    press.why ?? (press.does === "starts" ? startBlock(problems) : null);
  return {
    title,
    line: press.why ?? agentsOf(view).short,
    buttons: [
      ...spins,
      keyed(t, "demo-close", "Cancel", "Esc", false, () => close()),
      keyed(
        t,
        "demo-start",
        press.label,
        "Ctrl+Enter",
        true,
        why ? null : (cx) => pressDemo(view, cx),
        why,
      ),
    ],
    ...sectioned(
      view,
      t,
      layout,
      spaceSections(view.settings, form.changed, problems, demo),
      (live) => demoRows(view, t, size, live),
    ),
  };
}

/** The rows of the `Demo` section. @param {Menu} view @param {Theme} t @param {{ width: number, compact: boolean }} size @param {boolean} live */
function demoRows(view, t, size, live) {
  const layout = formLayout(size);
  const row = rowIn(t, layout);
  const { fake, artifact, tasks } = view.demo;
  const set =
    (/** @type {Partial<Menu["demo"]>} */ part) =>
    (/** @type {Context} */ cx) => {
      view.demo = { ...view.demo, ...part };
      cx.notify();
    };
  const wrong = problemsOf(view).find((one) => one.field === "tasks");
  const said = fake
    ? "Fake agents play a script, so they do these two alone"
    : `One a line, ${MOST_TASKS} at most. Each has a worker and reviewers of its own`;
  const published = fake
    ? "Fake agents can't publish an artifact"
    : "The drover also publishes the progress report as an artifact, a page outside this machine";
  const shown = fake ? DEMO_TASKS.join("\n") : tasks;
  const typed =
    live && !fake
      ? box(t, Textarea.new(/** @type {TextareaState} */ (view.prompt)))
      : boxed(t).child(div().min_w(0).whitespace_normal().child(shown));
  const publish = fake ? null : set({ artifact: !artifact });
  return [
    row(
      "demo-agents",
      "Agents",
      [
        {
          text: agentsOf(view).long,
          among: Object.values(view.reviewers).map(
            (reviewers) => demoAgents(view.demo, reviewers).long,
          ),
        },
      ],
      [
        chip(t, "demo-fake", "Fake", fake, set({ fake: true })),
        chip(t, "demo-real", "Real", !fake, set({ fake: false })),
      ],
    ),
    playbookRow(view, t, size, live),
    row(
      "demo-tasks",
      "Tasks",
      [said, ...(wrong ? [{ text: wrong.reason, colour: "ansi3" }] : [])],
      [typed],
      wrong?.empty === false,
      true,
    ).when(fake, (el) => el.opacity(0.5)),
    switchIn(t, layout)(
      "demo-artifact",
      "Artifact",
      [published],
      [toggle(t, "demo-turn-artifact", !fake && artifact, publish)],
    ),
    debugRow(view, t, layout),
  ];
}

/** Asks the `heelr` on this machine, which runs the review. @param {Menu} view @param {string | null} typed */
const askWhich = async (view, typed) =>
  answerOf(
    await view.heelr(whichPull(view.pullFolder, typed), ASK_MS, null),
    parseWhich,
  );

/** @param {Menu} view @param {Context} cx */
export function openPull(view, cx) {
  const placeholder = "271, or https://github.com/contoso/site/pull/271";
  const link = InputState.new({ placeholder });
  view.link = link;
  view.pullFolder = pullFolder(spaces(), home());
  cx.spawn(async (cx) => {
    const answer = await askWhich(view, null);
    if (answer.ok === true) view.repository = answer.value.repository;
    cx.notify();
  });
  // Other text is another question, so what's said of the last one goes.
  link.on("change", (_event, cx) => {
    view.pull = null;
    setShared(PULL_ASK_KEY, null);
    cx.notify();
  });
  link.on("submit", (_event, cx) => view.submit?.(cx));
  link.focus();
}

/** @param {Menu} view @param {Theme} t @param {ReturnType<typeof import("./logic.js").dialogSize>} size */
export function pullPage(view, t, size) {
  const input = /** @type {InputState} */ (view.link);
  const link = input.value();
  const { busy, ...says } = pullSays(shared(PULLS_KEY), view.pull);
  Object.assign(view, says);
  // The signal does the work, because this dialog can close before it ends.
  const start = (/** @type {Context} */ cx) => {
    const { overlay } = props();
    view.pull = "naming";
    cx.notify();
    cx.spawn(async (cx) => {
      const read = await askWhich(view, link);
      // The text changed meanwhile, so the answer is to an older question.
      if (view.pull !== "naming" || input.value() !== link) return;
      const { asked, ask } = pullNamed(read, view.repository);
      if (read.ok === true) view.repository = read.value.repository;
      view.pull = asked;
      if (ask) setShared(PULL_ASK_KEY, { ...ask, overlay, at: Date.now() });
      cx.notify();
    });
  };
  const act = busy || link.trim() === "" ? null : start;
  view.submit = act;
  return {
    title: "Review a pull request",
    line: busy ? "Getting it from GitHub" : "It opens in a tab of its own",
    buttons: [
      ...(busy ? [view.spinner(t)] : []),
      keyed(t, "pull-close", "Close", "Esc", false, () => close()),
      keyed(
        t,
        "pull-open",
        "Open",
        "Enter",
        true,
        act,
        "Type a number or link",
      ),
    ],
    content: [
      card(t, [
        rowIn(t, { ...formLayout(size), stacked: true })(
          "pull-link",
          "Number or link",
          ["A public pull request on GitHub"],
          [
            boxed(t)
              .child(
                svg(PULL_ICON)
                  .size(LOOK.item.icon)
                  .flex_none()
                  .text_color(t.muted),
              )
              .child(
                Input.new(input).flex_1().min_w(0).text_color(t.foreground),
              ),
            said(t, pullHint(view.repository), "muted").w_full(),
          ],
        ),
      ])
        // With no list of sections, the card takes the dialog's whole width.
        .max_w_full(),
    ],
  };
}

/** @param {Menu} view @param {{ key: string, modifiers: any }} event @param {Context} cx */
export function onKey(view, event, cx) {
  const does = formKey(event);
  if (does === null) return;
  cx.stop_propagation();
  if (does === "close") close();
  else view.submit?.(cx);
}
