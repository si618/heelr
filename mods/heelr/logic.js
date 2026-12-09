// Everything the panel decides. This file imports nothing from the app, so `node --test`
// runs it. main.js only turns what these functions return into elements.

// The types of what `heelr status --json` prints, which `just types` writes from the CLI's
// own. They're read by `just typecheck` alone: the installed mod has no such file.
/** @typedef {import("../types/heelr").StatusReport} StatusReport */
/** @typedef {import("../types/heelr").Terminal} Terminal */
/** @typedef {import("../types/heelr").InboxItem} InboxItem */
/** @typedef {import("../types/heelr").Cleaned} Cleaned */
/** @typedef {{ name: string, icon: string | null, tint: boolean }} AppProgram */

/** The version of `heelr status --json` this mod reads. */
export const SCHEMA = 1;

/** The version of `heelr clean --json` this mod reads. */
export const CLEAN_SCHEMA = 1;

// The most urgent status first: what needs the engineer, then what just finished.
const ORDER = ["blocked", "error", "done", "working", "idle"];

/**
 * Reads the output of `heelr status --json`.
 * @param {string} stdout
 * @returns {{ ok: true, report: StatusReport } | { ok: false, error: string }}
 */
export function parseReport(stdout) {
  let report;
  try {
    report = JSON.parse(stdout);
  } catch {
    return { ok: false, error: "heelr printed something that isn't JSON" };
  }
  if (report?.schema !== SCHEMA) {
    return {
      ok: false,
      error: `this mod reads status schema ${SCHEMA}, and heelr printed schema ${report?.schema}`,
    };
  }
  if (!Array.isArray(report.terminals)) {
    return { ok: false, error: "the status has no list of terminals" };
  }
  return { ok: true, report };
}

/**
 * The terminals as rows, the most urgent first. `sort` is stable, so terminals with the
 * same status keep the order heelr gave them.
 * @param {StatusReport} report
 */
export function rows(report) {
  const rank = (/** @type {string} */ status) => {
    const index = ORDER.indexOf(status);
    return index === -1 ? ORDER.length : index;
  };
  return report.terminals
    .map((terminal) => {
      const role = [terminal.role, terminal.run].filter(Boolean).join(" ");
      const message = progressLine(terminal.progress) ?? terminal.message ?? "";
      return {
        address: terminal.address,
        agent: terminal.agent ?? "",
        status: terminal.status ?? "",
        role,
        message,
        // What the row says last, in full. The panel cuts it to fit and shows all of it
        // on a hover.
        line: [role, message].filter(Boolean).join("  "),
      };
    })
    .sort((a, b) => rank(a.status) - rank(b.status));
}

// The text of the record `heelr run start` writes before the worker has reported anything.
const STARTED = "started";

/**
 * What a worker last reported about its run: "40% Moved two anchors". `null` for a
 * terminal with no report, a worker that has only started, and a report with nothing in
 * it. Each of those then shows the line its agent gives.
 * @param {Terminal["progress"]} progress
 */
function progressLine(progress) {
  if (!progress) return null;
  const figure = typeof progress.done === "number";
  if (!figure && progress.text === STARTED) return null;
  const line = `${figure ? `${progress.done}% ` : ""}${progress.text ?? ""}`;
  return line.trim() || null;
}

/**
 * How long ago `since` was, as the panel shows it: "now", "5 min", "3 h", or "2 d". Empty
 * when no time is known. Both times are in milliseconds since the Unix epoch.
 * @param {number | null | undefined} since
 * @param {number} now
 */
export function age(since, now) {
  if (typeof since !== "number") return "";
  const minutes = Math.floor(Math.max(0, now - since) / 60000);
  if (minutes < 1) return "now";
  if (minutes < 60) return `${minutes} min`;
  const hours = Math.floor(minutes / 60);
  return hours < 24 ? `${hours} h` : `${Math.floor(hours / 24)} d`;
}

