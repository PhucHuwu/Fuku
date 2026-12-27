// The sheets of an Excel file as Excel would show them. Only the cells in sight are drawn, since there can be very many.
import { t } from "../i18n";
import { memo, useContext, useEffect, useLayoutEffect, useMemo, useRef, useState, type CSSProperties, type ReactNode } from "react";
import type { BookSheet, CellLook, Sight } from "../api";
import { ASIDE, columnName, filling, itemsIn, planOf, STEP, type Area, type Item, type Plan, type Ruler } from "../sheet";
import { Icon, SheetTabs } from "../ui";
import { Finding } from "./Find";
import { Zoom } from "./Pager";
import { family, ink, leading, PX, Thing } from "./Pages";

type File = Extract<Sight, { kind: "book" }>;
/** The sheet and the rows that the user is brought to. */
export type CitedRows = { sheet: string | null; rows: [first: number, last: number] | null };

/** Room for the numbers of the rows and the names of the columns, in pixels. */
const HEAD = [46, 23] as const;
/** How much is drawn around what is in sight, in points. */
const AROUND = [250, 450] as const;
/** So many cells can be searched at once. */
const MOST = 20_000;
const FONT = "Calibri";

const ruler: Ruler = (() => {
  const known = new Map<string, Map<string, number>>();
  let paper: CanvasRenderingContext2D | null = null;
  return (text, { font, size, bold, italic }) => {
    const name = `${italic ? "italic " : ""}${bold ? 700 : 400} ${size}px ${family(font ?? FONT)}`;
    if (!known.has(name)) known.set(name, new Map());
    const widths = known.get(name)!;
    let width = widths.get(text);
    if (width === undefined) {
      paper ??= document.createElement("canvas").getContext("2d")!;
      paper.font = name;
      width = paper.measureText(text).width;
      // The same words come again and again.
      if (text.length < 24) widths.set(text, width);
    }
    return width;
  };
})();

/** How the text of cells looks. `unit` is how many pixels a point has. */
function styleOf(look: CellLook, unit: number): CSSProperties {
  const [side, step] = [ASIDE * unit, look.indent * STEP * unit];
  return {
    fontFamily: family(look.font ?? FONT),
    fontSize: look.size * unit,
    lineHeight: leading(look.font ?? FONT),
    fontWeight: look.bold ? 700 : 400,
    fontStyle: look.italic ? "italic" : undefined,
    textDecoration: [look.underline && "underline", look.strike && "line-through"].filter(Boolean).join(" ") || undefined,
    color: look.color ?? undefined,
    alignItems: { top: "flex-start", middle: "center", bottom: "flex-end" }[look.stands],
    textAlign: look.align === "fill" ? "left" : look.align,
    whiteSpace: look.wraps ? "pre-wrap" : "pre",
    padding: `0 ${look.align === "right" ? side + step : side}px 0 ${look.align === "right" ? side : side + step}px`,
  };
}

/** Text that is turned around stands in the middle of its cell. */
const turned = (turn: number): CSSProperties | undefined => {
  if (turn === 255) return { flex: "none", margin: "auto", writingMode: "vertical-rl", textOrientation: "upright" };
  return turn ? { position: "absolute", left: "50%", top: "50%", whiteSpace: "pre", transform: `translate(-50%, -50%) rotate(${-turn}deg)` } : undefined;
};

type CellProps = { item: Item; look: CellLook; style: CSSProperties; zoom: number; note: string | undefined };

