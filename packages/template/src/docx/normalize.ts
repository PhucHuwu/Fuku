import type { Package } from "../ooxml/package.ts";
import { attr, child, children, create, descendants, find, insertAfter, nameOf, remove, textOf, unwrap, type Element, type Node } from "../ooxml/xml.ts";

// Reduces a Word file to its simplest form before splitting it. Real files carry tracked changes, comments,
// form controls and cross-references, which are hard to match and leak old content into the template.

const MARKERS = new Set([
  "proofErr", "lastRenderedPageBreak", "bookmarkStart", "bookmarkEnd", "permStart", "permEnd", "commentRangeStart", "commentRangeEnd",
  "moveFromRangeStart", "moveFromRangeEnd", "moveToRangeStart", "moveToRangeEnd",
  "customXmlInsRangeStart", "customXmlInsRangeEnd", "customXmlDelRangeStart", "customXmlDelRangeEnd",
  "customXmlMoveFromRangeStart", "customXmlMoveFromRangeEnd", "customXmlMoveToRangeStart", "customXmlMoveToRangeEnd",
  "rPrChange", "pPrChange", "sectPrChange", "tblPrChange", "tblPrExChange", "trPrChange", "tcPrChange", "tblGridChange", "numberingChange",
  "cellIns", "cellDel", "cellMerge",
]);

/** Fields that Word computes itself are kept. All others become plain text. */
const KEPT_FIELDS = new Set(["PAGE", "NUMPAGES", "SECTION", "SECTIONPAGES", "SEQ", "STYLEREF", "TOC", "SYMBOL", "EQ", "="]);

export const TOC_PLACEHOLDER = "Nhấn chuột phải vào đây và chọn Update Field để tạo mục lục.";

/** Cleans one story of the document: body, header, footer or notes. */
export function normalizeStory(root: Element): void {
  dropFallbacks(root);
  acceptRevisions(root);
  for (const element of [...descendants(root)]) if (MARKERS.has(nameOf(element))) remove(element);
  for (const reference of find(root, "commentReference", "annotationRef")) remove(nameOf(reference.parentNode!) === "r" ? reference.parentNode! : reference);
  for (const wrapper of find(root, "sdt")) unwrap(wrapper, child(wrapper, "sdtContent") ?? wrapper);
  for (const wrapper of find(root, "smartTag", "customXml")) {
    for (const properties of children(wrapper).filter((c) => /Pr$/.test(nameOf(c)))) remove(properties);
    unwrap(wrapper);
  }
  for (const link of find(root, "hyperlink")) if (attr(link, "id") === undefined) unwrap(link);
  simplifyFields(root);
  for (const paragraph of find(root, "p", "tr")) {
    // Paragraph ids must be unique, and copying paragraphs would duplicate them. Word recreates them.
    for (const name of ["w14:paraId", "w14:textId"]) paragraph.removeAttribute(name);
  }
}

/** Cleans what the whole file shares: properties, comments, hidden data. */
export function normalizePackage(pkg: Package, main: string): void {
  for (const rel of pkg.relationships(main)) {
    if (/^(comments|commentsExtended|commentsIds|commentsExtensible|people|customXml|attachedTemplate|mailMergeSource|glossaryDocument)$/.test(rel.type)) {
      remove(rel.element);
      if (!rel.external && pkg.has(rel.target)) pkg.delete(rel.target);
    }
  }
  const settings = pkg.relationships(main).find((r) => r.type === "settings")?.target;
  if (settings && pkg.has(settings)) for (const element of find(pkg.root(settings), "attachedTemplate", "docVars", "mailMerge", "trackRevisions", "rsids")) remove(element);
  for (const rel of pkg.relationships()) {
    if (rel.type === "core-properties" || rel.type === "extended-properties") {
      const keep = new Set(["created", "modified", "Application", "AppVersion", "DocSecurity", "ScaleCrop", "LinksUpToDate", "SharedDoc", "HyperlinksChanged"]);
      if (pkg.has(rel.target)) for (const property of children(pkg.root(rel.target))) if (!keep.has(nameOf(property))) remove(property);
    } else if (rel.type === "custom-properties" || rel.type === "thumbnail") {
      remove(rel.element);
      if (pkg.has(rel.target)) pkg.delete(rel.target);
    }
  }
}

/** Text boxes are stored twice, the second time for Word 2007. Drop that copy so it cannot be missed. */
function dropFallbacks(root: Element): void {
  for (const alternate of find(root, "AlternateContent")) {
    if (find(alternate, "txbxContent").length === 0) continue;
    const choice = child(alternate, "Choice");
    if (choice) for (const fallback of children(alternate, "Fallback")) remove(fallback);
  }
}

