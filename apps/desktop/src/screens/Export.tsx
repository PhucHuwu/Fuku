import { save } from "@tauri-apps/plugin-dialog";
import { useEffect, useState } from "react";
import { api, type Field } from "../api";
import { counts, fileName, openPoints } from "../logic";
import { InfoFields } from "./Home";
import type { StepProps } from "./Project";

export function ExportStep({ view, busy, reload, go, attempt }: StepProps) {
  const { project } = view;
  const [fields, setFields] = useState<Field[]>([]);
  const [name, setName] = useState(project.name);
  const [info, setInfo] = useState(project.info);
  const [file, setFile] = useState("");
  useEffect(() => void attempt(async () => setFields(await api.documentInfo())), [attempt]);
  const total = counts(view);
  const points = openPoints(view);

  async function run() {
    await api.saveInfo(project.id, name, info);
    await reload();
    const target = await save({ defaultPath: fileName({ ...project, name, info }), filters: [{ name: "Word", extensions: ["docx"] }] });
    if (!target) return;
    setFile("");
    await api.exportProject(project.id, target);
    setFile(target);
  }

  return (
    <>
      <h2>Xuất Word</h2>
      {total.missing > 0 && (
        <div className="notice">
          <div>Còn {total.missing} mục chưa viết. Chúng sẽ được ghi là "[Chưa viết]" trong file.</div>
          <button onClick={() => go("content")}>Xem</button>
        </div>
      )}
      {total.written > 0 && (
        <div className="notice">
          <div>Còn {total.written} mục bạn chưa duyệt.</div>
          <button onClick={() => go("content")}>Xem</button>
        </div>
      )}
      <section className="card form">
        <h3>Thông tin trên bìa</h3>
        <label>
          Tên dự án
          <input value={name} onChange={(event) => setName(event.target.value)} />
        </label>
        <InfoFields fields={fields} info={info} onChange={setInfo} />
      </section>
      {points.length > 0 && (
        <section className="card">
          <h3>{points.length} điểm cần xác nhận</h3>
          <p className="muted">Các điểm này được liệt kê ở cuối tài liệu để bạn hỏi lại khách hàng.</p>
          <ul className="points">
            {points.map((point, index) => (
              <li key={index}>
                <strong>{point.section.title}:</strong> {point.text}
              </li>
            ))}
          </ul>
        </section>
      )}
      <div className="actions">
        <button className="primary" disabled={busy || !name.trim()} onClick={() => void attempt(run)}>
          Lưu file Word
        </button>
        {file && (
          <>
            <button onClick={() => void attempt(() => api.openFile(file))}>Mở file</button>
            <span className="muted">Đã lưu {file}</span>
          </>
        )}
      </div>
      {file && <p className="muted">Khi mở lần đầu, Word có thể hỏi có cập nhật mục lục không. Hãy chọn Có.</p>}
    </>
  );
}
