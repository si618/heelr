// Makes the `heelr` layout in a Herdr app home, from what the app ships there. The layout
// is the app's `main` with the `heelr` panel docked beside the shown tab, and a `Heelr`
// button in the tab bar that hides and shows it. Both are made from the installed app's
// own files, so they follow the app's version, and this repository holds no copy of them.
//
// The app replaces its own layouts and mods on every start, and docks no mod into a layout
// it ships, so the layout and the tab bar are copies under Heelr's names. `just
// install-layouts` runs this again after the app updates.
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { join } from "node:path";
import { pathToFileURL } from "node:url";

/** The layout's name, and the id of the node that holds the panel. */
export const LAYOUT = "heelr";
/** The copy of the app's tab bar that has the `Heelr` button. */
export const TABS = "heelr-tabs";

/**
 * Every node of a layout's tree.
 * @param {any} node
 * @returns {any[]}
 */
function nodes(node) {
  return [node, ...(node.children ?? []).flatMap(nodes)];
}

/**
 * The `heelr` layout, from the app's `main`: the panel is the last node of the row that
 * holds the shown tab, a second copy of it is one line under the list of spaces, and the
 * tab bar is Heelr's copy. Throws when `main` has no such row, no tab bar, or no list of
 * spaces, because the app's layout then isn't the one this was written for.
 * @param {any} main The app's `layouts/main.json`, parsed.
 */
export function withPanel(main) {
  const layout = structuredClone(main);
  const row = nodes(layout).find(
    (node) =>
      node.type === "row" &&
      (node.children ?? []).some(
        (/** @type {any} */ child) => child.content?.tab === "active",
      ),
  );
  if (!row)
    throw new Error("the app's main layout has no row with the shown tab");
  const bar = nodes(layout).find((node) => node.content?.mod === "tabs");
  if (!bar) throw new Error("the app's main layout has no tab bar");
  bar.content.mod = TABS;
  const lists = nodes(layout).find((node) =>
    (node.children ?? []).some(
      (/** @type {any} */ child) => child.content?.mod === "spaces",
    ),
  );
  if (!lists) throw new Error("the app's main layout has no list of spaces");
  const after =
    lists.children.findIndex(
      (/** @type {any} */ child) => child.content?.mod === "spaces",
    ) + 1;
  // One line under the spaces that says how much waits. A click hides or shows the panel.
  lists.children.splice(after, 0, {
    id: LINE,
    type: "block",
    size: { px: 30 },
    content: { mod: "heelr", props: { line: true } },
  });
  row.children.push({
    id: LAYOUT,
    type: "block",
    size: { px: 400 },
    min: 300,
    max: 900,
    content: { mod: "heelr" },
  });
  return layout;
}

// The app's tab bar draws its window buttons last, after `Files` and `Changes`.
const BEFORE = ".when(w?.buttons,";
// What the button reads from the tab bar's own code.
const NEEDS = [
  "const root = layout()",
  "function find(",
  "const stop = ",
  "svg(",
];
// The button's icon, a drover's dog, which `just install-mods` copies with the panel.
const ICON = "mods/heelr/heelr.svg";
// The node that holds the sidebar's line, as `mods/heelr/logic.js` names it.
const LINE = `${LAYOUT}-line`;

const BUTTON = `.child((() => {
        // Heelr's button: it hides and shows the layout's \`${LAYOUT}\` node.
        // The sidebar's line hides itself in a space heelr has nothing in, and the app
        // starts a mod only once its node shows. So the line is shown once, to start it.
        if (!this.heelrLine) { this.heelrLine = true; run("layout.show", { id: "${LINE}" }); }
        const panel = find(root, "${LAYOUT}"), on = panel && !panel.hidden;
        return h_flex().id("panel-${LAYOUT}").h(26).px(8).gap(5).flex_none().items_center().rounded(6)
          .text_size(12).bg(on ? t.selected : t.chrome).text_color(on ? t.foreground : t.muted)
          .hover(s => s.bg(t.hover)).on_mouse_down("left", stop)
          .on_click(() => run("layout.toggle", { id: "${LAYOUT}" }))
          .child(svg("${ICON}").size(14)).child("Heelr");
      })())
      `;

/**
 * The app's tab bar with a `Heelr` button after `Changes`. Throws when the tab bar isn't
 * the one this was written for, so an app update never installs a broken copy.
 * @param {string} source The app's `mods/tabs/main.js`.
 */
export function withButton(source) {
  const missing = [BEFORE, ...NEEDS].filter((text) => !source.includes(text));
  if (missing.length > 0 || source.split(BEFORE).length !== 2) {
    throw new Error(
      `the app's tab bar has changed, so the Heelr button can't be added: ${missing.join(", ") || BEFORE}`,
    );
  }
  return source.replace(BEFORE, `${BUTTON}${BEFORE}`);
}

/**
 * Writes the layout and the tab bar into `home`, replacing the copies there.
 * @param {string} home A Herdr app home, such as `~/.config/herdr-app`.
 */
export function install(home) {
  const main = JSON.parse(
    readFileSync(join(home, "layouts", "main.json"), "utf8"),
  );
  const tabs = join(home, "mods", "tabs");
  const bar = withButton(readFileSync(join(tabs, "main.js"), "utf8"));
  const layout = withPanel(main);

  mkdirSync(join(home, "mods", TABS), { recursive: true });
  writeFileSync(join(home, "mods", TABS, "main.js"), bar);
  writeFileSync(
    join(home, "mods", TABS, "mod.json"),
    readFileSync(join(tabs, "mod.json")),
  );
  writeFileSync(
    join(home, "layouts", `${LAYOUT}.json`),
    `${JSON.stringify(layout, null, 2)}\n`,
  );
}

if (import.meta.url === pathToFileURL(process.argv[1] ?? "").href) {
  const home = process.argv[2];
  if (!home) {
    console.error("usage: node layouts/install.mjs <the Herdr app home>");
    process.exit(2);
  }
  try {
    install(home);
    console.log(`installed the ${LAYOUT} layout in ${home}`);
  } catch (error) {
    console.error(`install-layouts: ${/** @type {Error} */ (error).message}`);
    process.exit(1);
  }
}
