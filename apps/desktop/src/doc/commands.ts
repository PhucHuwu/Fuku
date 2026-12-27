// What people can do with the text of a document while they change it, as they know it from Word. Nothing here needs a
// window. Tables are in `tables.ts`, slides and sheets in `parts.ts`.
import { baseKeymap, chainCommands, lift, newlineInCode, selectAll, toggleMark } from "prosemirror-commands";
import { redo, undo } from "prosemirror-history";
import { wrappingInputRule, type InputRule } from "prosemirror-inputrules";
import type { Attrs, Node, ResolvedPos } from "prosemirror-model";
import { liftListItem, sinkListItem, splitListItem, wrapInList } from "prosemirror-schema-list";
import { EditorState, NodeSelection, Plugin, Selection, TextSelection, type Command, type Transaction } from "prosemirror-state";
import { t } from "../i18n";
import { schema, type Sources } from "./schema";

const { nodes, marks } = schema;
const item = nodes.item!;

/** What a document becomes. */
export type Kind = "word" | "excel" | "slides" | "pdf";
export const kindOf = (name: string): Kind => (name.endsWith(".xlsx") ? "excel" : name.endsWith(".pptx") ? "slides" : name.endsWith(".pdf") ? "pdf" : "word");

/** From `at` to `end` in the document. */
export type Range = { at: number; end: number };
/** A part, and the place in front of it. */
export type Spot = { node: Node; at: number };
type Holder = Spot & { depth: number };

/** The closest part around a place that fits. */
export function around($at: ResolvedPos, fits: (node: Node) => boolean): Holder | null {
  for (let depth = $at.depth; depth > 0; depth -= 1) {
    const node = $at.node(depth);
    if (fits(node)) return { node, at: $at.before(depth), depth };
  }
  return null;
}

const isList = ({ type }: Node) => type === nodes.bullets || type === nodes.numbers;
const listAround = ($at: ResolvedPos) => around($at, isList);
export const cellAround = ($at: ResolvedPos) => around($at, ({ type }) => type === nodes.cell || type === nodes.head);

/** One command after the other, as one step for the user. The ones that are not possible are left out. */
export const inTurn =
  (...commands: Command[]): Command =>
  (state, dispatch) => {
    const all = state.tr;
    let now = state;
    let did = false;
    for (const command of commands) {
      const isDone = command(now, (one) => {
        one.steps.forEach((step) => all.step(step));
        now = now.apply(one);
      });
      did ||= isDone;
    }
    if (!did) return false;
    dispatch?.(all.setSelection(Selection.fromJSON(all.doc, now.selection.toJSON())).scrollIntoView());
    return true;
  };

export const isUnseen = ({ type }: Node) => type === nodes.unseen || type === nodes.unseen_sign;
/** Whether nobody sees anything in a text. */
export const isBlank = (text: Node) => text.children.every((node) => isUnseen(node) || (node.isText && !node.text!.trim()));
const isWords = ({ type }: Node) => type === nodes.paragraph || type === nodes.heading;

// Styles

/** A paragraph above the title of a paper is shorter than this. */
const LONGEST_ABOVE = 120;

/** What the headings of a document for Word are for, as `layout.rs` has it: a single one at the top is its title, and the
 * highest of the others are the chapters. `shift` is how much deeper these are than a first level. `top` counts the lines
 * above the title. */
export function frameOf(doc: Node): { isTitled: boolean; shift: number; top: number } {
  const seen = doc.children.filter((node) => !isUnseen(node) && !(node.type === nodes.paragraph && isBlank(node)));
  const isAbove = (node: Node) =>
    node.type === nodes.paragraph && [...node.textContent].length < LONGEST_ABOVE && !node.children.some(({ type }) => type === nodes.image);
  const count = seen.findIndex((node) => !isAbove(node));
  const top = count < 0 ? seen.length : count;
  const levels = seen.flatMap((node) => (node.type === nodes.heading ? [node.attrs.level as number] : []));
  const isTitled = levels.filter((level) => level === 1).length === 1 && seen[top]?.type === nodes.heading && seen[top]!.attrs.level === 1;
  const others = isTitled ? levels.slice(1) : levels;
  return { isTitled, shift: others.length > 0 ? Math.min(...others) - 1 : 1, top };
}

