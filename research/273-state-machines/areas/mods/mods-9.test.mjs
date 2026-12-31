// New Space: heelr's late answer about one folder is shown against the folder typed since.
// Run: node --test mods-9.test.mjs
import assert from "node:assert/strict";
import { test } from "node:test";
import { App } from "./harness/app.mjs";

test("what heelr said of one folder isn't said of the next", async () => {
  const app = new App();
  app.spaces = [{ id: "sp1", name: "contoso", machine: null, folder: "/work/contoso", active: true }];
  app.answer = ({ args }) => {
    if (args[0] === "playbook") return { stdout: JSON.stringify({ schema: 1, playbooks: [] }) };
    if (args.includes("--folder=/work/typo")) return { after: 400, code: 1, stderr: "Error: there's no folder /work/typo" };
    return { stdout: JSON.stringify({ schema: 1, settings: [] }) };
  };
  const dialog = await app.open("heelr-menu", { view: "space" });
  await app.advance(100);
  const { folder, name } = dialog.it;
  folder.type("/work/typo");
  name.focus(); // Leaving the box asks heelr about the folder.
  await app.advance(100);
  folder.focus();
  folder.type("/work/fabrikam"); // Fixed before heelr answered.
  await app.advance(1000);
  console.log(`folder: ${dialog.it.form.folder} · the dialog says: ${dialog.it.folderError}`);
  assert.equal(dialog.it.folderError, null, "logic.js:1070: what `heelr` said of the folder is marked until its value changes");
});
