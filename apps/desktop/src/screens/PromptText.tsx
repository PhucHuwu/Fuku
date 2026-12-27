import { t } from "../i18n";
import { EditorView } from "prosemirror-view";
import { useEffect, useRef, useState } from "react";
import { begin, change, choiceOf, chosenIn, leave, nameOf, put, textOf, type Chosen } from "../prompting";
import { choicesIn, DOCUMENT, isDocument, type Blank } from "../prompts";
import { Icon } from "../ui";

/** What can be put into a prompt. */
const KINDS: [name: string, title: string, blank: Blank][] = [
  [t("Ô để điền"), t("Một chỗ để gõ mỗi lần dùng"), { name: t("tên ô"), choices: [] }],
  [t("Ô để chọn"), t("Một chỗ để chọn từ vài phương án"), { name: t("tên ô"), choices: [t("phương án 1"), t("phương án 2")] }],
  [t("Tài liệu§one"), t("Chọn một tài liệu của dự án mỗi lần dùng"), { name: DOCUMENT, choices: [] }],
];

/** Where people write a prompt. `value` is the text at the start. */
export function PromptText({ value, onChange }: { value: string; onChange: (text: string) => void }) {
  const box = useRef<HTMLDivElement>(null);
  const view = useRef<EditorView>(null!);
  const [chosen, setChosen] = useState<Chosen | null>(null);
  /** Where the user has just put in a label, whose name comes next. */
  const [fresh, setFresh] = useState<number | null>(null);
  const latest = useRef(onChange);
  latest.current = onChange;
  useEffect(() => {
    const made = new EditorView(box.current, {
      state: begin(value),
      dispatchTransaction(transaction) {
        made.updateState(made.state.apply(transaction));
        const next = chosenIn(made.state);
        setChosen(next);
        if (!next) setFresh(null);
        if (transaction.docChanged) latest.current(textOf(made.state.doc));
      },
    });
    view.current = made;
    return () => made.destroy();
  }, []);

  const add = (blank: Blank) => {
    const { state } = view.current;
    const transaction = put(state, blank);
    view.current.dispatch(transaction);
    setFresh(transaction.selection.from);
  };
  const goBack = (at: number, gone: boolean) => {
    view.current.dispatch(leave(view.current.state, at, gone));
    view.current.focus();
  };
  return (
    <div className="prompting">
      <div ref={box} />
      {chosen && (
        <Label
          key={chosen.at}
          blank={chosen.blank}
          isNew={chosen.at === fresh}
          onChange={(blank) => view.current.dispatch(change(view.current.state, chosen.at, blank))}
          onDone={(gone) => goBack(chosen.at, gone)}
        />
      )}
      <div className="blanks">
        <span className="muted">{t("Thêm chỗ đổi mỗi lần dùng:")}</span>
        {KINDS.map(([name, title, blank]) => (
          <button key={name} type="button" title={title} onClick={() => add(blank)}>
            {name}
          </button>
        ))}
      </div>
    </div>
  );
}

type LabelProps = {
  blank: Blank;
  /** The user has just put it in, and gives it a name now. */
  isNew: boolean;
  onChange: (blank: Blank) => void;
  onDone: (gone: boolean) => void;
};

/** What a label is called, and what there is to choose from. */
function Label({ blank, isNew, onChange, onDone }: LabelProps) {
  const [name, setName] = useState(blank.name);
  const [choices, setChoices] = useState(blank.choices.join("\n"));
  // The fields stay when somebody types the word for a document as the beginning of a longer name.
  const [isFixed] = useState(isDocument(blank.name));
  const change = (name: string, choices: string) => {
    setName(name);
    setChoices(choices);
    onChange({ name: name.trim() || t("tên ô"), choices: choicesIn(choices, "\n") });
  };
  const finish = (event: React.KeyboardEvent) => {
    if (event.key !== "Enter" || event.nativeEvent.isComposing) return;
    event.preventDefault();
    onDone(false);
  };
  return (
    <div className="label" role="group" aria-label={t("Ô “{0}”", blank.name)}>
      {isFixed ? (
        <p className="muted">{t("Mỗi lần dùng, bạn chọn một tài liệu của dự án.")}</p>
      ) : (
        <>
          <label className="field">
            <span>{t("Tên ô")}</span>
            <input
              autoFocus={isNew}
              value={name}
              onFocus={(event) => event.target.select()}
              onChange={(event) => change(nameOf(event.target.value), choices)}
              onKeyDown={finish}
            />
          </label>
          <label className="field">
            <span>{t("Các lựa chọn")}</span>
            <textarea
              rows={2}
              value={choices}
              placeholder={t("Mỗi dòng một lựa chọn. Để trống thì gõ tự do.")}
              onChange={(event) => change(name, choiceOf(event.target.value))}
            />
          </label>
        </>
      )}
      <button type="button" className="quiet" onClick={() => onDone(true)}>
        <Icon name="trash" /> {t("Xóa ô này")}
      </button>
    </div>
  );
}