/** What a paragraph can be, by the names that people know. Ctrl and Alt with its place in this list choose one. */
export function stylesOf(doc: Node, kind: Kind): { level: number; name: string }[] {
  const text = { level: 0, name: t("Văn bản thường") };
  if (kind === "excel") return [];
  if (kind === "slides") return [text, ...[t("Slide bìa hoặc mở phần"), t("Tiêu đề slide"), t("Tên thẻ")].map((name, at) => ({ level: at + 1, name }))];
  const shift = kind === "word" ? frameOf(doc).shift : 0;
  const chapters = [1, 2, 3, 4].map((number) => ({ level: shift + number, name: t("Tiêu đề {0}", number) })).filter(({ level }) => level <= 6);
  return [text, ...chapters, ...(shift > 0 ? [{ level: 1, name: t("Tên tài liệu") }] : [])];
}

/** What the paragraph with the caret is: 0 for text, and else the level of the heading. Null for something else, such as a cell. */
export function styleAt({ selection: { $from } }: EditorState): number | null {
  const { type, attrs } = $from.parent;
  return type === nodes.heading ? (attrs.level as number) : type === nodes.paragraph ? 0 : null;
}

/** Takes the paragraphs that are marked out of all lists around them. */
const outOfLists: Command = (state, dispatch) => {
  const { tr, selection } = state;
  for (let isDone = false; !isDone; ) {
    const [from, to] = [tr.mapping.map(selection.from), tr.mapping.map(selection.to)];
    let list: Range | null = null;
    tr.doc.nodesBetween(from, to, (node, at) => {
      if (isList(node)) list ??= { at, end: at + node.nodeSize };
      return !list && !node.isTextblock;
    });
    if (!list) break;
    const { at, end } = list as Range;
    const part = TextSelection.between(tr.doc.resolve(Math.max(from, at + 1)), tr.doc.resolve(Math.min(to, end - 1)));
    isDone = !liftListItem(item)(EditorState.create({ doc: tr.doc, selection: part }), ({ steps }) => steps.forEach((step) => tr.step(step)));
  }
  if (!tr.docChanged) return false;
  dispatch?.(tr);
  return true;
};

/** Makes headings of the paragraphs that are marked, or text of the headings. */
const turnInto =
  (level: number): Command =>
  ({ selection, doc, tr }, dispatch) => {
    for (const { $from, $to } of selection.ranges)
      doc.nodesBetween($from.pos, $to.pos, (node, at, parent) => {
        if (!isWords(node)) return;
        const { origin, label = "", star = false, level: old = 0 } = node.attrs;
        // Headings stand in no list or frame.
        if (old === level || (level > 0 && parent !== doc)) return false;
        tr.setNodeMarkup(at, level === 0 ? nodes.paragraph : nodes.heading, level === 0 ? { origin } : { origin, level, label, star });
        return false;
      });
    if (!tr.docChanged) return false;
    dispatch?.(tr.scrollIntoView());
    return true;
  };

export const setStyle = (level: number): Command => (level === 0 ? turnInto(0) : inTurn(outOfLists, turnInto(level)));

type Look = "strong" | "em" | "strike";
export const toggle = (look: Look) => toggleMark(marks[look]!);

/** Whether the caret stands in text that looks like this, or all of what is marked does. */
export function hasLook({ doc, selection, storedMarks }: EditorState, look: Look): boolean {
  const mark = marks[look]!;
  if (selection.empty) return Boolean(mark.isInSet(storedMarks ?? selection.$from.marks()));
  let [some, all] = [false, true];
  for (const { $from, $to } of selection.ranges)
    doc.nodesBetween($from.pos, $to.pos, (node) => {
      if (!node.isText) return;
      some = true;
      all &&= Boolean(mark.isInSet(node.marks));
    });
  return some && all;
}

// Lists

export type ListKind = "bullets" | "numbers";
export const listAt = ({ selection: { $from } }: EditorState): ListKind | null => (listAround($from)?.node.type.name as ListKind | undefined) ?? null;

