// Looks for words in what is on the screen. Accents may be left out.
import { fold } from "./logic";

/** Some text, and what separates it from the text before: nothing, a space, or the end of a line. */
export type Piece = { text: string; before: "" | " " | "\n" };

/** All the text without accents. For each letter: how it is written, the piece it comes from, and its place there. */
export type Index = { text: string; written: string[]; pieces: number[]; places: number[] };

const known = new Map<string, string>();

/** Text is long, but has few different letters. */
function plain(char: string): string {
  let letters = known.get(char);
  if (letters === undefined) known.set(char, (letters = fold(char)));
  return letters;
}

export function indexed(pieces: Piece[]): Index {
  const letters: string[] = [];
  const index: Index = { text: "", written: [], pieces: [], places: [] };
  const add = (letter: string, written: string, piece: number, place: number) => {
    for (let at = 0; at < letter.length; at += 1) {
      letters.push(letter[at]!);
      index.written.push(letter.length === 1 ? written : letter[at]!);
      index.pieces.push(piece);
      index.places.push(place);
    }
  };
  const blank = () => letters.length === 0 || letters.at(-1) === " " || letters.at(-1) === "\n";
  pieces.forEach(({ text, before }, piece) => {
    if (before === "\n" ? letters.length > 0 : before && !blank()) add(before, before, piece, 0);
    let place = 0;
    for (const char of text) {
      const letter = plain(char);
      if (/\s/.test(char)) {
        if (!blank()) add(" ", " ", piece, place);
      } else if (letter) add(letter, char.toLowerCase(), piece, place);
      // An accent of its own belongs to the letter before.
      else if (index.written.length > 0) index.written.push((index.written.pop()! + char).normalize("NFC"));
      place += char.length;
    }
  });
  index.text = letters.join("");
  return index;
}

/** More places than anyone goes through. */
export const MOST = 2000;

/** The first and the last letter of each place with the words. Accents count when they are given, unless nothing is found with them. */
export function placesOf({ text, written }: Index, wanted: string): [number, number][] {
  const typed = wanted.normalize("NFC").toLowerCase().replace(/\s+/g, " ").trim();
  const words = fold(typed);
  const found: [number, number][] = [];
  for (let at = words ? text.indexOf(words) : -1; at >= 0; at = text.indexOf(words, at + words.length)) found.push([at, at + words.length - 1]);
  const exact = typed === words ? [] : found.filter(([first, last]) => written.slice(first, last + 1).join("") === typed);
  return (exact.length > 0 ? exact : found).slice(0, MOST);
}

/** What can be read in a part of the page. */
export type Sight = { nodes: Text[]; index: Index };

/** These do not end a line. */
const INLINE = new Set(["A", "B", "BUTTON", "CODE", "DEL", "EM", "I", "INS", "MARK", "Q", "S", "SMALL", "SPAN", "STRONG", "SUB", "SUP", "U"]);
/** Buttons over the text, what the user is typing, and what is only drawn to measure it or a second time. */
const SKIPPED = ".pager, .ask, .over, .again, .measure, textarea, .origin, [data-lines] .label";

function lineOf(node: Node): Element {
  let line = node.parentElement!;
  while (INLINE.has(line.tagName)) line = line.parentElement!;
  return line;
}

export function read(root: Element): Sight {
  const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT | NodeFilter.SHOW_ELEMENT, (node) =>
    node instanceof Element && node.matches(SKIPPED) ? NodeFilter.FILTER_REJECT : NodeFilter.FILTER_ACCEPT,
  );
  const nodes: Text[] = [];
  const pieces: Piece[] = [];
  let line: Element | null = null;
  let broken = false;
  while (walker.nextNode()) {
    const node = walker.currentNode;
    if (!(node instanceof Text)) {
      broken ||= node.nodeName === "BR";
      continue;
    }
    const own = lineOf(node);
    nodes.push(node);
    pieces.push({ text: node.data, before: own !== line ? "\n" : broken ? " " : "" });
    line = own;
    broken = false;
  }
  return { nodes, index: indexed(pieces) };
}

function rangeOf({ nodes, index: { pieces, places } }: Sight, first: number, last: number): Range {
  const end = nodes[pieces[last]!]!;
  const range = document.createRange();
  range.setStart(nodes[pieces[first]!]!, places[first]!);
  range.setEnd(end, pieces[last + 1] === pieces[last] ? places[last + 1]! : end.length);
  return range;
}

export const rangesOf = (sight: Sight, wanted: string): Range[] => placesOf(sight.index, wanted).map(([first, last]) => rangeOf(sight, first, last));

/** Only the letters and digits, with their places. Spaces and signs are not the same in a table, in what was copied from it, and in its text. */
export type Letters = { text: string; places: number[] };

const LETTER = /^[\p{L}\p{N}]$/u;
const lettersOf = (text: string) =>
  text
    .normalize("NFC")
    .toLowerCase()
    .replace(/[^\p{L}\p{N}]+/gu, "");

