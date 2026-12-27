// Reads the Markdown of a document, and writes what somebody has changed. The dialect is the one of `markdown.rs`: tables
// and strikethrough, sources such as [[a.txt:3]], pictures whose paths have spaces, and rows that name a group.
import { Fragment, type Mark, type Node } from "prosemirror-model";
import type { List, PhrasingContent, RootContent, Table, TableRow } from "mdast";
import { fromMarkdown } from "mdast-util-from-markdown";
import { gfmStrikethroughFromMarkdown } from "mdast-util-gfm-strikethrough";
import { gfmTableFromMarkdown } from "mdast-util-gfm-table";
import { gfmStrikethrough } from "micromark-extension-gfm-strikethrough";
import { gfmTable } from "micromark-extension-gfm-table";
import { DIAGRAMS } from "../diagrams";
import { CITATION } from "../logic";
import { newOrigin, rawOf, schema, sourceOf, type Paper, type Source, type Sources } from "./schema";

const { nodes, marks } = schema;

/** Stands for something that Markdown would take apart. It is as long as that, so that all other places stay the same. */
const [FIRST, REST, DIGIT] = ["\uE000", "\uE001", 0xe010];
const HIDDEN = /\uE000([\uE010-\uE019]+)\uE001*/g;
const PICTURE = /(!\[[^\]\n]*\]\()([^<>\n]+?\.(?:png|jpe?g|gif|webp|bmp))(?=\))/gi;

function hide(text: string): [string, string[]] {
  const found: string[] = [];
  const sign = (part: string) => {
    const digits = [...String(found.push(part) - 1)].map((digit) => String.fromCharCode(DIGIT + Number(digit))).join("");
    return FIRST + digits + REST!.repeat(Math.max(0, part.length - 1 - digits.length));
  };
  return [text.replace(CITATION, sign).replace(PICTURE, (_, before: string, path: string) => before + sign(path)), found];
}

const numberOf = (digits: string) => Number([...digits].map((digit) => digit.charCodeAt(0) - DIGIT).join(""));

type Reader = { text: string; found: string[]; sources: Sources };

const shown = ({ found }: Reader, text: string) => text.replace(HIDDEN, (_, digits: string) => found[numberOf(digits)]!);

export function read(text: string): Paper {
  const [masked, found] = hide(text);
  const tree = fromMarkdown(masked, {
    extensions: [gfmTable(), gfmStrikethrough()],
    mdastExtensions: [gfmTableFromMarkdown(), gfmStrikethroughFromMarkdown()],
  });
  const reader: Reader = { text, found, sources: new Map() };
  const blocks = blocksOf(reader, tree.children, 0, true, text.length);
  return {
    doc: nodes.doc!.create(null, blocks.length > 0 ? blocks : [nodes.paragraph!.create()]),
    sources: reader.sources,
    lead: text.slice(0, tree.children[0]?.position!.start.offset ?? text.length),
  };
}

/** Text that stands further in, as it would be on its own. Nothing when some of its lines do not stand in as far. */
function outdented(text: string, column: number): string | null {
  if (column === 0) return text;
  const [first, ...rest] = text.split("\n");
  const blank = " ".repeat(column);
  if (rest.some((line) => line.trim() && !line.startsWith(blank))) return null;
  return [first, ...rest.map((line) => line.slice(column))].join("\n");
}

const offsets = ({ position }: { position?: RootContent["position"] }): [number, number] => [position!.start.offset!, position!.end.offset!];

/** Remembers what a part was read from. */
function keep(
  reader: Reader,
  from: RootContent | TableRow | List["children"][number],
  column: number,
  whole: boolean,
  make: (origin: number) => Node,
  around?: Source["around"],
): Node {
  const origin = newOrigin();
  const node = make(origin);
  const { start, end } = from.position!;
  const raw = whole ? outdented(reader.text.slice(start.offset, end.offset), column) : null;
  reader.sources.set(origin, { node, raw, gap: "", next: null, lines: [start.line, end.line], ...(around && { around }) });
  return node;
}

/** Remembers how parts that follow each other are kept apart. */
function chain({ text, sources }: Reader, read: { nodes: Node[]; from: [number, number] }[], column: number, end: number) {
  read.forEach(({ nodes, from: [, last] }, at) => {
    const source = nodes.length > 0 ? sourceOf(nodes.at(-1)!, sources) : undefined;
    if (!source) return;
    const next = read[at + 1];
    source.gap = outdented(text.slice(last, next?.from[0] ?? end), next ? column : 0) ?? "\n\n";
    source.next = (next?.nodes[0]?.attrs.origin as number | undefined) ?? null;
  });
}

