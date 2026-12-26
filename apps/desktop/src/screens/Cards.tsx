import { t } from "../i18n";
import { useState } from "react";
import type { Entry, Question, Step } from "../api";
import { answerText } from "../logic";
import { Icon, Spinner } from "../ui";

/** Questions of the agent. Without `onAnswer` they have been answered already. */
export function Questions({ questions, onAnswer }: { questions: Question[]; onAnswer?: (text: string) => void }) {
  const [chosen, setChosen] = useState<string[][]>(() => questions.map(() => []));
  const [other, setOther] = useState<string[]>(() => questions.map(() => ""));
  if (!onAnswer) {
    return (
      <ul className="card asking answered">
        {questions.map(({ question }) => (
          <li key={question}>{question}</li>
        ))}
      </ul>
    );
  }
  const pick = (index: number, option: string, multiple: boolean) => {
    const before = chosen[index]!;
    const has = before.includes(option);
    setChosen(chosen.with(index, has ? before.filter((one) => one !== option) : multiple ? [...before, option] : [option]));
    // One answer takes the place of the other.
    if (!multiple) setOther(other.with(index, ""));
  };
  const answers = questions.map((_, index) => [...chosen[index]!, other[index]!]);
  const ready = answers.some((answer) => answer.some((one) => one.trim()));
  const send = () => ready && onAnswer(answerText(questions, answers));
  return (
    <form
      className="card asking"
      onSubmit={(event) => {
        event.preventDefault();
        send();
      }}
    >
      {questions.map(({ question, options, multiple }, index) => (
        <fieldset key={index}>
          <legend>{question}</legend>
          {multiple && <small className="muted">{t("Chọn được nhiều ý")}</small>}
          <div className="answers" role={multiple ? "group" : "radiogroup"} aria-label={question}>
            {options.map((option) => (
              <button
                key={option}
                type="button"
                role={multiple ? "checkbox" : "radio"}
                aria-checked={chosen[index]!.includes(option)}
                onClick={() => pick(index, option, multiple)}
              >
                {option}
              </button>
            ))}
          </div>
          <input
            aria-label={t("Ý khác cho: {0}", question)}
            placeholder={options.length > 0 ? t("Ý khác") : t("Câu trả lời của bạn")}
            value={other[index]}
            onChange={(event) => {
              setOther(other.with(index, event.target.value));
              if (!multiple && event.target.value) setChosen(chosen.with(index, []));
            }}
          />
        </fieldset>
      ))}
      <div className="actions">
        <button className="primary" disabled={!ready}>
          {t("Trả lời")}
        </button>
        {questions.length > 1 && <span className="muted">{t("Câu nào để trống thì AI tự chọn.")}</span>}
      </div>
    </form>
  );
}

type OfferProps = { offer: Extract<Entry, { kind: "offer" }>; onConnect: () => void };

/** A service that the agent thinks would help. Nothing happens unless the user wants it. */
export function Offer({ offer: { title, address, reason }, onConnect }: OfferProps) {
  return (
    <section className="card invite" aria-label={t("Kết nối {0}", title)}>
      <Icon name="connect" />
      <div>
        <strong>{title}</strong>
        {reason && <p>{reason}</p>}
        <span className="muted">{address}</span>
      </div>
      <button className="primary" onClick={onConnect}>
        {t("Kết nối")}
      </button>
    </section>
  );
}

const STATES = { todo: t("chưa làm"), doing: t("đang làm"), done: t("đã xong") };

/** What the agent is going to do, and how far it is. */
export function Plan({ steps, busy }: { steps: Step[]; busy: boolean }) {
  const done = steps.filter((step) => step.state === "done").length;
  return (
    <section className="card plan" aria-label={t("Các bước")}>
      <h2>
        {t("Các bước")} <span className="muted">{`${done}/${steps.length}`}</span>
      </h2>
      <ol>
        {steps.map(({ text, state }, index) => (
          <li key={index} className={state}>
            {state === "done" ? <Icon name="check" /> : state === "doing" && busy ? <Spinner /> : <span className="open-step" />}
            <span>{text}</span>
            <span className="hidden">{STATES[state]}</span>
          </li>
        ))}
      </ol>
    </section>
  );
}
