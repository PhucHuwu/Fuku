import { t } from "../i18n";
import { createContext, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { MOST, nearest, rangesOf, read, reveal } from "../find";
import { Icon } from "../ui";

export type Where = "document" | "chat";
/** A new one for each time the user asks. Without words, those of the last time stay. */
export type Wanted = { words: string; where: Where };

/** Whether the user is looking for something. Views that only draw what is in sight then draw everything. */
export const Finding = createContext(false);

/** Where the bar is, and what is searched. */
const PANES: Record<Where, string> = { document: ".preview", chat: ".stage > main" };
const TEXTS: Record<Where, string> = { document: ".body", chat: ".messages" };
const NAMES: Record<Where, string> = { document: t("Tài liệu"), chat: t("Trò chuyện") };
const PLACES = "find";
const CURRENT = "found";

type Props = {
  wanted: Wanted;
  /** What is open now. */
  places: Where[];
  onWhere: (where: Where) => void;
  onClose: () => void;
};

/** Finds words in the document or the conversation. */
export function Find(props: Props) {
  const { wanted, places } = props;
  const [text, setText] = useState(wanted.words);
  const where = places.includes(wanted.where) ? wanted.where : places[0];
  useEffect(() => {
    if (wanted.words) setText(wanted.words);
  }, [wanted]);
  useEffect(() => {
    const before = document.activeElement;
    return () => {
      if (before instanceof HTMLElement) before.focus();
    };
  }, []);
  // A new bar for each place: the marks of the old one have to go before the page changes, or some web views leave them there.
  return where && <Bar key={where} {...props} where={where} text={text} onText={setText} />;
}

type BarProps = Props & { where: Where; text: string; onText: (text: string) => void };

function Bar({ wanted, places, where, text, onText, onWhere, onClose }: BarProps) {
  const [at, setAt] = useState(0);
  const [pane, setPane] = useState<Element | null>(null);
  /** Counts the changes of what is searched. */
  const [change, setChange] = useState(0);
  const input = useRef<HTMLInputElement>(null);
  /** What the user has been brought to, and what they were looking for then. */
  const place = useRef<Range | null>(null);
  const sought = useRef("");
  const first = useRef(false);
  // The pane may open together with this bar.
  useLayoutEffect(() => setPane(document.querySelector(PANES[where])));

  useEffect(() => {
    if (wanted.words) {
      sought.current = "";
      // The user has seen the words around the first place.
      first.current = true;
    }
    input.current?.focus();
    input.current?.select();
  }, [wanted, pane]);

  useEffect(() => {
    if (!pane) return;
    let wait: ReturnType<typeof setTimeout> | undefined;
    const own = (node: Node) => (node instanceof Element ? node : node.parentElement)?.closest(".find");
    const observer = new MutationObserver((records) => {
      if (records.every(({ target }) => own(target))) return;
      // An answer comes letter by letter.
      wait ??= setTimeout(() => {
        wait = undefined;
        setChange((change) => change + 1);
      }, 150);
    });
    observer.observe(pane, { childList: true, characterData: true, subtree: true });
    return () => {
      observer.disconnect();
      clearTimeout(wait);
    };
  }, [pane]);

  const root = pane?.querySelector(TEXTS[where]);
  const sight = useMemo(() => (root ? read(root) : null), [root, change]);
  const ranges = useMemo(() => (sight ? rangesOf(sight, text) : []), [sight, text]);
  const go = (index: number) => {
    setAt(index);
    place.current = ranges[index]!;
    reveal(place.current);
  };
  const step = (by: number) => ranges.length > 0 && go((at + by + ranges.length) % ranges.length);

  useLayoutEffect(() => {
    const now = ranges.length > 0 ? text : "";
    const before = sought.current;
    sought.current = now;
    if (!now) return;
    if (now !== before) go(first.current ? 0 : nearest(ranges, root!));
    // It shrinks to nothing when its text is taken away, as for another document.
    else if (place.current!.collapsed) go(Math.min(at, ranges.length - 1));
    else
      setAt(
        Math.max(
          0,
          ranges.findIndex((one) => one.compareBoundaryPoints(Range.START_TO_START, place.current!) === 0),
        ),
      );
    first.current = false;
  }, [ranges]);
  useLayoutEffect(() => {
    const current = ranges[at];
    if (!("highlights" in CSS)) {
      // Before Safari 17.2, a frame around the paragraph has to do. In a document that is being changed, it would count as a change.
      const around = current?.startContainer.parentElement;
      if (!around || around.isContentEditable) return;
      around.classList.add("around-found");
      return () => around.classList.remove("around-found");
    }
    const highlight = new Highlight(...(current ? [current] : []));
    highlight.priority = 1;
    CSS.highlights.set(PLACES, new Highlight(...ranges));
    CSS.highlights.set(CURRENT, highlight);
    return () => {
      CSS.highlights.delete(PLACES);
      CSS.highlights.delete(CURRENT);
    };
  }, [ranges, at]);

  const close = () => {
    onClose();
    // Whoever is changing the document goes on with what was found.
    const found = place.current;
    const field = found?.startContainer.parentElement?.closest<HTMLElement>('[contenteditable="true"]');
    if (!found || !field || ranges.length === 0) return;
    field.focus();
    getSelection()!.setBaseAndExtent(found.startContainer, found.startOffset, found.endContainer, found.endOffset);
  };

  const latest = useRef(step);
  latest.current = step;
  useEffect(() => {
    const press = (event: KeyboardEvent) => {
      if (event.key !== "F3") return;
      event.preventDefault();
      latest.current(event.shiftKey ? -1 : 1);
    };
    addEventListener("keydown", press);
    return () => removeEventListener("keydown", press);
  }, []);

  if (!pane) return null;
  return createPortal(
    <form
      className="band find"
      role="search"
      onSubmit={(event) => event.preventDefault()}
      onKeyDown={(event) => {
        if (event.nativeEvent.isComposing) return;
        if (event.key === "Escape") close();
        else if (event.key === "Enter" && event.target instanceof HTMLInputElement) step(event.shiftKey ? -1 : 1);
        else return;
        event.preventDefault();
      }}
    >
      <input
        ref={input}
        aria-label={t("Tìm trong phần đang xem")}
        placeholder={where === "document" ? t("Tìm trong tài liệu") : t("Tìm trong cuộc trò chuyện")}
        value={text}
        onChange={(event) => onText(event.target.value)}
      />
      <small role="status">{ranges.length > 0 ? `${at + 1}/${ranges.length}${ranges.length === MOST ? "+" : ""}` : text.trim() ? t("Không thấy") : ""}</small>
      <button type="button" className="icon" aria-label={t("Chỗ trước")} title={t("Chỗ trước (Shift + Enter)")} disabled={ranges.length === 0} onClick={() => step(-1)}>
        <Icon name="up" />
      </button>
      <button type="button" className="icon" aria-label={t("Chỗ sau")} title={t("Chỗ sau (Enter)")} disabled={ranges.length === 0} onClick={() => step(1)}>
        <Icon name="down" />
      </button>
      {places.length > 1 && (
        <div className="roles" role="radiogroup" aria-label={t("Tìm ở đâu")}>
          {places.map((one) => (
            <button key={one} type="button" role="radio" aria-checked={one === where} onClick={() => onWhere(one)}>
              {NAMES[one]}
            </button>
          ))}
        </div>
      )}
      <button type="button" className="icon" aria-label={t("Đóng phần tìm")} title={t("Đóng (Esc)")} onClick={close}>
        <Icon name="close" />
      </button>
    </form>,
    pane,
  );
}
