// The Heelr menu: the popup under the tab bar's Heelr button, and a dialog each for Space
// Station, New Space, Review a pull request, Demo, Doctor, Help, Down, and a run's brief. station.js draws the first, and forms.js the
// next three. The `heelr` mod opens each but the brief, which `heelr-review` opens as it does Help, with
// `props: { view }`. Every decision is in logic.js; this file asks the CLI and
// builds elements.
import { View, div, svg } from "gpui-kit";
import { Scrollbar, TextView, h_flex, v_flex } from "gpui-base";
import {
  closeOverlay,
  exec,
  props,
  run,
  setShared,
  settings,
  shared,
  theme,
} from "herdr";
import {
  HELP_SECTIONS,
  LOOK,
  MENU_HOVER_KEY,
  MENU_OPEN_KEY,
  MENU_ROW,
  OPEN_KEY,
  PULL_ASK_KEY,
  SIGNAL_KEY,
  STATION_OPEN_KEY,
  CHECKING_FLOOR_MS,
  SITE,
  answerAtLeastAfter,
  answerOf,
  briefArgs,
  briefLine,
  buttonSays,
  capitalised,
  demoForm,
  dialogMachine,
  dialogSize,
  roomBelow,
  doctorLine,
  doctorRows,
  downArgs,
  downLead,
  downOutcome,
  downStart,
  helpSection,
  isModal,
  keySections,
  letterPress,
  menuRows,
  opensLink,
  parseBrief,
  parseCommands,
  parseDoctor,
  rowDetail,
  spaceForm,
} from "./logic.js";
import {
  demoPage,
  foot,
  onKey,
  openDemo,
  openPull,
  pullPage,
  openSpace,
  spacePage,
} from "./forms.js";
import { card, heading, sectionList } from "./card.js";
import { framed } from "./frame.js";
import { stationPage } from "./station.js";

/** @typedef {import("gpui-kit").Context} Context */
/** @typedef {import("gpui-base").InputState} InputState */
/** @typedef {import("gpui-base").TextareaState} TextareaState */
/** @typedef {Record<string, import("gpui-kit").Color>} Theme */

// The app's typings give a theme's colours as plain strings, and an element takes only a
// string that starts with `#`. Every colour of a theme is one.
const colours = () => /** @type {Theme} */ (theme());

// The programs to try for the CLI, as the `heelr` mod tries them: herdr-core's PATH might
// leave out `~/.local/bin`, and a program runs in the machine's home folder.
const CANDIDATES = ["heelr", ".local/bin/heelr"];

// The doctor asks every machine, which takes longer than a status.
const DOCTOR_MS = 30000;
const HELP_MS = 10000;
// `heelr down` ends terminals and might start a reflector.
const DOWN_MS = 60000;

// The frames of a spinner, which the app's own mods draw the same way.
const SPINNER = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];

/** The padding of a dialog laid out as Heelr Settings is. @param {boolean} compact */
const formPad = (compact) =>
  compact
    ? { x: LOOK.page.compactX, y: LOOK.page.compactY }
    : { x: LOOK.page.x, y: LOOK.page.y };

/**
 * A spinner, for something the dialog waits for, as `heelr-clean` draws one. The app draws
 * its frames itself, so it costs no render.
 * @param {Theme} t
 */
const spinner = (t) =>
  div().flex_none().text_color(t.working).child(" ").frames(SPINNER, 90);

// The font of a command: the terminals' own.
const mono = () =>
  /** @type {string | undefined} */ (settings().font_family) ??
  "JetBrains Mono";

