// The review surface. It draws what `heelr review diff --json` prints for one worktree:
// the round's files as a tree on the left, with the findings and comments under it, and
// on the right the one file you chose. A file's rows have each finding and comment under
// its line, and a row for each run of lines the diff doesn't show, which a click shows
// more of. A click on a finding or a comment shows everything heelr holds about it under
// it. A click on a line opens the composer under that line, which adds a pending
// comment of yours with `heelr review comment` or asks it now with `heelr review ask`. A click on
// another line while it's open makes the comment cover every line between the two.
// `Submit review` in the header opens the bar that sends the comments with a verdict,
// with `heelr review submit`.
// Every decision is in logic.js; this file asks the CLI and builds elements.
import { View, div } from "gpui-kit";
import {
  v_flex,
  h_flex,
  h_resizable,
  resizable_panel,
  Input,
  InputState,
  Textarea,
  TextareaState,
  Scrollbar,
  TextView,
  v_virtual_list,
  VirtualListScrollHandle,
} from "gpui-base";
import { exec, panes, props, settings, spaces, theme, window } from "herdr";
import {
  asked,
  candidates,
  canExpand,
  changeArgs,
  changedNote,
  focusesAfterMove,
  defaultVerdict,
  submitHint,
  agreedWarning,
  MARK_WIDTH,
  markAt,
  buttonAt,
  composerButtons,
  COMPOSER_GAP,
  markRows,
  commentButtons,
  followButtons,
  followable,
  followLabel,
  followUpArgs,
  followedUp,
  opensFollowUp,
  markArgs,
  commentArgs,
  commentDetail,
  composerAt,
  composerHint,
  detail,
  DETAIL,
  detailHeight,
  detailRows,
  diffArgs,
  rowsWanted,
  refusedStill,
  refusedNote,
  awaitsRows,
  drawnSince,
  digits,
  editLabel,
  extendPlace,
  fileAfter,
  fileOrder,
  filePage,
  fileRows,
  gapLabel,
  headline,
  inkRows,
  inkJobs,
  inPlace,
  isSlow,
  isViewed,
  keyAction,
  KEYS,
  languageOf,
  markViewed,
  middle,
  movedOn,
  nameRoom,
  overran,
  needsWhole,
  noteAfter,
  noteKey,
  parseDiff,
  pendingComment,
  placeLabel,
  placeOfFile,
  placeOfRow,
  position,
  progress,
  raised,
  reviewFocused,
  ranOut,
  renderedDoc,
  reveal,
  rowAtOffset,
  runRows,
  sendingLabel,
  samePlace,
  scrollTo,
  capShowing,
  pageKey,
  showsMore,
  shownFile,
  showsRendered,
  SIDE,
  sideWidth,
  slowFiles,
  snapped,
  stamps,
  submitArgs,
  submitLabel,
  receipt,
  receiptLine,
  suggestion,
  target,
  threadRows,
  tokens,
  tree,
  VERDICTS_TO_GIVE,
  withoutSlow,
  withSlow,
  withSuggestion,
  wrap,
} from "./logic.js";

/** @typedef {import("gpui-kit").Context} Context */
/** @typedef {import("gpui-kit").Color} Color */
/** @typedef {import("./logic.js").Place} Place */
/** @typedef {import("./logic.js").PageItem} PageItem */
/** @typedef {import("./logic.js").PageView} PageView */
/** @typedef {import("./logic.js").TreeRow} TreeRow */
/** @typedef {ReturnType<typeof threadRows>[number]} ThreadRow */
/** @typedef {NonNullable<ReturnType<typeof target>>} Where */
/** @typedef {Record<string, Color>} Theme */
/** @typedef {ReturnType<typeof div>} Drawn */

/**
 * One row of the page's list: its key, the element it draws, and what a click on it
 * does. The app takes no handler from an element inside a list, so the list hears the
 * click and names the row. `height` is how high it's drawn, for a row whose kind doesn't
 * fix it: the list is told every row's height before it draws one, which is what lets
 * a key scroll it.
 * `note` names the finding or the comment a row is, for the key that jumps to the next.
 * @typedef {{ key: string, draw: () => Drawn, click?: (cx: Context) => void, height?: number, note?: { id: string, finding: boolean } }} Line
 */

// The app's typings give a theme's colours as plain strings, and an element takes only a
// string that starts with `#`. Every colour of a theme is one.
const colours = () => /** @type {Theme} */ (theme());

// A round never changes, but its findings, votes, and replies arrive while it's open.
const REFRESH_MS = 5000;

// How often the pane looks whether it's the focused one and has no keys yet.
const FOCUS_MS = 300;

// A submission or a question can start a stopped worker again, which takes longer than
// a diff.
const SUBMIT_TIMEOUT_MS = 60000;

// Whether the platform shows the window. An app from before `window().visible`, and
// `herdr-app check`, which has no window, give no answer, and that counts as shown.
const visible = () =>
  /** @type {{ visible?: boolean } | null} */ (window())?.visible !== false;

// A line of the diff is at least this high, and higher when its text wraps.
const rowHeight = (/** @type {number} */ size) => Math.ceil(size * 1.6);
const charWidth = (/** @type {number} */ size) => size * 0.64;

// The green and the red of an added and a removed line: the bar at its left, and with
// TINT, the alpha of its background. A theme's own green and red are too pale to tint a
// line with, and these read on a dark and on a light background.
const ADDED = "#2ea043";
const REMOVED = "#f85149";
const TINT = "40";

// How high each kind of row is drawn, by the start of its key. A line of the diff and the
// box of a finding's parts say their own.
/** @type {[string, number][]} */
const HEIGHTS = [
  ["gap|", 28],
  ["edit|", 34],
  ["marks|", 30],
  ["follow|", 34],
  ["cut|", 28],
  ["finding|", 26],
  ["comment|", 26],
];

// How high a row of the list of files is.
const SIDE_ROW = 26;

// How wide a drag makes the list of files, at most.
const SIDE_DRAG_MOST = 520;

// The fill of the button that does what the pane is for, and the text on it.
// The theme's colour for each kind of token in a line of code.
/** @type {Record<import("./logic.js").TokenKind, string>} */
const INK = {
  keyword: "ansi5",
  string: "ansi2",
  comment: "muted",
  number: "ansi3",
  type: "ansi6",
  function: "ansi4",
};

// Where the app's storage for a review holds the files Prism was too slow for.
const SLOW_KEY = "slow";

// What the storage holds there, or null for none and for a mod the app gives no storage.
const storedSlow = () => {
  try {
    return localStorage.getItem(SLOW_KEY);
  } catch {
    return null;
  }
};

// Where the app's storage holds the files you marked as viewed in a review, each with what
// it held then. The review is in the key, so two reviews never share their marks.
const viewedKey = (/** @type {string} */ review) => `viewed|${review}`;

// What the storage holds under `key`, or null for none and for a mod the app gives no
// storage.
const stored = (/** @type {string} */ key) => {
  try {
    return localStorage.getItem(key);
  } catch {
    return null;
  }
};

// The frames of a spinner, which the app's own mods draw the same way.
const SPINNER = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];

/**
 * A spinner, for something the pane waits for. The app draws its frames itself, so it
 * costs no render.
 * @param {Theme} t
 */
const spinner = (t) =>
  div().flex_none().text_color(t.working).child(" ").frames(SPINNER, 90);

const GO = "#238636";
const ON_GO = "#ffffff";

// How high the row is that holds the composer's text under a line.
const COMPOSER = 108;

// How high the row is that holds the composer's buttons, under its text.
const COMPOSER_BUTTONS = 36;

// The space above and under the box of a finding's or a comment's parts.
const DETAIL_MARGIN = 6;

// The page's width until the app says what it is.
const WIDTH = 900;

