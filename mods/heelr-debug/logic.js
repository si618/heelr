// Everything the debug dialog decides. This file imports nothing from the app, so
// `node --test` runs it. main.js only turns what these functions return into elements.

// The types of what `heelr state --json` and `heelr status --json` print, which `just types`
// writes from the CLI's own. They're read by `just typecheck` alone: the installed mod has
// no such file.
/** @typedef {import("../types/heelr").SpaceState} SpaceState */
/** @typedef {import("../types/heelr").StatusReport} StatusReport */
/** @typedef {import("../types/heelr").Seat} Seat */
/** @typedef {import("../types/heelr").RunState} RunState */
/** @typedef {{ label: string, value: string }} Line */
/** @typedef {{ id: string, title: string, lines: Line[] }} Group */
/** @typedef {import("../types/heelr").StateFiles} StateFiles */
/** @typedef {import("../types/heelr").StateEntry} StateEntry */
/** @typedef {import("../types/heelr").StateFile} StateFile */
/** @typedef {import("../types/heelr").StateSearch} StateSearch */
/** @typedef {import("../types/heelr").StateFound} StateFound */

/** The version of `heelr state --json` this mod reads. */
export const SCHEMA = 1;

/** The version of `heelr status --json` this mod reads. */
export const STATUS_SCHEMA = 1;

/** How many of the things the watcher wrote the `Logs` section draws, the newest first. */
export const LOG_DRAWN = 40;

/** How many lines the section draws of one thing the watcher wrote. */
export const LOG_LINES = 8;

/**
 * The dialog's sections, in the order it lists them, each on a line of its own with its
 * icon. The dialog opens on the first, `Overview`, which shows what `heelr state` makes of the state folder, and `State` its
 * files as they are, with their tree under it in the list. The ids are older than the
 * titles: `state` is `Overview`, and `raw` is `State`.
 */
export const SECTIONS = [
  { id: "state", title: "Overview", icon: "mods/heelr-debug/state.svg" },
  { id: "raw", title: "State", icon: "mods/heelr-debug/raw.svg" },
  { id: "news", title: "News", icon: "mods/heelr-debug/news.svg" },
  { id: "logs", title: "Logs", icon: "mods/heelr-debug/logs.svg" },
];

/**
 * What the list draws, in order: each section's row, and the state folder's tree straight
 * under `State`, whose files it holds.
 * @returns {({ section: typeof SECTIONS[number] } | { tree: true })[]}
 */
export function listRows() {
  return SECTIONS.flatMap((section) =>
    section.id === "raw" ? [{ section }, { tree: true }] : [{ section }],
  );
}

/** How wide the list of sections can be dragged, and how wide it is until it is. */
export const LIST_WIDTH = { least: 140, most: 360, first: 190 };

/** The key the app's storage keeps the list's width under. */
export const WIDTH_KEY = "list-width";

/**
 * @param {number} width
 */
const inBounds = (width) =>
  Math.round(Math.min(LIST_WIDTH.most, Math.max(LIST_WIDTH.least, width)));

/**
 * The list's width as the app's storage keeps it, or the first width for none, and for
 * what isn't a number.
 * @param {string | null} stored
 */
export function listWidth(stored) {
  const width = Number.parseFloat(stored ?? "");
  return Number.isFinite(width) ? inBounds(width) : LIST_WIDTH.first;
}

/** The key the app's storage keeps under whether a file's long lines wrap. */
export const WRAP_KEY = "wrap";

/**
 * Whether a file's long lines wrap, as the app's storage keeps it. They wrap unless the
 * engineer turned it off.
 * @param {string | null} stored
 */
export function wrapStored(stored) {
  return stored !== "off";
}

/**
 * What the app's storage keeps for whether lines wrap.
 * @param {boolean} wrap
 */
export function wrapKept(wrap) {
  return wrap ? "on" : "off";
}

/**
 * Whether a file of `kind` is drawn a line at a time, so the wrap control acts on it. A
 * Markdown file, a log's records, and a rendered page always wrap. A page's source is
 * drawn a line at a time.
 * @param {string} kind
 * @param {boolean} source Whether the engineer asked for a page's source.
 */
export function wrapActs(kind, source) {
  return kind === "json" || kind === "text" || (kind === "html" && source);
}

/**
 * Whether the dialog draws a file of `kind` as a rendered page: an HTML file, unless the
 * engineer asked for its source.
 * @param {string} kind
 * @param {boolean} source
 */
export function pageShown(kind, source) {
  return kind === "html" && !source;
}

/**
 * Whether the source control shows for a file of `kind`: only a page has a source to show.
 * @param {string} kind
 */
export function sourceActs(kind) {
  return kind === "html";
}

/**
 * Whether a file opens on its source: when a search match opened it at a line, so the
 * dialog can scroll to the line. A page drawn rendered has no lines to scroll to.
 * @param {{ line?: number | null } | null | undefined} match
 */
