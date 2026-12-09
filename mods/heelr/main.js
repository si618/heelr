// The Heelr panel. It shows what `heelr status --json` reports for the shown space: what
// waits on the engineer, the herd, and at its foot the latest news and what the watcher
// wrote.
// Every decision is in logic.js; this file asks the CLI and builds elements.
import { View, div, image, svg } from "gpui-kit";
import { v_flex, h_flex } from "gpui-base";
import {
  agents,
  exec,
  layout,
  panes,
  props,
  run,
  spaces,
  theme,
  window,
} from "herdr";
import {
  LINE_NODE,
  LOGS_KEY,
  NEWS_KEY,
  OPEN_SETTINGS,
  banner,
  beginCall,
  canClean,
  candidates,
  cleanArgs,
  cleanLine,
  DONE_KEY,
  doneMerged,
  doneRead,
  doneStored,
  doneTabs,
  endCall,
  headline,
  inboxRows,
  staleFor,
  lineCommand,
  logSection,
  newCalls,
  newsSection,
  nodeOf,
  onRail,
  parseCleaned,
  parseReport,
  rowIcon,
  rows,
  sectionOpen,
  sectionStored,
  shown,
  showCommand,
  showTerminal,
  statusColour,
  waitingLine,
} from "./logic.js";

/** @typedef {import("gpui-kit").Context} Context */

// How wide a terminal's address is drawn, the same in the inbox, the herd, and the news,
// so the three line up.
const ADDRESS = 32;
const REFRESH_MS = 5000;

// The app's typings give a theme's colours as plain strings, and an element takes only a
// string that starts with `#`. Every colour of a theme is one.
const colours = () =>
  /** @type {Record<string, import("gpui-kit").Color>} */ (theme());

// What the app's storage holds under `key`, or null for none and for a mod the app gives
// no storage.
const stored = (/** @type {string} */ key) => {
  try {
    return localStorage.getItem(key);
  } catch {
    return null;
  }
};

export default class Heelr extends View {
  /**
   * @param {unknown} _props
   * @param {Context} cx
   */
  init(_props, cx) {
    /** @type {import("../types/heelr").StatusReport | null} */
    this.report = null;
    /** @type {string | null} */
    this.error = null;
    /** @type {number | null} */
    this.elapsed = null;
    /** @type {string | null} */
    this.asked = null;
    // With no type of its own, a field set here reads as possibly undefined elsewhere.
    /** @type {ReturnType<typeof newCalls>} */
    this.calls = newCalls();
    // The program that last started the CLI, for each machine.
    /** @type {Record<string, string>} */
    this.program = {};
    // A clean-up the engineer asked for: what heelr found or removed, or why it couldn't.
    /** @type {{ space: string, line?: ReturnType<typeof cleanLine>, error?: string } | null} */
    this.cleaning = null;
    // Whether the engineer opened `Logs`, which the app's storage keeps for the next start.
    /** @type {boolean} */
    this.logs = sectionOpen(stored(LOGS_KEY));
    // Whether the engineer opened the news, which the app's storage keeps the same way.
    /** @type {boolean} */
    this.news = sectionOpen(stored(NEWS_KEY));
    // Each piece of `done` news the panel has acted on. The app's storage keeps it, so a
    // new copy of the panel doesn't close a review tab the engineer opened again.
    /** @type {Set<string>} */
    this.closedReviews = doneRead(stored(DONE_KEY));
    this.refresh(cx);
    // A hidden window asks nothing. The first tick after it shows again catches up.
    cx.timer.every(REFRESH_MS, (cx) => {
      if (shown(window())) this.refresh(cx);
    });
  }