export function spelled({ written }: Index): Letters {
  const places = written.flatMap((letter, place) => (LETTER.test(letter) ? [place] : []));
  return { text: places.map((place) => written[place]).join(""), places };
}

/** The first and the last letter of the first place with these words, from one of the letters on. */
export function placeWith({ text }: Letters, words: string, from = 0): [number, number] | null {
  const wanted = lettersOf(words);
  const first = wanted ? text.indexOf(wanted, from) : -1;
  return first < 0 ? null : [first, first + wanted.length - 1];
}

/** Where each of these stands. The next one is looked for below the last one when they are in order. */
export function rangesWith(root: Element, all: string[], ordered = false): (Range | null)[] {
  const sight = read(root);
  const letters = spelled(sight.index);
  let from = 0;
  return all.map((words) => {
    const place = placeWith(letters, words, from);
    if (!place) return null;
    if (ordered) from = place[1] + 1;
    return rangeOf(sight, letters.places[place[0]]!, letters.places[place[1]]!);
  });
}

/** Some words on the screen, or all that was made of a line. */
export type Spot = Range | Element;
const elementAt = (spot: Spot): Element => (spot instanceof Range ? spot.startContainer.parentElement! : spot);

/** Tells a view that something which it hides is wanted. */
export const REVEAL = "reveal";

/** Brings a place into sight, and opens what hides it. */
export function reveal(spot: Spot) {
  const at = elementAt(spot);
  for (let box = at.closest("details"); box; box = box.parentElement!.closest("details")) {
    if (!box.querySelector(":scope > summary")?.contains(at)) box.open = true;
  }
  at.dispatchEvent(new Event(REVEAL, { bubbles: true }));
  at.scrollIntoView({ block: "center", inline: "nearest" });
  // A paragraph can be longer than the window.
  const box = at.closest(".grid, .body, .messages");
  if (!box) return;
  const [place, frame] = [spot.getBoundingClientRect(), box.getBoundingClientRect()];
  if (place.top < frame.top || place.bottom > frame.bottom) box.scrollBy({ top: place.top - frame.top - frame.height / 2 });
}

/** What a heading says. In Word, its number stands before it. */
const titleOf = (heading: Element) => {
  const number = heading.querySelector(".label")?.textContent ?? "";
  return heading.textContent.slice(number.length).trim();
};

/** The first place in a chapter with these words, or with as many of them as stand there without something in between. */
export function seek(root: Element, chapter: string, words: string): Range | null {
  const sight = read(root);
  const [title, all] = [fold(chapter), words.split(/\s+/).filter(Boolean)];
  const heading = [...root.querySelectorAll("h1, h2, h3, h4, h5, h6")].find((one) => title && fold(titleOf(one)).startsWith(title));
  const below = (range: Range) => !heading || Boolean(heading.compareDocumentPosition(range.startContainer) & Node.DOCUMENT_POSITION_FOLLOWING);
  for (let count = all.length; count > 0; count = Math.min(count - 1, Math.floor(count * 0.8))) {
    const found = rangesOf(sight, all.slice(0, count).join(" "));
    if (found.length > 0) return found.find(below) ?? found[0]!;
  }
  return heading ? (rangesOf(sight, chapter)[0] ?? null) : null;
}

/** Whether a line is about an id. It may have a number before it, as headings do. */
export function isAbout(line: string, id: string): boolean {
  const text = line.trim().replace(/^[\d.]+\s+/, "");
  return Boolean(id) && text.startsWith(id) && !/^[-_.]?[\p{L}\p{N}]/u.test(text.slice(id.length));
}

/** The chapter or the row of a table that is about an id. What has none is a chapter with that name. */
export function spotAbout(root: Element, { id, name }: { id: string; name: string }): Spot | null {
  const headings = [...root.querySelectorAll("h1, h2, h3, h4, h5, h6")];
  if (!id) return headings.find((one) => titleOf(one).startsWith(name)) ?? null;
  const spot = [...headings, ...root.querySelectorAll("tr")].find((one) => isAbout(one.textContent, id));
  // The pages of a PDF have neither.
  return spot ?? rangesWith(root, [id + name])[0] ?? rangesWith(root, [id])[0]!;
}

/** Shows for a moment where the user has been brought. */
export function flash(spot: Spot) {
  const at = elementAt(spot);
  const line = at.closest("tr") ?? at.closest("li, p, .line, h1, h2, h3, h4, h5, h6") ?? at;
  line.animate([{ backgroundColor: "#ffd85c99" }, { backgroundColor: "#ffd85c00" }], { duration: 2500, easing: "ease-in" });
}

/** The place closest to what the user is reading. */
export function nearest(ranges: Range[], root: Element): number {
  const frame = root.getBoundingClientRect();
  const middle = frame.top + frame.height / 2;
  let [closest, least] = [0, Infinity];
  ranges.forEach((range, index) => {
    const { top, height } = range.getBoundingClientRect();
    const distance = Math.abs(top - middle);
    // Hidden text has no height.
    if (height > 0 && distance < least) [closest, least] = [index, distance];
  });
  return closest;
}