export function sourceOnOpen(match) {
  return typeof match?.line === "number";
}

/**
 * The control left of `Wrap lines` that shows a page's source or the page: its tick, and
 * what a click does, for its tooltip.
 * @param {boolean} source
 */
export function sourceControl(source) {
  return {
    label: "Show source",
    ticked: source,
    tooltip: source
      ? "Shows the page's HTML. Click to show the page rendered"
      : "Shows the page rendered, without its styles or scripts. Click to show its HTML",
  };
}

/**
 * The control beside `Copy` that turns wrapping off and on: its tick, and what a click
 * does, for its tooltip.
 * @param {boolean} wrap
 */
export function wrapControl(wrap) {
  return {
    label: "Wrap lines",
    ticked: wrap,
    tooltip: wrap
      ? "Lines wrap. Click to draw each on one line, and scroll sideways to read a long one"
      : "Lines don't wrap. Click to wrap each long line",
  };
}

/**
 * The list's width while the divider is dragged: the width the drag started at, moved as
 * far as the pointer has, between the least and the most. The pointer's positions are
 * window pixels, so they're divided by the app's zoom.
 * @param {number} start
 * @param {number} from Where the pointer was when the drag started.
 * @param {number} to Where it is now.
 * @param {number} zoom
 */
export function dragWidth(start, from, to, zoom) {
  return inBounds(start + (to - from) / zoom);
}

/**
 * The section the dialog shows: the one the engineer picked, or the first until they pick
 * one.
 * @param {string | null} picked
 */
