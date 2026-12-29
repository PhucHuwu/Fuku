// A PDF as the reader sees it, page by page.
import { t } from "../i18n";
import type { PDFDocumentProxy, PDFPageProxy } from "pdfjs-dist";
import worker from "../pdf-worker?worker&url";
import { memo, useCallback, useContext, useEffect, useRef, useState } from "react";
import { type Preview } from "../api";
import { rangesWith } from "../find";
import { citedPlace, type Citation, type Cited } from "../logic";
import { Icon, Problem, Spinner, type Item } from "../ui";
import { Note, useStrip } from "../strip";
import { Finding } from "./Find";
import { Pager, usePages } from "./Pager";
import { SCROLLER, useNear } from "./Pages";

const load = async () => {
  // The legacy build also works in older web views.
  const reader = await import("pdfjs-dist/legacy/build/pdf.mjs");
  reader.GlobalWorkerOptions.workerSrc = worker;
  return reader;
};

type Size = { width: number; height: number };
type Loaded = { pdf: PDFDocumentProxy; sizes: Size[]; sources: string[]; notices: string[] };

async function open(made: Promise<Made>): Promise<Loaded | string[]> {
  const [reader, { pdf: data, sources = [], problems = [], notices = [] }] = await Promise.all([load(), made]);
  if (!data) return problems;
  const bytes = Uint8Array.from(atob(data), (char) => char.charCodeAt(0));
  const pdf = await reader.getDocument({ data: bytes, isOffscreenCanvasSupported: "OffscreenCanvas" in window }).promise;
  const pages = await Promise.all(Array.from({ length: pdf.numPages }, (_, index) => pdf.getPage(index + 1)));
  const sizes = pages.map((page) => {
    const { width, height } = page.getViewport({ scale: 1 });
    return { width, height };
  });
  return { pdf, sizes, sources, notices };
}

/** A PDF in Base64. The rest is about documents that Fuku makes. */
export type Made = Pick<Preview, "pdf"> & Partial<Preview>;

type Props = {
  /** Has to stay the same as long as the PDF does. */
  source: () => Promise<Made>;
  onCite?: (citation: Citation) => void;
  onHeadings?: (headings: Item[]) => void;
  /** Missing for what nobody corrects, such as old versions. */
  onRepair?: (problems: string[]) => void;
  /** What the user is brought to. It has to stay the same as long as it says the same. */
  cited?: Cited;
};

