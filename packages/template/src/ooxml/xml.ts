import { DOMParser, XMLSerializer, type Document, type Element, type Node } from "@xmldom/xmldom";
import { TemplateError } from "../model.ts";

export type { Document, Element, Node };

const DECLARATION = '<?xml version="1.0" encoding="UTF-8" standalone="yes"?>\n';

export function parseXml(text: string): Document {
  const parser = new DOMParser({
    onError: (level, message) => {
      if (level !== "warning") throw new TemplateError(`File bị hỏng: ${message}`);
    },
  });
  return parser.parseFromString(text.replace(/^\ufeff/, ""), "text/xml");
}

export function serializeXml(document: Document): string {
  return DECLARATION + new XMLSerializer().serializeToString(document.documentElement!);
}

export function isElement(node: Node | null | undefined): node is Element {
  return node?.nodeType === 1;
}

/** Name without prefix. Some tools use other prefixes than Word and Excel do. */
export function nameOf(node: Node): string {
  return (node as Element).localName ?? node.nodeName;
}

export function children(parent: Node, name?: string): Element[] {
  const out: Element[] = [];
  for (let node = parent.firstChild; node; node = node.nextSibling) if (isElement(node) && (name === undefined || nameOf(node) === name)) out.push(node);
  return out;
}

export function child(parent: Node | undefined, name: string): Element | undefined {
  for (let node = parent?.firstChild; node; node = node.nextSibling) if (isElement(node) && nameOf(node) === name) return node;
  return undefined;
}

/** Follows a path of names, e.g. path(p, "pPr", "numPr", "numId"). */
export function path(parent: Node | undefined, ...names: string[]): Element | undefined {
  let node: Element | undefined;
  for (const name of names) {
    node = child(node ?? parent, name);
    if (!node) return undefined;
  }
  return node;
}

/** Walks all descendants in document order. When `skip` returns true, its content is not visited. */
export function* descendants(root: Node, skip?: (element: Element) => boolean): Generator<Element> {
  for (let node = root.firstChild; node; node = node.nextSibling) {
    if (!isElement(node)) continue;
    yield node;
    if (!skip?.(node)) yield* descendants(node, skip);
  }
}

export function find(root: Node, ...names: string[]): Element[] {
  return [...descendants(root)].filter((element) => names.includes(nameOf(element)));
}

/** Attribute by name without prefix, e.g. attr(numId, "val") reads w:val. */
export function attr(element: Element | undefined, name: string): string | undefined {
  if (!element) return undefined;
  for (let i = 0; i < element.attributes.length; i++) {
    const attribute = element.attributes.item(i)!;
    // Attributes set by us have no localName, so cut the prefix ourselves.
    if (attribute.name.slice(attribute.name.indexOf(":") + 1) === name) return attribute.value;
  }
  return undefined;
}

export function remove(node: Node): void {
  node.parentNode?.removeChild(node);
}

/** Removes a wrapper but keeps what is inside. */
export function unwrap(element: Element, content: Element | undefined = element): void {
  const parent = element.parentNode!;
  while (content?.firstChild) parent.insertBefore(content.firstChild, element);
  parent.removeChild(element);
}

export function insertAfter(node: Node, reference: Node): void {
  reference.parentNode!.insertBefore(node, reference.nextSibling);
}

/** Creates an element with the same namespace and prefix as an existing one. */
export function create(like: Element, name: string, attributes: Record<string, string> = {}): Element {
  const prefix = like.prefix ? `${like.prefix}:` : "";
  const element = like.ownerDocument!.createElementNS(like.namespaceURI, prefix + name);
  for (const [key, value] of Object.entries(attributes)) element.setAttribute(key, value);
  return element;
}

export function textOf(element: Element | undefined): string {
  return element?.textContent ?? "";
}