export default class HeelrReview extends View {
  /**
   * @param {unknown} _props
   * @param {Context} cx
   */
  init(_props, cx) {
    /** @type {import("../types/heelr").ReviewDiff | null} */
    this.diff = null;
    /** @type {string | null} */
    this.error = null;
    // The text heelr last printed, so an answer that says nothing new draws nothing.
    /** @type {string | null} */
    this.printed = null;
    /** @type {string | null} */
    this.asked = null;
    this.loading = false;
    // How many times this copy has asked for the diff. Only the latest answer is drawn.
    /** @type {number} */
    this.calls = 0;
    // The round to show. null is the latest.
    /** @type {number | null} */
    this.round = null;
    // The lines of each gap you asked for, and how many of a long file's rows are drawn.
    /** @type {PageView} */
    this.view = { shown: {}, caps: {}, all: {} };
    // The file you chose, and whether you chose the round's page in its place.
    /** @type {string | null} */
    this.picked = null;
    this.general = false;
    // The files in the tree's order, and the one the page shows. null is the round's page.
    /** @type {string[]} */
    this.order = [];
    /** @type {string | null} */
    this.file = null;
    // The folders you closed, and each file you marked as viewed, with what it held then.
    /** @type {Record<string, boolean>} */
    this.closed = {};
    /** @type {Record<string, string>} */
    this.viewed = {};
    // What each file of the diff holds, which a mark is compared with.
    /** @type {Record<string, string>} */
    this.stamps = {};
    // The review the marks belong to. Another worktree's files are other files.
    /** @type {string | null} */
    this.marked = null;
    /** @type {InputState} */
    this.filter = InputState.new({ placeholder: "Filter the files" });
    this.filter.on("change", (_event, cx) => cx.notify());
    // The pending comment the composer changes, in place of adding a new one, and the one
    // a first click asked to remove.
    /** @type {string | null} */
    this.editing = null;
    /** @type {string | null} */
    this.removing = null;
    // The comment whose thread the composer follows up on, in place of adding a comment.
    /** @type {string | null} */
    this.following = null;
    // Whether the box that lists the keys is open.
    this.help = false;
    // Whether to scroll the composer's text onto the screen at the next render.
    this.showComposer = false;
    // How a Markdown file is shown: `rendered`, as a document, or `source`, as its diff.
    /** @type {string} */
    this.markdown = "rendered";
    // The files heelr is asked to print whole, to show each as a document.
    /** @type {Record<string, boolean>} */
    this.whole = {};
    // The file heelr is asked for the rows of, which it held back from a large round.
    /** @type {string | null} */
    this.rowsOf = null;
    // How many digits the diff's largest line number has, counted once for each diff: a
    // render has 50 ms, and the count reads every row of every file.
    /** @type {number} */
    this.wide = 3;
    // Each Markdown file's document, by the file as the diff gave it. A task makes it,
    // because a long file's document takes longer than a render has.
    /** @type {WeakMap<object, ReturnType<typeof renderedDoc>>} */
    this.docs = new WeakMap();
    // The finding or the comment `want` names, for a page that has to draw more rows
    // before it has that one.
    /** @type {{ id: string, finding: boolean } | null} */
    this.wanted = null;
    // The held file the page waits for the rows of, to show it from its top when they
    // arrive: the list was asked for its first row while it had one row, of a message.
    /** @type {string | null} */
    this.awaited = null;
    // The file whose document a task is making.
    /** @type {object | null} */
    this.docOf = null;
    // Each line's runs of colour, by its row's key, until the page is laid out again.
    /** @type {Map<string, import("./logic.js").Run[]>} */
    this.inked = new Map();
    // How wide the list of files is made for the round's names, and how wide it is
    // now, which differs once the engineer drags its edge.
    /** @type {number} */
    this.sideFit = SIDE.least;
    /** @type {number} */
    this.sideWidth = SIDE.least;
    // How many times the page was laid out, so a task that colours an earlier one stops.
    /** @type {number} */
    this.lays = 0;
    // True while Prism reads a job. The app stops a task that runs over its time, and
    // this then stays true.
    /** @type {boolean} */
    this.inking = false;
    // The file Prism is colouring, which is stored as slow until its last job ends.
    /** @type {string | null} */
    this.trying = null;
    // The files Prism was too slow for, which the mod's own lexer colours.
    /** @type {import("./logic.js").SlowFiles} */
    this.slow = slowFiles(storedSlow());
    // The finding or the comment to scroll to once its file's rows are laid out.
    /** @type {string | null} */
    this.want = null;
    // The findings and the comments whose box you closed, by id. Each is open until then.
    /** @type {Record<string, boolean>} */
    this.shut = {};
    // What the composer comments on. null while it's closed.
    /** @type {Place | null} */
    this.place = null;
    // The review and the round the composer's place was counted in. A refresh can bring
    // a later round while the composer is open, and the comment still goes to this one.
    /** @type {{ where: Where, round: number } | null} */
    this.placed = null;
    this.sending = false;
    // Whether what's being sent is a question, which takes longer than a comment.
    /** @type {boolean} */
    this.asking = false;
    /** @type {string | null} */
    this.sendError = null;
    this.typing = false;
    // A field with no type of its own reads as possibly undefined outside `init`,
    // because the app sets a view up here and not in a constructor.
    /** @type {ReturnType<Context["focus_handle"]>} */
    this.handle = cx.focus_handle();
    /** @type {TextareaState} */
    this.input = TextareaState.new({
      placeholder: "Say what you want changed",
      rows: 4,
    });
    // Whether the submit bar is open, the verdict chosen in it, and what it says.
    this.submitting = false;
    // The round the bar was opened on. null while it's closed.
    /** @type {number | null} */
    this.submitRound = null;
    /** @type {string | null} */
    this.verdict = null;
    /** @type {InputState} */
    this.body = InputState.new({
      placeholder: "Say something about the round as a whole, or nothing",
    });
    this.body.on("submit", (_event, cx) => this.submit(cx));
    // What the last action did, at the foot, until you click it away or open a bar.
    /** @type {string | null} */
    this.notice = null;
    // The last submission that succeeded, which the line under the header names until it
    // stops being true or you dismiss it.
    /** @type {import("./logic.js").Receipt | null} */
    this.receipt = null;
    for (const input of [this.input, this.body, this.filter]) {
      input.on("focus", (_event, cx) => {
        this.typing = true;
        cx.notify();
      });
      input.on("blur", (_event, cx) => {
        this.typing = false;
        cx.notify();
      });
    }
    /** @type {PageItem[]} */
    this.items = [];
    // The page's scroll position, which Page Up, Page Down, Home, and End move.
    /** @type {VirtualListScrollHandle} */
    this.scroll = VirtualListScrollHandle.new();
    // How high each row of the page was last drawn, and how wide the page is.
    /** @type {number[]} */
    this.heights = [];
    // Each row of the page as it was last drawn, and the row `n` or `p` last went to.
    /** @type {Line[]} */
    this.rows = [];
    /** @type {string | null} */
    this.at = null;
    // The row to scroll to at the next render, and where on the screen to put it.
    /** @type {{ row: number, at: "top" | "center" } | null} */
    this.reveal = null;
    /** @type {number} */
    this.width = WIDTH;
    /**
     * How far the pointer last was from the page's left edge, for a row with more than
     * one thing to click.
     * @type {number | null}
     */
    this.pointer = null;
    // The program that last started the CLI, for each machine.
    /** @type {Record<string, string>} */
    this.program = {};
    this.refresh(cx);
    // The app says which pane is the focused one, and gives a mod's pane no key until
    // something in it takes them. So the pane takes them while it's the focused one.
    // The app doesn't tell a tab's mod which pane is its own, so a review in a tab that
    // isn't shown can't tell the focused review from itself. Only the review on screen
    // is drawn, so a review asks to be drawn, and takes the keys at the next tick if it
    // was. It can't take them while it's drawn: the app refuses that.
    /** @type {number | null} */
    this.probed = null;
    /** @type {number | null} */
    this.drawnAt = null;
    cx.timer.every(FOCUS_MS, (cx) => {
      if (!visible() || !reviewFocused(panes()) || !this.idle()) {
        this.probed = null;
        return;
      }
      if (drawnSince(this.probed, this.drawnAt)) {
        this.probed = null;
        this.attend();
        return;
      }
      this.probed = Date.now();
      cx.notify();
    });
    // A window you can see keeps up, even while another program has the keyboard.
    cx.timer.every(REFRESH_MS, (cx) => {
      if (visible()) this.refresh(cx);
    });
  }

  // What this copy shows, as one string: a change of it makes every earlier answer stale.
  /** @param {Where} where */
  key(where) {
    return JSON.stringify([where, this.round]);
  }

  // The files heelr is asked to print whole: each one a gap was opened in, and each
  // Markdown file shown as a document.
  expanded() {
    return [
      ...new Set([
        ...Object.keys(this.view.shown),
        ...Object.keys(this.whole),
        ...Object.keys(this.view.all ?? {}),
      ]),
    ];
  }

  /**
   * Runs the CLI on the machine the space lives on, so no path crosses to this one. It
   * gives what the CLI printed, or the error of the last program tried. A program that
   * started and ran out of time isn't tried under another name: it might have submitted.
   * @param {Where} where
   * @param {string[]} args
   * @param {number} [timeout]
   * @returns {Promise<{ result: import("herdr").ExecResult | null, failure: Error | null }>}
   */
  async heelr(where, args, timeout = 20000) {
    const machine = where.machine ?? "";
    /** @type {Error | null} */
    let failure = null;
    for (const program of candidates(this.program[machine])) {
      try {
        const result = await exec(program, args, {
          on: where.machine,
          timeout,
        });
        this.program[machine] = program;
        return { result, failure: null };
      } catch (error) {
        failure = /** @type {Error} */ (error);
        if (ranOut(error)) break;
      }
    }
    return { result: null, failure };
  }

  /**
   * Asks heelr for the diff. `again` asks even while an earlier call runs, for a change
   * this copy just made.
   * @param {Context} cx
   * @param {boolean} [again]
   */
  refresh(cx, again = false) {
    const where = target(props(), spaces());
    if (!where) return;
    const key = this.key(where);
    if (key !== this.asked) {
      this.asked = key;
      this.printed = null;
      // The diff of another space or round isn't this one's, so no click lands on it.
      this.diff = null;
      this.error = null;
      this.items = [];
      // Another round counts its lines anew, and another review has other files.
      this.view = { shown: {}, caps: {}, all: {} };
      this.whole = {};
      this.rowsOf = null;
      const review = JSON.stringify(where);
      if (review !== this.marked) {
        this.marked = review;
        // The marks outlast the tab and a reload of the mod: a path with what it held,
        // which is the shape the slow files are kept in.
        this.viewed = slowFiles(stored(viewedKey(review)));
        this.closed = {};
        this.picked = null;
        this.general = false;
      }
      // A render asks too, and the app refuses it the focus, so a task takes it once the
      // frame is drawn.
      if (this.place || this.submitting) {
        this.closeOpen();
        cx.spawn(async (cx) => {
          await cx.sleep(0);
          if (!focusesAfterMove(this.place, this.submitting)) return;
          this.handle.focus();
          cx.notify();
        });
      }
    } else if (this.loading && !again) return;
    this.loading = true;
    const call = ++this.calls;
    const rowsOf = this.rowsOf;
    cx.spawn(async (cx) => {
      const { result, failure } = await this.heelr(
        where,
        diffArgs(
          where,
          this.round,
          this.expanded(),
          rowsOf === null ? [] : [rowsOf],
        ),
      );
      // A newer call owns the pane: the engineer chose another round while this one ran,
      // or added a comment that this one's answer was read too early to list.
      if (key !== this.asked || call !== this.calls) return;
      this.loading = false;
      if (result?.code === 0 && result.stdout === this.printed) return;
      /** @type {ReturnType<typeof parseDiff>} */
      const parsed = !result
        ? {
            ok: false,
            error: `couldn't run heelr: ${failure?.message ?? failure}`,
          }
        : result.code === 0
          ? parseDiff(result.stdout)
          : { ok: false, error: result.stderr.trim() };
      // A call that names a held file can fail where the same call without it works.
      // Asking again the same way would fail at every refresh, with no tree of files to
      // leave the file by, so the pane keeps the diff it has and asks without the file.
      if (parsed.ok === false && rowsOf !== null && this.rowsOf === rowsOf) {
        this.rowsOf = null;
        this.view.refused = rowsOf;
        this.notice = refusedNote(rowsOf, parsed.error);
        this.lay(cx);
        cx.notify();
        this.refresh(cx, true);
        return;
      }
      this.printed = result && parsed.ok === true ? result.stdout : null;
      this.diff = parsed.ok === true ? parsed.diff : null;
      this.error = parsed.ok === false ? parsed.error : null;
      this.lay(cx);
      if (this.receipt && this.diff && !receiptLine(this.receipt, this.diff))
        this.receipt = null;
      // A verdict is on the round the engineer read, so the bar doesn't follow the pane
      // to a round that opened while it was open. A submission on its way says how it
      // ended when it comes back.
      const idle = this.submitting && !this.sending;
      if (idle && this.diff && movedOn(this.submitRound, this.diff)) {
        const was = this.submitRound;
        this.dismiss();
        this.notice = `Round ${this.diff.round} opened, so the submit bar for round ${was} closed with nothing submitted`;
      }
      cx.notify();
    });
  }

  /**
   * Goes to the next finding or comment on the page, or with `back` the one before,
   * puts it in the middle of the screen, and shows what heelr holds about it.
   * @param {boolean} back
   * @param {Context} cx
   */
  jump(back, cx) {
    const keys = this.rows.map((row) => row.key);
    const last = this.at === null ? -1 : keys.indexOf(this.at);
    // Before the first jump, and after the row it went to is gone, it counts from the
    // row at the top of the screen.
    const from =
      last >= 0
        ? last
        : rowAtOffset(this.drawn(), this.scroll.offset().y) - (back ? 0 : 1);
    const to = noteAfter(keys, from, back);
    const note = to === null ? undefined : this.rows[to].note;
    if (to === null || !note) return;
    this.at = keys[to];
    delete this.shut[note.id];
    this.reveal = { row: to, at: "center" };
    cx.notify();
  }

