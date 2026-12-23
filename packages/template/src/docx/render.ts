import type { Data, ContentBlock, Value } from "../match.ts";
import { TemplateError } from "../model.ts";
import { Package } from "../ooxml/package.ts";
import { attr, child, children, create, find, insertAfter, nameOf, path, remove, textOf, type Element } from "../ooxml/xml.ts";
import { isListVariant, nearestVariant, onlyTag, readTags, UPPER, type Tag } from "../tags.ts";
import type { FieldInfo } from "../compile.ts";
import type { RepeatSpec, Template } from "../template.ts";
import { paragraphLike, readText, replaceRange } from "./text.ts";

/** Fills a Word template. */
export function renderDocx(template: Template, data: Data): Uint8Array {
  return new Renderer(template).run(data);
}

class Renderer {
  readonly template: Template;
  readonly pkg: Package;
  readonly main: string;
  readonly fields: Map<string, FieldInfo>;
  readonly repeats: Map<string, RepeatSpec>;
  readonly lists: ListCopier;
  readonly started = new Set<string>();

  constructor(template: Template) {
    this.template = template;
    this.pkg = Package.open(template.file);
    this.main = this.pkg.mainPart();
    this.fields = new Map(template.manifest.fields.map((f) => [f.name, f]));
    this.repeats = new Map(template.manifest.repeats.map((r) => [r.name, r]));
    const numbering = this.pkg.relationships(this.main).find((r) => r.type === "numbering");
    this.lists = new ListCopier(numbering && this.pkg.has(numbering.target) ? this.pkg.root(numbering.target) : undefined);
  }

  run(data: Data): Uint8Array {
    const stories = [child(this.pkg.root(this.main), "body")!];
    for (const rel of this.pkg.relationships(this.main)) {
      if (!this.pkg.has(rel.target)) continue;
      if (rel.type === "header" || rel.type === "footer") stories.push(this.pkg.root(rel.target));
      else if (rel.type === "footnotes" || rel.type === "endnotes") stories.push(...children(this.pkg.root(rel.target)));
    }
    let drawing = 0;
    for (const story of stories) {
      this.blocks(children(story), [data]);
      // Drawings are copied along with repeats, which duplicates their ids.
      for (const properties of find(story, "docPr")) properties.setAttribute("id", String(++drawing));
    }
    return this.pkg.save();
  }

  /** Fills a list of sibling paragraphs and tables. */
  blocks(nodes: Element[], scopes: Data[]): void {
    for (let i = 0; i < nodes.length; i++) {
      const node = nodes[i]!;
      if (nameOf(node) === "tbl") this.table(node, scopes);
      if (nameOf(node) !== "p") continue;
      const tag = this.onlyTag(node);
      if (tag?.kind === "open") {
        const end = nodes.findIndex((n, k) => k > i && this.isClose(n, tag.name));
        if (end < 0) throw new TemplateError(`Template thiếu dòng ${this.show("close", tag.name)} để kết thúc phần lặp.`);
        this.repeat(tag.name, nodes.slice(i + 1, end), scopes, (copies, inner) => this.blocks(copies, inner));
        remove(node);
        remove(nodes[end]!);
        i = end;
      } else if (tag?.kind === "field" && this.field(tag.name).type === "content") {
        const samples = new Map<string, Element>();
        for (let next: Tag | undefined = tag; next?.kind === "field" && next.name === tag.name; next = nodes[++i] && this.onlyTag(nodes[i]!)) samples.set(next.variant ?? "", nodes[i]!);
        i--;
        this.content(samples, this.lookup(tag.name, scopes));
      } else this.paragraph(node, scopes);
    }
  }

  repeat(name: string, body: Element[], scopes: Data[], render: (copies: Element[], scopes: Data[]) => void): void {
    const spec = this.repeats.get(name);
    if (!spec) throw new TemplateError(`Template có phần lặp ${this.show("open", name)} không nằm trong danh sách.`);
    const anchor = body[0];
    if (!anchor) return;
    const entries = (this.lookup(name, scopes) ?? []) as Data[];
    for (const entry of entries) {
      const copies = body.map((node) => node.cloneNode(true) as Element);
      for (const copy of copies) anchor.parentNode!.insertBefore(copy, anchor);
      if (spec.ownLists && this.started.has(name)) this.lists.restart(copies, spec.ownLists);
      this.started.add(name);
      render(copies, [...scopes, entry]);
    }
    for (const node of body) remove(node);
  }

