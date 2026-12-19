// The panel's mark is the brand's favicon without its tile, so the dog draws straight on
// the panel in any theme, while a browser's tab keeps the tile. The two are separate files,
// and this fails when their drawings drift apart, such as a fix to one and not the other.

import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { join } from "node:path";
import { test } from "node:test";

const BRAND = join(
  import.meta.dirname,
  "..",
  "website",
  "pages",
  "assets",
  "brand",
);

/** The favicon's tile: the one line that fills the rounded square behind the dog. */
const TILE = '<rect width="512" height="512" fill="#F4EFE6"/>\n';

test("the panel's mark is the favicon without its tile, and nothing else differs", () => {
  const favicon = readFileSync(join(BRAND, "favicon.svg"), "utf8");
  const mark = readFileSync(join(BRAND, "panel-mark.svg"), "utf8");

  assert.equal(favicon.split(TILE).length, 2, "the favicon has one tile line");
  assert.equal(mark, favicon.replace(TILE, ""));
});
