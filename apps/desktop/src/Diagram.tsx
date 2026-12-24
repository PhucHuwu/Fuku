import { createContext, useContext, useEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { api, type Drawing } from "./api";
import { askWhere } from "./settings";
import { Icon, Problem } from "./ui";

/** Puts part of a document in the message box, to ask for a change there. Null where that makes no sense. */
export const Ask = createContext<((text: string) => void) | null>(null);

/** What people call the diagrams that Fuku draws, by the language of their code block. */
export const DIAGRAMS: Record<string, string> = {
  usecase: "Sơ đồ use case",
  flowchart: "Lưu đồ",
  states: "Sơ đồ trạng thái",
  context: "Sơ đồ ngữ cảnh",
  functions: "Sơ đồ phân rã chức năng",
  dataflow: "Sơ đồ luồng dữ liệu",
  sequence: "Sơ đồ tuần tự",
  entities: "Sơ đồ thực thể quan hệ",
  classes: "Sơ đồ lớp",
  screens: "Sơ đồ luồng màn hình",
  deployment: "Sơ đồ triển khai",
  wireframe: "Khung màn hình",
};

/** Drawings by their text, so that a document can be drawn again without a flicker. */
const drawings = new Map<string, Drawing>();
const MOST = 100;

/** The app draws a diagram from its text, the same as in the exported file. */
export function Diagram({ kind, text }: { kind: string; text: string }) {
  const ask = useContext(Ask);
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
      const file = await askWhere(`${DIAGRAMS[kind]}.png`, "Ảnh PNG");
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
  if (!drawing) return <div className="diagram" />;
  const picture = <img src={`data:image/svg+xml,${encodeURIComponent(drawing.svg)}`} alt={drawing.description} />;
  return (
    <div className="diagram">
      <button className="picture" title="Phóng to" onClick={() => setLarge(true)}>
        {picture}
      </button>
      <div className="over">
        {ask && (
          <button title="Yêu cầu sửa sơ đồ này" onClick={() => ask(text)}>
            <Icon name="skill" /> <span>Yêu cầu sửa</span>
          </button>
        )}
        <button title="Lưu thành ảnh" onClick={() => void saveIt()}>
          <Icon name="picture" /> <span>Lưu ảnh</span>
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
          <Icon name="picture" /> Lưu ảnh
        </button>
        <button className="icon" aria-label="Đóng" onClick={onClose}>
          <Icon name="close" />
        </button>
      </header>
      <div>{children}</div>
    </dialog>,
    document.body,
  );
}
