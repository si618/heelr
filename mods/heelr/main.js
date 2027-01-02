// The Heelr panel. It shows what `heelr status --json` reports for the shown space: what
// waits on the engineer, and the herd. Its label, the brand's mark and the space's name, is a
// button whose menu starts, pauses, resumes, or ends the space. At the left of its foot is
// how long the last status took, and at the right the icons of `Heelr Clean up`,
// `Heelr Debug`, and `Heelr Settings`, which each open a dialog.
//
// `heelr dock` also adds a copy with `props: { signal: true }` and no height, which draws
// nothing. It asks `heelr inbox --all --json` about every space, shares what the tab bar's
// button shows, and opens the popup and each dialog. A `heelr-line` node left from a dock
// before 2026-12-19 carries `props: { line: true }`, and draws and asks nothing. Every decision is in logic.js; this
// file asks the CLI and builds elements.
import { View, div, image, svg } from "gpui-kit";
import { Popover, v_flex, h_flex } from "gpui-base";
import {
  agents,
  closeOverlay,
  exec,
  focused,
  layout,
  openOverlay,
  panes,
  props,
  run,
  setShared,
  shared,
  spaces,
  terminals,
  theme,
  window,
} from "herdr";
import {
  about,
  ANCHOR_KEY,
  HOVER_KEY,
  MENU_HOVER_KEY,
  MENU_OPEN_KEY,
  OPEN_KEY,
  SIGNAL_KEY,
  STATION_KEY,
  STATION_OPEN_KEY,
  askNow,
  footItems,
  banner,
  watcherNote,
  beginCall,
  canClean,
  candidates,
  columnCommand,
  CLEANED_KEY,
  DONE_KEY,
  doneMerged,
  doneRead,
  doneStored,
  doneTabs,
  endCall,
  errorLine,
  headline,
  inboxRows,
  LABEL_WORD,
  labelAnnounced,
  labelItems,
  machinesOf,
  menuStep,
  overlay,
  heldAnswers,
  holdsPulls,
  PULL_ASK_KEY,
  PULLS_KEY,
  REAVR_KEY,
  SHOW_KEY,
  parseAll,
  parseStation,
  signalOf,
  stationKey,
  stationOf,
  modeOf,
  popupLines,
  popupAt,
  ranOf,
  resultLine,
  WARNING,
  dropFor,
  timeoutOf,
  newCalls,
  parseReport,
  rowIcon,
  rows,
  shown,
  showTerminal,
  spaceName,
  spaceTitle,
  statusTiming,
  isFocused,
  statusColour,
  terminalsKey,
  addressWidth,
} from "./logic.js";
import { openPull, showPull } from "./pulls.js";

/** @typedef {import("gpui-kit").Context} Context */

// The panel's text size.
const TEXT_SIZE = 13;
// How wide a terminal's address is drawn, the same in the inbox and the herd, so the two
// line up.
const ADDRESS = addressWidth(TEXT_SIZE);
// A render asks again when a status or a `heelr.*` label in the space changes. The timer
// catches what no label carries, such as the inbox, the news, and the route.
const REFRESH_MS = 5000;

