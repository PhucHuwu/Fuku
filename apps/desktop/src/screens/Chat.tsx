import { getCurrentWebview } from "@tauri-apps/api/webview";
import { open } from "@tauri-apps/plugin-dialog";
import { useEffect, useRef, useState } from "react";
import { api, type ConversationView, type Progress, type Connection, type Role, type Skill, type ToolEntry } from "../api";
import { blocks, fileName, fold, follow, mention, summary, written, type Block } from "../logic";
import { FileIcon, Icon, Menu, Problem, Rich, SkillIcon, type IconName } from "../ui";
import { MODELS } from "./Connection";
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
  documents: string[];
  answering: string | null;
  engine: string;
  /** Only a Claude account has models to choose from. */
  model: Extract<Connection, { kind: "claude" }> | null;
  /** Whether new documents are written in LaTeX and become PDF files. */
  professional: boolean;
  onProfessional: (on: boolean) => void;
  onModel: (model: string | null) => void;
  onEngine: () => void;
  onDraft: (change: (draft: Draft) => Draft) => void;
  onStarted: (id: string) => void;
  onShow: (shown: Shown) => void;
};

export function Chat(props: Props) {
  const { folder, id, draft, skills, document, documents, answering, engine, model, professional, onProfessional, onModel, onEngine, onDraft, onStarted, onShow } = props;
  const [view, setView] = useState<ConversationView | null>(null);
  const [problem, setProblem] = useState("");
  const [sending, setSending] = useState(false);
  /** Counts the messages that were taken back, after which the conversation is loaded again. */
  const [turn, setTurn] = useState(0);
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
  }, [folder, id, turn]);

  useEffect(() => {
    if (atEnd.current) scroll.current?.scrollTo({ top: scroll.current.scrollHeight });
  }, [view]);
  // The preview takes room from the chat when it opens.
  useEffect(() => {
    const box = scroll.current!;
    const observer = new ResizeObserver(() => atEnd.current && box.scrollTo({ top: box.scrollHeight }));
    observer.observe(box);
    return () => observer.disconnect();
  }, []);

  const running = view?.running ?? false;
  /** `rewind` is the entry of an earlier message to replace. */
  const send = async (message: Draft, rewind: number | null = null) => {
    if (!message.text.trim() || sending || running) return;
    setSending(true);
    setProblem("");
    atEnd.current = true;
    try {
      onStarted(await api.send(folder, id, { ...message, document, professional }, rewind));
      if (rewind === null) onDraft(() => EMPTY);
      else setTurn((turn) => turn + 1);
    } catch (error) {
      setProblem(String(error));
    } finally {
      setSending(false);
    }
  };
  const pick = (skill: Skill) => onDraft((draft) => ({ ...draft, skill: skill.id, text: skill.example }));
  const elsewhere = answering && answering !== id;

  return (
    <div className={id ? "chat" : "chat fresh"}>
      <div className="messages" ref={scroll} onScroll={({ currentTarget: box }) => (atEnd.current = box.scrollHeight - box.scrollTop - box.clientHeight < 60)}>
        {id ? (
          view && <Messages view={view} skills={skills} onShow={onShow} onAgain={(message, entry) => void send(message, entry)} />
        ) : (
          <h1>Bạn cần tài liệu gì cho {fileName(folder)}?</h1>
        )}
      </div>
      {problem && <Problem onClose={() => setProblem("")}>{problem}</Problem>}
      <Composer
        folder={folder}
        draft={draft}
        skills={skills}
        documents={documents}
        engine={engine}
        model={model}
        professional={professional}
        onProfessional={onProfessional}
        onModel={onModel}
        onEngine={onEngine}
        running={running}
        sending={sending}
        onDraft={onDraft}
        onProblem={setProblem}
        onSend={() => void send(draft)}
      />
      <p className="hint">
        {elsewhere
          ? "AI đang trả lời ở cuộc trò chuyện khác."
          : id
            ? "AI có thể sai. Hãy đọc lại tài liệu trước khi dùng."
            : "Gõ / để chọn kỹ năng, @ để nhắc tới một file"}
      </p>
      {!id && <Starts skills={skills} onPick={pick} />}
    </div>
  );
}