// The theme colour for each reason something waits, and each kind of news. heelr gives the
// words for each, so this mod keeps no copy of them.
/** @type {Record<string, string>} */
const COLOURS = {
  "needs-you": "blocked",
  failed: "blocked",
  "turn-ended": "idle",
  ready: "done",
  "working-again": "working",
  reviewing: "working",
  "review-stopped": "blocked",
  approved: "done",
  "changes-requested": "working",
  done: "done",
};

// A kind this mod doesn't know is dimmed, and shown by the words heelr gives for it.
const colourOf = (/** @type {string} */ kind) => COLOURS[kind] ?? "dim";
const labelOf = (
  /** @type {{ label?: string }} */ item,
  /** @type {string} */ kind,
) =>
  typeof item.label === "string" && item.label !== ""
    ? item.label
    : String(kind);

/**
 * `name`, with a count after it from the second time `seen` holds it, so no two rows of
 * a list share a key.
 * @param {Record<string, number>} seen
 * @param {string} name
 */
function rowKey(seen, name) {
  seen[name] = (seen[name] ?? 0) + 1;
  return seen[name] === 1 ? name : `${name}-${seen[name]}`;
}

/**
 * Whether the report the panel holds is another space's: heelr was last asked about
 * `asked`, and the app now shows `shown`. The panel then drops it, so a click on a row
 * never acts on the space that's shown with what another space held.
 * @param {string | null} asked
 * @param {string} shown
 */
export const staleFor = (asked, shown) => asked !== null && asked !== shown;

/**
 * What waits on the engineer, as rows, in the order heelr gave: the most urgent first.
 * A run whose work heelr can place also has `review`, the command that opens its review.
 * A row's `key` is its own, because `address` isn't: a run with drafts and no terminal
 * has an empty one. It names who waits and why, so it stays the same when a row arrives
 * above it, and counts from the second row that says the same.
 * @param {StatusReport} report
 * @param {number} now
 * @param {string} space The space's id as the app gives it.
 * @param {{ id: string, name: string }[]} [tabs] The space's tabs, as the app lists them.
 */
export function inboxRows(report, now, space, tabs = []) {
  /** @type {Record<string, number>} */
  const seen = {};
  return (report.inbox ?? []).map((item) => ({
    key: rowKey(seen, `${item.run ?? item.role ?? ""}-${item.why}`),
    address: item.address,
    label: labelOf(item, item.why),
    colour: colourOf(item.why),
    who: item.run ?? item.role ?? "",
    age: age(item.since, now),
    detail: item.detail ?? "",
    review: reviewTab(item, report, space, tabs),
  }));
}

/**
 * The latest news, as rows, in the order heelr gave: the newest first. The detail says how
 * a failed run ended, which the inbox stops showing after a day. `live` says whether the
 * terminal the news names is still there, so a click can show it. News outlives its
 * terminal, and a worker that's started again has a new one.
 * @param {StatusReport} report
 * @param {number} now
 */
export function newsRows(report, now) {
  const live = new Set(report.terminals.map((terminal) => terminal.address));
  return (report.news ?? []).map((item) => ({
    address: item.address,
    live: live.has(item.address),
    label: labelOf(item, item.kind),
    colour: colourOf(item.kind),
    who: item.run ?? "",
    age: age(item.at, now),
    detail: item.detail ?? "",
  }));
}

/**
 * The app command that shows a terminal, for a click on its row. A terminal with a pane
 * takes the focus. One without, such as a worker whose tab was closed, opens as a peek.
 * heelr gives an address as its own machine knows it, `t7`. The app puts the machine in
 * front of a terminal on another one, `wsl/t7`, and finds no terminal without it.
 * @param {string} address
 * @param {{ terminal: string | null }[]} panes
 * @param {string | null} [machine] The machine the space lives on, or none for this one.
 */
export function showTerminal(address, panes, machine) {
  const terminal = machine ? `${machine}/${address}` : address;
  const name = panes.some((pane) => pane.terminal === terminal)
    ? "pane.focus"
    : "terminal.peek";
  return { name, args: { terminal } };
}

