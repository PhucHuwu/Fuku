// A document as people see it: headings, paragraphs, lists, tables and pictures, whatever its text is written in. It is
// compared and changed in this form, so that nobody has to know the signs of Markdown or LaTeX.
import { Schema, type Attrs, type DOMOutputSpec, type MarkSpec, type Node, type NodeSpec } from "prosemirror-model";
import { t } from "../i18n";
import { fileName, type Citation } from "../logic";

/** What became of a part between two versions. Parts with the same number can only be taken back together. */
export type Change = { mark: "added" | "removed" | "changed"; unit: number };

/** `origin` is the number of what a part was read from, see `Source`. */
const OWN = { origin: { default: null }, change: { default: null } };

/** What an element needs so that `from` finds everything again when a part is copied or moved. Empty things are left out. */
const kept = (attrs: Attrs, names: string[]) => Object.fromEntries(names.filter((name) => attrs[name]).map((name) => [`data-${name}`, attrs[name] as string]));
const from =
  (...names: string[]) =>
  ({ dataset }: HTMLElement) =>
    Object.fromEntries(names.map((name) => [name, dataset[name] ?? ""]));

/** Something without text of its own that people cannot change here, such as a page break. */
const thing = (spec: NodeSpec): NodeSpec => ({ group: "block", atom: true, ...spec, attrs: { ...OWN, ...spec.attrs } });

const spans = {
  colspan: { default: 1, validate: "number" },
  rowspan: { default: 1, validate: "number" },
  /** Only for the library of tables. */
  colwidth: { default: null },
};

/** `align` as Markdown has it, and `width` what LaTeX says about the column. */
const CELL = { ...spans, align: { default: null }, width: { default: null }, change: { default: null } };

const cellFrom = (dom: HTMLElement): Attrs => ({
  width: dom.dataset.width ?? null,
  colspan: Number(dom.getAttribute("colspan") ?? 1) || 1,
  rowspan: Number(dom.getAttribute("rowspan") ?? 1) || 1,
  align: ["center", "right"].find((side) => side === (dom.style.textAlign || dom.getAttribute("align"))) ?? null,
});

const cellTo = ({ attrs }: Node): Record<string, unknown> => ({
  ...kept(attrs, ["width"]),
  ...(attrs.colspan > 1 && { colspan: attrs.colspan }),
  ...(attrs.rowspan > 1 && { rowspan: attrs.rowspan }),
  ...(attrs.align && { style: `text-align: ${attrs.align}` }),
});

const heading = (level: number) => ({ tag: `h${level}`, getAttrs: ({ dataset }: HTMLElement) => ({ level, label: dataset.label ?? "", star: "star" in dataset }) });