  // Each row's height as the list draws it, which the scroll position counts in.
  drawn() {
    return snapped(
      this.heights,
      this.scroll.content_size().height,
      /** @type {number | undefined} */ (settings().zoom) ?? 1,
    );
  }

  // Whether the pane could take the keys: nothing in it has them, and neither the
  // composer nor the submit bar is open.
  idle() {
    return !(this.place || this.submitting || this.handle.is_focused());
  }

  // Gives the pane the keys, unless the composer or the submit bar is open.
  attend() {
    if (this.idle()) this.handle.focus();
  }

  /**
   * Lays the page out again, after a new diff or a change to what's shown.
   * @param {Context} cx
   */
  lay(cx) {
    this.order = this.diff ? fileOrder(this.diff) : [];
    this.wide = this.diff ? digits(this.diff) : 3;
    this.stamps = this.diff ? stamps(this.diff) : {};
    this.file = this.general ? null : shownFile(this.order, this.picked);
    this.items = this.diff ? filePage(this.diff, this.file, this.view) : [];
    // A list made for other names forgets the width the engineer dragged it to.
    const fit = sideWidth(this.diff ? tree(this.diff) : []);
    if (fit !== this.sideFit) this.sideWidth = fit;
    this.sideFit = fit;
    this.inked.clear();
    this.colour(cx);
  }

  /**
   * Colours the page's rows with Prism, in a task, because a render has 50 ms and Prism
   * can take longer for one file. Until a row's runs arrive, and for a row Prism isn't
   * given, [`ink`] draws what the mod's own lexer gives. A file Prism was too slow for
   * is left to the lexer, in this tab and in one opened later.
   * @param {Context} cx
   */
  colour(cx) {
    const lay = ++this.lays;
    // The file tried before this one was stored as slow before its first job. A job the
    // app stopped never cleared `inking`, so that file stays slow. Any other try ended
    // in time or was overtaken by this one, so its file isn't slow.
    if (this.trying && !this.inking)
      this.keepSlow(withoutSlow(this.slow, this.trying));
    this.trying = null;
    this.inking = false;
    const path = this.file;
    const stamp = path === null ? undefined : this.stamps[path];
    if (path === null || stamp === undefined) return;
    if (isSlow(this.slow, path, stamp)) return;
    const jobs = inkJobs(this.items, path);
    if (jobs.length === 0) return;
    // Stored first, because a task the app stops can store nothing afterwards.
    this.trying = path;
    this.keepSlow(withSlow(this.slow, path, stamp));
    cx.spawn(async (cx) => {
      for (const job of jobs) {
        // Each time a task carries on, it has its 500 ms anew.
        await cx.sleep(0);
        if (lay !== this.lays) return;
        const from = Date.now();
        this.inking = true;
        const runs = inkRows(job);
        this.inking = false;
        for (const [key, row] of runs) this.inked.set(key, row);
        cx.notify();
        if (overran(Date.now() - from)) {
          this.trying = null;
          return;
        }
      }
      if (lay !== this.lays) return;
      this.trying = null;
      this.keepSlow(withoutSlow(this.slow, path));
    });
  }

  /**
   * Keeps the files Prism was too slow for, here and in the app's storage for this
   * review. A mod the app gives no storage keeps them for this tab alone.
   * @param {import("./logic.js").SlowFiles} slow
   */
  keepSlow(slow) {
    this.slow = slow;
    try {
      localStorage.setItem(SLOW_KEY, JSON.stringify(slow));
    } catch {
      // The tab still has them.
    }
  }

  /**
   * Shows a file's page from its top, or with null the round's page.
   * @param {string | null} path
   * @param {Context} cx
   */
  show(path, cx) {
    this.picked = path;
    this.general = path === null;
    this.at = null;
    this.reveal = { row: 0, at: "top" };
    this.lay(cx);
    cx.notify();
  }

  /**
   * Shows the file after the one the page shows, or with `back` the one before.
   * @param {boolean} back
   * @param {Context} cx
   */
  step(back, cx) {
    const to = fileAfter(this.order, this.file, back);
    if (to !== null) this.show(to, cx);
  }

  /**
   * Marks the shown file as viewed, or takes the mark off. With `next`, it then shows
   * the file after it.
   * @param {boolean} on
   * @param {boolean} next
   * @param {Context} cx
   */
  setViewed(on, next, cx) {
    if (!this.diff || this.file === null) return;
    this.viewed = markViewed(this.stamps, this.viewed, this.file, on);
    try {
      if (this.marked !== null)
        localStorage.setItem(
          viewedKey(this.marked),
          JSON.stringify(this.viewed),
        );
    } catch {
      // The tab still has them.
    }
    if (next) this.step(false, cx);
    cx.notify();
  }

  /**
   * Shows the page a finding or a comment is on, with it in the middle of the screen.
   * @param {ThreadRow} row
   * @param {Context} cx
   */
  open(row, cx) {
    this.show(row.path, cx);
    // A document has no row for a finding or a comment, and the file's diff has.
    if (languageOf(row.path) === "markdown") this.markdown = "source";
    delete this.shut[row.id];
    this.want = noteKey(row.path, row.id, row.finding);
    this.wanted = { id: row.id, finding: row.finding };
    this.at = this.want;
  }

  /**
   * Shows more of the lines a gap hides. The first gap opened in a file asks heelr for
   * every line of it, and the lines show when the answer comes.
   * @param {string} path
   * @param {{ from: number, to: number | null }} gap
   * @param {Context} cx
   */
  more(path, gap, cx) {
    const asked = path in this.view.shown;
    this.view.shown[path] = [...(this.view.shown[path] ?? []), ...reveal(gap)];
    this.lay(cx);
    if (!asked) this.refresh(cx, true);
    cx.notify();
  }

  /**
   * Draws every line of a file, or folds the lines far from a change again. The first
   * time, it asks heelr for every line of the file, and they show when the answer comes.
   * @param {string} path
   * @param {Context} cx
   */
  expand(path, cx) {
    const all = (this.view.all ??= {});
    const asked = path in all || path in this.view.shown || path in this.whole;
    all[path] = !all[path];
    this.lay(cx);
    if (!asked) this.refresh(cx, true);
    cx.notify();
  }

  /**
   * Shows another round. null is the latest.
   * @param {number | null} round
   * @param {Context} cx
   */
  go(round, cx) {
    this.round = round;
    this.shut = {};
    this.dismiss();
    this.refresh(cx);
    cx.notify();
  }

  /**
   * Opens the composer on a place, or closes it when it's already on that place.
   * @param {Place} place
   * @param {Context} cx
   */
  compose(place, cx) {
    const where = target(props(), spaces());
    if (samePlace(place, this.place) || !where || !this.diff) this.dismiss();
    else {
      this.dismiss();
      this.place = place;
      this.placed = { where, round: this.diff.round };
      this.showComposer = true;
      this.input.focus();
    }
    cx.notify();
  }

  /**
   * A click on a line of the diff. While the composer is open on a line of the round the
   * pane shows, a click on another line of that side makes a range of the two and keeps
   * the text. Any other click opens the composer on the line, or closes it there.
   * @param {string} path The file the line is drawn under.
   * @param {string} key
   * @param {Context} cx
   */
  pick(path, key, cx) {
    // A comment keeps its place while its text is changed, and a follow-up has none.
    if (!this.diff || this.editing || this.following) return;
    const steady =
      !this.sending && !movedOn(this.placed?.round ?? null, this.diff);
    /** @type {Place | null} */
    const range = steady ? extendPlace(this.diff, path, key, this.place) : null;
    if (range && !samePlace(range, this.place)) {
      this.place = range;
      this.showComposer = true;
      this.input.focus();
      cx.notify();
      return;
    }
    const place = range ?? placeOfRow(this.diff, path, key);
    if (place) this.compose(place, cx);
  }

  /**
   * Opens the composer on a pending comment, with its text, to change it.
   * @param {string} id
   * @param {Context} cx
   */
  edit(id, cx) {
    const where = target(props(), spaces());
    const pending = this.diff ? pendingComment(this.diff, id) : null;
    if (!where || !pending) return;
    this.dismiss();
    this.place = pending.place;
    this.placed = { where, round: pending.comment.round };
    this.editing = id;
    this.input.set_value(pending.comment.body);
    this.showComposer = true;
    this.input.focus();
    cx.notify();
  }

  /**
   * Opens the composer on the thread of a finding, or of a comment the worker answered,
   * with the text of your pending follow-up on it, or closes it when it's already on
   * that thread.
   * @param {string} id
   * @param {Context} cx
   */
  follow(id, cx) {
    const where = target(props(), spaces());
    const thread = this.diff ? followable(this.diff, id) : null;
    const open = this.following === id;
    if (!where || !thread || this.sending) return;
    this.dismiss();
    if (!open) {
      this.place = thread.place;
      this.placed = { where, round: thread.round };
      this.following = id;
      this.input.set_value(thread.pending?.body ?? "");
      this.showComposer = true;
      this.input.focus();
    }
    cx.notify();
  }

  /**
   * Removes your pending follow-up on a comment, at the second click on its row.
   * @param {string} id
   * @param {Context} cx
   */
  unfollow(id, cx) {
    const where = target(props(), spaces());
    if (!where || this.sending) return;
    if (this.removing !== `follow-up ${id}`) {
      this.removing = `follow-up ${id}`;
      cx.notify();
      return;
    }
    this.sending = true;
    cx.notify();
    cx.spawn(async (cx) => {
      const { result, failure } = await this.heelr(
        where,
        followUpArgs(where, id, null),
      );
      this.sending = false;
      this.removing = null;
      // The composer might be open on the follow-up that just went.
      if (result?.code === 0 && this.following === id) this.dismiss();
      this.notice =
        result?.code === 0
          ? followedUp(result.stdout)
          : result
            ? result.stderr.trim()
            : `couldn't run heelr: ${failure?.message ?? failure}`;
      this.refresh(cx, true);
      cx.notify();
    });
  }

  /**
   * Removes a pending comment, at the second click on its row.
   * @param {string} id
   * @param {Context} cx
   */
  remove(id, cx) {
    const where = target(props(), spaces());
    if (!where || this.sending) return;
    if (this.removing !== id) {
      this.removing = id;
      cx.notify();
      return;
    }
    this.sending = true;
    cx.notify();
    cx.spawn(async (cx) => {
      const { result, failure } = await this.heelr(
        where,
        changeArgs(where, id, null),
      );
      this.sending = false;
      this.removing = null;
      // The composer might be open on the comment that just went.
      if (result?.code === 0 && this.editing === id) this.dismiss();
      this.notice =
        result?.code === 0
          ? changedNote(result.stdout)
          : result
            ? result.stderr.trim()
            : `couldn't run heelr: ${failure?.message ?? failure}`;
      this.refresh(cx, true);
      cx.notify();
    });
  }

