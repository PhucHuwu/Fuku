import { t } from "../i18n";
import { useEffect, useRef, useState } from "react";
import { sourceFiles } from "../api";
import { blanksOf, DOCUMENT, filled, isDocument, outlined, type Blank, type Prompt } from "../prompts";
import { Delete, Dialog } from "../ui";

const capital = (text: string) => text[0]!.toUpperCase() + text.slice(1);

type FillInProps = {
  prompt: Prompt;
  folder: string;
  /** The documents of the project, first the one that is open. */
  documents: string[];
  onDone: (text: string) => void;
  onClose: () => void;
};

/** Asks for what belongs into the blanks of a prompt. */
export function FillIn({ prompt, folder, documents, onDone, onClose }: FillInProps) {
  const blanks = blanksOf(prompt.text);
  const usual = ({ name, choices }: Blank) => choices[0] ?? (isDocument(name) ? documents[0] : undefined) ?? "";
  const [given, setGiven] = useState<Record<string, string>>(() => Object.fromEntries(blanks.map((blank) => [blank.name, usual(blank)])));
  const complete = blanks.every(({ name }) => given[name]!.trim());
  const form = useRef<HTMLFormElement>(null);
  return (
    <Dialog title={prompt.title} onClose={onClose}>
      <p className="outlined">{outlined(prompt.text)}</p>
      <form
        ref={form}
        className="fields"
        onSubmit={(event) => {
          event.preventDefault();
          if (complete) onDone(filled(prompt.text, Object.fromEntries(Object.entries(given).map(([name, value]) => [name, value.trim()]))));
        }}
        onKeyDown={(event) => {
          if (event.key !== "Enter" || event.shiftKey || event.nativeEvent.isComposing || !(event.target as Element).matches("textarea, input")) return;
          event.preventDefault();
          const empty = [...form.current!.querySelectorAll<HTMLTextAreaElement | HTMLInputElement>("textarea, input")].find(({ value }) => !value.trim());
          if (empty) empty.focus();
          else form.current!.requestSubmit();
        }}
      >
        {blanks.map((blank) => (
          <Field
            key={blank.name}
            blank={blank}
            folder={folder}
            documents={documents}
            value={given[blank.name]!}
            onChange={(value) => setGiven((given) => ({ ...given, [blank.name]: value }))}
          />
        ))}
        <div className="actions">
          <button className="primary" disabled={!complete}>
            {t("Đưa vào khung chat")}
          </button>
          <button type="button" className="quiet" onClick={onClose}>
            {t("Hủy")}
          </button>
        </div>
      </form>
    </Dialog>
  );
}

type FieldProps = { blank: Blank; folder: string; documents: string[]; value: string; onChange: (value: string) => void };

/** Few short choices fit into one line. */
const SHORT = 45;

function Field({ blank: { name, choices }, folder, documents, value, onChange }: FieldProps) {
  const label = capital(name);
  if (choices.length > 0 && choices.length <= 4 && choices.join("").length <= SHORT) {
    return (
      <div className="field">
        <span>{label}</span>
        <div className="roles" role="radiogroup" aria-label={label}>
          {choices.map((one) => (
            <button key={one} type="button" role="radio" aria-checked={one === value} onClick={() => onChange(one)}>
              {one}
            </button>
          ))}
        </div>
      </div>
    );
  }
  if (choices.length > 0) {
    return (
      <label className="field">
        <span>{label}</span>
        <select value={value} onChange={(event) => onChange(event.target.value)}>
          {choices.map((one) => (
            <option key={one}>{one}</option>
          ))}
        </select>
      </label>
    );
  }
  if (isDocument(name)) return <DocumentField label={label} folder={folder} documents={documents} value={value} onChange={onChange} />;
  return (
    <label className="field">
      <span>{label}</span>
      <textarea rows={Math.min(8, value.split("\n").length)} value={value} onChange={(event) => onChange(event.target.value)} />
    </label>
  );
}

/** Files that people write. */
const WRITTEN = /\.(docx|xlsx|xls|pptx|pdf|md|txt|csv|html)$/i;
const OTHER = "\n";

type DocumentFieldProps = Omit<FieldProps, "blank"> & { label: string };

