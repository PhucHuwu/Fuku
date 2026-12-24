// What the user does with a document by themselves: change, compare and check it.
import { useEffect, useMemo, useState } from "react";
import { api, type Document } from "../api";
import { load, save } from "../kept";
import { compare, splitName } from "../logic";
import { loadSettings } from "../settings";
import { Icon, Problem, Rich } from "../ui";

type Edit = { version: number; before: string; text: string };

const EDITS = "edits";
/** What the user has changed and not saved yet. It survives closing the preview, and Fuku too. */
const edits = new Map(Object.entries(load<Record<string, Edit>>(EDITS, {})));
let writing: ReturnType<typeof setTimeout> | undefined;

export const placeOf = (folder: string, name: string) => `${folder}\n${name}`;

export const editOf = (place: string) => edits.get(place);

export function keepEdit(place: string, edit: Edit | null) {
  if (edit) edits.set(place, edit);
  else edits.delete(place);
  // Documents are long, and the user types fast.
  clearTimeout(writing);
  writing = setTimeout(() => {
    const changed = loadSettings().drafts ? [...edits].filter(([, { before, text }]) => text !== before) : [];
    save(EDITS, Object.fromEntries(changed));
  }, 300);
}

/** The document has another name now, or none when it is gone. */
export function moveEdit(folder: string, name: string, next: string | null) {
  const edit = editOf(placeOf(folder, name));
  if (!edit) return;
  keepEdit(placeOf(folder, name), null);
  if (next !== null) keepEdit(placeOf(folder, next), edit);
}

/** What the user has to know about the text of a document. */
const HINTS: Record<string, string> = {
  ".xlsx": "Mỗi dòng | ô | ô | là một dòng của bảng, dòng # là tên sheet.",
  ".docx": "# là tiêu đề, **chữ** là in đậm, | ô | ô | là dòng của bảng.",
  ".pdf": "Đây là mã LaTeX của tài liệu. Lưu xong, Fuku dựng lại PDF.",
};

type EditorProps = { place: string; onSave: (text: string, version: number) => void; onCancel: () => void };

export function Editor({ place, onSave, onCancel }: EditorProps) {
  const [{ version, before, text }, setText] = useState(editOf(place)!);
  const [asked, setAsked] = useState(false);
  return (
    <div className="editor">
      <div className="band">
        <span>{HINTS[splitName(place)[1]]}</span>
        <button className={asked ? "danger" : undefined} onBlur={() => setAsked(false)} onClick={() => (asked || text === before ? onCancel() : setAsked(true))}>
          {asked ? "Bỏ hẳn?" : "Bỏ thay đổi"}
        </button>
        <button className="primary" disabled={!text.trim() || text === before} onClick={() => onSave(text, version)}>
          Lưu bản mới
        </button>
      </div>
      <textarea
        aria-label="Nội dung tài liệu"
        autoFocus
        spellCheck={false}
        value={text}
        onChange={(event) => {
          const next = { version, before, text: event.target.value };
          keepEdit(place, next);
          setText(next);
        }}
      />
    </div>
  );
}

function Close({ onClose }: { onClose: () => void }) {
  return <button onClick={onClose}>Xong</button>;
}

