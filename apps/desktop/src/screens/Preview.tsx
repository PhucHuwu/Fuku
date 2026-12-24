import { askWhere, loadSettings } from "../settings";
import { useCallback, useContext, useEffect, useLayoutEffect, useRef, useState, type RefObject } from "react";
import { flushSync } from "react-dom";
import { api, type Comment, type Document, type Reading } from "../api";
import { Ask } from "../Diagram";
import { REVEAL } from "../find";
import { exportName, fileName, isPicture, sheets, splitName } from "../logic";
import { FileIcon, Icon, Menu, NameInput, Picture, Problem, Rich, type Item } from "../ui";
import { Finding } from "./Find";
import { Comments, Sources, useMarks } from "./Notices";
import { Pdf } from "./Pdf";
import { Region } from "./Region";
import { Check, Compare, editOf, Editor, keepEdit, moveEdit, placeOf } from "./Review";

export type Shown = { kind: "document"; name: string; version: number | null } | { kind: "file"; path: string; first?: number; last?: number; from?: Shown };

const KINDS: Record<string, string> = { ".docx": "Word", ".xlsx": "Excel", ".pdf": "PDF" };

type Props = {
  folder: string;
  shown: Shown;
  documents: string[];
  change: number;
  onChange: () => Promise<unknown>;
  onShow: (shown: Shown | null) => void;
  onQuote: (text: string) => void;
  /** Looks for words in what is shown. */
  onFind: () => void;
  /** Puts a request to the AI in the message box, and changes whether documents are written in LaTeX. */
  onAsk: (text: string, professional?: boolean) => void;
  /** Sends a request to the AI right away. */
  onSend: (text: string) => Promise<void>;
  /** A picture of a part of the preview, with the text in it. Without a request it only waits in the message box. */
  onPicture: (picture: string, quote: string | null, text: string) => Promise<void>;
};
type ViewProps = Props & { onRegion: () => void };

export function Preview(props: Props) {
  const { shown, folder, onPicture } = props;
  const view = useRef<HTMLElement>(null);
  const [drawing, setDrawing] = useState(false);
  const what = JSON.stringify(shown);
  useEffect(() => setDrawing(false), [what]);
  const stop = useCallback(() => setDrawing(false), []);
  // Some views have nothing to draw on.
  const onRegion = () => setDrawing((drawing) => !drawing && Boolean(view.current?.querySelector(".body")));
  return (
    <aside className="preview" aria-label="Xem trước" ref={view}>
      {shown.kind === "document" ? (
        <DocumentView key={shown.name} {...props} shown={shown} onRegion={onRegion} />
      ) : (
        <FileView key={shown.path} {...props} shown={shown} onRegion={onRegion} />
      )}
      {drawing && <Region folder={folder} view={view} onPicture={onPicture} onClose={stop} />}
    </aside>
  );
}

function Close({ onShow }: { onShow: Props["onShow"] }) {
  return (
    <button className="icon" aria-label="Đóng xem trước" onClick={() => onShow(null)}>
      <Icon name="close" />
    </button>
  );
}

function DrawRegion({ onRegion }: { onRegion: () => void }) {
  return (
    <button className="icon" aria-label="Khoanh vùng" title="Khoanh vùng để hỏi AI" onClick={onRegion}>
      <Icon name="region" />
    </button>
  );
}