  /**
   * Marks the latest thing said in a comment's or a finding's thread, or takes the mark
   * off with a null `mark`.
   * @param {string} id
   * @param {string | null} mark
   * @param {Context} cx
   */
  giveMark(id, mark, cx) {
    const where = target(props(), spaces());
    if (!where || this.sending) return;
    this.sending = true;
    cx.notify();
    cx.spawn(async (cx) => {
      const { result, failure } = await this.heelr(
        where,
        markArgs(where, id, mark),
      );
      this.sending = false;
      // The mark shows on the comment, so only a refusal needs a line.
      if (result?.code !== 0)
        this.notice = result
          ? result.stderr.trim()
          : `couldn't run heelr: ${failure?.message ?? failure}`;
      this.refresh(cx, true);
      cx.notify();
    });
  }

  /**
   * Opens the submit bar, or closes it when it's already open.
   * @param {Context} cx
   */
  decide(cx) {
    const open = this.submitting;
    this.dismiss();
    if (!open && this.diff) {
      this.submitting = true;
      this.submitRound = this.diff.round;
      this.verdict = defaultVerdict(this.diff);
      this.body.focus();
    }
    cx.notify();
  }

  // Closes the composer and the submit bar, whichever is open. It isn't named `close`,
  // because the app calls a view's `close` when the copy itself closes.
  dismiss() {
    this.closeOpen();
    this.handle.focus();
  }

  // Closes the composer and the submit bar, and discards their text, without taking the
  // focus. A render can call it: the app refuses a render the focus, but not plain text.
  closeOpen() {
    this.place = null;
    this.placed = null;
    this.editing = null;
    this.following = null;
    this.removing = null;
    this.submitting = false;
    this.submitRound = null;
    this.verdict = null;
    this.sendError = null;
    this.notice = null;
    this.input.set_value("");
    this.body.set_value("");
  }

  /**
   * Submits the round the bar was opened on with the chosen verdict and what the bar says.
   * @param {Context} cx
   */
  submit(cx) {
    const where = target(props(), spaces());
    if (!where || !this.diff || this.submitRound === null || this.sending)
      return;
    if (!this.verdict) {
      this.sendError = "Choose a verdict first";
      cx.notify();
      return;
    }
    const round = this.submitRound;
    // The review the bar submits, taken now: the pane follows the active space, which can
    // change while the command runs.
    const review = {
      space: this.diff.space,
      worktree: this.diff.worktree,
      round,
    };
    const args = submitArgs(where, round, this.verdict, this.body.value());
    this.sending = true;
    this.sendError = null;
    cx.notify();
    cx.spawn(async (cx) => {
      const { result, failure } = await this.heelr(
        where,
        args,
        SUBMIT_TIMEOUT_MS,
      );
      this.sending = false;
      if (result?.code === 0) {
        if (this.submitting) this.dismiss();
        this.receipt = receipt(result.stdout, review);
        this.refresh(cx, true);
      } else {
        this.sendError = result
          ? result.stderr.trim()
          : `couldn't run heelr: ${failure?.message ?? failure}`;
      }
      cx.notify();
    });
  }

  /**
   * Adds the composer's text as a pending comment on its place, in the review and the round the
   * place was counted in. With `ask`, the worker is sent it now as a question. While the
   * composer is on a comment's thread, the text is a follow-up on that comment.
   * @param {Context} cx
   * @param {boolean} [ask]
   */
  send(cx, ask = false) {
    const body = this.input.value().trim();
    if (!this.place || !this.placed || !body || this.sending) return;
    const place = this.place;
    const { where, round } = this.placed;
    const editing = this.editing;
    const following = this.following;
    if (editing && ask) return;
    const args = following
      ? followUpArgs(where, following, body, ask)
      : editing
        ? changeArgs(where, editing, body)
        : commentArgs(where, round, place, body, ask);
    this.sending = true;
    this.asking = ask;
    this.sendError = null;
    cx.notify();
    cx.spawn(async (cx) => {
      const { result, failure } = await this.heelr(
        where,
        args,
        ask ? SUBMIT_TIMEOUT_MS : undefined,
      );
      this.sending = false;
      if (result?.code === 0) {
        // The engineer might have opened the composer elsewhere while this ran.
        if (samePlace(place, this.place) && following === this.following)
          this.dismiss();
        if (ask) this.notice = asked(result.stdout);
        if (editing) this.notice = changedNote(result.stdout);
        if (following) this.notice = followedUp(result.stdout);
        this.refresh(cx, true);
      } else {
        this.sendError = result
          ? result.stderr.trim()
          : `couldn't run heelr: ${failure?.message ?? failure}`;
      }
      cx.notify();
    });
  }

  /**
   * How many characters of a line of the diff fit on a row of the page.
   * @param {number} size The font size.
   * @param {number} gutter The width of a line number.
   */
  columns(size, gutter) {
    // The bar, both numbers, the sign, the gaps between the four parts, and room for the
    // scrollbar. A character of a fixed-width font is about 0.6 of its size wide.
    const taken = 4 + 2 * gutter + Math.ceil(charWidth(size)) + 30 + 24;
    return (this.width - taken) / (size * 0.62);
  }

  /**
   * Everything heelr holds about a finding or a comment, as a box under its row. Each
   * part's text is already cut into rows, so the box is as high as its row of the list.
   * @param {string} id
   * @param {{ label: string, rows: string[], colour?: string, code?: string, inked?: import("./logic.js").Run[][] }[]} parts
   * @param {Theme} t
   * @param {number} indent
   */
  detailBox(id, parts, t, indent) {
    return div()
      .w_full()
      .h(detailHeight(parts) + 2 * DETAIL_MARGIN)
      .flex_none()
      .pl(indent)
      .pr(12)
      .py(DETAIL_MARGIN)
      .child(
        v_flex()
          .id(`detail-${id}`)
          .size_full()
          .overflow_hidden()
          .p((DETAIL.around - 2) / 2)
          .gap(DETAIL.gap)
          .rounded(8)
          .border_1()
          .border_color(t.border)
          .bg(t.raised)
          .children(
            parts.map((part) =>
              v_flex()
                .flex_none()
                .child(
                  div()
                    .h(DETAIL.label)
                    .flex_none()
                    .truncate()
                    .text_size(11)
                    .text_color(part.colour ? t[part.colour] : t.muted)
                    .child(part.label),
                )
                .children(
                  part.rows.map((row, at) =>
                    part.inked
                      ? this.codeRow(part.inked[at], part.code === "added", t)
                      : div()
                          .h(DETAIL.row)
                          .flex_none()
                          .whitespace_nowrap()
                          .child(row || " "),
                  ),
                ),
            ),
          ),
      );
  }

  /**
   * A row of code in a finding's or a comment's box, in the file's colours. A line the
   * engineer suggests has the colour of an added line behind it.
   * @param {import("./logic.js").Run[]} runs
   * @param {boolean} added
   * @param {Theme} t
   */
  codeRow(runs, added, t) {
    return h_flex()
      .h(DETAIL.row)
      .flex_none()
      .px(6)
      .whitespace_nowrap()
      .font_family(
        /** @type {string | undefined} */ (settings().font_family) ??
          "JetBrains Mono",
      )
      .text_size(/** @type {number} */ (settings().font_size))
      .when(added, (el) => el.bg(`${ADDED}${TINT}`))
      .children(
        (runs.length > 0 ? runs : [{ text: " ", kind: null }]).map((run) =>
          run.kind
            ? div().flex_none().text_color(t[INK[run.kind]]).child(run.text)
            : div().flex_none().child(run.text),
        ),
      );
  }

  /**
   * What the composer offers on its place: the lines a suggestion would change, and
   * whether a follow-up on the thread is pending.
   * @param {Place} place
   * @param {import("../types/heelr").ReviewDiff} diff
   */
  composerOffer(place, diff) {
    const following = this.following;
    // A place counted in an earlier round has other lines than the pane shows, and a
    // follow-up is words on a thread, so neither offers lines to change.
    const block =
      following || movedOn(this.placed?.round ?? null, diff)
        ? null
        : suggestion(diff, place);
    const pending = following ? followable(diff, following)?.pending : null;
    return { block, pending: !!pending };
  }

  /**
   * The composer as two rows of the page: the box the text is typed in, and its buttons
   * under it, beside where you type. A row takes one click, so the pointer's place says
   * which button was clicked, as it does for the marks. The row also says what the
   * composer is doing, or why it couldn't.
   * @param {Place} place
   * @param {import("../types/heelr").ReviewDiff} diff
   * @param {Theme} t
   * @param {number} indent
   */
  composerRows(place, diff, t, indent) {
    const { block, pending } = this.composerOffer(place, diff);
    const buttons = composerButtons({
      editing: !!this.editing,
      pending,
      suggest: block !== null,
    });
    const failed = this.sendError !== null && !this.sending;
    const status = this.sending
      ? sendingLabel(this.asking)
      : (this.sendError ??
        composerHint(this.editing || this.following ? null : place));
    return [
      {
        key: "composer",
        height: COMPOSER,
        draw: () =>
          div()
            .w_full()
            .h(COMPOSER)
            .flex_none()
            .pl(indent)
            .pr(12)
            .py(8)
            .child(this.composerText(t)),
      },
      {
        key: "composer-buttons",
        height: COMPOSER_BUTTONS,
        draw: () =>
          h_flex()
            .id("composer-buttons")
            .w_full()
            .h(COMPOSER_BUTTONS)
            .flex_none()
            .pl(indent)
            .pr(12)
            .gap(COMPOSER_GAP)
            .items_center()
            .children(
              buttons.map((button) =>
                // The row's own click works out which button the pointer is on.
                this.push(button.label, t, null, button.go)
                  .w(button.width)
                  .flex()
                  .justify_center(),
              ),
            )
            .when(this.sending, (el) => el.child(spinner(t)))
            .child(
              div()
                .flex_1()
                .min_w(0)
                .truncate()
                .text_size(11)
                .text_color(
                  failed ? t.blocked : this.sending ? t.working : t.dim,
                )
                .child(status),
            ),
        click: (/** @type {Context} */ cx) => {
          const button = buttonAt(buttons, this.pointer, indent);
          if (!button || this.sending) return;
          if (button.name === "add") return this.send(cx);
          if (button.name === "ask") return this.send(cx, true);
          if (button.name === "suggest") {
            this.input.set_value(
              withSuggestion(this.input.value(), block ?? ""),
            );
            this.input.focus();
            return cx.notify();
          }
          this.dismiss();
          cx.notify();
        },
      },
    ];
  }

  /**
   * The box the composer's text is typed in.
   * @param {Theme} t
   */
  composerText(t) {
    return Textarea.new(this.input)
      .w_full()
      .h(COMPOSER - 16)
      .p(8)
      .rounded(8)
      .border_1()
      .border_color(this.typing ? t.accent : t.border)
      .bg(t.background)
      .text_size(12)
      .text_color(t.foreground);
  }

