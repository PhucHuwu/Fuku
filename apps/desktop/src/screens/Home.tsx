import { ask } from "@tauri-apps/plugin-dialog";
import { useCallback, useEffect, useState } from "react";
import { api, type Connection, type Field, type Summary } from "../api";
import { today } from "../logic";
import { Problem } from "../ui";
import { connectionName } from "./Connection";

export function Home({ connection, onOpen, onConnection }: { connection: Connection; onOpen: (id: string) => void; onConnection: () => void }) {
  const [projects, setProjects] = useState<Summary[] | null>(null);
  const [creating, setCreating] = useState(false);
  const [problem, setProblem] = useState("");
  const load = useCallback(() => api.projects().then(setProjects, (error) => setProblem(String(error))), []);
  useEffect(() => {
    void load();
  }, [load]);

  async function remove(project: Summary) {
    const sure = await ask(`Xóa "${project.name}" cùng toàn bộ nội dung đã viết? Không khôi phục lại được.`, { title: "Xóa tài liệu", kind: "warning", okLabel: "Xóa", cancelLabel: "Giữ lại" });
    if (!sure) return;
    await api.deleteProject(project.id).catch((error) => setProblem(String(error)));
    await load();
  }

  if (!projects) return problem ? <Problem>{problem}</Problem> : null;
  return (
    <main className="page">
      <header className="bar">
        <h1>Tài liệu của bạn</h1>
        <button className="quiet" onClick={onConnection}>
          AI: {connectionName(connection)}
        </button>
        {projects.length > 0 && !creating && (
          <button className="primary" onClick={() => setCreating(true)}>
            Tạo SRS mới
          </button>
        )}
      </header>
      {problem && <Problem onClose={() => setProblem("")}>{problem}</Problem>}
      {(creating || projects.length === 0) && <NewProject onCreated={onOpen} onCancel={projects.length > 0 ? () => setCreating(false) : undefined} />}
      <ul className="list">
        {projects.map((project) => (
          <li key={project.id}>
            <button className="open" onClick={() => onOpen(project.id)}>
              <strong>{project.name}</strong>
              <span className="muted">
                {project.written > 0 ? `Đã viết ${project.written}/${project.total} mục` : "Chưa viết"} · Sửa {new Date(project.changed * 1000).toLocaleString("vi-VN", { dateStyle: "short", timeStyle: "short" })}
              </span>
            </button>
            <button className="quiet" onClick={() => void remove(project)}>
              Xóa
            </button>
          </li>
        ))}
      </ul>
    </main>
  );
}

function NewProject({ onCreated, onCancel }: { onCreated: (id: string) => void; onCancel?: () => void }) {
  const [fields, setFields] = useState<Field[]>([]);
  const [name, setName] = useState("");
  const [info, setInfo] = useState<Record<string, string>>({ phien_ban: "1.0", ngay: today(), nguoi_lap: localStorage.getItem("author") ?? "" });
  const [problem, setProblem] = useState("");
  useEffect(() => void api.documentInfo().then(setFields, (error) => setProblem(String(error))), []);

  async function create() {
    try {
      localStorage.setItem("author", info["nguoi_lap"] ?? "");
      onCreated(await api.createProject(name, info));
    } catch (error) {
      setProblem(String(error));
    }
  }

  return (
    <form
      className="card form"
      onSubmit={(event) => {
        event.preventDefault();
        void create();
      }}
    >
      <h2>Tạo tài liệu SRS</h2>
      <p className="muted">Đưa vào biên bản họp, email, tài liệu cũ. AI hỏi lại những điều chưa rõ, bạn duyệt từng phần, rồi xuất file Word.</p>
      <label>
        Tên dự án
        <input autoFocus required value={name} placeholder="Ví dụ: Hệ thống Đặt lịch khám" onChange={(event) => setName(event.target.value)} />
      </label>
      <InfoFields fields={fields} info={info} onChange={setInfo} />
      {problem && <Problem>{problem}</Problem>}
      <div className="actions">
        <button className="primary" type="submit" disabled={!name.trim()}>
          Tạo
        </button>
        {onCancel && (
          <button type="button" onClick={onCancel}>
            Hủy
          </button>
        )}
      </div>
    </form>
  );
}

export function InfoFields({ fields, info, onChange }: { fields: Field[]; info: Record<string, string>; onChange: (info: Record<string, string>) => void }) {
  return (
    <div className="columns">
      {fields.map((field) => (
        <label key={field.name}>
          {field.label}
          <input value={info[field.name] ?? ""} onChange={(event) => onChange({ ...info, [field.name]: event.target.value })} />
        </label>
      ))}
    </div>
  );
}
