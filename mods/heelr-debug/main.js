// The Heelr Debug dialog. It shows the shown space's news and what its watcher wrote, from
// `heelr status --json`, what its state holds, from `heelr state --json`, and under `Raw`
// each file of its state folder, from `heelr state --files` and `--file`. It's laid out as
// the Heelr Settings dialog is: the sections on the left, and the shown one on the right.
// Every decision is in logic.js; this file asks the CLI and builds elements.
import { View, div, svg } from "gpui-kit";
import { v_flex, h_flex, Scrollbar, TextView } from "gpui-base";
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
  fileView,
  logSection,
  newsSection,
  parseFile,
  parseFiles,
  parseReport,
  parseState,
  rawArgs,
  showTerminal,
  stateGroups,
  toggled,
  treeRows,
} from "./logic.js";

/** @typedef {import("gpui-kit").Context} Context */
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
    // `Raw`: whether its tree is open in the list, the tree heelr last gave, the folders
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
   * Asks heelr for the files in the space's state folder, for the tree under `Raw`.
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
    this.picked = path;
    this.opened = null;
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
      this.fileError = parsed.ok === false ? parsed.error : null;
      cx.notify();
    });
    cx.notify();
  }

  /**
   * The rows under `Raw` in the list: the state folder's tree, folders first, each folder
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
   * The tree's rows under `Raw`, or a line that stands in for them.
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
   * The Raw section: the file the engineer picked under `Raw`, drawn by its kind.
   * @param {Theme} t
   */
  raw(t) {
    if (this.picked === null)
      return [
        div()
          .text_color(t.dim)
          .child("Pick a file under Raw, in the list, to see it here."),
      ];
    const view = this.opened;
    if (!view)
      return this.fileError
        ? []
        : [div().text_color(t.dim).child("Asking heelr")];
    const note = view.note
      ? [div().px(2).text_size(12).text_color(t.muted).child(view.note)]
      : [];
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
        .child(text);
    if (view.kind === "markdown" && "body" in view) {
      return [
        ...note,
        ...(view.front === null ? [] : [block("raw-front", view.front)]),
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
      return [...note, ...shown.map((record) => this.recordRow(t, record))];
    }
    if (view.kind === "json" && "lines" in view) {
      return [
        ...note,
        v_flex()
          .id("raw-json")
          .w_full()
          .font_family(mono())
          .text_size(12)
          .children(
            (view.lines ?? []).map((runs) =>
              h_flex()
                .whitespace_nowrap()
                .children(
                  runs.map((one) =>
                    div().text_color(t[INK[one.kind]]).child(one.text),
                  ),
                ),
            ),
          ),
      ];
    }
    if (view.kind === "binary") return note;
    return [
      ...note,
      block("raw-text", "text" in view ? (view.text ?? "") : ""),
    ];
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
          div().font_family(mono()).text_color(t.muted).child(record.text),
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
                    .child(field.value),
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
              // `Raw` opens its tree in the list on a click, and a second click closes it.
              if (one.id === "raw") {
                this.rawOpen = !(this.rawOpen && this.section === "raw");
                if (this.rawOpen) this.askTree(cx);
              }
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
      )
      .children(this.treeList(t));

    const where = this.name
      ? `${this.name}${this.machine ? ` on ${this.machine}` : ""}`
      : "No space";
    const raw = section.id === "raw";
    const shown =
      section.id === "news"
        ? this.news(t, now)
        : section.id === "logs"
          ? this.logs(t, now)
          : raw
            ? this.raw(t)
            : this.stateCards(t, now);
    const waiting =
      raw || this.report || this.state || this.error
        ? []
        : [div().text_size(13).text_color(t.dim).child("Asking heelr")];
    const error = raw ? this.fileError : this.error;
    const content = v_flex()
      .w_full()
      .gap(section.id === "state" ? 16 : raw ? 6 : 8)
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
              .child(raw && this.picked ? this.picked : section.title),
          )
          .child(
            div()
              .text_size(12)
              .text_color(t.muted)
              .child(raw && this.tree ? this.tree.root : where),
          ),
      )
      .children(waiting)
      .children(shown)
      // An error is a message, so it's at the foot.
      .children(
        error
          ? [div().px(2).text_size(13).text_color(t.blocked).child(error)]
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