  /**
   * The composer's bar, at the foot of the page, for a comment whose text has no row of
   * the page to go under: one on a whole file, on the round, or on lines the page
   * doesn't show. It says what the comment is on, and holds the text and the buttons.
   * A comment on a line, and a follow-up, are typed in rows of the page instead.
   * @param {Place} place
   * @param {import("../types/heelr").ReviewDiff} diff
   * @param {Theme} t
   * @param {boolean} text
   */
  composer(place, diff, t, text) {
    const following = this.following;
    const { block, pending } = this.composerOffer(place, diff);
    return v_flex()
      .id("review-composer")
      .flex_none()
      .p(10)
      .gap(8)
      .border_t(1)
      .border_color(t.border)
      .bg(t.raised)
      .child(
        h_flex()
          .gap(10)
          .items_center()
          .child(
            div()
              .flex_1()
              .min_w(0)
              .truncate()
              .text_size(11)
              .text_color(t.muted)
              .child(
                following
                  ? followLabel(following, !!pending)
                  : this.editing
                    ? editLabel(
                        this.editing,
                        placeLabel(
                          place,
                          this.placed?.round ?? diff.round,
                          diff.round,
                        ),
                      )
                    : placeLabel(
                        place,
                        this.placed?.round ?? diff.round,
                        diff.round,
                      ),
              ),
          )
          .when(this.sending, (el) => el.child(spinner(t)))
          .child(
            div()
              .flex_none()
              .text_size(11)
              .text_color(this.sending ? t.working : t.dim)
              .child(
                this.sending
                  ? sendingLabel(this.asking)
                  : composerHint(this.editing || following ? null : place),
              ),
          ),
      )
      .when(text, (el) => el.child(this.composerText(t)))
      .when(this.sendError !== null, (el) =>
        el.child(
          div()
            .whitespace_normal()
            .text_color(t.blocked)
            .child(this.sendError ?? ""),
        ),
      )
      .child(
        h_flex()
          .gap(8)
          .items_center()
          .child(div().flex_1())
          .when(block !== null, (el) =>
            el.child(
              this.push("± Suggest a change", t, () => {
                this.input.set_value(
                  withSuggestion(this.input.value(), block ?? ""),
                );
                this.input.focus();
              }),
            ),
          )
          .child(
            this.push("Cancel", t, (_event, cx) => {
              this.dismiss();
              cx.notify();
            }),
          )
          .when(!this.editing, (el) =>
            el.child(
              this.push("Ask the worker now", t, (_event, cx) =>
                this.send(cx, true),
              ),
            ),
          )
          .child(
            this.push(
              this.editing
                ? "Save comment"
                : pending
                  ? "Save follow-up"
                  : "Add to review",
              t,
              (_event, cx) => this.send(cx),
              true,
            ),
          ),
      );
  }

  /**
   * A finding or a comment as one line, which a click opens and closes.
   * @param {string} id The element's id.
   * @param {{ label: string, colour: string, summary: string, verdict?: string, place?: string, waits?: boolean, emoji?: string }} row
   * @param {boolean} chosen
   * @param {Theme} t
   * @param {number} indent
   */
  note(id, row, chosen, t, indent) {
    return (
      h_flex()
        .id(id)
        .w_full()
        .h(26)
        .flex_none()
        .gap(10)
        .pl(indent)
        .pr(12)
        .items_center()
        .cursor_pointer()
        .bg(chosen ? t.selected : t.raised)
        .hover((el) => el.bg(t.hover))
        .when(row.waits === true, (el) => el.child(spinner(t)))
        .child(div().flex_none().text_color(t[row.colour]).child(row.label))
        .when(row.verdict !== undefined, (el) =>
          el.child(
            div()
              .flex_none()
              .text_color(t.muted)
              .child(row.verdict ?? ""),
          ),
        )
        .when(row.place !== undefined, (el) =>
          el.child(
            div()
              .flex_none()
              .text_color(t.dim)
              .child(row.place ?? ""),
          ),
        )
        // The text takes the room it needs and no more, so the emoji sits at its end, and
        // a long text is cut before it.
        .child(div().flex_initial().min_w(0).truncate().child(row.summary))
        .when(!!row.emoji, (el) =>
          el.child(
            div()
              .flex_none()
              .child(row.emoji ?? ""),
          ),
        )
    );
  }

  /**
   * A row that a click acts on, with one line of text: a gap, or what a file offers.
   * @param {string} id
   * @param {string} mark
   * @param {string} label
   * @param {Theme} t
   * @param {number} indent
   */
  action(id, mark, label, t, indent) {
    return h_flex()
      .id(id)
      .w_full()
      .h(28)
      .flex_none()
      .pl(indent)
      .pr(12)
      .gap(8)
      .items_center()
      .text_size(11)
      .text_color(t.muted)
      .cursor_pointer()
      .hover((el) => el.bg(t.hover).text_color(t.foreground))
      .child(div().flex_none().child(mark))
      .child(div().flex_1().min_w(0).truncate().child(label));
  }

  /**
   * The rows of the page's list for one item of the page: the item, and under it
   * whatever is open on it.
   * @param {PageItem} item
   * @param {import("../types/heelr").ReviewDiff} diff
   * @param {Theme} t
   * @param {number} size The font size.
   * @param {number} gutter The width of a line number.
   * @returns {Line[]}
   */
  item(item, diff, t, size, gutter) {
    const height = rowHeight(size);
    const key = `${item.kind}|${item.path}|${item.key}`;
    if (item.kind === "gap")
      return [
        {
          key,
          draw: () =>
            this.action(
              key,
              item.count === null ? "▾" : "↕",
              gapLabel(item),
              t,
              14,
            ),
          click: (cx) => this.more(item.path, item, cx),
        },
      ];
    if (item.kind === "cut")
      return [
        {
          key,
          draw: () =>
            this.action(
              key,
              "▾",
              `Show more of this file · ${item.count} more row${item.count === 1 ? "" : "s"}`,
              t,
              14,
            ),
          click: (cx) => {
            this.view.caps[item.path] = raised(this.view.caps[item.path]);
            this.lay(cx);
            cx.notify();
          },
        },
      ];
    if (item.kind === "hunk" || item.kind === "message" || item.kind === "note")
      return [
        {
          key,
          draw: () =>
            div()
              .w_full()
              .h(height)
              .flex_none()
              .px(14)
              .truncate()
              .text_size(11)
              .text_color(t.dim)
              .child(item.text),
        },
      ];
    if (item.kind === "finding" || item.kind === "comment") {
      // One that says its place sits on no row, so it's drawn at the page's edge.
      const indent =
        item.place === undefined
          ? 2 * gutter + Math.ceil(charWidth(size)) + 43
          : 14;
      const chosen = this.at === key;
      return this.chosen(
        { key, draw: () => this.note(key, item, chosen, t, indent) },
        item.id,
        item.kind === "finding",
        diff,
        t,
        indent,
      );
    }
    const text = wrap(item.text, this.columns(size, gutter));
    return [
      {
        key,
        height: text.length * height,
        draw: () => this.line(key, item, text, diff, t, size, gutter),
        click: (cx) => this.pick(item.path, item.key, cx),
      },
    ];
  }

  /**
   * The row of a finding or a comment with what a click on it does, and under it
   * everything heelr holds about it, until a click on the row closes that.
   * @param {Line} row
   * @param {string} id
   * @param {boolean} finding Whether it's a finding, and not a comment.
   * @param {import("../types/heelr").ReviewDiff} diff
   * @param {Theme} t
   * @param {number} indent
   * @returns {Line[]}
   */
  chosen(row, id, finding, diff, t, indent) {
    const open = !this.shut[id];
    const parts = finding ? detail(diff, id) : commentDetail(diff, id);
    const marks = markRows(diff, id);
    const own = finding ? [] : commentButtons(diff, id, this.removing === id);
    const follows = followButtons(
      diff,
      id,
      this.removing === `follow-up ${id}`,
    );
    const size = /** @type {number} */ (settings().font_size);
    const laid = detailRows(parts, this.width - indent - 12, charWidth(size));
    return [
      {
        ...row,
        note: { id, finding },
        click: (cx) => {
          if (open) this.shut[id] = true;
          else delete this.shut[id];
          // The box opens under the row, which can be under the foot of the screen.
          if (!open) {
            const at = this.rows.findIndex((other) => other.key === row.key);
            this.reveal = { row: at + 1, at: "top" };
          }
          cx.notify();
        },
      },
      ...(open
        ? [
            {
              key: `detail|${row.key}`,
              height: detailHeight(laid) + 2 * DETAIL_MARGIN,
              draw: () => this.detailBox(id, laid, t, indent),
            },
          ]
        : []),
      // A pending comment can be changed, and removed with a second click until the
      // worker answers it. The two are one row, so the pointer's place says which was
      // clicked.
      ...(open && own.length > 0
        ? [
            {
              key: `edit|${row.key}`,
              draw: () => this.buttons(`edit|${row.key}`, own, t, indent),
              click: (/** @type {Context} */ cx) => {
                const button = buttonAt(own, this.pointer, indent);
                if (button?.name === "edit") this.edit(id, cx);
                if (button?.name === "remove") this.remove(id, cx);
              },
            },
          ]
        : []),
      // A finding, or an answer of the worker's, can be marked, and a click on its mark
      // takes it off. The three are one row, so the pointer's place says which was clicked.
      ...(open && marks.length > 0
        ? [
            {
              key: `marks|${row.key}`,
              draw: () => this.marks(`marks|${row.key}`, marks, t, indent),
              click: (/** @type {Context} */ cx) => {
                const mark = markAt(marks, this.pointer, indent);
                if (!mark) return;
                const name = mark.given ? null : mark.name;
                // The composer opens first, because it closes whatever was open.
                const elsewhere =
                  this.following === id ? "" : this.input.value();
                if (this.following !== id && opensFollowUp(name, elsewhere))
                  this.follow(id, cx);
                this.giveMark(id, name, cx);
              },
            },
          ]
        : []),
      // What you say next goes on the thread's own id, and its text is typed here.
      ...(open && follows.length > 0
        ? [
            {
              key: `follow|${row.key}`,
              draw: () => this.buttons(`follow|${row.key}`, follows, t, indent),
              click: (/** @type {Context} */ cx) => {
                const button = buttonAt(follows, this.pointer, indent);
                if (button?.name === "follow") this.follow(id, cx);
                if (button?.name === "remove") this.unfollow(id, cx);
              },
            },
          ]
        : []),
      ...(open && this.following === id && this.place
        ? this.composerRows(this.place, diff, t, indent)
        : []),
    ];
  }

