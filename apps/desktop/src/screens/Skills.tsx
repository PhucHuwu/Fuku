import { t } from "../i18n";
import { useState } from "react";
import { api, type Role, type Skill } from "../api";
import { fileName, fold } from "../logic";
import { forgetPrompt, keepPrompt, loadPrompts, outlined, readyPrompts, type Prompt } from "../prompts";
import { askWhere } from "../settings";
import { Delete, Dialog, Icon, Problem, Rich, SkillIcon } from "../ui";
import { Shelf, Tabs } from "../shelf";
import { PromptForm } from "./Prompts";

export const ROLES: { role: Role; name: string }[] = [
  { role: "ba", name: "BA" },
  { role: "tester", name: "Tester" },
  { role: "common", name: t("Dùng chung") },
];

export type Part = Role | "all" | "own" | "prompts";
const nameOf = (wanted: Role) => ROLES.find(({ role }) => role === wanted)!.name;
/** A ready prompt is for a role. */
type Offered = Prompt & { role?: Role };

type Props = {
  part: Part;
  onPart: (part: Part) => void;
  skills: Skill[];
  canUse: boolean;
  onUse: (skill: Skill) => void;
  onPrompt: (prompt: Prompt) => void;
  onMarket: () => void;
  onChange: () => Promise<unknown>;
};

