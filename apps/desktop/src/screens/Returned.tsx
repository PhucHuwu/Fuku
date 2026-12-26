// Takes over what somebody has noted in a file that was made from a document, and what they have changed or filled in.
import { t } from "../i18n";
import { open } from "@tauri-apps/plugin-dialog";
import { useState, type ReactNode } from "react";
import { api, type Comment, type Filled, type Reply, type Returned as Found } from "../api";
import { people } from "../asked";
import { fileName } from "../logic";
import { Dialog, Icon, Problem, Spinner, useDropped } from "../ui";
import { answerers, answers, giveAnswer, placeOf } from "../unfinished";

const ENDS = ["docx", "xlsx", "pdf"];
/** Stands for a person that the file does not name. */
const SOMEBODY = t("người góp ý");
const named = (by: string | null | undefined) => (by === SOMEBODY ? null : by);
/** A row without its empty cells. */
const brief = (row: string) =>
  row
    .split("|")
    .map((cell) => cell.trim())
    .filter(Boolean)
    .join(" · ");

type Props = {
  folder: string;
  name: string;
  /** Tells what was taken, and how to take that back. */
  onTaken: (text: string, back: () => Promise<unknown>) => void;
  onClose: () => void;
};

/** Brings a document back to how it is now, without what the user takes over next. */
export async function wayBack(folder: string, name: string): Promise<() => Promise<unknown>> {
  const [comments, { latest }] = await Promise.all([api.comments(folder, name), api.document(folder, name, null)]);
  return async () => {
    await api.saveComments(folder, name, comments);
    if ((await api.document(folder, name, null)).latest !== latest) await api.restoreDocument(folder, name, latest);
  };
}

