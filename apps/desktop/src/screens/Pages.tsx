// Pages as Word, Excel and PowerPoint would show them. They are close enough to recognise, not the same.
import { t } from "../i18n";
import { memo, useContext, useEffect, useLayoutEffect, useMemo, useRef, useState, type CSSProperties, type MouseEvent, type ReactNode } from "react";
import { flushSync } from "react-dom";
import type { ShownFront, WordAround, WordBlock, WordCell, WordFrame, WordLine, WordPage, WordPiece, WordSpot, WordTable, WordText, WordThing, WordVaries } from "../api";
import { tableIn, isDrawable } from "../charts";
import { Broken, Drawable, OnPaper } from "../Diagram";
import type { Citation } from "../logic";
import { depthOf, diagramAt } from "../paper";
import { Icon } from "../ui";
import { Finding } from "./Find";

/** A text on a page that the user can say something about, the line it stands in, and where that is in the window. */
export type Pointed = { spot: WordSpot; text: string; line: string | null; at: DOMRect };

/** Texts of a sample that are different in every document. */
type Spots = {
  /** The name for a place without a text. */
  name: (spot: WordSpot) => string;
  chosen: string | null;
  onPoint: (pointed: Pointed) => void;
};
/** What is needed to draw a page, besides what stands on it. */
export type Look = {
  pictures: Record<string, string>;
  spots?: Spots;
  /** The names of paragraphs and rows that the user has been brought to. */
  marked?: ReadonlySet<string>;
  /** What only finished pages know. Without it, the text stays as it is in the file. */
  known?: (varies: WordVaries) => string | null;
  /** For a document of Fuku. Without it, nothing on the page leads anywhere. */
  trace?: Trace;
};
/** The lines of a document, and what is done with them. */
export type Trace = { source: string[]; onCite: (citation: Citation) => void };

export const pt = (length: number) => `${length}pt`;
/** Pixels for a point. */
export const PX = 96 / 72;
/** Where the text goes on behind a tab when nothing is said about it. */
const TAB = 36;

/** Fonts that are as wide as those of Office, for computers without it. */
const LIKE: Record<string, string> = {
  "Times New Roman": '"Liberation Serif", serif',
  Cambria: "Caladea, serif",
  Calibri: "Carlito, sans-serif",
  "Calibri Light": "Carlito, sans-serif",
  Arial: '"Liberation Sans", sans-serif',
  "Courier New": '"Liberation Mono", monospace',
  Consolas: '"Liberation Mono", monospace',
};
const USUAL = "Times New Roman";
export const family = (font: string | null) => `"${(font ?? USUAL).replaceAll('"', "")}", ${LIKE[font ?? USUAL] ?? "sans-serif"}`;

/** How much higher than its letters a line is. */
const LEADING: Record<string, number> = { Calibri: 1.22, "Calibri Light": 1.22, Cambria: 1.17, "Segoe UI": 1.33, Tahoma: 1.21, Verdana: 1.22 };
export const leading = (font: string | null | undefined) => LEADING[font ?? USUAL] ?? 1.15;
const height = (line: WordLine, font: string | null) => {
  if (!line.fixed) return line.leading * leading(font);
  return line.least ? `max(${pt(line.leading)}, ${leading(font)}em)` : pt(line.leading);
};

/** Letters that stand higher or lower are smaller, and do not make their line higher. */
const raised = ({ size, raise }: WordText): CSSProperties =>
  raise ? { fontSize: pt(size * 0.65), position: "relative", top: pt(size * (raise === "super" ? -0.33 : 0.12)), lineHeight: 0 } : { fontSize: pt(size) };

export const ink = (text: WordText): CSSProperties => ({
  ...raised(text),
  fontFamily: family(text.font),
  color: text.color ?? undefined,
  background: text.back ?? undefined,
  fontWeight: text.bold ? 700 : 400,
  fontStyle: text.italic ? "italic" : undefined,
  textDecoration: [text.underline && "underline", text.strike && "line-through"].filter(Boolean).join(" ") || undefined,
  textTransform: text.caps ? "uppercase" : undefined,
  fontVariantCaps: text.smallCaps && !text.caps ? "small-caps" : undefined,
  letterSpacing: text.spread ? pt(text.spread) : undefined,
});