/**
 * The icon that stands for a row's terminal, as the app's list of agents draws one: the
 * icon the app's program table gives the terminal's program, with the program's name for
 * a hover. The app knows a terminal's program from its pane, and an agent's without one.
 * A terminal the app gives no icon for gets the app's icon for any agent when heelr names
 * its agent, and for any program when it doesn't. `tint` says the icon is a glyph of one
 * colour, to draw in the text's colour.
 * @param {{ address: string, agent: string }} row
 * @param {{ terminal: string | null, program?: AppProgram | null }[]} panes
 * @param {{ address: string, program?: AppProgram | null }[]} agents
 * @param {string | null} [machine] The machine the space lives on, or none for this one.
 */
export function rowIcon(row, panes, agents, machine) {
  const terminal = machine ? `${machine}/${row.address}` : row.address;
  const program =
    panes.find((pane) => pane.terminal === terminal)?.program ??
    agents.find((agent) => agent.address === terminal)?.program;
  if (program?.icon) {
    return { path: program.icon, tint: program.tint, name: program.name };
  }
  return row.agent
    ? { path: "icons/agent.svg", tint: true, name: row.agent }
    : { path: "icons/program.svg", tint: true, name: "terminal" };
}

/**
 * The name of a run's review tab: the magnifier, then the run, so a long run's name fits
 * the tab bar.
 * @param {string} run
 */
export function reviewTabName(run) {
  return `\u{1F50D} ${run}`;
}

/**
 * Whether a tab holds the review of `run`. A tab opened before the name took the magnifier
 * is named `review <run>`, and is still found, so it's shown and closed as a new one is.
 * @param {{ name: string }} tab
 * @param {string} run
 */
export function isReviewTab(tab, run) {
  return tab.name === reviewTabName(run) || tab.name === `review ${run}`;
}

/**
 * The app command that opens a run's review, as a tab of the `heelr-review` mod. The
 * review is of the folder heelr gives for the run's work, which it still knows once the
 * run's terminal is gone. A CLI too old to give one leaves the folder the run's live
 * terminal is in. `null` for an item that names no run, and for a run with neither. The
 * inbox doesn't say whether a run has a review, so the mod says when it has none. A run
 * whose review already has a tab in the space gets the command that shows that tab, so a
 * second click opens no second review. The tab is found by `isReviewTab`.
 * @param {{ run?: string | null, address: string, folder?: string | null }} item
 * @param {StatusReport} report
 * @param {string} space The space's id as the app gives it.
 * @param {{ id: string, name: string }[]} [tabs] The space's tabs, as the app lists them.
 */
export function reviewTab(item, report, space, tabs = []) {
  if (!item.run) return null;
  const run = item.run;
  const open = tabs.find((tab) => isReviewTab(tab, run));
  if (open) return { name: "tab.select", args: { id: open.id } };
  const folder =
    item.folder ||
    report.terminals.find((terminal) => terminal.address === item.address)?.cwd;
  if (!folder) return null;
  return {
    name: "tab.new",
    args: {
      mod: "heelr-review",
      name: reviewTabName(run),
      props: { folder, space },
    },
  };
}

/**
 * What the panel does about each run whose news says it's done: it closes the run's review
 * tab, so a review of a worktree the engineer might have removed doesn't stay open. A
 * review's tab is found by `isReviewTab`. A piece of `done` news counts
 * only while it's the newest news of its run, so a tab opened for a later run that reuses
 * the name stays. `handled` holds a key for each piece of `done` news already seen, and
 * `seen` gives the keys to add: every piece of `done` news is acted on the first time the
 * panel sees it, with a tab open or not, so a tab the engineer opens later stays open. A
 * space's last tab is left, because the app asks to close the space with it, and so is
 * the last when one batch of news would close them all.
 * @param {StatusReport} report
 * @param {{ id: string, name: string }[]} [tabs] The space's tabs, as the app lists them.
 * @param {Set<string>} [handled]
 * @returns {{ seen: string[], close: { name: string, args: { id: string } }[] }}
 */