  /** @param {Context} cx */
  refresh(cx) {
    const space = spaces().find((s) => s.active);
    if (!space) return;
    // Another space's report isn't this one's, so no click lands on its rows while
    // heelr is asked.
    if (staleFor(this.asked, space.id)) {
      this.report = null;
      this.error = null;
      cx.notify();
    }
    this.asked = space.id;
    // A call can take longer than the timer's interval. Wait for it instead of starting another.
    const ticket = beginCall(this.calls, space.id);
    if (ticket === null) return;
    cx.spawn(async (cx) => {
      const started = Date.now();
      const ran = await this.heelr(space, [
        "status",
        "--json",
        "--space",
        space.id,
      ]);
      // The engineer showed another space while this call ran, so a newer call owns the panel.
      if (!endCall(this.calls, ticket)) return;
      /** @type {ReturnType<typeof parseReport>} */
      const parsed =
        ran.ok === true
          ? parseReport(ran.stdout)
          : { ok: false, error: ran.error };
      this.report = parsed.ok === true ? parsed.report : null;
      this.error = parsed.ok === false ? parsed.error : null;
      this.elapsed = Date.now() - started;
      // The sidebar's copy leaves its line out of a space heelr has nothing in, by giving
      // its node no height. The copy still asks, so the line comes back when heelr starts
      // there. The panel's copy shows a line that something hid, which can't show itself.
      const node = nodeOf(layout(), LINE_NODE);
      const command =
        props()?.line === true
          ? lineCommand(this.report, this.error, node)
          : showCommand(node);
      if (command) run(command.name, command.args);
      // The panel's copy closes the review tab of a run that's done. The sidebar's copy
      // leaves it, so the two don't both close the same tab.
      if (this.report && props()?.line !== true) {
        const tabs = spaces().find((s) => s.id === space.id)?.tabs;
        // Another copy might have acted since, so what it stored counts too.
        this.closedReviews = doneMerged(this.closedReviews, stored(DONE_KEY));
        const { seen, close } = doneTabs(this.report, tabs, this.closedReviews);
        for (const key of seen) this.closedReviews.add(key);
        if (seen.length > 0) {
          try {
            localStorage.setItem(DONE_KEY, doneStored(this.closedReviews));
          } catch {
            // The panel still has it until the app closes.
          }
        }
        for (const command of close) run(command.name, command.args);
      }
      cx.notify();
    });
  }

