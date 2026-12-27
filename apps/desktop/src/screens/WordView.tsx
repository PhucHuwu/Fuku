// A Word file as Word would show it. The file does not say where its pages end. So all of its text is laid out out of
// sight first, and then divided into pages.
import { t } from "../i18n";
import { useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import type { Sight, WordAround, WordBlock, WordCell, WordLine, WordPage, WordPaper, WordRow, WordThing, WordVaries } from "../api";
import { pageNumber, sheetsOf, type Ending, type Stretch, type Tall, type TallCell, type TallRow } from "../cut";
import { Pager, usePages } from "./Pager";
import { Foot, Head, Leaf, Notes, pt, PX, Sheet, Text, type Look, type Trace } from "./Pages";

type File = Pick<Extract<Sight, { kind: "word" }>, "pages" | "notes" | "pictures">;

/** Finds something out when it is needed, but only once. */
function once<Value>(find: () => Value): () => Value {
  let found: { value: Value } | null = null;
  return () => (found ??= { value: find() }).value;
}

/** Where the lines of a paragraph end, in points from its top. Lines that are drawn in columns are only one. */
function endingsOf(element: Element, unit: number): Ending[] {
  const inner = element.firstElementChild as HTMLElement;
  const top = element.getBoundingClientRect().top;
  const ends: Ending[] = [];
  const range = document.createRange();
  /** The upper and the lower edge of the letters in the current line. */
  let line: [number, number] | null = null;
  const isBelow = ({ top, bottom }: DOMRect) => line !== null && (top + bottom) / 2 > line[1];
  const take = (place: DOMRect, piece: number, letter: () => number) => {
    if (line && isBelow(place)) {
      // Between two lines, the room is shared.
      ends.push({ bottom: ((line[1] + place.top) / 2 - top) * unit, piece, letter: letter() });
      line = null;
    }
    line = line ? [Math.min(line[0], place.top), Math.max(line[1], place.bottom)] : [place.top, place.bottom];
  };
  if (!inner.dataset.whole) {
    for (const one of inner.querySelectorAll<HTMLElement>("[data-piece]")) {
      if (one.closest(".line") !== element) continue;
      const piece = Number(one.dataset.piece);
      if (one.dataset.flow) {
        if (["inline", "block"].includes(one.dataset.flow)) take(one.getBoundingClientRect(), piece, () => 0);
        continue;
      }
      const text = one.firstChild;
      if (!(text instanceof window.Text)) continue;
      range.selectNodeContents(text);
      let from = 0;
      for (const place of range.getClientRects()) {
        take(place, piece, () => {
          // The first letter that stands in the new line.
          let [low, high] = [from, text.length];
          while (low < high) {
            const middle = (low + high) >> 1;
            range.setStart(text, middle);
            range.setEnd(text, middle + 1);
            const letter = [...range.getClientRects()].at(-1);
            if (letter && isBelow(letter)) high = middle;
            else low = middle + 1;
          }
          return (from = low);
        });
      }
    }
  }
  return [...ends, { bottom: (inner.getBoundingClientRect().bottom - top) * unit, piece: Infinity, letter: 0 }];
}

function rowsOf(table: HTMLTableElement, rows: WordRow[], unit: number): TallRow[] {
  const bottom = table.getBoundingClientRect().bottom;
  const tops = [...table.rows].map((row) => row.getBoundingClientRect().top);
  const cellOf = (element: Element, cell: WordCell): TallCell => ({
    // Text that stands on its side is not divided.
    blocks: cell.turned ? cell.blocks.map((block) => ({ block, height: 0 })) : tallsOf([...element.children], cell.blocks, unit),
    around: cell.room[0] + cell.room[1] + 1,
  });
  return rows.map(({ cells }, at) => ({
    height: ((tops[at + 1] ?? bottom) - tops[at]!) * unit,
    cells: once(() => cells.map((cell, index) => cellOf(table.rows[at]!.cells[index]!, cell))),
  }));
}

/** The heights of blocks, which are drawn as these elements. `unit` is how many points a pixel has. */
function tallsOf(elements: Element[], blocks: WordBlock[], unit: number): Tall[] {
  return blocks.map((block, at) => {
    const element = elements[at]!;
    const place = element.getBoundingClientRect();
    const height = place.height * unit;
    if (block.kind === "table") return { block, height, rows: once(() => rowsOf(element as HTMLTableElement, block.rows, unit)) };
    const beside = [...element.querySelectorAll(":scope > div [data-flow=left], :scope > div [data-flow=right]")];
    const reach = Math.max(0, ...beside.map((one) => (one.getBoundingClientRect().bottom - place.top) * unit));
    return { block, height, reach, lines: once(() => endingsOf(element, unit)) };
  });
}

/** What stands on one page. */
type Laid = { page: WordPage; body: WordBlock[]; around: WordAround; notes: WordBlock[]; look: Look };

const wordsOf = (line: WordLine) => line.pieces.map((piece) => (piece.kind === "text" ? piece.text : piece.kind === "tab" ? " " : "")).join("");

/** Whether these blocks have a paragraph or a row with one of the names. */
const isAbout = (blocks: WordBlock[], ids: ReadonlySet<string>): boolean =>
  blocks.some((block) => {
    if (block.kind === "line")
      return (
        (block.id !== null && ids.has(block.id)) ||
        holds(
          block.pieces.filter((piece) => piece.kind === "thing"),
          ids,
        )
      );
    return block.rows.some(({ id, cells }) => (id !== null && ids.has(id)) || cells.some(({ blocks }) => isAbout(blocks, ids)));
  });
const holds = (things: WordThing[], ids: ReadonlySet<string>): boolean => things.some(({ blocks, inside }) => isAbout(blocks, ids) || holds(inside, ids));

/** Divides the text, which stands in `box` as `Measure` has drawn it. */
function laidOut(box: HTMLElement, { pages, notes }: WordPaper): Omit<Laid, "look">[] & { known: ((varies: WordVaries) => string | null)[] } {
  const high = (element: Element | undefined, unit: number) => (element?.getBoundingClientRect().height ?? 0) * unit;
  const stretches = pages.map((page, index): Stretch => {
    const article = box.children[index]!;
    const unit = page.width / article.getBoundingClientRect().width;
    const [heads, feet] = ["header", "footer"].map((name) => [...article.querySelectorAll(`:scope > ${name}`)]);
    const room = (at: number) => page.height - high(heads![at] ?? heads![0], unit) - high(feet![at] ?? feet![0], unit);
    const blocks = tallsOf([...article.querySelector(":scope > section")!.children], page.body, unit);
    return { blocks: blocks.map((tall, at) => ({ ...tall, at })), rooms: [room(0), room(1)] };
  });
  const asides = [...box.querySelectorAll(":scope > article > aside")];
  const unit = pages.length > 0 ? pages[0]!.width / box.children[0]!.getBoundingClientRect().width : 1;
  const lines = asides.map((aside) => (aside.children[1] ? (aside.children[1].getBoundingClientRect().top - aside.getBoundingClientRect().top) * unit : 0));
  const sheets = sheetsOf(
    stretches,
    asides.map((aside, at) => high(aside, unit) - lines[at]!),
    lines[0] ?? 0,
  );

  // What goes along with a paragraph is on its page.
  const places = new Map(sheets.flatMap(({ stretch, blocks }, index) => blocks.flatMap(({ at }) => (at === undefined ? [] : [[`${stretch} ${at}`, index] as const]))));
  const begin = sheets.map(({ stretch }) => sheets.findIndex((one) => one.stretch === stretch));
  /** The last heading of each level. */
  const last = new Map<number, string>();
  /** The numbers of the pages with places that others lead to. */
  const numbers = new Map<string, string>();
  let number = 0;
  const known: ((varies: WordVaries) => string | null)[] = [];
  const laid = sheets.map(({ stretch, first, blocks, notes: named }, index) => {
    const page = pages[stretch]!;
    const own = page.loose.filter(({ beside }) => beside !== null && (places.get(`${stretch} ${beside}`) ?? begin[index]) === index);
    const always = page.loose.filter(({ beside }) => beside === null);
    const { header, footer, loose } = first || !page.next ? { ...page, loose: always } : page.next;
    const body = blocks.map(({ block }) => block);
    number = first && page.starts !== null ? page.starts : number + 1;
    const shown = pageNumber(number, page.count);
    const headings = body.flatMap((block): [number, string][] => (block.kind === "line" && block.heading ? [[block.heading, wordsOf(block)]] : []));
    // The first one on the page counts, or else the last one before it.
    const current = new Map([...last, ...headings.slice().reverse()]);
    body.forEach((block) => block.kind === "line" && block.marks?.forEach((mark) => numbers.has(mark) || numbers.set(mark, shown)));
    headings.forEach(([level, words]) => last.set(level, words));
    known.push((varies) => {
      if (varies === "page") return shown;
      if (varies === "pages") return String(sheets.length);
      return ("pageOf" in varies ? numbers.get(varies.pageOf) : current.get(varies.heading)) ?? null;
    });
    return { page, body, around: { header, footer, loose: [...loose, ...own] }, notes: named.flatMap((note) => notes[note] ?? []) };
  });
  return Object.assign(laid, { known });
}

/** All of the text as it stands on paper that never ends. */
function Measure({ file, onDone }: { file: File; onDone: (laid: ReturnType<typeof laidOut>) => void }) {
  const box = useRef<HTMLDivElement>(null);
  const look = { pictures: file.pictures };
  useLayoutEffect(() => onDone(laidOut(box.current!, file)), []);
  return (
    <div className="measure" ref={box} aria-hidden="true">
      {file.pages.map((page, index) => (
        <article key={index} className="leaf" style={{ width: pt(page.width) }}>
          <Head page={page} blocks={page.header} look={look} />
          <Foot page={page} blocks={page.footer} look={look} />
          {page.next && <Head page={page} blocks={page.next.header} look={look} />}
          {page.next && <Foot page={page} blocks={page.next.footer} look={look} />}
          <Text page={page} blocks={page.body} look={look} />
          {index === 0 && file.notes.map((note, at) => <Notes key={at} page={page} blocks={note} look={look} />)}
        </article>
      ))}
    </div>
  );
}

const NONE: ReadonlySet<string> = new Set();

type Props = {
  file: File;
  /** The names of the paragraphs and rows that the user is brought to. It has to stay the same as long as they do. */
  cited?: ReadonlySet<string>;
  /** See `Look`. It has to stay the same as well. */
  trace?: Trace;
};

export function WordView({ file, cited = NONE, trace }: Props) {
  const box = useRef<HTMLDivElement>(null);
  // The pages stay until there are new ones, so nothing jumps while the agent is writing.
  const [done, setDone] = useState<{ file: File; trace: Trace | undefined; laid: ReturnType<typeof laidOut> } | null>(null);
  const laid = done?.laid ?? null;
  const { width, zoom, setZoom, current } = usePages(box, laid);
  const pages = useMemo(
    () =>
      done?.laid.map(
        (one, index): Laid => ({
          ...one,
          look: { pictures: done.file.pictures, marked: cited, known: done.laid.known[index], trace: done.file === file ? trace : done.trace },
        }),
      ) ?? [],
    [done, file, trace, cited],
  );
  const wanted = useMemo(() => pages.findIndex(({ body, around }) => isAbout(body, cited) || holds(around.loose, cited)), [pages, cited]);
  useEffect(() => {
    if (cited.size > 0) box.current!.querySelector(".chosen")?.scrollIntoView({ block: "center" });
  }, [wanted, cited, width > 0]);
  const count = useRef(0);
  const turn = useMemo(() => (count.current += 1), [file]);
  return (
    <div className="paged" ref={box}>
      {done?.file !== file && <Measure key={turn} file={file} onDone={(laid) => setDone({ file, trace, laid })} />}
      {width > 0 &&
        pages.map(({ page, ...rest }, index) => (
          <Sheet key={index} width={page.width} height={page.height} by={width / page.width / PX} open={index === wanted} label={t("Trang {0}", index + 1)}>
            {() => <Leaf page={page} {...rest} fixed />}
          </Sheet>
        ))}
      {laid && (
        <Pager zoom={zoom} onZoom={setZoom}>
          <span>{t("Trang {0}/{1}", Math.min(current, pages.length), pages.length)}</span>
        </Pager>
      )}
    </div>
  );
}
