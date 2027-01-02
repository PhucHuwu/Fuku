// The slides of a document as they stand in the PowerPoint file: below each other, or one on the whole screen.
import { t } from "../i18n";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { useContext, createContext, useEffect, useLayoutEffect, useRef, useState, type CSSProperties, type RefObject } from "react";
import { createPortal } from "react-dom";
import { api, type Area, type Backdrops, type Deck, type SlideSpot, type Slide, type SlidePart, type WordPage } from "../api";
import { load, save } from "../kept";
import type { Citation } from "../logic";
import { Icon, Rich } from "../ui";
import { family, pt, PX, Thing } from "./Pages";

type Cite = (citation: Citation) => void;
type Piece = Omit<SlidePart, "look"> & { look: SlidePart["look"] | "title" };

/** A length on a slide, whatever size the slide is shown in. The slide knows how large a point is. */
const points = (count: number) => `calc(${count} * var(--point))`;
const at = ({ left, top, width, height }: Area) => ({ left: points(left), top: points(top), width: points(width), height: points(height) });

/** The fonts of the file, or those that are just as wide. */
const FONTS: Record<string, string> = {
  "Times New Roman": '"Times New Roman", "Liberation Serif", serif',
  Arial: 'Arial, "Liberation Sans", sans-serif',
  Calibri: "Calibri, Carlito, sans-serif",
};

/** Those of a company are large and the same for all slides, so they are asked for once. */
const known = new Map<string, Promise<Backdrops | null>>();
const Behind = createContext<Backdrops | null>(null);

function useBackdrops(folder: string, name: string, deck: Deck | null): Backdrops | null {
  const [found, setFound] = useState<Backdrops | null>(null);
  const key = deck?.stage?.key;
  useEffect(() => {
    if (!key) return setFound(null);
    let current = true;
    if (!known.has(key)) known.set(key, api.backdrops(folder, name));
    known.get(key)!.then(
      (found) => current && setFound(found),
      (error) => {
        known.delete(key);
        console.warn(error);
      },
    );
    return () => void (current = false);
  }, [folder, name, key]);
  return found;
}

/** What the layout of a company has behind the words, as large as the slide. */
function Backdrop({ page, pictures }: { page: WordPage; pictures: Backdrops["pictures"] }) {
  const box = useRef<HTMLDivElement>(null);
  const [by, setBy] = useState(0);
  useLayoutEffect(() => {
    const measure = () => setBy(box.current!.clientWidth / page.width / PX);
    measure();
    const observer = new ResizeObserver(measure);
    observer.observe(box.current!);
    return () => observer.disconnect();
  }, [page.width]);
  return (
    <div className="backdrop" ref={box} style={{ background: page.fill ?? "#fff" }} aria-hidden="true">
      <div className="leaf board" style={{ width: pt(page.width), height: pt(page.height), transform: `scale(${by})` }}>
        {page.loose.map((thing, index) => (
          <Thing key={index} thing={thing} look={{ pictures }} />
        ))}
      </div>
    </div>
  );
}

/** How words look in a place of a layout. */
const inked = (mark: SlideSpot): CSSProperties => ({
  color: mark.color,
  fontFamily: family(mark.font),
  fontWeight: mark.bold ? 700 : 400,
  textAlign: mark.align,
  textTransform: mark.caps ? "uppercase" : undefined,
});
const STANDS = { top: "start", center: "center", bottom: "end" };
const standing = (mark: SlideSpot): CSSProperties => ({ ...inked(mark), display: "grid", alignContent: STANDS[mark.stands] });

function Spot({ part, own, onCite }: { part: Piece; own?: CSSProperties; onCite: Cite }) {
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
  const style = { ...at(part), "--size": points(size), "--loose": loose, "--lift": points(lift), ...(look === "drawing" && place), ...own };
  return (
    <div ref={box} className="spot rich" data-look={look} data-start={start ?? "none"} data-held={own && ""} style={style as CSSProperties}>
      <Rich text={text} onCite={onCite} />
    </div>
  );
}