export default class HeelrMenu extends View {
  /**
   * @param {unknown} _props
   * @param {Context} cx
   */
  init(_props, cx) {
    /** @type {"menu" | "station" | "space" | "pull" | "demo" | "doctor" | "help" | "down" | "brief"} */
    this.view = props()?.view ?? "menu";
    /** @type {any} */
    this.result = null;
    /** @type {string | null} */
    this.error = null;
    this.busy = false;
    // When the Doctor dialog's last check ended, which its header says.
    /** @type {Date | null} */
    this.checked = null;
    const start = downStart(props()?.reflect);
    /** @type {{ reflect: boolean, drover: boolean }} */
    this.ticks = start.ticks;
    /** @type {{ reflect: string, drover: string }} */
    this.notes = start.notes;
    // What `heelr down` printed, which replaces the dialog's boxes once it has run.
    /** @type {string | null} */
    this.ended = null;
    // What New Space and Demo keep, which forms.js fills.
    /** @type {import("./logic.js").SpaceForm} */
    this.form = spaceForm();
    /** @type {import("./logic.js").NewSetting[]} */
    this.settings = [];
    /** @type {{ name: string, description: string }[]} */
    this.playbooks = [];
    /** Each playbook's reviewers, by its name. @type {Record<string, string[]>} */
    this.reviewers = {};
    // The space the app made for New Space, so that a second try makes no second one.
    /** @type {string | null} */
    this.made = null;
    this.done = false;
    // What New Space or Demo still has to say once a command has run.
    /** @type {string[]} */
    this.said = [];
    /** @type {string | null} */
    this.folderError = null;
    // The folder whose settings were last asked for.
    /** @type {string | null} */
    this.readFolder = null;
    /** @type {Map<string, InputState>} */
    this.models = new Map();
    // The shown section, and the dropdown that's open in it.
    this.section = props()?.section ?? "space";
    /** @type {string | null} */
    this.picking = null;
    // The open spaces' folders that are gone, which `Folder` doesn't list.
    /** @type {Set<string>} */
    this.gone = new Set();
    // The highlighted row of the open list, or null for the picked one.
    /** @type {number | null} */
    this.at = null;
    this.list = cx.focus_handle();
    // The list the current press closed, and whether that press is on its arrow.
    /** @type {string | null} */
    this.closed = null;
    this.skip = false;
    /** @type {InputState | null} */
    this.name = null;
    /** @type {InputState | null} */
    this.folder = null;
    /** What `heelr` refused of the last start. @type {import("./logic.js").Refused | null} */
    this.refused = null;
    /** What the last press asked the app for. @type {import("./logic.js").Asked | null} */
    this.asked = null;
    /** Why the last `Ctrl+Enter` started nothing. @type {string | null} */
    this.nudge = null;
    // Whether `heelr demo` is starting one, and not only asked what runs.
    this.starting = false;
    /** The name an empty `Name` should show, and the one it shows. */
    this.wanted = "";
    this.placeholder = "";
    /** The field that last had the keyboard in New Space or Demo. @type {InputState | TextareaState | null} */
    this.field = null;
    /** @type {TextareaState | null} */
    this.prompt = null;
    /** @type {ReturnType<typeof demoForm>} */
    this.demo = demoForm();
    // The demo this machine runs: undefined until heelr has said.
    /** @type {{ line: string } | null | undefined} */
    this.running = undefined;
    /** Why Demo has no settings to show. @type {string | null} */
    this.unread = null;
    /** @type {((cx: Context) => void) | null} */
    this.submit = null;
    if (this.view === "doctor")
      this.ask(cx, ["doctor", "--json"], parseDoctor, DOCTOR_MS);
    if (this.view === "help")
      this.ask(cx, ["--commands", "--json"], parseCommands, HELP_MS);
    if (this.view === "brief")
      this.ask(
        cx,
        briefArgs(props()?.space, props()?.path),
        parseBrief,
        HELP_MS,
      );
    if (this.view === "space") openSpace(this, cx);
    if (this.view === "demo") openDemo(this, cx);
    /** The link's box, and the key of the link it asked for. @type {InputState | null} */
    this.link = null;
    /** @type {string | null} */
    this.pull = null;
    if (this.view === "pull") openPull(this);
    // The buttons on screen that a letter presses, from the last render.
    /** @type {{ label: string, act: ((cx: Context) => void) | null }[]} */
    this.lettered = [];
    /** The key that's down, and when it was last seen to be. @type {{ key: string, at: number } | null} */
    this.pressed = null;
    if (this.view !== "menu") {
      this.handle = cx.focus_handle();
      // New Space and Review a pull request put the keyboard in a field.
      if (this.view !== "space" && this.view !== "pull") this.handle.focus();
    }
  }