export function Returned({ folder, name, onTaken, onClose }: Props) {
  const [file, setFile] = useState<string | null>(null);
  const [found, setFound] = useState<Found | null>(null);
  /** What the user does not want, by its part and number. */
  const [left, setLeft] = useState<ReadonlySet<string>>(new Set());
  const [problem, setProblem] = useState("");
  const [taking, setTaking] = useState(false);
  const read = async (file: string) => {
    setFile(file);
    setFound(null);
    setLeft(new Set());
    setProblem("");
    try {
      setFound(await api.returned(folder, name, file));
    } catch (error) {
      setFile(null);
      setProblem(String(error));
    }
  };
  const hovering = useDropped(([file]) => file && void read(file));
  const choose = async () => {
    const file = await open({ title: t("Chọn file đã được góp ý"), filters: [{ name: "Word, Excel, PDF", extensions: ENDS }] });
    if (file) await read(file);
  };
  const turn = (keys: string[], on: boolean) => setLeft((left) => new Set(on ? [...left].filter((key) => !keys.includes(key)) : [...left, ...keys]));
  const { comments = [], replies = [], filled = [], version = null } = found ?? {};
  const wanted = <T,>(part: string, all: T[]) => all.filter((_, index) => !left.has(part + index));
  const taken = { comments: wanted("comment", comments), replies: wanted("reply", replies), filled: wanted("filled", filled) };
  const count = taken.comments.length + taken.replies.length + taken.filled.length;
  const from = people([...comments, ...replies].map(({ by }) => named(by)));

  const take = async () => {
    setTaking(true);
    try {
      const back = await wayBack(folder, name);
      await api.takeReturned(folder, name, taken.comments, taken.filled);
      const place = placeOf(folder, name);
      const [before, who] = [answers.of(place) ?? null, answerers.of(place) ?? null];
      for (const { question, answer, by } of taken.replies) giveAnswer(place, question, answer, by);
      onTaken(t("Đã nhận {0} góp ý cho {1}", count, name), async () => {
        answers.keep(place, before);
        answerers.keep(place, who);
        await back();
      });
    } catch (error) {
      setProblem(String(error));
      setTaking(false);
    }
  };

  return (
    <Dialog title={t("Góp ý cho {0}", name)} onClose={onClose}>
      {problem && <Problem>{problem}</Problem>}
      {!file ? (
        <>
          <p>{t("Chọn file mà người khác đã góp ý. Fuku đọc nhận xét, track changes, và so với bản bạn đã gửi để thấy cả những chỗ họ sửa thẳng vào chữ.")}</p>
          <div className={hovering ? "bring-file hovering" : "bring-file"}>
            <button className="primary" autoFocus onClick={() => void choose()}>
              <Icon name="open" /> {t("Chọn file")}
            </button>
            <span className="muted">{t("hoặc kéo file Word, Excel, PDF vào đây")}</span>
          </div>
        </>
      ) : !found ? (
        <p className="loading">
          <Spinner /> {t("Đang so {0} với các bản của {1}…", fileName(file), name)}
        </p>
      ) : (
        <>
          <p className="muted">
            {fileName(file)}
            {version !== null && t(", so với bản {0}", version)}
            {from && t(". Người góp ý: {0}", from)}
          </p>
          {comments.length + replies.length + filled.length === 0 && <p>{t("File này không có nhận xét nào, và nội dung không khác bản đã gửi.")}</p>}
          <div className="returned">
            <Part part="comment" title={t("Nhận xét và chỗ sửa")} all={comments} left={left} onTurn={turn}>
              {({ quote, text, by }: Comment) => (
                <>
                  {quote && <q>{quote}</q>}
                  <span>
                    {named(by) && <b className="tag">{by}</b>} {text}
                  </span>
                </>
              )}
            </Part>
            <Part part="reply" title={t("Trả lời điểm cần xác nhận")} all={replies} left={left} onTurn={turn}>
              {({ question, answer, by }: Reply) => (
                <>
                  <span className="soft">{question}</span>
                  <span>
                    {named(by) && <b className="tag">{by}</b>} {answer}
                  </span>
                </>
              )}
            </Part>
            <Part part="filled" title={t("Ô trống đã được điền")} all={filled} left={left} onTurn={turn}>
              {({ row, column, text }: Filled) => (
                <>
                  <span className="soft one-line">{brief(row)}</span>
                  <span>
                    {column}: {text}
                  </span>
                </>
              )}
            </Part>
          </div>
          <div className="actions">
            {count > 0 && (
              <button className="primary" disabled={taking} onClick={() => void take()}>
                {t("Nhận {0} góp ý", count)}
              </button>
            )}
            <button onClick={() => void choose()}>{t("Chọn file khác")}</button>
            <button className="quiet end" onClick={onClose}>
              {count > 0 ? t("Hủy") : t("Đóng")}
            </button>
          </div>
          {taken.comments.length > 0 && (
            <p className="muted">
              {t("Nhận xét được đặt cạnh tài liệu để bạn xem lại")}
              {taken.filled.length > 0 && t(", ô đã điền được ghi thành bản mới")}
              {t(". Chưa có gì được gửi cho AI.")}
            </p>
          )}
        </>
      )}
    </Dialog>
  );
}

type PartProps<T> = {
  part: string;
  title: string;
  all: T[];
  left: ReadonlySet<string>;
  onTurn: (keys: string[], on: boolean) => void;
  children: (one: T) => ReactNode;
};

/** Things of one kind, all of which can be left out at once. */
function Part<T>({ part, title, all, left, onTurn, children }: PartProps<T>) {
  if (all.length === 0) return null;
  const keys = all.map((_, index) => part + index);
  const count = keys.filter((key) => !left.has(key)).length;
  return (
    <section aria-label={title}>
      <label>
        <input
          type="checkbox"
          checked={count > 0}
          ref={(box) => {
            if (box) box.indeterminate = count > 0 && count < all.length;
          }}
          onChange={() => onTurn(keys, count < all.length)}
        />
        <strong>{title}</strong>
        <small className="muted">{count < all.length ? `${count}/${all.length}` : all.length}</small>
      </label>
      <ul>
        {all.map((one, index) => (
          <li key={index}>
            <label>
              <input type="checkbox" checked={!left.has(part + index)} onChange={(event) => onTurn([part + index], event.target.checked)} />
              <span>{children(one)}</span>
            </label>
          </li>
        ))}
      </ul>
    </section>
  );
}
