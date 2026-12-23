import { getCurrentWebview } from "@tauri-apps/api/webview";
import { open } from "@tauri-apps/plugin-dialog";
import { useEffect, useRef, useState } from "react";
import { api, type ConversationView, type Progress, type Role, type Skill, type ToolEntry } from "../api";
import { blocks, fileName, follow, type Block } from "../logic";
import { Icon, Problem, Rich, Spinner } from "../ui";
import type { Shown } from "./Preview";
import { ROLES } from "./Skills";

/** What the user is about to send. */
export type Draft = { text: string; files: string[]; quote: string | null; skill: string | null };

export const EMPTY: Draft = { text: "", files: [], quote: null, skill: null };

type Props = {
  folder: string;
  /** Nothing for a new conversation. */
  id: string | null;
  draft: Draft;
  skills: Skill[];
  /** The document on the right. */
  document: string | null;
  answering: string | null;
  engine: string;
  onDraft: (change: (draft: Draft) => Draft) => void;
  onStarted: (id: string) => void;
  onShow: (shown: Shown) => void;
};

export function Chat({ folder, id, draft, skills, document, answering, engine, onDraft, onStarted, onShow }: Props) {
  const [view, setView] = useState<ConversationView | null>(null);
  const [problem, setProblem] = useState("");
  const [sending, setSending] = useState(false);
  const scroll = useRef<HTMLDivElement>(null);
  /** Whether the user is reading the end, which then stays in sight. */
  const atEnd = useRef(true);

  useEffect(() => {
    setView((view) => (view?.conversation.id === id ? view : null));
    setProblem("");
    if (!id) return;
    let current = true;
    atEnd.current = true;
    // Events can arrive before the conversation is loaded.
    let early: Progress[] | null = [];
    const load = async () => {
      const loaded = await api.conversation(folder, id);
      if (!current) return;
      setView((early ?? []).reduce(follow, loaded));
      early = null;
    };
    const stop = api.onProgress((progress) => {
      if (progress.conversation !== id) return;
      if (early) early.push(progress);
      else setView((view) => view && follow(view, progress));
    });
    stop.then(load).catch((error) => current && setProblem(String(error)));
    return () => {
      current = false;
      void stop.then((stop) => stop());
    };
  }, [folder, id]);

  useEffect(() => {
    if (atEnd.current) scroll.current?.scrollTo({ top: scroll.current.scrollHeight });
  }, [view]);

  const running = view?.running ?? false;
  const send = async () => {
    if (!draft.text.trim() || sending || running) return;
    setSending(true);
    setProblem("");
    atEnd.current = true;
    try {
      onStarted(await api.send(folder, id, { ...draft, document }));
      onDraft(() => EMPTY);
    } catch (error) {
      setProblem(String(error));
    } finally {
      setSending(false);
    }
  };
  const pick = (skill: Skill) => onDraft((draft) => ({ ...draft, skill: skill.id, text: skill.example }));
  const elsewhere = answering && answering !== id;

  return (
    <div className="chat">
      <div
        className="messages"
        ref={scroll}
        onScroll={({ currentTarget: box }) => (atEnd.current = box.scrollHeight - box.scrollTop - box.clientHeight < 60)}
      >
        {id ? (
          view && <Messages view={view} onShow={onShow} />
        ) : (
          <Welcome project={fileName(folder)} skills={skills} onPick={pick} />
        )}
      </div>
      {problem && <Problem onClose={() => setProblem("")}>{problem}</Problem>}
      <Composer
        folder={folder}
        draft={draft}
        skills={skills}
        engine={engine}
        note={elsewhere ? "AI đang trả lời ở cuộc trò chuyện khác." : "Enter để gửi, Shift + Enter để xuống dòng, / để chọn kỹ năng"}
        running={running}
        sending={sending}
        onDraft={onDraft}
        onProblem={setProblem}
        onSend={() => void send()}
      />
    </div>
  );
}

function Welcome({ project, skills, onPick }: { project: string; skills: Skill[]; onPick: (skill: Skill) => void }) {
  const [role, setRole] = useState<Role>("ba");
  const own = skills.filter((skill) => skill.own);
  return (
    <div className="welcome">
      <h1>Bạn cần tài liệu gì cho {project}?</h1>
      <p className="lead">Mô tả bằng lời của bạn, hoặc bắt đầu từ một kỹ năng.</p>
      <div className="roles" role="tablist">
        {ROLES.map((one) => (
          <button key={one.role} role="tab" aria-selected={role === one.role} onClick={() => setRole(one.role)}>
            {one.name}
          </button>
        ))}
      </div>
      <div className="starts">
        {[...own, ...skills.filter((skill) => !skill.own)]
          .filter((skill) => skill.role === role)
          .map((skill) => (
            <button key={skill.id} onClick={() => onPick(skill)}>
              <strong>{skill.title}</strong>
              <span className="muted">{skill.description}</span>
            </button>
          ))}
      </div>
    </div>
  );
}