type WordsProps = { text: WordText; line: string | null; look: Look; piece?: number };

/** `piece` is its number in the paragraph. Who divides the paragraph finds it by that. */
function Words({ text, line, look, piece }: WordsProps) {
  const { spot, varies, cite } = text;
  const { spots, trace } = look;
  if (cite && trace) {
    const go = () => trace.onCite(cite);
    return (
      <span
        role="link"
        tabIndex={0}
        className="origin"
        data-piece={piece}
        title={t("Xem nguồn: {0}", cite.path)}
        style={ink(text)}
        onClick={go}
        onKeyDown={(event) => event.key === "Enter" && go()}
      >
        {text.text}
      </span>
    );
  }
  if (!spot || !spots) {
    return (
      <span data-piece={piece} style={ink(text)}>
        {(varies && look.known?.(varies)) ?? text.text}
      </span>
    );
  }
  const state = spot.missing ? "missing" : spot.role ? "known" : "free";
  const point = (event: MouseEvent<HTMLElement>) => spots.onPoint({ spot, text: text.text, line, at: event.currentTarget.getBoundingClientRect() });
  return (
    <button
      type="button"
      className="slot"
      data-state={state}
      data-chosen={spots.chosen === spot.id || undefined}
      title={spots.name(spot)}
      style={ink(text)}
      onClick={point}
    >
      {text.text || `[${spots.name(spot)}]`}
    </button>
  );
}

/** An outline in points as one in pixels, because the web cuts shapes out by nothing else. The size of an arc is followed
 * by three numbers that are no lengths. */
const inPixels = (path: string) =>
  path.replace(/([A-Z])([^A-Z]*)/g, (_, sign: string, rest: string) => {
    const numbers = rest.match(/-?[\d.]+/g) ?? [];
    return sign + numbers.map((number, at) => (sign === "A" && at % 7 > 1 && at % 7 < 5 ? number : Number(number) * PX)).join(" ");
  });

/** The lines of a shape. They are drawn over its edges, so nothing cuts them off. */
function Edge({ thing: { width, height, path, inner, tips, line, thick, dashes } }: { thing: WordThing }) {
  const stroke = { fill: "none", stroke: line!, strokeWidth: thick, strokeDasharray: dashes.join(" ") || undefined };
  return (
    <svg width="1" height="1">
      <g transform={`scale(${PX})`}>
        {path ? <path d={path} {...stroke} /> : <rect width={width} height={height} {...stroke} />}
        {inner && <path d={inner} {...stroke} />}
        {tips && <path d={tips} fill={line!} />}
      </g>
    </svg>
  );
}

const UNSEEN = { chart: ["chart", t("Biểu đồ")], object: ["document", t("Đối tượng nhúng")], picture: ["picture", t("Hình")] } as const;

/** The part of a picture that is seen fills its place. */
function cropped([top, right, bottom, left]: WordThing["crop"]): CSSProperties {
  const [wide, high] = [1 / Math.max(0.01, 1 - left - right), 1 / Math.max(0.01, 1 - top - bottom)];
  const share = (part: number) => `${part * 100}%`;
  return { width: share(wide), height: share(high), left: share(-left * wide), top: share(-top * high) };
}

/** Where the text of a box stands. When it stands on its side, the box is turned around for one of the two directions. */
function boxed({ inset, stands, turned, wide, blocks }: WordThing): CSSProperties {
  const up = turned === "up";
  const sides = up ? [inset[2], inset[3], inset[0], inset[1]] : inset;
  const line = blocks.find((block) => block.kind === "line");
  const side = { center: "center", right: "flex-end" }[line?.align as string] ?? "flex-start";
  return {
    padding: sides.map(pt).join(" "),
    justifyContent: { center: "center", bottom: "flex-end" }[stands as string],
    ...(turned && { writingMode: "vertical-rl" }),
    ...(up && { transform: "rotate(180deg)" }),
    ...(wide && { alignItems: side, whiteSpace: "pre" }),
  };
}

type ThingProps = { thing: WordThing; look: Look; piece?: number };