export function Pdf({ source, onCite, onHeadings, onRepair, cited }: Props) {
  const [loaded, setLoaded] = useState<Loaded | null>(null);
  /** What is wrong in the document, for the agent. */
  const [problems, setProblems] = useState<string[]>([]);
  /** What went wrong in the app, for the user. */
  const [failure, setFailure] = useState("");
  const [busy, setBusy] = useState(true);
  const box = useRef<HTMLDivElement>(null);
  const { width, zoom, setZoom, current } = usePages(box, loaded);
  const latest = useRef({ onCite, onHeadings });
  latest.current = { onCite, onHeadings };

  // The pages stay until there are new ones, so nothing jumps while the agent is writing.
  useEffect(() => {
    let wanted = true;
    setBusy(true);
    open(source())
      .then((found) => {
        if (!wanted) return void (Array.isArray(found) || found.pdf.loadingTask.destroy());
        setFailure("");
        setProblems(Array.isArray(found) ? found : []);
        if (!Array.isArray(found)) setLoaded(found);
      })
      .catch((error) => wanted && setFailure(String(error)))
      .finally(() => wanted && setBusy(false));
    return () => void (wanted = false);
  }, [source]);
  useEffect(() => () => void loaded?.pdf.loadingTask.destroy(), [loaded]);

  useSteadySelection();

  const scroller = () => box.current!.closest(SCROLLER)!;
  const pages = () => [...box.current!.querySelectorAll<HTMLElement>(".page-sheet")];
  const goTo = useCallback(async ({ pdf }: Loaded, target: unknown) => {
    const place = typeof target === "string" ? await pdf.getDestination(target) : (target as unknown[] | null);
    if (!place) return;
    const index = await pdf.getPageIndex(place[0] as Parameters<PDFDocumentProxy["getPageIndex"]>[0]);
    const element = pages()[index];
    if (!element) return;
    const view = (await pdf.getPage(index + 1)).getViewport({ scale: 1 });
    const [, top = 0] = typeof place[3] === "number" ? view.convertToViewportPoint(Number(place[2] ?? 0), place[3]) : [];
    scroller().scrollTo({ top: element.offsetTop + (Number(top) / view.height) * element.clientHeight - 14 });
  }, []);

  useEffect(() => {
    if (!loaded) return;
    let wanted = true;
    type Outline = NonNullable<Awaited<ReturnType<PDFDocumentProxy["getOutline"]>>>;
    const flat = (entries: Outline, level: number): Item[] =>
      entries.flatMap(({ title, dest, items }) => [{ text: title, level, act: () => void goTo(loaded, dest) }, ...flat(items as Outline, level + 1)]);
    void loaded.pdf.getOutline().then((outline) => wanted && latest.current.onHeadings?.(flat(outline ?? [], 0)));
    return () => void (wanted = false);
  }, [loaded, goTo]);

  const wanted = cited?.page ?? null;
  useEffect(() => {
    if (loaded && wanted && width > 0) pages()[wanted - 1]?.scrollIntoView({ block: "start" });
  }, [loaded, cited, wanted, width > 0]);

  const follow = useCallback(
    (target: unknown) => {
      if (!loaded) return;
      const cited = citedPlace(target, loaded.sources);
      if (cited) latest.current.onCite?.(cited);
      else void goTo(loaded, target);
    },
    [loaded, goTo],
  );

  const strip = useStrip();
  const wrong = loaded ? t("Bản mới còn lỗi nên bên dưới vẫn là bản dựng được trước đó.") : t("Tài liệu còn lỗi nên chưa dựng được PDF.");
  const details = problems.slice(0, 5).map((problem) => <li key={problem}>{problem}</li>);

  return (
    <div className="paged" ref={box}>
      {failure && <Problem>{failure}</Problem>}
      {loaded && strip && problems.length > 0 && (
        <Note name="problem" icon="warning" tone="bad" label={t("Bản mới còn lỗi")} brief="" title={wrong}>
          <strong>{wrong}</strong>
          <details className="technical">
            <summary>{t("Chi tiết kỹ thuật")}</summary>
            <ul>{details}</ul>
          </details>
          {onRepair && (
            <div className="actions">
              <button className="primary" onClick={() => onRepair(problems)}>
                {t("Nhờ AI sửa")}
              </button>
            </div>
          )}
        </Note>
      )}
      {!(loaded && strip) && problems.length > 0 && (
        <div className="notice problem" role="alert">
          <Icon name="warning" />
          <div>
            {wrong}
            <details className="technical">
              <summary>{t("Chi tiết kỹ thuật")}</summary>
              <ul>{details}</ul>
            </details>
          </div>
          {onRepair && <button onClick={() => onRepair(problems)}>{t("Nhờ AI sửa")}</button>}
        </div>
      )}
      {loaded && loaded.notices.length > 0 && strip && (
        <Note name="hints" icon="info" label={t("{0} lưu ý", loaded.notices.length)} brief={loaded.notices.length} title={loaded.notices.join("\n")}>
          {loaded.notices.map((notice) => (
            <p key={notice}>{notice}</p>
          ))}
        </Note>
      )}
      {!strip &&
        loaded?.notices.map((notice) => (
          <div key={notice} className="notice" role="status">
            <Icon name="info" />
            <div>{notice}</div>
          </div>
        ))}
      {!loaded && busy && (
        <p className="muted making" role="status">
          <Spinner /> {t("Đang dựng PDF…")}
        </p>
      )}
      {loaded &&
        width > 0 &&
        loaded.sizes.map((size, index) => (
          <Page key={index} pdf={loaded.pdf} number={index + 1} size={size} width={width} marked={wanted === index + 1 ? cited!.texts : null} onFollow={follow} />
        ))}
      {loaded && (
        <Pager zoom={zoom} onZoom={setZoom}>
          {busy && <Spinner />}
          <span>{t("Trang {0}/{1}", Math.min(current, loaded.sizes.length), loaded.sizes.length)}</span>
        </Pager>
      )}
    </div>
  );
}

type PageProps = {
  pdf: PDFDocumentProxy;
  number: number;
  size: Size;
  width: number;
  /** Texts that the user is brought to. */
  marked: string[] | null;
  onFollow: (target: unknown) => void;
};

/** Drawn when it comes near, and again when its size changes. The text comes earlier when the user looks for something. */
const Page = memo(function Page({ pdf, number, size, width, marked, onFollow }: PageProps) {
  const sheet = useRef<HTMLDivElement>(null);
  const near = useNear(sheet);
  const needed = useContext(Finding) || near;
  const drawn = useRef<PDFDocumentProxy | null>(null);
  const brought = useRef<string[] | null>(null);
  const read = useRef<PDFDocumentProxy | null>(null);
  useEffect(() => {
    if (!needed || (!near && read.current === pdf)) return;
    let stop = () => {};
    const draw = async () => {
      const page = await pdf.getPage(number);
      const parts = await paint(page, near ? width / size.width : null, onFollow, (cancel) => (stop = cancel));
      if (!parts) return;
      sheet.current?.replaceChildren(...parts);
      if (marked && sheet.current) {
        mark(sheet.current, marked);
        if (brought.current !== marked) sheet.current.querySelector(".chosen")?.scrollIntoView({ block: "center" });
        brought.current = marked;
      }
      read.current = pdf;
      if (near) drawn.current = pdf;
    };
    // While the user moves the edge of the preview, the old picture is stretched.
    const timer = setTimeout(() => void draw().catch(() => undefined), drawn.current === pdf ? 200 : 0);
    return () => {
      clearTimeout(timer);
      stop();
    };
  }, [near, needed, pdf, number, size.width, width, marked, onFollow]);
  const scale = { "--total-scale-factor": width / size.width, "--scale-round-x": "1px", "--scale-round-y": "1px" } as React.CSSProperties;
  return <div className="page-sheet" ref={sheet} style={{ width, height: (width * size.height) / size.width, ...scale }} />;
});

