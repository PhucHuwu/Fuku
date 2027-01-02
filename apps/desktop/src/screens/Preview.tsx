import { t } from "../i18n";
import * as kept from "../kept";
import { askWhere, changeSettings, loadSettings } from "../settings";
import { useCallback, useContext, useEffect, useLayoutEffect, useMemo, useRef, useState, type MouseEvent, type RefObject } from "react";
import { flushSync } from "react-dom";
import {
  api,
  type Comment,
  type Deck,
  type Document,
  type DocumentPaper,
  type Heading,
  type Message,
  type Verdict,
  type NewComment,
  type Point,
  type Stage,
} from "../api";
import { Large } from "../Closer";
import { Ask, Drawable, Repair } from "../Diagram";
import { flash, isAbout, rangesWith, REVEAL, reveal, seek, spotAbout, type Spot } from "../find";
import { Editor } from "../doc/Editor";
import type { Start } from "../doc/editing";
import { clock, exportName, fileName, inOrder, orOld, sheets, splitName, stageName, when, type Citation } from "../logic";
import { spotsOf, useMarks, type Edits } from "../marks";
import { chaptersOf, withWays, type Chapter } from "../paper";
import { QUICK } from "../quick";
import { Note, WithNotes } from "../strip";
import { copy, copyRich, Dialog, FileIcon, Icon, Menu, NameInput, Problem, Rich, selected, SheetTabs, Spinner, useContextMenu, type Item } from "../ui";
import { edits, moveUnfinished, placeOf } from "../unfinished";
import { AskReview, REVIEW } from "./AskReview";
import { ForReview, type Review } from "./ForReview";
import { ChartLook, TableChart } from "./Charting";
import { Cover } from "./Cover";
import { HandOver } from "./HandOver";
import { EditedNotice, ProposedNotice, useEdited } from "./Edited";
import { Facts, stages } from "./Facts";
import { FileView } from "./FileView";
import { Finding } from "./Find";
import { History } from "./History";
import { Comments, Sources, Stale } from "./Notices";
import { Compare } from "./Compare";
import { Pdf } from "./Pdf";
import { OpenPoints, Points } from "./Points";
import { Region } from "./Region";
import { Returned, wayBack } from "./Returned";
import { Ready } from "./Ready";
import { WordView } from "./WordView";
import { Slides } from "./Slides";

export type Shown =
  /** `about` leads to a chapter, or to the row of a table, and `point` to something open. */
  | { kind: "document"; name: string; version: number | null; about?: { id: string; name: string }; point?: Pick<Point, "place" | "text"> }
  | { kind: "file"; path: string; first?: number; last?: number; from?: Shown };

const KINDS: Record<string, string> = { ".docx": "Word", ".xlsx": "Excel", ".pptx": "PowerPoint", ".pdf": "PDF" };
/** Files that open in a program that everybody has. */
const OPENS = /\.(docx|xlsx|pptx|pdf|html)$/;

type Props = {
  folder: string;
  shown: Shown;
  /** The conversations of the project. */
  talks: Heading[];
  /** Leads to words in a conversation. */
  onTalk: (id: string, words: string) => void;
  change: number;
  onChange: () => Promise<unknown>;
  onShow: (shown: Shown | null) => void;
  onQuote: (text: string) => void;
  /** Looks for words in what is shown. */
  onFind: () => void;
  /** Puts a request to the AI in the message box, and changes whether documents are written in LaTeX. */
  onAsk: (text: string, professional?: boolean) => void;
  onDecide: (name: string, version: number, verdict: Verdict, text?: string) => Promise<void>;
  /** Sends a request to the AI right away. */
  onSend: (text: string, more?: Partial<Message>) => Promise<void>;
  /** Looks for words in the whole project. */
  onSearch: (words: string) => void;
  /** A picture of a part of the preview, with the text in it. Without a request it only waits in the message box. */
  onPicture: (picture: string, quote: string | null, text: string) => Promise<void>;
  /** Leads to the page with everything that was written for old requirements. */
  onStale: () => void;
  /** Leads to the page about traceability, or to the one with contradictions. */
  onPage: (page: "trace" | "conflicts") => void;
  /** Lets the AI look for contradictions in the project. */
  onContradictions: () => void;
  /** Tells what was done, and how to take it back. */
  onUndo: (text: string, act: () => Promise<unknown>) => void;
  /** Whether the preview has taken the place of the conversation. */
  expanded: boolean;
  onExpand: (expanded: boolean) => void;
};
type ViewProps = Props & { onRegion: () => void };

/** What opens when it is pressed, and where it does something else. The style sheet has the same. */
const PICTURES = ".body :is(img, .shape:has(img))";
const NOT_PICTURES = "button, dialog, .editor, .closer";

export function Preview(props: Props) {
  const { shown, folder, onPicture } = props;
  const view = useRef<HTMLElement>(null);
  const [drawing, setDrawing] = useState(false);
  const what = JSON.stringify(shown);
  useEffect(() => setDrawing(false), [what]);
  const stop = useCallback(() => setDrawing(false), []);
  /** A picture that stands in a document or a file. Diagrams have their own. */
  const [closer, setCloser] = useState<{ address: string; text: string } | null>(null);
  const look = ({ target }: MouseEvent) => {
    const element = target as Element;
    if (!element.closest(PICTURES) || element.closest(NOT_PICTURES)) return;
    // The line around a picture on a page lies above it.
    const picture = element.closest("img") ?? element.closest(".shape")!.querySelector("img")!;
    setCloser({ address: picture.src, text: picture.alt });
  };
  // Some views have nothing to draw on.
  const onRegion = () => setDrawing((drawing) => !drawing && Boolean(view.current?.querySelector(".body")));
  return (
    <aside className="preview" aria-label={t("Xem trước")} ref={view} onClick={look}>
      {shown.kind === "document" ? (
        <DocumentView key={shown.name} {...props} shown={shown} onRegion={onRegion} />
      ) : (
        <FileView key={shown.path} folder={folder} shown={shown} onShow={props.onShow} onFind={props.onFind}>
          <DrawRegion onRegion={onRegion} />
          <Corner {...props} />
        </FileView>
      )}
      {drawing && <Region folder={folder} view={view} onPicture={onPicture} onClose={stop} />}
      {closer && <Large title={closer.text || t("Hình")} {...closer} onClose={() => setCloser(null)} />}
    </aside>
  );
}

