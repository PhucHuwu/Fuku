import { t } from "./i18n";
import { useLayoutEffect, useRef, useState, type ReactNode } from "react";
import { pageNumbers } from "./logic";
import { Icon } from "./ui";

const GAP = 10;

type Props<T> = {
  label: string;
  items: T[];
  keyOf: (item: T) => string;
  children: (item: T) => ReactNode;
  /** The least width of an item, and its height, in pixels. */
  width: number;
  height: number;
  /** The height where there is little room, as next to a preview. Only the names are shown then. */
  dense?: number;
};

/** Narrower than this, there is little room. */
const NARROW = 620;

/** Shows as many items as fit into the window and the others on further pages, so that nobody has to scroll. Give it a new `key` to start over. */
export function Shelf<T>({ label, items, keyOf, children, width, height: usual, dense }: Props<T>) {
  const shelf = useRef<HTMLUListElement>(null);
  const [fits, setFits] = useState({ columns: 1, rows: 1, height: usual });
  /** The first item in sight stays in sight when the window changes. */
  const [first, setFirst] = useState(0);
  useLayoutEffect(() => {
    const measure = () => {
      const { clientWidth, clientHeight } = shelf.current!;
      const many = (room: number, one: number) => Math.max(1, Math.floor((room + GAP) / (one + GAP)));
      const height = dense && clientWidth < NARROW ? dense : usual;
      const next = { columns: many(clientWidth, width), rows: many(clientHeight, height), height };
      setFits((fits) => (fits.columns === next.columns && fits.rows === next.rows && fits.height === height ? fits : next));
    };
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(shelf.current!);
    return () => observer.disconnect();
  }, [width, usual, dense]);
  const { height } = fits;

  const size = fits.columns * fits.rows;
  const count = Math.max(1, Math.ceil(items.length / size));
  const page = Math.min(Math.floor(first / size), count - 1);
  const from = page * size;
  const go = (page: number) => setFirst(page * size);
  return (
    <>
      <ul
        ref={shelf}
        className={height === dense ? "shelf dense" : "shelf"}
        aria-label={label}
        style={{ gap: GAP, minHeight: 2 * height + GAP, gridTemplateColumns: `repeat(${fits.columns}, minmax(0, 1fr))`, gridAutoRows: height }}
      >
        {items.slice(from, from + size).map((item) => (
          <li key={keyOf(item)}>{children(item)}</li>
        ))}
      </ul>
      <nav className="pages" aria-label={t("Trang")}>
        <span className="muted" role="status">
          {count > 1 ? t("{0}–{1} trong {2}", from + 1, Math.min(from + size, items.length), items.length) : t("{0} mục", items.length)}
        </span>
        {count > 1 && (
          <>
            <button className="icon" aria-label={t("Trang trước")} title={t("Trang trước")} disabled={page === 0} onClick={() => go(page - 1)}>
              <Icon name="back" />
            </button>
            {pageNumbers(page, count).map((at, index) =>
              at === null ? (
                <span key={`gap-${index}`} className="muted">
                  …
                </span>
              ) : (
                <button key={at} className="quiet" aria-label={t("Trang {0}", at + 1)} aria-current={at === page ? "page" : undefined} onClick={() => go(at)}>
                  {at + 1}
                </button>
              ),
            )}
            <button className="icon" aria-label={t("Trang sau")} title={t("Trang sau")} disabled={page === count - 1} onClick={() => go(page + 1)}>
              <Icon name="forward" />
            </button>
          </>
        )}
      </nav>
    </>
  );
}

type TabsProps<T extends string> = { label: string; tabs: { id: T; name: string; count?: number }[]; chosen: T; onChoose: (id: T) => void };

/** Parts of a page to choose from, with how many things are in each. */
export function Tabs<T extends string>({ label, tabs, chosen, onChoose }: TabsProps<T>) {
  return (
    <div className="roles" role="radiogroup" aria-label={label}>
      {tabs.map(({ id, name, count }) => (
        <button key={id} role="radio" aria-checked={id === chosen} onClick={() => onChoose(id)}>
          {name}
          {count !== undefined && <small>{count}</small>}
        </button>
      ))}
    </div>
  );
}
