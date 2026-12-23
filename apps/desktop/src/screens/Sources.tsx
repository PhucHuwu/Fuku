import { getCurrentWebview } from "@tauri-apps/api/webview";
import { open } from "@tauri-apps/plugin-dialog";
import { useCallback, useEffect, useState } from "react";
import { api } from "../api";
import { readable, unused } from "../logic";
import { Problem, Spinner } from "../ui";
import type { StepProps } from "./Project";

const EXTENSIONS = ["docx", "xlsx", "xls", "pdf", "txt", "md", "csv"];

export function SourcesStep({ view, service, busy, reload, start, attempt }: StepProps) {
  const { project } = view;
  const [reading, setReading] = useState(false);
  const [hovering, setHovering] = useState(false);
  const [problems, setProblems] = useState<string[]>([]);
  const [shown, setShown] = useState<string | null>(null);
  const [onlyUnused, setOnlyUnused] = useState(false);

  const add = useCallback(
    async (files: string[]) => {
      setReading(true);
      await attempt(async () => {
        setProblems(await api.addSources(project.id, files));
        await reload();
      });
      setReading(false);
    },
    [project.id, reload, attempt],
  );

  useEffect(() => {
    const stop = getCurrentWebview().onDragDropEvent(({ payload }) => {
      setHovering(payload.type === "enter" || payload.type === "over");
      if (payload.type === "drop") void add(payload.paths);
    });
    return () => void stop.then((stop) => stop());
  }, [add]);

  async function pick() {
    const files = await open({ multiple: true, filters: [{ name: "Tài liệu", extensions: EXTENSIONS }] });
    if (files) await add(files);
  }

  const written = Object.keys(project.sections).length > 0;
  const missed = written ? unused(view) : new Set<string>();
  const source = project.sources.find((source) => source.id === shown);
  const passages = source?.passages.filter((passage) => !onlyUnused || missed.has(passage.id)) ?? [];
  const started = project.questions !== null || project.outline !== null;
  return (
    <>
      <h2>Tài liệu nguồn</h2>
      <p className="muted">Biên bản họp, email, tài liệu cũ, file Excel. AI chỉ viết dựa trên những gì có ở đây và câu trả lời của bạn.</p>
      <div className={hovering ? "drop hovering" : "drop"}>
        {reading ? (
          <>
            <Spinner /> Đang đọc file…
          </>
        ) : (
          <>
            <span>Kéo file vào đây hoặc</span>
            <button className={project.sources.length === 0 ? "primary" : ""} onClick={() => void attempt(pick)}>
              Chọn file
            </button>
            <span className="muted">Word, Excel, PDF, file chữ</span>
          </>
        )}
      </div>
      {problems.length > 0 && (
        <Problem onClose={() => setProblems([])}>
          {problems.map((problem) => (
            <div key={problem}>{problem}</div>
          ))}
        </Problem>
      )}
      <ul className="list">
        {project.sources.map((source) => {
          const left = source.passages.filter((passage) => missed.has(passage.id)).length;
          return (
            <li key={source.id}>
              <button className="open" aria-expanded={shown === source.id} onClick={() => setShown(shown === source.id ? null : source.id)}>
                <strong>
                  <span className="tag">{source.id}</span> {source.name}
                </strong>
                <span className="muted">
                  {source.passages.length} đoạn{written && left > 0 ? ` · ${left} đoạn chưa được dùng` : ""}
                </span>
              </button>
              <button className="quiet" disabled={busy} onClick={() => void attempt(async () => api.removeSource(project.id, source.id).then(reload))}>
                Bỏ
              </button>
            </li>
          );
        })}
      </ul>
      {source && (
        <section className="card">
          <div className="bar">
            <h3>{source.name}</h3>
            {written && (
              <label className="check">
                <input type="checkbox" checked={onlyUnused} onChange={(event) => setOnlyUnused(event.target.checked)} /> Chỉ xem đoạn chưa được dùng
              </label>
            )}
          </div>
          <dl className="passages">
            {passages.map((passage) => (
              <div key={passage.id} className={missed.has(passage.id) ? "missed" : undefined}>
                <dt>
                  {readable(passage.id)}
                  {passage.place && <span className="muted"> · {passage.place}</span>}
                </dt>
                <dd className={passage.heading ? "strong" : undefined}>{passage.text}</dd>
              </div>
            ))}
            {passages.length === 0 && <p className="muted">Mọi đoạn đều đã được dùng.</p>}
          </dl>
        </section>
      )}
      {project.sources.length > 0 && !started && (
        <div className="actions">
          <button className="primary" disabled={busy || reading} onClick={() => void start({ step: "questions" })}>
            Cho AI đọc tài liệu
          </button>
          <span className="muted">Nội dung các file trên sẽ được gửi tới {service}.</span>
        </div>
      )}
      {started && (
        <p className="muted">Nếu thêm tài liệu sau khi đã lập danh sách chức năng, hãy sang bước Danh sách chức năng và chọn Lập lại bằng AI.</p>
      )}
    </>
  );
}