function Corner({ expanded, onExpand, onShow }: Pick<Props, "expanded" | "onExpand" | "onShow">) {
  const text = expanded ? t("Thu khung xem lại") : t("Mở rộng khung xem");
  return (
    <span className="corner">
      <button className="icon" aria-label={text} title={text} onClick={() => onExpand(!expanded)}>
        <Icon name={expanded ? "reduce" : "expand"} />
      </button>
      <button className="icon" aria-label={t("Đóng xem trước")} title={t("Đóng")} onClick={() => onShow(null)}>
        <Icon name="close" />
      </button>
    </span>
  );
}

function DrawRegion({ onRegion }: { onRegion: () => void }) {
  return (
    <button className="icon" aria-label={t("Khoanh vùng")} title={t("Khoanh vùng để hỏi AI")} onClick={onRegion}>
      <Icon name="region" />
    </button>
  );
}

type Mode = "read" | "edit" | "compare" | "check" | "points";

/** Whether the user has read that sources are not exported. */
const TOLD = "sourcesTold";

/** Versions whose open points the user has put off. */
const putOff = new Set<string>();

/** The text at the top of what is in sight, and how far down that is, with 1 for the end. */
function lineInSight(body: HTMLElement): [string, number] {
  const top = body.getBoundingClientRect().top;
  const lines = body.querySelectorAll<HTMLElement>("p, li, tr, .line:not(td .line), h1, h2, h3, h4, h5, h6, .textLayer span");
  // On pages of Word, headers and the table of contents are not in the text.
  const own = (one: HTMLElement) => !one.closest(".paged") || Boolean(one.dataset.lines);
  const line = [...lines].find((one) => own(one) && one.getBoundingClientRect().top >= top && one.textContent);
  // The number of a heading is no part of its text.
  const number = line?.querySelector(".label")?.textContent ?? "";
  return [line?.textContent.slice(number.length).trim() ?? "", body.scrollTop / body.scrollHeight];
}

