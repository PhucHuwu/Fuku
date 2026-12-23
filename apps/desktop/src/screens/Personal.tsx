import { useEffect, useState } from "react";
import { api, type About as Told, type Preferences, type Usage as Used } from "../api";
import { LIMITS, resets, taken } from "../logic";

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
      <h2>Về bạn</h2>
      <p className="muted">AI dùng trong mọi dự án, ví dụ để ghi tên tác giả hoặc viết đúng ý bạn. Có thể để trống.</p>
      <form
        className="card form"
        onSubmit={(event) => {
          event.preventDefault();
          void onSave({ ...preferences, about }).then(setSaved);
        }}
      >
        <div className="columns">
          {field("name", "Tên", "Nguyễn Thị Lan")}
          {field("role", "Vai trò", "BA, tester, PM")}
          {field("organisation", "Tổ chức", "Tên công ty hoặc phòng ban")}
        </div>
        {field("wishes", "Bạn muốn AI làm việc thế nào", "Ví dụ: trả lời thật ngắn, luôn hỏi trước khi đổi cấu trúc tài liệu", "textarea")}
        <div className="actions">
          <button className="primary" disabled={same}>
            Lưu thông tin
          </button>
          {saved && same && <span className="muted">Đã lưu. AI áp dụng từ tin nhắn tiếp theo.</span>}
        </div>
      </form>
    </section>
  );
}

const PERIODS: [number, string][] = [
  [1, "Hôm nay"],
  [7, "7 ngày"],
  [30, "30 ngày"],
];
const count = (number: number) => number.toLocaleString("vi-VN");

/** What the AI has taken on this computer. */
export function Usage() {
  const [used, setUsed] = useState<Used | null>(null);
  useEffect(() => {
    api.usage().then(setUsed, () => undefined);
  }, []);
  if (!used) return null;
  return (
    <section className="group" aria-label="Mức sử dụng AI">
      <h2>Mức sử dụng AI</h2>
      {used.answers.length === 0 ? (
        <p className="muted">Chưa có câu trả lời nào trong 30 ngày qua.</p>
      ) : (
        <div className="card">
          <table className="figures">
            <thead>
              <tr>
                <th></th>
                <th>Câu trả lời</th>
                <th>Token đọc</th>
                <th>Token viết</th>
              </tr>
            </thead>
            <tbody>
              {PERIODS.map(([days, name]) => {
                const sum = taken(used.answers, days);
                return (
                  <tr key={days}>
                    <th>{name}</th>
                    <td>{count(sum.answers)}</td>
                    <td>{count(sum.input)}</td>
                    <td>{count(sum.output)}</td>
                  </tr>
                );
              })}
            </tbody>
          </table>
        </div>
      )}
      {used.limits.map(({ period, used, resets: until }) => (
        <p key={period}>
          Đã dùng <strong>{Math.round(used * 100)}%</strong> {LIMITS[period]} của tài khoản Claude, đặt lại {resets(until)}.
        </p>
      ))}
      <p className="muted">Token là đơn vị tính chữ của AI. Fuku đếm trên máy này, không tính câu trả lời bị dừng.</p>
    </section>
  );
}
