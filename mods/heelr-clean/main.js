// The Heelr Clean up dialog. It shows what `heelr clean --json` would remove from the
// shown space's machine: the items on the left, and the picked one's content on the right,
// laid out as the Heelr Settings dialog is. `Clean up` removes what's listed, and nothing
// when something changed since. `Cancel`, Esc, and closing the window remove nothing.
// Every decision is in logic.js; this file asks the CLI and builds elements.
import { View, div } from "gpui-kit";
import { v_flex, h_flex, Scrollbar, TextView } from "gpui-base";
import {
  closeOverlay,
  exec,
  notify,
  props,
  setShared,
  settings,
  spaces,
  theme,
} from "herdr";
import {
  CLEANED_KEY,
  DRAWN,
  FILES_DRAWN,
  age,
  canClose,
  canRemove,
  candidates,
  cleanArgs,
  closedNotice,
  current,
  dialogSize,
  drawn,
  fileArgs,
  fileKey,
  groups,
  headerLine,
  messageLine,
  openFiles,
  page,
  parseCleaned,
  parseFile,
  timeText,
  toggled,
  triesNext,
} from "./logic.js";

/** @typedef {import("gpui-kit").Context} Context */
/** @typedef {import("gpui-kit").Color} Color */
/** @typedef {Record<string, Color>} Theme */
/** @typedef {import("./logic.js").Line} Line */
/** @typedef {import("./logic.js").FileRow} FileRow */
/** @typedef {import("./logic.js").Part} Part */

// The app's typings give a theme's colours as plain strings, and an element takes only a
// string that starts with `#`. Every colour of a theme is one.
const colours = () => /** @type {Theme} */ (theme());

const CLEAR = "#00000000";
// The app's own Esc closes a dialog before a key handler in it runs. A binding of the
// dialog's own, in a context deeper than the app's, comes first.
const CONTEXT = "HeelrClean";
const ESCAPE = "heelr_clean_escape";
// A list that names many things takes heelr a moment, and a removal asks git for each ref.
const LIST_MS = 30000;
const REMOVE_MS = 120000;
// How long to wait before asking whether a removal this dialog didn't start has ended.
const WATCH_MS = 1000;

// The font a file that isn't Markdown is drawn in: the terminals' own.
const mono = () =>
  /** @type {string | undefined} */ (settings().font_family) ??
  "JetBrains Mono";

// The frames of a spinner, which the app's own mods draw the same way.
const SPINNER = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];

/**
 * A spinner, for something the dialog waits for, as `heelr-review` draws one. The app draws
 * its frames itself, so it costs no render.
 * @param {Theme} t
 */
const spinner = (t) =>
  div().flex_none().text_color(t.working).child(" ").frames(SPINNER, 90);

export default class HeelrClean extends View {
  /**
   * @param {unknown} _props
   * @param {Context} cx
   */
  init(_props, cx) {
    // The shown space. The dialog covers the window while it's open, so it stays the same.
    const space = spaces().find((one) => one.active);
    this.space = space?.id ?? null;
    this.machine = space?.machine ?? null;
    /** @type {import("./logic.js").Listed | null} */
    this.list = null;
    // What the last removal removed, which replaces the list.
    /** @type {import("./logic.js").Cleaned | null} */
    this.removed = null;
    /** @type {string | null} */
    this.error = null;
    /** @type {import("./logic.js").Busy} */
    this.busy = null;
    // Whether the dialog has closed, so a wait that's under way ends.
    this.closed = false;
    // The item the engineer picked, or none while the first one shows.
    /** @type {string | null} */
    this.picked = null;
    // The files the engineer opened, or closed when the page shows them at first, and what
    // heelr printed for each file that was asked for. Null is one still asked for.
    /** @type {Set<string>} */
    this.turned = new Set();
    /** @type {Map<string, ReturnType<typeof parseFile> | null>} */
    this.files = new Map();
    // How many lines of each part or file are drawn, once the engineer asked for more.
    /** @type {Map<string, number>} */
    this.most = new Map();
    // The program that last started the CLI.
    /** @type {string | undefined} */
    this.program = undefined;
    cx.bind_keys([{ keystroke: "escape", action: ESCAPE, context: CONTEXT }]);
    // Esc reaches the dialog once it has the keyboard, as the app's Settings takes it.
    /** @type {ReturnType<Context["focus_handle"]>} */
    this.handle = cx.focus_handle();
    this.handle.focus();
    this.ask(cx);
  }

