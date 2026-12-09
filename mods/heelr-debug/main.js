// The Heelr Debug dialog. It shows the shown space's news and what its watcher wrote, from
// `heelr status --json`, and what its state holds, from `heelr state --json`, laid out as
// the Heelr Settings dialog is: the sections on the left, and the shown one on the right.
// Every decision is in logic.js; this file asks the CLI and builds elements.
import { View, div, svg } from "gpui-kit";
import { v_flex, h_flex, Scrollbar } from "gpui-base";
import {
  closeOverlay,
  exec,
  panes,
  props,
  run,
  settings,
  spaces,
  theme,
} from "herdr";
import {
  SECTIONS,
  askArgs,
  candidates,
  current,
  dialogHeight,
  logSection,
  newsSection,
  parseReport,
  parseState,
  showTerminal,
  stateGroups,
} from "./logic.js";

/** @typedef {import("gpui-kit").Context} Context */
/** @typedef {import("gpui-kit").Color} Color */
/** @typedef {Record<string, Color>} Theme */

// The app's typings give a theme's colours as plain strings, and an element takes only a
// string that starts with `#`. Every colour of a theme is one.
const colours = () => /** @type {Theme} */ (theme());

const CLEAR = "#00000000";

// How wide a terminal's address is drawn, as the panel draws it.
const ADDRESS = 32;
// How often the dialog asks again while it's open, as the panel does.
const REFRESH_MS = 5000;

