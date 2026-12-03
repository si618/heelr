import assert from "node:assert/strict";
import { readFileSync } from "node:fs";
import { test } from "node:test";

import { bundle, KEPT } from "../vendor-prism.mjs";

test("prism.js holds the Prism that package.json pins, as `just vendor-prism` writes it", () => {
  const kept = readFileSync(KEPT, "utf8");

  assert.ok(
    kept === bundle(),
    "mods/heelr-review/prism.js is out of date: run `just vendor-prism`",
  );
  assert.match(kept, /^\/\*\n \* Prism 1\.30\.0, /);
  assert.match(kept, /\nexport default Prism;\n$/);
});