/** Marks some of the text on a page. */
function mark(sheet: HTMLElement, texts: string[]) {
  const frame = sheet.getBoundingClientRect();
  const places = new Map<string, HTMLElement>();
  for (const range of rangesWith(sheet.querySelector(".textLayer")!, texts, true)) {
    for (const { left, top, width, height } of range?.getClientRects() ?? []) {
      const place = [(left - frame.left) / frame.width, (top - frame.top) / frame.height, width / frame.width, height / frame.height];
      const [x, y, wide, high] = place.map((share) => `${(share * 100).toFixed(2)}%`) as [string, string, string, string];
      const one = document.createElement("div");
      one.className = "chosen";
      Object.assign(one.style, { left: x, top: y, width: wide, height: high });
      // A word and its letters have the same place.
      places.set(`${x} ${y} ${wide}`, one);
    }
  }
  sheet.append(...places.values());
}

/** The picture, the text that can be selected above it, and the links. Without a scale, only the text. Nothing when it was cancelled. */
async function paint(
  page: PDFPageProxy,
  scale: number | null,
  onFollow: (target: unknown) => void,
  onStart: (cancel: () => void) => void,
): Promise<HTMLElement[] | null> {
  const { TextLayer } = await load();
  const text = document.createElement("div");
  text.className = "textLayer";
  const plain = page.getViewport({ scale: 1 });
  const layer = new TextLayer({ textContentSource: page.streamTextContent({ includeMarkedContent: true }), container: text, viewport: plain });
  let cancelled = false;
  if (scale === null) {
    onStart(() => {
      cancelled = true;
      layer.cancel();
    });
    await layer.render();
    return cancelled ? null : [text];
  }
  const viewport = page.getViewport({ scale: scale * devicePixelRatio });
  const canvas = document.createElement("canvas");
  canvas.width = Math.round(viewport.width);
  canvas.height = Math.round(viewport.height);
  const picture = page.render({ canvas, viewport });
  onStart(() => {
    cancelled = true;
    picture.cancel();
    layer.cancel();
  });
  const [annotations] = await Promise.all([page.getAnnotations(), picture.promise, layer.render()]);
  if (cancelled) return null;
  const end = document.createElement("div");
  end.className = "endOfContent";
  text.append(end);
  type Link = { subtype: string; rect: number[]; dest?: unknown; url?: string };
  const links = (annotations as Link[])
    .filter((one) => one.subtype === "Link")
    .map(({ rect, dest, url }) => {
      const [left, bottom, right, top] = rect as [number, number, number, number];
      const [x1, y1] = plain.convertToViewportPoint(left, bottom) as [number, number];
      const [x2, y2] = plain.convertToViewportPoint(right, top) as [number, number];
      // Links do not lead out of the app, as in the other documents.
      const link = document.createElement(dest ? "button" : "span");
      link.className = "link";
      link.title = url ?? (typeof dest === "string" && dest.startsWith("cite-") ? t("Xem nguồn") : t("Tới mục này"));
      Object.assign(link.style, {
        left: `${(Math.min(x1, x2) / plain.width) * 100}%`,
        top: `${(Math.min(y1, y2) / plain.height) * 100}%`,
        width: `${(Math.abs(x2 - x1) / plain.width) * 100}%`,
        height: `${(Math.abs(y2 - y1) / plain.height) * 100}%`,
      });
      if (dest) link.addEventListener("click", () => onFollow(dest));
      return link;
    });
  return [canvas, text, ...links];
}

/** Without this, a selection jumps over the whole page as soon as the mouse is between two words: the web view then
    takes the last element of the page. So an empty element that covers the page follows the end of the selection. */
function useSteadySelection() {
  useEffect(() => {
    let before: Range | null = null;
    const reset = () => {
      for (const end of document.querySelectorAll<HTMLElement>(".textLayer .endOfContent")) {
        end.closest(".textLayer")!.append(end);
        end.classList.remove("active");
      }
    };
    const change = () => {
      const selection = getSelection();
      const range = selection?.rangeCount ? selection.getRangeAt(0) : null;
      if (!range || range.collapsed) return;
      const fromStart = before && (range.compareBoundaryPoints(Range.END_TO_END, before) === 0 || range.compareBoundaryPoints(Range.START_TO_END, before) === 0);
      before = range.cloneRange();
      const node = fromStart ? range.startContainer : range.endContainer;
      const word = node instanceof Text ? node.parentElement : (node as HTMLElement);
      const end = word?.closest(".textLayer")?.querySelector<HTMLElement>(".endOfContent");
      if (!end || word === end || word!.classList.contains("textLayer")) return;
      end.classList.add("active");
      word!.parentElement!.insertBefore(end, fromStart ? word : word!.nextSibling);
    };
    document.addEventListener("selectionchange", change);
    document.addEventListener("pointerup", reset);
    return () => {
      document.removeEventListener("selectionchange", change);
      document.removeEventListener("pointerup", reset);
    };
  }, []);
}
