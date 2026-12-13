// The Heelr panel. It shows what `heelr status --json` reports for the shown space: what
// waits on the engineer, and the herd. At the right of its foot are the icons of `Heelr Debug`,
// which opens the news, the watcher's log, and the space's state in a dialog, and `Heelr
// Settings`.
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
  terminals,
  theme,
  window,
} from "herdr";
import {
  LINE_NODE,
  askNow,
  footItems,
  banner,
  watcherNote,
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
  newCalls,
  nodeOf,
  onRail,
  parseCleaned,
  parseReport,
  rowIcon,
  rows,
  shown,
  showCommand,
  showTerminal,
  statusColour,
  terminalsKey,
  waitingLine,
} from "./logic.js";

/** @typedef {import("gpui-kit").Context} Context */

// How wide a terminal's address is drawn, the same in the inbox and the herd, so the two
// line up.
const ADDRESS = 32;
// A render asks again when a status or a `heelr.*` label in the space changes. The timer
// catches what no label carries, such as the inbox, the news, and the route.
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
    // The space's terminals, as `terminalsKey` gives them, when the last call started. A
    // render that finds them changed asks again, without waiting for the timer.
    /** @type {string | null} */
    this.keyAsked = null;
    // With no type of its own, a field set here reads as possibly undefined elsewhere.
    /** @type {ReturnType<typeof newCalls>} */
    this.calls = newCalls();
    // The program that last started the CLI, for each machine.
    /** @type {Record<string, string>} */
    this.program = {};
    // A clean-up the engineer asked for: what heelr found or removed, or why it couldn't.
    /** @type {{ space: string, line?: ReturnType<typeof cleanLine>, error?: string } | null} */
    this.cleaning = null;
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
    this.keyAsked = terminalsKey(terminals(), space);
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
    // Herdr renders again when the shown space changes, and at most twice a second when a
    // terminal changes. `askNow` says whether that's a reason to ask heelr.
    if (
      space &&
      askNow({
        shown: space.id,
        asked: this.asked,
        key: terminalsKey(terminals(), space),
        keyAsked: this.keyAsked,
        running: this.calls.pending?.space ?? null,
      })
    )
      this.refresh(cx);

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
    // What a row of the inbox says: who and why on one line with how long ago, and the
    // detail in full under it, because a docked panel is narrow.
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
        .on_click((_event, cx) => act(cx))
        .child(text);
    const waiting = inboxRows(
      this.report,
      now,
      space?.id ?? this.report.space,
      space?.tabs,
    );

    const demo = banner(this.report);
    // The inbox and the herd scroll, so `Heelr Settings` and `Heelr Debug` stay at the panel's
    // foot.
    const body = v_flex()
      .id("heelr-body")
      .flex_1()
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
    const cleaned = cleaning
      ? [
          // The text wraps beside the links, which keep their width. Without `min_w(0)`
          // the text is as wide as its one line, and the panel cuts it and the links off.
          h_flex()
            .flex_none()
            .items_start()
            .px(8)
            .gap(8)
            .child(
              div()
                .flex_1()
                .min_w(0)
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
    // An item at the panel's foot: an icon alone, drawn as the app draws `Settings` under
    // its spaces. Its name shows in a tooltip on hover, and a screen reader announces it.
    const footItem = (
      /** @type {string} */ id,
      /** @type {string} */ icon,
      /** @type {string} */ label,
      /** @type {(cx: import("gpui-kit").Context) => void} */ act,
    ) =>
      h_flex()
        .id(id)
        .size(26)
        .flex_none()
        .items_center()
        .justify_center()
        .rounded(7)
        .text_color(t.dim)
        .hover((el) => el.bg(t.hover).text_color(t.foreground))
        .cursor_pointer()
        .tooltip(label)
        .accessibility_label(label)
        .on_click((_event, cx) => act(cx))
        .child(svg(icon).size(15).flex_none());
    // The items sit at the right of the panel's bottom edge, with `Heelr Settings` at the
    // right edge, where the app draws its own `Settings`. `Heelr Debug` and `Heelr Settings` each
    // open their dialog on a click, as the app's `Settings` does, and close it on another.
    // `Heelr Clean up` comes straight before `Heelr Debug`, because what it removes is what the news
    // tells of runs that are over, which `Heelr Debug` shows. heelr lists what the space's finished
    // runs left, and removes it on a second click. The panel pads its content by 12; the foot
    // takes back 4 of it on the sides and the bottom, so its icons are 8 from the edge, as
    // the app's footer is.
    const foot = h_flex()
      .id("heelr-foot")
      .flex_none()
      .mx(-4)
      .mb(-4)
      .gap(3)
      .items_center()
      .justify_end()
      .children(
        footItems(Boolean(space) && canClean(report)).map((item) =>
          footItem(item.id, item.icon, item.label, (cx) => {
            if ("command" in item) {
              run(item.command.name, item.command.args);
            } else if (space) {
              this.clean(cx, space, false);
            }
          }),
        ),
      );
    // What `heelr status` did about a watcher that had ended or stopped answering is a
    // message, so it's at the foot, over the items. A start that failed is a warning, and
    // shows until a start works.
    const note = watcherNote(report);
    const watcherRow = note
      ? [
          div()
            .id("heelr-watcher")
            .flex_none()
            .px(8)
            .text_color(note.failed ? t.blocked : t.muted)
            .child(note.line),
        ]
      : [];
    return root
      .child(content)
      .child(div().flex_none().border_t(1).border_color(t.border))
      .children(watcherRow)
      .children(cleaned)
      .child(foot);
  }
}
