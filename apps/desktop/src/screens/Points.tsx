// What is still open in a document. The user answers as much as they know, and the agent changes the document.
import { t } from "../i18n";
import { useState } from "react";
import type { Point } from "../api";
import { keepDecided } from "../asked";
import { AGREED, choicesOf, decidedText } from "../logic";
import { Note } from "../strip";
import { Icon } from "../ui";
import { answerers, answers, giveAnswer, placeOf, type Answers } from "../unfinished";

const parted = (points: Point[]) => {
  const { remarks = [], listed = [] } = Object.groupBy(points, ({ remark }) => (remark ? "remarks" : "listed"));
  return { remarks, listed };
};
const answered = (points: Point[], given: Answers) => points.map((point) => ({ point, answer: given[point.text] ?? "" })).filter(({ answer }) => answer.trim());

type NoticeProps = { place: string; points: Point[]; onOpen: () => void; onClose: () => void };

/** Tells that a document waits for the user. */
export function OpenPoints({ place, points, onOpen, onClose }: NoticeProps) {
  const { remarks, listed } = parted(points);
  answers.useChanges();
  const given = answered(points, answers.of(place) ?? {}).length;
  const [count, label, title] =
    given > 0
      ? [`${given}/${points.length}`, t("Đã trả lời {0}/{1}", given, points.length), t("Đã trả lời {0}/{1} điểm, chưa gửi AI", given, points.length)]
      : listed.length > 0
        ? [listed.length, t("{0} điểm cần xác nhận", listed.length), t("{0} điểm cần bạn xác nhận", listed.length)]
        : [remarks.length, t("{0} giả định", remarks.length), t("{0} chỗ AI tự giả định, cần bạn xem lại", remarks.length)];
  return <Note name="points" icon="question" tone="to-answer" label={label} brief={count} title={title} act={onOpen} close={{ label: t("Để sau"), act: onClose }} />;
}

type Props = {
  folder: string;
  name: string;
  points: Point[];
  onFind: (point: Point) => void;
  /** Sends a message right away. Returns whether that went well. */
  onSend: (text: string) => Promise<boolean>;
  onClose: () => void;
};

export function Points({ folder, name, points, onFind, onSend, onClose }: Props) {
  const place = placeOf(folder, name);
  answers.useChanges();
  const [given, who] = [answers.of(place) ?? {}, answerers.of(place) ?? {}];
  const [sending, setSending] = useState(false);
  const { remarks, listed } = parted(points);
  const decided = answered(points, given).map((one) => ({ ...one, documents: [name], by: who[one.point.text] }));
  const send = async () => {
    setSending(true);
    const sent = await onSend(decidedText(decided));
    setSending(false);
    if (!sent) return;
    answers.keep(place, null);
    answerers.keep(place, null);
    onClose();
    await keepDecided(folder, decided).catch(console.warn);
  };
  /** Answers all at once that have no answer yet. */
  const fill = (some: Point[], answerOf: (point: Point) => string) => {
    for (const point of some) if (!given[point.text]?.trim()) giveAnswer(place, point.text, answerOf(point));
  };
  const list = (some: Point[]) => (
    <ol>
      {some.map((point) => (
        <Field
          key={point.text}
          point={point}
          answer={given[point.text] ?? ""}
          by={who[point.text]}
          onAnswer={(answer) => giveAnswer(place, point.text, answer)}
          onFind={onFind}
        />
      ))}
    </ol>
  );
  const proposed = listed.filter((point) => choicesOf(point).proposed);
  return (
    <>
      <div className="band">
        <span role="status">{t("Đã trả lời {0}/{1}", decided.length, points.length)}</span>
        <button className="primary" disabled={sending || decided.length === 0} onClick={() => void send()}>
          <Icon name="skill" /> {t("Gửi AI cập nhật")}
        </button>
        <button onClick={onClose}>{t("Xong")}</button>
      </div>
      <div className="body points">
        {points.length === 0 && <p className="muted">{t("Không còn điểm nào cần bạn xác nhận.")}</p>}
        {listed.length > 0 && (
          <section>
            <header>
              <h2>{t("{0} điểm cần bạn xác nhận", listed.length)}</h2>
              {proposed.length > 1 && <button onClick={() => fill(proposed, (point) => choicesOf(point).proposed!)}>{t("Theo mọi đề xuất")}</button>}
              <p className="muted">{t("Biết câu nào trả lời câu đó, câu để trống vẫn còn trong danh sách.")}</p>
            </header>
            {list(listed)}
          </section>
        )}
        {remarks.length > 0 && (
          <details open={listed.length === 0}>
            <summary>
              {t("{0} chỗ AI tự giả định", remarks.length)}
              <Icon name="forward" />
            </summary>
            <header>
              <p className="muted">{t("Các chỗ này chưa có nguồn nên AI ghi “(Giả định, cần xác nhận)”.")}</p>
              {remarks.length > 1 && <button onClick={() => fill(remarks, () => AGREED)}>{t("Đồng ý hết")}</button>}
            </header>
            {list(remarks)}
          </details>
        )}
      </div>
    </>
  );
}

type FieldProps = { point: Point; answer: string; by: string | undefined; onAnswer: (answer: string) => void; onFind: (point: Point) => void };

function Field({ point, answer, by, onAnswer, onFind }: FieldProps) {
  const { place, text, options, proposal } = point;
  const { choices, proposed } = choicesOf(point);
  return (
    <li>
      <fieldset>
        <legend>{text}</legend>
        <div>
          <button className="quiet" title={t("Xem trong tài liệu")} onClick={() => onFind(point)}>
            {place || t("Xem trong tài liệu")} <Icon name="forward" />
          </button>
          {options.length > 0 && proposal && !/^[A-H]\W*$/.test(proposal) && <p className="muted">{t("Đề xuất: {0}", proposal)}</p>}
          <div className="answers" role="radiogroup" aria-label={text}>
            {choices.map((choice) => (
              <button key={choice} role="radio" aria-checked={answer === choice} onClick={() => onAnswer(answer === choice ? "" : choice)}>
                {choice}
                {choice === proposed && <small>{t("đề xuất")}</small>}
              </button>
            ))}
          </div>
          <textarea
            rows={1}
            aria-label={t("Trả lời: {0}", text)}
            placeholder={choices.length > 0 ? t("Câu trả lời khác") : t("Câu trả lời của bạn")}
            value={choices.includes(answer) ? "" : answer}
            onChange={(event) => onAnswer(event.target.value)}
          />
          {by && <p className="muted">{t("{0} trả lời", by)}</p>}
        </div>
      </fieldset>
    </li>
  );
}