function Messages({ view, onShow }: { view: ConversationView; onShow: (shown: Shown) => void }) {
  const all = blocks(view.conversation.entries);
  const last = all.at(-1);
  return (
    <div className="thread">
      {all.map((block, index) => (
        <Message key={index} block={block} onShow={onShow} />
      ))}
      {view.running && (
        <div className="thinking" role="status">
          <Spinner /> {last?.kind === "agent" ? "Đang viết…" : "Đang làm…"}
        </div>
      )}
    </div>
  );
}

function Message({ block, onShow }: { block: Block; onShow: (shown: Shown) => void }) {
  switch (block.kind) {
    case "user":
      return (
        <div className="bubble">
          {block.skill && <span className="tag">{block.skill}</span>}
          {block.quote && <blockquote>{block.quote}</blockquote>}
          <div>{block.text}</div>
          {block.files.map((file) => (
            <button key={file} className="chip" onClick={() => onShow({ kind: "file", path: file })}>
              {fileName(file)}
            </button>
          ))}
        </div>
      );
    case "agent":
      return (
        <div className="rich">
          <Rich text={block.text} onCite={(cited) => onShow({ kind: "file", ...cited })} />
        </div>
      );
    case "tools":
      return <Tools tools={block.tools} onShow={onShow} />;
    case "error":
      return <Problem>{block.text}</Problem>;
    case "stopped":
      return <p className="muted">Bạn đã dừng câu trả lời này.</p>;
  }
}

const ACTIONS: Record<string, string> = {
  list: "Xem danh sách file",
  search: "Tìm",
  read: "Đọc",
  reread: "Đọc lại",
  write: "Viết",
  edit: "Sửa",
  check: "Kiểm tra",
  trace: "Đối chiếu",
  skill: "Dùng kỹ năng",
  learn: "Lưu kỹ năng",
};
/** More than this is folded, except for the end. */
const MOST_TOOLS = 4;

function Tools({ tools, onShow }: { tools: ToolEntry[]; onShow: (shown: Shown) => void }) {
  const [open, setOpen] = useState(false);
  const folded = open || tools.length <= MOST_TOOLS ? 0 : tools.length - MOST_TOOLS + 1;
  return (
    <ul className="tools">
      {folded > 0 && (
        <li>
          <button className="quiet" onClick={() => setOpen(true)}>
            Xem {folded} việc trước đó
          </button>
        </li>
      )}
      {tools.slice(folded).map(({ action, target, ok }, index) => {
        const written = action === "write" || action === "edit" || action === "reread";
        const opens = ok && target && (written || action === "read");
        const show = () => onShow(written ? { kind: "document", name: target, version: null } : { kind: "file", path: target });
        return (
          <li key={folded + index} className={ok ? undefined : "failed"}>
            {ACTIONS[action] ?? action}{" "}
            {opens ? (
              <button className="quiet" title={target} onClick={show}>
                {fileName(target)}
              </button>
            ) : (
              target && <span>{action === "search" ? `“${target}”` : target}</span>
            )}
            {!ok && " (không được)"}
          </li>
        );
      })}
    </ul>
  );
}

type ComposerProps = {
  folder: string;
  draft: Draft;
  skills: Skill[];
  engine: string;
  note: string;
  running: boolean;
  sending: boolean;
  onDraft: Props["onDraft"];
  onProblem: (problem: string) => void;
  onSend: () => void;
};