const nodes: Record<string, NodeSpec> = {
  doc: { content: "block+" },
  paragraph: {
    group: "block",
    content: "inline*",
    attrs: OWN,
    parseDOM: [{ tag: "p" }],
    toDOM: () => ["p", 0],
  },
  /** `label` is what other places call it by in LaTeX, and with a `star` it has no number there. */
  heading: {
    group: "block",
    content: "inline*",
    defining: true,
    attrs: { ...OWN, level: { default: 1, validate: "number" }, label: { default: "" }, star: { default: false } },
    parseDOM: [1, 2, 3, 4, 5, 6].map(heading),
    toDOM: ({ attrs }) => [`h${attrs.level}`, { ...kept(attrs, ["label"]), ...(attrs.star && { "data-star": "" }) }, 0],
  },
  /** With the style `terms`, its items begin with the words that they explain. */
  bullets: {
    group: "block",
    content: "item+",
    attrs: { ...OWN, style: { default: null } },
    parseDOM: [{ tag: "ul", getAttrs: ({ classList }) => ({ style: classList.contains("terms") ? "terms" : null }) }],
    toDOM: ({ attrs }) => ["ul", attrs.style ? { class: attrs.style } : {}, 0],
  },
  /** `style` is how its items are counted, where that is not by 1, 2 and 3. */
  numbers: {
    group: "block",
    content: "item+",
    attrs: { ...OWN, start: { default: 1, validate: "number" }, style: { default: null } },
    parseDOM: [{ tag: "ol", getAttrs: (dom) => ({ start: Number(dom.getAttribute("start") ?? 1) || 1, style: dom.dataset.style ?? null }) }],
    toDOM: ({ attrs }) => [
      "ol",
      { ...kept(attrs, ["style"]), ...(attrs.start !== 1 && { start: attrs.start }), ...(attrs.style && { style: `list-style-type: ${attrs.style}` }) },
      0,
    ],
  },
  item: {
    content: "paragraph block*",
    defining: true,
    attrs: OWN,
    parseDOM: [{ tag: "li" }],
    toDOM: () => ["li", 0],
  },
  /** Something set apart. `look` tells what for. */
  frame: {
    group: "block",
    content: "block+",
    defining: true,
    attrs: { ...OWN, look: { default: "quote" } },
    parseDOM: [{ tag: "blockquote" }, { tag: "div[data-look]", getAttrs: from("look") }],
    toDOM: ({ attrs }) => (attrs.look === "quote" ? ["blockquote", 0] : ["div", { class: attrs.look, ...kept(attrs, ["look"]) }, 0]),
  },
  listing: {
    group: "block",
    content: "text*",
    marks: "added removed",
    code: true,
    defining: true,
    attrs: { ...OWN, language: { default: "" } },
    parseDOM: [{ tag: "pre", preserveWhitespace: "full", getAttrs: from("language") }],
    toDOM: ({ attrs }) => ["pre", kept(attrs, ["language"]), ["code", 0]],
  },
  /** The name of a table, or the title of what is set apart. */
  caption: {
    group: "block",
    content: "inline*",
    defining: true,
    attrs: { ...OWN, label: { default: "" } },
    parseDOM: [{ tag: "p.caption", priority: 60, getAttrs: from("label") }],
    toDOM: ({ attrs }) => ["p", { class: "caption", ...kept(attrs, ["label"]) }, 0],
  },
  /** A table with its name, which belong together in LaTeX. */
  titled: {
    group: "block",
    content: "caption table",
    isolating: true,
    attrs: OWN,
    parseDOM: [{ tag: "div.titled" }],
    toDOM: () => ["div", { class: "titled" }, 0],
  },
  /** A drawing with its name below it. `kind` and `text` are those of a diagram, `picture` and its path, or `drawing`. */
  figure: {
    group: "block",
    content: "inline*",
    defining: true,
    isolating: true,
    attrs: { ...OWN, kind: { default: "" }, text: { default: "" }, label: { default: "" } },
    parseDOM: [{ tag: "figure[data-kind]", contentElement: "figcaption", getAttrs: from("kind", "text", "label") }],
    toDOM: ({ attrs }) => ["figure", kept(attrs, ["kind", "text", "label"]), ["figcaption", 0]],
  },
  diagram: thing({
    attrs: { kind: { default: "" }, text: { default: "" } },
    parseDOM: [{ tag: "div.diagram[data-kind]", getAttrs: from("kind", "text") }],
    toDOM: ({ attrs }) => ["div", { class: "diagram", ...kept(attrs, ["kind", "text"]) }],
  }),
  contents: thing({
    parseDOM: [{ tag: "div.automatic[data-contents]" }],
    toDOM: () => ["div", { class: "automatic", "data-contents": "" }, t("Mục lục được tạo khi xuất file")],
  }),
  page_break: thing({ parseDOM: [{ tag: "div.page-break" }], toDOM: () => ["div", { class: "page-break" }, ["span", t("Sang trang mới")]] }),
  /** A part that Fuku cannot show. `label` says what it is about. */
  other: thing({
    attrs: { source: { default: "" }, label: { default: "" } },
    parseDOM: [{ tag: "div.automatic[data-source]", getAttrs: from("source", "label") }],
    toDOM: ({ attrs }) => ["div", { class: "automatic", ...kept(attrs, ["source", "label"]) }, attrs.label],
  }),
  /** A part that nobody has to know, such as a space between paragraphs or a remark in LaTeX. */
  unseen: thing({
    selectable: false,
    attrs: { source: { default: "" } },
    parseDOM: [{ tag: "div.unseen[data-source]", getAttrs: from("source") }],
    toDOM: ({ attrs }) => ["div", { class: "unseen", ...kept(attrs, ["source"]) }],
  }),
  /** The facts on the title page. */
  cover: {
    group: "block",
    content: "fact+",
    isolating: true,
    attrs: OWN,
    parseDOM: [{ tag: "div.title-page" }],
    toDOM: () => ["div", { class: "title-page" }, 0],
  },
  fact: {
    content: "inline*",
    isolating: true,
    attrs: { ...OWN, key: { default: "" }, label: { default: "" } },
    parseDOM: [{ tag: "div[data-key]", getAttrs: from("key", "label") }],
    toDOM: ({ attrs }) => ["div", kept(attrs, ["key", "label"]), 0],
  },
  table: {
    group: "block",
    content: "row+",
    tableRole: "table",
    isolating: true,
    attrs: OWN,
    parseDOM: [{ tag: "table" }],
    toDOM: () => ["div", { class: "scroll" }, ["table", ["tbody", 0]]],
  },
  /** `group` tells how deep the name of a group of rows is, and is 0 for all others. */
  row: {
    content: "(cell | head)*",
    tableRole: "row",
    attrs: { ...OWN, group: { default: 0, validate: "number" } },
    parseDOM: [{ tag: "tr", getAttrs: ({ dataset }) => ({ group: Number(dataset.group ?? 0) || 0 }) }],
    toDOM: ({ attrs }) => ["tr", attrs.group ? { ...kept(attrs, ["group"]), "data-level": attrs.group - 1 } : {}, 0],
  },
  cell: {
    content: "inline*",
    tableRole: "cell",
    isolating: true,
    attrs: CELL,
    parseDOM: [{ tag: "td", getAttrs: cellFrom }],
    toDOM: (node) => ["td", cellTo(node), 0],
  },
  head: {
    content: "inline*",
    tableRole: "header_cell",
    isolating: true,
    attrs: CELL,
    parseDOM: [{ tag: "th", getAttrs: cellFrom }],
    toDOM: (node) => ["th", cellTo(node), 0],
  },
  text: { group: "inline" },
  line_break: {
    group: "inline",
    inline: true,
    selectable: false,
    parseDOM: [{ tag: "br" }],
    toDOM: () => ["br"],
    leafText: () => "\n",
    // Lines of code that come into a text keep their ends.
    linebreakReplacement: true,
  },
  /** The end of a line in the text that nobody sees. */
  soft_break: { group: "inline", inline: true, selectable: false, toDOM: () => ["span", " "], leafText: () => " " },
  /** A place in a file of the project. */
  cite: {
    group: "inline",
    inline: true,
    atom: true,
    attrs: { path: {}, first: {}, last: {} },
    parseDOM: [
      {
        tag: "span.cite[data-path]",
        getAttrs: ({ dataset }) => ({ path: dataset.path, first: Number(dataset.first), last: Number(dataset.last) }),
      },
    ],
    toDOM: ({ attrs }) => citeTo(attrs as Citation),
    leafText: ({ attrs }) => shortCite(attrs as Citation),
  },
  /** `size` is what LaTeX says about how large it is. */
  image: {
    group: "inline",
    inline: true,
    atom: true,
    attrs: { path: {}, text: { default: "" }, size: { default: "" } },
    parseDOM: [{ tag: "span.image[data-path]", getAttrs: from("path", "text", "size") }],
    toDOM: ({ attrs }) => ["span", { class: "image", ...kept(attrs, ["path", "text", "size"]) }],
  },
  /** Something within a line that Fuku cannot show, such as a formula. `label` comes close to what is printed. */
  sign: {
    group: "inline",
    inline: true,
    atom: true,
    attrs: { source: {}, label: { default: "" } },
    parseDOM: [{ tag: "span.sign[data-source]", getAttrs: from("source", "label") }],
    toDOM: ({ attrs }) => ["span", { class: "sign", ...kept(attrs, ["source", "label"]) }, attrs.label],
    leafText: ({ attrs }) => attrs.label,
  },
  /** The same within a line as `unseen` between the parts. */
  unseen_sign: {
    group: "inline",
    inline: true,
    atom: true,
    selectable: false,
    attrs: { source: {} },
    parseDOM: [{ tag: "span.unseen[data-source]", getAttrs: from("source") }],
    toDOM: ({ attrs }) => ["span", { class: "unseen", ...kept(attrs, ["source"]) }],
  },
};