export function doneTabs(report, tabs = [], handled = new Set()) {
  /** @type {Set<string>} */
  const runs = new Set();
  /** @type {{ seen: string[], close: { name: string, args: { id: string } }[] }} */
  const result = { seen: [], close: [] };
  // heelr gives the news the newest first.
  for (const item of report.news ?? []) {
    const newest = !runs.has(item.run);
    runs.add(item.run);
    const key = `${report.space}/${item.run}@${item.at}`;
    if (item.kind !== "done" || !newest || handled.has(key)) continue;
    result.seen.push(key);
    const tab = tabs.find((tab) => isReviewTab(tab, item.run));
    // Each close leaves one tab fewer, and one stays, however many runs are done.
    if (tab && tabs.length - result.close.length > 1)
      result.close.push({ name: "tab.close", args: { id: tab.id } });
  }
  return result;
}

/**
 * One line that counts the terminals by status: "3 terminals: 1 blocked, 2 working".
 * @param {StatusReport} report
 */
export function headline(report) {
  const total = report.terminals.length;
  if (total === 0) return "No live terminals";
  const counts = ORDER.map((status) => ({
    status,
    count: report.terminals.filter((terminal) => terminal.status === status)
      .length,
  })).filter(({ count }) => count > 0);
  const noun = total === 1 ? "terminal" : "terminals";
  if (counts.length === 0) return `${total} ${noun}`;
  return `${total} ${noun}: ${counts.map(({ status, count }) => `${count} ${status}`).join(", ")}`;
}

/**
 * The one line the sidebar shows for the shown space: how many things wait on the
 * engineer, in the colour of the most urgent, which heelr lists first. `hint` says more on
 * a hover. A status that failed is the line too, because nothing else in the sidebar
 * would say so.
 * @param {StatusReport | null} report `null` before heelr's first answer.
 * @param {string | null} error Why the last status failed, when it did.
 */
export function waitingLine(report, error) {
  if (error)
    return { text: "Heelr: no status", colour: "blocked", hint: error };
  if (!report) return { text: "Heelr", colour: "dim", hint: "Asking heelr" };
  const inbox = report.inbox ?? [];
  if (inbox.length === 0) {
    return {
      text: "Heelr: nothing to do",
      colour: "dim",
      hint: "Nothing to do in this space",
    };
  }
  return {
    text: `Heelr: ${inbox.length} waiting`,
    colour: colourOf(inbox[0].why),
    hint: inbox
      .map(
        (item) =>
          `${item.run ?? item.role ?? item.address} ${labelOf(item, item.why)}`,
      )
      .join(", "),
  };
}

/**
 * Whether heelr has anything in the space: a drover, a watcher, a worker, or a reviewer, or
 * something in the inbox or the news. The sidebar's line is left out of a space with none.
 * @param {StatusReport} report
 */
export function hasHeelr(report) {
  return (
    (report.inbox ?? []).length > 0 ||
    (report.news ?? []).length > 0 ||
    report.terminals.some((terminal) => Boolean(terminal.role))
  );
}

/**
 * The layout's node `id`, wherever it is in the tree. `null` when the layout has no such
 * node, as in a layout Heelr isn't docked into.
 * @param {any} layout The shown layout, as the app gives it, with what the engineer
 *   resized and hid.
 * @param {string} id
 * @returns {any}
 */
export function nodeOf(layout, id) {
  if (!layout || typeof layout !== "object") return null;
  if (layout.id === id) return layout;
  for (const child of layout.children ?? []) {
    const node = nodeOf(child, id);
    if (node !== null) return node;
  }
  return null;
}

/** The layout node that holds the sidebar's line, as `heelr dock` names it. */
export const LINE_NODE = "heelr-line";

