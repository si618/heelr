// Reavr's panel: the pull requests opened on this machine, the latest first. A click shows a
// review, which the `heelr` mod's signal opens, and `Remove` takes one off the machine after
// it asks. It needs no drover and no space. Every decision is in logic.js.
import { View, div, svg } from "gpui-kit";
import { h_flex, v_flex } from "gpui-base";
import { exec, run, setShared, shared, theme, window } from "herdr";
import {
  NONE,
  PULLS_KEY,
  REAVR_KEY,
  REMOVE_MS,
  SHOW_KEY,
  answerOf,
  closing,
  question,
  rowOf,
  without,
} from "./logic.js";

/** @typedef {import("gpui-kit").Context} Context */
/** @typedef {import("./logic.js").ListedPull} ListedPull */

// The timer catches what no shared value carries, such as a comment.
const REFRESH_MS = 5000;

// The frames of a spinner, which the app's own mods draw the same way.
const SPINNER = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];

const colours = () =>
  /** @type {Record<string, import("gpui-kit").Color>} */ (theme());

// What changes when the `heelr` mod has opened a pull request.
const opened = () => JSON.stringify([shared(REAVR_KEY), shared(PULLS_KEY)]);

/**
 * Runs `heelr` on this machine, which is where pull requests open.
 * @param {string[]} args
 * @param {number} timeout
 */
async function heelr(args, timeout) {
  const started = Date.now();
  let failure = null;
  for (const program of ["heelr", ".local/bin/heelr"]) {
    try {
      return answerOf(await exec(program, args, { timeout }));
    } catch (error) {
      failure = /** @type {Error} */ (error);
      // It ran out of time, so it's there, and another try would start it over.
      if (Date.now() - started >= timeout) break;
    }
  }
  const error = `couldn't run heelr: ${failure?.message ?? failure}`;
  return { ok: /** @type {const} */ (false), error };
}

export default class Reavr extends View {
  /**
   * @param {unknown} _props
   * @param {Context} cx
   */
  init(_props, cx) {
    /** @type {ListedPull[] | null} */
    this.pulls = null;
    /** @type {string | null} */
    this.error = null;
    this.asking = false;
    // The key of the row whose `Remove` asks.
    /** @type {string | null} */
    this.asks = null;
    // The URL of each pull request whose removal runs, because two can at once.
    /** @type {Set<string>} */
    this.removing = new Set();
    // How many removals have ended, which tells an answer from before one.
    /** @type {number} */
    this.ended = 0;
    // Why the last removal failed, until a click dismisses it.
    /** @type {string | null} */
    this.failed = null;
    /** @type {string} */
    this.seen = opened();
    this.refresh(cx);
    cx.timer.every(REFRESH_MS, (cx) => {
      if (window()?.visible !== false) this.refresh(cx);
    });
  }

  /** @param {Context} cx */
  refresh(cx) {
    if (this.asking) return;
    this.asking = true;
    const { ended } = this;
    cx.spawn(async (cx) => {
      const ran = await heelr(["pr", "list", "--json"], 10000);
      this.asking = false;
      // A removal ended meanwhile, so this answer might still list what it took.
      if (ended !== this.ended) return this.refresh(cx);
      this.error = ran.ok === false ? ran.error : null;
      if (ran.ok === true) this.pulls = ran.answer.pulls;
      cx.notify();
    });
  }

  /**
   * @param {ListedPull} pull
   * @param {Context} cx
   */
  remove(pull, cx) {
    this.asks = null;
    this.failed = null;
    this.removing.add(pull.url);
    const pulls = this.pulls ?? [];
    cx.spawn(async (cx) => {
      const args = ["pr", "remove", "--yes", "--json", "--", pull.url];
      const ran = await heelr(args, REMOVE_MS);
      this.removing.delete(pull.url);
      this.ended += 1;
      if (ran.ok === true) {
        const { close, record } = closing(shared(REAVR_KEY), pulls, pull);
        setShared(REAVR_KEY, record);
        // The last tab of the space takes the space with it, which the app would ask about.
        for (const id of close) run("tab.close", { id, confirmed: true });
        this.pulls = without(this.pulls ?? [], pull);
      } else this.failed = ran.error;
      this.refresh(cx);
      cx.notify();
    });
  }

