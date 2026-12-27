// Divides the text of a Word file into pages. The file only says where pages end when Word saved it last, which is
// different with other fonts. So the text is laid out first, and this decides what stands on which page.
import type { WordBlock, WordCell, WordLine, WordPiece, WordRow } from "./api";

/** The lower edge of a line of text, and where the next line begins: in which piece, and behind how many letters. */
export type Ending = { bottom: number; piece: number; letter: number };
/** What stands in a cell, and how much room is around it. */
export type TallCell = { blocks: Tall[]; around: number };
/** The cells are those of the row. */
export type TallRow = { height: number; cells: () => TallCell[] };
/** A block with its height. What is inside of it is only measured when it has to be divided. */
export type Tall = {
  block: WordBlock;
  /** With the spaces above and below. */
  height: number;
  /** How far pictures beside the text go down. */
  reach?: number;
  lines?: () => Ending[];
  rows?: () => TallRow[];
  /** Its place in the file. Only for the first part of a block. */
  at?: number;
};

type Parts = [Tall, Tall];
type Cut = [Tall[], Tall[]];

/** Of a paragraph on two pages, so many lines stand on each. */
const FEWEST = 2;
/** Lengths are rounded. */
const SLACK = 0.6;

const sum = (heights: number[]) => heights.reduce((sum, height) => sum + height, 0);

/** Where pieces are divided, some letters of a text go to the next page. */
function parted(pieces: WordPiece[], { piece, letter }: Ending): [WordPiece[], WordPiece[]] {
  const last = pieces[piece];
  if (last?.kind !== "text") return [pieces.slice(0, piece), pieces.slice(piece)];
  const part = (from: number, to?: number): WordPiece => ({ ...last, text: last.text.slice(from, to) });
  return [
    [...pieces.slice(0, piece), part(0, letter)],
    [part(letter), ...pieces.slice(piece + 1)],
  ];
}

function divideLine(tall: Tall, line: WordLine, room: number, forced: boolean): Parts | null {
  if (!tall.lines || (line.keep[1] && !forced)) return null;
  const ends = tall.lines();
  const fits = ends.filter(({ bottom }) => bottom <= room + SLACK).length;
  const count = forced ? Math.max(1, Math.min(fits, ends.length - 1)) : Math.min(fits, ends.length - FEWEST);
  if (count < (forced ? 1 : FEWEST) || ends.length < 2) return null;
  const end = ends[count - 1]!;
  const [above, below] = parted(line.pieces, end);
  const rest = ends.slice(count).map(({ bottom, piece, letter }) => ({
    bottom: bottom - end.bottom,
    piece: piece - end.piece,
    letter: piece === end.piece ? letter - end.letter : letter,
  }));
  return [
    { ...tall, block: { ...line, kind: "line", pieces: above, after: 0, goesOn: true }, height: end.bottom, lines: () => ends.slice(0, count) },
    {
      block: { ...line, kind: "line", pieces: below, lines: null, before: 0, first: 0, label: null, turned: false },
      height: tall.height - end.bottom,
      lines: () => rest,
    },
  ];
}

/** The column that each cell begins in. */
function columnsOf(rows: WordRow[]): number[][] {
  /** For each column, how many more rows belong to a cell from above. */
  const taken: number[] = [];
  return rows.map((row) => {
    let column = 0;
    const skip = () => {
      while ((taken[column] ?? 0) > 0) taken[column++]! -= 1;
    };
    const columns = row.cells.map((cell) => {
      skip();
      const own = column;
      for (let at = 0; at < cell.columns; at += 1) taken[column++] = cell.rows - 1;
      return own;
    });
    skip();
    for (; column < taken.length; column += 1) taken[column] = Math.max(0, taken[column]! - 1);
    return columns;
  });
}

const emptied = (cell: WordCell, blocks: Tall[]): WordCell => ({ ...cell, blocks: blocks.map(({ block }) => block) });
const highest = (cells: TallCell[]) => Math.max(0, ...cells.map(({ blocks, around }) => sum(blocks.map(({ height }) => height)) + around));

