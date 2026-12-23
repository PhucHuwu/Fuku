import { save } from "@tauri-apps/plugin-dialog";
import { createContext, useContext, useEffect, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { api, type Drawing } from "./api";
import { Icon, Problem } from "./ui";

/** Puts part of a document in the message box, to ask for a change there. Null where that makes no sense. */
export const Ask = createContext<((text: string) => void) | null>(null);

/** Drawings by their text, so that a document can be drawn again without a flicker. */
const drawings = new Map<string, Drawing>();
const MOST = 100;

/** A use case diagram. The app draws it from its text, the same as in the exported file. */
export function Diagram({ text }: { text: string }) {
  const ask = useContext(Ask);
  const [drawing, setDrawing] = useState(drawings.get(text) ?? null);
  const [problem, setProblem] = useState("");
  const [failed, setFailed] = useState("");
  const [large, setLarge] = useState(false);

  useEffect(() => {
    let current = true;
    setProblem("");
    api.drawDiagram(text).then(
      (drawing) => {
        if (drawings.size >= MOST) drawings.clear();
        drawings.set(text, drawing);
        if (current) setDrawing(drawing);
      },
      (error) => {
        if (current) setProblem(String(error));
      },
    );
    return () => void (current = false);
  }, [text]);

  const saveIt = async () => {
    setFailed("");
    try {
      const file = await save({ defaultPath: "Sơ đồ use case.png", filters: [{ name: "Ảnh PNG", extensions: ["png"] }] });
      if (file) await api.saveDiagram(text, file);
    } catch (error) {
      setFailed(String(error));
    }
  };

  // In a conversation the text may still be on its way.
  if (problem) {
    return (
      <>
        {ask && <Problem>Sơ đồ use case chưa vẽ được. {problem}</Problem>}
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
        <Large onClose={() => setLarge(false)} onSave={() => void saveIt()}>
          {picture}
        </Large>
      )}
    </div>
  );
}

function Large({ children, onClose, onSave }: { children: React.ReactNode; onClose: () => void; onSave: () => void }) {
  const dialog = useRef<HTMLDialogElement>(null);
  useEffect(() => {
    dialog.current!.showModal();
  }, []);
  // Outside of the document, whose letters and colours are not those of the app.
  return createPortal(
    <dialog className="large" aria-label="Sơ đồ use case" ref={dialog} onClose={onClose} onClick={(event) => event.target === dialog.current && onClose()}>
      <header>
        <strong>Sơ đồ use case</strong>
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
