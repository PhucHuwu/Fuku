import { open } from "@tauri-apps/plugin-dialog";
import { useState } from "react";
import { api, type Role, type Skill } from "../api";
import { Delete, Problem, Rich, SkillIcon } from "../ui";

export const ROLES: { role: Role; name: string }[] = [
  { role: "ba", name: "Phân tích nghiệp vụ" },
  { role: "tester", name: "Kiểm thử" },
  { role: "common", name: "Dùng chung" },
];

type Props = { skills: Skill[]; canUse: boolean; onUse: (skill: Skill) => void; onChange: () => Promise<unknown> };

export function Skills({ skills, canUse, onUse, onChange }: Props) {
  const [problem, setProblem] = useState("");
  const [added, setAdded] = useState<string[]>([]);

  const attempt = async (work: () => Promise<unknown>) => {
    setProblem("");
    setAdded([]);
    try {
      await work();
      await onChange();
    } catch (error) {
      setProblem(String(error));
    }
  };
  const install = (directory: boolean) =>
    attempt(async () => {
      const from = await open(directory ? { directory } : { filters: [{ name: "Bộ kỹ năng", extensions: ["zip"] }] });
      if (from) setAdded(await api.installSkills(from));
    });
  const actions = { canUse, onUse, onDelete: (id: string) => void attempt(() => api.deleteSkill(id)) };
  const sample = skills.find((skill) => skill.id === "learn-sample");

  return (
    <div className="page">
      <header>
        <h1>Kỹ năng</h1>
        <p className="lead">Mỗi kỹ năng dạy AI cách làm một loại tài liệu. AI tự chọn kỹ năng hợp với yêu cầu, hoặc bạn gõ / trong khung chat để chọn.</p>
      </header>
      <div className="actions">
        {sample && (
          <button className="primary" disabled={!canUse} title={canUse ? undefined : "Hãy mở một dự án trước"} onClick={() => onUse(sample)}>
            Tạo từ tài liệu mẫu
          </button>
        )}
        <button onClick={() => void install(true)}>Thêm từ thư mục</button>
        <button onClick={() => void install(false)}>Thêm từ file .zip</button>
      </div>
      {problem && <Problem onClose={() => setProblem("")}>{problem}</Problem>}
      {added.length > 0 && <div className="notice good">Đã thêm: {added.join(", ")}</div>}
      <Group {...actions} name="Của bạn" skills={skills.filter((skill) => skill.own)} />
      {ROLES.map(({ role, name }) => (
        <Group {...actions} key={role} name={name} skills={skills.filter((skill) => !skill.own && skill.role === role)} />
      ))}
    </div>
  );
}

type GroupProps = { name: string; skills: Skill[]; canUse: boolean; onUse: (skill: Skill) => void; onDelete: (id: string) => void };

function Group({ name, skills, canUse, onUse, onDelete }: GroupProps) {
  if (skills.length === 0) return null;
  return (
    <section className="group">
      <h2>{name}</h2>
      <ul className="list">
        {skills.map((skill) => (
          <li key={skill.id} className="skill">
            <details>
              <summary>
                <SkillIcon id={skill.id} />
                <span>
                  <strong>{skill.title}</strong>
                  <span className="muted">{skill.description}</span>
                </span>
              </summary>
              <div className="rich">
                <Rich text={skill.instructions} onCite={() => undefined} />
              </div>
            </details>
            {skill.own && <Delete label={`Xóa kỹ năng ${skill.title}`} onDelete={() => onDelete(skill.id)} />}
            <button disabled={!canUse} title={canUse ? undefined : "Hãy mở một dự án trước"} onClick={() => onUse(skill)}>
              Dùng
            </button>
          </li>
        ))}
      </ul>
    </section>
  );
}
