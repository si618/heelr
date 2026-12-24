// Everything the clean-up dialog decides. This file imports nothing from the app, so
// `node --test` runs it. main.js only turns what these functions return into elements.

// The types of what `heelr clean --json` and `heelr state --file` print, which `just types`
// writes from the CLI's own. They're read by `just typecheck` alone: the installed mod has
// no such file.
/** @typedef {import("../types/heelr").Cleaned} Cleaned */
/** @typedef {import("../types/heelr").CleanItems} CleanItems */
/** @typedef {import("../types/heelr").CleanRun} CleanRun */
/** @typedef {import("../types/heelr").CleanReview} CleanReview */
/** @typedef {import("../types/heelr").CleanSpace} CleanSpace */
/** @typedef {import("../types/heelr").CleanSession} CleanSession */
/** @typedef {import("../types/heelr").CleanFile} CleanFile */
/** @typedef {import("../types/heelr").StateFile} StateFile */
/** @typedef {Cleaned & { items: CleanItems }} Listed */

/**
 * A line of a page: when it was recorded, what kind of line it is, and its text.
 * @typedef {{ at: number | null, lead: string, text: string }} Line
 */

/**
 * A file a page shows on a click, or at once when `open` is set. `demo` is when the demo that
 * kept it started, or null for a file of a space.
 * @typedef {{ space: string, demo: number | null, path: string, name: string, about: string, open: boolean }} FileRow
 */

/**
 * A part of a page: its heading, a sentence under it, its lines, and its files. `alert`
 * marks a part that can't be got back and that nobody might have read.
 * @typedef {{ id: string, title: string, note: string, alert: boolean, lines: Line[], files: FileRow[] }} Part
 */

/** The version of `heelr clean --json` this mod reads. */
export const SCHEMA = 1;

/** The version of `heelr state --file --json` this mod reads. */
export const STATE_SCHEMA = 1;

/**
 * The key of the value every mod can read that this one changes after a removal, so the
 * panel asks heelr again at once. The `heelr` mod names the same key.
 */
export const CLEANED_KEY = "heelr-cleaned";

/** How many lines of a part or a file the dialog draws, and how many more a click adds. */
export const DRAWN = 200;

/** The same for a part's files, whose rows each take more to draw than a line. */
export const FILES_DRAWN = 50;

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
 * Whether the next of the programs is tried after `exec` refused one. One that was stopped
 * at its time limit did start, so it isn't run again. Neither is a removal: the program
 * that listed is tried first and does start, and a second call after part of it went would
 * find a changed list and say that nothing was removed.
 * @param {string} refused What `exec` said.
 * @param {boolean} removing
 */
export function triesNext(refused, removing) {
  return !removing && !/took longer than .* and was stopped/.test(refused);
}

/**
 * What the dialog waits for, or null for nothing: `list` for a list, `remove` for the
 * removal its own call runs, and `watch` for a removal it only watches, which a closed
 * dialog, a terminal, or a call of its own that gave up left running.
 * @typedef {"list" | "remove" | "watch" | null} Busy
 */

/**
 * Whether `Cancel`, `Close`, and Esc close the dialog. It stays while its own call removes,
 * because closing wouldn't stop that, and what went or an error would go unseen. A removal
 * it only watches has no time limit, so the dialog closes then.
 * @param {Busy} busy
 */
export function canClose(busy) {
  return busy !== "remove";
}

/**
 * The notification to post when the dialog closes, or null for none. The app has other
 * ways to close a dialog, such as the key for `tab.close`, and a mod can't refuse those. So
 * closing while heelr removes says that the removal goes on, whoever started it.
 * @param {Busy} busy
 */
export function closedNotice(busy) {
  if (busy !== "remove" && busy !== "watch") return null;
  return {
    title: "Heelr is still cleaning up",
    body: "Closing the dialog didn't stop it. Click here to see what's left.",
    level: /** @type {const} */ ("warning"),
    action: { name: "mod.open", args: { name: "heelr-clean" } },
  };
}

/**
 * The arguments that have heelr list what it would remove, or remove it. A removal names
 * the list the dialog showed, so heelr removes nothing when something changed since.
 * @param {string} space The space's id as the app gives it.
 * @param {string | null} listed `items.listed` of the list to remove, or null to list.
 */
