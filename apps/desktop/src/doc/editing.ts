// A document while people change it: how it begins, what the keys do, and the text that comes out in the end.
import { gapCursor } from "prosemirror-gapcursor";
import { history } from "prosemirror-history";
import { inputRules, undoInputRule } from "prosemirror-inputrules";
import { keymap } from "prosemirror-keymap";
import { Fragment, type Node } from "prosemirror-model";
import { EditorState, type Plugin } from "prosemirror-state";
import { tableEditing } from "prosemirror-tables";
import { placeIn } from "../logic";
import { keysOf, lacksEnd, RULES, unique, withEnd, type Kind } from "./commands";
import { goToPart, goToPlace, oneSheet, partKeysOf } from "./parts";
import { schema, type Paper } from "./schema";
import { plainTables, tableKeysOf, wholeTables, withoutNewRows } from "./tables";
import { read, write, type Language } from "./text";

const { nodes } = schema;

const languageFor = (kind: Kind): Language => (kind === "pdf" ? "latex" : "markdown");

/** A document that is being changed. `paper` is what it was read from. */
export type Work = { paper: Paper; state: EditorState };

/** The ends of lines that nobody sees are spaces for whoever writes. What was read has to change in the same way. */
function withoutBreaks({ doc, sources, lead }: Paper): Paper {
  const known = new Map<Node, Node>();
  const clear = (node: Node): Node => {
    if (node.type === nodes.soft_break) return schema.text(" ", node.marks);
    if (node.isLeaf) return node;
    const old = known.get(node);
    if (old) return old;
    const children = node.children.map(clear);
    const next = children.every((child, at) => child === node.child(at)) ? node : node.copy(Fragment.fromArray(children));
    known.set(node, next);
    return next;
  };
  return { doc: clear(doc), sources: new Map([...sources].map(([origin, source]) => [origin, { ...source, node: clear(source.node) }])), lead };
}

export function begin(text: string, kind: Kind): Work {
  const paper = withoutBreaks(read(text, languageFor(kind)));
  const doc = lacksEnd(paper.doc, kind) ? paper.doc.copy(paper.doc.content.addToEnd(nodes.paragraph!.create())) : paper.doc;
  const plugins: Plugin[] = [
    inputRules({ rules: kind === "excel" ? [] : RULES }),
    keymap({ Backspace: undoInputRule }),
    keymap(tableKeysOf(kind)),
    keymap(partKeysOf(kind)),
    keymap(keysOf(kind)),
    tableEditing({ allowTableNodeSelection: true }),
    gapCursor(),
    history(),
    unique(paper.sources),
    kind === "pdf" ? wholeTables() : plainTables(),
    withEnd(kind),
    ...(kind === "excel" ? [oneSheet()] : []),
  ];
  const state = EditorState.create({ doc, plugins });
  let first = state;
  (kind === "excel" ? goToPart(kind, 0) : goToPlace(0))(state, (tr) => (first = state.apply(tr)));
  return { paper, state: first };
}

/** The text of what the document is now. */
export const written = (doc: Node, paper: Paper, kind: Kind): string => write(kind === "excel" ? withoutNewRows(doc) : doc, paper, languageFor(kind), kind === "slides");

/** Where the user was reading: some words, and how far down they are, with 1 for the end. */
export type Start = { words: string; share: number };

/** Where some words stand in a document. The next ones count that are about as far down. */
export function placeWith(doc: Node, { words, share }: Start): number {
  const parts: { from: number; at: number }[] = [];
  let text = "";
  doc.descendants((node, at) => {
    if (node.isTextblock) text += "\n";
    if (!node.isText) return;
    parts.push({ from: text.length, at });
    text += node.text;
  });
  const found = words.trim() ? placeIn(text, words, share) : null;
  const part = found === null ? null : parts.findLast(({ from }) => from <= found);
  return part ? part.at + found! - part.from : Math.round(share * doc.content.size);
}
