// A client for the few X11 requests that `window.mjs` makes, over the display's own socket,
// so a click or a key needs no library and no other program.

import { connect } from "node:net";

const KEY_PRESS = 2;
const KEY_RELEASE = 3;
const BUTTON_PRESS = 4;
const BUTTON_RELEASE = 5;
const MOTION = 6;
const FOCUS_IN = 9;
const WM_NAME = 39;

/** The X11 keysym of each key that `key` takes by name. */
const KEYSYMS = {
  Backspace: 0xff08,
  Tab: 0xff09,
  Enter: 0xff0d,
  Escape: 0xff1b,
  Esc: 0xff1b,
  Home: 0xff50,
  Left: 0xff51,
  Up: 0xff52,
  Right: 0xff53,
  Down: 0xff54,
  PageUp: 0xff55,
  PageDown: 0xff56,
  End: 0xff57,
  Delete: 0xffff,
  Space: 0x20,
};

/** The bits of a key event's state for each modifier. */
const MODIFIERS = { shift: 1, ctrl: 4, alt: 8 };

const pause = (ms) => new Promise((done) => setTimeout(done, ms));

/** A display, and the app's window on it. */
export class Display {
  #socket;
  #read = Buffer.alloc(0);
  #wake = () => {};
  #sequence = 0;

  /**
   * Connects to `name`, such as `:1`, and finds the window named `Herdr`.
   * @param {string} name
   */
  static async open(name) {
    const display = new Display();
    const number = name.match(/^:(\d+)/)?.[1];
    if (!number) throw new Error(`${name} isn't a display on this machine`);
    await display.#connect(`/tmp/.X11-unix/X${number}`);
    const window = await display.#named(display.root, "Herdr");
    if (!window) throw new Error(`no window named Herdr on ${name}`);
    display.window = window;
    return display;
  }