export function current(picked) {
  return SECTIONS.find((section) => section.id === picked) ?? SECTIONS[0];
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
 * The arguments that have heelr print what the dialog shows for `space`: its status, for
 * the news and the log, and its state.
 * @param {string} space The space's id as the app gives it.
 */
export function askArgs(space) {
  return {
    status: ["status", "--json", "--space", space],
    state: ["state", "--json", "--space", space],
  };
}

/**
 * The arguments that have heelr find `text` in the state folder of `space`.
 * @param {string} space The space's id as the app gives it.
 * @param {string} text
 */
export function searchArgs(space, text) {
  return ["state", "--search", text, "--json", "--space", space];
}

/**
 * The arguments that have heelr list the files in the state folder of `space`, or print
 * the one at `path` in it.
 * @param {string} space The space's id as the app gives it.
 * @param {string | null} path A file's path as `heelr state --files` gives it.
 */
export function rawArgs(space, path) {
  return path === null
    ? ["state", "--files", "--json", "--space", space]
    : ["state", "--file", path, "--json", "--space", space];
}

/**
 * Reads JSON that carries a schema number, and checks the number.
 * @param {string} stdout
 * @param {string} what What printed it, as an error names it: `status`, or `state`.
 * @param {number} schema The schema this mod reads.
 * @returns {{ ok: true, value: any } | { ok: false, error: string }}
 */
function parseSchema(stdout, what, schema) {
  let value;
  try {
    value = JSON.parse(stdout);
  } catch {
    return { ok: false, error: "heelr printed something that isn't JSON" };
  }
  if (value?.schema !== schema) {
    return {
      ok: false,
      error: `this mod reads ${what} schema ${schema}, and heelr printed schema ${value?.schema}`,
    };
  }
  return { ok: true, value };
}

/**
 * Reads the output of `heelr status --json`.
 * @param {string} stdout
 * @returns {{ ok: true, report: StatusReport } | { ok: false, error: string }}
 */
export function parseReport(stdout) {
  const parsed = parseSchema(stdout, "status", STATUS_SCHEMA);
  return parsed.ok ? { ok: true, report: parsed.value } : parsed;
}

/**
 * Reads the output of `heelr state --json`.
 * @param {string} stdout
 * @returns {{ ok: true, state: SpaceState } | { ok: false, error: string }}
 */
export function parseState(stdout) {
  const parsed = parseSchema(stdout, "state", SCHEMA);
  return parsed.ok ? { ok: true, state: parsed.value } : parsed;
}

/**
 * Reads the output of `heelr state --files --json`.
 * @param {string} stdout
 * @returns {{ ok: true, files: StateFiles } | { ok: false, error: string }}
 */
export function parseFiles(stdout) {
  const parsed = parseSchema(stdout, "state", SCHEMA);
  return parsed.ok ? { ok: true, files: parsed.value } : parsed;
}

/**
 * Reads the output of `heelr state --file <path> --json`.
 * @param {string} stdout
 * @returns {{ ok: true, file: StateFile } | { ok: false, error: string }}
 */
export function parseFile(stdout) {
  const parsed = parseSchema(stdout, "state", SCHEMA);
  return parsed.ok ? { ok: true, file: parsed.value } : parsed;
}

/**
 * Reads the output of `heelr state --search <text> --json`.
 * @param {string} stdout
 * @returns {{ ok: true, found: StateSearch } | { ok: false, error: string }}
 */
export function parseSearch(stdout) {
  const parsed = parseSchema(stdout, "state", SCHEMA);
  if (!parsed.ok) return parsed;
  if (!Array.isArray(parsed.value.matches))
    return { ok: false, error: "the search has no list of matches" };
  return { ok: true, found: parsed.value };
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

// The theme colour for each kind of news, as the panel colours it. heelr gives the words
// for each, so this mod keeps no copy of them.
/** @type {Record<string, string>} */
const COLOURS = {
  "needs-you": "blocked",
  failed: "blocked",
  "turn-ended": "idle",
  ready: "done",
  "working-again": "working",
  reviewing: "working",
  "review-stopped": "blocked",
  "confirmed-late": "blocked",
  unsettled: "blocked",
  approved: "done",
  "changes-requested": "working",
  "work-sent": "working",
  done: "done",
};

/**
 * The news `heelr status` carries, as rows, the newest first. `live` says whether the
 * terminal the news names is still there, so a click can show it. `note` stands in for the
 * rows when there's no news, and for a CLI too old to say.
 * @param {StatusReport} report
 * @param {number} now
 */
export function newsSection(report, now) {
  const live = new Set(report.terminals.map((terminal) => terminal.address));
  const rows = (report.news ?? []).map((item) => ({
    address: item.address,
    live: live.has(item.address),
    label:
      typeof item.label === "string" && item.label !== ""
        ? item.label
        : String(item.kind),
    colour: COLOURS[item.kind] ?? "dim",
    who: item.run ?? "",
    age: age(item.at, now),
    detail: item.detail ?? "",
  }));
  return { rows, note: rows.length === 0 ? "No recent news" : "" };
}

/**
 * The app command that shows a terminal, for a click on a news row whose terminal is live,
 * as the panel's news row did. A terminal with a pane takes the focus. One without, such as
 * a worker whose tab was closed, opens as a peek. heelr gives an address as its own machine
 * knows it, `t7`. The app puts the machine in front of a terminal on another one, `wsl/t7`,
 * and finds no terminal without it.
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

// The advance of `t` and of `m`, the widest letter or digit an address holds, in ems of
// Geist, the app's interface font, as the panel's `addressWidth` has them.
const ADDRESS_T = 0.392;
const ADDRESS_WIDEST = 0.877;

/**
 * How wide an address's column is, in pixels, at a text size, as the panel works it out:
 * wide enough for `tmmm` in Geist. A longer address is cut at the column's edge and doesn't
 * wrap.
 * @param {number} size The text size the column is drawn at.
 */
export function addressWidth(size) {
  return Math.ceil(size * (ADDRESS_T + 3 * ADDRESS_WIDEST));
}

/**
 * How long ago `since` was, in words: "just now", or "5 min ago".
 * @param {number} since
 * @param {number} now
 */
const ago = (since, now) => {
  const how = age(since, now);
  return how === "now" ? "just now" : `${how} ago`;
};

/**
 * The line that heads the Logs section: the watcher's terminal, whether it's live, and
 * how long since it started, or since it was last seen when it isn't live. heelr finds
 * both times in the watcher's log. `null` before heelr's first state.
 * @param {SpaceState | null} state
 * @param {number} now
 */
export function watcherHead(state, now) {
  if (!state) return null;
  const seen = state.watching ?? { started: null, last: null };
  const seat = state.watcher;
  if (seat?.live)
    return {
      address: seat.address ?? "",
      live: true,
      label: "Watcher live",
      since:
        typeof seen.started === "number"
          ? `started ${ago(seen.started, now)}`
          : "its start isn't in its log",
    };
  return {
    address: "",
    live: false,
    label: "No watcher is live",
    since:
      typeof seen.last === "number"
        ? `last seen ${ago(seen.last, now)}`
        : "it has written nothing in this space",
  };
}

/**
 * What `heelr status` said about the space's watcher: that the dialog's poll started one,
 * or why it couldn't, with `failed` set. `null` when it started none, and for a CLI too old
 * to say. The panel says the same of its own poll.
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
 * What the space's watcher wrote to its terminal, the newest first, as heelr gives it. Each
 * row has how long ago it was written and its text as lines, because what a clean-up
 * removed takes several. `note` stands in for the rows of a space whose watcher wrote
 * nothing, and for a CLI too old to say.
 * @param {StatusReport} report
 * @param {number} now
 */
export function logSection(report, now) {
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
    rows,
    note: rows.length === 0 ? "The watcher has written nothing" : "",
  };
}

const NONE = "none";

/**
 * A value as a line shows it, or `none` for no value.
 * @param {string | number | null | undefined} value
 */
const shown = (value) =>
  value === null || value === undefined || value === "" ? NONE : String(value);

/**
 * A commit, cut to the seven characters git shows.
 * @param {string | null | undefined} commit
 */
const short = (commit) => (commit ? commit.slice(0, 7) : NONE);

/**
 * A terminal in one line: its address, and what it reports now, or `gone` when `hc` no
 * longer lists it.
 * @param {Seat | null | undefined} seat
 */
export function seatLine(seat) {
  if (!seat) return NONE;
  const address = seat.address ?? "no address";
  if (!seat.live) return `${address}, gone`;
  return `${address}, ${seat.status ?? "live"}`;
}

/**
 * A terminal's lines: where it is and what it reports, the agent in it, its session, and
 * its folder.
 * @param {Seat | null | undefined} seat
 * @returns {Line[]}
 */
function seatLines(seat) {
  if (!seat) return [{ label: "Terminal", value: NONE }];
  return [
    { label: "Terminal", value: seatLine(seat) },
    { label: "Agent", value: shown(seat.agent) },
    { label: "Session", value: shown(seat.session) },
    { label: "Folder", value: shown(seat.folder) },
  ];
}

/**
 * A run's status in one line: what its worker last reported, with the figure, and
 * whether it's delivered or over.
 * @param {RunState} run
 * @param {number} now
 */
export function runStatus(run, now) {
  const parts = [];
  if (run.done !== null) parts.push(`done ${age(run.done, now)} ago`);
  else if (run.progress?.ready) parts.push("delivered");
  const progress = run.progress;
  if (progress) {
    const figure =
      typeof progress.done === "number" ? `${progress.done}% ` : "";
    parts.push(`${figure}${progress.text}`.trim());
  }
  return parts.filter(Boolean).join(": ") || NONE;
}

/**
 * A run's review rounds in one line: how many, and the latest with its age and commits.
 * @param {RunState} run
 * @param {number} now
 */
export function reviewLine(run, now) {
  const rounds = run.review?.rounds ?? [];
  const last = rounds.at(-1);
  if (!last) return NONE;
  const count = `${rounds.length} ${rounds.length === 1 ? "round" : "rounds"}`;
  return `${count}, the latest ${age(last.at, now)} ago, ${short(last.base)} to ${short(last.snapshot)}`;
}

/**
 * The State section: the space's state, grouped by what it's about. The space, its drover
 * and watcher, each run, the other terminals, the inbox, and cleaning up. The inbox and
 * what `heelr clean` would list come from the status, so they read as the panel's do.
 * @param {SpaceState} state
 * @param {StatusReport | null} report
 * @param {number} now
 * @returns {Group[]}
 */
export function stateGroups(state, report, now) {
  const space = state.space;
  /** @type {Group[]} */
  const groups = [
    {
      id: "space",
      title: "Space",
      lines: [
        { label: "Id", value: space.id },
        { label: "Name", value: shown(space.name) },
        { label: "Folder", value: shown(space.folder) },
        { label: "State", value: space.state },
        { label: "Playbook", value: shown(space.playbook) },
        { label: "About", value: shown(space.description) },
        { label: "Reviewers", value: shown(space.reviewers.join(", ")) },
        ...(space.demo ? [{ label: "Demo", value: space.demo }] : []),
      ],
    },
    { id: "drover", title: "Drover", lines: seatLines(state.drover) },
    { id: "watcher", title: "Watcher", lines: seatLines(state.watcher) },
  ];
  for (const run of state.runs) {
    const worktree = run.worktree;
    groups.push({
      id: `run-${run.name}`,
      title: `Run ${run.name}`,
      lines: [
        { label: "Terminal", value: seatLine(run.terminal) },
        { label: "Session", value: shown(run.terminal?.session) },
        {
          label: "Worktree",
          value: worktree
            ? `${worktree.folder} on ${worktree.branch}, from ${short(worktree.commit)}`
            : NONE,
        },
        { label: "Folder", value: shown(run.folder) },
        { label: "Status", value: runStatus(run, now) },
        { label: "Brief", value: shown(run.brief) },
        { label: "Review", value: reviewLine(run, now) },
      ],
    });
  }
  if (state.runs.length === 0) {
    groups.push({
      id: "runs",
      title: "Runs",
      lines: [{ label: "Runs", value: NONE }],
    });
  }
  if (state.others.length > 0) {
    groups.push({
      id: "others",
      title: "Other terminals",
      lines: state.others.map((seat) => ({
        label: shown(seat.reviewer_title ?? seat.role),
        value: seatLine(seat),
      })),
    });
  }
  const inbox = report?.inbox ?? [];
  groups.push({
    id: "inbox",
    title: "Inbox",
    lines:
      inbox.length === 0
        ? [{ label: "Waiting", value: report ? NONE : "heelr didn't say" }]
        : inbox.map((item) => ({
            label: item.label,
            value: [item.run ?? item.role, item.address, item.detail]
              .filter(Boolean)
              .join(", "),
          })),
  });
  groups.push({
    id: "cleaning",
    title: "Cleaning up",
    lines: [
      { label: "clean.auto", value: state.cleaning.auto ? "on" : "off" },
      {
        label: "To clean up",
        value:
          typeof report?.leftovers === "number"
            ? String(report.leftovers)
            : "heelr didn't say",
      },
      { label: "Briefs kept", value: shown(state.cleaning.briefs.join(", ")) },
    ],
  });
  return groups;
}

/**
 * The dialog's share of the window's width. The app sizes the width itself, from `width` in
 * `mod.json`, which a mod can't import, so this is a copy of it that a test compares.
 */
export const WIDTH_SHARE = 0.8;

/** The most of the window's height the dialog takes. */
export const HEIGHT_SHARE = 0.8;

/** The dialog's tallest shape, as its width over its height. */
export const TALLEST_SHAPE = 4 / 3;

/**
 * The height, in the app's own pixels, that the shape alone never takes the dialog under.
 * It's room for the list's sections and the first files under `State` without a scroll.
 */
export const HEIGHT_FLOOR = 480;

/** The window's width under which the dialog is compact, in the app's own pixels. */
export const COMPACT_UNDER = 700;

/**
 * The dialog's size in a window, in the app's own pixels, and whether it's compact:
 * drawn with a narrower list, whatever width the engineer dragged it to, and less padding,
 * which leaves the room to the output.
 * @param {{ width: number, height: number } | undefined} window The window's size, before
 *   the zoom. `herdr-app check` has none, so it gets a common one.
 * @param {number} zoom
 */
export function dialogSize(window = { width: 1280, height: 800 }, zoom) {
  const width = (window.width * WIDTH_SHARE) / zoom;
  const height = Math.min(
    (window.height * HEIGHT_SHARE) / zoom,
    Math.max(HEIGHT_FLOOR, width / TALLEST_SHAPE),
  );
  return { width, height, compact: window.width / zoom < COMPACT_UNDER };
}

/**
 * The state folder's tree as the rows under `State` in the dialog's list: each entry with
 * its depth, and what an open folder holds under it. heelr gives folders first, then
 * files, each by name, and the rows keep that order.
 * @param {StateEntry[]} entries
 * @param {Set<string>} open The paths of the folders the engineer opened.
 * @param {number} [depth]
 * @returns {{ path: string, name: string, kind: string, depth: number, open: boolean }[]}
 */
export function treeRows(entries, open, depth = 0) {
  return entries.flatMap((entry) => {
    const folder = entry.kind === "folder";
    const shown = folder && open.has(entry.path);
    const row = {
      path: entry.path,
      name: entry.name,
      kind: entry.kind,
      depth,
      open: shown,
    };
    return shown ? [row, ...treeRows(entry.children, open, depth + 1)] : [row];
  });
}

/**
 * `open` with the folder at `path` opened, or closed when it was open.
 * @param {Set<string>} open
 * @param {string} path
 */
export function toggled(open, path) {
  const next = new Set(open);
  if (next.has(path)) next.delete(path);
  else next.add(path);
  return next;
}

/**
 * A size as heelr words it: `812 B`, `256 KiB`, or `1.2 MiB`.
 * @param {number} bytes
 */
export function sizeText(bytes) {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${Math.floor(bytes / 1024)} KiB`;
  const tenths = Math.floor((bytes * 10) / (1024 * 1024));
  return `${Math.floor(tenths / 10)}.${tenths % 10} MiB`;
}

/**
 * A Markdown file's front matter and the rest of it. The front matter is the lines between
 * a first line of `---` and the next `---`. Without one that closes, it's null.
 * @param {string} text
 */
export function frontMatter(text) {
  const lines = text.split("\n");
  if (lines[0]?.trimEnd() !== "---") return { front: null, body: text };
  const end = lines.findIndex((line, at) => at > 0 && line.trimEnd() === "---");
  if (end === -1) return { front: null, body: text };
  return {
    front: lines.slice(1, end).join("\n"),
    body: lines
      .slice(end + 1)
      .join("\n")
      .replace(/^\n+/, ""),
  };
}

/**
 * A time as a record's lead shows it: `2026-12-09 10:41:05`, in UTC. Empty for no time.
 * @param {unknown} at Milliseconds since the Unix epoch.
 */
export function timeText(at) {
  if (typeof at !== "number" || !Number.isFinite(at)) return "";
  return new Date(at).toISOString().slice(0, 19).replace("T", " ");
}

/**
 * What kind of record a line of a log is, for its row's lead: the first of its `kind`,
 * `why`, `role`, round number, and `run` that it has, else `record`. A reviewer's record is
 * led by its name, `security`, because `reviewer` says it of every reviewer.
 * @param {Record<string, unknown>} record
 */
function recordKind(record) {
  const role = record.role === "reviewer" ? ["reviewer", "role"] : ["role"];
  for (const key of ["kind", "why", ...role]) {
    if (typeof record[key] === "string" && record[key] !== "")
      return String(record[key]);
  }
  if (typeof record.n === "number") return `round ${record.n}`;
  if (typeof record.run === "string" && record.run !== "") return record.run;
  return "record";
}

/**
 * A field's value as a record's row shows it: a string as it is, anything else as JSON.
 * @param {unknown} value
 */
const fieldText = (value) =>
  typeof value === "string" ? value : JSON.stringify(value);

/**
 * A log's records as rows, the newest first: each with its time and kind as its lead, and
 * its fields, which a click shows. A line that isn't a JSON object is a row of its own,
 * marked `bad`, with its text.
 * @param {string} text The log's lines, the oldest first, as heelr gives them.
 */
export function records(text) {
  const lines = text.split("\n").filter((line) => line.trim() !== "");
  return lines
    .map((line, at) => {
      let record;
      try {
        record = JSON.parse(line);
      } catch {
        record = null;
      }
      const key = `record-${at}`;
      if (
        record === null ||
        typeof record !== "object" ||
        Array.isArray(record)
      )
        return { key, bad: true, time: "", kind: "", text: line, fields: [] };
      return {
        key,
        bad: false,
        time: timeText(record.at),
        kind: recordKind(record),
        text: line,
        fields: Object.entries(record).map(([name, value]) => ({
          name,
          value: fieldText(value),
        })),
      };
    })
    .reverse();
}

/** How many lines of a JSON file the dialog colours. More would take too long to draw. */
export const JSON_LINES = 2000;

/** @typedef {"key" | "string" | "number" | "literal" | "punctuation" | "space"} JsonKind */

/**
 * A line of indented JSON cut into runs, each with what it is, for its colour. A string
 * followed by a colon is a key.
 * @param {string} line
 * @returns {{ text: string, kind: JsonKind }[]}
 */
export function jsonRuns(line) {
  /** @type {{ text: string, kind: JsonKind }[]} */
  const runs = [];
  const token =
    /("(?:[^"\\]|\\.)*")(\s*:)?|(-?\d+(?:\.\d+)?(?:[eE][+-]?\d+)?)|(true|false|null)|(\s+)|([^\s])/g;
  for (const match of line.matchAll(token)) {
    const [, string, colon, number, literal, space] = match;
    if (string !== undefined) {
      runs.push({ text: string, kind: colon ? "key" : "string" });
      if (colon) runs.push({ text: colon, kind: "punctuation" });
    } else if (number !== undefined)
      runs.push({ text: number, kind: "number" });
    else if (literal !== undefined)
      runs.push({ text: literal, kind: "literal" });
    else if (space !== undefined) runs.push({ text: space, kind: "space" });
    else runs.push({ text: match[0], kind: "punctuation" });
  }
  return runs;
}

/**
 * How many pieces a JSON file's lines are cut into by word, so they wrap. Past it, the
 * rest of a string and each later run stay whole, because more would take too long to
 * draw.
 */
export const JSON_PIECES = 12000;

/**
 * A line of JSON's runs as the dialog wraps them: the spaces it starts with, which every
 * line it wraps onto is indented by, and the rest in pieces a line can break between.
 * A piece is a word and the spaces after it, so a long string breaks between its words.
 * Once the line has `room` pieces, the rest of the run it's in is one piece, and so is
 * each run after it. Spaces between two runs join the piece before them, so no line
 * starts with one.
 * @param {{ text: string, kind: JsonKind }[]} runs
 * @param {number} room How many pieces the line can be cut into by word.
 * @returns {{ indent: string, pieces: { text: string, kind: JsonKind }[] }}
 */
export function wrapPieces(runs, room) {
  const indented = runs[0]?.kind === "space";
  /** @type {{ text: string, kind: JsonKind }[]} */
  const pieces = [];
  for (const run of runs.slice(indented ? 1 : 0)) {
    const last = pieces.at(-1);
    if (run.kind === "space" && last) {
      last.text += run.text;
      continue;
    }
    for (const word of run.text.matchAll(/\S+\s*|\s+/g)) {
      if (pieces.length >= room) {
        pieces.push({ text: run.text.slice(word.index), kind: run.kind });
        break;
      }
      pieces.push({ text: word[0], kind: run.kind });
    }
  }
  return { indent: indented ? runs[0].text : "", pieces };
}

/**
 * Each line of a JSON file as the dialog wraps it. The file's lines are cut by word into
 * `most` pieces between them, and by run after that.
 * @param {{ text: string, kind: JsonKind }[][]} lines
 * @param {number} [most]
 */
export function wrapLines(lines, most = JSON_PIECES) {
  let room = most;
  return lines.map((runs) => {
    const line = wrapPieces(runs, room);
    room = Math.max(0, room - line.pieces.length);
    return line;
  });
}

/**
 * What the right of the dialog shows for a file of the state folder, worked out once when
 * heelr prints it, so a render only draws it. `note` says what part of the file is shown,
 * and that a file is binary or isn't the JSON its name says.
 * @param {StateFile} file
 */
export function fileView(file) {
  const notes = [];
  if (file.cut) notes.push(`Shows ${file.cut}.`);
  const base = { path: file.path, kind: file.kind };
  if (file.kind === "binary") {
    notes.push(`A binary file of ${sizeText(file.size)}.`);
    return { ...base, note: notes.join(" ") };
  }
  if (file.kind === "markdown") {
    return { ...base, ...frontMatter(file.text), note: notes.join(" ") };
  }
  if (file.kind === "jsonl") {
    return { ...base, records: records(file.text), note: notes.join(" ") };
  }
  if (file.kind === "json") {
    let pretty;
    try {
      pretty = JSON.stringify(JSON.parse(file.text), null, 2);
    } catch {
      pretty = null;
    }
    if (pretty === null) {
      notes.push("It isn't JSON, so it's shown as text.");
      return {
        ...textView(file.text),
        ...base,
        kind: "text",
        note: notes.join(" "),
      };
    }
    const lines = pretty.split("\n");
    if (lines.length > JSON_LINES)
      notes.push(`Colours the first ${JSON_LINES} of ${lines.length} lines.`);
    const runs = lines.slice(0, JSON_LINES).map(jsonRuns);
    return {
      ...base,
      lines: runs,
      // The same lines in pieces, for when long lines wrap.
      wrapped: wrapLines(runs),
      // What the copy button copies: the indented JSON, all of it.
      copy: pretty,
      note: notes.join(" "),
    };
  }
  return { ...textView(file.text), ...base, note: notes.join(" ") };
}

/**
 * A file shown as text: the text, and the lines it draws one by one, then the rest as one,
 * so a search can scroll to a line without a render drawing thousands.
 * @param {string} text
 */
function textView(text) {
  const all = text.split("\n");
  const rest = all.length > TEXT_LINES;
  return {
    text,
    rows: rest
      ? [...all.slice(0, TEXT_LINES), all.slice(TEXT_LINES).join("\n")]
      : all,
    rest,
  };
}

/** How many lines of a text file the dialog draws one by one, so a search can scroll to one. */
export const TEXT_LINES = 2000;

/** How long the dialog waits after the engineer stops typing before it searches. */
export const SEARCH_PAUSE_MS = 300;

/**
 * Whether the dialog starts a search for `text` now: there's text, no search runs, and the
 * last one asked for other text.
 * @param {string} text
 * @param {string | null} asked The text the last search asked for.
 * @param {boolean} running
 */
export function searchDue(text, asked, running) {
  const wanted = text.trim();
  return wanted !== "" && !running && wanted !== asked;
}

/**
 * @param {string} text
 */
const escaped = (text) => text.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");

/**
 * `text` cut into runs, each marked when it's where `query` is, ignoring case, so a match
 * can show what it found.
 * @param {string} text
 * @param {string} query
 * @returns {{ text: string, hit: boolean }[]}
 */
export function marked(text, query) {
  const wanted = query.trim();
  if (wanted === "") return [{ text, hit: false }];
  const pattern = new RegExp(escaped(wanted), "giu");
  /** @type {{ text: string, hit: boolean }[]} */
  const runs = [];
  let from = 0;
  for (const match of text.matchAll(pattern)) {
    const at = match.index ?? 0;
    if (at > from) runs.push({ text: text.slice(from, at), hit: false });
    runs.push({ text: match[0], hit: true });
    from = at + match[0].length;
  }
  if (from < text.length) runs.push({ text: text.slice(from), hit: false });
  return runs;
}

/**
 * @typedef {{ key: string, section: string, item: number, text: string, path?: string,
 *   line?: number | null, kind?: string }} Match
 * @typedef {{ id: string, title: string, count: string, note: string, matches: Match[] }} MatchGroup
 */

/**
 * What a search finds, grouped by the section it opens, in the order of the list:
 * Overview, State, News, and Logs, each with how many it found and what it found.
 * Overview, News, and Logs are searched here, in what the dialog already holds, and State
 * is what `heelr state --search` found in the state folder's files. A match's `item` is
 * the place in its section of what it opens: the news row, the log record after the
 * watcher's line, or the Overview card.
 * @param {string} query
 * @param {StatusReport | null} report
 * @param {SpaceState | null} state
 * @param {StateSearch | null} found `null` until heelr answers for `query`.
 * @param {number} now
 * @returns {MatchGroup[]}
 */
export function searchGroups(query, report, state, found, now) {
  const wanted = query.trim().toLowerCase();
  const holds = (/** @type {string} */ text) =>
    text.toLowerCase().includes(wanted);
  /** @type {Match[]} */
  const news = report
    ? newsSection(report, now).rows.flatMap((row, item) => {
        const text = [row.who, row.label, row.detail, row.address]
          .filter(Boolean)
          .join(" · ");
        return holds(text)
          ? [{ key: `news-${item}`, section: "news", item, text }]
          : [];
      })
    : [];
  /** @type {Match[]} */
  const logs = report
    ? logSection(report, now).rows.flatMap((row, at) => {
        const text = row.lines.join(" ");
        return holds(text)
          ? [{ key: `log-${at}`, section: "logs", item: at + 1, text }]
          : [];
      })
    : [];
  /** @type {Match[]} */
  const cards = state
    ? stateGroups(state, report, now).flatMap((group, item) =>
        group.lines.flatMap((line, at) => {
          const text = `${group.title} · ${line.label}: ${line.value}`;
          return holds(text)
            ? [{ key: `state-${item}-${at}`, section: "state", item, text }]
            : [];
        }),
      )
    : [];
  const current = found !== null && found.text.trim() === query.trim();
  /** @type {Match[]} */
  const files = current
    ? found.matches.map((one, at) => ({
        key: `file-${at}`,
        section: "raw",
        item: 0,
        text: one.text,
        path: one.path,
        line: one.line,
        kind: one.kind,
      }))
    : [];
  const notes = [];
  if (!current) notes.push("Asking heelr");
  if (current && found.cut) notes.push(`Shows ${found.cut}.`);
  if (current && found.unread.length > 0)
    notes.push(
      `Didn't search the lines of ${found.unread.join(", ")}: each is over 4 MiB.`,
    );
  /**
   * @param {string} id
   * @param {string} title
   * @param {Match[]} matches
   * @param {string} [note]
   */
  const group = (id, title, matches, note = "") => ({
    id,
    title,
    count: `${matches.length}${current && found.cut && id === "files" ? "+" : ""}`,
    note,
    matches,
  });
  return [
    group("state", "Overview", cards),
    group("files", "State", files, notes.join(" ")),
    group("news", "News", news),
    group("logs", "Logs", logs),
  ];
}

