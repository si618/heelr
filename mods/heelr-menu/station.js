// Space Station: every space's drover in one dialog, in the order of whose move it is. The
// `heelr` mod's signal asks heelr and works out what's shown, and this file draws it.
import { div } from "gpui-kit";
import { h_flex, v_flex } from "gpui-base";
import { closeOverlay, props, run, shared } from "herdr";
import { card } from "./card.js";
import { LOOK, STATION_KEY, stationShown } from "./logic.js";

/** @typedef {Record<string, import("gpui-kit").Color>} Theme */
/** @typedef {ReturnType<typeof stationShown>} Station */
/** @typedef {Station["rows"][number]} Row */

/**
 * The dialog's page, as `render` in main.js takes one.
 * @param {import("./main.js").default} view
 * @param {Theme} t
 * @param {boolean} compact
 */
export function stationPage(view, t, compact) {
  const { counts, rows, errors, said } = stationShown(shared(STATION_KEY));
  const { page } = LOOK;
  const pad = compact
    ? { x: page.compactX, y: page.compactY }
    : { x: page.x, y: page.y };
  const last = rows.length - 1;
  return {
    title: "Space Station",
    line: "Every space's drover, with what waits on you first",
    buttons: [view.closeButton(t)],
    pad,
    content: [
      ...(counts.length > 0 ? [tiles(t, counts, compact)] : []),
      ...(said ? [div().text_color(t.muted).child(said)] : []),
      ...(rows.length > 0
        ? [
            card(
              t,
              rows.map((row, at) =>
                spaceRow(t, row, compact, at === 0, at === last),
              ),
            ).max_w("100%"),
          ]
        : []),
    ],
    // A message is at the foot, and the rows it's about stay as they were.
    foot:
      errors.length > 0
        ? [
            v_flex()
              .flex_none()
              .w_full()
              .px(20)
              .py(10)
              .gap(4)
              .border_t(1)
              .border_color(t.border)
              .text_size(12.5)
              .text_color(t.blocked)
              .children(
                errors.map((error) => div().whitespace_normal().child(error)),
              ),
          ]
        : [],
  };
}

/** @param {Theme} t @param {Station["counts"]} counts @param {boolean} compact */
function tiles(t, counts, compact) {
  return h_flex()
    .w_full()
    .pb(16)
    .gap(compact ? 12 : 24)
    .items_start()
    .children(
      counts.map(({ id, label, value, colour }) =>
        v_flex()
          .id(`station-${id}`)
          .flex_1()
          .min_w(0)
          .child(
            div()
              .text_size(20)
              .font_semibold()
              .whitespace_nowrap()
              .text_color(t[colour])
              .child(value),
          )
          .child(
            div()
              .text_size(12)
              .whitespace_normal()
              .text_color(t.muted)
              .child(label),
          ),
      ),
    );
}

/**
 * Text from an agent or a name, cut to its room, with all of it on a hover.
 * @param {string} id @param {string} text
 */
const cut = (id, text) =>
  div().id(id).min_w(0).truncate().tooltip(text).child(text);

/**
 * One space. A click opens it and closes the dialog.
 * @param {Theme} t @param {Row} row @param {boolean} compact
 * @param {boolean} first @param {boolean} last
 */
function spaceRow(t, row, compact, first, last) {
  const { command, drover } = row;
  const id = `station-space-${row.id}`;
  // The app clips to a rectangle, so an end that fills on hover has the card's corners.
  const round = LOOK.card.round - 1;
  const about = compact ? 88 : 120;
  const line = (/** @type {any[]} */ parts) =>
    h_flex().w_full().min_w(0).gap(8).items_center().children(parts);
  const more = (/** @type {string | null} */ text) =>
    text ? [div().text_color(t.dim).child(text)] : [];
  const box = v_flex()
    .id(id)
    .w_full()
    .min_w(0)
    .px(LOOK.card.x)
    .py(LOOK.card.y)
    .gap(4)
    .text_size(12.5)
    .accessibility_label(row.tooltip)
    .when(first, (el) => el.rounded_t(round))
    .when(last, (el) => el.rounded_b(round));
  return (
    command
      ? box
          .cursor_pointer()
          .hover((el) => el.bg(t.hover))
          .on_click(() => {
            run(command.name, command.args);
            closeOverlay(props()?.overlay);
          })
      : box
  )
    .child(
      line([
        cut(`${id}-name`, row.name)
          .flex_shrink(1)
          .text_size(LOOK.words.label)
          .font_semibold()
          .tooltip(row.tooltip),
        ...(row.machine
          ? [div().flex_none().text_color(t.dim).child(`on ${row.machine}`)]
          : []),
        div().flex_none().text_color(t[drover.colour]).child(drover.status),
        cut(`${id}-said`, drover.said).flex_1().text_color(t.muted),
        // An idle drover might have asked something, so its space is quiet and no more.
        ...(row.move === "quiet"
          ? [div().flex_none().text_color(t.dim).child("quiet")]
          : []),
      ]),
    )
    .children(
      row.error ? [cut(`${id}-error`, row.error).text_color(t.blocked)] : [],
    )
    .children(
      row.waits.map((wait) => {
        const reason = cut(`${id}-${wait.key}-detail`, wait.detail);
        return line([
          div()
            .w(about)
            .flex_none()
            .truncate()
            .text_color(t[wait.colour])
            .child(wait.label),
          ...(wait.who
            ? [cut(`${id}-${wait.key}`, wait.who).flex_shrink(1)]
            : []),
          // Beside progress, a long reason gives way before the name does. The least widths
          // keep some of the reason, and the progress's figure, in sight.
          ...(wait.progress
            ? [
                ...(wait.detail
                  ? [reason.flex_shrink(1000).min_w(56).text_color(t.muted)]
                  : []),
                cut(`${id}-${wait.key}-progress`, wait.progress)
                  .flex_1()
                  .min_w(56)
                  .text_color(t.dim),
              ]
            : [reason.flex_1().text_color(t.muted)]),
          div().flex_none().text_color(t.dim).child(wait.age),
        ]);
      }),
    )
    .children(more(row.moreWaits))
    .children(
      row.runs.map((one) =>
        line([
          progressBar(t, one.done, about),
          cut(`${id}-run-${one.name}`, one.name).flex_shrink(1),
          cut(`${id}-run-${one.name}-text`, one.text)
            .flex_1()
            .text_color(t.muted),
          ...(one.state
            ? [
                div()
                  .flex_none()
                  .text_color(t[one.state.colour])
                  .child(one.state.label),
              ]
            : []),
        ]),
      ),
    )
    .children(more(row.moreRuns));
}

/**
 * How far a run is, as a bar as wide as the column of what waits, or empty while its worker
 * gives no figure. The figure is in the text beside it.
 * @param {Theme} t @param {number | null} done @param {number} width
 */
function progressBar(t, done, width) {
  const room = width - 16;
  return div()
    .w(width)
    .flex_none()
    .child(
      div()
        .w(room)
        .h(4)
        .rounded(2)
        .bg(t.border)
        .child(
          div()
            .w((room * (done ?? 0)) / 100)
            .h(4)
            .rounded(2)
            .bg(t.accent),
        ),
    );
}
