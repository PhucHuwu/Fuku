import path from "node:path/posix";
import PizZip from "pizzip";
import { TemplateError } from "../model.ts";
import { attr, children, parseXml, remove, serializeXml, type Document, type Element } from "./xml.ts";

const CONTENT_TYPES = "[Content_Types].xml";

export interface Relationship {
  id: string;
  /** Last part of the relationship type, e.g. "image" or "header". */
  type: string;
  /** Path inside the file, or an outside address when `external`. */
  target: string;
  external: boolean;
  element: Element;
}

/** Relationships used implicitly: no id in the content points to them. */
const IMPLICIT = new Set(["styles", "stylesWithEffects", "settings", "webSettings", "fontTable", "theme", "themeOverride", "numbering", "footnotes", "endnotes", "comments", "glossaryDocument", "sharedStrings", "calcChain", "pivotTable", "pivotCacheDefinition", "chartColorStyle", "chartStyle", "sheetMetadata", "person", "threadedComment"]);

/** An open .docx or .xlsx file. */
export class Package {
  readonly #zip: PizZip;
  readonly #documents = new Map<string, Document>();

  private constructor(zip: PizZip) {
    this.#zip = zip;
  }

  static open(data: Uint8Array): Package {
    let zip: PizZip;
    try {
      zip = new PizZip(data);
    } catch (cause) {
      const old = data[0] === 0xd0 && data[1] === 0xcf;
      throw new TemplateError(old ? "File ở định dạng cũ (.doc, .xls) hoặc đang được bảo vệ bằng mật khẩu. Hãy mở bằng Word/Excel, bỏ mật khẩu nếu có, rồi lưu lại dạng .docx hoặc .xlsx." : "Không đọc được file. File có thể bị hỏng hoặc không phải .docx, .xlsx.", { cause });
    }
    const file = new Package(zip);
    if (!file.has(CONTENT_TYPES)) throw new TemplateError("Không đọc được file: đây không phải file Word hay Excel.");
    return file;
  }

  has(name: string): boolean {
    return name in this.#zip.files;
  }

