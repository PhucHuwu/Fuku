// What is different between two versions of a document, and what it says when some of that is taken back.
import { diffArrays } from "diff";
import { t } from "./i18n";

export type Piece = { text: string; mark: "added" | "removed" | null };

/** No parts for lines that are left out because nothing changed there. */
export type Change = {
  mark: "added" | "removed" | "changed" | null;
  parts: Piece[];
  /** Lines with the same number can only be taken back together. */
  unit: number | null;
};

/** A line of the newer text, from 1, that is different. Or the one next to which something is gone. */
export type Place = { unit: number; line: number; gone: boolean };

export type Comparison = {
  /** Empty when nothing is different. */
  changes: Change[];
  /** How many places are different. */
  units: number;
  places: Place[];
  /** The newer text without some of what is different. */
  without: (units: ReadonlySet<number>) => string;
};

/** A line of Markdown or LaTeX as people read it. */
export function readable(line: string, latex: boolean): string {
  if (latex) {
    return line
      .replace(/\\(?:sub)*(?:section|paragraph)\*?\{(.*?)\}(?:\\label\{.*?\})?/g, "$1")
      .replace(/\\(?:textbf|textit|emph|texttt)\{([^{}]*)\}/g, "$1")
      .replace(/\s*\\\\(?:\s*\\hline)?\s*$/, "")
      .replace(/^\s*\\item\s*/, "• ")
      .replace(/([^\\])\s*&\s*/g, "$1 | ")
      .replace(/\\([%&_#$])/g, "$1")
      .replace(/\[\[([^\]]+)\]\]/g, "($1)")
      .trim();
  }
  return line
    .replace(/^#+\s+/, "")
    .replace(/^\s*\|\s*|\s*\|\s*$/g, "")
    .replace(/<br\s*\/?>/gi, " / ")
    .replace(/\*\*/g, "")
    .replace(/\[\[([^\]]+)\]\]/g, "($1)")
    .replace(/^\[TOC\]$/i, `(${t("Mục lục")})`)
    .trim();
}

/** A line that people see. */
type Line = {
  /** As it is written, with what belongs to it: the sign above a diagram, or the line below the head of a table. */
  raw: string;
  shown: string;
  /** The empty lines below it. */
  gap: string[];
  /** The number of the diagram that it is part of. */
  block: number | null;
  /** Where it stands in the text, from 1. */
  number: number;
};

const FENCE = /^\s*```/;
const EMPTY = /^[\s:-]*$/;
const UNDER_HEAD = /^[\s|:-]+$/;
const DRAWN =
  "usecase|flowchart|states|context|functions|dataflow|sequence|entities|classes|screens|deployment|wireframe|chart|gantt|mindmap|grid|tikzpicture|forest|ganttchart|code";
const BEGIN = new RegExp(String.raw`\\begin\{(?:${DRAWN})\}`);
const END = new RegExp(String.raw`\\end\{(?:${DRAWN})\}`);

function linesOf(text: string, latex: boolean): Line[] {
  const lines: Line[] = [];
  /** What stands above the next line and belongs to it. */
  let above: string[] = [];
  let [inside, count] = [false, 0];
  for (const [at, raw] of text.split("\n").entries()) {
    const last = lines.at(-1);
    if (!latex && FENCE.test(raw)) {
      inside = !inside;
      if (inside) count += 1;
      if (!inside && above.length === 0 && last) last.raw += `\n${raw}`;
      else above.push(raw);
    } else if (EMPTY.test(raw)) {
      if (above.length > 0) above.push(raw);
      else last?.gap.push(raw);
    } else if (!latex && !inside && last && UNDER_HEAD.test(raw)) last.raw += `\n${raw}`;
    else {
      if (latex && BEGIN.test(raw)) [inside, count] = [true, count + 1];
      lines.push({ raw: [...above, raw].join("\n"), shown: readable(raw, latex), gap: [], block: inside ? count : null, number: at + 1 });
      above = [];
      if (latex && END.test(raw)) inside = false;
    }
  }
  const last = lines.at(-1);
  if (last) last.raw = [last.raw, ...above].join("\n");
  return lines;
}

/** A line of either text or of both. The places are missing where a text does not have it. */
type Row = { before: number | null; after: number | null; mark: Change["mark"]; parts: Piece[]; unit: number | null };

const words = (line: string) => line.split(/(\s+)/);

/** What two lines have in common, or nothing when that is too little for one line that was changed. */
function changedParts(old: string, now: string): Piece[] | null {
  const parts = diffArrays(words(old), words(now)).map((part): Piece => ({ text: part.value.join(""), mark: part.added ? "added" : part.removed ? "removed" : null }));
  const kept = parts.filter((part) => !part.mark).reduce((sum, part) => sum + part.text.length, 0);
  return kept * 3 > Math.min(old.length, now.length) ? parts : null;
}

/** How much of the words of two lines is the same, from 0 to 1. */
function likeness(one: Map<string, number>, other: Map<string, number>): number {
  const size = (all: Map<string, number>) => [...all].reduce((sum, [word, times]) => sum + word.length * times, 0);
  const same = [...one].reduce((sum, [word, times]) => sum + word.length * Math.min(times, other.get(word) ?? 0), 0);
  return same / Math.max(1, size(one), size(other));
}

/** Comparing each line with each other one takes too long for more than this. */
const MOST_PAIRS = 20_000;

/** Which of the removed lines became which of the added ones, in their order. */
function pairs(removed: string[], added: string[]): [number, number][] {
  if (removed.length * added.length > MOST_PAIRS) return removed.slice(0, added.length).map((_, index) => [index, index]);
  const counted = (line: string) => {
    const all = new Map<string, number>();
    for (const word of line.split(/\s+/)) all.set(word, (all.get(word) ?? 0) + 1);
    return all;
  };
  const [old, now] = [removed.map(counted), added.map(counted)];
  const common = old.map((one) => now.map((other) => likeness(one, other)));
  /** The best that is possible with the lines from here on. */
  const best = Array.from({ length: old.length + 1 }, () => new Float64Array(now.length + 1));
  for (let row = old.length - 1; row >= 0; row -= 1) {
    for (let column = now.length - 1; column >= 0; column -= 1) {
      best[row]![column] = Math.max(best[row + 1]![column]!, best[row]![column + 1]!, best[row + 1]![column + 1]! + common[row]![column]!);
    }
  }
  const found: [number, number][] = [];
  for (let row = 0, column = 0; row < old.length && column < now.length; ) {
    if (best[row]![column] === best[row + 1]![column]) row += 1;
    else if (best[row]![column] === best[row]![column + 1]) column += 1;
    else found.push([row++, column++]);
  }
  return found;
}

/** A row of a table and an item of a list, first in Markdown and then in LaTeX. */
const KINDS = [/^\s*\|[^\n]*$/, /^\s*(?:[-*+]|\d+[.)])\s[^\n]*$/, /\\\\(?:\s*\\hline)?\s*$/, /^\s*\\item\b/];

/** Whether these lines are all rows of a table, or all items of a list. Each of them means something without the others. */
const alike = (lines: Line[]) => KINDS.some((kind) => lines.every(({ raw }) => kind.test(raw)));

const NEAR = 2;
/** Milliseconds to look for lines that stayed the same. A long document that was written anew has nearly none. */
const LONGEST = 400;

/** What is different between two versions of a document. */
export function compare(before: string, after: string, latex = false): Comparison {
  const [old, now] = [linesOf(before, latex), linesOf(after, latex)];
  const rows: Row[] = [];
  let units = 0;
  /** Lines that were only removed or only added. */
  const alone = (from: number[], to: number[]) => {
    const each = alike([...from.map((at) => old[at]!), ...to.map((at) => now[at]!)]);
    const whole = (line: Line, mark: "added" | "removed", place: Pick<Row, "before" | "after">) => {
      rows.push({ ...place, mark, parts: [{ text: line.shown, mark: null }], unit: units });
      if (each) units += 1;
    };
    from.forEach((at) => whole(old[at]!, "removed", { before: at, after: null }));
    to.forEach((at) => whole(now[at]!, "added", { before: null, after: at }));
    if (!each && from.length + to.length > 0) units += 1;
  };
  let [first, second] = [0, 0];
  const [olds, news] = [old, now].map((lines) => lines.map(({ shown }) => shown)) as [string[], string[]];
  const steps = diffArrays(olds, news, { timeout: LONGEST }) ?? [
    { value: olds, removed: true, added: false },
    { value: news, removed: false, added: true },
  ];
  for (let at = 0; at < steps.length; ) {
    if (!steps[at]!.added && !steps[at]!.removed) {
      for (const text of steps[at]!.value) rows.push({ before: first++, after: second++, mark: null, parts: [{ text, mark: null }], unit: null });
      at += 1;
      continue;
    }
    let [removed, added]: [number[], number[]] = [[], []];
    for (; steps[at]?.added || steps[at]?.removed; at += 1) {
      for (const _ of steps[at]!.value) steps[at]!.added ? added.push(second++) : removed.push(first++);
    }
    const shown = (lines: Line[], places: number[]) => places.map((place) => lines[place]!.shown);
    let [from, to] = [0, 0];
    for (const [row, column] of pairs(shown(old, removed), shown(now, added))) {
      const [before, after] = [removed[row]!, added[column]!];
      const parts = changedParts(old[before]!.shown, now[after]!.shown);
      if (!parts) continue;
      alone(removed.slice(from, row), added.slice(to, column));
      rows.push({ before, after, mark: "changed", parts, unit: units++ });
      [from, to] = [row + 1, column + 1];
    }
    alone(removed.slice(from), added.slice(to));
  }
  const count = joinBlocks(rows, old, now);
  return {
    changes: count > 0 ? shortened(rows) : [],
    units: count,
    places: placesOf(rows, now),
    without: (dropped) => (dropped.size === 0 ? after : dropped.size === count ? before : written(rows, old, now, dropped)),
  };
}

/** Half of a change to a diagram makes no sense, so all of it is one unit. Numbers the units from 0 and returns how many there are. */
function joinBlocks(rows: Row[], old: Line[], now: Line[]): number {
  /** What a line is part of. Whatever has a line in common belongs together. */
  const parts = ({ before, after, unit }: Row): string[] => {
    const [one, other] = [before === null ? null : old[before]!.block, after === null ? null : now[after]!.block];
    return [one !== null && `before ${one}`, other !== null && `after ${other}`, unit !== null && `unit ${unit}`].filter((part) => part !== false);
  };
  const groups = new Map<string, number>();
  rows.forEach((row, index) => {
    const own = parts(row);
    const [first = index, ...others] = new Set(own.map((part) => groups.get(part)).filter((group) => group !== undefined));
    if (others.length > 0) for (const [part, group] of groups) if (others.includes(group)) groups.set(part, first);
    own.forEach((part) => groups.set(part, first));
  });
  const numbers = new Map<number, number>();
  const group = (row: Row) => groups.get(parts(row)[0] ?? "");
  for (const row of rows) if (row.mark && !numbers.has(group(row)!)) numbers.set(group(row)!, numbers.size);
  // The other lines of a diagram come from the same text as its changed ones.
  for (const row of rows) row.unit = numbers.get(group(row)!) ?? null;
  return numbers.size;
}

function placesOf(rows: Row[], now: Line[]): Place[] {
  /** The units with something to see in the newer text. */
  const there = new Set(rows.flatMap(({ mark, after, unit }) => (mark && after !== null ? [unit] : [])));
  const places: Place[] = [];
  /** The line that comes next in the newer text, or the last one at the end of it. */
  let next = now.at(-1)?.number;
  for (const { mark, after, unit } of rows.toReversed()) {
    if (after !== null) next = now[after]!.number;
    if (unit === null || !mark || next === undefined) continue;
    if (after !== null) places.push({ unit, line: next, gone: false });
    else if (!there.has(unit)) places.push({ unit, line: next, gone: true });
    there.add(unit);
  }
  return places.reverse();
}

/** The lines around what is different are enough to know where it is. */
function shortened(rows: Row[]): Change[] {
  const near = rows.map((_, index) => rows.slice(Math.max(0, index - NEAR), index + NEAR + 1).some((row) => row.mark));
  return rows.flatMap(({ mark, parts, unit }, index): Change[] => {
    if (near[index]) return [{ mark, parts, unit: mark && unit }];
    return near[index - 1] || index === 0 ? [{ mark: null, parts: [], unit: null }] : [];
  });
}

function written(rows: Row[], old: Line[], now: Line[], dropped: ReadonlySet<number>): string {
  const lines = rows.flatMap(({ before, after, unit }) => {
    const back = unit !== null && dropped.has(unit);
    const place = back ? before : after;
    return place === null ? [] : [{ before, after, back, line: (back ? old : now)[place]! }];
  });
  let text = "";
  lines.forEach((one, at) => {
    text += one.line.raw;
    const next = lines[at + 1];
    if (!next) return;
    const follows = (side: "before" | "after") => one[side] !== null && next[side] === one[side] + 1;
    let gap: string[];
    if (follows("after") && !(one.back && next.back && follows("before"))) gap = now[one.after!]!.gap;
    else if (follows("before")) gap = old[one.before!]!.gap;
    else {
      // These two never stood next to each other. An empty line would end a table.
      const above = (next.back ? old[next.before! - 1] : now[next.after! - 1])?.gap ?? [];
      const [short, long] = one.line.gap.length < above.length ? [one.line.gap, above] : [above, one.line.gap];
      gap = alike([one.line, next.line]) ? short : long;
    }
    text += `\n${gap.map((line) => `${line}\n`).join("")}`;
  });
  return `${text}\n`;
}