/** A list behind a paragraph goes on counting where the one before it has ended. */
const countOn: Command = ({ tr, selection: { $from } }, dispatch) => {
  const holder = $from.node(-1);
  const [before, after] = [-1, 1].map((by) => holder.maybeChild($from.index(-1) + by));
  if (holder.type === item || before?.type !== nodes.numbers || after?.type !== nodes.numbers) return false;
  dispatch?.(tr.setNodeAttribute($from.after(), "start", (before!.attrs.start as number) + before!.childCount));
  return true;
};

export const indent = sinkListItem(item);
/** Takes an item out of its list. */
export const outdent: Command = (state, dispatch) => listAround(state.selection.$from) !== null && inTurn(liftListItem(item), countOn)(state, dispatch);

/** Begins a list, changes its kind, or ends it. */
export const toggleList =
  (kind: ListKind): Command =>
  (state, dispatch) => {
    const list = listAround(state.selection.$from);
    if (!list) return !cellAround(state.selection.$from) && inTurn(setStyle(0), wrapInList(nodes[kind]!))(state, dispatch);
    if (list.node.type.name === kind) return outdent(state, dispatch);
    dispatch?.(state.tr.setNodeMarkup(list.at, nodes[kind], { origin: list.node.attrs.origin }));
    return true;
  };

// The keys that take something away

/** The first or the last text in a part. Without any, it is the part itself. `open` is whether text can be joined with it. */
function edgeOf({ node, at }: Spot, by: 1 | -1): Spot & { open: boolean } {
  let open = true;
  while (!node.isTextblock && !node.isLeaf) {
    if (node.type.spec.isolating || node.type === nodes.frame) open = false;
    const all = by < 0 ? node.children.toReversed() : node.children;
    const next = all.findIndex((one) => !isUnseen(one));
    if (next < 0) break;
    const passed = all.slice(0, next + (by < 0 ? 1 : 0)).reduce((sum, { nodeSize }) => sum + nodeSize, 0);
    at += 1 + (by < 0 ? node.content.size - passed : passed);
    node = all[next]!;
  }
  return { node, at, open: open && isWords(node) };
}

/** What comes right before a text or after it, without what nobody sees. Null where a box ends, such as a cell. */
function besideText($at: ResolvedPos, by: 1 | -1): (Spot & { open: boolean }) | null {
  for (let depth = $at.depth; depth > 0; depth -= 1) {
    const { type } = $at.node(depth);
    if (type.spec.isolating || type === nodes.frame) return null;
    const holder = $at.node(depth - 1);
    let index = $at.index(depth - 1) + by;
    let at = by < 0 ? $at.before(depth) : $at.after(depth);
    let node = holder.maybeChild(index);
    for (; node && isUnseen(node); node = holder.maybeChild((index += by))) at += by * node.nodeSize;
    if (node) return edgeOf({ node, at: by < 0 ? at - node.nodeSize : at }, by);
  }
  return null;
}

/** Whether nothing that can be seen stands between the caret and the end of its text. */
function isAtEnd({ parent, parentOffset }: ResolvedPos, by: 1 | -1): boolean {
  const { content } = parent;
  return (by < 0 ? content.cut(0, parentOffset) : content.cut(parentOffset)).content.every(isUnseen);
}

const letters = new Intl.Segmenter("vi");
/** The first or the last letter of a text, with its accents. */
const letterOf = (text: string, by: 1 | -1) => [...letters.segment(text)].at(by < 0 ? -1 : 0)?.segment ?? "";

/** Takes away the letter behind something that nobody sees, and not that. */
function letterBehind({ tr, selection: { $from } }: EditorState, by: 1 | -1): Transaction | null {
  const next = (at: number) => (by < 0 ? tr.doc.resolve(at).nodeBefore : tr.doc.resolve(at).nodeAfter);
  let at = $from.pos;
  let node = next(at);
  if (!node || !isUnseen(node)) return null;
  for (; node && isUnseen(node); node = next(at)) at += by * node.nodeSize;
  if (!node) return null;
  const size = node.isText ? letterOf(node.text!, by).length : node.nodeSize;
  return tr.delete(Math.min(at, at + by * size), Math.max(at, at + by * size));
}

