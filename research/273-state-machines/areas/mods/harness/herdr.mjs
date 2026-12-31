import { als, app } from "./app.mjs";
const store = () => als.getStore();
export const props = () => store().props;
export const spaces = () => app.spaces.map((one) => ({ ...one, tabs: one.tabs ?? [] }));
export const terminals = () => app.terminals;
export const panes = () => [];
export const agents = () => [];
export const focused = () => null;
export const window = () => ({ visible: true, active: true });
export const settings = () => ({ zoom: 1, font_size: 14, font_family: "Mono" });
export const theme = () => new Proxy({}, { get: (_, name) => `#${String(name)}` });
export const home = () => "/home/ada";
export const shared = (key) => JSON.parse(app.disk.shared.get(key) ?? "null");
export const setShared = (key, value) => { app.disk.shared.set(key, JSON.stringify(value ?? null)); app.changed(); return null; };
export const run = (name, args = {}) => { app.run(name, args); return null; };
export const notify = (one) => { app.notices.push(one); return "n1"; };
export const pickFolder = async () => null;
export const openOverlay = (spec) => app.overlay(spec);
export const closeOverlay = (id) => { app.unlay(id); return null; };
/** Settles once the program answers, or rejects at its time limit. A closed copy never hears. */
export const exec = (command, args = [], options = {}) => {
  const view = store();
  const call = { command, args, options, at: Date.now(), mod: view?.mod };
  app.execs.push(call);
  const mine = app;
  return new Promise((done, fail) => {
    const limit = options.timeout ?? 30000;
    const { after = 20, ...result } = mine.answer(call);
    if (result.missing) return void mine.at(5, () => fail(new Error(`${command}: not found`)), view);
    if (after >= limit) return void mine.at(limit, () => fail(new Error(`${command} took longer than ${limit / 1000}s and was stopped`)), view);
    mine.at(after, () => done({ code: 0, stdout: "", stderr: "", ...result }), view);
  });
};
Object.defineProperty(globalThis, "localStorage", { configurable: true, get() {
  const { mod } = store();
  if (!app.disk.storage.has(mod)) app.disk.storage.set(mod, new Map());
  const kept = app.disk.storage.get(mod);
  return { getItem: (key) => kept.get(key) ?? null, setItem: (key, value) => void kept.set(key, String(value)), removeItem: (key) => void kept.delete(key) };
} });
