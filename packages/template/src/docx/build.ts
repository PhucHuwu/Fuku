import type { Compiled, Range, RepeatInfo } from "../compile.ts";
import { isBlank, TemplateError, walk, type Item, type Paragraph } from "../model.ts";
import { attr, children, create, find, nameOf, path, remove, type Element } from "../ooxml/xml.ts";
import { isField, matchSegments, onlyField, type Segment } from "../segments.ts";
import { pickDelimiters, UPPER, variantOf, writeTag, type Delimiters } from "../tags.ts";
import { describe, itemsOf, type Template } from "../template.ts";
import { DocxFile } from "./read.ts";
import { paragraphLike, readText, replaceRange } from "./text.ts";

/** Builds a Word template from a sample and its checked labels. The formatting of the sample is kept. */
export function buildDocx(sample: Uint8Array, compiled: Compiled): Template {
  // Open the file again, because building edits it in place.
  return new Builder(DocxFile.open(sample), compiled).run();
}

class Builder {
  readonly file: DocxFile;
  readonly compiled: Compiled;
  readonly delimiters: Delimiters;
  readonly paragraphs: Map<string, Paragraph>;

  constructor(file: DocxFile, compiled: Compiled) {
    this.file = file;
    this.compiled = compiled;
    this.paragraphs = new Map(file.outline.parts.flatMap((part) => [...walk(part.items)]).flatMap((item) => (item.type === "p" ? [[item.id, item] as const] : [])));
    const delimiters = pickDelimiters([...this.paragraphs.values()].map((p) => p.text).join("\n"));
    if (!delimiters) throw new TemplateError("File mẫu đã dùng hết các ký hiệu «», ⟦⟧ và {{}} nên không đánh dấu chỗ điền được.");
    this.delimiters = delimiters;
  }

  run(): Template {
    const manifest = describe(this.compiled, "docx", this.delimiters);
    this.compiled.repeats.forEach((repeat, i) => {
      const lists = this.ownLists(repeat);
      if (lists.length) manifest.repeats[i]!.ownLists = lists;
    });

    for (const [id, segments] of this.compiled.segments) this.fillParagraph(id, segments);
    const blocks = this.compiled.repeats.filter((repeat) => this.firstItem(repeat).type !== "row");
    const rows = this.compiled.repeats.filter((repeat) => this.firstItem(repeat).type === "row");
    // Outer repeats first, so that their tags end up outside the tags of inner ones.
    for (const repeat of blocks) this.wrapBlocks(repeat);
    // A note can only be referenced once, so copies of a repeat cannot carry any.
    for (const repeat of this.compiled.repeats) for (const item of itemsOf(repeat.example)) find(this.node(item.id), "footnoteReference", "endnoteReference").forEach((r) => remove(r.parentNode!));
    for (const { field, range } of this.compiled.contents) this.buildContent(field, range);
    for (const repeat of this.compiled.repeats) this.dropOthers(repeat);
    for (const range of this.compiled.removed) itemsOf(range).forEach((item) => this.drop(item));
    // Row tags are inserted at the very start and end, so inner repeats go first.
    for (const repeat of rows.reverse()) this.wrapRows(repeat);

    this.repairCells();
    this.dropUnusedNotes();
    this.file.pkg.prune();
    return { file: this.file.pkg.save(), manifest };
  }

  node(id: string): Element {
    const node = this.file.nodes.get(id);
    if (!node) throw new Error(`Không tìm thấy ${id} khi dựng template`);
    return node;
  }

  firstItem(repeat: RepeatInfo): Item {
    return repeat.example.siblings[repeat.example.from]!;
  }

  fillParagraph(id: string, segments: readonly Segment[]): void {
    if (!segments.some(isField)) return;
    const node = this.node(id);
    const item = this.paragraphs.get(id)!;
    if (item.fixed) {
      // Placeholder for a picture: drop the old one, keep its position and alignment.
      const placeholder = paragraphLike(node, writeTag(this.delimiters, "field", onlyField(segments)!.field));
      node.parentNode!.replaceChild(placeholder, node);
      this.file.nodes.set(id, placeholder);
      return;
    }
    const values = matchSegments(segments, item.text);
    if (!values) throw new Error(`Nhãn ở ${id} không khớp nội dung gốc`);
    for (const { segment, start, end } of values.reverse()) replaceRange(node, start, end, writeTag(this.delimiters, "field", segment.field, segment.upper ? UPPER : undefined));
  }

