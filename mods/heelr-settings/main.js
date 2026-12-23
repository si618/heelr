// The Heelr Settings dialog. It shows what `heelr settings show --json` prints on the
// machine the shown space is on, laid out as the app's own Settings is: the sections on
// the left, and the shown section's settings in a card on the right. A change is written
// at once through `heelr settings set` and `heelr settings unset`, with no Save step.
// Every decision is in logic.js; this file asks the CLI and builds elements.
import { View, div, svg } from "gpui-kit";
import { v_flex, h_flex, Scrollbar } from "gpui-base";
import { closeOverlay, exec, props, settings, spaces, theme } from "herdr";
import {
  LOOK,
  ROW_WIDTH,
  applied,
  candidates,
  current,
  dialogSize,
  kept,
  parseSettings,
  sections,
  settingsArgs,
} from "./logic.js";

/** @typedef {import("gpui-kit").Context} Context */
/** @typedef {import("gpui-kit").Color} Color */
/** @typedef {Record<string, Color>} Theme */
/** @typedef {import("./logic.js").Change} Change */
/** @typedef {ReturnType<typeof sections>[number]["rows"][number]} Row */

// The app's typings give a theme's colours as plain strings, and an element takes only a
// string that starts with `#`. Every colour of a theme is one.
const colours = () => /** @type {Theme} */ (theme());

const CLEAR = "#00000000";

export default class HeelrSettings extends View {
  /**
   * @param {unknown} _props
   * @param {Context} cx
   */
  init(_props, cx) {
    // The machine the shown space is on, whose settings these are. The dialog covers the
    // window while it's open, so the shown space stays the same.
    this.machine = spaces().find((space) => space.active)?.machine ?? null;
    /** @type {import("../types/heelr").SettingsShown | null} */
    this.shown = null;
    /** @type {string | null} */
    this.error = null;
    // The section the engineer picked, or none while the first one shows.
    /** @type {string | null} */
    this.section = null;
    // The program that last started the CLI.
    /** @type {string | undefined} */
    this.program = undefined;
    // The calls to the CLI run one after another, so two clicks can't write in the wrong
    // order. `waiting` counts the ones that haven't answered.
    /** @type {Promise<void>} */
    this.last = Promise.resolve();
    /** @type {number} */
    this.waiting = 0;
    // Esc reaches the dialog once it has the keyboard, as the app's Settings takes it.
    /** @type {ReturnType<Context["focus_handle"]>} */
    this.handle = cx.focus_handle();
    this.handle.focus();
    this.ask(cx, null);
  }

