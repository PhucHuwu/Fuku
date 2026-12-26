import { t } from "../i18n";
import { useEffect, useRef, useState, type PointerEvent, type RefObject } from "react";
import { api } from "../api";
import { clock, day, spanned, type Box } from "../logic";
import { Problem } from "../ui";

type Props = {
  folder: string;
  /** What the user looks at. The region is drawn on its `.body`. */
  view: RefObject<HTMLElement | null>;
  /** With a request the picture goes to the AI at once, otherwise it waits in the message box. */
  onPicture: (picture: string, quote: string | null, text: string) => Promise<void>;
  onClose: () => void;
};

/** Smaller ones are a click. */
const SMALLEST = 12;
/** What the field for the request takes. */
const FIELD = { width: 300, height: 128 };
/** Characters under the region that help the AI to find the place. */
const LONGEST = 600;

/** Lets the user draw a region, and sends a picture of it to the AI. */
export function Region({ folder, view, onPicture, onClose }: Props) {
  const [box, setBox] = useState<Box | null>(null);
  const [phase, setPhase] = useState<"draw" | "take" | "ask">("draw");
  const [text, setText] = useState("");
  const [busy, setBusy] = useState(false);
  const [problem, setProblem] = useState("");
  const from = useRef<{ x: number; y: number } | null>(null);
  const layer = useRef<HTMLDivElement>(null);
  const found = useRef<{ picture: string; quote: string | null } | null>(null);
  const body = () => view.current!.querySelector<HTMLElement>(".body")!;
  // It lies exactly on what can be drawn on.
  const [place, setPlace] = useState<React.CSSProperties>({});
  useEffect(() => {
    const look = () => {
      const [inner, outer] = [body().getBoundingClientRect(), view.current!.getBoundingClientRect()];
      setPlace({
        top: inner.top - outer.top - view.current!.clientTop,
        left: inner.left - outer.left - view.current!.clientLeft,
        width: inner.width,
        height: inner.height,
      });
    };
    look();
    const observer = new ResizeObserver(look);
    observer.observe(body());
    return () => observer.disconnect();
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);
  useEffect(() => {
    const leave = (event: KeyboardEvent) => {
      if (event.key !== "Escape" || event.isComposing) return;
      event.stopPropagation();
      onClose();
    };
    addEventListener("keydown", leave, true);
    return () => removeEventListener("keydown", leave, true);
  }, [onClose]);

  const at = (event: PointerEvent) => {
    const frame = layer.current!.getBoundingClientRect();
    return { x: Math.min(frame.width, Math.max(0, event.clientX - frame.left)), y: Math.min(frame.height, Math.max(0, event.clientY - frame.top)) };
  };
  const take = async (box: Box) => {
    const frame = layer.current!.getBoundingClientRect();
    const seen = { ...box, left: box.left + frame.left, top: box.top + frame.top };
    // The drawing itself must not be in the picture.
    setPhase("take");
    try {
      await painted();
      const data = await cut(await api.capture(), seen);
      const now = Date.now() / 1000;
      const name = `Vùng khoanh ${day(now).replaceAll("/", "-")} ${clock(now).replace(":", ".")}`;
      found.current = { picture: await api.pastePicture(folder, name, data), quote: under(body(), seen) || null };
      setPhase("ask");
    } catch (error) {
      setProblem(String(error));
      setBox(null);
      setPhase("draw");
    }
  };
  const give = async (text: string) => {
    setBusy(true);
    try {
      await onPicture(found.current!.picture, found.current!.quote, text);
      onClose();
    } catch (error) {
      setProblem(String(error));
      setBusy(false);
    }
  };
  const room = layer.current?.getBoundingClientRect();
  const below = box && room && box.top + box.height + FIELD.height > room.height;
  return (
    <div
      ref={layer}
      className="region"
      data-phase={phase}
      style={place}
      role="group"
      aria-label={t("Khoanh vùng")}
      onWheel={(event) => phase === "draw" && !from.current && body().scrollBy(event.deltaX, event.deltaY)}
      onPointerDown={(event) => {
        if (phase !== "draw" || event.button !== 0) return;
        event.preventDefault();
        event.currentTarget.setPointerCapture(event.pointerId);
        from.current = at(event);
        setProblem("");
        setBox(null);
      }}
      onPointerMove={(event) => from.current && setBox(spanned(from.current, at(event)))}
      onPointerUp={(event) => {
        if (!from.current) return;
        const box = spanned(from.current, at(event));
        from.current = null;
        if (box.width < SMALLEST || box.height < SMALLEST) return setBox(null);
        setBox(box);
        void take(box);
      }}
      onPointerCancel={() => {
        from.current = null;
        setBox(null);
      }}
    >
      {box && <div className="marked" style={box} />}
      {!box && <p className="hint">{t("Kéo chuột để khoanh chỗ cần hỏi hoặc sửa. Esc để thôi.")}</p>}
      {problem && <Problem onClose={() => setProblem("")}>{problem}</Problem>}
      {phase === "ask" && box && room && (
        <form
          className="ask noting"
          style={{
            top: below ? Math.max(8, box.top - FIELD.height) : box.top + box.height + 8,
            left: Math.max(8, Math.min(box.left, room.width - FIELD.width - 8)),
          }}
          onSubmit={(event) => {
            event.preventDefault();
            if (text.trim() && !busy) void give(text.trim());
          }}
        >
          <textarea
            aria-label={t("Yêu cầu cho vùng này")}
            autoFocus
            rows={2}
            placeholder={t("Cần hỏi hoặc sửa gì ở vùng này?")}
            value={text}
            onChange={(event) => setText(event.target.value)}
            onKeyDown={(event) => {
              if (event.nativeEvent.isComposing || event.key !== "Enter" || event.shiftKey) return;
              event.preventDefault();
              event.currentTarget.form!.requestSubmit();
            }}
          />
          <div className="actions">
            <button className="primary" disabled={!text.trim() || busy}>
              {t("Gửi cho AI")}
            </button>
            <button type="button" disabled={busy} title={t("Để viết thêm hoặc đính kèm thêm trước khi gửi")} onClick={() => void give("")}>
              {t("Đưa vào tin nhắn")}
            </button>
          </div>
        </form>
      )}
    </div>
  );
}

/** Waits until what was changed is on the screen. */
const painted = () => new Promise<void>((resolve) => requestAnimationFrame(() => requestAnimationFrame(() => setTimeout(resolve, 60))));

/** Cuts a part out of a picture of the whole window. Returns it as PNG in Base64. */
async function cut(whole: string, { left, top, width, height }: Box): Promise<string> {
  const image = new Image();
  image.src = `data:image/png;base64,${whole}`;
  await image.decode();
  // The picture has as many pixels as the screen, which can be more than the page counts.
  const scale = image.width / innerWidth;
  const canvas = document.createElement("canvas");
  canvas.width = Math.round(width * scale);
  canvas.height = Math.round(height * scale);
  canvas.getContext("2d")!.drawImage(image, -Math.round(left * scale), -Math.round(top * scale));
  return canvas.toDataURL("image/png").split(",")[1]!;
}

/** The text in a region. */
function under(body: HTMLElement, { left, top, width, height }: Box): string {
  const texts = document.createTreeWalker(body, NodeFilter.SHOW_TEXT);
  const range = document.createRange();
  let found = "";
  while (found.length < LONGEST && texts.nextNode()) {
    const node = texts.currentNode;
    if (!node.textContent?.trim()) continue;
    range.selectNodeContents(node);
    const inside = [...range.getClientRects()].some((one) => one.left < left + width && one.right > left && one.top < top + height && one.bottom > top);
    if (inside) found += `${node.textContent.trim()} `;
  }
  return found.replace(/\s+/g, " ").trim().slice(0, LONGEST);
}
