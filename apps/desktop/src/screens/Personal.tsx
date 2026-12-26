import { t } from "../i18n";
import { useState } from "react";
import type { About as Told, Preferences } from "../api";

type AboutProps = { preferences: Preferences; onSave: (preferences: Preferences) => Promise<boolean> };

/** What the agent knows about the user in every project. */
export function About({ preferences, onSave }: AboutProps) {
  const [about, setAbout] = useState(preferences.about);
  const [saved, setSaved] = useState(false);
  const field = (name: keyof Told, label: string, placeholder: string, Input: "input" | "textarea" = "input") => (
    <label>
      {label}
      <Input
        placeholder={placeholder}
        value={about[name]}
        onChange={(event) => {
          setSaved(false);
          setAbout({ ...about, [name]: event.target.value });
        }}
      />
    </label>
  );
  const same = JSON.stringify(about) === JSON.stringify(preferences.about);
  return (
    <section className="group">
      <p className="muted">{t("AI dùng trong mọi dự án, ví dụ để ghi tên tác giả hoặc viết đúng ý bạn. Có thể để trống.")}</p>
      <form
        className="card form"
        onSubmit={(event) => {
          event.preventDefault();
          void onSave({ ...preferences, about }).then(setSaved);
        }}
      >
        <div className="columns">
          {field("name", t("Tên"), t("Nguyễn Thị Lan"))}
          {field("role", t("Vai trò"), "BA, tester, PM")}
          {field("organisation", t("Tổ chức"), t("Tên công ty hoặc phòng ban"))}
        </div>
        {field("wishes", t("Bạn muốn AI làm việc thế nào"), t("Ví dụ: trả lời thật ngắn, luôn hỏi trước khi đổi cấu trúc tài liệu"), "textarea")}
        <div className="actions">
          <button className="primary" disabled={same}>
            {t("Lưu thông tin")}
          </button>
          {saved && same && <span className="muted">{t("Đã lưu. AI áp dụng từ tin nhắn tiếp theo.")}</span>}
        </div>
      </form>
    </section>
  );
}
