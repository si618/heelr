// The keys a mod's source handles, for each mod's test that its `KEYS` declares every one.
// It's no mod's file, so `just install-mods` leaves it out.

// The names `KEYS` gives the keys the app names otherwise.
/** @type {Record<string, string>} */
const NAMES = {
  escape: "esc",
  pagedown: "page down",
  pageup: "page up",
};

/**
 * Each key name the sources compare a key with, as the app names it: `escape`, `f`, or
 * `pagedown`. A comparison with `typeof` isn't one.
 * @param {string[]} sources
 */
export function handledKeys(sources) {
  const found = new Set();
  const compared =
    /(?<!typeof )\b(?:event\.key|key)\s*[!=]==\s*"([^"]+)"|keystroke:\s*"([^"]+)"/g;
  for (const source of sources)
    for (const match of source.matchAll(compared))
      found.add(match[1] ?? match[2]);
  return [...found].sort();
}

/**
 * The keys the sources handle that `keys` doesn't declare. A label such as `Ctrl+F / Cmd+F`
 * declares `ctrl`, `f`, and `cmd`. `ignore` holds what a source compares that isn't a key,
 * such as the key of a list's row.
 * @param {string[]} sources
 * @param {[string, string][]} keys A mod's `KEYS`.
 * @param {string[]} [ignore]
 */
export function undeclared(sources, keys, ignore = []) {
  const listed = new Set(
    keys.flatMap(([label]) =>
      label
        .split(" / ")
        .flatMap((key) => key.split("+"))
        .map((key) => key.trim().toLowerCase()),
    ),
  );
  return handledKeys(sources).filter(
    (key) => !ignore.includes(key) && !listed.has(NAMES[key] ?? key),
  );
}
