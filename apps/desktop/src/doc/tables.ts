// What people can do with a table, as they know it from Word and Excel. Rows that are counted or have codes stay in order
// by themselves.
import type { Node } from "prosemirror-model";
import { Plugin, TextSelection, type Command, type EditorState, type Transaction } from "prosemirror-state";
import * as tables from "prosemirror-tables";
import { countsRows, widthOf } from "../changes";
import { around, breakLine, caretAt, cellAround, inTurn, isBlank, type Kind } from "./commands";
import { schema } from "./schema";

const { nodes } = schema;
const { TableMap, CellSelection } = tables;

export const isInTable = (state: EditorState) => tables.isInTable(state);
const tableAround = ({ selection: { $from } }: EditorState) => around($from, ({ type }) => type === nodes.table);

/** A row with one cell over all columns, such as the name of a group. */
const isFull = (row: Node, width: number) => row.attrs.group > 0 || (row.childCount === 1 && width > 1);
const isHead = (row: Node) => row.childCount > 0 && row.children.every(({ type }) => type === nodes.head);

/** How many rows at the top tell what the columns are. They stay there. */
function headsOf({ children }: Node): number {
  const count = children.findIndex((row) => !isHead(row));
  return count < 0 ? children.length : count;
}

/** Where a row begins in the document, for a table at some place. */
function rowAt(table: Node, at: number, row: number): number {
  let place = at + 1;
  for (let index = 0; index < row; index += 1) place += table.child(index).nodeSize;
  return place;
}

/** Puts the caret in a cell. */
function goTo(tr: Transaction, at: number, row: number, column: number): Transaction {
  const table = tr.doc.nodeAt(at)!;
  const map = TableMap.get(table);
  const cell = map.map[Math.min(row, map.height - 1) * map.width + Math.min(column, map.width - 1)]!;
  return tr.setSelection(TextSelection.create(tr.doc, at + 1 + cell + 1 + table.nodeAt(cell)!.content.size)).scrollIntoView();
}

// Numbers and codes