/** What Backspace does at the beginning of a text, and Delete at its end. */
const join =
  (kind: Kind, by: 1 | -1): Command =>
  (state, dispatch) => {
    const { tr, doc, selection } = state;
    const { $from, empty } = selection;
    const own = $from.parent;
    if (!empty || !own.isTextblock) return false;
    const did = (tr: Transaction) => {
      dispatch?.(tr.scrollIntoView());
      return true;
    };
    if (!isAtEnd($from, by)) {
      const less = letterBehind(state, by);
      return less !== null && did(less);
    }
    const holder = $from.node(-1);
    const isFirst = holder.children.slice(0, $from.index(-1)).every(isUnseen);
    if (own.type === nodes.caption && by < 0 && isBlank(own)) {
      // An empty name is taken away.
      if (holder.type === nodes.titled) return did(tr.replaceWith($from.before(-1), $from.after(-1), holder.lastChild!).setSelection(caretAt(tr.doc, $from.before(-1))));
      if (holder.childCount > 1) return did(tr.delete($from.before(), $from.after()).setSelection(caretAt(tr.doc, $from.before())));
      return did(tr.replaceWith($from.before(-1), $from.after(-1), nodes.paragraph!.create()).setSelection(caretAt(tr.doc, $from.before(-1))));
    }
    if (own.type === nodes.figure && by < 0 && isBlank(own)) return did(tr.setSelection(NodeSelection.create(doc, $from.before())));
    if (own.type === nodes.listing && by < 0 && own.childCount === 0) return did(tr.setNodeMarkup($from.before(), nodes.paragraph));
    if (!isWords(own)) return true;
    // What is a box of its own in PowerPoint stays one.
    const isBox = (node: Node) => kind === "slides" && node.type === nodes.heading;
    if (by < 0) {
      if (holder.type === item && $from.index(-1) === 0) return outdent(state, dispatch);
      if (holder.type === nodes.frame && isFirst) return lift(state, dispatch);
      if (isBox(own) && (own.attrs.level < 3 || !isBlank(own))) return true;
    }
    const other = besideText($from, by);
    // The name of a sheet stands somewhere else.
    if (!other || (kind === "excel" && other.node.type === nodes.heading)) {
      if (by < 0 && own.type === nodes.heading) setStyle(0)(state, dispatch);
      return true;
    }
    const $other = doc.resolve(other.at);
    const isPair = $other.depth === $from.depth - 1 && $other.parent === holder;
    const end = other.at + other.node.nodeSize;
    /** Whether a text is empty and nothing asks for one in its place. */
    const isSpare = (text: Node, index: number) => isBlank(text) && holder.canReplace(index, index + 1);
    const isOwnSpare = isSpare(own, $from.index(-1));
    if (other.open && !isBox(own) && !isBox(other.node)) {
      // The one that has words keeps its style.
      if (isPair && by < 0 && isSpare(other.node, $other.index())) return did(tr.delete(other.at, end));
      if (isPair && by > 0 && isOwnSpare) return did(tr.delete($from.before(), $from.after()).setSelection(caretAt(tr.doc, tr.mapping.map(other.at))));
      const [from, to] = by < 0 ? [end - 1, $from.before() + 1] : [$from.after() - 1, other.at + 1];
      const hidden: Node[] = [];
      doc.nodesBetween(from, to, (node) => void (node.type === nodes.unseen && hidden.push(node)));
      tr.delete(from, to).setSelection(TextSelection.create(tr.doc, from));
      if (hidden.length > 0) return did(tr.insert(tr.selection.$from.after(), hidden));
      // Lists that come together this way are one.
      const depth = Math.min($from.depth, $other.depth + 1);
      const [holding, after] = [tr.selection.$from.node(depth), tr.selection.$from.after(depth)];
      return did(isList(holding) && tr.doc.nodeAt(after)?.type === holding.type ? tr.join(after) : tr);
    }
    if (other.node.isTextblock && other.node.type !== nodes.figure) {
      if (isOwnSpare) tr.delete($from.before(), $from.after());
      return did(tr.setSelection(Selection.near(tr.doc.resolve(by < 0 ? end - 1 : tr.mapping.map(other.at) + 1), by)));
    }
    if (other.node.type === nodes.page_break) return did(tr.delete(other.at, end));
    return did(tr.setSelection(NodeSelection.create(doc, other.at)));
  };