/**
 * Where a file's match is in the file as the dialog draws it: the place among what it
 * draws for the file, after its note, and the key of a log's record to open. A name's
 * match, a Markdown file, and a line the dialog doesn't draw go to the file's top.
 * @param {ReturnType<typeof fileView>} view
 * @param {Match} match
 * @param {number} nth Which of the file's line matches it is, from 0.
 * @param {string} query
 * @returns {{ index: number, key: string | null }}
 */
export function fileTarget(view, match, nth, query) {
  const top = { index: 0, key: null };
  if (typeof match.line !== "number") return top;
  if ("records" in view && view.records) {
    const core = match.text.replace(/^…/u, "").replace(/…$/u, "");
    const index = view.records.findIndex((record) =>
      record.text.includes(core),
    );
    return index === -1 ? top : { index, key: view.records[index].key };
  }
  if ("lines" in view && view.lines) {
    const wanted = query.trim().toLowerCase();
    const hits = view.lines.flatMap((runs, index) =>
      runs
        .map((run) => run.text)
        .join("")
        .toLowerCase()
        .includes(wanted)
        ? [index]
        : [],
    );
    return hits.length === 0
      ? top
      : { index: hits[Math.min(nth, hits.length - 1)], key: null };
  }
  if ("rows" in view && view.rows) {
    const index = match.line - 1;
    return index < view.rows.length - (view.rest ? 1 : 0)
      ? { index, key: null }
      : top;
  }
  return top;
}

