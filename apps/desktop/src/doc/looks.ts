// What people see around the text while they change a document: the numbers of chapters, tables and slides, hints where
// something is still empty, and only one sheet of a workbook.
import type { Node } from "prosemirror-model";
import { Plugin, type EditorState } from "prosemirror-state";
import { Decoration, DecorationSet } from "prosemirror-view";
import { countsRows, widthOf } from "../changes";
import { t } from "../i18n";
import { frameOf, isBlank, type Kind } from "./commands";
import { numbersOf, type Counting } from "./numbers";
import { partAt, partsOf } from "./parts";
import { schema } from "./schema";

const { nodes } = schema;

export const countingFor = (kind: Kind): Counting => (kind === "pdf" ? "latex" : kind === "slides" ? "slides" : null);

/** The style sheet puts these before the text. They are no part of it, so that nobody can change them. */
const shown = (name: "number" | "hint" | "label", text: string) => `--${name}: ${JSON.stringify(text)}`;

type Attrs = Record<string, string>;
type Row = { from: number; to: number; attrs: Attrs };

const known = new WeakMap<Node, { isNumbered: boolean; rows: Row[] }>();
/** What tells the rows of a table apart. Places are those behind the beginning of the table. */
function rowsOf(table: Node): { isNumbered: boolean; rows: Row[] } {
  const old = known.get(table);
  if (old) return old;
  const width = widthOf(table.children);
  const depths = [...new Set(table.children.map(({ attrs }) => attrs.group as number).filter(Boolean))].sort((one, other) => one - other);
  const rows: Row[] = [];
  table.forEach((row, offset) => {
    const place = { from: offset + 1, to: offset + 1 + row.nodeSize };
    const { group } = row.attrs as { group: number };
    if (group > 0) rows.push({ ...place, attrs: { "data-level": String(depths.indexOf(group)), style: `--level: ${depths.indexOf(group)}` } });
    else if (row.childCount === 1 && width > 1 && row.firstChild!.type === nodes.head) rows.push({ ...place, attrs: { "data-row": "title" } });
  });
  const found = { isNumbered: countsRows(table.children, 0, width), rows };
  known.set(table, found);
  return found;
}

/** What to write in something that is empty. */
function hintOf(node: Node, parent: Node, kind: Kind, isTitled: boolean): string | null {
  const { type, attrs } = node;
  if (type === nodes.heading) {
    if (kind === "slides") return attrs.level < 3 ? t("Tiêu đề slide") : t("Tên thẻ");
    return isTitled && attrs.level === 1 ? t("Tên tài liệu") : t("Tiêu đề");
  }
  if (type === nodes.caption) return parent.type === nodes.titled ? t("Tên bảng") : t("Tiêu đề khung");
  if (type === nodes.figure) return t("Tên hình");
  if (type === nodes.fact) return t("Để trống");
  return type === nodes.paragraph && parent.type === nodes.doc && parent.childCount === 1 ? t("Gõ nội dung vào đây") : null;
}

/** `sheet` is the one in sight, from 0. */
export function looksOf(doc: Node, kind: Kind, sheet: number): DecorationSet {
  const found: Decoration[] = [];
  const put = (at: number, { nodeSize }: Node, attrs: Attrs) => void found.push(Decoration.node(at, at + nodeSize, attrs));
  for (const { node, at, text } of numbersOf(doc, countingFor(kind))) put(at, node, { class: "counted", style: shown("number", text) });
  const { isTitled, top } = kind === "word" ? frameOf(doc) : { isTitled: false, top: 0 };
  const own = kind === "excel" ? partsOf(doc, kind)[sheet] : null;
  let above = isTitled ? top : 0;
  let isAbove = isTitled;
  doc.forEach((node, at) => {
    if (own !== null && (!own || at < own.at || at >= own.end || node.type === nodes.heading)) put(at, node, { class: "elsewhere" });
    if (isAbove && node.type === nodes.heading) {
      put(at, node, { class: "main" });
      isAbove = false;
    } else if (above > 0 && node.type === nodes.paragraph && !isBlank(node)) {
      put(at, node, { class: "above" });
      above -= 1;
    }
    if (kind === "slides" && node.type === nodes.frame) put(at, node, { class: "prompter", style: shown("label", t("Ghi chú của người nói")) });
  });
  doc.descendants((node, at, parent) => {
    if (node.type === nodes.table) {
      const { isNumbered, rows } = rowsOf(node);
      if (isNumbered) put(at, node, { class: "numbered" });
      for (const { from, to, attrs } of rows) found.push(Decoration.node(at + from, at + to, attrs));
      return false;
    }
    if (!node.isTextblock) return true;
    const hint = isBlank(node) ? hintOf(node, parent!, kind, isTitled) : null;
    if (hint) put(at, node, { class: "hollow", style: shown("hint", hint) });
    return false;
  });
  return DecorationSet.create(doc, found);
}

/** Shows all of that in a window. */
export function looks(kind: Kind): Plugin {
  let last: { doc: Node; sheet: number; set: DecorationSet } | null = null;
  return new Plugin({
    props: {
      decorations(state: EditorState) {
        const sheet = kind === "excel" ? partAt(state, kind) : 0;
        if (last?.doc !== state.doc || last.sheet !== sheet) last = { doc: state.doc, sheet, set: looksOf(state.doc, kind, sheet) };
        return last.set;
      },
    },
  });
}
