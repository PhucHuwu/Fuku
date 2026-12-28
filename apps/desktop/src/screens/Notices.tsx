import { t } from "../i18n";
import { useEffect, useState } from "react";
import { api, type Comment, type NewComment, type Outdated } from "../api";
import { commentCount, commentsText, fileName, outdatedText } from "../logic";
import { Note } from "../strip";
import { staleText } from "../trace";
import { Delete, Icon } from "../ui";
import type { Shown } from "./Preview";

/** Returns whether it went well. */
type Attempt = (work: () => Promise<unknown>) => Promise<boolean>;

type SourcesProps = {
  folder: string;
  name: string;
  /** Changes with the document. */
  change: unknown;
  attempt: Attempt;
  onAsk: (text: string) => void;
  onShow: (shown: Extract<Shown, { kind: "file" }>) => void;
  /** The document has a new version. */
  onChange: () => void;
  /** The document is still right. */
  onConfirm: () => Promise<unknown>;
};

/** Tells that sources have changed since the document was written. */
export function Sources({ folder, name, change, attempt, onAsk, onShow, onChange, onConfirm }: SourcesProps) {
  const [outdated, setOutdated] = useState<Outdated[]>([]);
  const [again, setAgain] = useState(0);
  useEffect(() => {
    let current = true;
    const look = () =>
      api.outdatedSources(folder, name).then(
        (outdated) => current && setOutdated(outdated),
        // It is only a hint.
        () => undefined,
      );
    void look();
    // The user comes back from changing a source in another program.
    addEventListener("focus", look);
    return () => {
      current = false;
      removeEventListener("focus", look);
    };
  }, [folder, name, change, again]);
  if (outdated.length === 0) return null;
  const moved = outdated.filter((one) => one.now.kind === "moved").length;
  const changed = outdated.length - moved;
  const title = changed > 0 ? t("{0} nguồn đã đổi từ khi viết tài liệu này", changed) : t("{0} nguồn đã chuyển sang chỗ khác trong file", moved);
  return (
    <Note
      name="outdated"
      icon="warning"
      tone="warn"
      label={changed > 0 ? t("{0} nguồn đã đổi", changed) : t("{0} nguồn đổi chỗ", moved)}
      brief={changed || moved}
      title={title}
    >
      <strong>{title}</strong>
      <ul>
        {outdated.map((one) => {
          const { path, first, last, text, now } = one;
          const place = (first: number, last: number) => (last > first ? `${first}–${last}` : first);
          return (
            <li key={`${path}:${first}-${last}`}>
              <button
                className="cite"
                disabled={now.kind === "missing"}
                onClick={() => onShow({ kind: "file", path, ...(now.kind === "moved" ? { first: now.first, last: now.last } : { first, last }) })}
              >
                {fileName(path)} · {place(first, last)}
              </button>{" "}
              {now.kind === "missing" ? (
                t("không còn đọc được file này")
              ) : now.kind === "moved" ? (
                t("đã chuyển sang {0}", place(now.first, now.last))
              ) : (
                <>
                  <del>{text}</del> <ins>{now.text || t("(trống)")}</ins>
                </>
              )}
            </li>
          );
        })}
      </ul>
      <div className="actions">
        {changed > 0 && (
          <button
            className="primary"
            onClick={() =>
              onAsk(
                outdatedText(
                  name,
                  outdated.filter((one) => one.now.kind !== "moved"),
                ),
              )
            }
          >
            {t("Nhờ AI cập nhật")}
          </button>
        )}
        {moved > 0 && <button onClick={() => void attempt(() => api.followSources(folder, name).then(onChange))}>{t("Cập nhật vị trí")}</button>}
        {changed > 0 && (
          <button
            title={t("Tài liệu không cần sửa. Fuku ghi nhớ nội dung mới của các nguồn.")}
            onClick={() =>
              void attempt(() =>
                api.confirmSources(folder, name).then(() => {
                  setAgain((count) => count + 1);
                  return onConfirm();
                }),
              )
            }
          >
            {t("Vẫn đúng")}
          </button>
        )}
      </div>
    </Note>
  );
}

type StaleProps = {
  folder: string;
  name: string;
  /** Changes with the document. */
  change: unknown;
  onOpen: () => void;
};

/** Tells that a requirement says something else than when something was written for it, here or in another document. */
export function Stale({ folder, name, change, onOpen }: StaleProps) {
  const [text, setText] = useState("");
  useEffect(() => {
    let current = true;
    api.tracing(folder).then(
      (tracing) => current && setText(staleText(name, tracing.items)),
      // It is only a hint.
      () => undefined,
    );
    return () => void (current = false);
  }, [folder, name, change]);
  if (!text) return null;
  return <Note name="stale" icon="trace" tone="warn" label={t("Yêu cầu đã đổi")} brief="" title={text} act={onOpen} />;
}

type CommentsProps = {
  name: string;
  comments: Comment[];
  onChange: (...changes: NewComment[]) => Promise<unknown>;
  /** Leads to the words that a comment is about. */
  onFind: (quote: string) => void;
  /** Writes the corrections in comments into the document. Not when an old version is shown. */
  onTake?: (comments: Comment[]) => Promise<unknown>;
  /** Sends a message right away. Returns whether that went well. */
  onSend: (text: string) => Promise<boolean>;
};