/** The first place for the caret from here on. */
export const caretAt = (doc: Node, at: number) => Selection.near(doc.resolve(Math.min(at, doc.content.size)), 1);

// Enter

/** A new line in the same paragraph. */
export const breakLine: Command = (state, dispatch) => {
  const { parent } = state.selection.$from;
  if (parent.type.spec.code) return newlineInCode(state, dispatch);
  if (!parent.inlineContent) return false;
  dispatch?.(state.tr.replaceSelectionWith(nodes.line_break!.create(), false).scrollIntoView());
  return true;
};

/** Behind the name of a table people go on in it, and behind that of a picture below it. */
const afterName: Command = ({ selection: { $from }, tr }, dispatch) => {
  const { type } = $from.parent;
  if (type !== nodes.caption && type !== nodes.figure && type !== nodes.fact) return false;
  const after = $from.after();
  const next = tr.doc.resolve(after).nodeAfter;
  if (type === nodes.figure ? !next?.isTextblock : !next && $from.node(-1).type === nodes.frame) tr.insert(after, nodes.paragraph!.create());
  dispatch?.(tr.setSelection(caretAt(tr.doc, after)).scrollIntoView());
  return true;
};

/** An empty line at the end of code ends it. */
const outOfCode: Command = ({ selection: { $from, empty }, tr }, dispatch) => {
  const { parent, parentOffset, pos } = $from;
  if (!empty || parent.type !== nodes.listing || parentOffset < parent.content.size || !parent.textContent.endsWith("\n")) return false;
  tr.insert($from.after(), nodes.paragraph!.create()).delete(pos - 1, pos);
  dispatch?.(tr.setSelection(caretAt(tr.doc, tr.mapping.map($from.after()))).scrollIntoView());
  return true;
};

/** An empty item ends the list. */
const outOfList: Command = (state, dispatch) => {
  const { $from, empty } = state.selection;
  return empty && $from.depth > 1 && $from.node(-1).type === item && $from.node(-1).childCount === 1 && isBlank($from.parent) && outdent(state, dispatch);
};

// New parts, and moving them

/** Those that have their place between the parts of the document, and not within one. */
const isOutside = ({ type }: Node) => type === nodes.page_break || type === nodes.contents || type === nodes.heading;

/** Puts something new below the paragraph with the caret, or in its place if that is empty. */
export const insert =
  (kind: Kind, ...parts: Node[]): Command =>
  ({ selection, tr }, dispatch) => {
    if (!dispatch) return true;
    const { $from } = selection;
    const picked = selection instanceof NodeSelection && !selection.node.isInline;
    // The closest place that takes it, which is never in a table.
    let depth = $from.depth + (picked ? 1 : 0);
    const isInside = (kind === "word" || kind === "pdf") && !parts.some(isOutside);
    const takes = ({ type }: Node) => type === nodes.doc || (isInside && (type === nodes.item || type === nodes.frame));
    while (depth > 1 && !takes($from.node(depth - 1))) depth -= 1;
    let [at, end] = [selection.to, selection.to];
    if (depth <= $from.depth && depth > 0) {
      const own = $from.node(depth);
      const isFree = own.type === nodes.paragraph && isBlank(own) && !($from.node(depth - 1).type === item && $from.index(depth - 1) === 0);
      [at, end] = [isFree ? $from.before(depth) : $from.after(depth), $from.after(depth)];
    }
    tr.replaceWith(at, end, parts);
    // People go on in what is new, if there is something to write, and else below it.
    const size = parts.reduce((sum, { nodeSize }) => sum + nodeSize, 0);
    const blank = firstBlank(tr.doc, at, at + size);
    if (blank !== null) tr.setSelection(TextSelection.create(tr.doc, blank));
    else {
      if (!tr.doc.resolve(at + size).nodeAfter?.isTextblock) tr.insert(at + size, nodes.paragraph!.create());
      tr.setSelection(caretAt(tr.doc, at + size));
    }
    dispatch(tr.scrollIntoView());
    return true;
  };