function Cell({ item, look, style, zoom, note }: CellProps) {
  const { cell, lines, over, marks } = item;
  const [, , text, parts] = cell;
  const unit = PX * zoom;
  // The lines of the grid are the last pixels of cells. Cells with lines of their own have them there, and at the end of the cells before.
  const place = { left: item.left * unit - 1, top: item.top * unit - 1, width: (item.right - item.left) * unit + 1, height: (item.bottom - item.top) * unit + 1 };
  const around = { borderTop: lines[0] ?? undefined, borderRight: lines[1] ?? undefined, borderBottom: lines[2] ?? undefined, borderLeft: lines[3] ?? undefined };
  const shown = () => {
    if (text === null) return <i title={t("Công thức, Excel tự tính khi mở file")}>fx</i>;
    if (!parts || marks) return marks ?? text;
    return parts.map((part, index) => (
      <span key={index} style={ink({ ...part, size: part.size * zoom })}>
        {part.text}
      </span>
    ));
  };
  const corner = note !== undefined && <u title={note} />;
  if (!over) {
    return (
      <div className="cell" style={{ ...place, ...around, ...style }} title={marks ? text! : undefined}>
        {text !== "" && <span style={turned(look.turn)}>{shown()}</span>}
        {corner}
      </div>
    );
  }
  return (
    <>
      {(lines.some(Boolean) || corner) && (
        <div className="cell" style={{ ...place, ...around }}>
          {corner}
        </div>
      )}
      <div className="cell" style={{ ...place, left: over.left * unit, width: (over.right - over.left) * unit, ...style, padding: 0 }}>
        <span style={{ flex: "none", marginLeft: (over.from - over.left) * unit, padding: style.padding }}>{shown()}</span>
      </div>
    </>
  );
}

type PartProps = {
  plan: Plan;
  pictures: Record<string, string>;
  zoom: number;
  /** What is drawn, in points. */
  area: Area;
  styles: CSSProperties[];
  notes: Map<string, string>;
  /** Whether columns or rows of this part stay in their places. Then others hold what goes on beyond it, too. */
  isOwn: (item: { column: number; row: number }) => boolean;
  chosen: [first: number, last: number] | null;
};

/** The cells in a part of the sheet, and what lies on them. */
const Part = memo(function Part({ plan, pictures, zoom, area, styles, notes, isOwn, chosen }: PartProps) {
  const { columns, rows, sheet, looks } = plan;
  const unit = PX * zoom;
  const items = useMemo(() => itemsIn(plan, area), [plan, area]);
  const ends = (axis: typeof columns, from: number, to: number) => {
    const places: number[] = [];
    for (let at = axis.at(from); at <= axis.count && axis.start(at) < to; at += 1) if (axis.start(at + 1) > axis.start(at)) places.push(axis.start(at + 1));
    return places;
  };
  const [width, height] = [area.right - area.left, area.bottom - area.top];
  if (width <= 0 || height <= 0) return null;
  const look = { pictures };
  return (
    <div className="cells-area">
      {sheet.ruled &&
        ends(columns, area.left, area.right).map((at) => <hr key={`c${at}`} style={{ left: at * unit - 1, top: area.top * unit, width: 1, height: height * unit }} />)}
      {sheet.ruled &&
        ends(rows, area.top, area.bottom).map((at) => <hr key={`r${at}`} style={{ left: area.left * unit, top: at * unit - 1, width: width * unit, height: 1 }} />)}
      {items.map((item) => {
        const background = looks[item.cell[1]]!.fill ?? (item.joined ? "#fff" : null);
        const [left, top] = [item.left * unit - 1, item.top * unit - 1];
        if (!background) return null;
        return (
          <div key={`${item.column} ${item.row}`} className="fill" style={{ left, top, width: item.right * unit - left, height: item.bottom * unit - top, background }} />
        );
      })}
      {chosen && (
        <div
          className="chosen"
          style={{
            left: 0,
            top: rows.start(chosen[0]) * unit,
            width: columns.start(columns.count + 1) * unit,
            height: (rows.start(chosen[1] + 1) - rows.start(chosen[0])) * unit,
          }}
        />
      )}
      {items.map((item) => (
        <div key={`${item.column} ${item.row}`} className={isOwn(item) ? undefined : "again"} aria-hidden={isOwn(item) ? undefined : true}>
          <Cell item={item} look={looks[item.cell[1]]!} style={styles[item.cell[1]]!} zoom={zoom} note={notes.get(`${item.column} ${item.row}`)} />
        </div>
      ))}
      {sheet.things.map(({ column, row, thing }, index) => {
        const [left, top] = [columns.start(column), rows.start(row)];
        if (left > area.right || top > area.bottom || left + thing.x + thing.width < area.left || top + thing.y + thing.height < area.top) return null;
        return (
          <div
            key={index}
            className={isOwn({ column, row }) ? "leaf lying" : "leaf lying again"}
            style={{ left: left * unit, top: top * unit, transform: `scale(${zoom})` }}
          >
            <Thing thing={thing} look={look} />
          </div>
        );
      })}
    </div>
  );
});