/** Accepts all tracked changes. */
function acceptRevisions(root: Element): void {
  const deletedMarks: Element[] = [];
  for (const element of find(root, "ins", "del", "moveFrom", "moveTo")) {
    const parent = element.parentNode;
    if (!parent) continue;
    const name = nameOf(element);
    const gone = name === "del" || name === "moveFrom";
    const where = nameOf(parent);
    if (where === "rPr" || where === "numPr") {
      const paragraph = nameOf(parent.parentNode!) === "pPr" ? (parent.parentNode!.parentNode as Element) : undefined;
      if (gone && paragraph) deletedMarks.push(paragraph);
      remove(element);
    } else if (where === "trPr") {
      if (gone) remove(parent.parentNode!);
      else remove(element);
    } else if (gone) remove(element);
    else unwrap(element);
  }
  // A deleted paragraph mark joins the paragraph with the next one.
  for (const paragraph of deletedMarks) {
    let next = paragraph.nextSibling;
    while (next && nameOf(next) !== "p") next = nameOf(next) === "tbl" ? null : next.nextSibling;
    if (!next) continue;
    const properties = child(next, "pPr");
    const anchor = properties ? properties.nextSibling : next.firstChild;
    for (const run of children(paragraph)) if (nameOf(run) !== "pPr") next.insertBefore(run, anchor);
    remove(paragraph);
  }
}

interface Field {
  code: string;
  begin: Element;
  end?: Element;
  /** Control elements, dropped when a field becomes plain text. */
  controls: Element[];
}

function simplifyFields(root: Element): void {
  for (const simple of find(root, "fldSimple")) if (!KEPT_FIELDS.has(fieldType(attr(simple, "instr") ?? ""))) unwrap(simple);

  const open: Field[] = [];
  const closed: Field[] = [];
  for (const element of [...descendants(root)]) {
    const name = nameOf(element);
    if (name === "fldChar") {
      const type = attr(element, "fldCharType");
      if (type === "begin") open.push({ code: "", begin: element, controls: [element] });
      else {
        const field = type === "end" ? open.pop() : open.at(-1);
        if (!field) {
          remove(element);
          continue;
        }
        field.controls.push(element);
        if (type === "end") closed.push({ ...field, end: element });
      }
    } else if (name === "instrText" || name === "delInstrText") {
      const field = open.at(-1);
      if (!field) continue;
      field.code += textOf(element);
      field.controls.push(element);
    }
  }
  // Fields inside a table of contents disappear with it, so handle those first.
  for (const field of closed.filter((f) => fieldType(f.code) === "TOC")) collapseToc(field);
  for (const field of closed) if (!KEPT_FIELDS.has(fieldType(field.code))) for (const control of field.controls) dropFromRun(control);
}

export function fieldType(code: string): string {
  const word = code.trim().split(/\s+/)[0]?.toUpperCase() ?? "";
  return word.startsWith("=") ? "=" : word;
}

function dropFromRun(element: Element): void {
  const run = element.parentNode;
  if (!run) return;
  remove(element);
  if (nameOf(run) === "r" && children(run).every((c) => nameOf(c) === "rPr")) remove(run);
}

/** A table of contents holds every heading of the old project. Replace it with one paragraph that Word rebuilds. */
function collapseToc(field: Field): void {
  const first = blockOf(field.begin);
  const last = blockOf(field.end!);
  if (!first || !last || first.parentNode !== last.parentNode) return;
  const code = field.code.trim();
  const paragraph = create(first, "p");
  const properties = child(first, "pPr");
  if (properties) paragraph.appendChild(properties.cloneNode(true));
  const run = (name: string, attributes: Record<string, string>, text?: string): void => {
    const element = create(first, "r");
    const inner = create(first, name, attributes);
    if (text !== undefined) inner.appendChild(first.ownerDocument!.createTextNode(text));
    element.appendChild(inner);
    paragraph.appendChild(element);
  };
  run("fldChar", { "w:fldCharType": "begin", "w:dirty": "true" });
  run("instrText", { "xml:space": "preserve" }, ` ${code} `);
  run("fldChar", { "w:fldCharType": "separate" });
  run("t", {}, TOC_PLACEHOLDER);
  run("fldChar", { "w:fldCharType": "end" });
  insertAfter(paragraph, last);
  for (let node: Node | null = first; node && node !== paragraph; ) {
    const next: Node | null = node.nextSibling;
    remove(node);
    node = next;
  }
}

function blockOf(element: Element): Element | undefined {
  let node: Node | null = element;
  while (node && nameOf(node) !== "p") node = node.parentNode;
  return (node as Element | null) ?? undefined;
}