  /** The app calls this as the dialog closes, however it was closed. */
  async close() {
    this.closed = true;
    const notice = closedNotice(this.busy);
    if (notice) notify(notice);
  }

  /**
   * Runs the CLI on the machine the space lives on, so no path crosses to this one.
   * @param {string[]} args
   * @param {number} timeout
   * @param {boolean} [removing]
   * @returns {Promise<{ ok: true, stdout: string } | { ok: false, error: string }>}
   */
  async heelr(args, timeout, removing = false) {
    let failure = "";
    for (const program of candidates(this.program)) {
      try {
        const result = await exec(program, args, { on: this.machine, timeout });
        this.program = program;
        return result.code === 0
          ? { ok: true, stdout: result.stdout }
          : { ok: false, error: result.stderr.trim() };
      } catch (error) {
        failure = String(/** @type {Error} */ (error)?.message ?? error);
        if (!triesNext(failure, removing)) break;
      }
    }
    return {
      ok: false,
      error: `couldn't run heelr: ${failure}`,
    };
  }

  /**
   * Runs `heelr clean` and reads what it printed.
   * @param {string} space
   * @param {string | null} listed
   * @returns {Promise<ReturnType<typeof parseCleaned>>}
   */
  async run(space, listed) {
    const timeout = listed === null ? LIST_MS : REMOVE_MS;
    const ran = await this.heelr(
      cleanArgs(space, listed),
      timeout,
      listed !== null,
    );
    return ran.ok === true
      ? parseCleaned(ran.stdout)
      : { ok: false, error: ran.error };
  }

  /**
   * Has heelr list what it would remove, or, given the list that's shown, remove it. Only
   * `Clean up` gives one.
   * @param {Context} cx
   * @param {string | null} [listed]
   */
  ask(cx, listed = null) {
    const space = this.space;
    if (!space) {
      this.error = "No space is shown.";
      return;
    }
    if (this.busy) return;
    this.busy = listed === null ? "list" : "remove";
    this.error = null;
    cx.spawn(async (cx) => {
      let result = await this.run(space, listed);
      // A removal that failed might have removed some of it, so the list is asked for
      // again, and the error stays beside it.
      if (result.ok === false && listed !== null) {
        this.error = result.error;
        result = await this.run(space, null);
      }
      // A removal that a closed dialog or a terminal started goes on without this one, and so
      // might this dialog's own once its call gave up. A list would hold what it's about to
      // take, so the dialog waits until it ends, or until the dialog closes.
      let removed = listed !== null;
      while ("removing" in result) {
        if (this.closed) return;
        removed = true;
        this.busy = "watch";
        // An error of this dialog's own call, such as one that waited for that removal until
        // its time limit, says nothing of how it ends. The next list does.
        this.error = null;
        this.list = null;
        cx.notify();
        await cx.sleep(WATCH_MS);
        if (this.closed) return;
        result = await this.run(space, null);
        if (this.closed) return;
      }
      this.busy = null;
      if (result.ok === false) {
        this.error ??= result.error;
      } else if (result.removed) {
        this.removed = result.removed;
        this.list = null;
      } else if ("list" in result) {
        this.list = result.list;
      }
      // The content shown belongs to the list it came with.
      this.files = new Map();
      this.most = new Map();
      // The panel's broom goes as soon as there's nothing left for it.
      if (removed) setShared(CLEANED_KEY, Date.now());
      this.askFiles(cx);
      cx.notify();
    });
    cx.notify();
  }

  /** The item that's shown, and its page. */
  shown() {
    if (!this.list) return { groups: [], id: null, page: null };
    const now = Date.now();
    const all = groups(this.list, now);
    const id = current(all, this.picked);
    return { groups: all, id, page: page(this.list, id, now) };
  }

  /**
   * Asks heelr for each file the page shows that wasn't asked for yet.
   * @param {Context} cx
   */
  askFiles(cx) {
    const files = this.files;
    for (const file of openFiles(this.shown().page, this.turned)) {
      const key = fileKey(file);
      if (files.has(key)) continue;
      files.set(key, null);
      cx.spawn(async (cx) => {
        const ran = await this.heelr(fileArgs(file), LIST_MS);
        // `files` is the map of the list it was asked for, so a new list never shows it.
        files.set(
          key,
          ran.ok === true
            ? parseFile(ran.stdout)
            : { ok: false, error: ran.error },
        );
        cx.notify();
      });
    }
  }

