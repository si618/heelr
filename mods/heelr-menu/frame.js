// The frame a dialog draws for itself, centred in an overlay as large as the window, because
// the app can't hold a dialog to a maximum width. `heelr-menu` and `heelr-settings` each have
// this file, because a mod can't import another's, and a test fails when the two differ.
import { div } from "gpui-kit";
import { closeOverlay, props } from "herdr";

/** @typedef {import("gpui-kit").NativeElement} Element */
/** @typedef {import("gpui-kit").Context} Context */

/**
 * Draws `box` as the app frames its own dialogs. A press beside it closes the dialog, unless
 * it's `modal`, and one inside goes no further than the box.
 * @param {Record<string, import("gpui-kit").Color>} t The theme's colours.
 * @param {Element} box
 * @param {{ width: number, height: number }} size
 * @param {boolean} modal
 */
export function framed(t, box, size, modal) {
  const stop = (/** @type {any} */ _event, /** @type {Context} */ cx) =>
    cx.stop_propagation();
  const frame = box
    .w_full()
    .overflow_hidden()
    .bg(t.popover)
    .border_1()
    .border_color(t.border)
    .rounded(8)
    .shadow_lg();
  return (
    div()
      .id("dialog-window")
      .size_full()
      // The app doesn't render a mod again as its window is resized.
      .on_size_change((_size, cx) => cx.notify())
      .flex()
      .items_center()
      .justify_center()
      .on_mouse_down("left", (event, cx) => {
        // Else the app's overlay takes the keyboard from a dialog that stays open.
        stop(event, cx);
        if (!modal) closeOverlay(props()?.overlay);
      })
      .on_mouse_down("right", stop)
      .on_mouse_down("middle", stop)
      .child(
        div()
          .flex_none()
          .w(size.width)
          .h(size.height)
          .child(
            div()
              .id("dialog-frame")
              .w_full()
              .on_mouse_down("left", stop)
              .child(frame),
          ),
      )
  );
}