  /** @param {Context} cx */
  render(cx) {
    const t = colours();
    const now = opened();
    if (now !== this.seen) {
      this.seen = now;
      this.refresh(cx);
    }
    const pulls = this.pulls;
    const said = this.error ?? (pulls ? NONE : "Asking heelr");
    const body = v_flex()
      .id("reavr-body")
      .flex_1()
      .min_h(0)
      // A row pads its text by this much, so the text lines up with the header.
      .mx(-4)
      .gap(2)
      .overflow_y_scroll();
    return v_flex()
      .size_full()
      .min_h(0)
      .rounded(10)
      .overflow_hidden()
      .bg(t.background)
      .border_1()
      .border_color(t.border)
      .p(12)
      .gap(6)
      .text_size(13)
      .text_color(t.foreground)
      .child(
        h_flex()
          .flex_none()
          .gap(6)
          .items_center()
          .child(
            svg("mods/heelr-menu/git-pull-request-arrow.svg")
              .size(16)
              .flex_none()
              .text_color(t.muted),
          )
          .child(div().font_semibold().child("Reavr")),
      )
      .child(
        pulls?.length && !this.error
          ? body.children(pulls.map((pull) => this.row(t, pulls, pull)))
          : body.child(
              div()
                .px(4)
                .text_color(this.error ? t.blocked : t.muted)
                .child(said),
            ),
      )
      .children(
        this.failed
          ? [
              div()
                .id("reavr-failed")
                .flex_none()
                .cursor_pointer()
                .tooltip("Dismiss")
                .text_color(t.blocked)
                .on_click((_event, cx) => {
                  this.failed = null;
                  cx.notify();
                })
                .child(this.failed),
            ]
          : [],
      );
  }

  /**
   * @param {Record<string, import("gpui-kit").Color>} t
   * @param {ListedPull[]} pulls
   * @param {ListedPull} pull
   */
  row(t, pulls, pull) {
    const { title, line, tooltip } = rowOf(pull);
    const { key, folder, repository, number } = pull;
    const button = (
      /** @type {string} */ label,
      /** @type {import("gpui-kit").Color} */ colour,
      /** @type {(cx: Context) => void} */ act,
    ) =>
      div()
        .id(`${label}-${key}`)
        .flex_none()
        .px(6)
        .rounded(4)
        .cursor_pointer()
        .text_color(colour)
        .hover((el) => el.bg(t.selected))
        .accessibility_label(`${label} ${repository}#${number}`)
        .on_click((_event, cx) => {
          // The row's own click would show the review as well.
          cx.stop_propagation();
          act(cx);
          cx.notify();
        })
        .child(label);
    const removing = this.removing.has(pull.url);
    const summary = h_flex()
      .id(`pull-${key}`)
      .gap(8)
      .px(4)
      .py(3)
      .rounded(4)
      .items_start()
      .cursor_pointer()
      .tooltip(tooltip)
      .hover((el) => el.bg(t.hover))
      .on_click(() => {
        if (!removing)
          setShared(SHOW_KEY, { folder, repository, number, at: Date.now() });
      })
      .child(
        v_flex()
          .flex_1()
          .min_w(0)
          .child(div().truncate().child(title))
          .child(div().truncate().text_color(t.muted).child(line)),
      )
      .child(
        removing
          ? h_flex()
              .flex_none()
              .gap(4)
              .text_color(t.dim)
              .child(div().text_color(t.working).child(" ").frames(SPINNER, 90))
              .child("removing…")
          : button("Remove", t.dim, () => {
              this.asks = this.asks === key ? null : key;
            }),
      );
    if (this.asks !== key) return summary;
    return v_flex()
      .flex_none()
      .child(summary)
      .child(
        v_flex()
          .id(`ask-${key}`)
          .p(8)
          .gap(6)
          .rounded(6)
          .bg(t.chrome)
          .child(question(pulls, pull, this.removing))
          .child(
            h_flex()
              .gap(6)
              .child(button("Delete", t.blocked, (cx) => this.remove(pull, cx)))
              .child(
                button("Cancel", t.muted, () => {
                  this.asks = null;
                }),
              ),
          ),
      );
  }
}
