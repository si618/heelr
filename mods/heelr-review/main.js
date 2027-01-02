// The review surface. It draws what `heelr review diff --json` prints for one worktree:
// the threads and the round's files on the left, by what each thread waits for, and
// on the right the one file you chose. A file's rows have each thread's box under its line,
// and a row for each run of lines the diff doesn't show, which a click shows more of. In a
// box you decide the thread with `heelr review decide`, or ask in it with
// `heelr review ask`. A click on a line opens the composer under it, for a comment or a
// question of your own, and a click on another line while it's open makes it cover every
// line between the two. `Finish review` in the header opens the finish list, whose one
// button runs `heelr review send` or `heelr review approve`. A status takes that button's place
// while the worker has the next step.
// Every decision is in logic.js; this file asks the CLI and builds elements.
import { View, div, svg } from "gpui-kit";
import {
  v_flex,
  h_flex,
  h_resizable,
  resizable_panel,
  Input,
  Link,
  InputState,
  Textarea,
  TextareaState,
  Scrollbar,
  ScrollHandle,
  TextView,
  v_virtual_list,
  VirtualListScrollHandle,
} from "gpui-base";
import {
  exec,
  openOverlay,
  panes,
  props,
  settings,
  spaces,
  theme,
  window,
} from "herdr";
import {
  candidates,
  canExpand,
  coloursOf,
  commitAfter,
  commitRows,
  DOCUMENT_MARK,
  documentMark,
  halvesOf,
  letterColour,
  buttonAt,
  composerButtons,
  composerAt,
  DETAIL,
  detailHeight,
  errorRows,
  detailRows,
  diffArgs,
  rowsWanted,
  refusedStill,
  refusedNote,
  awaitsRows,
  digits,
  LINE,
  CODE_PAD,
  codeStart,
  columnsOf,
  fullColumns,
  extendPlace,
  fileAfter,
  follow,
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
  cellAt,
  colourOf,
  lastAnswer,
  leftOver,
  letterOf,
  markdownControl,
  languageOf,
  listRow,
  markViewed,
  middle,
  movedOn,
  nameRoom,
  overran,
  needsWhole,
  notReviewed,
  movedFrom,
  nextToDecide,
  nextToView,
  threadAfter,
  toUndo,
  noteKey,
  parseBrief,
  parseDiff,
  placeLabel,
  placeOfFile,
  placeOfRow,
  position,
  progress,
  raised,
  focusedReview,
  keysAfter,
  keysStep,
  NO_KEYS,
  openAbove,
  pairRows,
  asksOn,
  halfColumns,
  heldAt,
  isSplit,
  LAYOUTS,
  markOf,
  markRuns,
  marksOf,
  nextLayout,
  partners,
  sideButtons,
  splitPick,
  wordsOf,
  ranOut,
  renderedDoc,
  reveal,
  rowAtOffset,
  runRows,
  runWidths,
  SAMPLE,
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
  densityOf,
  snapAt,
  snapped,
  resized,
  spins,
  roundLabel,
  roundRows,
  roundsKey,
  markdownMode,
  outcomeOf,
  pathShown,
  saysFor,
  roundToShow,
  stamps,
  footText,
  asksPushes,
  CHECK_MS,
  CHECK_PART,
  checkedSays,
  checkRows,
  checksSays,
  REFRESHING_MS,
  canRefresh,
  isFetching,
  checkError,
  FETCH_MS,
  fetchArgs,
  pushedArgs,
  pushesLine,
  stretches,
  STRIP,
  suggests,
  followsText,
  TYPED,
  typedHeight,
  stripOf,
  receipt,
  letterOfSample,
  letterWidth,
  lineFits,
  receiptCloses,
  receiptLine,
  suggestion,
  target,
  tokens,
  tree,
  withoutSlow,
  withSlow,
  withSuggestion,
  wrap,
  composerLine,
  composerStep,
  escapeCloses,
  dragEnd,
  dragPlace,
  dragAfter,
  dropAt,
  takesDrag,
  withinBox,
  openedLayout,
  restoredRow,
  stillWaits,
  grownSuggestion,
  linesOf,
  pressAt,
  rowUnder,
  staleSuggestion,
  askedNote,
  BUTTON_GAP,
  KEY_OPACITY,
  boxOf,
  startedAnew,
  startsOpen,
  answersOn,
  briefArgs,
  briefShown,
  helpOverlay,
  descriptionOf,
  linkAsked,
  linkShown,
  frontMark,
  frontPlace,
  heldRow,
  openPlace,
  frontRowAt,
  frontRowsOn,
  OVERVIEW,
  changeArgs,
  chipsOf,
  afterSend,
  undoArgs,
  composerArgs,
  composerLabel,
  decideArgs,
  finishArgs,
  finishControl,
  finishStep,
  armedFor,
  finishRows,
  isMine,
  kindRow,
  openArgs,
  placeFor,
  rail,
  ownNote,
  standsAt,
  waitingDecision,
  summaryOf,
  threadButtons,
  tickArgs,
  wrapped,
  isNamed,
  threadOf,
  withoutThread,
  writesIn,
} from "./logic.js";

/** @typedef {import("gpui-kit").Context} Context */
/** @typedef {import("gpui-kit").Color} Color */
/** @typedef {import("./logic.js").Place} Place */
/** @typedef {import("./logic.js").PageItem} PageItem */
/** @typedef {import("./logic.js").PairItem} PairItem */
/** @typedef {import("./logic.js").PageLine} RowItem */
/** @typedef {import("./logic.js").PageView} PageView */
/** @typedef {import("./logic.js").TreeRow} TreeRow */
/** @typedef {import("./logic.js").Mode} Mode */
/** @typedef {import("../types/heelr").Thread} Thread */
/** @typedef {NonNullable<ReturnType<typeof target>>} Where */
/** @typedef {Record<string, Color>} Theme */
/** @typedef {ReturnType<typeof div>} Drawn */

/**
 * One row of the page's list: its key, the element it draws, and what a click on it
 * does. The app takes no handler from an element inside a list, so the list hears the
 * click and names the row. `height` is how high it's drawn, for a row whose kind doesn't
 * fix it: the list is told every row's height before it draws one, which is what lets
 * a key scroll it.
 * `note` names the thread whose box a row starts, for the key that jumps to the next.
 * `holds` names the items of the page a row draws, so another layout can find the row, and
 * `lines` the lines it holds on each side, for a drag.
 * @typedef {{ key: string, answer?: [string, number], draw: () => Drawn, click?: (cx: Context) => void, height?: number, note?: string, holds?: string[], lines?: import("./logic.js").Lines, mark?: import("./logic.js").PageMark }} Line
 */

// The app's typings give a theme's colours as plain strings, and an element takes only a
// string that starts with `#`. Every colour of a theme is one.
const colours = () => /** @type {Theme} */ (theme());

// A round never changes, but its findings, votes, and replies arrive while it's open.
const REFRESH_MS = 5000;

// How long the line about a submission the worker has stays, before the header alone says it.
const RECEIPT_MS = 6000;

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

/** @typedef {import("./logic.js").Tone} Tint */

// The window's zoom, which an element's measured size is multiplied by.
const zoomOf = () => /** @type {number | undefined} */ (settings().zoom) ?? 1;

// The font of code, as the app's settings name it.
const codeFont = () =>
  /** @type {string | undefined} */ (settings().font_family) ??
  "JetBrains Mono";

// The edge of a line nothing is picked on.
/** @type {Color} */
const NO_EDGE = "#00000000";

// How high each kind of row is drawn, by the start of its key. A line of the diff and the
// box of a finding's parts say their own.
/** @type {[string, number][]} */
const HEIGHTS = [
  ["gap|", 28],
  ["cut|", 28],
];

// How high a row of the rail is.
const SIDE_ROW = 28;

// How high the rows of a thread's box are: the chips, with the space over the box, the
// buttons, and a closed fold or the tick.
const BOX = { top: 34, chips: 24, buttons: 36, fold: 26, under: 8 };

// The space between two chips.
const CHIP_GAP = 6;

// How wide the column of a commit's short id is.
const COMMIT_ID = 88;

// How wide the columns of a check's mark and its state are, and how high its row.
const CHECK = { mark: 16, state: 88, row: 24 };

// The colour of each state of a check.
const CHECK_INK = {
  failed: "blocked",
  running: "working",
  unknown: "ansi3",
  passed: "ansi2",
  skipped: "dim",
};

// The header's room for the checks, which stays as wide whatever they say, so nothing moves.
const CHECKS_WIDE = 380;

// The radius of a box's corners.
const CORNER = 8;

// Where a box starts, from the page's left edge, and where what it holds does.
const BOX_LEFT = 28;
const BOX_INNER = BOX_LEFT + 14;

// How high the finish list grows before it scrolls.
const FINISH_MOST = 360;

// How many rows of the list of rounds show before it scrolls.
const ROUNDS_MOST = 8;

// How wide a drag makes the list of files, at most.
const SIDE_DRAG_MOST = 520;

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

// The space around the composer's box in the row that holds it.
const COMPOSER_PAD = 16;

// How high the row is that holds the composer's buttons, under its text.
const COMPOSER_BUTTONS = 36;

// How high a row of the composer's error is.
const ERROR_ROW = 18;

// How long the overview keeps to the thread it was asked for while its description is laid out.
const SETTLES_MS = 1000;

