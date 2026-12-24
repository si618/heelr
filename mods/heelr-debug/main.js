// The Heelr Debug dialog. It shows the shown space's news and what its watcher wrote, from
// `heelr status --json`, an overview of its state, from `heelr state --json`, and under `State`
// each file of its state folder, from `heelr state --files` and `--file`. A search finds a
// text in all four, with `heelr state --search` for the files. It's laid out as the Heelr
// Settings dialog is: the sections on the left, and the shown one on the right, with a
// divider between them that a drag moves. Every decision is in logic.js; this file asks
// the CLI and builds elements.
import { View, div, svg } from "gpui-kit";
import {
  v_flex,
  h_flex,
  Input,
  InputState,
  ScrollHandle,
  Scrollbar,
  TextView,
} from "gpui-base";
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
  SEARCH_PAUSE_MS,
  listRows,
  WIDTH_KEY,
  WRAP_KEY,
  askArgs,
  candidates,
  current,
  dialogSize,
  dragWidth,
  fileTarget,
  fileView,
  listWidth,
  marked,
  logSection,
  newsSection,
  parseFile,
  parseFiles,
  parseReport,
  parseSearch,
  parseState,
  plainMarkdown,
  rawArgs,
  rootCopy,
  searchArgs,
  searchDue,
  searchGroups,
  showTerminal,
  addressWidth,
  stateGroups,
  toggled,
  treeRows,
  watcherHead,
  watcherNote,
  pageShown,
  sourceActs,
  sourceControl,
  sourceOnOpen,
  wrapActs,
  wrapControl,
  wrapKept,
  wrapStored,
} from "./logic.js";

/** @typedef {import("gpui-kit").Context} Context */
/** @typedef {import("./logic.js").Match} Match */
/** @typedef {import("gpui-kit").Color} Color */
/** @typedef {Record<string, Color>} Theme */

// The app's typings give a theme's colours as plain strings, and an element takes only a
// string that starts with `#`. Every colour of a theme is one.
const colours = () => /** @type {Theme} */ (theme());

const CLEAR = "#00000000";

// The theme's colour for each kind of run in a line of JSON, as the review pane colours
// code.
/** @type {Record<import("./logic.js").JsonKind, string>} */
const INK = {
  key: "ansi4",
  string: "ansi2",
  number: "ansi3",
  literal: "ansi5",
  punctuation: "muted",
  space: "foreground",
};

// The font a file of the state folder is drawn in: the terminals' own.
const mono = () =>
  /** @type {string | undefined} */ (settings().font_family) ??
  "JetBrains Mono";

// What the app's storage holds under `key`, or null for none and for a mod the app gives
// no storage, as the panel reads it.
const stored = (/** @type {string} */ key) => {
  try {
    return localStorage.getItem(key);
  } catch {
    return null;
  }
};

// A value the engineer can select with the mouse, by dragging, or a word with a double
// click and a line with a triple, and copy with Ctrl+C or Cmd+C. The app's `TextView`
// does it, so the value goes in as Markdown that renders as itself. It takes no colour
// from the element around it, so it's given its own.
const selectable = (
  /** @type {string} */ id,
  /** @type {string} */ text,
  /** @type {Color} */ colour,
) =>
  TextView.markdown(id, plainMarkdown(text))
    .selectable(true)
    .text_color(colour);

// How wide a terminal's address is drawn in a news row, at the app's text size, 13, and in
// the watcher's line, at 12.5, as the panel draws it.
const ADDRESS = addressWidth(13);
const WATCHER_ADDRESS = addressWidth(12.5);