  async #connect(path) {
    this.#socket = connect(path);
    const failed = (error) => {
      this.failure = error ?? new Error("the display closed the connection");
      this.#wake();
    };
    this.#socket.on("error", failed);
    this.#socket.on("close", () => failed());
    this.#socket.on("data", (data) => {
      this.#read = Buffer.concat([this.#read, data]);
      this.#wake();
    });
    this.#socket.write(Buffer.from([0x6c, 0, 11, 0, 0, 0, 0, 0, 0, 0, 0, 0]));
    const head = await this.#take(8);
    const setup = await this.#take(head.readUInt16LE(6) * 4);
    if (head[0] !== 1) throw new Error(`the display refused: ${setup}`);
    this.keycodes = { first: setup[26], count: setup[27] - setup[26] + 1 };
    const vendor = Math.ceil(setup.readUInt16LE(16) / 4) * 4;
    const screen = 32 + vendor + setup[21] * 8;
    this.root = setup.readUInt32LE(screen);
    this.width = setup.readUInt16LE(screen + 20);
    this.height = setup.readUInt16LE(screen + 22);
    this.xtest = await this.#extension("XTEST");
    this.xkb = await this.#extension("XKEYBOARD");
    // The server ignores an XKB request from a client that hasn't said its version.
    await this.#ask(this.xkb, 0, Buffer.from([1, 0, 0, 0]));
  }

  async #take(length) {
    while (this.#read.length < length) {
      if (this.failure) throw this.failure;
      await new Promise((done) => (this.#wake = done));
    }
    const taken = this.#read.subarray(0, length);
    this.#read = this.#read.subarray(length);
    return taken;
  }

  #send(opcode, detail, body = Buffer.alloc(0)) {
    const head = Buffer.from([opcode, detail, 0, 0]);
    head.writeUInt16LE(1 + body.length / 4, 2);
    this.#socket.write(Buffer.concat([head, body]));
    this.#sequence = (this.#sequence + 1) & 0xffff;
  }

  /** Sends a request and gives its reply, passing over events. */
  async #ask(opcode, detail, body) {
    this.#send(opcode, detail, body);
    for (;;) {
      const head = await this.#take(32);
      if (head[0] === 0)
        throw new Error(`X error ${head[1]} from request ${head[10]}`);
      if (head[0] !== 1) continue;
      const rest = await this.#take(head.readUInt32LE(4) * 4);
      if (head.readUInt16LE(2) === this.#sequence)
        return Buffer.concat([head, rest]);
    }
  }

  async #extension(name) {
    const body = Buffer.alloc(4 + Math.ceil(name.length / 4) * 4);
    body.writeUInt16LE(name.length, 0);
    body.write(name, 4, "latin1");
    const reply = await this.#ask(98, 0, body);
    if (!reply[8]) throw new Error(`the display has no ${name}`);
    return reply[9];
  }

  async #named(window, name) {
    const property = await this.#ask(20, 0, words(window, WM_NAME, 0, 0, 64));
    const length = property.readUInt32LE(16);
    if (property.toString("utf8", 32, 32 + length) === name) return window;
    const tree = await this.#ask(15, 0, words(window));
    for (let child = 0; child < tree.readUInt16LE(16); child++) {
      const found = await this.#named(tree.readUInt32LE(32 + child * 4), name);
      if (found) return found;
    }
    return null;
  }

  /** Waits until the server has done each request so far. */
  async settle() {
    await this.#ask(43, 0);
  }

  async #fake(type, detail, x = 0, y = 0) {
    const body = Buffer.alloc(32);
    body[0] = type;
    body[1] = detail;
    body.writeInt16LE(x, 20);
    body.writeInt16LE(y, 22);
    this.#send(this.xtest, 2, body);
    await this.settle();
  }

  /** Where a place in the window is on the display. It throws when that's off the display. */
  async place(x, y) {
    const place = await this.#ask(40, 0, words(this.window, this.root, 0));
    const left = Math.round(place.readInt16LE(12) + x);
    const top = Math.round(place.readInt16LE(14) + y);
    // The display would move the pointer to its edge, and the click would hit something else.
    if (left < 0 || top < 0 || left >= this.width || top >= this.height)
      throw new Error(`${x},${y} is off the display: make the window smaller`);
    return [left, top];
  }

  /** Moves the pointer to a place in the window, as a shot at the same size shows it. */
  async move(x, y) {
    this.check();
    const [left, top] = await this.place(x, y);
    await this.#fake(MOTION, 0, left, top);
    await pause(120);
  }

  /** Throws once `signal` names a signal, so what's held is released before the script ends. */
  check() {
    if (this.signal) throw new Error(`${this.signal} ended it`);
  }

  /**
   * Presses a button, does `held`, and releases the button however that ends, because the
   * display keeps it down after its client leaves.
   */
  async press(number, held = async () => {}) {
    this.check();
    try {
      await this.#fake(BUTTON_PRESS, number);
      await pause(50);
      await held();
    } finally {
      await this.#fake(BUTTON_RELEASE, number);
      await pause(50);
    }
  }

  /** Tells the app its window is active, because a hidden one never is. */
  async focus() {
    const event = Buffer.alloc(32);
    event[0] = FOCUS_IN;
    event[1] = 3;
    event.writeUInt32LE(this.window, 4);
    this.#send(25, 0, Buffer.concat([words(this.window, 1 << 21), event]));
    await this.settle();
    await pause(80);
  }

  async #keymap() {
    const { first, count } = this.keycodes;
    const reply = await this.#ask(101, 0, Buffer.from([first, count, 0, 0]));
    const each = reply[1];
    const codes = new Map();
    for (let at = 0; at < count; at++) {
      for (const shift of [0, 1]) {
        const keysym = reply.readUInt32LE(32 + (at * each + shift) * 4);
        if (keysym && !codes.has(keysym))
          codes.set(keysym, { code: first + at, shift });
      }
    }
    return codes;
  }

  /**
   * Presses one key: a character, or a name in `KEYSYMS`, after any of `Ctrl+`, `Shift+`,
   * and `Alt+` in any case. `Page Down` can have its space, as Help writes it.
   * @param {string} name
   */
  async key(name) {
    this.check();
    const parts = name.length > 1 ? name.split(/\+(?=.)/) : [name];
    const last = parts.pop().replace(/(?<=.) /g, "");
    const keysym =
      KEYSYMS[last] ?? (last.length === 1 ? last.codePointAt(0) : 0);
    this.codes ??= await this.#keymap();
    const key = this.codes.get(keysym);
    if (!key) throw new Error(`no key for ${last}`);
    let state = key.shift;
    for (const part of parts.map((it) => it.toLowerCase())) {
      if (!MODIFIERS[part]) throw new Error(`no modifier ${part}`);
      state |= MODIFIERS[part];
    }
    try {
      this.#modifiers(state);
      for (const type of [KEY_PRESS, KEY_RELEASE]) {
        const event = Buffer.alloc(32);
        event[0] = type;
        event[1] = key.code;
        event.writeUInt32LE(Date.now() & 0x7fffffff, 4);
        event.writeUInt32LE(this.root, 8);
        event.writeUInt32LE(this.window, 12);
        event.writeUInt16LE(state, 28);
        event[30] = 1;
        this.#send(25, 0, Buffer.concat([words(this.window, type - 1), event]));
        await this.settle();
        await pause(20);
      }
    } finally {
      // The display keeps a lock after its client leaves, as it does a button.
      this.#modifiers(0);
      await this.settle();
    }
  }

  /** Locks the modifiers in `state` and no others, because XTEST's own are dropped. */
  #modifiers(state) {
    const body = Buffer.alloc(12);
    body.writeUInt16LE(0x100, 0);
    body[2] = MODIFIERS.shift | MODIFIERS.ctrl | MODIFIERS.alt;
    body[3] = state;
    this.#send(this.xkb, 5, body);
  }

  async resize(width, height) {
    this.#send(12, 0, words(this.window, 0b1100, width, height));
    await this.settle();
    // The app lays its views out again after this, so an earlier click would miss.
    await pause(800);
  }

  close() {
    this.#socket.removeAllListeners("close");
    this.#socket.end();
  }
}

/** Numbers as the 32-bit words of a request. */
function words(...numbers) {
  const body = Buffer.alloc(numbers.length * 4);
  numbers.forEach((number, at) => body.writeUInt32LE(number, at * 4));
  return body;
}
