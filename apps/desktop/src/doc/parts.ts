// The slides of a presentation and the sheets of a workbook. In the text of a document, each begins with a heading.
import type { Node } from "prosemirror-model";
import { Plugin, Selection, TextSelection, type Command, type EditorState, type Transaction } from "prosemirror-state";
import { around, caretAt, firstBlank, isBlank, isUnseen, move, type Kind } from "./commands";
import { schema } from "./schema";
import { newTable, tableLike } from "./tables";

const { nodes } = schema;

type Range = { at: number; end: number };
/** From `at` to `end` in the document. The first one can be without a heading. */
export type Part = Range & { heading: Node | null; content: Node[] };

const isHeading = ({ type }: Node) => type === nodes.heading;
/** Every heading begins a sheet, and those of the first two levels a slide. */
const begins = (node: Node, kind: Kind) => isHeading(node) && (kind === "excel" || node.attrs.level <= 2);

/** All slides, or all sheets that have something in them. */
export function partsOf(doc: Node, kind: Kind): Part[] {
  const found: Part[] = [];
  doc.forEach((node, at) => {
    const end = at + node.nodeSize;
    if (begins(node, kind)) return void found.push({ at, end, heading: node, content: [] });
    if (found.length === 0) found.push({ at, end, heading: null, content: [] });
    const last = found.at(-1)!;
    last.end = end;
    last.content.push(node);
  });
  // Nothing above the first title is no slide.
  const isNothing = (node: Node) => isUnseen(node) || (kind === "slides" && node.type === nodes.paragraph && isBlank(node));
  const isSeen = ({ heading, content }: Part) => (heading !== null && kind === "slides") || content.some((node) => !isNothing(node));
  return found.filter(isSeen);
}

/** Which one has the caret, from 0. */
export const partAt = ({ doc, selection }: EditorState, kind: Kind): number =>
  Math.max(
    0,
    partsOf(doc, kind).findLastIndex(({ at }) => at <= selection.from),
  );
const partWith = (state: EditorState, kind: Kind) => partsOf(state.doc, kind)[partAt(state, kind)];

/** Where the content of a part begins. */
const startOf = ({ at, heading }: Part) => at + (heading?.nodeSize ?? 0);

/** Tells that the caret may leave the sheet. */
const ASKED = "asked";

/** Puts the caret in a part. The name of a sheet stands somewhere else. */
function into(tr: Transaction, index: number, kind: Kind): Transaction {
  const part = partsOf(tr.doc, kind)[index]!;
  return tr
    .setSelection(caretAt(tr.doc, kind === "excel" ? startOf(part) : part.at))
    .setMeta(ASKED, true)
    .scrollIntoView();
}

/** Puts the caret into the text at a place of the document, also on another sheet. */
export const goToPlace =
  (at: number): Command =>
  ({ tr }, dispatch) => {
    const $at = tr.doc.resolve(Math.min(at, tr.doc.content.size));
    const text = Selection.findFrom($at, 1, true) ?? Selection.findFrom($at, -1, true) ?? caretAt(tr.doc, at);
    dispatch?.(tr.setSelection(text).setMeta(ASKED, true).scrollIntoView());
    return true;
  };

export const goToPart =
  (kind: Kind, index: number): Command =>
  ({ tr, doc }, dispatch) => {
    if (!partsOf(doc, kind)[index]) return false;
    dispatch?.(into(tr, index, kind));
    return true;
  };

/** The part gets a title when it could not begin without one. */
const titleOf = (kind: Kind) => nodes.heading!.create({ level: kind === "excel" ? 1 : 2 }, kind === "excel" ? schema.text("Sheet1") : null);

const contentOf = (doc: Node, { at, end }: Range) => [...doc.slice(at, end).content.content];
const whole = (doc: Node, part: Part, kind: Kind) => [...(part.heading ? [] : [titleOf(kind)]), ...contentOf(doc, part)];

/** A name that no other sheet has. */
function freeName(doc: Node, wanted: (number: number) => string, number: number): string {
  const taken = partsOf(doc, "excel").map(({ heading }) => heading?.textContent.trim().toLowerCase());
  while (taken.includes(wanted(number).toLowerCase())) number += 1;
  return wanted(number);
}

const EMPTY = [4, 4] as const;

