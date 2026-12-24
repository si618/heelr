// The Heelr Settings dialog. It shows what `heelr settings show --json` prints on the
// machine the shown space is on, laid out as the app's own Settings is: the sections on
// the left, and the shown section's settings in a card on the right. A change is written
// at once through `heelr settings set` and `heelr settings unset`, with no Save step.
// Every decision is in logic.js; this file asks the CLI and builds elements.
import { View, div, svg } from "gpui-kit";
import { v_flex, h_flex, Popover, Scrollbar } from "gpui-base";
import { closeOverlay, exec, props, settings, spaces, theme } from "herdr";
import {
  AGENTS,
  BOX_GAP,
  COLUMNS,
  COUNT,
  LOOK,
  ROW_WIDTH,
  applied,
  candidates,
  current,
  dialogSize,
  formLayout,
  kept,
  keptCopy,
  listKey,
  modelBoxes,
  parseSettings,
  roomBelow,
  sections,
  settingsArgs,
} from "./logic.js";
import { framed } from "./frame.js";

/** @typedef {import("gpui-kit").Context} Context */
/** @typedef {import("gpui-kit").Color} Color */
/** @typedef {Record<string, Color>} Theme */
/** @typedef {import("./logic.js").Change} Change */
/** @typedef {ReturnType<typeof sections>[number]["rows"][number]} Row */
/** @typedef {ReturnType<typeof formLayout>} Layout */

// The app's typings give a theme's colours as plain strings, and an element takes only a
// string that starts with `#`. Every colour of a theme is one.
const colours = () => /** @type {Theme} */ (theme());

const CLEAR = "#00000000";

/** The tooltip of what is greyed because Heelr lacks it. */
const NOT_BUILT = "Not built yet";

