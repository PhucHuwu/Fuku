import { useState } from "react";
import { api, type Role, type Skill } from "../api";
import { fileName, fold } from "../logic";
import { askWhere, forgetRequest, loadRequests } from "../settings";
import { Delete, Dialog, Icon, Problem, Rich, SkillIcon } from "../ui";
import { Shelf, Tabs } from "../shelf";

export const ROLES: { role: Role; name: string }[] = [
  { role: "ba", name: "Phân tích nghiệp vụ" },
  { role: "tester", name: "Kiểm thử" },
  { role: "common", name: "Dùng chung" },
];

type Part = Role | "all" | "own" | "requests";
const groupOf = (skill: Skill) => (skill.own ? "Đã thêm" : ROLES.find(({ role }) => role === skill.role)!.name);

type Props = {
  skills: Skill[];
  canUse: boolean;
  onUse: (skill: Skill) => void;
  /** Starts a conversation with this text. */ onStart: (text: string) => void;
  onMarket: () => void;
  onChange: () => Promise<unknown>;
};

export function Skills({ skills, canUse, onUse, onStart, onMarket, onChange }: Props) {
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
  const share = (skill: Skill) =>
    attempt(async () => {
      const file = await askWhere(`${skill.title}.zip`, "Bộ kỹ năng");
      if (!file) return;
      await api.exportSkill(skill.id, file);
      setDone(`Đã lưu ${fileName(file)}. Người nhận thêm vào ở Kho tiện ích, mục Từ file .zip.`);
    });
  const [part, setPart] = useState<Part>("all");
  const [wanted, setWanted] = useState("");
  const [shown, setShown] = useState<Skill | null>(null);
  const words = fold(wanted).split(/\s+/).filter(Boolean);
  const fits = (text: string) => words.every((word) => fold(text).includes(word));
  const found = [...skills.filter((skill) => skill.own), ...ROLES.flatMap(({ role }) => skills.filter((skill) => !skill.own && skill.role === role))].filter((skill) =>
    fits(`${skill.title} ${skill.description}`),
  );
  const within = (part: Part) => found.filter((skill) => part === "all" || (part === "own" ? skill.own : !skill.own && skill.role === part));
  const kept = requests.filter(fits);
  const use = canUse ? undefined : "Hãy mở một dự án trước";
  const sample = skills.find((skill) => skill.id === "learn-sample");

  return (
    <div className="page fit">
      <header className="top">
        <div>
          <h1>Kỹ năng</h1>
          <p className="muted">Mỗi kỹ năng dạy AI cách làm một loại tài liệu. AI tự chọn kỹ năng hợp với yêu cầu, hoặc bạn gõ / trong khung chat để chọn.</p>
        </div>
        <div className="actions">
          <button onClick={onMarket}>
            <Icon name="market" /> Thêm từ Kho tiện ích
          </button>
          {sample && (
            <button className="primary" disabled={!canUse} title={use} onClick={() => onUse(sample)}>
              Tạo từ tài liệu mẫu
            </button>
          )}
        </div>
      </header>
      <div className="filters">
        <Tabs
          label="Nhóm kỹ năng"
          chosen={part}
          onChoose={setPart}
          tabs={[
            { id: "all", name: "Tất cả", count: found.length },
            ...(skills.some((skill) => skill.own) ? [{ id: "own" as const, name: "Đã thêm", count: within("own").length }] : []),
            ...ROLES.map(({ role, name }) => ({ id: role, name, count: within(role).length })),
            ...(requests.length > 0 ? [{ id: "requests" as const, name: "Yêu cầu đã lưu", count: kept.length }] : []),
          ]}
        />
        <input type="search" aria-label="Tìm kỹ năng" placeholder="Tìm kỹ năng" value={wanted} onChange={(event) => setWanted(event.target.value)} />
      </div>
      {problem && <Problem onClose={() => setProblem("")}>{problem}</Problem>}
      {done && <div className="notice good">{done}</div>}
      {part === "requests" ? (
        <Shelf key={`requests ${wanted}`} label="Yêu cầu đã lưu" items={kept} keyOf={(text) => text} width={290} height={112}>
          {(text) => (
            <article className="ware" aria-label={text}>
              <header>
                <span className="gone">
                  <Icon name="remember" /> <span className="muted">Yêu cầu đã lưu</span>
                </span>
                <Delete
                  label={`Xóa yêu cầu ${text}`}
                  onDelete={() => {
                    forgetRequest(text);
                    setRequests(loadRequests());
                  }}
                />
                <button disabled={!canUse} title={use} onClick={() => onStart(text)}>
                  Dùng
                </button>
              </header>
              <p title={text}>{text}</p>
            </article>
          )}
        </Shelf>
      ) : within(part).length === 0 ? (
        <p className="muted">Không tìm thấy kỹ năng nào. Thử từ khác, hoặc xem trong Kho tiện ích.</p>
      ) : (
        <Shelf key={`${part} ${wanted}`} label="Kỹ năng" items={within(part)} keyOf={(skill) => skill.id} width={290} height={112}>
          {(skill) => (
            <article className="ware" aria-label={skill.title}>
              <header>
                <button className="open" onClick={() => setShown(skill)}>
                  <SkillIcon id={skill.id} title={skill.title} />
                  <span>
                    <strong title={skill.title}>{skill.title}</strong>
                    <span className="muted">{groupOf(skill)}</span>
                  </span>
                </button>
                <button disabled={!canUse} title={use} onClick={() => onUse(skill)}>
                  Dùng
                </button>
              </header>
              <p className="muted" title={skill.description}>
                {skill.description}
              </p>
            </article>
          )}
        </Shelf>
      )}
      {shown && (
        <Dialog title={shown.title} onClose={() => setShown(null)}>
          <p className="muted">{shown.description}</p>
          <div className="rich guide">
            <Rich text={shown.instructions} onCite={() => undefined} />
          </div>
          <div className="actions">
            <button className="primary" disabled={!canUse} title={use} onClick={() => onUse(shown)}>
              Dùng
            </button>
            {shown.own && (
              <>
                <button title="Lưu thành file .zip để gửi cho người khác" onClick={() => void share(shown).then(() => setShown(null))}>
                  <Icon name="share" /> Chia sẻ
                </button>
                <Delete label={`Xóa kỹ năng ${shown.title}`} text="Xóa" onDelete={() => void attempt(() => api.deleteSkill(shown.id)).then(() => setShown(null))} />
              </>
            )}
            <button className="quiet end" onClick={() => setShown(null)}>
              Đóng
            </button>
          </div>
        </Dialog>
      )}
    </div>
  );
}