function DocumentField({ label, folder, documents, value, onChange }: DocumentFieldProps) {
  const [files, setFiles] = useState<string[] | null>(null);
  /** The user types a name that is not in the list. */
  const [free, setFree] = useState(false);
  useEffect(() => {
    sourceFiles(folder).then(
      (found) => setFiles(found.map(({ path }) => path).filter((path) => WRITTEN.test(path))),
      () => setFiles([]),
    );
  }, [folder]);
  const first = documents[0] ?? files?.[0];
  useEffect(() => {
    if (!value && first && !free) onChange(first);
  }, [value, first, free, onChange]);
  if (free || (files?.length === 0 && documents.length === 0)) {
    return (
      <label className="field">
        <span>{label}</span>
        <input autoFocus={free} value={value} onChange={(event) => onChange(event.target.value)} />
      </label>
    );
  }
  const group = (label: string, names: string[]) =>
    names.length > 0 && (
      <optgroup label={label}>
        {names.map((name) => (
          <option key={name}>{name}</option>
        ))}
      </optgroup>
    );
  return (
    <label className="field">
      <span>{label}</span>
      <select
        value={value}
        onChange={(event) => {
          const next = event.target.value;
          if (next === OTHER) setFree(true);
          onChange(next === OTHER ? "" : next);
        }}
      >
        {group(t("Đã viết"), documents)}
        {group(t("File của dự án"), files ?? [])}
        <option value={OTHER}>{t("Khác…")}</option>
      </select>
    </label>
  );
}

/** What can be put into a prompt, and the part of it that the user will want to change. */
const BLANKS: [name: string, title: string, text: string, part: string][] = [
  [t("Ô để điền"), t("Một chỗ để gõ mỗi lần dùng"), t("{{tên ô}}"), t("tên ô")],
  [t("Ô để chọn"), t("Một chỗ để chọn từ vài phương án"), t("{{tên ô: phương án 1|phương án 2}}"), t("tên ô: phương án 1|phương án 2")],
  [t("Tài liệu"), t("Chọn một tài liệu của dự án mỗi lần dùng"), `{{${DOCUMENT}}}`, ""],
];

type PromptFormProps = {
  /** Missing for a new one. */
  prompt?: Prompt;
  title: string;
  onSave: (prompt: Prompt) => void;
  onDelete?: () => void;
  onClose: () => void;
};

export function PromptForm({ prompt, title: heading, onSave, onDelete, onClose }: PromptFormProps) {
  const [title, setTitle] = useState(prompt?.title ?? "");
  const [text, setText] = useState(prompt?.text ?? "");
  const field = useRef<HTMLTextAreaElement>(null);
  const names = blanksOf(text).map(({ name }) => name);
  const put = (words: string, part: string) => {
    const box = field.current!;
    const start = box.selectionStart;
    box.setRangeText(words, start, box.selectionEnd, "end");
    setText(box.value);
    box.focus();
    const from = start + words.indexOf(part);
    if (part) box.setSelectionRange(from, from + part.length);
  };
  return (
    <Dialog title={heading} steady onClose={onClose}>
      <form
        className="fields"
        onSubmit={(event) => {
          event.preventDefault();
          if (text.trim()) onSave({ title, text });
        }}
      >
        <label className="field">
          <span>{t("Tên")}</span>
          <input value={title} placeholder={t("Để trống thì lấy câu đầu của nội dung")} onChange={(event) => setTitle(event.target.value)} />
        </label>
        <label className="field">
          <span>{t("Nội dung")}</span>
          <textarea ref={field} rows={7} value={text} placeholder={t("Ví dụ: Tóm tắt {{tài liệu}} cho khách hàng")} onChange={(event) => setText(event.target.value)} />
        </label>
        <div className="blanks">
          <span className="muted">{t("Thêm chỗ đổi mỗi lần dùng:")}</span>
          {BLANKS.map(([name, title, words, part]) => (
            <button key={name} type="button" title={title} onClick={() => put(words, part)}>
              {name}
            </button>
          ))}
        </div>
        {names.length > 0 && <p className="muted">{t("Mỗi lần dùng, Fuku hỏi: {0}.", names.join(", "))}</p>}
        <div className="actions">
          <button className="primary" disabled={!text.trim()}>
            {t("Lưu")}
          </button>
          <button type="button" className="quiet" onClick={onClose}>
            {t("Hủy")}
          </button>
          {onDelete && <Delete label={t("Xóa prompt {0}", prompt!.title)} text={t("Xóa")} onDelete={onDelete} />}
        </div>
      </form>
    </Dialog>
  );
}
