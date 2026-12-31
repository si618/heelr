// Heelr Debug: the mark on the news a search opened moves to another piece as news arrives.
// Run: node --test mods-8.test.mjs
import assert from "node:assert/strict";
import { test } from "node:test";
import { App, all, text } from "./harness/app.mjs";

const news = (run, kind, detail, at) => ({ run, kind, label: kind, detail, address: "t4", at });

test("the news a match opened stays marked when more news arrives", async () => {
  const app = new App();
  app.spaces = [{ id: "sp1", name: "contoso", machine: null, folder: "/work/contoso", active: true }];
  const told = [news("fix-anchors", "failed", "cargo test failed", 5), news("add-login", "started", "work sent", 4)];
  app.answer = ({ args }) =>
    args[0] === "status"
      ? { stdout: JSON.stringify({ schema: 1, space: "sp1", state: "up", terminals: [], inbox: [], news: told, leftovers: 0 }) }
      : args.includes("--search")
        ? { stdout: JSON.stringify({ schema: 1, text: "cargo", matches: [], cut: null, unread: [] }) }
        : { code: 1, stderr: "Error: not in this script" };
  const dialog = await app.open("heelr-debug", {});
  await app.advance(200);
  dialog.it.search.type("cargo");
  await app.advance(1000);
  await app.click(dialog, "news-0");
  const marked = () => [...all(dialog.tree)].filter((el) => /^news-\d+$/.test(el.calls.id?.[0]) && el.calls.bg?.[0] === "#raised").map(text).join();
  console.log("a click on the match marks:", marked());
  assert.match(marked(), /cargo test failed/);
  told.unshift(news("add-search", "ready", "ready for you", 6)); // Heelr gives the newest first.
  await app.advance(6000);
  console.log("after the next refresh, it marks:", marked());
  assert.match(marked(), /cargo test failed/, "docs/debug.md:49: a click on a match opens its section at that item, marked");
});