export function Thing({ thing, look, piece }: ThingProps) {
  const { flow, width, height, x, y, turn, flip, path, art, unseen } = thing;
  const picture = thing.picture ? look.pictures[thing.picture] : undefined;
  const missing = unseen ?? (thing.picture && !picture ? ({ kind: "picture", name: "" } as const) : null);
  const place: Record<WordThing["flow"], CSSProperties> = {
    inline: { display: "inline-block", verticalAlign: "bottom" },
    over: { position: "absolute", left: pt(x), top: pt(y) },
    block: { display: "block", margin: `${pt(Math.max(y, 0))} 0 0 ${pt(x)}` },
    left: { float: "left", marginRight: pt(6) },
    right: { float: "right", marginLeft: pt(6) },
  };
  const own: CSSProperties = { width: pt(width), height: pt(height), transform: turn ? `rotate(${turn}deg)` : undefined, zIndex: thing.behind ? -1 : undefined };
  return (
    <span className="thing" data-piece={piece} data-flow={flow} style={{ ...own, ...place[flow] }}>
      {(thing.fill || thing.line || picture) && (
        <span className="shape" style={{ transform: flip.some(Boolean) ? `scale(${flip.map((on) => (on ? -1 : 1)).join()})` : undefined }}>
          {(thing.fill || picture) && (
            <span className="filled" style={{ background: thing.fill ?? undefined, clipPath: path ? `path("${inPixels(path)}")` : undefined }}>
              {picture && <img src={picture} alt={thing.words ?? ""} draggable={false} style={cropped(thing.crop)} />}
            </span>
          )}
          {thing.line && <Edge thing={thing} />}
        </span>
      )}
      {art && (
        <svg className="art" viewBox={`0 0 ${width} ${height}`} preserveAspectRatio="none">
          <text
            x="0"
            y={height * 0.8}
            textLength={width}
            lengthAdjust="spacingAndGlyphs"
            fontSize={height}
            fill={art.color}
            opacity={art.opacity}
            fontFamily={family(null)}
          >
            {art.text}
          </text>
        </svg>
      )}
      {missing && (
        <span className="unseen">
          <Icon name={UNSEEN[missing.kind][0]} />
          {missing.name || UNSEEN[missing.kind][1]}
        </span>
      )}
      {thing.blocks.length > 0 && (
        <span className="boxed" data-wide={thing.wide || undefined} style={boxed(thing)}>
          <Blocks blocks={thing.blocks} look={look} />
        </span>
      )}
      {thing.inside.map((one, index) => (
        <Thing key={index} thing={one} look={look} />
      ))}
    </span>
  );
}

/** What stands between two tabs, how the text gets there, and the number of its first piece. */
type Stretch = { pieces: WordPiece[]; tab: Extract<WordPiece, { kind: "tab" }> | null; from: number };

