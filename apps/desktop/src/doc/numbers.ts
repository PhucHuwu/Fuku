// What stands before a heading or the name of a table when the document is printed, although it is not in its text.
import type { Node } from "prosemirror-model";
import { t } from "../i18n";
import { schema, type Change } from "./schema";

const { nodes } = schema;

/** In professional documents, headings, tables and figures have numbers. In the text for a presentation, the first two
 * kinds of headings each start a slide. */
export type Counting = "latex" | "slides" | null;

export const countingOf = (name: string): Counting => (name.endsWith(".pdf") ? "latex" : name.endsWith(".pptx") ? "slides" : null);

export function numbersOf(doc: Node, counting: Counting): { node: Node; at: number; text: string }[] {
  const found: { node: Node; at: number; text: string }[] = [];
  if (!counting) return found;
  const counted = [0, 0, 0];
  let [tables, figures, slides, letters] = [0, 0, 0, false];
  doc.descendants((node, at) => {
    // What is gone has no number any more.
    if ((node.attrs.change as Change | null)?.mark === "removed") return false;
    const put = (text: string) => void found.push({ node, at, text });
    if (counting === "slides") {
      if (node.type === nodes.heading && node.attrs.level <= 2) put(t("Slide {0}", (slides += 1)));
      return false;
    }
    if (node.type === nodes.other && /^\\appendix\b/.test(node.attrs.source as string)) {
      letters = true;
      counted.fill(0);
    } else if (node.type === nodes.heading && !node.attrs.star && node.attrs.level < 4) {
      const level = node.attrs.level as number;
      counted[level - 1]! += 1;
      counted.fill(0, level);
      const [first, ...rest] = counted.slice(0, level) as [number, ...number[]];
      put(`${[letters ? String.fromCharCode(64 + first) : first, ...rest].join(".")}.`);
      // These words belong to the document, whatever language the app has.
    } else if (node.type === nodes.titled && node.firstChild!.content.size > 0) found.push({ node: node.firstChild!, at: at + 1, text: `Bảng ${(tables += 1)}.` });
    else if (node.type === nodes.figure && node.content.size > 0) put(`Hình ${(figures += 1)}.`);
    return !node.isTextblock && node.type !== nodes.table;
  });
  return found;
}
