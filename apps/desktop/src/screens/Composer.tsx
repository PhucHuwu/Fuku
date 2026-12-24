import { getCurrentWebview } from "@tauri-apps/api/webview";
import { open } from "@tauri-apps/plugin-dialog";
import { useEffect, useRef, useState } from "react";
import { api, sourceFiles, type Memory, type Part, type Skill, type Spent, type Usage } from "../api";
import { accountName, clock, day, effortsOf, effortWithin, fileName, fold, fullness, LIMITS, mention, modelName, PARTS, resets, tokens, withSkill } from "../logic";
import { EFFORT_NAMES, modelItems } from "../models";
import { loadTyped } from "../place";
import { loadPrompts, outlined, readyPrompts, type Prompt } from "../prompts";
import { loadSettings } from "../settings";
import { Brand } from "../brands";
import { FileIcon, Icon, Menu, Panel, SkillIcon, type Item } from "../ui";
import type { Draft, Props } from "./Chat";

const MOST_OFFERED = 30;
/** A pasted text with more characters becomes a file. */
const LONG = 2500;

type Offer = { key: string; icon: React.ReactNode; title: string; note: string; act: () => void };

type ComposerProps = Omit<Props, "onSend"> & {
  running: boolean;
  sending: boolean;
  /** How full the model's memory is. Nothing before the first answer. */
  context: Memory | null;
  /** What the whole conversation has taken. */
  spent: Spent;
  limits: Usage["limits"];
  onCompact: () => void;
  onProblem: (problem: string) => void;
  onSend: () => void;
};