  /** The app calls this as the overlay closes, however it was closed. */
  async close() {
    // The signal asks about every space only while the dialog is open.
    if (this.view === "station") setShared(STATION_OPEN_KEY, null);
    // The signal takes a link it hasn't yet, clears it, and says how it went in a notification.
    const ask = /** @type {any} */ (shared(PULL_ASK_KEY));
    if (this.view === "pull" && ask)
      setShared(PULL_ASK_KEY, { ...ask, overlay: null });
    if (this.view !== "menu") return;
    // The signal reads both to know the popup is gone.
    setShared(MENU_OPEN_KEY, null);
    setShared(MENU_HOVER_KEY, false);
  }

  /**
   * Runs the CLI on the machine the dialog was opened for: the space's machine for the Down
   * and Brief dialogs, and one whose heelr answered the signal for every other view. It gives what the
   * program printed whatever its exit code, because `heelr doctor` exits 1 when a check
   * fails and still prints its report.
   * @param {string[]} args
   * @param {number} timeout
   * @returns {Promise<{ ok: true, code: number, stdout: string, stderr: string } | { ok: false, error: string }>}
   */
  async heelr(args, timeout) {
    const machine = /** @type {string | null} */ (props()?.machine ?? null);
    let failure = null;
    for (const program of CANDIDATES) {
      try {
        const result = await exec(program, args, { on: machine, timeout });
        return {
          ok: true,
          code: result.code,
          stdout: result.stdout,
          stderr: result.stderr.trim(),
        };
      } catch (error) {
        failure = /** @type {Error} */ (error);
      }
    }
    return {
      ok: false,
      error: `couldn't run heelr: ${failure?.message ?? failure}`,
    };
  }

  /**
   * Asks the CLI for what a dialog shows, and reads it with `parse`.
   * @param {Context} cx
   * @param {string[]} args
   * @param {(stdout: string) => { ok: true, value: any } | { ok: false, error: string }} parse
   * @param {number} timeout
   */
  ask(cx, args, parse, timeout) {
    this.busy = true;
    this.error = null;
    cx.spawn(async (cx) => {
      // A check that ends at once still shows that it ran. The answer always settles, so
      // `busy` always ends and `Run again` takes a click again.
      const parsed = await answerAtLeastAfter(
        async () => answerOf(await this.heelr(args, timeout), parse),
        {
          floor: this.view === "doctor" ? CHECKING_FLOOR_MS : 0,
          now: () => Date.now(),
          sleep: (ms) => cx.sleep(ms),
        },
      );
      this.checked = new Date();
      this.result = parsed.ok === true ? parsed.value : null;
      this.error = parsed.ok === true ? null : parsed.error;
      this.busy = false;
      cx.notify();
    });
  }

  /** @param {Theme} t */
  spinner(t) {
    return spinner(t);
  }

  /** @param {Context} cx */
  render(cx) {
    const t = colours();
    this.lettered = [];
    if (this.view === "menu") return this.menu(t);
    const zoom = /** @type {number | undefined} */ (settings().zoom) || 1;
    const size = dialogSize(globalThis.window?.viewport_size?.(), zoom);
    const page =
      this.view === "doctor"
        ? this.doctor(t)
        : this.view === "help"
          ? this.help(t, size.compact)
          : this.view === "space"
            ? spacePage(this, t, size)
            : this.view === "demo"
              ? demoPage(this, t, size)
              : this.view === "pull"
                ? pullPage(this, t, size)
                : this.view === "station"
                  ? stationPage(this, t, size.compact)
                  : this.view === "brief"
                    ? this.brief(t)
                    : this.down(t, cx);
    const form = ["space", "pull", "demo"].includes(this.view);
    // New Space, Demo's form, and Help have sections.
    const nav = /** @type {import("gpui-kit").NativeElement | null} */ (
      "nav" in page ? page.nav : null
    );
    const body = this.body(
      t,
      page.content,
      size.compact,
      nav ? `${this.view}-${this.section}` : this.view,
      form,
      "pad" in page
        ? /** @type {{ x: number, y: number }} */ (page.pad)
        : form
          ? formPad(size.compact)
          : undefined,
    );
    const panel = v_flex()
      .w_full()
      .min_h(0)
      .text_color(t.foreground)
      .child(this.header(t, page.title, page.line, page.buttons))
      .child(
        nav
          ? h_flex()
              .w_full()
              .min_h(0)
              .when(!form, (el) => el.flex_1())
              .items_stretch()
              .child(nav)
              .child(body.min_w(0))
          : body,
      )
      .children("foot" in page ? /** @type {any[]} */ (page.foot) : [])
      .track_focus(
        /** @type {ReturnType<Context["focus_handle"]>} */ (this.handle),
      )
      .on_key_up(() => {
        this.pressed = null;
      })
      .on_key_down((event, cx) => this.key(event, cx));
    // A form is as tall as what's in it, up to the other dialogs' height, and keeps the
    // others' top edge.
    const box = form
      ? panel.max_h(size.height).children(foot(this, t))
      : panel.h(size.height);
    return framed(t, box.id(`heelr-${this.view}`), size, isModal(this.view));
  }

