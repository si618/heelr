// A stand-in for the Herdr app, so Node can run a mod's REAL main.js.
//
// It follows mods/types/herdr/*.d.ts (herdr-app c915328, `just app-types-released`):
// - `shared()` / `setShared()` are "persisted", go through JSON, and re-render every mod.
// - `localStorage` is one store for each mod, and every copy of that mod uses it.
// - "Hiding a copy or switching tabs does not close it": its timers and tasks go on, and only
//   what's on screen is rendered (heelr-review/main.js, `drawnAt`).
// - "Closing a mod copy cancels its pending calls": a task of a closed copy never carries on.
// - `close()` runs as a copy closes. A crash (`kill`) runs nothing.
// - `cx.notify()` throws in a render (docs/findings.md:88).
// - `exec` rejects at its time limit with the app's words, which `ranOut` in heelr-review and
//   `triesNext` in heelr-clean both match: "... took longer than ... and was stopped".
// Time is fake: `advance(ms)` runs what's due.
import { AsyncLocalStorage } from "node:async_hooks";
import { registerHooks } from "node:module";
import { pathToFileURL } from "node:url";
import path from "node:path";

const here = import.meta.dirname;
const stubs = { "gpui-kit": "gpui-kit.mjs", "gpui-base": "gpui-base.mjs", herdr: "herdr.mjs" };
registerHooks({
  resolve(name, context, next) {
    if (stubs[name]) return { url: pathToFileURL(path.join(here, stubs[name])).href, shortCircuit: true, format: "module" };
    return next(name, context);
  },
  load(url, context, next) {
    // The mods are ES modules, in a repository whose package.json doesn't say so.
    return next(url, url.includes("/mods/heelr") ? { ...context, format: "module" } : context);
  },
});

export const MODS = path.resolve(process.env.MODS ?? "../../../../mods");
export const als = new AsyncLocalStorage();
/** The running app. A restart makes another with the same disk. */
export let app = null;

const settle = async () => {
  for (let n = 0; n < 60; n++) await new Promise((done) => setImmediate(done));
};

let clock = 1_800_000_000_000;
Date.now = () => clock;

export class App {
  /** @param {{ shared: Map<string, string>, storage: Map<string, Map<string, string>> }} [disk] */
  constructor(disk = { shared: new Map(), storage: new Map() }) {
    this.disk = disk;
    this.views = [];
    this.due = [];
    this.spaces = [];
    this.terminals = [];
    this.execs = [];
    this.commands = [];
    this.notices = [];
    this.next = 1;
    /** What a program answers: ({ command, args, options }) => { code, stdout, stderr } or "never". */
    this.answer = () => ({ code: 0, stdout: "", stderr: "" });
    app = this;
  }

  at(ms, act, view) {
    const job = { when: clock + ms, act, view, off: false, id: this.next++ };
    this.due.push(job);
    return job;
  }

  async settle() {
    await settle();
    // The app draws what asked to be drawn, and only what's on screen.
    for (let n = 0; n < 50; n++) {
      const dirty = this.views.filter((view) => view.dirty && view.onScreen && !view.closed);
      if (dirty.length === 0) return;
      for (const view of dirty) this.render(view);
      await settle();
    }
    throw new Error("the views never stop asking to be drawn");
  }

  async advance(ms) {
    const end = clock + ms;
    await this.settle();
    for (;;) {
      const [job] = this.due.filter((one) => one.when <= end && !one.off && !one.view?.closed).sort((a, b) => a.when - b.when || a.id - b.id);
      if (!job) break;
      this.due.splice(this.due.indexOf(job), 1);
      clock = Math.max(clock, job.when);
      job.act();
      await this.settle();
    }
    clock = end;
    await this.settle();
  }

  context(view, phase) {
    const task = (run) => als.run(view, () => Promise.resolve().then(run)).catch((error) => { view.errors.push(error); });
    const cx = {
      notify: () => {
        if (view.rendering) throw new Error("cx.notify() in a render");
        view.dirty = true;
      },
      stop_propagation: () => { cx.stopped = true; },
      spawn: (body) => { task(() => body(this.context(view, "task"))); return { cancel() {}, is_done: () => false }; },
      sleep: (ms = 0) => new Promise((done) => this.at(ms, done, view)),
      timer: {
        after: (ms, act) => { const job = this.at(ms, () => als.run(view, () => act(this.context(view, "task"))), view); return { cancel: () => { job.off = true; } }; },
        every: (ms, act) => {
          const step = () => { als.run(view, () => act(this.context(view, "task"))); this.at(ms, step, view); };
          this.at(ms, step, view);
        },
      },
      focus_handle: () => {
        const handle = { focus: () => { if (view.rendering) throw new Error("focus in a render"); view.focus?.blurred?.(); view.focus = handle; }, is_focused: () => view.focus === handle };
        return handle;
      },
      bind_keys: () => {},
      open_url: () => {},
      write_to_clipboard: () => {},
    };
    return cx;
  }

