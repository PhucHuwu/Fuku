// What the user does with a document by themselves: change, compare and check it.
import { t } from "../i18n";
import { Fragment, useEffect, useLayoutEffect, useMemo, useRef, useState } from "react";
import { api, type Document } from "../api";
import { compare, type Change, type Piece } from "../changes";
import { splitName } from "../logic";
import { Icon, Problem, Rich } from "../ui";
import { edits } from "../unfinished";

/** What the user has to know about the text of a document. */
const HINTS: Record<string, string> = {
  ".xlsx": t("Mỗi dòng | ô | ô | là một dòng của bảng, dòng # là tên sheet."),
  ".docx": t("# là tiêu đề, **chữ** là in đậm, | ô | ô | là dòng của bảng."),
  ".pptx": t("Mỗi dòng ## là một slide, ### là một thẻ, - là gạch đầu dòng, > là ghi chú của người nói."),
  ".pdf": t("Đây là mã LaTeX của tài liệu. Lưu xong, Fuku dựng lại PDF."),
};

type EditorProps = {
  place: string;
  /** Where the user goes on, in the text. */
  start: number | null;
  onSave: (text: string, version: number) => void;
  onCancel: () => void;
};

/** Puts the caret at a place, and brings it into sight. The web view only does that while the user types. */
function goTo(field: HTMLTextAreaElement, at: number) {
  field.setSelectionRange(at, at);
  const above = field.cloneNode() as HTMLTextAreaElement;
  above.value = field.value.slice(0, at);
  above.style.cssText = `position: absolute; visibility: hidden; overflow: hidden; height: 0; width: ${field.clientWidth}px`;
  field.after(above);
  field.scrollTop = above.scrollHeight - field.clientHeight / 3;
  above.remove();
}

export function Editor({ place, start, onSave, onCancel }: EditorProps) {
  const [{ version, before, text }, setText] = useState(edits.of(place)!);
  const [asked, setAsked] = useState(false);
  const field = useRef<HTMLTextAreaElement>(null);
  useLayoutEffect(() => {
    if (start !== null) goTo(field.current!, start);
  }, []);
  const changed = text.trim() && text !== before;
  return (
    <div
      className="editor"
      onKeyDown={(event) => {
        if (!(event.ctrlKey || event.metaKey) || event.key.toLowerCase() !== "s") return;
        event.preventDefault();
        if (changed) onSave(text, version);
      }}
    >
      <div className="band">
        <span>{HINTS[splitName(place)[1]]}</span>
        <button className={asked ? "danger" : undefined} onBlur={() => setAsked(false)} onClick={() => (asked || text === before ? onCancel() : setAsked(true))}>
          {asked ? t("Bỏ hẳn?") : t("Bỏ thay đổi")}
        </button>
        <button className="primary" title={t("Lưu bản mới (Ctrl + S)")} disabled={!changed} onClick={() => onSave(text, version)}>
          {t("Lưu bản mới")}
        </button>
      </div>
      <textarea
        ref={field}
        aria-label={t("Nội dung tài liệu")}
        autoFocus
        spellCheck={false}
        value={text}
        onChange={(event) => {
          const next = { version, before, text: event.target.value };
          edits.keep(place, next);
          setText(next);
        }}
      />
    </div>
  );
}

function Close({ onClose }: { onClose: () => void }) {
  return <button onClick={onClose}>{t("Xong")}</button>;
}

type CompareProps = {
  folder: string;
  document: Document;
  /** Compares this version with the newest one, instead of the version in sight with the one before. */
  since: number | null;
  /** Saves what is left when some of the changes are taken back. */
  onSave: (text: string, version: number) => void;
  onClose: () => void;
};

const Parts = ({ parts }: { parts: Piece[] }) =>
  parts.map(({ text, mark }, index) => {
    const Tag = mark === "added" ? "ins" : mark === "removed" ? "del" : Fragment;
    return <Tag key={index}>{text}</Tag>;
  });

/** What is different, for reading only. */
export const Changes = ({ changes }: { changes: Change[] }) =>
  changes.map(({ mark, parts }, index) =>
    parts.length === 0 ? (
      <hr key={index} />
    ) : (
      <p key={index} className={mark ?? undefined}>
        <Parts parts={parts} />
      </p>
    ),
  );