  /**
   * A key in a dialog. A letter presses its button, unless a list is open.
   * @param {{ key: string, modifiers: import("gpui-kit").Modifiers, is_held?: boolean }} event
   * @param {Context} cx
   */
  key(event, cx) {
    const now = Date.now();
    const buttons = this.picking === null ? this.lettered : [];
    const button = letterPress(event, this.pressed, now, buttons);
    this.pressed = { key: event.key, at: now };
    if (!button) return onKey(this, event, cx);
    cx.stop_propagation();
    button.act?.(cx);
  }

  /**
   * The popup: one row for each space, which shows it with its drover focused, a line for
   * each machine whose heelr couldn't answer, then a divider, `Space Station`, `New Space`, `Review a pull request`, `Run Demo`, `Doctor`, and `Help`.
   * @param {Theme} t
   */
  menu(t) {
    const { rows, errors, said } = menuRows(shared(SIGNAL_KEY));
    const close = () => closeOverlay(props()?.overlay);
    /**
     * @param {string} id
     * @param {any} content
     * @param {() => void} act
     * @param {string} [tooltip]
     */
    const item = (id, content, act, tooltip) =>
      h_flex()
        .id(id)
        .h(MENU_ROW)
        .flex_none()
        .px(10)
        .gap(8)
        .items_center()
        .rounded(6)
        .cursor_pointer()
        .hover((el) => el.bg(t.hover))
        .when(Boolean(tooltip), (el) =>
          el.tooltip(/** @type {string} */ (tooltip)),
        )
        .on_click(() => {
          act();
          close();
        })
        .child(content);
    // The signal opens each dialog, so each opens where the others do. Each runs heelr on
    // a machine whose heelr answered the signal.
    const machine = dialogMachine(shared(SIGNAL_KEY));
    const open = (/** @type {string} */ view) => () =>
      setShared(OPEN_KEY, { view, props: { machine }, at: Date.now() });
    const spaces = rows.map((row) =>
      item(
        `menu-${row.id}`,
        h_flex()
          .flex_1()
          .min_w(0)
          .gap(8)
          .child(div().flex_1().truncate().child(row.name))
          .child(
            div()
              .flex_none()
              .text_color(row.waiting > 0 ? t[row.colour] : t.dim)
              .child(rowDetail(row)),
          ),
        () => {
          for (const command of row.commands) run(command.name, command.args);
        },
        row.commands.length > 1
          ? `Show ${row.name} with its drover`
          : `Show ${row.name}`,
      ),
    );
    return (
      v_flex()
        .id("heelr-menu")
        .size_full()
        .p(6)
        .text_size(13)
        .text_color(t.foreground)
        .on_hover((/** @type {boolean} */ hovered) =>
          setShared(MENU_HOVER_KEY, hovered),
        )
        .children(
          said
            ? [
                div()
                  .h(MENU_ROW)
                  .px(10)
                  .flex()
                  .items_center()
                  .text_color(t.dim)
                  .child(said),
              ]
            : spaces,
        )
        // A machine whose heelr couldn't answer, in one line each. A hover shows the line
        // whole when the popup cuts it.
        .children(
          errors.map((error, index) =>
            div()
              .id(`menu-error-${index}`)
              .h(MENU_ROW)
              .flex_none()
              .px(10)
              .flex()
              .items_center()
              .text_color(t.blocked)
              .tooltip(error)
              .child(div().truncate().child(error)),
          ),
        )
        .child(
          div()
            .h(MENU_ROW / 2)
            .flex_none(),
        )
        .child(div().flex_none().border_t(1).border_color(t.border))
        .child(
          div()
            .h(MENU_ROW / 2 - 1)
            .flex_none(),
        )
        .child(
          item(
            "menu-station",
            div().child("Space Station"),
            open("station"),
            "Show every space's drover, and what waits on you",
          ),
        )
        .child(
          item(
            "menu-space",
            div().child("New Space"),
            open("space"),
            "Start a space with a drover",
          ),
        )
        .child(
          item(
            "menu-pull",
            div().child("Review a pull request"),
            open("pull"),
            "Read a pull request from GitHub in the review pane",
          ),
        )
        .child(
          item(
            "menu-demo",
            div().child("Run Demo"),
            open("demo"),
            "Start or end a Heelr demo",
          ),
        )
        .child(
          item(
            "menu-doctor",
            div().child("Doctor"),
            open("doctor"),
            "Check Heelr's install",
          ),
        )
        .child(
          item(
            "menu-help",
            div().child("Help"),
            open("help"),
            "Show Heelr's commands and keys",
          ),
        )
    );
  }

