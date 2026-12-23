import { useState } from "react";
import type { Question, Step } from "../api";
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
          {multiple && <small className="muted">Chọn được nhiều ý</small>}
          <div className="answers">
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
            aria-label={`Ý khác cho: ${question}`}
            placeholder={options.length > 0 ? "Ý khác" : "Câu trả lời của bạn"}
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
          Trả lời
        </button>
        {questions.length > 1 && <span className="muted">Câu nào để trống thì AI tự chọn.</span>}
      </div>
    </form>
  );
}

const STATES = { todo: "chưa làm", doing: "đang làm", done: "đã xong" };

/** What the agent is going to do, and how far it is. */
export function Plan({ steps, busy }: { steps: Step[]; busy: boolean }) {
  const done = steps.filter((step) => step.state === "done").length;
  return (
    <section className="card plan" aria-label="Các bước">
      <h2>
        Các bước <span className="muted">{`${done}/${steps.length}`}</span>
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