function stretches(pieces: WordPiece[]): Stretch[] {
  const all: Stretch[] = [{ pieces: [], tab: null, from: 0 }];
  pieces.forEach((piece, at) => {
    if (piece.kind === "tab") all.push({ pieces: [], tab: piece, from: at + 1 });
    else all.at(-1)!.pieces.push(piece);
  });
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
  const source = look.trace?.source;
  const depth = source ? depthOf(source, line.lines) : null;
  const Tag = depth ? (`h${depth}` as "h1") : "div";
  const diagram = source ? diagramAt(source, line.lines) : null;
  const drawn = line.pieces.some((piece) => piece.kind === "thing");
  const parts = stretches(line.pieces);
  const shown = ({ pieces, from }: Stretch) =>
    pieces.map((piece, index) => {
      if (piece.kind === "text") return <Words key={index} text={piece} line={line.id} look={look} piece={from + index} />;
      if (piece.kind !== "thing") return null;
      const thing = <Thing key={index} thing={piece} look={look} piece={from + index} />;
      return diagram ? (
        <OnPaper key={index} {...diagram} lines={line.lines!}>
          {thing}
        </OnPaper>
      ) : (
        thing
      );
    });
  const dotted = parts.some(({ tab }) => tab?.leader);
  const ends = dotted ? null : spread(parts, line.left);
  const words = line.pieces.find((piece) => piece.kind === "text");
  const font = words ? words.font : line.font;
  const start = line.left + line.first;
  const stretch = (part: Stretch, index: number): ReactNode => {
    const { tab } = part;
    const next = parts[index + 1]?.tab;
    if (dotted) return [tab && <i key={`d${index}`} className="dots" />, <span key={index}>{shown(part)}</span>];
    if (ends) {
      return (
        <span key={index} data-align={tab?.align} style={{ flexGrow: ends.shares[index] }}>
          {shown(part)}
        </span>
      );
    }
    const from = tab ? (tab.stop ?? 0) : start;
    const room = next?.align === "left" && next.stop !== null ? next.stop - from : null;
    return (
      <span key={index} style={room ? { display: "inline-block", minWidth: pt(room) } : undefined}>
        {tab && tab.stop === null && "\t"}
        {shown(part)}
      </span>
    );
  };
  const [above, below] = line.joined;
  const [top, right, bottom, left] = line.rules;
  // Between paragraphs in one box, the space belongs to the box.
  const inner: CSSProperties = {
    marginInlineStart: pt(line.left),
    marginInlineEnd: pt(line.right),
    paddingBlockStart: above ? pt(line.before) : undefined,
    paddingBlockEnd: below ? pt(line.after) : undefined,
    textIndent: pt(line.first),
    textAlign: line.align,
    textAlignLast: line.goesOn && line.align === "justify" ? "justify" : undefined,
    lineHeight: height(line, font),
    background: line.fill ?? undefined,
    borderBlockStart: above ? undefined : (top ?? undefined),
    borderInlineEnd: right ?? undefined,
    borderBlockEnd: below ? undefined : (bottom ?? undefined),
    borderInlineStart: left ?? undefined,
    fontSize: pt(words && !words.raise ? words.size : line.size),
    fontFamily: family(font),
    tabSize: pt(TAB),
    ...(dotted && { display: "flex", textIndent: 0 }),
    ...(ends && { width: ends.width, textIndent: 0 }),
  };
  const outer = { paddingBlockStart: above ? undefined : pt(line.before), paddingBlockEnd: below ? undefined : pt(line.after) };
  return (
    // A diagram has its lines itself.
    <Tag className={line.id && look.marked?.has(line.id) ? "line chosen" : "line"} data-lines={(source && !(diagram && drawn) && line.lines) || undefined} style={outer}>
      {diagram && !drawn && <Broken {...diagram} />}
      <div className={ends ? "spread" : undefined} data-whole={dotted || ends ? true : undefined} style={inner}>
        {line.label && (
          <span className="label" style={{ ...ink(line.label), minWidth: line.first < 0 ? pt(-line.first) : undefined }}>
            {line.label.text}{" "}
          </span>
        )}
        {parts.map(stretch)}
        {ends && ends.shares.length > parts.length && <span style={{ flexGrow: ends.shares.at(-1) }} />}
        {line.pieces.length === 0 && !line.label && <br />}
      </div>
    </Tag>
  );
}

function Cell({ cell, height, look }: { cell: WordCell; height: number; look: Look }) {
  const [top, right, bottom, left] = cell.lines.map((line) => line ?? "0");
  const style: CSSProperties = {
    borderTop: top,
    borderRight: right,
    borderBottom: bottom,
    borderLeft: left,
    background: cell.fill ?? undefined,
    verticalAlign: cell.align,
    padding: [cell.room[0], cell.padding[1], cell.room[1], cell.padding[0]].map(pt).join(" "),
  };
  const blocks = <Blocks blocks={cell.blocks} look={look} />;
  return (
    <td colSpan={cell.columns} rowSpan={cell.rows} style={style}>
      {cell.turned ? (
        <div style={{ writingMode: "vertical-rl", maxHeight: pt(height || 120), transform: cell.turned === "up" ? "rotate(180deg)" : undefined }}>{blocks}</div>
      ) : (
        blocks
      )}
    </td>
  );
}

