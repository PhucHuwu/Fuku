// Shows in a document what the agent has changed, and what has a comment.
import { useLayoutEffect, type RefObject } from "react";
import type { Comment } from "./api";
import { readable, type Place } from "./changes";
import { rangesWith, type Spot } from "./find";
import { splitCitations } from "./logic";

/** What is different in a text. */
export type Edits = { places: Place[]; text: string; latex: boolean };

/** A line of LaTeX as it can be found in the PDF. Sources are numbers there, so it is the longest part between them. */
function printed(line: string): string {
  const parts = splitCitations(line).map((part) => (typeof part === "string" ? readable(part, true) : ""));
  const longest = parts.reduce((longest, part) => (part.length > longest.length ? part : longest), "");
  // Few words stand in many places.
  return longest.length > 12 ? longest : "";
}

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
export function spotsOf(root: Element, places: Place[], { text, latex }: Pick<Edits, "text" | "latex">): (Spot | null)[] {
  if (latex) {
    const lines = text.split("\n");
    return rangesWith(
      root,
      places.map(({ line }) => printed(lines[line - 1] ?? "")),
      true,
    );
  }
  const drawn = [...root.querySelectorAll<HTMLElement>("[data-lines]")].map((element) => {
    const [first, last] = linesOf(element);
    return { element, first, last };
  });
  // What lies in something else comes after it.
  return places.map(({ line }) => drawn.findLast(({ first, last }) => first <= line && line <= last)?.element ?? null);
}

const [NOTED, EDITED] = ["comments", "changes"];

/** Marks what has changed and what has a comment. Web views without highlights show most of it only in the lists.
 * `late` is for what comes on the screen step by step, `drawn` changes with everything else that is there. */
export function useMarks(body: RefObject<HTMLElement | null>, comments: Comment[], edits: Edits | null, late: boolean, drawn: unknown) {
  useLayoutEffect(() => {
    const root = body.current;
    if (!root || (comments.length === 0 && !edits)) return;
    const able = "highlights" in CSS;
    let marked: Element[] = [];
    const clear = () => {
      marked.forEach((element) => element.classList.remove("edited"));
      marked = [];
      if (able) [NOTED, EDITED].forEach((name) => CSS.highlights.delete(name!));
    };
    const mark = () => {
      clear();
      const quotes = comments.map(({ quote }) => quote).filter(Boolean);
      const noted = able && quotes.length > 0 ? rangesWith(root, quotes) : [];
      const spots = edits
        ? spotsOf(
            root,
            edits.places.filter(({ gone }) => !gone),
            edits,
          )
        : [];
      marked = spots.filter((spot) => spot instanceof Element);
      marked.forEach((element) => element.classList.add("edited"));
      const ranges = (all: (Spot | null)[]) => all.filter((one) => one instanceof Range);
      if (!able) return;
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
