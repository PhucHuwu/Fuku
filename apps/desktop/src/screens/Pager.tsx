// Which of many pages the user sees, and how large they are.
import { t } from "../i18n";
import { useEffect, useLayoutEffect, useRef, useState, type ReactNode, type RefObject } from "react";
import { pageInSight } from "../logic";
import { Icon } from "../ui";
import { SCROLLER } from "./Pages";

/** Of a page in its usual size, in pixels. */
const WIDEST = 860;
const ZOOMS = [0.5, 0.75, 1, 1.25, 1.5, 2, 3];

/** How wide the pages are in pixels, and which one the user looks at, from 1. `shown` is new whenever there are other pages. */
export function usePages(box: RefObject<HTMLElement | null>, shown: unknown) {
  const [room, setRoom] = useState(0);
  const [zoom, setZoom] = useState(1);
  const [current, setCurrent] = useState(1);
  const width = Math.round(Math.min(room, WIDEST) * zoom);
  useEffect(() => {
    const observer = new ResizeObserver(([entry]) => setRoom(entry!.contentRect.width));
    observer.observe(box.current!);
    return () => observer.disconnect();
  }, []);
  useEffect(() => {
    if (!shown) return;
    const body = box.current!.closest(SCROLLER)!;
    const look = () => {
      const pages = [...box.current!.querySelectorAll<HTMLElement>(".page-sheet")];
      const places = pages.map(({ offsetTop, offsetHeight }) => ({ top: offsetTop, bottom: offsetTop + offsetHeight }));
      setCurrent(pageInSight(places, body.scrollTop, body.scrollTop + body.clientHeight, body.scrollHeight));
    };
    look();
    body.addEventListener("scroll", look, { passive: true });
    return () => body.removeEventListener("scroll", look);
  }, [shown, width]);
  // The same text stays in the middle.
  const before = useRef(0);
  useLayoutEffect(() => {
    const body = box.current!.closest(SCROLLER)!;
    const half = body.clientHeight / 2;
    if (before.current && body.scrollTop > 0) body.scrollTop = (body.scrollTop + half) * (width / before.current) - half;
    before.current = width;
  }, [width]);
  return { width, zoom, setZoom, current };
}

type ZoomProps = { zoom: number; onZoom: (zoom: number) => void };

export function Zoom({ zoom, onZoom }: ZoomProps) {
  const step = (by: number) => onZoom(ZOOMS[Math.min(ZOOMS.length - 1, Math.max(0, ZOOMS.indexOf(zoom) + by))]!);
  return (
    <>
      <button className="icon" aria-label={t("Thu nhỏ")} title={t("Thu nhỏ")} disabled={zoom === ZOOMS[0]} onClick={() => step(-1)}>
        <Icon name="smaller" />
      </button>
      <button className="quiet" title={t("Vừa khung")} onClick={() => onZoom(1)}>
        {zoom * 100}%
      </button>
      <button className="icon" aria-label={t("Phóng to")} title={t("Phóng to")} disabled={zoom === ZOOMS.at(-1)} onClick={() => step(1)}>
        <Icon name="attach" />
      </button>
    </>
  );
}

/** Stands above the pages, wherever the user scrolls to. */
export function Pager({ children, ...zoom }: ZoomProps & { children: ReactNode }) {
  return (
    <div className="pager">
      {children}
      <Zoom {...zoom} />
    </div>
  );
}
