// The slides of a document as they stand in the PowerPoint file: below each other, or one on the whole screen.
import { t } from "../i18n";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { useEffect, useLayoutEffect, useRef, useState, type CSSProperties, type RefObject } from "react";
import { createPortal } from "react-dom";
import { api, type Area, type Deck, type Slide, type SlidePart } from "../api";
import { load, save } from "../kept";
import type { Citation } from "../logic";
import { Icon, Rich } from "../ui";

type Cite = (citation: Citation) => void;
type Piece = Omit<SlidePart, "look"> & { look: SlidePart["look"] | "title" };

/** Of a slide, in points. */
const WIDTH = 960;
/** A length on a slide, whatever size the slide is shown in. */
const points = (count: number) => `${(count / WIDTH) * 100}cqw`;
const at = ({ left, top, width, height }: Area) => ({ left: points(left), top: points(top), width: points(width), height: points(height) });

/** The fonts of the file, or those that are just as wide. */
const FONTS: Record<string, string> = {
  "Times New Roman": '"Times New Roman", "Liberation Serif", serif',
  Arial: 'Arial, "Liberation Sans", sans-serif',
  Calibri: "Calibri, Carlito, sans-serif",
};

function Spot({ part, onCite }: { part: Piece; onCite: Cite }) {
  const box = useRef<HTMLDivElement>(null);
  const { size, loose, lift, look, text, start, drawing, widths, heights } = part;
  // The columns and rows of a table are as large as in the file.
  useLayoutEffect(() => {
    const columns = box.current!.querySelectorAll<HTMLElement>("col");
    (columns.length > 0 ? columns : box.current!.querySelectorAll("th")).forEach((column, index) => (column.style.width = points(widths[index] ?? 0)));
    box.current!.querySelectorAll("tr").forEach((row, index) => (row.style.height = points(heights[index] ?? 0)));
  });
  const drawn = { ...drawing, left: drawing.left - part.left, top: drawing.top - part.top };
  const place = Object.fromEntries(Object.entries(at(drawn)).map(([name, length]) => [`--${name}`, length]));
  const style = { ...at(part), "--size": points(size), "--loose": loose, "--lift": points(lift), ...(look === "drawing" && place) };
  return (
    <div ref={box} className="spot rich" data-look={look} data-start={start ?? "none"} style={style as CSSProperties}>
      <Rich text={text} onCite={onCite} />
    </div>
  );
}

function Face({ deck, slide, number, onCite }: { deck: Deck; slide: Slide; number: number; onCite: Cite }) {
  const content = slide.kind === "content";
  const style = { "--main": deck.color, "--tint": deck.tint, fontFamily: FONTS[deck.font] };
  return (
    <div className="screen" data-kind={slide.kind} style={style as CSSProperties}>
      {slide.title && <Spot part={{ ...slide.title, look: "title" }} onCite={onCite} />}
      {slide.parts.map((part, index) => (
        <Spot key={index} part={part} onCite={onCite} />
      ))}
      {content && deck.footer && <small>{deck.footer}</small>}
      {content && deck.numbers && <small>{number}</small>}
    </div>
  );
}

type Props = {
  deck: Deck;
  paper: RefObject<HTMLDivElement | null>;
  onCite: Cite;
};

export function Slides({ deck, paper, onCite }: Props) {
  const { slides } = deck;
  /** The slide that is shown on the whole screen, when that begins. */
  const [first, setFirst] = useState<number | null>(null);
  const sections = () => [...paper.current!.querySelectorAll("section")];
  /** The first slide of which more than half is in sight. */
  const inSight = () => {
    const { top } = paper.current!.closest(".body")!.getBoundingClientRect();
    const seen = sections().findIndex((one) => {
      const slide = one.firstElementChild!.getBoundingClientRect();
      return (slide.top + slide.bottom) / 2 > top;
    });
    return Math.max(0, seen);
  };
  return (
    <div className="deck" ref={paper}>
      {slides.map((slide, index) => (
        <section key={index} aria-label={`Slide ${index + 1}`}>
          <Face deck={deck} slide={slide} number={index + 1} onCite={onCite} />
          <div className="spoken">
            <b>{index + 1}</b>
            <div>
              <Remarks slide={slide} />
              <Spoken slide={slide} onCite={onCite} />
            </div>
          </div>
        </section>
      ))}
      <div className="pager">
        <span>{t("{0} slide", slides.length)}</span>
        <button className="quiet" title={t("Trình chiếu từ slide đang xem")} onClick={() => setFirst(inSight())}>
          <Icon name="present" /> {t("Trình chiếu")}
        </button>
      </div>
      {first !== null && (
        <Show
          deck={deck}
          first={first}
          onClose={(last) => {
            setFirst(null);
            sections()[last]?.scrollIntoView({ block: "start" });
          }}
        />
      )}
    </div>
  );
}

const Remarks = ({ slide }: { slide: Slide }) =>
  slide.remarks.map((remark) => (
    <p key={remark} className="remark">
      <Icon name="warning" /> {remark[0]!.toUpperCase() + remark.slice(1)}.
    </p>
  ));