/** A new slide begins with its title, and a new sheet has the columns of the one before it. */
export const newPart =
  (kind: Kind): Command =>
  (state, dispatch) => {
    const { doc, tr } = state;
    const [parts, index] = [partsOf(doc, kind), partAt(state, kind)];
    const own = parts[index];
    if (kind === "excel") {
      const table = own?.content.find(({ type }) => type === nodes.table);
      const name = freeName(doc, (number) => `Sheet${number}`, parts.length + 1);
      const heading = nodes.heading!.create({ level: own?.heading?.attrs.level ?? 1 }, schema.text(name));
      tr.insert(own?.end ?? doc.content.size, [heading, table ? tableLike(table) : newTable(...EMPTY)]);
    } else tr.insert(own?.end ?? doc.content.size, [titleOf(kind), nodes.paragraph!.create()]);
    if (!dispatch) return true;
    const next = into(tr, own ? index + 1 : 0, kind);
    // The names of the columns are there already.
    const blank = firstBlank(next.doc, next.selection.$from.start(1) - 1, next.doc.content.size);
    dispatch(kind === "excel" && blank !== null ? next.setSelection(TextSelection.create(next.doc, blank)) : next);
    return true;
  };

export const copyPart =
  (kind: Kind, index: number): Command =>
  ({ tr, doc }, dispatch) => {
    const part = partsOf(doc, kind)[index];
    if (!part) return false;
    const [title, ...content] = whole(doc, part, kind);
    const name = title!.textContent.trim();
    const heading = kind === "excel" ? nodes.heading!.create(title!.attrs, schema.text(freeName(doc, (number) => `${name} (${number})`, 2))) : title!;
    dispatch?.(into(tr.insert(part.end, [heading, ...content]), index + 1, kind));
    return true;
  };

/** There is always one left. */
export const removePart =
  (kind: Kind, index: number): Command =>
  ({ tr, doc }, dispatch) => {
    const parts = partsOf(doc, kind);
    const part = parts[index];
    if (!part || parts.length < 2) return false;
    dispatch?.(into(tr.delete(part.at, part.end), Math.min(index, parts.length - 2), kind));
    return true;
  };

/** Changes places with the one before it or the one after it. */
export const movePart =
  (kind: Kind, index: number, by: 1 | -1): Command =>
  (state, dispatch) => {
    const { tr, doc, selection } = state;
    const parts = partsOf(doc, kind);
    const [own, other] = [parts[index], parts[index + by]];
    if (!own || !other) return false;
    const isInside = selection.from > own.at && selection.to < own.end;
    // The other one moves, so that the caret stays where it is.
    if (by < 0) tr.insert(own.end, whole(doc, other, kind)).delete(other.at, other.end);
    else tr.delete(other.at, other.end).insert(own.at, [...contentOf(doc, other), ...(own.heading ? [] : [titleOf(kind)])]);
    if (!isInside) into(tr, index + by, kind);
    dispatch?.(tr.scrollIntoView());
    return true;
  };

export const nameSheet =
  (index: number, name: string): Command =>
  ({ tr, doc }, dispatch) => {
    const part = partsOf(doc, "excel")[index];
    if (!part || !name.trim()) return false;
    const text = schema.text(name.trim());
    if (part.heading) tr.replaceWith(part.at + 1, startOf(part) - 1, text);
    else tr.insert(part.at, nodes.heading!.create({ level: 1 }, text));
    dispatch?.(tr);
    return true;
  };

// What a slide has

const isCard = (node: Node) => isHeading(node) && node.attrs.level === 3;
const isNote = ({ type, attrs }: Node) => type === nodes.frame && attrs.look === "quote";

/** The boxes beside each other on a slide, and the place of what the speaker says to it, or of the end. */
function boxesOf(part: Part): { cards: Range[]; note: Range | null; rest: number } {
  const cards: Range[] = [];
  let note: Range | null = null;
  let at = startOf(part);
  for (const node of part.content) {
    const end = at + node.nodeSize;
    if (isNote(node)) note ??= { at, end };
    else if (isCard(node)) cards.push({ at, end });
    else if (cards.length > 0 && !note) cards.at(-1)!.end = end;
    at = end;
  }
  return { cards, note, rest: note?.at ?? part.end };
}

const cardAt = (cards: Range[], { selection }: EditorState) => cards.findLastIndex(({ at, end }) => at <= selection.from && selection.from < end);

/** A box beside the others, behind the one with the caret. It begins with its title. */
export const newCard: Command = (state, dispatch) => {
  const part = partWith(state, "slides");
  if (!part) return false;
  const { cards, rest } = boxesOf(part);
  const place = cards[cardAt(cards, state)]?.end ?? rest;
  const tr = state.tr.insert(place, [nodes.heading!.create({ level: 3 }), nodes.paragraph!.create()]);
  dispatch?.(tr.setSelection(caretAt(tr.doc, place)).scrollIntoView());
  return true;
};

/** Goes to what the speaker wants to say to a slide. */
export const speak: Command = (state, dispatch) => {
  const part = partWith(state, "slides");
  if (!part) return false;
  const { note } = boxesOf(part);
  const { tr } = state;
  if (note) tr.setSelection(Selection.near(tr.doc.resolve(note.end - 1), -1));
  else tr.insert(part.end, nodes.frame!.create({ look: "quote" }, nodes.paragraph!.create())).setSelection(caretAt(tr.doc, part.end));
  dispatch?.(tr.scrollIntoView());
  return true;
};