export function Compare({ folder, document, onClose }: { folder: string; document: Document; onClose: () => void }) {
  const { name, latest } = document;
  const [from, setFrom] = useState(Math.max(1, document.version - 1));
  const [to, setTo] = useState(Math.max(2, document.version));
  const [texts, setTexts] = useState<[string, string] | null>(null);
  const [problem, setProblem] = useState("");
  useEffect(() => {
    let current = true;
    Promise.all([from, to].map((version) => api.document(folder, name, version))).then(
      ([before, after]) => current && setTexts([before!.text, after!.text]),
      (error) => current && setProblem(String(error)),
    );
    return () => void (current = false);
  }, [folder, name, from, to]);
  const changes = useMemo(() => texts && compare(...texts, name.endsWith(".pdf")), [texts, name]);
  const versions = (label: string, value: number, change: (version: number) => void) => (
    <select aria-label={label} value={value} onChange={(event) => change(Number(event.target.value))}>
      {Array.from({ length: latest }, (_, index) => (
        <option key={index} value={index + 1}>
          Bản {index + 1}
        </option>
      ))}
    </select>
  );
  return (
    <>
      <div className="band">
        <span className="pair">
          {versions("Bản trước khi sửa", from, setFrom)} <Icon name="forward" /> {versions("Bản sau khi sửa", to, setTo)}
        </span>
        <Close onClose={onClose} />
      </div>
      {problem && <Problem>{problem}</Problem>}
      <div className="body changes">
        {changes?.length === 0 && <p className="muted">Hai bản giống nhau.</p>}
        {changes?.map(({ mark, parts }, index) =>
          parts.length === 0 ? (
            <hr key={index} />
          ) : (
            <p key={index} className={mark ?? undefined}>
              {parts.map((part, index) =>
                part.mark === "added" ? (
                  <ins key={index}>{part.text}</ins>
                ) : part.mark === "removed" ? (
                  <del key={index}>{part.text}</del>
                ) : (
                  <span key={index}>{part.text}</span>
                ),
              )}
            </p>
          ),
        )}
      </div>
    </>
  );
}

type CheckProps = { folder: string; name: string; documents: string[]; change: number; onAsk: (text: string) => void; onClose: () => void };

/** The checks need no AI, so they cost nothing and always count right. */
export function Check({ folder, name, documents, change, onAsk, onClose }: CheckProps) {
  const others = documents.filter((other) => other !== name);
  const tests = name.endsWith(".xlsx");
  const [against, setAgainst] = useState(
    (tests && (others.find((other) => /srs|yêu cầu/i.test(other.normalize())) ?? others.find((other) => !other.endsWith(".xlsx")))) || "",
  );
  const [report, setReport] = useState<string | null>(null);
  const [coverage, setCoverage] = useState<string | null>(null);
  const [problem, setProblem] = useState("");
  useEffect(() => {
    let current = true;
    api.checkDocument(folder, name).then(
      (report) => current && setReport(report),
      (error) => current && setProblem(String(error)),
    );
    return () => void (current = false);
  }, [folder, name, change]);
  useEffect(() => {
    setCoverage(null);
    if (!against) return;
    let current = true;
    const [requirements, cases] = tests ? [against, name] : [name, against];
    api.traceCoverage(folder, requirements, cases).then(
      (report) => current && setCoverage(report),
      // Such as a document without any ids, which is nothing wrong.
      (error) => current && setCoverage(String(error)),
    );
    return () => void (current = false);
  }, [folder, name, against, tests, change]);
  // Every line of the reports is a paragraph of its own.
  const spaced = (text: string) => text.replace(/^(?=[^-|\n])/gm, "\n");
  return (
    <>
      <div className="band">
        <button
          className="primary"
          disabled={report === null}
          onClick={() => onAsk(`Kiểm tra lại ${name}${against ? `, đối chiếu với ${against}` : ""}, rồi sửa các lỗi tìm thấy. Điểm nào cần tôi quyết định thì hỏi.`)}
        >
          <Icon name="skill" /> Nhờ AI sửa
        </button>
        <span />
        <Close onClose={onClose} />
      </div>
      {problem && <Problem>{problem}</Problem>}
      <div className="body report rich">
        <h2>Kiểm tra tài liệu</h2>
        {report !== null && <Rich text={spaced(report)} onCite={() => undefined} />}
        {others.length > 0 && (
          <>
            <h2>Đối chiếu yêu cầu với test case</h2>
            <select aria-label={tests ? "Tài liệu yêu cầu" : "Tài liệu test case"} value={against} onChange={(event) => setAgainst(event.target.value)}>
              <option value="">{tests ? "Chọn tài liệu yêu cầu" : "Chọn tài liệu test case"}</option>
              {others.map((other) => (
                <option key={other}>{other}</option>
              ))}
            </select>
            {coverage !== null && <Rich text={spaced(coverage)} onCite={() => undefined} />}
          </>
        )}
      </div>
    </>
  );
}