  /**
   * A row of buttons under a comment or a finding, side by side. A row of the page takes
   * one click, so the buttons have no handler, and the row's click asks [`buttonAt`]
   * which one the pointer is on.
   * @param {string} id
   * @param {{ label: string, width: number }[]} buttons
   * @param {Theme} t
   * @param {number} indent
   */
  buttons(id, buttons, t, indent) {
    return h_flex()
      .id(id)
      .w_full()
      .h(34)
      .flex_none()
      .pl(indent)
      .pr(12)
      .gap(COMPOSER_GAP)
      .items_center()
      .children(
        buttons.map((button) =>
          this.push(button.label, t, null)
            .w(button.width)
            .flex()
            .justify_center(),
        ),
      );
  }

  /**
   * The marks a finding or an answer can be given, side by side on one row as the emoji
   * alone, with the one given picked out. A hover says what a mark means.
   * @param {string} id
   * @param {ReturnType<typeof markRows>} marks
   * @param {Theme} t
   * @param {number} indent
   */
  marks(id, marks, t, indent) {
    return h_flex()
      .id(id)
      .w_full()
      .h(30)
      .flex_none()
      .pl(indent)
      .items_center()
      .text_size(11)
      .children(
        marks.map((mark) =>
          h_flex()
            .id(`${id}|${mark.name}`)
            .w(MARK_WIDTH)
            .h(24)
            .flex_none()
            .justify_center()
            .items_center()
            .rounded(4)
            .cursor_pointer()
            .when(mark.given, (el) => el.bg(t.selected))
            .hover((el) => el.bg(t.hover))
            .tooltip(mark.label)
            .child(mark.emoji),
        ),
      );
  }

  /**
   * A line of the diff: its two numbers, its sign, and its text on as many rows as it
   * takes.
   * @param {string} id
   * @param {Extract<PageItem, { old: string }>} item
   * @param {string[]} text The line's text, cut into the rows it's drawn on.
   * @param {import("../types/heelr").ReviewDiff} diff
   * @param {Theme} t
   * @param {number} size
   * @param {number} gutter
   */
  line(id, item, text, diff, t, size, gutter) {
    const height = rowHeight(size);
    // A place counted in an earlier round is on another row of this one, or on none.
    const composing =
      !movedOn(this.placed?.round ?? null, diff) &&
      inPlace(diff, item.path, item.key, this.place);
    const number = (/** @type {string} */ text) =>
      div().w(gutter).flex_none().text_right().text_color(t.dim).child(text);
    /** @type {[Color, string]} */
    const [bar, sign] =
      item.kind === "added"
        ? [ADDED, "+"]
        : item.kind === "removed"
          ? [REMOVED, "−"]
          : [t.background, " "];
    return h_flex()
      .id(id)
      .w_full()
      .h(text.length * height)
      .flex_none()
      .gap(10)
      .items_start()
      .font_family(
        /** @type {string | undefined} */ (settings().font_family) ??
          "JetBrains Mono",
      )
      .text_size(size)
      .border_l(4)
      .border_color(composing ? t.accent : bar)
      .cursor_pointer()
      .when(item.kind === "added", (el) => el.bg(`${ADDED}${TINT}`))
      .when(item.kind === "removed", (el) => el.bg(`${REMOVED}${TINT}`))
      .when(composing, (el) => el.bg(t.selected))
      .hover((el) => el.bg(t.hover))
      .child(number(item.old))
      .child(number(item.new))
      .child(
        div()
          .w(Math.ceil(charWidth(size)))
          .flex_none()
          .text_color(bar)
          .child(sign),
      )
      .child(
        v_flex()
          .flex_1()
          .min_w(0)
          .children(
            this.ink(id, item, text).map((runs) =>
              h_flex()
                .h(height)
                .flex_none()
                .whitespace_nowrap()
                .children(
                  runs.map((run) =>
                    run.kind
                      ? div()
                          .flex_none()
                          .text_color(t[INK[run.kind]])
                          .child(run.text)
                      : div().flex_none().child(run.text),
                  ),
                ),
            ),
          ),
      );
  }

  /**
   * A line's runs of colour on each row it's drawn on. A line is read once, because the
   * list draws its rows again at every frame of a scroll.
   * @param {string} id The row's key.
   * @param {Extract<PageItem, { old: string }>} item
   * @param {string[]} text The line's text, cut into the rows it's drawn on.
   */
  ink(id, item, text) {
    let runs = this.inked.get(id);
    if (!runs) {
      runs = tokens(item.text, languageOf(item.path));
      this.inked.set(id, runs);
    }
    // A row that is only spaces still needs a character to be a row.
    return runRows(runs, text).map((row) =>
      row.length > 0 ? row : [{ text: " ", kind: null }],
    );
  }

  /**
   * A row of the list of files: a folder, or a file with its letter and its counts.
   * @param {TreeRow} row
   * @param {Theme} t
   */
  treeRow(row, t) {
    // A name too long for the list shows its start and its end.
    const name = middle(row.name, nameRoom(this.sideWidth, row));
    const base = h_flex()
      .id(row.key)
      .w_full()
      .h(SIDE_ROW)
      .flex_none()
      .gap(6)
      .pl(10 + row.depth * SIDE.indent)
      .pr(12)
      .items_center()
      .cursor_pointer()
      // The row shows the end of a path, and a long one cut in its middle.
      .tooltip(row.path)
      .hover((el) => el.bg(t.hover));
    if (row.kind === "folder")
      return base
        .text_color(t.muted)
        .child(
          div()
            .w(12)
            .flex_none()
            .child(row.open ? "▾" : "▸"),
        )
        .child(div().flex_1().min_w(0).truncate().child(name));
    const shown = row.path === this.file;
    const count = (/** @type {number} */ n, /** @type {Color} */ colour) =>
      div().flex_none().text_size(11).text_color(colour).child(String(n));
    return base
      .border_l(2)
      .border_color(shown ? t.accent : "#00000000")
      .when(shown, (el) => el.bg(t.selected))
      .child(
        div()
          .w(12)
          .flex_none()
          .text_size(11)
          .text_color(
            row.mark === "A" ? t.ansi2 : row.mark === "D" ? t.ansi1 : t.blocked,
          )
          .child(row.mark),
      )
      .child(
        div()
          .flex_1()
          .min_w(0)
          .truncate()
          .text_color(row.viewed && !shown ? t.dim : t.foreground)
          .when(shown, (el) => el.font_semibold())
          .child(name),
      )
      .when(row.comments > 0, (el) => el.child(count(row.comments, t.accent)))
      .when(row.findings > 0, (el) => el.child(count(row.findings, t.blocked)))
      .when(row.viewed, (el) =>
        el.child(div().flex_none().text_size(11).text_color(t.idle).child("✓")),
      );
  }

  /**
   * The list of files, and under it every finding and comment: what each row draws and
   * what a click on it does.
   * @param {import("../types/heelr").ReviewDiff} diff
   * @param {Theme} t
   * @returns {Line[]}
   */
  side(diff, t) {
    const heading = (
      /** @type {string} */ key,
      /** @type {string} */ title,
      /** @type {string} */ right,
    ) => ({
      key,
      draw: () =>
        h_flex()
          .w_full()
          .h(SIDE_ROW)
          .flex_none()
          .px(12)
          .items_center()
          .text_size(11)
          .text_color(t.muted)
          .child(div().flex_1().font_semibold().child(title))
          .child(div().flex_none().child(right)),
    });
    const threads = threadRows(diff);
    /** @type {Line[]} */
    const rows = [
      heading(
        "files",
        "FILES",
        progress(this.stamps, this.viewed).toUpperCase(),
      ),
      {
        key: "general",
        draw: () =>
          h_flex()
            .id("general")
            .w_full()
            .h(SIDE_ROW)
            .flex_none()
            .gap(6)
            .pl(10)
            .pr(12)
            .items_center()
            .cursor_pointer()
            .border_l(2)
            .border_color(this.file === null ? t.accent : "#00000000")
            .when(this.file === null, (el) => el.bg(t.selected))
            .hover((el) => el.bg(t.hover))
            .child(div().w(12).flex_none().text_color(t.muted).child("≡"))
            .child(
              div().flex_1().min_w(0).truncate().child("General comments"),
            ),
        click: (cx) => this.show(null, cx),
      },
      ...tree(diff, {
        filter: this.filter.value(),
        closed: this.closed,
        viewed: this.viewed,
        stamps: this.stamps,
      }).map((row) => ({
        key: row.key,
        draw: () => this.treeRow(row, t),
        click: (/** @type {Context} */ cx) => {
          if (row.kind === "file") return this.show(row.path, cx);
          this.closed[row.path] = row.open;
          cx.notify();
        },
      })),
    ];
    if (threads.length > 0)
      rows.push(heading("threads", "THREADS", String(threads.length)));
    for (const row of threads)
      rows.push({
        key: row.key,
        draw: () =>
          h_flex()
            .id(row.key)
            .w_full()
            .h(SIDE_ROW)
            .flex_none()
            .gap(8)
            .pl(10)
            .pr(12)
            .items_center()
            .cursor_pointer()
            .hover((el) => el.bg(t.hover))
            .when("waits" in row && row.waits === true, (el) =>
              el.child(spinner(t)),
            )
            .child(
              div()
                .flex_none()
                .text_size(11)
                .text_color(t[row.colour])
                .child(row.id),
            )
            .child(
              div()
                .flex_initial()
                .min_w(0)
                .truncate()
                .text_color(t.muted)
                .child(row.summary),
            )
            .when("emoji" in row && row.emoji !== "", (el) =>
              el.child(
                div()
                  .flex_none()
                  .text_size(11)
                  .child("emoji" in row ? row.emoji : ""),
              ),
            ),
        click: (cx) => this.open(row, cx),
      });
    return rows;
  }

  /**
   * A Markdown file as a document, with the colour of a change behind each line the
   * round added or removed. Until heelr has printed every line of the file, it says so.
   * @param {string} path
   * @param {ReturnType<typeof renderedDoc>} doc
   * @param {Theme} t
   */
  document(path, doc, t) {
    const box = div()
      .id("review-document")
      .flex_1()
      .min_h(0)
      .overflow_y_scrollbar()
      .px(24)
      .py(16);
    if (!doc)
      return box.child(
        div().text_color(t.dim).child("Getting the document ready"),
      );
    let view = TextView.markdown(`document-${path}`, doc.source).selectable(
      true,
    );
    for (const mark of doc.marks)
      view = view.highlight_range(
        mark.start,
        mark.end,
        `${mark.kind === "added" ? ADDED : REMOVED}${TINT}`,
      );
    return box.child(view);
  }

