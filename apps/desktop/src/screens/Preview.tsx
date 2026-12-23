import { save } from "@tauri-apps/plugin-dialog";
import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { api, type Document, type Reading } from "../api";
import { fileName, sheets } from "../logic";
import { FileIcon, Icon, Problem, Rich } from "../ui";

export type Shown = { kind: "document"; name: string; version: number | null } | { kind: "file"; path: string; first?: number; last?: number; from?: Shown };

type Props = { folder: string; shown: Shown; change: number; onShow: (shown: Shown | null) => void; onQuote: (text: string) => void };

export function Preview(props: Props) {
  const { shown } = props;
  return (
    <aside className="preview" aria-label="Xem trước">
      {shown.kind === "document" ? <DocumentView key={shown.name} {...props} shown={shown} /> : <FileView key={shown.path} {...props} shown={shown} />}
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

function DocumentView({ folder, shown, change, onShow, onQuote }: Props & { shown: Extract<Shown, { kind: "document" }> }) {
  const { name, version } = shown;
  const [document, setDocument] = useState<Document | null>(null);
  const [problem, setProblem] = useState("");
  const [exported, setExported] = useState("");
  const [again, setAgain] = useState(0);
  const excel = name.endsWith(".xlsx");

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
  const exportIt = () =>
    attempt(async () => {
      const filters = [excel ? { name: "Excel", extensions: ["xlsx"] } : { name: "Word", extensions: ["docx"] }];
      const file = await save({ defaultPath: name, filters });
      if (!file) return;
      await api.exportDocument(folder, name, version, file);
      setExported(file);
    });
  const show = (version: number) => onShow({ kind: "document", name, version: version === document?.latest ? null : version });
  const old = document && document.version < document.latest;

  return (
    <>
      <header>
        <FileIcon path={name} />
        <strong title={name}>{name}</strong>
        {document && document.latest > 1 && (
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
        <button className="primary" disabled={!document} onClick={() => void exportIt()}>
          {excel ? "Xuất Excel" : "Xuất Word"}
        </button>
        <Close onShow={onShow} />
      </header>
      {problem && <Problem onClose={() => setProblem("")}>{problem}</Problem>}
      {exported && (
        <div className="notice good">
          <div>Đã lưu {fileName(exported)}.</div>
          <button onClick={() => void attempt(() => api.openFile(exported))}>Mở file</button>
          <button className="quiet" onClick={() => setExported("")}>
            Đóng
          </button>
        </div>
      )}
      {old && (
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
      {document && (
        <Quotable onQuote={onQuote}>
          {excel ? (
            <Workbook text={document.text} onCite={(cited) => onShow({ kind: "file", ...cited, from: shown })} />
          ) : (
            <div className="paper rich">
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
  return (
    <div className="workbook">
      <div className="rich grid">{sheet && <Rich text={sheet.text} onCite={onCite} />}</div>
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

/** Lets the user select text and ask about it. */
function Quotable({ children, onQuote }: { children: React.ReactNode; onQuote: (text: string) => void }) {
  const box = useRef<HTMLDivElement>(null);
  const [picked, setPicked] = useState<{ text: string; top: number; left: number } | null>(null);
  useLayoutEffect(() => {
    const look = () => {
      const selection = getSelection();
      const text = selection?.toString().trim() ?? "";
      if (!text || !selection?.rangeCount || !box.current?.contains(selection.anchorNode)) return setPicked(null);
      const place = selection.getRangeAt(0).getBoundingClientRect();
      const frame = box.current.getBoundingClientRect();
      setPicked({ text, top: place.bottom - frame.top + box.current.scrollTop + 6, left: Math.max(8, Math.min(place.left - frame.left, frame.width - 190)) });
    };
    document.addEventListener("selectionchange", look);
    return () => document.removeEventListener("selectionchange", look);
  }, []);
  return (
    <div className="body" ref={box}>
      {children}
      {picked && (
        <button
          className="primary ask"
          style={{ top: picked.top, left: picked.left }}
          onMouseDown={(event) => event.preventDefault()}
          onClick={() => {
            onQuote(picked.text);
            getSelection()?.removeAllRanges();
          }}
        >
          Yêu cầu sửa đoạn này
        </button>
      )}
    </div>
  );
}

/** Rows drawn at once. Source files can have thousands of lines. */
const MOST_ROWS = 1500;

function FileView({ folder, shown, onShow }: Props & { shown: Extract<Shown, { kind: "file" }> }) {
  const { path, first, last = first, from } = shown;
  const [reading, setReading] = useState<Reading | null>(null);
  const [problem, setProblem] = useState("");
  const cited = useRef<HTMLLIElement>(null);
  useEffect(() => {
    api.readFile(folder, path).then(setReading, (error) => setProblem(String(error)));
  }, [folder, path]);
  useEffect(() => {
    cited.current?.scrollIntoView({ block: "center" });
  }, [reading, first]);
  const start = Math.max(0, (first ?? 1) - 1 - MOST_ROWS / 2);
  const rows = reading?.passages.slice(start, start + MOST_ROWS) ?? [];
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
        <Close onShow={onShow} />
      </header>
      {problem && <Problem>{problem}</Problem>}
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
          {reading && start + MOST_ROWS < reading.passages.length && <li>…</li>}
        </ol>
      </div>
    </>
  );
}