/**
 * `text` as Markdown that renders as the text itself, for a value the engineer can select
 * and copy. Each mark Markdown reads is escaped, and a line break stays a line break. The
 * spaces a line starts with go in as `&#32;`, which Markdown reads as text, so no line
 * becomes code, and each still renders and copies as a space.
 * @param {string} text
 */
export function plainMarkdown(text) {
  return text
    .split("\n")
    .map((line) => {
      const body = line.replace(/[!-/:-@[-`{-~]/g, "\\$&");
      const lead = /^ */.exec(body)?.[0].length ?? 0;
      return "&#32;".repeat(lead) + body.slice(lead);
    })
    .join("\\\n");
}

/**
 * The copy icon beside the header's path: the state folder's full path, and what the icon
 * says. Null where the header shows no path.
 * @param {boolean} raw Whether the shown section is `State`, with no search.
 * @param {{ root: string } | null} tree
 * @param {boolean} copied Whether it was just pressed.
 */
export function rootCopy(raw, tree, copied) {
  if (!raw || !tree) return null;
  return {
    text: tree.root,
    says: copied ? "Copied" : "Copy the state folder's path",
    icon: copied ? "mods/heelr-debug/check.svg" : "mods/heelr-debug/copy.svg",
  };
}

/**
 * The keys this mod handles, as the help dialog lists them: each key, and what it does.
 * Ctrl+F, or Cmd+F on macOS, puts the keyboard in the search box. Esc clears the search,
 * and a second Esc closes the dialog. `heelr-menu`'s `logic.js` holds a copy, and a test compares
 * them. A test fails when the mod handles a key this leaves out.
 * @type {[string, string][]}
 */
export const KEYS = [
  ["Ctrl+F / Cmd+F", "Put the keyboard in the search box"],
  ["Esc", "Clear the search, and a second Esc closes the dialog"],
];