// What opens a pull request in the browser.
const OPEN_PULL = "Open on GitHub";
// What shows the commits that were pushed since.
const SHOW_PUSH = "Show them";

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
    // Whether GitHub is being asked about a push.
    this.checking = false;
    // Each review whose push is being fetched, as `marked` names it, with null, or with what a
    // fetch that ended while another review showed has to say.
    /** @type {Map<string | null, string | null>} */
    this.fetching = new Map();
    // Each review you asked GitHub about yourself, until the page has the answer, as `marked`
    // names it, with whether the line at the foot showed as you pressed.
    /** @type {Map<string | null, boolean>} */
    this.refreshing = new Map();
    // Whether the overview lists each check.
    /** @type {boolean} */
    this.allChecks = false;
    // Which checks are open there, by the key of each one's row.
    /** @type {Record<string, boolean>} */
    this.openChecks = {};
    // Why the last check ended with nothing kept of it, when, and for which review, or null.
    /** @type {ReturnType<typeof checkError>} */
    this.checkFailed = null;
    // The round to show. null is the latest.
    /** @type {number | null} */
    this.round = null;
    // Every round, from the last diff of this review, so the list is there while another
    // round loads, or can't be read.
    /** @type {import("../types/heelr").RoundSummary[]} */
    this.rounds = [];
    // The round marked in the open list of rounds, or null while it's closed.
    /** @type {number | null} */
    this.choosing = null;
    /** @type {VirtualListScrollHandle} */
    this.roundsScroll = VirtualListScrollHandle.new();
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
    // The list's scroll position, and the key of the row it goes to at the next render.
    /** @type {VirtualListScrollHandle} */
    this.sideScroll = VirtualListScrollHandle.new();
    /** @type {string | null} */
    this.follows = null;
    // Whether the list is another review's, and hasn't been drawn from its top yet.
    /** @type {boolean} */
    this.anew = false;
    /** @type {InputState} */
    this.filter = InputState.new({ placeholder: "Filter the files" });
    this.filter.on("change", (_event, cx) => cx.notify());
    // What the composer is open for. null while it's closed.
    /** @type {Mode | null} */
    this.mode = null;
    // The thread a key just decided, and the row of the one it moved on to.
    /** @type {{ from: { id: string, path: string | null }, to: string | null } | null} */
    this.moved = null;
    // The key that's down, until it's let go.
    /** @type {string | null} */
    this.down = null;
    // The threads you decided in this pane, the latest last.
    /** @type {string[]} */
    this.decided = [];
    // The comment of yours that a first click asked to remove.
    /** @type {string | null} */
    this.removing = null;
    // Whether to scroll the composer's text onto the screen at the next render.
    this.showComposer = false;
    // The layout you picked in this pane, or null to open as `review.layout` says.
    /** @type {string | null} */
    this.chosen = null;
    // What `review.layout` was in the first diff that could read it. Null until then.
    /** @type {string | null} */
    this.opened = null;
    // The scroll a new layout waits to do.
    /** @type {import("./logic.js").Restore | null} */
    this.restore = null;
    // The file whose rows were last drawn, with its layout, so the top row can be kept.
    /** @type {{ file: string | null, split: boolean, rows: Line[], heights: number[] } | null} */
    this.drew = null;
    // The row of the split view that's asking which side a comment is on, or null.
    /** @type {{ path: string, old: Place, new: Place, round: number } | null} */
    this.sides = null;
    this.showSides = false;
    // Each changed line that has a partner, with it, and the changed words of each line
    // drawn so far, by key.
    /** @type {Map<string, import("./logic.js").Partners>} */
    this.pairs = new Map();
    /** @type {Map<string, import("./logic.js").Span[]>} */
    this.changed = new Map();
    // How a Markdown file is shown: `rendered`, as a document, or `source`, as its diff.
    /** @type {string} */
    this.markdown = "rendered";
    // The files heelr is asked to print whole, to show each as a document.
    /** @type {Record<string, boolean>} */
    this.whole = {};
    // The file heelr is asked for the rows of, which it held back from a large round.
    /** @type {string | null} */
    this.rowsOf = null;
    // How many digits the shown file's largest line number has, counted when the page is
    // laid out: a render has 50 ms, and the count reads every row of the file.
    /** @type {number} */
    this.wide = 2;
    // Each Markdown file's document, by the file as the diff gave it. A task makes it,
    // because a long file's document takes longer than a render has.
    /** @type {WeakMap<object, ReturnType<typeof renderedDoc>>} */
    this.docs = new WeakMap();
    // The thread `want` names, for a page that has to draw more rows before it has it.
    /** @type {string | null} */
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
    // now, which differs once its edge is dragged or the pane is resized.
    /** @type {number} */
    this.sideFit = SIDE.least;
    /** @type {number} */
    this.sideWidth = SIDE.least;
    // Whether the list of files is hidden, until the pane closes, and whether the page is
    // about to have another width for that.
    this.hidden = false;
    this.widens = false;
    // Whether the page just got it, so the row at the top is kept.
    this.refit = false;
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
    // Whether each box you opened or closed is shut, by id. Another is shut once its
    // thread is settled.
    /** @type {Record<string, boolean>} */
    this.shut = {};
    // The folds you opened in the boxes, and whether the rail shows the settled threads.
    /** @type {Record<string, boolean>} */
    this.unfolded = {};
    this.settled = false;
    // The threads whose new answer was drawn, and when it was made, until heelr is told that you read it.
    /** @type {Map<string, number>} */
    this.seen = new Map();
    // The ones the overview told heelr of. One that heelr didn't take is dropped, to try again.
    /** @type {Map<string, number>} */
    this.told = new Map();
    // The text the composer opened with, which you didn't type.
    /** @type {string} */
    this.filled = "";
    // What the composer's comment is on. null for one in a thread, and while it's closed.
    /** @type {Place | null} */
    this.place = null;
    // The composer keeps its original review, round, commit, and thread when the pane
    // changes rounds.
    /** @type {{ where: Where, round: number, commit: string | null, thread?: Thread } | null} */
    this.placed = null;
    /** @type {boolean} */
    this.sending = false;
    /** @type {string | null} */
    this.sendError = null;
    // The field you type in, or null.
    /** @type {InputState | TextareaState | null} */
    this.typing = null;
    // A field with no type of its own reads as possibly undefined outside `init`,
    // because the app sets a view up here and not in a constructor.
    /** @type {ReturnType<Context["focus_handle"]>} */
    this.handle = cx.focus_handle();
    /** @type {TextareaState} */
    this.input = TextareaState.new({
      placeholder: "Write here",
      rows: 4,
    });
    // The finish list as you opened it, or null while it's closed. A refresh that brings
    // another one doesn't replace it, unless you made the change yourself.
    /** @type {import("../types/heelr").FinishList | null} */
    this.finish = null;
    // Your first press of an approval that would leave the worker with a change to make.
    /** @type {import("./logic.js").Armed | null} */
    this.armed = null;
    this.adopt = false;
    // What the last action did, at the foot, until you click it away or open a bar.
    /** @type {string | null} */
    this.notice = null;
    // The last submission that succeeded, which the line under the header names until it
    // stops being true or you dismiss it.
    /** @type {import("./logic.js").Receipt | null} */
    this.receipt = null;
    // The one that closes itself, and when.
    /** @type {{ receipt: import("./logic.js").Receipt, at: number } | null} */
    this.closing = null;
    for (const input of [this.input, this.filter]) {
      input.on("focus", (_event, cx) => {
        this.typing = input;
        cx.notify();
      });
      input.on("blur", (_event, cx) => {
        if (this.typing === input) this.typing = null;
        cx.notify();
      });
    }
    // The box grows with its text, and the pane is what draws it higher.
    this.input.on("change", (_event, cx) => cx.notify());
    // The composer's text at the last render, how high it was laid out, and the pane's size.
    /** @type {string} */
    this.drawnText = "";
    /** @type {number} */
    this.paneWide = 0;
    // The pane's width, which says whether the header has room for its line.
    /** @type {number} */
    this.headerWide = 0;
    /** @type {number} */
    this.typedText = 0;
    /** @type {number} */
    this.pane = 0;
    // Ctrl+Enter, or Cmd+Enter, does the composer's first button.
    this.input.on("submit", (event, cx) => {
      if (event.secondary && this.mode)
        this.send(composerButtons(this.mode, false)[0].name, cx);
    });
    /** @type {PageItem[]} */
    this.items = [];
    // The page's scroll position, which Page Up, Page Down, Home, and End move.
    /** @type {VirtualListScrollHandle} */
    this.scroll = VirtualListScrollHandle.new();
    // The document on screen, what it's of, and its scroll position. Another file, or the
    // same one shown again, gets a new position, which starts at the top.
    /** @type {{ of: string, doc: ReturnType<typeof renderedDoc>, scroll: ScrollHandle } | null} */
    this.reading = null;
    // Where a key scrolls the document to at the next render, or null.
    /** @type {number | null} */
    this.docMark = null;
    // The overview: its scroll position, whether it's on screen, how high what's over its
    // comments is once it's laid out, and a description with what's drawn for it.
    /** @type {ScrollHandle} */
    this.front = ScrollHandle.new();
    this.fronted = false;
    this.above = { open: false, tall: 0 };
    // What the overview last scrolled to, and when: a long description grows for a few frames.
    /** @type {{ row: number, at: "top" | "center", from?: number, when: number } | null} */
    this.frontAt = null;
    // The row that holds your place on the overview while the list or the brief shows or hides.
    /** @type {{ was: Line[], row: number, from?: number, share?: number, when: number } | null} */
    this.held = null;
    /** @type {{ from: string, shown: ReturnType<typeof descriptionOf> } | null} */
    this.described = null;
    // The brief of the run on screen, by what it was asked for with: null until it's read.
    /** @type {{ key: string, read: import("./logic.js").BriefText | null } | null} */
    this.brief = null;
    // Whether the text over the comments shows, or null until the review's first diff says.
    /** @type {boolean | null} */
    this.textOpen = null;
    // Whether the whole list of commits shows, which messages do, and how high the app laid each.
    /** @type {{ all: boolean, open: Record<string, boolean>, tall: Record<string, number> }} */
    this.commits = { all: false, open: {}, tall: {} };
    // What a click on the name left, to go back to. While it's set, that text shows.
    /** @type {{ path: string | null, at: string | null, reading: HeelrReview["reading"], held: HeelrReview["held"] } | null} */
    this.preview = null;
    // The link of a description or a brief that was clicked, until you open it or say no.
    /** @type {(ReturnType<typeof linkAsked> & { round: number }) | null} */
    this.linked = null;
    // The page's rows again in a list one pixel high, which says how high they are in all.
    // The page's own list says no less than the pane's height.
    /** @type {VirtualListScrollHandle} */
    this.measure = VirtualListScrollHandle.new();
    // The overview has its own, so a preview leaves how high the file's rows are.
    /** @type {VirtualListScrollHandle} */
    this.frontMeasure = VirtualListScrollHandle.new();
    // How high each row of the page was last drawn, and how wide the page is.
    /** @type {number[]} */
    this.heights = [];
    // Each row of the page as it was last drawn, and the row `n` or `p` last went to.
    /** @type {Line[]} */
    this.rows = [];
    /** @type {string | null} */
    this.at = null;
    // The row to scroll to at the next render, and where on the screen to put it.
    /** @type {{ row: number, at: "top" | "center", from?: number } | null} */
    this.reveal = null;
    /** @type {number} */
    this.width = WIDTH;
    // The width of a letter of the code font, once the app has measured it.
    /** @type {import("./logic.js").Letter | null} */
    this.letter = null;
    // The width the last render took a letter to have, and whether that was measured.
    /** @type {number} */
    this.mono = 0;
    this.measured = false;
    // How high the page's box is, and the marks beside its scrollbar.
    /** @type {number} */
    this.tall = 0;
    // The screen's density, which says how high the app draws a row.
    /** @type {number} */
    this.density = 1;
    /** @type {ReturnType<typeof stripOf>} */
    this.strip = null;
    /**
     * How far the pointer last was from the page's left edge, for a row with more than
     * one thing to click.
     * @type {number | null}
     */
    this.pointer = null;
    /**
     * The drag over the diff's lines, from the press to the release.
     * @type {import("./logic.js").Drag | null}
     */
    this.drag = null;
    // Whether the last press became a drag, so the click that follows it is ignored.
    /** @type {boolean} */
    this.dragged = false;
    /**
     * The block `Suggest a change` last put in the composer, and the lines it was for.
     * @type {{ block: string, place: Place } | null}
     */
    this.suggested = null;
    // The program that last started the CLI, for each machine.
    /** @type {Record<string, string>} */
    this.program = {};
    this.refresh(cx);
    // The app says which pane is the focused one, and gives a mod's pane no key until
    // something in it takes them. So the pane takes them when it becomes the focused one,
    // and again once nothing is open above it.
    // The app doesn't tell a tab's mod which pane is its own, so a review in a tab that
    // isn't shown can't tell the focused review from itself. Only the review on screen
    // is drawn, so a review asks to be drawn, and takes the keys at the next tick if it
    // was. It can't take them while it's drawn: the app refuses that.
    /** @type {import("./logic.js").Keys} */
    this.keys = NO_KEYS;
    // Whether the app is being asked what's open.
    this.looking = false;
    /** @type {number | null} */
    this.drawnAt = null;
    cx.timer.every(FOCUS_MS, (cx) => {
      if (visible()) this.tellRead(cx);
      if (this.closing && Date.now() >= this.closing.at) {
        if (this.receipt === this.closing.receipt) this.receipt = null;
        this.closing = null;
        cx.notify();
      }
      if (!visible() || this.looking) return;
      const { keys, act } = keysStep(this.keys, {
        pane: focusedReview(panes()),
        holds: this.holds(),
        drawn: this.drawnAt,
        now: Date.now(),
      });
      this.keys = keys;
      if (act === "draw") cx.notify();
      if (act === "ask") this.look(cx);
    });
    // A window you can see keeps up, even while another program has the keyboard.
    cx.timer.every(REFRESH_MS, (cx) => {
      if (!visible()) return;
      this.refresh(cx);
      this.checkPushes(cx);
    });
  }

  /**
   * Has heelr ask GitHub whether the pull request was pushed to, when that's due. It runs apart
   * from the refresh, so a slow answer holds nothing up.
   * @param {Context} cx
   */
  checkPushes(cx) {
    const where = target(props(), spaces());
    const { folder } = where ?? {};
    const busy = this.checking || !canRefresh(this, JSON.stringify(where));
    if (!where || !folder || busy) return;
    if (!asksPushes(this.diff, Date.now())) return;
    this.checking = true;
    cx.spawn(async (cx) => {
      await this.askGitHub(where, pushedArgs(folder), CHECK_MS, cx);
      this.checking = false;
    });
  }

  /**
   * Runs heelr's check. The next diff has what it found, or why GitHub gave no answer. An error
   * that heelr couldn't keep is in `checkFailed` alone.
   * @param {Where} where
   * @param {string[]} args
   * @param {number} timeout
   * @param {Context} cx
   */
  async askGitHub(where, args, timeout, cx) {
    const { result } = await this.heelr(where, args, timeout);
    const failed = checkError(result, Date.now(), JSON.stringify(where));
    if (failed !== this.checkFailed) cx.notify();
    this.checkFailed = failed;
    this.refresh(cx, true);
  }

  /**
   * Asks GitHub at once, which `Refresh` in the header does.
   * @param {Context} cx
   */
  askNow(cx) {
    const where = target(props(), spaces());
    const review = JSON.stringify(where);
    if (!where?.folder || !canRefresh(this, review)) return;
    const args = pushedArgs(where.folder, true);
    this.refreshing.set(review, this.pushesSay() !== null);
    cx.notify();
    cx.spawn(async (cx) => {
      const least = cx.sleep(REFRESHING_MS);
      // It takes the answer of a check that's running, and asks by itself when there's none.
      await this.askGitHub(where, args, 2 * CHECK_MS, cx);
      await least;
      // Without the new diff, the page would show the old failure again for a moment.
      while (this.loading) await cx.sleep(50);
      this.refreshing.delete(review);
      cx.notify();
    });
  }

  /** What the line at the foot says of the diff shown, or null. */
  pushesSay() {
    const had = this.refreshing.get(this.marked);
    const { diff, checkFailed, marked } = this;
    return diff && pushesLine(diff, checkFailed, marked, had);
  }

  /**
   * How the checks stand, when they were last checked, and `Refresh`. A click on the first goes to
   * the list.
   * @param {import("../types/heelr").ReviewDiff} diff
   * @param {Theme} t
   */
  checksControl(diff, t) {
    const says = checksSays(diff);
    const can = canRefresh(this, this.marked);
    const asking = this.refreshing.has(this.marked);
    const at = checkedSays(diff, asking, this.checkFailed, this.marked);
    const ask = (/** @type {unknown} */ _, /** @type {Context} */ cx) =>
      this.askNow(cx);
    return (
      h_flex()
        .id("review-checks")
        .flex_none()
        .gap(10)
        .items_center()
        // A pane too narrow for it gives it a row of its own, on as many lines as it takes.
        .map((el) =>
          this.headerWide < CHECKS_WIDE + 28
            ? el.w_full().flex_wrap()
            : el.w(CHECKS_WIDE).justify_end(),
        )
        .text_size(11)
        .text_color(t.muted)
        .children(
          says
            ? [
                div()
                  .id("review-checks-say")
                  .min_w(0)
                  .truncate()
                  .cursor_pointer()
                  .text_color(t[CHECK_INK[says.state]])
                  .hover((el) => el.text_color(t.foreground))
                  .tooltip(`${says.text}. Show the list`)
                  .on_click((_event, cx) => {
                    this.show(null, cx);
                    this.want = "checks";
                  })
                  .child(says.text),
              ]
            : [],
        )
        .child(
          // As wide while it asks, so the words beside it stay where they are.
          h_flex()
            .min_w(106)
            .flex_none()
            .gap(6)
            .justify_end()
            .children(asking ? [spinner(t)] : [])
            .child(
              at.tip === null
                ? at.text
                : div()
                    .id("review-checks-failed")
                    .text_color(t.ansi3)
                    .tooltip(at.tip)
                    .child(at.text),
            ),
        )
        .child(this.push("Refresh", t, can ? ask : null).opacity(can ? 1 : 0.5))
    );
  }

  /**
   * Fetches what was pushed, as opening the link again does, and shows the round it opens.
   * @param {string} url
   * @param {Context} cx
   */
  fetchPush(url, cx) {
    const where = target(props(), spaces());
    const review = JSON.stringify(where);
    if (!where || isFetching(this.fetching, review)) return;
    this.fetching.set(review, null);
    this.notice = null;
    cx.notify();
    cx.spawn(async (cx) => {
      const { result, failure } = await this.heelr(
        where,
        fetchArgs(url),
        FETCH_MS,
      );
      this.fetching.delete(review);
      const says =
        result?.code === 0
          ? startedAnew(result.stdout, where.folder, url)
          : result
            ? result.stderr.trim()
            : `couldn't run heelr: ${failure?.message ?? failure}`;
      // The tab might show another review by now.
      if (review === this.marked) {
        this.notice = says;
        if (!says) this.round = null;
      } else if (says) this.fetching.set(review, says);
      this.refresh(cx, true);
      cx.notify();
    });
  }

  /**
   * The line that says the pull request was pushed to. It's at the foot, because a line over the
   * page would move what you're reading.
   * @param {NonNullable<ReturnType<typeof pushesLine>>} line
   * @param {string} url
   * @param {Theme} t
   */
  pushesRow({ text, shows }, url, t) {
    const fetching = isFetching(this.fetching, this.marked);
    return h_flex()
      .id("review-pushes")
      .flex_none()
      .px(14)
      .py(6)
      .gap(10)
      .items_center()
      .border_t(1)
      .border_color(t.border)
      .child(
        div()
          .id("review-pushes-text")
          .min_w(0)
          .truncate()
          .text_size(shows ? 12 : 11)
          .text_color(shows ? t.foreground : t.muted)
          .tooltip(text)
          .child(text),
      )
      .when(shows && fetching, (el) => el.child(spinner(t)))
      .when(shows && !fetching, (el) =>
        el.child(
          this.push(SHOW_PUSH, t, (_event, cx) => this.fetchPush(url, cx)),
        ),
      );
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
    const review = JSON.stringify(where);
    // Another review has rounds of its own.
    if (review !== this.marked) {
      this.round = null;
      this.rounds = [];
      this.commits = { all: false, open: {}, tall: {} };
      this.allChecks = false;
      this.openChecks = {};
    }
    const key = this.key(where);
    if (key !== this.asked) {
      this.asked = key;
      this.printed = null;
      this.endPreview();
      // The diff of another space or round isn't this one's, so no click lands on it.
      this.diff = null;
      this.error = null;
      this.items = [];
      // Another round counts its lines anew, and another review has other files.
      this.view = { shown: {}, caps: {}, all: {} };
      this.whole = {};
      this.rowsOf = null;
      if (review !== this.marked) {
        this.marked = review;
        // The marks outlast the tab and a reload of the mod: a path with what it held,
        // which is the shape the slow files are kept in.
        this.viewed = slowFiles(stored(viewedKey(review)));
        this.closed = {};
        this.follows = null;
        this.anew = true;
        this.textOpen = null;
        this.decided = [];
        this.picked = null;
        this.general = false;
        // A render asks too, and the app refuses it the focus. The pane takes the keys at
        // the focus timer's next tick, and only while it's the focused review on screen.
        if (this.mode || this.finish || this.choosing !== null) {
          // The keys go with the box that had them, so the pane takes them afresh.
          if (this.holds()) this.keys = NO_KEYS;
          this.closeOpen();
        }
        // What the last action did, or a fetch that ended unseen, is of its own review.
        this.notice = this.fetching.get(review) ?? null;
        if (this.notice) this.fetching.delete(review);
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
      const adopt = this.adopt;
      this.adopt = false;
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
        this.notice = refusedNote(
          pathShown(this.diff?.pull, rowsOf),
          parsed.error,
        );
        this.lay(cx);
        cx.notify();
        this.refresh(cx, true);
        return;
      }
      this.printed = result && parsed.ok === true ? result.stdout : null;
      const before = this.diff?.round ?? null;
      const listed = JSON.stringify(this.listedChecks());
      this.diff = parsed.ok === true ? parsed.diff : null;
      // Checks that come or go over what you're reading leave it where it is.
      const lists = JSON.stringify(this.listedChecks());
      if (this.fronted && listed !== lists) this.stay();
      // An older heelr lists no rounds.
      if (this.diff) this.rounds = this.diff.rounds ?? [];
      if (this.diff) {
        this.about(this.diff);
        this.textOpen ??= startsOpen(this.diff);
      }
      this.readBrief(where, cx);
      this.opened = openedLayout(this.opened, this.diff);
      this.drag = dragAfter(this.drag, before, this.diff);
      this.error = parsed.ok === false ? parsed.error : null;
      this.lay(cx);
      if (this.receipt && this.diff && !receiptLine(this.receipt, this.diff))
        this.receipt = null;
      this.closeReceipt();
      // A list being sent stays the one you pressed the button of.
      if (this.finish && adopt && this.diff && !this.sending)
        this.finish = this.diff.finish;
      cx.notify();
    });
  }

  /**
   * Reads the brief of the run on screen where its space lives, once for each brief, or `again`.
   * @param {Where} where
   * @param {Context} cx
   * @param {boolean} [again]
   */
  readBrief(where, cx, again = false) {
    const brief = this.diff?.brief;
    const { space } = where;
    if (!brief || !space) return;
    const key = JSON.stringify([where, brief]);
    if (this.brief?.key === key && !again) return;
    /** @type {NonNullable<typeof this.brief>} */
    const asked = { key, read: null };
    this.brief = asked;
    cx.spawn(async (cx) => {
      const { result, failure } = await this.heelr(
        where,
        briefArgs(space, brief.path),
      );
      // It's made ready to draw here, because a long one can take the 50 ms a render has.
      // The app stops a task that runs over its time, and this is then what the page says.
      asked.read = { error: "it takes too long to draw" };
      asked.read = !result
        ? { error: `couldn't run heelr: ${failure?.message ?? failure}` }
        : result.code === 0
          ? parseBrief(result.stdout)
          : { error: result.stderr.trim() };
      this.stay();
      cx.notify();
    });
  }

  /** Keeps your place on the overview: one that's still settling, an open check, or the top row. */
  stay() {
    const on = this.held ?? this.frontAt;
    if (on && Date.now() - on.when < SETTLES_MS) on.when = Date.now();
    else
      this.hold(
        openPlace(this.rows, this.heights, this.describedTall, this.frontOn()),
      );
  }

  /**
   * Shows the next thread, or with `back` the one before, on whichever page it is.
   * @param {boolean} back
   * @param {Context} cx
   */
  jump(back, cx) {
    if (!this.diff) return;
    // With no thread marked, it counts from the row at the top of the screen.
    const top = this.fronted
      ? frontRowAt(
          this.heights,
          this.describedTall ?? 0,
          /** @type {ScrollHandle} */ (this.front).offset().y,
        )
      : rowAtOffset(this.drawn(), this.scroll.offset().y);
    const near = back
      ? this.rows.slice(top).find((row) => row.note)
      : this.rows
          .slice(0, top)
          .filter((row) => row.note)
          .at(-1);
    // A marked commit is no thread, so the top of the screen counts.
    const from = this.rows.find((it) => it.note && it.key === this.at) ?? near;
    const path = this.general ? null : this.file;
    const to =
      movedFrom(this.moved, this.at, back) ??
      threadAfter(this.diff, this.order, path, from?.note ?? null, back);
    this.moved = null;
    if (to) this.open(to, cx);
    cx.notify();
  }

  // The words for the review the pane shows.
  says() {
    return saysFor(this.diff?.pull);
  }

  // Whether a Markdown file shows as a document or as its source.
  reads() {
    return markdownMode(this.markdown, this.diff?.pull);
  }

  // Each row's height as the list draws it, which the scroll position counts in.
  drawn(heights = this.heights) {
    return snapped(
      heights,
      this.measure.content_size().height,
      /** @type {number | undefined} */ (settings().zoom) ?? 1,
    );
  }

  // Whether something in the pane has the keys, a field you type in among them.
  holds() {
    return this.typing !== null || this.handle.is_focused();
  }

  // Gives the pane the keys at a press in it, unless something in it has them or the
  // composer is open.
  attend() {
    if (!this.mode && !this.holds()) this.handle.focus();
  }

  /**
   * Asks the app what's open above the pane, and takes the keys if nothing is. An open
   * composer gets them back in its text.
   * @param {Context} cx
   */
  look(cx) {
    this.looking = true;
    cx.spawn(async () => {
      /** @type {boolean | null} */
      let above = null;
      try {
        const result = await exec("herdr-app", ["status"], { timeout: 2000 });
        above = openAbove(result.stdout);
      } catch {
        // The app's program isn't on the path, so nothing says what's open.
      }
      this.looking = false;
      // You might have gone elsewhere while the app answered.
      if (this.holds() || focusedReview(panes()) !== this.keys.pane) return;
      const { keys, take } = keysAfter(this.keys, above);
      this.keys = keys;
      if (take) (this.mode ? this.input : this.handle).focus();
    });
  }

  /**
   * Lays the page out again, after a new diff or a change to what's shown.
   * @param {Context} cx
   */
  lay(cx) {
    this.order = this.diff ? fileOrder(this.diff) : [];
    this.stamps = this.diff ? stamps(this.diff) : {};
    this.file = this.general ? null : shownFile(this.order, this.picked);
    this.wide = digits(this.diff?.files.find((f) => f.path === this.file));
    this.items = this.diff ? filePage(this.diff, this.file, this.view) : [];
    // A list made for other names forgets the width the engineer dragged it to.
    const fit = sideWidth(this.diff ? tree(this.diff) : []);
    if (fit !== this.sideFit) this.sideWidth = fit;
    this.sideFit = fit;
    this.inked.clear();
    this.pairs = partners(this.items);
    this.changed.clear();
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
    if (this.diff) {
      const look = { filter: this.filter.value(), closed: this.closed };
      const { closed, row } = follow(
        this.diff,
        look,
        this.file,
        path,
        this.follows,
      );
      this.closed = closed;
      this.follows = row;
    }
    this.endPreview();
    this.sides = null;
    this.linked = null;
    this.picked = path;
    this.general = path === null;
    this.at = null;
    this.held = this.frontAt = null;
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
    const to = fileAfter(this.order, this.file, back, this.listed());
    if (to !== null) this.show(to, cx);
  }

  // How far the overview has scrolled, and how much of it is on screen.
  frontOn() {
    const front = /** @type {ScrollHandle} */ (this.front);
    return {
      offset: front.offset().y,
      viewport: front.viewport_size().height,
    };
  }

  // The files the keys go to: those the filter keeps, or all while the list is hidden.
  listed() {
    const filter = this.hidden ? "" : this.filter.value();
    return this.diff ? fileOrder(this.diff, filter) : [];
  }

  /**
   * Hides the list on the left, or shows it again at the width it had.
   * @param {Context} cx
   */
  hide(cx) {
    this.hidden = !this.hidden;
    this.widens = true;
    this.hold();
    // A hidden filter can't keep the keys.
    if (this.typing === this.filter) this.handle.focus();
    cx.notify();
  }

  /**
   * Keeps what's on the overview's screen where it is, as its height changes: the row at `on`, or
   * the first one.
   * @param {ReturnType<typeof openPlace>} [on]
   */
  hold(on = null) {
    if (!this.describedTall) return;
    const place =
      on ?? frontPlace(this.heights, this.describedTall, this.frontOn());
    this.frontAt = null;
    this.held = place && { was: this.rows, ...place, when: Date.now() };
  }

  /**
   * The icon that hides the list on the left, or shows it again: the one Herdr folds its
   * own sidebar with.
   * @param {Theme} t
   */
  sideIcon(t) {
    const says = `${this.hidden ? "Show" : "Hide"} the list. Key: h`;
    return h_flex()
      .id("review-side-toggle")
      .size(26)
      .flex_none()
      .items_center()
      .justify_center()
      .rounded(6)
      .text_color(t.dim)
      .hover((el) => el.bg(t.hover).text_color(t.foreground))
      .cursor_pointer()
      .accessibility_label(says)
      .tooltip(says)
      .on_click((_event, cx) => this.hide(cx))
      .child(svg("mods/workspace-chrome/sidebar.svg").size(15).flex_none());
  }

  /**
   * Marks the shown file as viewed and shows the next that isn't, or takes the mark off.
   * @param {Context} cx
   */
  setViewed(cx) {
    if (!this.diff || this.file === null) return;
    const on = !isViewed(this.stamps, this.viewed, this.file);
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
    const next = on
      ? nextToView(
          this.order,
          this.stamps,
          this.viewed,
          this.file,
          this.listed(),
        )
      : null;
    if (next !== null) this.show(next, cx);
    cx.notify();
  }

  /**
   * Shows the page a thread is on, with the thread marked in the middle of the screen.
   * @param {{ id: string, path: string | null }} row
   * @param {Context} cx
   */
  open(row, cx) {
    this.show(row.path, cx);
    // A document has no row for a thread, and the file's diff has.
    if (languageOf(row.path) === "markdown") this.markdown = "source";
    this.shut[row.id] = false;
    this.want = noteKey(row.path, row.id);
    this.wanted = row.id;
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
   * Shows another round. An open composer keeps its text and the round it's for.
   * @param {number} n
   * @param {Context} cx
   */
  go(n, cx) {
    if (this.going() || (this.finish && this.sending)) return;
    this.choosing = null;
    const round = roundToShow(this.rounds, n);
    if (round === this.round) this.resume();
    else {
      this.round = round;
      this.shut = {};
      this.sides = null;
      this.drag = null;
      this.removing = null;
      this.notice = null;
      this.linked = null;
      this.handle.focus();
    }
    this.refresh(cx);
    cx.notify();
  }

  /**
   * Opens the list of rounds, or closes it. An open composer gets the keys back.
   * @param {Context} cx
   */
  chooseRound(cx) {
    if (this.going() || (this.finish && this.sending)) return;
    if (this.choosing !== null) {
      this.choosing = null;
      this.resume();
    } else {
      this.finish = null;
      this.choosing = this.round ?? this.rounds.at(-1)?.n ?? null;
      this.handle.focus();
      this.markRound();
    }
    cx.notify();
  }

  // Gives the keys back once the list of rounds closes: to an open composer first.
  resume() {
    (this.mode && this.diff ? this.input : this.handle).focus();
  }

  // Scrolls the list of rounds to the marked one.
  markRound() {
    const row = roundRows(this.rounds).findIndex((r) => r.n === this.choosing);
    if (row >= 0) this.roundsScroll.scroll_to_item(row, "center");
  }

  /**
   * The header's control for the rounds, which names the one shown.
   * @param {Theme} t
   */
  roundControl(t) {
    const shown = roundLabel(
      this.rounds,
      this.round ?? this.diff?.round ?? null,
    );
    if (!shown) return div().flex_none();
    return h_flex()
      .flex_none()
      .gap(8)
      .items_center()
      .child(
        this.push(shown.label, t, (_event, cx) => this.chooseRound(cx), {
          key: "o",
          on: this.choosing !== null,
        }),
      )
      .when(shown.behind, (el) =>
        el.child(this.chip({ text: "not the latest", colour: "ansi3" }, t)),
      );
  }

  /**
   * The list of rounds, under the header.
   * @param {Theme} t
   */
  roundList(t) {
    const rows = roundRows(this.rounds, this.diff?.pull);
    const shown = this.round ?? this.diff?.round ?? this.rounds.at(-1)?.n;
    const cell = (/** @type {string} */ text, /** @type {number} */ width) =>
      div().w(width).flex_none().truncate().child(text);
    const draw = (/** @type {typeof rows[number]} */ row) =>
      h_flex()
        .id(row.key)
        .w_full()
        .h(SIDE_ROW)
        .flex_none()
        .gap(8)
        .pl(12)
        .pr(16)
        .items_center()
        .text_size(12)
        .text_color(t.muted)
        .cursor_pointer()
        .border_l(2)
        .border_color(row.n === shown ? t.accent : NO_EDGE)
        .when(row.n === this.choosing, (el) => el.bg(t.selected))
        .hover((el) => el.bg(t.hover))
        .child(cell(row.name, 72).text_color(t.foreground))
        .child(cell(row.commits, 80))
        .child(cell(row.open && `● ${row.open}`, 40).text_color(t.ansi3))
        .child(div().flex_1().min_w(0).truncate().child(row.found))
        .child(cell(row.became, 104))
        .child(cell(row.files, 64))
        .child(cell(row.grew, 96));
    return v_flex()
      .id("review-rounds")
      .relative()
      .flex_none()
      .h(Math.min(rows.length, ROUNDS_MOST) * SIDE_ROW + 1)
      .border_b(1)
      .border_color(t.border)
      .bg(t.raised)
      .child(
        v_virtual_list(
          "review-rounds-list",
          rows.length,
          SIDE_ROW,
          (index) => rows[index].key,
          (range) => rows.slice(range.start, range.end).map(draw),
        )
          .size_full()
          .track_scroll(this.roundsScroll)
          .on_item_click((key, cx) => {
            const row = rows.find((row) => row.key === key);
            if (row) this.go(row.n, cx);
          }),
      )
      .child(
        Scrollbar.vertical("review-rounds-list")
          .viewport_from_layout()
          .absolute()
          .inset_0(),
      );
  }

  /**
   * What asking for the composer does while it might hold text for something else.
   * @param {Parameters<typeof composerStep>[1]} to
   */
  stepTo(to) {
    const { mode, place, filled } = this;
    const round = this.placed?.round ?? null;
    const text = this.input.value();
    return composerStep({ mode, place, round, text, filled }, to);
  }

  /**
   * Leaves the composer as it is, because it holds text you typed, and shows it.
   * @param {Context} cx
   */
  keepText(cx) {
    this.notice = this.says().keep;
    this.showComposer = true;
    this.input.focus();
    cx.notify();
  }

  /**
   * Opens the composer on a place, or takes its text there. One already there closes when
   * nothing was typed.
   * @param {Place} place
   * @param {Context} cx
   */
  compose(place, cx) {
    if (this.going()) return;
    const where = target(props(), spaces());
    if (!where || !this.diff) return;
    /** @type {Mode} */
    const mode = { kind: "comment" };
    const { round, old_commit: commit } = this.diff;
    const placed = { where, round, commit };
    const step = this.stepTo({ mode, place, round });
    if (step === "keep") return this.keepText(cx);
    if (step === "move") {
      this.placed = placed;
      return this.widen(place, cx);
    }
    this.dismiss();
    if (step === "open") {
      this.mode = mode;
      this.place = place;
      this.placed = placed;
      this.showComposer = true;
      this.input.focus();
    }
    cx.notify();
  }

  /**
   * A click on a line of the diff. With the composer open on that side in the round shown,
   * it makes a range and keeps the text. Any other click does what `composerStep` says.
   * @param {string} path The file the line is drawn under.
   * @param {string} key
   * @param {Context} cx
   */
  pick(path, key, cx) {
    // The composer keeps its thread while it's open in one.
    if (!this.diff || (this.mode && this.mode.kind !== "comment")) return;
    const steady =
      !this.sending && !movedOn(this.placed?.round ?? null, this.diff);
    /** @type {Place | null} */
    const range = steady ? extendPlace(this.diff, path, key, this.place) : null;
    if (range && !samePlace(range, this.place)) {
      this.widen(range, cx);
      return;
    }
    const place = range ?? placeOfRow(this.diff, path, key);
    if (place) this.compose(place, cx);
  }

  /**
   * Puts the open composer on another range, keeping its text.
   * @param {Place} place
   * @param {Context} cx
   */
  widen(place, cx) {
    this.sides = null;
    // What was said about the lines before isn't about these.
    this.notice = null;
    this.sendError = null;
    this.place = place;
    const block = this.offered();
    const body = this.input.value();
    const grown = grownSuggestion(body, this.suggested?.block ?? null, block);
    if (block && grown !== body) {
      this.input.set_value(grown);
      // Setting the text puts the cursor at its start, where typing would go on.
      this.input.set_selected_range({ start: grown.length, end: grown.length });
      this.suggested = { block, place };
    }
    this.showComposer = true;
    this.input.focus();
    cx.notify();
  }

  /**
   * The pointer's place against the page, in the mod's pixels.
   * @param {{ x: number, y: number }} point
   */
  modPoint(point) {
    const zoom = /** @type {number | undefined} */ (settings().zoom) ?? 1;
    return { x: point.x / zoom, y: point.y / zoom };
  }

  /** @param {number} y How far down the page's box, in the mod's pixels. */
  rowAtPointer(y) {
    return rowUnder(this.drawn(), y + this.scroll.offset().y);
  }

  /**
   * A press on the page, which starts a drag when it's on a line.
   * @param {{ x: number, y: number } | undefined} position
   */
  press(position) {
    this.drag = null;
    this.dragged = false;
    const { diff, finish, mode } = this;
    if (!position || !takesDrag(diff, { finish, mode, going: this.going() }))
      return;
    const { x, y } = this.modPoint(position);
    const row = this.rows[this.rowAtPointer(y)];
    this.drag = pressAt(row?.lines, x, this.width);
  }

  /**
   * Takes a drag to the line now under the pointer.
   * @param {{ x: number, y: number }} position
   * @param {number} height The height of the page's box.
   * @param {Context} cx
   */
  dragTo(position, height, cx) {
    const { drag } = this;
    if (!drag) return;
    const { y } = this.modPoint({ x: 0, y: withinBox(position.y, height) });
    const to = dragEnd(this.rows, drag, this.rowAtPointer(y));
    if (to === null || to === drag.to) return;
    drag.to = to;
    this.dragged = true;
    cx.notify();
  }

  /**
   * The button came up: a drag that moved opens the composer on its lines.
   * @param {import("gpui-kit").MouseButtonEvent} event
   * @param {Context} cx
   */
  release(event, cx) {
    const { drag, diff } = this;
    // The wheel moves the lines under a pointer that hasn't moved.
    if (event.local_position && event.bounds)
      this.dragTo(event.local_position, event.bounds.height, cx);
    this.drag = null;
    const drop = dropAt(diff, drag, this.dragged, {
      mode: this.mode,
      place: this.place,
      round: this.placed?.round ?? null,
    });
    // Every release in the window comes here, and most end no drag.
    if (!drop) return drag ? cx.notify() : undefined;
    if (drop.keeps) return this.widen(drop.place, cx);
    this.compose(drop.place, cx);
  }

  /**
   * The lines to draw as picked: a drag's while it runs, and otherwise the composer's.
   * @param {import("../types/heelr").ReviewDiff} diff
   * @returns {Place | null}
   */
  lit(diff) {
    const { drag } = this;
    if (drag && this.dragged) return dragPlace(diff, drag);
    // A place counted in an earlier round is on another row of this one, or on none.
    return movedOn(this.placed?.round ?? null, diff) ? null : this.place;
  }

  /**
   * A click on a row of the split view: a comment on its line, or first the question of
   * which of its two lines.
   * @param {PairItem} pair
   * @param {Context} cx
   */
  pickPair(pair, cx) {
    // The composer keeps its thread while it's open in one.
    if (!this.diff || (this.mode && this.mode.kind !== "comment")) return;
    const steady =
      !this.sending && !movedOn(this.placed?.round ?? null, this.diff);
    const picked = splitPick(this.diff, pair, steady ? this.place : null);
    if (picked.key !== undefined) {
      this.sides = null;
      this.pick(pair.path, picked.key, cx);
      return;
    }
    if (this.going()) return;
    const again = asksOn(this.sides, pair);
    // The text stays until you say which side it moves to.
    if (this.stepTo({ mode: null }) === "keep") this.sides = null;
    else this.dismiss();
    if (!again) {
      const { path } = pair;
      this.sides = { path, ...picked.ask, round: this.diff.round };
      this.showSides = true;
    }
    cx.notify();
  }

  /**
   * The row under one that changed on both sides, which asks which side the comment is
   * on.
   * @param {PairItem} pair
   * @param {Theme} t
   * @param {number} indent
   * @returns {Line}
   */
  sideRow(pair, t, indent) {
    const buttons = sideButtons(
      Number(pair.left?.old),
      Number(pair.right?.new),
    );
    return {
      key: "sides",
      height: COMPOSER_BUTTONS,
      draw: () =>
        h_flex()
          .id("review-sides")
          .w_full()
          .h(COMPOSER_BUTTONS)
          .flex_none()
          .pl(indent)
          .pr(12)
          .gap(BUTTON_GAP)
          .items_center()
          .children(
            buttons.map((button) =>
              this.push(button.label, t, null, { width: button.width }),
            ),
          )
          .child(
            div()
              .flex_1()
              .min_w(0)
              .truncate()
              .text_size(11)
              .text_color(t.muted)
              .child(this.says().side),
          ),
      click: (cx) => {
        const button = buttonAt(buttons, this.pointer, indent);
        const asked = this.sides;
        if (!button || !asked || !this.diff) return;
        this.sides = null;
        if (button.name !== "cancel")
          this.compose(button.name === "old" ? asked.old : asked.new, cx);
        cx.notify();
      },
    };
  }

  /**
   * Opens the composer in a thread, or closes it when it's already open there for that.
   * @param {Thread} thread
   * @param {"edit" | "ask" | "note" | "kind"} kind
   * @param {string} text What it opens with.
   * @param {Context} cx
   */
  write(thread, kind, text, cx) {
    const where = target(props(), spaces());
    if (!where || this.sending) return;
    const mode = { kind, id: thread.id };
    const step = this.stepTo({ mode });
    if (step === "keep") return this.keepText(cx);
    this.closeOpen();
    if (step === "close") this.handle.focus();
    else {
      this.mode = mode;
      this.filled = text;
      this.placed = {
        where,
        round: thread.round,
        commit: thread.comment?.old_commit ?? null,
        thread,
      };
      this.shut[thread.id] = false;
      this.input.set_value(text);
      this.showComposer = true;
      this.input.focus();
    }
    cx.notify();
  }

  /**
   * Runs a command that changes the review, one at a time, and asks for the diff again.
   * @param {Context} cx
   * @param {Where} where
   * @param {string[]} args
   * @param {(stdout: string, error: string | null, cx: Context) => void} [done] What
   *   follows, with the context to use then. Without one, an error shows at the foot.
   * @param {number} [timeout]
   */
  run(cx, where, args, done, timeout) {
    if (this.sending) return;
    this.sending = true;
    this.sendError = null;
    cx.notify();
    cx.spawn(async (cx) => {
      const { result, failure } = await this.heelr(where, args, timeout);
      this.sending = false;
      this.removing = null;
      const error =
        result?.code === 0
          ? null
          : result
            ? result.stderr.trim()
            : `couldn't run heelr: ${failure?.message ?? failure}`;
      if (done) done(result?.stdout ?? "", error, cx);
      else this.notice = error;
      // A change you made is in the finish list you see next.
      this.adopt = error === null;
      this.refresh(cx, true);
      cx.notify();
    });
  }

  /**
   * Does what a button of a thread's box says, or the key of the same action. A key
   * that decides then moves on to the next thread to decide, and a click stays.
   * @param {Thread} thread
   * @param {string} name
   * @param {Context} cx
   * @param {boolean} [moves]
   */
  act(thread, name, cx, moves = false) {
    const where = target(props(), spaces());
    if (!where || !this.diff || this.sending) return;
    const { id } = thread;
    if (isMine(thread)) {
      if (name === "edit") this.write(thread, "edit", thread.claim, cx);
      if (name !== "remove") return;
      // A comment that's removed is gone for good, so it takes a second click.
      if (this.removing === id)
        return this.run(cx, where, changeArgs(where, id, null), (_, error) => {
          const same = writesIn(this.mode, id);
          this.follow({ same }, error);
          if (error) this.showComposer ||= same;
          else {
            this.shut = withoutThread(this.shut, id);
            this.unfolded = withoutThread(this.unfolded, id);
          }
        });
      this.removing = id;
      return cx.notify();
    }
    if (name === "ask") return this.write(thread, "ask", "", cx);
    const waits = waitingDecision(thread);
    if (name === "edit" && waits)
      return this.write(thread, "note", ownNote(thread) ?? "", cx);
    if (name === "undo") {
      const last = toUndo(this.diff, thread, this.decided);
      if (!last) return;
      return this.run(cx, where, undoArgs(where, last.id), (_, error, cx) => {
        this.notice = error;
        if (!error && last.id !== id) this.open(last, cx);
      });
    }
    if (name !== "fix" && name !== "leave") return;
    // What you added stays when you change your mind.
    const note = ownNote(thread);
    if (waits?.action === name) return moves ? this.moveOn(id, cx) : undefined;
    const at = this.at;
    this.run(
      cx,
      where,
      decideArgs(where, thread, name, { note }),
      (_, error, cx) => {
        this.notice = error;
        if (error) return;
        this.decided = [...this.decided.filter((it) => it !== id), id];
        // You might have gone elsewhere while this ran.
        if (moves && this.at === at) this.moveOn(id, cx);
      },
    );
  }

  /**
   * Shows the thread to decide after `id`, and stays when none is left.
   * @param {string} id
   * @param {Context} cx
   */
  moveOn(id, cx) {
    const next = this.diff && nextToDecide(this.diff, id);
    if (!next) return;
    const from = { id, path: this.general ? null : this.file };
    this.open(next, cx);
    this.moved = { from, to: this.at };
  }

  /**
   * Does what the click on a kind's row says: ticks it with the finding's own words, takes
   * the tick off, or opens the words to change.
   * @param {Thread} thread
   * @param {string} name
   * @param {Context} cx
   */
  tick(thread, name, cx) {
    const where = target(props(), spaces());
    if (!where || !thread.decision || this.sending) return;
    if (name === "kind")
      return this.write(thread, "kind", thread.decision.kind ?? "", cx);
    this.run(cx, where, tickArgs(where, thread), (_, error) => {
      this.notice = error;
    });
  }

  /**
   * Tells heelr that you read each answer the page has drawn, so the finish list doesn't
   * say you haven't. The box stays open, though its thread might now be settled.
   * @param {Context} cx
   */
  tellRead(cx) {
    const where = target(props(), spaces());
    // A page that's still to scroll shows other rows for a frame or two.
    const when = (this.frontAt ?? this.held)?.when ?? 0;
    const still = !this.reveal && Date.now() - when >= SETTLES_MS;
    if (still && this.describedTall && !this.sending) {
      const on = frontRowsOn(this.heights, this.describedTall, this.frontOn());
      // The diff might be newer than the rows, because a tab that isn't shown draws nothing.
      for (const [id, answer] of answersOn(this.rows.slice(...on), this.told)) {
        this.told.set(id, answer);
        this.seen.set(id, answer);
      }
    }
    if (!where || this.seen.size === 0 || this.sending) return;
    const seen = [...this.seen];
    this.seen.clear();
    cx.spawn(async (cx) => {
      const failed = [];
      for (const [id, answer] of seen) {
        this.shut[id] = false;
        const args = openArgs(where, id, answer);
        const { result } = await this.heelr(where, args);
        if (result?.code !== 0) failed.push({ id, answer });
      }
      this.refresh(cx, true);
      if (failed.length === 0) return;
      // The overview tells heelr again after a while, unless a newer answer was told since.
      await cx.sleep(REFRESH_MS);
      for (const { id, answer } of failed)
        if (this.told.get(id) === answer) this.told.delete(id);
    });
  }

  /**
   * Opens the finish list, or closes it when it's already open.
   * @param {Context} cx
   */
  decide(cx) {
    if (this.going()) return;
    if (this.stepTo({ mode: null }) === "keep") return this.keepText(cx);
    const open = this.finish !== null;
    this.dismiss();
    if (!open) this.finish = this.diff?.finish ?? null;
    cx.notify();
  }

  // Closes the composer and the finish list, whichever is open. It isn't named `close`,
  // because the app calls a view's `close` when the copy itself closes.
  dismiss() {
    this.closeOpen();
    this.handle.focus();
  }

  // Closes them once a command has run. Something might have opened above the pane while
  // it ran, so the pane keeps the keys only if it still has them.
  settle() {
    if (this.holds()) this.dismiss();
    else this.closeOpen();
  }

  /**
   * Closes the box a command was sent from, or says what went wrong.
   * @param {Parameters<typeof afterSend>[0]} box
   * @param {string | null} error
   */
  follow(box, error) {
    const { close, sendError, notice } = afterSend(box, error);
    if (close) this.settle();
    this.sendError = sendError;
    this.notice = notice;
  }

  // Whether the composer's text is on its way. It stays until heelr has it, because
  // heelr can refuse it.
  going() {
    return this.sending && this.mode !== null;
  }

  // Closes the composer and the finish list, and discards the text, without taking the
  // focus. A render can call it: the app refuses a render the focus, but not plain text.
  closeOpen() {
    this.sides = null;
    this.drag = null;
    this.suggested = null;
    this.mode = null;
    this.filled = "";
    this.place = null;
    this.placed = null;
    this.removing = null;
    this.finish = null;
    this.armed = null;
    this.choosing = null;
    this.sendError = null;
    this.notice = null;
    this.input.set_value("");
  }

  // Has the pane's timer close the line about a submission, once the worker has it.
  closeReceipt() {
    const { receipt, diff } = this;
    if (!receipt || !diff || this.closing?.receipt === receipt) return;
    if (receiptCloses(receipt, diff))
      this.closing = { receipt, at: Date.now() + RECEIPT_MS };
  }

  // Whether the finish list changed after you opened it, by an answer or a new round.
  stale() {
    return !!this.finish && this.diff?.finish.stamp !== this.finish.stamp;
  }

  /**
   * Does what the finish list's button says, or shows the list again when it changed.
   * @param {Context} cx
   */
  submit(cx) {
    const where = target(props(), spaces());
    const list = this.finish;
    if (!where || !this.diff || !list || this.sending) return;
    if (this.stale()) {
      this.finish = this.diff.finish;
      this.sendError = null;
      this.armed = null;
      return cx.notify();
    }
    const now = Date.now();
    const step = finishStep(list, this.diff.finish, this.armed, now);
    if (!step || step.press === "wait") return;
    if (step.press === "arm") {
      this.armed = armedFor(list, this.diff.finish, now);
      this.sendError = null;
      return cx.notify();
    }
    // The review it's sent in, taken now: the pane follows the active space, which can
    // change while the command runs.
    const { space, worktree } = this.diff;
    const review = { space, worktree, round: list.round };
    this.run(
      cx,
      where,
      finishArgs(where, list, step.press === "anyway"),
      (stdout, error) => {
        // You might have begun a comment while this ran.
        this.follow({ same: this.finish === list }, error);
        if (!error) this.receipt = receipt(stdout, review);
        this.closeReceipt();
      },
      SUBMIT_TIMEOUT_MS,
    );
  }

  /**
   * Does what a button of the composer says. The text goes to the review and the round the
   * composer was opened in.
   * @param {string} name
   * @param {Context} cx
   */
  send(name, cx) {
    const { mode, place, placed } = this;
    if (!mode || !placed || this.sending) return;
    if (name === "cancel") {
      this.dismiss();
      return cx.notify();
    }
    if (name === "suggest") {
      const block = this.offered();
      const body = this.input.value();
      const filled = withSuggestion(body, block ?? "");
      if (block && this.place && filled !== body)
        this.suggested = { block, place: this.place };
      this.input.set_value(filled);
      this.input.focus();
      return cx.notify();
    }
    const thread = this.composedIn(mode);
    const { where, round } = placed;
    const at = { round, place, thread };
    const text = this.input.value();
    const args = composerArgs(where, mode, name, text, at);
    if (!args) {
      this.sendError = "Say what you want first";
      this.showComposer = true;
      return cx.notify();
    }
    this.run(
      cx,
      where,
      args,
      (stdout, error) => {
        // You might have opened the composer elsewhere, or typed more, while this ran.
        const same = this.mode === mode;
        const now = this.input.value();
        const left = leftOver(mode, name, text, now, stdout);
        this.follow({ same, left, says: askedNote(stdout) }, error);
        if (!same) return;
        if (error) this.showComposer = true;
        else if (left) this.goOn(left, now);
      },
      name === "ask" ? SUBMIT_TIMEOUT_MS : undefined,
    );
  }

  /**
   * The thread the composer is open in. Another round than the one it was opened in might
   * not hold it.
   * @param {Mode} mode
   */
  composedIn(mode) {
    if (!("id" in mode)) return null;
    return threadOf(this.diff, mode.id) ?? this.placed?.thread ?? null;
  }

  /**
   * Leaves the composer open with what heelr doesn't have yet.
   * @param {NonNullable<ReturnType<typeof leftOver>>} left
   * @param {string} now
   */
  goOn({ mode, text }, now) {
    // A comment that was recorded has a thread, and its text goes in there.
    if (mode.kind === "edit") this.place = null;
    this.mode = mode;
    if (text !== now) {
      // Setting the text puts the cursor at its start, and you might still be typing.
      const { start, end } = this.input.selected_range();
      const cut = now.length - text.length;
      this.input.set_value(text);
      this.input.set_selected_range({
        start: Math.max(0, start - cut),
        end: Math.max(0, end - cut),
      });
    }
    this.showComposer = true;
  }

  // The lines a suggestion on the composer's place would change, or null. A place counted
  // in an earlier round has other lines than the pane shows.
  offered() {
    const { diff, mode, place } = this;
    if (!diff || !mode || movedOn(this.placed?.round ?? null, diff))
      return null;
    if (mode.kind === "comment" && place) return suggestion(diff, place);
    const mine = mode.kind === "edit" ? threadOf(diff, mode.id) : null;
    return mine ? suggestion(diff, placeFor(mine)) : null;
  }

  /**
   * One row of a thread's box, with its piece of the border. A low last row's piece starts
   * above the row, because the app cuts a radius to half its element's height.
   * @param {string} id
   * @param {number} height
   * @param {{ marked: boolean, indent: number, first?: boolean, last?: boolean }} at
   * @param {Theme} t
   * @param {Drawn} child
   */
  boxRow(
    id,
    height,
    { marked, indent, first = false, last = false },
    t,
    child,
  ) {
    return h_flex()
      .id(id)
      .w_full()
      .h(height)
      .flex_none()
      .pl(indent)
      .pr(12)
      .when(first, (el) => el.pt(6))
      .when(last, (el) => el.pb(BOX.under))
      .child(
        div()
          .relative()
          .flex_1()
          .min_w(0)
          .h_full()
          .overflow_hidden()
          .child(
            div()
              .absolute()
              .top(last && !first ? -CORNER : 0)
              .bottom(0)
              .left(0)
              .right(0)
              // An element has one border colour, so the edge is a layer that shows 2
              // pixels at the left of what's over it.
              .child(
                div()
                  .absolute()
                  .top(0)
                  .left(0)
                  .w(2 * CORNER)
                  .h_full()
                  .bg(marked ? t.accent : t.border)
                  .when(first, (el) => el.rounded_tl(CORNER))
                  .when(last, (el) => el.rounded_bl(CORNER)),
              )
              .child(
                h_flex()
                  .ml(2)
                  .h_full()
                  .px(12)
                  .gap(BUTTON_GAP)
                  .items_center()
                  .overflow_hidden()
                  .bg(t.raised)
                  .border_color(t.border)
                  .border_r(1)
                  .when(first, (el) => el.border_t(1).rounded_t(CORNER))
                  .when(last, (el) => el.border_b(1).rounded_b(CORNER))
                  .child(child),
              ),
          ),
      );
  }

  /**
   * A short word in a border.
   * @param {import("./logic.js").Chip} chip
   * @param {Theme} t
   */
  chip(chip, t) {
    return h_flex()
      .h(18)
      .flex_none()
      .px(5)
      .items_center()
      .rounded(4)
      .border_1()
      .border_color(t[chip.colour])
      .text_size(11)
      .text_color(t[chip.colour])
      .child(chip.text);
  }

  /**
   * The labelled paragraphs of a thread's box, already cut into rows, so they're as high
   * as their row of the list.
   * @param {(import("./logic.js").DetailPart & ReturnType<typeof detailRows>[number])[]} parts
   * @param {string} key What tells its links from another box's.
   * @param {Theme} t
   */
  parts(parts, key, t) {
    return v_flex()
      .size_full()
      .gap(DETAIL.gap)
      .children(
        parts.map((part, n) =>
          v_flex()
            .flex_none()
            .child(
              div()
                .h(DETAIL.label)
                .flex_none()
                .truncate()
                .text_size(11)
                .text_color(t.muted)
                .child(part.label),
            )
            .children(
              part.rows.map((row, at) =>
                part.inked
                  ? this.codeRow(part.inked[at], part.code === "added", t)
                  : part.said
                    ? this.saidRow(part.said[at], `${key}-${n}-${at}`, t)
                    : div()
                        .h(DETAIL.row)
                        .flex_none()
                        .whitespace_nowrap()
                        .child(row || " "),
              ),
            ),
        ),
      );
  }

  /**
   * A row of text that holds a list, code, or other marked words: its item's mark, then its
   * words, each in its look.
   * @param {import("./logic.js").SaidRow} row
   * @param {string} key What tells its links from another row's.
   * @param {Theme} t
   */
  saidRow({ mark, indent, hang, runs }, key, t) {
    return h_flex()
      .h(DETAIL.row)
      .flex_none()
      .whitespace_nowrap()
      .child(div().w(hang).pl(indent).flex_none().child(mark))
      .children(
        runs.map(({ text, code, bold, italic, link }, at) => {
          const words = div()
            .relative()
            .flex_none()
            .when(code, (el) => el.font_family(codeFont()).text_size(12))
            .when(italic === true, (el) => el.italic())
            .child(text)
            // The app's text font has one weight, so the words are drawn twice to be bolder.
            .when(bold === true, (el) =>
              el.child(div().absolute().top(0).left(0.6).child(text)),
            );
          return link ? this.webLink(link, `${key}-${at}`, t, [words]) : words;
        }),
      );
  }

  /**
   * Words that open a web page, and say its address on hover. The app opens it itself,
   * because a row of the list takes no handler. An address it refuses is drawn as text.
   * @param {string} link
   * @param {string} key
   * @param {Theme} t
   * @param {any[]} words
   */
  webLink(link, key, t, words) {
    try {
      return (
        div()
          .id(`said-tip-${key}`)
          .flex_none()
          // The app gives a `Link` no tooltip of its own.
          .tooltip(link)
          .child(
            Link.new(`said-link-${key}`)
              .href(link)
              .tab_stop(false)
              .cursor_pointer()
              .underline()
              .text_color(t.accent)
              .children(words),
          )
      );
    } catch {
      return div().flex_none().children(words);
    }
  }

  /**
   * A row of code in a finding's or a comment's box, in the file's colours. A line the
   * engineer suggests has the colour of an added line behind it.
   * @param {import("./logic.js").Run[]} runs
   * @param {boolean} added
   * @param {Theme} t
   */
  codeRow(runs, added, t) {
    const row = runs.length > 0 ? runs : [{ text: " ", kind: null }];
    const widths = this.widths(row);
    return h_flex()
      .h(DETAIL.row)
      .flex_none()
      .px(CODE_PAD)
      .whitespace_nowrap()
      .font_family(codeFont())
      .text_size(/** @type {number} */ (settings().font_size))
      .when(added, (el) => el.bg(coloursOf(this.diff).added.line))
      .children(
        row.map((run, n) =>
          div()
            .flex_none()
            .when(widths[n] !== null, (el) => el.w(widths[n] ?? 0))
            .when(run.kind !== null, (el) =>
              el.text_color(t[INK[run.kind ?? "comment"]]),
            )
            .child(run.text),
        ),
      );
  }

  /**
   * The composer as rows: a box of its own under a line, or the middle of a thread's box.
   * A row takes one click, so the pointer's place says which button was clicked.
   * @param {Mode} mode
   * @param {Theme} t
   * @param {boolean} [marked] Whether the thread it's in has the accent edge. Left out
   *   under a line.
   * @returns {Line[]}
   */
  composerRows(mode, t, marked) {
    const alone = marked === undefined;
    const at = { marked: marked ?? true, indent: BOX_LEFT };
    const buttons = composerButtons(
      mode,
      this.offered() !== null,
      this.diff?.pull,
    );
    const error = this.composerErrors(this.room());
    const text =
      typedHeight(this.typedText, this.pane) + COMPOSER_PAD + (alone ? 6 : 0);
    const lines = wrapped(buttons, this.room());
    return [
      {
        key: "composer",
        height: text,
        draw: () =>
          this.boxRow(
            "composer",
            text,
            { ...at, first: alone },
            t,
            this.composerText(t),
          ),
      },
      ...(error.length > 0
        ? [
            {
              key: "composer-error",
              height: error.length * ERROR_ROW,
              draw: () =>
                this.boxRow(
                  "composer-error-row",
                  error.length * ERROR_ROW,
                  at,
                  t,
                  this.composerError(error, t),
                ),
            },
          ]
        : []),
      ...lines.map((line, n) => {
        const last = n === lines.length - 1;
        const key = last ? "composer-buttons" : `composer-buttons|${n}`;
        const height = COMPOSER_BUTTONS + (last && alone ? BOX.under : 0);
        return {
          key,
          height,
          draw: () =>
            this.boxRow(
              `${key}-row`,
              height,
              { ...at, last: last && alone },
              t,
              this.composerFoot(mode, line, t, false, last),
            ),
          click: (/** @type {Context} */ cx) => {
            const button = buttonAt(line, this.pointer, BOX_INNER);
            if (button) this.send(button.name, cx);
          },
        };
      }),
    ];
  }

  // How wide a row of buttons in a thread's box can be.
  room() {
    return this.width - BOX_INNER - 25;
  }

  /**
   * Why the composer couldn't send, as the rows it takes. Empty when nothing failed.
   * @param {number} width
   */
  composerErrors(width) {
    return this.sendError && !this.sending
      ? errorRows(this.sendError, width)
      : [];
  }

  /**
   * @param {string[]} rows What [`composerErrors`] gives.
   * @param {Theme} t
   */
  composerError(rows, t) {
    return v_flex()
      .id("composer-error")
      .w_full()
      .h(rows.length * ERROR_ROW)
      .flex_none()
      .text_size(12)
      .text_color(t.blocked)
      .children(rows.map((row) => div().h(ERROR_ROW).truncate().child(row)));
  }

  /**
   * A row of the composer's buttons, and beside the last of them what it's for.
   * @param {Mode} mode
   * @param {ReturnType<typeof composerButtons>} buttons
   * @param {Theme} t
   * @param {boolean} live Whether each button takes its own click, as one outside a list can.
   * @param {boolean} last Whether it's the last row.
   */
  composerFoot(mode, buttons, t, live, last) {
    const round = this.diff?.round ?? 0;
    const thread = this.composedIn(mode);
    const place = this.place ?? (thread ? placeFor(thread) : placeOfFile(null));
    const says = composerLabel(
      mode,
      placeLabel(
        place,
        this.placed?.round ?? round,
        round,
        this.placed?.commit,
      ),
      this.diff?.pull,
    );
    return h_flex()
      .id(`composer-buttons-${buttons[0].name}`)
      .w_full()
      .h(COMPOSER_BUTTONS)
      .flex_none()
      .gap(BUTTON_GAP)
      .items_center()
      .children(
        buttons.map((button) =>
          this.push(
            button.label,
            t,
            live ? (_event, cx) => this.send(button.name, cx) : null,
            { go: button.go, width: button.width },
          ),
        ),
      )
      .when(last && this.sending, (el) => el.child(spinner(t)))
      .when(last, (el) =>
        el.child(
          div()
            .flex_1()
            .min_w(0)
            .truncate()
            .text_size(11)
            .text_color(t.muted)
            .child(
              this.sending
                ? this.says().sending
                : composerLine(
                    mode,
                    says,
                    this.place,
                    staleSuggestion(
                      this.input.value(),
                      this.suggested?.place ?? null,
                      this.place,
                    ),
                    this.diff?.pull,
                  ),
            ),
        ),
      );
  }

  /**
   * The box the composer's text is typed in.
   * @param {Theme} t
   */
  composerText(t) {
    return this.typedLook(Textarea.new(this.input))
      .w_full()
      .h(typedHeight(this.typedText, this.pane))
      .p(8)
      .rounded(8)
      .border_1()
      .border_color(this.typing === this.input ? t.accent : t.border)
      .bg(t.background)
      .text_color(t.foreground);
  }

  /**
   * The composer's text as it's set, in the code font once it holds a suggestion.
   * @template {Drawn} E
   * @param {E} el
   * @returns {E}
   */
  typedLook(el) {
    return el
      .text_size(13)
      .line_height(`${TYPED.line}px`)
      .when(suggests(this.input.value()), (it) => it.font_family(codeFont()));
  }

  /**
   * A row of letters, unseen, because the app gives a text's width only once it's laid out.
   * It sets the width this render takes a letter to have.
   */
  letterMeasure() {
    const font = codeFont();
    const size = /** @type {number} */ (settings().font_size);
    const zoom = zoomOf();
    this.mono = letterWidth(this.letter, font, size);
    this.measured = this.letter?.font === font;
    return (
      div()
        // Another font, size, or zoom is another element, so the app says its size again.
        .id(`letter-measure-${font}-${size}-${zoom}`)
        .absolute()
        .top(0)
        .left(0)
        .invisible()
        .whitespace_nowrap()
        .font_family(font)
        .text_size(size)
        .on_size_change((box, cx) => {
          this.letter = letterOfSample(font, size, box.width / zoom);
          const mono = letterWidth(this.letter, font, size);
          if (this.measured && this.mono === mono) return;
          // The lines wrap elsewhere, so the row at the top is kept there.
          this.refit = true;
          cx.notify();
        })
        .child(SAMPLE)
    );
  }

  /**
   * How wide to draw each run of a row of code. Until the font is measured, each has its own.
   * @param {{ text: string }[]} runs
   */
  widths(runs) {
    return this.measured
      ? runWidths(runs, this.mono, zoomOf())
      : runs.map(() => null);
  }

  /**
   * The composer's text again, unseen, because the app tells a mod how high an element is
   * and not how many rows a box's text takes. Its sides are where that text wraps.
   * @param {boolean} foot Whether the composer is at the foot of the page.
   * @param {boolean} asked Whether this render goes to the composer's buttons.
   */
  typedMeasure(foot, asked) {
    const [left, right] = foot ? [21, 31] : [BOX_LEFT + 23, STRIP.width + 44];
    const text = this.input.value();
    const render = { asked, before: this.drawnText, text };
    this.drawnText = text;
    return this.typedLook(div())
      .id("composer-measure")
      .absolute()
      .top(0)
      .left(left)
      .right(right)
      .invisible()
      .whitespace_normal()
      .on_size_change((box, cx) => {
        const high = typedHeight(this.typedText, this.pane);
        const wide = box.width / zoomOf() + left + right;
        const follows = followsText(render, this.paneWide, wide);
        this.paneWide = wide;
        this.typedText = box.height / zoomOf();
        if (typedHeight(this.typedText, this.pane) === high) return;
        if (follows) this.showComposer = true;
        cx.notify();
      })
      .child(`${text} `);
  }

  /**
   * The composer's bar, at the foot of the page, for text that has no row of the page to go
   * under: a comment on a whole file, on the overview, or on lines the page doesn't
   * show.
   * @param {Mode} mode
   * @param {Theme} t
   */
  composer(mode, t) {
    const buttons = composerButtons(
      mode,
      this.offered() !== null,
      this.diff?.pull,
    );
    const error = this.composerErrors(this.width - 24);
    return v_flex()
      .id("review-composer")
      .flex_none()
      .px(12)
      .pt(8)
      .border_t(1)
      .border_color(t.border)
      .bg(t.raised)
      .child(this.composerText(t))
      .when(error.length > 0, (el) =>
        el.child(this.composerError(error, t).mt(8)),
      )
      .children(
        wrapped(buttons, this.width - 24).map((line, n, lines) =>
          this.composerFoot(mode, line, t, true, n === lines.length - 1),
        ),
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
   * @param {PageItem | PairItem} item
   * @param {import("../types/heelr").ReviewDiff} diff
   * @param {Theme} t
   * @param {number} size The font size.
   * @param {number} gutter The width of a line number.
   * @returns {Line[]}
   */
  item(item, diff, t, size, gutter) {
    const height = rowHeight(size);
    const key = `${item.kind}|${item.path}|${item.key}`;
    if (item.kind === "pair")
      return this.pairRow(item, key, diff, t, size, gutter);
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
    if (item.kind === "thread") {
      const thread = threadOf(diff, item.id);
      return thread ? this.thread(thread, key, diff, t) : [];
    }
    const columns = fullColumns(this.width, gutter, this.mono);
    const text = wrap(item.text, columns, 20, columnsOf(item.text));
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
   * A row of the split view: a line of the base on the left and a line of the snapshot
   * on the right. Each half wraps on its own, and the row is as high as the higher one.
   * @param {PairItem} item
   * @param {string} key
   * @param {import("../types/heelr").ReviewDiff} diff
   * @param {Theme} t
   * @param {number} size
   * @param {number} gutter
   * @returns {Line[]}
   */
  pairRow(item, key, diff, t, size, gutter) {
    const height = rowHeight(size);
    const columns = halfColumns(this.width, gutter, this.mono);
    // A half of a narrow pane holds few columns, and a longer row would be cut off.
    const cut = (/** @type {string} */ text) =>
      wrap(text, columns, 1, columnsOf(text));
    const left = item.left ? cut(item.left.text) : [];
    const right = item.right ? cut(item.right.text) : [];
    const rows = Math.max(left.length, right.length);
    const half = (
      /** @type {RowItem | null} */ line,
      /** @type {string[]} */ text,
      /** @type {boolean} */ base,
    ) => {
      // A line both sides hold is drawn twice, and only the side you're on is marked.
      const place = this.lit(diff);
      const picked =
        line !== null &&
        inPlace(diff, line.path, line.key, place) &&
        (line.kind !== "context" || base === (place?.old === true));
      const [colour, sign, tint] = this.tone(line, t);
      return h_flex()
        .flex_1()
        .flex_basis(0)
        .min_w(0)
        .h_full()
        .gap(LINE.gap)
        .items_start()
        .overflow_hidden()
        .border_l(LINE.bar)
        .border_color(picked ? t.accent : NO_EDGE)
        .when(line === null, (el) => el.bg(t.raised))
        .when(tint !== null, (el) => el.bg(/** @type {Tint} */ (tint).line))
        .when(picked && tint === null, (el) => el.bg(t.selected))
        .child(
          div()
            .w(gutter + 2 * LINE.edge)
            .h_full()
            .px(LINE.edge)
            .flex_none()
            .text_right()
            .whitespace_nowrap()
            .text_color(tint ? t.foreground : t.dim)
            .when(tint !== null, (el) =>
              el.bg(/** @type {Tint} */ (tint).gutter),
            )
            .child((base ? line?.old : line?.new) ?? ""),
        )
        .child(
          div()
            .w(Math.ceil(this.mono))
            .flex_none()
            .text_color(colour)
            .child(sign),
        )
        .child(line ? this.code(line, text, t, height) : div());
    };
    return [
      {
        key,
        height: rows * height,
        draw: () =>
          h_flex()
            .id(key)
            .w_full()
            .h(rows * height)
            .flex_none()
            .font_family(codeFont())
            .text_size(size)
            .cursor_pointer()
            .hover((el) => el.bg(t.hover))
            .child(half(item.left, left, true))
            .child(div().w(1).h_full().flex_none().bg(t.border))
            .child(half(item.right, right, false)),
        click: (cx) => this.pickPair(item, cx),
      },
    ];
  }

  /**
   * The colour of a line's sign, its sign, and its tints, or null for a line the change
   * kept.
   * @param {RowItem | null} line
   * @param {Theme} t
   * @returns {[Color, string, Tint | null]}
   */
  tone(line, t) {
    const { added, removed } = coloursOf(this.diff);
    return line?.kind === "added"
      ? [added.full, "+", added]
      : line?.kind === "removed"
        ? [removed.full, "−", removed]
        : [t.dim, " ", null];
  }

  /**
   * A line's text, coloured, on as many rows as it takes.
   * @param {RowItem} item
   * @param {string[]} text
   * @param {Theme} t
   * @param {number} height The height of a row.
   */
  code(item, text, t, height) {
    const [, , tint] = this.tone(item, t);
    const rows = markRuns(
      this.ink(item, text),
      wordsOf(this.pairs, this.changed, item.key),
    );
    return v_flex()
      .flex_1()
      .min_w(0)
      .children(
        rows.map((runs) => {
          const widths = this.widths(runs);
          return h_flex()
            .h(height)
            .flex_none()
            .whitespace_nowrap()
            .children(
              runs.map((run, n) =>
                div()
                  .flex_none()
                  .when(widths[n] !== null, (el) => el.w(widths[n] ?? 0))
                  .when(run.kind !== null, (el) =>
                    el.text_color(t[INK[run.kind ?? "comment"]]),
                  )
                  .when("mark" in run && run.mark === true, (el) =>
                    el.bg(/** @type {Tint} */ (tint).word),
                  )
                  .child(run.text),
              ),
            );
        }),
      );
  }

  /**
   * The rows of a thread's box: its chips, which open and close it, what it says, its
   * buttons, the tick of a kind not to raise again, and its folds.
   * @param {Thread} thread
   * @param {string} key
   * @param {import("../types/heelr").ReviewDiff} diff
   * @param {Theme} t
   * @returns {Line[]}
   */
  thread(thread, key, diff, t) {
    const { id } = thread;
    const indent = BOX_LEFT;
    const inner = BOX_INNER;
    const shut =
      this.shut[id] ?? (thread.group === "settled" && !thread.unopened);
    const at = { marked: this.at === key, indent };
    const mono = this.mono;
    const laid = (/** @type {import("./logic.js").DetailPart[]} */ parts) =>
      detailRows(parts, this.width - indent - 12, mono);
    const mark = (/** @type {Context} */ cx) => {
      this.at = key;
      cx.notify();
    };
    const line = (/** @type {string} */ text) =>
      div()
        .flex_1()
        .min_w(0)
        .truncate()
        .text_size(12)
        .text_color(t.muted)
        .child(text);
    // The chips go under each other from where the first starts, after the box's mark and id.
    const lead = 18 + id.length * 8;
    const chipRoom = this.room() - lead - CHIP_GAP;
    const chipped = wrapped(chipsOf(diff, thread), chipRoom, CHIP_GAP);
    const chipLines = chipped.length > 0 ? chipped : [[]];
    /** @type {Line[]} */
    const rows = chipLines.map((chips, n) => {
      const first = n === 0;
      const last = n === chipLines.length - 1;
      const under = shut && last ? BOX.under : 0;
      const height = (first ? BOX.top : BOX.chips) + under;
      const name = first ? key : `chips${n}|${key}`;
      return {
        key: name,
        height,
        ...(first ? { note: id } : {}),
        draw: () =>
          this.boxRow(
            name,
            height,
            { ...at, first, last: shut && last },
            t,
            h_flex()
              .size_full()
              .gap(CHIP_GAP)
              .items_center()
              .cursor_pointer()
              .child(
                h_flex()
                  .w(lead)
                  .flex_none()
                  .gap(CHIP_GAP)
                  .text_size(11)
                  .children(
                    first
                      ? [
                          div()
                            .text_color(t.muted)
                            .child(shut ? "▸" : "▾"),
                          div().font_semibold().child(id),
                        ]
                      : [],
                  ),
              )
              .children(chips.map((chip) => this.chip(chip, t)))
              .when(last && spins(thread, diff.standing), (el) =>
                el.child(spinner(t)),
              )
              .when(shut && last, (el) =>
                el.child(line(pathShown(diff.pull, summaryOf(thread)))),
              ),
          ),
        click: (/** @type {Context} */ cx) => {
          this.shut[id] = !shut;
          mark(cx);
        },
      };
    });
    if (shut) return rows;
    const { parts, folds } = boxOf(thread, diff.pull);
    const body = laid(parts);
    const buttons = threadButtons(thread, this.removing === id);
    const tick = kindRow(thread);
    const stands = standsAt(thread, diff.pull);
    /** @type {[string, number] | undefined} */
    const answer = thread.unopened ? [id, lastAnswer(thread)] : undefined;
    rows.push(
      {
        key: `parts|${key}`,
        answer,
        height: detailHeight(body),
        draw: () => {
          // The overview draws each of its rows, and `tellRead` finds those on screen.
          if (answer && !this.fronted) this.seen.set(...answer);
          return this.boxRow(
            `parts|${key}`,
            detailHeight(body),
            at,
            t,
            this.parts(body, key, t),
          );
        },
        click: mark,
      },
      ...wrapped(buttons, this.room()).map((line, n) => ({
        key: `buttons${n || ""}|${key}`,
        height: BOX.buttons,
        draw: () =>
          this.boxRow(
            `buttons${n || ""}|${key}`,
            BOX.buttons,
            at,
            t,
            h_flex()
              .size_full()
              .gap(BUTTON_GAP)
              .items_center()
              .children(
                line.map((button) => this.push(button.label, t, null, button)),
              ),
          ),
        click: (/** @type {Context} */ cx) => {
          mark(cx);
          const button = buttonAt(line, this.pointer, inner);
          if (button) this.act(thread, button.name, cx);
        },
      })),
    );
    if (stands)
      rows.push({
        key: `stands|${key}`,
        height: BOX.fold,
        draw: () => this.boxRow(`stands|${key}`, BOX.fold, at, t, line(stands)),
        click: mark,
      });
    if (tick)
      rows.push(
        ...wrapped(tick.buttons, this.room()).map((buttons, n) => ({
          key: `kind${n || ""}|${key}`,
          height: BOX.fold,
          draw: () =>
            this.boxRow(
              `kind${n || ""}|${key}`,
              BOX.fold,
              at,
              t,
              h_flex()
                .size_full()
                .gap(BUTTON_GAP)
                .items_center()
                .children(
                  buttons.map((button) =>
                    button.name === "tick"
                      ? line(button.label)
                          .flex_none()
                          .w(button.width)
                          .cursor_pointer()
                      : this.push(button.label, t, null, button),
                  ),
                ),
            ),
          click: (/** @type {Context} */ cx) => {
            const button = buttonAt(buttons, this.pointer, inner);
            if (button) this.tick(thread, button.name, cx);
          },
        })),
      );
    if (tick?.kind) {
      const words = laid([{ label: "Not raised again", text: tick.kind }]);
      rows.push({
        key: `kind-words|${key}`,
        height: detailHeight(words),
        draw: () =>
          this.boxRow(
            `kind-words|${key}`,
            detailHeight(words),
            at,
            t,
            this.parts(words, `kind-words|${key}`, t),
          ),
        click: mark,
      });
    }
    const mode = this.mode;
    if (mode && "id" in mode && isNamed(thread, mode.id))
      rows.push(...this.composerRows(mode, t, at.marked));
    for (const fold of folds) {
      const name = `${fold.name}|${key}`;
      const open = this.unfolded[name] === true;
      rows.push({
        key: name,
        height: BOX.fold,
        draw: () =>
          this.boxRow(
            name,
            BOX.fold,
            at,
            t,
            line(`${open ? "▾" : "▸"} ${fold.label}`),
          ),
        click: (cx) => {
          this.unfolded[name] = !open;
          mark(cx);
        },
      });
      if (!open) continue;
      const told = laid(fold.parts);
      rows.push({
        key: `open|${name}`,
        height: detailHeight(told),
        draw: () =>
          this.boxRow(
            `open|${name}`,
            detailHeight(told),
            at,
            t,
            this.parts(told, name, t),
          ),
      });
    }
    // The box ends with a row of its own, so every row above it draws the same.
    rows.push({
      key: `end|${key}`,
      height: BOX.under + CORNER,
      draw: () =>
        this.boxRow(
          `end|${key}`,
          BOX.under + CORNER,
          { ...at, last: true },
          t,
          div(),
        ),
    });
    return rows;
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
    const composing = inPlace(diff, item.path, item.key, this.lit(diff));
    const [colour, sign, tint] = this.tone(item, t);
    const number = (/** @type {string} */ text) =>
      div()
        .w(gutter)
        .flex_none()
        .text_right()
        .whitespace_nowrap()
        .text_color(tint ? t.foreground : t.dim)
        .child(text);
    return h_flex()
      .id(id)
      .w_full()
      .h(text.length * height)
      .flex_none()
      .gap(LINE.gap)
      .items_start()
      .font_family(codeFont())
      .text_size(size)
      .border_l(LINE.bar)
      .border_color(composing ? t.accent : NO_EDGE)
      .cursor_pointer()
      .when(tint !== null, (el) => el.bg(/** @type {Tint} */ (tint).line))
      .when(composing && tint === null, (el) => el.bg(t.selected))
      .when(tint === null, (el) => el.hover((over) => over.bg(t.hover)))
      .child(
        h_flex()
          .h_full()
          .px(LINE.edge)
          .gap(LINE.gap)
          .flex_none()
          .items_start()
          .when(tint !== null, (el) => el.bg(/** @type {Tint} */ (tint).gutter))
          .child(number(item.old))
          .child(number(item.new)),
      )
      .child(
        div()
          .w(Math.ceil(this.mono))
          .flex_none()
          .text_color(colour)
          .child(sign),
      )
      .child(this.code(item, text, t, height));
  }

  /**
   * A line's runs of colour on each row it's drawn on. A line is read once, because the
   * list draws its rows again at every frame of a scroll.
   * @param {Extract<PageItem, { old: string }>} item
   * @param {string[]} text The line's text, cut into the rows it's drawn on.
   */
  ink(item, text) {
    // Under the key Prism's task stores a line's runs, so its colours are drawn.
    let runs = this.inked.get(item.key);
    if (!runs) {
      runs = tokens(item.text, languageOf(item.path));
      this.inked.set(item.key, runs);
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
      .tooltip(pathShown(this.diff?.pull, row.path))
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
          .text_color(letterColour(row.mark, coloursOf(this.diff), t))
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
      .when(row.threads > 0, (el) => el.child(count(row.threads, t.muted)))
      .when(row.viewed, (el) =>
        el.child(div().flex_none().text_size(11).text_color(t.idle).child("✓")),
      );
  }

  /**
   * The rail: the overview, the threads by what each waits for, and the
   * files. While the filter has text, it shows the files alone.
   * @param {import("../types/heelr").ReviewDiff} diff
   * @param {Theme} t
   * @returns {Line[]}
   */
  side(diff, t) {
    const row = (/** @type {string} */ key, /** @type {boolean} */ on) =>
      h_flex()
        .id(key)
        .w_full()
        .h(SIDE_ROW)
        .flex_none()
        .gap(8)
        .pl(10)
        .pr(12)
        .items_center()
        .cursor_pointer()
        .border_l(2)
        .border_color(on ? t.accent : "#00000000")
        .when(on, (el) => el.bg(t.selected))
        .hover((el) => el.bg(t.hover));
    const text = (/** @type {string} */ words) =>
      div().flex_1().min_w(0).truncate().child(words);
    const small = (/** @type {string} */ words, /** @type {Color} */ colour) =>
      div().flex_none().text_size(11).text_color(colour).child(words);
    const heading = (
      /** @type {string} */ key,
      /** @type {string} */ title,
      /** @type {string} */ right,
    ) => ({
      key,
      draw: () =>
        h_flex()
          .id(key)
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
    const filter = this.filter.value();
    /** @type {Line[]} */
    const threads = rail(diff).flatMap(({ group, title, rows }) => {
      const open = group !== "settled" || this.settled;
      const name = group === "settled" ? `${open ? "▾" : "▸"} ${title}` : title;
      const head = heading(`group|${group}`, name, String(rows.length));
      const toggle = (/** @type {Context} */ cx) => {
        this.settled = !this.settled;
        cx.notify();
      };
      return [
        group === "settled" ? { ...head, click: toggle } : head,
        ...(open ? rows : []).map((thread) => ({
          key: thread.key,
          draw: () =>
            row(thread.key, this.at === noteKey(thread.path, thread.id))
              .child(small(thread.id, t[thread.colour]).font_semibold())
              .child(text(thread.summary))
              .child(small(thread.right, t.muted)),
          click: (/** @type {Context} */ cx) => this.open(thread, cx),
        })),
      ];
    });
    /** @type {Line} */
    const whole = {
      key: "general",
      draw: () => row("general", this.file === null).child(text(OVERVIEW)),
      click: (cx) => this.show(null, cx),
    };
    return [
      ...(filter.trim() ? [] : [whole, ...threads]),
      heading("files", "Files", progress(this.stamps, this.viewed)),
      ...tree(diff, {
        filter,
        closed: this.closed,
        viewed: this.viewed,
        stamps: this.stamps,
      }).map((file) => ({
        key: file.key,
        draw: () => this.treeRow(file, t),
        click: (/** @type {Context} */ cx) => {
          if (file.kind === "file") return this.show(file.path, cx);
          this.closed[file.path] = file.open;
          cx.notify();
        },
      })),
    ];
  }

  /**
   * The finish list: what goes to the worker, what isn't included, and the one button that
   * fits. When the list changed after you opened it, the button shows it again instead.
   * @param {import("../types/heelr").ReviewDiff} diff
   * @param {import("../types/heelr").FinishList} list
   * @param {Theme} t
   */
  finishList(diff, list, t) {
    const stale = this.stale();
    const small = (/** @type {string} */ text) =>
      div().text_size(11).text_color(t.muted).whitespace_normal().child(text);
    const does = (/** @type {string} */ id, /** @type {string} */ name) => {
      const thread = threadOf(diff, id);
      return (/** @type {unknown} */ _event, /** @type {Context} */ cx) => {
        if (!thread || this.sending) return;
        if (name !== "open") return this.act(thread, name, cx);
        const row = rail(diff)
          .flatMap((group) => group.rows)
          .find((listed) => listed.id === id);
        this.dismiss();
        if (row) this.open(row, cx);
      };
    };
    const step = finishStep(list, diff.finish, this.armed, Date.now());
    const go = stale ? "Show it" : step?.label;
    const why = stale ? null : (step?.why ?? null);
    return (
      v_flex()
        .id("review-finish")
        .flex_none()
        .border_b(1)
        .border_color(t.border)
        .bg(t.raised)
        .child(
          v_flex()
            .id("review-finish-list")
            .max_h(FINISH_MOST)
            .overflow_y_scrollbar()
            .px(12)
            .py(8)
            .gap(4)
            .children(
              finishRows(diff, list).flatMap((group) => [
                div()
                  .pt(4)
                  .text_size(11)
                  .font_semibold()
                  .text_color(t.muted)
                  .child(`${group.title} · ${group.items.length}`),
                ...(group.items.length === 0 ? [small(group.empty)] : []),
                ...group.items.map((item) =>
                  h_flex()
                    .flex_wrap()
                    .gap(8)
                    .py(6)
                    .items_start()
                    .border_t(1)
                    .border_color(t.border)
                    .child(
                      div()
                        .w(32)
                        .flex_none()
                        .text_size(11)
                        .font_semibold()
                        .child(item.id),
                    )
                    .child(
                      v_flex()
                        .flex_1()
                        .min_w(110)
                        .child(div().truncate().child(item.claim))
                        .child(small(`${item.what} · ${item.place}`))
                        .when(item.adds !== null, (el) =>
                          el.child(small(item.adds ?? "")),
                        ),
                    )
                    .children(
                      item.buttons.map((button) =>
                        this.push(button.label, t, does(item.id, button.name), {
                          id: item.id,
                        }),
                      ),
                    ),
                ),
              ]),
            ),
        )
        // What isn't over is over the button, and outside the list, so no scroll hides it. The
        // latest diff says it, because the list you opened doesn't change under you.
        .children(
          (diff.finish.warnings ?? []).length === 0
            ? []
            : [
                v_flex()
                  .px(12)
                  .py(8)
                  .gap(2)
                  .border_t(1)
                  .border_color(t.border)
                  .text_size(12)
                  .text_color(t.ansi3)
                  .children(
                    diff.finish.warnings.map((warning) =>
                      div().whitespace_normal().child(warning),
                    ),
                  ),
              ],
        )
        .child(
          h_flex()
            .flex_wrap()
            .px(12)
            .py(8)
            .gap(BUTTON_GAP)
            .items_center()
            .border_t(1)
            .border_color(t.border)
            .child(
              this.push(this.says().onChange, t, (_event, cx) => {
                this.show(null, cx);
                this.compose(placeOfFile(null), cx);
              }),
            )
            .child(
              div()
                .flex_1()
                .min_w(160)
                .whitespace_normal()
                .text_size(12)
                .text_color(
                  this.sendError || stale ? t.blocked : why ? t.ansi3 : t.muted,
                )
                .child(
                  this.sendError ??
                    (stale
                      ? "The list changed after you opened it"
                      : (why ?? outcomeOf(list, diff.pull))),
                ),
            )
            .when(this.sending, (el) => el.child(spinner(t)))
            .child(
              this.push("Close", t, (_event, cx) => this.decide(cx), {
                key: "Esc",
              }),
            )
            .when(go !== undefined, (el) =>
              el.child(
                this.push(go ?? "", t, (_event, cx) => this.submit(cx), {
                  go: true,
                  key: "Ctrl+Enter",
                }),
              ),
            ),
        )
    );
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
    const colours = coloursOf(this.diff);
    for (const mark of doc.marks)
      view = view.highlight_range(
        mark.start,
        mark.end,
        (mark.kind === "added" ? colours.added : colours.removed).word,
      );
    const mark = this.docMark;
    this.docMark = null;
    return box
      .when(this.reading !== null, (el) =>
        el.track_scroll(/** @type {ScrollHandle} */ (this.reading?.scroll)),
      )
      .child(view)
      .when(mark !== null, (el) =>
        el.child(
          div()
            .absolute()
            .top(mark ?? 0)
            .left(0)
            .w(1)
            .h(DOCUMENT_MARK),
        ),
      );
  }

  /**
   * The marks beside the page's scrollbar. The strip is outside the page's box, in the
   * margin at its right, so no line and no scrollbar hears a press on a mark.
   * @param {Theme} t
   */
  marks(t) {
    const { changes, threads } = this.strip ?? { changes: [], threads: [] };
    const share = this.tall / changes.length;
    const mark = (
      /** @type {{ from: number, count: number }} */ { from, count },
      /** @type {number} */ left,
      /** @type {number} */ width,
      /** @type {Color} */ colour,
    ) =>
      div()
        .absolute()
        .top(from * share)
        .left(left)
        .w(width)
        .h(count * share)
        .bg(colour);
    const colours = coloursOf(this.diff);
    return div()
      .id("review-marks")
      .absolute()
      .top(0)
      .bottom(0)
      .right(-STRIP.width)
      .w(STRIP.width)
      .cursor_pointer()
      .on_mouse_down("left", (event, cx) => {
        cx.stop_propagation();
        this.goTo(event.local_position, cx);
      })
      .children(
        marksOf(changes).flatMap((it) =>
          halvesOf(it.look).map(({ side, left }) =>
            mark(it, left, STRIP.half, colours[side].full),
          ),
        ),
      )
      .children(
        marksOf(threads).map((it) =>
          mark(it, STRIP.changes, STRIP.width - STRIP.changes, t[it.look]),
        ),
      );
  }

  /**
   * Shows the change or the thread whose mark was pressed, in the middle of the screen.
   * @param {{ x: number, y: number } | undefined} position
   * @param {Context} cx
   */
  goTo(position, cx) {
    if (!position || !this.strip || (this.finish && this.sending)) return;
    const { x, y } = this.modPoint(position);
    const cell = cellAt(this.strip, x, y, this.tall);
    // The strip takes the press, so the pane's own handler doesn't.
    this.attend();
    if (!cell) return;
    if (cell.id !== null)
      this.open({ id: cell.id, path: this.general ? null : this.file }, cx);
    else this.reveal = { row: cell.row, at: "center" };
    cx.notify();
  }

  /**
   * The bar over a file's rows: what the file is, where it is among the round's, and
   * the buttons that move on from it. Over the round's page, it offers a comment on the
   * round.
   * @param {import("../types/heelr").ReviewDiff} diff
   * @param {Theme} t
   */
  fileBar(diff, t) {
    // It wraps in a narrow pane, so the path is never squeezed out.
    const bar = h_flex()
      .min_h(40)
      .py(6)
      .flex_none()
      .flex_wrap()
      .px(12)
      .gap(10)
      .items_center()
      .bg(t.raised)
      .border_b(1)
      .border_color(t.border)
      .when(this.hidden, (el) => el.child(this.sideIcon(t)));
    const path = this.file;
    const file = diff.files.find((f) => f.path === path);
    if (path === null || !file)
      return bar
        .child(div().flex_1().font_semibold().child(OVERVIEW))
        .child(
          this.push(
            this.says().above,
            t,
            (_event, cx) => this.toggleAbove(cx),
            { on: this.showsAbove(), key: "b" },
          ),
        )
        .child(
          this.push(
            this.says().onChange,
            t,
            (_event, cx) => this.compose(placeOfFile(null), cx),
            { id: "overview" },
          ),
        );
    const row = fileRows(diff).find((listed) => listed.path === path);
    const viewed = isViewed(this.stamps, this.viewed, path);
    const added = file.added ?? 0;
    const deleted = file.deleted ?? 0;
    const colours = coloursOf(diff);
    const kind = letterColour(row?.mark, colours, t);
    const count = (/** @type {string} */ text, /** @type {Color} */ colour) =>
      div().flex_none().text_size(11).text_color(colour).child(text);
    const name = h_flex()
      .flex_1()
      .min_w(220)
      .gap(10)
      .items_center()
      .child(
        h_flex()
          .h(18)
          .px(5)
          .flex_none()
          .items_center()
          .rounded(4)
          .border_1()
          .border_color(kind)
          .text_size(11)
          .text_color(kind)
          .child(row?.mark ?? ""),
      )
      .child(
        div()
          .min_w(0)
          .truncate()
          .font_semibold()
          .child(pathShown(diff.pull, file.path)),
      )
      .child(count(`+${added}`, colours.added.full))
      .child(count(`−${deleted}`, colours.removed.full));
    const controls = h_flex()
      .flex_wrap()
      .justify_end()
      .gap(10)
      .items_center()
      .when(canExpand(file) && !showsRendered(file, this.reads()), (el) =>
        el.child(
          this.push("Whole file", t, (_event, cx) => this.expand(path, cx), {
            on: this.view.all?.[path] === true,
          }),
        ),
      )
      .when(
        languageOf(path) === "markdown" && !file.binary && !diff.pull,
        (el) => el.child(this.markdownSwitch(t)),
      )
      .child(
        this.link(
          "‹",
          t,
          (_event, cx) => this.step(true, cx),
          "The file before",
        ),
      )
      .child(
        div()
          .flex_none()
          .text_size(11)
          .text_color(t.muted)
          .child(position(this.order, path)),
      )
      .child(
        this.link(
          "›",
          t,
          (_event, cx) => this.step(false, cx),
          "The next file",
        ),
      )
      .child(
        this.link(this.says().onFile, t, (_event, cx) =>
          this.compose(placeOfFile(path), cx),
        ),
      )
      .child(
        this.push(
          viewed ? "☑ Viewed" : "☐ Viewed",
          t,
          (_event, cx) => this.setViewed(cx),
          { key: "v" },
        ),
      );
    return bar.child(name).child(controls);
  }

  /** @param {Context} cx */
  render(cx) {
    // Only the review on screen is drawn, which is how the timer knows it's this one.
    this.drawnAt = Date.now();
    const t = colours();
    // What the composer is open for, read once so it's drawn for one place.
    const { mode, place } = this;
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
      .on_key_up(() => {
        this.down = null;
      })
      .on_key_down((event, cx) => {
        // The app doesn't say on X11 that a key is held, so the pane remembers it.
        const again = event.is_held || this.down === event.key;
        this.down = event.key;
        const { control, alt, platform } = event.modifiers;
        if (
          this.choosing !== null &&
          (!this.typing || event.key === "escape")
        ) {
          const does =
            control || alt || platform
              ? null
              : roundsKey(event.key, this.rounds, this.choosing, again);
          if (does === "close") this.chooseRound(cx);
          else if (does && "show" in does) this.go(does.show, cx);
          else if (does) {
            this.choosing = does.at;
            this.markRound();
            cx.notify();
          }
          cx.stop_propagation();
          return;
        }
        // The composer isn't drawn until the diff is here, so no key closes it unseen.
        const open =
          this.diff !== null &&
          !!(this.mode || this.finish || this.typing || this.sides);
        const linked = this.linkShown() !== null;
        if (event.key === "escape" && (linked || open)) {
          const [sides, composing] = [this.sides !== null, this.mode !== null];
          const filtering = this.typing === this.filter;
          const pane = { linked, open, filtering, sides, composing };
          const closes = escapeCloses(pane, again);
          if (closes === "link") this.linked = null;
          else if (closes === "filter") this.handle.focus();
          else if (closes === "sides") this.sides = null;
          else if (closes && !this.going()) this.dismiss();
          cx.stop_propagation();
          cx.notify();
          return;
        }
        if (event.key === "enter" && (control || platform) && this.finish) {
          // A held key repeats, and the second press is the one that approves.
          if (!again) this.submit(cx);
          cx.stop_propagation();
          return;
        }
        // Every other key belongs to the text while you type.
        if (this.typing) return;
        const key = pageKey(event.key, event.modifiers);
        if (this.reading || this.fronted) {
          const scroll = this.reading?.scroll ?? this.front;
          const at = {
            offset: scroll.offset().y,
            viewport: scroll.viewport_size().height,
            content: scroll.content_size().height,
          };
          const line = rowHeight(/** @type {number} */ (settings().font_size));
          const mark = documentMark(key, at, line);
          if (mark !== null) {
            this.docMark = mark;
            this.frontAt = null;
            this.held = null;
            // The mark is the second child of a document, and of the overview.
            scroll.scroll_to_item(1);
            cx.stop_propagation();
            cx.notify();
            return;
          }
        }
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
        const action = keyAction(
          event.key,
          event.modifiers,
          again,
          this.diff?.pull,
        );
        if (action === null) return;
        // A click in a document's text gives it the focus, which would go with the text.
        if (this.reading || this.fronted) this.handle.focus();
        if (action === "layout") {
          this.chosen = nextLayout(this.layout());
          cx.notify();
        } else if (action === "markdown") {
          this.markdown = markdownControl(this.markdown).next;
          cx.notify();
        } else if (action === "viewed") this.setViewed(cx);
        else if (action === "list") this.hide(cx);
        else if (action === "above") this.toggleAbove(cx);
        else if (action === "rounds") this.chooseRound(cx);
        else if (action === "commit" || action === "commit-back")
          this.markCommit(action === "commit-back", cx);
        else if (action === "press") {
          if (this.fronted) this.pressCommit(this.at, cx);
        } else if (action === "file" || action === "file-back")
          this.step(action === "file-back", cx);
        else if (action === "note" || action === "note-back")
          this.jump(action === "note-back", cx);
        else {
          const note = this.rows.find((row) => row.key === this.at)?.note;
          const thread = threadOf(this.diff, note ?? null);
          if (thread) this.act(thread, action, cx, true);
          else {
            this.notice = this.says().choose;
            cx.notify();
          }
        }
        cx.stop_propagation();
      })
      .bg(t.background)
      .text_color(t.foreground)
      .text_size(13)
      .child(this.letterMeasure());
    // Its buttons go to the next row in a narrow pane, so each stays in reach.
    const header = (/** @type {string} */ name) =>
      h_flex()
        .min_h(44)
        .py(6)
        .flex_none()
        .flex_wrap()
        .px(14)
        .gap(10)
        .items_center()
        .border_b(1)
        .border_color(t.border)
        .child(this.runName(name || "Review", t));
    const message = (/** @type {string} */ text, /** @type {Color} */ colour) =>
      div().p(14).text_color(colour).child(text);

    if (!where) return root.child(header("")).child(message("No space", t.dim));
    // A review whose clone is gone has no page, and the notice says where the new one is.
    if (!this.diff) {
      return root
        .child(header("").child(this.roundControl(t)))
        .when(this.choosing !== null, (el) => el.child(this.roundList(t)))
        .children(this.notice ? [message(this.notice, t.foreground)] : [])
        .child(
          this.error === null
            ? message("Asking heelr", t.dim)
            : // What nobody has reviewed, or a pull request that's gone, isn't drawn as a fault.
              message(
                notReviewed(this.error, where.space === null) ?? this.error,
                notReviewed(this.error, where.space === null) === null
                  ? t.blocked
                  : t.muted,
              ),
        );
    }

    const diff = this.diff;
    const size = /** @type {number} */ (settings().font_size);
    const gutter = Math.ceil(this.wide * this.mono);
    const shown = diff.files.find((file) => file.path === this.file);
    const rendered = showsRendered(shown, this.reads());
    // A thread chosen in the rail can be past the rows a long file's page draws, so the page draws as many as it takes. A held file's rows aren't here
    // yet, so it waits for them.
    const refused = refusedStill(shown, this.view.refused ?? null);
    this.view.refused = refused;
    const awaits = awaitsRows(shown, refused);
    if (this.want !== null && this.wanted && shown && !awaits) {
      const cap = capShowing(diff, shown.path, this.view, this.wanted);
      if (cap !== null) {
        this.view.caps[shown.path] = cap;
        this.lay(cx);
      }
    }
    // heelr leaves the largest files' rows out of a large round, and sends a file's when
    // it's asked for by name.
    // A preview keeps the rows of the file it goes back to.
    const from = this.preview?.path ?? this.file;
    const reads = diff.files.find((file) => file.path === from);
    const rowsOf = rowsWanted(reads, this.rowsOf, refused);
    if (rowsOf !== this.rowsOf) {
      this.rowsOf = rowsOf;
      this.refresh(cx, true);
    }
    // A document needs every line of its file, which heelr prints when asked.
    if (shown && needsWhole(shown, this.reads()) && !this.whole[shown.path]) {
      this.whole[shown.path] = true;
      this.refresh(cx, true);
    }
    const of =
      shown && rendered
        ? JSON.stringify([this.asked, diff.round, shown.path])
        : null;
    if (this.reading && this.reading.of !== of) {
      this.reading.scroll.release();
      this.reading = null;
    }
    // The last document stays while a refreshed file's is made, which keeps the place.
    const made = shown ? this.docs.get(shown) : undefined;
    if (this.reading && made) this.reading.doc = made;
    const ready = this.reading !== null && made !== undefined;
    const doc = this.reading?.doc ?? null;
    // Its document is made once, in a task, and drawn when it's there. The app makes no
    // scroll position in a render, so the task does that too.
    if (shown && of !== null && !ready && this.docOf !== shown) {
      const file = shown;
      this.docOf = file;
      cx.spawn(async (cx) => {
        await cx.sleep(0);
        const doc = this.docs.get(file) ?? renderedDoc(file);
        this.docs.set(file, doc);
        this.reading ??= { of, doc, scroll: ScrollHandle.new() };
        if (this.docOf === file) this.docOf = null;
        cx.notify();
      });
    }
    // The composer's text is under the last line it covers. A place counted in an
    // earlier round is on other rows of this one.
    // Text in a thread is in its box, which `thread` draws.
    const below =
      rendered || movedOn(this.placed?.round ?? null, diff)
        ? -1
        : composerAt(diff, this.items, place);
    const split =
      !rendered &&
      shown !== undefined &&
      isSplit(this.layout(), shown.status, this.width, gutter, this.mono);
    // Another layout of the same file keeps the row at the top where it was, also after the
    // overview or the file's document showed in between.
    const drew = this.drew ?? { file: null, split, rows: [], heights: [] };
    const same = !rendered && drew.file === this.file;
    const turned = same && drew.split !== split;
    const front = this.file === null ? this.about(diff) : null;
    const moved =
      !front &&
      (turned || (same && (this.refit || drew.heights !== this.heights)));
    this.refit = false;
    /** @type {import("./logic.js").Showing} */
    const on = {
      review: this.asked,
      round: diff.round,
      file: shown?.path ?? null,
      split: rendered ? null : split,
    };
    this.restore = stillWaits(this.restore, on);
    // A pixel of slack, because a row put at the top can start a fraction above it.
    const top = moved
      ? rowAtOffset(this.drawn(drew.heights), this.scroll.offset().y + 1)
      : 0;
    const kept = moved ? (this.restore?.keys ?? heldAt(drew.rows, top)) : [];
    if (!split || this.sides?.round !== diff.round) this.sides = null;
    const items = split ? pairRows(this.items) : this.items;
    // Unfolding the file can push the row asked about past the most rows a page draws.
    if (!items.some((item) => asksOn(this.sides, item))) this.sides = null;
    // The row that holds the line the composer is under.
    const last = this.items[below]?.key;
    const under =
      below < 0
        ? -1
        : items.findIndex((item) =>
            item.kind === "pair"
              ? item.left?.key === last || item.right?.key === last
              : item.key === last,
          );
    // Under the code of the left half: only the split view asks for a side.
    const indent = codeStart(1, gutter, this.mono);
    /** @type {Line[]} */
    const rows = rendered
      ? []
      : items.flatMap((item, index) => [
          ...(front && index === 0
            ? [...this.checkLines(t), ...this.commitLines(t)]
            : []),
          ...this.item(item, diff, t, size, gutter).map((row) => ({
            ...row,
            lines: linesOf(item),
            mark: markOf(item),
            holds:
              item.kind === "pair"
                ? [item.left?.key ?? "", item.right?.key ?? ""]
                : [item.key],
          })),
          ...(item.kind === "pair" && asksOn(this.sides, item)
            ? [this.sideRow(item, t, indent)]
            : []),
          ...(index === under && mode ? this.composerRows(mode, t) : []),
        ]);
    const clicks = new Map(rows.map((row) => [row.key, row.click]));
    const line = rowHeight(size);
    this.rows = rows;
    const zoom = /** @type {number | undefined} */ (settings().zoom) ?? 1;
    const laid = this.measure.content_size().height;
    this.density = densityOf(drew.heights, laid, zoom, this.density);
    this.heights = rows.map(
      (row) =>
        row.height ??
        HEIGHTS.find(([start]) => row.key.startsWith(start))?.[1] ??
        line,
    );
    if (shown && !rendered)
      this.drew = { file: this.file, split, rows, heights: this.heights };
    // A held file's rows have arrived, so its page starts at its top, wherever the page
    // before it was scrolled to.
    if (shown && awaits) this.awaited = shown.path;
    else {
      if (shown && shown.path === this.awaited)
        this.reveal = { row: 0, at: "top" };
      this.awaited = null;
    }
    // A thread chosen in the rail is a row of the page it's on.
    const wanted =
      this.want === null
        ? -1
        : this.rows.findIndex((row) => row.key === this.want);
    if (wanted >= 0) this.reveal = { row: wanted, at: "center" };
    // Another width gives the overview's rows other heights, over a few frames.
    const { held } = this;
    if (held && front && Date.now() - held.when < SETTLES_MS) {
      this.reveal = heldRow(held, rows, this.describedTall) ?? this.reveal;
    }
    // A held file has no such row until its rows arrive, so the choice is kept for then.
    if (!awaits) this.want = null;
    // The list scrolls only as far as it takes to show the row it's asked for.
    const typed = rows.findIndex((row) => row.key === "composer-buttons");
    const asked = this.showComposer === true;
    if (asked && typed >= 0) this.reveal = { row: typed, at: "top" };
    this.showComposer = false;
    const asking = rows.findIndex((row) => row.key === "sides");
    if (this.showSides && asking >= 0) this.reveal = { row: asking, at: "top" };
    this.showSides = false;
    // The list scrolls only as far as it takes to show a row, so it goes to its foot
    // first, and the row kept is then above it and lands at the top.
    const resizes = resized(drew.heights, this.heights, top);
    if (!this.reveal && kept.length > 0 && (turned || resizes)) {
      const restore = { keys: kept, on, due: false };
      this.restore = restore;
      this.scroll.scroll_to_bottom();
      cx.spawn(async (cx) => {
        await cx.sleep(30);
        restore.due = true;
        cx.notify();
      });
    }
    const back = restoredRow(this.restore, on, rows);
    // A row asked for since then, such as a thread's, is the one to show.
    if (back >= 0 && !this.reveal) this.reveal = { row: back, at: "top" };
    if (this.restore?.due || this.reveal) this.restore = null;
    // The row to show is asked for once the list has it: a box that just opened is a
    // row the list didn't have when the click came.
    this.fronted = front !== null;
    if (!this.fronted) {
      this.above = { open: false, tall: 0 };
      this.frontAt = null;
    }
    const waits = this.fronted && this.describedTall === 0;
    if (this.reveal && this.fronted && !waits) this.showFront(this.reveal);
    else if (this.reveal && !this.fronted && this.reveal.row < rows.length)
      this.scroll.scroll_to_item(this.reveal.row, this.reveal.at);
    // The overview's rows are under its description, whose height the app gives a frame later.
    if (!waits) this.reveal = null;
    const heights = this.heights;
    // These rows aren't laid out yet, so `drawn` can't say how high the app draws them.
    const snaps = snapAt(heights, this.density, zoom);
    this.strip =
      rendered || this.fronted
        ? null
        : stripOf(
            stretches(rows, snaps),
            snaps.reduce((all, height) => all + height, 0),
            this.tall,
            (id) => {
              const thread = threadOf(diff, id);
              return thread ? colourOf(thread) : "muted";
            },
          );
    const side = this.side(diff, t);
    // The list scrolls only as far as it takes to show the row. A hidden one waits.
    if ((this.follows !== null || this.anew) && !this.hidden) {
      const keys = side.map(({ key }) => key);
      const row = listRow(keys, this.follows, this.anew);
      if (row >= 0) this.sideScroll.scroll_to_item(row, "top");
      this.follows = null;
      this.anew = false;
    }
    const foot = footText(this.notice, diff);
    const went = this.receipt ? receiptLine(this.receipt, diff) : null;
    const stands = headline(diff);
    const finishing = finishControl(diff);
    const { pull } = diff;
    const name = pull ? pull.title : diff.worktree;
    const words = [
      name,
      finishing.status ?? finishing.label,
      ...(pull ? [OPEN_PULL] : []),
    ];
    const room = this.headerWide - (pull ? CHECKS_WIDE : 0);
    const fits = lineFits(stands.steady, words, room);
    const headlineRow = div()
      .id("headline")
      .min_w(0)
      .text_size(11)
      .text_color(t.muted)
      .tooltip(stands.tooltip)
      .child(stands.line);
    // A comment box at the foot stays put when the line is over it, in its column. Otherwise the
    // line is as wide as the pane, because a narrow pane has no room beside the list.
    const pushes = this.pushesSay();
    const news = pushes && pull ? [this.pushesRow(pushes, pull.url, t)] : [];
    const docked = mode !== null && typed < 0;
    // heelr writes the address from the link's parts, so no text of a stranger's is in it.
    const web = pull
      ? [
          this.checksControl(diff, t),
          this.link(OPEN_PULL, t, (_event, cx) => cx.open_url(pull.url)),
        ]
      : [];

    return (
      root
        .child(
          header(name)
            .id("review-header")
            .on_size_change((box, cx) => {
              const wide = box.width / zoomOf();
              if (Math.abs(wide - this.headerWide) < 1) return;
              this.headerWide = wide;
              cx.notify();
            })
            .child(this.roundControl(t))
            .child(
              fits
                ? h_flex()
                    .flex_1()
                    .min_w(0)
                    .gap(10)
                    .child(headlineRow.truncate())
                    .children(web)
                : div().flex_1(),
            )
            .child(this.layoutSwitch(t))
            .child(
              this.push("?", t, () =>
                openOverlay(helpOverlay(target(props(), spaces()), pull)),
              ),
            )
            .child(
              finishing.status === null
                ? this.push(
                    finishing.label,
                    t,
                    (_event, cx) => this.decide(cx),
                    { go: this.finish === null, next: finishing.next },
                  )
                : // A click still opens the list, to read it or to approve all the same.
                  div()
                    .id("review-status")
                    .flex_none()
                    .cursor_pointer()
                    .text_size(12)
                    .text_color(t.muted)
                    .hover((el) => el.text_color(t.foreground))
                    .tooltip("Show the finish list")
                    .on_click((_event, cx) => this.decide(cx))
                    .child(finishing.status),
            ),
        )
        // In a narrow pane the line has its own row, on as many lines as it takes.
        .when(!fits, (el) =>
          el.child(
            h_flex()
              .flex_none()
              .flex_wrap()
              .px(14)
              .py(6)
              .gap(10)
              .border_b(1)
              .border_color(t.border)
              .child(headlineRow.flex_1().min_w(160).whitespace_normal())
              .children(web),
          ),
        )
        .when(this.choosing !== null, (el) => el.child(this.roundList(t)))
        .when(this.finish !== null, (el) =>
          el.child(this.finishList(diff, this.finish ?? diff.finish, t)),
        )
        .when(this.linkShown() !== null, (el) =>
          this.linked ? el.child(this.linkBar(this.linked, t)) : el,
        )
        // Where a submission went shows in the finish list's place, so it's plain that it
        // went.
        .when(this.finish === null && went !== null, (el) =>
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
        .child(
          div()
            .flex_1()
            .min_h(0)
            // While the review is sent, the round is dimmed and takes no click, so nothing
            // changes under the list.
            .when(this.finish !== null && this.sending, (el) => el.opacity(0.5))
            .child(
              // The app reads a panel's size only when its group's id is new, so the id
              // changes with the list's width and when the list is hidden or shown.
              h_resizable(
                `heelr-review-columns-${this.hidden ? "alone" : this.sideFit}`,
              )
                .size_full()
                .when(!this.hidden, (el) => el.child(this.list(side, t)))
                .child(
                  resizable_panel().child(
                    v_flex()
                      .id("review-column")
                      .relative()
                      .size_full()
                      .min_h(0)
                      .on_size_change((box, cx) => {
                        this.pane = box.height / zoomOf();
                        cx.notify();
                      })
                      .child(this.typedMeasure(typed < 0, asked))
                      .child(this.fileBar(diff, t))
                      .child(
                        rendered
                          ? this.document(shown?.path ?? "", doc, t)
                          : v_flex()
                              .id("review-page-box")
                              .relative()
                              .flex_1()
                              .min_h(0)
                              .mr(STRIP.width)
                              // A line is cut to the page's width, so a new width lays the
                              // rows out again.
                              // A row takes no handler, so a drag over lines is read here.
                              .on_mouse_down("left", (event) =>
                                this.press(event.local_position),
                              )
                              .on_window_mouse_move((event, cx) => {
                                if (event.pressed_button === "left")
                                  this.dragTo(
                                    event.local_position,
                                    event.bounds.height,
                                    cx,
                                  );
                              })
                              .on_window_mouse_up("left", (event, cx) =>
                                this.release(event, cx),
                              )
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
                                const tall = box.height / (zoom ?? 1);
                                if (Math.abs(tall - this.tall) >= 1) {
                                  this.tall = tall;
                                  cx.notify();
                                }
                                if (Math.abs(width - this.width) < 1) return;
                                this.width = width;
                                this.refit = this.widens;
                                this.widens = false;
                                cx.notify();
                              })
                              .child(
                                front
                                  ? this.overview(front, rows, diff.round, t)
                                  : v_virtual_list(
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
                                      .on_item_click((key, cx) =>
                                        this.clicked(key, clicks.get(key), cx),
                                      ),
                              )
                              .child(
                                v_virtual_list(
                                  "review-measure",
                                  rows.length,
                                  heights,
                                  (index) => rows[index].key,
                                  (range) =>
                                    rows
                                      .slice(range.start, range.end)
                                      .map(() => div()),
                                )
                                  .absolute()
                                  .top(0)
                                  .left(0)
                                  .w(1)
                                  .h(1)
                                  .track_scroll(
                                    front ? this.frontMeasure : this.measure,
                                  ),
                              )
                              .when(!front, (el) =>
                                el.child(
                                  Scrollbar.vertical("review-page")
                                    .viewport_from_layout()
                                    .absolute()
                                    .inset_0(),
                                ),
                              )
                              .when(this.strip !== null, (el) =>
                                el.child(this.marks(t)),
                              ),
                      )
                      .children(docked ? news : [])
                      .when(docked, (el) =>
                        mode ? el.child(this.composer(mode, t)) : el,
                      ),
                  ),
                ),
            ),
        )
        .children(docked ? [] : news)
        .when(foot !== null, (el) =>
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
              // The settings' error stays until they can be read.
              .when(this.notice !== null, (el) =>
                el.cursor_pointer().on_click((_event, cx) => {
                  this.notice = null;
                  cx.notify();
                }),
              )
              .child(foot ?? ""),
          ),
        )
    );
  }

  /**
   * The name in the header, which previews the overview's text, and goes back at a second click.
   * @param {string} name
   * @param {Theme} t
   */
  runName(name, t) {
    const label = div()
      .id("review-name")
      .flex_none()
      .text_size(15)
      .font_semibold()
      .child(name);
    if (!this.diff) return label;
    const says = this.preview
      ? "Go back"
      : `Show the ${this.says().above.toLowerCase()}`;
    return (
      label
        // The highlight is wider than the name, which stays where a plain one is.
        .px(6)
        .py(2)
        .mx(-6)
        .rounded(6)
        .cursor_pointer()
        .hover((el) => el.bg(t.hover))
        .tooltip(says)
        .accessibility_label(`${name}, ${says.toLowerCase()}`)
        .on_click((_event, cx) => {
          if (!(this.finish && this.sending)) this.glance(cx);
        })
        // A title can be as long as a stranger likes, so it's cut and never pushes a button out.
        .when(!!this.diff.pull, (el) => el.max_w_full().min_w(0).truncate())
    );
  }

  /**
   * What the overview shows above the comments. A description is made ready once, as the diff
   * arrives, because a long one can take the 50 ms a render has.
   * @param {import("../types/heelr").ReviewDiff} diff
   */
  about(diff) {
    if (!diff.pull) return briefShown(diff.brief, this.brief?.read ?? null);
    const from = diff.description;
    // A heelr older than descriptions prints no such field.
    if (typeof from !== "string") return descriptionOf(diff);
    if (this.described?.from !== from)
      this.described = { from, shown: descriptionOf(diff) };
    return this.described.shown;
  }

  /**
   * Scrolls the overview to a row of its comments, a third of the way down, or to its top.
   * @param {{ row: number, at: "top" | "center", from?: number }} reveal
   */
  showFront({ row, at, from }) {
    const when = this.frontAt?.row === row ? this.frontAt.when : Date.now();
    this.frontAt = { row, at, from, when };
    this.docMark = frontMark(
      { row, at, from },
      this.heights,
      this.describedTall ?? 0,
      this.frontOn(),
    );
    /** @type {ScrollHandle} */ (this.front).scroll_to_item(1);
  }

  /**
   * The overview: a description or a brief, then the comments. They scroll as one page, outside
   * the list of rows, because a row there can't hear a click on a link.
   * @param {NonNullable<ReturnType<typeof descriptionOf>>} shown
   * @param {Line[]} rows
   * @param {number} round
   * @param {Theme} t
   */
  overview(shown, rows, round, t) {
    const mark = this.docMark;
    this.docMark = null;
    const open = this.showsAbove();
    const says = ("says" in shown ? shown.says : shown.line) ?? "";
    // Your own scroll ends whatever keeps the page in place.
    return div()
      .id("review-overview")
      .size_full()
      .overflow_y_scrollbar()
      .track_scroll(this.front)
      .on_scroll_wheel(() => void (this.held = this.frontAt = null))
      .child(
        div()
          .id("review-description")
          .px(24)
          // Closed, it's a gap over the comments: the page counts from a height that isn't 0.
          .py(open ? 16 : 4)
          .border_b(open ? 1 : 0)
          .border_color(t.border)
          .on_size_change((box, cx) => {
            this.above = { open, tall: box.height / zoomOf() };
            if (this.frontAt && Date.now() - this.frontAt.when < SETTLES_MS)
              this.reveal ??= this.frontAt;
            cx.notify();
          })
          .flex()
          .flex_col()
          .gap(8)
          .children(
            open && shown.heading
              ? [div().font_semibold().child(shown.heading)]
              : [],
          )
          .when(open && says !== "", (el) =>
            el.child(div().whitespace_normal().text_color(t.muted).child(says)),
          )
          .child(
            !open || "says" in shown
              ? div()
              : TextView.markdown(`overview-${round}`, shown.markdown)
                  .selectable(true)
                  .raw_html(false)
                  .on_link_click((url, cx) => {
                    this.linked = { ...linkAsked(url), round };
                    cx.notify();
                  }),
          ),
      )
      .when(mark !== null, (el) =>
        el.child(
          div()
            .absolute()
            .top(mark ?? 0)
            .left(0)
            .w(1)
            .h(DOCUMENT_MARK),
        ),
      )
      .children(
        rows.map((row, at) =>
          div()
            .id(row.key)
            .w_full()
            .h(this.heights[at])
            .on_click((_event, cx) => this.clicked(row.key, row.click, cx))
            .child(row.draw()),
        ),
      );
  }

  // The rows of the list of checks, as it shows now.
  listedChecks() {
    const width = this.width - CHECK.mark - 48;
    const view = { all: this.allChecks, open: this.openChecks, width };
    return this.diff ? checkRows(this.diff, view) : [];
  }

  /**
   * A part of the overview under its name.
   * @param {string} name
   * @param {Line[]} rows
   * @param {Theme} t
   * @returns {Line[]}
   */
  part(name, rows, t) {
    const key = name.toLowerCase();
    const line = (/** @type {string} */ key, /** @type {number} */ height) =>
      h_flex().id(key).w_full().h(height).flex_none().px(24).items_center();
    const foot = () =>
      line(`${key}-foot`, 9).border_b(1).border_color(t.border);
    return [
      {
        key,
        height: 36,
        draw: () => line(key, 36).font_semibold().child(name),
      },
      ...rows,
      { key: `${key}-foot`, height: 9, draw: foot },
    ];
  }

  /**
   * The list of checks, over the commits on a pull request's overview.
   * @param {Theme} t
   * @returns {Line[]}
   */
  checkLines(t) {
    const listed = this.listedChecks();
    if (listed.length === 0) return [];
    const rows = listed.map(({ key, text, check, open, part, folds }) => {
      if (part) return this.checkPart(key, part, t);
      const press = (/** @type {Context} */ cx) => {
        if (folds) this.allChecks = !this.allChecks;
        else this.openChecks[key] = !open;
        cx.notify();
      };
      const click = folds || open !== undefined ? press : undefined;
      const does = `${open ? "Hide" : "Show"} its details`;
      const draw = () =>
        h_flex()
          .id(key)
          .w_full()
          .h(CHECK.row)
          .flex_none()
          .px(24)
          .items_center()
          .text_size(check ? 13 : 11)
          .text_color(check ? t.foreground : t.muted)
          .when(click !== undefined, (el) =>
            el.cursor_pointer().hover((el) => el.bg(t.hover)),
          )
          .when(check !== undefined, (el) =>
            el
              // A narrow row cuts the text at its end, so the step goes before the name.
              .tooltip(text)
              .accessibility_label(
                [check?.says, text, ...(click ? [does] : [])].join(", "),
              ),
          )
          .children(
            check
              ? [
                  div()
                    .w(CHECK.mark)
                    .flex_none()
                    .text_size(11)
                    .text_color(t.muted)
                    .child(click ? (open ? "▾" : "▸") : ""),
                  div()
                    .w(CHECK.state)
                    .flex_none()
                    .truncate()
                    .text_size(11)
                    .text_color(t[CHECK_INK[check.state]])
                    .child(check.says),
                ]
              : [],
          )
          .child(div().min_w(0).truncate().child(text))
          .child(
            div()
              .min_w(0)
              .pl(10)
              .truncate()
              .text_size(11)
              .text_color(t.muted)
              .child(check?.workflow ?? ""),
          );
      return { key, height: CHECK.row, draw, click };
    });
    return this.part("Checks", rows, t);
  }

  /**
   * What an open check shows under its row.
   * @param {string} key
   * @param {NonNullable<import("./logic.js").CheckRow["part"]>} part
   * @param {Theme} t
   * @returns {Line}
   */
  checkPart(key, { said, opens, height }, t) {
    const texts = said.map(({ rows, tall, muted }, at) =>
      div()
        .id(`${key}-${at}`)
        .h(tall)
        .flex_none()
        .overflow_y_scrollbar()
        .text_color(muted ? t.muted : t.foreground)
        .children(rows.map((row) => div().truncate().child(row))),
    );
    const open = (/** @type {unknown} */ _, /** @type {Context} */ cx) =>
      cx.open_url(opens ?? "");
    const draw = () =>
      v_flex()
        .w_full()
        .h(height)
        .pl(24 + CHECK.mark)
        .pr(24)
        .gap(CHECK_PART.gap)
        .text_size(12)
        .line_height(`${CHECK_PART.row}px`)
        .children(texts)
        .when(opens !== null, (el) =>
          el.child(
            h_flex().child(this.push("Open in browser", t, open, { id: key })),
          ),
        );
    return { key, height, draw };
  }

  // The rows of the list of commits, as it shows now.
  listedCommits() {
    const view = { ...this.commits, width: this.width - COMMIT_ID - 56 };
    return this.diff ? commitRows(this.diff, view) : [];
  }

  /**
   * The list of commits, over the comments on the overview.
   * @param {Theme} t
   * @returns {Line[]}
   */
  commitLines(t) {
    const line = (/** @type {string} */ key, /** @type {number} */ height) =>
      h_flex().id(key).w_full().h(height).flex_none().px(24).items_center();
    const rows = this.listedCommits().map((row) => {
      const { key, kind, text, id, short = text, wraps, does } = row;
      const lines = short.split("\n");
      const isCommit = id !== undefined;
      const laid = wraps && this.commits.tall[key];
      const tall = laid || lines.length * DETAIL.row;
      const height = tall + (kind === "round" || kind === "message" ? 8 : 4);
      const draw = () =>
        line(key, height)
          .text_size(isCommit ? 13 : 11)
          .text_color(isCommit ? t.foreground : t.muted)
          .when(key === this.at, (el) => el.bg(t.selected))
          .when(does !== undefined, (el) =>
            el
              .cursor_pointer()
              .hover((el) => el.bg(t.hover))
              .accessibility_label(id ? `${id} ${text}, ${does}` : text),
          )
          .child(
            div()
              .w(isCommit ? COMMIT_ID : 0)
              .h(tall)
              .flex_none()
              .text_size(11)
              .font_family(codeFont())
              .text_color(t.muted)
              .child(id ?? ""),
          )
          .child(
            v_flex()
              .id(`${key}-text`)
              .flex_1()
              .min_w(0)
              .line_height(`${DETAIL.row}px`)
              // The app wraps what's open, so its height is known a frame later.
              .on_size_change((box, cx) => {
                this.commits.tall[key] = box.height / zoomOf();
                if (wraps) cx.notify();
              })
              .children(
                lines.map((it) => {
                  const text = div().child(it || " ");
                  return wraps ? text : text.truncate();
                }),
              ),
          );
      const press = (/** @type {Context} */ cx) => this.pressCommit(key, cx);
      return { key, height, draw, click: does ? press : undefined };
    });
    return this.part("Commits", rows, t);
  }

  /**
   * Shows a commit's message or hides it, or does so for the rest of the list.
   * @param {string | null} key
   * @param {Context} cx
   */
  pressCommit(key, cx) {
    const row = this.listedCommits().find((it) => it.does && it.key === key);
    if (!row) return;
    const { commits } = this;
    if (row.kind === "more") commits.all = !commits.all;
    else commits.open[row.key] = !commits.open[row.key];
    this.at = key;
    cx.notify();
  }

  /**
   * Marks the next row of the list of commits, or the one before, and shows it on the overview.
   * @param {boolean} back
   * @param {Context} cx
   */
  markCommit(back, cx) {
    const marked = commitAfter(this.listedCommits(), this.at, back);
    if (!marked) return;
    if (!this.fronted) this.show(null, cx);
    Object.assign(this, marked);
    cx.notify();
  }

  /** Reads a brief again that couldn't be read. @param {Context} cx */
  retryBrief(cx) {
    const where = target(props(), spaces());
    const failed = this.brief?.read && "error" in this.brief.read;
    if (where && failed) this.readBrief(where, cx, true);
  }

  // How high the text over the comments is, or 0 until the app has laid it out as it shows now.
  get describedTall() {
    return this.above?.open === this.showsAbove() ? this.above.tall : 0;
  }

  // Whether the text over the comments shows: always in a preview.
  showsAbove() {
    return this.preview !== null || this.textOpen === true;
  }

  // Forgets the page a preview left, and lets go of a document's scroll position there.
  endPreview() {
    this.preview?.reading?.scroll.release();
    this.preview = null;
  }

  /**
   * Shows the overview from its top with its text open, or goes back to where that was asked.
   * @param {Context} cx
   */
  glance(cx) {
    const { preview, reading, at, file: path } = this;
    if (preview) {
      this.preview = null;
      this.show(preview.path, cx);
      // A file's list and a document kept their places, and `held` puts the overview's back.
      this.reveal = null;
      this.at = preview.at;
      this.reading = preview.reading;
      this.held = preview.held && { ...preview.held, when: Date.now() };
      return;
    }
    this.hold();
    // At the top, or inside the brief, no comment holds the place.
    const share = this.frontOn().offset / (this.describedTall || Infinity);
    const inText = { was: this.rows, row: 0, share, when: 0 };
    const held = this.fronted ? (this.held ?? inText) : null;
    this.reading = null;
    this.retryBrief(cx);
    this.show(null, cx);
    this.preview = { path, at, reading, held };
  }

  /**
   * Shows the text over the comments, or hides it, and keeps the comments on screen where they are.
   * @param {Context} cx
   */
  toggleAbove(cx) {
    if (!this.fronted) return;
    this.hold();
    if (!this.held) this.reveal = { row: 0, at: "top" };
    this.linked = null;
    this.textOpen = !this.showsAbove();
    this.endPreview();
    if (this.textOpen) this.retryBrief(cx);
    cx.notify();
  }

  // The clicked link whose bar is on screen, or null.
  linkShown() {
    return linkShown(this.linked, this.fronted === true, this.diff?.round);
  }

  /**
   * The bar under the header that says where a clicked link goes, and opens it if you say so.
   * @param {ReturnType<typeof linkAsked>} linked
   * @param {Theme} t
   */
  linkBar({ address, opens, says }, t) {
    return h_flex()
      .id("review-link")
      .flex_none()
      .px(14)
      .py(6)
      .gap(10)
      .items_center()
      .border_b(1)
      .border_color(t.border)
      .text_size(12)
      .child(
        v_flex()
          .flex_1()
          .min_w(0)
          .child(div().whitespace_normal().child(says))
          .child(
            div()
              .id("review-link-address")
              .max_h(100)
              .overflow_y_scrollbar()
              .whitespace_normal()
              .text_color(t.muted)
              .child(address),
          ),
      )
      .when(opens, (el) =>
        el.child(
          this.push(
            "Open in browser",
            t,
            (_event, cx) => {
              this.linked = null;
              cx.open_url(address);
              cx.notify();
            },
            { go: true },
          ),
        ),
      )
      .child(
        this.push(
          opens ? "Cancel" : "Dismiss",
          t,
          (_event, cx) => {
            this.linked = null;
            cx.notify();
          },
          { id: "link" },
        ),
      );
  }

  /**
   * Does what a click on a row of the page does. The page takes the keys again, unless the
   * click opens the composer.
   * @param {string} key
   * @param {Line["click"]} click
   * @param {Context} cx
   */
  clicked(key, click, cx) {
    if (this.dragged || (this.finish && this.sending)) return;
    if (key === "composer") return this.input.focus();
    this.handle.focus();
    click?.(cx);
  }

  /**
   * The list on the left, under the box that filters its files and the icon that hides it.
   * @param {Line[]} side What [`side`] gives.
   * @param {Theme} t
   */
  list(side, t) {
    const clicks = new Map(side.map((row) => [row.key, row.click]));
    return resizable_panel()
      .size(this.sideWidth)
      .size_range(SIDE.least, SIDE_DRAG_MOST)
      .child(
        v_flex()
          .id("review-list")
          .size_full()
          .min_h(0)
          // A drag of its edge gives it another width, and so does a resize of the pane.
          .on_size_change((box, cx) => {
            // In the window's pixels, as the panel's size is.
            const { width } = box;
            if (Math.abs(width - this.sideWidth) < 1) return;
            this.sideWidth = width;
            cx.notify();
          })
          .border_r(1)
          .border_color(t.border)
          .child(
            h_flex()
              .flex_none()
              .m(8)
              .gap(4)
              .items_center()
              .child(
                div()
                  .id("review-filter")
                  .flex_1()
                  .min_w(0)
                  .h(30)
                  .px(8)
                  .flex()
                  .items_center()
                  .rounded(6)
                  .border_1()
                  .border_color(
                    this.typing === this.filter ? t.accent : t.border,
                  )
                  .cursor_text()
                  // The root's own handler would take the keys back.
                  .on_mouse_down("left", (_event, cx) => {
                    this.filter.focus();
                    cx.stop_propagation();
                  })
                  .child(
                    Input.new(this.filter)
                      .h_full()
                      .text_size(12)
                      .text_color(t.foreground),
                  ),
              )
              .child(this.sideIcon(t)),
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
                    side.slice(range.start, range.end).map((row) => row.draw()),
                )
                  .size_full()
                  .track_scroll(this.sideScroll)
                  .on_item_click((key, cx) => {
                    if (this.finish && this.sending) return;
                    this.handle.focus();
                    clicks.get(key)?.(cx);
                  }),
              )
              .child(
                Scrollbar.vertical("review-side")
                  .viewport_from_layout()
                  .absolute()
                  .inset_0(),
              ),
          ),
      );
  }

  /** The layout of the open pane: what you picked, or what it opened with. */
  layout() {
    return this.chosen ?? this.opened ?? "unified";
  }

  /**
   * The joined control of the three layouts, with the one in use filled in.
   * @param {Theme} t
   */
  layoutSwitch(t) {
    const on = this.layout();
    return h_flex()
      .id("layout-switch")
      .h(24)
      .flex_none()
      .rounded(6)
      .border_1()
      .border_color(t.border)
      .children(
        LAYOUTS.map(({ name, label }, at) =>
          h_flex()
            .id(`layout-${name}`)
            .h_full()
            // The outline doesn't clip its corners, so each end fits inside its curve.
            .when(at === 0, (el) => el.rounded_l(5))
            .when(at === LAYOUTS.length - 1, (el) => el.rounded_r(5))
            .px(8)
            .items_center()
            .text_size(12)
            .cursor_pointer()
            .bg(name === on ? t.accent : t.background)
            .text_color(name === on ? t.accent_foreground : t.muted)
            .tooltip("Key: s for the next")
            .on_click((_event, cx) => {
              this.chosen = name;
              cx.notify();
            })
            .child(label),
        ),
      );
  }

  /**
   * The one control with two halves that switches between a Markdown file's source and its
   * document, wherever it's clicked.
   * @param {Theme} t
   */
  markdownSwitch(t) {
    const { next, says, halves } = markdownControl(this.markdown);
    return h_flex()
      .id("markdown-switch")
      .h(24)
      .flex_none()
      .rounded(6)
      .border_1()
      .border_color(t.border)
      .bg(t.background)
      .cursor_pointer()
      .accessibility_label(says)
      .tooltip(says)
      .on_click((_event, cx) => {
        this.markdown = next;
        cx.notify();
      })
      .children(
        halves.map(({ icon, on }, at) =>
          (at === 0 ? h_flex().rounded_l(5) : h_flex().rounded_r(5))
            .h_full()
            .px(7)
            .items_center()
            .bg(on ? t.accent : t.background)
            .child(
              svg(icon)
                .size(14)
                .text_color(on ? t.accent_foreground : t.muted),
            ),
        ),
      );
  }

  /**
   * A small text link in a bar.
   * @param {string} label
   * @param {Theme} t
   * @param {(event: unknown, cx: Context) => void} action
   * @param {string} [says] What a hover says, for a label that's a mark alone.
   */
  link(label, t, action, says) {
    return div()
      .id(`link-${label}`)
      .flex_none()
      .text_size(11)
      .text_color(t.muted)
      .cursor_pointer()
      .hover((el) => el.text_color(t.foreground))
      .on_click(action)
      .when(says !== undefined, (el) => el.tooltip(says ?? ""))
      .child(label);
  }

  /**
   * A button with a border. With `go`, it's filled, as the one that does what the bar
   * it's in is for. With `next` too, it takes the accent. With
   * `on`, it's the one chosen. `key` is the key that does
   * the same: the label's first letter is drawn bolder, and any other key follows the label.
   * With no `action`, it's only drawn: a row of the page's list takes one click for the
   * whole row, and the app refuses a handler registered inside one. There it has the
   * `width` [`buttonAt`] counts with. `id` tells it from others with its label.
   * @param {string} label
   * @param {Theme} t
   * @param {((event: unknown, cx: Context) => void) | null} action
   * @param {{ go?: boolean, next?: boolean, on?: boolean, key?: string, width?: number, id?: string }} [look]
   */
  push(
    label,
    t,
    action,
    { go = false, next = false, on = false, key, width, id = "" } = {},
  ) {
    const [fill, ink] = next
      ? [t.accent, t.accent_foreground]
      : [t.solid, t.solid_foreground];
    const letter = letterOf(label, key);
    return h_flex()
      .id(`push-${label}-${id}`)
      .h(24)
      .flex_none()
      .px(8)
      .gap(6)
      .items_center()
      .justify_center()
      .rounded(6)
      .border_1()
      .border_color(go ? fill : on ? t.accent : t.border)
      .bg(go ? fill : on ? t.selected : t.background)
      .text_size(12)
      .text_color(go ? ink : t.foreground)
      .when(width !== undefined, (el) => el.w(width ?? 0))
      .cursor_pointer()
      .hover((el) => (go ? el.opacity(0.9) : el.bg(t.hover)))
      .when(action !== null, (el) =>
        el.on_click(
          /** @type {(event: unknown, cx: Context) => void} */ (action),
        ),
      )
      .when(key !== undefined, (el) =>
        el.accessibility_label(`${label}, key ${key}`),
      )
      .child(
        letter
          ? h_flex()
              .child(letter[0])
              // The app's text font has one weight, so the letter is drawn twice to be bolder.
              .child(
                div()
                  .relative()
                  .child(letter[1])
                  .child(div().absolute().top(0).left(0.8).child(letter[1])),
              )
              .child(letter[2])
          : label,
      )
      .when(key !== undefined && !letter, (el) =>
        el.child(
          div()
            .text_size(11)
            .text_color(go ? ink : t.muted)
            .when(go, (el) =>
              el.opacity(next ? KEY_OPACITY.accent : KEY_OPACITY.solid),
            )
            .child(key ?? ""),
        ),
      );
  }
}
