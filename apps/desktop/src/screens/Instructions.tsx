import { useEffect, useState } from "react";
import { api } from "../api";
import { Problem } from "../ui";

const EXAMPLES = [
  "Gọi người dùng là “khách hàng”, không dùng “user”.",
  "Đánh mã use case dạng UC-001, test case dạng TC-<chức năng>-001.",
  "Người đọc là khách hàng, không rành kỹ thuật. Câu ngắn, tránh từ tiếng Anh.",
  "Mọi màn hình nhập liệu đều phải có bảng mô tả trường.",
];

/** What the agent keeps to in every conversation of this project. */
export function Instructions({ folder }: { folder: string }) {
  const [saved, setSaved] = useState<string | null>(null);
  const [text, setText] = useState("");
  const [problem, setProblem] = useState("");
  useEffect(() => {
    api.instructions(folder).then(
      (text) => {
        setSaved(text);
        setText(text);
      },
      (error) => setProblem(String(error)),
    );
  }, [folder]);
  const save = async () => {
    try {
      setProblem("");
      await api.saveInstructions(folder, text);
      setSaved(text);
    } catch (error) {
      setProblem(String(error));
    }
  };
  return (
    <div className="page">
      <header>
        <h1>Quy ước dự án</h1>
        <p className="lead">Viết một lần, AI làm theo trong mọi cuộc trò chuyện của dự án này: cách gọi tên, cách đánh mã, văn phong, điều bắt buộc.</p>
      </header>
      {problem && <Problem onClose={() => setProblem("")}>{problem}</Problem>}
      <textarea
        className="notes"
        aria-label="Quy ước dự án"
        placeholder="Mỗi quy ước một dòng"
        disabled={saved === null}
        value={text}
        onChange={(event) => setText(event.target.value)}
      />
      <div className="actions">
        <button className="primary" disabled={saved === null || text === saved} onClick={() => void save()}>
          Lưu quy ước
        </button>
        {saved !== null && text === saved && saved.trim() && <span className="muted">Đã lưu. AI áp dụng từ tin nhắn tiếp theo.</span>}
      </div>
      <section className="group">
        <h2>Bấm để thêm ví dụ</h2>
        <ul className="files">
          {EXAMPLES.map((example) => (
            <li key={example}>
              <button
                className="quiet"
                disabled={saved === null || text.includes(example)}
                onClick={() => setText((text) => (text.trim() ? `${text.trimEnd()}\n${example}` : example))}
              >
                {example}
              </button>
            </li>
          ))}
        </ul>
      </section>
    </div>
  );
}
