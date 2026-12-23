import { getCurrentWebview } from "@tauri-apps/api/webview";
import { open } from "@tauri-apps/plugin-dialog";
import { useEffect, useRef, useState } from "react";
import { api, type ConversationView, type Effort, type Message as Sent, type Progress, type Connection, type Role, type Skill, type ToolEntry, type Usage } from "../api";
import { blocks, clock, day, fileName, fold, follow, isPicture, mention, summary, warning, written, type Block } from "../logic";
import { keepRequest, loadRequests } from "../settings";
import { FileIcon, Icon, Menu, Picture, Problem, Rich, SkillIcon, type IconName } from "../ui";
import { Plan, Questions } from "./Cards";
import { MODELS } from "./Connection";
import type { Shown } from "./Preview";
import { ROLES } from "./Skills";

/** What the user is about to send. */
export type Draft = { text: string; files: string[]; quote: string | null; skill: string | null };

export const EMPTY: Draft = { text: "", files: [], quote: null, skill: null };

/** A message that is sent when the AI is done with the one before. */
export type Waiting = { id: string; message: Sent };

const EFFORTS: [Effort | null, string][] = [
  [null, "Tự động"],
  ["low", "Nhanh: việc đơn giản, ít tốn"],
  ["medium", "Vừa"],
  ["high", "Kỹ: việc khó, lâu và tốn hơn"],
];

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
  /** How long the AI may think. */
  effort: Effort | null;
  waiting: Waiting[];
  onProfessional: (on: boolean) => void;
  onModel: (model: string | null) => void;
  onEffort: (effort: Effort | null) => void;
  onEngine: () => void;
  onDraft: (change: (draft: Draft) => Draft) => void;
  /** `rewind` is the entry of an earlier message to replace. While the AI is busy the message waits. */
  onSend: (message: Sent, rewind: number | null) => Promise<void>;
  /** Takes a message out of the queue, to send it now, to change it or to drop it. */
  onWaiting: (waiting: Waiting, act: "send" | "edit" | "drop") => void;
  onFork: (entry: number) => void;
  onKeep: (text: string) => void;
  onShow: (shown: Shown) => void;
};