const citeTo = ({ path, first, last }: Citation): DOMOutputSpec => [
  "span",
  { class: "cite", title: t("Nguồn: {0}", path), "data-path": path, "data-first": first, "data-last": last },
  shortCite({ path, first, last }),
];

/** A citation as the preview shows it. */
export const shortCite = ({ path, first, last }: Citation) => `${fileName(path)} · ${last > first ? `${first}–${last}` : first}`;

const marks: Record<string, MarkSpec> = {
  link: {
    attrs: { href: {} },
    inclusive: false,
    parseDOM: [{ tag: "span[data-href]", getAttrs: from("href") }],
    toDOM: ({ attrs }) => ["span", kept(attrs, ["href"]), 0],
  },
  strong: {
    parseDOM: [
      { tag: "strong" },
      // Google Docs puts everything that is copied into one of these.
      { tag: "b", getAttrs: (dom) => (dom.style.fontWeight === "normal" ? false : null) },
      { style: "font-weight", getAttrs: (weight) => (/^(bold(er)?|[6-9]\d\d)$/.test(weight) ? null : false) },
    ],
    toDOM: () => ["strong", 0],
  },
  em: { parseDOM: [{ tag: "em" }, { tag: "i" }, { style: "font-style=italic" }], toDOM: () => ["em", 0] },
  strike: { parseDOM: [{ tag: "s" }, { tag: "del" }, { style: "text-decoration=line-through" }], toDOM: () => ["s", 0] },
  code: { code: true, parseDOM: [{ tag: "code" }], toDOM: () => ["code", 0] },
  /** Anything else that LaTeX does with words: what stands before them and after them, and roughly how they look then. */
  look: {
    attrs: { open: {}, close: {}, style: { default: "" } },
    excludes: "",
    parseDOM: [{ tag: "span[data-open]", getAttrs: (dom) => ({ ...from("open", "close")(dom), style: dom.getAttribute("style") ?? "" }) }],
    toDOM: ({ attrs }) => ["span", { ...kept(attrs, ["open", "close"]), ...(attrs.style && { style: attrs.style }) }, 0],
  },
  added: { attrs: { unit: {} }, inclusive: false, toDOM: ({ attrs }) => ["ins", { "data-unit": attrs.unit }, 0] },
  removed: { attrs: { unit: {} }, inclusive: false, excludes: "added", toDOM: ({ attrs }) => ["del", { "data-unit": attrs.unit }, 0] },
};

