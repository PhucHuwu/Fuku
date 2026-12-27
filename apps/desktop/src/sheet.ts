// Where the cells of an Excel sheet are, how much room their text takes, and which of them can be seen. Columns and rows
// are counted from 1, and all lengths are in points.
import type { BookCell, BookSheet, CellLook } from "./api";

/** The names that Excel has for columns: A, B, …, Z, AA. */
export function columnName(column: number): string {
  let name = "";
  for (let rest = column; rest > 0; rest = Math.floor((rest - 1) / 26)) name = String.fromCharCode(65 + ((rest - 1) % 26)) + name;
  return name;
}

/** Columns beside each other, or rows below each other. */
export type Axis = {
  count: number;
  /** Where one of them begins. The one behind the last begins where the last one ends. */
  start: (index: number) => number;
  /** The one at a place. */
  at: (place: number) => number;
};

/** The last number for which something is true, if it is true for all before it, too. */
function lastWith(from: number, to: number, isTrue: (index: number) => boolean): number {
  let [low, high] = [from, to];
  while (low < high) {
    const middle = Math.ceil((low + high) / 2);
    if (isTrue(middle)) low = middle;
    else high = middle - 1;
  }
  return low;
}

/** Most columns or rows have the usual size. `own` are the others with their sizes, in their order. */
export function axisOf(count: number, usual: number, own: [index: number, size: number][]): Axis {
  let shift = 0;
  /** How much further than usual the next one begins. */
  const shifts = own.map(([, size]) => (shift += size - usual));
  const start = (index: number) => {
    const before = lastWith(-1, own.length - 1, (at) => own[at]![0] < index);
    return (index - 1) * usual + (before < 0 ? 0 : shifts[before]!);
  };
  return { count, start, at: (place) => lastWith(1, count, (index) => start(index) <= place) };
}

/** With as many more as fill the room. */
export function filling(axis: Axis, room: number): Axis {
  if (axis.start(axis.count + 1) >= room) return axis;
  const count = lastWith(axis.count, axis.count + 2000, (index) => axis.start(index) < room);
  return { ...axis, count, at: (place) => lastWith(1, count, (index) => axis.start(index) <= place) };
}

/** Tells how wide a text is. */
export type Ruler = (text: string, look: CellLook) => number;

/** How many lines a text takes that is not wider than its room. */
export function linesOf(text: string, room: number, width: (text: string) => number): number {
  const lines = text.split("\n").map((line) => {
    if (width(line) <= room) return 1;
    const space = width(" ");
    let [count, used] = [1, 0];
    for (const word of line.split(" ")) {
      let wide = width(word);
      if (used > 0 && used + space + wide > room) [count, used] = [count + 1, 0];
      // A word that is wider than all of the room goes on in the next lines.
      for (; wide > room; wide -= room) count += 1;
      used += (used > 0 ? space : 0) + wide;
    }
    return count;
  });
  return lines.reduce((sum, count) => sum + count, 0);
}

/** Between a line of the grid and a text. */
export const ASIDE = 1.8;
/** For each step that a text is moved in. */
export const STEP = 6.75;

/** Rows about which nothing is said are as high as their highest text. */
function heightOf(cells: BookCell[], { widths, usual }: BookSheet, looks: CellLook[], isJoined: (column: number) => boolean, ruler: Ruler): number {
  let highest = usual;
  for (const [column, look, text] of cells) {
    const { size, wraps, turn, indent } = looks[look]!;
    if (!text || isJoined(column) || widths[column - 1] === 0) continue;
    // The usual row has a little more than the letters.
    const line = Math.max(size * 1.2 + 1.5, usual === 0 ? 0 : (usual * size) / 11);
    if (turn && turn !== 255) {
      const slope = Math.abs(Math.sin((turn * Math.PI) / 180));
      highest = Math.max(highest, Math.min(409, ruler(text, looks[look]!) * slope + line * (1 - slope) + 2 * ASIDE));
    } else if (wraps) {
      const room = (widths[column - 1] ?? 48) - 2 * ASIDE - indent * STEP;
      const count = linesOf(text, Math.max(room, size), (text) => ruler(text, looks[look]!));
      highest = Math.max(highest, Math.min(409, count * line));
    } else highest = Math.max(highest, line);
  }
  return highest;
}

/** Of a column about which nothing is said. */
const COLUMN = 48;
/** What is shown besides the columns and rows that hold something. */
const FREE = [1, 3] as const;

/** What a sheet looks like: where its columns and rows are, and what stands in them. */
export type Plan = { columns: Axis; rows: Axis; sheet: BookSheet; looks: CellLook[]; ruler: Ruler; covered: Map<number, [from: number, to: number][]> };