function Starts({ skills, onPick }: { skills: Skill[]; onPick: (skill: Skill) => void }) {
  const [role, setRole] = useState<Role>("ba");
  const own = skills.filter((skill) => skill.own);
  return (
    <div className="offers">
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
            <button key={skill.id} title={skill.description} onClick={() => onPick(skill)}>
              <SkillIcon id={skill.id} />
              <span>
                <strong>{skill.title}</strong>
                <span className="muted">{skill.description}</span>
              </span>
            </button>
          ))}
      </div>
    </div>
  );
}

type MessagesProps = { view: ConversationView; skills: Skill[]; onShow: (shown: Shown) => void; onAgain: (message: Draft, entry: number) => void };

function Messages({ view, skills, onShow, onAgain }: MessagesProps) {
  const { entries } = view.conversation;
  const all = blocks(entries);
  const last = all.at(-1);
  const asked = entries.flatMap((entry, index) => (entry.kind === "user" ? [{ entry, index }] : []));
  const again = ({ entry, index }: (typeof asked)[number], text = entry.text) =>
    onAgain({ text, files: entry.files, quote: entry.quote, skill: skills.find((skill) => skill.title === entry.skill)?.id ?? null }, index);
  let count = 0;
  return (
    <div className="thread">
      {all.map((block, index) => {
        if (block.kind !== "user") return <Message key={index} block={block} busy={view.running && block === last} onShow={onShow} />;
        const message = asked[count++]!;
        return <Asked key={index} block={block} last={message === asked.at(-1)} onShow={onShow} onAgain={view.running ? undefined : (text) => again(message, text)} />;
      })}
      {!view.running && (last?.kind === "error" || last?.kind === "stopped") && asked.length > 0 && (
        <button className="again" onClick={() => again(asked.at(-1)!)}>
          <Icon name="retry" /> Thử lại
        </button>
      )}
      {view.running && last?.kind !== "agent" && (
        <div className="thinking" role="status">
          Đang làm…
        </div>
      )}
    </div>
  );
}

type AskedProps = {
  block: Extract<Block, { kind: "user" }>;
  last: boolean;
  onShow: (shown: Shown) => void;
  /** Missing while the agent is answering. */
  onAgain?: (text: string) => void;
};

/** A message of the user, which can be changed and sent again. */
function Asked({ block, last, onShow, onAgain }: AskedProps) {
  const [text, setText] = useState<string | null>(null);
  if (text !== null && onAgain) {
    const send = () => {
      if (!text.trim()) return;
      setText(null);
      onAgain(text);
    };
    return (
      <div className="bubble editing">
        <textarea
          aria-label="Sửa tin nhắn"
          autoFocus
          value={text}
          onChange={(event) => setText(event.target.value)}
          onKeyDown={(event) => {
            if (event.nativeEvent.isComposing) return;
            if (event.key === "Escape") setText(null);
            if (event.key !== "Enter" || event.shiftKey) return;
            event.preventDefault();
            send();
          }}
        />
        <small className="muted">
          {last ? "Câu trả lời cũ sẽ được thay." : "Cuộc trò chuyện cũ vẫn giữ nguyên, phần gửi lại nằm ở một cuộc trò chuyện mới."} Tài liệu đã viết không bị đổi lại.
        </small>
        <div className="actions">
          <button onClick={() => setText(null)}>Hủy</button>
          <button className="primary" disabled={!text.trim()} onClick={send}>
            Gửi lại
          </button>
        </div>
      </div>
    );
  }
  return (
    <div className="asked">
      <div className="bubble">
        {block.skill && (
          <span className="tag">
            <Icon name="skill" /> {block.skill}
          </span>
        )}
        {block.quote && <blockquote>{block.quote}</blockquote>}
        <div>{block.text}</div>
        {block.files.map((file) => (
          <button key={file} className="chip" onClick={() => onShow({ kind: "file", path: file })}>
            <FileIcon path={file} /> {fileName(file)}
          </button>
        ))}
      </div>
      <div className="tools-row">
        {onAgain && (
          <button className="icon" aria-label="Sửa và gửi lại" title="Sửa và gửi lại" onClick={() => setText(block.text)}>
            <Icon name="edit" />
          </button>
        )}
        <CopyText text={block.text} />
      </div>
    </div>
  );
}

