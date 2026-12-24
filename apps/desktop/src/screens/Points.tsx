// What is still open in a document. The user answers as much as they know, and the agent changes the document.
import { useState } from "react";
import type { Point } from "../api";
import { AGREED, choicesOf, decidedText } from "../logic";
import { Icon } from "../ui";
import { answers, type Answers } from "../unfinished";

const parted = (points: Point[]) => {
  const { remarks = [], listed = [] } = Object.groupBy(points, ({ remark }) => (remark ? "remarks" : "listed"));
  return { remarks, listed };
};
const answered = (points: Point[], given: Answers) => points.map((point) => ({ point, answer: given[point.text] ?? "" })).filter(({ answer }) => answer.trim());

type NoticeProps = { place: string; points: Point[]; onOpen: () => void; onClose: () => void };

/** Tells that a document waits for the user. */
export function OpenPoints({ place, points, onOpen, onClose }: NoticeProps) {
  const { remarks, listed } = parted(points);
  const given = answered(points, answers.of(place) ?? {}).length;
  return (
    <div className="notice asks" role="status">
      <Icon name="question" />
      <div>
        {given > 0
          ? `Đã trả lời ${given}/${points.length} điểm, chưa gửi AI`
          : listed.length > 0
            ? `${listed.length} điểm cần bạn xác nhận`
            : `${remarks.length} chỗ AI tự giả định, cần bạn xem lại`}
      </div>
      <button onClick={onOpen}>{given > 0 ? "Trả lời tiếp" : listed.length > 0 ? "Trả lời" : "Xem"}</button>
      <button className="icon" aria-label="Để sau" title="Để sau" onClick={onClose}>
        <Icon name="close" />
      </button>
    </div>
  );
}

type Props = {
  name: string;
  /** Where the answers are kept until they are sent. */
  place: string;
  points: Point[];
  onFind: (point: Point) => void;
  /** Sends a message right away. Returns whether that went well. */
  onSend: (text: string) => Promise<boolean>;
  onClose: () => void;
};

export function Points({ name, place, points, onFind, onSend, onClose }: Props) {
  const [given, setGiven] = useState<Answers>(() => answers.of(place) ?? {});
  const [sending, setSending] = useState(false);
  const change = (next: Answers) => {
    setGiven(next);
    answers.keep(place, next);
  };
  const { remarks, listed } = parted(points);
  const decided = answered(points, given);
  const send = async () => {
    setSending(true);
    const sent = await onSend(decidedText(name, decided));
    setSending(false);
    if (!sent) return;
    change({});
    onClose();
  };
  /** Answers all at once that have no answer yet. */
  const fill = (some: Point[], answerOf: (point: Point) => string) =>
    change({
      ...Object.fromEntries(some.map((point) => [point.text, answerOf(point)])),
      ...Object.fromEntries(Object.entries(given).filter(([, answer]) => answer.trim())),
    });
  const list = (some: Point[]) => (
    <ol>
      {some.map((point) => (
        <Field key={point.text} point={point} answer={given[point.text] ?? ""} onAnswer={(answer) => change({ ...given, [point.text]: answer })} onFind={onFind} />
      ))}
    </ol>
  );
  const proposed = listed.filter((point) => choicesOf(point).proposed);
  return (
    <>
      <div className="band">
        <span role="status">
          Đã trả lời {decided.length}/{points.length}
        </span>
        <button className="primary" disabled={sending || decided.length === 0} onClick={() => void send()}>
          <Icon name="skill" /> Gửi AI cập nhật
        </button>
        <button onClick={onClose}>Xong</button>
      </div>
      <div className="body points">
        {points.length === 0 && <p className="muted">Không còn điểm nào cần bạn xác nhận.</p>}
        {listed.length > 0 && (
          <section>
            <header>
              <h2>{listed.length} điểm cần bạn xác nhận</h2>
              {proposed.length > 1 && <button onClick={() => fill(proposed, (point) => choicesOf(point).proposed!)}>Theo mọi đề xuất</button>}
              <p className="muted">Biết câu nào trả lời câu đó, câu để trống vẫn còn trong danh sách.</p>
            </header>
            {list(listed)}
          </section>
        )}
        {remarks.length > 0 && (
          <details open={listed.length === 0}>
            <summary>
              {remarks.length} chỗ AI tự giả định
              <Icon name="forward" />
            </summary>
            <header>
              <p className="muted">Các chỗ này chưa có nguồn nên AI ghi “(Giả định, cần xác nhận)”.</p>
              {remarks.length > 1 && <button onClick={() => fill(remarks, () => AGREED)}>Đồng ý hết</button>}
            </header>
            {list(remarks)}
          </details>
        )}
      </div>
    </>
  );
}

type FieldProps = { point: Point; answer: string; onAnswer: (answer: string) => void; onFind: (point: Point) => void };

function Field({ point, answer, onAnswer, onFind }: FieldProps) {
  const { place, text, options, proposal } = point;
  const { choices, proposed } = choicesOf(point);
  return (
    <li>
      <fieldset>
        <legend>{text}</legend>
        <button className="quiet" title="Xem trong tài liệu" onClick={() => onFind(point)}>
          {place || "Xem trong tài liệu"} <Icon name="forward" />
        </button>
        {options.length > 0 && proposal && !/^[A-H]\W*$/.test(proposal) && <p className="muted">Đề xuất: {proposal}</p>}
        <div className="answers" role="radiogroup" aria-label={text}>
          {choices.map((choice) => (
            <button key={choice} role="radio" aria-checked={answer === choice} onClick={() => onAnswer(answer === choice ? "" : choice)}>
              {choice}
              {choice === proposed && <small>đề xuất</small>}
            </button>
          ))}
        </div>
        <textarea
          rows={1}
          aria-label={`Trả lời: ${text}`}
          placeholder={choices.length > 0 ? "Câu trả lời khác" : "Câu trả lời của bạn"}
          value={choices.includes(answer) ? "" : answer}
          onChange={(event) => onAnswer(event.target.value)}
        />
      </fieldset>
    </li>
  );
}