export default class HeelrDebug extends View {
  /**
   * @param {unknown} _props
   * @param {Context} cx
   */
  init(_props, cx) {
    // The shown space. The dialog covers the window while it's open, so it stays the same.
    const space = spaces().find((one) => one.active);
    this.space = space?.id ?? null;
    this.machine = space?.machine ?? null;
    this.name = space?.name ?? null;
    /** @type {import("../types/heelr").StatusReport | null} */
    this.report = null;
    /** @type {import("../types/heelr").SpaceState | null} */
    this.state = null;
    /** @type {string | null} */
    this.error = null;
    // The section the engineer picked, or none while the first one shows.
    /** @type {string | null} */
    this.section = null;
    // The program that last started the CLI.
    /** @type {string | undefined} */
    this.program = undefined;
    // Whether a call is still running, so a slow one isn't joined by another.
    this.asking = false;
    // Esc reaches the dialog once it has the keyboard, as the app's Settings takes it.
    /** @type {ReturnType<Context["focus_handle"]>} */
    this.handle = cx.focus_handle();
    this.handle.focus();
    this.ask(cx);
    cx.timer.every(REFRESH_MS, (cx) => this.ask(cx));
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
   * Asks heelr for the space's status and state, one after the other.
   * @param {Context} cx
   */
  ask(cx) {
    const space = this.space;
    if (!space || this.asking) return;
    this.asking = true;
    cx.spawn(async (cx) => {
      const args = askArgs(space);
      const status = await this.heelr(args.status);
      /** @type {ReturnType<typeof parseReport>} */
      const report =
        status.ok === true
          ? parseReport(status.stdout)
          : { ok: false, error: status.error };
      const ran = await this.heelr(args.state);
      /** @type {ReturnType<typeof parseState>} */
      const state =
        ran.ok === true
          ? parseState(ran.stdout)
          : { ok: false, error: ran.error };
      this.asking = false;
      this.report = report.ok === true ? report.report : null;
      this.state = state.ok === true ? state.state : null;
      this.error =
        [report, state]
          .flatMap((one) => (one.ok === false ? [one.error] : []))
          .join("\n") || null;
      cx.notify();
    });
  }

  /**
   * The News section: each piece of news, as the panel's news row showed it.
   * @param {Theme} t
   * @param {number} now
   */
  news(t, now) {
    if (!this.report) return [];
    const news = newsSection(this.report, now);
    if (news.note) return [div().text_color(t.dim).child(news.note)];
    // News of a terminal that's still there goes to it on a click, as the panel's news row
    // did. The dialog covers the window, so it closes first.
    const show = (/** @param {string} address */ address) => () => {
      closeOverlay(props()?.overlay);
      const command = showTerminal(address, panes(), this.machine);
      run(command.name, command.args);
    };
    return news.rows.map((row, index) =>
      (row.live
        ? h_flex()
            .cursor_pointer()
            .hover((el) => el.bg(t.hover))
            .on_click(show(row.address))
        : h_flex()
      )
        .id(`news-${index}`)
        .gap(8)
        .items_start()
        .child(
          div().w(ADDRESS).flex_none().text_color(t.dim).child(row.address),
        )
        .child(
          v_flex()
            .flex_1()
            .min_w(0)
            .child(
              h_flex()
                .gap(8)
                .child(div().truncate().child(row.who))
                .child(
                  div().flex_none().text_color(t[row.colour]).child(row.label),
                )
                .child(div().flex_1())
                .child(div().flex_none().text_color(t.dim).child(row.age)),
            )
            .children(
              row.detail ? [div().text_color(t.muted).child(row.detail)] : [],
            ),
        ),
    );
  }

  /**
   * The Logs section: what the watcher wrote, as the panel's `Logs` row showed it.
   * @param {Theme} t
   * @param {number} now
   */
  logs(t, now) {
    if (!this.report) return [];
    const logs = logSection(this.report, now);
    if (logs.note) return [div().text_color(t.dim).child(logs.note)];
    return logs.rows.map((row, index) =>
      v_flex()
        .id(`log-${index}`)
        .text_size(12)
        .text_color(t.muted)
        .child(
          h_flex()
            .gap(8)
            .items_start()
            .child(div().flex_1().min_w(0).child(row.lines[0]))
            .child(div().flex_none().text_color(t.dim).child(row.age)),
        )
        .children(row.lines.slice(1).map((line) => div().child(line))),
    );
  }

  /**
   * The State section: a card for each group, with a row for each thing in it.
   * @param {Theme} t
   * @param {number} now
   */
  stateCards(t, now) {
    if (!this.state) return [];
    return stateGroups(this.state, this.report, now).map((group) =>
      v_flex()
        .id(`state-${group.id}`)
        .gap(6)
        .child(
          div()
            .px(2)
            .text_size(13)
            .font_semibold()
            .text_color(t.foreground)
            .child(group.title),
        )
        .child(
          v_flex()
            .w_full()
            .rounded(11)
            .border_1()
            .border_color(t.border)
            .bg(t.surface)
            .children(
              group.lines.map((line, index) => {
                const row = h_flex()
                  .w_full()
                  .px(16)
                  .py(8)
                  .gap(12)
                  .items_start()
                  .text_size(12.5)
                  .child(
                    div()
                      .w(110)
                      .flex_none()
                      .text_color(t.muted)
                      .child(line.label),
                  )
                  .child(
                    div()
                      .flex_1()
                      .min_w(0)
                      .text_color(t.foreground)
                      .child(line.value),
                  );
                return index === 0
                  ? row
                  : row.border_t(1).border_color(t.border);
              }),
            ),
        ),
    );
  }

  /** @param {Context} _cx */
  render(_cx) {
    const t = colours();
    const zoom = /** @type {number | undefined} */ (settings().zoom) || 1;
    // `herdr-app check` draws a mod with no window to measure.
    const viewport = globalThis.window?.viewport_size?.();
    const compact = viewport ? viewport.width / zoom < 700 : false;
    const section = current(this.section);
    const now = Date.now();

    const nav = v_flex()
      .min_h_full()
      .p(10)
      .gap(2)
      .child(
        div()
          .px(10)
          .pt(6)
          .pb(12)
          .text_size(16)
          .font_semibold()
          .text_color(t.foreground)
          .child("Heelr Debug"),
      )
      .children(
        SECTIONS.map((one) => {
          const on = one.id === section.id;
          return h_flex()
            .id(`section-${one.id}`)
            .gap(10)
            .px(10)
            .py(7)
            .items_center()
            .rounded(7)
            .cursor_pointer()
            .bg(on ? t.raised : CLEAR)
            .hover((el) => el.bg(t.hover))
            .on_click((_event, cx) => {
              this.section = one.id;
              cx.notify();
            })
            .child(
              svg(one.icon)
                .size(15)
                .text_color(on ? t.accent : t.dim),
            )
            .child(
              div()
                .flex_1()
                .text_size(13.5)
                .text_color(on ? t.foreground : t.muted)
                .child(one.title),
            );
        }),
      );

    const where = this.name
      ? `${this.name}${this.machine ? ` on ${this.machine}` : ""}`
      : "No space";
    const shown =
      section.id === "news"
        ? this.news(t, now)
        : section.id === "logs"
          ? this.logs(t, now)
          : this.stateCards(t, now);
    const waiting =
      this.report || this.state || this.error
        ? []
        : [div().text_size(13).text_color(t.dim).child("Asking heelr")];
    const content = v_flex()
      .w_full()
      .gap(section.id === "state" ? 16 : 8)
      .text_size(13)
      .text_color(t.foreground)
      .child(
        v_flex()
          .px(2)
          .gap(2)
          .child(
            div()
              .text_size(13)
              .font_semibold()
              .text_color(t.foreground)
              .child(section.title),
          )
          .child(div().text_size(12).text_color(t.muted).child(where)),
      )
      .children(waiting)
      .children(shown)
      // An error is a message, so it's at the foot.
      .children(
        this.error
          ? [div().px(2).text_size(13).text_color(t.blocked).child(this.error)]
          : [],
      );

    return h_flex()
      .id("heelr-debug")
      .track_focus(this.handle)
      .w_full()
      .h(dialogHeight(viewport?.height, zoom))
      .min_h(0)
      .items_start()
      .on_key_down((event, cx) => {
        if (event.key !== "escape") return;
        cx.stop_propagation();
        closeOverlay(props()?.overlay);
      })
      .child(
        div()
          .id("heelr-debug-nav")
          .flex_none()
          .w(compact ? 148 : 190)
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
              .id("heelr-debug-body")
              .size_full()
              .overflow_y_scroll()
              .child(
                div()
                  .px(compact ? 14 : 28)
                  .py(compact ? 16 : 22)
                  .child(content),
              ),
          )
          .child(
            Scrollbar.vertical("heelr-debug-body")
              .mode("always")
              .absolute()
              .inset_0(),
          ),
      );
  }
}
