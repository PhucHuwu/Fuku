import { useState } from "react";
import { api } from "../api";
import { TextArea, useSaveOnLeave } from "../ui";
import type { StepProps } from "./Project";

export function QuestionsStep({ view, busy, reload, start, go, attempt }: StepProps) {
  const { project } = view;
  const questions = project.questions ?? [];
  const [answers, setAnswers] = useState<Record<string, string>>(Object.fromEntries(questions.map((question) => [question.id, question.answer])));
  const [editing, setEditing] = useState<Record<string, boolean>>({});
  const open = questions.filter((question) => !answers[question.id]?.trim()).length;
  const answer = (id: string, text: string) => setAnswers({ ...answers, [id]: text });

  const changed = questions.some((question) => (answers[question.id] ?? "").trim() !== question.answer);
  const save = () =>
    attempt(async () => {
      if (changed) await api.saveAnswers(project.id, answers);
      await reload();
    });
  useSaveOnLeave(async () => changed && (await save()));

  async function next() {
    if (!(await save())) return;
    if (project.outline) go("outline");
    else await start({ step: "outline" });
  }

  return (
    <>
      <h2>Những điều cần hỏi bạn</h2>
      <p className="muted">Tài liệu nguồn chưa nói rõ các điểm này. Câu nào chưa biết thì để trống, AI sẽ ghi vào mục "Điểm cần xác nhận".</p>
      <ol className="questions">
        {questions.map((question) => {
          const value = answers[question.id] ?? "";
          const other = editing[question.id] || (value !== "" && !question.options.includes(value)) || question.options.length === 0;
          return (
            <li key={question.id} className="card">
              <h3>{question.text}</h3>
              <p className="muted">{question.why}</p>
              <div className="options" role="group" aria-label={question.text}>
                {question.options.map((option) => (
                  <button
                    key={option}
                    aria-pressed={!other && value === option}
                    onClick={() => {
                      setEditing({ ...editing, [question.id]: false });
                      answer(question.id, value === option ? "" : option);
                    }}
                  >
                    {option}
                  </button>
                ))}
                {question.options.length > 0 && (
                  <button aria-pressed={other} onClick={() => setEditing({ ...editing, [question.id]: !other })}>
                    Trả lời khác
                  </button>
                )}
              </div>
              {other && <TextArea aria-label="Câu trả lời của bạn" placeholder="Câu trả lời của bạn" value={value} onChange={(event) => answer(question.id, event.target.value)} />}
            </li>
          );
        })}
      </ol>
      <div className="actions">
        <button className="primary" disabled={busy} onClick={() => void next()}>
          {project.outline ? "Lưu câu trả lời" : "Lập danh sách chức năng"}
        </button>
        {open > 0 && <span className="muted">Còn {open} câu để trống.</span>}
      </div>
    </>
  );
}