/** The first place between two others where something is still to be written. */
export function firstBlank(doc: Node, from: number, to: number): number | null {
  let found: number | null = null;
  doc.nodesBetween(from, to, (node, at) => {
    if (found === null && at >= from && node.isTextblock && node.content.size === 0) found = at + 1;
    return found === null;
  });
  return found;
}

/** A picture of the project. In a professional document it has a name and a number. */
export const newPicture = (path: string, kind: Kind): Node =>
  kind === "pdf" ? nodes.figure!.create({ kind: "picture", text: path }) : nodes.paragraph!.create(null, nodes.image!.create({ path }));
export const newContents = () => nodes.contents!.create();
export const newPage = () => nodes.page_break!.create();
/** Something to take note of. */
export const newNote = (title: string): Node => nodes.frame!.create({ look: "callout" }, [nodes.caption!.create(null, schema.text(title)), nodes.paragraph!.create()]);

const hasPicture = (node: Node | null) =>
  node !== null && (node.type === nodes.diagram || (node.type === nodes.paragraph && node.children.some(({ type }) => type === nodes.image)));
/** Whether a part is the name of the picture above it, which stands in italics below it. */
const isNameIn = (parent: Node, index: number) =>
  hasPicture(parent.maybeChild(index - 1)) &&
  parent.maybeChild(index)?.type === nodes.paragraph &&
  parent.child(index).childCount > 0 &&
  parent.child(index).children.every((child) => marks.em!.isInSet(child.marks));

const sizeOf = (all: readonly Node[]) => all.reduce((sum, { nodeSize }) => sum + nodeSize, 0);

/** The parts that a selection is in, together with the name of a picture. */
function partsWith({ $from, $to }: Selection): { parent: Node; first: number; last: number; start: number; end: number } | null {
  const range = $from.blockRange($to, (node) => node.type === nodes.doc || node.type === nodes.frame || isList(node));
  if (!range) return null;
  const { parent, startIndex, endIndex } = range;
  const [first, last] = [isNameIn(parent, startIndex) ? startIndex - 1 : startIndex, isNameIn(parent, endIndex) ? endIndex + 1 : endIndex];
  const start = range.start - sizeOf(parent.children.slice(first, startIndex));
  return { parent, first, last, start, end: range.end + sizeOf(parent.children.slice(endIndex, last)) };
}

/** Moves the part with the caret above the one before it, or below the one after it. An item stays in its list, and a
 * picture with its name. */
export const move =
  (by: 1 | -1, isWall: (node: Node) => boolean = () => false): Command =>
  ({ selection, tr }, dispatch) => {
    const range = partsWith(selection);
    if (!range) return false;
    const { parent, first, last, start, end } = range;
    let index = by < 0 ? first - 1 : last;
    while (parent.maybeChild(index) && isUnseen(parent.child(index))) index += by;
    const other = parent.maybeChild(index);
    if (!other || isWall(other) || parent.children.slice(first, last).some(isWall)) return false;
    if (by < 0 ? isNameIn(parent, index) : isNameIn(parent, index + 1)) index += by;
    // The other one moves, so that the caret stays where it is.
    const between = by < 0 ? parent.children.slice(index, first) : parent.children.slice(last, index + 1);
    const size = sizeOf(between);
    if (by < 0) tr.insert(end, between).delete(start - size, start);
    else tr.delete(end, end + size).insert(start, between);
    dispatch?.(tr.scrollIntoView());
    return true;
  };

/** Takes away something without words, and its name with it. */
export const removeThing: Command = ({ selection, tr }, dispatch) => {
  const range = partsWith(selection);
  if (!(selection instanceof NodeSelection) || !range) return false;
  const { parent } = selection.$from;
  const isAlone = !selection.node.isInline || (parent.type === nodes.paragraph && parent.childCount === 1);
  const [from, to] = isAlone ? [range.start, range.end] : [selection.from, selection.to];
  tr.delete(from, to);
  dispatch?.(tr.setSelection(caretAt(tr.doc, from)).scrollIntoView());
  return true;
};

// Keys

const nothing: Command = () => true;