function Composer({ folder, draft, skills, engine, note, running, sending, onDraft, onProblem, onSend }: ComposerProps) {
  const input = useRef<HTMLTextAreaElement>(null);
  const [marked, setMarked] = useState(0);
  const [hovering, setHovering] = useState(false);
  const skill = skills.find((skill) => skill.id === draft.skill);
  const change = (next: Partial<Draft>) => onDraft((draft) => ({ ...draft, ...next }));
  const plain = (text: string) => text.toLowerCase().normalize("NFD").replace(/\p{M}/gu, "").replace(/đ/g, "d");
  const wanted = /^\/([^\n]*)$/.exec(draft.text)?.[1];
  const offered = wanted === undefined ? [] : skills.filter((skill) => plain(`${skill.title} ${skill.id}`).includes(plain(wanted)));

  useEffect(() => {
    const box = input.current;
    box?.focus();
    box?.setSelectionRange(box.value.length, box.value.length);
  }, [draft.skill, draft.quote]);
  useEffect(() => setMarked(0), [wanted]);

  const attach = async (files: string[]) => {
    for (const file of files) {
      try {
        const path = await api.attach(folder, file);
        onDraft((draft) => (draft.files.includes(path) ? draft : { ...draft, files: [...draft.files, path] }));
      } catch (error) {
        onProblem(`${fileName(file)}: ${error}`);
      }
    }
  };
  const latest = useRef(attach);
  latest.current = attach;
  useEffect(() => {
    const stop = getCurrentWebview().onDragDropEvent(({ payload }) => {
      setHovering(payload.type === "enter" || payload.type === "over");
      if (payload.type === "drop") void latest.current(payload.paths);
    });
    return () => void stop.then((stop) => stop());
  }, []);
  const choose = async () => {
    const files = await open({ multiple: true, title: "Đính kèm tài liệu" });
    if (files) await attach(files);
  };
  const pick = (skill: Skill) => change({ skill: skill.id, text: skill.example });

  return (
    <div className={hovering ? "composer hovering" : "composer"}>
      {offered.length > 0 && (
        <ul className="offer" role="listbox" aria-label="Kỹ năng">
          {offered.map((skill, index) => (
            <li
              key={skill.id}
              role="option"
              aria-selected={index === marked}
              ref={index === marked ? (item) => void item?.scrollIntoView({ block: "nearest" }) : undefined}
              onMouseDown={(event) => {
                event.preventDefault();
                pick(skill);
              }}
            >
              <strong>{skill.title}</strong> <span className="muted">{skill.description}</span>
            </li>
          ))}
        </ul>
      )}
      {(skill || draft.quote || draft.files.length > 0) && (
        <div className="attached">
          {skill && <Chip text={`Kỹ năng: ${skill.title}`} onRemove={() => change({ skill: null })} />}
          {draft.quote && <Chip text={`Đoạn đã chọn: “${draft.quote}”`} onRemove={() => change({ quote: null })} />}
          {draft.files.map((file) => (
            <Chip key={file} text={fileName(file)} onRemove={() => change({ files: draft.files.filter((other) => other !== file) })} />
          ))}
        </div>
      )}
      <textarea
        ref={input}
        rows={2}
        aria-label="Tin nhắn"
        placeholder={draft.quote ? "Bạn muốn sửa đoạn này thế nào?" : "Bạn muốn viết hoặc sửa tài liệu gì?"}
        value={draft.text}
        onChange={(event) => change({ text: event.target.value })}
        onKeyDown={(event) => {
          // While a Vietnamese keyboard composes a word, Enter belongs to it.
          if (event.nativeEvent.isComposing) return;
          const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
          if (offered.length > 0 && step) {
            event.preventDefault();
            setMarked((marked) => (marked + step + offered.length) % offered.length);
          } else if (event.key === "Enter" && !event.shiftKey) {
            event.preventDefault();
            if (offered[marked]) pick(offered[marked]);
            else onSend();
          } else if (event.key === "Escape" && offered.length > 0) {
            change({ text: "" });
          }
        }}
      />
      <div className="tray">
        <button className="icon" aria-label="Đính kèm tài liệu" title="Đính kèm tài liệu" onClick={() => void choose()}>
          <Icon name="attach" />
        </button>
        <button className="quiet" onClick={() => change({ text: "/" })}>
          Kỹ năng
        </button>
        <small className="muted">{hovering ? "Thả file để đính kèm" : note}</small>
        <span className="tag">{engine}</span>
        {running ? (
          <button className="round" aria-label="Dừng" title="Dừng" onClick={() => void api.cancel()}>
            <Icon name="stop" />
          </button>
        ) : (
          <button className="round" aria-label="Gửi" title="Gửi" disabled={!draft.text.trim() || sending} onClick={onSend}>
            <Icon name="send" />
          </button>
        )}
      </div>
    </div>
  );
}

function Chip({ text, onRemove }: { text: string; onRemove: () => void }) {
  return (
    <span className="chip" title={text}>
      <span>{text}</span>
      <button className="icon" aria-label={`Bỏ ${text}`} onClick={onRemove}>
        <Icon name="close" />
      </button>
    </span>
  );
}
