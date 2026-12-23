import { child, children, create, descendants, insertAfter, nameOf, remove, textOf, unwrap, type Element, type Node } from "../ooxml/xml.ts";

/** A character of a paragraph and where it lives in the file. */
interface Char {
  /** The w:t element, or w:tab, w:br... */
  element: Element;
  offset: number;
}

export interface ParagraphText {
  raw: string;
  chars: Char[];
}

const SINGLE: Record<string, string> = { tab: "\t", ptab: "\t", cr: "\n", noBreakHyphen: "-" };

/** Text of a paragraph, without the text of boxes anchored to it. */
export function readText(paragraph: Element): ParagraphText {
  let raw = "";
  const chars: Char[] = [];
  for (const element of descendants(paragraph, isDetached)) {
    const name = nameOf(element);
    if (name === "t" && nameOf(element.parentNode!) === "r") {
      // A line break inside the XML source is not a line break in the document.
      const text = textOf(element).replace(/\n/g, " ");
      raw += text;
      for (let offset = 0; offset < text.length; offset++) chars.push({ element, offset });
      continue;
    }
    if (nameOf(element.parentNode!) !== "r") continue;
    // Page and column breaks are not text.
    const char = name === "br" ? (/type="(page|column)"/.test(attributesOf(element)) ? undefined : "\n") : SINGLE[name];
    if (char === undefined) continue;
    raw += char;
    chars.push({ element, offset: 0 });
  }
  return { raw, chars };
}

/** Elements with their own content, not part of the line of text. */
export function isDetached(element: Element): boolean {
  return ["drawing", "pict", "object", "AlternateContent", "pPr", "rPr", "oMath", "oMathPara"].includes(nameOf(element));
}

function attributesOf(element: Element): string {
  let out = "";
  for (let i = 0; i < element.attributes.length; i++) out += `${element.attributes.item(i)!.localName}="${element.attributes.item(i)!.value}" `;
  return out;
}

/**
 * Replaces a range of characters and keeps the formatting and everything around it.
 * An empty range means insertion. The new text may have several lines.
 */
export function replaceRange(paragraph: Element, start: number, end: number, text: string): void {
  const { chars } = readText(paragraph);
  const host = hostRun(paragraph, chars, start, end);
  const touched = new Map<Element, { from: number; to: number }>();
  for (const { element, offset } of chars.slice(start, end)) {
    const span = touched.get(element);
    if (span) span.to = offset + 1;
    else touched.set(element, { from: offset, to: offset + 1 });
  }
  // Old links must not stick to the new text.
  for (const element of touched.keys()) {
    const link = element.parentNode?.parentNode;
    if (link && nameOf(link) === "hyperlink") unwrap(link as Element);
  }

  if (start === end) {
    const before = chars[start - 1];
    if (before && nameOf(before.element) === "t") splice(before.element, before.offset + 1, before.offset + 1, text);
    else if (chars[start] && nameOf(chars[start].element) === "t") splice(chars[start].element, chars[start].offset, chars[start].offset, text);
    else {
      const added = newText(host, text);
      if (before) insertAfter(added, before.element);
      else host.appendChild(added);
      expandControls(added);
    }
    return;
  }

  let placed = false;
  for (const [element, { from, to }] of touched) {
    const here: boolean = !placed && element.parentNode === host;
    if (nameOf(element) === "t") splice(element, from, to, here ? text : "");
    else {
      if (here && text) {
        const added = newText(element, text);
        insertAfter(added, element);
        expandControls(added);
      }
      remove(element);
    }
    placed ||= here;
  }
  for (const element of touched.keys()) dropEmpty(element);
}

/** Picks the formatting for new text: that of the longest run in the replaced range. */
function hostRun(paragraph: Element, chars: Char[], start: number, end: number): Element {
  const run = longestRun(start === end ? chars.slice(Math.max(0, start - 1), start + 1) : chars.slice(start, end));
  if (run) return run;
  const created = create(paragraph, "r");
  const format = markFormat(paragraph);
  if (format) created.appendChild(format);
  paragraph.appendChild(created);
  return created;
}

function longestRun(chars: Char[]): Element | undefined {
  const lengths = new Map<Element, number>();
  for (const { element } of chars) {
    const run = element.parentNode as Element;
    lengths.set(run, (lengths.get(run) ?? 0) + 1);
  }
  return [...lengths].sort((a, b) => b[1] - a[1])[0]?.[0];
}

/** Formatting of the paragraph mark, which Word applies to text typed into an empty paragraph. */
function markFormat(paragraph: Element): Element | undefined {
  return child(child(paragraph, "pPr"), "rPr")?.cloneNode(true) as Element | undefined;
}

function splice(element: Element, from: number, to: number, text: string): void {
  const old = textOf(element);
  setText(element, old.slice(0, from) + text + old.slice(to));
  if (/[\n\t]/.test(text)) expandControls(element);
}

function setText(element: Element, text: string): void {
  element.textContent = text;
  if (/^\s|\s$/.test(text)) element.setAttribute("xml:space", "preserve");
}

/** Word ignores line breaks inside w:t; they have to be w:br elements. */
function expandControls(element: Element): void {
  for (const piece of textOf(element).split(/([\n\t])/)) {
    if (piece === "") continue;
    const node = create(element, piece === "\n" ? "br" : piece === "\t" ? "tab" : "t");
    if (nameOf(node) === "t") setText(node, piece);
    element.parentNode!.insertBefore(node, element);
  }
  remove(element);
}

function newText(like: Element, text: string): Element {
  const element = create(like, "t");
  setText(element, text);
  return element;
}

function dropEmpty(element: Element): void {
  const run = element.parentNode;
  if (!run || nameOf(element) !== "t" || textOf(element) !== "") return;
  remove(element);
  if (nameOf(run) === "r" && children(run).every((c) => nameOf(c) === "rPr")) remove(run);
}

/** A new paragraph that looks like the sample but only contains the given text. */
export function paragraphLike(sample: Element, text: string): Element {
  const paragraph = create(sample, "p");
  const properties = child(sample, "pPr")?.cloneNode(true) as Element | undefined;
  if (properties) {
    for (const section of children(properties, "sectPr")) remove(section);
    paragraph.appendChild(properties);
  }
  const longest = longestRun(readText(sample).chars);
  const format = longest ? child(longest, "rPr")?.cloneNode(true) : markFormat(sample);
  const run = create(sample, "r");
  if (format) run.appendChild(format);
  const content = newText(run, text);
  run.appendChild(content);
  expandControls(content);
  paragraph.appendChild(run);
  return paragraph;
}

export function hasElement(root: Node, names: readonly string[]): boolean {
  for (const element of descendants(root)) if (names.includes(nameOf(element))) return true;
  return false;
}