  /** Opens a copy of a mod: a node of the layout, a tab, or an overlay. */
  async open(mod, props = {}, onScreen = true) {
    const { default: View } = await import(pathToFileURL(path.join(MODS, mod, "main.js")).href);
    const view = { mod, props, onScreen, closed: false, dirty: true, errors: [], tree: null, id: this.next++, focus: null, app: this };
    this.views.push(view);
    als.run(view, () => {
      view.it = new View(props);
      view.it.init(props, this.context(view, "init"));
    });
    await this.settle();
    return view;
  }

  render(view) {
    view.dirty = false;
    view.rendering = true;
    try {
      view.tree = als.run(view, () => view.it.render(this.context(view, "render")));
    } finally {
      view.rendering = false;
    }
  }

  /** Every mod renders again when a shared value, a space, or a terminal changes. */
  changed() {
    for (const view of this.views) view.dirty = true;
  }

  /** The app closes a copy: `close()` runs, and its tasks never carry on. */
  async close(view) {
    if (view.closed) return;
    await als.run(view, () => view.it.close?.(this.context(view, "task")));
    view.closed = true;
    this.views.splice(this.views.indexOf(view), 1);
    await this.settle();
  }

  /** The app or the machine goes down: nothing runs, and what's on disk stays. */
  kill() {
    for (const view of this.views) view.closed = true;
    this.views = [];
    return new App(this.disk);
  }

  /** Overlays: a dialog or a popup is a copy of a mod whose props name its overlay. */
  overlay(spec) {
    const id = `overlay-${this.next++}`;
    this.overlays ??= new Map();
    const opened = this.open(spec.mod, { ...spec.props, overlay: id });
    this.overlays.set(id, { spec, opened });
    return id;
  }

  /** Closing an overlay the app doesn't have does nothing. */
  unlay(id) {
    const one = this.overlays?.get(id);
    this.overlays?.delete(id);
    one?.opened.then((view) => this.close(view));
  }

  /** The view of the one overlay that shows `view`, or null. */
  async overlayOf(name) {
    for (const { spec, opened } of this.overlays?.values() ?? []) if (spec.props?.view === name) return opened;
    return null;
  }

  /** The app commands a mod runs that these scripts need. */
  run(name, args) {
    this.commands.push({ name, args });
    if (name === "space.select") this.show(args.id);
  }

  show(id) {
    for (const space of this.spaces) space.active = space.id === id;
    this.changed();
  }

  // ---- what a person does and sees ----
  async click(view, id, event = {}) {
    const el = find(view.tree, (one) => one.calls.id?.[0] === id || one.args?.id === id);
    if (!el) throw new Error(`nothing on screen has the id ${id}: ${ids(view.tree).join(", ")}`);
    const act = el.calls.on_click;
    if (!act) throw new Error(`${id} takes no click`);
    als.run(view, () => act[0](event, this.context(view, "event")));
    await this.settle();
  }

  async hover(view, id, over) {
    const el = find(view.tree, (one) => one.calls.id?.[0] === id);
    als.run(view, () => el.calls.on_hover[0](over, this.context(view, "event")));
    await this.settle();
  }

  async key(view, id, key, modifiers = {}) {
    const el = find(view.tree, (one) => one.calls.id?.[0] === id);
    const none = { control: false, alt: false, shift: false, platform: false, ...modifiers };
    als.run(view, () => el.calls.on_key_down[0]({ key, modifiers: none }, this.context(view, "event")));
    await this.settle();
    als.run(view, () => el.calls.on_key_up?.[0]({ key, modifiers: none }, this.context(view, "event")));
    await this.settle();
  }

  async item(view, list, key) {
    const el = find(view.tree, (one) => one.args?.id === list);
    als.run(view, () => el.calls.on_item_click[0](key, this.context(view, "event")));
    await this.settle();
  }
}

/** Every element under `el`, itself first. */
export function* all(el) {
  if (!el || typeof el !== "object") return;
  if (!el.kids) return;
  yield el;
  for (const kid of el.kids) yield* all(kid);
  for (const drawn of "drawn" in el ? el.drawn() : []) yield* all(drawn);
}
export const find = (tree, is) => { for (const el of all(tree)) if (is(el)) return el; return null; };
export const ids = (tree) => [...all(tree)].map((el) => el.calls.id?.[0]).filter(Boolean);
/** All the text on a view's screen, in order. */
export function text(tree) {
  const said = [];
  const walk = (el) => {
    if (typeof el === "string" || typeof el === "number") return void said.push(String(el));
    if (!el?.kids) return;
    if (el.kind === "markdown") said.push(el.args.text);
    el.kids.forEach(walk);
    ("drawn" in el ? el.drawn() : []).forEach(walk);
  };
  walk(tree);
  return said.join(" | ");
}