function DocumentView({
  folder,
  shown,
  talks,
  onTalk,
  change,
  onChange,
  onShow,
  onQuote,
  onAsk,
  onSend,
  onSearch,
  onFind,
  onRegion,
  onStale,
  onPage,
  onContradictions,
  onUndo,
  expanded,
  onExpand,
  onDecide,
}: ViewProps & { shown: Extract<Shown, { kind: "document" }> }) {
  const { name, version, about, point } = shown;
  const finding = useContext(Finding);
  const [document, setDocument] = useState<Document | null>(null);
  /** The slides of the document, if it has any. */
  const [deck, setDeck] = useState<Deck | null>(null);
  const [problem, setProblem] = useState("");
  const [exported, setExported] = useState("");
  const [handing, setHanding] = useState(false);
  const [sending, setSending] = useState(false);
  /** The user looks after the cover of the Word file. */
  const [covering, setCovering] = useState(false);
  const [again, setAgain] = useState(0);
  const [stem, end] = splitName(name);
  const excel = end === ".xlsx";
  const pdf = end === ".pdf";
  const slides = end === ".pptx";
  const word = !excel && !pdf && !slides;
  const [outline, setOutline] = useState<Item[]>([]);
  const place = placeOf(folder, name);
  const [mode, setMode] = useState<Mode>(edits.of(place) ? "edit" : "read");
  const [naming, setNaming] = useState(false);
  const paper = useRef<HTMLDivElement>(null);
  const body = useRef<HTMLDivElement>(null);
  const [comments, setComments] = useState<Comment[]>([]);
  const [points, setPoints] = useState<Point[]>([]);
  /** Finds what the user wants to see in the document, as soon as all of it is on the screen. */
  const [sought, setSought] = useState<{ find: (box: HTMLElement) => Spot | null } | null>(null);
  const { showSources, withSources } = loadSettings();
  const pages = useCallback(() => api.previewDocument(folder, name, version, showSources), [folder, name, version, document?.version, change, again, showSources]);
  /** What the user reads. */
  const text = (showSources ? null : document?.bare) ?? document?.text ?? "";
  /** The pages of the Word file, once they are there. An error leaves the text without pages. */
  const [paged, setPaged] = useState<DocumentPaper | null>(null);
  const [unpaged, setUnpaged] = useState("");
  /** The version and the text that the pages were made from. For a moment, the document is newer than its pages. */
  const [pagedOf, setPagedOf] = useState({ version: 0, text: "" });
  const shownVersion = document?.version;
  useEffect(() => {
    if (!word || shownVersion === undefined) return;
    let current = true;
    api.viewDocument(folder, name, version, showSources).then(
      (paper) => {
        if (!current) return;
        setUnpaged("");
        setPaged(orOld(withWays(paper)));
        setPagedOf({ version: shownVersion, text });
      },
      (error) => current && setUnpaged(String(error)),
    );
    return () => void (current = false);
  }, [folder, name, version, word, shownVersion, text, change, again, showSources]);
  const cite = useRef<(cited: Citation) => void>(() => undefined);
  cite.current = (cited) => onShow({ kind: "file", ...cited, from: shown });
  const trace = useMemo(() => ({ source: pagedOf.text.split("\n"), onCite: (cited: Citation) => cite.current(cited) }), [pagedOf]);
  const chapters = useMemo(() => (paged ? chaptersOf(paged, trace.source) : []), [paged, trace]);
  useEffect(() => {
    if (!word) return;
    const find = (lines: string) => (box: HTMLElement) => box.querySelector(`[data-lines="${lines}"]`);
    setOutline(chapters.map(({ lines, ...chapter }: Chapter) => ({ ...chapter, act: () => setSought({ find: find(lines) }) })));
  }, [word, chapters]);
  /** Whether the user knows that the sources they see stay in Fuku. */
  const [told, setTold] = useState(() => kept.load(TOLD, false));
  const tellNoMore = () => {
    kept.save(TOLD, true);
    setTold(true);
  };
  const turnSources = () => {
    changeSettings({ showSources: !showSources });
    // Whoever has found the button needs no hint.
    tellNoMore();
    setAgain((count) => count + 1);
  };
  const headingsOf = useRef<Item[]>([]);
  headingsOf.current = outline;
  useEffect(() => {
    if (!about) return;
    const find = (box: HTMLElement) => {
      const heading = headingsOf.current.find(({ text }) => (about.id ? isAbout(text, about.id) : text === about.name));
      if (!heading) return spotAbout(box, about);
      heading.act();
      return null;
    };
    setSought({ find });
    setMode((mode) => (mode === "edit" ? mode : "read"));
  }, [about]);
  const findPoint = ({ place, text }: Pick<Point, "place" | "text">) => {
    setSought({ find: (box) => seek(box, place.split(" · ")[0]!, text) });
    setMode((mode) => (mode === "edit" ? mode : "read"));
  };
  useEffect(() => {
    if (point) findPoint(point);
  }, [point]);
  const [asked, setAsked] = useState(false);
  /** The text is drawn once more without pages, as other programs want it. */
  const [copying, setCopying] = useState(false);
  const [code, setCode] = useState(false);
  const developer = loadSettings();
  const [reviewing, setReviewing] = useState(false);
  /** The user takes over what somebody has noted in a file. */
  const [bringing, setBringing] = useState(false);
  const [past, setPast] = useState(false);
  /** The lines of a table that becomes a chart, or of a chart that gets another look. */
  const [charting, setCharting] = useState<{ table: boolean; lines: [number, number] } | null>(null);
  const Charting = charting?.table ? TableChart : ChartLook;
  /** The line of something new, to be shown as soon as the document is there. */
  const fresh = useRef<number | null>(null);
  /** Where the user goes on writing. */
  const [start, setStart] = useState<Start | null>(null);
  /** The version to compare the newest one with, if it is not the one before. */
  const [since, setSince] = useState<number | null>(null);
  /** How far down the user was reading. */
  const read = useRef(0);
  const turn = (next: Mode) => {
    if (body.current && mode === "read") read.current = body.current.scrollTop;
    setMode(next);
  };
  useLayoutEffect(() => {
    const box = body.current;
    if (mode !== "read" || !box) return;
    const back = () => (box.scrollTop = read.current);
    back();
    if (read.current === 0 || !word) return;
    // Pages come a moment later.
    const observer = new MutationObserver(() => {
      if (!box.querySelector(".page-sheet")) return;
      observer.disconnect();
      back();
    });
    observer.observe(box, { childList: true, subtree: true });
    return () => observer.disconnect();
  }, [mode, word]);
  const edited = useEdited(folder, document);
  useMarks(body, comments, edited?.edits ?? null, excel || pdf || word, mode === "read" && document && (slides || pdf ? document : (paged ?? text)));
  const [follow] = useState(() => inOrder(setComments));
  useEffect(() => {
    follow(api.comments(folder, name)).catch(() => undefined);
  }, [folder, name, change, again, follow]);
  const note = (...changes: NewComment[]) => attempt(() => follow(api.changeComments(folder, name, changes)));

  // Read whenever the user opens the document, as there may be a version that this window does not know of.
  useEffect(() => {
    let current = true;
    Promise.all([api.document(folder, name, version), slides ? api.slides(folder, name, version, showSources) : null]).then(
      ([document, deck]) => {
        if (!current) return;
        setDocument(orOld(document));
        setDeck(orOld(deck));
        const line = fresh.current;
        fresh.current = null;
        if (line !== null) setSought({ find: (box) => spotsOf(box, [{ line, words: "" }], false)[0]! });
      },
      (error) => {
        if (current) setProblem(String(error));
      },
    );
    return () => void (current = false);
  }, [folder, shown, name, version, change, again, slides && showSources]);

  const old = document && document.version < document.latest;
  /** This is what the agent proposes. It cannot be worked with before the user has decided. */
  const proposed = document !== null && document.proposal === document.version;
  const still = old || proposed;
  useEffect(() => {
    if (!document || still) return setPoints([]);
    let current = true;
    api.openPoints(folder, name).then(
      (points) => current && setPoints(points),
      // It is only a hint.
      () => undefined,
    );
    return () => void (current = false);
  }, [folder, name, document, still]);
  useEffect(() => {
    const box = body.current;
    if (!sought || mode !== "read" || !document || !box) return;
    const look = () => {
      // The pages of a PDF are read one after the other.
      if (word && !unpaged && pagedOf.version !== document.version) return;
      const pages = [...box.querySelectorAll(".page-sheet")];
      if ((pdf || (word && !unpaged)) && (pages.length === 0 || pages.some((page) => !page.firstChild))) return;
      setSought(null);
      const spot = sought.find(box);
      if (!spot) return;
      reveal(spot);
      flash(spot);
    };
    // Another sheet can only be opened when this one is drawn.
    const wait = setTimeout(look);
    const observer = new MutationObserver(look);
    observer.observe(box, { childList: true, subtree: true });
    return () => {
      clearTimeout(wait);
      observer.disconnect();
    };
  }, [sought, mode, pdf, word, unpaged, pagedOf, document]);

  /** Returns whether it went well. */
  const attempt = async (work: () => Promise<unknown>) => {
    setProblem("");
    try {
      await work();
      return true;
    } catch (error) {
      setProblem(String(error));
      return false;
    }
  };
  /** `latest` is the number of the version that has just been made. */
  const exportIt = (sources: boolean, latest = document?.latest ?? 1, review?: Review) =>
    attempt(async () => {
      const called = exportName(loadSettings().exportName, name, version ?? latest, fileName(folder));
      const file = await askWhere(called, KINDS[end]!);
      if (!file) return;
      if (review) await api.exportReview(folder, name, version, sources, review.since, review.comments, file);
      else await api.exportDocument(folder, name, version, sources, file);
      setExported(file);
      if (loadSettings().openAfter) await api.openFile(file);
    });
  const exportCode = () =>
    attempt(async () => {
      const file = await askWhere(`${stem} (LaTeX).zip`, t("Mã LaTeX"));
      if (!file) return;
      await api.exportLatex(folder, name, version, file);
      setExported(file);
    });
  /** Asks the agent about the document right away. Returns whether that went well. */
  const send = (text: string, more?: Partial<Message>) => attempt(() => onSend(text, more));
  /** The words as they stand in the text. Lines of a PDF end where the paper does. */
  const joined = (text: string) => {
    if (pdf) return text.replace(/\s+/g, " ");
    // Labels of sources are not in the text.
    return word && paged ? text.replace(/ ?\[\d+, [^\]]+\]/g, (label) => (label.trim() in paged.labels ? "" : label)) : text;
  };
  const findEdit = (unit: number) => {
    const { places, latex } = edited!.edits;
    setSought({
      find: (box) =>
        spotsOf(
          box,
          places.filter((place) => place.unit === unit),
          latex,
        ).find((spot) => spot !== null) ?? null,
    });
  };
  const show = (version: number) => onShow({ kind: "document", name, version: version === document?.latest ? null : version });
  const newest = { kind: "document" as const, name, version: null };
  const edit = () => {
    if (!document) return;
    if (!edits.of(place)) edits.keep(place, { version: document.version, before: document.text, text: document.text });
    const box = body.current;
    if (box && mode === "read") {
      const [line, share] = lineInSight(box);
      setStart({ words: selected(box) || line, share });
    }
    turn("edit");
  };
  const decide = (verdict: Verdict, text?: string) =>
    attempt(async () => {
      await onDecide(name, document!.version, verdict, text);
      setMode("read");
    });
  const compare = (since: number | null) => {
    setSince(since);
    turn("compare");
  };
  /** The user has a new text without the agent. */
  const save = (text: string, version: number) =>
    attempt(async () => {
      await api.saveDocument(folder, name, version, text);
      edits.keep(place, null);
      setMode("read");
      setAgain((count) => count + 1);
      onShow(newest);
      await onChange();
    });
  /** Loads everything again after something was taken over, which the user can take back. */
  const took = async (text: string, back: () => Promise<unknown>) => {
    const load = async () => {
      setAgain((count) => count + 1);
      await onChange();
    };
    onUndo(text, () => back().then(load));
    onShow(newest);
    setMode("read");
    await load();
  };
  /** Puts a picture into the document that the user has made without the agent. */
  const draw = async (text: string, line: number, done: string) => {
    const back = await wayBack(folder, name);
    await api.saveDocument(folder, name, document!.version, text);
    setCharting(null);
    fresh.current = line;
    await took(`${done} ${name}`, back);
  };
  const drawable = useMemo(
    () => ({
      // A slide has no room for another picture.
      onTable: still || pdf || slides ? null : (lines: [number, number]) => setCharting({ table: true, lines }),
      onChart: still || pdf ? null : (lines: [number, number]) => setCharting({ table: false, lines }),
    }),
    [still, pdf, slides],
  );
  /** Writes what somebody has corrected into the document, without the agent. */
  const correct = (chosen: Comment[]) =>
    attempt(async () => {
      const back = await wayBack(folder, name);
      const count = await api.takeCorrections(folder, name, chosen);
      if (count > 0) await took(t("Đã sửa {0} chỗ trong {1}", count, name), back);
      if (count < chosen.length) throw t("{0} chỗ đã khác trong tài liệu nên chưa ghi được. Hãy gửi AI sửa các chỗ đó.", chosen.length - count);
    });
  const setStage = (stage: Stage | null) =>
    void attempt(async () => {
      await api.setStage(folder, name, stage);
      setAgain((count) => count + 1);
      await onChange();
    });
  const versions = async (): Promise<Item[]> => {
    const { versions } = await api.facts(folder, name);
    const { standing } = document!;
    const all = versions.toReversed().map(({ version, changed }) => ({
      text: t("Bản {0}", version),
      note: [changed > 0 && `${clock(changed)} ${when(changed)}`, standing?.stage === "approved" && standing.version === version && t("đã duyệt")]
        .filter(Boolean)
        .join(" · "),
      chosen: version === document!.version,
      act: () => show(version),
    }));
    return [...all, { group: t("Xem lại"), text: t("Lịch sử phiên bản"), icon: "history", act: () => setPast(true) }];
  };
  const restore = (version: number) =>
    attempt(async () => {
      setPast(false);
      await api.restoreDocument(folder, name, version);
      setAgain((count) => count + 1);
      setMode("read");
      onShow(newest);
      await onChange();
    });
  const rename = (stem: string | null) => {
    setNaming(false);
    if (!stem) return;
    void attempt(async () => {
      const next = stem + end;
      await api.renameDocument(folder, name, next);
      moveUnfinished(folder, name, next);
      onShow({ kind: "document", name: next, version: null });
      await onChange();
    });
  };
  const listed = points.filter((point) => !point.remark).length;
  const item = (when: unknown, item: Item): Item[] => (when ? [item] : []);
  const all: Item[] = [
    ...item(document && !still && mode !== "edit", { text: t("Tự sửa"), icon: "write", act: edit }),
    ...item(mode === "read" || mode === "edit", { text: t("Tìm trong tài liệu"), icon: "search", act: onFind }),
    ...item(mode === "read" && !pdf && !slides, {
      text: excel ? t("Chép cả sheet") : t("Chép cả tài liệu"),
      icon: "copy",
      act: () => (word ? setCopying(true) : void copyRich(body.current!.querySelector(".rich:not([hidden])")!)),
    }),
    ...item(document && !still, { group: t("Xem lại"), text: t("Nhờ AI review"), icon: "review", act: () => setReviewing(true) }),
    ...item(document && !still, { group: t("Xem lại"), text: t("Nhập góp ý từ file"), icon: "receive", act: () => setBringing(true) }),
    ...item(points.length > 0, { group: t("Xem lại"), text: t("Điểm cần xác nhận ({0})", points.length), icon: "question", act: () => turn("points") }),
    ...item(document && !still, { group: t("Xem lại"), text: t("Kiểm tra trước khi bàn giao"), icon: "inspect", act: () => turn("check") }),
    ...item(document, { group: t("Xem lại"), text: t("Lịch sử phiên bản"), icon: "history", act: () => setPast(true) }),
    ...item(document && document.latest > 1, { group: t("Xem lại"), text: t("So sánh các bản"), icon: "compare", act: () => compare(null) }),
    ...(document ? stages(document, listed, setStage) : []),
    { group: "File", text: t("Đổi tên"), icon: "edit", act: () => setNaming(true) },
    {
      group: "File",
      text: t("Nhân bản"),
      icon: "duplicate",
      act: () =>
        void attempt(async () => {
          onShow({ kind: "document", name: await api.duplicateDocument(folder, name), version: null });
          await onChange();
        }),
    },
    ...item(document, { group: "File", text: t("Thông tin"), icon: "info", act: () => setAsked(true) }),
  ];
  if (developer.developer && developer.showCode && document) all.push({ text: t("Xem mã nguồn"), icon: "code", act: () => setCode(true) });
  const items = proposed ? all.filter(({ icon }) => icon === "search" || icon === "copy") : all;
  const exports: Item[] = [
    ...item(document && !still && mode !== "edit", {
      text: t("Kiểm tra trước khi bàn giao"),
      note: t("Câu hỏi còn mở, nhận xét, mâu thuẫn, mã, test, chỗ viết chưa rõ"),
      icon: "inspect",
      act: () => turn("check"),
    }),
    // Customers do not have the files of the project.
    { text: withSources ? t("Xuất không kèm nguồn") : t("Xuất kèm nguồn"), icon: "export", act: () => void exportIt(!withSources) },
    ...item(word && document && !still, {
      text: t("Word để review"),
      note: t("Có comment và tracked changes. Nhận lại bằng Nhập góp ý từ file"),
      icon: "review",
      act: () => setSending(true),
    }),
    ...item(pdf, { text: t("Xuất mã LaTeX"), icon: "code", act: () => void exportCode() }),
    ...item(document && !still, {
      text: slides ? t("Mẫu PowerPoint của công ty") : excel ? t("Mẫu Excel của công ty") : pdf ? t("Bìa và mẫu trình bày") : t("Bìa và mẫu Word"),
      note: slides
        ? t("Dùng Slide Master, logo, màu và font của công ty")
        : excel
          ? t("Điền test case vào file kịch bản kiểm thử của công ty")
          : t("Bìa, file mẫu của công ty, lịch sử thay đổi, watermark"),
      icon: "cover",
      act: () => setCovering(true),
    }),
    ...item(!pdf && !slides, {
      text: t("Đưa sang công cụ khác"),
      note: end === ".xlsx" ? "Azure DevOps, TestRail, Xray, Jira, Gherkin, HTML" : "Jira, Azure Boards, Gherkin, HTML, Markdown",
      icon: "share",
      act: () => setHanding(true),
    }),
    ...item(!slides, {
      group: t("Viết lại thành"),
      text: t("Slide PowerPoint"),
      icon: "present",
      act: () => onAsk(t("Làm slide trình bày {0}.pptx từ {1}.", stem, name)),
    }),
    ...item(pdf || slides, {
      group: t("Viết lại thành"),
      text: t("Tài liệu Word"),
      icon: "word",
      act: () => onAsk(t("Viết lại {0} thành {1}.docx, giữ nguyên nội dung và nguồn.", name, stem), false),
    }),
    ...item(end === ".docx", {
      group: t("Viết lại thành"),
      text: t("Bản chuyên nghiệp (PDF)"),
      icon: "professional",
      act: () => onAsk(t("Viết lại {0} thành bản chuyên nghiệp {1}.pdf, giữ nguyên nội dung và nguồn.", name, stem), true),
    }),
  ];
  const headings = (): Item[] =>
    [...(paper.current?.querySelectorAll("h1, h2") ?? [])].map((heading) => ({
      text: heading.textContent ?? "",
      level: Number(heading.tagName[1]) - 1,
      act: () => void (heading.closest("section") ?? heading).scrollIntoView({ block: "start" }),
    }));

  return (
    <>
      <header className="wide">
        <FileIcon path={name} />
        {naming ? <NameInput value={stem} onDone={rename} /> : <strong title={name}>{name}</strong>}
        {proposed && <span className="tag warn">{t("Đề xuất")}</span>}
        {document?.standing && !proposed && (
          <Menu
            label={t("Trạng thái")}
            className={`tag ${document.standing.stage === "approved" ? (document.standing.version === document.latest ? "approved" : "late") : "warn"}`}
            items={[
              ...item(document.standing.stage === "approved" && document.standing.version !== document.latest, {
                text: t("Xem phần đã sửa từ khi duyệt"),
                icon: "compare",
                act: () => compare(document.standing!.version),
              }),
              ...stages(document, listed, setStage),
            ]}
          >
            {stageName(document.standing, document.latest)}
          </Menu>
        )}
        {document && document.latest > 1 && !proposed && mode === "read" && (
          <span className="versions">
            <button className="icon" aria-label={t("Bản trước")} disabled={document.version === 1} onClick={() => show(document.version - 1)}>
              <Icon name="back" />
            </button>
            <Menu label={t("Chọn bản")} className="quiet" items={versions}>
              {t("Bản {0}/{1}", document.version, document.latest)}
            </Menu>
            <button className="icon" aria-label={t("Bản sau")} disabled={!old} onClick={() => show(document.version + 1)}>
              <Icon name="forward" />
            </button>
          </span>
        )}
        {!excel && mode === "read" && document && (!pdf || outline.length > 0) && (
          <Menu label={t("Mục lục")} className="icon contents" items={slides ? headings : outline}>
            <Icon name="contents" />
          </Menu>
        )}
        {document?.bare != null && mode === "read" && (
          <button
            className="icon"
            aria-label={showSources ? t("Ẩn nguồn") : t("Hiện nguồn")}
            title={`${showSources ? t("Ẩn nguồn") : t("Hiện nguồn")}\n${withSources ? t("File xuất ra có kèm nguồn.") : t("File xuất ra không kèm nguồn.")}`}
            onClick={turnSources}
          >
            <Icon name={showSources ? "cited" : "uncited"} />
          </button>
        )}
        {document && mode === "read" && <DrawRegion onRegion={onRegion} />}
        <Menu label={t("Thêm việc với tài liệu")} items={items}>
          <Icon name="more" />
        </Menu>
        {!proposed && (
          <span className="split">
            <button
              className="primary"
              disabled={!document}
              title={withSources ? t("File xuất ra có kèm nguồn.") : t("File xuất ra không kèm nguồn.")}
              onClick={() => void exportIt(withSources)}
            >
              {t("Xuất")} {KINDS[end]}
            </button>
            <Menu label={t("Cách xuất khác")} className="primary" items={exports}>
              <Icon name="down" />
            </Menu>
          </span>
        )}
        <Corner expanded={expanded} onExpand={onExpand} onShow={onShow} />
      </header>
      <WithNotes>
        {code && (
          <Dialog title={t("Mã nguồn của {0}", name)} onClose={() => setCode(false)}>
            <pre className="source-code" tabIndex={0}>
              {document?.text}
            </pre>
            <div className="actions">
              <button className="primary" onClick={() => void copy(document?.text ?? "")}>
                {t("Chép")}
              </button>
              <button onClick={() => setCode(false)}>{t("Đóng")}</button>
            </div>
          </Dialog>
        )}
        {copying && <Copied text={text} onDone={() => setCopying(false)} />}
        {asked && document && (
          <Facts folder={folder} document={document} onShow={(path) => onShow({ kind: "file", path, from: shown })} onClose={() => setAsked(false)} />
        )}
        {reviewing && (
          <AskReview
            name={name}
            onSend={(text) => {
              setReviewing(false);
              void send(text, { skill: REVIEW });
            }}
            onClose={() => setReviewing(false)}
          />
        )}
        {sending && document && (
          <ForReview
            folder={folder}
            document={document}
            comments={comments.length}
            onExport={(review) => {
              setSending(false);
              void exportIt(withSources, document.latest, review);
            }}
            onClose={() => setSending(false)}
          />
        )}
        {covering && (
          <Cover
            folder={folder}
            name={name}
            onSaved={(back, exporting) => {
              setCovering(false);
              // The pages of a PDF look different even with the same text.
              setAgain((count) => count + 1);
              if (back) void took(t("Đã ghi thông tin mới vào {0}", name), back);
              if (exporting) void exportIt(withSources, document!.latest + (back ? 1 : 0));
            }}
            onClose={() => setCovering(false)}
          />
        )}
        {handing && (
          <HandOver
            folder={folder}
            name={name}
            version={version}
            onSaved={(file) => {
              setHanding(false);
              setExported(file);
            }}
            onClose={() => setHanding(false)}
          />
        )}
        {bringing && (
          <Returned
            folder={folder}
            name={name}
            onTaken={(text, back) => {
              setBringing(false);
              void took(text, back);
            }}
            onClose={() => setBringing(false)}
          />
        )}
        {charting && document && <Charting text={document.text} lines={charting.lines} sheet={excel} onSave={draw} onClose={() => setCharting(null)} />}
        {past && document && (
          <History
            folder={folder}
            document={document}
            talks={talks}
            onTalk={(id, words) => {
              setPast(false);
              onTalk(id, words);
            }}
            onOpen={(version) => {
              setPast(false);
              setMode("read");
              show(version);
            }}
            onCompare={(version) => {
              setPast(false);
              onShow(newest);
              compare(version);
            }}
            onRestore={(version) => void restore(version)}
            onClose={() => setPast(false)}
          />
        )}
        {problem && <Problem onClose={() => setProblem("")}>{problem}</Problem>}
        {exported && (
          <Note
            key={exported}
            name="saved"
            icon="check"
            tone="good"
            label={t("Đã lưu file")}
            title={t("Đã lưu {0}.", fileName(exported))}
            start
            close={{ label: t("Đóng thông báo"), act: () => setExported("") }}
          >
            <strong>{t("Đã lưu {0}.", fileName(exported))}</strong>
            <div className="actions">
              {OPENS.test(exported) && (
                <button className="primary" onClick={() => void attempt(() => api.openFile(exported))}>
                  {t("Mở file")}
                </button>
              )}
              <button onClick={() => void attempt(() => api.showFile(exported))}>{t("Mở thư mục")}</button>
            </div>
          </Note>
        )}
        {old && mode === "read" && (
          <Note name="old" icon="history" tone="warn" label={t("Bản cũ")} title={t("Đây là bản cũ. AI luôn sửa trên bản mới nhất.")}>
            <strong>{t("Đây là bản cũ. AI luôn sửa trên bản mới nhất.")}</strong>
            <div className="actions">
              <button className="primary" onClick={() => void restore(document.version)}>
                {t("Dùng lại bản này")}
              </button>
              <button onClick={() => setPast(true)}>{t("Lịch sử")}</button>
            </div>
          </Note>
        )}
        {document && mode === "edit" && (
          <Editor
            folder={folder}
            name={name}
            start={start}
            onSave={(text, version) => void save(text, version)}
            onCancel={() => {
              edits.keep(place, null);
              setProblem("");
              setMode("read");
            }}
          />
        )}
        {document && mode === "compare" && (
          <Compare
            folder={folder}
            document={document}
            since={since}
            onSave={(text, version) => void (proposed ? decide("accepted", text) : save(text, version))}
            onClose={() => {
              edited?.onSeen();
              setMode("read");
            }}
          />
        )}
        {document && mode === "check" && (
          <Ready
            folder={folder}
            name={name}
            change={`${change}|${document.version}|${comments.length}|${points.length}`}
            onAsk={onAsk}
            onLead={({ id, place, quote }) => (id ? onShow({ ...newest, about: { id, name: "" } }) : findPoint({ place, text: quote }))}
            onOpen={(matter) => {
              if (matter === "question" || matter === "assumed") return turn("points");
              if (matter === "comment") return turn("read");
              if (matter === "stale") return onStale();
              onPage(matter === "conflict" ? "conflicts" : "trace");
            }}
            onSearch={onContradictions}
            onClose={() => setMode("read")}
          />
        )}
        {document && mode === "points" && <Points folder={folder} name={name} points={points} onFind={findPoint} onSend={send} onClose={() => setMode("read")} />}
        {document?.bare != null && mode === "read" && showSources && !withSources && !told && !proposed && (
          <Note
            name="sources"
            icon="info"
            label={t("File xuất không kèm nguồn")}
            brief=""
            title={t("Nhãn nguồn chỉ hiện trong Fuku để bạn đối chiếu. File xuất ra không kèm nguồn.")}
            close={{ label: t("Đóng thông báo"), act: tellNoMore }}
          >
            <strong>{t("Nhãn nguồn chỉ hiện trong Fuku để bạn đối chiếu. File xuất ra không kèm nguồn.")}</strong>
            <div className="actions">
              <button onClick={turnSources}>{t("Ẩn nguồn")}</button>
            </div>
          </Note>
        )}
        {proposed && mode === "read" && (
          <ProposedNotice
            key={document.version}
            units={edited?.units ?? null}
            first={document.version === 1}
            onGo={findEdit}
            onOpen={() => compare(document.version - 1)}
            onDecide={(accepted) => void decide(accepted ? "accepted" : "rejected")}
          />
        )}
        {document && document.proposal !== null && !still && mode === "read" && (
          <Note
            name="proposal"
            icon="ask"
            tone="to-answer"
            label={t("Xem đề xuất")}
            title={t("AI đề xuất sửa tài liệu này và đang chờ bạn.")}
            act={() => onShow({ kind: "document", name, version: document.proposal })}
          />
        )}
        {document && !proposed && mode === "read" && edited && (
          <EditedNotice key={document.version} units={edited.units} onGo={findEdit} onOpen={() => compare(document.version - 1)} onClose={edited.onSeen} />
        )}
        {document && !proposed && mode === "read" && points.length > 0 && !putOff.has(`${place}\n${document.version}`) && (
          <OpenPoints
            place={place}
            points={points}
            onOpen={() => turn("points")}
            onClose={() => {
              putOff.add(`${place}\n${document.version}`);
              setPoints([...points]);
            }}
          />
        )}
        {document && !still && mode === "read" && (
          <Sources
            folder={folder}
            name={name}
            change={document}
            attempt={attempt}
            onAsk={onAsk}
            onShow={(file) => onShow({ ...file, from: shown })}
            onChange={() => {
              setAgain((count) => count + 1);
              void onChange();
            }}
            onConfirm={onChange}
          />
        )}
        {document && !still && mode === "read" && <Stale folder={folder} name={name} change={document} onOpen={onStale} />}
        {document && mode === "read" && (
          <Comments
            name={name}
            comments={comments}
            onChange={note}
            onFind={(quote) => setSought({ find: (box) => rangesWith(box, [quote])[0]! })}
            onTake={still ? undefined : correct}
            onSend={send}
          />
        )}
        {document && mode === "read" && (
          <Quotable
            body={body}
            onRegion={onRegion}
            onSearch={onSearch}
            onQuote={(text) => onQuote(joined(text))}
            onQuick={(quote, text) => void send(text, { quote: joined(quote) })}
            onNote={(quote, text) => void note([null, { quote: joined(quote), text }])}
          >
            <Drawable value={drawable}>
              <Repair value={old ? null : (text, quote) => void send(text, { quote })}>
                <Finding.Provider value={finding || sought !== null}>
                  {excel ? (
                    <Workbook text={text} edits={edited?.edits} onCite={(cited) => onShow({ kind: "file", ...cited, from: shown })} />
                  ) : pdf ? (
                    <Pdf
                      source={pages}
                      onCite={(cited) => onShow({ kind: "file", ...cited, from: shown })}
                      onHeadings={setOutline}
                      onRepair={
                        old
                          ? undefined
                          : (problems) => onAsk(t("Sửa các lỗi khiến {0} chưa dựng được PDF:\n{1}", name, problems.map((problem) => `- ${problem}`).join("\n")))
                      }
                    />
                  ) : slides ? (
                    deck && <Slides folder={folder} name={name} deck={deck} paper={paper} onCite={(cited) => onShow({ kind: "file", ...cited, from: shown })} />
                  ) : (
                    <>
                      {unpaged && (
                        <Note
                          name="pages"
                          icon="warning"
                          tone="warn"
                          label={t("Chưa chia trang")}
                          brief=""
                          title={t("Chưa dựng được các trang như trong Word. {0}", unpaged)}
                        >
                          <p>{t("Chưa dựng được các trang như trong Word. {0}", unpaged)}</p>
                        </Note>
                      )}
                      {unpaged ? (
                        <div className="paper rich">
                          <Written text={text} onCite={(cited) => cite.current(cited)} />
                        </div>
                      ) : paged ? (
                        <WordView file={paged} trace={trace} />
                      ) : (
                        <p className="loading">
                          <Spinner /> {t("Đang mở file…")}
                        </p>
                      )}
                    </>
                  )}
                </Finding.Provider>
              </Repair>
            </Drawable>
          </Quotable>
        )}
      </WithNotes>
    </>
  );
}