type PaneProps = { sheet: BookSheet; looks: CellLook[]; pictures: Record<string, string>; zoom: number; chosen: [number, number] | null };

/** A sheet that is moved under its names. Some of its columns and rows can stay in their places. */
function Pane({ sheet, looks, pictures, zoom, chosen }: PaneProps) {
  const box = useRef<HTMLDivElement>(null);
  const unit = PX * zoom;
  const used = useMemo(() => planOf(sheet, looks, ruler), [sheet, looks]);
  const styles = useMemo(() => looks.map((look) => styleOf(look, unit)), [looks, unit]);
  const notes = useMemo(() => new Map(sheet.notes.map(([column, row, text]) => [`${column} ${row}`, text])), [sheet]);
  const finding = useContext(Finding);
  const [size, setSize] = useState<[number, number]>([0, 0]);
  const [near, setNear] = useState<Area>({ left: 0, top: 0, right: 0, bottom: 0 });
  // The grid goes on to the edges of the window.
  const plan = useMemo(() => {
    const [wide, high] = [size[0] - HEAD[0], size[1] - HEAD[1]];
    return { ...used, columns: filling(used.columns, wide / unit), rows: filling(used.rows, high / unit) };
  }, [used, size, unit]);
  const { columns, rows } = plan;

  // Columns and rows that stay in their places must leave some room for the others.
  const [stay, stand] = [0, 1].map((side) => {
    const [axis, count] = [[columns, rows][side]!, sheet.frozen[side]!];
    return axis.start(count + 1) * unit > (size[side]! - HEAD[side]!) * 0.7 ? 0 : count;
  }) as [number, number];
  const [wide, high] = [columns.start(stay + 1), rows.start(stand + 1)];
  const [width, height] = [columns.start(columns.count + 1), rows.start(rows.count + 1)];

  useLayoutEffect(() => {
    const pane = box.current!;
    const look = () => {
      const [left, top] = [pane.scrollLeft / unit, pane.scrollTop / unit];
      const seen = { left, top, right: left + pane.clientWidth / unit, bottom: top + pane.clientHeight / unit };
      setNear((near) => {
        const isInside = near.left <= seen.left && near.top <= seen.top && seen.right <= near.right && seen.bottom <= near.bottom;
        const [side, end] = AROUND;
        return isInside ? near : { left: Math.max(0, left - side), top: Math.max(0, top - end), right: seen.right + side, bottom: seen.bottom + end };
      });
    };
    const observer = new ResizeObserver(() => {
      setSize([pane.clientWidth, pane.clientHeight]);
      look();
    });
    observer.observe(pane);
    pane.addEventListener("scroll", look, { passive: true });
    return () => {
      observer.disconnect();
      pane.removeEventListener("scroll", look);
    };
  }, [unit]);
  const isReady = size[1] > 0;
  useLayoutEffect(() => {
    const pane = box.current!;
    if (chosen && isReady) pane.scrollTop = (rows.start(chosen[0]) - high) * unit - (pane.clientHeight - HEAD[1] - high * unit) / 3;
  }, [chosen, isReady]);

  const drawn = useMemo((): Area => {
    if (!finding) return near;
    let cells = 0;
    const last = sheet.rows.findIndex((row) => (cells += row.cells.length) > MOST);
    return { left: 0, top: 0, right: width, bottom: last < 0 ? height : rows.start(sheet.rows[last]!.row) };
  }, [finding, near, sheet, width, height]);
  const areas = useMemo(() => {
    const [right, bottom] = [Math.min(drawn.right, width), Math.min(drawn.bottom, height)];
    const [left, top] = [Math.max(drawn.left, wide), Math.max(drawn.top, high)];
    return {
      moving: { left, top, right, bottom },
      above: { left, top: 0, right, bottom: high },
      beside: { left: 0, top, right: wide, bottom },
      corner: { left: 0, top: 0, right: wide, bottom: high },
    };
  }, [drawn, wide, high, width, height]);
  const owns = useMemo(() => {
    const own = (left: boolean, above: boolean) => (item: { column: number; row: number }) => item.column <= stay === left && item.row <= stand === above;
    return { moving: own(false, false), above: own(false, true), beside: own(true, false), corner: own(true, true) };
  }, [stay, stand]);

  const names = (side: 0 | 1, area: Area): ReactNode => {
    const axis = [columns, rows][side]!;
    const [from, to] = side ? [area.top, area.bottom] : [area.left, area.right];
    const all: ReactNode[] = [];
    for (let at = axis.at(from); from < to && at <= axis.count && axis.start(at) < to; at += 1) {
      const [start, length] = [axis.start(at) * unit, (axis.start(at + 1) - axis.start(at)) * unit];
      const style = side ? { top: HEAD[1] + start, height: length } : { left: HEAD[0] + start, width: length };
      const isChosen = side === 1 && chosen !== null && chosen[0] <= at && at <= chosen[1];
      if (length > 0) all.push(<b key={at} data-side={side} aria-current={isChosen || undefined} style={style}>{side ? at : columnName(at)}</b>); // prettier-ignore
    }
    return all;
  };
  const shared = { plan, pictures, zoom, styles, notes, chosen };
  const [left, top] = [HEAD[0] + wide * unit, HEAD[1] + high * unit];
  const whole = { width: HEAD[0] + width * unit, height: HEAD[1] + height * unit };
  return (
    <div className="pane" ref={box} tabIndex={0} aria-label={sheet.name}>
      <div className="ground" style={whole}>
        {isReady && (
          <>
            <div className="layer" style={whole}>
              <Part {...shared} area={areas.moving} isOwn={owns.moving} />
            </div>
            <div className="layer beside" style={{ width: left, height: whole.height }}>
              {names(1, areas.moving)}
              <Part {...shared} area={areas.beside} isOwn={owns.beside} />
            </div>
            <div className="layer above" style={{ width: whole.width, height: top }}>
              {names(0, areas.moving)}
              <Part {...shared} area={areas.above} isOwn={owns.above} />
            </div>
            <div className="layer beside above" style={{ width: left, height: top }}>
              <b data-side="0" style={{ left: 0, width: HEAD[0] }} />
              {names(0, areas.corner)}
              {names(1, areas.corner)}
              <Part {...shared} area={areas.corner} isOwn={owns.corner} />
            </div>
          </>
        )}
      </div>
    </div>
  );
}

