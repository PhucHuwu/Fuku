import { open, save } from "@tauri-apps/plugin-dialog";
import { useState } from "react";
import { api, type Role, type Skill } from "../api";
import { fileName } from "../logic";
import { forgetRequest, loadRequests } from "../settings";
import { Delete, Icon, Problem, Rich, SkillIcon } from "../ui";

export const ROLES: { role: Role; name: string }[] = [
  { role: "ba", name: "Phân tích nghiệp vụ" },
  { role: "tester", name: "Kiểm thử" },
  { role: "common", name: "Dùng chung" },
];

type Props = {
  skills: Skill[];
  canUse: boolean;
  onUse: (skill: Skill) => void;
  /** Starts a conversation with this text. */ onStart: (text: string) => void;
  onChange: () => Promise<unknown>;
};

export function Skills({ skills, canUse, onUse, onStart, onChange }: Props) {
  const [problem, setProblem] = useState("");
  const [done, setDone] = useState("");
  const [requests, setRequests] = useState(loadRequests);

  const attempt = async (work: () => Promise<unknown>) => {
    setProblem("");
    setDone("");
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
      if (from) setDone(`Đã thêm: ${(await api.installSkills(from)).join(", ")}`);
    });
  const share = (skill: Skill) =>
    attempt(async () => {
      const file = await save({ defaultPath: `${skill.title}.zip`, filters: [{ name: "Bộ kỹ năng", extensions: ["zip"] }] });
      if (!file) return;
      await api.exportSkill(skill.id, file);
      setDone(`Đã lưu ${fileName(file)}. Người nhận thêm vào bằng nút "Thêm từ file .zip".`);
    });
  const actions = { canUse, onUse, onShare: (skill: Skill) => void share(skill), onDelete: (id: string) => void attempt(() => api.deleteSkill(id)) };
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
      {done && <div className="notice good">{done}</div>}
      {requests.length > 0 && (
        <section className="group" aria-label="Yêu cầu đã lưu">
          <h2>Yêu cầu đã lưu</h2>
          <ul className="list">
            {requests.map((text) => (
              <li key={text}>
                <span className="gone">
                  <Icon name="remember" /> <span>{text}</span>
                </span>
                <Delete
                  label={`Xóa yêu cầu ${text}`}
                  onDelete={() => {
                    forgetRequest(text);
                    setRequests(loadRequests());
                  }}
                />
                <button disabled={!canUse} onClick={() => onStart(text)}>
                  Dùng
                </button>
              </li>
            ))}
          </ul>
        </section>
      )}
      <Group {...actions} name="Của bạn" skills={skills.filter((skill) => skill.own)} />
      {ROLES.map(({ role, name }) => (
        <Group {...actions} key={role} name={name} skills={skills.filter((skill) => !skill.own && skill.role === role)} />
      ))}
    </div>
  );
}

type GroupProps = { name: string; skills: Skill[]; canUse: boolean; onUse: (skill: Skill) => void; onShare: (skill: Skill) => void; onDelete: (id: string) => void };

function Group({ name, skills, canUse, onUse, onShare, onDelete }: GroupProps) {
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
            {skill.own && (
              <button className="icon" aria-label={`Chia sẻ kỹ năng ${skill.title}`} title="Lưu thành file .zip để gửi cho người khác" onClick={() => onShare(skill)}>
                <Icon name="share" />
              </button>
            )}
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