/** How the first column counts the rows, if it does. */
function countingOf({ children }: Node): { restarts: boolean } | null {
  const width = widthOf(children);
  const number = (row: Node) => (isFull(row, width) ? 0 : Number(row.firstChild?.textContent));
  // One row alone could mean anything.
  const isNamed = /^(stt|tt|no\.?|#)$/i.test(children[0]?.firstChild?.textContent.trim() ?? "") && children.length === 2 && number(children[1]!) === 1;
  if (!isNamed && !countsRows(children, 0, width)) return null;
  return { restarts: children.some((row, at) => number(row) === 1 && children.slice(0, at).some((before) => number(before) > 0)) };
}

/** Counts the rows again after they have changed, if they were counted `before`. */
function recount(tr: Transaction, at: number, before: Node) {
  const counting = countingOf(before);
  const table = tr.doc.nodeAt(at)!;
  if (!counting) return;
  const width = widthOf(table.children);
  const done = tr.mapping.maps.length;
  let number = 0;
  table.forEach((row, offset) => {
    if (isFull(row, width)) return void (counting.restarts && (number = 0));
    const cell = row.firstChild!;
    if (cell.type === nodes.head) return;
    number += 1;
    if (cell.textContent.trim() === String(number)) return;
    const start = tr.mapping.slice(done).map(at + 1 + offset + 2);
    tr.replaceWith(start, start + cell.content.size, schema.text(String(number), cell.firstChild?.marks));
  });
}

const CODE = /^(\S*?\p{L}\S*?)(\d+)$/u;

/** The next free code for a row, if all rows have one in this column, such as TC_012. */
function nextCode(doc: Node, { children }: Node, column: number, row: number): string | null {
  const width = widthOf(children);
  const codes = children.map((row) => (isFull(row, width) || isHead(row) ? null : (row.maybeChild(column)?.textContent.trim() ?? "")));
  const all = codes.filter((code) => code !== null);
  if (all.length < 2 || new Set(all).size < all.length || !all.every((code) => CODE.test(code))) return null;
  const near = codes.slice(0, row).findLast((code) => code !== null) ?? codes.slice(row).find((code) => code !== null)!;
  const [, sign, digits] = CODE.exec(near)!;
  // Other tables may have some of them too.
  const used = doc.textBetween(0, doc.content.size, "\n", " ").matchAll(new RegExp(`(?<![\\p{L}\\p{N}])${escaped(sign!)}(\\d+)`, "gu"));
  const next = Math.max(...[...used].map(([, number]) => Number(number))) + 1;
  return sign + String(next).padStart(digits!.length, "0");
}
const escaped = (text: string) => text.replace(/[\\^$.*+?()[\]{}|/]/g, "\\$&");

// Rows

/** Adds a row at a place, with its number or code. The caret goes to a column, or to the first cell where something is missing. */
function withRow({ tr, doc }: EditorState, at: number, row: number, column?: number): Transaction {
  const table = doc.nodeAt(at)!;
  const map = TableMap.get(table);
  const code = [0, 1].map((column) => nextCode(doc, table, column, row));
  tables.addRow(tr, { map, table, tableStart: at + 1, top: 0, left: 0, bottom: 0, right: 0 }, row);
  code.forEach((code, column) => {
    const own = tr.doc.nodeAt(at)!.child(row);
    if (code === null || own.childCount !== map.width) return;
    const before = own.children.slice(0, column).reduce((sum, { nodeSize }) => sum + nodeSize, 0);
    tr.insertText(code, rowAt(tr.doc.nodeAt(at)!, at, row) + 1 + before + 1);
  });
  recount(tr, at, table);
  const own = tr.doc.nodeAt(at)!.child(row);
  return goTo(tr, at, row, column ?? Math.max(0, own.children.findIndex(isBlank)));
}

const addRow =
  (by: 1 | -1): Command =>
  (state, dispatch) => {
    if (!isInTable(state)) return false;
    const { table, tableStart, top, bottom } = tables.selectedRect(state);
    const row = by < 0 ? top : bottom;
    if (row < headsOf(table)) return false;
    dispatch?.(withRow(state, tableStart - 1, row));
    return true;
  };
export const rowBefore = addRow(-1);
export const rowAfter = addRow(1);

/** Whether a cell reaches over the line above a row. */
const isCut = ({ map, width, height }: tables.TableMap, row: number) =>
  row > 0 && row < height && map.slice(row * width, (row + 1) * width).some((cell, column) => cell === map[(row - 1) * width + column]);

/** Moves rows above the one before them, or below the one after them. */
export const moveRow =
  (by: 1 | -1): Command =>
  (state, dispatch) => {
    if (!isInTable(state)) return false;
    const { map, table, tableStart, top, bottom } = tables.selectedRect(state);
    const other = by < 0 ? top - 1 : bottom;
    if (Math.min(other, top) < headsOf(table) || other >= map.height || [top, bottom, other, other + 1].some((row) => isCut(map, row))) return false;
    if (dispatch) {
      const { tr } = state;
      const at = tableStart - 1;
      const row = table.child(other);
      const [start, end] = [rowAt(table, at, top), rowAt(table, at, bottom)];
      // The other one moves, so that the caret stays where it is.
      if (by < 0) tr.insert(end, row).delete(start - row.nodeSize, start);
      else tr.delete(end, end + row.nodeSize).insert(start, row);
      recount(tr, at, table);
      dispatch(tr.scrollIntoView());
    }
    return true;
  };

export const removeRow: Command = (state, dispatch) => {
  if (!isInTable(state)) return false;
  const { map, table, tableStart, top, bottom, left } = tables.selectedRect(state);
  if (top === 0 && bottom === map.height) return removeTable(state, dispatch);
  // Something has to tell what the columns are. The name of a group cannot do that.
  const heads = headsOf(table);
  if (top === 0 && bottom >= heads && heads > 0 && isFull(table.child(bottom), map.width)) return false;
  return tables.deleteRow(
    state,
    dispatch &&
      ((tr) => {
        const at = tableStart - 1;
        if (heads > 0) tr.doc.nodeAt(at)!.firstChild!.forEach(({ attrs }, offset) => tr.setNodeMarkup(at + 2 + offset, nodes.head, attrs));
        recount(tr, at, table);
        dispatch(goTo(tr, at, top, left));
      }),
  );
};

/** Adds a name for the rows below it. */
export const addGroup: Command = (state, dispatch) => {
  if (!isInTable(state)) return false;
  const { map, table, tableStart, top } = tables.selectedRect(state);
  if (top < headsOf(table) || map.width < 2) return false;
  if (dispatch) {
    const group = table.children.slice(0, top + 1).findLast(({ attrs }) => attrs.group > 0)?.attrs.group ?? 1;
    const at = rowAt(table, tableStart - 1, top);
    const tr = state.tr.insert(at, nodes.row!.create({ group }, nodes.cell!.create({ colspan: map.width })));
    dispatch(tr.setSelection(caretAt(tr.doc, at)).scrollIntoView());
  }
  return true;
};

/** How deep the group is whose name has the caret, or 0. */
export const groupAt = ({ selection: { $from } }: EditorState): number => (around($from, ({ type }) => type === nodes.row)?.node.attrs.group as number | undefined) ?? 0;
const DEEPEST = 6;
export const setGroup =
  (level: number): Command =>
  (state, dispatch) => {
    const row = around(state.selection.$from, ({ type }) => type === nodes.row);
    if (!row?.node.attrs.group || level < 1 || level > DEEPEST) return false;
    dispatch?.(state.tr.setNodeAttribute(row.at, "group", level));
    return true;
  };

// Columns

export const columnBefore: Command = tables.addColumnBefore;
export const columnAfter: Command = tables.addColumnAfter;

export const removeColumn: Command = (state, dispatch) => {
  if (!isInTable(state)) return false;
  const { map, left, right } = tables.selectedRect(state);
  if (left > 0 || right < map.width) return tables.deleteColumn(state, dispatch);
  // The name of a group goes over all of them, but that does not mean all of them.
  return (map.width === 1 || state.selection instanceof CellSelection) && removeTable(state, dispatch);
};

/** Moves columns before the one at their left, or behind the one at their right. */
export const moveColumn =
  (by: 1 | -1): Command =>
  (state, dispatch) => {
    if (!isInTable(state)) return false;
    const { map, table, tableStart, left, right } = tables.selectedRect(state);
    const other = by < 0 ? left - 1 : right;
    const rows = table.children.map((row, at) => ({ row, at })).filter(({ row }) => !isFull(row, map.width));
    if (other < 0 || other >= map.width || rows.some(({ row }) => row.childCount !== map.width || row.children.some(({ attrs }) => attrs.rowspan > 1))) return false;
    if (dispatch) {
      const { tr } = state;
      // From below, so that the places above stay the same.
      for (const { row, at } of rows.toReversed()) {
        const sizeOf = (from: number, to: number) => row.children.slice(from, to).reduce((sum, { nodeSize }) => sum + nodeSize, 0);
        const cell = row.child(other);
        const start = rowAt(table, tableStart - 1, at) + 1 + sizeOf(0, left);
        const end = start + sizeOf(left, right);
        if (by < 0) tr.insert(end, cell).delete(start - cell.nodeSize, start);
        else tr.delete(end, end + cell.nodeSize).insert(start, cell);
      }
      dispatch(tr.scrollIntoView());
    }
    return true;
  };

// Cells

/** What stood in different cells stands in lines of its own afterwards. */
export const joinCells: Command = (state, dispatch) => {
  if (!tables.mergeCells(state) || !(state.selection instanceof CellSelection)) return false;
  const texts: Node[][] = [];
  state.selection.forEachCell((cell) => void (!isBlank(cell) && texts.push([...cell.children])));
  const content = texts.flatMap((text, at) => (at > 0 ? [nodes.line_break!.create(), ...text] : text));
  const fill: Command = ({ selection, tr }, dispatch) => {
    const { $from } = selection;
    dispatch?.(tr.replaceWith($from.start(), $from.end(), content));
    return true;
  };
  return inTurn(tables.mergeCells, fill)(state, dispatch);
};
export const splitCell: Command = tables.splitCell;

// The whole table

/** Takes away a table with its name. */
export const removeTable: Command = (state, dispatch) => {
  const table = tableAround(state);
  if (!table) return false;
  const { at, node } = around(state.selection.$from, ({ type }) => type === nodes.titled) ?? table;
  if (dispatch) {
    const tr = state.tr.replaceWith(at, at + node.nodeSize, nodes.paragraph!.create());
    dispatch(tr.setSelection(caretAt(tr.doc, at)).scrollIntoView());
  }
  return true;
};

/** A table with names for its columns. In a professional document it can have a name itself. */
export function newTable(rows: number, columns: number, named = false): Node {
  const table = nodes.table!.create(
    null,
    Array.from({ length: rows }, (_, row) => nodes.row!.create(null, Array.from({ length: columns }, () => (row === 0 ? nodes.head! : nodes.cell!).create()))), // prettier-ignore
  );
  return named ? nodes.titled!.create(null, [nodes.caption!.create(), table]) : table;
}

/** An empty table with the same columns as another one. If that counts its rows, so does this one. */
export function tableLike(table: Node): Node {
  const names = table.children.find((row) => isHead(row) && row.childCount === widthOf(table.children));
  if (!names) return newTable(2, widthOf(table.children));
  const first = countingOf(table) ? schema.text("1") : null;
  const heads = names.children.map(({ attrs, content }) => nodes.head!.create({ align: attrs.align }, content));
  const cells = names.children.map(({ attrs }, at) => nodes.cell!.create({ align: attrs.align }, at === 0 ? first : null));
  return nodes.table!.create(null, [nodes.row!.create(null, heads), nodes.row!.create(null, cells)]);
}

export const isNamed = ({ selection: { $from } }: EditorState) => around($from, ({ type }) => type === nodes.titled) !== null;

/** Gives a table a name, or takes it away. */
export const nameTable: Command = (state, dispatch) => {
  const table = tableAround(state);
  if (!table) return false;
  const holder = around(state.selection.$from, ({ type }) => type === nodes.titled);
  if (dispatch) {
    const { at, node } = holder ?? table;
    const tr = state.tr.replaceWith(at, at + node.nodeSize, holder ? table.node : nodes.titled!.create(null, [nodes.caption!.create(), table.node]));
    dispatch(tr.setSelection(caretAt(tr.doc, at)).scrollIntoView());
  }
  return true;
};

// Keys

const nextCell: Command = (state, dispatch) => isInTable(state) && (tables.goToNextCell(1)(state, dispatch) || rowAfter(state, dispatch));

/** In a sheet, Enter goes to the cell below, and makes a new row behind the last one. */
const cellBelow: Command = (state, dispatch) => {
  if (!isInTable(state)) return false;
  const { map, table, tableStart, left, top, bottom } = tables.selectedRect(state);
  const at = tableStart - 1;
  if (bottom < map.height) dispatch?.(goTo(state.tr, at, bottom, left));
  // One empty row is enough.
  else if (top < headsOf(table) || !isNew(table.lastChild!, table)) dispatch?.(withRow(state, at, bottom, left));
  return true;
};

/** Whether nobody has written anything in a row, apart from its number or its code. */
const isNew = (row: Node, table: Node) => {
  const from = countingOf(table) || CODE.test(row.firstChild?.textContent.trim() ?? "") ? 1 : 0;
  return row.children.slice(from).every(isBlank);
};

/** All cells of the table that is in sight. */
const allCells: Command = (state, dispatch) => {
  const table = tableAround(state);
  if (!table) return false;
  const map = TableMap.get(table.node);
  dispatch?.(state.tr.setSelection(CellSelection.create(state.doc, table.at + 1 + map.map[0]!, table.at + 1 + map.map.at(-1)!)));
  return true;
};

const lineInCell: Command = (state, dispatch) => cellAround(state.selection.$from) !== null && !(state.selection instanceof CellSelection) && breakLine(state, dispatch);

/** The keys that mean something else in a table. */
export const tableKeysOf = (kind: Kind): Record<string, Command> => ({
  Tab: nextCell,
  "Shift-Tab": tables.goToNextCell(-1),
  Enter: kind === "excel" ? cellBelow : lineInCell,
  "Alt-Shift-ArrowUp": moveRow(-1),
  "Alt-Shift-ArrowDown": moveRow(1),
  ...(kind === "excel" && { "Mod-a": allCells }),
});

// What always holds

/** Markdown has a cell for every column, except for the names of groups and of the table. Only the names of the columns are heads. */
export function plain(table: Node): Node {
  const map = TableMap.get(table);
  const { width } = map;
  const rows = table.children.map((row, at) => {
    const own = map.map.slice(at * width, (at + 1) * width);
    const isOwn = (cell: number, column: number) => own.indexOf(cell) === column && (at === 0 || map.map[(at - 1) * width + column] !== cell);
    const cells = own.map((cell, column) => (isOwn(cell, column) ? table.nodeAt(cell)! : nodes.cell!.create()));
    const isName = row.attrs.group > 0 || (at === 0 && row.children.some(({ attrs }) => attrs.colspan > 1));
    if (isName && cells.slice(1).every(isBlank)) return { row, cells: [cells[0]!], colspan: width };
    return { row: row.attrs.group ? row.type.create({ ...row.attrs, group: 0 }) : row, cells, colspan: 1 };
  });
  const isTitled = rows[0]!.colspan > 1;
  return table.copy(
    table.content.cut(0, 0).append(
      nodes.table!.create(
        null,
        rows.map(({ row, cells, colspan }, at) => {
          const heads = (at === 0 || (at === 1 && isTitled)) && !row.attrs.group && cells.some(({ type }) => type === nodes.head);
          const type = heads ? nodes.head! : nodes.cell!;
          const made = cells.map((cell) => {
            const attrs = { ...cell.attrs, colspan, rowspan: 1, colwidth: null };
            return cell.type === type && cell.attrs.colspan === colspan && cell.attrs.rowspan === 1 ? cell : type.create(attrs, cell.content);
          });
          return row.childCount === made.length && made.every((cell, at) => cell === row.child(at)) ? row : nodes.row!.create(row.attrs, made);
        }),
      ).content,
    ),
  );
}

/** Keeps tables so that they can be written in Markdown. */
export function plainTables(): Plugin {
  const known = new WeakSet<Node>();
  return new Plugin({
    appendTransaction: (changes, _, { doc, tr }) => {
      if (!changes.some(({ docChanged }) => docChanged)) return null;
      doc.descendants((table, at) => {
        if (table.type !== nodes.table) return !table.isTextblock;
        if (known.has(table)) return false;
        const next = plain(table);
        next.forEach((row, _, index) => {
          const old = table.child(index);
          if (old === row) return;
          const place = tr.mapping.map(rowAt(table, at, index));
          // The caret stays in a cell that is still there.
          const isSame = old.childCount === row.childCount && row.children.every((cell, at) => cell.content === old.child(at).content);
          if (!isSame) return void tr.replaceWith(place, place + old.nodeSize, row);
          tr.setNodeMarkup(place, null, row.attrs);
          let cellAt = place + 1;
          row.forEach((cell) => {
            tr.setNodeMarkup(cellAt, cell.type, cell.attrs);
            cellAt += cell.nodeSize;
          });
        });
        known.add(next);
        return false;
      });
      return tr.docChanged ? tr : null;
    },
  });
}

/** The name of a table that has lost all of its cells is a text like any other. */
export function wholeTables(): Plugin {
  return new Plugin({
    appendTransaction: (changes, _, { doc, tr, selection }) => {
      if (!changes.some(({ docChanged }) => docChanged)) return null;
      let caret = selection.head;
      doc.descendants((node, at) => {
        if (node.type !== nodes.titled) return !node.isTextblock;
        const [name, table] = [node.child(0), node.child(1)];
        if (table.children.some((row) => row.childCount > 0)) return false;
        tr.replaceWith(tr.mapping.map(at), tr.mapping.map(at + node.nodeSize), nodes.paragraph!.create(null, name.content));
        if (selection.head > at && selection.head < at + node.nodeSize) caret = at + 1 + Math.min(Math.max(0, selection.head - at - 2), name.content.size);
        else if (selection.head >= at + node.nodeSize) caret = tr.mapping.map(selection.head);
        return false;
      });
      return tr.docChanged ? tr.setSelection(TextSelection.near(tr.doc.resolve(Math.min(caret, tr.doc.content.size)))) : null;
    },
  });
}

/** The document without the new rows at the end of its tables in which nobody has written anything. */
export function withoutNewRows(doc: Node): Node {
  const walk = (node: Node): Node => {
    if (node.type !== nodes.table) return node;
    let rows = [...node.children];
    while (rows.length > 1 && !rows.at(-1)!.attrs.origin && !rows.at(-1)!.attrs.group && isNew(rows.at(-1)!, node)) rows = rows.slice(0, -1);
    return rows.length === node.childCount ? node : nodes.table!.create(node.attrs, rows);
  };
  return nodes.doc!.create(null, doc.children.map(walk));
}