const Written = ({ text, onCite }: Parameters<typeof Rich>[0]) => <Rich text={text.replace(/^\[TOC\]$/gim, t("*(Mục lục được tạo khi xuất Word)*"))} onCite={onCite} />;

/** How long pictures may take until the text is copied without them, in milliseconds. */
const LONGEST_WAIT = 3000;

/** Draws a text out of sight and copies it. */
function Copied({ text, onDone }: { text: string; onDone: () => void }) {
  const box = useRef<HTMLDivElement>(null);
  const done = useRef(onDone);
  done.current = onDone;
  useEffect(() => {
    const start = Date.now();
    const look = () => {
      const { current } = box;
      const coming = current!.querySelector(".spinner") || [...current!.querySelectorAll(".diagram")].some((one) => !one.querySelector("img"));
      const drawn = !coming && [...current!.querySelectorAll("img")].every(({ complete }) => complete);
      if (!drawn && Date.now() - start < LONGEST_WAIT) return;
      clearInterval(wait);
      void copyRich(current!).finally(() => done.current());
    };
    const wait = setInterval(look, 50);
    return () => clearInterval(wait);
  }, []);
  return (
    <div className="paper rich aside-copy" aria-hidden="true" ref={box}>
      <Written text={text} onCite={() => undefined} />
    </div>
  );
}

