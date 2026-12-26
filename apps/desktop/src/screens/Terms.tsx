// The words that all documents of a project use, what they mean, and which other words not to use instead.
import { useEffect, useState } from "react";
import { api, type Misused, type Term } from "../api";
import { fold } from "../logic";
import { Shelf } from "../shelf";
import { Delete, Dialog, Icon, Problem } from "../ui";
import { Replace } from "./Replace";

type Props = {
  folder: string;
  /** Changes with the documents. */
  change: unknown;
  /** A new term is being written. */
  adding: boolean;
  onAdded: () => void;
  onReplaced: (count: number, changed: [string, number][]) => void;
};

const EMPTY: Term = { name: "", meaning: "", avoid: [] };

export function Terms({ folder, change, adding, onAdded, onReplaced }: Props) {
  const [terms, setTerms] = useState<Term[] | null>(null);
  const [misused, setMisused] = useState<Misused[]>([]);
  const [words, setWords] = useState("");
  const [changing, setChanging] = useState<Term | null>(null);
  const [replacing, setReplacing] = useState<{ text: string; next: string } | null>(null);
  const [problem, setProblem] = useState("");
  useEffect(() => {
    let current = true;
    Promise.all([api.terms(folder), api.misusedWords(folder)]).then(
      ([terms, misused]) => {
        if (!current) return;
        setTerms(terms);
        setMisused(misused);
      },
      (error) => current && setProblem(String(error)),
    );
    return () => void (current = false);
  }, [folder, change]);
  const save = async (next: Term[]) => {
    await api.saveTerms(folder, next);
    const [terms, misused] = await Promise.all([api.terms(folder), api.misusedWords(folder)]);
    setTerms(terms);
    setMisused(misused);
  };
  const open = adding ? EMPTY : changing;
  const close = () => (adding ? onAdded() : setChanging(null));
  const wanted = fold(words);
  const shown = (terms ?? []).filter(({ name, meaning, avoid }) => [name, meaning, ...avoid].some((text) => fold(text).includes(wanted)));
  return (
    <>
      {problem && <Problem onClose={() => setProblem("")}>{problem}</Problem>}
      {terms && terms.length > 0 && (
        <div className="filters">
          <input type="search" aria-label="Tìm thuật ngữ" placeholder="Tìm thuật ngữ" value={words} onChange={(event) => setWords(event.target.value)} />
        </div>
      )}
      {!terms ? null : shown.length === 0 ? (
        <div className="nothing">
          <Icon name="book" />
          <p>
            {terms.length > 0
              ? "Không có thuật ngữ nào như vậy."
              : "Chưa có thuật ngữ nào. Thêm từ phải dùng và các từ không được dùng thay, AI sẽ viết thống nhất và Fuku chỉ ra chỗ viết khác."}
          </p>
        </div>
      ) : (
        <Shelf key={words} label="Thuật ngữ" items={shown} keyOf={({ name }) => name} width={5000} height={62}>
          {(term) => {
            const wrong = misused.filter(({ name }) => name === term.name);
            return (
              <div className="row">
                <button className="open" title="Sửa thuật ngữ" onClick={() => setChanging(term)}>
                  <span>
                    <strong>{term.name}</strong>
                    <span className="muted">
                      {[term.meaning, term.avoid.length > 0 && `không viết: ${term.avoid.join(", ")}`].filter(Boolean).join(" · ") || "Chưa ghi nghĩa"}
                    </span>
                  </span>
                </button>
                {wrong.map(({ word, count }) => (
                  <button key={word} className="late" title="Xem các chỗ rồi thay" onClick={() => setReplacing({ text: word, next: fitting(term.name, word) })}>
                    “{word}” {count} chỗ
                  </button>
                ))}
                <Delete
                  label={`Xóa thuật ngữ ${term.name}`}
                  onDelete={() => void save(terms.filter((one) => one !== term)).catch((error) => setProblem(String(error)))}
                />
              </div>
            );
          }}
        </Shelf>
      )}
      {open && (
        <TermForm
          term={open}
          onSave={async (next) => {
            await save([...(terms ?? []).filter((one) => one !== open), next]);
            close();
          }}
          onClose={close}
        />
      )}
      {replacing && (
        <Replace
          folder={folder}
          {...replacing}
          onDone={(count, changed) => {
            setReplacing(null);
            onReplaced(count, changed);
          }}
          onClose={() => setReplacing(null)}
        />
      )}
    </>
  );
}

/** Terms are often written with a large letter in a list, but not within a sentence. */
export function fitting(name: string, word: string): string {
  const isLarge = (text: string) => text !== text.toLowerCase();
  return isLarge(name.slice(0, 1)) && !isLarge(name.slice(1)) && !isLarge(word) ? name.toLowerCase() : name;
}

function TermForm({ term, onSave, onClose }: { term: Term; onSave: (term: Term) => Promise<void>; onClose: () => void }) {
  const [name, setName] = useState(term.name);
  const [meaning, setMeaning] = useState(term.meaning);
  const [avoid, setAvoid] = useState(term.avoid.join(", "));
  const [problem, setProblem] = useState("");
  return (
    <Dialog title={term.name ? "Sửa thuật ngữ" : "Thêm thuật ngữ"} onClose={onClose}>
      {problem && <Problem>{problem}</Problem>}
      <form
        className="fields"
        onSubmit={(event) => {
          event.preventDefault();
          onSave({ name, meaning, avoid: avoid.split(/[,;\n]/) }).catch((error) => setProblem(String(error)));
        }}
      >
        <label>
          Từ phải dùng
          <input value={name} maxLength={80} placeholder="Ví dụ: Lịch hẹn" onChange={(event) => setName(event.target.value)} />
        </label>
        <label>
          Nghĩa trong dự án này
          <textarea rows={2} maxLength={400} value={meaning} onChange={(event) => setMeaning(event.target.value)} />
        </label>
        <label>
          Không viết
          <input value={avoid} placeholder="Ví dụ: cuộc hẹn, booking" onChange={(event) => setAvoid(event.target.value)} />
          <small className="muted">Các từ khác cùng nghĩa, cách nhau bằng dấu phẩy.</small>
        </label>
        <div className="actions">
          <button className="primary" disabled={!name.trim()}>
            Lưu
          </button>
          <button type="button" onClick={onClose}>
            Hủy
          </button>
        </div>
      </form>
    </Dialog>
  );
}