type FaceProps = { deck: Deck; slide: Slide; number: number; onCite: Cite };

const sized = ({ width, height }: Deck) => ({ "--point": `calc(100cqw / ${width})`, "--ratio": width / height });

function Face(props: FaceProps) {
  const { deck, slide, number, onCite } = props;
  const content = slide.kind === "content";
  if (deck.stage) return <StagedFace {...props} />;
  const style = { ...sized(deck), "--main": deck.color, "--tint": deck.tint, fontFamily: FONTS[deck.font] };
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

/** A slide in the file of a company. */
function StagedFace({ deck, slide, number, onCite }: FaceProps) {
  const behind = useContext(Behind);
  const { boards, paint } = deck.stage!;
  const board = boards[slide.scene];
  const page = behind?.pages[slide.scene];
  const ends = slide.kind === "cover" || slide.kind === "chapter";
  const style = {
    ...sized(deck),
    "--main": paint.head.css,
    "--tint": paint.card.css,
    "--band": paint.band.css,
    "--above": paint.above.css,
    "--line": paint.line.css,
    color: paint.text.css,
    fontFamily: family(deck.font),
  };
  const edge = (mark: SlideSpot | null, text: string) =>
    mark &&
    text && (
      <small style={{ ...at(mark), ...standing(mark), fontSize: points(mark.size) }}>
        <span>{text}</span>
      </small>
    );
  return (
    <div className="screen" data-kind="content" data-staged="" style={style as CSSProperties}>
      {page && <Backdrop page={page} pictures={behind.pictures} />}
      {slide.title && <Spot part={{ ...slide.title, look: "title" }} own={standing(board.title)} onCite={onCite} />}
      {slide.parts.map((part, index) => {
        const held = slide.scene !== "open" && board.body;
        return <Spot key={index} part={part} own={held ? (ends ? standing(held) : { color: held.color }) : undefined} onCite={onCite} />;
      })}
      {!ends && edge(board.footer, deck.footer)}
      {!ends && edge(board.number, deck.numbers ? String(number) : "")}
    </div>
  );
}

/** The slides of a file that the user looks at before choosing it. */
export function Faces({ deck, behind }: { deck: Deck; behind: Backdrops }) {
  return (
    <Behind.Provider value={behind}>
      <div className="deck">
        {deck.slides.map((slide, index) => (
          <section key={index} aria-label={`Slide ${index + 1}`}>
            <Face deck={deck} slide={slide} number={index + 1} onCite={() => undefined} />
          </section>
        ))}
      </div>
    </Behind.Provider>
  );
}

type Props = {
  folder: string;
  name: string;
  deck: Deck;
  paper: RefObject<HTMLDivElement | null>;
  onCite: Cite;
};

export function Slides({ folder, name, deck, paper, onCite }: Props) {
  const { slides } = deck;
  const behind = useBackdrops(folder, name, deck);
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
    <Behind.Provider value={behind}>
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
    </Behind.Provider>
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
export function LiveSlide({ folder, name, text, at }: { folder: string; name: string; text: string; at: number }) {
  const [deck, setDeck] = useState<Deck | null>(null);
  const behind = useBackdrops(folder, name, deck);
  const [open, setOpen] = useState(() => load(LIVE, true));
  useEffect(() => {
    if (!open) return;
    let current = true;
    api.drawSlides(folder, name, text).then((deck) => current && setDeck(deck), console.warn);
    return () => void (current = false);
  }, [folder, name, text, open]);
  const number = Math.min(Math.max(at, 0), (deck?.slides.length ?? 0) - 1);
  const slide = open && deck?.slides[number];
  const word = open ? t("Ẩn hình slide") : t("Hiện hình slide");
  const turn = () => {
    save(LIVE, !open);
    setOpen(!open);
  };
  return (
    <section className="live" aria-label={t("Slide đang sửa")}>
      {open && (!deck || slide) && (
        <div className="wall">
          <Behind.Provider value={behind}>{slide && <Face deck={deck!} slide={slide} number={number + 1} onCite={() => undefined} />}</Behind.Provider>
        </div>
      )}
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