function Workbook({ text, edits, onCite }: { text: string; edits: Edits | undefined; onCite: Parameters<typeof Rich>[0]["onCite"] }) {
  const all = sheets(text);
  const [chosen, setChosen] = useState(0);
  const at = Math.min(chosen, all.length - 1);
  const sheet = all[at];
  const finding = useContext(Finding);
  const book = useRef<HTMLDivElement>(null);
  // The user may be brought to another sheet.
  useEffect(() => {
    const grid = book.current!.querySelector(".grid")!;
    const show = ({ target }: Event) => {
      const at = [...grid.children].findIndex((one) => one.contains(target as Node));
      if (at >= 0) flushSync(() => setChosen(at));
    };
    grid.addEventListener(REVEAL, show);
    return () => grid.removeEventListener(REVEAL, show);
  }, []);
  const tabs = all.map(({ name, start }, index) => {
    const end = all[index + 1]?.start ?? Infinity;
    const changed = edits?.places.some(({ line }) => line > start && line < end);
    return {
      name: (
        <>
          {name}
          {changed && <i className="fresh-dot" />}
        </>
      ),
      title: changed ? t("AI vừa sửa ở đây") : undefined,
    };
  });
  return (
    <div className="workbook" ref={book}>
      <div className="grid">
        {all.map((one, index) => (
          <div key={index} className="rich" data-start={one.start} hidden={one !== sheet}>
            {(finding || one === sheet) && <Rich text={one.text} onCite={onCite} />}
          </div>
        ))}
      </div>
      {all.length > 1 && <SheetTabs tabs={tabs} chosen={at} onChoose={setChosen} />}
    </div>
  );
}