/** How tall the line is while it shows, in px. `heelr dock` gives its node this size. */
export const LINE_HEIGHT = 30;

/**
 * The app command that shows the sidebar's line when something hid its node, else `null`.
 * The panel's copy runs it too: after a restart the app doesn't start a hidden line, so
 * the line can't show itself, and the panel is the copy the engineer can still open.
 * @param {any} node The line's node in the shown layout, from `nodeOf`.
 */
export function showCommand(node) {
  return node?.hidden === true
    ? { name: "layout.show", args: { id: LINE_NODE } }
    : null;
}

/**
 * The app command that takes the sidebar's line out of a space heelr has nothing in, or
 * puts it back in one it has. `null` when the line is already as it should be, when the
 * layout has no line, and before heelr's first answer. A status that failed shows the
 * line, because the line is what says so.
 *
 * The line goes by getting no height. A node the app hides is one whose mod the app
 * doesn't start again after a restart, so a hidden line would never come back. A line
 * with no height still runs. One that something else hid is shown again for that reason,
 * by `showCommand`.
 * @param {StatusReport | null} report
 * @param {string | null} error
 * @param {any} node The line's node in the shown layout, from `nodeOf`.
 */
export function lineCommand(report, error, node) {
  if (!node || (!report && !error)) return null;
  const show = showCommand(node);
  if (show) return show;
  const wanted = Boolean(error) || (report !== null && hasHeelr(report));
  const px = wanted ? LINE_HEIGHT : 0;
  if (node.size?.px === px) return null;
  return { name: "layout.resize", args: { id: LINE_NODE, px } };
}

/**
 * Whether the sidebar is the narrow rail, which has room for an icon and no text. The
 * app's own sidebar mods draw their rail under the same width.
 * @param {any} layout The shown layout, as the app gives it.
 */
export function onRail(layout) {
  return (nodeOf(layout, "sidebar")?.size?.px ?? Infinity) < 160;
}

/**
 * Whether the panel offers to clean up: heelr counts something to remove. A CLI too old
 * to count leaves the offer, because the panel can't tell.
 * @param {StatusReport} report
 */
export function canClean(report) {
  return report.leftovers !== 0;
}

/**
 * The arguments that have heelr list what a space still holds about runs that are over,
 * or remove it.
 * @param {string} space The space's id as the app gives it.
 * @param {boolean} remove
 */
export function cleanArgs(space, remove) {
  return ["clean", "--json", "--space", space, ...(remove ? ["--yes"] : [])];
}

/**
 * Reads the output of `heelr clean --json`.
 * @param {string} stdout
 * @returns {{ ok: true, cleaned: Cleaned } | { ok: false, error: string }}
 */
export function parseCleaned(stdout) {
  let cleaned;
  try {
    cleaned = JSON.parse(stdout);
  } catch {
    return { ok: false, error: "heelr printed something that isn't JSON" };
  }
  if (cleaned?.schema !== CLEAN_SCHEMA) {
    return {
      ok: false,
      error: `this mod reads clean schema ${CLEAN_SCHEMA}, and heelr printed schema ${cleaned?.schema}`,
    };
  }
  return { ok: true, cleaned };
}

/**
 * What the panel says about a clean-up: what heelr found to remove, or what it removed.
 * `ask` says whether there's something to remove that the engineer hasn't confirmed, so
 * the panel offers `remove`.
 * @param {Cleaned} cleaned
 */
