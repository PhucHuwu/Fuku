import { t } from "./i18n";
import { createContext, useContext, useEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { api, type Drawing } from "./api";
import { DIAGRAMS, quoteOf } from "./diagrams";
import { linesOf } from "./marks";
import { askWhere } from "./settings";
import { Icon, Problem, Spinner } from "./ui";

/** Puts part of a document in the message box, to ask for a change there. Null where that makes no sense. */
export const Ask = createContext<((text: string) => void) | null>(null);

/** What becomes of a diagram that cannot be drawn. Its text may still be on its way, or the agent gets a message about it. */
export const Repair = createContext<"coming" | ((text: string, quote: string) => void) | null>(null);

/** What the user does without the AI: makes a picture from a table, and changes how a chart looks. Both are told by their
 * lines in the document. Null where that is not possible. */
export const Drawable = createContext<{ onTable: ((lines: [number, number]) => void) | null; onChart: ((lines: [number, number]) => void) | null }>({
  onTable: null,
  onChart: null,
});

/** Drawings by their text, so that a document can be drawn again without a flicker. */
const drawings = new Map<string, Drawing>();
const MOST = 100;

/** What the app has drawn from the text of a diagram, and why it could not. */
function useDrawing(kind: string, text: string): [Drawing | null, string] {
  const key = `${kind}\n${text}`;
  const [drawing, setDrawing] = useState(drawings.get(key) ?? null);
  const [problem, setProblem] = useState("");
  useEffect(() => {
    let current = true;
    setProblem("");
    api.drawDiagram(kind, text).then(
      (drawing) => {
        if (drawings.size >= MOST) drawings.clear();
        drawings.set(key, drawing);
        if (current) setDrawing(drawing);
      },
      (error) => {
        if (current) setProblem(String(error));
      },
    );
    return () => void (current = false);
  }, [kind, key, text]);
  return [drawing, problem];
}

const Face = ({ drawing: { svg, description } }: { drawing: Drawing }) => <img src={`data:image/svg+xml,${encodeURIComponent(svg)}`} alt={description} />;

/** Only the picture of a diagram, for places with buttons of their own. */
export function Sketch({ kind, text }: { kind: string; text: string }) {
  const [drawing, problem] = useDrawing(kind, text);
  if (problem) return <Undrawn kind={kind} text={text} problem={problem} />;
  return <div className="diagram">{drawing && <Face drawing={drawing} />}</div>;
}

/** Stands where a diagram should be. Its text would tell people nothing. */
function Undrawn({ kind, text, lines, problem }: { kind: string; text: string; lines?: string; problem: string }) {
  const repair = useContext(Repair);
  if (repair === "coming") {
    return (
      <p className="automatic">
        <Spinner /> {t("Đang vẽ {0}…", DIAGRAMS[kind]!)}
      </p>
    );
  }
  return (
    <p className="automatic" data-lines={lines} title={problem}>
      {t("Chưa vẽ được hình này ({0}).", DIAGRAMS[kind]!)}
      {repair && <button onClick={() => repair(t("Hình này chưa vẽ được, hãy sửa lại: {0}", problem), quoteOf(kind, text))}>{t("Nhờ AI sửa")}</button>}
    </p>
  );
}

const Whole = ({ kind, text }: { kind: string; text: string }) => {
  const [drawing] = useDrawing(kind, text);
  return drawing && <Face drawing={drawing} />;
};

type ToolsProps = { kind: string; text: string; lines?: string; large: boolean; onLarge: (large: boolean) => void };

/** What can be done with a diagram. */
function Tools({ kind, text, lines, large, onLarge }: ToolsProps) {
  const ask = useContext(Ask);
  const { onChart } = useContext(Drawable);
  const box = useRef<HTMLDivElement>(null);
  const [failed, setFailed] = useState("");
  const saveIt = async () => {
    setFailed("");
    try {
      const file = await askWhere(`${DIAGRAMS[kind]}.png`, t("Ảnh PNG"));
      if (file) await api.saveDiagram(kind, text, file);
    } catch (error) {
      setFailed(String(error));
    }
  };
  return (
    <>
      <div className="over" ref={box}>
        {onChart && kind === "chart" && lines && (
          <button title={t("Đổi kiểu, đơn vị, làm nổi một dòng")} onClick={() => onChart(linesOf(box.current!.closest<HTMLElement>("[data-lines]")!))}>
            <Icon name="adjust" /> <span>{t("Chỉnh")}</span>
          </button>
        )}
        {ask && (
          <button title={t("Yêu cầu sửa sơ đồ này")} onClick={() => ask(quoteOf(kind, text))}>
            <Icon name="skill" /> <span>{t("Yêu cầu sửa")}</span>
          </button>
        )}
        <button title={t("Lưu thành ảnh")} onClick={() => void saveIt()}>
          <Icon name="picture" /> <span>{t("Lưu ảnh")}</span>
        </button>
      </div>
      {failed && <Problem onClose={() => setFailed("")}>{failed}</Problem>}
      {large && (
        <Large title={DIAGRAMS[kind]!} onClose={() => onLarge(false)} onSave={() => void saveIt()}>
          <Whole kind={kind} text={text} />
        </Large>
      )}
    </>
  );
}

type OnPaperProps = { kind: string; text: string; lines: string; children: React.ReactNode };

/** The picture of a diagram on a page of Word, with the same buttons. */
export function OnPaper({ children, ...drawn }: OnPaperProps) {
  const [large, setLarge] = useState(false);
  return (
    <span className="diagram on-paper" data-lines={drawn.lines}>
      <button className="picture" title={t("Phóng to")} onClick={() => setLarge(true)}>
        {children}
      </button>
      <Tools {...drawn} large={large} onLarge={setLarge} />
    </span>
  );
}

/** Stands above the text of a diagram that could not be drawn, which Word shows in its place. */
export function Broken({ kind, text }: { kind: string; text: string }) {
  const repair = useContext(Repair);
  const [, problem] = useDrawing(kind, text);
  if (!problem || !repair || repair === "coming") return null;
  return (
    <span className="over always">
      <button title={problem} onClick={() => repair(t("Hình này chưa vẽ được, hãy sửa lại: {0}", problem), quoteOf(kind, text))}>
        {t("Chưa vẽ được hình này ({0}).", DIAGRAMS[kind]!)} {t("Nhờ AI sửa")}
      </button>
    </span>
  );
}

/** The app draws a diagram from its text, the same as in the exported file. `lines` tells where that stands in a document. */
export function Diagram({ kind, text, lines }: { kind: string; text: string; lines?: string }) {
  const coming = useContext(Repair) === "coming";
  const [drawing, problem] = useDrawing(kind, text);
  const [large, setLarge] = useState(false);

  // While the text is on its way, what could be drawn of it stays.
  if (problem && !(coming && drawing)) return <Undrawn kind={kind} text={text} lines={lines} problem={problem} />;
  if (!drawing) return <div className="diagram" data-lines={lines} />;
  return (
    <div className="diagram" data-lines={lines}>
      <button className="picture" title={t("Phóng to")} onClick={() => setLarge(true)}>
        <Face drawing={drawing} />
      </button>
      <Tools kind={kind} text={text} lines={lines} large={large} onLarge={setLarge} />
    </div>
  );
}

function Large({ title, children, onClose, onSave }: { title: string; children: React.ReactNode; onClose: () => void; onSave: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    dialog.current!.showModal();
  }, []);
  // Outside of the document, whose letters and colours are not those of the app.
  return createPortal(
    <dialog className="large" aria-label={title} ref={dialog} onClose={onClose} onClick={(event) => event.target === dialog.current && onClose()}>
      <header>
        <strong>{title}</strong>
        <button onClick={onSave}>
          <Icon name="picture" /> {t("Lưu ảnh")}
        </button>
        <button className="icon" aria-label={t("Đóng")} onClick={onClose}>
          <Icon name="close" />
        </button>
      </header>
      <div>{children}</div>
    </dialog>,
    document.body,
  );
}