  /**
   * A button of the header. `act` is null for one that takes no click now.
   * @param {Theme} t
   * @param {string} id
   * @param {string} label
   * @param {boolean} main Whether it's the action the dialog is for.
   * @param {((cx: Context) => void) | null} act
   */
  button(t, id, label, main, act) {
    const base = div()
      .id(id)
      .flex_none()
      .px(12)
      .py(5)
      .rounded(7)
      .border_1()
      .border_color(main && act ? t.accent : t.border)
      .bg(main && act ? t.accent : t.raised)
      .text_size(13)
      .child(label);
    if (!act) return base.text_color(t.dim);
    return (
      base
        .text_color(main ? t.accent_foreground : t.foreground)
        .cursor_pointer()
        .hover((el) => (main ? el.opacity(0.88) : el.bg(t.hover)))
        // A render's context is stale once the render ends, so the click's own is used.
        .on_click((_event, cx) => act(cx))
    );
  }

  /**
   * Lines, each with its age, its lead, and its text, then `Show more` while some are left.
   * @param {Theme} t
   * @param {string} id
   * @param {Line[]} all
   * @param {boolean} code Whether they're a file's, drawn in the terminals' font.
   */
  lines(t, id, all, code) {
    const { shown, next, label } = drawn(all, this.most.get(id), DRAWN);
    const now = Date.now();
    const aged = shown.some((line) => line.at !== null);
    const rows = shown.map((line, at) =>
      h_flex()
        .id(`${id}-${at}`)
        .w_full()
        .items_start()
        .gap(10)
        .text_size(code ? 12 : 13)
        .line_height(code ? "17px" : "19px")
        .children(
          aged
            ? [
                div()
                  .id(`${id}-${at}-at`)
                  .w(46)
                  .flex_none()
                  .text_color(t.dim)
                  .tooltip(timeText(line.at))
                  .child(age(line.at, now)),
              ]
            : [],
        )
        .children(
          line.lead
            ? [div().flex_none().min_w(32).text_color(t.muted).child(line.lead)]
            : [],
        )
        .child(
          v_flex()
            .flex_1()
            .min_w(0)
            .whitespace_normal()
            .text_color(t.foreground)
            // An empty line keeps its height.
            .children(
              line.text.split("\n").map((text) => div().child(text || " ")),
            ),
        ),
    );
    const list = v_flex()
      .w_full()
      .gap(code ? 0 : 4);
    return (code ? list.font_family(mono()) : list)
      .children(rows)
      .children(label ? [this.more(t, id, label, next).pt(4)] : []);
  }

  /**
   * `Show more`, under the lines or the files of `id`.
   * @param {Theme} t
   * @param {string} id
   * @param {string} label
   * @param {number} next How many a click draws.
   */
  more(t, id, label, next) {
    return div()
      .id(`${id}-more`)
      .self_start()
      .cursor_pointer()
      .text_size(12.5)
      .text_color(t.accent)
      .on_click((_event, cx) => {
        this.most.set(id, next);
        cx.notify();
      })
      .child(label);
  }

  /**
   * What heelr printed of a file, under its row.
   * @param {Theme} t
   * @param {string} key
   */
  content(t, key) {
    const result = this.files.get(key);
    const said = (/** @type {Color} */ colour, /** @type {string} */ text) =>
      div().text_size(12.5).text_color(colour).child(text);
    if (!result) return said(t.dim, "Asking heelr");
    if (result.ok === false) return said(t.blocked, result.error);
    const { note, front, markdown, lines } = result.view;
    return v_flex()
      .w_full()
      .gap(8)
      .text_size(13)
      .children(note ? [said(t.muted, note)] : [])
      .children(
        front
          ? [
              div()
                .font_family(mono())
                .text_size(12)
                .text_color(t.muted)
                .whitespace_normal()
                .child(front),
            ]
          : [],
      )
      .children(
        markdown
          ? [TextView.markdown(`text-${key}`, markdown).selectable(true)]
          : [],
      )
      .children(
        lines.length > 0 ? [this.lines(t, `file-${key}`, lines, true)] : [],
      );
  }