  /** Turns a content area into a group of sample paragraphs, one for each look found in the sample. */
  buildContent(field: string, range: Range): void {
    const items = itemsOf(range);
    const first = this.node(items[0]!.id);
    const samples = new Map<string, Element>();
    for (const item of items) {
      if (item.type !== "p" || item.fixed || isBlank(item)) continue;
      const variant = variantOf(item.list ? { kind: item.list, level: item.level ?? 0 } : { kind: item.bold || item.heading ? "title" : "text" });
      if (!samples.has(variant)) samples.set(variant, this.node(item.id));
    }
    if (samples.size === 0) samples.set("", first);
    for (const [variant, sample] of samples) first.parentNode!.insertBefore(paragraphLike(sample, writeTag(this.delimiters, "field", field, variant)), first);
    for (const item of items) this.drop(item);
  }

  wrapBlocks(repeat: RepeatInfo): void {
    const items = itemsOf(repeat.example);
    const first = this.node(items[0]!.id);
    const last = this.node(items.at(-1)!.id);
    const parent = first.parentNode!;
    parent.insertBefore(this.tagLine(first, writeTag(this.delimiters, "open", repeat.name)), first);
    const close = this.tagLine(first, writeTag(this.delimiters, "close", repeat.name));
    parent.insertBefore(close, last.nextSibling);
    // Word merges adjacent tables into one, so keep an empty line between them.
    if (nameOf(first) === "tbl" && nameOf(last) === "tbl") parent.insertBefore(create(first, "p"), close);
  }

  tagLine(like: Element, text: string): Element {
    const paragraph = create(like, "p");
    const run = create(like, "r");
    const content = create(like, "t");
    content.textContent = text;
    run.appendChild(content);
    paragraph.appendChild(run);
    return paragraph;
  }

  wrapRows(repeat: RepeatInfo): void {
    const rows = itemsOf(repeat.example).map((item) => this.node(item.id)).filter((row) => row.parentNode);
    const head = children(children(rows[0]!, "tc")[0]!, "p")[0]!;
    const tail = children(children(rows.at(-1)!, "tc").at(-1)!, "p").at(-1)!;
    replaceRange(head, 0, 0, writeTag(this.delimiters, "open", repeat.name));
    const end = readText(tail).raw.length;
    replaceRange(tail, end, end, writeTag(this.delimiters, "close", repeat.name));
  }

  dropOthers({ region, example }: RepeatInfo): void {
    for (let i = region.from; i <= region.to; i++) if (i < example.from || i > example.to) this.drop(region.siblings[i]!);
  }

  drop(item: Item): void {
    const node = this.node(item.id);
    if (!node.parentNode) return;
    // A paragraph that carries section settings (page size, orientation) must stay; only its text goes.
    if (path(node, "pPr", "sectPr")) for (const part of children(node)) nameOf(part) !== "pPr" && remove(part);
    else remove(node);
  }

  /** Lists that only occur in the example: every instance has its own list starting from 1. */
  ownLists(repeat: RepeatInfo): string[] {
    const example = new Set(itemsOf(repeat.example).map((item) => this.node(item.id)));
    const inside = new Set<string>();
    const outside = new Set<string>();
    for (const paragraph of find(this.file.pkg.root(this.file.main), "p")) {
      const numId = attr(path(paragraph, "pPr", "numPr", "numId"), "val");
      if (numId === undefined || numId === "0") continue;
      let node: Element | null = paragraph;
      while (node && !example.has(node)) node = node.parentNode as Element | null;
      (node ? inside : outside).add(numId);
    }
    return [...inside].filter((numId) => !outside.has(numId));
  }

  /** Word requires every cell to end with a paragraph. */
  repairCells(): void {
    for (const cell of find(this.file.pkg.root(this.file.main), "tc")) if (nameOf(children(cell).at(-1) ?? cell) !== "p") cell.appendChild(create(cell, "p"));
  }

  /** Notes of removed content live in a separate part and must be removed as well. */
  dropUnusedNotes(): void {
    const { pkg, main } = this.file;
    for (const type of ["footnote", "endnote"]) {
      const rel = pkg.relationships(main).find((r) => r.type === `${type}s`);
      if (!rel || !pkg.has(rel.target)) continue;
      const used = new Set(find(pkg.root(main), `${type}Reference`).map((r) => attr(r, "id")));
      for (const note of children(pkg.root(rel.target), type)) if ((attr(note, "type") ?? "normal") === "normal" && !used.has(attr(note, "id"))) remove(note);
    }
  }
}

