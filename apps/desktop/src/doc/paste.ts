// What people paste from Word, Excel, the web or another document of Fuku becomes something that the document can hold.
import { DOMSerializer, Fragment, Slice, type Node } from "prosemirror-model";
import { Plugin, TextSelection, type EditorState } from "prosemirror-state";
import { CellSelection, __pastedCells as cellsOf } from "prosemirror-tables";
import { widthOf } from "../changes";
import { around, cellAround, frameOf, insert, isBlank, type Kind } from "./commands";
import { schema, withBreaks } from "./schema";
import { read } from "./text";

const { nodes, marks } = schema;

// The HTML of other programs

const BLOCKS = "p, div, li, ul, ol, dl, dt, dd, h1, h2, h3, h4, h5, h6, blockquote, pre, table, tr, section, article, figure, figcaption, address";
/** What nobody has seen where it was copied, and what Word tells about remarks and changes. */
const HIDDEN = "style, script, title, template, noscript, del[datetime], .MsoCommentReference, .msocomanchor, [style*='mso-element:comment-list'], [hidden]";
const LINE = "p, li, h1, h2, h3, h4, h5, h6";

/** The number or the sign that Word has written before an item. One with words, such as "Điều 1.", becomes a part of the text. */
function markersOf(page: Document): Map<Element, string> {
  const found = new Map<Element, string>();
  for (const sign of page.querySelectorAll("[style*='mso-list']")) {
    const line = sign.closest(LINE);
    if (!line || line === sign || !/mso-list:\s*ignore/i.test(sign.getAttribute("style")!)) continue;
    const text = sign.textContent!.replace(/\s+/g, " ").trim();
    if (/\p{L}{2,} [\dIVXLC]/u.test(text)) {
      line.prepend(`${text} `);
      line.removeAttribute("style");
    } else found.set(line, text);
    sign.remove();
  }
  return found;
}

/** Word has no lists in its HTML, only paragraphs with a sign and a level. */
function withLists(page: Document) {
  const markers = markersOf(page);
  let open: { list: Element; level: number; name: string }[] = [];
  for (const line of page.querySelectorAll("p[style*='mso-list']")) {
    const style = line.getAttribute("style")!;
    const level = Number(/mso-list:[^;]*\blevel(\d)/i.exec(style)?.[1] ?? 0);
    if (level === 0 || line.closest("li")) continue;
    const name = /mso-list:\s*(l\d+)/i.exec(style)?.[1] ?? "";
    if (line.previousElementSibling !== open[0]?.list) open = [];
    while (open.length > 0 && (open.at(-1)!.level > level || (open.at(-1)!.level === level && open.at(-1)!.name !== name))) open.pop();
    if (open.length === 0 || open.at(-1)!.level < level) {
      const [, number, letter] = /(\d+)[.)]?$|(?:^|[^\p{L}])(\p{L}{1,4})[.)]$/u.exec(markers.get(line) ?? "") ?? [];
      const list = page.createElement(number || letter ? "ol" : "ul");
      if (Number(number) > 1) list.setAttribute("start", number!);
      if (open.length > 0) open.at(-1)!.list.lastElementChild!.append(list);
      else line.before(list);
      open.push({ list, level, name });
    }
    const item = page.createElement("li");
    open.at(-1)!.list.append(item);
    item.append(line);
  }
}

/** Excel has the look of its cells in a list of styles. */
function withLooks(page: Document) {
  const styles = [...page.querySelectorAll("style")].map(({ textContent }) => textContent).join("\n");
  for (const [, name, look] of styles.matchAll(/\.(xl\d+)\s*\{([^}]*)\}/g))
    for (const cell of page.querySelectorAll<HTMLElement>(`.${name}`)) {
      if (/font-weight:\s*(?:bold|[6-9]00)/.test(look!)) cell.style.fontWeight = "bold";
      if (/font-style:\s*italic/.test(look!)) cell.style.fontStyle = "italic";
    }
}

