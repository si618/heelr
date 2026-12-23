// The pieces of a dialog of settings, laid out as `Heelr Settings` is: the list of sections,
// and under each heading a card with a line between its rows. `DESIGN.md` has the rule.
import { div, svg } from "gpui-kit";
import { v_flex, h_flex } from "gpui-base";
import { LOOK, ROW_WIDTH } from "./logic.js";

/** @typedef {Record<string, import("gpui-kit").Color>} Theme */
/** @typedef {import("gpui-kit").Context} Context */
/**
 * A section as the list draws it. `mark` is what's to fix in it, or none.
 * @typedef {{ id: string, title: string, icon: string,
 *   mark: { colour: "blocked" | "ansi3", why: string } | null }} Section
 */

/** A section's name, over its card. @param {Theme} t @param {string} title */
export function heading(t, title) {
  return div()
    .px(LOOK.heading.x)
    .pb(LOOK.heading.below)
    .text_size(LOOK.heading.text)
    .font_semibold()
    .text_color(t.foreground)
    .child(title);
}

/** The darker card that holds a section's rows. @param {Theme} t @param {any[]} rows */
export function card(t, rows) {
  return v_flex()
    .w_full()
    .max_w(ROW_WIDTH)
    .rounded(LOOK.card.round)
    .border_1()
    .border_color(t.border)
    .bg(t.surface)
    .children(
      rows.map((row, index) =>
        index === 0 ? row : row.border_t(1).border_color(t.border),
      ),
    );
}

/**
 * The sections on the left, each with its icon, and a triangle when there's something in it
 * to fix.
 * @param {Theme} t
 * @param {Section[]} sections
 * @param {string} shown
 * @param {number} width
 * @param {(id: string, cx: Context) => void} pick
 */
export function sectionList(t, sections, shown, width, pick) {
  return v_flex()
    .id("section-list")
    .flex_none()
    .w(width)
    .p(LOOK.nav.pad)
    .gap(LOOK.nav.between)
    .border_r(1)
    .border_color(t.border)
    .children(
      sections.map((one) => {
        const on = one.id === shown;
        return h_flex()
          .id(`section-${one.id}`)
          .gap(LOOK.nav.gap)
          .px(LOOK.nav.x)
          .py(LOOK.nav.y)
          .items_center()
          .rounded(LOOK.item.round)
          .cursor_pointer()
          .when(on, (el) => el.bg(t.raised))
          .hover((el) => el.bg(t.hover))
          .on_click((_event, cx) => pick(one.id, cx))
          .child(
            svg(one.icon)
              .flex_none()
              .size(LOOK.item.icon)
              .text_color(on ? t.accent : t.dim),
          )
          .child(
            div()
              .flex_1()
              .min_w(0)
              .text_size(LOOK.item.text)
              .text_color(on ? t.foreground : t.muted)
              .child(one.title),
          )
          .when(one.mark !== null, (el) =>
            el.tooltip(one.mark?.why ?? "").child(
              svg("mods/heelr-menu/triangle-alert.svg")
                .flex_none()
                .size(14)
                .text_color(t[one.mark?.colour ?? "blocked"]),
            ),
          );
      }),
    );
}