function Table({ table, look }: { table: WordTable; look: Look }) {
  const { widths, align, indent, rows } = table;
  const width = widths.reduce((sum, one) => sum + one, 0);
  const side = align === "left" ? { marginLeft: pt(indent) } : { marginLeft: "auto", marginRight: align === "center" ? "auto" : 0 };
  const source = look.trace?.source;
  const { onTable } = useContext(Drawable);
  const { lines } = table;
  const able = useMemo(() => Boolean(source && onTable && lines) && isDrawable(tableIn(source!.join("\n"), ...lines!)), [source, Boolean(onTable), lines]);
  const shown = (
    <table style={{ width: width ? pt(width) : "100%", ...side }}>
      <colgroup>
        {widths.map((one, index) => (
          <col key={index} style={{ width: pt(one) }} />
        ))}
      </colgroup>
      <tbody>
        {rows.map((row, index) => (
          <tr
            key={index}
            data-lines={(source && row.lines) || undefined}
            className={row.id && look.marked?.has(row.id) ? "chosen" : undefined}
            style={{ height: pt(row.height) }}
          >
            {row.cells.map((cell, at) => (
              <Cell key={at} cell={cell} height={row.height} look={look} />
            ))}
          </tr>
        ))}
      </tbody>
    </table>
  );
  if (!able) return shown;
  return (
    <div className="tabled">
      <div className="over">
        <button title={t("Vẽ biểu đồ từ bảng này, không cần AI")} onClick={() => onTable!(lines!)}>
          <Icon name="chart" /> <span>{t("Vẽ biểu đồ")}</span>
        </button>
      </div>
      {shown}
    </div>
  );
}

/** Each block becomes one element. */
export function Blocks({ blocks, look }: { blocks: WordBlock[]; look: Look }) {
  return blocks.map((block, index) => (block.kind === "line" ? <Line key={index} line={block} look={look} /> : <Table key={index} table={block} look={look} />));
}

const around = ({ sides, lines }: WordFrame): CSSProperties => ({
  inset: sides.map(pt).join(" "),
  borderTop: lines[0] ?? undefined,
  borderRight: lines[1] ?? undefined,
  borderBottom: lines[2] ?? undefined,
  borderLeft: lines[3] ?? undefined,
});

type Mark = { text: string; size: [number, number] };

/** Words that go across a page, as large as Word draws them. */
function Behind({ page, text, size: [width, height] }: { page: WordPage } & Mark) {
  const [x, y] = [page.width / 2, page.height / 2];
  return (
    <svg className="behind" viewBox={`0 0 ${page.width} ${page.height}`} style={{ width: pt(page.width), height: pt(page.height) }}>
      <text x={x} y={y} textLength={width} lengthAdjust="spacingAndGlyphs" fontSize={height} transform={`rotate(-45 ${x} ${y})`} fontFamily={family(null)}>
        {text}
      </text>
    </svg>
  );
}

const sidesOf = ({ margins: [, right, , left] }: WordPage): CSSProperties => ({ paddingLeft: pt(left), paddingRight: pt(right) });

/** What stands above the text. It pushes the text down when it is higher than the margin. */
export function Head({ page, blocks, look }: { page: WordPage; blocks: WordBlock[]; look: Look }) {
  return (
    <header style={{ ...sidesOf(page), minHeight: pt(page.margins[0]), paddingTop: pt(page.edges[0]) }}>
      <Blocks blocks={blocks} look={look} />
    </header>
  );
}

export function Foot({ page, blocks, look }: { page: WordPage; blocks: WordBlock[]; look: Look }) {
  return (
    <footer style={{ ...sidesOf(page), minHeight: pt(page.margins[2]), paddingBottom: pt(page.edges[1]) }}>
      <Blocks blocks={blocks} look={look} />
    </footer>
  );
}

/** The text of a page, or all text that begins on it. */
export function Text({ page, blocks, look }: { page: WordPage; blocks: WordBlock[]; look: Look }) {
  const stands = { center: "center", bottom: "flex-end" }[page.stands as string];
  return (
    <section style={{ ...sidesOf(page), ...(stands && { display: "flex", flexDirection: "column", justifyContent: stands }) }}>
      <Blocks blocks={blocks} look={look} />
    </section>
  );
}

/** Notes stand below a short line. */
export function Notes({ page, blocks, look }: { page: WordPage; blocks: WordBlock[]; look: Look }) {
  return (
    <aside style={sidesOf(page)}>
      <hr />
      <Blocks blocks={blocks} look={look} />
    </aside>
  );
}