/** `whole` is whether the lines hold nothing but this, unlike those of a quotation. */
function blocksOf(reader: Reader, from: RootContent[], column: number, whole: boolean, end: number): Node[] {
  const read = from.map((one) => ({ nodes: [blockOf(reader, one, column, whole)], from: offsets(one) }));
  chain(reader, read, column, end);
  return read.flatMap(({ nodes }) => nodes);
}

function blockOf(reader: Reader, from: RootContent, column: number, whole: boolean): Node {
  const own = (make: (origin: number) => Node, around?: Source["around"]) => keep(reader, from, column, whole, make, around);
  const written = () => reader.text.slice(...offsets(from));
  switch (from.type) {
    case "heading":
      return own((origin) => nodes.heading!.create({ origin, level: from.depth }, inlineOf(reader, from.children)));
    case "paragraph": {
      if (written().trim().toLowerCase() === "[toc]") return own((origin) => nodes.contents!.create({ origin }));
      return own((origin) => nodes.paragraph!.create({ origin }, inlineOf(reader, from.children)));
    }
    case "thematicBreak":
      return own((origin) => nodes.page_break!.create({ origin }));
    case "code": {
      const text = shown(reader, from.value);
      const language = [from.lang, from.meta].filter(Boolean).join(" ");
      if (language in DIAGRAMS) return own((origin) => nodes.diagram!.create({ origin, kind: language, text }));
      return own((origin) => nodes.listing!.create({ origin, language }, text ? schema.text(text) : null));
    }
    case "blockquote": {
      const blocks = blocksOf(reader, from.children, 0, false, offsets(from)[1]);
      return own((origin) => nodes.frame!.create({ origin, look: "quote" }, blocks.length > 0 ? blocks : [nodes.paragraph!.create()]));
    }
    case "list":
      return listOf(reader, from, column, whole);
    case "table":
      return tableOf(reader, from, column, whole);
    default:
      return own((origin) => nodes.other!.create({ origin, source: written() }));
  }
}

function listOf(reader: Reader, from: List, column: number, whole: boolean): Node {
  const items = from.children.map((item) => {
    const [start, end] = offsets(item);
    const first = item.children[0];
    const inside = first ? first.position!.start.column - 1 : column + 2;
    const marker = reader.text.slice(start, first ? offsets(first)[0] : end).trimEnd();
    const read = blocksOf(reader, item.children, inside, whole, end);
    const blocks = read[0]?.type === nodes.paragraph ? read : [nodes.paragraph!.create(), ...read];
    return {
      nodes: [keep(reader, item, item.position!.start.column - 1, whole, (origin) => nodes.item!.create({ origin }, blocks), { marker })],
      from: [start, end] as [number, number],
    };
  });
  chain(reader, items, column, offsets(from)[1]);
  const all = items.flatMap(({ nodes }) => nodes);
  const make = (origin: number) => (from.ordered ? nodes.numbers!.create({ origin, start: from.start ?? 1 }, all) : nodes.bullets!.create({ origin }, all));
  return keep(reader, from, column, whole, make);
}

