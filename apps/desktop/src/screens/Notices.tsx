import { useEffect, useLayoutEffect, useState, type RefObject } from "react";
import { api, type Comment, type Outdated } from "../api";
import { commentsText, fileName, outdatedText } from "../logic";
import { Icon } from "../ui";
import type { Shown } from "./Preview";

type Attempt = (work: () => Promise<unknown>) => Promise<void>;

type SourcesProps = {
  folder: string;
  name: string;
  /** Changes with the document. */
  change: unknown;
  attempt: Attempt;
  onAsk: (text: string) => void;
  onShow: (shown: Extract<Shown, { kind: "file" }>) => void;
  /** The document has a new version. */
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
  return (
    <details className="notice note-list" aria-label="Nguồn đã đổi">
      <summary>
        <Icon name="warning" />
        <span>{changed > 0 ? `${changed} nguồn đã đổi từ khi viết tài liệu này` : `${moved} nguồn đã chuyển sang chỗ khác trong file`}</span>
        <Icon name="forward" />
      </summary>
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
                "không còn đọc được file này"
              ) : now.kind === "moved" ? (
                `đã chuyển sang ${place(now.first, now.last)}`
              ) : (
                <>
                  <del>{text}</del> <ins>{now.text || "(trống)"}</ins>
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
            Nhờ AI cập nhật
          </button>
        )}
        {moved > 0 && <button onClick={() => void attempt(() => api.followSources(folder, name).then(onChange))}>Cập nhật vị trí</button>}
        {changed > 0 && (
          <button
            title="Tài liệu không cần sửa. Fuku ghi nhớ nội dung mới của các nguồn."
            onClick={() =>
              void attempt(() =>
                api.confirmSources(folder, name).then(() => {
                  setAgain((count) => count + 1);
                  return onConfirm();
                }),
              )
            }
          >
            Vẫn đúng
          </button>
        )}
      </div>
    </details>
  );
}

type CommentsProps = {
  name: string;
  comments: Comment[];
  body: RefObject<HTMLDivElement | null>;
  onChange: (comments: Comment[]) => Promise<void>;
  /** Sends a message right away. */
  onSend: (text: string) => Promise<void>;
};

/** What the user has noted, to be sent to the agent all at once. */
export function Comments({ name, comments, body, onChange, onSend }: CommentsProps) {
  const [sending, setSending] = useState(false);
  if (comments.length === 0) return null;
  const send = async () => {
    setSending(true);
    try {
      await onSend(commentsText(name, comments));
      await onChange([]);
    } finally {
      setSending(false);
    }
  };
  const find = (quote: string) => body.current && findText(body.current, quote)?.startContainer.parentElement?.scrollIntoView({ block: "center" });
  return (
    <details className="notice note-list" aria-label="Nhận xét" open>
      <summary>
        <Icon name="comment" />
        <span>{comments.length} nhận xét chưa gửi</span>
        <Icon name="forward" />
      </summary>
      <ul>
        {comments.map(({ quote, text }, index) => (
          <li key={index} className="comment">
            <button className="quiet" title="Tới chỗ này" onClick={() => find(quote)}>
              <q>{quote}</q>
              <span>{text}</span>
            </button>
            <button className="icon" aria-label={`Bỏ nhận xét ${index + 1}`} title="Bỏ" onClick={() => void onChange(comments.filter((_, other) => other !== index))}>
              <Icon name="close" />
            </button>
          </li>
        ))}
      </ul>
      <div className="actions">
        <button className="primary" disabled={sending} onClick={() => void send()}>
          Gửi AI sửa
        </button>
      </div>
    </details>
  );
}

const PLACES = "comments";

/** Marks the parts with comments. Browsers that cannot do that show them only in the list. */
export function useMarks(body: RefObject<HTMLDivElement | null>, comments: Comment[], change: unknown) {
  useLayoutEffect(() => {
    if (!("highlights" in CSS)) return;
    const root = body.current;
    const places = root ? comments.flatMap(({ quote }) => findText(root, quote) ?? []) : [];
    CSS.highlights.set(PLACES, new Highlight(...places));
    return () => void CSS.highlights.delete(PLACES);
  }, [body, comments, change]);
}

/** The first place with these words. How they are spaced does not matter, as table cells and lines are joined differently. */
function findText(root: HTMLElement, wanted: string): Range | null {
  const words = wanted.replace(/\s+/g, "");
  const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
  const places: [Text, number][] = [];
  let text = "";
  while (walker.nextNode()) {
    const node = walker.currentNode as Text;
    for (let at = 0; at < node.data.length; at += 1) {
      if (/\s/.test(node.data[at]!)) continue;
      text += node.data[at];
      places.push([node, at]);
    }
  }
  const start = words ? text.indexOf(words) : -1;
  if (start < 0) return null;
  const [first, last] = [places[start]!, places[start + words.length - 1]!];
  const range = document.createRange();
  range.setStart(...first);
  range.setEnd(last[0], last[1] + 1);
  return range;
}
