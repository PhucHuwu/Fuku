import { t } from "./i18n";
import { createContext, useContext, useEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { api, type Drawing } from "./api";
import { linesOf } from "./marks";
import { askWhere } from "./settings";
import { Icon, Problem } from "./ui";

/** Puts part of a document in the message box, to ask for a change there. Null where that makes no sense. */
export const Ask = createContext<((text: string) => void) | null>(null);

/** What the user does without the AI: makes a picture from a table, and changes how a chart looks. Both are told by their
 * lines in the document. Null where that is not possible. */
export const Drawable = createContext<{ onTable: ((lines: [number, number]) => void) | null; onChart: ((lines: [number, number]) => void) | null }>({
  onTable: null,
  onChart: null,
});

/** What people call the diagrams that Fuku draws, by the language of their code block. */
export const DIAGRAMS: Record<string, string> = {
  usecase: "Use case diagram",
  flowchart: "Flowchart",
  states: "State diagram",
  context: "Context diagram",
  functions: "Functional decomposition diagram",
  dataflow: "Data flow diagram (DFD)",
  sequence: "Sequence diagram",
  entities: "ERD",
  classes: "Class diagram",
  screens: "Screen flow",
  deployment: "Deployment diagram",
  wireframe: "Wireframe",
  chart: t("Biểu đồ"),
  gantt: "Gantt chart",
  mindmap: "Mind map",
  grid: t("Ma trận"),
};

/** Drawings by their text, so that a document can be drawn again without a flicker. */
const drawings = new Map<string, Drawing>();
const MOST = 100;

/** The app draws a diagram from its text, the same as in the exported file. `lines` tells where that stands in a document. */
export function Diagram({ kind, text, lines }: { kind: string; text: string; lines?: string }) {
  const ask = useContext(Ask);
  const { onChart } = useContext(Drawable);
  const box = useRef<HTMLDivElement>(null);
  const key = `${kind}\n${text}`;
  const [drawing, setDrawing] = useState(drawings.get(key) ?? null);
  const [problem, setProblem] = useState("");
  const [failed, setFailed] = useState("");
  const [large, setLarge] = useState(false);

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

  const saveIt = async () => {
    setFailed("");
    try {
      const file = await askWhere(`${DIAGRAMS[kind]}.png`, t("Ảnh PNG"));
      if (file) await api.saveDiagram(kind, text, file);
    } catch (error) {
      setFailed(String(error));
    }
  };

  // In a conversation the text may still be on its way.
  if (problem) {
    return (
      <>
        {ask && <Problem>{problem}</Problem>}
        <pre>{text}</pre>
      </>
    );
  }
  if (!drawing) return <div className="diagram" data-lines={lines} />;
  const picture = <img src={`data:image/svg+xml,${encodeURIComponent(drawing.svg)}`} alt={drawing.description} />;
  return (
    <div className="diagram" data-lines={lines} ref={box}>
      <button className="picture" title={t("Phóng to")} onClick={() => setLarge(true)}>
        {picture}
      </button>
      <div className="over">
        {onChart && kind === "chart" && lines && (
          <button title={t("Đổi kiểu, đơn vị, làm nổi một dòng")} onClick={() => onChart(linesOf(box.current!))}>
            <Icon name="adjust" /> <span>{t("Chỉnh")}</span>
          </button>
        )}
        {ask && (
          <button title={t("Yêu cầu sửa sơ đồ này")} onClick={() => ask(text)}>
            <Icon name="skill" /> <span>{t("Yêu cầu sửa")}</span>
          </button>
        )}
        <button title={t("Lưu thành ảnh")} onClick={() => void saveIt()}>
          <Icon name="picture" /> <span>{t("Lưu ảnh")}</span>
        </button>
      </div>
      {failed && <Problem onClose={() => setFailed("")}>{failed}</Problem>}
      {large && (
        <Large title={DIAGRAMS[kind]!} onClose={() => setLarge(false)} onSave={() => void saveIt()}>
          {picture}
        </Large>
      )}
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
