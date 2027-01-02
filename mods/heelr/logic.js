// Everything the panel decides. This file imports nothing from the app, so `node --test`
// runs it. main.js only turns what these functions return into elements.

// The types of what `heelr` prints as JSON, which `just types` writes from the CLI's
// own. They're read by `just typecheck` alone: the installed mod has no such file.
/** @typedef {import("../types/heelr").StatusReport} StatusReport */
/** @typedef {import("../types/heelr").Terminal} Terminal */
/** @typedef {import("../types/heelr").InboxItem} InboxItem */
/** @typedef {import("../types/heelr").AllSpaces} AllSpaces */
/** @typedef {import("../types/heelr").AllStatus} AllStatus */
/** @typedef {import("../types/heelr").SpaceSummary} SpaceSummary */
/** @typedef {import("../types/heelr").OpenedPull} OpenedPull */
/** @typedef {{ name: string, icon: string | null, tint: boolean }} AppProgram */

/** The version of `heelr status --json` this mod reads. */
export const SCHEMA = 1;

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
 * same status keep the order heelr gave them. A reviewer is called by which one it is, in
 * heelr's words, and any other agent by its role. The watcher has no row: the debug dialog's
 * Logs shows it.
 * @param {StatusReport} report
 */
export function rows(report) {
  const rank = (/** @type {string} */ status) => {
    const index = ORDER.indexOf(status);
    return index === -1 ? ORDER.length : index;
  };
  return report.terminals
    .filter((terminal) => terminal.role !== "watch")
    .map((terminal) => {
      const role = [
        terminal.reviewer_title ?? terminal.role,
        terminal.run ?? terminal.reviews,
      ]
        .filter(Boolean)
        .join(" ");
      const message = messageOf(terminal);
      return {
        address: terminal.address,
        agent: terminal.agent ?? "",
        status: terminal.status ?? "",
        role,
        message,
        // What the row says last, in full. The panel cuts it to fit and shows all of it
        // on a hover.
        line: [role, ...saidLast(terminal)].filter(Boolean).join("  "),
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

/** What a terminal last said: its run's progress, or the line its agent gives. */
const messageOf = (/** @type {Terminal} */ terminal) =>
  progressLine(terminal.progress) ?? terminal.message ?? "";

/**
 * What a row says last: what the terminal last said, and where its run's review stands. The
 * review comes first once the worker's turn is over, because its last report is then an old one.
 * @param {Terminal} terminal
 */
function saidLast(terminal) {
  const said = [messageOf(terminal), terminal.review_line ?? ""];
  return terminal.status === "working" ? said : said.reverse();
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

// The theme colour for each reason something waits. heelr gives the words for each, so
// this mod keeps no copy of them.
/** @type {Record<string, string>} */
const COLOURS = {
  // The herd's news waits for a drover, so nothing it does reaches you.
  "no-drover": "blocked",
  // News waits for the drover, which waits for the news and doesn't look for it.
  untold: "blocked",
  "needs-you": "blocked",
  failed: "blocked",
  "turn-ended": "idle",
  // The work is delivered, and its review waits for `heelr up`.
  "not-reviewed": "idle",
  // The engineer paused the space, so it waits on them, and nothing is wrong.
  paused: "idle",
  ready: "done",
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
 * What the panel does with the report it holds before it asks about the shown space.
 * `drop`: it's another space's, as `staleFor` says. `notify`: draw the panel again, so
 * the dropped report goes at once. The app throws on `cx.notify()` during a render and
 * keeps the frame before it, so only an event or a task asks. A render draws what it
 * dropped without asking, because it builds the panel after.
 * @param {{ asked: string | null, shown: string, rendering: boolean }} state
 */
export function dropFor({ asked, shown, rendering }) {
  const drop = staleFor(asked, shown);
  return { drop, notify: drop && !rendering };
}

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
 * Whether a row's terminal is the one the app has focused, so the row takes the theme's
 * `selected` colour. The tab bar draws its selected tab in `background`, which is the
 * panel card's colour too, so the row takes `selected`, as `sheet-tabs` marks the chosen
 * row of its menu of hidden tabs: docs/dock.md says why. `focused` is what the app's
 * `focused()` gives: no row has the focus while it names no terminal, or one outside the
 * herd. The app puts another machine's name in front of a terminal on it, as
 * `showTerminal` does.
 * @param {string} address The row's terminal, as heelr gives it.
 * @param {{ terminal: string | null, shown?: string | null } | null} focused What the app's
 *   `focused()` gives. A pane that `terminal.show` has given another terminal shows that
 *   one, as `shown`, and the engineer types into it, so its row has the mark and not the
 *   pane's own.
 * @param {string | null} [machine] The machine the space lives on, or none for this one.
 */
export function isFocused(address, focused, machine) {
  const seen = focused?.shown ?? focused?.terminal;
  if (!seen) return false;
  return seen === (machine ? `${machine}/${address}` : address);
}

// The advance of `t` and of `m`, the widest letter or digit an address holds, in ems of
// Geist, the app's interface font: `assets/fonts/Geist.ttf` in herdr-app at `11ca88f`.
const ADDRESS_T = 0.392;
const ADDRESS_WIDEST = 0.877;

/**
 * How wide an address's column is, in pixels, at a text size: wide enough for `t` and three
 * of the widest character, `tmmm`, in Geist. The mod API can't measure text, so the width
 * comes from the font's own advances. A longer address, or one in a wider interface font,
 * is cut at the column's edge and doesn't wrap: main.js draws the column that way.
 * @param {number} size The text size the column is drawn at.
 */
export function addressWidth(size) {
  return Math.ceil(size * (ADDRESS_T + 3 * ADDRESS_WIDEST));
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
 * terminal is in. `null` for an item that names no run, for a run with neither, and for a
 * run whose worktree has no review round, as heelr says for each. A run
 * whose review already has a tab in the space gets the command that shows that tab, so a
 * second click opens no second review. The tab is found by `isReviewTab`.
 * @param {{ run?: string | null, address: string, folder?: string | null, no_review?: boolean }} item
 * @param {StatusReport} report
 * @param {string} space The space's id as the app gives it.
 * @param {{ id: string, name: string }[]} [tabs] The space's tabs, as the app lists them.
 */
export function reviewTab(item, report, space, tabs = []) {
  if (!item.run || item.no_review) return null;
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
 * One line that counts the herd's terminals by status: "3 terminals: 1 blocked, 2
 * working". It heads the rows, so it leaves out the watcher, as they do.
 * @param {StatusReport} report
 */
export function headline(report) {
  const herd = report.terminals.filter((terminal) => terminal.role !== "watch");
  const total = herd.length;
  if (total === 0)
    return report.terminals.length === 0
      ? "No live terminals"
      : "No live terminals but the watcher";
  const counts = ORDER.map((status) => ({
    status,
    count: herd.filter((terminal) => terminal.status === status).length,
  })).filter(({ count }) => count > 0);
  const noun = total === 1 ? "terminal" : "terminals";
  if (counts.length === 0) return `${total} ${noun}`;
  return `${total} ${noun}: ${counts.map(({ status, count }) => `${count} ${status}`).join(", ")}`;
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
 * The key of the value every mod can read that the `heelr-clean` dialog changes after it
 * removed something. It names the same key.
 */
export const CLEANED_KEY = "heelr-cleaned";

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
 * What `heelr status` said about the space's watcher: that it started one, or why it
 * couldn't, with `failed` set. `null` when it started none, and for a CLI too old to say.
 * @param {StatusReport} report
 * @returns {{ line: string, failed: boolean } | null}
 */
export function watcherNote(report) {
  const watcher = report.watcher;
  if (!watcher || typeof watcher.line !== "string" || watcher.line === "") {
    return null;
  }
  return {
    line: watcher.line,
    failed: watcher.address === null || watcher.address === undefined,
  };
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

/**
 * The app's command that opens the debug dialog: the `heelr-debug` mod, as the dialog its
 * `mod.json` asks for. The app closes it when the command runs again.
 */
export const OPEN_DEBUG = {
  name: "mod.open",
  args: { name: "heelr-debug" },
};

/**
 * The two at the panel's foot, from left to right: `Heelr Debug`, then `Heelr Settings` at
 * the right edge, where the app draws its own `Settings`. Each is an icon alone, and its
 * `label` is its tooltip and what a screen reader announces, and starts with `Heelr`. Each
 * opens its dialog on a click, as the app's `Settings` does, and closes it on a second.
 */
export const FOOT = [
  {
    id: "heelr-debug",
    icon: "mods/heelr/bug.svg",
    label: "Heelr Debug",
    command: OPEN_DEBUG,
  },
  {
    id: "heelr-settings",
    icon: "mods/workspace-chrome/settings.svg",
    label: "Heelr Settings",
    command: OPEN_SETTINGS,
  },
];

/**
 * `Heelr Clean up`, straight before `Heelr Debug` at the foot, drawn as the two after it
 * are: a broom, with its `label` as its tooltip. It shows only while `canClean` says there's
 * something to clean up. A click opens the `heelr-clean` mod as a dialog.
 */
export const CLEAN = {
  id: "heelr-clean",
  icon: "mods/heelr/brush-cleaning.svg",
  label: "Heelr Clean up",
  command: { name: "mod.open", args: { name: "heelr-clean" } },
};

/**
 * What the panel shows that the app's `terminals()` can tell has changed, as one string: for
 * each of the space's terminals, its address, its status, and its `heelr.*` labels. The
 * space's terminals carry `herdr.space=<space>`. The watcher carries `heelr.space` in its
 * place, so it's left out: a status call can start a watcher, and a watcher that ends at
 * once would have each call start the next. A change of title, size, or foreground, or of
 * a label the app sets, such as `herdr.seen`, leaves the key as it was, so it starts no call.
 *
 * The app gives a space on another machine an id that starts with the machine's name, such
 * as `wsl/sp1`, and its labels hold the id as that machine knows it, `sp1`. `terminals()`
 * lists every machine's terminals, and two machines can each have a space `sp1`, so a
 * terminal counts only when its address names the space's machine: `wsl/t2` for `wsl`,
 * and `t2`, with no machine, for this one.
 * @param {Record<string, any>[]} terminals What the app's `terminals()` gives.
 * @param {{ id: string, machine: string | null }} shownSpace The shown space, from `spaces()`.
 * @param {unknown} [cleaned] The shared value the `heelr-clean` dialog changes after it
 *   removed something, so the broom goes without waiting for the timer.
 */
export function terminalsKey(terminals, shownSpace, cleaned = null) {
  const { id, machine } = shownSpace;
  const space =
    machine && id.startsWith(`${machine}/`) ? id.slice(machine.length + 1) : id;
  const onMachine = (/** @type {string} */ address) =>
    machine ? address.startsWith(`${machine}/`) : !address.includes("/");
  const mine = terminals.flatMap((terminal) => {
    const labels = terminal.labels ?? {};
    if (labels["herdr.space"] !== space || !onMachine(terminal.address))
      return [];
    const heelr = Object.keys(labels)
      .filter((key) => key.startsWith("heelr."))
      .sort()
      .map((key) => [key, labels[key]]);
    return [[terminal.address, terminal.status ?? null, heelr]];
  });
  mine.sort((a, b) => (a[0] < b[0] ? -1 : a[0] > b[0] ? 1 : 0));
  return JSON.stringify(
    cleaned === null ? [space, mine] : [space, mine, cleaned],
  );
}

/**
 * Whether a render runs `heelr status` now. It does for a space the panel hasn't asked
 * about, and when the space's terminals have changed since the last call started. While a
 * call for the space runs, a change waits: the render that call's answer brings finds the
 * key still changed, and asks then. A render whose key is the last call's asks nothing.
 * @param {{ shown: string, asked: string | null, key: string, keyAsked: string | null, running: string | null }} state
 *   The shown space's id, the space the last call asked about, the key `terminalsKey` gives
 *   now and when the last call started, and the space of the call that's running, if one is.
 */
export function askNow({ shown, asked, key, keyAsked, running }) {
  if (shown !== asked) return true;
  return key !== keyAsked && running !== shown;
}

/**
 * What the panel's foot shows, from left to right.
 *
 * @param {boolean} clean Whether there's something to clean up.
 * @returns {Array<typeof CLEAN | (typeof FOOT)[number]>}
 */
export function footItems(clean) {
  return clean ? [CLEAN, ...FOOT] : FOOT;
}

// The tab bar's Heelr button, the menu it opens, and the panel's label. A tab bar mod draws
// the button from the shared value the docked signal writes. Every overlay this mod opens
// is specified in `overlay`. `dialog` in `heelr-review` specifies the ones the review pane opens.

/** The version of `heelr inbox --all --json` this mod reads. */
export const ALL_SCHEMA = 1;

/**
 * The shared value the signal writes and the tab bar's button reads: `{ colour, label,
 * rows }`. The `heelr-menu` mod reads its rows.
 */
export const SIGNAL_KEY = "heelr-signal";

/** The key the tab bar's button shares its bounds under, for `popupAt`. */
export const ANCHOR_KEY = "heelr-anchor";

/**
 * Which copy of the mod this is, from its props: the signal that `heelr dock` adds, a
 * `heelr-line` node that a dock before 2026-12-19 added with `props: { line: true }`, or
 * the panel. A leftover line draws nothing and asks nothing, until the engineer removes it.
 * @param {any} props
 * @returns {"signal" | "line" | "panel"}
 */
export function modeOf(props) {
  if (props?.signal === true) return "signal";
  if (props?.line === true) return "line";
  return "panel";
}

/** The shared value the tab bar's button sets while the pointer is on it. */
export const HOVER_KEY = "heelr-hover";

/** The shared value the `heelr-menu` popup sets while the pointer is on it. It names the same key. */
export const MENU_HOVER_KEY = "heelr-menu-hover";

/** The shared value that holds the open popup's overlay id. The `heelr-menu` mod clears it when it closes. */
export const MENU_OPEN_KEY = "heelr-menu-open";

/**
 * The shared value the `heelr-menu` popup sets to ask for a dialog, `{ view, at }`, because
 * the signal opens each one the popup asks for. It names the same key.
 */
export const OPEN_KEY = "heelr-open";

/** What Review a pull request last asked for, `{ link, key, overlay, at }`, or null once it closes. */
export const PULL_ASK_KEY = "heelr-pull";

/** Each link's state by its key: null while heelr reads it, and why it failed after that. */
export const PULLS_KEY = "heelr-pulls";

/** The name of the space heelr makes for pull requests. */
export const REAVR_SPACE = "PR Reavr";

/** That space, and each review's tab in it by its folder. */
export const REAVR_KEY = "heelr-reavr";

/** The review Reavr's panel last asked to show, `{ folder, repository, number, at }`. */
export const SHOW_KEY = "heelr-pull-show";

/** How long `heelr pr review` may take, in ms: the longest the app lets a program run. */
export const PULL_MS = 600000;

/**
 * Reads what `heelr pr review --json` gave, or why there's no review to open.
 * @param {{ ok: true, stdout: string } | { ok: false, error: string }} ran
 * @param {number} took How long it ran, in ms.
 * @returns {{ ok: true, pull: OpenedPull } | { ok: false, error: string }}
 */
export function pullOutcome(ran, took) {
  if (ran.ok === false && took >= PULL_MS)
    return {
      ok: false,
      error:
        "The download took over 10 minutes. Run `heelr pr review <link>` in a terminal, then open the link here again.",
    };
  if (ran.ok === false)
    return { ok: false, error: errorLine(ran.error).replace(/^Error: /, "") };
  try {
    const pull = JSON.parse(ran.stdout);
    if (pull?.schema === 1) return { ok: true, pull };
  } catch {
    // It's told the same way as a schema this mod doesn't read.
  }
  return { ok: false, error: "This mod can't read what heelr printed" };
}

/** @typedef {{ id: string, name: string, machine: string | null, tabs: { id: string, name: string }[] }} TabbedSpace */

/**
 * The space that holds reviews, and the tab `folder`'s has there. It's found by the id heelr
 * recorded and never by its name, because one of your own can share it, and an older one differs.
 * @param {any} record What `REAVR_KEY` holds.
 * @param {TabbedSpace[]} open
 * @param {string} folder
 */
export function reavrAt(record, open, folder) {
  const space = open.find((one) => one.id === record?.space);
  const tab = space?.tabs.find((one) => one.id === record.tabs?.[folder]);
  return { space: space?.id ?? null, tab: tab?.id ?? null };
}

/**
 * The space the app just made for reviews, or undefined unless exactly one could be it.
 * @param {string[]} before The ids there were before.
 * @param {TabbedSpace[]} open
 */
export function madeReavr(before, open) {
  const made = open.filter(
    (one) =>
      !before.includes(one.id) &&
      one.name === REAVR_SPACE &&
      one.machine === null &&
      one.tabs.length > 0,
  );
  return made.length === 1 ? made[0] : undefined;
}

/**
 * What opens a pull request's review as a tab. A folder without a space is a pull request's.
 * @param {string} space
 * @param {Pick<OpenedPull, "folder" | "repository" | "number">} pull
 */
export const pullTab = (space, { folder, repository, number }) => ({
  space,
  mod: "heelr-review",
  name: `🔍 ${repository}#${number}`,
  props: { folder },
  focus: false,
});

/**
 * The id of the tab the app just made, or undefined while there's none. You can open one of
 * your own meanwhile, so it's found by its name too.
 * @param {string[]} before The ids there were before.
 * @param {TabbedSpace["tabs"]} tabs
 * @param {string} name
 */
export const madeTab = (before, tabs, name) =>
  tabs.find((one) => !before.includes(one.id) && one.name === name)?.id;

/**
 * Whether the shown space only holds reviews, so it isn't a Heelr space that's down.
 * @param {any} record What `REAVR_KEY` holds.
 * @param {{ id: string } | undefined} space
 * @param {{ state?: string | null } | null} report
 */
export const holdsPulls = (record, space, report) =>
  space !== undefined && record?.space === space.id && report?.state === "down";

/** The id of the node that `heelr dock` holds both panels in, one under the other. */
export const COLUMN = "heelr-column";

/**
 * What hides the column that holds both panels once neither shows, or shows it again, or null.
 * The app gives a column its width even when everything in it is hidden.
 * @param {any} node The layout's tree, or a part of it.
 * @returns {{ name: "layout.hide" | "layout.show", args: { id: string } } | null}
 */
export function columnCommand(node) {
  const children = node?.children ?? [];
  if (node?.id !== COLUMN) {
    for (const child of children) {
      const command = columnCommand(child);
      if (command) return command;
    }
    return null;
  }
  const empty = children.every((/** @type {any} */ child) => child.hidden);
  if (empty === Boolean(node.hidden)) return null;
  return { name: empty ? "layout.hide" : "layout.show", args: { id: COLUMN } };
}

/** How long the pointer rests on the button before the popup opens, in ms. */
export const OPEN_AFTER = 250;

/** How long the popup stays after the pointer leaves it and the button, in ms. */
export const CLOSE_AFTER = 400;

/**
 * Reads the output of `heelr inbox --all --json`.
 * @param {string} stdout
 * @returns {{ ok: true, all: AllSpaces } | { ok: false, error: string }}
 */
export const parseAll = (stdout) =>
  parseSpaces(stdout, "inbox --all", ALL_SCHEMA);

/**
 * Reads the output of `heelr status --all --json`.
 * @param {string} stdout
 * @returns {{ ok: true, all: AllStatus } | { ok: false, error: string }}
 */
export const parseStation = (stdout) =>
  parseSpaces(stdout, "status --all", SCHEMA);

/**
 * Reads a list of spaces of one schema, from the command `what`.
 * @param {string} stdout
 * @param {string} what
 * @param {number} schema
 * @returns {{ ok: true, all: any } | { ok: false, error: string }}
 */
function parseSpaces(stdout, what, schema) {
  let all;
  try {
    all = JSON.parse(stdout);
  } catch {
    return { ok: false, error: "heelr printed something that isn't JSON" };
  }
  if (all?.schema !== schema || !Array.isArray(all.spaces)) {
    return {
      ok: false,
      error: `this mod reads ${what} schema ${schema}, and heelr printed schema ${all?.schema}`,
    };
  }
  return { ok: true, all };
}

/**
 * Each machine the app shows a space on, once: `null` for this one, first.
 * @param {{ machine: string | null }[]} spaces What the app's `spaces()` gives.
 * @returns {(string | null)[]}
 */
export function machinesOf(spaces) {
  const others = [
    ...new Set(spaces.map((space) => space.machine).filter(Boolean)),
  ];
  return [null, .../** @type {string[]} */ (others)];
}

/**
 * An id or an address as the app names it: with the machine in front of it for another
 * machine, as `wsl/sp1`, and as heelr gives it for this one.
 * @param {string | null} machine
 * @param {string} id
 */
export const onMachine = (machine, id) => (machine ? `${machine}/${id}` : id);

// The colours of what waits, the most urgent first, and then what the icon takes for work.
const URGENCY = ["blocked", "done", "idle"];

/**
 * What the tab bar's button shows, from what each machine's `heelr inbox --all --json`
 * gave. The icon takes the colour of the most urgent thing that waits in any space, then
 * the theme's `working` colour while any Heelr agent works, and is muted otherwise. `label`
 * says the same in words, for a screen reader. `rows` has one row for each space, for the
 * popup: what a click on it shows, and what waits there. `errors` has a short line for each
 * machine whose heelr couldn't answer, which the popup lists under the rows. `answered`
 * names each machine whose heelr did, with `null` for this one, so the popup's Doctor and
 * Help views run on a machine that has one.
 * @param {{ machine: string | null, ok: boolean, all?: AllSpaces, error?: string }[]} answers
 */
export function signalOf(answers) {
  /** @type {ReturnType<typeof spaceRow>[]} */
  const rows = [];
  /** @type {string[]} */
  const errors = [];
  /** @type {(string | null)[]} */
  const answered = [];
  for (const answer of answers) {
    if (!answer.ok || !answer.all) {
      errors.push(failureLine(answer.machine, answer.error));
      continue;
    }
    answered.push(answer.machine);
    for (const space of answer.all.spaces) {
      rows.push(spaceRow(answer.machine, space));
    }
  }
  const waiting = rows.reduce((all, row) => all + row.waiting, 0);
  const working = rows.reduce((all, row) => all + row.working, 0);
  const urgent = URGENCY.find((colour) =>
    rows.some((row) => row.colour === colour),
  );
  const colour = urgent ?? (working > 0 ? "working" : "muted");
  const said = [
    waiting > 0 ? `${waiting} waiting on you` : "nothing waits on you",
    ...(working > 0
      ? [`${working} ${working === 1 ? "agent" : "agents"} working`]
      : []),
    ...errors,
  ];
  return { colour, label: `Heelr: ${said.join(", ")}`, rows, errors, answered };
}

/**
 * What the panel makes of a `heelr` command that ran: its output when it exited 0, and
 * otherwise why it failed. That's what it printed on stderr, or else the last line it
 * printed, as `heelr resume` does when it leaves the space paused, or else its exit code.
 * @param {{ code: number, stdout: string, stderr: string }} result
 * @returns {{ ok: true, stdout: string } | { ok: false, error: string }}
 */
export function ranOf(result) {
  if (result.code === 0) return { ok: true, stdout: result.stdout };
  const lines = result.stdout.trim().split("\n");
  return {
    ok: false,
    error:
      result.stderr.trim() ||
      lines[lines.length - 1] ||
      `heelr exited ${result.code}`,
  };
}

/** The start of a line the CLI prints for something the engineer has to act on. */
export const WARNING = "warning: ";

/**
 * What the panel's foot says once a label item's command has run. For a command that
 * worked, that's the first line it printed, the headline that names the space, because the
 * lines after it lean on it, as `up`'s `started its watcher in terminal t3` does. Each later
 * line that starts with `warning: `, such as `up`'s `the task wasn't sent`, and each
 * indented line straight after it, which says what to do, is in `warnings`, which the foot shows in the theme's `blocked` colour. `more` says how many
 * other lines followed, and `tooltip` holds every line. For a command that failed, `line`
 * is why, which the foot shows in the `blocked` colour.
 * @param {{ ok: true, stdout: string } | { ok: false, error: string }} ran
 * @returns {{ line: string, warnings: string[], more: string | null, tooltip: string, failed: boolean }}
 */
export function resultLine(ran) {
  if (ran.ok !== true) {
    return {
      line: ran.error,
      warnings: [],
      more: null,
      tooltip: "Dismiss",
      failed: true,
    };
  }
  const lines = ran.stdout.split("\n").filter((line) => line.trim() !== "");
  const later = lines.slice(1);
  // An indented line after a warning says what to do about it, as `up`'s `fix:` does.
  /** @type {string[]} */
  const warnings = [];
  let kept = false;
  for (const line of later) {
    kept = line.startsWith(WARNING) || (kept && /^\s/.test(line));
    if (kept) warnings.push(line);
  }
  const rest = later.length - warnings.length;
  return {
    line: lines[0] ?? "",
    warnings,
    more:
      rest === 0
        ? null
        : `${rest} more ${rest === 1 ? "line" : "lines"}, shown on hover`,
    tooltip:
      later.length === 0
        ? "Dismiss"
        : `${lines.join("\n")}\n\nClick to dismiss`,
    failed: false,
  };
}

/**
 * What a label item's result is about: the space, and the demo it runs. The panel drops the
 * result once it shows another, because a demo that ended says nothing of the next.
 * @param {{ space: string, demo?: { at: number } | null }} report
 */
export const about = ({ space, demo }) => `${space}|${demo?.at ?? ""}`;

/**
 * The first line of an error that isn't blank, with each cause that heelr lists under
 * `Caused by:` after it, or `no answer` when no line is. A heelr older than the mod prints
 * clap's whole usage text after the line that says what's wrong, and the popup and the
 * panel show one line.
 * @param {string | null | undefined} error
 */
export function errorLine(error) {
  const lines = (error ?? "")
    .split("\n")
    .map((line) => line.trim())
    .filter(Boolean);
  if (lines.length === 0) {
    return "no answer";
  }
  const causedBy = lines.indexOf("Caused by:");
  const causes =
    causedBy === -1
      ? []
      : lines.slice(causedBy + 1).map((line) => line.replace(/^\d+: /, ""));
  return [lines[0], ...causes].join(": ");
}

/**
 * One short line for a machine whose heelr couldn't answer, for the popup: the machine,
 * and the first line of the error alone.
 * @param {string | null} machine
 * @param {string | undefined} error
 */
function failureLine(machine, error) {
  const where = machine ? ` on ${machine}` : "";
  return `couldn't ask heelr${where}: ${errorLine(error)}`;
}

/**
 * How many lines the popup lists above its divider: a row for each space, and a line for
 * each machine that couldn't answer, so the popup opens tall enough for both.
 * @param {any} signal What the signal shared, or nothing yet.
 */
export function popupLines(signal) {
  return (signal?.rows?.length ?? 0) + (signal?.errors?.length ?? 0);
}

/**
 * The most urgent of an inbox's colours, by `URGENCY`, so a paused space's `paused` item,
 * which comes first, doesn't hide one that's blocked after it. A colour `URGENCY` doesn't
 * rank comes after those it does, and an empty inbox is muted.
 * @param {string[]} colours
 */
function mostUrgent(colours) {
  return (
    URGENCY.find((colour) => colours.includes(colour)) ?? colours[0] ?? "muted"
  );
}

/**
 * One space as the popup lists it: its name, its drover's status, and how many things
 * wait there, in the colour of the most urgent. `commands` show it: the space, then its
 * drover's terminal when it has one.
 * @param {string | null} machine
 * @param {SpaceSummary} space
 */
function spaceRow(machine, space) {
  const id = onMachine(machine, space.space);
  const terminal = space.drover
    ? onMachine(machine, space.drover.address)
    : null;
  const inbox = space.inbox;
  return {
    id,
    name: space.space_name ?? space.space,
    state: space.state,
    drover: space.drover?.status ?? (space.error ? "unknown" : "no drover"),
    error: space.error ?? null,
    waiting: inbox.length,
    working: space.working,
    colour: mostUrgent(inbox.map((item) => colourOf(item.why))),
    commands: [
      { name: "space.select", args: { id } },
      ...(terminal ? [{ name: "agent.focus", args: { terminal } }] : []),
    ],
  };
}

// Space Station: the dialog of every space's drover. The signal asks while it's open, works
// out here what it shows, and shares that. The `heelr-menu` mod draws it, as it does the popup.

/** The shared value that holds what Space Station shows, from `stationOf`. */
export const STATION_KEY = "heelr-station";

/** The shared value that holds the open dialog's overlay id. The `heelr-menu` mod clears it when it closes. */
export const STATION_OPEN_KEY = "heelr-station-open";

/** How many waiting things, and how many runs, a space's row shows before it counts the rest. */
export const SHOWN_IN_ROW = 3;

/** The longest text a row holds, in characters. The row cuts it to fit, and a hover shows this much. */
export const LONGEST_TEXT = 300;

// Whose move a space is, in the order the rows take.
const MOVES = ["waiting", "blocked", "working", "quiet"];

// The colour of a run's review when nothing in it waits on the engineer, by `review_news`.
// Any other kind says nothing more than the inbox does.
/** @type {Record<string, string>} */
const REVIEWS = {
  reviewing: "working",
  approved: "done",
  "changes-requested": "working",
  "work-sent": "working",
};

/** What someone wrote, as one line of `LONGEST_TEXT` at most. @param {string} text */
function oneLine(text) {
  const line = [...text.replace(/\s+/g, " ").trim()];
  return line.length > LONGEST_TEXT
    ? `${line.slice(0, LONGEST_TEXT - 1).join("")}…`
    : line.join("");
}

const isStuck = (/** @type {Terminal} */ { status }) =>
  status === "blocked" || status === "error";

/**
 * What the station holds for each machine: its newest answer, or for one whose heelr couldn't
 * answer, the error with the last answer it gave.
 * @param {StationAnswer[]} held
 * @param {StationAnswer[]} fresh
 * @returns {StationAnswer[]}
 *
 * @typedef {{ machine: string | null, ok: boolean, at?: number, all?: AllStatus, error?: string }} StationAnswer
 *   `at` is when `all` was given.
 */
export function heldAnswers(held, fresh) {
  return fresh.map((answer) => {
    if (answer.ok) return answer;
    const last = held.find(({ machine }) => machine === answer.machine);
    return { ...answer, all: last?.all, at: last?.at };
  });
}

/**
 * What the app's `terminals()` can tell has changed in any space, as `terminalsKey` gives it
 * for one, so Space Station asks again when the panel does.
 * @param {Record<string, any>[]} terminals
 * @param {{ id: string, machine: string | null }[]} spaces
 */
export const stationKey = (terminals, spaces) =>
  spaces.map((space) => terminalsKey(terminals, space)).join();

/**
 * Everything Space Station shows, from what each machine's `heelr status --all --json` gave:
 * the counts, a row for each space in the order of whose move it is, and a line for each
 * machine whose heelr couldn't answer. `said` is the line it shows with no space to show.
 * @param {StationAnswer[]} answers
 * @param {number} now
 * @param {string[]} open The ids of the spaces the app has open, as it names them.
 */
export function stationOf(answers, now, open) {
  const rows = answers.flatMap(({ machine, all }) =>
    (all?.spaces ?? []).map((report) => stationRow(machine, report, now, open)),
  );
  // `sort` is stable, so spaces that tie keep heelr's order from one refresh to the next.
  rows.sort(
    (a, b) =>
      MOVES.indexOf(a.move) - MOVES.indexOf(b.move) ||
      (a.since ?? Infinity) - (b.since ?? Infinity) ||
      0,
  );
  const errors = answers
    .filter((answer) => !answer.ok)
    .map(({ machine, error, at }) => {
      const failed = failureLine(machine, error);
      if (at === undefined) return failed;
      const old = age(at, now);
      return `${failed}. What it shows is ${old === "now" ? "under 1 min" : old} old`;
    });
  const sum = (/** @type {(row: typeof rows[number]) => number} */ of) =>
    rows.reduce((all, row) => all + of(row), 0);
  const oldest = Math.min(...rows.map((row) => row.since ?? Infinity));
  /** @type {(id: string, label: string, count: number, colour: string) => { id: string, label: string, value: string, colour: string }} */
  const count = (id, label, count, colour) => ({
    id,
    label,
    value: String(count),
    colour: count > 0 ? colour : "dim",
  });
  return {
    counts: [
      count(
        "waiting",
        "In your inbox",
        sum((row) => row.waiting),
        "foreground",
      ),
      count(
        "blocked",
        "Agents blocked",
        sum((row) => row.blocked),
        "blocked",
      ),
      count(
        "working",
        "Agents working",
        sum((row) => row.working),
        "working",
      ),
      count(
        "runs",
        "Runs in hand",
        sum((row) => row.runCount),
        "foreground",
      ),
      {
        id: "longest",
        label: "Longest wait",
        value: oldest === Infinity ? "None" : age(oldest, now),
        colour: oldest === Infinity ? "dim" : "foreground",
      },
    ],
    rows,
    errors,
    said:
      rows.length === 0 && errors.length === 0
        ? "No space has a drover, a herd, or anything in its inbox"
        : null,
  };
}

/**
 * One space's row. `since` is when the oldest thing in its inbox started to wait, or null when
 * no item says. docs/dock.md says whose move each space is, under Space Station.
 * @param {string | null} machine
 * @param {StatusReport} report
 * @param {number} now
 * @param {string[]} open
 */
function stationRow(machine, report, now, open) {
  const id = onMachine(machine, report.space);
  const name = oneLine(report.space_name ?? "") || report.space;
  const agents = report.terminals.filter(
    ({ role }) => role !== null && role !== "watch",
  );
  const blocked = agents.filter(isStuck).length;
  const working = agents.filter(({ status }) => status === "working").length;
  const waits = inboxRows(report, now, report.space);
  const { count, runs } = runsOf(report);
  const times = report.inbox.flatMap(({ since }) => since ?? []);
  const isOpen = open.includes(id);
  return {
    id,
    name,
    machine,
    move:
      waits.length > 0
        ? "waiting"
        : blocked > 0 || report.error
          ? "blocked"
          : working > 0
            ? "working"
            : "quiet",
    since: times.length > 0 ? Math.min(...times) : null,
    error: report.error ? oneLine(report.error) : null,
    drover: droverOf(report),
    waiting: waits.length,
    blocked,
    working,
    waits: waits
      .slice(0, SHOWN_IN_ROW)
      .map(({ key, label, colour, who, age, detail }, at) => ({
        key,
        label,
        colour,
        who,
        age,
        detail: oneLine(detail),
        // By the item's own run, because `who` is a role for an item with none.
        progress: progressOf(report, report.inbox[at].run),
      })),
    moreWaits: moreOf(waits.length, "thing waits", "things wait"),
    runCount: count,
    runs: runs.slice(0, SHOWN_IN_ROW),
    moreRuns: moreOf(runs.length, "run", "runs"),
    // The app can't show a space it has closed, so its row takes no click.
    command: isOpen ? { name: "space.select", args: { id } } : null,
    tooltip: isOpen ? `Open ${name}` : `${name} isn't open in Herdr`,
  };
}

/**
 * The line that counts what a row leaves out, or null when it shows everything.
 * @param {number} count
 * @param {string} one
 * @param {string} many
 */
function moreOf(count, one, many) {
  const more = count - SHOWN_IN_ROW;
  return more > 0 ? `${more} more ${more === 1 ? one : many}` : null;
}

/** What the worker of `run` last reported, or empty. @param {StatusReport} report @param {string | null} run */
function progressOf(report, run) {
  if (run === null) return "";
  const seat = report.terminals.find((terminal) => terminal.run === run);
  return oneLine(progressLine(seat?.progress ?? null) ?? "");
}

/**
 * A space's drover: its status, as the popup says it, and what it last said, unless an item
 * the row shows has the same message, which is what the drover waits on.
 * @param {StatusReport} report
 */
function droverOf(report) {
  const drover = report.terminals.find(({ role }) => role === "drover");
  const message = drover ? messageOf(drover) : "";
  const shown = report.inbox
    .slice(0, SHOWN_IN_ROW)
    .some(
      ({ why, role, detail }) =>
        why === "needs-you" && role === "drover" && detail?.includes(message),
    );
  const said = shown ? "" : oneLine(message);
  if (report.error) return { status: "unknown", colour: "dim", said };
  if (report.state === "paused")
    return { status: "paused", colour: "idle", said };
  if (!drover) {
    const herd = report.inbox.some(({ why }) => why === "no-drover");
    return { status: "no drover", colour: herd ? "blocked" : "dim", said };
  }
  const status = drover.status ?? "no status";
  return { status, colour: statusColour(status), said };
}

/**
 * A space's runs: how many are in hand, which is each with a live worker or in the inbox, and
 * those the inbox doesn't show, with how the review of each stands.
 * @param {StatusReport} report
 */
function runsOf(report) {
  const waiting = new Set(report.inbox.flatMap(({ run }) => run ?? []));
  const seats = new Map(
    report.terminals.flatMap((seat) => (seat.run ? [[seat.run, seat]] : [])),
  );
  const runs = [...seats]
    .filter(([name]) => !waiting.has(name))
    .map(([name, seat]) => {
      const news = seat.review_news;
      const review = REVIEWS[news?.kind ?? ""];
      return {
        name,
        done: seat.progress?.done ?? null,
        text: oneLine(messageOf(seat)),
        state:
          news && review
            ? { label: labelOf(news, news.kind), colour: review }
            : null,
      };
    });
  return { count: waiting.size + runs.length, runs };
}

/**
 * What the signal does about the popup, from where the pointer is: `open` once it has
 * rested on the button for `OPEN_AFTER`, `close` once it has been off both the button and
 * the popup for `CLOSE_AFTER`, and `null` while it waits. `since` is when the pointer last
 * came onto the button or left both. A popup that Esc or a click closed while the pointer
 * was on the button stays shut until the pointer leaves it: `was` says the popup was open
 * at the last step, and `held` that it's being kept shut. The caller keeps `since` and
 * `held` for the next step, and steps again after `wait`.
 * @param {{ button: boolean, menu: boolean, open: boolean, was: boolean, held: boolean, since: number | null }} state
 * @param {number} now
 * @returns {{ act: "open" | "close" | null, since: number | null, wait: number | null, held: boolean }}
 */
export function menuStep({ button, menu, open, was, held, since }, now) {
  const kept = button && (held || (was && !open));
  const over = (button && !kept) || menu;
  // The pointer is where the popup should be: on it while open, off both while shut.
  if (over === open) return { act: null, since: null, wait: null, held: kept };
  const from = since ?? now;
  const after = open ? CLOSE_AFTER : OPEN_AFTER;
  if (now - from >= after)
    return {
      act: open ? "close" : "open",
      since: null,
      wait: null,
      held: kept,
    };
  return { act: null, since: from, wait: after - (now - from), held: kept };
}

/** The height of one of the popup's rows, and of its divider, in px. */
export const MENU_ROW = 30;

// The popup's width, and the gap between the button and the popup, in pixels.
const POPUP_WIDTH = 320;
const POPUP_GAP = 4;

/**
 * Where the popup opens, under the tab bar's Heelr button, from the bounds the button
 * shares as `ANCHOR_KEY`: its right edge under the button's, and its left edge no nearer
 * the window's than the gap. `null` while the button hasn't shared its bounds, so the
 * popup waits for them and never opens at the pointer, which can have left the button by
 * the time the signal opens it.
 * @param {any} anchor The button's bounds in the window: `x`, `y`, `width`, and `height`.
 * @returns {{ x: number, y: number } | null}
 */
export function popupAt(anchor) {
  const sides = ["x", "y", "width", "height"];
  if (!anchor || !sides.every((side) => Number.isFinite(anchor[side])))
    return null;
  return {
    x: Math.max(POPUP_GAP, Math.round(anchor.x + anchor.width - POPUP_WIDTH)),
    y: Math.round(anchor.y + anchor.height + POPUP_GAP),
  };
}

/**
 * The overlay Heelr opens for `view`, as the app's `openOverlay` takes it. The popup opens
 * at `at`, which `popupAt` gives. Each dialog's overlay is the whole window, and the mod
 * draws the dialog's box in it, because the app has no maximum width. The Down dialog is
 * modal, as `Heelr Clean up` is, because it ends something, and each dialog with a form is
 * because a click beside one would lose what was typed or picked.
 * @param {"menu" | "station" | "space" | "pull" | "demo" | "doctor" | "help" | "down"} view
 * @param {Record<string, unknown>} [props] What the view reads beside its name.
 * @param {number} [rows] For the popup, how many lines it lists above its divider.
 * @param {{ x: number, y: number } | null} [at] For the popup, where it opens.
 * @returns {{ mod: string, props: Record<string, unknown>, kind: "popup" | "dialog", width: number, height?: number, modal?: boolean, frame?: "none", at?: { x: number, y: number } }}
 */
export function overlay(view, props = {}, rows = 0, at = null) {
  const spec = { mod: "heelr-menu", props: { view, ...props } };
  if (view === "menu") {
    // A row for each space, or one that says there's none, then the divider, Space Station,
    // New Space, Review a pull request, Run Demo, Doctor, and Help.
    const height = (Math.max(rows, 1) + 7) * MENU_ROW + 12;
    const popup = { ...spec, kind: /** @type {const} */ ("popup") };
    return { ...popup, width: POPUP_WIDTH, height, ...(at ? { at } : {}) };
  }
  const modal = ["down", "space", "pull", "demo"].includes(view);
  return { ...spec, kind: "dialog", width: 1, height: 1, modal, frame: "none" };
}

/**
 * The items of the menu the panel's label opens, for the shown space's state. Each has
 * an id for its element, the words it shows, which name the product and the command, its
 * tooltip, which names the space, and what it does: a `heelr` command to run, or the Down
 * dialog to open. `Heelr Up` waits longer, because `heelr up` holds the space's lock until
 * the drover has started. The panel runs `heelr` in the home folder, so `Heelr Up` names
 * the folder the drover starts in: `folder`, where the space's new terminals start. An
 * empty one is the home folder, where `heelr up` starts it anyway.
 * @param {{ state?: string | null, terminals: { role?: string | null }[] } | null} report
 * @param {string} space The space's name, as the app shows it.
 * @param {string} [folder] The space's folder, as the app gives it, on the space's machine.
 */
export function labelItems(report, space, folder = "") {
  const down = {
    id: "down",
    label: "Heelr Down",
    tooltip: `End ${space}'s watcher`,
    act: "down",
    args: [],
  };
  const drover = report?.terminals.some(
    (terminal) => terminal.role === "drover",
  );
  if (report?.state === "paused") {
    const resume = {
      id: "resume",
      label: "Heelr Resume",
      tooltip: `Resume every Heelr agent in ${space}`,
      act: "run",
      args: ["resume"],
    };
    // A paused space stays paused after `heelr down`, and `heelr status` lists a watcher
    // only while it runs, so with none there's no watcher for `Heelr Down` to end.
    const watching = report.terminals.some(
      (terminal) => terminal.role === "watch",
    );
    return watching ? [resume, down] : [resume];
  }
  if (report?.state === "up" && drover) {
    return [
      {
        id: "pause",
        label: "Heelr Pause",
        tooltip: `Pause every Heelr agent in ${space}`,
        act: "run",
        args: ["pause"],
      },
      down,
    ];
  }
  return [
    {
      id: "up",
      label: "Heelr Up",
      tooltip: `Start ${space}'s drover and watcher`,
      act: "run",
      args: ["up", ...(folder ? ["--folder", folder] : [])],
    },
  ];
}

/**
 * The word the panel's label draws between the mark and the space's name. Empty draws
 * none. The engineer took `Heelr` out on 2026-12-20 to try the label without it, and
 * `"Heelr"` here puts it back.
 */
export const LABEL_WORD = "";

/** What the panel shows for a space whose name is empty, which Herdr doesn't give one. */
export const UNNAMED = "Unnamed space";

/**
 * The space's name, as the panel's label and the tooltips of its menu show it. Herdr
 * names a space nobody named after its first terminal's repository or folder, so only an
 * empty name, or one of spaces alone, needs `UNNAMED`.
 * @param {{ name: string }} space
 */
export function spaceName(space) {
  return space.name.trim() === "" ? UNNAMED : space.name;
}

/**
 * What the panel's label says after the mark: the space's name, with the machine it's on
 * when that isn't this one.
 * @param {{ name: string, machine: string | null } | undefined} space
 */
export function spaceTitle(space) {
  if (!space) return "No space";
  const name = spaceName(space);
  return space.machine ? `${name} on ${space.machine}` : name;
}

/**
 * What a screen reader announces for the panel's label. It names the space in full,
 * because the label cuts a long name to fit.
 * @param {{ name: string, machine: string | null } | undefined} space
 */
export function labelAnnounced(space) {
  return space
    ? `Heelr in ${spaceTitle(space)}: start, pause, resume, or end this space`
    : "Heelr: no space is shown";
}

/**
 * How long the last `heelr status` took, as the panel's foot says it. Empty until the
 * first call has answered.
 * @param {number | null} elapsed In ms.
 */
export function statusTiming(elapsed) {
  return elapsed === null ? "" : `Status in ${elapsed} ms`;
}

/** How long a `heelr` command the label's menu runs may take, in ms, by its first word. */
export function timeoutOf(/** @type {string[]} */ args) {
  return args[0] === "up" ? 120000 : 10000;
}

/**
 * The keys this mod handles, as the help dialog lists them: each key, and what it does.
 * The panel handles none. `heelr-menu`'s `logic.js` holds a copy, and a test compares them.
 * @type {[string, string][]}
 */
export const KEYS = [];