/** A cell holds nothing but lines. */
function withLines(cell: Element) {
  const page = cell.ownerDocument;
  for (const inner of cell.querySelectorAll("td, th")) if (inner.nextElementSibling) inner.append(" | ");
  for (const item of cell.querySelectorAll("li")) {
    const list = item.parentElement!;
    const number = [...list.children].indexOf(item) + (Number(list.getAttribute("start")) || 1);
    (item.querySelector("p, div") ?? item).prepend(list.tagName === "OL" ? `${number}. ` : "- ");
  }
  for (const block of [...cell.querySelectorAll(BLOCKS)].reverse()) {
    block.before(page.createElement("br"));
    block.after(page.createElement("br"));
    block.replaceWith(...block.childNodes);
  }
}

/** HTML from other programs with only what the schema knows. `lacks` is whether there were pictures in it. */
export function foreign(html: string, kind: Kind): { html: string; lacks: boolean } {
  const page = new DOMParser().parseFromString(html, "text/html");
  const all = (selector: string) => [...page.body.querySelectorAll<HTMLElement>(selector)];
  withLooks(page);
  all(HIDDEN).forEach((one) => one.remove());
  all("[style]").forEach((one) => one.style.display === "none" && one.remove());
  // Fuku makes the contents itself, but nobody wants to paste nothing.
  const contents = all("p[class^='MsoToc']");
  if (contents.length < all("p").length) contents.forEach((one) => one.remove());
  withLists(page);
  const rename = (one: Element, name: string) => {
    const other = page.createElement(name);
    other.append(...one.childNodes);
    one.replaceWith(other);
  };
  // Only a document for Word begins with its title.
  const titles = all("p.MsoTitle");
  if (titles.length > 0 && kind === "word") for (const level of [5, 4, 3, 2, 1]) all(`h${level}`).forEach((one) => rename(one, `h${level + 1}`));
  titles.forEach((one) => (kind === "word" ? rename(one, "h1") : (one.style.fontWeight = "bold")));
  all("caption").forEach((name) => {
    name.closest("table")?.before(name);
    rename(name, "p");
  });
  all("td, th").forEach((cell) => !cell.parentElement!.closest("td, th") && withLines(cell));
  const lacks = all("img").length > 0;
  // Only Fuku itself may say what is a diagram, a source and so on.
  for (const one of all("*")) for (const { name } of [...one.attributes]) if (/^(data-|class$|id$)/.test(name)) one.removeAttribute(name);
  return { html: page.body.innerHTML, lacks };
}

// What fits into a document

/** Where something goes. `shift` is how much deeper the chapters of the document are than those of other programs, and
 * `isInside` whether the place is in a list or in something set apart. */
export type Place = { kind: Kind; isOwn: boolean; shift: number; isTitled: boolean; isCovered: boolean; isInside: boolean };

