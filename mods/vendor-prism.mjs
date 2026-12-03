// Writes mods/heelr-review/prism.js: Prism's core and one grammar for each language the
// review colours, as one ES module. `just vendor-prism` runs it. A mod has no package
// manager when it runs, and Prism's own files expect a global `Prism`, which a mod's
// module doesn't have, so they can't be copied as they are.
import { readFileSync, writeFileSync } from "node:fs";
import { fileURLToPath } from "node:url";

// Prism's files, in the order they're read: a grammar follows the ones it extends. The
// order is the `require` of each in Prism's components.json.
const PARTS = [
  "core",
  "clike",
  "markup",
  "javascript",
  "typescript",
  "jsx",
  "tsx",
  "csharp",
  "rust",
  "markdown",
  "css",
  "python",
  "json",
  "yaml",
  "toml",
  "bash",
  "powershell",
  "sql",
];

const PACKAGE = new URL("../node_modules/prismjs/", import.meta.url);

/** The file the mod imports. */
export const KEPT = fileURLToPath(
  new URL("heelr-review/prism.js", import.meta.url),
);

/** What `KEPT` holds for the Prism that package.json pins. */
export function bundle() {
  const read = (/** @type {string} */ name) =>
    readFileSync(new URL(name, PACKAGE), "utf8");
  const { version } = JSON.parse(read("package.json"));
  const licence = read("LICENSE")
    .trim()
    .split("\n")
    .map((line) => ` * ${line}`.trimEnd());
  return [
    "/*",
    ` * Prism ${version}, from https://prismjs.com/. Written by \`just vendor-prism\`: don't edit it.`,
    ` * It holds these files of the \`prismjs\` package: ${PARTS.map((part) => `prism-${part}.js`).join(", ")}.`,
    " *",
    ...licence,
    " */",
    ...PARTS.map((part) => read(`components/prism-${part}.js`)),
    "export default Prism;",
    "",
  ].join("\n");
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  writeFileSync(KEPT, bundle());
  console.log(`wrote ${KEPT}`);
}
