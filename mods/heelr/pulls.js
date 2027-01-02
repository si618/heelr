// Opens a pull request's review for the dialog in `heelr-menu`. It runs in the signal's copy
// of the mod, which outlives the dialog, so closing that stops nothing.
import {
  closeOverlay,
  home,
  notify,
  run,
  setShared,
  shared,
  spaces,
} from "herdr";
import {
  PULLS_KEY,
  PULL_ASK_KEY,
  PULL_MS,
  REAVR_KEY,
  REAVR_SPACE,
  madeReavr,
  madeTab,
  pullOutcome,
  pullTab,
  reavrAt,
} from "./logic.js";

/** @typedef {import("gpui-kit").Context} Context */
/** @typedef {import("./logic.js").OpenedPull} OpenedPull */

/**
 * What `find` gives once the app has done what it was asked, or null after five seconds.
 * @template T
 * @param {Pick<Context, "sleep">} cx
 * @param {() => T | undefined} find
 */
async function until(cx, find) {
  for (let step = 0; step < 50; step += 1) {
    const found = find();
    if (found !== undefined) return found;
    await cx.sleep(100);
  }
  return null;
}

/**
 * Finds a review's tab, or opens one, and gives its id. The first makes Reavr's space,
 * and closes the terminal the app starts in it.
 * @param {Pick<Context, "sleep">} cx
 * @param {Pick<OpenedPull, "folder" | "repository" | "number">} pull
 */
async function tabFor(cx, pull) {
  const at = reavrAt(shared(REAVR_KEY), spaces(), pull.folder);
  if (at.tab) return at.tab;
  let space = at.space;
  let starter = null;
  if (!space) {
    const before = spaces().map((one) => one.id);
    const folder = home();
    run("space.new", { name: REAVR_SPACE, folder, machine: "", focus: false });
    const made = await until(cx, () => madeReavr(before, spaces()));
    if (!made) return null;
    space = made.id;
    starter = made.tabs[0].id;
    setShared(REAVR_KEY, { space, tabs: {} });
  }
  const tabs = () => spaces().find((one) => one.id === space)?.tabs ?? [];
  const had = tabs().map((one) => one.id);
  const opens = pullTab(space, pull);
  run("tab.new", opens);
  const tab = await until(cx, () => madeTab(had, tabs(), opens.name));
  if (!tab) return null;
  const record = /** @type {any} */ (shared(REAVR_KEY));
  setShared(REAVR_KEY, {
    space,
    tabs: { ...record.tabs, [pull.folder]: tab },
  });
  if (starter) run("tab.close", { id: starter });
  return tab;
}

/**
 * {@link tabFor}, one at a time, so two first reviews don't make two spaces.
 * @param {{ opening: Promise<unknown> }} view
 * @param {Pick<Context, "sleep">} cx
 * @param {Parameters<typeof tabFor>[1]} pull
 */
function tabInTurn(view, cx, pull) {
  const tab = view.opening.then(() => tabFor(cx, pull)).catch(() => null);
  view.opening = tab;
  return tab;
}

/**
 * Shows a review that's on this machine, for Reavr's panel. It asks GitHub nothing.
 * @param {{ opening: Promise<unknown> }} view
 * @param {Parameters<typeof tabFor>[1]} pull
 * @param {Context} cx
 */
export function showPull(view, pull, cx) {
  cx.spawn(async (cx) => {
    const tab = await tabInTurn(view, cx, pull);
    if (tab) run("tab.select", { id: tab });
    else
      notify({
        title: `${pull.repository}#${pull.number} didn't open`,
        body: "The app opened no tab for the review. Try again.",
        level: "error",
      });
  });
}

/**
 * Reads the pull request a link names, then shows its review. A link that's still being read
 * isn't read twice. Once its dialog is closed, a notification says how it went.
 * @param {{ heelr: import("./main.js").default["heelr"], opening: Promise<unknown> }} view
 * @param {{ link: string, key: string }} ask
 * @param {Context} cx
 */
export function openPull(view, { link, key }, cx) {
  const states = () => /** @type {any} */ (shared(PULLS_KEY)) ?? {};
  if (states()[key] === null) return;
  // The app keeps an undefined value as null, so a link that's done with leaves the list.
  const say = (/** @type {string | null | undefined} */ state) => {
    const { [key]: _was, ...others } = states();
    setShared(
      PULLS_KEY,
      state === undefined ? others : { ...others, [key]: state },
    );
  };
  say(null);
  cx.spawn(async (cx) => {
    const started = Date.now();
    const args = ["pr", "review", "--json", "--", link];
    const ran = await view.heelr({ machine: null }, args, PULL_MS);
    const read = pullOutcome(ran, Date.now() - started);
    let error = read.ok === false ? read.error : null;
    const dialog = () => {
      const ask = /** @type {any} */ (shared(PULL_ASK_KEY));
      return ask?.key === key ? ask.overlay : null;
    };
    if (read.ok === true) {
      const { pull } = read;
      const tab = await tabInTurn(view, cx, pull);
      if (tab && dialog() !== null) {
        run("tab.select", { id: tab });
        closeOverlay(dialog());
      } else if (tab)
        notify({
          title: `${pull.repository}#${pull.number} is ready to review`,
          level: "success",
          action: { name: "tab.select", args: { id: tab } },
        });
      else error = "The app opened no tab for the review. Try again.";
    }
    say(error ?? undefined);
    if (error && dialog() === null)
      notify({
        title: "A pull request didn't open",
        body: `${link}: ${error}`,
        level: "error",
      });
  });
}