  content(samples: Map<string, Element>, value: Value | Data[] | undefined): void {
    const first = [...samples.values()][0]!;
    const blocks: ContentBlock[] = typeof value === "string" ? value.split("\n").filter(Boolean).map((text) => ({ kind: "text", text })) : ((value ?? []) as ContentBlock[]);
    let list: Element | undefined;
    const counters: number[] = [];
    for (const block of blocks) {
      const variant = nearestVariant(block, [...samples.keys()]);
      const mark = typedMark(block, counters);
      // Without a list in the sample to imitate, type the bullet or number so that steps keep their order.
      const paragraph = paragraphLike(samples.get(variant)!, (isListVariant(variant) ? "" : mark) + safe(block.text));
      first.parentNode!.insertBefore(paragraph, first);
      if (block.kind !== "number" || !variant.startsWith("so")) continue;
      if (block.restart) this.lists.restart([paragraph], undefined);
      else if (list) copyList(list, paragraph);
      list = paragraph;
    }
    for (const sample of samples.values()) if (path(sample, "pPr", "sectPr")) replaceRange(sample, 0, readText(sample).raw.length, "");
    else remove(sample);
  }

  table(table: Element, scopes: Data[]): void {
    this.rows(children(table, "tr"), scopes);
    if (children(table, "tr").length === 0) remove(table);
  }

  rows(rows: Element[], scopes: Data[]): void {
    for (let i = 0; i < rows.length; i++) {
      const loop = this.rowLoop(rows, i);
      if (loop) {
        this.repeat(loop.name, rows.slice(i, loop.to + 1), scopes, (copies, inner) => {
          this.rows(copies, inner);
          copies.forEach(joinMergedCells);
        });
        i = loop.to;
        continue;
      }
      for (const cell of children(rows[i]!, "tc")) {
        this.blocks(children(cell), scopes);
        if (nameOf(children(cell).at(-1) ?? cell) !== "p") cell.appendChild(create(cell, "p"));
      }
    }
  }

  /** Row repeats: the opening tag starts the first cell, the closing tag ends the last one. Strips both when found. */
  rowLoop(rows: Element[], index: number): { name: string; to: number } | undefined {
    const firstCell = children(rows[index]!, "tc")[0];
    const head = firstCell && children(firstCell, "p")[0];
    if (!head) return undefined;
    const text = readText(head).raw;
    const open = readTags(this.template.manifest.delimiters, text)[0];
    if (open?.kind !== "open" || text.slice(0, open.start).trim() !== "") return undefined;
    // Both tags stand alone inside one cell: this repeats paragraphs of the cell, not rows.
    if (this.onlyTag(head) && children(firstCell, "p").some((p) => this.isClose(p, open.name))) return undefined;
    for (let to = index; to < rows.length; to++) {
      const tail = children(children(rows[to]!, "tc").at(-1)!, "p").at(-1);
      const close = tail && readTags(this.template.manifest.delimiters, readText(tail).raw).findLast((t) => t.kind === "close" && t.name === open.name);
      if (!close) continue;
      replaceRange(tail, close.start, close.end, "");
      replaceRange(head, open.start, open.end, "");
      return { name: open.name, to };
    }
    throw new TemplateError(`Template thiếu ${this.show("close", open.name)} ở cuối dòng bảng để kết thúc phần lặp.`);
  }

  paragraph(paragraph: Element, scopes: Data[]): void {
    for (const box of find(paragraph, "txbxContent")) this.blocks(children(box), scopes);
    for (const tag of readTags(this.template.manifest.delimiters, readText(paragraph).raw).reverse()) {
      if (tag.kind !== "field") throw new TemplateError(`${this.show(tag.kind, tag.name)} đặt sai chỗ. Dấu này phải đứng riêng một dòng, hoặc ở đầu và cuối dòng của bảng.`);
      replaceRange(paragraph, tag.start, tag.end, this.inline(tag, scopes));
    }
  }

  inline(tag: Tag, scopes: Data[]): string {
    const field = this.field(tag.name);
    if (field.type === "image") return `[Chèn hình: ${field.label}]`;
    const value = this.lookup(tag.name, scopes);
    const text = typeof value === "string" ? value : ((value ?? []) as ContentBlock[]).map((block) => block.text).join("\n");
    return safe(tag.variant === UPPER ? text.toLocaleUpperCase("vi") : text);
  }

  lookup(name: string, scopes: Data[]): Value | Data[] | undefined {
    return scopes.findLast((scope) => name in scope)?.[name];
  }