/** Divides what stands in the cells of a row. Nothing if none of it fits, or all of it. */
function divideRow(row: WordRow, tall: TallRow, room: number): [[WordRow, TallRow], [WordRow, TallRow]] | null {
  const cells = tall.cells();
  const cuts = cells.map(({ blocks, around }) => cut(blocks, room - around, false));
  if (cuts.every(([above]) => above.length === 0) || cuts.every(([, below]) => below.length === 0)) return null;
  const part = (side: 0 | 1): [WordRow, TallRow] => {
    const inside = cells.map(({ around }, at) => ({ blocks: cuts[at]![side], around }));
    const height = side ? highest(inside) : room;
    return [
      { ...row, turned: false, height: side ? 0 : height, cells: row.cells.map((cell, at) => emptied(cell, inside[at]!.blocks)) },
      { height, cells: () => inside },
    ];
  };
  return [part(0), part(1)];
}

/** `least` is how much of the table has to stand on the page for a new page where Word has begun one. */
function divideTable(tall: Tall, rows: WordRow[], room: number, forced: boolean, least: number): Parts | null {
  if (!tall.rows) return null;
  const talls = tall.rows();
  const block = tall.block as Extract<WordBlock, { kind: "table" }>;
  const own = rows.findIndex(({ head }) => !head);
  const heads = Math.max(0, own);
  let used = 0;
  let count = 0;
  while (count < rows.length && used + talls[count]!.height <= room + SLACK) {
    if (count > heads && rows[count]!.turned && used > least) break;
    used += talls[count++]!.height;
  }
  const next = rows[count];
  if (!next) return null;
  const hinted = count > heads && next.turned && used > least && used + talls[count]!.height <= room + SLACK;
  const divided = hinted || (next.whole && !(forced && count <= heads)) ? null : divideRow(next, talls[count]!, room - used);
  if (!divided && count <= heads) {
    if (!forced || rows.length < heads + 2) return null;
    count = heads + 1;
  }
  const columns = columnsOf(rows);
  const above = rows.slice(0, count).map((row) => ({ ...row, cells: [...row.cells] }));
  const cells = talls.slice(0, count).map(({ cells }) => cells);
  // Cells that go on over the end of the page are divided, too.
  type Going = { column: number; cell: WordCell; tall: TallCell };
  const going: Going[] = [];
  above.forEach((row, at) =>
    row.cells.forEach((cell, place) => {
      if (at < heads || at + cell.rows <= count) return;
      const { blocks, around } = talls[at]!.cells()[place]!;
      const height = sum(talls.slice(at, count).map(({ height }) => height)) + (divided ? room - used : 0);
      const [stays, goes] = cut(blocks, height - around, false);
      const part = (rows: number, blocks: Tall[]) => ({ ...emptied(cell, blocks), rows });
      const before = cells[at]!;
      row.cells[place] = part(count - at + (divided ? 1 : 0), stays);
      cells[at] = () => before().map((one, index) => (index === place ? { blocks: stays, around } : one));
      going.push({ column: columns[at]![place]!, cell: part(at + cell.rows - count, goes), tall: { blocks: goes, around } });
    }),
  );
  const kept = above.map((row, at): [WordRow, TallRow] => [row, { height: talls[at]!.height, cells: cells[at]! }]);
  const rest = rows.slice(count).map((row, at): [WordRow, TallRow] => [row, talls[count + at]!]);
  if (divided) {
    kept.push(divided[0]);
    rest[0] = divided[1];
  }
  if (going.length > 0) {
    const [row, inside] = rest[0]!;
    const own = row.cells.map((cell, at): Going => ({ column: columns[count]![at]!, cell, tall: inside.cells()[at]! }));
    const all = [...own, ...going].sort((one, other) => one.column - other.column);
    rest[0] = [
      { ...row, cells: all.map(({ cell }) => cell) },
      { ...inside, cells: () => all.map(({ tall }) => tall) },
    ];
  }
  const again = rows.slice(0, heads).map((row, at): [WordRow, TallRow] => [row, talls[at]!]);
  const table = (rows: [WordRow, TallRow][]): Tall => ({
    block: { ...block, rows: rows.map(([row]) => row) },
    height: sum(rows.map(([, { height }]) => height)),
    rows: () => rows.map(([, tall]) => tall),
  });
  return [{ ...table(kept), at: tall.at }, table([...again, ...rest])];
}

const isTurned = ({ block }: Tall) => (block.kind === "line" ? block.turned : (block.rows[0]?.turned ?? false));
/** Whether it does not stand at the end of a page. */
const isKept = ({ block }: Tall) => block.kind === "line" && block.keep[0];