// An address in its column. It never wraps: one wider than the column is cut at its edge.
const addressCell = (/** @type {number} */ width) =>
  div().w(width).flex_none().whitespace_nowrap().overflow_hidden();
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
    // `State`: whether its tree is open in the list, the tree heelr last gave, the folders
    // the engineer opened, the file they picked, and that file as the dialog shows it.
    this.rawOpen = false;
    /** @type {import("../types/heelr").StateFiles | null} */
    this.tree = null;
    /** @type {Set<string>} */
    this.folders = new Set();
    /** @type {string | null} */
    this.picked = null;
    /** @type {ReturnType<typeof fileView> | null} */
    this.opened = null;
    // The records of a log the engineer opened, by key.
    /** @type {Set<string>} */
    this.records = new Set();
    // Why heelr couldn't list the tree, which shows in the list under it, and why it couldn't
    // print the picked file, which shows on the right. Each call sets its own, so a tree
    // that lists clears no file's error.
    /** @type {string | null} */
    this.treeError = null;
    /** @type {string | null} */
    this.fileError = null;
    this.treeAsking = false;
    // The list's width, which a drag on the divider changes and the app's storage keeps,
    // and the drag while one is under way.
    /** @type {number} */
    this.width = listWidth(stored(WIDTH_KEY));
    /** @type {{ start: number, from: number } | null} */
    this.drag = null;
    // The search: its box, the text heelr was last asked to find, what it found or why it
    // couldn't, and whether a search runs. Each change counts, so only the last change of
    // a pause searches.
    /** @type {InputState} */
    this.search = InputState.new({ placeholder: "Search" });
    /** @type {string | null} */
    this.searchAsked = null;
    /** @type {import("../types/heelr").StateSearch | null} */
    this.found = null;
    /** @type {string | null} */
    this.searchError = null;
    /** @type {boolean} */
    this.searching = false;
    /** @type {number} */
    this.typed = 0;
    // Whether the engineer went from the matches to a section, which shows until the text
    // changes or they go back.
    this.leftMatches = false;
    this.search.on("change", (_event, cx) => {
      this.leftMatches = false;
      // Any change asks again, even for the text the last search asked for, so a search
      // that failed can be tried again and the files' matches come fresh.
      this.searchAsked = null;
      const typed = ++this.typed;
      cx.timer.after(SEARCH_PAUSE_MS, (cx) => {
        if (typed === this.typed) this.searchNow(cx);
      });
      cx.notify();
    });
    // Where the shown section scrolls to at the next render, counted among what it draws,
    // and the key of what a match opened, which is drawn marked.
    /** @type {ScrollHandle} */
    this.scroll = ScrollHandle.new();
    /** @type {number | null} */
    this.scrollTo = null;
    /** @type {string | null} */
    this.hit = null;
    // The picked file's text as heelr printed it, for its copy button, and whether the
    // button was just pressed, so it shows a tick.
    /** @type {string} */
    this.openedText = "";
    /** @type {boolean} */
    this.copied = false;
    // The same for the state folder's path in the header, which has a tick of its own.
    /** @type {boolean} */
    this.copiedRoot = false;
    // What takes each tick away again.
    /** @type {import("gpui-kit").Task | null} */
    this.copyTimer = null;
    /** @type {import("gpui-kit").Task | null} */
    this.rootTimer = null;
    // Whether a file's long lines wrap, which the control beside the copy button changes
    // and the app's storage keeps, as it keeps the list's width.
    /** @type {boolean} */
    this.wrap = wrapStored(stored(WRAP_KEY));
    // Whether a page shows its HTML instead of rendered. Each file opens rendered, unless
    // a search match opened it at a line.
    /** @type {boolean} */
    this.source = false;
    // A file's match the dialog waits to show until heelr prints the file.
    /** @type {{ path: string, match: Match, nth: number } | null} */
    this.pendingFile = null;
    // Esc reaches the dialog once it has the keyboard, as the app's Settings takes it.
    /** @type {ReturnType<Context["focus_handle"]>} */
    this.handle = cx.focus_handle();
    this.handle.focus();
    this.ask(cx);
    cx.timer.every(REFRESH_MS, (cx) => {
      this.ask(cx);
      if (this.rawOpen) this.askTree(cx);
    });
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
   * Asks heelr for the files in the space's state folder, for the tree under `State`.
   * @param {Context} cx
   */
  askTree(cx) {
    const space = this.space;
    if (!space || this.treeAsking) return;
    this.treeAsking = true;
    cx.spawn(async (cx) => {
      const ran = await this.heelr(rawArgs(space, null));
      /** @type {ReturnType<typeof parseFiles>} */
      const parsed =
        ran.ok === true
          ? parseFiles(ran.stdout)
          : { ok: false, error: ran.error };
      this.treeAsking = false;
      if (parsed.ok === true) this.tree = parsed.files;
      this.treeError = parsed.ok === false ? parsed.error : null;
      cx.notify();
    });
  }

  /**
   * Asks heelr for the file at `path` in the space's state folder, and works out once how
   * to show it, so a render only draws it.
   * @param {Context} cx
   * @param {string} path
   */
  askFile(cx, path) {
    const space = this.space;
    if (!space) return;
    if (this.pendingFile?.path !== path) this.pendingFile = null;
    this.picked = path;
    this.opened = null;
    this.source = sourceOnOpen(this.pendingFile?.match);
    this.records = new Set();
    this.fileError = null;
    cx.spawn(async (cx) => {
      const ran = await this.heelr(rawArgs(space, path));
      /** @type {ReturnType<typeof parseFile>} */
      const parsed =
        ran.ok === true
          ? parseFile(ran.stdout)
          : { ok: false, error: ran.error };
      // The engineer picked another file while this one was asked for.
      if (this.picked !== path) return;
      this.opened = parsed.ok === true ? fileView(parsed.file) : null;
      this.openedText = parsed.ok === true ? parsed.file.text : "";
      this.fileError = parsed.ok === false ? parsed.error : null;
      // A match opened this file: scroll to what it found, after the note, and mark it.
      const pending = this.pendingFile;
      this.pendingFile = null;
      if (pending?.path === path && this.opened) {
        const target = fileTarget(
          this.opened,
          pending.match,
          pending.nth,
          this.searchAsked ?? "",
        );
        if (target.key) this.records = toggled(this.records, target.key);
        // The bar with the note and the copy button comes before the file.
        const lead = this.opened.note || this.opened.kind !== "binary" ? 1 : 0;
        this.scrollTo = lead + target.index;
        this.hit =
          typeof pending.match.line === "number" ? `raw-${target.index}` : null;
      }
      cx.notify();
    });
    cx.notify();
  }

  /**
   * Asks heelr to find the search box's text in the state folder, unless a search runs or
   * the last one asked for the same text. When one ends, the text might have changed while
   * it ran, so it asks again.
   * @param {Context} cx
   */
  searchNow(cx) {
    const space = this.space;
    const text = this.search.value();
    if (!space || !searchDue(text, this.searchAsked, this.searching)) return;
    const asked = text.trim();
    this.searching = true;
    this.searchAsked = asked;
    cx.spawn(async (cx) => {
      const ran = await this.heelr(searchArgs(space, asked));
      /** @type {ReturnType<typeof parseSearch>} */
      const parsed =
        ran.ok === true
          ? parseSearch(ran.stdout)
          : { ok: false, error: ran.error };
      this.searching = false;
      this.found = parsed.ok === true ? parsed.found : null;
      this.searchError = parsed.ok === false ? parsed.error : null;
      cx.notify();
      this.searchNow(cx);
    });
  }

  /**
   * Opens what a match found: its section, scrolled to it and marked. A file opens under
   * `State`, with the folders above it open, and scrolls once heelr has printed it.
   * @param {Context} cx
   * @param {Match} match
   */
  openMatch(cx, match) {
    this.leftMatches = true;
    this.section = match.section;
    this.hit = null;
    if (match.section !== "raw") {
      this.scrollTo = match.item;
      this.hit = `${match.section}-${match.item}`;
      cx.notify();
      return;
    }
    const path = match.path ?? "";
    const parts = path.split("/");
    const open = new Set(this.folders);
    for (let at = 1; at < parts.length; at++)
      open.add(parts.slice(0, at).join("/"));
    if (match.kind === "folder") open.add(path);
    this.folders = open;
    if (!this.rawOpen) {
      this.rawOpen = true;
      this.askTree(cx);
    }
    if (match.kind === "folder") {
      cx.notify();
      return;
    }
    // Which of the file's line matches this is, for a file whose lines the dialog draws
    // otherwise than heelr read them.
    const nth = (this.found?.matches ?? [])
      .map((one, at) => ({ one, key: `file-${at}` }))
      .filter(({ one }) => one.path === path && typeof one.line === "number")
      .findIndex(({ key }) => key === match.key);
    this.pendingFile = { path, match, nth: Math.max(0, nth) };
    this.askFile(cx, path);
  }

  /**
   * The rows under `State` in the list: the state folder's tree, folders first, each folder
   * opening on a click, and each file showing on the right on a click.
   * @param {Theme} t
   */
  treeList(t) {
    if (!this.rawOpen) return [];
    const failed = this.treeError
      ? [
          div()
            .pl(36)
            .pr(8)
            .py(4)
            .text_size(12)
            .text_color(t.blocked)
            .child(this.treeError),
        ]
      : [];
    if (!this.tree && failed.length > 0) return failed;
    return [...this.treeRowsShown(t), ...failed];
  }

  /**
   * The tree's rows under `State`, or a line that stands in for them.
   * @param {Theme} t
   */
  treeRowsShown(t) {
    if (!this.tree)
      return [
        div()
          .pl(36)
          .py(4)
          .text_size(12.5)
          .text_color(t.dim)
          .child("Asking heelr"),
      ];
    const rows = treeRows(this.tree.entries, this.folders);
    if (rows.length === 0)
      return [
        div()
          .pl(36)
          .py(4)
          .text_size(12.5)
          .text_color(t.dim)
          .child("The folder is empty"),
      ];
    return rows.map((row) => {
      const folder = row.kind === "folder";
      const on = !folder && row.path === this.picked && this.section === "raw";
      return h_flex()
        .id(`raw-${row.path}`)
        .pl(22 + row.depth * 12)
        .pr(8)
        .py(4)
        .gap(6)
        .items_center()
        .rounded(6)
        .cursor_pointer()
        .text_size(12.5)
        .bg(on ? t.raised : CLEAR)
        .text_color(on ? t.foreground : t.muted)
        .hover((el) => el.bg(t.hover))
        .tooltip(row.path)
        .on_click((_event, cx) => {
          if (folder) {
            this.folders = toggled(this.folders, row.path);
            cx.notify();
          } else {
            this.section = "raw";
            this.leftMatches = true;
            this.hit = null;
            this.askFile(cx, row.path);
          }
        })
        .child(
          div()
            .w(10)
            .flex_none()
            .text_color(t.dim)
            .child(folder ? (row.open ? "▾" : "▸") : ""),
        )
        .child(
          div()
            .flex_1()
            .min_w(0)
            .truncate()
            .child(row.kind === "link" ? `${row.name} (link)` : row.name),
        );
    });
  }

  /**
   * The State section: the file the engineer picked under `State`, drawn by its kind.
   * @param {Theme} t
   */
  raw(t) {
    if (this.picked === null)
      return [
        div()
          .text_color(t.dim)
          .child("Pick a file under State, in the list, to see it here."),
      ];
    const view = this.opened;
    if (!view)
      return this.fileError
        ? []
        : [div().text_color(t.dim).child("Asking heelr")];
    // A bar above the file: what heelr cut, and a button that copies the file's text, as
    // heelr printed it. A JSON file copies as it's shown, indented.
    const copy =
      view.kind === "binary"
        ? []
        : [
            h_flex()
              .id("raw-copy")
              .flex_none()
              .gap(6)
              .px(6)
              .py(3)
              .items_center()
              .rounded(6)
              .cursor_pointer()
              .text_size(12)
              .text_color(this.copied ? t.accent : t.muted)
              .hover((el) => el.bg(t.hover).text_color(t.foreground))
              .tooltip(
                pageShown(view.kind, this.source)
                  ? "Copy the page's HTML"
                  : "Copy the file's text as it's shown",
              )
              .on_click((_event, cx) => {
                cx.write_to_clipboard(
                  "copy" in view && typeof view.copy === "string"
                    ? view.copy
                    : this.openedText,
                );
                this.copied = true;
                // A second press starts the tick's time again.
                this.copyTimer?.cancel();
                this.copyTimer = cx.timer.after(1500, (cx) => {
                  this.copied = false;
                  cx.notify();
                });
                cx.notify();
              })
              .child(
                svg(
                  this.copied
                    ? "mods/heelr-debug/check.svg"
                    : "mods/heelr-debug/copy.svg",
                ).size(13),
              )
              .child(this.copied ? "Copied" : "Copy"),
          ];
    // Beside it, a control that turns wrapping off and on, for a file drawn a line at a
    // time. It's ticked while lines wrap.
    const wrap = this.wrap;
    const wrapping = wrapActs(view.kind, this.source)
      ? [
          this.tickControl(t, "raw-wrap", wrapControl(wrap), (cx) => {
            this.wrap = !this.wrap;
            try {
              localStorage.setItem(WRAP_KEY, wrapKept(this.wrap));
            } catch {
              // The dialog keeps it until it closes.
            }
            cx.notify();
          }),
        ]
      : [];
    // Left of it, for a page, a control that shows its HTML or the page rendered.
    const sourcing = sourceActs(view.kind)
      ? [
          this.tickControl(
            t,
            "raw-source",
            sourceControl(this.source),
            (cx) => {
              this.source = !this.source;
              cx.notify();
            },
          ),
        ]
      : [];
    const note =
      view.note || copy.length > 0
        ? [
            h_flex()
              .w_full()
              .px(2)
              .pb(6)
              .gap(8)
              .items_center()
              .child(
                div()
                  .flex_1()
                  .min_w(0)
                  .text_size(12)
                  .text_color(t.muted)
                  .child(view.note ?? ""),
              )
              .children(sourcing)
              .children(wrapping)
              .children(copy),
          ]
        : [];
    // What a match opened is marked.
    const marks = (/** @type {number} */ at) =>
      this.hit === `raw-${at}` ? t.raised : CLEAR;
    const block = (/** @type {string} */ id, /** @type {string} */ text) =>
      div()
        .id(id)
        .w_full()
        .px(12)
        .py(10)
        .rounded(8)
        .border_1()
        .border_color(t.border)
        .bg(t.surface)
        .font_family(mono())
        .text_size(12)
        .whitespace_normal()
        .child(selectable(`${id}-text`, text, t.foreground));
    // A page is drawn with the app's `TextView.html`, which draws no styles, runs no
    // scripts, and loads no image without a network grant, which this mod doesn't have.
    // A link opens in the system browser on a click, and only an http or https one.
    if (pageShown(view.kind, this.source)) {
      return [
        ...note,
        TextView.html(`raw-${view.path}`, this.openedText).selectable(true),
      ];
    }
    if (view.kind === "markdown" && "body" in view) {
      return [
        ...note,
        ...(view.front === null ? [] : [block("raw-front", view.front).mb(6)]),
        TextView.markdown(`raw-${view.path}`, view.body).selectable(true),
      ];
    }
    if (view.kind === "jsonl" && "records" in view) {
      const shown = view.records ?? [];
      if (shown.length === 0)
        return [
          ...note,
          div().text_color(t.dim).child("The log has no records"),
        ];
      return [
        ...note,
        ...shown.map((record, at) =>
          this.recordRow(t, record)
            .mb(6)
            .border_color(this.hit === `raw-${at}` ? t.accent : t.border),
        ),
      ];
    }
    if (view.kind === "json" && "lines" in view) {
      // Each line is a child of the scrolled area, so a match can scroll to it. A wrapped
      // line is its indent, then a box its pieces wrap in, so each line it wraps onto
      // starts under the line's own indent. A piece wider than the box wraps inside itself.
      if (wrap)
        return [
          ...note,
          ...(view.wrapped ?? []).map((line, at) =>
            h_flex()
              .id(`raw-json-${at}`)
              .w_full()
              .items_start()
              .font_family(mono())
              .text_size(12)
              .bg(marks(at))
              .children(
                line.indent
                  ? [div().flex_none().whitespace_nowrap().child(line.indent)]
                  : [],
              )
              .child(
                h_flex()
                  .flex_1()
                  .min_w(0)
                  .flex_wrap()
                  .whitespace_normal()
                  .children(
                    line.pieces.map((one) =>
                      div()
                        .min_w(0)
                        .max_w_full()
                        .text_color(t[INK[one.kind]])
                        .child(one.text),
                    ),
                  ),
              ),
          ),
        ];
      // An unwrapped line is as wide as its text, so the area scrolls sideways to its end.
      return [
        ...note,
        ...(view.lines ?? []).map((runs, at) =>
          h_flex()
            .id(`raw-json-${at}`)
            .self_start()
            .min_w_full()
            .whitespace_nowrap()
            .font_family(mono())
            .text_size(12)
            .bg(marks(at))
            .children(
              runs.map((one) =>
                div().flex_none().text_color(t[INK[one.kind]]).child(one.text),
              ),
            ),
        ),
      ];
    }
    if (view.kind === "binary") return note;
    // Each line is a child of the scrolled area, so a match can scroll to it.
    const rows = "rows" in view ? (view.rows ?? []) : [];
    return [
      ...note,
      ...rows.map((line, at) => {
        const row = div()
          .id(`raw-line-${at}`)
          .px(12)
          .bg(this.hit === `raw-${at}` ? t.raised : t.surface)
          .font_family(mono())
          .text_size(12)
          .child(line === "" ? " " : line);
        // An unwrapped row is as wide as its text, and no narrower than the area.
        return wrap
          ? row.w_full().whitespace_normal()
          : row.self_start().min_w_full().whitespace_nowrap();
      }),
    ];
  }

  /**
   * A control above a file that's ticked while its setting is on, such as `Wrap lines`.
   * @param {Theme} t
   * @param {string} id
   * @param {{ label: string, ticked: boolean, tooltip: string }} control
   * @param {(cx: Context) => void} click
   */
  tickControl(t, id, control, click) {
    return h_flex()
      .id(id)
      .flex_none()
      .gap(6)
      .px(6)
      .py(3)
      .items_center()
      .rounded(6)
      .cursor_pointer()
      .text_size(12)
      .text_color(t.muted)
      .hover((el) => el.bg(t.hover).text_color(t.foreground))
      .tooltip(control.tooltip)
      .on_click((_event, cx) => click(cx))
      .child(
        div()
          .size(13)
          .flex_none()
          .flex()
          .items_center()
          .justify_center()
          .rounded(3)
          .border_1()
          .border_color(t.border)
          .children(
            control.ticked ? [svg("mods/heelr-debug/check.svg").size(11)] : [],
          ),
      )
      .child(control.label);
  }

  /**
   * One record of a log: its time and kind as its lead, and its fields under it once the
   * engineer opens it. A line that isn't a record shows its text, marked.
   * @param {Theme} t
   * @param {ReturnType<typeof import("./logic.js").records>[number]} record
   */
  recordRow(t, record) {
    if (record.bad)
      return v_flex()
        .id(record.key)
        .gap(2)
        .text_size(12)
        .child(div().text_color(t.blocked).child("Not a JSON record"))
        .child(
          div()
            .font_family(mono())
            .text_color(t.muted)
            .child(selectable(`${record.key}-text`, record.text, t.muted)),
        );
    const open = this.records.has(record.key);
    return v_flex()
      .id(record.key)
      .w_full()
      .rounded(8)
      .border_1()
      .border_color(t.border)
      .bg(open ? t.surface : CLEAR)
      .child(
        h_flex()
          .id(`${record.key}-lead`)
          // The outline doesn't clip its corners, so the lead fits inside its curve.
          .rounded_t(7)
          .when(!open, (el) => el.rounded_b(7))
          .px(10)
          .py(5)
          .gap(10)
          .items_center()
          .cursor_pointer()
          .text_size(12.5)
          .hover((el) => el.bg(t.hover))
          .on_click((_event, cx) => {
            this.records = toggled(this.records, record.key);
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
              .flex_none()
              .font_family(mono())
              .text_color(t.dim)
              .child(record.time || "no time"),
          )
          .child(div().flex_none().font_semibold().child(record.kind))
          .child(
            div()
              .flex_1()
              .min_w(0)
              .truncate()
              .text_color(t.muted)
              .child(record.text),
          ),
      )
      .children(
        open
          ? record.fields.map((field) =>
              h_flex()
                .px(30)
                .py(3)
                .gap(12)
                .items_start()
                .text_size(12)
                .border_t(1)
                .border_color(t.border)
                .child(
                  div().w(90).flex_none().text_color(t.muted).child(field.name),
                )
                .child(
                  div()
                    .flex_1()
                    .min_w(0)
                    .font_family(mono())
                    .child(
                      selectable(
                        `${record.key}-${field.name}`,
                        field.value,
                        t.foreground,
                      ),
                    ),
                ),
            )
          : [],
      );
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
    const show = (/** @type {string} */ address) => () => {
      closeOverlay(props()?.overlay);
      const command = showTerminal(address, panes(), this.machine);
      run(command.name, command.args);
    };
    // Only the address acts, so a drag that selects the row's text closes nothing.
    return news.rows.map((row, index) =>
      h_flex()
        .id(`news-${index}`)
        .rounded(6)
        .bg(this.hit === `news-${index}` ? t.raised : CLEAR)
        .gap(8)
        .items_start()
        .child(
          row.live
            ? addressCell(ADDRESS)
                .id(`news-${index}-show`)
                .text_color(t.accent)
                .cursor_pointer()
                .hover((el) => el.underline())
                .tooltip(`Show terminal ${row.address}`)
                .on_click(show(row.address))
                .child(row.address)
            : addressCell(ADDRESS).text_color(t.dim).child(row.address),
        )
        .child(
          v_flex()
            .flex_1()
            .min_w(0)
            .child(
              h_flex()
                .gap(8)
                .child(
                  div()
                    .min_w(0)
                    .child(
                      selectable(`news-${index}-who`, row.who, t.foreground),
                    ),
                )
                .child(
                  div().flex_none().text_color(t[row.colour]).child(row.label),
                )
                .child(div().flex_1())
                .child(div().flex_none().text_color(t.dim).child(row.age)),
            )
            .children(
              row.detail
                ? [
                    div()
                      .text_color(t.muted)
                      .child(
                        selectable(`news-${index}-detail`, row.detail, t.muted),
                      ),
                  ]
                : [],
            ),
        ),
    );
  }

  /**
   * The Logs section: the watcher, then what it wrote, as the panel's `Logs` row showed it.
   * @param {Theme} t
   * @param {number} now
   */
  logs(t, now) {
    if (!this.report) return [];
    const logs = logSection(this.report, now);
    const watcher = watcherHead(this.state, now);
    // The watcher's line heads the section, and stands in place while heelr's first
    // state is asked for, so a match's place in the section stays the same.
    const head = h_flex()
      .id("log-watcher")
      // A narrow dialog, as at a high zoom, puts the label under the address.
      .flex_wrap()
      .px(10)
      .py(6)
      .mb(4)
      .gap(8)
      .items_center()
      .rounded(8)
      .border_1()
      .border_color(t.border)
      .bg(t.surface)
      .text_size(12.5)
      .child(
        addressCell(WATCHER_ADDRESS)
          .text_color(t.dim)
          .child(watcher?.address ?? ""),
      )
      .child(
        div()
          .max_w_full()
          .font_semibold()
          .text_color(watcher?.live ? t.foreground : t.blocked)
          .child(watcher?.label ?? "Watcher"),
      )
      .child(
        div()
          .flex_1()
          .min_w(0)
          .truncate()
          .text_color(t.muted)
          .child(watcher?.since ?? "Asking heelr"),
      );
    // What the dialog's own `heelr status` did about a watcher that had ended or stopped
    // answering is under the head, as the panel shows its own. A start that failed is a
    // warning, and shows until a start works.
    const note = watcherNote(this.report);
    const noted = note
      ? [
          div()
            .id("log-revived")
            .px(10)
            .mb(4)
            .text_size(12.5)
            .text_color(note.failed ? t.blocked : t.muted)
            .child(note.line),
        ]
      : [];
    if (logs.note)
      return [head, ...noted, div().text_color(t.dim).child(logs.note)];
    return [
      head,
      ...noted,
      ...logs.rows.map((row, index) =>
        v_flex()
          .id(`log-${index}`)
          .rounded(6)
          .bg(this.hit === `logs-${index + 1}` ? t.raised : CLEAR)
          .text_size(12)
          .text_color(t.muted)
          .child(
            h_flex()
              .gap(8)
              .items_start()
              .child(
                div()
                  .flex_1()
                  .min_w(0)
                  .child(
                    selectable(
                      `log-${index}-text`,
                      row.lines.join("\n"),
                      t.muted,
                    ),
                  ),
              )
              .child(div().flex_none().text_color(t.dim).child(row.age)),
          ),
      ),
    ];
  }

  /**
   * The State section: a card for each group, with a row for each thing in it.
   * @param {Theme} t
   * @param {number} now
   */
  stateCards(t, now) {
    if (!this.state) return [];
    return stateGroups(this.state, this.report, now).map((group, at) =>
      v_flex()
        .id(`state-${group.id}`)
        .gap(6)
        .rounded(12)
        .p(this.hit === `state-${at}` ? 4 : 0)
        .bg(this.hit === `state-${at}` ? t.raised : CLEAR)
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
                      .child(
                        selectable(
                          `overview-${group.id}-${index}`,
                          line.value,
                          t.foreground,
                        ),
                      ),
                  );
                return index === 0
                  ? row
                  : row.border_t(1).border_color(t.border);
              }),
            ),
        ),
    );
  }

  /**
   * What a search found, by group: Overview, State, News, and Logs, each with how many it
   * found, and each match with the text it found marked. A click opens the match.
   * @param {Theme} t
   * @param {number} now
   */
  matches(t, now) {
    const query = this.search.value();
    const groups = searchGroups(
      query,
      this.report,
      this.state,
      this.found,
      now,
    );
    // An error is for the text heelr was asked to find, which the box might no longer hold.
    const failed =
      this.searchError && this.searchAsked === query.trim()
        ? this.searchError
        : null;
    /** @param {string} text */
    const runs = (text) =>
      marked(text, query).map((run) =>
        run.hit
          ? div()
              .min_w(0)
              .max_w_full()
              .rounded(3)
              .bg(t.raised)
              .text_color(t.accent)
              .font_semibold()
              .child(run.text)
          : div().min_w(0).max_w_full().child(run.text),
      );
    return groups.map((group) =>
      v_flex()
        .id(`found-${group.id}`)
        .gap(4)
        .pb(12)
        .child(
          h_flex()
            .px(2)
            .gap(8)
            .child(
              div()
                .text_size(13)
                .font_semibold()
                .text_color(t.foreground)
                .child(group.title),
            )
            .child(div().text_size(12).text_color(t.dim).child(group.count)),
        )
        .children(
          group.id === "files" && failed
            ? [div().px(2).text_size(12).text_color(t.blocked).child(failed)]
            : group.note
              ? [
                  div()
                    .px(2)
                    .text_size(12)
                    .text_color(t.muted)
                    .child(group.note),
                ]
              : [],
        )
        .children(
          group.matches.length === 0 && !(group.id === "files" && group.note)
            ? [div().px(2).text_size(12).text_color(t.dim).child("No matches")]
            : [],
        )
        .children(
          group.matches.map((match) =>
            h_flex()
              .id(match.key)
              .px(8)
              .py(4)
              .gap(8)
              .items_start()
              .rounded(6)
              .cursor_pointer()
              .text_size(12.5)
              .hover((el) => el.bg(t.hover))
              .on_click((_event, cx) => this.openMatch(cx, match))
              .children(
                match.path
                  ? [
                      div()
                        .flex_none()
                        .max_w("40%")
                        .truncate()
                        .font_family(mono())
                        .text_color(t.dim)
                        .child(
                          typeof match.line === "number"
                            ? `${match.path}:${match.line}`
                            : match.path,
                        ),
                    ]
                  : [],
              )
              .child(
                h_flex()
                  .flex_1()
                  .min_w(0)
                  .flex_wrap()
                  .whitespace_normal()
                  .text_color(t.muted)
                  .children(runs(match.text)),
              ),
          ),
        ),
    );
  }

  /**
   * Ends a drag of the divider, and keeps the width it left.
   */
  endDrag() {
    if (!this.drag) return;
    this.drag = null;
    try {
      localStorage.setItem(WIDTH_KEY, String(this.width));
    } catch {
      // The dialog keeps the width until it closes.
    }
  }

  /** @param {Context} _cx */
  render(_cx) {
    const t = colours();
    const zoom = /** @type {number | undefined} */ (settings().zoom) || 1;
    // `herdr-app check` draws a mod with no window to measure.
    const size = dialogSize(globalThis.window?.viewport_size?.(), zoom);
    const compact = size.compact;
    const section = current(this.section);
    const now = Date.now();
    const query = this.search.value().trim();
    const searching = query !== "" && !this.leftMatches;

    /** @param {typeof import("./logic.js").SECTIONS[number]} one */
    const item = (one) => {
      const on = !searching && one.id === section.id;
      return h_flex()
        .id(`section-${one.id}`)
        .min_w(0)
        .gap(10)
        .px(10)
        .py(7)
        .items_center()
        .rounded(7)
        .cursor_pointer()
        .bg(on ? t.raised : CLEAR)
        .hover((el) => el.bg(t.hover))
        .on_click((_event, cx) => {
          // `State` opens its tree in the list on a click, and a second click closes it.
          if (one.id === "raw") {
            this.rawOpen = !(this.rawOpen && this.section === "raw");
            if (this.rawOpen) this.askTree(cx);
          }
          this.section = one.id;
          this.leftMatches = true;
          this.hit = null;
          cx.notify();
        })
        .child(
          svg(one.icon)
            .flex_none()
            .size(15)
            .text_color(on ? t.accent : t.dim),
        )
        .child(
          div()
            .flex_1()
            .min_w(0)
            .truncate()
            .text_size(13.5)
            .text_color(on ? t.foreground : t.muted)
            .child(one.title),
        );
    };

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
      .child(
        div()
          .mb(8)
          .h(30)
          .px(8)
          .flex()
          .items_center()
          .rounded(6)
          .border_1()
          .border_color(t.border)
          .cursor_text()
          .child(
            Input.new(this.search)
              .h_full()
              .text_size(12.5)
              .text_color(t.foreground),
          ),
      )
      .children(
        listRows().flatMap((row) =>
          "section" in row ? [item(row.section)] : this.treeList(t),
        ),
      );

    const where = this.name
      ? `${this.name}${this.machine ? ` on ${this.machine}` : ""}`
      : "No space";
    const raw = !searching && section.id === "raw";
    const shown = searching
      ? this.matches(t, now)
      : section.id === "news"
        ? this.news(t, now)
        : section.id === "logs"
          ? this.logs(t, now)
          : raw
            ? this.raw(t)
            : this.stateCards(t, now);
    const waiting =
      searching || raw || this.report || this.state || this.error
        ? []
        : [div().text_size(13).text_color(t.dim).child("Asking heelr")];
    const error = searching ? null : raw ? this.fileError : this.error;
    // A way back to the matches, once a match or a section took the engineer from them.
    const back =
      query !== "" && this.leftMatches
        ? [
            div()
              .id("back-to-matches")
              .px(2)
              .pb(8)
              .text_size(12)
              .text_color(t.accent)
              .cursor_pointer()
              .on_click((_event, cx) => {
                this.leftMatches = false;
                this.hit = null;
                cx.notify();
              })
              .child(`Back to the matches for "${query}"`),
          ]
        : [];
    const path = rootCopy(raw, this.tree, this.copiedRoot);
    const head = v_flex()
      .px(2)
      .gap(2)
      .pb(raw ? 6 : section.id === "state" && !searching ? 16 : 8)
      .child(
        div()
          .text_size(13)
          .font_semibold()
          .text_color(t.foreground)
          .child(
            searching
              ? `Matches for "${query}"`
              : raw && this.picked
                ? this.picked
                : section.title,
          ),
      )
      .child(
        h_flex()
          .w_full()
          .gap(4)
          .items_start()
          .text_size(12)
          .text_color(t.muted)
          .child(
            div()
              .min_w(0)
              .whitespace_normal()
              .child(path?.text ?? where),
          )
          .children(
            path
              ? [
                  h_flex()
                    .id("root-copy")
                    .flex_none()
                    .p(2)
                    .rounded(4)
                    .cursor_pointer()
                    .text_color(this.copiedRoot ? t.accent : t.muted)
                    .hover((el) => el.bg(t.hover).text_color(t.foreground))
                    .tooltip(path.says)
                    .accessibility_label(path.says)
                    .on_click((_event, cx) => {
                      cx.write_to_clipboard(path.text);
                      this.copiedRoot = true;
                      this.rootTimer?.cancel();
                      this.rootTimer = cx.timer.after(1500, (cx) => {
                        this.copiedRoot = false;
                        cx.notify();
                      });
                      cx.notify();
                    })
                    .child(svg(path.icon).size(13)),
                ]
              : [],
          ),
      );
    // What the section draws is each a child of the scrolled area, so a match can scroll
    // to one. What comes before it counts.
    const lead = [head, ...back, ...waiting];
    if (this.scrollTo !== null && !searching) {
      this.scroll.scroll_to_item(lead.length + this.scrollTo);
      this.scrollTo = null;
    }
    const gap = searching || raw ? 0 : section.id === "state" ? 16 : 8;
    // A file whose lines don't wrap scrolls sideways too, to the end of its longest line.
    const sideways =
      raw &&
      !this.wrap &&
      this.opened !== null &&
      wrapActs(this.opened.kind, this.source);
    const body = v_flex().id("heelr-debug-body").size_full();
    const width = compact ? Math.min(this.width, 148) : this.width;

    return (
      h_flex()
        .id("heelr-debug")
        .track_focus(this.handle)
        // The app sizes the width, from `mod.json`. The height is the mod's, less the
        // dialog's border, a window pixel at the top and the bottom.
        .w_full()
        .h(size.height - 2 / zoom)
        .min_h(0)
        .items_start()
        .on_key_down((event, cx) => {
          // Ctrl+F, or Cmd+F on macOS, puts the keyboard in the search box.
          if (
            event.key === "f" &&
            (event.modifiers.control || event.modifiers.platform)
          ) {
            cx.stop_propagation();
            this.search.focus();
            return;
          }
          if (event.key !== "escape") return;
          cx.stop_propagation();
          // Esc clears the search first, and a second Esc closes the dialog.
          if (this.search.value() !== "") {
            this.search.set_value("");
            this.searchAsked = null;
            this.found = null;
            this.searchError = null;
            this.leftMatches = false;
            this.hit = null;
            cx.notify();
            return;
          }
          closeOverlay(props()?.overlay);
        })
        // A drag of the divider goes on while the pointer moves with the button down, over
        // any part of the dialog.
        .on_mouse_move((event, cx) => {
          if (!this.drag) return;
          if (event.pressed_button !== "left") {
            this.endDrag();
            return;
          }
          this.width = dragWidth(
            this.drag.start,
            this.drag.from,
            event.position.x,
            zoom,
          );
          cx.notify();
        })
        .on_mouse_up("left", () => this.endDrag())
        .child(
          div()
            .id("heelr-debug-nav")
            .flex_none()
            .w(width)
            .h_full()
            .min_h(0)
            .overflow_y_scroll()
            .child(nav),
        )
        .child(
          // The divider: a line, with room either side of it to grab.
          div()
            .id("heelr-debug-divider")
            .flex_none()
            .w(7)
            .h_full()
            .flex()
            .justify_center()
            .cursor_col_resize()
            .hover((el) => el.bg(t.hover))
            .on_mouse_down("left", (event, cx) => {
              this.drag = { start: this.width, from: event.position.x };
              cx.stop_propagation();
            })
            .child(
              div()
                .w(1)
                .h_full()
                .bg(this.drag ? t.accent : t.border),
            ),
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
              (sideways ? body.overflow_scroll() : body.overflow_y_scroll())
                .track_scroll(this.scroll)
                .px(compact ? 14 : 28)
                .py(compact ? 16 : 22)
                .gap(gap)
                .text_size(13)
                .text_color(t.foreground)
                .children(lead)
                .children(shown)
                // An error is a message, so it's at the foot.
                .children(
                  error
                    ? [
                        div()
                          .px(2)
                          .pt(8)
                          .text_size(13)
                          .text_color(t.blocked)
                          .child(error),
                      ]
                    : [],
                ),
            )
            .child(
              (sideways
                ? Scrollbar.new("heelr-debug-body")
                : Scrollbar.vertical("heelr-debug-body")
              )
                .mode("always")
                .absolute()
                .inset_0(),
            ),
        )
    );
  }
}