export function cleanLine(cleaned) {
  const count = (
    /** @type {number} */ n,
    /** @type {string} */ one,
    /** @type {string} */ many,
  ) => `${n} ${n === 1 ? one : many}`;
  const runs = cleaned.runs?.length ?? 0;
  const reviews = cleaned.reviews?.length ?? 0;
  const closed = cleaned.closed?.length ?? 0;
  // A CLI too old to keep the watcher's log counts none.
  const log = cleaned.log ?? 0;
  const parts = [
    runs > 0 ? count(runs, "run that is over", "runs that are over") : "",
    reviews > 0
      ? count(
          reviews,
          "review of a worktree that's gone",
          "reviews of worktrees that are gone",
        )
      : "",
    closed > 0
      ? count(closed, "space that has closed", "spaces that have closed")
      : "",
    log > 0
      ? count(
          log,
          "old line of the watcher's log",
          "old lines of the watcher's log",
        )
      : "",
  ].filter(Boolean);
  if (parts.length === 0) return { text: "Nothing to clean up", ask: false };
  const what = parts.join(" and ");
  return cleaned.removed
    ? { text: `Removed what ${what} left`, ask: false }
    : { text: `${what} to clean up`, ask: true };
}

/**
 * How many of the things the watcher wrote the `Logs` section draws. A mod has 50 ms to
 * render, so the section never draws all that a CLI might send.
 */
export const LOG_DRAWN = 40;

/** How many lines the section draws of one thing the watcher wrote. */
export const LOG_LINES = 8;

/**
 * The `Logs` section at the panel's foot: what the space's watcher wrote to its terminal,
 * the newest first, as heelr gives it. Closed, it has no rows, so nothing of the log is
 * drawn. Each row has how long ago it was written and its text as lines, because what a
 * clean-up removed takes several. `note` stands in for the rows of a space whose watcher
 * wrote nothing, and for a CLI too old to say.
 * @param {StatusReport} report
 * @param {boolean} open Whether the engineer opened the section.
 * @param {number} now
 */
export function logSection(report, open, now) {
  if (!open) return { open, action: "show", rows: [], note: "" };
  const rows = (report.log ?? []).slice(0, LOG_DRAWN).map((item) => {
    const lines = String(item.text ?? "").split("\n");
    const more = lines.length - LOG_LINES;
    return {
      age: age(item.at, now),
      lines:
        more > 0 ? [...lines.slice(0, LOG_LINES), `and ${more} more`] : lines,
    };
  });
  return {
    open,
    action: "hide",
    rows,
    note: rows.length === 0 ? "The watcher has written nothing" : "",
  };
}

/**
 * The news section at the panel's foot, above `Logs`. Nearly all the news that waits on
 * the engineer is also in the inbox, so the rest is history, and it's closed until a click.
 * Closed, it has no rows, and its row still says how many pieces there are. With no news
 * it says so, and has nothing to open.
 * @param {StatusReport} report
 * @param {boolean} open Whether the engineer opened the section.
 * @param {number} now
 */
export function newsSection(report, open, now) {
  const count = (report.news ?? []).length;
  if (count === 0)
    return {
      open: false,
      title: "No recent news",
      count: "",
      action: "",
      rows: [],
    };
  return {
    open,
    title: "News",
    count: String(count),
    action: open ? "hide" : "show",
    rows: open ? newsRows(report, now) : [],
  };
}

/** Where the app's storage for the panel holds whether `Logs` is open. */
export const LOGS_KEY = "logs";

/** Where the app's storage for the panel holds whether the news is open. */
export const NEWS_KEY = "news";

/**
 * Whether a section at the panel's foot is open, from what the app's storage holds. It's
 * closed until the engineer opens it, and for a mod the app gives no storage.
 * @param {string | null | undefined} stored
 */
export function sectionOpen(stored) {
  return stored === "open";
}

/**
 * What the app's storage holds for a section at the panel's foot that's open, or closed.
 * @param {boolean} open
 */
export function sectionStored(open) {
  return open ? "open" : "closed";
}

// The key the app's storage keeps the `done` news under that the panel has acted on.
export const DONE_KEY = "done-news";

// How many pieces of `done` news the app's storage keeps. `heelr status` carries at most
// a few of a space's newest news, so a key older than this many is never asked for again.
export const DONE_KEPT = 200;

/**
 * The `done` news the panel has acted on, from what the app's storage holds: an empty set
 * for nothing, for what isn't a list of keys, and for a mod the app gives no storage.
 * @param {string | null | undefined} stored
 * @returns {Set<string>}
 */