export function planOf(sheet: BookSheet, looks: CellLook[], ruler: Ruler): Plan {
  const last = Math.max(0, sheet.rows.at(-1)?.row ?? 0, ...sheet.joined.map(([, row]) => row), ...sheet.things.map(({ row }) => row + 15));
  /** For each row, the columns in it that are part of a larger cell. */
  const covered = new Map<number, [number, number][]>();
  for (const [column, row, across, down] of sheet.joined) {
    for (let at = row; at < row + down && at <= last; at += 1) {
      const areas = covered.get(at);
      if (areas) areas.push([column, column + across - 1]);
      else covered.set(at, [[column, column + across - 1]]);
    }
  }
  const heights = sheet.rows.map(({ row, height, cells }): [number, number] => {
    const areas = covered.get(row) ?? [];
    return [row, height ?? heightOf(cells, sheet, looks, (column) => areas.some(([from, to]) => from <= column && column <= to), ruler)];
  });
  return {
    columns: axisOf(
      Math.max(sheet.widths.length, ...sheet.things.map(({ column }) => column)) + FREE[0],
      COLUMN,
      sheet.widths.map((width, at) => [at + 1, width]),
    ),
    rows: axisOf(last + FREE[1], sheet.usual, heights),
    sheet,
    looks,
    ruler,
    covered,
  };
}

/** A part of a sheet, in points. */
export type Area = { left: number; top: number; right: number; bottom: number };
const meets = (one: Area, other: Area) => one.left < other.right && other.left < one.right && one.top < other.bottom && other.top < one.bottom;

/** A cell with its place. */
export type Item = Area & {
  column: number;
  row: number;
  cell: BookCell;
  /** Around it: top, right, bottom and left. */
  lines: CellLook["lines"];
  /** Whether it is made of several cells. */
  joined: boolean;
  /** Where its text is when that goes on over the empty cells beside it, and where the text begins. */
  over: { left: number; right: number; from: number } | null;
  /** What is shown for a number that does not fit. */
  marks: string | null;
};

function cellAt({ rows }: BookSheet, column: number, row: number): BookCell | undefined {
  const line = rows[lastWith(-1, rows.length - 1, (at) => rows[at]!.row <= row)];
  return line?.row === row ? line.cells.find(([own]) => own === column) : undefined;
}

/** A cell that is made of several ones. Each side has the line of the cell that is there. */
function joinedItem({ columns, rows, sheet, looks }: Plan, [column, row, across, down]: BookSheet["joined"][number], area: Area): Item | null {
  const place = { left: columns.start(column), top: rows.start(row), right: columns.start(column + across), bottom: rows.start(Math.min(row + down, rows.count + 1)) };
  const cell = meets(place, area) && cellAt(sheet, column, row);
  if (!cell) return null;
  const lines = (column: number, row: number) => looks[(cellAt(sheet, column, row) ?? cell)[1]]!.lines;
  const [first, right, bottom] = [lines(column, row), lines(column + across - 1, row), lines(column, row + down - 1)];
  return { ...place, column, row, cell, lines: [first[0], right[1], bottom[2], first[3]], joined: true, over: null, marks: null };
}

/** Text goes on over empty cells, and numbers that do not fit are not shown. */
function fitted({ columns, looks, ruler }: Plan, cells: BookCell[], index: number, areas: [number, number][]): Pick<Item, "over" | "marks"> {
  const [column, own, text] = cells[index]!;
  const look = looks[own]!;
  const [left, right] = [columns.start(column), columns.start(column + 1)];
  const aside = 2 * ASIDE + look.indent * STEP;
  const wide = text && !look.wraps && !look.turn && look.align !== "fill" ? ruler(text, look) + aside : 0;
  if (wide <= right - left) return { over: null, marks: null };
  if (look.number) return { over: null, marks: "#".repeat(Math.max(1, Math.floor((right - left - aside) / ruler("#", look)))) };
  const isFilled = ([, , text]: BookCell) => text !== "";
  const next = cells.slice(index + 1).find(isFilled);
  const before = cells.slice(0, index).findLast(isFilled);
  const ends = areas.filter(([from]) => from > column).map(([from]) => columns.start(from));
  const begins = areas.filter(([, to]) => to < column).map(([, to]) => columns.start(to + 1));
  const from = look.align === "right" ? right - wide : look.align === "center" ? (left + right - wide) / 2 : left;
  const over = {
    left: Math.max(before ? columns.start(before[0] + 1) : 0, from, ...begins),
    right: Math.min(next ? columns.start(next[0]) : Infinity, from + wide, ...ends),
    from,
  };
  return { over, marks: null };
}

/** The cells that can be seen in a part of the sheet. */
export function itemsIn(plan: Plan, area: Area): Item[] {
  const { columns, rows, sheet, looks, covered } = plan;
  const items = sheet.joined.flatMap((one) => joinedItem(plan, one, area) ?? []);
  const top = rows.at(area.top);
  for (let at = lastWith(-1, sheet.rows.length - 1, (at) => sheet.rows[at]!.row < top) + 1; at < sheet.rows.length; at += 1) {
    const { row, cells } = sheet.rows[at]!;
    const [top, bottom] = [rows.start(row), rows.start(row + 1)];
    if (top >= area.bottom) break;
    const areas = covered.get(row) ?? [];
    cells.forEach((cell, index) => {
      const [column, look] = cell;
      const [left, right] = [columns.start(column), columns.start(column + 1)];
      if (right <= left || bottom <= top || areas.some(([from, to]) => from <= column && column <= to)) return;
      const text = fitted(plan, cells, index, areas);
      const seen = { left: Math.min(left, text.over?.left ?? left), right: Math.max(right, text.over?.right ?? right), top, bottom };
      if (meets(seen, area)) items.push({ left, top, right, bottom, column, row, cell, lines: looks[look]!.lines, joined: false, ...text });
    });
  }
  return items;
}