  /**
   * The bar over a file's rows: what the file is, where it is among the round's, and
   * the buttons that move on from it. Over the round's page, it offers a comment on the
   * round.
   * @param {import("../types/heelr").ReviewDiff} diff
   * @param {Theme} t
   */
  fileBar(diff, t) {
    const bar = h_flex()
      .h(40)
      .flex_none()
      .px(12)
      .gap(10)
      .items_center()
      .bg(t.raised)
      .border_b(1)
      .border_color(t.border);
    const path = this.file;
    const file = diff.files.find((f) => f.path === path);
    if (path === null || !file)
      return bar
        .child(div().flex_1().font_semibold().child("General comments"))
        .child(
          this.push("Comment on the round", t, (_event, cx) =>
            this.compose(placeOfFile(null), cx),
          ),
        );
    const row = fileRows(diff).find((listed) => listed.path === path);
    const viewed = isViewed(this.stamps, this.viewed, path);
    const added = file.added ?? 0;
    const deleted = file.deleted ?? 0;
    return bar
      .child(
        div()
          .flex_none()
          .text_size(11)
          .text_color(
            row?.mark === "A"
              ? t.ansi2
              : row?.mark === "D"
                ? t.ansi1
                : t.blocked,
          )
          .child(row?.mark ?? ""),
      )
      .child(
        div().flex_1().min_w(0).truncate().font_semibold().child(file.path),
      )
      .when(canExpand(file) && !showsRendered(file, this.markdown), (el) =>
        el.child(
          this.link(
            this.view.all?.[path] ? "Fold unchanged lines" : "Expand all lines",
            t,
            (_event, cx) => this.expand(path, cx),
          ),
        ),
      )
      .child(
        div().flex_none().text_size(11).text_color(ADDED).child(`+${added}`),
      )
      .child(
        div()
          .flex_none()
          .text_size(11)
          .text_color(REMOVED)
          .child(`−${deleted}`),
      )
      .when(languageOf(path) === "markdown" && !file.binary, (el) =>
        el.children(
          ["source", "rendered"].map((mode) =>
            this.push(
              mode === "source" ? "Source" : "Rendered",
              t,
              (_event, cx) => {
                this.markdown = mode;
                cx.notify();
              },
              false,
              this.markdown === mode,
            ),
          ),
        ),
      )
      .child(this.link("‹ Prev", t, (_event, cx) => this.step(true, cx)))
      .child(
        div()
          .flex_none()
          .text_size(11)
          .text_color(t.muted)
          .child(position(this.order, path)),
      )
      .child(this.link("Next ›", t, (_event, cx) => this.step(false, cx)))
      .child(
        this.link("Comment on file", t, (_event, cx) =>
          this.compose(placeOfFile(path), cx),
        ),
      )
      .child(
        this.push(viewed ? "☑ Viewed" : "☐ Viewed", t, (_event, cx) =>
          this.setViewed(!viewed, false, cx),
        ),
      )
      .child(
        this.push("Viewed & next ›", t, (_event, cx) =>
          this.setViewed(true, true, cx),
        ),
      );
  }

