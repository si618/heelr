// A round as `heelr review diff --json` prints one, in the shapes of mods/types/heelr.d.ts.
export const row = (kind, old, now, text) => ({ kind, old, new: now, text, findings: [], comments: [] });
export const file = (path, rows, extra = {}) => ({
  path, old_path: null, status: "modified", binary: false, whole: false, held: false, too_large: false,
  digest: `${path}@1`, lines: 200, rows,
  added: rows.filter((one) => one.kind === "added").length,
  deleted: rows.filter((one) => one.kind === "removed").length,
  ...extra,
});
export const change = (path, lines = 2) =>
  file(path, [
    row("hunk", null, null, `@@ -1,1 +1,${lines + 1} @@`),
    row("context", 1, 1, "// one"),
    ...Array.from({ length: lines }, (_, at) => row("added", null, at + 2, `let n${at} = ${at};`)),
  ]);
export const diff = (files, extra = {}) => ({
  schema: 1, space: "sp1", worktree: "contoso", pull: null, description: null, brief: null, round: 1,
  rounds: [], base: "b", old_commit: "c", merged_note: null, held_back_note: null, snapshot: "s",
  files, threads: [], reading: [], ended: [], read_by: [], unplaced: [], after: null,
  standing: { line: "nothing to decide", status: null },
  finish: { round: 1, groups: [], button: { approves: true, label: "Approve round 1" }, outcome: "the run is approved", stamp: "ab12" },
  waiting: [], waited: [], layout: "unified", colours: "green-red", settings_error: null, ...extra,
});
export const contoso = { id: "sp1", name: "contoso", machine: null, folder: "/work/contoso", active: true };