export const keysOf = (kind: Kind): Record<string, Command> => ({
  ...baseKeymap,
  "Mod-a": selectAll,
  "Mod-z": undo,
  "Mod-y": redo,
  "Shift-Mod-z": redo,
  // The app has another use for some of these keys.
  "Mod-b": chainCommands(toggle("strong"), nothing),
  "Mod-i": chainCommands(toggle("em"), nothing),
  Enter: chainCommands(afterName, outOfCode, outOfList, splitListItem(item, {}), baseKeymap.Enter!),
  "Shift-Enter": breakLine,
  "Alt-Enter": breakLine,
  Backspace: chainCommands(join(kind, -1), baseKeymap.Backspace!),
  "Mod-Backspace": chainCommands(join(kind, -1), baseKeymap["Mod-Backspace"]!),
  Delete: chainCommands(join(kind, 1), baseKeymap.Delete!),
  "Mod-Delete": chainCommands(join(kind, 1), baseKeymap["Mod-Delete"]!),
  Tab: chainCommands(indent, afterName, nothing),
  // Where there is no list, this is the way out for those who have no mouse.
  "Shift-Tab": outdent,
  ...(kind !== "excel" && {
    "Alt-Shift-ArrowUp": move(-1),
    "Alt-Shift-ArrowDown": move(1),
    "Mod-Shift-8": toggleList("bullets"),
    "Mod-Shift-7": toggleList("numbers"),
  }),
  ...((kind === "word" || kind === "pdf") && { "Mod-Enter": insert(kind, newPage()) }),
});

/** What becomes a list while people type, as in Word. */
export const RULES: InputRule[] = [
  wrappingInputRule(/^\s*[-*•]\s$/, nodes.bullets!),
  wrappingInputRule(
    /^(\d{1,2})[.)]\s$/,
    nodes.numbers!,
    ([, start]) => ({ start: Number(start) }),
    ([, start], list) => list.childCount + (list.attrs.start as number) === Number(start),
  ),
];

// What always holds

/** Every part has its own number, also after one was split or copied. The number stays with the part that is still as it
 * was read. No two parts have the same label. */
export function unique(sources: Sources): Plugin {
  return new Plugin({
    appendTransaction: (changes, _, { doc, tr }) => {
      if (!changes.some(({ docChanged }) => docChanged)) return null;
      const known = new Map<number, Spot>();
      const labels = new Set<string>();
      const clear = new Map<number, Attrs>();
      doc.descendants((node, at) => {
        const { origin, label } = node.attrs as { origin?: number | null; label?: string };
        if (origin) {
          const other = known.get(origin);
          const isOld = (node: Node) => sources.get(origin)?.node.eq(node);
          if (!other) known.set(origin, { at, node });
          else if (isOld(node) && !isOld(other.node)) {
            clear.set(other.at, { ...other.node.attrs, origin: null });
            known.set(origin, { at, node });
          } else clear.set(at, { ...node.attrs, origin: null });
        }
        // Only what other places call a part by. Some things have a label for people.
        if (label?.startsWith("\\label")) {
          if (labels.has(label)) clear.set(at, { ...(clear.get(at) ?? node.attrs), label: "" });
          labels.add(label);
        }
        return !node.isTextblock;
      });
      if (clear.size === 0) return null;
      for (const [at, attrs] of clear) for (const name of ["origin", "label"]) if (name in attrs) tr.setNodeAttribute(at, name, attrs[name]);
      return tr;
    },
  });
}

/** Whether people could not go on writing below the last part. */
export function lacksEnd(doc: Node, kind: Kind): boolean {
  const last = doc.children.findLast((node) => !isUnseen(node));
  if (kind === "excel" || !last) return false;
  return !isWords(last) && !isList(last) && !(kind === "slides" && last.type === nodes.frame);
}

/** Below a table or a picture at the end, there is a paragraph to go on. It is not written while it is empty. */
export const withEnd = (kind: Kind) =>
  new Plugin({
    appendTransaction: (changes, _, { doc, tr }) =>
      changes.some(({ docChanged }) => docChanged) && lacksEnd(doc, kind) ? tr.insert(doc.content.size, nodes.paragraph!.create()) : null,
  });