type QuotableProps = {
  body: RefObject<HTMLDivElement | null>;
  children: React.ReactNode;
  onQuote: (text: string) => void;
  /** Sends one of the usual requests about some words right away. */
  onQuick: (quote: string, ask: string) => void;
  onNote: (quote: string, text: string) => void;
  onRegion: () => void;
  onSearch: (words: string) => void;
};

/** What the buttons take, in pixels. */
const ROOM = { width: 336, height: 46 };

/** Lets the user select text, and ask about it or note something. */
function Quotable({ body: box, children, onQuote, onQuick, onNote, onRegion, onSearch }: QuotableProps) {
  const [picked, setPicked] = useState<{ text: string; top: number; left: number } | null>(null);
  /** The selection is gone while the user writes, but not what was selected. */
  const [note, setNote] = useState<string | null>(null);
  const writing = useRef(false);
  writing.current = note !== null;
  useLayoutEffect(() => {
    const look = () => {
      if (writing.current) return;
      const selection = getSelection();
      const text = selection?.toString().trim() ?? "";
      if (!text || !selection?.rangeCount || !box.current?.contains(selection.anchorNode)) return setPicked(null);
      const place = selection.getRangeAt(0).getBoundingClientRect();
      const frame = box.current.getBoundingClientRect();
      // Above the words when there is no room below them.
      const top = place.bottom + ROOM.height > frame.bottom && place.top - ROOM.height > frame.top ? place.top - ROOM.height : place.bottom + 6;
      setPicked({
        text,
        top: top - frame.top + box.current.scrollTop,
        left: Math.max(8, Math.min(place.left - frame.left, frame.width - ROOM.width)),
      });
    };
    document.addEventListener("selectionchange", look);
    return () => document.removeEventListener("selectionchange", look);
  }, [box]);
  const done = () => {
    setNote(null);
    setPicked(null);
    getSelection()?.removeAllRanges();
  };
  const keep = () => {
    if (picked && note?.trim()) onNote(picked.text, note);
    done();
  };
  const quick = (text: string): Item[] =>
    QUICK.map(({ ask, ...item }) => ({
      ...item,
      act: () => {
        onQuick(text, ask);
        done();
      },
    }));
  const quote = (text: string) => {
    onQuote(text);
    done();
  };
  const [showMenu, menu] = useContextMenu(t("Việc với đoạn đã chọn"), () => {
    const { text } = picked!;
    return [
      { text: t("Sao chép"), icon: "copy", act: () => void copy(text) },
      { text: t("Tìm trong cả dự án"), icon: "search", act: () => onSearch(text.replace(/\s+/g, " ")) },
      { text: t("Yêu cầu sửa"), icon: "skill", act: () => quote(text) },
      { text: t("Nhận xét"), icon: "comment", act: () => setNote("") },
      ...quick(text),
    ];
  });
  return (
    <div className="body" ref={box} onContextMenu={(event) => picked && note === null && showMenu(event)}>
      <Ask value={onQuote}>{children}</Ask>
      {menu}
      {picked && note === null && (
        <div className="ask" style={{ top: picked.top, left: picked.left }} onMouseDown={(event) => event.preventDefault()}>
          <button className="primary" onClick={() => quote(picked.text)}>
            {t("Yêu cầu sửa")}
          </button>
          <Menu label={t("Sửa nhanh")} title={t("AI sửa ngay, bạn không phải gõ")} className="" items={() => quick(picked.text)}>
            {t("Sửa nhanh")}
          </Menu>
          <button onClick={() => setNote("")}>{t("Nhận xét")}</button>
          <button
            className="icon"
            aria-label={t("Khoanh vùng")}
            title={t("Khoanh vùng để hỏi AI")}
            onClick={() => {
              done();
              onRegion();
            }}
          >
            <Icon name="region" />
          </button>
        </div>
      )}
      {picked && note !== null && (
        <div className="ask noting" style={{ top: picked.top, left: picked.left }}>
          <textarea
            aria-label={t("Nhận xét")}
            autoFocus
            rows={2}
            placeholder={t("Cần sửa gì ở đoạn này?")}
            value={note}
            onChange={(event) => setNote(event.target.value)}
            onKeyDown={(event) => {
              if (event.nativeEvent.isComposing) return;
              if (event.key === "Escape") done();
              if (event.key !== "Enter" || event.shiftKey) return;
              event.preventDefault();
              keep();
            }}
          />
          <div className="actions">
            <button className="primary" disabled={!note.trim()} onClick={keep}>
              {t("Lưu nhận xét")}
            </button>
            <button onClick={done}>{t("Hủy")}</button>
          </div>
        </div>
      )}
    </div>
  );
}