  names(): string[] {
    return Object.keys(this.#zip.files).filter((name) => !this.#zip.files[name]!.dir);
  }

  xml(name: string): Document {
    let document = this.#documents.get(name);
    if (!document) {
      const file = this.#zip.file(name);
      if (!file) throw new TemplateError(`File thiếu phần ${name}.`);
      this.#documents.set(name, (document = parseXml(file.asText())));
    }
    return document;
  }

  root(name: string): Element {
    return this.xml(name).documentElement!;
  }

  add(name: string, xml: string, contentType: string): void {
    this.#zip.file(name, xml);
    this.#documents.delete(name);
    const types = this.root(CONTENT_TYPES);
    const partName = `/${name}`;
    const existing = children(types, "Override").find((o) => attr(o, "PartName") === partName);
    if (existing) existing.setAttribute("ContentType", contentType);
    else {
      const override = types.ownerDocument!.createElementNS(types.namespaceURI, "Override");
      override.setAttribute("PartName", partName);
      override.setAttribute("ContentType", contentType);
      types.appendChild(override);
    }
  }

  delete(name: string): void {
    this.#zip.remove(name);
    this.#documents.delete(name);
    for (const override of children(this.root(CONTENT_TYPES), "Override")) if (attr(override, "PartName") === `/${name}`) remove(override);
  }

  contentType(name: string): string | undefined {
    const types = this.root(CONTENT_TYPES);
    const override = children(types, "Override").find((o) => attr(o, "PartName") === `/${name}`);
    if (override) return attr(override, "ContentType");
    const extension = path.extname(name).slice(1).toLowerCase();
    return attr(children(types, "Default").find((d) => attr(d, "Extension")?.toLowerCase() === extension), "ContentType");
  }

  /** Relationships of a part, or of the whole file when omitted. */
  relationships(part = ""): Relationship[] {
    const name = relsName(part);
    if (!this.has(name)) return [];
    return children(this.root(name), "Relationship").map((element) => {
      const external = attr(element, "TargetMode") === "External";
      const target = attr(element, "Target") ?? "";
      return {
        id: attr(element, "Id") ?? "",
        type: (attr(element, "Type") ?? "").split("/").at(-1)!,
        target: external ? target : target.startsWith("/") ? target.slice(1) : path.join(path.dirname(part), target),
        external,
        element,
      };
    });
  }

  relationship(part: string, id: string | undefined): Relationship | undefined {
    return id === undefined ? undefined : this.relationships(part).find((r) => r.id === id);
  }

  addRelationship(part: string, type: string, target: string): string {
    const name = relsName(part);
    if (!this.has(name)) this.add(name, '<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"/>', "application/vnd.openxmlformats-package.relationships+xml");
    const root = this.root(name);
    const used = new Set(children(root, "Relationship").map((r) => attr(r, "Id")));
    let n = used.size + 1;
    while (used.has(`rId${n}`)) n++;
    const element = root.ownerDocument!.createElementNS(root.namespaceURI, "Relationship");
    element.setAttribute("Id", `rId${n}`);
    element.setAttribute("Type", `http://schemas.openxmlformats.org/officeDocument/2006/relationships/${type}`);
    element.setAttribute("Target", path.relative(path.dirname(part), target));
    root.appendChild(element);
    return `rId${n}`;
  }

  /** The main part: word/document.xml or xl/workbook.xml. */
  mainPart(): string {
    const main = this.relationships().find((r) => r.type === "officeDocument");
    if (!main || !this.has(main.target)) throw new TemplateError("Không đọc được file: đây không phải file Word hay Excel.");
    return main.target;
  }

  /**
   * Deletes parts that are no longer used. Pictures and links of removed content stay in the
   * file even though nobody sees them, so they have to be deleted for real.
   */
  prune(): void {
    const reached = new Set<string>([CONTENT_TYPES]);
    const queue = [""];
    while (queue.length > 0) {
      const part = queue.pop()!;
      const rels = this.relationships(part);
      if (rels.length === 0) continue;
      reached.add(relsName(part));
      const used = part === "" ? undefined : this.#usedIds(part);
      for (const rel of rels) {
        const unused = used && !IMPLICIT.has(rel.type) && !used.has(rel.id);
        const dangling = !rel.external && !this.has(rel.target);
        if (unused || dangling) {
          remove(rel.element);
          continue;
        }
        if (rel.external || reached.has(rel.target)) continue;
        reached.add(rel.target);
        queue.push(rel.target);
      }
    }
    for (const name of this.names()) if (!reached.has(name)) this.delete(name);
  }

  #usedIds(part: string): Set<string> | undefined {
    if (!/\.(xml|vml)$/i.test(part)) return undefined;
    const text = this.text(part);
    return new Set([...text.matchAll(/\s[\w.-]+:(?:id|embed|link|pict|href|dm|lo|qs|cs|relid|topLeft|topRight|bottomLeft|bottomRight)="([^"]*)"/gi)].map((m) => m[1]!));
  }

  /** Current XML of a part, including unsaved changes. */
  text(name: string): string {
    const document = this.#documents.get(name);
    return document ? serializeXml(document) : (this.#zip.file(name)?.asText() ?? "");
  }

  bytes(name: string): Uint8Array {
    return this.#zip.file(name)?.asUint8Array() ?? new Uint8Array();
  }

  save(): Uint8Array {
    for (const [name, document] of this.#documents) this.#zip.file(name, serializeXml(document));
    return this.#zip.generate({ type: "uint8array", compression: "DEFLATE" });
  }

  /** Parts that hold XML, for scanning the whole file. */
  xmlNames(): string[] {
    return this.names().filter((name) => /\.(xml|rels|vml)$/i.test(name));
  }
}

function relsName(part: string): string {
  return part === "" ? "_rels/.rels" : path.join(path.dirname(part), "_rels", `${path.basename(part)}.rels`);
}
