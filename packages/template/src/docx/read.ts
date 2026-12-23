import { TemplateError, type Block, type Outline, type Paragraph, type Part, type Table } from "../model.ts";
import { Package } from "../ooxml/package.ts";
import { attr, child, children, descendants, find, nameOf, path, textOf, type Element } from "../ooxml/xml.ts";
import { normalizePackage, normalizeStory, fieldType } from "./normalize.ts";
import { headingLevel, isOn, loadStyles, type Numbering, type Styles } from "./styles.ts";
import { hasElement, isDetached, readText } from "./text.ts";

/** An open Word file, cleaned up and split into items with ids. */
export class DocxFile {
  readonly pkg: Package;
  readonly main: string;
  readonly outline: Outline;
  /** Id → element in the file. */
  readonly nodes = new Map<string, Element>();
  readonly styles: Styles;
  readonly numbering: Numbering;

  private constructor(pkg: Package) {
    this.pkg = pkg;
    this.main = pkg.mainPart();
    const root = pkg.root(this.main);
    if (nameOf(root) !== "document") throw new TemplateError("Đây không phải file Word.");
    if (root.namespaceURI?.includes("purl.oclc.org")) throw new TemplateError('File được lưu ở dạng "Strict Open XML". Hãy mở bằng Word và lưu lại dạng "Word Document (.docx)".');
    if (root.prefix !== "w") throw new TemplateError("File do công cụ khác tạo ra và chưa được hỗ trợ. Hãy mở bằng Word rồi lưu lại.");

    normalizePackage(pkg, this.main);
    ({ styles: this.styles, numbering: this.numbering } = loadStyles(pkg, this.main));
    this.outline = { kind: "docx", parts: [], warnings: [] };

    const body = child(root, "body")!;
    normalizeStory(body);
    this.#addPart("b", "Thân tài liệu", body);
    const count = { header: 0, footer: 0 };
    for (const rel of pkg.relationships(this.main)) {
      if ((rel.type !== "header" && rel.type !== "footer") || !pkg.has(rel.target)) continue;
      const story = pkg.root(rel.target);
      normalizeStory(story);
      const n = ++count[rel.type];
      this.#addPart(`${rel.type === "header" ? "h" : "f"}${n}.`, `${rel.type === "header" ? "Đầu trang" : "Chân trang"} ${n}`, story);
    }
    this.#addNotes();
    this.#warnAboutFonts();
  }

  static open(data: Uint8Array): DocxFile {
    return new DocxFile(Package.open(data));
  }

  /** Notes live in a separate part of the file. */
  #addNotes(): void {
    for (const [type, prefix, title] of [["footnotes", "n", "Chú thích cuối trang"], ["endnotes", "e", "Chú thích cuối tài liệu"]] as const) {
      const rel = this.pkg.relationships(this.main).find((r) => r.type === type);
      if (!rel || !this.pkg.has(rel.target)) continue;
      const root = this.pkg.root(rel.target);
      normalizeStory(root);
      const anchors = new Map(find(this.pkg.root(this.main), `${type.slice(0, -1)}Reference`).map((r) => [attr(r, "id"), closest(r, "p")]));
      const ids = new Map([...this.nodes].map(([id, node]) => [node, id]));
      const items: Block[] = [];
      for (const note of children(root, type.slice(0, -1))) {
        const paragraph = anchors.get(attr(note, "id"));
        const anchor = paragraph && ids.get(paragraph);
        if (anchor === undefined) continue;
        for (const block of this.#blocks(note, prefix, items.length)) items.push(block.type === "p" ? { ...block, anchor } : block);
      }
      if (items.length > 0) this.outline.parts.push({ id: prefix, title, items });
    }
  }

  #addPart(prefix: string, title: string, container: Element): void {
    const part: Part = { id: prefix.replace(/\.$/, ""), title, items: this.#blocks(container, prefix) };
    this.outline.parts.push(part);
    // Each text box is its own part because it is outside the flow of the text.
    for (const box of find(container, "txbxContent")) {
      if (closest(box.parentNode as Element, "txbxContent")) continue;
      const n = this.outline.parts.filter((p) => p.id.startsWith("x")).length + 1;
      const items = this.#blocks(box, `x${n}.`);
      this.outline.parts.push({ id: `x${n}`, title: `Khung chữ ${n} (trong ${title.toLowerCase()})`, items });
    }
  }