function DocumentView({
  folder,
  shown,
  documents,
  change,
  onChange,
  onShow,
  onQuote,
  onAsk,
  onSend,
  onFind,
  onRegion,
}: ViewProps & { shown: Extract<Shown, { kind: "document" }> }) {
  const { name, version } = shown;
  const [document, setDocument] = useState<Document | null>(null);
  const [problem, setProblem] = useState("");
  const [exported, setExported] = useState("");
  const [again, setAgain] = useState(0);
  const [stem, end] = splitName(name);
  const excel = end === ".xlsx";
  const pdf = end === ".pdf";
  const [outline, setOutline] = useState<Item[]>([]);
  const place = placeOf(folder, name);
  const [mode, setMode] = useState<"read" | "edit" | "compare" | "check">(editOf(place) ? "edit" : "read");
  const [naming, setNaming] = useState(false);
  const paper = useRef<HTMLDivElement>(null);
  const body = useRef<HTMLDivElement>(null);
  const [comments, setComments] = useState<Comment[]>([]);
  useMarks(body, comments, document);
  useEffect(() => {
    api.comments(folder, name).then(setComments, () => undefined);
  }, [folder, name]);
  const note = (comments: Comment[]) =>
    attempt(async () => {
      await api.saveComments(folder, name, comments);
      setComments(comments);
    });

  useEffect(() => {
    let current = true;
    api.document(folder, name, version).then(
      (document) => {
        if (current) setDocument(document);
      },
      (error) => {
        if (current) setProblem(String(error));
      },
    );
    return () => void (current = false);
  }, [folder, name, version, change, again]);

  const attempt = async (work: () => Promise<unknown>) => {
    setProblem("");
    try {
      await work();
    } catch (error) {
      setProblem(String(error));
    }
  };
  const withSources = loadSettings().sources;
  const exportIt = (sources: boolean) =>
    attempt(async () => {
      const called = exportName(loadSettings().exportName, name, version ?? document?.latest ?? 1, fileName(folder));
      const file = await askWhere(called, KINDS[end]!);
      if (!file) return;
      await api.exportDocument(folder, name, version, sources, file);
      setExported(file);
      if (loadSettings().openAfter) await api.openFile(file);
    });
  const exportCode = () =>
    attempt(async () => {
      const file = await askWhere(`${stem} (LaTeX).zip`, "Mã LaTeX");
      if (!file) return;
      await api.exportLatex(folder, name, version, file);
      setExported(file);
    });
  const show = (version: number) => onShow({ kind: "document", name, version: version === document?.latest ? null : version });
  const old = document && document.version < document.latest;
  const newest = { kind: "document" as const, name, version: null };
  const edit = () => {
    if (!document) return;
    if (!editOf(place)) keepEdit(place, { version: document.version, before: document.text, text: document.text });
    setMode("edit");
  };
  const rename = (stem: string | null) => {
    setNaming(false);
    if (!stem) return;
    void attempt(async () => {
      const next = stem + end;
      await api.renameDocument(folder, name, next);
      moveEdit(folder, name, next);
      onShow({ kind: "document", name: next, version: null });
      await onChange();
    });
  };
  const items: Item[] = [
    { text: "Kiểm tra tài liệu", icon: "inspect", act: () => setMode("check") },
    // Customers do not have the files of the project.
    { text: withSources ? "Xuất không kèm nguồn" : "Xuất kèm nguồn", icon: "export", act: () => void exportIt(!withSources) },
    ...(pdf
      ? [
          { text: "Xuất mã LaTeX", icon: "code" as const, act: () => void exportCode() },
          { text: "Chuyển sang Word", icon: "word" as const, act: () => onAsk(`Viết lại ${name} thành ${stem}.docx, giữ nguyên nội dung và nguồn.`, false) },
        ]
      : []),
    ...(end === ".docx"
      ? [
          {
            text: "Chuyển sang bản chuyên nghiệp",
            icon: "professional" as const,
            act: () => onAsk(`Viết lại ${name} thành bản chuyên nghiệp ${stem}.pdf, giữ nguyên nội dung và nguồn.`, true),
          },
        ]
      : []),
    { text: "Đổi tên", icon: "edit", act: () => setNaming(true) },
    {
      text: "Nhân bản",
      icon: "duplicate",
      act: () =>
        void attempt(async () => {
          onShow({ kind: "document", name: await api.duplicateDocument(folder, name), version: null });
          await onChange();
        }),
    },
  ];
  if (mode === "read") items.unshift({ text: "Tìm trong tài liệu", icon: "search", act: onFind });
  if (document && document.latest > 1) items.unshift({ text: "So sánh các bản", icon: "compare", act: () => setMode("compare") });
  if (document && !old) items.unshift({ text: "Tự sửa", icon: "write", act: edit });
  const headings = (): Item[] =>
    [...(paper.current?.querySelectorAll("h1, h2, h3, h4") ?? [])].map((heading) => ({
      text: heading.textContent ?? "",
      level: Number(heading.tagName[1]) - 1,
      act: () => void heading.scrollIntoView({ block: "start" }),
    }));

  return (
    <>
      <header className="wide">
        <FileIcon path={name} />
        {naming ? <NameInput value={stem} onDone={rename} /> : <strong title={name}>{name}</strong>}
        {document && document.latest > 1 && mode === "read" && (
          <span className="versions">
            <button className="icon" aria-label="Bản trước" disabled={document.version === 1} onClick={() => show(document.version - 1)}>
              <Icon name="back" />
            </button>
            Bản {document.version}/{document.latest}
            <button className="icon" aria-label="Bản sau" disabled={!old} onClick={() => show(document.version + 1)}>
              <Icon name="forward" />
            </button>
          </span>
        )}
        {!excel && mode === "read" && document && (!pdf || outline.length > 0) && (
          <Menu label="Mục lục" className="icon contents" items={pdf ? outline : headings}>
            <Icon name="contents" />
          </Menu>
        )}
        {document && mode === "read" && <DrawRegion onRegion={onRegion} />}
        <Menu label="Thêm việc với tài liệu" items={items}>
          <Icon name="more" />
        </Menu>
        <button className="primary" disabled={!document} onClick={() => void exportIt(withSources)}>
          Xuất {KINDS[end]}
        </button>
        <Close onShow={onShow} />
      </header>
      {problem && <Problem onClose={() => setProblem("")}>{problem}</Problem>}
      {exported && (
        <div className="notice good">
          <div>Đã lưu {fileName(exported)}.</div>
          {!exported.endsWith(".zip") && <button onClick={() => void attempt(() => api.openFile(exported))}>Mở file</button>}
          <button className="quiet" onClick={() => setExported("")}>
            Đóng
          </button>
        </div>
      )}
      {old && mode === "read" && (
        <div className="notice">
          <div>Đây là bản cũ. AI luôn sửa trên bản mới nhất.</div>
          <button
            onClick={() =>
              void attempt(async () => {
                await api.restoreDocument(folder, name, document.version);
                setAgain((count) => count + 1);
                onShow({ kind: "document", name, version: null });
              })
            }
          >
            Dùng lại bản này
          </button>
        </div>
      )}
      {document && mode === "edit" && (
        <Editor
          place={place}
          onSave={(text, version) =>
            void attempt(async () => {
              await api.saveDocument(folder, name, version, text);
              keepEdit(place, null);
              setMode("read");
              setAgain((count) => count + 1);
              onShow(newest);
              await onChange();
            })
          }
          onCancel={() => {
            keepEdit(place, null);
            setProblem("");
            setMode("read");
          }}
        />
      )}
      {document && mode === "compare" && <Compare folder={folder} document={document} onClose={() => setMode("read")} />}
      {document && mode === "check" && (
        <Check key={document.version} folder={folder} name={name} documents={documents} change={change} onAsk={onAsk} onClose={() => setMode("read")} />
      )}
      {document && !old && mode === "read" && (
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
      {document && mode === "read" && <Comments name={name} comments={comments} body={body} onChange={note} onSend={(text) => attempt(() => onSend(text))} />}
      {document && mode === "read" && (
        // Lines of a PDF end where the paper does.
        <Quotable
          body={body}
          onRegion={onRegion}
          onQuote={(text) => onQuote(pdf ? text.replace(/\s+/g, " ") : text)}
          onNote={(quote, text) => void note([...comments, { quote, text }])}
        >
          {excel ? (
            <Workbook text={document.text} onCite={(cited) => onShow({ kind: "file", ...cited, from: shown })} />
          ) : pdf ? (
            <Pdf
              folder={folder}
              name={name}
              version={version}
              change={change + again}
              onCite={(cited) => onShow({ kind: "file", ...cited, from: shown })}
              onHeadings={setOutline}
              onRepair={old ? undefined : (problems) => onAsk(`Sửa các lỗi khiến ${name} chưa dựng được PDF:\n${problems.map((problem) => `- ${problem}`).join("\n")}`)}
            />
          ) : (
            <div className="paper rich" ref={paper}>
              <Rich
                text={document.text.replace(/^\[TOC\]$/gim, "*(Mục lục được tạo khi xuất Word)*")}
                onCite={(cited) => onShow({ kind: "file", ...cited, from: shown })}
              />
            </div>
          )}
        </Quotable>
      )}
    </>
  );
}

function Workbook({ text, onCite }: { text: string; onCite: Parameters<typeof Rich>[0]["onCite"] }) {
  const all = sheets(text);
  const [chosen, setChosen] = useState(0);
  const sheet = all[Math.min(chosen, all.length - 1)];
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
  return (
    <div className="workbook" ref={book}>
      <div className="grid">
        {all.map((one, index) => (
          <div key={index} className="rich" hidden={one !== sheet}>
            {(finding || one === sheet) && <Rich text={one.text} onCite={onCite} />}
          </div>
        ))}
      </div>
      {all.length > 1 && (
        <div className="sheets" role="tablist">
          {all.map(({ name }, index) => (
            <button key={index} role="tab" aria-selected={all[index] === sheet} onClick={() => setChosen(index)}>
              {name}
            </button>
          ))}
        </div>
      )}
    </div>
  );
}

type QuotableProps = {
  body: RefObject<HTMLDivElement | null>;
  children: React.ReactNode;
  onQuote: (text: string) => void;
  onNote: (quote: string, text: string) => void;
  onRegion: () => void;
};

/** What the buttons take, in pixels. */
const ROOM = { width: 460, height: 46 };

/** Lets the user select text, and ask about it or note something. */
function Quotable({ body: box, children, onQuote, onNote, onRegion }: QuotableProps) {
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
  return (
    <div className="body" ref={box}>
      <Ask value={onQuote}>{children}</Ask>
      {picked && note === null && (
        <div className="ask" style={{ top: picked.top, left: picked.left }} onMouseDown={(event) => event.preventDefault()}>
          <button
            className="primary"
            onClick={() => {
              onQuote(picked.text);
              done();
            }}
          >
            Yêu cầu sửa đoạn này
          </button>
          <button onClick={() => setNote("")}>
            <Icon name="comment" /> Nhận xét
          </button>
          <button
            onClick={() => {
              done();
              onRegion();
            }}
          >
            <Icon name="region" /> Khoanh vùng
          </button>
        </div>
      )}
      {picked && note !== null && (
        <div className="ask noting" style={{ top: picked.top, left: picked.left }}>
          <textarea
            aria-label="Nhận xét"
            autoFocus
            rows={2}
            placeholder="Cần sửa gì ở đoạn này?"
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
              Lưu nhận xét
            </button>
            <button onClick={done}>Hủy</button>
          </div>
        </div>
      )}
    </div>
  );
}

/** Rows drawn at once. Source files can have thousands of lines. */
const MOST_ROWS = 1500;
const MOST_SEARCHED = 20_000;

type FileProps = Pick<ViewProps, "folder" | "onShow" | "onFind" | "onRegion"> & { shown: Extract<Shown, { kind: "file" }> };

function FileView({ folder, shown, onShow, onFind, onRegion }: FileProps) {
  const { path, first, last = first, from } = shown;
  const [reading, setReading] = useState<Reading | null>(null);
  const [problem, setProblem] = useState("");
  const cited = useRef<HTMLLIElement>(null);
  const picture = isPicture(path);
  useEffect(() => {
    if (!picture) api.readFile(folder, path).then(setReading, (error) => setProblem(String(error)));
  }, [folder, path, picture]);
  useEffect(() => {
    cited.current?.scrollIntoView({ block: "center" });
  }, [reading, first]);
  const most = useContext(Finding) ? MOST_SEARCHED : MOST_ROWS;
  const start = Math.max(0, (first ?? 1) - 1 - most / 2);
  const rows = reading?.passages.slice(start, start + most) ?? [];
  return (
    <>
      <header>
        {from && (
          <button className="quiet" onClick={() => onShow(from)}>
            <Icon name="back" /> Tài liệu
          </button>
        )}
        <FileIcon path={path} />
        <strong title={path}>{fileName(path)}</strong>
        {!picture && (
          <button className="icon" aria-label="Tìm trong file" title="Tìm trong file (Ctrl + F)" onClick={onFind}>
            <Icon name="search" />
          </button>
        )}
        <DrawRegion onRegion={onRegion} />
        <Close onShow={onShow} />
      </header>
      {problem && <Problem>{problem}</Problem>}
      {picture ? (
        <div className="body photo">
          <Picture path={path} text={fileName(path)} />
        </div>
      ) : (
        <div className="body">
          <ol className={reading?.lines ? "source lines" : "source"}>
            {start > 0 && <li>…</li>}
            {rows.map((passage, index) => {
              const number = start + index + 1;
              const chosen = first !== undefined && number >= first && number <= last!;
              const place = passage.place !== rows[index - 1]?.place && passage.place;
              return (
                <li key={number} ref={number === first ? cited : undefined} className={chosen ? "chosen" : undefined}>
                  <small>{number}</small>
                  <span className={passage.heading ? "strong" : undefined}>
                    {place && <em>{place}</em>}
                    {passage.text}
                  </span>
                </li>
              );
            })}
            {reading && start + most < reading.passages.length && <li>…</li>}
          </ol>
        </div>
      )}
    </>
  );
}
