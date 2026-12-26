// The core speaks Vietnamese. What it says is put into the language of the user where it arrives, see `api.ts`.
import { CORE, NOTED } from "./core.en";
import { fill, language } from "./i18n";

const escape = (text: string) => text.replace(/[\\^$.*+?()[\]{}|]/g, "\\$&");

type Pattern = { fits: RegExp; words: string; order: number[] };

/** Those with the most words first, as others may fit, too. */
let patterns: Pattern[] | null = null;
const all = () =>
  (patterns ??= Object.entries(CORE)
    .filter(([text]) => /\{\d\}/.test(text))
    .map(([text, words]) => {
      const pieces = text.split(/\{\d\}/);
      const order = [...text.matchAll(/\{(\d)\}/g)].map(([, at]) => Number(at));
      return { fits: new RegExp(`^${pieces.map(escape).join("([^]*?)")}$`), words, order, length: pieces.join("").length };
    })
    .toSorted((a, b) => b.length - a.length));

const cache = new Map<string, string>();

/** What the core says, in English. Something that nobody has translated stays as it is, such as words of the user. */
export function english(text: string): string {
  const known = cache.get(text);
  if (known !== undefined) return known;
  const words = CORE[text] ?? among(text) ?? apart(text) ?? text;
  if (cache.size > 5000) cache.clear();
  cache.set(text, words);
  return words;
}

function among(text: string): string | null {
  if (text.includes("\n")) return null;
  for (const { fits, words, order } of all()) {
    const found = fits.exec(text);
    if (!found) continue;
    const values: string[] = [];
    order.forEach((at, index) => (values[at] = english(found[index + 1]!)));
    return fill(words, values);
  }
  return null;
}

/** Lines of a report, several problems in one line, and what stands behind a colon. */
function apart(text: string): string | null {
  for (const between of ["\n", "; ", ": ", ", "]) {
    if (!text.includes(between)) continue;
    const parts = text.split(between);
    const said = parts.map(english);
    if (said.some((part, index) => part !== parts[index])) return said.join(between);
  }
  const [, mark, line] = /^(- )(.+)$/.exec(text) ?? [];
  if (line) return mark + english(line);
  const [, title, count] = /^(.+) \((\d+)\):$/.exec(text) ?? [];
  if (title) return `${english(title)} (${count}):`;
  const [, whole, end] = /^(.+)([.:])$/.exec(text) ?? [];
  return whole ? english(whole) + end : null;
}

/** Notes from a file: only what the core has made of a correction, as the words of a reviewer are to stay. */
export function noted(text: string): string {
  if (language !== "en") return text;
  return NOTED.reduce((all, [from, to]) => all ?? (from.exec(text) ? text.replace(from, to) : null), null as string | null) ?? text;
}

/** Titles of conversations, which are mostly from the user. */
export const titled = (text: string) =>
  language === "en"
    ? text
        .replace(/^Cuộc trò chuyện mới$/, "New conversation")
        .replace(/ \(nhánh\)$/, " (branch)")
        .replace(/ \(phần đã bỏ\)$/, " (removed part)")
    : text;

/** For what the core has made up. */
export const core = (text: string) => (language === "en" ? english(text) : text);

const words = (text: string) => {
  const plain = text.trimEnd();
  return plain in CORE ? CORE[plain]! + text.slice(plain.length) : text;
};

/** For names that may also be from the user: only those that Fuku has given. */
export const named = (text: string) => (language === "en" ? words(text) : text);
