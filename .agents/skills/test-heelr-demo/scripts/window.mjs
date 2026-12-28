// Sends clicks and keys to the app of a sample window: `node window.mjs <folder> <action>`.
// Each place is in pixels of the window, as a shot has it.

import { sampleEnv, stopUnlessRunning, stopWith } from "./env.mjs";
import { Display } from "./x11.mjs";

const USAGE = `node window.mjs <folder> <action>, where the action is one of:
  click <x> <y>              press the left button
  right <x> <y>              press the right button
  hover <x> <y>              move the pointer there
  drag <x> <y> <x> <y>       press at the first place and let go at the second
  wheel <x> <y> <steps>      scroll down, or up with a number under 0
  type <text>                type a line of text
  key <name>...              press keys: a character, Enter, Escape, Tab, Up, PageDown,
                             ctrl+Enter, shift+n
  size <width> <height>      resize the window`;

const LEFT = 1;
const RIGHT = 3;

const [folder, action, ...args] = process.argv.slice(2);

/** `count` numbers from the arguments. */
function numbers(count) {
  const read = args.map(Number);
  if (read.length !== count || !read.every(Number.isFinite)) stopWith(USAGE);
  return read;
}

const actions = {
  async click(display) {
    await press(display, LEFT);
  },
  async right(display) {
    await press(display, RIGHT);
  },
  async hover(display) {
    const [x, y] = numbers(2);
    await display.move(x, y);
  },
  async drag(display) {
    const [x, y, toX, toY] = numbers(4);
    await display.place(toX, toY);
    await display.move(x, y);
    let signal;
    for (const name of ["SIGINT", "SIGTERM", "SIGHUP"])
      process.once(name, () => (signal = name));
    // The display keeps a button down after its client leaves, so release it however this ends.
    try {
      await display.button(LEFT, true);
      for (let step = 1; step <= 8; step++) {
        if (signal) throw new Error(`${signal} ended the drag`);
        await display.move(
          x + ((toX - x) * step) / 8,
          y + ((toY - y) * step) / 8,
        );
      }
    } finally {
      await display.button(LEFT, false);
    }
  },
  async wheel(display) {
    const [x, y, steps] = numbers(3);
    await display.move(x, y);
    for (let step = 0; step < Math.abs(steps); step++) {
      await display.button(steps > 0 ? 5 : 4, true);
      await display.button(steps > 0 ? 5 : 4, false);
    }
  },
  async type(display) {
    for (const character of args.join(" ")) await display.key(character);
  },
  async key(display) {
    for (const name of args) {
      await display.key(name);
      await new Promise((done) => setTimeout(done, 250));
    }
  },
  async size(display) {
    const [width, height] = numbers(2);
    await display.resize(width, height);
  },
};

async function press(display, button) {
  const [x, y] = numbers(2);
  await display.move(x, y);
  await display.button(button, true);
  await display.button(button, false);
}

if (!folder || !Object.hasOwn(actions, action)) stopWith(USAGE);
const sample = sampleEnv(folder);
stopUnlessRunning(sample);
try {
  const display = await Display.open(sample.env.DISPLAY);
  await display.focus();
  await actions[action](display);
  display.close();
} catch (error) {
  stopWith(`window: ${error.message}`);
}