  field(name: string): FieldInfo {
    const field = this.fields.get(name);
    if (!field) throw new TemplateError(`Template có chỗ điền ${this.show("field", name)} không nằm trong danh sách trường.`);
    return field;
  }

  onlyTag(node: Element): Tag | undefined {
    return nameOf(node) === "p" ? onlyTag(this.template.manifest.delimiters, readText(node).raw) : undefined;
  }

  isClose(node: Element, name: string): boolean {
    const tag = this.onlyTag(node);
    return tag?.kind === "close" && tag.name === name;
  }

  show(kind: Tag["kind"], name: string): string {
    const [start, end] = this.template.manifest.delimiters;
    return `${start}${{ open: "#", close: "/", field: "" }[kind]}${name}${end}`;
  }
}

/** Bullet or number as typed text, counted per level. */
function typedMark({ kind, level = 0, restart }: ContentBlock, counters: number[]): string {
  if (kind === "bullet") return "- ";
  if (kind !== "number") return "";
  if (restart) counters.length = 0;
  counters.length = level + 1;
  counters[level] = (counters[level] ?? 0) + 1;
  return `${counters[level]}. `;
}

/** Vertically merged cells: an empty cell joins the one above, as in the sample. */
function joinMergedCells(row: Element, index: number): void {
  if (index > 0 || !row.previousSibling || nameOf(row.previousSibling) !== "tr") return;
  for (const cell of children(row, "tc")) {
    const merge = path(cell, "tcPr", "vMerge");
    if (merge && attr(merge, "val") === "restart" && textOf(cell).trim() === "" && find(cell, "drawing", "pict").length === 0) merge.removeAttribute("w:val");
  }
}

function copyList(from: Element, to: Element): void {
  const source = path(from, "pPr", "numPr", "numId");
  const target = path(to, "pPr", "numPr", "numId");
  if (source && target) target.setAttribute("w:val", attr(source, "val")!);
}

/** Copies numbered lists so that numbering starts again from 1. */
class ListCopier {
  readonly root: Element | undefined;
  /** Copy id → original id. */
  readonly origins = new Map<string, string>();

  constructor(root: Element | undefined) {
    this.root = root;
  }

  /** Restarts every list used in `nodes`, or only those in `only`. */
  restart(nodes: Element[], only: readonly string[] | undefined): void {
    const copies = new Map<string, string>();
    for (const node of nodes)
      for (const reference of [node, ...find(node, "p")].flatMap((p) => path(p, "pPr", "numPr", "numId") ?? [])) {
        const id = attr(reference, "val")!;
        if (only && !only.includes(this.origins.get(id) ?? id)) continue;
        const copy = copies.get(id) ?? this.copy(id);
        if (copy === undefined) continue;
        copies.set(id, copy);
        reference.setAttribute("w:val", copy);
      }
  }

  copy(id: string): string | undefined {
    if (!this.root) return undefined;
    const nums = children(this.root, "num");
    const source = nums.find((num) => attr(num, "numId") === id);
    if (!source) return undefined;
    const abstractId = attr(child(source, "abstractNumId"), "val");
    const definition = children(this.root, "abstractNum").find((a) => attr(a, "abstractNumId") === abstractId);
    const next = String(Math.max(...nums.map((num) => Number(attr(num, "numId")))) + 1);
    const copy = source.cloneNode(true) as Element;
    copy.setAttribute("w:numId", next);
    copy.removeAttribute("w16cid:durableId");
    for (const level of definition ? children(definition, "lvl") : []) {
      const index = attr(level, "ilvl") ?? "0";
      let override = children(copy, "lvlOverride").find((o) => attr(o, "ilvl") === index);
      if (!override) copy.appendChild((override = create(copy, "lvlOverride", { "w:ilvl": index })));
      if (!child(override, "startOverride")) override.insertBefore(create(copy, "startOverride", { "w:val": attr(child(level, "start"), "val") ?? "1" }), override.firstChild);
    }
    insertAfter(copy, nums.at(-1)!);
    this.origins.set(next, this.origins.get(id) ?? id);
    return next;
  }
}

/** Drops control characters that XML forbids; a single one makes Word report a corrupt file. */
function safe(text: string): string {
  return text.toWellFormed().replace(/[^\t\n\r\u0020-\ud7ff\ue000-\ufffd\u{10000}-\u{10ffff}]/gu, "").replace(/\r\n?/g, "\n");
}