  /**
   * Runs the CLI on the machine the space lives on, so no path crosses to this one.
   * @param {{ machine: string | null }} space
   * @param {string[]} args
   * @returns {Promise<{ ok: true, stdout: string } | { ok: false, error: string }>}
   */
  async heelr(space, args) {
    const machine = space.machine ?? "";
    let failure = null;
    for (const program of candidates(this.program[machine])) {
      try {
        const result = await exec(program, args, {
          on: space.machine,
          timeout: 10000,
        });
        this.program[machine] = program;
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
   * Asks heelr what a space still holds about runs that are over, or has it removed.
   * @param {Context} cx
   * @param {{ id: string, machine: string | null }} space
   * @param {boolean} remove
   */
  clean(cx, space, remove) {
    cx.spawn(async (cx) => {
      const ran = await this.heelr(space, cleanArgs(space.id, remove));
      /** @type {ReturnType<typeof parseCleaned>} */
      const parsed =
        ran.ok === true
          ? parseCleaned(ran.stdout)
          : { ok: false, error: ran.error };
      this.cleaning =
        parsed.ok === true
          ? { space: space.id, line: cleanLine(parsed.cleaned) }
          : { space: space.id, error: parsed.error };
      // What was removed is out of the status too, so the next render asks again.
      if (remove) this.asked = null;
      cx.notify();
    });
  }

  /** @param {Context} cx */
  render(cx) {
    const t = colours();
    const space = spaces().find((s) => s.active);
    // Herdr renders again when the shown space changes. Ask for the new space at once.
    if (space && space.id !== this.asked) this.refresh(cx);

    // A layout Heelr is docked into shows a second copy in the sidebar, as one line.
    if (props()?.line === true) {
      const line = waitingLine(this.report, this.error);
      // The rail has room for the icon alone, in the line's colour. A hover says the rest.
      const rail = onRail(layout());
      // The sidebar's own background shows through. A click hides or shows the panel.
      return h_flex()
        .id("heelr-line")
        .size_full()
        .px(rail ? 0 : 13)
        .items_center()
        .when(rail, (el) => el.justify_center())
        .overflow_hidden()
        .border_t(1)
        .border_color(t.border)
        .text_size(12)
        .text_color(t[line.colour])
        .cursor_pointer()
        .hover((el) => el.bg(t.hover))
        .tooltip(rail ? `${line.text}. ${line.hint}` : line.hint)
        .on_click(() => run("layout.toggle", { id: "heelr" }))
        .child(
          rail
            ? svg("mods/heelr/heelr.svg").size(14)
            : div().truncate().child(line.text),
        );
    }

    const where = space
      ? `${space.name}${space.machine ? ` on ${space.machine}` : ""}`
      : "No space";
    // A card, as the app's Files and Changes panels beside it are.
    const root = v_flex()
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
          .justify_between()
          .child(div().font_semibold().child("Heelr"))
          .child(
            div()
              .text_color(t.dim)
              .child(
                this.elapsed === null ? "" : `status in ${this.elapsed} ms`,
              ),
          ),
      )
      .child(div().text_color(t.muted).child(where));

    if (this.error)
      return root.child(div().text_color(t.blocked).child(this.error));
    if (!this.report)
      return root.child(div().text_color(t.dim).child("Asking heelr"));

    const report = this.report;
    const now = Date.now();
    // A click on a row shows its terminal: the focus goes to its pane, or a peek opens.
    const show = (/** @type {string} */ address) => () => {
      const command = showTerminal(address, panes(), space?.machine);
      run(command.name, command.args);
    };
    const shownPanes = panes();
    const shownAgents = agents();
    const heading = (/** @type {string} */ text) =>
      div().pt(6).font_semibold().text_color(t.muted).child(text);
    // What a row of the inbox or the news says: who and why on one line with how long
    // ago, and the detail in full under it, because a docked panel is narrow.
    const told = (
      /** @type {{ label: string, colour: string, who: string, age: string, detail: string }} */ row,
    ) =>
      v_flex()
        .flex_1()
        .min_w(0)
        .child(
          h_flex()
            .gap(8)
            .child(div().truncate().child(row.who))
            .child(div().flex_none().text_color(t[row.colour]).child(row.label))
            .child(div().flex_1())
            .child(div().flex_none().text_color(t.dim).child(row.age)),
        )
        .children(
          row.detail ? [div().text_color(t.muted).child(row.detail)] : [],
        );
    // A section at the foot opens or closes on a click, and the app's storage keeps it.
    const toggle =
      (/** @type {"logs" | "news"} */ field, /** @type {string} */ key) =>
      /** @param {unknown} _event @param {Context} cx */
      (_event, cx) => {
        this[field] = !this[field];
        try {
          localStorage.setItem(key, sectionStored(this[field]));
        } catch {
          // The panel still has it until the app closes.
        }
        cx.notify();
      };
    // A clean-up belongs to the space it was asked for.
    const cleaning =
      this.cleaning && this.cleaning.space === space?.id ? this.cleaning : null;
    const link = (
      /** @type {string} */ id,
      /** @type {string} */ text,
      /** @type {(cx: Context) => void} */ act,
    ) =>
      div()
        .id(id)
        .px(6)
        .rounded(4)
        .flex_none()
        .cursor_pointer()
        .text_color(t.accent)
        .hover((el) => el.bg(t.selected))
        // A render's context is stale once the render ends, so the click's own is used.
        .on_click((_event, cx) => {
          // A link on the news row would open or close the news as well.
          cx.stop_propagation();
          act(cx);
        })
        .child(text);
    const waiting = inboxRows(
      this.report,
      now,
      space?.id ?? this.report.space,
      space?.tabs,
    );
    const news = newsSection(this.report, this.news, now);

    const demo = banner(this.report);
    // The inbox and the herd scroll, so the news, `Logs`, and `Heelr Settings` stay at the
    // panel's foot. The body starts at the panel's height, whatever it holds, and the news
    // and `Logs` open below it at their content, at most 220 px. When the panel has no room
    // for all three, each gives up the same share of its height, so the body keeps the most
    // and none of them reaches 0 px while the rows fit. Nothing has a floor, so the rows
    // stay in.
    const body = v_flex()
      .id("heelr-body")
      .flex_grow(1)
      .flex_shrink(1)
      .flex_basis("100%")
      .min_h(0)
      .gap(6)
      .overflow_y_scroll();
    const content = (
      demo ? body.child(div().text_color(t.blocked).child(demo)) : body
    )
      .child(
        heading(
          waiting.length === 0
            ? "Nothing to do"
            : `Waiting on you: ${waiting.length}`,
        ),
      )
      .children(
        waiting.map((row) =>
          // A run with drafts and no terminal has no address, and nothing to show.
          (row.address === ""
            ? h_flex().id(`inbox-${row.key}`)
            : h_flex()
                .id(`inbox-${row.key}`)
                .cursor_pointer()
                .hover((el) => el.bg(t.hover))
                .on_click(show(row.address))
          )
            .gap(8)
            .items_start()
            .child(
              div().w(ADDRESS).flex_none().text_color(t.dim).child(row.address),
            )
            .child(told(row))
            // A run's review opens as a tab, with its diff and findings.
            .children(
              [row.review].flatMap((review) =>
                review === null
                  ? []
                  : [
                      div()
                        .id(`review-${row.key}`)
                        .px(6)
                        .rounded(4)
                        .text_color(t.accent)
                        .hover((link) => link.bg(t.selected))
                        .on_click((_event, cx) => {
                          // The row's own click would show the terminal as well.
                          cx.stop_propagation();
                          run(review.name, review.args);
                        })
                        .child("review"),
                    ],
              ),
            ),
        ),
      )
      .child(heading(headline(this.report)))
      .children(
        rows(this.report).map((row) => {
          // The terminal's icon, as the app's list of agents draws it. A hover names it.
          const icon = rowIcon(row, shownPanes, shownAgents, space?.machine);
          const picture = icon.tint
            ? svg(icon.path).size(16).text_color(t.foreground)
            : image(icon.path).w(16).h(16);
          // A hover shows the whole line, which the row cuts to fit.
          return (row.line ? h_flex().tooltip(row.line) : h_flex())
            .id(`row-${row.address}`)
            .gap(8)
            .items_center()
            .cursor_pointer()
            .hover((el) => el.bg(t.hover))
            .on_click(show(row.address))
            .child(
              div().w(ADDRESS).flex_none().text_color(t.dim).child(row.address),
            )
            .child(
              div()
                .id(`icon-${row.address}`)
                .flex_none()
                .tooltip(icon.name)
                .child(picture),
            )
            .child(
              div()
                .w(64)
                .text_color(t[statusColour(row.status)])
                .child(row.status),
            )
            .child(
              div().flex_1().truncate().text_color(t.muted).child(row.line),
            );
        }),
      );
    // The news is at the foot, above `Logs`: nearly all of it that waits on the engineer is
    // in the inbox too, and the herd shows each live terminal, so the rest is history. It's
    // closed until a click, and then its rows scroll in a box of their own. `clean up` is
    // on its row, because what it removes is what the news tells of runs that are over.
    const newsRow = (
      news.action ? h_flex().on_click(toggle("news", NEWS_KEY)) : h_flex()
    )
      .id("heelr-news")
      .flex_none()
      .h(28)
      .px(8)
      .gap(9)
      .items_center()
      .rounded(8)
      .text_color(t.muted)
      .when(news.action !== "", (el) =>
        el
          .cursor_pointer()
          .hover((el) => el.bg(t.hover).text_color(t.foreground)),
      )
      .child(news.title)
      .child(div().flex_none().text_color(t.dim).child(news.count))
      .child(div().flex_1())
      // heelr lists what the space's finished runs left, and removes it on a second click.
      .children(
        space && canClean(report)
          ? [link("clean", "clean up", (cx) => this.clean(cx, space, false))]
          : [],
      )
      .child(div().flex_none().text_color(t.dim).child(news.action));
    const cleaned = cleaning
      ? [
          h_flex()
            .flex_none()
            .px(8)
            .gap(8)
            .child(
              div()
                .flex_1()
                .text_color(cleaning.error ? t.blocked : t.muted)
                .child(cleaning.error ?? cleaning.line?.text ?? ""),
            )
            .children(
              space && cleaning.line?.ask
                ? [
                    link("clean-yes", "remove", (cx) =>
                      this.clean(cx, space, true),
                    ),
                  ]
                : [],
            )
            .child(
              link("clean-no", cleaning.line?.ask ? "cancel" : "ok", (cx) => {
                this.cleaning = null;
                cx.notify();
              }),
            ),
        ]
      : [];
    // A box under the body shrinks from its height as drawn, at most 220 px. Flex shares a
    // shortfall by each item's content before its cap, so the scrolling box goes in a
    // holder whose content is the capped box, or a long log would keep its 220 px and
    // take the room from the inbox and the herd.
    const capped = (
      /** @type {string} */ id,
      /** @type {ReturnType<typeof v_flex>} */ box,
    ) => v_flex().id(id).flex_shrink(1).min_h(0).child(box);
    const newsBody = v_flex()
      .id("heelr-news-body")
      // It shrinks with its holder, and scrolls.
      .flex_shrink(1)
      .min_h(0)
      .max_h(220)
      .px(8)
      .pb(4)
      .gap(6)
      .overflow_y_scroll()
      .children(
        news.rows.map((row, index) =>
          // News of a terminal that's still there goes to it on a click, as a row above does.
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
            .child(told(row)),
        ),
      );
    // `Logs` is under the news, above the settings: what the watcher wrote answers why
    // something did or didn't happen, and is read more rarely still. It's closed until a
    // click, and then its lines scroll in a box of their own.
    const logs = logSection(report, this.logs, now);
    const logsRow = h_flex()
      .id("heelr-logs")
      .flex_none()
      .h(28)
      .px(8)
      .gap(9)
      .items_center()
      .rounded(8)
      .text_color(t.muted)
      .cursor_pointer()
      .hover((el) => el.bg(t.hover).text_color(t.foreground))
      .on_click(toggle("logs", LOGS_KEY))
      .child("Logs")
      .child(div().flex_1())
      .child(div().flex_none().text_color(t.dim).child(logs.action));
    const logsBody = v_flex()
      .id("heelr-logs-body")
      // It shrinks with its holder, and scrolls.
      .flex_shrink(1)
      .min_h(0)
      .max_h(220)
      .px(8)
      .pb(4)
      .gap(4)
      .overflow_y_scroll()
      .text_size(12)
      .text_color(t.muted)
      .children(logs.note ? [div().text_color(t.dim).child(logs.note)] : [])
      .children(
        logs.rows.map((row) =>
          v_flex()
            .child(
              h_flex()
                .gap(8)
                .items_start()
                .child(div().flex_1().min_w(0).child(row.lines[0]))
                .child(div().flex_none().text_color(t.dim).child(row.age)),
            )
            .children(row.lines.slice(1).map((line) => div().child(line))),
        ),
      );
    // The row at the panel's foot, drawn as the app draws `Settings` under its spaces,
    // with the app's own icon. A click opens the settings as a dialog, as the app's does,
    // and another closes it.
    const foot = h_flex()
      .id("heelr-settings")
      .flex_none()
      .h(28)
      .px(8)
      .gap(9)
      .items_center()
      .rounded(8)
      .text_color(t.muted)
      .cursor_pointer()
      .hover((el) => el.bg(t.hover).text_color(t.foreground))
      .on_click(() => run(OPEN_SETTINGS.name, OPEN_SETTINGS.args))
      .child(svg("mods/workspace-chrome/settings.svg").size(14))
      .child("Heelr Settings");
    return root
      .child(content)
      .child(div().flex_none().border_t(1).border_color(t.border))
      .child(newsRow)
      .children(cleaned)
      .children(news.open ? [capped("heelr-news-box", newsBody)] : [])
      .child(logsRow)
      .children(logs.open ? [capped("heelr-logs-box", logsBody)] : [])
      .child(foot);
  }
}