  #blocks(container: Element, prefix: string, from = 0): Block[] {
    const out: Block[] = [];
    let n = from;
    for (const element of children(container)) {
      const name = nameOf(element);
      if (name !== "p" && name !== "tbl") continue;
      const id = `${prefix}${++n}`;
      this.nodes.set(id, element);
      out.push(name === "p" ? this.#paragraph(element, id) : this.#table(element, id));
    }
    return out;
  }

  #table(element: Element, id: string): Table {
    const rows = children(element, "tr").map((tr, r) => {
      const rowId = `${id}.r${r + 1}`;
      this.nodes.set(rowId, tr);
      const cells = children(tr, "tc").map((tc, c) => {
        const cellId = `${rowId}.c${c + 1}`;
        this.nodes.set(cellId, tc);
        return { type: "cell" as const, id: cellId, items: this.#blocks(tc, `${cellId}.`) };
      });
      return { type: "row" as const, id: rowId, cells };
    });
    return { type: "table", id, rows };
  }

  #paragraph(element: Element, id: string): Paragraph {
    const properties = child(element, "pPr");
    const style = this.styles.get(attr(child(properties, "pStyle"), "val"));
    const outline = attr(child(properties, "outlineLvl"), "val");
    const heading = outline === undefined ? style.heading : headingLevel(outline);
    const direct = child(properties, "numPr");
    const numId = attr(child(direct, "numId"), "val") ?? style.numId;
    const level = Number(attr(child(direct, "ilvl"), "val") ?? style.level ?? 0);
    const list = heading ? undefined : this.numbering.kind(numId, level);
    const text = readText(element).raw;
    const bold = isBold(element, style.bold);
    const fixed = text.trim() === "" ? fixedKind(element) : isToc(element) ? "toc" : undefined;
    const look = [style.name, ...(list ? [`${list} ${level + 1}`] : []), ...(bold && !heading ? ["đậm"] : [])].join(", ");
    return { type: "p", id, text, look, ...(heading ? { heading } : {}), ...(list ? { list, level, listId: numId! } : {}), ...(bold ? { bold } : {}), ...(fixed ? { fixed } : {}) };
  }

  #warnAboutFonts(): void {
    const fonts = new Set<string>();
    for (const name of this.pkg.xmlNames().filter((n) => /^word\/(document|styles)\.xml$/.test(n)))
      for (const element of find(this.pkg.root(name), "rFonts")) for (const key of ["ascii", "hAnsi"]) if (/^(\.Vn|VNI-)/i.test(attr(element, key) ?? "")) fonts.add(attr(element, key)!);
    if (fonts.size) this.outline.warnings.push(`File dùng font kiểu cũ (${[...fonts].slice(0, 3).join(", ")}). Chữ tiếng Việt có thể bị sai. Hãy chuyển sang font Unicode như Times New Roman trước khi dùng làm mẫu.`);
  }
}

function fixedKind(paragraph: Element): Paragraph["fixed"] {
  let image = false;
  for (const element of descendants(paragraph)) {
    const name = nameOf(element);
    if (name === "txbxContent") return "box";
    if (name === "object" || name === "oMath") return "other";
    if (name === "drawing" || name === "pict") image = true;
  }
  return image ? "image" : undefined;
}

function isToc(paragraph: Element): boolean {
  return [...descendants(paragraph, isDetached)].some((e) => nameOf(e) === "instrText" && fieldType(textOf(e)) === "TOC");
}

/** The whole paragraph is bold. */
function isBold(paragraph: Element, styleBold: boolean): boolean {
  const runs = [...descendants(paragraph, isDetached)].filter((e) => nameOf(e) === "r" && hasElement(e, ["t"]) && /\S/.test(textOf(e)));
  if (runs.length === 0) return false;
  return runs.every((run) => {
    const bold = path(run, "rPr", "b");
    return bold ? isOn(attr(bold, "val")) : styleBold;
  });
}

function closest(element: Element | null, name: string): Element | undefined {
  for (let node = element; node; node = node.parentNode as Element | null) if (nameOf(node) === name) return node;
  return undefined;
}
