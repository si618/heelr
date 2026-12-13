// Renders each SVG under assets/ in its light and its dark colours, to PNGs in the folder
// given as the first argument. `just diagrams` runs it.
//
// resvg reads neither CSS variables nor `prefers-color-scheme`, so this script resolves
// them first: it takes the variables declared outside the `@media (prefers-color-scheme:
// dark)` block for light, lets the ones inside it win for dark, and writes each value in
// place of its `var()`. It also names fonts for the CSS generic families resvg doesn't
// know, `system-ui` and `ui-monospace`, after the ones a browser would use on each platform.
import { mkdirSync, readdirSync, readFileSync, writeFileSync } from "node:fs";
import { basename, join } from "node:path";
import { Resvg } from "@resvg/resvg-js";

const assets = new URL("./", import.meta.url);
const out = process.argv[2];
if (!out) {
  throw new Error("Give the folder to write the PNGs to.");
}

/** What resvg reads in place of each family it doesn't know: the first one installed wins. */
const families = {
  "system-ui":
    '"Segoe UI", "SF Pro Text", "Helvetica Neue", "Noto Sans", "DejaVu Sans", "Liberation Sans", Cantarell',
  "ui-monospace":
    '"Cascadia Mono", "SF Mono", Menlo, "Noto Sans Mono", "DejaVu Sans Mono", "Liberation Mono"',
};

/**
 * The `@media (prefers-color-scheme: dark) { ... }` block in `svg`, with its braces.
 * @param {string} svg
 * @returns {string}
 */
function darkBlock(svg) {
  const start = svg.indexOf("@media (prefers-color-scheme: dark)");
  if (start < 0) {
    return "";
  }
  let depth = 0;
  for (let i = svg.indexOf("{", start); i < svg.length; i++) {
    if (svg[i] === "{") depth++;
    if (svg[i] === "}") depth--;
    if (depth === 0) {
      return svg.slice(start, i + 1);
    }
  }
  throw new Error("The dark block has no closing brace.");
}

/**
 * The CSS variables `css` declares, by name.
 * @param {string} css
 * @returns {Map<string, string>}
 */
function variables(css) {
  return new Map(
    [...css.matchAll(/(--[\w-]+)\s*:\s*([^;}]+)/g)].map(([, name, value]) => [
      name,
      value.trim(),
    ]),
  );
}

/**
 * `svg` in one colour scheme, with every `var()` replaced by its value.
 * @param {string} svg
 * @param {"light" | "dark"} scheme
 * @param {string} file
 * @returns {string}
 */
function resolve(svg, scheme, file) {
  const dark = darkBlock(svg);
  const light = dark ? svg.replace(dark, "") : svg;
  const values = variables(light);
  if (scheme === "dark") {
    for (const [name, value] of variables(dark)) values.set(name, value);
  }
  return light
    .replace(/var\((--[\w-]+)\)/g, (_, name) => {
      const value = values.get(name);
      if (value === undefined) {
        throw new Error(`${file} uses ${name}, which it doesn't declare.`);
      }
      return value;
    })
    .replace(/\b(system-ui|ui-monospace)\b/g, (family) => families[family]);
}

mkdirSync(out, { recursive: true });
const files = readdirSync(assets).filter((file) => file.endsWith(".svg"));
for (const file of files) {
  const svg = readFileSync(new URL(file, assets), "utf8");
  for (const scheme of /** @type {const} */ (["light", "dark"])) {
    const png = new Resvg(resolve(svg, scheme, file), {
      font: { loadSystemFonts: true, defaultFontFamily: "sans-serif" },
    })
      .render()
      .asPng();
    const path = join(out, `${basename(file, ".svg")}-${scheme}.png`);
    writeFileSync(path, png);
    console.log(path);
  }
}