/** Whether the caret is in what the speaker says. */
export const isInNote = ({ selection: { $from } }: EditorState) => around($from, isNote) !== null;

/** Titles take along what belongs to them. */
const moveInDeck =
  (by: 1 | -1): Command =>
  (state, dispatch) => {
    const own = state.selection.$from.node(1) as Node | undefined;
    const part = partWith(state, "slides");
    if (!own || !part) return false;
    if (own === part.heading) return movePart("slides", partAt(state, "slides"), by)(state, dispatch);
    if (!isCard(own)) return move(by, isHeading)(state, dispatch);
    const { cards } = boxesOf(part);
    const index = cardAt(cards, state);
    const [card, other] = [cards[index], cards[index + by]];
    if (!card || !other) return false;
    const { tr, doc } = state;
    if (by < 0) tr.insert(card.end, contentOf(doc, other)).delete(other.at, other.end);
    else tr.delete(other.at, other.end).insert(card.at, contentOf(doc, other));
    dispatch?.(tr.scrollIntoView());
    return true;
  };

/** Moves what has the caret within its slide or its sheet, or else within the document. */
export function moveIn(kind: Kind, by: 1 | -1): Command {
  return kind === "slides" ? moveInDeck(by) : move(by, kind === "excel" ? isHeading : undefined);
}

/** Behind a title people go on below it. What stood behind the caret goes there too. */
const afterTitle: Command = ({ tr, selection }, dispatch) => {
  const { $from, $to, empty } = selection;
  if (!isHeading($from.parent) || !$from.sameParent($to)) return false;
  if (!empty) tr.deleteSelection();
  const pos = tr.selection.from;
  const after = tr.doc.resolve(pos).after();
  const next = tr.doc.nodeAt(after);
  if (pos === after - 1 && next?.type === nodes.paragraph && isBlank(next!)) tr.setSelection(caretAt(tr.doc, after));
  else tr.split(pos, 1, [{ type: nodes.paragraph! }]);
  dispatch?.(tr.scrollIntoView());
  return true;
};

/** Takes away a slide in which there is nothing, from its title. */
const withoutSlide: Command = (state, dispatch) => {
  const part = partWith(state, "slides");
  const { $from, empty } = state.selection;
  if (!part?.heading || !empty || $from.parent !== part.heading || !isBlank(part.heading) || !part.content.every((node) => node.isTextblock && isBlank(node)))
    return false;
  const index = partAt(state, "slides");
  const { tr } = state;
  if (partsOf(tr.doc, "slides").length < 2) return false;
  tr.delete(part.at, part.end).setSelection(index > 0 ? Selection.near(tr.doc.resolve(part.at), -1) : caretAt(tr.doc, 0));
  dispatch?.(tr.scrollIntoView());
  return true;
};

const deckKeys: Record<string, Command> = {
  Enter: afterTitle,
  Backspace: withoutSlide,
  "Alt-Shift-ArrowUp": moveInDeck(-1),
  "Alt-Shift-ArrowDown": moveInDeck(1),
  "Mod-m": newPart("slides"),
};

// A workbook shows one sheet at a time

/** Everything in the sheet with the caret, where there is no table. */
const wholeSheet: Command = (state, dispatch) => {
  const part = partWith(state, "excel");
  if (part) dispatch?.(state.tr.setSelection(TextSelection.between(state.doc.resolve(startOf(part)), state.doc.resolve(part.end))));
  return true;
};

const beside =
  (by: 1 | -1): Command =>
  (state, dispatch) =>
    goToPart("excel", partAt(state, "excel") + by)(state, dispatch) || true;

const bookKeys: Record<string, Command> = {
  "Mod-a": wholeSheet,
  "Mod-PageDown": beside(1),
  "Mod-PageUp": beside(-1),
  "Alt-Shift-ArrowUp": moveIn("excel", -1),
  "Alt-Shift-ArrowDown": moveIn("excel", 1),
};

/** The caret only goes to another sheet when somebody asks for that, and never to a name of a sheet. */
export function oneSheet(): Plugin {
  const isInSheet = ({ from, to }: Selection, part: Part | undefined) => part !== undefined && startOf(part) <= from && to <= part.end;
  return new Plugin({
    filterTransaction: (tr, state) => tr.docChanged || !tr.selectionSet || tr.getMeta(ASKED) === true || isInSheet(tr.selection, partWith(state, "excel")),
    appendTransaction: (_, old, state) => {
      const part = partWith(state, "excel");
      if (!part || isInSheet(state.selection, part) || state.doc.eq(old.doc)) return null;
      return into(state.tr, partAt(state, "excel"), "excel");
    },
  });
}

/** The keys that mean something else in these documents. */
export const partKeysOf = (kind: Kind): Record<string, Command> => (kind === "slides" ? deckKeys : kind === "excel" ? bookKeys : {});