/** What fits into some room, and what is left. On an empty page something always fits, or the text would never end. */
export function cut(blocks: Tall[], room: number, page: boolean): Cut {
  let used = 0;
  for (let at = 0; at < blocks.length; at += 1) {
    const tall = blocks[at]!;
    const { block } = tall;
    if (page && at > 0 && isTurned(tall) && used > room / 2) return [blocks.slice(0, at), blocks.slice(at)];
    // The space below the last paragraph does not have to fit.
    const height = Math.max(tall.height - (block.kind === "line" ? block.after : 0), tall.reach ?? 0);
    const hinted = page && block.kind === "table" && block.rows.some(({ turned }, index) => turned && index > 0);
    if (used + height <= room + SLACK && !hinted) {
      used += tall.height;
      continue;
    }
    const forced = page && at === 0;
    const parts =
      block.kind === "line" ? divideLine(tall, block, room - used, forced) : divideTable(tall, block.rows, room - used, forced, page ? room / 2 - used : Infinity);
    if (parts) {
      return [
        [...blocks.slice(0, at), parts[0]],
        [parts[1], ...blocks.slice(at + 1)],
      ];
    }
    if (used + height <= room + SLACK) {
      used += tall.height;
      continue;
    }
    // Headings go along with what follows them.
    let from = at;
    while (from > 0 && isKept(blocks[from - 1]!)) from -= 1;
    if (page && from === 0) from = Math.max(1, at);
    return [blocks.slice(0, from), blocks.slice(from)];
  }
  return [blocks, []];
}

/** Text that goes on as long as it has to. The room is that on its first page and that on the others. */
export type Stretch = { blocks: Tall[]; rooms: [number, number] };
/** What stands on one page: a part of a stretch, and the numbers of notes. */
export type Sheet = { stretch: number; first: boolean; blocks: Tall[]; notes: number[] };

/** The notes that some blocks name, in their order. */
function notesIn(blocks: WordBlock[]): number[] {
  const inside = blocks.flatMap((block): number[] => {
    if (block.kind === "table") return block.rows.flatMap(({ cells }) => cells.flatMap(({ blocks }) => notesIn(blocks)));
    return block.pieces.flatMap((piece) => (piece.kind === "text" && piece.note !== null ? [piece.note] : []));
  });
  return [...new Set(inside)];
}

/** `notes` are the heights of the notes, and `line` that of the line above them. */
export function sheetsOf(stretches: Stretch[], notes: number[], line: number): Sheet[] {
  return stretches.flatMap(({ blocks, rooms }, stretch) => {
    const sheets: Sheet[] = [];
    let rest = blocks;
    do {
      const first = sheets.length === 0;
      const whole = rooms[first ? 0 : 1];
      let found = cut(rest, whole, true);
      let named = notesIn(found[0].map(({ block }) => block));
      // Notes take room away, and then others may move on to the next page. So the page gets one more until all are there.
      for (let count = 1; count <= named.length; count += 1) {
        const room = whole - line - sum(named.slice(0, count).map((note) => notes[note] ?? 0));
        found = cut(rest, Math.max(room, whole / 3), true);
        named = notesIn(found[0].map(({ block }) => block));
      }
      sheets.push({ stretch, first, blocks: found[0], notes: named });
      rest = found[1];
    } while (rest.length > 0);
    return sheets;
  });
}

const ROMAN: [number, string][] = [
  [1000, "m"],
  [900, "cm"],
  [500, "d"],
  [400, "cd"],
  [100, "c"],
  [90, "xc"],
  [50, "l"],
  [40, "xl"],
  [10, "x"],
  [9, "ix"],
  [5, "v"],
  [4, "iv"],
  [1, "i"],
];

/** The number of a page, in the way that Word calls `kind`. */
export function pageNumber(number: number, kind: string): string {
  const small = () => {
    if (kind.endsWith("Letter")) return String.fromCharCode(97 + ((number - 1) % 26)).repeat(Math.ceil(number / 26));
    let [rest, text] = [number, ""];
    for (const [value, sign] of ROMAN) for (; rest >= value; rest -= value) text += sign;
    return text;
  };
  if (number < 1 || !/(Letter|Roman)$/.test(kind)) return String(number);
  return kind.startsWith("upper") ? small().toUpperCase() : small();
}