function Message({ block, busy, onShow }: { block: Exclude<Block, { kind: "user" }>; busy: boolean; onShow: (shown: Shown) => void }) {
  switch (block.kind) {
    case "agent":
      return (
        <div className="answer">
          <div className="rich">
            <Rich text={block.text} onCite={(cited) => onShow({ kind: "file", ...cited })} />
          </div>
          {!busy && <CopyText text={block.text} />}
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

function CopyText({ text }: { text: string }) {
  const [copied, setCopied] = useState(false);
  const copy = async () => {
    await navigator.clipboard.writeText(text);
    setCopied(true);
    setTimeout(() => setCopied(false), 1500);
  };
  return (
    <button className="icon copy" aria-label="Chép câu trả lời" title="Chép câu trả lời" onClick={() => void copy().catch(() => undefined)}>
      <Icon name={copied ? "check" : "copy"} />
    </button>
  );
}

const ACTIONS: Record<string, [string, IconName]> = {
  list: ["Xem danh sách file", "open"],
  search: ["Tìm", "search"],
  read: ["Đọc", "read"],
  reread: ["Đọc lại", "read"],
  write: ["Viết", "write"],
  edit: ["Sửa", "write"],
  check: ["Kiểm tra", "check"],
  trace: ["Đối chiếu", "check"],
  skill: ["Dùng kỹ năng", "skill"],
  learn: ["Lưu kỹ năng", "skill"],
};

/** What the agent did, in one line that opens, and the documents that came out of it. */
function Tools({ tools, onShow }: { tools: ToolEntry[]; onShow: (shown: Shown) => void }) {
  return (
    <div className="work">
      <details>
        <summary>
          <span>{summary(tools)}</span>
          <Icon name="forward" />
        </summary>
        <ul className="tools">
          {tools.map(({ action, target, ok }, index) => {
            const [name, icon] = ACTIONS[action] ?? [action, "check" as const];
            const document = action === "write" || action === "edit" || action === "reread";
            const opens = ok && target && (document || action === "read");
            const show = () => onShow(document ? { kind: "document", name: target, version: null } : { kind: "file", path: target });
            return (
              <li key={index} className={ok ? undefined : "failed"}>
                <Icon name={icon} />
                <span>
                  {name}{" "}
                  {opens ? (
                    <button className="quiet" title={target} onClick={show}>
                      {fileName(target)}
                    </button>
                  ) : (
                    target && (action === "search" ? `“${target}”` : target)
                  )}
                  {!ok && " (không được)"}
                </span>
              </li>
            );
          })}
        </ul>
      </details>
      {written(tools).map((name) => (
        <button key={name} className="made" onClick={() => onShow({ kind: "document", name, version: null })}>
          <FileIcon path={name} />
          <span>
            <strong>{name}</strong>
            <span className="muted">{name.endsWith(".xlsx") ? "Bảng tính Excel" : name.endsWith(".pdf") ? "PDF chuyên nghiệp" : "Tài liệu Word"}</span>
          </span>
          <span className="look">Xem</span>
        </button>
      ))}
    </div>
  );
}

const MOST_OFFERED = 30;

type Offer = { key: string; icon: React.ReactNode; title: string; note: string; act: () => void };

type ComposerProps = {
  folder: string;
  draft: Draft;
  skills: Skill[];
  documents: string[];
  engine: string;
  model: Props["model"];
  onModel: Props["onModel"];
  onEngine: () => void;
  professional: boolean;
  onProfessional: Props["onProfessional"];
  running: boolean;
  sending: boolean;
  onDraft: Props["onDraft"];
  onProblem: (problem: string) => void;
  onSend: () => void;
};

function Composer(props: ComposerProps) {
  const { folder, draft, skills, documents, engine, model, professional, onProfessional, onModel, onEngine, running, sending, onDraft, onProblem, onSend } = props;
  const input = useRef<HTMLTextAreaElement>(null);
  const [marked, setMarked] = useState(0);
  const [hovering, setHovering] = useState(false);
  const skill = skills.find((skill) => skill.id === draft.skill);
  const change = (next: Partial<Draft>) => onDraft((draft) => ({ ...draft, ...next }));
  const [caret, setCaret] = useState(0);
  const [files, setFiles] = useState<string[] | null>(null);
  const wanted = /^\/([^\n]*)$/.exec(draft.text)?.[1];
  const named = mention(draft.text, caret);
  const offered: Offer[] =
    wanted !== undefined
      ? skills
          .filter((skill) => fold(`${skill.title} ${skill.id}`).includes(fold(wanted)))
          .map((skill) => ({ key: skill.id, icon: <SkillIcon id={skill.id} />, title: skill.title, note: skill.description, act: () => pick(skill) }))
      : named
        ? [
            ...documents.map((name) => ({ key: `d ${name}`, icon: <FileIcon path={name} />, title: name, note: "Tài liệu trong Fuku", act: () => put(`"${name}" `) })),
            ...(files ?? []).map((path) => ({ key: path, icon: <FileIcon path={path} />, title: fileName(path), note: path, act: () => put("", path) })),
          ]
            .filter((one) => fold(one.note + one.title).includes(fold(named.words)))
            .slice(0, MOST_OFFERED)
        : [];
  const mentioning = named !== null;
  useEffect(() => {
    if (mentioning)
      api.files(folder).then(
        (found) => setFiles(found.map((file) => file.path)),
        () => undefined,
      );
  }, [folder, mentioning]);

  useEffect(() => {
    const box = input.current;
    box?.focus();
    box?.setSelectionRange(box.value.length, box.value.length);
  }, [draft.skill, draft.quote]);
  useEffect(() => setMarked(0), [wanted, named?.words]);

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
  /** Puts text in the place of what was typed after the @, or attaches a file. */
  const put = (text: string, file?: string) => {
    if (!named) return;
    const before = draft.text.slice(0, named.start) + text;
    change({ text: before + draft.text.slice(caret), files: file && !draft.files.includes(file) ? [...draft.files, file] : draft.files });
    setCaret(before.length);
    requestAnimationFrame(() => input.current?.setSelectionRange(before.length, before.length));
  };

  return (
    <div className={hovering ? "composer hovering" : "composer"}>
      {hovering && <div className="drop">Thả file để đính kèm</div>}
      {offered.length > 0 && (
        <ul className="offer" role="listbox" aria-label={named ? "File và tài liệu" : "Kỹ năng"}>
          {offered.map((offer, index) => (
            <li
              key={offer.key}
              role="option"
              aria-selected={index === marked}
              ref={index === marked ? (item) => void item?.scrollIntoView({ block: "nearest" }) : undefined}
              onMouseDown={(event) => {
                event.preventDefault();
                offer.act();
              }}
            >
              {offer.icon}
              <span>
                <strong>{offer.title}</strong>
                <span className="muted">{offer.note}</span>
              </span>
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
        onChange={(event) => {
          setCaret(event.target.selectionStart);
          change({ text: event.target.value });
        }}
        onSelect={(event) => setCaret(event.currentTarget.selectionStart)}
        onKeyDown={(event) => {
          // While a Vietnamese keyboard composes a word, Enter belongs to it.
          if (event.nativeEvent.isComposing) return;
          const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
          if (offered.length > 0 && step) {
            event.preventDefault();
            setMarked((marked) => (marked + step + offered.length) % offered.length);
          } else if (event.key === "Enter" && !event.shiftKey) {
            event.preventDefault();
            if (offered[marked]) offered[marked].act();
            else onSend();
          } else if (event.key === "Escape" && offered.length > 0) {
            // The caret at another place ends the offer.
            if (named) setCaret(0);
            else change({ text: "" });
          }
        }}
      />
      <div className="tray">
        <button className="icon" aria-label="Đính kèm tài liệu" title="Đính kèm tài liệu" onClick={() => void choose()}>
          <Icon name="attach" />
        </button>
        <button className="quiet" aria-label="Kỹ năng" title="Chọn kỹ năng" onClick={() => change({ text: "/" })}>
          <Icon name="skill" /> <span>Kỹ năng</span>
        </button>
        <button
          className="quiet toggle"
          aria-pressed={professional}
          title={
            professional
              ? "Đang bật: tài liệu mới viết bằng LaTeX và xuất ra PDF. Bấm để quay lại Word."
              : "Viết tài liệu bằng LaTeX, xuất ra PDF trình bày như sách: bìa, mục lục, công thức, hình vẽ"
          }
          onClick={() => onProfessional(!professional)}
        >
          <Icon name="professional" /> <span>Chuyên nghiệp</span>
        </button>
        <span className="gap" />
        <Menu
          label="Đổi AI"
          className="quiet engine"
          items={[
            ...(model ? MODELS.map(([one, name, note]) => ({ text: `${name}: ${note}`, chosen: one === (model.model ?? null), act: () => onModel(one) })) : []),
            { text: model ? "Dùng tài khoản khác" : "Đổi tài khoản hoặc model", icon: "settings" as const, act: onEngine },
          ]}
        >
          <span>{engine}</span> <Icon name="down" />
        </Menu>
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
