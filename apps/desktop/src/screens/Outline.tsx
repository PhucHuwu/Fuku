import { useEffect, useLayoutEffect, useRef, useState } from "react";
import type { Section } from "../api";
import {
  added,
  approval,
  canHold,
  canShift,
  dropped,
  endOf,
  isChanged,
  keptOf,
  moved,
  nextPlace,
  numbersOf,
  partName,
  placesFor,
  rowsOf,
  shifted,
  toggled,
  type Row,
} from "../outline";
import { outlines } from "../unfinished";
import { FileIcon, Growing, Icon, Menu, type Item } from "../ui";

type Props = {
  document: string;
  sections: Section[];
  /** Where changes are kept until they are sent. */
  place: string;
  onAnswer: (text: string) => void;
};

/** An outline that the user has already answered. */
export function PastOutline({ document, sections }: Pick<Props, "document" | "sections">) {
  const numbers = numbersOf(rowsOf(sections));
  return (
    <details className="card sketch">
      <summary>
        <Icon name="contents" /> Dàn ý của {document}
        <span className="muted">
          {sections.length} {partName(document)}
        </span>
      </summary>
      <ol>
        {sections.map(({ title, note, level }, index) => (
          <li key={index} data-level={level}>
            <span className="number">{numbers[index]}</span>
            <span>
              {title}
              {note && <span className="muted"> – {note}</span>}
            </span>
          </li>
        ))}
      </ol>
    </details>
  );
}

/** How far everything around an element is scrolled. The result scrolls it there again. */
function scrolledAround(element: Element): () => void {
  const all: [Element, number][] = [];
  for (let one: Element | null = element; one; one = one.parentElement) if (one.scrollTop) all.push([one, one.scrollTop]);
  return () => all.forEach(([one, top]) => (one.scrollTop = top));
}

/** Where the pointer scrolls the list, and how fast. */
const [EDGE, SPEED] = [26, 7];