  /** @param {Context} cx */
  render(cx) {
    // Only the review on screen is drawn, which is how the timer knows it's this one.
    this.drawnAt = Date.now();
    const t = colours();
    // What the composer comments on, read once so the composer is drawn for one place.
    const place = this.place;
    const where = target(props(), spaces());
    // Herdr renders again when the shown space changes. Ask for the new space at once.
    if (where && this.key(where) !== this.asked) this.refresh(cx);

    const root = v_flex()
      .id("heelr-review")
      .size_full()
      .min_h(0)
      .track_focus(this.handle)
      // A press anywhere in the pane gives it the keys, so paging works after one. A
      // field you type in keeps them.
      .on_mouse_down("left", () => this.attend())
      .on_key_down((event, cx) => {
        if (event.key === "escape" && (this.place || this.submitting)) {
          this.dismiss();
          cx.stop_propagation();
          cx.notify();
          return;
        }
        // Every other key belongs to the text while you type.
        if (this.typing) return;
        const key = pageKey(event.key, event.modifiers);
        const [offset, viewport] = [
          this.scroll.offset().y,
          this.scroll.viewport_size().height,
        ];
        const keys = this.rows.map((row) => row.key);
        // At the foot of a file the page draws part of, a page down shows more of it.
        if (
          this.file !== null &&
          showsMore(key, keys, this.drawn(), offset, viewport)
        ) {
          this.view.caps[this.file] = raised(this.view.caps[this.file]);
          this.lay(cx);
          cx.stop_propagation();
          cx.notify();
          return;
        }
        const to = scrollTo(key, this.drawn(), offset, viewport);
        if (to !== null) {
          this.scroll.scroll_to_item(to, "top");
          cx.stop_propagation();
          cx.notify();
          return;
        }
        const action = keyAction(event.key, event.modifiers);
        if (action === null) return;
        if (action === "markdown") {
          this.markdown = this.markdown === "source" ? "rendered" : "source";
          cx.notify();
        } else if (action === "viewed") this.setViewed(true, true, cx);
        else if (action === "file" || action === "file-back")
          this.step(action === "file-back", cx);
        else this.jump(action === "note-back", cx);
        cx.stop_propagation();
      })
      .bg(t.background)
      .text_color(t.foreground)
      .text_size(13);
    const chip = (/** @type {string} */ text) =>
      div()
        .flex_none()
        .px(8)
        .py(2)
        .rounded(10)
        .border_1()
        .border_color(t.border)
        .text_size(11)
        .text_color(t.muted)
        .child(text);
    const header = (/** @type {string} */ name) =>
      h_flex()
        .h(44)
        .flex_none()
        .px(14)
        .gap(10)
        .items_center()
        .border_b(1)
        .border_color(t.border)
        .child(
          div()
            .flex_none()
            .font_semibold()
            .child(name || "Review"),
        );
    const message = (/** @type {string} */ text, /** @type {Color} */ colour) =>
      div().p(14).text_color(colour).child(text);

    if (!where) return root.child(header("")).child(message("No space", t.dim));
    if (!this.diff) {
      const round =
        this.round === null
          ? header("")
          : header("")
              .child(chip(`Round ${this.round}`))
              .child(div().flex_1())
              .child(this.button("latest", t, null));
      return root
        .child(round)
        .child(
          this.error
            ? message(this.error, t.blocked)
            : message("Asking heelr", t.dim),
        );
    }

    const diff = this.diff;
    const size = /** @type {number} */ (settings().font_size);
    const gutter = Math.ceil(this.wide * charWidth(size)) + 2;
    const shown = diff.files.find((file) => file.path === this.file);
    const rendered = showsRendered(shown, this.markdown);
    // A finding or a comment chosen under `THREADS` can be past the rows a long file's
    // page draws, so the page draws as many as it takes. A held file's rows aren't here
    // yet, so it waits for them.
    const refused = refusedStill(shown, this.view.refused ?? null);
    this.view.refused = refused;
    const awaits = awaitsRows(shown, refused);
    if (this.want !== null && this.wanted && shown && !awaits) {
      const cap = capShowing(
        diff,
        shown.path,
        this.view,
        this.wanted.id,
        this.wanted.finding,
      );
      if (cap !== null) {
        this.view.caps[shown.path] = cap;
        this.lay(cx);
      }
    }
    // heelr leaves the largest files' rows out of a large round, and sends a file's when
    // it's asked for by name.
    const rowsOf = rowsWanted(shown, this.rowsOf, refused);
    if (rowsOf !== this.rowsOf) {
      this.rowsOf = rowsOf;
      this.refresh(cx, true);
    }
    // A document needs every line of its file, which heelr prints when asked.
    if (shown && needsWhole(shown, this.markdown) && !this.whole[shown.path]) {
      this.whole[shown.path] = true;
      this.refresh(cx, true);
    }
    const doc = shown && rendered ? (this.docs.get(shown) ?? null) : null;
    // Its document is made once, in a task, and drawn when it's there.
    if (shown && rendered && !this.docs.has(shown) && this.docOf !== shown) {
      const file = shown;
      this.docOf = file;
      cx.spawn(async (cx) => {
        await cx.sleep(0);
        this.docs.set(file, renderedDoc(file));
        if (this.docOf === file) this.docOf = null;
        cx.notify();
      });
    }
    // The composer's text is under the last line it covers. A place counted in an
    // earlier round is on other rows of this one.
    // A follow-up's text is under its comment's box, which `chosen` draws.
    const under =
      rendered || this.following || movedOn(this.placed?.round ?? null, diff)
        ? -1
        : composerAt(diff, this.items, place);
    const indent = 2 * gutter + Math.ceil(charWidth(size)) + 43;
    const rows = rendered
      ? []
      : this.items.flatMap((item, index) => [
          ...this.item(item, diff, t, size, gutter),
          ...(index === under && place
            ? this.composerRows(place, diff, t, indent)
            : []),
        ]);
    const clicks = new Map(rows.map((row) => [row.key, row.click]));
    const line = rowHeight(size);
    this.rows = rows;
    // A held file's rows have arrived, so its page starts at its top, wherever the page
    // before it was scrolled to.
    if (shown && awaits) this.awaited = shown.path;
    else {
      if (shown && shown.path === this.awaited)
        this.reveal = { row: 0, at: "top" };
      this.awaited = null;
    }
    // A finding chosen in the list under the files is a row of the page it's on.
    const wanted =
      this.want === null
        ? -1
        : this.rows.findIndex((row) => row.key === this.want);
    if (wanted >= 0) this.reveal = { row: wanted, at: "center" };
    // A held file has no such row until its rows arrive, so the choice is kept for then.
    if (!awaits) this.want = null;
    // The list scrolls only as far as it takes to show the row it's asked for.
    const typed = rows.findIndex((row) => row.key === "composer");
    if (this.showComposer && typed >= 0)
      this.reveal = { row: typed, at: "top" };
    this.showComposer = false;
    // The row to show is asked for once the list has it: a box that just opened is a
    // row the list didn't have when the click came.
    if (this.reveal && this.reveal.row < rows.length)
      this.scroll.scroll_to_item(this.reveal.row, this.reveal.at);
    this.reveal = null;
    this.heights = rows.map(
      (row) =>
        row.height ??
        HEIGHTS.find(([start]) => row.key.startsWith(start))?.[1] ??
        line,
    );
    const heights = this.heights;
    const side = this.side(diff, t);
    const sideClicks = new Map(side.map((row) => [row.key, row.click]));
    const went = this.receipt ? receiptLine(this.receipt, diff) : null;

    return (
      root
        .child(
          header(diff.worktree)
            .child(chip(`Round ${diff.round}`))
            .child(
              div()
                .flex_1()
                .min_w(0)
                .truncate()
                .text_size(11)
                .text_color(t.muted)
                .child(headline(diff)),
            )
            .when(diff.round > 1, (el) =>
              el.child(this.button("earlier", t, diff.round - 1)),
            )
            .when(this.round !== null, (el) =>
              el.child(this.button("latest", t, null)),
            )
            .child(
              this.push("?", t, (_event, cx) => {
                this.help = !this.help;
                cx.notify();
              }),
            )
            .child(
              this.push(
                "Submit review",
                t,
                (_event, cx) => this.decide(cx),
                true,
              ),
            ),
        )
        // The bar opens under the header, beside `Submit review`, where the eye already is.
        .when(this.submitting, (el) =>
          el.child(
            v_flex()
              .flex_none()
              .p(10)
              .gap(6)
              .border_b(1)
              .border_color(t.border)
              .child(
                h_flex()
                  .gap(10)
                  .items_center()
                  .child(
                    div()
                      .flex_1()
                      .min_w(0)
                      .truncate()
                      .text_size(11)
                      .text_color(t.muted)
                      .child(submitLabel(diff)),
                  )
                  .child(
                    h_flex()
                      .flex_none()
                      .gap(6)
                      .text_size(11)
                      .text_color(t.dim)
                      .when(this.sending, (el) => el.child(spinner(t)))
                      .child(
                        this.sending
                          ? "Submitting the round, which can take up to a minute"
                          : submitHint(this.verdict),
                      ),
                  ),
              )
              .child(
                h_flex()
                  .gap(8)
                  .items_center()
                  .children(
                    VERDICTS_TO_GIVE.map((verdict) =>
                      div()
                        .id(`verdict-${verdict.name}`)
                        .flex_none()
                        .px(8)
                        .py(2)
                        .rounded(6)
                        .border_1()
                        .border_color(
                          this.verdict === verdict.name ? t.accent : t.border,
                        )
                        .text_size(11)
                        .text_color(
                          this.verdict === verdict.name
                            ? t.foreground
                            : t.muted,
                        )
                        .when(this.verdict === verdict.name, (el) =>
                          el.bg(t.selected),
                        )
                        .cursor_pointer()
                        .hover((el) => el.bg(t.hover))
                        .on_click((_event, cx) => {
                          if (this.sending) return;
                          this.verdict = verdict.name;
                          this.sendError = null;
                          this.body.focus();
                          cx.notify();
                        })
                        .child(verdict.label),
                    ),
                  )
                  .child(div().flex_1())
                  .child(
                    this.push(
                      this.sending ? "Submitting…" : "Submit it",
                      t,
                      (_event, cx) => this.submit(cx),
                      true,
                    ),
                  ),
              )
              .child(
                div()
                  .id("review-submit-body")
                  .h(32)
                  .px(10)
                  .flex()
                  .items_center()
                  .rounded(8)
                  .border_1()
                  .border_color(this.typing ? t.accent : t.border)
                  .cursor_text()
                  .child(
                    Input.new(this.body)
                      .h_full()
                      .text_size(12)
                      .text_color(t.foreground),
                  ),
              )
              .when(agreedWarning(diff, this.verdict) !== null, (el) =>
                el.child(
                  div()
                    .whitespace_normal()
                    .text_color(t.blocked)
                    .child(agreedWarning(diff, this.verdict) ?? ""),
                ),
              )
              .when(this.sendError !== null, (el) =>
                el.child(
                  div()
                    .whitespace_normal()
                    .text_color(t.blocked)
                    .child(this.sendError ?? ""),
                ),
              ),
          ),
        )
        // Where a submission went shows in the bar's place, beside `Submit review`, so
        // it's plain that the submission happened. The bar hides it while it's open.
        .when(!this.submitting && went !== null, (el) =>
          el.child(
            h_flex()
              .id("review-sent")
              .flex_none()
              .px(10)
              .py(6)
              .gap(10)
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
                      .whitespace_normal()
                      .text_size(12)
                      .text_color(t.foreground)
                      .child(went?.said ?? ""),
                  )
                  .when((went?.did ?? "") !== "", (el) =>
                    el.child(
                      div()
                        .truncate()
                        .text_size(11)
                        .text_color(t.muted)
                        .child(went?.did ?? ""),
                    ),
                  ),
              )
              .child(
                this.push("Dismiss", t, (_event, cx) => {
                  this.receipt = null;
                  cx.notify();
                }),
              ),
          ),
        )
        .when(this.help, (el) =>
          el.child(
            v_flex()
              .id("review-help")
              .flex_none()
              .px(14)
              .py(8)
              .gap(2)
              .border_b(1)
              .border_color(t.border)
              .bg(t.raised)
              .text_size(11)
              .children(
                KEYS.map(([keys, does]) =>
                  h_flex()
                    .gap(10)
                    .child(div().w(140).flex_none().child(keys))
                    .child(div().flex_1().text_color(t.muted).child(does)),
                ),
              ),
          ),
        )
        .child(
          div()
            .flex_1()
            .min_h(0)
            // While a submission runs, the round is dimmed and takes no click, so it's
            // plain that the pane is busy and nothing changes under the verdict.
            .when(this.submitting && this.sending, (el) => el.opacity(0.5))
            .child(
              // The app keeps a group's sizes under its id, and reads a panel's size
              // only when the id is new. So the id names the width the list is made, and
              // a round with wider names gets a list made again.
              h_resizable(`heelr-review-columns-${this.sideFit}`)
                .size_full()
                .on_resize((sizes, cx) => {
                  this.sideWidth = sizes[0] ?? this.sideFit;
                  cx.notify();
                })
                .child(
                  resizable_panel()
                    .size(this.sideFit)
                    .size_range(SIDE.least, SIDE_DRAG_MOST)
                    .child(
                      v_flex()
                        .size_full()
                        .min_h(0)
                        .border_r(1)
                        .border_color(t.border)
                        .child(
                          div()
                            .id("review-filter")
                            .flex_none()
                            .m(8)
                            .h(30)
                            .px(8)
                            .flex()
                            .items_center()
                            .rounded(6)
                            .border_1()
                            .border_color(t.border)
                            .cursor_text()
                            .child(
                              Input.new(this.filter)
                                .h_full()
                                .text_size(12)
                                .text_color(t.foreground),
                            ),
                        )
                        .child(
                          v_flex()
                            .id("review-side-box")
                            .relative()
                            .flex_1()
                            .min_h(0)
                            .child(
                              v_virtual_list(
                                "review-side",
                                side.length,
                                SIDE_ROW,
                                (index) => side[index].key,
                                (range) =>
                                  side
                                    .slice(range.start, range.end)
                                    .map((row) => row.draw()),
                              )
                                .size_full()
                                .on_item_click((key, cx) => {
                                  if (this.submitting && this.sending) return;
                                  this.handle.focus();
                                  sideClicks.get(key)?.(cx);
                                }),
                            )
                            .child(
                              Scrollbar.vertical("review-side")
                                .viewport_from_layout()
                                .absolute()
                                .inset_0(),
                            ),
                        ),
                    ),
                )
                .child(
                  resizable_panel().child(
                    v_flex()
                      .size_full()
                      .min_h(0)
                      .child(this.fileBar(diff, t))
                      .child(
                        rendered
                          ? this.document(shown?.path ?? "", doc, t)
                          : v_flex()
                              .id("review-page-box")
                              .relative()
                              .flex_1()
                              .min_h(0)
                              // A line is cut to the page's width, so a new width lays the
                              // rows out again.
                              // A click on a row doesn't say where in the row it was.
                              .on_mouse_move((event) => {
                                const zoom = /** @type {number | undefined} */ (
                                  settings().zoom
                                );
                                this.pointer =
                                  event.local_position.x / (zoom ?? 1);
                              })
                              .on_size_change((box, cx) => {
                                const zoom = /** @type {number | undefined} */ (
                                  settings().zoom
                                );
                                const width = box.width / (zoom ?? 1);
                                if (Math.abs(width - this.width) < 1) return;
                                this.width = width;
                                cx.notify();
                              })
                              .child(
                                v_virtual_list(
                                  "review-page",
                                  rows.length,
                                  heights,
                                  (index) => rows[index].key,
                                  (range) =>
                                    rows
                                      .slice(range.start, range.end)
                                      .map((row) => row.draw()),
                                )
                                  .size_full()
                                  .track_scroll(this.scroll)
                                  // A row in a list takes no handler of its own.
                                  .on_item_click((key, cx) => {
                                    if (this.submitting && this.sending) return;
                                    // The page takes the keys again, unless the click opens
                                    // the composer.
                                    if (key === "composer")
                                      return this.input.focus();
                                    if (!this.submitting) this.handle.focus();
                                    clicks.get(key)?.(cx);
                                  }),
                              )
                              .child(
                                Scrollbar.vertical("review-page")
                                  .viewport_from_layout()
                                  .absolute()
                                  .inset_0(),
                              ),
                      )
                      .when(place !== null && typed < 0, (el) =>
                        el.child(
                          this.composer(
                            place ?? placeOfFile(null),
                            diff,
                            t,
                            typed < 0,
                          ),
                        ),
                      ),
                  ),
                ),
            ),
        )
        .when(this.notice !== null, (el) =>
          el.child(
            div()
              .id("review-notice")
              .flex_none()
              .px(14)
              .py(8)
              .border_t(1)
              .border_color(t.border)
              .whitespace_normal()
              .text_size(11)
              .text_color(t.idle)
              .cursor_pointer()
              .on_click((_event, cx) => {
                this.notice = null;
                cx.notify();
              })
              .child(this.notice ?? ""),
          ),
        )
    );
  }

  /**
   * A small text link in a bar.
   * @param {string} label
   * @param {Theme} t
   * @param {(event: unknown, cx: Context) => void} action
   */
  link(label, t, action) {
    return div()
      .id(`link-${label}`)
      .flex_none()
      .text_size(11)
      .text_color(t.muted)
      .cursor_pointer()
      .hover((el) => el.text_color(t.foreground))
      .on_click(action)
      .child(label);
  }

  /**
   * A button with a border. With `go`, it's filled, as the one that does what the bar
   * it's in is for. With no `action`, it's only drawn: a row of the page's list takes one
   * click for the whole row, and the app refuses a handler registered inside one.
   * @param {string} label
   * @param {Theme} t
   * @param {((event: unknown, cx: Context) => void) | null} action
   * @param {boolean} [go]
   * @param {boolean} [on] Whether it's the chosen one of a pair.
   */
  push(label, t, action, go = false, on = false) {
    return div()
      .id(`push-${label}`)
      .flex_none()
      .px(10)
      .py(3)
      .rounded(6)
      .border_1()
      .border_color(go ? GO : t.border)
      .text_size(11)
      .font_semibold()
      .text_color(go ? ON_GO : t.foreground)
      .when(go, (el) => el.bg(GO))
      .when(on, (el) => el.bg(t.selected).border_color(t.accent))
      .cursor_pointer()
      .hover((el) => (go ? el.opacity(0.9) : el.bg(t.hover)))
      .when(action !== null, (el) =>
        el.on_click(
          /** @type {(event: unknown, cx: Context) => void} */ (action),
        ),
      )
      .child(label);
  }

  /**
   * A button that shows another round. null is the latest.
   * @param {string} label
   * @param {Theme} t
   * @param {number | null} round
   */
  button(label, t, round) {
    return this.push(label, t, (_event, cx) => this.go(round, cx));
  }
}