type LeafProps = {
  page: WordPage;
  /** What stands on this page, if not all of it is what the file says about the page. */
  body?: WordBlock[];
  around?: WordAround;
  notes?: WordBlock[];
  /** Whether it is as high as on paper, whatever stands on it. */
  fixed?: boolean;
  /** Whether it is cut where it ends, since only a part of the text is shown. */
  last?: boolean;
  behind?: Mark | null;
  look: Look;
};

/** A page with its header and its footer. */
export const Leaf = memo(function Leaf({ page, body = page.body, around: edges = page, notes = [], fixed = false, last = false, behind, look }: LeafProps) {
  const style: CSSProperties = { width: pt(page.width), background: page.fill ?? undefined, [fixed || last ? "height" : "minHeight"]: pt(page.height) };
  return (
    <article className="leaf" data-last={last || undefined} data-fixed={fixed || undefined} style={style}>
      {page.frame && <span className="frame" style={around(page.frame)} />}
      {behind && <Behind page={page} {...behind} />}
      <Head page={page} blocks={edges.header} look={look} />
      <Text page={page} blocks={body} look={look} />
      {notes.length > 0 && <Notes page={page} blocks={notes} look={look} />}
      <Foot page={page} blocks={edges.footer} look={look} />
      {edges.loose.map((thing, index) => (
        <Thing key={index} thing={thing} look={look} />
      ))}
    </article>
  );
});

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

/** What scrolls around pages. */
export const SCROLLER = ".body, .sight";

/** Whether something is close to what can be seen. */
export function useNear(box: { current: HTMLElement | null }): boolean {
  const [near, setNear] = useState(false);
  useEffect(() => {
    const observer = new IntersectionObserver(([entry]) => setNear(entry!.isIntersecting), { root: box.current!.closest(SCROLLER), rootMargin: "800px 0px" });
    observer.observe(box.current!);
    return () => observer.disconnect();
  }, []);
  return near;
}

/** `by` is how many times as large as on paper it is, and `open` whether it is drawn at any rate. */
type SheetProps = { width: number; height: number; by: number; open?: boolean; label?: string; children: () => ReactNode };

/** One of many pages. It is only drawn when it comes near, or when the user looks for something. */
export function Sheet({ width, height, by, open = false, label, children }: SheetProps) {
  const box = useRef<HTMLDivElement>(null);
  const near = useNear(box);
  const finding = useContext(Finding);
  // The page that the user is brought to only gets near a moment after it was found.
  const [found, setFound] = useState(false);
  useEffect(() => {
    if (finding) return setFound(true);
    const wait = setTimeout(() => setFound(false), 1000);
    return () => clearTimeout(wait);
  }, [finding]);
  const drawn = finding || found || near || open;
  return (
    <div ref={box} className="page-sheet" aria-label={label} style={{ width: pt(width * by), height: pt(height * by) }}>
      {/* Shapes may lie half beside the page. */}
      {drawn && (
        <div
          style={{ width: pt(width), height: pt(height), overflow: "hidden", transform: `scale(${by})`, transformOrigin: "0 0", ...({ "--by": by } as CSSProperties) }}
        >
          {children()}
        </div>
      )}
    </div>
  );
}

/** Two pages stand beside each other where there is room. */
const PAIR = 560;

/** The first pages of a sample. The user can say what its texts are. */
export function Pages({ pages, behind, pictures, ...spots }: Spots & Pick<ShownFront, "pages" | "behind" | "pictures">) {
  const box = useRef<HTMLDivElement>(null);
  const [room, setRoom] = useState(0);
  useLayoutEffect(() => {
    const measure = new ResizeObserver(([entry]) => setRoom(entry!.contentRect.width));
    measure.observe(box.current!);
    return () => measure.disconnect();
  }, []);
  const widest = Math.max(...pages.map(({ width }) => width), 1) * PX;
  const beside = room > PAIR ? 2 : 1;
  const by = (room - 14 * (beside - 1)) / beside / widest;
  return (
    <div className="leaves" ref={box}>
      {room > 0 &&
        pages.map((page, index) => {
          const size = behind?.sizes[index];
          return (
            <Smaller key={index} by={by} width={page.width}>
              <Leaf page={page} last={index === pages.length - 1} behind={behind && size ? { text: behind.text, size } : null} look={{ pictures, spots }} />
            </Smaller>
          );
        })}
    </div>
  );
}