/** What the agent would write. The user changes it and lets the agent go on. */
export function OutlineCard({ document, sections, place, onAnswer }: Props) {
  const [rows, setRows] = useState<Row[]>(() => {
    const kept = outlines.of(place);
    return kept && JSON.stringify(kept.sections) === JSON.stringify(sections) ? kept.rows : rowsOf(sections);
  });
  const list = useRef<HTMLOListElement>(null);
  const scrollBack = useRef<(() => void) | null>(null);
  /** What gets the focus after the next drawing. */
  const next = useRef<{ id: number; part: "textarea" | ".grip" } | null>(null);
  /** The section that is dragged, and before which one it would go. */
  const [drag, setDrag] = useState<{ from: number; to: number } | null>(null);
  const pointer = useRef(0);
  const part = partName(document);
  const numbers = numbersOf(rows);
  const kept = keptOf(rows).length;

  // Rows that change places are gone for a moment. What is scrolled to its end would jump.
  useLayoutEffect(() => scrollBack.current?.(), [rows]);
  useEffect(() => {
    if (!next.current) return;
    const row = list.current!.querySelector(`[data-id="${next.current.id}"]`)!;
    row.querySelector<HTMLElement>(next.current.part)!.focus({ preventScroll: true });
    row.scrollIntoView({ block: "nearest" });
    next.current = null;
  }, [rows]);

  const change = (rows: Row[], focus: typeof next.current = null) => {
    scrollBack.current = scrolledAround(list.current!);
    next.current = focus;
    setRows(rows);
    outlines.keep(place, { sections, rows });
  };
  const write = (at: number, words: Partial<Section>) => change(rows.with(at, { ...rows[at]!, ...words }));
  const add = (at: number, within = false) => {
    const more = added(rows, at, within);
    change(more, { id: Math.max(...more.map(({ id }) => id)), part: "textarea" });
  };
  const send = () => {
    onAnswer(approval(document, sections, rows));
    outlines.keep(place, null);
  };

  /** The place nearest to the pointer. */
  const nearest = (from: number) => {
    const boxes = [...list.current!.children].map((row) => row.getBoundingClientRect());
    const edges = [...boxes.map(({ top }) => top), boxes.at(-1)!.bottom];
    const away = (to: number) => Math.abs(edges[to]! - pointer.current);
    return placesFor(rows, from).reduce((best, to) => (away(to) < away(best) ? to : best));
  };
  const from = drag?.from;
  useEffect(() => {
    if (from === undefined) return;
    // Sections that are out of sight can be reached, too.
    const timer = setInterval(() => {
      const { top, bottom } = list.current!.getBoundingClientRect();
      const way = pointer.current < top + EDGE ? -SPEED : pointer.current > bottom - EDGE ? SPEED : 0;
      list.current!.scrollBy(0, way);
      setDrag((drag) => drag && { from, to: nearest(from) });
    }, 16);
    return () => clearInterval(timer);
  }, [from]);
  const lifted = (index: number) => drag !== null && index >= drag.from && index < endOf(rows, drag.from);

  const itemsFor = (at: number): Item[] => [
    { text: `Thêm ${part} bên dưới`, icon: "attach", act: () => add(at) },
    ...(part === "mục" && canHold(rows[at]!) ? [{ text: "Thêm mục con", icon: "longer" as const, act: () => add(at, true) }] : []),
    ...(part === "mục" && canShift(rows, at, 1) ? [{ text: "Đưa vào mục đứng trên", icon: "inward" as const, act: () => change(shifted(rows, at, 1)) }] : []),
    ...(canShift(rows, at, -1) ? [{ text: "Đưa ra một cấp", icon: "outward" as const, act: () => change(shifted(rows, at, -1)) }] : []),
    // What the agent wants to write can be left out instead.
    ...(rows[at]!.id >= sections.length ? [{ text: "Xóa", icon: "trash" as const, act: () => change(dropped(rows, at)) }] : []),
  ];

  return (
    <section className="card sketch" aria-label={`Dàn ý của ${document}`}>
      <header>
        <h2>
          <FileIcon path={document} /> Dàn ý của {document}
          <span className="muted">
            {kept} {part}
          </span>
        </h2>
        <p className="muted">Sửa chữ, kéo để xếp lại, bỏ chọn {part} không cần. Muốn đổi nhiều thì nhắn cho AI.</p>
      </header>
      <ol ref={list} className={drag ? "dragging" : undefined}>
        {rows.map((row, at) => {
          const name = row.title.trim() || `${part} mới`;
          const called = numbers[at] ? `${part} ${numbers[at]}` : `${part} đã bỏ`;
          return (
            <li
              key={row.id}
              data-id={row.id}
              data-level={row.level}
              className={
                [row.out && "out", lifted(at) && "lifted", drag?.to === at && "here", drag?.to === rows.length && at === rows.length - 1 && "last"]
                  .filter(Boolean)
                  .join(" ") || undefined
              }
            >
              <button
                className="grip"
                aria-label={`Chuyển chỗ ${name}`}
                title="Kéo để chuyển chỗ, hoặc bấm phím ↑ ↓"
                onKeyDown={(event) => {
                  if (event.key !== "ArrowUp" && event.key !== "ArrowDown") return;
                  event.preventDefault();
                  const to = nextPlace(rows, at, event.key === "ArrowDown");
                  if (to !== null) change(moved(rows, at, to), { id: row.id, part: ".grip" });
                }}
                onPointerDown={(event) => {
                  if (event.button !== 0) return;
                  event.currentTarget.setPointerCapture(event.pointerId);
                  pointer.current = event.clientY;
                  setDrag({ from: at, to: at });
                }}
                onPointerMove={(event) => (pointer.current = event.clientY)}
                onPointerUp={(event) => {
                  if (!drag) return;
                  pointer.current = event.clientY;
                  setDrag(null);
                  change(moved(rows, at, nearest(at)));
                }}
                onPointerCancel={() => setDrag(null)}
              >
                <Icon name="grip" />
              </button>
              <input type="checkbox" checked={!row.out} aria-label={`Viết ${name}`} onChange={() => change(toggled(rows, at))} />
              <span className="number">{numbers[at]}</span>
              <Growing
                className="name"
                label={`Tên ${called}`}
                placeholder={`Tên ${part}`}
                value={row.title}
                disabled={row.out}
                onText={(title) => write(at, { title })}
                onEnter={() => add(at)}
                onEmpty={row.id >= sections.length ? () => change(dropped(rows, at), at > 0 ? { id: rows[at - 1]!.id, part: "textarea" } : null) : undefined}
              />
              <Growing
                className="about"
                label={`Nội dung ${called}`}
                placeholder="Viết gì ở đây"
                value={row.note}
                disabled={row.out}
                onText={(note) => write(at, { note })}
              />
              <Menu label={`Tùy chọn cho ${name}`} items={() => itemsFor(at)}>
                <Icon name="more" />
              </Menu>
            </li>
          );
        })}
      </ol>
      <div className="actions">
        <button className="primary" disabled={kept === 0} onClick={send}>
          Viết theo dàn ý này
        </button>
        <button onClick={() => add(-1)}>Thêm {part}</button>
        {/* It is always there: a row of buttons that grows would push the sections away from the pointer. */}
        <button className="quiet" disabled={rows.length === sections.length && !isChanged(sections, rows)} onClick={() => change(rowsOf(sections))}>
          Đặt lại
        </button>
      </div>
    </section>
  );
}