export function Compare({ folder, document, since, onSave, onClose }: CompareProps) {
  const { name, latest } = document;
  const [from, setFrom] = useState(since ?? Math.max(1, document.version - 1));
  const [to, setTo] = useState(since ? latest : Math.max(2, document.version));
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
  const comparison = useMemo(() => texts && compare(...texts, name.endsWith(".pdf")), [texts, name]);
  /** What the user does not want, by its number. Only the newest version can be changed. */
  const [dropped, setDropped] = useState<ReadonlySet<number>>(new Set());
  useEffect(() => setDropped(new Set()), [comparison]);
  const open = to === latest && from < to;
  const turn = (unit: number) => setDropped((dropped) => new Set(dropped.has(unit) ? [...dropped].filter((one) => one !== unit) : [...dropped, unit]));
  const changes = comparison?.changes ?? [];
  const firsts = new Map(changes.flatMap(({ unit }, index) => (unit === null ? [] : [[unit, index] as const])).reverse());
  const versions = (label: string, value: number, change: (version: number) => void) => (
    <select aria-label={label} value={value} onChange={(event) => change(Number(event.target.value))}>
      {Array.from({ length: latest }, (_, index) => (
        <option key={index} value={index + 1}>
          {t("Bản {0}", index + 1)}
        </option>
      ))}
    </select>
  );
  return (
    <>
      <div className="band">
        <span className="pair">
          {versions(t("Bản trước khi sửa"), from, setFrom)} <Icon name="forward" /> {versions(t("Bản sau khi sửa"), to, setTo)}
        </span>
        <Close onClose={onClose} />
      </div>
      {open && comparison && dropped.size > 0 && (
        <div className="band">
          <span>{t("Đang bỏ {0}/{1} chỗ", dropped.size, comparison.units)}</span>
          <button onClick={() => setDropped(new Set())}>{t("Giữ lại hết")}</button>
          <button className="primary" onClick={() => onSave(comparison.without(dropped), latest)}>
            {t("Lưu bản mới")}
          </button>
        </div>
      )}
      {problem && <Problem>{problem}</Problem>}
      <div className="body changes">
        {comparison && (
          <small className="muted">
            {comparison.units === 0
              ? t("Hai bản giống nhau.")
              : t("{0} chỗ khác nhau.{1}", comparison.units, open ? t(" Không ưng chỗ nào thì bấm Bỏ, chỗ đó về như bản trước.") : "")}
          </small>
        )}
        {changes.map(({ mark, parts, unit }, index) => {
          if (parts.length === 0) return <hr key={index} />;
          const off = unit !== null && dropped.has(unit);
          return (
            <p key={index} className={mark ? (off ? `${mark} dropped` : mark) : undefined}>
              {open && unit !== null && firsts.get(unit) === index && (
                <button aria-label={t("{0} chỗ sửa {1}", off ? t("Giữ lại") : t("Bỏ"), unit + 1)} onClick={() => turn(unit)}>
                  {off ? t("Giữ lại") : t("Bỏ")}
                </button>
              )}
              <Parts parts={parts} />
            </p>
          );
        })}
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
    (tests && (others.find((other) => /srs|yêu cầu|requirement/i.test(other.normalize())) ?? others.find((other) => !other.endsWith(".xlsx")))) || "",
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
          onClick={() =>
            onAsk(t("Kiểm tra lại {0}{1}, rồi sửa các lỗi tìm thấy. Điểm nào cần tôi quyết định thì hỏi.", name, against ? t(", đối chiếu với {0}", against) : ""))
          }
        >
          <Icon name="skill" /> {t("Nhờ AI sửa")}
        </button>
        <span />
        <Close onClose={onClose} />
      </div>
      {problem && <Problem>{problem}</Problem>}
      <div className="body report rich">
        <h2>{t("Kiểm tra tài liệu")}</h2>
        {report !== null && <Rich text={spaced(report)} onCite={() => undefined} />}
        {others.length > 0 && (
          <>
            <h2>{t("Đối chiếu yêu cầu với test case")}</h2>
            <select aria-label={tests ? t("Tài liệu yêu cầu") : t("Tài liệu test case")} value={against} onChange={(event) => setAgainst(event.target.value)}>
              <option value="">{tests ? t("Chọn tài liệu yêu cầu") : t("Chọn tài liệu test case")}</option>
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