export function Composer(props: ComposerProps) {
  const {
    folder,
    draft,
    skills,
    documents,
    connections,
    services,
    professional,
    effort,
    context,
    limits,
    spent,
    onUsage,
    onModels,
    onProfessional,
    onConnection,
    onEffort,
    onCompact,
    onEngine,
    running,
    sending,
    onDraft,
    onPrompt,
    onProblem,
    onSend,
  } = props;
  const input = useRef<HTMLTextAreaElement>(null);
  const connection = connections[0]!;
  const model = modelName(connection);
  const engine = connection.kind === "claude" ? ["Claude", model].filter(Boolean).join(" ") : (model ?? accountName(connection, services));
  const { interrupt } = loadSettings();
  const efforts = effortsOf(connection);
  const thinking = effortWithin(effort, efforts);
  const engines = async (): Promise<Item[]> => [
    ...(await modelItems(connection, onConnection)),
    ...connections.slice(1).map((one) => ({
      group: "Đổi sang AI khác",
      text: accountName(one, services),
      note: modelName(one) ?? "",
      icon: <Brand name={accountName(one, services)} />,
      act: () => onConnection(one),
    })),
    { group: "Đổi sang AI khác", text: "Kết nối AI khác", icon: "connect" as const, act: onEngine },
    { group: "Đổi sang AI khác", text: "Bật, tắt model trong danh sách", icon: "model" as const, act: onModels },
  ];
  const [marked, setMarked] = useState(0);
  const [hovering, setHovering] = useState(false);
  const skill = skills.find((skill) => skill.id === draft.skill);
  const change = (next: Partial<Draft>) => onDraft((draft) => ({ ...draft, ...next }));
  const [caret, setCaret] = useState(0);
  const [files, setFiles] = useState<string[] | null>(null);
  const wanted = /^\/([^\n]*)$/.exec(draft.text)?.[1];
  const named = mention(draft.text, caret);
  const offer = (prompt: Prompt): Offer[] =>
    fold(`${prompt.title} ${prompt.text}`).includes(fold(wanted!))
      ? [{ key: `p ${prompt.text}`, icon: <Icon name="remember" />, title: prompt.title, note: `Prompt: ${outlined(prompt.text)}`, act: () => onPrompt(prompt) }]
      : [];
  const offered: Offer[] =
    wanted !== undefined
      ? [
          ...loadPrompts().flatMap(offer),
          ...skills
            .filter((skill) => fold(`${skill.title} ${skill.id}`).includes(fold(wanted)))
            .map((skill) => ({
              key: skill.id,
              icon: <SkillIcon id={skill.id} title={skill.title} />,
              title: skill.title,
              note: skill.description,
              act: () => pick(skill),
            })),
          ...readyPrompts().flatMap(offer),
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
      sourceFiles(folder).then(
        (found) => setFiles(found.map((file) => file.path)),
        () => undefined,
      );
  }, [folder, mentioning]);

  /** What the user has typed. Another text was put there. */
  const typed = useRef<string | null>(null);
  useEffect(() => {
    if (draft.text === typed.current) return;
    typed.current = draft.text;
    const box = input.current!;
    box.focus();
    box.setSelectionRange(box.value.length, box.value.length);
  }, [draft.text]);
  useEffect(() => input.current?.focus(), [draft.skill, draft.quote]);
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
  /** The text of the file that was just made from the clipboard. */
  const [pasted, setPasted] = useState<{ path: string; text: string } | null>(null);
  const pasteText = async (text: string) => {
    try {
      const path = await api.pasteText(folder, text);
      add(path);
      setPasted({ path, text });
    } catch (error) {
      onProblem(String(error));
    }
  };
  const putPasted = () => {
    const { path, text } = pasted!;
    setPasted(null);
    onDraft((draft) => ({ ...draft, text: draft.text ? `${draft.text}\n\n${text}` : text, files: draft.files.filter((file) => file !== path) }));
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
  const pick = (skill: Skill) => onDraft((draft) => withSkill(draft, skill, skills));
  /** What was written before in this project, and which of it is in the field. */
  const recalled = useRef<{ texts: string[]; at: number } | null>(null);
  /** Goes to an older or a newer one, when the field is empty or has one of them unchanged. Elsewhere in it the keys move the caret. */
  const recall = (older: boolean): boolean => {
    const last = recalled.current;
    const going = last !== null && draft.text === last.texts[last.at];
    if (!going && (draft.text || !older)) return false;
    const { selectionStart, selectionEnd } = input.current!;
    const beyond = older ? draft.text.slice(0, selectionStart) : draft.text.slice(selectionEnd);
    if (selectionEnd < draft.text.length && beyond.includes("\n")) return false;
    const texts = going ? last.texts : loadTyped(folder);
    if (texts.length === 0) return false;
    const at = going ? Math.min(last.at + (older ? 1 : -1), texts.length - 1) : 0;
    recalled.current = { texts, at };
    change({ text: texts[at] ?? "" });
    return true;
  };
  const abilities = (): Item[] => {
    const prompts = (group: string, all: Prompt[]) => all.map((prompt) => ({ group, text: prompt.title, icon: "remember" as const, act: () => onPrompt(prompt) }));
    return [
      ...skills.map((skill) => ({ group: "Skill", text: skill.title, icon: <SkillIcon id={skill.id} title={skill.title} />, act: () => pick(skill) })),
      ...prompts("Prompt của bạn", loadPrompts()),
      ...prompts("Prompt có sẵn", readyPrompts()),
    ];
  };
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
        <ul className="offer" role="listbox" aria-label={named ? "File và tài liệu" : "Skill và prompt"}>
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
          {skill && <Chip text={`Skill: ${skill.title}`} onRemove={() => change({ skill: null })} />}
          {draft.quote && <Chip text={`Đoạn đã chọn: “${draft.quote}”`} onRemove={() => change({ quote: null })} />}
          {draft.files.map((file) => (
            <Chip key={file} text={fileName(file)} onRemove={() => change({ files: draft.files.filter((other) => other !== file) })} />
          ))}
        </div>
      )}
      {pasted && draft.files.includes(pasted.path) && (
        <p className="pasted" role="status">
          Đoạn dán dài {pasted.text.length.toLocaleString("vi")} ký tự nên đã thành file.
          <button className="quiet" onClick={putPasted}>
            Dán vào tin nhắn
          </button>
        </p>
      )}
      <textarea
        ref={input}
        rows={2}
        spellCheck={loadSettings().spelling}
        aria-label="Tin nhắn"
        placeholder={
          draft.quote
            ? "Bạn muốn sửa đoạn này thế nào?"
            : running
              ? interrupt
                ? "Nhắn để AI dừng và làm theo ý mới"
                : "Nhắn thêm, AI làm khi xong việc này"
              : "Bạn muốn viết hoặc sửa tài liệu gì?"
        }
        value={draft.text}
        onChange={(event) => {
          typed.current = event.target.value;
          setCaret(event.target.selectionStart);
          change({ text: event.target.value });
        }}
        onSelect={(event) => setCaret(event.currentTarget.selectionStart)}
        onPaste={(event) => {
          // Word and Excel offer a picture of the text as well.
          const text = event.clipboardData.getData("text/plain");
          if (text.trim()) {
            if (text.length <= LONG || !loadSettings().longAsFile) return;
            event.preventDefault();
            return void pasteText(text);
          }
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
          } else if (step && !(event.shiftKey || event.ctrlKey || event.altKey || event.metaKey) && recall(step < 0)) {
            event.preventDefault();
          } else if (event.key === "Enter" && !event.shiftKey && offered[marked]) {
            event.preventDefault();
            offered[marked].act();
          } else if (event.key === "Enter" && !event.shiftKey && (event.ctrlKey || loadSettings().enter)) {
            event.preventDefault();
            onSend();
          } else if (event.key === "Escape" && offered.length > 0) {
            event.stopPropagation();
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
        <Menu label="Chọn skill hoặc prompt" className="quiet" items={abilities}>
          <Icon name="skill" /> <span>Skill</span>
        </Menu>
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
        {context && <InMind context={context} limits={limits} spent={spent} busy={running} onCompact={onCompact} onUsage={onUsage} />}
        {efforts.length > 0 && (
          <Menu
            label="Effort"
            className="quiet effort"
            items={[
              { text: "Tự động", note: "Theo mặc định của model", chosen: thinking === null, act: () => onEffort(null) },
              ...efforts.map((one) => ({ text: EFFORT_NAMES[one][0], note: EFFORT_NAMES[one][1], chosen: one === thinking, act: () => onEffort(one) })),
            ]}
          >
            <Icon name="effort" /> <span>{thinking ? EFFORT_NAMES[thinking][0] : "Tự động"}</span>
          </Menu>
        )}
        <Menu label="Đổi AI" title={`Đang dùng ${engine}. Bấm để đổi`} className="quiet engine" items={engines}>
          <Brand name={accountName(connection, services)} />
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
            aria-label={running ? (interrupt ? "Dừng và gửi" : "Xếp hàng") : "Gửi"}
            title={running ? (interrupt ? "Dừng việc đang làm và gửi ngay" : "Gửi khi AI làm xong việc đang làm") : "Gửi"}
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

/** From here on the user should know that there is not much room left. */
const NEARLY_FULL = 0.8;
/** Neighbours in this order can be told apart by everyone. */
const ORDER: Part[] = ["files", "documents", "messages", "answers", "skills", "tools", "guide", "rules", "project", "other"];
/** Files and documents of one kind that are named one by one. */
const MOST_NAMED = 4;

type MemoryProps = Pick<ComposerProps, "limits" | "spent" | "onCompact" | "onUsage"> & { context: Memory; busy: boolean };

/** How much the model has in mind, as a ring that fills up, and what that is made of. */
function InMind({ context, limits, spent, busy, onCompact, onUsage }: MemoryProps) {
  const share = fullness(context);
  const percent = share === null ? null : `${Math.round(share * 100)}%`;
  const face = (
    <>
      <svg className="ring" viewBox="0 0 20 20" aria-hidden>
        <circle cx="10" cy="10" r="7.5" />
        {share !== null && <circle cx="10" cy="10" r="7.5" pathLength="100" strokeDasharray={`${Math.max(2, share * 100)} 100`} />}
      </svg>
      <span>{percent ?? tokens(context.used)}</span>
    </>
  );
  const parts = ORDER.flatMap((part) => context.parts.filter((one) => one.part === part && one.tokens > 0));
  const room = context.size ? Math.max(0, context.size - context.used) : 0;
  const portion = (tokens: number) => {
    const whole = (tokens / Math.max(context.used, 1)) * 100;
    return whole < 1 ? "<1%" : `${Math.round(whole)}%`;
  };
  return (
    <Panel
      label={`Context đã dùng ${percent ?? `${tokens(context.used)} token`}`}
      className={share !== null && share >= NEARLY_FULL ? "quiet memory full" : "quiet memory"}
      face={face}
    >
      {(close) => (
        <>
          <h2>Context AI đang nhớ</h2>
          <p>
            <strong>{tokens(context.used)}</strong>{" "}
            {context.size ? `trên ${tokens(context.size)} token, còn trống ${tokens(room)}` : "token. Provider không cho biết context của model lớn bao nhiêu"}
          </p>
          {share !== null && <progress value={share} aria-label="Context đã dùng" />}
          {parts.length > 0 && (
            <>
              <h2>Gồm những gì (ước tính)</h2>
              <div className="mix" aria-hidden>
                {parts.map((one) => (
                  <i key={one.part} data-part={one.part} style={{ flexGrow: one.tokens }} title={`${PARTS[one.part]}: ${tokens(one.tokens)}`} />
                ))}
              </div>
              <ul className="mind">
                {parts.map((one) => (
                  <li key={one.part}>
                    <i data-part={one.part} />
                    <span>{PARTS[one.part]}</span>
                    <b>{tokens(one.tokens)}</b>
                    <small>{portion(one.tokens)}</small>
                    {(one.part === "files" || one.part === "documents" || one.part === "skills") && one.names.length > 0 && (
                      <ul>
                        {one.names.slice(0, MOST_NAMED).map(([name, count]) => (
                          <li key={name}>
                            <span title={name}>{fileName(name)}</span>
                            <b>{tokens(count)}</b>
                          </li>
                        ))}
                        {one.names.length > MOST_NAMED && <li>và {one.names.length - MOST_NAMED} mục khác</li>}
                      </ul>
                    )}
                  </li>
                ))}
              </ul>
            </>
          )}
          <button
            disabled={busy}
            onClick={() => {
              close();
              onCompact();
            }}
          >
            <Icon name="shrink" /> Thu gọn hội thoại
          </button>
          {spent.input > 0 && (
            <>
              <h2>Cả cuộc trò chuyện đã tốn</h2>
              <p>
                <strong>{tokens(spent.input + spent.output)}</strong> token: input {tokens(spent.input)}
                {spent.cached > 0 && ` (${tokens(spent.cached)} từ cache, rẻ hơn)`}, output {tokens(spent.output)}.
              </p>
              <p className="muted">Lớn hơn context vì mỗi lần dùng tool, AI đọc lại toàn bộ phần đang nhớ.</p>
            </>
          )}
          {limits.length > 0 && <h2>Hạn mức của gói</h2>}
          {limits.map(({ period, used, resets: until }) => (
            <p key={period} className="muted">
              Đã dùng {Math.round(used * 100)}% {LIMITS[period]}, đặt lại {resets(until)}.
            </p>
          ))}
          <button
            onClick={() => {
              close();
              onUsage();
            }}
          >
            <Icon name="usage" /> Xem mức sử dụng
          </button>
        </>
      )}
    </Panel>
  );
}