  /**
   * A dialog's header: its title and a line under it, with its buttons at the right.
   * @param {Theme} t
   * @param {string} title
   * @param {string} line
   * @param {any[]} buttons
   */
  header(t, title, line, buttons) {
    return h_flex()
      .flex_none()
      .w_full()
      .px(20)
      .py(14)
      .gap(12)
      .items_center()
      .border_b(1)
      .border_color(t.border)
      .child(
        v_flex()
          .flex_1()
          .min_w(0)
          .gap(2)
          .child(div().text_size(16).font_semibold().child(title))
          .child(div().text_size(12.5).text_color(t.muted).child(line)),
      )
      .children(buttons);
  }

  /**
   * A dialog's content, which scrolls with a bar that always shows.
   * @param {Theme} t
   * @param {any[]} content
   * @param {boolean} compact
   * @param {string} name What keeps its scroll position.
   * @param {boolean} [fit] As tall as its content, until the dialog's height stops it.
   * @param {{ x: number, y: number }} [pad] A dialog of settings' padding, whose cards
   *   space themselves.
   */
  body(t, content, compact, name, fit = false, pad = undefined) {
    const room = pad ?? (compact ? { x: 14, y: 14 } : { x: 24, y: 18 });
    return v_flex()
      .relative()
      .when(!fit, (el) => el.flex_1())
      .when(fit, (el) => el.flex_grow(1))
      .w_full()
      .min_h(0)
      .child(
        div()
          .id(`heelr-${name}-body`)
          .w_full()
          .min_h(0)
          .when(!fit, (el) => el.h_full())
          .overflow_y_scroll()
          .child(
            v_flex()
              .w_full()
              .px(room.x)
              .pt(room.y)
              .pb(roomBelow(room))
              .when(!pad, (el) => el.gap(6))
              .text_size(13)
              .children(content),
          ),
      )
      .child(
        Scrollbar.vertical(`heelr-${name}-body`)
          .mode("always")
          .absolute()
          .inset_0(),
      );
  }

  /**
   * A button of a dialog's header, whose first letter is its key, drawn bolder. The forms'
   * are `keyed` in forms.js, because a letter types into their fields.
   * @param {Theme} t
   * @param {string} id
   * @param {string} label
   * @param {boolean} main
   * @param {((cx: Context) => void) | null} act Null while it can't be pressed.
   * @param {string | null} [why] Why not, for its tooltip.
   */
  button(t, id, label, main, act, why = null) {
    this.lettered.push({ label, act });
    const [letter, rest] = [label[0], label.slice(1)];
    const { announced, tip } = buttonSays(label, act !== null, why);
    const base = h_flex()
      .whitespace_nowrap()
      .id(id)
      .flex_none()
      .px(12)
      .py(5)
      .rounded(7)
      .border_1()
      .border_color(main && act ? t.accent : t.border)
      .bg(main && act ? t.accent : t.raised)
      .text_size(13)
      .accessibility_label(announced)
      .when(tip !== null, (el) => el.tooltip(tip ?? ""))
      // The app's text font has one weight, so the letter is drawn twice to be bolder.
      .child(
        div()
          .relative()
          .child(letter)
          .child(div().absolute().top(0).left(0.8).child(letter)),
      )
      .child(rest);
    if (!act) return base.text_color(t.dim);
    return base
      .text_color(main ? t.accent_foreground : t.foreground)
      .cursor_pointer()
      .hover((el) => (main ? el.opacity(0.88) : el.bg(t.hover)))
      .on_click((_event, cx) => act(cx));
  }

