// The first pages of a Word file as Word would show them. They are close enough to recognise, not the same.
import { useLayoutEffect, useRef, useState, type CSSProperties, type MouseEvent, type ReactNode } from "react";
import { flushSync } from "react-dom";
import type { ShownFront, WordBlock, WordCell, WordFrame, WordLine, WordPage, WordPiece, WordSpot, WordTable, WordText, WordThing } from "../api";

/** A text on a page that the user can say something about, the line it stands in, and where that is in the window. */
export type Pointed = { spot: WordSpot; text: string; line: string | null; at: DOMRect };

type Look = {
  pictures: Record<string, string>;
  /** The name for a place without a text. */
  name: (spot: WordSpot) => string;
  chosen: string | null;
  onPoint: (pointed: Pointed) => void;
};

const pt = (length: number) => `${length}pt`;
/** Where the text goes on behind a tab when nothing is said about it. */
const TAB = 36;

/** Fonts that are as wide as those of Office, for computers without it. */
const LIKE: Record<string, string> = {
  "Times New Roman": '"Liberation Serif", serif',
  Cambria: "Caladea, serif",
  Calibri: "Carlito, sans-serif",
  Arial: '"Liberation Sans", sans-serif',
  "Courier New": '"Liberation Mono", monospace',
  Consolas: '"Liberation Mono", monospace',
};
const USUAL = "Times New Roman";
const family = (font: string | null) => `"${(font ?? USUAL).replaceAll('"', "")}", ${LIKE[font ?? USUAL] ?? "sans-serif"}`;

/** How much higher than its letters a line is. */
const LEADING: Record<string, number> = { Calibri: 1.22, Cambria: 1.17, "Segoe UI": 1.33, Tahoma: 1.21, Verdana: 1.22 };
const leading = (font: string | null | undefined) => LEADING[font ?? USUAL] ?? 1.15;
const height = (line: WordLine, font: string | null) => {
  if (!line.fixed) return line.leading * leading(font);
  return line.least ? `max(${pt(line.leading)}, ${leading(font)}em)` : pt(line.leading);
};

const ink = (text: WordText): CSSProperties => ({
  fontSize: pt(text.size),
  fontFamily: family(text.font),
  color: text.color ?? undefined,
  background: text.back ?? undefined,
  fontWeight: text.bold ? 700 : 400,
  fontStyle: text.italic ? "italic" : undefined,
  textDecoration: [text.underline && "underline", text.strike && "line-through"].filter(Boolean).join(" ") || undefined,
  textTransform: text.caps ? "uppercase" : undefined,
  fontVariantCaps: text.smallCaps && !text.caps ? "small-caps" : undefined,
});

function Words({ text, line, look }: { text: WordText; line: string | null; look: Look }) {
  const { spot } = text;
  if (!spot) return <span style={ink(text)}>{text.text}</span>;
  const state = spot.missing ? "missing" : spot.role ? "known" : "free";
  const point = (event: MouseEvent<HTMLElement>) => look.onPoint({ spot, text: text.text, line, at: event.currentTarget.getBoundingClientRect() });
  return (
    <button
      type="button"
      className="slot"
      data-state={state}
      data-chosen={look.chosen === spot.id || undefined}
      title={look.name(spot)}
      style={ink(text)}
      onClick={point}
    >
      {text.text || `[${look.name(spot)}]`}
    </button>
  );
}

function Thing({ thing, look }: { thing: WordThing; look: Look }) {
  const { flow, width, height, x, y } = thing;
  const own: CSSProperties = {
    width: pt(width),
    height: pt(height),
    background: thing.fill ?? undefined,
    border: thing.line ? `0.75pt solid ${thing.line}` : undefined,
  };
  const place: Record<WordThing["flow"], CSSProperties> = {
    inline: { display: "inline-block", verticalAlign: "bottom" },
    over: { position: "absolute", left: pt(x), top: pt(y) },
    block: { display: "block", margin: `${pt(Math.max(y, 0))} 0 0 ${pt(x)}` },
    left: { float: "left", marginRight: pt(6) },
    right: { float: "right", marginLeft: pt(6) },
  };
  return (
    <span className="thing" style={{ ...own, ...place[flow] }}>
      {thing.picture && look.pictures[thing.picture] && <img src={look.pictures[thing.picture]} alt="" />}
      {thing.blocks.length > 0 && (
        <span className="boxed" style={{ padding: `${pt(thing.inset[1])} ${pt(thing.inset[0])}` }}>
          <Blocks blocks={thing.blocks} look={look} />
        </span>
      )}
      {thing.inside.map((one, index) => (
        <Thing key={index} thing={one} look={look} />
      ))}
    </span>
  );
}

/** What stands between two tabs, and how the text gets there. */
type Stretch = { pieces: WordPiece[]; tab: Extract<WordPiece, { kind: "tab" }> | null };