const LIVE = "live-slide";

/** The slide that the user is changing, as it will look. `at` is its place, from 0. */
export function LiveSlide({ folder, text, at }: { folder: string; text: string; at: number }) {
  const [deck, setDeck] = useState<Deck | null>(null);
  const [open, setOpen] = useState(() => load(LIVE, true));
  useEffect(() => {
    if (!open) return;
    let current = true;
    api.drawSlides(folder, text).then((deck) => current && setDeck(deck), console.warn);
    return () => void (current = false);
  }, [folder, text, open]);
  const number = Math.min(Math.max(at, 0), (deck?.slides.length ?? 0) - 1);
  const slide = open && deck?.slides[number];
  const word = open ? t("Ẩn hình slide") : t("Hiện hình slide");
  const turn = () => {
    save(LIVE, !open);
    setOpen(!open);
  };
  return (
    <section className="live" aria-label={t("Slide đang sửa")}>
      {open && (!deck || slide) && <div className="wall">{slide && <Face deck={deck!} slide={slide} number={number + 1} onCite={() => undefined} />}</div>}
      {slide && <Remarks slide={slide} />}
      <button className={open ? "icon" : "quiet"} aria-label={word} title={word} aria-expanded={open} onClick={turn}>
        <Icon name={open ? "up" : "down"} /> {!open && word}
      </button>
    </section>
  );
}

function Spoken({ slide, onCite }: { slide: Slide; onCite: Cite }) {
  return slide.notes.map(({ text, start }) => (
    <div key={start} className="rich" data-start={start}>
      <Rich text={text} onCite={onCite} />
    </div>
  ));
}

/** Keys that people know from PowerPoint, and those of the thing in their hand. */
const STEPS: Record<string, number> = {
  ArrowRight: 1,
  ArrowDown: 1,
  PageDown: 1,
  Enter: 1,
  " ": 1,
  ArrowLeft: -1,
  ArrowUp: -1,
  PageUp: -1,
  Backspace: -1,
  Home: -Infinity,
  End: Infinity,
};

/** One slide on the whole screen. */
function Show({ deck, first, onClose }: { deck: Deck; first: number; onClose: (last: number) => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  /** Nothing changes under the hands of the speaker, even when the AI writes on. */
  const [{ slides }] = useState(deck);
  const [number, setNumber] = useState(first);
  const [notes, setNotes] = useState(false);
  const slide = slides[number]!;
  const last = slides.length - 1;
  const step = (by: number) => setNumber((number) => Math.max(0, Math.min(last, number + by)));
  useEffect(() => {
    dialog.current!.showModal();
    // Otherwise the first button takes the space key.
    dialog.current!.focus();
    // Without the right to do so, the slide fills the window.
    const whole = (on: boolean) => getCurrentWindow().setFullscreen(on).catch(console.warn);
    void whole(true);
    return () => void whole(false);
  }, []);
  // Not on the dialog: a button that is turned off loses the focus, and the dialog would no longer hear any key.
  useEffect(() => {
    const press = (event: KeyboardEvent) => {
      const by = STEPS[event.key];
      if (event.target instanceof HTMLButtonElement && ["Enter", " "].includes(event.key)) return;
      if (event.key.toLowerCase() === "n") setNotes((notes) => !notes);
      else if (by) setNumber((number) => Math.max(0, Math.min(last, number + by)));
      else return;
      event.preventDefault();
    };
    window.addEventListener("keydown", press);
    return () => window.removeEventListener("keydown", press);
  }, [last]);
  return createPortal(
    <dialog className="showing" aria-label={t("Trình chiếu")} ref={dialog} tabIndex={-1} onClose={() => onClose(number)}>
      <div className="wall" onClick={() => step(1)} onContextMenu={(event) => event.preventDefault()}>
        <Face deck={deck} slide={slide} number={number + 1} onCite={() => undefined} />
      </div>
      {notes && <div className="speaker">{slide.notes.length > 0 ? <Spoken slide={slide} onCite={() => undefined} /> : t("Slide này không có ghi chú.")}</div>}
      <div className="controls" onMouseDown={(event) => event.preventDefault()}>
        <button className="icon" aria-label={t("Slide trước")} disabled={number === 0} onClick={() => step(-1)}>
          <Icon name="back" />
        </button>
        <span>
          {number + 1}/{slides.length}
        </span>
        <button className="icon" aria-label={t("Slide sau")} disabled={number === last} onClick={() => step(1)}>
          <Icon name="forward" />
        </button>
        <button className="quiet" aria-pressed={notes} title={t("Phím N")} onClick={() => setNotes(!notes)}>
          {t("Ghi chú")}
        </button>
        <button className="quiet" title={t("Phím Esc")} onClick={() => dialog.current!.close()}>
          {t("Kết thúc")}
        </button>
      </div>
    </dialog>,
    document.body,
  );
}