/** Comments have no number of their own. The agent may add some while the user reads. */
const keyOf = ({ quote, text }: Comment) => `${quote}\n${text}`;

/** What was noted beside a document. The user sends all of it to the agent at once, or some. */
export function Comments({ name, comments, onChange, onFind, onTake, onSend }: CommentsProps) {
  const [sending, setSending] = useState(false);
  const [left, setLeft] = useState<ReadonlySet<string>>(new Set());
  const [writing, setWriting] = useState<{ key: string; text: string } | null>(null);
  if (comments.length === 0) return null;
  const chosen = comments.filter((one) => !left.has(keyOf(one)));
  const drop = (some: Comment[]) => onChange(...some.map((one): NewComment => [one, null]));
  const send = async () => {
    setSending(true);
    if (await onSend(commentsText(name, chosen))) await drop(chosen);
    setSending(false);
  };
  const take = async (some: Comment[]) => {
    setSending(true);
    await onTake!(some);
    setSending(false);
  };
  // One name already stands above the list.
  const mixed = new Set(comments.map(({ by }) => by ?? "")).size > 1;
  const corrected = onTake ? chosen.filter(({ correction }) => correction) : [];
  const choose = (key: string, on: boolean) => setLeft((left) => new Set(on ? [...left].filter((one) => one !== key) : [...left, key]));
  const change = async (comment: Comment, text: string) => {
    setWriting(null);
    // The words are now those of the user.
    if (text.trim() && text !== comment.text) await onChange([comment, { quote: comment.quote, text: text.trim() }]);
  };
  return (
    <Note name="comments" icon="comment" label={t("{0} nhận xét", comments.length)} brief={comments.length} title={commentCount(comments)}>
      <strong>{commentCount(comments)}</strong>
      <ul>
        {comments.map((comment, index) => {
          const { quote, text, by } = comment;
          const key = keyOf(comment);
          if (writing?.key === key) {
            return (
              <li key={key} className="comment writing">
                <textarea
                  aria-label={t("Sửa nhận xét {0}", index + 1)}
                  autoFocus
                  rows={3}
                  value={writing.text}
                  onChange={(event) => setWriting({ key, text: event.target.value })}
                  onKeyDown={(event) => {
                    if (event.nativeEvent.isComposing) return;
                    if (event.key === "Escape") {
                      event.preventDefault();
                      setWriting(null);
                    }
                    if (event.key !== "Enter" || event.shiftKey) return;
                    event.preventDefault();
                    void change(comment, writing.text);
                  }}
                />
                <div className="actions">
                  <button className="primary" disabled={!writing.text.trim()} onClick={() => void change(comment, writing.text)}>
                    {t("Lưu")}
                  </button>
                  <button onClick={() => setWriting(null)}>{t("Hủy")}</button>
                </div>
              </li>
            );
          }
          return (
            <li key={key} className="comment">
              {comments.length > 1 && (
                <input
                  type="checkbox"
                  aria-label={t("Gửi nhận xét {0}", index + 1)}
                  title={t("Gửi AI")}
                  checked={!left.has(key)}
                  onChange={(event) => choose(key, event.target.checked)}
                />
              )}
              <button className="quiet" title={quote && t("Tới chỗ này")} disabled={!quote} onClick={() => onFind(quote)}>
                {quote ? <q>{quote}</q> : <em>{t("Cả tài liệu")}</em>}
                <span>
                  {by && mixed && <b className="tag">{by}</b>} {text}
                </span>
              </button>
              {onTake && comment.correction && (
                <button
                  className="icon"
                  aria-label={t("Nhận chỗ sửa {0}", index + 1)}
                  title={t("Nhận: ghi thẳng vào tài liệu, không cần AI")}
                  disabled={sending}
                  onClick={() => void take([comment])}
                >
                  <Icon name="check" />
                </button>
              )}
              <button className="icon" aria-label={t("Viết lại nhận xét {0}", index + 1)} title={t("Viết lại")} onClick={() => setWriting({ key, text })}>
                <Icon name="edit" />
              </button>
              <button className="icon" aria-label={t("Bỏ nhận xét {0}", index + 1)} title={t("Bỏ")} onClick={() => void drop([comment])}>
                <Icon name="close" />
              </button>
            </li>
          );
        })}
      </ul>
      <div className="actions">
        <button className="primary" disabled={sending || chosen.length === 0} onClick={() => void send()}>
          {t("Gửi AI sửa")}
          {chosen.length < comments.length && t(" {0} nhận xét", chosen.length)}
        </button>
        {corrected.length > 1 && (
          <button title={t("Ghi thẳng những chỗ họ đã sửa chữ vào tài liệu, không cần AI")} disabled={sending} onClick={() => void take(corrected)}>
            {t("Nhận {0} chỗ sửa", corrected.length)}
          </button>
        )}
        {comments.length > 1 && <Delete label={t("Bỏ hết nhận xét")} text={t("Bỏ hết")} sure={t("Bỏ hết?")} onDelete={() => void drop(comments)} />}
      </div>
    </Note>
  );
}