  /**
   * Runs the CLI on the machine the space lives on, so no path crosses to this one.
   * @param {string[]} args
   * @returns {Promise<{ ok: true, stdout: string } | { ok: false, error: string }>}
   */
  async heelr(args) {
    let failure = null;
    for (const program of candidates(this.program)) {
      try {
        const result = await exec(program, args, {
          on: this.machine,
          timeout: 10000,
        });
        this.program = program;
        return result.code === 0
          ? { ok: true, stdout: result.stdout }
          : { ok: false, error: result.stderr.trim() };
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
   * Asks heelr for the engineer's settings, or has it change one first. A change shows at
   * once, and what heelr prints replaces it when no later call is still waiting.
   * @param {Context} cx
   * @param {Change | null} change
   */
  ask(cx, change) {
    if (change && this.shown) this.shown = applied(this.shown, change);
    const before = this.last;
    this.waiting += 1;
    this.last = new Promise((done) => {
      cx.spawn(async (cx) => {
        await before;
        let ran = await this.heelr(settingsArgs(change));
        const refused = ran.ok === false && change ? ran.error : null;
        // A change heelr refused wrote nothing, so the file is asked for what it holds.
        if (refused !== null) ran = await this.heelr(settingsArgs(null));
        /** @type {ReturnType<typeof parseSettings>} */
        const parsed =
          ran.ok === true
            ? parseSettings(ran.stdout)
            : { ok: false, error: ran.error };
        this.waiting -= 1;
        if (parsed.ok === true) {
          if (this.waiting === 0) this.shown = parsed.shown;
          this.error = refused;
        } else {
          this.error = parsed.error;
        }
        cx.notify();
        done();
      });
    });
    cx.notify();
  }

  /**
   * A button with a border, as the app's Settings draws one.
   * @param {Theme} t
   * @param {string} id
   * @param {string} label
   * @param {(cx: Context) => void} act
   */
  button(t, id, label, act) {
    return (
      div()
        .id(id)
        .px(12)
        .py(5)
        .rounded(7)
        .border_1()
        .border_color(t.border)
        .bg(t.raised)
        .cursor_pointer()
        .text_size(13)
        .text_color(t.foreground)
        .hover((el) => el.bg(t.hover))
        // A render's context is stale once the render ends, so the click's own is used.
        .on_click((_event, cx) => act(cx))
        .child(label)
    );
  }

  /**
   * A count's control: `−`, the value, and `+`. `−` is dim at 1, the least a count takes.
   * @param {Theme} t
   * @param {Row} row
   */
  stepper(t, row) {
    const step = (
      /** @type {string} */ name,
      /** @type {string} */ label,
      /** @type {Change | null} */ to,
    ) => {
      const side = div()
        .id(`setting-${name}-${row.key}`)
        .w(28)
        .h(28)
        .flex()
        .items_center()
        .justify_center()
        .text_size(15);
      return to
        ? side
            .cursor_pointer()
            .text_color(t.muted)
            .hover((el) => el.bg(t.hover).text_color(t.foreground))
            .on_click((_event, cx) => this.ask(cx, to))
            .child(label)
        : side.text_color(t.dim).child(label);
    };
    return h_flex()
      .items_center()
      .rounded(7)
      .border_1()
      .border_color(t.border)
      .bg(t.raised)
      .overflow_hidden()
      .child(step("less", "−", row.less))
      .child(
        div()
          .w(54)
          .flex()
          .justify_center()
          .text_size(13)
          .text_color(t.foreground)
          .child(row.value),
      )
      .child(step("more", "+", row.more));
  }

  /**
   * A switch's control: a track with a knob at its right while it's on.
   * @param {Theme} t
   * @param {Row} row
   */
  toggle(t, row) {
    const track = div()
      .id(`setting-turn-${row.key}`)
      .w(36)
      .h(20)
      .rounded(10)
      .p(2)
      .flex()
      .cursor_pointer()
      .tooltip(row.value)
      .bg(row.on ? t.accent : t.hover)
      .on_click((_event, cx) => this.ask(cx, row.turn));
    return (row.on ? track.justify_end() : track).child(
      div()
        .w(16)
        .h(16)
        .rounded(8)
        .bg(row.on ? t.accent_foreground : t.muted),
    );
  }

  /**
   * The control of a setting that's one of a few values: each in turn, the one in effect
   * filled in.
   * @param {Theme} t
   * @param {Row} row
   */
  picker(t, row) {
    return h_flex()
      .rounded(7)
      .border_1()
      .border_color(t.border)
      .overflow_hidden()
      .children(
        row.picks.map((pick) =>
          div()
            .id(`setting-pick-${row.key}-${pick.label}`)
            .h(28)
            .px(12)
            .flex()
            .items_center()
            .text_size(13)
            .cursor_pointer()
            .bg(pick.on ? t.accent : t.raised)
            .text_color(pick.on ? t.accent_foreground : t.muted)
            .on_click((_event, cx) => this.ask(cx, pick.change))
            .child(pick.label),
        ),
      );
  }

  /**
   * A setting's control. Text has none, so its value shows alone.
   * @param {Theme} t
   * @param {Row} row
   */
  control(t, row) {
    if (row.turn) return this.toggle(t, row);
    if (row.more) return this.stepper(t, row);
    if (row.picks.length > 0) return this.picker(t, row);
    return div().text_size(13).text_color(t.foreground).child(row.value);
  }

  /**
   * One setting: what it is on the left, then `Reset` once the file sets it, then its
   * control.
   * @param {Theme} t
   * @param {Row} row
   */
  row(t, row) {
    return h_flex()
      .id(`setting-${row.key}`)
      .w_full()
      .min_h(LOOK.card.min)
      .px(LOOK.card.x)
      .py(LOOK.card.y)
      .gap(LOOK.card.gap)
      .items_center()
      .flex_wrap()
      .child(
        v_flex()
          .flex_grow(1)
          .flex_basis(130)
          .min_w(0)
          .gap(LOOK.words.gap)
          .child(
            div()
              .text_size(LOOK.words.label)
              .text_color(t.foreground)
              .child(row.label),
          )
          .child(
            div()
              .text_size(LOOK.words.about)
              .line_height(LOOK.words.line)
              .text_color(t.muted)
              .child(row.about),
          ),
      )
      .children(
        [row.reset].flatMap((reset) =>
          reset
            ? [
                this.button(t, `setting-reset-${row.key}`, "Reset", (cx) =>
                  this.ask(cx, reset),
                ).flex_none(),
              ]
            : [],
        ),
      )
      .child(div().flex_none().child(this.control(t, row)));
  }

  /** @param {Context} _cx */
  render(_cx) {
    const t = colours();
    const zoom = /** @type {number | undefined} */ (settings().zoom) || 1;
    const size = dialogSize(globalThis.window?.viewport_size?.(), zoom);
    const compact = size.compact;
    const all = this.shown ? sections(this.shown) : [];
    const section = current(all, this.section);

    const nav = v_flex()
      .min_h_full()
      .p(LOOK.nav.pad)
      .gap(LOOK.nav.between)
      .child(
        div()
          .px(10)
          .pt(6)
          .pb(12)
          .text_size(16)
          .font_semibold()
          .text_color(t.foreground)
          .child("Heelr Settings"),
      )
      .children(
        all.map((one) => {
          const on = one.id === section?.id;
          return h_flex()
            .id(`section-${one.id}`)
            .gap(LOOK.nav.gap)
            .px(LOOK.nav.x)
            .py(LOOK.nav.y)
            .items_center()
            .rounded(LOOK.item.round)
            .cursor_pointer()
            .bg(on ? t.raised : CLEAR)
            .hover((el) => el.bg(t.hover))
            .on_click((_event, cx) => {
              this.section = one.id;
              cx.notify();
            })
            .child(
              svg(one.icon)
                .size(LOOK.item.icon)
                .text_color(on ? t.accent : t.dim),
            )
            .child(
              div()
                .flex_1()
                .text_size(LOOK.item.text)
                .text_color(on ? t.foreground : t.muted)
                .child(one.title),
            );
        }),
      );

    const page = v_flex().w_full().max_w(ROW_WIDTH);
    const body = this.error
      ? page.child(
          div()
            .px(2)
            .pb(12)
            .text_size(13)
            .text_color(t.blocked)
            .child(this.error),
        )
      : page;
    const content =
      section && this.shown
        ? body
            .child(
              div()
                .px(LOOK.heading.x)
                .pb(LOOK.heading.below)
                .text_size(LOOK.heading.text)
                .font_semibold()
                .text_color(t.foreground)
                .child(section.title),
            )
            .child(
              v_flex()
                .w_full()
                .rounded(LOOK.card.round)
                .border_1()
                .border_color(t.border)
                .bg(t.surface)
                .children(
                  section.rows.map((row, index) =>
                    index === 0
                      ? this.row(t, row)
                      : this.row(t, row).border_t(1).border_color(t.border),
                  ),
                ),
            )
            .child(
              div()
                .px(2)
                .pt(8)
                .text_size(12)
                .line_height("17px")
                .text_color(t.muted)
                .child(kept(this.shown, this.machine)),
            )
        : body.children(
            this.error
              ? []
              : [div().text_size(13).text_color(t.dim).child("Asking heelr")],
          );

    return (
      h_flex()
        .id("heelr-settings")
        .track_focus(this.handle)
        // The app sizes the width, from `mod.json`. The height is the mod's, less the
        // dialog's border, a window pixel at the top and the bottom.
        .w_full()
        .h(size.height - 2 / zoom)
        .min_h(0)
        .items_start()
        .on_key_down((event, cx) => {
          if (event.key !== "escape") return;
          cx.stop_propagation();
          closeOverlay(props()?.overlay);
        })
        .child(
          div()
            .id("heelr-settings-nav")
            .flex_none()
            .w(compact ? LOOK.nav.compact : LOOK.nav.wide)
            .h_full()
            .min_h(0)
            .border_r(1)
            .border_color(t.border)
            .overflow_y_scroll()
            .child(nav),
        )
        .child(
          // A bar that always shows, as the app's Settings has, so a page taller than the
          // dialog is seen to scroll.
          div()
            .relative()
            .flex_1()
            .min_w(0)
            .h_full()
            .child(
              div()
                .id("heelr-settings-body")
                .size_full()
                .overflow_y_scroll()
                .child(
                  div()
                    .px(compact ? LOOK.page.compactX : LOOK.page.x)
                    .py(compact ? LOOK.page.compactY : LOOK.page.y)
                    .child(content),
                ),
            )
            .child(
              Scrollbar.vertical("heelr-settings-body")
                .mode("always")
                .absolute()
                .inset_0(),
            ),
        )
    );
  }
}
