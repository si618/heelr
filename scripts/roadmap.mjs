// `just roadmap` checks roadmap.yaml, and `just roadmap-event` checks that a pull request's
// description names real items. The second runs where no npm package is installed.

import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { fileURLToPath } from "node:url";

const FILE = fileURLToPath(new URL("../roadmap.yaml", import.meta.url));
const WHENS = ["now", "next", "later", "done", "dropped"];
const TEXTS = ["title", "why", "done-when"];
const FIELDS = ["id", "when", "finished", "issue", ...TEXTS];
const KEBAB = /^[a-z0-9]+(?:-[a-z0-9]+)*$/;

/**
 * The ids in the file's text, found without a YAML parser. `problemsIn` fails when the
 * parser finds others.
 * @param {string} text
 */
export function idsIn(text) {
  return [...text.matchAll(/^- id: (.*)$/gm)].map((match) => match[1]);
}

/** Whether a value is a day in the calendar, as YYYY-MM-DD. @param {unknown} value */
function isDate(value) {
  if (typeof value !== "string" || !/^\d{4}-\d{2}-\d{2}$/.test(value))
    return false;
  const date = new Date(`${value}T00:00:00Z`);
  // A day past the month's end is either invalid or rolls over to the next month.
  return !isNaN(date.getTime()) && date.toISOString().startsWith(value);
}

/**
 * What to change in one item.
 * @param {Record<string, unknown>} item
 */
function itemProblems(item) {
  const problems = [];
  const has = (/** @type {string} */ field) => Object.hasOwn(item, field);
  for (const field of Object.keys(item))
    if (!FIELDS.includes(field))
      problems.push(
        `remove the unknown field "${field}", or use one of ${FIELDS.join(", ")}`,
      );
  if (typeof item.id !== "string" || !KEBAB.test(item.id))
    problems.push(
      "give it an id of lowercase letters and digits, with a hyphen between words",
    );
  const known = WHENS.includes(/** @type {string} */ (item.when));
  if (!known) problems.push(`set when to one of ${WHENS.join(", ")}`);
  const needsDoneWhen = ["now", "next", "done"].includes(
    /** @type {string} */ (item.when),
  );
  for (const field of TEXTS) {
    if (!has(field)) {
      if (field !== "done-when") problems.push(`add ${field}`);
      else if (needsDoneWhen)
        problems.push(`add done-when, which an item that's ${item.when} needs`);
      continue;
    }
    const value = item[field];
    if (typeof value !== "string" || value.trim() === "" || /\n/.test(value))
      problems.push(`write ${field} as one line of text`);
  }
  const over = item.when === "done" || item.when === "dropped";
  if (has("finished") && !isDate(item.finished))
    problems.push("write finished as a real date, YYYY-MM-DD");
  if (over && !has("finished"))
    problems.push(
      `add finished, the UTC date, because the item is ${item.when}`,
    );
  if (known && !over && has("finished"))
    problems.push(
      `remove finished, or set when to done or dropped: it's ${item.when}`,
    );
  if (
    has("issue") &&
    !(Number.isSafeInteger(item.issue) && Number(item.issue) > 0)
  )
    problems.push("write issue as the issue's number alone, such as 12");
  return problems;
}

/**
 * Each thing to change in the file, with the item it's in.
 * @param {string} text
 * @param {(text: string) => unknown} parse js-yaml's `load`
 * @returns {string[]}
 */
export function problemsIn(text, parse) {
  let items;
  try {
    items = parse(text);
  } catch (error) {
    return [`fix the YAML: ${error.message}`];
  }
  if (!Array.isArray(items) || items.length === 0)
    return ["write the file as one list of items"];
  const problems = [];
  const seen = new Set();
  items.forEach((item, index) => {
    const place = `item ${index + 1}`;
    if (item === null || typeof item !== "object" || Array.isArray(item)) {
      problems.push(`${place}: write it as fields, starting with "- id:"`);
      return;
    }
    const name = item.id === undefined ? place : `${place}, ${item.id}`;
    for (const problem of itemProblems(item))
      problems.push(`${name}: ${problem}`);
    if (item.id !== undefined && seen.has(item.id))
      problems.push(`${name}: change its id, which an earlier item has`);
    seen.add(item.id);
  });
  if (problems.length > 0) return problems;
  // From here every id is text, so an item that differs is one that's laid out otherwise.
  const plain = idsIn(text);
  const at = items.findIndex(({ id }, index) => plain[index] !== id);
  if (at !== -1)
    return [
      `item ${at + 1}, ${items[at].id}: start it with "- id: ${items[at].id}" and nothing else on the line, with no indent`,
    ];
  return [];
}

/**
 * The lines of a description whose `Roadmap:` names no item, counted from 1. A line with
 * anything but one word shaped as an id, in either case, is prose.
 * @param {string} description
 * @param {string[]} ids
 */
export function unknownIn(description, ids) {
  return description.split(/\r\n|\r|\n/).flatMap((line, index) => {
    const named = /^roadmap:\s*([a-z0-9]+(?:-[a-z0-9]+)*)\s*$/i.exec(line);
    return named && !ids.includes(named[1]) ? [index + 1] : [];
  });
}

/**
 * Runs a check, prints what to change, and returns the exit code.
 * @param {string[]} args none for the file, or `--event` and GitHub's event file
 */
export async function main(args) {
  const event = args[0] === "--event" && args.length === 2;
  if (args.length > 0 && !event) {
    console.error("usage: roadmap.mjs [--event <GitHub's event file>]");
    return 2;
  }
  let problems;
  try {
    const text = readFileSync(FILE, "utf8");
    if (event) {
      const { pull_request: pull } = JSON.parse(
        readFileSync(resolve(args[1]), "utf8"),
      );
      // A stranger writes the description and the log is public, so this names the line alone.
      problems = unknownIn(pull?.body ?? "", idsIn(text)).map(
        (line) =>
          `the pull request's description:${line}: name an item's id from roadmap.yaml, as "Roadmap: <id>", or remove the line`,
      );
    } else {
      const { load } = await import("js-yaml");
      problems = problemsIn(text, load).map((one) => `roadmap.yaml: ${one}`);
    }
  } catch (error) {
    // JSON.parse quotes the text it can't read, so an event's error says less.
    console.error(
      `roadmap: ${event ? "can't read the event file or roadmap.yaml" : error.message}`,
    );
    return 2;
  }
  for (const problem of problems) console.log(problem);
  if (problems.length > 0) return 1;
  console.log("roadmap: nothing to change");
  return 0;
}

if (import.meta.main) process.exitCode = await main(process.argv.slice(2));