/** `cited` has to stay the same as long as it says the same. */
export function BookView({ file, cited }: { file: File; cited: CitedRows | null }) {
  const { sheets, looks, pictures } = file;
  const named = cited ? sheets.findIndex(({ name }) => name === cited.sheet) : -1;
  const first = Math.max(0, named < 0 ? sheets.findIndex(({ hidden }) => !hidden) : named);
  const [chosen, setChosen] = useState(first);
  const [zoom, setZoom] = useState(1);
  useEffect(() => setChosen(first), [cited, first]);
  const sheet = sheets[chosen];
  if (!sheet) return null;
  const tabs = sheets.map(({ name, hidden, color }) => ({
    name: (
      <>
        {hidden && <Icon name="private" />}
        {name}
      </>
    ),
    title: hidden ? t("Sheet này bị ẩn trong Excel") : undefined,
    style: color ? { boxShadow: `inset 0 -2px ${color}` } : undefined,
  }));
  return (
    <div className="book">
      <Pane key={chosen} sheet={sheet} looks={looks} pictures={pictures} zoom={zoom} chosen={cited && chosen === named ? cited.rows : null} />
      {sheet.more > 0 && <p className="muted">{t("Còn {0} dòng nữa chưa hiện ở đây.", sheet.more)}</p>}
      <div className="foot">
        <SheetTabs tabs={tabs} chosen={chosen} onChoose={setChosen} />
        <Zoom zoom={zoom} onZoom={setZoom} />
      </div>
    </div>
  );
}