  /**
   * A file: a row that opens and closes it, then its content while it's open.
   * @param {Theme} t
   * @param {FileRow} file
   * @param {boolean} first Whether it's at the top of its card.
   * @param {boolean} last Whether it's at the foot of its card.
   */
  file(t, file, first, last) {
    const key = fileKey(file);
    const open = file.open !== this.turned.has(key);
    const row = h_flex()
      .id(`row-${key}`)
      .w_full()
      // The card doesn't clip its corners, so a row at its edge fits inside its curve.
      .when(first, (el) => el.rounded_t(10))
      .when(last && !open, (el) => el.rounded_b(10))
      .gap(8)
      .px(12)
      .py(7)
      .items_center()
      .cursor_pointer()
      .text_size(12.5)
      .hover((el) => el.bg(t.hover))
      .on_click((_event, cx) => {
        this.turned = toggled(this.turned, key);
        this.askFiles(cx);
        cx.notify();
      })
      .child(
        div()
          .w(10)
          .flex_none()
          .text_color(t.dim)
          .child(open ? "▾" : "▸"),
      )
      .child(
        div()
          .flex_1()
          .min_w(0)
          .truncate()
          .text_color(t.foreground)
          .child(file.name),
      )
      .child(div().flex_none().text_color(t.dim).child(file.about));
    return v_flex()
      .w_full()
      .child(row)
      .children(
        open
          ? [div().w_full().px(12).pt(4).pb(12).child(this.content(t, key))]
          : [],
      );
  }

  /**
   * A part of the page: its heading over a card with its lines or its files.
   * @param {Theme} t
   * @param {string} item The id of the item the page is of.
   * @param {Part} part
   */
  part(t, item, part) {
    const card = () =>
      v_flex()
        .w_full()
        .rounded(11)
        .border_1()
        .border_color(part.alert ? t.blocked : t.border)
        .bg(t.surface)
        .overflow_hidden();
    const id = `${item}-${part.id}`;
    const files = drawn(part.files, this.most.get(id), FILES_DRAWN);
    return v_flex()
      .w_full()
      .pt(16)
      .gap(6)
      .child(
        h_flex()
          .px(2)
          .gap(8)
          .items_baseline()
          .child(
            div()
              .text_size(13)
              .font_semibold()
              .text_color(part.alert ? t.blocked : t.foreground)
              .child(part.title),
          )
          .child(div().text_size(12).text_color(t.muted).child(part.note)),
      )
      .children(
        part.lines.length > 0
          ? [
              card()
                .px(12)
                .py(10)
                .child(this.lines(t, id, part.lines, false)),
            ]
          : [],
      )
      .children(
        files.shown.length > 0
          ? [
              card().children(
                files.shown.map((file, at) => {
                  const last = at === files.shown.length - 1;
                  const row = this.file(t, file, at === 0, last);
                  return at === 0
                    ? row
                    : row.border_t(1).border_color(t.border);
                }),
              ),
            ]
          : [],
      )
      .children(
        files.label ? [this.more(t, id, files.label, files.next).px(12)] : [],
      );
  }

  /**
   * The list of items on the left, under the heading of each kind.
   * @param {Theme} t
   * @param {ReturnType<typeof groups>} all
   * @param {string | null} id
   */
  nav(t, all, id) {
    return v_flex()
      .min_h_full()
      .p(10)
      .gap(2)
      .children(
        all.flatMap((group, at) => [
          // A heading as DESIGN.md has a dialog's list draw one: larger than its items,
          // semibold in the theme's text colour, with room above it and its items indented.
          div()
            .px(10)
            .pt(at === 0 ? 4 : 18)
            .pb(4)
            .text_size(14)
            .font_semibold()
            .text_color(t.foreground)
            .child(group.title),
          ...group.items.map((item) => {
            const on = item.id === id;
            return v_flex()
              .id(`item-${item.id}`)
              .ml(10)
              .px(10)
              .py(6)
              .gap(1)
              .rounded(7)
              .cursor_pointer()
              .bg(on ? t.raised : CLEAR)
              .hover((el) => el.bg(t.hover))
              .tooltip(item.label)
              .on_click((_event, cx) => {
                this.picked = item.id;
                this.askFiles(cx);
                cx.notify();
              })
              .child(
                div()
                  .truncate()
                  .text_size(13.5)
                  .text_color(on ? t.foreground : t.muted)
                  .child(item.label),
              )
              .child(
                div()
                  .truncate()
                  .text_size(12)
                  .text_color(item.alert ? t.blocked : t.dim)
                  .child(item.about),
              );
          }),
        ]),
      );
  }

