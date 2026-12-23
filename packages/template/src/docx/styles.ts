import type { Package } from "../ooxml/package.ts";
import { attr, child, children, find, path, type Element } from "../ooxml/xml.ts";

export interface StyleInfo {
  name: string;
  heading?: number;
  numId?: string;
  level?: number;
  bold: boolean;
}

/** Paragraph styles with inheritance resolved. */
export class Styles {
  readonly #elements = new Map<string, Element>();
  readonly #resolved = new Map<string, StyleInfo>();
  #default = "Normal";

  constructor(root: Element | undefined) {
    if (!root) return;
    for (const style of children(root, "style")) {
      if (attr(style, "type") !== "paragraph") continue;
      const id = attr(style, "styleId") ?? "";
      this.#elements.set(id, style);
      if (isOn(attr(style, "default"), false)) this.#default = id;
    }
  }

  get(id: string | undefined): StyleInfo {
    const key = id !== undefined && this.#elements.has(id) ? id : this.#default;
    let info = this.#resolved.get(key);
    if (!info) this.#resolved.set(key, (info = this.#resolve(key, new Set())));
    return info;
  }

  #resolve(id: string, seen: Set<string>): StyleInfo {
    const style = this.#elements.get(id);
    if (!style || seen.has(id)) return { name: "Normal", bold: false };
    seen.add(id);
    const parentId = attr(child(style, "basedOn"), "val");
    const parent = parentId === undefined ? undefined : this.#resolve(parentId, seen);
    const name = attr(child(style, "name"), "val") ?? id;
    const outline = attr(path(style, "pPr", "outlineLvl"), "val");
    const named = /^(?:heading|tiêu đề|đề mục)\s*(\d)$/i.exec(name);
    const heading = outline !== undefined ? headingLevel(outline) : named ? Number(named[1]) : parent?.heading;
    const numbering = path(style, "pPr", "numPr");
    const numId = attr(child(numbering, "numId"), "val") ?? parent?.numId;
    const level = attr(child(numbering, "ilvl"), "val");
    const bold = child(child(style, "rPr"), "b");
    return {
      name,
      ...(heading ? { heading } : {}),
      ...(numId ? { numId } : {}),
      level: level !== undefined ? Number(level) : (parent?.level ?? 0),
      bold: bold ? isOn(attr(bold, "val")) : (parent?.bold ?? false),
    };
  }
}

/** Outline levels in the file start at 0; 9 means body text. */
export function headingLevel(outline: string): number | undefined {
  const level = Number(outline);
  return level >= 0 && level <= 8 ? level + 1 : undefined;
}

export function isOn(value: string | undefined, whenMissing = true): boolean {
  return value === undefined ? whenMissing : !/^(0|false|off|none)$/i.test(value);
}

/** Tells bulleted lists from numbered ones. */
export class Numbering {
  readonly #formats = new Map<string, Map<number, string>>();

  constructor(root: Element | undefined) {
    if (!root) return;
    const abstracts = new Map(children(root, "abstractNum").map((a) => [attr(a, "abstractNumId") ?? "", levels(a)]));
    for (const num of children(root, "num")) {
      const formats = new Map(abstracts.get(attr(child(num, "abstractNumId"), "val") ?? "") ?? []);
      for (const override of children(num, "lvlOverride")) for (const [level, format] of levels(override)) formats.set(level, format);
      this.#formats.set(attr(num, "numId") ?? "", formats);
    }
  }

  kind(numId: string | undefined, level: number): "bullet" | "number" | undefined {
    if (numId === undefined || numId === "0") return undefined;
    const format = this.#formats.get(numId)?.get(level);
    if (format === undefined || format === "none") return undefined;
    return format === "bullet" ? "bullet" : "number";
  }
}

function levels(root: Element): Map<number, string> {
  return new Map(find(root, "lvl").map((lvl) => [Number(attr(lvl, "ilvl") ?? 0), attr(child(lvl, "numFmt"), "val") ?? "decimal"]));
}

export function loadStyles(pkg: Package, main: string): { styles: Styles; numbering: Numbering } {
  const target = (type: string): Element | undefined => {
    const rel = pkg.relationships(main).find((r) => r.type === type);
    return rel && pkg.has(rel.target) ? pkg.root(rel.target) : undefined;
  };
  return { styles: new Styles(target("styles")), numbering: new Numbering(target("numbering")) };
}