export function Chat(props: Props) {
  const { folder, id, draft, skills, document, answering, professional, waiting, onDraft, onSend, onWaiting, onFork, onKeep, onShow } = props;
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
  // The preview takes room from the chat when it opens, and pictures come later than the words.
  useEffect(() => {
    const box = scroll.current!;
    const observer = new ResizeObserver(() => atEnd.current && box.scrollTo({ top: box.scrollHeight }));
    observer.observe(box);
    observer.observe(box.firstElementChild!);
    return () => observer.disconnect();
  }, []);

  const running = view?.running ?? false;
  const [usage, setUsage] = useState<Usage | null>(null);
  useEffect(() => {
    if (!running) api.usage().then(setUsage, () => undefined);
  }, [running]);
  const near = usage && warning(usage.limits);
  const send = async (message: Draft, rewind: number | null = null) => {
    if (!message.text.trim() || sending || (running && rewind !== null)) return;
    setSending(true);
    setProblem("");
    atEnd.current = true;
    try {
      await onSend({ ...message, document, professional }, rewind);
      if (message === draft) onDraft(() => EMPTY);
      if (rewind !== null) setTurn((turn) => turn + 1);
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
        <div>
          {id ? (
            view && (
              <Messages
                view={view}
                skills={skills}
                onShow={onShow}
                onAgain={(message, entry) => void send(message, entry)}
                onAnswer={(text) => void send({ ...EMPTY, text })}
                onFork={onFork}
                onKeep={onKeep}
              />
            )
          ) : (
            <h1>Bạn cần tài liệu gì cho {fileName(folder)}?</h1>
          )}
        </div>
      </div>
      {problem && <Problem onClose={() => setProblem("")}>{problem}</Problem>}
      {waiting.length > 0 && (
        <ul className="waiting" aria-label="Tin nhắn đang chờ">
          {waiting.map((one, index) => (
            <li key={index}>
              <span title={one.message.text}>{one.message.text}</span>
              {!answering && (
                <button className="quiet" onClick={() => onWaiting(one, "send")}>
                  Gửi ngay
                </button>
              )}
              <button className="icon" aria-label="Sửa tin nhắn đang chờ" title="Sửa" onClick={() => onWaiting(one, "edit")}>
                <Icon name="edit" />
              </button>
              <button className="icon" aria-label="Bỏ tin nhắn đang chờ" title="Bỏ" onClick={() => onWaiting(one, "drop")}>
                <Icon name="close" />
              </button>
            </li>
          ))}
        </ul>
      )}
      <Composer {...props} running={running} sending={sending} onProblem={setProblem} onSend={() => void send(draft)} />
      <p className={near ? "hint near" : "hint"}>
        {elsewhere
          ? `AI đang trả lời ở cuộc trò chuyện khác.${id ? " Tin nhắn gửi bây giờ sẽ chờ tới lượt." : ""}`
          : near
            ? near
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

type MessagesProps = Pick<Props, "skills" | "onShow" | "onFork" | "onKeep"> & {
  view: ConversationView;
  onAgain: (message: Draft, entry: number) => void;
  onAnswer: (text: string) => void;
};

function Messages({ view, skills, onShow, onAgain, onAnswer, onFork, onKeep }: MessagesProps) {
  const { entries } = view.conversation;
  const all = blocks(entries);
  const last = all.at(-1);
  const asked = entries.flatMap((entry, index) => (entry.kind === "user" ? [{ entry, index }] : []));
  const again = ({ entry, index }: (typeof asked)[number], text = entry.text) =>
    onAgain({ text, files: entry.files, quote: entry.quote, skill: skills.find((skill) => skill.title === entry.skill)?.id ?? null }, index);
  const lastAsked = asked.at(-1)?.index ?? 0;
  return (
    <div className="thread">
      {all.map((block, index) => {
        if (block.kind === "question") return <Questions key={index} questions={block.questions} onAnswer={block.at > lastAsked ? onAnswer : undefined} />;
        if (block.kind === "plan") return <Plan key={index} steps={block.steps} busy={view.running && block.at > lastAsked} />;
        if (block.kind !== "user") {
          return <Message key={index} block={block} busy={view.running && block === last} onShow={onShow} onFork={() => onFork(block.at)} onKeep={onKeep} />;
        }
        const message = asked.find((one) => one.index === block.at)!;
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
          <button
            key={file}
            className={isPicture(file) ? "thumb" : "chip"}
            title={fileName(file)}
            aria-label={fileName(file)}
            onClick={() => onShow({ kind: "file", path: file })}
          >
            {isPicture(file) ? (
              <Picture path={file} text="" />
            ) : (
              <>
                <FileIcon path={file} /> {fileName(file)}
              </>
            )}
          </button>
        ))}
      </div>
      <div className="tools-row">
        {onAgain && (
          <button className="icon" aria-label="Sửa và gửi lại" title="Sửa và gửi lại" onClick={() => setText(block.text)}>
            <Icon name="edit" />
          </button>
        )}
        <KeepRequest text={block.text} />
        <CopyText text={block.text} label="Chép tin nhắn" />
      </div>
    </div>
  );
}

/** Keeps a message to send it again later. */
function KeepRequest({ text }: { text: string }) {
  const [kept, setKept] = useState(() => loadRequests().includes(text.trim()));
  const label = kept ? "Đã lưu yêu cầu, gõ / để dùng lại" : "Lưu yêu cầu để dùng lại";
  return (
    <button
      className="icon"
      aria-label={label}
      title={label}
      onClick={() => {
        keepRequest(text);
        setKept(true);
      }}
    >
      <Icon name={kept ? "check" : "remember"} />
    </button>
  );
}

type MessageProps = {
  block: Exclude<Block, { kind: "user" | "question" | "plan" }>;
  busy: boolean;
  onShow: (shown: Shown) => void;
  onFork: () => void;
  onKeep: (text: string) => void;
};

function Message({ block, busy, onShow, onFork, onKeep }: MessageProps) {
  switch (block.kind) {
    case "agent":
      return (
        <div className="answer">
          <div className="rich">
            <Rich text={block.text} onCite={(cited) => onShow({ kind: "file", ...cited })} />
          </div>
          {!busy && (
            <div className="tools-row">
              <CopyText text={block.text} label="Chép câu trả lời" />
              <button className="icon" aria-label="Lưu thành tài liệu" title="Lưu câu trả lời thành tài liệu Word" onClick={() => onKeep(block.text)}>
                <Icon name="keep" />
              </button>
              <button className="icon" aria-label="Rẽ nhánh từ đây" title="Rẽ nhánh: đi tiếp từ đây trong một cuộc trò chuyện mới, cuộc này giữ nguyên" onClick={onFork}>
                <Icon name="branch" />
              </button>
            </div>
          )}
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

function CopyText({ text, label }: { text: string; label: string }) {
  const [copied, setCopied] = useState(false);
  const copy = async () => {
    await navigator.clipboard.writeText(text);
    setCopied(true);
    setTimeout(() => setCopied(false), 1500);
  };
  return (
    <button className="icon" aria-label={label} title={label} onClick={() => void copy().catch(() => undefined)}>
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
  confirm: ["Xác nhận nguồn của", "check"],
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

type ComposerProps = Omit<Props, "onSend"> & {
  running: boolean;
  sending: boolean;
  onProblem: (problem: string) => void;
  onSend: () => void;
};

function Composer(props: ComposerProps) {
  const {
    folder,
    draft,
    skills,
    documents,
    engine,
    model,
    professional,
    effort,
    onProfessional,
    onModel,
    onEffort,
    onEngine,
    running,
    sending,
    onDraft,
    onProblem,
    onSend,
  } = props;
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
      ? [
          ...loadRequests()
            .filter((text) => fold(text).includes(fold(wanted)))
            .map((text) => ({ key: `r ${text}`, icon: <Icon name="remember" />, title: text, note: "Yêu cầu đã lưu", act: () => change({ text }) })),
          ...skills
            .filter((skill) => fold(`${skill.title} ${skill.id}`).includes(fold(wanted)))
            .map((skill) => ({ key: skill.id, icon: <SkillIcon id={skill.id} />, title: skill.title, note: skill.description, act: () => pick(skill) })),
        ]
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

  const add = (path: string) => onDraft((draft) => (draft.files.includes(path) ? draft : { ...draft, files: [...draft.files, path] }));
  const attach = async (files: string[]) => {
    for (const file of files) {
      try {
        add(await api.attach(folder, file));
      } catch (error) {
        onProblem(`${fileName(file)}: ${error}`);
      }
    }
  };
  const paste = async (pictures: File[]) => {
    const now = Date.now() / 1000;
    const name = `Ảnh ${day(now).replaceAll("/", "-")} ${clock(now).replace(":", ".")}`;
    for (const picture of pictures) {
      try {
        add(await api.pastePicture(folder, name, await inBase64(picture)));
      } catch (error) {
        onProblem(String(error));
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
        placeholder={draft.quote ? "Bạn muốn sửa đoạn này thế nào?" : running ? "Nhắn thêm, AI làm khi xong việc này" : "Bạn muốn viết hoặc sửa tài liệu gì?"}
        value={draft.text}
        onChange={(event) => {
          setCaret(event.target.selectionStart);
          change({ text: event.target.value });
        }}
        onSelect={(event) => setCaret(event.currentTarget.selectionStart)}
        onPaste={(event) => {
          // Word and Excel offer a picture of the text as well.
          if (event.clipboardData.getData("text/plain").trim()) return;
          const pictures = [...event.clipboardData.files].filter((file) => file.type.startsWith("image/"));
          if (pictures.length === 0) return;
          event.preventDefault();
          void paste(pictures);
        }}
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
            ...(model
              ? MODELS.map(([one, name, note]) => ({ group: "Model", text: `${name}: ${note}`, chosen: one === (model.model ?? null), act: () => onModel(one) }))
              : []),
            ...EFFORTS.map(([one, text]) => ({ group: "Mức suy nghĩ", text, chosen: one === effort, act: () => onEffort(one) })),
            { group: "Tài khoản", text: model ? "Dùng tài khoản khác" : "Đổi tài khoản hoặc model", icon: "settings" as const, act: onEngine },
          ]}
        >
          <span>{engine}</span> <Icon name="down" />
        </Menu>
        {running && (
          <button className="round" aria-label="Dừng" title="Dừng" onClick={() => void api.cancel()}>
            <Icon name="stop" />
          </button>
        )}
        {(!running || draft.text.trim()) && (
          <button
            className="round"
            aria-label={running ? "Xếp hàng" : "Gửi"}
            title={running ? "Gửi khi AI làm xong việc đang làm" : "Gửi"}
            disabled={!draft.text.trim() || sending}
            onClick={onSend}
          >
            <Icon name="send" />
          </button>
        )}
      </div>
    </div>
  );
}

function inBase64(file: File): Promise<string> {
  return new Promise((resolve, reject) => {
    const reader = new FileReader();
    // What comes before the comma says what it is.
    reader.onload = () => resolve(String(reader.result).split(",")[1] ?? "");
    reader.onerror = () => reject(new Error("Không đọc được ảnh vừa dán."));
    reader.readAsDataURL(file);
  });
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
