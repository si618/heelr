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

/** The version of `heelr state --json` this mod reads. */
export const SCHEMA = 1;

/** The version of `heelr status --json` this mod reads. */
export const STATUS_SCHEMA = 1;

/** How many of the things the watcher wrote the `Logs` section draws, the newest first. */
export const LOG_DRAWN = 40;

/** How many lines the section draws of one thing the watcher wrote. */
export const LOG_LINES = 8;

/** The dialog's sections, in the order it lists them, each with its icon. */
export const SECTIONS = [
  { id: "news", title: "News", icon: "mods/heelr-debug/news.svg" },
  { id: "logs", title: "Logs", icon: "mods/heelr-debug/logs.svg" },
  { id: "state", title: "State", icon: "mods/heelr-debug/state.svg" },
  { id: "raw", title: "Raw", icon: "mods/heelr-debug/raw.svg" },
];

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
  approved: "done",
  "changes-requested": "working",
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
        label: shown(seat.role),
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
 * The dialog's height, in the app's own pixels: 620, or less in a window too short for it,
 * as the app's Settings has.
 * @param {number | undefined} viewport The window's height, before the zoom.
 * @param {number | undefined} zoom
 */
export function dialogHeight(viewport, zoom) {
  if (!viewport) return 620;
  return Math.max(1, Math.min(620, (viewport * 0.85) / (zoom || 1) - 2));
}

/**
 * The state folder's tree as the rows under `Raw` in the dialog's list: each entry with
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
 * `why`, `role`, round number, and `run` that it has, else `record`.
 * @param {Record<string, unknown>} record
 */
function recordKind(record) {
  for (const key of ["kind", "why", "role"]) {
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
      return { ...base, kind: "text", text: file.text, note: notes.join(" ") };
    }
    const lines = pretty.split("\n");
    if (lines.length > JSON_LINES)
      notes.push(`Colours the first ${JSON_LINES} of ${lines.length} lines.`);
    return {
      ...base,
      lines: lines.slice(0, JSON_LINES).map(jsonRuns),
      note: notes.join(" "),
    };
  }
  return { ...base, text: file.text, note: notes.join(" ") };
}