function stretches(pieces: WordPiece[]): Stretch[] {
  const all: Stretch[] = [{ pieces: [], tab: null }];
  for (const piece of pieces) {
    if (piece.kind === "tab") all.push({ pieces: [], tab: piece });
    else all.at(-1)!.pieces.push(piece);
  }
  return all;
}

/** Headers have a text in the middle and one at the end of the line. Tells how wide such a line is, and how the texts
 * share the room between them: a long one pushes the others on, as in Word. */
function spread(parts: Stretch[], left: number): { width: string; shares: number[] } | null {
  const tabs = parts.slice(1).map(({ tab }) => tab!);
  const kinds = tabs.map(({ align }) => align).join(" ");
  const [first, last] = [tabs[0]?.stop ?? null, tabs.at(-1)?.stop ?? null];
  const width = (stop: number | null, times = 1) => (stop === null ? "100%" : pt((stop - left) * times));
  if (kinds === "right") return { width: width(last), shares: [1, 0] };
  if (kinds === "center") return { width: width(first, 2), shares: [1, 0, 1] };
  if (kinds !== "center right") return null;
  const middle = first === null || last === null ? 0.5 : (first - left) / (last - left);
  return { width: width(last), shares: [middle, 0, 1 - middle] };
}

function Line({ line, look }: { line: WordLine; look: Look }) {
  const parts = stretches(line.pieces);
  const shown = (pieces: WordPiece[]) =>
    pieces.map((piece, index) => {
      if (piece.kind === "text") return <Words key={index} text={piece} line={line.id} look={look} />;
      return piece.kind === "thing" && <Thing key={index} thing={piece} look={look} />;
    });
  const dotted = parts.some(({ tab }) => tab?.leader);
  const ends = dotted ? null : spread(parts, line.left);
  const words = line.pieces.find((piece) => piece.kind === "text");
  const font = words ? words.font : line.font;
  const start = line.left + line.first;
  const stretch = ({ pieces, tab }: Stretch, index: number): ReactNode => {
    const next = parts[index + 1]?.tab;
    if (dotted) return [tab && <i key={`d${index}`} className="dots" />, <span key={index}>{shown(pieces)}</span>];
    if (ends) {
      return (
        <span key={index} data-align={tab?.align} style={{ flexGrow: ends.shares[index] }}>
          {shown(pieces)}
        </span>
      );
    }
    const from = tab ? (tab.stop ?? 0) : start;
    const room = next?.align === "left" && next.stop !== null ? next.stop - from : null;
    return (
      <span key={index} style={room ? { display: "inline-block", minWidth: pt(room) } : undefined}>
        {tab && tab.stop === null && "\t"}
        {shown(pieces)}
      </span>
    );
  };
  const inner: CSSProperties = {
    marginLeft: pt(line.left),
    marginRight: pt(line.right),
    textIndent: pt(line.first),
    textAlign: line.align,
    lineHeight: height(line, font),
    background: line.fill ?? undefined,
    borderTop: line.rules[0] ?? undefined,
    borderBottom: line.rules[1] ?? undefined,
    fontSize: pt(line.size),
    fontFamily: family(font),
    tabSize: pt(TAB),
    ...(dotted && { display: "flex", textIndent: 0 }),
    ...(ends && { width: ends.width, textIndent: 0 }),
  };
  return (
    <div className="line" style={{ paddingTop: pt(line.before), paddingBottom: pt(line.after) }}>
      <div className={ends ? "spread" : undefined} style={inner}>
        {line.label && (
          <span className="label" style={{ ...ink(line.label), minWidth: line.first < 0 ? pt(-line.first) : undefined }}>
            {line.label.text}{" "}
          </span>
        )}
        {parts.map(stretch)}
        {ends && ends.shares.length > parts.length && <span style={{ flexGrow: ends.shares.at(-1) }} />}
        {line.pieces.length === 0 && !line.label && <br />}
      </div>
    </div>
  );
}

function Cell({ cell, look }: { cell: WordCell; look: Look }) {
  const [top, right, bottom, left] = cell.lines.map((line) => line ?? "0");
  const style: CSSProperties = {
    borderTop: top,
    borderRight: right,
    borderBottom: bottom,
    borderLeft: left,
    background: cell.fill ?? undefined,
    verticalAlign: cell.align,
    padding: `0 ${pt(cell.padding[1])} 0 ${pt(cell.padding[0])}`,
  };
  return (
    <td colSpan={cell.columns} rowSpan={cell.rows} style={style}>
      <Blocks blocks={cell.blocks} look={look} />
    </td>
  );
}

function Table({ table, look }: { table: WordTable; look: Look }) {
  const { widths, align, indent, rows } = table;
  const width = widths.reduce((sum, one) => sum + one, 0);
  const side = align === "left" ? { marginLeft: pt(indent) } : { marginLeft: "auto", marginRight: align === "center" ? "auto" : 0 };
  return (
    <table style={{ width: width ? pt(width) : "100%", ...side }}>
      <colgroup>
        {widths.map((one, index) => (
          <col key={index} style={{ width: pt(one) }} />
        ))}
      </colgroup>
      <tbody>
        {rows.map((row, index) => (
          <tr key={index} style={{ height: pt(row.height) }}>
            {row.cells.map((cell, at) => (
              <Cell key={at} cell={cell} look={look} />
            ))}
          </tr>
        ))}
      </tbody>
    </table>
  );
}