export function doneRead(stored) {
  try {
    const keys = JSON.parse(stored ?? "[]");
    // What isn't a list has no `filter`, and throws.
    return new Set(
      keys.filter((/** @type {unknown} */ key) => typeof key === "string"),
    );
  } catch {
    return new Set();
  }
}

/**
 * The `done` news acted on by this copy of the panel, `own`, and by any other copy, as
 * the app's storage holds it in `stored`. Copies share the storage and nothing else, so a
 * copy reads it again before it chooses what to act on, and writes what this gives.
 * @param {Set<string>} own
 * @param {string | null | undefined} stored
 * @returns {Set<string>}
 */
export function doneMerged(own, stored) {
  return new Set([...doneRead(stored), ...own]);
}

/**
 * What the app's storage holds for the `done` news in `handled`: its newest `DONE_KEPT`
 * keys, the ones added last.
 * @param {Set<string>} handled
 */
export function doneStored(handled) {
  return JSON.stringify([...handled].slice(-DONE_KEPT));
}

/**
 * The line that says why the space looks the way it does, while it runs a demo. `null`
 * for a space that runs none, and for a CLI too old to say.
 * @param {StatusReport} report
 */
export function banner(report) {
  const line = report.demo?.line;
  return typeof line === "string" && line !== "" ? line : null;
}

/**
 * The theme colour name for a status. A shell, which reports nothing, is dim.
 * @param {string} status
 */
export function statusColour(status) {
  if (status === "error") return "blocked";
  return ORDER.includes(status) ? status : "dim";
}

/**
 * The programs to try for the CLI, in order. herdr-core runs a program with the PATH the
 * core started with, which on Linux and macOS leaves out `~/.local/bin`, where the CLI is
 * installed. A program runs in the machine's home folder, so the second candidate is the
 * install path relative to it.
 * @param {string | undefined} known The candidate that last started on this machine.
 */
export function candidates(known) {
  const all = ["heelr", ".local/bin/heelr"];
  return known && all.includes(known)
    ? [known, ...all.filter((name) => name !== known)]
    : all;
}

/**
 * Tracks the status calls, so the panel runs one at a time for a space and shows only the
 * newest answer. A call can outlast the refresh timer, and without this a slow call's
 * answer replaces a newer one.
 * @returns {{ next: number, pending: { ticket: number, space: string } | null }}
 */
export function newCalls() {
  return { next: 1, pending: null };
}

/**
 * Starts a call for a space and returns its ticket. Returns null when a call for the same
 * space is still running, because its answer is the one to wait for. A call for another
 * space replaces the pending one, so the shown space never waits for the space before it.
 * @param {ReturnType<typeof newCalls>} calls
 * @param {string} space
 */
export function beginCall(calls, space) {
  if (calls.pending?.space === space) return null;
  calls.pending = { ticket: calls.next++, space };
  return calls.pending.ticket;
}

/**
 * Whether the platform shows the window, so the panel asks the CLI only while someone can
 * see the answer. `herdr-app check` has no window, and an app from before 0.1.18 doesn't
 * say, and both count as shown.
 * @param {{ visible?: boolean } | null | undefined} win What the app's `window()` gives.
 */
export function shown(win) {
  return win?.visible !== false;
}

/**
 * Ends a call, and says whether to show its answer. A call that another one replaced
 * returns false and leaves the newer call pending.
 * @param {ReturnType<typeof newCalls>} calls
 * @param {number} ticket
 */
export function endCall(calls, ticket) {
  if (calls.pending?.ticket !== ticket) return false;
  calls.pending = null;
  return true;
}

/**
 * The app's command that opens the engineer's settings: the `heelr-settings` mod, as the
 * dialog its `mod.json` asks for. The app closes it when the command runs again.
 */
export const OPEN_SETTINGS = {
  name: "mod.open",
  args: { name: "heelr-settings" },
};