  /** @param {Theme} t */
  closeButton(t) {
    return this.button(t, `${this.view}-close`, "Close", false, () =>
      closeOverlay(props()?.overlay),
    );
  }

  /**
   * The Doctor dialog: an icon for each check's outcome, its summary, and its fix.
   * @param {Theme} t
   */
  doctor(t) {
    const report = this.result ? doctorRows(this.result) : null;
    const line = doctorLine({
      busy: this.busy === true,
      error: this.error,
      headline: report?.headline ?? null,
      at: this.checked,
    });
    const again = this.busy
      ? null
      : (/** @type {Context} */ cx) => {
          this.ask(cx, ["doctor", "--json"], parseDoctor, DOCTOR_MS);
          // A click draws nothing again by itself: the app renders a view only when it's
          // notified. Without this, the spinner shows only on the dialog's first draw.
          cx.notify();
        };
    const content = (report?.rows ?? []).map((row) =>
      h_flex()
        .id(`doctor-${row.id}`)
        // While a check runs, the rows it might change are dimmed.
        .when(this.busy, (el) => el.opacity(0.5))
        .gap(12)
        .items_start()
        .py(4)
        .child(
          div()
            .id(`doctor-outcome-${row.id}`)
            .flex_none()
            .pt(2)
            .tooltip(row.word)
            .accessibility_label(row.word)
            .child(svg(row.icon).size(15).text_color(t[row.colour])),
        )
        .child(
          v_flex()
            .flex_1()
            .min_w(0)
            .gap(2)
            .child(div().whitespace_normal().child(row.summary))
            .children(
              row.fix
                ? [
                    div()
                      .whitespace_normal()
                      .font_family(mono())
                      .text_size(12)
                      .text_color(t.muted)
                      .child(row.fix),
                  ]
                : [],
            ),
        ),
    );
    return {
      title: "Heelr Doctor",
      line,
      buttons: [
        // The spinner is beside the button that started the check.
        ...(this.busy ? [spinner(t)] : []),
        this.button(t, "doctor-again", "Run again", false, again),
        this.closeButton(t),
      ],
      content,
    };
  }

  /**
   * The Help dialog: the commands you run, as `heelr --commands` gives them, the keys
   * Heelr's views take, each in a section of its own, and a link to heelr.dev.
   * @param {Theme} t
   * @param {boolean} compact
   */
  help(t, compact) {
    const commands = this.result?.commands ?? [];
    const line = this.busy
      ? "Loading Heelr's commands"
      : capitalised(this.error ?? "Heelr's commands and keys");
    const section = helpSection(this.section);
    const row = (
      /** @type {string} */ id,
      /** @type {string} */ name,
      /** @type {string} */ about,
    ) =>
      h_flex()
        .id(id)
        .w_full()
        .gap(LOOK.card.gap)
        .items_start()
        .px(LOOK.card.x)
        .py(7)
        .child(
          div()
            .w(compact ? 120 : 160)
            .flex_none()
            .whitespace_normal()
            .font_family(mono())
            .text_size(12.5)
            .child(name),
        )
        .child(
          div()
            .flex_1()
            .min_w(0)
            .whitespace_normal()
            .text_color(t.muted)
            .child(about),
        );
    const rows =
      section.id === "keys"
        ? keySections(props()?.keys).map((group, index) =>
            v_flex()
              .w_full()
              .gap(6)
              .when(index > 0, (el) => el.pt(16))
              .child(
                div()
                  .px(LOOK.heading.x)
                  .font_semibold()
                  .text_color(t.muted)
                  .child(group.title),
              )
              .child(
                card(
                  t,
                  group.keys.map(([keys, does]) =>
                    row(`keys-${group.mod}-${keys}`, keys, does),
                  ),
                ),
              ),
          )
        : commands.length > 0
          ? [
              card(
                t,
                commands.map(
                  (/** @type {{ command: string, about: string }} */ one) =>
                    row(`help-${one.command}`, one.command, one.about),
                ),
              ),
            ]
          : [];
    const width = compact ? LOOK.nav.compact : LOOK.nav.wide;
    return {
      nav: sectionList(t, HELP_SECTIONS, section.id, width, (id, cx) => {
        this.section = id;
        cx.notify();
      }),
      pad: formPad(compact),
      content: [heading(t, section.title), ...rows],
      title: "Heelr Help",
      line,
      buttons: [
        this.button(t, "help-site", "Open heelr.dev", false, (cx) =>
          cx.open_url(SITE),
        ),
        this.closeButton(t),
      ],
    };
  }

