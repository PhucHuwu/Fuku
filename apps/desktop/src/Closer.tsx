// A picture that people can look at closely: larger, smaller, and moved around.
import { t } from "./i18n";
import { useEffect, useRef, useState, type PointerEvent, type ReactNode } from "react";
import { createPortal } from "react-dom";
import { Icon } from "./ui";
import { held, isLargest, scaled, whole, type Size, type View } from "./zoom";

/** What one press of a button or a key does. */
const STEP = 1.25;
/** How far an arrow key moves the picture, in pixels. */
const FAR = 80;
/** Drawings stay sharp in any size, photos do not. */
const isDrawn = (address: string) => address.startsWith("data:image/svg");

type PictureProps = { address: string; text: string };

/** Fills the place that it is in, and shows all of the picture at first. */
export function Closer({ address, text }: PictureProps) {
  const box = useRef<HTMLDivElement>(null);
  const [size, setSize] = useState<Size | null>(null);
  const [room, setRoom] = useState<Size | null>(null);
  /** Null while all of the picture is in sight, however large the window is. */
  const [view, setView] = useState<View | null>(null);
  const [moving, setMoving] = useState(false);
  /** Where the pointer was last. What browsers say about its way depends on the scale of the screen. */
  const last = useRef({ x: 0, y: 0 });
  useEffect(() => {
    const observer = new ResizeObserver(([entry]) => {
      const { width, height } = entry!.contentRect;
      setRoom(width > 0 && height > 0 ? { width, height } : null);
    });
    observer.observe(box.current!);
    return () => observer.disconnect();
  }, []);
  useEffect(() => setView(null), [address]);

  const all = size && room && whole(size, room, isDrawn(address) ? 2 : 1);
  const shown = all && (view ? held(view, size, room) : all);
  const zoom = (by: number, at?: { x: number; y: number }) => {
    if (!all) return;
    setView((view) => scaled(view ? held(view, size, room) : all, by, at ?? { x: room.width / 2, y: room.height / 2 }, all, size, room));
  };
  const move = (x: number, y: number) => all && setView((view) => view && held({ ...view, x: view.x + x, y: view.y + y }, size, room));
  const pointAt = ({ clientX, clientY }: { clientX: number; clientY: number }) => {
    const { left, top } = box.current!.getBoundingClientRect();
    return { x: clientX - left, y: clientY - top };
  };

  const acts = useRef({ zoom, move });
  acts.current = { zoom, move };
  useEffect(() => {
    const own = box.current!;
    // React cannot keep the page from scrolling along.
    const turn = (event: WheelEvent) => {
      event.preventDefault();
      const lines = event.deltaMode === WheelEvent.DOM_DELTA_LINE ? 16 : 1;
      // Two fingers on a touchpad send small steps, along with Ctrl.
      acts.current.zoom(Math.exp(-event.deltaY * lines * (event.ctrlKey ? 0.01 : 0.002)), pointAt(event));
    };
    const press = (event: KeyboardEvent) => {
      const { zoom, move } = acts.current;
      const act = {
        "+": () => zoom(STEP),
        "=": () => zoom(STEP),
        "-": () => zoom(1 / STEP),
        "0": () => setView(null),
        ArrowLeft: () => move(FAR, 0),
        ArrowRight: () => move(-FAR, 0),
        ArrowUp: () => move(0, FAR),
        ArrowDown: () => move(0, -FAR),
      }[event.key];
      if (!act || event.altKey) return;
      // With Ctrl, the whole app would grow instead.
      event.preventDefault();
      event.stopPropagation();
      act();
    };
    const listener: HTMLElement = own.closest("dialog") ?? own;
    own.addEventListener("wheel", turn, { passive: false });
    listener.addEventListener("keydown", press);
    return () => {
      own.removeEventListener("wheel", turn);
      listener.removeEventListener("keydown", press);
    };
  }, []);

  const drag = {
    onPointerDown: (event: PointerEvent) => {
      if (event.button !== 0 || !view) return;
      event.currentTarget.setPointerCapture(event.pointerId);
      last.current = pointAt(event);
      setMoving(true);
    },
    onPointerMove: (event: PointerEvent) => {
      if (!moving) return;
      const at = pointAt(event);
      move(at.x - last.current.x, at.y - last.current.y);
      last.current = at;
    },
    onPointerUp: () => setMoving(false),
    onPointerCancel: () => setMoving(false),
  };
  return (
    <div className="closer" ref={box} tabIndex={0} aria-label={text}>
      <div
        className="ground"
        data-moves={moving ? "now" : view ? "can" : undefined}
        {...drag}
        onDoubleClick={(event) => (view ? setView(null) : all && zoom(Math.max(1 / all.scale, 2.5), pointAt(event)))}
      >
        <img
          src={address}
          alt={text}
          draggable={false}
          onLoad={({ currentTarget: { naturalWidth: width, naturalHeight: height } }) => width > 0 && height > 0 && setSize({ width, height })}
          style={
            shown
              ? { width: size!.width * shown.scale, height: size!.height * shown.scale, transform: `translate(${shown.x}px, ${shown.y}px)` }
              : { visibility: "hidden" }
          }
        />
      </div>
      {shown && (
        <div className="pager">
          <button className="icon" aria-label={t("Thu nhỏ")} title={t("Thu nhỏ (phím −)")} disabled={!view} onClick={() => zoom(1 / STEP)}>
            <Icon name="smaller" />
          </button>
          <button className="quiet" title={t("Xem cả hình (phím 0)")} onClick={() => setView(null)}>
            {Math.round(shown.scale * 100)}%
          </button>
          <button className="icon" aria-label={t("Phóng to")} title={t("Phóng to (phím +)")} disabled={isLargest(shown, all)} onClick={() => zoom(STEP)}>
            <Icon name="attach" />
          </button>
        </div>
      )}
    </div>
  );
}

type LargeProps = PictureProps & { title: string; onClose: () => void; children?: ReactNode };

/** A picture above everything else. `children` are more buttons. */
export function Large({ title, address, text, onClose, children }: LargeProps) {
  const dialog = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    dialog.current!.showModal();
  }, []);
  // Outside of the document, whose letters and colours are not those of the app.
  return createPortal(
    <dialog className="large" aria-label={title} ref={dialog} onClose={onClose} onClick={(event) => event.target === dialog.current && onClose()}>
      <header>
        <strong>{title}</strong>
        <span className="muted">{t("Lăn chuột để phóng to, kéo để di chuyển")}</span>
        {children}
        <button className="icon" aria-label={t("Đóng")} title={t("Đóng")} onClick={onClose}>
          <Icon name="close" />
        </button>
      </header>
      <Closer address={address} text={text} />
    </dialog>,
    document.body,
  );
}