/** The narrowest an open list is drawn, so a narrow box's names don't wrap. */
const LIST_MIN = 200;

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
    // Whether the file's path was just copied, so its icon is a tick.
    /** @type {boolean} */
    this.copied = false;
    // What takes the tick away again.
    /** @type {import("gpui-kit").Task | null} */
    this.copyTimer = null;
    // The section the engineer picked, or none while the first one shows.
    /** @type {string | null} */
    this.section = null;
    // The list that's open, by its id.
    /** @type {string | null} */
    this.picking = null;
    // The highlighted line of the open list, or null for the one that's set.
    /** @type {number | null} */
    this.at = null;
    // An open list has the keyboard, so the dialog doesn't take its keys.
    /** @type {ReturnType<Context["focus_handle"]>} */
    this.list = cx.focus_handle();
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
        // The outline doesn't clip its corners, so each end fits inside its curve.
        .when(name === "less", (el) => el.rounded_l(6))
        .when(name === "more", (el) => el.rounded_r(6))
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
      .child(step("less", "−", row.less))
      .child(
        div()
          .w(COUNT)
          .flex_none()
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
      .children(
        row.picks.map((pick, at) =>
          div()
            .id(`setting-pick-${row.key}-${pick.label}`)
            .h(28)
            // The outline doesn't clip its corners, so each end fits inside its curve.
            .when(at === 0, (el) => el.rounded_l(6))
            .when(at === row.picks.length - 1, (el) => el.rounded_r(6))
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
   * A bordered box with what's picked and the mark of a list.
   * @param {Theme} t
   * @param {string} id
   * @param {number} width
   * @param {string} text
   */
  box(t, id, width, text) {
    return h_flex()
      .id(id)
      .flex_none()
      .w(width)
      .gap(6)
      .items_center()
      .px(8)
      .py(4)
      .rounded(7)
      .border_1()
      .border_color(t.border)
      .bg(t.raised)
      .text_size(13)
      .text_color(t.foreground)
      .child(div().flex_1().min_w(0).truncate().child(text))
      .child(div().flex_none().text_color(t.muted).child("▾"));
  }

  /**
   * A box that opens a list to pick from. Up and Down move in the list, Enter picks, and
   * Esc closes it alone.
   * @param {Theme} t
   * @param {string} id
   * @param {number} width
   * @param {import("./logic.js").Choice[]} choices
   */
  select(t, id, width, choices) {
    const at = this.at ?? choices.findIndex((one) => one.on);
    const take = (
      /** @type {import("./logic.js").Choice} */ one,
      /** @type {Context} */ cx,
    ) => {
      this.showList(null, cx);
      if (one.change) this.ask(cx, one.change);
    };
    const list = v_flex()
      .id(`${id}-list`)
      .track_focus(this.list)
      .on_key_down((event, cx) => {
        const does = listKey(event.key, choices, at);
        if (does === null) return;
        cx.stop_propagation();
        // A held key can come again before the closed list has gone.
        if (this.picking !== id) return;
        if ("close" in does) this.showList(null, cx);
        else if ("pick" in does) take(choices[does.pick], cx);
        else {
          this.at = does.at;
          cx.notify();
        }
      })
      .w(Math.max(width, LIST_MIN))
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
          const line = div()
            .id(`${id}-${index}`)
            .px(10)
            .py(4)
            .rounded(5)
            .when(index === at, (el) => el.bg(t.selected))
            .child(one.label);
          if (one.off) return line.text_color(t.dim).tooltip(NOT_BUILT);
          return line
            .cursor_pointer()
            .hover((el) => el.bg(t.hover))
            .on_click((_event, cx) => take(one, cx));
        }),
      );
    const picked = choices.find((one) => one.on)?.label ?? "";
    return h_flex()
      .flex_none()
      .w(width)
      .child(
        Popover.new(id)
          .open(this.picking === id)
          .on_open_change(
            (/** @type {boolean} */ open, /** @type {Context} */ cx) =>
              this.showList(open ? id : null, cx),
          )
          .track_focus(this.list)
          .trigger(
            this.box(t, `${id}-open`, width, picked)
              .max_w_full()
              .cursor_pointer(),
          )
          .content(list),
      );
  }

  /**
   * Opens the list `id`, with the line that's set highlighted, or closes the open one. The
   * dialog then has the keyboard, so Esc closes it.
   * @param {string | null} id
   * @param {Context} cx
   */
  showList(id, cx) {
    this.picking = id;
    this.at = null;
    (id === null ? this.handle : this.list).focus();
    cx.notify();
  }

  /**
   * A row whose controls sit in a column of one width, or under its label in a narrow
   * dialog.
   * @param {string} id
   * @param {Layout} layout
   * @param {any[]} words The label's column, and `Reset`.
   * @param {any[]} controls
   */
  columnRow(id, layout, words, controls) {
    const left = h_flex().gap(LOOK.card.gap).items_center().children(words);
    const right = h_flex()
      .flex_none()
      // Boxes that fill the column can round up to a pixel over it, so only a stacked row wraps.
      .when(layout.stacked, (el) => el.flex_wrap())
      .w(layout.controls)
      .gap(BOX_GAP)
      .children(controls);
    const row = layout.stacked
      ? v_flex().gap(8).child(left)
      : h_flex()
          .gap(LOOK.card.gap)
          .items_center()
          .child(left.flex_1().min_w(0));
    return row
      .id(id)
      .w_full()
      .min_h(LOOK.card.min)
      .px(LOOK.card.x)
      .py(LOOK.card.y)
      .child(right);
  }

  /**
   * A role's agent, model, and effort. Heelr can't set an effort yet.
   * @param {Theme} t
   * @param {Row} row
   * @param {Layout} layout
   */
  modelRow(t, row, layout) {
    const { key } = row;
    const boxes = modelBoxes(layout);
    const [agent, model, effort] = boxes.map((one) => one.width);
    return this.columnRow(
      `setting-${key}`,
      layout,
      [this.words(t, row), ...this.resets(t, row)],
      [
        this.select(t, `setting-agent-${key}`, agent, AGENTS),
        this.select(t, `setting-model-${key}`, model, row.models),
        this.box(t, `setting-effort-${key}`, effort, "Default")
          .text_color(t.dim)
          .tooltip(NOT_BUILT),
      ].map((box, index) =>
        layout.stacked
          ? this.named(t, COLUMNS[index], box)
          : box.when(boxes[index].gives, (/** @type {any} */ el) =>
              el.flex_shrink(1).min_w(0),
            ),
      ),
    );
  }

  /**
   * The switch for a second reviewer on every other round, which Heelr can't do yet.
   * @param {Theme} t
   * @param {Layout} layout
   */
  alternate(t, layout) {
    const about = "A second reviewer takes every other round";
    const off = div()
      .w(36)
      .h(20)
      .rounded(10)
      .p(2)
      .bg(t.hover)
      .opacity(0.4)
      .child(div().w(16).h(16).rounded(8).bg(t.muted));
    return this.columnRow(
      "setting-alternate",
      layout,
      [
        this.words(
          { ...t, foreground: t.dim },
          { label: "Alternate reviews", about },
        ),
      ],
      [
        h_flex()
          .w_full()
          .when(!layout.stacked, (el) => el.justify_end())
          .child(off),
      ],
    ).tooltip(NOT_BUILT);
  }

  /**
   * A box with its name over it, which stays with the box where the row wraps.
   * @param {Theme} t
   * @param {string} name
   * @param {any} box
   */
  named(t, name, box) {
    return v_flex()
      .flex_none()
      .gap(LOOK.words.gap)
      .child(div().text_size(LOOK.words.about).text_color(t.muted).child(name))
      .child(box);
  }

  /**
   * The copy icon beside the settings file's path.
   * @param {Theme} t
   * @param {ReturnType<typeof keptCopy>} copy
   */
  copyIcon(t, copy) {
    return h_flex()
      .id("kept-copy")
      .flex_none()
      .p(2)
      .rounded(4)
      .cursor_pointer()
      .text_color(this.copied ? t.accent : t.muted)
      .hover((el) => el.bg(t.hover).text_color(t.foreground))
      .tooltip(copy.says)
      .accessibility_label(copy.says)
      .on_click((_event, cx) => {
        cx.write_to_clipboard(copy.text);
        this.copied = true;
        // A second press starts the tick's time again.
        this.copyTimer?.cancel();
        this.copyTimer = cx.timer.after(1500, (cx) => {
          this.copied = false;
          cx.notify();
        });
        cx.notify();
      })
      .child(svg(copy.icon).size(13));
  }

  /**
   * What each column of a model's row holds, over the card: inside its padding and border.
   * @param {Theme} t
   * @param {Layout} layout
   */
  columns(t, layout) {
    const names = h_flex()
      .flex_none()
      .w(layout.controls)
      .gap(BOX_GAP)
      .children(
        modelBoxes(layout).map(({ width, gives }, index) =>
          div()
            .flex_none()
            .w(width)
            .when(gives, (el) => el.flex_shrink(1).min_w(0))
            .child(COLUMNS[index]),
        ),
      );
    return h_flex()
      .w_full()
      .px(LOOK.card.x + 1)
      .pb(6)
      .justify_end()
      .text_size(LOOK.words.about)
      .text_color(t.muted)
      .child(names);
  }

  /**
   * A section's rows, with a line between each two.
   * @param {Theme} t
   * @param {Row[]} rows
   * @param {Layout} layout
   */
  rows(t, rows, layout) {
    return rows
      .flatMap((row) => [
        row.models.length > 0
          ? this.modelRow(t, row, layout)
          : this.row(t, row),
        ...(row.alternates ? [this.alternate(t, layout)] : []),
      ])
      .map((row, index) =>
        index === 0 ? row : row.border_t(1).border_color(t.border),
      );
  }

  /**
   * What a setting is called, and the line under it.
   * @param {Theme} t
   * @param {{ label: string, about: string, tip?: string | null }} row
   */
  words(t, { label, about, tip }) {
    const name = div()
      .id(`setting-name-${label}`)
      .text_size(LOOK.words.label)
      .text_color(t.foreground)
      .child(label);
    return v_flex()
      .flex_grow(1)
      .flex_basis(130)
      .min_w(0)
      .gap(LOOK.words.gap)
      .child(tip ? name.tooltip(tip) : name)
      .child(
        div()
          .text_size(LOOK.words.about)
          .line_height(LOOK.words.line)
          .text_color(t.muted)
          .child(about),
      );
  }

  /**
   * `Reset`, where the setting differs from its default.
   * @param {Theme} t
   * @param {Row} row
   */
  resets(t, { key, reset }) {
    if (!reset) return [];
    return [
      this.button(t, `setting-reset-${key}`, "Reset", (cx) =>
        this.ask(cx, reset),
      ).flex_none(),
    ];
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
   * One setting: what it is on the left, then `Reset` where it differs from its
   * default, then its control.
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
      .child(this.words(t, row))
      .children(this.resets(t, row))
      .child(div().flex_none().child(this.control(t, row)));
  }

  /** @param {Context} _cx */
  render(_cx) {
    const t = colours();
    const zoom = /** @type {number | undefined} */ (settings().zoom) || 1;
    const size = dialogSize(globalThis.window?.viewport_size?.(), zoom);
    const layout = formLayout(size);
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
            .children(
              section.id === "models" && !layout.stacked
                ? [this.columns(t, layout)]
                : [],
            )
            .child(
              v_flex()
                .w_full()
                .rounded(LOOK.card.round)
                .border_1()
                .border_color(t.border)
                .bg(t.surface)
                .children(this.rows(t, section.rows, layout)),
            )
            .child(
              h_flex()
                .w_full()
                .px(2)
                .pt(8)
                .gap(4)
                .items_start()
                .text_size(12)
                .line_height("17px")
                .text_color(t.muted)
                .child(
                  div()
                    .min_w(0)
                    .whitespace_normal()
                    .child(kept(this.shown, this.machine)),
                )
                .child(this.copyIcon(t, keptCopy(this.shown, this.copied))),
            )
        : body.children(
            this.error
              ? []
              : [div().text_size(13).text_color(t.dim).child("Asking heelr")],
          );

    const box = h_flex()
      .id("heelr-settings")
      .track_focus(this.handle)
      .h(size.height)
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
          .w(layout.nav)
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
                  .px(layout.x)
                  .pt(layout.y)
                  .pb(roomBelow(layout))
                  .child(content),
              ),
          )
          .child(
            Scrollbar.vertical("heelr-settings-body")
              .mode("always")
              .absolute()
              .inset_0(),
          ),
      );
    return framed(t, box, size, false);
  }
}
