// The outline of a document that is not written yet, as the user changes it before the AI writes.
import { t } from "./i18n";
import type { Section } from "./api";
import { oneLine } from "./logic";

/** A section on the screen. One that is `out` will not be written, and can be taken back. */
export type Row = Section & { id: number; out: boolean };

export const rowsOf = (sections: Section[]): Row[] => sections.map((section, id) => ({ ...section, id, out: false }));

/** Deeper headings have no numbers. */
const DEEPEST = 3;

/** The place after the last section that belongs to the one at `at`. */
export function endOf(rows: Row[], at: number): number {
  const end = rows.findIndex((row, index) => index > at && row.level <= rows[at]!.level);
  return end < 0 ? rows.length : end;
}

/** The numbers that the headings get. What is left out has none. */
export function numbersOf(rows: Pick<Row, "level" | "out">[]): string[] {
  let count: number[] = [];
  return rows.map(({ level, out }) => {
    if (out) return "";
    count = Array.from({ length: level }, (_, index) => (count[index] ?? 0) + (index === level - 1 ? 1 : 0));
    return count.join(".");
  });
}

/** Leaves a section out or takes it back, and those below it as well. Nothing is taken back without what it belongs to. */
export function toggled(rows: Row[], at: number): Row[] {
  const out = !rows[at]!.out;
  const end = endOf(rows, at);
  let { level } = rows[at]!;
  const above = rows.map(() => false);
  for (let index = at - 1; index >= 0 && !out; index--) {
    if (rows[index]!.level >= level) continue;
    level = rows[index]!.level;
    above[index] = true;
  }
  return rows.map((row, index) => (above[index] || (index >= at && index < end) ? { ...row, out } : row));
}

/** Where the section at `from` can go with those below it: before which rows, or at the end. No section ends up below nothing. */
export function placesFor(rows: Row[], from: number): number[] {
  const { level } = rows[from]!;
  const end = endOf(rows, from);
  const places = Array.from({ length: rows.length + 1 }, (_, to) => to).filter((to) => to <= from || to >= end);
  return places.filter((to) => {
    const [before, after] = [rows[to === end ? from - 1 : to - 1], rows[to === from ? end : to]];
    return (!after || after.level <= level) && (before?.level ?? 0) >= level - 1;
  });
}

/** Puts a section and those below it before the row at `to`. */
export function moved(rows: Row[], from: number, to: number): Row[] {
  const end = endOf(rows, from);
  if (to >= from && to <= end) return rows;
  const block = rows.slice(from, end);
  return rows.toSpliced(from, block.length).toSpliced(to > from ? to - block.length : to, 0, ...block);
}

/** The next place for a section above or below its own. */
export function nextPlace(rows: Row[], from: number, down: boolean): number | null {
  const places = placesFor(rows, from);
  return (down ? places.find((to) => to > endOf(rows, from)) : places.findLast((to) => to < from)) ?? null;
}

/** Whether a section can become a part of the one above it, or stop being a part of something. */
export function canShift(rows: Row[], at: number, step: 1 | -1): boolean {
  const { level } = rows[at]!;
  if (step < 0) return level > 1;
  return at > 0 && rows[at - 1]!.level >= level && rows.slice(at, endOf(rows, at)).every((row) => row.level < DEEPEST);
}

/** Moves a section and those below it to another level. */
export function shifted(rows: Row[], at: number, step: 1 | -1): Row[] {
  const end = endOf(rows, at);
  return rows.map((row, index) => (index >= at && index < end ? { ...row, level: row.level + step } : row));
}

/** Whether a section can have parts of its own. */
export const canHold = ({ level }: Row) => level < DEEPEST;

/** Puts an empty section below the one at `at`: beside it, or as a part of it. */
export function added(rows: Row[], at: number, within = false): Row[] {
  const id = Math.max(-1, ...rows.map((row) => row.id)) + 1;
  const level = at < 0 ? 1 : rows[at]!.level + (within ? 1 : 0);
  return rows.toSpliced(at < 0 ? rows.length : endOf(rows, at), 0, { id, title: "", level, note: "", out: false });
}

/** Takes away a section that the user has added, with those below it. */
export const dropped = (rows: Row[], at: number): Row[] => rows.toSpliced(at, endOf(rows, at) - at);

const tidy = ({ title, note, level }: Section): Section => ({ title: oneLine(title), level, note: oneLine(note) });

/** What will be written. */
export const keptOf = (rows: Row[]): Section[] => rows.filter(({ out, title }) => !out && title.trim()).map(tidy);

export const isChanged = (sections: Section[], rows: Row[]) => JSON.stringify(keptOf(rows)) !== JSON.stringify(sections.map(tidy));

/** What the user sends back. An outline that has not changed is not repeated. */
export function approval(document: string, sections: Section[], rows: Row[]): string {
  if (!isChanged(sections, rows)) return t("Viết {0} theo dàn ý này.", document);
  const kept = keptOf(rows);
  const numbers = numbersOf(kept.map(({ level }) => ({ level, out: false })));
  const lines = kept.map(({ title, note, level }, at) => `${"  ".repeat(level - 1)}${numbers[at]}${level === 1 ? "." : ""} ${title}${note ? `: ${note}` : ""}`);
  return t("Viết {0} theo dàn ý tôi đã sửa:\n{1}", document, lines.join("\n"));
}

/** What the parts of a document are called. */
export const partName = (document: string) => (/\.xlsx$/i.test(document) ? "sheet" : /\.pptx$/i.test(document) ? "slide" : t("mục"));