export const schema = new Schema({ nodes, marks });

/** What a part of a document was read from. Whoever changes a document gets back every other part of it letter by letter. */
export type Source = {
  /** As it was read, to see whether it is still the same. */
  node: Node;
  /** Its text, or nothing where that cannot stand somewhere else. */
  raw: string | null;
  /** What comes between it and the part with the number `next`. At the end there is none. */
  gap: string;
  next: number | null;
  /** Its first and its last line, from 1. */
  lines: [number, number];
  /** What the language needs to write the part anew: the text around what people can change. */
  around?: Record<string, string>;
};

export type Sources = Map<number, Source>;

/** A document that was read. `lead` is what stands before the first part. */
export type Paper = { doc: Node; sources: Sources; lead: string };

let count = 0;
/** A number for a part that no other part has, in whatever document. */
export const newOrigin = () => (count += 1);

export const sourceOf = (node: Node, sources: Sources): Source | undefined => sources.get(node.attrs.origin as number);

/** What stood behind a part when it was read, if the same one still follows, or still nothing. Text may follow a heading
 * directly, but not another text, so both of them must also be what they were. */
export function gapOf(node: Node, next: Node | undefined, sources: Sources): string | null {
  const source = sourceOf(node, sources);
  if (source?.node.type !== node.type) return null;
  if (!next) return source.next === null ? source.gap : null;
  // A new part has no number yet.
  const isSame = source.next !== null && source.next === next.attrs.origin && sourceOf(next, sources)?.node.type === next.type;
  return isSame ? source.gap : null;
}

/** Some content in which every end of a line is a part of its own. In code, it is a letter. */
export const withBreaks = (content: readonly Node[]): Node[] =>
  content.flatMap((node) => {
    if (!node.text?.includes("\n")) return node;
    const lines = node.text.split("\n").map((line) => (line ? [schema.text(line, node.marks)] : []));
    return lines.flatMap((line, at) => (at > 0 ? [schema.nodes.line_break!.create(null, null, node.marks), ...line] : line));
  });

/** The text that a part was read from, if nobody has changed it since. */
export function rawOf(node: Node, sources: Sources): string | null {
  const source = sourceOf(node, sources);
  return source && (source.node === node || source.node.eq(node)) ? source.raw : null;
}