const strong = marks.strong!.create();
const inBold = (content: readonly Node[]) => content.map((node) => node.mark(strong.addToSet(node.marks)));
const paragraph = (content: readonly Node[]) => nodes.paragraph!.create(null, Fragment.fromArray([...content]));
const isLatexText = (source: string) => /^[\\%${]/.test(source);

/** The part that all of a slice stands in, if it is only words of one line. */
function lineOf({ content, openStart, openEnd }: Slice): Node | null {
  let inside = content;
  for (let depth = 1; depth <= Math.min(openStart, openEnd) && inside.childCount === 1; depth += 1) {
    const node = inside.firstChild!;
    if (node.isTextblock) return node;
    inside = node.content;
  }
  return null;
}

/** The cell of a table that has no other. */
function onlyCell(content: Fragment): Node | null {
  let inside = content;
  while (inside.childCount === 1) {
    const { type, content: next } = inside.firstChild!;
    if (type === nodes.cell || type === nodes.head) return inside.firstChild;
    if (type !== nodes.table && type !== nodes.row) return null;
    inside = next;
  }
  return null;
}

/** The content of a cell without its empty lines. */
function trimmed(content: readonly Node[]): Node[] {
  const lines: Node[][] = [[]];
  for (const node of content) {
    if (node.type === nodes.line_break) lines.push([]);
    else lines.at(-1)!.push(node);
  }
  const some = lines.filter((line) => line.some((node) => !node.isText || node.text!.trim()));
  return some.flatMap((line, at) => (at > 0 ? [nodes.line_break!.create(), ...line] : line));
}

export function fit(slice: Slice, { kind, isOwn, shift, isTitled, isCovered, isInside }: Place): Slice {
  const isLatex = kind === "pdf";

  const inline = ({ children }: Node): Node[] => {
    const found = children.flatMap((node): Node[] => {
      const own = node.marks.filter(({ type }) => (type === marks.look ? isLatex : type === marks.link ? isOwn && !isLatex : true));
      const { source, label } = node.attrs as { source: string; label: string };
      switch (node.type) {
        case nodes.soft_break:
          return [schema.text(" ", own)];
        case nodes.sign:
          return isLatex ? [node.mark(own)] : label ? [schema.text(label, own)] : [];
        case nodes.unseen_sign:
          return isLatex === isLatexText(source) ? [node.mark(own)] : [];
        case nodes.image:
          return [nodes.image!.create({ ...node.attrs, size: isLatex ? node.attrs.size : "" }, null, own)];
      }
      if (!node.isText || isOwn) return [node.mark(own)];
      const words = node.text!.replace(/[\u00ad\u200b\ufeff]/g, "").replace(/[ \u00a0]+/g, " ");
      return words ? [schema.text(words, own)] : [];
    });
    return [...Fragment.fromArray(found).content];
  };
  const named = (node: Node) => (isBlank(node) ? [] : [paragraph(inline(node))]);

  const row = (node: Node, width: number, isHead: boolean, isFirst: boolean): Node => {
    const isAlone = node.childCount === 1 && width > 1 && !isFirst && !isHead && !isBlank(node.firstChild!);
    // Other programs have a cell over all columns for the name of a group.
    const group = (node.attrs.group as number) || (isAlone && !isOwn ? 1 : 0);
    const cells = node.children.map((cell) => {
      const { colspan, rowspan, align, width } = cell.attrs;
      const type = isHead ? nodes.head! : cell.type;
      const content = isOwn ? inline(cell) : trimmed(inline(cell));
      const isBold = content.length > 0 && content.every((node) => strong.isInSet(node.marks) || !node.isText || !node.text!.trim());
      const isPlain = isBold && !isLatex && (group > 0 || type === nodes.head);
      // Names of columns and groups are bold anyway.
      const looks = isPlain ? content.map((node) => node.mark(strong.removeFromSet(node.marks))) : group > 0 && isLatex ? inBold(content) : content;
      return type.create({ colspan, rowspan, align: isLatex ? null : align, width: isLatex ? width : null }, looks);
    });
    return nodes.row!.create({ group: isLatex ? 0 : group }, cells);
  };

  const table = (node: Node): Node => {
    const rows = node.children.filter(({ childCount }) => childCount > 0);
    const width = widthOf(rows);
    const hasNames = rows.some((row) => row.children.some(({ type }) => type === nodes.head));
    // A professional table always begins with names.
    const isNamed = !hasNames && (isLatex || (!isOwn && rows.length > 1));
    return nodes.table!.create(
      null,
      rows.map((one, at) => row(one, width, at === 0 && isNamed, at === 0)),
    );
  };

  const heading = (node: Node): Node => {
    const { level, label, star } = node.attrs as { level: number; label: string; star: boolean };
    if (isInside || kind === "excel" || (kind === "slides" && (!isOwn || level > 3))) return paragraph(inBold(inline(node)));
    const deep = isOwn ? (level === 1 && isTitled ? shift + 1 : level) : level + shift;
    return nodes.heading!.create({ level: Math.min(deep, isLatex ? 5 : 6), ...(isLatex && { label, star }) }, inline(node));
  };

  const frame = (node: Node): Node[] => {
    const { look } = node.attrs;
    const [first, ...others] = node.children;
    const title = first!.type === nodes.caption ? first! : null;
    const inside = (title ? others : node.children).flatMap((one) => block(one));
    if (isLatex && isOwn) return [nodes.frame!.create({ look }, [...(title ? [nodes.caption!.create({ label: title.attrs.label }, inline(title))] : []), ...(inside.length > 0 ? inside : [paragraph([])])])]; // prettier-ignore
    const all = [...(title && !isBlank(title) ? [paragraph(inBold(inline(title)))] : []), ...inside];
    const isQuote = isOwn && (look === "quote" || (look === "callout" && kind !== "slides"));
    return isQuote && all.length > 0 ? [nodes.frame!.create({ look: "quote" }, all)] : all;
  };

  const list = (node: Node): Node => {
    const items = node.children.map((item) => {
      const inside = item.children.flatMap((one) => (one.type === nodes.heading ? [paragraph(inBold(inline(one)))] : block(one)));
      return nodes.item!.create(null, inside[0]?.type === nodes.paragraph ? inside : [paragraph([]), ...inside]);
    });
    const style = isLatex ? node.attrs.style : null;
    return node.type.create(node.type === nodes.numbers ? { start: node.attrs.start, style } : { style }, items);
  };

  const figure = (node: Node): Node[] => {
    const { kind: sort, text, label } = node.attrs;
    if (isLatex) return [nodes.figure!.create({ kind: sort, text, label }, inline(node))];
    const drawn = sort === "picture" ? paragraph([nodes.image!.create({ path: text })]) : sort === "drawing" ? null : nodes.diagram!.create({ kind: sort, text });
    return [...(drawn ? [drawn] : []), ...named(node)];
  };

  const block = (node: Node): Node[] => {
    const { source, label } = node.attrs as { source: string; label: string };
    // People space things out with empty lines elsewhere.
    if (!isOwn && node.isTextblock && isBlank(node)) return [];
    switch (node.type) {
      case nodes.heading:
        return [heading(node)];
      case nodes.bullets:
      case nodes.numbers:
        return [list(node)];
      case nodes.frame:
        return frame(node);
      case nodes.listing:
        return [nodes.listing!.create({ language: node.attrs.language }, node.content)];
      case nodes.table:
        return [table(node)];
      case nodes.titled: {
        const [name, content] = node.children as [Node, Node];
        return isLatex
          ? [nodes.titled!.create(null, [nodes.caption!.create({ label: name.attrs.label }, inline(name)), table(content)])]
          : [...named(name), table(content)];
      }
      case nodes.figure:
        return figure(node);
      case nodes.diagram:
        return [nodes.diagram!.create({ kind: node.attrs.kind, text: node.attrs.text })];
      case nodes.contents:
        return kind === "excel" || isInside ? [] : [nodes.contents!.create()];
      case nodes.page_break:
        return (kind === "word" || isLatex) && !isInside ? [nodes.page_break!.create()] : [];
      case nodes.other:
        return isLatex ? [nodes.other!.create({ source, label })] : [paragraph([schema.text(label)])];
      case nodes.unseen:
        return isLatex === isLatexText(source) ? [nodes.unseen!.create({ source })] : [];
      case nodes.cover:
        return isLatex && !isCovered && !isInside ? [node] : node.children.flatMap(named);
      default:
        return node.isTextblock ? [paragraph(inline(node))] : [];
    }
  };

  const isCell = (node: Node | null) => node?.type === nodes.cell || node?.type === nodes.head;
  const asWords = (line: Node) => new Slice(Fragment.from(paragraph(isOwn ? inline(line) : trimmed(inline(line)))), 1, 1);
  const line = lineOf(slice);
  // Words out of a cell or a caption are only words.
  if (line && (isCell(line) || [nodes.caption, nodes.fact, nodes.figure].includes(line.type))) return asWords(line);
  const { content } = slice;
  const cell = onlyCell(content);
  if (cell) return asWords(cell);
  if (content.firstChild?.isInline) return new Slice(Fragment.fromArray(inline(paragraph(content.content))), 0, 0);
  if (content.firstChild?.type === nodes.row || isCell(content.firstChild)) {
    const rows = isCell(content.firstChild) ? [nodes.row!.create(null, content)] : content.content;
    const width = widthOf(rows);
    return new Slice(Fragment.fromArray(rows.map((one) => row(one, width, false, false))), 0, 0);
  }
  const all = Slice.maxOpen(Fragment.fromArray(content.content.flatMap(block)), false);
  return new Slice(all.content, Math.min(slice.openStart, all.openStart), Math.min(slice.openEnd, all.openEnd));
}

/** The lines of everything in a slice. */
function linesOf({ content }: Slice, betweenCells: string): Node[][] {
  const found: Node[][] = [];
  const walk = (node: Node, sign = "") => {
    if (node.type === nodes.row) {
      const asLine = (cell: Node) => cell.children.map((one) => (one.type === nodes.line_break ? schema.text(" ") : one));
      found.push(node.children.flatMap((cell, at) => [...(at > 0 ? [schema.text(betweenCells)] : []), ...asLine(cell)]));
    } else if (node.isTextblock) found.push([...(sign ? [schema.text(sign)] : []), ...withBreaks(node.children)]);
    else if (node.type === nodes.bullets || node.type === nodes.numbers)
      node.forEach((item, _, at) =>
        item.forEach((one, _, place) => walk(one, place > 0 ? "" : node.type === nodes.numbers ? `${(node.attrs.start as number) + at}. ` : "- ")),
      );
    else node.forEach((child) => walk(child));
  };
  if (content.firstChild?.isInline) found.push(withBreaks(content.content));
  else content.forEach((node) => walk(node));
  return found.filter((line) => line.some((node) => !node.isText || node.text!.trim()));
}

/** Everything as lines below each other, for a place that can hold no paragraphs. */
export function asLines(slice: Slice, between: Node): Slice {
  const lines = linesOf(slice, " | ");
  const all = lines.flatMap((line, at) => [...(at > 0 ? [between] : []), ...line.map((node) => (node.type === nodes.line_break ? between : node))]);
  return new Slice(Fragment.fromArray(all), 0, 0);
}

const holderOf = ({ selection: { $from } }: EditorState) => around($from, ({ type }) => type === nodes.item || type === nodes.frame);

/** What comes into a document where the caret stands. */
export function pasted(slice: Slice, state: EditorState, kind: Kind, isOwn: boolean): Slice {
  const { doc, selection } = state;
  const { $from, from, to } = selection;
  const isNew = doc.children.every((node) => node.isTextblock && isBlank(node));
  const { shift, isTitled } = kind === "word" && !isNew ? frameOf(doc) : { shift: 0, isTitled: false };
  let isCovered = false;
  doc.forEach((node, at) => void (isCovered ||= node.type === nodes.cover && !(from <= at && at + node.nodeSize <= to)));
  const fitted = fit(slice, { kind, isOwn, shift, isTitled, isCovered, isInside: holderOf(state) !== null });
  if (selection instanceof CellSelection || cellAround($from)) return cellsOf(fitted) ? fitted : asLines(fitted, nodes.line_break!.create());
  return [nodes.caption, nodes.fact, nodes.figure].includes($from.parent.type) ? asLines(fitted, schema.text(" ")) : fitted;
}

/** Some words of a line are only words. A whole line stays the heading or the item that it is. */
function copied(slice: Slice, { selection }: EditorState): Slice {
  if (!(selection instanceof TextSelection) || !selection.$from.sameParent(selection.$to)) return slice;
  const { parent, parentOffset } = selection.$from;
  const isWhole = parentOffset === 0 && selection.$to.parentOffset === parent.content.size;
  return isWhole || parent.type === nodes.paragraph
    ? slice
    : new Slice(Fragment.from(paragraph(withBreaks(parent.cut(parentOffset, selection.$to.parentOffset).children))), 1, 1);
}

/** Chatbots give what they have written as Markdown, which nobody wants to see. */
const MARKDOWN = /^ {0,3}(?:#{1,6} +\S|```)|^\|.*\|[ \t]*\r?\n\|[ :|-]+\|[ \t]*$|\*\*[^\s*][^*\n]*\*\*/m;

export function fromMarkdown(text: string): Slice | null {
  if (!MARKDOWN.test(text)) return null;
  let isCode = false;
  const lines = text.split(/\r\n?|\n/).map((line) => {
    const isFence = /^\s*```/.test(line);
    if (isFence) isCode = !isCode;
    // Signs of HTML are words, except for the ends of lines.
    return isFence || isCode ? line : line.replace(/<(?!br\s*\/?>)/gi, "\\<");
  });
  return Slice.maxOpen(read(lines.join("\n"), "markdown").doc.content, false);
}

/** What Fuku gives to other programs, with a sign to know it again. Others are made with the same library. */
class Copier extends DOMSerializer {
  override serializeFragment(content: Fragment, options?: { document?: Document }, target?: HTMLElement | DocumentFragment): HTMLElement | DocumentFragment {
    const page = super.serializeFragment(content, options, target);
    // With a target, this is only the inside of a part.
    if (target) return page;
    (page.firstChild as HTMLElement | null)?.setAttribute?.(SIGN, "");
    // The lines of tables only come from the style of the app.
    page.querySelectorAll<HTMLElement>("table").forEach(({ style }) => (style.borderCollapse = "collapse"));
    page.querySelectorAll<HTMLElement>("th, td").forEach(({ style }) => (style.border = "1px solid #a1a1aa"));
    return page;
  }
}
const SIGN = "data-fuku";

type Pasting = {
  kind: Kind;
  /** Takes pictures from the clipboard. */
  onPictures: (files: File[]) => void;
  /** Some pictures stay behind, as other programs only tell where they are. */
  onLack: () => void;
};

export function pasting({ kind, onPictures, onLack }: Pasting): Plugin {
  let [isOwn, lacks] = [false, false];
  const isThing = ({ type, isTextblock, firstChild }: Node) => type === nodes.table || type === nodes.diagram || (isTextblock && firstChild?.type === nodes.image);
  return new Plugin({
    props: {
      transformPastedHTML: (html) => {
        isOwn = html.includes(SIGN);
        if (isOwn) return html;
        const found = foreign(html, kind);
        lacks = found.lacks;
        return found.html;
      },
      transformPastedText: (text) => {
        isOwn = false;
        return text;
      },
      clipboardTextParser: (text, _, plain) => ((!plain && fromMarkdown(text)) || null) as Slice,
      transformPasted: (slice, { state }) => pasted(slice, state, kind, isOwn),
      transformCopied: (slice, { state }) => copied(slice, state),
      clipboardSerializer: new Copier(DOMSerializer.nodesFromSchema(schema), DOMSerializer.marksFromSchema(schema)),
      clipboardTextSerializer: (slice) =>
        linesOf(slice, "\t")
          .map((line) => line.map((node) => node.text ?? node.type.spec.leafText?.(node) ?? "").join(""))
          .join("\n"),
      handlePaste: ({ state, dispatch }, { clipboardData }, slice) => {
        const lacked = lacks;
        lacks = false;
        const pictures = [...(clipboardData?.files ?? [])].filter(({ type }) => type.startsWith("image/"));
        // Excel puts a picture of the cells beside the cells.
        if (pictures.length > 0 && !slice.content.textBetween(0, slice.content.size, " ", " ").trim()) {
          onPictures(pictures);
          return true;
        }
        if (lacked) onLack();
        // Lists of sheets and slides hold nothing but words.
        const parts = slice.content.content;
        return (kind === "excel" || kind === "slides") && parts.some(isThing) && holderOf(state) !== null && insert(kind, ...parts)(state, dispatch);
      },
      // Windows does not let anything be dragged within the app, so it is not possible elsewhere either.
      handleDrop: () => true,
      handleDOMEvents: {
        dragstart: (_, event) => {
          event.preventDefault();
          return true;
        },
      },
    },
  });
}