function Blocks({ blocks, look }: { blocks: WordBlock[]; look: Look }) {
  return blocks.map((block, index) => (block.kind === "line" ? <Line key={index} line={block} look={look} /> : <Table key={index} table={block} look={look} />));
}

const around = ({ sides, lines }: WordFrame): CSSProperties => ({
  inset: sides.map(pt).join(" "),
  borderTop: lines[0] ?? undefined,
  borderRight: lines[1] ?? undefined,
  borderBottom: lines[2] ?? undefined,
  borderLeft: lines[3] ?? undefined,
});

/** Words that go across a page, as large as Word draws them. */
function Behind({ page, text, size: [width, height] }: { page: WordPage; text: string; size: [number, number] }) {
  const [x, y] = [page.width / 2, page.height / 2];
  return (
    <svg className="behind" viewBox={`0 0 ${page.width} ${page.height}`} style={{ width: pt(page.width), height: pt(page.height) }}>
      <text x={x} y={y} textLength={width} lengthAdjust="spacingAndGlyphs" fontSize={height} transform={`rotate(-45 ${x} ${y})`} fontFamily={family(null)}>
        {text}
      </text>
    </svg>
  );
}

type LeafProps = { page: WordPage; last: boolean; behind: { text: string; size: [number, number] } | null; look: Look };

/** A page with its header and its footer. The last one is cut where it ends, since only a part of the text is shown. */
function Leaf({ page, last, behind, look }: LeafProps) {
  const [top, right, bottom, left] = page.margins;
  const sides = { paddingLeft: pt(left), paddingRight: pt(right) };
  return (
    <article className="leaf" data-last={last || undefined} style={{ width: pt(page.width), [last ? "height" : "minHeight"]: pt(page.height) }}>
      {page.frame && <span className="frame" style={around(page.frame)} />}
      {behind && <Behind page={page} {...behind} />}
      <header style={{ ...sides, minHeight: pt(top), paddingTop: pt(page.edges[0]) }}>
        <Blocks blocks={page.header} look={look} />
      </header>
      <section style={sides}>
        <Blocks blocks={page.body} look={look} />
      </section>
      <footer style={{ ...sides, minHeight: pt(bottom), paddingBottom: pt(page.edges[1]) }}>
        <Blocks blocks={page.footer} look={look} />
      </footer>
      {page.loose.map((thing, index) => (
        <Thing key={index} thing={thing} look={look} />
      ))}
    </article>
  );
}

/** Makes a page smaller. With `zoom`, browsers keep small letters at 6 px, and lines break where they do not in Word. */
function Smaller({ by, width, children }: { by: number; width: number; children: ReactNode }) {
  const whole = useRef<HTMLDivElement>(null);
  const [height, setHeight] = useState(0);
  // Before anything is drawn. Otherwise the pages lie on top of each other for a moment.
  useLayoutEffect(() => {
    const measure = () => setHeight(whole.current!.offsetHeight);
    measure();
    const changes = new ResizeObserver(() => flushSync(measure));
    changes.observe(whole.current!);
    return () => changes.disconnect();
  }, []);
  // Lines have to stay visible, however small the page is.
  const size = { width: pt(width * by), height: height * by, "--hair": `${1 / by}px` };
  return (
    <div style={size as CSSProperties}>
      <div ref={whole} style={{ width: pt(width), transform: `scale(${by})`, transformOrigin: "0 0" }}>
        {children}
      </div>
    </div>
  );
}

/** Two pages stand beside each other where there is room. */
const PAIR = 560;

export function Pages({ pages, behind, ...look }: Look & Pick<ShownFront, "pages" | "behind">) {
  const box = useRef<HTMLDivElement>(null);
  const [room, setRoom] = useState(0);
  useLayoutEffect(() => {
    const measure = new ResizeObserver(([entry]) => setRoom(entry!.contentRect.width));
    measure.observe(box.current!);
    return () => measure.disconnect();
  }, []);
  const widest = Math.max(...pages.map(({ width }) => width), 1) * (96 / 72);
  const beside = room > PAIR ? 2 : 1;
  const by = (room - 14 * (beside - 1)) / beside / widest;
  return (
    <div className="leaves" ref={box}>
      {room > 0 &&
        pages.map((page, index) => {
          const size = behind?.sizes[index];
          return (
            <Smaller key={index} by={by} width={page.width}>
              <Leaf page={page} last={index === pages.length - 1} behind={behind && size ? { text: behind.text, size } : null} look={look} />
            </Smaller>
          );
        })}
    </div>
  );
}
