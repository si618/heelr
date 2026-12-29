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
  madeReavr,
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
 * Shows a review's tab, or opens one, and gives its id. The first makes the `Reavr` space,
 * and closes the terminal the app starts in it.
 * @param {Pick<Context, "sleep">} cx
 * @param {OpenedPull} pull
 * @param {boolean} focus
 */
async function show(cx, pull, focus) {
  const at = reavrAt(shared(REAVR_KEY), spaces(), pull.folder);
  if (at.tab) {
    if (focus) run("tab.select", { id: at.tab });
    return at.tab;
  }
  let space = at.space;
  let starter = null;
  if (!space) {
    const before = spaces().map((one) => one.id);
    const folder = home();
    run("space.new", { name: "Reavr", folder, machine: "", focus: false });
    const made = await until(cx, () => madeReavr(before, spaces()));
    if (!made) return null;
    space = made.id;
    starter = made.tabs[0].id;
    setShared(REAVR_KEY, { space, tabs: {} });
  }
  const tabs = () => spaces().find((one) => one.id === space)?.tabs ?? [];
  const had = tabs().map((one) => one.id);
  run("tab.new", pullTab(space, pull, focus));
  const tab = await until(
    cx,
    () => tabs().find((one) => !had.includes(one.id))?.id,
  );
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
      // One at a time, so two first reviews don't make two spaces.
      const opened = view.opening.then(() => show(cx, pull, dialog() !== null));
      view.opening = opened.catch(() => null);
      const tab = await opened.catch(() => null);
      if (tab && dialog() !== null) closeOverlay(dialog());
      else if (tab)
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