/** What makes a row the name of a group, as in `grid.ts`. */
const SIGNS = /^\s*(#{1,6})\s+(?=\S)/;
const isBlank = (content: Node[]) => content.every((node) => node.isText && !node.text!.trim());

function tableOf(reader: Reader, from: Table, column: number, whole: boolean): Node {
  const align = from.align ?? [];
  const width = from.children[0]!.children.length;
  const read = from.children.map((row) => ({ row, cells: Array.from({ length: width }, (_, at) => inlineOf(reader, row.children[at]?.children ?? [])) }));
  const filled = (at: number) => read[at]?.cells.filter((cell) => !isBlank(cell)) ?? [];
  /** The name of the table goes over all columns, and those of the columns stand below it then. */
  const named = width > 1 && filled(0).length === 1 && !isBlank(read[0]!.cells[0]!) && !SIGNS.test(textOf(read[0]!.cells[0]!));
  const bold = (cell: Node[]) => cell.every((node) => node.marks.some(({ type }) => type === marks.strong) || !(node.text ?? "x").trim());
  const names = named && filled(1).length > 1 && filled(1).every(bold);
  const rows = read.flatMap(({ row, cells }, at) => {
    const own = (make: (origin: number) => Node) => ({ nodes: [keep(reader, row, row.position!.start.column - 1, whole, make)], from: offsets(row) });
    const type = at === 0 || (at === 1 && names) ? nodes.head! : nodes.cell!;
    const some = filled(at);
    // Markdown needs a first row, but one without words says nothing.
    if (at === 0 && some.length === 0 && read.length > 1) return [];
    const signs = width > 1 && some.length === 1 ? SIGNS.exec(textOf(some[0]!)) : null;
    if (signs) return own((origin) => nodes.row!.create({ origin, group: signs[1]!.length }, nodes.cell!.create({ colspan: width }, without(some[0]!, signs[0].length))));
    if (at === 0 && named) return own((origin) => nodes.row!.create({ origin }, nodes.head!.create({ colspan: width }, cells[0])));
    return own((origin) =>
      nodes.row!.create(
        { origin },
        cells.map((cell, place) => type.create({ align: align[place] === "left" ? null : (align[place] ?? null) }, cell)),
      ),
    );
  });
  for (const [at, { nodes }] of rows.entries()) {
    const source = sourceOf(nodes[0]!, reader.sources)!;
    source.gap = "\n";
    source.next = (rows[at + 1]?.nodes[0]?.attrs.origin as number | undefined) ?? null;
  }
  const rule = from.children[1]
    ? reader.text.slice(offsets(from.children[0]!)[1], offsets(from.children[1])[0]).trim()
    : reader.text.slice(offsets(from.children[0]!)[1], offsets(from)[1]).trim();
  return keep(
    reader,
    from,
    column,
    whole,
    (origin) =>
      nodes.table!.create(
        { origin },
        rows.flatMap(({ nodes }) => nodes),
      ),
    { rule },
  );
}

const textOf = (content: Node[]) => content.map((node) => node.textContent).join("");

/** Some content without its first letters. */
function without(content: Node[], letters: number): Node[] {
  const [first, ...rest] = content;
  if (!first?.isText || letters === 0) return content;
  return first.text!.length > letters ? [first.cut(letters), ...rest] : without(rest, letters - first.text!.length);
}

function inlineOf(reader: Reader, from: PhrasingContent[], own: readonly Mark[] = []): Node[] {
  const inside = (children: PhrasingContent[], mark: Mark) => inlineOf(reader, children, mark.addToSet(own));
  const found = from.flatMap((one): Node[] => {
    switch (one.type) {
      case "text":
        return textNodes(reader, one.value, own);
      case "strong":
        return inside(one.children, marks.strong!.create());
      case "emphasis":
        return inside(one.children, marks.em!.create());
      case "delete":
        return inside(one.children, marks.strike!.create());
      case "link":
        return inside(one.children, marks.link!.create({ href: shown(reader, one.url) }));
      case "inlineCode":
        return [schema.text(shown(reader, one.value), marks.code!.create().addToSet(own))];
      case "break":
        return [nodes.line_break!.create(null, null, own)];
      case "image":
        return [nodes.image!.create({ path: decoded(shown(reader, one.url)), text: shown(reader, one.alt ?? "") }, null, own)];
      case "html":
        if (/^<br\s*\/?>$/i.test(one.value)) return [nodes.line_break!.create(null, null, own)];
      // Nobody sees any other HTML.
      default:
        return [nodes.sign!.create({ source: reader.text.slice(...offsets(one)) }, null, own)];
    }
  });
  return Fragment.fromArray(found).content as Node[];
}

/** Markdown turns some paths into addresses. */
function decoded(address: string): string {
  try {
    return decodeURIComponent(address);
  } catch {
    return address;
  }
}

function textNodes(reader: Reader, text: string, own: readonly Mark[]): Node[] {
  return text.split(/(\uE000[\uE010-\uE019]+\uE001*|\n)/).flatMap((part): Node[] => {
    if (!part) return [];
    if (part === "\n") return [nodes.soft_break!.create(null, null, own)];
    if (!part.startsWith(FIRST!)) return [schema.text(part, own)];
    const written = shown(reader, part);
    const [match] = written.matchAll(CITATION);
    if (!match) return [schema.text(written, own)];
    const first = Number(match[2]);
    return [nodes.cite!.create({ path: match[1]!.trim(), first, last: Number(match[3] ?? first) }, null, own)];
  });
}

type Writer = { sources: Sources; known: WeakMap<Node, string> };

/** The text of a document. All parts that nobody has changed come out as they were. */
export function write(doc: Node, { sources, lead }: Paper): string {
  const text = blocks({ sources, known: new WeakMap() }, doc.children);
  return lead + (text.endsWith("\n") ? text : `${text}\n`);
}

/** Two lists of one kind that follow each other would become one. */
const isAlike = (one: Node | undefined, other: Node) => one?.type === other.type && (one.type === nodes.bullets || one.type === nodes.numbers);

/** Parts below each other. `close` is for those of an item, where a list follows the text without an empty line. */
function blocks(writer: Writer, content: readonly Node[], close = false): string {
  // An empty paragraph means nothing in Markdown.
  const all = content.filter((node) => !isNothing(node) || rawOf(node, writer.sources));
  let text = "";
  let other = false;
  all.forEach((node, at) => {
    const raw = rawOf(node, writer.sources);
    other = isAlike(all[at - 1], node) && !other;
    text += raw !== null && !other ? raw : block(writer, node, other);
    const next = all[at + 1];
    const source = sourceOf(node, writer.sources);
    const known = source && source.next === (next?.attrs.origin ?? null);
    if (known) text += source.gap;
    else if (next) text += close && at === 0 && (next.type === nodes.bullets || next.type === nodes.numbers) ? "\n" : "\n\n";
  });
  return text;
}

const isNothing = (node: Node) => (node.type === nodes.paragraph || node.type === nodes.heading || node.type === nodes.caption) && isBlank([...node.children]);

const indented = (text: string, column: number) => text.replace(/\n(?!\n|$)/g, `\n${" ".repeat(column)}`);

/** `other` asks for other signs than the usual ones in front of the items of a list. */
function block(writer: Writer, node: Node, other = false): string {
  switch (node.type) {
    case nodes.heading:
      return `${"#".repeat(node.attrs.level as number)} ${inline(writer, node, "heading")}`;
    case nodes.bullets:
    case nodes.numbers:
      return list(writer, node, other);
    case nodes.frame:
      return blocks(writer, node.children)
        .trimEnd()
        .split("\n")
        .map((line) => (line ? `> ${line}` : ">"))
        .join("\n");
    case nodes.listing:
      return fenced(node.attrs.language as string, node.textContent);
    case nodes.diagram:
      return fenced(node.attrs.kind as string, node.attrs.text as string);
    case nodes.contents:
      return "[TOC]";
    case nodes.page_break:
      return "---";
    case nodes.other:
      return node.attrs.source as string;
    case nodes.table:
      return table(writer, node);
    default:
      return inline(writer, node, "text");
  }
}

function fenced(language: string, text: string): string {
  const longest = Math.max(2, ...[...text.matchAll(/`+/g)].map(([ticks]) => ticks.length));
  const fence = "`".repeat(longest + 1);
  return `${fence}${language}\n${text}\n${fence}`;
}

function list(writer: Writer, node: Node, other: boolean): string {
  const markerOf = (item: Node) => sourceOf(item, writer.sources)?.around?.marker ?? "";
  const known = node.children.map(markerOf).find((marker) => (node.type === nodes.numbers ? /^\d+[.)]$/ : /^[-*+]$/).test(marker));
  const usual = node.type === nodes.numbers ? "." : "-";
  const sign = other ? { ".": ")", ")": ".", "-": "*", "*": "-", "+": "-" }[known?.at(-1) ?? usual]! : (known?.at(-1) ?? usual);
  let gap = "\n";
  return node.children
    .map((item, at) => {
      const marker = node.type === nodes.numbers ? `${(node.attrs.start as number) + at}${sign}` : sign;
      const source = sourceOf(item, writer.sources);
      const raw = rawOf(item, writer.sources);
      const old = source?.around?.marker ?? "";
      // The lines below the first one stand as far in as the marker is long.
      const text =
        raw !== null && old && (old.length === marker.length || !raw.includes("\n"))
          ? marker + raw.slice(old.length)
          : `${marker} ${indented(blocks(writer, item.children, true).trimEnd(), marker.length + 1)}`;
      const next = node.children[at + 1];
      if (!next) return text.trimEnd();
      if (source && source.next !== null) gap = source.gap.includes("\n\n") ? "\n\n" : "\n";
      return text.trimEnd() + gap;
    })
    .join("");
}

const cellsOf = (row: Node) => row.children;
const isHead = (row: Node) => row.childCount > 0 && row.children.some((cell) => cell.type === nodes.head);

function table(writer: Writer, node: Node): string {
  const rows = node.children;
  const width = Math.max(...rows.map((row) => cellsOf(row).reduce((sum, cell) => sum + (cell.attrs.colspan as number), 0)));
  const columns: (string | null)[] = Array.from({ length: width }, () => null);
  // The first row that has a cell for each column tells on which side its text stands.
  const full = rows.find((row) => row.childCount === width);
  full?.children.forEach((cell, at) => (columns[at] = cell.attrs.align as string | null));
  const rule = columns.map((align) => ({ center: ":---:", right: "---:" })[align ?? ""] ?? "---");
  const around = sourceOf(node, writer.sources)?.around?.rule ?? "";
  const old = around.split("|").filter((part) => part.trim());
  const sides = (part: string) => (/^\s*:-+:\s*$/.test(part) ? "center" : /-:\s*$/.test(part) ? "right" : null);
  const same = old.length === width && old.every((part, at) => sides(part) === columns[at]);
  const first = rows[0]!;
  const lines = rows.map((row, at) => {
    const raw = rawOf(row, writer.sources);
    const fits = raw !== null && (row.childCount === width || row.childCount === 1);
    return fits && (at > 0 || !row.attrs.group) ? raw : line(writer, row, width, at === 0);
  });
  // Without a row of names, the first one stays empty.
  if (!isHead(first) && !first.attrs.group) lines.unshift(`|${"  |".repeat(width)}`);
  lines.splice(1, 0, same ? around : `|${rule.join("|")}|`);
  return lines.join("\n");
}

function line(writer: Writer, row: Node, width: number, first: boolean): string {
  if (row.attrs.group) return `| ${"#".repeat(row.attrs.group as number)} ${inline(writer, row.child(0), "cell")} |${first ? "  |".repeat(width - 1) : ""}`;
  const cells = cellsOf(row).flatMap((cell) => [inline(writer, cell, "cell"), ...Array.from({ length: (cell.attrs.colspan as number) - 1 }, () => "")]);
  while (cells.length < width) cells.push("");
  return `| ${cells.join(" | ")} |`;
}

type Place = "text" | "heading" | "cell";
type Way = { em: string; escape: boolean; close: boolean };

/** One is better than the next one, which is for text that Markdown would read in another way. */
const WAYS: Way[] = [
  { em: "*", escape: false, close: false },
  { em: "*", escape: true, close: false },
  { em: "_", escape: true, close: false },
  { em: "*", escape: true, close: true },
];

function inline({ known }: Writer, node: Node, place: Place): string {
  const before = known.get(node);
  if (before !== undefined) return before;
  const wanted = trimmed([...node.children]);
  const tried: { text: string; read: Node[] }[] = [];
  let text: string | null = null;
  for (const way of WAYS) {
    const written = render(wanted, way, place);
    const read = readBack(written, place);
    if (written === "" || alike(read, wanted)) {
      text = written;
      break;
    }
    tried.unshift({ text: written, read });
  }
  // Markdown cannot have every sign in bold. The words are what counts then.
  text ??= tried.find(({ read }) => alike(plainOf(read), plainOf(wanted)))?.text ?? render(plainOf(wanted), WAYS[1]!, place);
  known.set(node, text);
  return text;
}

/** Whoever reads the text sees nothing of spaces at its ends. */
function trimmed(content: Node[]): Node[] {
  const isSpace = (node: Node | undefined) => node && (node.type === nodes.soft_break || node.type === nodes.line_break || (node.isText && !node.text!.trim()));
  let all = content;
  while (isSpace(all[0])) all = all.slice(1);
  while (isSpace(all.at(-1))) all = all.slice(0, -1);
  const cut = (node: Node, text: string) => (text === node.text ? node : schema.text(text, node.marks));
  const isWords = (node: Node | undefined) => node?.isText && !marks.code!.isInSet(node.marks);
  if (isWords(all[0])) all = [cut(all[0]!, all[0]!.text!.trimStart()), ...all.slice(1)];
  if (isWords(all.at(-1))) all = [...all.slice(0, -1), cut(all.at(-1)!, all.at(-1)!.text!.trimEnd())];
  return all;
}

const plainOf = (content: Node[]) => content.map((node) => node.mark(node.marks.filter(({ type }) => type === marks.code)));

function readBack(text: string, place: Place): Node[] {
  const { doc } = read(place === "cell" ? `| ${text} |\n|---|` : place === "heading" ? `# ${text}` : text);
  const first = doc.firstChild;
  if (doc.childCount !== 1 || !first) return [];
  const holder = place === "cell" && first.type === nodes.table ? first.firstChild?.firstChild : first;
  const fits = place === "cell" ? first.type === nodes.table : first.type === (place === "heading" ? nodes.heading : nodes.paragraph);
  return fits && holder ? [...holder.children] : [];
}

/** Whether two texts say the same. A line of a cell or a heading has no other lines, and nobody sees bold spaces. */
function alike(one: Node[], other: Node[]): boolean {
  const even = (content: Node[]) =>
    Fragment.fromArray(
      content.flatMap((node) => {
        const text = node.type === nodes.soft_break ? " " : node.text;
        if (text === undefined) return node;
        const bare = node.marks.filter(({ type }) => type === marks.code);
        return text.split(/(\s+)/).flatMap((part) => (part ? schema.text(part, part.trim() ? node.marks : bare) : []));
      }),
    );
  return even(one).eq(even(other));
}

const SIGNED: [string, (way: Way) => string][] = [
  ["strong", () => "**"],
  ["em", ({ em }) => em],
  ["strike", () => "~~"],
];

function render(content: Node[], way: Way, place: Place, level = 0): string {
  const link = (node: Node) => node.marks.find(({ type }) => type === marks.link);
  if (level === 0 && content.some(link)) {
    return groupsOf(content, (node) => link(node)?.attrs.href as string | undefined)
      .map(([href, nodes]) => {
        const inside = render(
          nodes.map((node) => node.mark(marks.link!.removeFromSet(node.marks))),
          way,
          place,
        );
        return href === undefined ? inside : `[${inside}](${/[\s()]/.test(href) ? `<${href}>` : href})`;
      })
      .join("");
  }
  const [name, sign] = SIGNED[level] ?? [];
  if (!name) return content.map((node, at) => leaf(node, way, place, at === 0)).join("");
  return groupsOf(content, (node) => node.marks.some(({ type }) => type.name === name))
    .map(([on, nodes]) => {
      const inside = render(nodes, way, place, level + 1);
      if (!on) return inside;
      // Signs count only where words touch them.
      const edge = way.close ? "(?:\\s|<br>|[^\\p{L}\\p{N}])*" : "(?:\\s|<br>)*";
      const [, before, words, after] = new RegExp(`^(${edge})(.*?)(${edge})$`, "su").exec(inside)!;
      return words ? before + sign!(way) + words + sign!(way) + after : inside;
    })
    .join("");
}

/** Neighbours that have something in common. */
function groupsOf<T>(content: Node[], of: (node: Node) => T): [T, Node[]][] {
  const found: [T, Node[]][] = [];
  for (const node of content) {
    const own = of(node);
    if (found.length > 0 && found.at(-1)![0] === own) found.at(-1)![1].push(node);
    else found.push([own, [node]]);
  }
  return found;
}

function leaf(node: Node, { escape }: Way, place: Place, first: boolean): string {
  const { attrs } = node;
  switch (node.type) {
    case nodes.line_break:
      return "<br>";
    case nodes.soft_break:
      return place === "text" ? "\n" : " ";
    case nodes.cite:
      return `[[${attrs.path}:${attrs.first}${attrs.last > attrs.first ? `-${attrs.last}` : ""}]]`;
    case nodes.image:
      return `![${(attrs.text as string).replace(/[[\]\n]/g, " ")}](${PLAIN_PATH.test(attrs.path as string) ? attrs.path : `<${attrs.path}>`})`;
    case nodes.sign:
      return attrs.source as string;
  }
  const text = node.text!;
  const barred = (text: string) => (place === "cell" ? text.replace(/\|/g, "\\|") : text);
  if (node.marks.some(({ type }) => type === marks.code)) {
    const longest = Math.max(0, ...[...text.matchAll(/`+/g)].map(([ticks]) => ticks.length));
    const fence = "`".repeat(longest + 1);
    const space = /^`|`$/.test(text) ? " " : "";
    return barred(fence + space + text + space + fence);
  }
  return barred(escape ? escaped(text, first) : text);
}

/** A path that `withPictures` and the core find as it is. */
const PLAIN_PATH = /^[^<>\n]+\.(?:png|jpe?g|gif|webp|bmp)$/i;

function escaped(text: string, first: boolean): string {
  const all = text.replace(/[\\`*_[\]<>~]/g, "\\$&").replace(/&(?=#?\w+;)/g, "\\&");
  return first ? all.replace(/^(\s*)([#+=-])/, "$1\\$2").replace(/^(\s*\d+)([.)])/, "$1\\$2") : all;
}
