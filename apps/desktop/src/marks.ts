// Shows in a document what the agent has changed, and what has a comment.
import { useLayoutEffect, type RefObject } from "react";
import type { Comment } from "./api";
import type { Place } from "./changes";
import { rangesWith, type Spot } from "./find";

/** Where a document is different. In a PDF, nobody knows the lines of its text. */
export type Edits = { places: Place[]; latex: boolean };

/** Lines of the document, from those that part of it counts. The lines of a sheet count from its heading. */
export function linesAt(element: Element, first: number, last: number): [number, number] {
  const start = Number(element.closest<HTMLElement>("[data-start]")?.dataset.start ?? 0);
  return [start + first, start + last];
}

/** The lines that something on the screen was made from. */
export function linesOf(element: HTMLElement): [number, number] {
  const [first, last] = element.dataset.lines!.split("-").map(Number);
  return linesAt(element, first!, last!);
}

/** Where changes stand in what is on the screen. Nothing for what is not drawn there. */
export function spotsOf(root: Element, places: Pick<Place, "line" | "words">[], latex: boolean): (Spot | null)[] {
  if (latex) {
    // Few words stand in many places.
    const words = places.map(({ words }) => (words.length > 12 ? words : ""));
    return rangesWith(root, words, true);
  }
  const drawn = [...root.querySelectorAll<HTMLElement>("[data-lines]")].map((element) => {
    const [first, last] = linesOf(element);
    return { element, first, last };
  });
  // What lies in something else comes after it.
  return places.map(({ line }) => drawn.findLast(({ first, last }) => first <= line && line <= last)?.element ?? null);
}

const [NOTED, EDITED] = ["comments", "changes"];
/** Before Safari 17.2, whole paragraphs and cells are marked in place of the words. */
const blockOf = (spot: Range) => spot.startContainer.parentElement?.closest("p, li, td, th, h1, h2, h3, h4, h5, h6, figcaption, pre, .textLayer span, div");

/** Marks what has changed and what has a comment.
 * `late` is for what comes on the screen step by step, `drawn` changes with everything else that is there. */
export function useMarks(body: RefObject<HTMLElement | null>, comments: Comment[], edits: Edits | null, late: boolean, drawn: unknown) {
  useLayoutEffect(() => {
    const root = body.current;
    if (!root || (comments.length === 0 && !edits)) return;
    const able = "highlights" in CSS;
    let marked: Element[] = [];
    const clear = () => {
      marked.forEach((element) => element.classList.remove("edited", "noted"));
      marked = [];
      if (able) [NOTED, EDITED].forEach((name) => CSS.highlights.delete(name!));
    };
    const mark = () => {
      clear();
      const quotes = comments.map(({ quote }) => quote).filter(Boolean);
      const noted = quotes.length > 0 ? rangesWith(root, quotes) : [];
      const spots = edits
        ? spotsOf(
            root,
            edits.places.filter(({ gone }) => !gone),
            edits.latex,
          )
        : [];
      marked = spots.filter((spot) => spot instanceof Element);
      marked.forEach((element) => element.classList.add("edited"));
      const ranges = (all: (Spot | null)[]) => all.filter((one) => one instanceof Range);
      if (!able) {
        const instead = (all: (Spot | null)[], name: string) => {
          const blocks = ranges(all).flatMap((one) => blockOf(one) ?? []);
          blocks.forEach((element) => element.classList.add(name));
          marked.push(...blocks);
        };
        instead(spots, "edited");
        instead(noted, "noted");
        return;
      }
      const above = new Highlight(...ranges(noted));
      above.priority = 1;
      CSS.highlights.set(NOTED!, above);
      CSS.highlights.set(EDITED!, new Highlight(...ranges(spots)));
    };
    mark();
    let wait: ReturnType<typeof setTimeout> | undefined;
    const observer = new MutationObserver(() => {
      clearTimeout(wait);
      wait = setTimeout(mark, 100);
    });
    if (late) observer.observe(root, { childList: true, subtree: true });
    return () => {
      observer.disconnect();
      clearTimeout(wait);
      clear();
    };
  }, [body, comments, edits, late, drawn]);
}