// An address in its column. It never wraps: one wider than the column, such as a fifth
// character, is cut at the column's edge, and a click on the row still shows its terminal.
const addressCell = (/** @type {string} */ address) =>
  div()
    .w(ADDRESS)
    .flex_none()
    .whitespace_nowrap()
    .overflow_hidden()
    .child(address);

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
    // The program that last started the CLI, for each machine.
    /** @type {Record<string, string>} */
    this.program = {};
    this.mode = modeOf(props());
    if (this.mode === "signal") return this.initSignal(cx);
    if (this.mode === "line") return;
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
    // Whether the label's menu is open, which a click on an item closes.
    /** @type {boolean} */
    this.labelOpen = false;
    // The label's item whose command runs, and what the last one said.
    /** @type {string | null} */
    this.busy = null;
    /** @type {ReturnType<typeof resultLine> | null} */
    this.said = null;
    // The space and the demo that's about, as `about` names them.
    this.saidOf = "";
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

  /**
   * @param {Context} cx
   * @param {boolean} [rendering] Whether a render calls it, which mustn't notify.
   */
  refresh(cx, rendering = false) {
    const space = spaces().find((s) => s.active);
    if (!space) return;
    // Another space's report isn't this one's, so no click lands on its rows while
    // heelr is asked.
    const step = dropFor({ asked: this.asked, shown: space.id, rendering });
    if (step.drop) {
      this.report = null;
      this.error = null;
    }
    if (step.notify) cx.notify();
    this.asked = space.id;
    // A call can take longer than the timer's interval. Wait for it instead of starting another.
    const ticket = beginCall(this.calls, space.id);
    if (ticket === null) return;
    this.keyAsked = terminalsKey(terminals(), space, shared(CLEANED_KEY));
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
      if (this.report && about(this.report) !== this.saidOf) this.said = null;
      this.elapsed = Date.now() - started;
      // The panel closes the review tab of a run that's done.
      if (this.report) {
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
   * @param {number} [timeout] How long it may take, in ms.
   * @returns {Promise<{ ok: true, stdout: string } | { ok: false, error: string }>}
   */
  async heelr(space, args, timeout = 10000) {
    const machine = space.machine ?? "";
    const started = Date.now();
    let failure = null;
    for (const program of candidates(this.program[machine])) {
      try {
        const result = await exec(program, args, {
          on: space.machine,
          timeout,
        });
        this.program[machine] = program;
        return ranOf(result);
      } catch (error) {
        failure = /** @type {Error} */ (error);
        // The program ran out of time, so it's there, and another try would start it over.
        if (Date.now() - started >= timeout) break;
      }
    }
    return {
      ok: false,
      error: `couldn't run heelr: ${failure?.message ?? failure}`,
    };
  }

  /**
   * The signal's copy: it asks about every space now and on the panel's timer, while the
   * window shows.
   * @param {Context} cx
   */
  initSignal(cx) {
    this.asking = false;
    // The signal last shared, as JSON, so an answer that changes nothing renders nothing.
    /** @type {string | null} */
    this.sharedSignal = null;
    // Where the pointer was at the popup's last step, which `menuStep` reads.
    /** @type {number | null} */
    this.since = null;
    /** @type {boolean} */
    this.was = false;
    /** @type {boolean} */
    this.held = false;
    this.stepping = false;
    // The `at` of the last dialog the popup asked for, so each request opens one.
    /** @type {unknown} */
    this.request = /** @type {any} */ (shared(OPEN_KEY))?.at ?? null;
    // The last pull request asked for, and the end of the last one shown.
    /** @type {unknown} */
    this.pullAsked = null;
    /** @type {unknown} */
    this.pullShown = /** @type {any} */ (shared(SHOW_KEY))?.at ?? null;
    /** @type {Promise<unknown>} */
    this.opening = Promise.resolve();
    // Nothing the app was asked for or was reading when it closed is still wanted.
    setShared(PULL_ASK_KEY, null);
    setShared(PULLS_KEY, {});
    // What Space Station holds while it's open, as the fields above do for the signal.
    this.askingStation = false;
    /** @type {string | null} */
    this.sharedStation = null;
    /** @type {string | null} */
    this.stationAsked = null;
    /** @type {import("./logic.js").StationAnswer[]} */
    this.stationHeld = [];
    this.askAll(cx);
    cx.timer.every(REFRESH_MS, (cx) => {
      if (!shown(window())) return;
      // With the sidebar hidden, the signal isn't drawn, so its renders don't do this.
      this.stepReavr(cx);
      this.askAll(cx);
      if (shared(STATION_OPEN_KEY)) this.askStation(cx);
    });
  }

  /**
   * Asks each machine the app shows a space on, because each has its own spaces and heelr.
   * @template T
   * @param {string[]} args
   * @param {(stdout: string) => { ok: true, all: T } | { ok: false, error: string }} parse
   */
  async askEach(args, parse) {
    const answers = [];
    for (const machine of machinesOf(spaces())) {
      const ran = await this.heelr({ machine }, args);
      const parsed =
        ran.ok === true
          ? parse(ran.stdout)
          : { ok: /** @type {const} */ (false), error: ran.error };
      answers.push(
        parsed.ok === true
          ? { machine, ok: true, at: Date.now(), all: parsed.all }
          : { machine, ok: false, error: parsed.error },
      );
    }
    return answers;
  }

  /** Asks what Space Station shows, and shares it. @param {Context} cx */
  askStation(cx) {
    if (this.askingStation) return;
    this.askingStation = true;
    this.stationAsked = stationKey(terminals(), spaces());
    cx.spawn(async (cx) => {
      const fresh = await this.askEach(
        ["status", "--all", "--json"],
        parseStation,
      );
      this.askingStation = false;
      this.stationHeld = heldAnswers(this.stationHeld, fresh);
      const open = spaces().map((space) => space.id);
      const station = stationOf(this.stationHeld, Date.now(), open);
      const json = JSON.stringify(station);
      if (json !== this.sharedStation) setShared(STATION_KEY, station);
      this.sharedStation = json;
      // A terminal that changed during the call is asked about by the render this brings.
      cx.notify();
    });
  }

  /** @param {Context} cx */
  askAll(cx) {
    if (this.asking) return;
    this.asking = true;
    cx.spawn(async () => {
      const answers = await this.askEach(
        ["inbox", "--all", "--json"],
        parseAll,
      );
      this.asking = false;
      const signal = signalOf(answers);
      const json = JSON.stringify(signal);
      if (json === this.sharedSignal) return;
      this.sharedSignal = json;
      setShared(SIGNAL_KEY, signal);
    });
  }

  /**
   * Opens or closes the popup as the pointer moves, and steps again when a delay ends.
   * @param {Context} cx
   */
  stepMenu(cx) {
    const open = typeof shared(MENU_OPEN_KEY) === "string";
    const step = menuStep(
      {
        button: shared(HOVER_KEY) === true,
        menu: shared(MENU_HOVER_KEY) === true,
        open,
        was: this.was,
        held: this.held,
        since: this.since,
      },
      Date.now(),
    );
    this.since = step.since;
    this.held = step.held;
    this.was = open;
    // Under the button, from the bounds it shares, and not at the pointer.
    const at = popupAt(shared(ANCHOR_KEY));
    if (step.act === "open" && at) {
      const rows = popupLines(shared(SIGNAL_KEY));
      // The popup clears it when it closes, however it closes.
      setShared(MENU_OPEN_KEY, openOverlay(overlay("menu", {}, rows, at)));
      this.was = true;
    }
    if (step.act === "close")
      closeOverlay(/** @type {string} */ (shared(MENU_OPEN_KEY)));
    if (step.wait !== null && !this.stepping) {
      this.stepping = true;
      cx.timer.after(step.wait, (cx) => {
        this.stepping = false;
        this.stepMenu(cx);
      });
    }
  }

  /**
   * Shows the review that Reavr's panel asks for, and the column of both panels while either
   * shows.
   * @param {Context} cx
   */
  stepReavr(cx) {
    const column = columnCommand(layout());
    if (column) run(column.name, column.args);
    const pull = /** @type {any} */ (shared(SHOW_KEY));
    if (!pull || pull.at === this.pullShown) return;
    this.pullShown = pull.at;
    showPull(this, pull, cx);
  }

  /**
   * The signal's copy draws nothing. A render comes with each change of a shared value, so
   * it's where the pointer's moves and the popup's requests arrive.
   * @param {Context} cx
   */
  renderSignal(cx) {
    const request = /** @type {any} */ (shared(OPEN_KEY));
    if (request && request.at !== this.request) {
      this.request = request.at;
      const id = openOverlay(overlay(request.view, request.props ?? {}));
      if (request.view === "station") {
        // What it held when it last closed might be hours old.
        setShared(STATION_KEY, null);
        this.sharedStation = null;
        this.stationHeld = [];
        this.stationAsked = null;
        // The dialog clears it when it closes, however it closes.
        setShared(STATION_OPEN_KEY, id);
      }
    }
    const pull = /** @type {any} */ (shared(PULL_ASK_KEY));
    if (pull && pull.at !== this.pullAsked) {
      this.pullAsked = pull.at;
      openPull(this, pull, cx);
    }
    // Its dialog closed, so the link goes once it's taken.
    if (pull?.overlay === null) setShared(PULL_ASK_KEY, null);
    if (
      shared(STATION_OPEN_KEY) &&
      !this.askingStation &&
      this.stationAsked !== stationKey(terminals(), spaces())
    )
      this.askStation(cx);
    this.stepReavr(cx);
    this.stepMenu(cx);
    return div().size_full();
  }

  /**
   * Runs what the label's item does in the shown space: a `heelr` command, or the Down
   * dialog, which asks before it ends anything.
   * @param {ReturnType<typeof labelItems>[number]} item
   * @param {{ id: string, name: string, machine: string | null }} space
   * @param {Context} cx
   */
  act(item, space, cx) {
    this.labelOpen = false;
    const report = this.report;
    if (!report) return;
    if (item.act === "down") {
      openOverlay(
        overlay("down", {
          space: report.space,
          machine: space.machine,
          name: space.name,
          state: report.state ?? null,
          reflect: report.reflect ?? null,
        }),
      );
      return;
    }
    this.busy = item.label;
    this.said = null;
    this.saidOf = about(report);
    cx.spawn(async (cx) => {
      const args = [...item.args, "--space", report.space];
      const ran = await this.heelr(space, args, timeoutOf(args));
      this.busy = null;
      this.said = resultLine(ran);
      this.refresh(cx);
      cx.notify();
    });
  }

  /** @param {Context} cx */
  render(cx) {
    if (this.mode === "signal") return this.renderSignal(cx);
    if (this.mode === "line") return div();
    const t = colours();
    const space = spaces().find((s) => s.active);
    // Herdr renders again when the shown space changes, and at most twice a second when a
    // terminal changes. `askNow` says whether that's a reason to ask heelr.
    if (
      space &&
      askNow({
        shown: space.id,
        asked: this.asked,
        key: terminalsKey(terminals(), space, shared(CLEANED_KEY)),
        keyAsked: this.keyAsked,
        running: this.calls.pending?.space ?? null,
      })
    )
      this.refresh(cx, true);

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
      .text_size(TEXT_SIZE)
      .text_color(t.foreground)
      .child(this.label(t, space));

    // The foot's left: how long the last status took, cut to fit before it moves an icon.
    // The panel pads its content by 12; the foot takes back 4 of it on the sides and the
    // bottom, so its icons are 8 from the edge, as the app's footer is, and pads the timing
    // by 4, so it lines up with the content above it.
    const footRow = () =>
      h_flex()
        .id("heelr-foot")
        .flex_none()
        .mx(-4)
        .mb(-4)
        .gap(3)
        .items_center()
        .child(
          div()
            .flex_1()
            .min_w(0)
            .pl(4)
            .truncate()
            .text_color(t.dim)
            .child(statusTiming(this.elapsed)),
        );
    // A call that failed or timed out still took time, and a slow or failing panel is when
    // the timing is read, so the foot shows it under the error. The error is its first line
    // alone, as the tab bar's popup shows one, and scrolls when that line wraps past the
    // panel's height, so it never pushes the foot off the card.
    if (this.error)
      return root
        .child(
          v_flex()
            .id("heelr-error")
            .flex_1()
            .min_h(0)
            .overflow_y_scroll()
            .child(div().text_color(t.blocked).child(errorLine(this.error))),
        )
        .child(div().flex_none().border_t(1).border_color(t.border))
        .child(footRow());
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
    // Read in the render, so a move of the focus draws the panel again.
    const focusedNow = focused();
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
    const waiting = inboxRows(
      this.report,
      now,
      space?.id ?? this.report.space,
      space?.tabs,
    );

    const demo = banner(this.report);
    // The inbox and the herd scroll, so `Heelr Debug` and `Heelr Settings` stay at the
    // panel's foot.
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
            ? holdsPulls(shared(REAVR_KEY), space, this.report)
              ? "Pull requests to review, each in a tab"
              : "Nothing to do"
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
            .child(addressCell(row.address).text_color(t.dim))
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
                        .child("Review"),
                    ],
              ),
            ),
        ),
      )
      .child(heading(headline(this.report)))
      .children(
        rows(this.report).map((row) => {
          // The focused terminal's row takes `selected`, not the selected tab's
          // `background`, which is the card's colour too: docs/dock.md says why.
          const on = isFocused(row.address, focusedNow, space?.machine);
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
            .rounded(4)
            .cursor_pointer()
            .when(on, (el) => el.bg(t.selected))
            .hover((el) => el.bg(t.hover))
            .on_click(show(row.address))
            .child(addressCell(row.address).text_color(t.dim))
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
    // An item at the panel's foot: an icon alone, drawn as the app draws `Settings` under
    // its spaces. Its name shows in a tooltip on hover, and a screen reader announces it.
    const footItem = (
      /** @type {string} */ id,
      /** @type {string} */ icon,
      /** @type {string} */ label,
      /** @type {() => void} */ act,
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
        .on_click(() => act())
        .child(svg(icon).size(15).flex_none());
    // The items sit at the right of the foot, after the timing, with `Heelr Settings` at the
    // right edge, where the app draws its own `Settings`. `Heelr Clean up`, `Heelr Debug`,
    // and `Heelr Settings` each open their dialog on a click, as the app's `Settings` does.
    // `Heelr Clean up` comes straight before `Heelr Debug`, because what it removes is what
    // the news tells of runs that are over, which `Heelr Debug` shows.
    const foot = footRow().children(
      footItems(Boolean(space) && canClean(report)).map((item) =>
        footItem(item.id, item.icon, item.label, () =>
          run(item.command.name, item.command.args),
        ),
      ),
    );
    // What `heelr status` did about a watcher that had ended or stopped answering is a
    // message, so it's at the foot, over the items. A start that failed is a warning, and
    // shows until a start works.
    const note = watcherNote(report);
    // What the label's last command said, until a click dismisses it. The foot's lines
    // take no padding of their own, so they start where the rows above and the timing do.
    // `heelr pause` prints a warning for each agent it couldn't stop, so the lines scroll
    // past 40% of the panel's height, as the panel's error scrolls. The cap leaves the
    // inbox and the herd room above them, and in a panel too short for even that, the
    // block shrinks, so the foot's icons stay on the card.
    const said = this.said;
    const saidRow = said
      ? [
          v_flex()
            .id("heelr-said")
            .flex_shrink(1)
            .min_h(0)
            .max_h("40%")
            .overflow_y_scroll()
            .cursor_pointer()
            .tooltip(said.tooltip)
            .text_color(said.failed ? t.blocked : t.muted)
            .on_click(() => {
              this.said = null;
              cx.notify();
            })
            .child(said.line)
            // A line the engineer has to act on shows in full, so it isn't lost, and what
            // to do about it is indented under it.
            .children(
              said.warnings.map((line) =>
                div()
                  .text_color(t.blocked)
                  .pl(line.startsWith(WARNING) ? 0 : 12)
                  .child(line.trim()),
              ),
            )
            .children(
              said.more === null
                ? []
                : [div().text_color(t.dim).child(said.more)],
            ),
        ]
      : [];
    const watcherRow = note
      ? [
          div()
            .id("heelr-watcher")
            .flex_none()
            .text_color(note.failed ? t.blocked : t.muted)
            .child(note.line),
        ]
      : [];
    return root
      .child(content)
      .child(div().flex_none().border_t(1).border_color(t.border))
      .children(watcherRow)
      .children(saidRow)
      .child(foot);
  }

  /**
   * The panel's header: the brand's mark and the space's name, as one button whose click
   * opens the menu of what the shown space can do. The mark keeps its own colours, as
   * Herdr's does. A long name is cut to fit, with an ellipsis.
   * @param {Record<string, import("gpui-kit").Color>} t
   * @param {{ id: string, name: string, machine: string | null, folder: string } | undefined} space
   */
  label(t, space) {
    const items = space
      ? labelItems(this.report, spaceName(space), space.folder)
      : [];
    // The button keeps its content's width, and gives way down to nothing, so the name is
    // cut before it leaves the header.
    const button = h_flex()
      .id("heelr-label")
      .min_w(0)
      .gap(6)
      .items_center()
      .px(4)
      .mx(-4)
      .rounded(6)
      .cursor_pointer()
      .hover((el) => el.bg(t.hover))
      .accessibility_label(labelAnnounced(space))
      .child(image("mods/heelr/panel-mark.svg").w(18).h(18).flex_none())
      .children(
        LABEL_WORD ? [div().flex_none().font_semibold().child(LABEL_WORD)] : [],
      )
      .child(div().min_w(0).truncate().child(spaceTitle(space)))
      // A busy view says so where the action was taken.
      .children(
        this.busy
          ? [
              div()
                .flex_none()
                .text_color(t.dim)
                .child(`${this.busy.toLowerCase()}…`),
            ]
          : [],
      );
    // The popover lays its trigger out in a box of its own, which takes no style and would
    // keep the whole name's width. So the header is a row as wide as the panel, which that
    // box fills, and the button sits in it at the left. A press on the rest of the row
    // opens nothing, so the button is the mark and the name alone.
    const header = h_flex()
      .id("heelr-header")
      .items_center()
      .child(button)
      .child(
        div()
          .flex_1()
          .h_full()
          .on_mouse_down("left", (_event, cx) => cx.stop_propagation()),
      );
    // A space that only holds reviews has no drover to start.
    if (
      !space ||
      !this.report ||
      this.busy ||
      holdsPulls(shared(REAVR_KEY), space, this.report)
    )
      return header;
    return Popover.new("heelr-label-menu")
      .open(this.labelOpen)
      .on_open_change(
        (/** @type {boolean} */ open, /** @type {Context} */ cx) => {
          this.labelOpen = open;
          cx.notify();
        },
      )
      .trigger(header)
      .content(
        v_flex()
          .id("heelr-label-items")
          .min_w(120)
          .p(4)
          .rounded(8)
          .bg(t.background)
          .border_1()
          .border_color(t.border)
          .children(
            items.map((item) =>
              div()
                .id(`heelr-label-${item.id}`)
                .px(10)
                .py(4)
                .rounded(5)
                .cursor_pointer()
                .hover((el) => el.bg(t.hover))
                .tooltip(item.tooltip)
                .accessibility_label(item.tooltip)
                .on_click((_event, cx) => {
                  this.act(item, space, cx);
                  cx.notify();
                })
                .child(item.label),
            ),
          ),
      );
  }
}