export function Skills({ part: chosen, onPart, skills, canUse, onUse, onPrompt, onMarket, onChange }: Props) {
  const [problem, setProblem] = useState("");
  const [done, setDone] = useState("");
  const [prompts, setPrompts] = useState(loadPrompts);
  /** The prompt in the form, or nothing in it for a new one. */
  const [written, setWritten] = useState<Offered | "new" | null>(null);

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
      const file = await askWhere(`${skill.title}.zip`, t("Bộ skill"));
      if (!file) return;
      await api.exportSkill(skill.id, file);
      setDone(t("Đã lưu {0}. Người nhận thêm vào ở Marketplace, mục Từ file .zip.", fileName(file)));
    });
  // Another project may have no skills of its own.
  const part = chosen === "own" && !skills.some((skill) => skill.own) ? "all" : chosen;
  const [wanted, setWanted] = useState("");
  const [shown, setShown] = useState<Skill | null>(null);
  const words = fold(wanted).split(/\s+/).filter(Boolean);
  const fits = (text: string) => words.every((word) => fold(text).includes(word));
  const found = [...skills.filter((skill) => skill.own), ...ROLES.flatMap(({ role }) => skills.filter((skill) => !skill.own && skill.role === role))].filter((skill) =>
    fits(`${skill.title} ${skill.summary}`),
  );
  const within = (part: Part) => found.filter((skill) => part === "all" || (part === "own" ? skill.own : !skill.own && skill.role === part));
  const offered: Offered[] = [...prompts, ...readyPrompts(prompts)].filter(({ title, text }) => fits(`${title} ${text}`));
  const use = canUse ? undefined : t("Hãy mở một dự án trước");
  const sample = skills.find((skill) => skill.id === "learn-sample");

  return (
    <div className="page fit">
      <header className="top">
        <div>
          <h1>{part === "prompts" ? t("Prompt") : t("Skill")}</h1>
          <p className="muted">
            {part === "prompts"
              ? t("Câu yêu cầu viết sẵn, có chỗ để điền mỗi lần dùng. Gõ / trong khung chat để chọn.")
              : t("Mỗi skill dạy AI cách làm một loại tài liệu. AI tự chọn skill hợp với yêu cầu, hoặc bạn gõ / trong khung chat để chọn.")}
          </p>
        </div>
        <div className="actions">
          {part === "prompts" ? (
            <button className="primary" onClick={() => setWritten("new")}>
              {t("Tạo prompt")}
            </button>
          ) : (
            <>
              <button onClick={onMarket}>
                <Icon name="market" /> {t("Thêm từ Marketplace")}
              </button>
              {sample && (
                <button className="primary" disabled={!canUse} title={use} onClick={() => onUse(sample)}>
                  {t("Tạo từ tài liệu mẫu")}
                </button>
              )}
            </>
          )}
        </div>
      </header>
      <div className="filters">
        <Tabs
          label={t("Nhóm skill")}
          chosen={part}
          onChoose={onPart}
          tabs={[
            { id: "all", name: t("Tất cả"), count: found.length },
            ...(skills.some((skill) => skill.own) ? [{ id: "own" as const, name: t("Đã thêm"), count: within("own").length }] : []),
            ...ROLES.map(({ role, name }) => ({ id: role, name, count: within(role).length })),
            { id: "prompts", name: t("Prompt"), count: offered.length },
          ]}
        />
        <input
          type="search"
          aria-label={t("Tìm skill")}
          placeholder={part === "prompts" ? t("Tìm prompt") : t("Tìm skill")}
          value={wanted}
          onChange={(event) => setWanted(event.target.value)}
        />
      </div>
      {problem && <Problem onClose={() => setProblem("")}>{problem}</Problem>}
      {done && <div className="notice good">{done}</div>}
      {part === "prompts" ? (
        offered.length > 0 ? (
          <Shelf key={`prompts ${wanted}`} label={t("Prompt")} items={offered} keyOf={({ role, text }) => `${role} ${text}`} width={290} height={112}>
            {(prompt) => (
              <article className="ware" aria-label={prompt.title}>
                <header>
                  <button className="open" title={t("Xem và sửa")} onClick={() => setWritten(prompt)}>
                    <span className="tile">
                      <Icon name="remember" />
                    </span>
                    <span>
                      <strong>{prompt.title}</strong>
                      <span className="muted">{prompt.role ? t("Có sẵn · {0}", nameOf(prompt.role)) : t("Của bạn")}</span>
                    </span>
                  </button>
                  <button disabled={!canUse} title={use} onClick={() => onPrompt(prompt)}>
                    {t("Dùng")}
                  </button>
                </header>
                <p className="muted" title={outlined(prompt.text)}>
                  {outlined(prompt.text)}
                </p>
              </article>
            )}
          </Shelf>
        ) : (
          <p className="muted">{t("Không tìm thấy prompt nào. Thử từ khác, hoặc tạo prompt của bạn.")}</p>
        )
      ) : within(part).length === 0 ? (
        <p className="muted">{t("Không tìm thấy skill nào. Thử từ khác, hoặc xem trong Marketplace.")}</p>
      ) : (
        <Shelf key={`${part} ${wanted}`} label={t("Skill")} items={within(part)} keyOf={(skill) => skill.id} width={290} height={112}>
          {(skill) => (
            <article className="ware" aria-label={skill.title}>
              <header>
                <button className="open" onClick={() => setShown(skill)}>
                  <SkillIcon id={skill.id} title={skill.title} />
                  <span>
                    <strong title={skill.title}>{skill.title}</strong>
                    <span className="muted">{skill.own ? t("Đã thêm") : nameOf(skill.role)}</span>
                  </span>
                </button>
                <button disabled={!canUse} title={use} onClick={() => onUse(skill)}>
                  {t("Dùng")}
                </button>
              </header>
              <p className="muted" title={skill.summary}>
                {skill.summary}
              </p>
            </article>
          )}
        </Shelf>
      )}
      {written && (
        <PromptForm
          prompt={written === "new" ? undefined : written}
          title={written === "new" ? t("Tạo prompt") : written.role ? t("Sửa thành prompt của bạn") : t("Sửa prompt")}
          onClose={() => setWritten(null)}
          onSave={(prompt) => {
            keepPrompt(prompt, written === "new" || written.role ? undefined : written);
            setPrompts(loadPrompts());
            setWritten(null);
          }}
          onDelete={
            written === "new" || written.role
              ? undefined
              : () => {
                  forgetPrompt(written);
                  setPrompts(loadPrompts());
                  setWritten(null);
                }
          }
        />
      )}
      {shown && (
        <Dialog title={shown.title} onClose={() => setShown(null)}>
          <p className="muted">{shown.summary}</p>
          <details className="technical">
            <summary>{t("Chỉ dẫn cho AI")}</summary>
            <div className="rich guide">
              <Rich text={shown.instructions} onCite={() => undefined} />
            </div>
          </details>
          <div className="actions">
            <button className="primary" disabled={!canUse} title={use} onClick={() => onUse(shown)}>
              {t("Dùng")}
            </button>
            {shown.own && (
              <>
                <button title={t("Lưu thành file .zip để gửi cho người khác")} onClick={() => void share(shown).then(() => setShown(null))}>
                  <Icon name="share" /> {t("Chia sẻ")}
                </button>
                <Delete
                  label={t("Xóa skill {0}", shown.title)}
                  text={t("Xóa")}
                  onDelete={() => void attempt(() => api.deleteSkill(shown.id)).then(() => setShown(null))}
                />
              </>
            )}
            <button className="quiet end" onClick={() => setShown(null)}>
              {t("Đóng")}
            </button>
          </div>
        </Dialog>
      )}
    </div>
  );
}