export function cleanArgs(space, listed) {
  const args = ["clean", "--json", "--space", space];
  return listed === null ? args : [...args, "--yes", "--listed", listed];
}

/**
 * The arguments that have heelr print one file of a space's state folder, or of what's kept
 * of a demo.
 * @param {Pick<FileRow, "space" | "demo" | "path">} file
 */
export function fileArgs({ space, demo, path }) {
  const args = ["state", "--file", path, "--json"];
  return demo === null
    ? [...args, "--space", space]
    : [...args, "--demo", String(demo)];
}

/**
 * Reads JSON of `schema` that heelr printed.
 * @param {string} stdout
 * @param {string} what What the JSON is, for an error.
 * @param {number} schema
 * @returns {{ ok: true, value: any } | { ok: false, error: string }}
 */
function parse(stdout, what, schema) {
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
 * Reads the output of `heelr clean --json`: a list to show, or what a removal removed. A
 * list without its items is refused, because the dialog removes only what it showed. While
 * a removal that something else started runs, there's neither.
 * @param {string} stdout
 * @returns {{ ok: true, removed: null, removing: true } | { ok: true, removed: Cleaned } | { ok: true, removed: null, list: Listed } | { ok: false, error: string }}
 */
export function parseCleaned(stdout) {
  const parsed = parse(stdout, "clean", SCHEMA);
  if (parsed.ok === false) return parsed;
  if (parsed.value.removed) return { ok: true, removed: parsed.value };
  if (parsed.value.removing) return { ok: true, removed: null, removing: true };
  if (!parsed.value.items) {
    return {
      ok: false,
      error:
        "this heelr doesn't say what it would remove: install the CLI and the mods from one checkout",
    };
  }
  return { ok: true, removed: null, list: parsed.value };
}

/**
 * `n` things, in words.
 * @param {number} n
 * @param {string} one
 * @param {string} many
 */
const count = (n, one, many) =>
  `${n.toLocaleString("en-AU")} ${n === 1 ? one : many}`;

/**
 * What a clean-up lists or removed, in words, or an empty string for nothing.
 * @param {Cleaned} cleaned
 */
function counted(cleaned) {
  const parts = [
    [cleaned.runs.length, "run that is over", "runs that are over"],
    [
      cleaned.reviews.length,
      "review of a worktree that's gone",
      "reviews of worktrees that are gone",
    ],
    [cleaned.closed.length, "space that has closed", "spaces that have closed"],
    [cleaned.demos.length, "demo that ended", "demos that ended"],
    [
      cleaned.log,
      "old line of the watcher's log",
      "old lines of the watcher's log",
    ],
  ].flatMap(([n, one, many]) =>
    n === 0 ? [] : [count(Number(n), String(one), String(many))],
  );
  const last = parts.pop() ?? "";
  if (parts.length < 2) return [...parts, last].join(" and ");
  return `${parts.join(", ")}, and ${last}`;
}

/**
 * The line under the dialog's name: what `Clean up` would remove.
 * @param {Listed} list
 */
export function summary(list) {
  return counted(list) || "Nothing to clean up";
}

/**
 * The line under the dialog's name: what would go, what went, or what heelr is doing, and
 * whether a spinner is beside it because the dialog waits.
 * @param {{ busy: Busy, list: Listed | null, removed: Cleaned | null }} state
 */
export function headerLine({ busy, list, removed }) {
  if (busy === "remove" || busy === "watch") {
    return { text: "Removing", waits: true };
  }
  if (busy === "list") {
    return { text: list ? summary(list) : "Asking heelr", waits: true };
  }
  if (removed) return { text: removedLine(removed), waits: false };
  return { text: list ? summary(list) : "", waits: false };
}

/**
 * What the dialog says once heelr has removed something, or found nothing to remove.
 * @param {Cleaned} removed
 */
export function removedLine(removed) {
  const what = counted(removed);
  return what
    ? `Removed what's left of ${what}.`
    : "Nothing was left to remove.";
}

/**
 * What the dialog says about a list: that nothing was removed, when heelr refused because
 * the list had changed.
 * @param {Listed} list
 */
export function changedLine(list) {
  if (!list.changed) return null;
  return counted(list)
    ? "Nothing was removed, because something changed since it was listed. This is the new list."
    : "Nothing was removed, because what was listed is already gone.";
}

/**
 * What the dialog says when lines would go that heelr counts and can't read, such as ones a
 * newer heelr wrote, so nothing goes unsaid. Null when it can read every line. A line the
 * list left out for its size isn't one of these.
 * @param {Listed} list
 */
export function unreadableLine(list) {
  const { runs, reviews, more_lines } = list.items;
  const read = [
    ...runs.flatMap((run) => [
      run.news.length + run.more_news,
      run.progress.length + run.more_progress,
      run.sessions.length + run.more_sessions,
    ]),
    ...reviews.map((review) => review.sessions.length + review.more_sessions),
  ].reduce((sum, lines) => sum + lines, more_lines);
  const n =
    list.news + list.progress + list.sessions + list.review_sessions - read;
  return n > 0
    ? `${count(n, "line that this heelr can't read goes", "lines that this heelr can't read go")} too, and can't be shown.`
    : null;
}

/**
 * What the dialog says when whole runs, reviews, spaces, or demos go that the list left out for
 * its size. Null when it names every one.
 * @param {Listed} list
 */
export function unlistedLine(list) {
  const { more_runs, more_reviews, more_closed } = list.items;
  const parts = [
    more_runs && count(more_runs, "more run", "more runs"),
    more_reviews && count(more_reviews, "more review", "more reviews"),
    more_closed &&
      count(
        more_closed,
        "more closed space or ended demo",
        "more closed spaces or ended demos",
      ),
  ].filter(Boolean);
  if (parts.length === 0) return null;
  const go = more_runs + more_reviews + more_closed === 1 ? "goes" : "go";
  return `${parts.join(", ")} ${go} too, with everything in them. There are too many to show.`;
}

/**
 * The note over a part's lines or files: how many more go that the list left out for its
 * size, or that there are none.
 * @param {unknown[]} shown
 * @param {number} more
 * @param {string} one What one that isn't shown is, such as "older line".
 * @param {string} many
 */
function partNote(shown, more, one, many) {
  if (more > 0) {
    return `${count(more, `${one} goes`, `${many} go`)} too. There are too many to show.`;
  }
  return shown.length === 0 ? "None" : "";
}

/**
 * What the dialog says under its header, or null for nothing. First comes why nothing was
 * removed or a call failed, as one reason: the dialog's own error, a list that changed, or
 * how the last removal failed. What goes and can't be shown always follows it, because
 * `Clean up` removes that too.
 * @param {{ error: string | null, list: Listed | null }} state
 */
export function messageLine({ error, list }) {
  if (!list) return error;
  const failed = list.failed
    ? `The last clean-up failed: ${list.failed.replace(/\.$/, "")}. This is what's left.`
    : null;
  const reason = error ?? changedLine(list) ?? failed;
  const hidden = [unlistedLine(list), unreadableLine(list)]
    .filter(Boolean)
    .join(" ");
  if (!reason || !hidden) return reason || hidden || null;
  return `${reason.replace(/\.$/, "")}. ${hidden}`;
}

/**
 * Whether there's something to remove, so `Clean up` takes a click.
 * @param {Listed | null} list
 * @param {Busy} busy
 */
export function canRemove(list, busy) {
  return list !== null && busy === null && counted(list) !== "";
}

/**
 * How long ago `at` was, as the panel shows it: "now", "5 min", "3 h", or "2 d". Both
 * times are in milliseconds since the Unix epoch. Empty for no time.
 * @param {number | null | undefined} at
 * @param {number} now
 */
export function age(at, now) {
  if (!at) return "";
  const minutes = Math.floor(Math.max(0, now - at) / 60000);
  if (minutes < 1) return "now";
  if (minutes < 60) return `${minutes} min`;
  const hours = Math.floor(minutes / 60);
  return hours < 24 ? `${hours} h` : `${Math.floor(hours / 24)} d`;
}

/**
 * A time in full, for a tooltip: `2026-12-09 10:41:05 UTC`. Empty for no time.
 * @param {number | null | undefined} at Milliseconds since the Unix epoch.
 */
export function timeText(at) {
  if (!at) return "";
  return `${new Date(at).toISOString().slice(0, 19).replace("T", " ")} UTC`;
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
 * The words that aren't empty, with a dot between each two.
 * @param {string[]} words
 */
const dotted = (...words) => words.filter(Boolean).join(" · ");

/**
 * The newest of some times, or 0 for none.
 * @param {number[]} times
 */
const newest = (times) => times.reduce((a, b) => Math.max(a, b), 0);

/**
 * How many learnings and suggestions of a closed space nobody has read, or nothing for none.
 * @param {CleanSpace} space
 */
function unreadLine(space) {
  const learnings = space.unread.length + space.more_unread;
  const suggestions = space.suggestions.length + space.more_suggestions;
  return dotted(
    learnings > 0
      ? count(learnings, "unread learning", "unread learnings")
      : "",
    suggestions > 0
      ? count(suggestions, "unread suggestion", "unread suggestions")
      : "",
  );
}

/**
 * The id of the item of a closed space or a kept demo.
 * @param {CleanSpace} space
 */
const spaceId = ({ space, demo }) =>
  demo === null ? `space:${space}` : `demo:${demo}`;

/**
 * The list on the left: a group for each kind of thing that has any, and an item for each
 * thing. `alert` marks a space with learnings or suggestions nobody has read.
 * @param {Listed} list
 * @param {number} now
 */
export function groups(list, now) {
  const { runs, reviews, closed } = list.items;
  const spaceItem = (/** @type {CleanSpace} */ space) => {
    const unread = unreadLine(space);
    return {
      id: spaceId(space),
      // To the minute, which a narrow dialog's list has the width for.
      label: space.demo
        ? timeText(space.demo).slice(0, 16)
        : (space.name ?? space.space),
      about:
        unread ||
        dotted(
          count(space.files.length + space.more_files, "file", "files"),
          age(newest(space.files.map((file) => file.written)), now),
        ),
      alert: unread !== "",
    };
  };
  return [
    {
      id: "runs",
      title: "Runs that are over",
      items: runs.map((run) => ({
        id: `run:${run.run}`,
        label: run.run,
        about: dotted(
          run.news[0]?.label ?? "",
          age(
            newest(
              [...run.news, ...run.progress, ...run.sessions].map(
                (one) => one.at,
              ),
            ) || run.brief?.written,
            now,
          ),
        ),
        alert: false,
      })),
    },
    {
      id: "reviews",
      title: "Reviews, worktree gone",
      items: reviews.map((review) => ({
        id: `review:${review.worktree}`,
        label: review.worktree,
        about: dotted(
          count(review.rounds.length, "round", "rounds"),
          age(newest(review.rounds.map((round) => round.at)), now),
        ),
        alert: false,
      })),
    },
    {
      id: "closed",
      title: "Spaces that have closed",
      items: closed.filter((space) => space.demo === null).map(spaceItem),
    },
    {
      id: "demos",
      title: "Demos that ended",
      items: closed.filter((space) => space.demo !== null).map(spaceItem),
    },
    {
      id: "log",
      title: "The watcher's log",
      items:
        list.log > 0
          ? [
              {
                id: "log",
                label: "Old lines",
                about: count(list.log, "line", "lines"),
                alert: false,
              },
            ]
          : [],
    },
  ].filter((group) => group.items.length > 0);
}

/**
 * The item the dialog shows: the one the engineer picked, or the first while they've
 * picked none, or picked one a new list no longer has. Null when there's none.
 * @param {ReturnType<typeof groups>} all
 * @param {string | null} picked
 */
export function current(all, picked) {
  const ids = all.flatMap((group) => group.items.map((item) => item.id));
  return ids.find((id) => id === picked) ?? ids[0] ?? null;
}

/**
 * A part of a page with what it leaves out filled in.
 * @param {Partial<Part> & { id: string, title: string }} part
 * @returns {Part}
 */
const part = (part) => ({
  note: "",
  alert: false,
  lines: [],
  files: [],
  ...part,
});

/**
 * A file as a row.
 * @param {string} space The id of the space whose state folder holds it.
 * @param {CleanFile} file
 * @param {number} now
 * @param {boolean} open Whether the page shows its content at once.
 * @param {number | null} [demo] When the demo that kept it started.
 * @returns {FileRow}
 */
const fileRow = (space, file, now, open, demo = null) => ({
  space,
  demo,
  path: file.path,
  name: file.path,
  about: dotted(sizeText(file.size), age(file.written, now)),
  open,
});

/**
 * Agent sessions as lines. A reviewer is called by which one it was, in heelr's words, and
 * any other agent by its role.
 * @param {CleanSession[]} sessions
 * @returns {Line[]}
 */
const sessionLines = (sessions) =>
  sessions.map((session) => ({
    at: session.at,
    lead: dotted(
      session.reviewer_title ?? session.role,
      session.round === null ? "" : `round ${session.round}`,
    ),
    text: dotted(session.agent ?? "", session.session),
  }));

/**
 * @param {CleanRun} run
 * @param {string} space
 * @param {number} now
 */
function runPage(run, space, now) {
  return {
    title: run.run,
    about:
      "This run is over. Its news, its progress, its sessions, and its brief go.",
    parts: [
      part({
        id: "news",
        title: "News",
        note: partNote(
          run.news,
          run.more_news,
          "older piece of news",
          "older pieces of news",
        ),
        lines: run.news.map((told) => ({
          at: told.at,
          lead: told.label,
          text: told.detail ?? "",
        })),
      }),
      part({
        id: "progress",
        title: "Progress",
        note: partNote(
          run.progress,
          run.more_progress,
          "older line",
          "older lines",
        ),
        lines: run.progress.map((line) => ({
          at: line.at,
          lead: typeof line.done === "number" ? `${line.done}%` : "",
          text: line.text,
        })),
      }),
      part({
        id: "brief",
        title: "Brief",
        note: run.brief === null ? "None" : "",
        files: run.brief === null ? [] : [fileRow(space, run.brief, now, true)],
      }),
      part({
        id: "sessions",
        title: "Sessions",
        note: partNote(
          run.sessions,
          run.more_sessions,
          "older session",
          "older sessions",
        ),
        lines: sessionLines(run.sessions),
      }),
    ],
  };
}

/**
 * @param {CleanReview} review
 * @param {string} space
 * @param {number} now
 */
function reviewPage(review, space, now) {
  const refs =
    review.refs === 0
      ? ""
      : ` ${count(review.refs, "git ref that keeps a round's commit goes", "git refs that keep its rounds' commits go")} too.`;
  return {
    title: review.worktree,
    about: `This review's worktree, ${review.root}, is gone. Its rounds, its sessions, and its files go.${refs}`,
    parts: [
      part({
        id: "rounds",
        title: "Rounds",
        note: partNote(
          review.rounds,
          review.more_rounds,
          "later round",
          "later rounds",
        ),
        lines: review.rounds
          .map((round) => ({
            at: round.at,
            lead: `round ${round.n}`,
            text: `${round.snapshot.slice(0, 7)} against ${round.base.slice(0, 7)}`,
          }))
          .reverse(),
      }),
      part({
        id: "sessions",
        title: "Sessions",
        note: partNote(
          review.sessions,
          review.more_sessions,
          "older session",
          "older sessions",
        ),
        lines: sessionLines(review.sessions),
      }),
      part({
        id: "files",
        title: "Files",
        note: partNote(review.files, review.more_files, "file", "files"),
        files: review.files.map((file) => fileRow(space, file, now, false)),
      }),
    ],
  };
}

/**
 * @param {CleanSpace} space
 * @param {number} now
 */
function spacePage(space, now) {
  const { unread, suggestions, reflections } = space;
  // The list can leave a reflection's file out for its size, and never its path. A
  // reflection can't be got back, so each is named, and its path is enough to show it.
  const read = reflections.map((path) => {
    const file = space.files.find((one) => one.path === path);
    return file
      ? fileRow(space.space, file, now, true, space.demo)
      : {
          space: space.space,
          demo: space.demo,
          path,
          name: path,
          about: "",
          open: true,
        };
  });
  const rest = space.files.filter((file) => !reflections.includes(file.path));
  const unnamed =
    space.files.length + space.more_files - read.length - rest.length;
  const goes = `They go with the ${space.demo === null ? "space" : "demo"}.`;
  const where =
    space.folder === null ? "" : ` Its drover ran in ${space.folder}.`;
  return {
    ...(space.demo === null
      ? {
          title:
            space.name === null
              ? space.space
              : `${space.name} (${space.space})`,
          about: `This space has closed. Its whole state folder goes, and can't be got back.${where}`,
        }
      : {
          title: `The demo of ${timeText(space.demo)}`,
          about: `This demo ran in space ${space.space}, and has ended. What Heelr kept of it goes, and can't be got back.`,
        }),
    parts: [
      ...(unread.length + space.more_unread === 0
        ? []
        : [
            part({
              id: "unread",
              title: "Learnings no reflection has read",
              note:
                space.more_unread > 0
                  ? partNote(
                      unread,
                      space.more_unread,
                      "later learning",
                      "later learnings",
                    )
                  : goes,
              alert: true,
              lines: unread.map((learning) => ({
                at: learning.at,
                lead: dotted(learning.id, learning.run ?? ""),
                text: `${learning.happened}\nWhat would have helped: ${learning.helped}`,
              })),
            }),
          ]),
      ...(suggestions.length + space.more_suggestions === 0
        ? []
        : [
            part({
              id: "suggestions",
              title: "Suggestions you haven't read",
              note:
                space.more_suggestions > 0
                  ? partNote(
                      suggestions,
                      space.more_suggestions,
                      "later suggestion",
                      "later suggestions",
                    )
                  : goes,
              alert: true,
              lines: suggestions.map((suggestion) => ({
                at: suggestion.at,
                lead: dotted(
                  suggestion.id,
                  suggestion.target,
                  suggestion.where,
                ),
                text: `${suggestion.summary}\nWhat to change: ${suggestion.change}`,
              })),
            }),
          ]),
      ...(read.length === 0
        ? []
        : [
            part({
              id: "reflections",
              title: "Reflections",
              note: goes,
              alert: true,
              files: read,
            }),
          ]),
      part({
        id: "files",
        title: "Files",
        note: partNote(rest, unnamed, "file", "files"),
        files: rest.map((file) =>
          fileRow(space.space, file, now, false, space.demo),
        ),
      }),
    ],
  };
}

/**
 * What the dialog shows of the item `id`: its name, what goes, and its content in parts.
 * Null for an item the list doesn't have.
 * @param {Listed} list
 * @param {string | null} id
 * @param {number} now
 * @returns {{ title: string, about: string, parts: Part[] } | null}
 */
export function page(list, id, now) {
  const { runs, reviews, closed, log } = list.items;
  const run = runs.find((one) => id === `run:${one.run}`);
  if (run) return runPage(run, list.space, now);
  const review = reviews.find((one) => id === `review:${one.worktree}`);
  if (review) return reviewPage(review, list.space, now);
  const space = closed.find((one) => id === spaceId(one));
  if (space) return spacePage(space, now);
  if (id !== "log") return null;
  const unlisted = list.log - log.length;
  return {
    title: "The watcher's log",
    about:
      "The log keeps its newest 500 lines, and these older ones go. A line that becomes old while this is open stays.",
    parts: [
      part({
        id: "lines",
        title: "Old lines",
        note:
          unlisted > 0
            ? `${count(unlisted, "older line goes", "older lines go")} too. The log is too long to show them.`
            : "",
        lines: log.map((line) => ({ at: line.at, lead: "", text: line.text })),
      }),
    ],
  };
}

/**
 * The key a file's content is kept under: two spaces or demos can hold the same path.
 * @param {Pick<FileRow, "space" | "demo" | "path">} file
 */
export function fileKey({ space, demo, path }) {
  return `${demo ?? space}:${path}`;
}

/**
 * The files of a page that show their content: those that are open at first and those the
 * engineer opened, without those they closed.
 * @param {{ parts: Part[] } | null} shown
 * @param {Set<string>} turned The keys of the files the engineer opened or closed.
 */
export function openFiles(shown, turned) {
  return (shown?.parts ?? [])
    .flatMap((one) => one.files)
    .filter((file) => file.open !== turned.has(fileKey(file)));
}

/**
 * `keys` with `key` in it when it wasn't, and without it when it was.
 * @param {Set<string>} keys
 * @param {string} key
 */
export function toggled(keys, key) {
  const next = new Set(keys);
  if (!next.delete(key)) next.add(key);
  return next;
}

/**
 * The first `most` of some lines or files, and what `Show more` says and shows next. Its
 * `label` is null when none are left.
 * @template T
 * @param {T[]} all
 * @param {number | undefined} most How many the engineer asked for, or none at first.
 * @param {number} step How many show at first, and how many more a click adds.
 */
export function drawn(all, most, step) {
  const shown = all.slice(0, most ?? step);
  const left = all.length - shown.length;
  return {
    shown,
    next: shown.length + step,
    label: left > 0 ? `Show ${Math.min(left, step)} more of ${left}` : null,
  };
}

/**
 * A record of a log as a line: its time, then each other field that says something.
 * @param {string} text
 * @returns {Line}
 */
function recordLine(text) {
  let record;
  try {
    record = JSON.parse(text);
  } catch {
    record = null;
  }
  if (record === null || typeof record !== "object")
    return { at: null, lead: "", text };
  const { at, ...rest } = record;
  return {
    at: typeof at === "number" ? at : null,
    lead: "",
    text: dotted(
      ...Object.entries(rest)
        .filter(([, value]) => value !== null && value !== "")
        .map(
          ([key, value]) =>
            `${key}: ${typeof value === "string" ? value : JSON.stringify(value)}`,
        ),
    ),
  };
}

/**
 * Reads the output of `heelr state --file --json` as the dialog shows it: Markdown as it
 * is, with its front matter apart, and any other file as lines. A log's are the newest
 * first. `note` says what part of the file heelr gave, or that it's binary.
 * @param {string} stdout
 * @returns {{ ok: true, view: { note: string, front: string, markdown: string, lines: Line[] } } | { ok: false, error: string }}
 */
export function parseFile(stdout) {
  const parsed = parse(stdout, "state", STATE_SCHEMA);
  if (parsed.ok === false) return parsed;
  /** @type {StateFile} */
  const file = parsed.value;
  const view = { note: "", front: "", markdown: "", lines: [] };
  if (file.kind === "binary")
    return { ok: true, view: { ...view, note: "A binary file." } };
  if (file.text.trim() === "")
    return { ok: true, view: { ...view, note: "The file is empty." } };
  const note = file.cut ? `Shows ${file.cut}.` : "";
  if (file.kind === "markdown") {
    const found = /^---\s*\n(?:([\s\S]*?)\n)?---\s*(?:\n|$)/.exec(file.text);
    return {
      ok: true,
      view: {
        ...view,
        note,
        front: found?.[1] ?? "",
        markdown: file.text.slice(found?.[0].length ?? 0),
      },
    };
  }
  const lines = file.text.trimEnd().split("\n");
  return {
    ok: true,
    view: {
      ...view,
      note,
      lines:
        file.kind === "jsonl"
          ? lines.map(recordLine).reverse()
          : lines.map((text) => ({ at: null, lead: "", text })),
    },
  };
}

// The dialog is sized as the Heelr Debug dialog is. A mod can't import another's file, so
// these are copies of the names in `heelr-debug`'s `logic.js`, and a test compares the two.

/**
 * The dialog's share of the window's width. The app sizes the width itself, from `width` in
 * `mod.json`, which a test compares with this too.
 */
export const WIDTH_SHARE = 0.8;

/** The most of the window's height the dialog takes. */
export const HEIGHT_SHARE = 0.8;

/** The dialog's tallest shape, as its width over its height. */
export const TALLEST_SHAPE = 4 / 3;

/** The height, in the app's own pixels, that the shape alone never takes the dialog under. */
export const HEIGHT_FLOOR = 480;

/** The window's width under which the dialog is compact, in the app's own pixels. */
export const COMPACT_UNDER = 700;

/**
 * The dialog's size in a window, in the app's own pixels, and whether it's compact: drawn
 * with a narrower list and less padding.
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
 * The keys this mod handles, as the help dialog lists them: each key, and what it does.
 * Esc closes the dialog and removes nothing. `heelr-menu`'s `logic.js` holds a copy, and a test compares
 * them. A test fails when the mod handles a key this leaves out.
 * @type {[string, string][]}
 */
export const KEYS = [["Esc", "Close the dialog and remove nothing"]];