  /** @param {Context} _cx */
  render(_cx) {
    const t = colours();
    const zoom = /** @type {number | undefined} */ (settings().zoom) || 1;
    const size = dialogSize(globalThis.window?.viewport_size?.(), zoom);
    const compact = size.compact;
    const list = this.list;
    const { groups: all, id, page: shown } = this.shown();
    // Null while the dialog's own call removes, which closing wouldn't stop.
    const close = canClose(this.busy)
      ? () => closeOverlay(props()?.overlay)
      : null;

    const line = headerLine(this);
    const listed = list?.items.listed ?? null;
    const header = h_flex()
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
          .child(
            div()
              .text_size(16)
              .font_semibold()
              .text_color(t.foreground)
              .child("Heelr Clean up"),
          )
          .child(
            h_flex()
              .gap(6)
              .text_size(12.5)
              .text_color(t.muted)
              .when(line.waits, (el) => el.child(spinner(t)))
              .child(div().min_w(0).child(line.text)),
          ),
      )
      // Once there's nothing to remove, closing is all that's left to do.
      .children(
        all.length > 0
          ? [
              this.button(t, "clean-cancel", "Cancel", false, close),
              this.button(
                t,
                "clean-up",
                "Clean up",
                true,
                canRemove(list, this.busy)
                  ? (cx) => this.ask(cx, listed)
                  : null,
              ),
            ]
          : [this.button(t, "clean-close", "Close", false, close)],
      );
    // Why nothing was removed, or what isn't shown, is straight under the header, beside
    // the button.
    const trouble = messageLine(this);
    const message = trouble
      ? [
          div()
            .id("clean-message")
            .flex_none()
            .w_full()
            .px(20)
            .py(8)
            .border_b(1)
            .border_color(t.border)
            .text_size(13)
            .whitespace_normal()
            .text_color(t.blocked)
            .child(trouble),
        ]
      : [];

    const body = h_flex()
      .flex_1()
      .w_full()
      .min_h(0)
      .items_start()
      .child(
        div()
          .id("heelr-clean-nav")
          .flex_none()
          .w(compact ? 170 : 230)
          .h_full()
          .min_h(0)
          .border_r(1)
          .border_color(t.border)
          .overflow_y_scroll()
          .child(this.nav(t, all, id)),
      )
      .child(
        // A bar that always shows, as the Heelr Settings dialog has.
        div()
          .relative()
          .flex_1()
          .min_w(0)
          .h_full()
          .child(
            div()
              // Each item has a scroll place of its own, so a pick starts at the top.
              .id(`heelr-clean-body-${id}`)
              .size_full()
              .overflow_y_scroll()
              .child(
                v_flex()
                  .w_full()
                  .px(compact ? 14 : 24)
                  .py(compact ? 14 : 18)
                  .children(
                    shown && id
                      ? [
                          div()
                            .px(2)
                            .text_size(15)
                            .font_semibold()
                            .text_color(t.foreground)
                            .child(shown.title),
                          div()
                            .px(2)
                            .pt(4)
                            .text_size(12.5)
                            .line_height("18px")
                            .whitespace_normal()
                            .text_color(t.muted)
                            .child(shown.about),
                          ...shown.parts.map((part) => this.part(t, id, part)),
                        ]
                      : [],
                  ),
              ),
          )
          .child(
            Scrollbar.vertical(`heelr-clean-body-${id}`)
              .mode("always")
              .absolute()
              .inset_0(),
          ),
      );

    return (
      v_flex()
        .id("heelr-clean")
        .key_context(CONTEXT)
        .on_action(ESCAPE, () => close?.())
        .track_focus(this.handle)
        // The app sizes the width, from `mod.json`. The height is the mod's, less the
        // dialog's border, a window pixel at the top and the bottom.
        .w_full()
        .h(size.height - 2 / zoom)
        .min_h(0)
        .child(header)
        .children(message)
        .children(all.length > 0 ? [body] : [])
    );
  }
}