  /**
   * The Brief dialog: what a run was asked to do, as a document. The review pane opens it.
   * @param {Theme} t
   */
  brief(t) {
    const file = /** @type {import("./logic.js").StateFile | null} */ (
      this.result
    );
    const line = briefLine({
      busy: this.busy === true,
      error: this.error,
      started: props()?.started ?? null,
      cut: file?.cut ?? null,
    });
    return {
      title: `Heelr Brief: ${props()?.run ?? ""}`,
      line,
      buttons: [this.closeButton(t)],
      content: file
        ? [
            TextView.markdown("brief-text", file.text)
              .selectable(true)
              // A brief names things such as `<run>`, which are words and not HTML.
              .raw_html(false)
              .on_link_click((url, cx) => {
                if (opensLink(url)) cx.open_url(url);
              }),
          ]
        : [],
    };
  }

  /**
   * The Down dialog: what ends, a box for the reflection and one for the drover, then
   * `Cancel` and `Down`. It runs `heelr down` only from `Down`, and then shows what it said.
   * @param {Theme} t
   * @param {Context} _cx
   */
  down(t, _cx) {
    const name = /** @type {string} */ (props()?.name ?? props()?.space ?? "");
    const space = /** @type {string} */ (props()?.space ?? "");
    const close = this.busy ? null : () => closeOverlay(props()?.overlay);
    const line = this.busy
      ? "Ending the space's watcher"
      : (this.error ??
        (this.ended === null ? downLead(name, props()?.state) : "Done"));
    /**
     * @param {"reflect" | "drover"} which
     * @param {string} label
     */
    const tick = (which, label) =>
      h_flex()
        .id(`down-${which}`)
        .gap(10)
        .items_start()
        .py(4)
        .cursor_pointer()
        .on_click((_event, cx) => {
          if (this.busy) return;
          this.ticks = { ...this.ticks, [which]: !this.ticks[which] };
          cx.notify();
        })
        .child(
          div()
            .size(15)
            .mt(1)
            .flex_none()
            .flex()
            .items_center()
            .justify_center()
            .rounded(3)
            .border_1()
            .border_color(t.border)
            .children(
              this.ticks[which]
                ? [
                    svg("mods/heelr-debug/check.svg")
                      .size(12)
                      .text_color(t.foreground),
                  ]
                : [],
            ),
        )
        .child(
          v_flex()
            .flex_1()
            .min_w(0)
            .child(div().child(label))
            .child(
              div()
                .whitespace_normal()
                .text_size(12.5)
                .text_color(t.muted)
                .child(this.notes[which]),
            ),
        );
    const content =
      this.ended !== null
        ? this.ended
            .split("\n")
            .map((text, at) =>
              div().id(`down-said-${at}`).whitespace_normal().child(text),
            )
        : [
            tick("reflect", "Reflect on what the agents learned"),
            tick("drover", "End the drover too"),
          ];
    const buttons =
      this.ended !== null
        ? [this.closeButton(t)]
        : [
            this.button(t, "down-cancel", "Cancel", false, close),
            this.button(
              t,
              "down-down",
              "Down",
              true,
              this.busy ? null : (cx) => this.end(cx, space),
            ),
          ];
    return { title: `Heelr Down: ${name}`, line, buttons, content };
  }

  /**
   * Runs `heelr down` as the boxes are ticked.
   * @param {Context} cx
   * @param {string} space
   */
  end(cx, space) {
    this.busy = true;
    this.error = null;
    cx.notify();
    cx.spawn(async (cx) => {
      const ran = await this.heelr(downArgs(space, this.ticks), DOWN_MS);
      this.busy = false;
      const outcome = downOutcome(ran);
      this.ended = outcome.ended;
      this.error = outcome.error;
      cx.notify();
    });
  }
}
