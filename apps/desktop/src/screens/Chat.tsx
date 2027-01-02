import { t } from "../i18n";
import { Fragment, useContext, useEffect, useLayoutEffect, useRef, useState } from "react";
import { flushSync } from "react-dom";
import {
  api,
  type Access,
  type Change,
  type Connection,
  type ConversationView,
  type Effort,
  type Entry,
  type Message as Sent,
  type Progress,
  type Role,
  type Service,
  type Skill,
  type Spent,
  type ToolEntry,
  type Usage,
  type Verdict,
  type Offered,
} from "../api";
import { Repair, Sketch } from "../Diagram";
import { quotedDrawing } from "../diagrams";
import { blocks, fileName, follow, isPicture, lasted, recent, spentIn, splitName, summary, tokens, total, warning, withSkill, written, type Block } from "../logic";
import { REVEAL } from "../find";
import { nextSteps, type Next } from "../next";
import { keepRules } from "../rules";
import { keepTyped } from "../place";
import { keepPrompt, loadPrompts, outlined, readyPrompts, type Prompt } from "../prompts";
import { loadSettings } from "../settings";
import { outlinePlace } from "../unfinished";
import { copy, copyRich, FileIcon, Icon, Menu, Picture, Problem, ProjectFolder, Rich, selected, SkillIcon, useContextMenu, type IconName, type Item } from "../ui";
import { Offer, Plan, Questions } from "./Cards";
import { Approval, Proposal, type Asked as Wish } from "./Approval";
import { OutlineCard, PastOutline } from "./Outline";
import { Composer } from "./Composer";
import { GoBack } from "./GoBack";
import type { Shown } from "./Preview";
import { ROLES } from "./Skills";

/** What the user is about to send. */
export type Draft = { text: string; files: string[]; quote: string | null; skill: string | null };

export const EMPTY: Draft = { text: "", files: [], quote: null, skill: null };

/** A message that is sent when the AI is done with the one before. */
export type Waiting = { id: string; message: Sent };

/** So much is out of sight, in pixels, when the user is offered a way to the end. */
const FAR = 200;

/** Milliseconds between two drawings of an answer that is being written. */
const PAUSE = 40;

export type Props = {
  folder: string;
  /** Nothing for a new conversation. */
  id: string | null;
  draft: Draft;
  skills: Skill[];
  /** The document on the right. */
  document: string | null;
  documents: string[];
  answering: string | null;
  /** The AIs of the user. The first one is in use. */
  connections: Connection[];
  services: Service[];
  /** Whether new documents are written in LaTeX and become PDF files. */
  professional: boolean;
  /** How far the AI may go. */
  access: Access;
  onAccess: (access: Access) => void;
  /** The user says what they think of a proposal. */
  onDecide: (name: string, version: number, verdict: Verdict) => Promise<void>;
  /** Counts the decisions about proposals. */
  decided: number;
  /** How long the AI may think. */
  effort: Effort | null;
  waiting: Waiting[];
  /** Counts the messages that were sent from somewhere else, such as the preview. */
  sent: number;
  onProfessional: (on: boolean) => void;
  onConnection: (connection: Connection) => void;
  onEffort: (effort: Effort | null) => void;
  onEngine: () => void;
  /** Goes to the page with the places that disagree. */
  onConflicts: () => void;
  /** Opens a test run that the agent has prepared. */
  onRun: (name: string) => void;
  /** Opens the list where models are turned on and off. */
  onModels: () => void;
  onUsage: () => void;
  onDraft: (change: (draft: Draft) => Draft) => void;
  /** Puts a prompt into the field, after asking for what belongs into it. */
  onPrompt: (prompt: Prompt) => void;
  /** Lets the user order a document with a few clicks. */
  onCreate: () => void;
  /** Goes to the page with all prompts. */
  onPrompts: () => void;
  /** Puts what usually comes next into the field. */
  onNext: (next: Next) => void;
  /** `rewind` is the entry of an earlier message to replace. While the AI is busy the message waits. */
  onSend: (message: Sent, rewind: number | null, approved: number[]) => Promise<void>;
  /** Takes a message out of the queue, to send it now, to change it or to drop it. */
  onWaiting: (waiting: Waiting, act: "send" | "edit" | "drop") => void;
  /** Goes on after an entry in a new conversation, with something to begin with. */
  onFork: (entry: number, draft?: Draft) => void;
  /** Messages, and perhaps documents, are what they were before, or are back again. */
  onReverted: () => void;
  onKeep: (text: string) => void;
  onShow: (shown: Shown) => void;
  /** The user wants to connect a service that the agent has suggested. */
  onConnect: (offered: Offered) => void;
};

export function Chat(props: Props) {
  const { folder, id, draft, skills, document, answering, professional, decided, waiting, sent, onDraft, onSend, onWaiting, onFork, onReverted, onKeep, onShow } = props;
  const [view, setView] = useState<ConversationView | null>(null);
  const [problem, setProblem] = useState("");
  const [sending, setSending] = useState(false);
  /** Counts the messages that were taken back, after which the conversation is loaded again. */
  const [turn, setTurn] = useState(0);
  const scroll = useRef<HTMLDivElement>(null);
  /** Whether the user is reading the end, which then stays in sight. */
  const atEnd = useRef(true);
  /** The place and the size of the messages the last time. The browser tells later than it happens that the user has moved them. */
  const last = useRef({ top: 0, whole: 0, seen: 0 });
  /** Whether there is more below, or even something new since the user has left the end. */
  const [below, setBelow] = useState<"more" | "new" | null>(null);

  useEffect(() => {
    setView((view) => (view?.conversation.id === id ? view : null));
    setProblem("");
    if (!id) return;
    let current = true;
    atEnd.current = true;
    setBelow(null);
    // Events can arrive before the conversation is loaded, and words arrive faster than they can be drawn.
    let loaded = false;
    let coming: Progress[] = [];
    let timer: ReturnType<typeof setTimeout> | undefined;
    const draw = () => {
      const events = coming;
      coming = [];
      timer = undefined;
      setView((view) => view && events.reduce(follow, view));
    };
    const load = async () => {
      const found = await api.conversation(folder, id);
      if (!current) return;
      loaded = true;
      setView(found);
      draw();
    };
    const stop = api.onProgress((progress) => {
      if (progress.conversation !== id) return;
      coming.push(progress);
      if (loaded) timer ??= setTimeout(draw, PAUSE);
    });
    stop.then(load).catch((error) => current && setProblem(String(error)));
    return () => {
      current = false;
      clearTimeout(timer);
      void stop.then((stop) => stop());
    };
  }, [folder, id, turn]);

  // Decisions can be made beside the document, too. The place of the messages stays.
  useEffect(() => {
    if (!id || decided === 0) return;
    let current = true;
    api.conversation(folder, id).then(
      (found) => current && setView((view) => (view && !view.running ? found : view)),
      (error) => current && setProblem(String(error)),
    );
    return () => void (current = false);
  }, [folder, id, decided]);

  const measure = () => {
    const { scrollTop: top, scrollHeight: whole, clientHeight: seen } = scroll.current!;
    return { top, whole, seen };
  };
  const goToEnd = () => {
    atEnd.current = true;
    scroll.current!.scrollTo({ top: scroll.current!.scrollHeight });
    last.current = measure();
  };
  /** `drawn` tells that something has changed in the messages, not only their place. */
  const look = (drawn: boolean) => {
    const now = measure();
    const rest = now.whole - now.top - now.seen;
    const way = now.top - last.current.top;
    // Whoever goes up wants to read, however short the way is. But when messages get shorter and then longer,
    // the browser moves them up a little by itself.
    if (way !== 0) atEnd.current = rest < (way < 0 && !drawn ? 2 : 60);
    last.current = now;
    setBelow((below) => (atEnd.current ? null : (below ?? (rest > FAR ? "more" : null))));
  };
  /** The user goes up, before the next words bring the end back. */
  const leaveEnd = () => {
    if (scroll.current!.scrollTop > 0) atEnd.current = false;
  };
  const stay = () => {
    const { top, whole, seen } = measure();
    // Whoever has come near the end by themselves is not pulled the rest of the way.
    if (top === last.current.top && whole === last.current.whole && seen === last.current.seen) return;
    look(true);
    if (atEnd.current) goToEnd();
  };
  // After each change by itself. Two of them at once could look as if the user had gone up.
  useLayoutEffect(stay);
  useEffect(() => {
    if (!atEnd.current) setBelow("new");
  }, [view]);
  useEffect(() => {
    if (sent > 0) goToEnd();
  }, [sent]);
  // The preview takes room from the chat when it opens, and pictures come later than the words.
  useEffect(() => {
    const box = scroll.current!;
    const observer = new ResizeObserver(stay);
    observer.observe(box);
    observer.observe(box.firstElementChild!);
    return () => observer.disconnect();
  }, []);

  const running = view?.running ?? false;
  const [usage, setUsage] = useState<Usage | null>(null);
  useEffect(() => {
    if (!running) api.usage().then(setUsage, () => undefined);
  }, [running]);
  const near = usage && (warning(usage.limits) ?? overBudget(usage));
  const send = async (message: Draft, rewind: number | null = null, approved: number[] = []) => {
    if (!message.text.trim() || sending || (running && rewind !== null)) return;
    setSending(true);
    setProblem("");
    atEnd.current = true;
    try {
      await onSend({ ...message, document, professional }, rewind, approved);
      if (message === draft) {
        keepTyped(folder, draft.text);
        onDraft(() => EMPTY);
      }
      // What the user has allowed looks different now.
      if (rewind !== null || approved.length > 0) setTurn((turn) => turn + 1);
    } catch (error) {
      setProblem(String(error));
    } finally {
      setSending(false);
    }
  };
  const draftOf = (entry: Asking): Draft => ({
    text: entry.text,
    files: entry.files,
    quote: entry.quote,
    skill: skills.find((skill) => skill.title === entry.skill)?.id ?? null,
  });
  const attempt = async (work: () => Promise<unknown>) => {
    setProblem("");
    try {
      await work();
    } catch (error) {
      setProblem(String(error));
    }
  };
  /** Asks first when documents would change. `refill` puts the message back into the field. */
  const [asking, setAsking] = useState<{ index: number; refill: boolean; changes: Change[] } | null>(null);
  const goBack = (index: number, refill: boolean, messages: boolean, documents: string[]) =>
    attempt(async () => {
      setAsking(null);
      const entry = view!.conversation.entries[index];
      await api.revert(folder, id!, index, messages, documents);
      if (messages && refill && entry?.kind === "user" && !draft.text.trim()) onDraft(() => draftOf(entry));
      setTurn((turn) => turn + 1);
      onReverted();
    });
  const revert = (index: number, refill: boolean) =>
    attempt(async () => {
      const changes = await api.changesSince(folder, id!, index);
      if (changes.length > 0) setAsking({ index, refill, changes });
      else await goBack(index, refill, true, []);
    });
  const reverted = view?.conversation.reverted;
  const restore = () =>
    attempt(async () => {
      const first = reverted!.entries[0];
      await api.unrevert(folder, id!);
      if (first?.kind === "user" && first.text === draft.text) onDraft(() => EMPTY);
      setTurn((turn) => turn + 1);
      onReverted();
    });
  const pick = (skill: Skill) => onDraft((draft) => withSkill(draft, skill, skills));
  const elsewhere = answering && answering !== id;
  const next = view && !answering && !reverted && waiting.length === 0 && loadSettings().next ? nextSteps(view.conversation.entries, skills) : [];

  return (
    <div className={id ? "chat" : "chat fresh"}>
      <div
        className="messages"
        ref={scroll}
        onScroll={() => look(false)}
        onWheel={({ deltaY }) => deltaY < 0 && leaveEnd()}
        onKeyDown={({ key }) => ["ArrowUp", "PageUp", "Home"].includes(key) && leaveEnd()}
      >
        <div>
          {id ? (
            view && (
              <Messages
                view={view}
                onShow={onShow}
                onAgain={(entry, index, text = entry.text) => void send({ ...draftOf(entry), text }, index)}
                onAnswer={(text, quote) => void send({ ...EMPTY, text, quote: quote ?? null })}
                onApprove={(text, approved) => void send({ ...EMPTY, text }, null, approved)}
                onDecide={(name, version, verdict) => void attempt(() => props.onDecide(name, version, verdict))}
                onRevert={(index, refill) => void revert(index, refill)}
                onFork={(index, entry) => onFork(index, entry && draftOf(entry))}
                onQuote={(quote) => onDraft((draft) => ({ ...draft, quote }))}
                onKeep={onKeep}
                onConflicts={props.onConflicts}
                onRun={props.onRun}
                onConnect={props.onConnect}
              />
            )
          ) : (
            <h1>{t("Bạn cần tài liệu gì cho {0}?", fileName(folder))}</h1>
          )}
          {next.length > 0 && (
            <div className="next" role="group" aria-label={t("Bước tiếp theo")}>
              <span className="muted">{t("Tiếp theo")}</span>
              {next.map((step) => (
                <button key={step.title} title={step.text} onClick={() => props.onNext(step)}>
                  {step.title}
                </button>
              ))}
            </div>
          )}
        </div>
      </div>
      {below && (
        <div className="below">
          <button aria-label={t("Xuống cuối")} title={t("Xuống cuối")} onClick={goToEnd}>
            {below === "new" && t("Có phần mới")}
            <Icon name="down" />
          </button>
        </div>
      )}
      {problem && <Problem onClose={() => setProblem("")}>{problem}</Problem>}
      {asking && (
        <GoBack
          messages={view!.conversation.entries.slice(asking.index).filter((entry) => entry.kind === "user").length}
          changes={asking.changes}
          onGo={(messages, documents) => void goBack(asking.index, asking.refill, messages, documents)}
          onClose={() => setAsking(null)}
        />
      )}
      {reverted && !running && (
        <div className="notice back" role="status">
          <Icon name="undo" />
          <div>
            {reverted.entries.length > 0
              ? t(
                  "Đã quay lại, bỏ {0} tin nhắn{1}. Phần đã bỏ sẽ vào thùng rác khi bạn gửi tin nhắn mới.",
                  reverted.entries.filter((entry) => entry.kind === "user").length,
                  reverted.documents.length > 0 ? t(" và đổi {0} tài liệu", reverted.documents.length) : "",
                )
              : t("Đã đưa {0} tài liệu trở lại, tin nhắn giữ nguyên.", reverted.documents.length)}
          </div>
          <button onClick={() => void restore()}>{t("Hoàn tác")}</button>
        </div>
      )}
      {waiting.length > 0 && (
        <ul className="waiting" aria-label={t("Tin nhắn đang chờ")}>
          {waiting.map((one, index) => (
            <li key={index}>
              <span title={one.message.text}>{one.message.text}</span>
              {!answering && (
                <button className="quiet" onClick={() => onWaiting(one, "send")}>
                  {t("Gửi ngay")}
                </button>
              )}
              <button className="icon" aria-label={t("Sửa tin nhắn đang chờ")} title={t("Sửa")} onClick={() => onWaiting(one, "edit")}>
                <Icon name="edit" />
              </button>
              <button className="icon" aria-label={t("Bỏ tin nhắn đang chờ")} title={t("Bỏ")} onClick={() => onWaiting(one, "drop")}>
                <Icon name="close" />
              </button>
            </li>
          ))}
        </ul>
      )}
      <Composer
        {...props}
        running={running}
        sending={sending}
        context={view?.conversation.context ?? null}
        limits={usage?.limits ?? []}
        spent={spentIn(view?.conversation.entries ?? [])}
        onCompact={() => void attempt(() => api.compact(folder, id!))}
        onProblem={setProblem}
        onSend={() => void send(draft)}
      />
      <p className={near ? "hint near" : "hint"}>
        {elsewhere
          ? t("AI đang trả lời ở cuộc trò chuyện khác.{0}", id ? t(" Tin nhắn gửi bây giờ sẽ chờ tới lượt.") : "")
          : near
            ? near
            : id
              ? t("AI có thể sai. Hãy đọc lại tài liệu trước khi dùng.")
              : t("Gõ / để chọn skill, @ để nhắc tới một file")}
      </p>
      {!id && loadSettings().starts && <Starts skills={skills} onPick={pick} onCreate={props.onCreate} onPrompt={props.onPrompt} onPrompts={props.onPrompts} />}
    </div>
  );
}

/** Goes to one of the messages that the user has sent. */
export function Asks({ folder, id }: { folder: string; id: string }) {
  const goTo = (at: number) => {
    const message = document.querySelector(`.messages [data-at="${at}"]`);
    message?.scrollIntoView({ block: "start" });
    message?.animate([{ opacity: 0.3 }, { opacity: 1 }], 800);
  };
  const items = async (): Promise<Item[]> => {
    const { conversation } = await api.conversation(folder, id);
    return conversation.entries.flatMap((entry, at) => (entry.kind === "user" ? [{ text: entry.text.trim().split("\n")[0]!, act: () => goTo(at) }] : []));
  };
  return (
    <Menu label={t("Tới một tin nhắn của bạn")} items={items}>
      <Icon name="asked" />
    </Menu>
  );
}

/** Tells when more was taken today than the user wants. */
function overBudget({ answers }: Usage): string | null {
  const { budget } = loadSettings();
  const { input, output } = total(recent(answers, 1));
  return budget > 0 && input + output >= budget ? t("Hôm nay đã dùng {0} token, quá mức {1} bạn đặt.", tokens(input + output), tokens(budget)) : null;
}

/** As many fit without scrolling. */
const MOST_PROMPTS = 24;

type StartsProps = Pick<Props, "skills" | "onCreate" | "onPrompt" | "onPrompts"> & { onPick: (skill: Skill) => void };

function Starts({ skills, onPick, onCreate, onPrompt, onPrompts }: StartsProps) {
  const [role, setRole] = useState<Role | "prompt">("ba");
  const own = skills.filter((skill) => skill.own);
  return (
    <div className="offers">
      <div>
        <div className="roles" role="tablist">
          {ROLES.map((one) => (
            <button key={one.role} role="tab" aria-selected={role === one.role} onClick={() => setRole(one.role)}>
              {one.name}
            </button>
          ))}
          <button role="tab" aria-selected={role === "prompt"} onClick={() => setRole("prompt")}>
            {t("Prompt")}
          </button>
        </div>
        <button title={t("Chọn loại, nguồn và độ chi tiết, AI viết giúp")} onClick={onCreate}>
          <Icon name="keep" /> {t("Tạo tài liệu")}
        </button>
      </div>
      {role === "prompt" && (
        <div className="prompts">
          {[...loadPrompts(), ...readyPrompts()].slice(0, MOST_PROMPTS).map((prompt, index) => (
            <button key={index} title={outlined(prompt.text)} onClick={() => onPrompt(prompt)}>
              {prompt.title}
            </button>
          ))}
          <button className="quiet" onClick={onPrompts}>
            {t("Xem và tạo prompt")} <Icon name="forward" />
          </button>
        </div>
      )}
      <div className="starts">
        {[...own, ...skills.filter((skill) => !skill.own)]
          .filter((skill) => skill.role === role)
          .map((skill) => (
            <button key={skill.id} title={skill.summary} onClick={() => onPick(skill)}>
              <SkillIcon id={skill.id} title={skill.title} />
              <span>
                <strong>{skill.title}</strong>
                <span className="muted">{skill.summary}</span>
              </span>
            </button>
          ))}
      </div>
    </div>
  );
}

type Asking = Extract<Entry, { kind: "user" }>;

type MessagesProps = Pick<Props, "onShow" | "onKeep"> & {
  view: ConversationView;
  /** Sends a message again, perhaps with another text. */
  onAgain: (entry: Asking, index: number, text?: string) => void;
  onAnswer: (text: string, quote?: string) => void;
  /** Sends a message, and with it the places of what the user allows. */
  onApprove: (text: string, approved: number[]) => void;
  onDecide: (name: string, version: number, verdict: Verdict) => void;
  /** Goes back to the moment before a message. `refill` puts it back into the field. */
  onRevert: (index: number, refill: boolean) => void;
  /** With a message, the branch ends before it and begins with its text. */
  onFork: (index: number, entry?: Asking) => void;
  onQuote: (text: string) => void;
  onConnect: (offered: Offered) => void;
  onConflicts: () => void;
  /** Opens a test run that the agent has prepared. */
  onRun: (name: string) => void;
};

function Messages({ view, onConnect, onConflicts, onRun, onShow, onAgain, onAnswer, onApprove, onDecide, onRevert, onFork, onQuote, onKeep }: MessagesProps) {
  const { entries } = view.conversation;
  const all = blocks(entries);
  const last = all.at(-1);
  const asked = entries.flatMap((entry, index) => (entry.kind === "user" ? [{ entry, index }] : []));
  const free = !view.running;
  const lastAsked = asked.at(-1)?.index ?? 0;
  const proposed = entries.findLastIndex(({ kind }) => kind === "outline");
  /** What the agent may not do yet. A message that says nothing about it means no. */
  const wishes = all.flatMap((block) => (block.kind === "approval" && block.state === "waiting" && block.at > lastAsked ? [block] : []));
  const folder = useContext(ProjectFolder);
  return (
    <div className="thread">
      {all.map((block, index) => {
        if (block.kind === "question") return <Questions key={index} questions={block.questions} onAnswer={block.at > lastAsked ? onAnswer : undefined} />;
        if (block.kind === "outline") {
          const { document, sections, at } = block;
          if (at < lastAsked || at < proposed) return <PastOutline key={index} document={document} sections={sections} />;
          // Another one may take its place when the user sends a message again.
          const key = `${at} ${JSON.stringify(sections)}`;
          return <OutlineCard key={key} document={document} sections={sections} place={outlinePlace(folder, view.conversation.id, at)} onAnswer={onAnswer} />;
        }
        if (block.kind === "proposal") {
          const { document, version, state } = block;
          return (
            <Proposal
              key={index}
              proposal={block}
              busy={view.running}
              onShow={() => onShow({ kind: "document", name: document, version: state === "waiting" ? version : null })}
              onDecide={(verdict) => onDecide(document, version, verdict)}
            />
          );
        }
        if (block.kind === "approval") {
          if (!wishes.some(({ at }) => at === block.at)) return <Approval key={index} asked={[block]} busy={view.running} />;
          // One card for all of them, at the last one.
          if (block.at !== wishes.at(-1)!.at) return null;
          const answer = (allowed: Wish[]) => {
            const names = allowed.map(({ target, tool }) => target || tool).join(", ");
            onApprove(
              allowed.length > 0 ? t("Đồng ý: {0}", names) : t("Không, đừng làm việc này."),
              allowed.map(({ at }) => at),
            );
          };
          return <Approval key={index} asked={wishes} busy={view.running} onAnswer={answer} />;
        }
        if (block.kind === "offer") return <Offer key={index} offer={block} onConnect={() => onConnect(block)} />;
        if (block.kind === "plan") return <Plan key={index} steps={block.steps} busy={view.running && block.at > lastAsked} />;
        if (block.kind === "agent") {
          const before = asked.findLast((one) => one.index < block.at);
          const after = asked.find((one) => one.index > block.at);
          return (
            <Answer
              key={index}
              text={block.text}
              spent={block.spent}
              busy={view.running && block === last}
              onShow={onShow}
              onQuote={onQuote}
              onKeep={onKeep}
              onRepair={onAnswer}
              onFork={() => onFork(block.at)}
              onAgain={free && before ? () => onAgain(before.entry, before.index) : undefined}
              onRevert={free && after ? () => onRevert(after.index, false) : undefined}
            />
          );
        }
        if (block.kind !== "user") {
          return (
            <Fragment key={index}>
              <Message block={block} onShow={onShow} onConflicts={onConflicts} onRun={onRun} />
              {block.spent && <Took spent={block.spent} />}
            </Fragment>
          );
        }
        return (
          <Asked
            key={index}
            block={block}
            last={block.at === lastAsked}
            onShow={onShow}
            onQuote={onQuote}
            onAgain={free ? (text) => onAgain(block, block.at, text) : undefined}
            onRevert={() => onRevert(block.at, true)}
            onFork={() => onFork(block.at - 1, block)}
          />
        );
      })}
      {!view.running && (last?.kind === "error" || last?.kind === "stopped") && asked.length > 0 && (
        <button className="again" onClick={() => onAgain(asked.at(-1)!.entry, lastAsked)}>
          <Icon name="retry" /> {t("Thử lại")}
        </button>
      )}
      {view.running && (view.compacting || last?.kind !== "agent") && (
        <div className="thinking" role="status">
          {view.compacting ? t("Đang thu gọn hội thoại…") : t("Đang làm…")}
        </div>
      )}
    </div>
  );
}

type AskedProps = {
  block: Extract<Block, { kind: "user" }>;
  last: boolean;
  onShow: (shown: Shown) => void;
  onQuote: (text: string) => void;
  /** Missing while the agent is answering. */
  onAgain?: (text?: string) => void;
  onRevert: () => void;
  onFork: () => void;
};

/** What can be done with the marked words of a message. */
const forMarked = (words: string, folder: string, onQuote: (text: string) => void): Item[] =>
  words
    ? [
        { text: t("Sao chép phần đã chọn"), icon: "copy", act: () => void copy(words) },
        { text: t("Hỏi về phần đã chọn"), icon: "quote", act: () => onQuote(words) },
        {
          text: t("Thêm vào quy ước dự án"),
          note: t("AI làm theo trong mọi cuộc trò chuyện"),
          icon: "notes",
          act: () => void keepRules(folder, words).catch(console.warn),
        },
      ]
    : [];

/** Longer messages are folded, so that the answer is not far away. */
const LONG = 1200;
const MANY_LINES = 14;

/** A message of the user, which can be changed and sent again. */
function Asked({ block, last, onShow, onQuote, onAgain, onRevert, onFork }: AskedProps) {
  const folder = useContext(ProjectFolder);
  const [text, setText] = useState<string | null>(null);
  const long = block.text.length > LONG || block.text.split("\n").length > MANY_LINES;
  const [whole, setWhole] = useState(false);
  const words = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const box = words.current;
    const show = () => flushSync(() => setWhole(true));
    box?.addEventListener(REVEAL, show);
    return () => box?.removeEventListener(REVEAL, show);
  }, [text]);
  const [openMenu, menu] = useContextMenu(t("Việc với tin nhắn"), (at) => [
    ...forMarked(selected(at), folder, onQuote),
    { text: t("Sao chép tin nhắn"), icon: "copy", act: () => void copy(block.text) },
    ...(onAgain
      ? [
          { text: t("Sửa và gửi lại"), icon: "edit" as const, act: () => setText(block.text) },
          { text: t("Gửi lại"), icon: "retry" as const, act: () => onAgain() },
          { text: t("Quay lại trước tin nhắn này"), icon: "undo" as const, act: onRevert },
        ]
      : []),
    { text: t("Rẽ nhánh từ đây"), icon: "branch", act: onFork },
    { text: t("Lưu thành prompt"), icon: "remember", act: () => keepPrompt({ title: "", text: block.text }) },
  ]);
  if (text !== null && onAgain) {
    const send = () => {
      if (!text.trim()) return;
      setText(null);
      onAgain(text);
    };
    return (
      <div className="bubble editing" data-at={block.at}>
        <textarea
          aria-label={t("Sửa tin nhắn")}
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
          {t(
            "{0} Tài liệu đã viết không bị đổi lại.",
            last ? t("Câu trả lời cũ sẽ được thay.") : t("Cuộc trò chuyện cũ vẫn giữ nguyên, phần gửi lại nằm ở một cuộc trò chuyện mới."),
          )}
        </small>
        <div className="actions">
          <button onClick={() => setText(null)}>{t("Hủy")}</button>
          <button className="primary" disabled={!text.trim()} onClick={send}>
            {t("Gửi lại")}
          </button>
        </div>
      </div>
    );
  }
  return (
    <div className="asked" data-at={block.at} onContextMenu={openMenu}>
      {menu}
      <div className="bubble">
        {block.skill && (
          <span className="tag">
            <Icon name="skill" /> {block.skill}
          </span>
        )}
        {block.quote && <Quote text={block.quote} />}
        <div ref={words} className={long && !whole ? "folded" : undefined}>
          {block.text}
        </div>
        {long && (
          <button className="quiet" aria-expanded={whole} onClick={() => setWhole(!whole)}>
            {whole ? t("Thu gọn") : t("Xem hết")}
          </button>
        )}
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
          <>
            <button className="icon" aria-label={t("Quay lại trước tin nhắn này")} title={t("Quay lại trước tin nhắn này")} onClick={onRevert}>
              <Icon name="undo" />
            </button>
            <button className="icon" aria-label={t("Sửa và gửi lại")} title={t("Sửa và gửi lại")} onClick={() => setText(block.text)}>
              <Icon name="edit" />
            </button>
          </>
        )}
        <Keep text={block.text} />
        <Copy label={t("Chép tin nhắn")} onCopy={() => copy(block.text)} />
      </div>
    </div>
  );
}

/** What a message is about: some words, or a drawing. */
function Quote({ text }: { text: string }) {
  const drawing = quotedDrawing(text);
  return <blockquote>{drawing ? <Sketch kind={drawing.kind} text={drawing.text} /> : text}</blockquote>;
}

/** Keeps a message to send it again later. */
function Keep({ text }: { text: string }) {
  const [kept, setKept] = useState(() => loadPrompts().some((one) => one.text === text.trim()));
  const label = kept ? t("Đã lưu thành prompt, gõ / để dùng lại") : t("Lưu thành prompt để dùng lại");
  return (
    <button
      className="icon"
      aria-label={label}
      title={label}
      onClick={() => {
        keepPrompt({ title: "", text });
        setKept(true);
      }}
    >
      <Icon name={kept ? "check" : "remember"} />
    </button>
  );
}

/** What an answer has taken. */
function Took({ spent }: { spent: Spent }) {
  if (!loadSettings().spent) return null;
  const { model, input, cached, output, calls, seconds } = spent;
  const more = [
    model && `Model: ${model}`,
    `Input: ${tokens(input)} token${cached ? t(", trong đó {0} từ cache (rẻ hơn)", tokens(cached)) : ""}`,
    t("Output: {0} token, gồm cả thinking", tokens(output)),
    calls > 0 && t("Số lượt gọi model: {0}. Mỗi lượt AI đọc lại toàn bộ context.", calls),
  ];
  return (
    <small className="took" title={more.filter(Boolean).join("\n")}>
      Input {tokens(input)}, output {tokens(output)}
      {seconds > 0 && `, ${lasted(seconds)}`}
    </small>
  );
}

type AnswerProps = {
  text: string;
  /** Missing until the answer is complete. */
  spent?: Spent;
  busy: boolean;
  onShow: (shown: Shown) => void;
  onQuote: (text: string) => void;
  onKeep: (text: string) => void;
  onRepair: (text: string, quote: string) => void;
  onFork: () => void;
  /** Missing while the agent is answering. */
  onAgain?: () => void;
  /** Missing when nothing comes after it. */
  onRevert?: () => void;
};

function Answer({ text, spent, busy, onShow, onQuote, onKeep, onRepair, onFork, onAgain, onRevert }: AnswerProps) {
  const folder = useContext(ProjectFolder);
  const rich = useRef<HTMLDivElement>(null);
  const [openMenu, menu] = useContextMenu(t("Việc với câu trả lời"), (at) => [
    ...forMarked(selected(at), folder, onQuote),
    { text: t("Sao chép câu trả lời"), icon: "copy", act: () => void copyRich(rich.current!) },
    { text: t("Sao chép dạng Markdown"), icon: "code", act: () => void copy(text) },
    ...(busy ? [] : [{ text: t("Lưu thành tài liệu Word"), icon: "keep" as const, act: () => onKeep(text) }]),
    ...(onAgain ? [{ text: t("Trả lời lại"), icon: "retry" as const, act: onAgain }] : []),
    ...(onRevert ? [{ text: t("Quay lại tới đây"), icon: "undo" as const, act: onRevert }] : []),
    ...(busy ? [] : [{ text: t("Rẽ nhánh từ đây"), icon: "branch" as const, act: onFork }]),
  ]);
  return (
    <div className="answer" onContextMenu={openMenu}>
      {menu}
      <div className="rich" ref={rich}>
        <Repair value={busy ? "coming" : onRepair}>
          <Rich text={text} onCite={(cited) => onShow({ kind: "file", ...cited })} />
        </Repair>
      </div>
      {!busy && (
        <div className="tools-row">
          <Copy label={t("Chép câu trả lời")} onCopy={() => copyRich(rich.current!)} />
          <button className="icon" aria-label={t("Lưu thành tài liệu")} title={t("Lưu câu trả lời thành tài liệu Word")} onClick={() => onKeep(text)}>
            <Icon name="keep" />
          </button>
          <button
            className="icon"
            aria-label={t("Rẽ nhánh từ đây")}
            title={t("Rẽ nhánh: đi tiếp từ đây trong một cuộc trò chuyện mới, cuộc này giữ nguyên")}
            onClick={onFork}
          >
            <Icon name="branch" />
          </button>
          {onAgain && (
            <button className="icon" aria-label={t("Trả lời lại")} title={t("Trả lời lại")} onClick={onAgain}>
              <Icon name="retry" />
            </button>
          )}
          {spent && <Took spent={spent} />}
        </div>
      )}
    </div>
  );
}

type MessageProps = {
  block: Exclude<Block, { kind: "user" | "question" | "offer" | "plan" | "agent" }>;
  onShow: (shown: Shown) => void;
  onConflicts: () => void;
  onRun: (name: string) => void;
};

function Message({ block, onShow, onConflicts, onRun }: MessageProps) {
  switch (block.kind) {
    case "tools":
      return <Tools tools={block.tools} onShow={onShow} onConflicts={onConflicts} onRun={onRun} />;
    case "summary":
      return (
        <details className="summary">
          <summary>{t("Đã thu gọn phần trên. AI đi tiếp từ bản tóm tắt này")}</summary>
          <div className="rich">
            <Rich text={block.text} onCite={(cited) => onShow({ kind: "file", ...cited })} />
          </div>
        </details>
      );
    case "error":
      return <Problem>{block.text}</Problem>;
    case "stopped":
      return <p className="muted">{t("Bạn đã dừng câu trả lời này.")}</p>;
  }
}

function Copy({ label, onCopy }: { label: string; onCopy: () => Promise<unknown> }) {
  const [copied, setCopied] = useState(false);
  const act = async () => {
    await onCopy();
    setCopied(true);
    setTimeout(() => setCopied(false), 1500);
  };
  return (
    <button className="icon" aria-label={label} title={label} onClick={() => void act()}>
      <Icon name={copied ? "check" : "copy"} />
    </button>
  );
}

/** What a document is called below its name. */
const MADE: Record<string, string> = { ".xlsx": t("Bảng tính Excel"), ".pptx": t("Slide PowerPoint"), ".pdf": t("PDF chuyên nghiệp") };

const ACTIONS: Record<string, [string, IconName]> = {
  list: [t("Xem danh sách file"), "open"],
  search: [t("Tìm"), "search"],
  read: [t("Đọc"), "read"],
  reread: [t("Đọc lại"), "read"],
  write: [t("Viết"), "write"],
  edit: [t("Sửa"), "write"],
  propose: [t("Đề xuất cho"), "write"],
  comment: [t("Ghi nhận xét vào"), "comment"],
  feedback: [t("Đọc góp ý trong"), "comment"],
  questions: [t("Xem các câu hỏi của"), "question"],
  conflicts: [t("Xem các chỗ mâu thuẫn"), "conflict"],
  conflict: [t("Số chỗ mâu thuẫn đã ghi:"), "conflict"],
  check: [t("Kiểm tra"), "check"],
  ready: [t("Kiểm tra trước khi bàn giao"), "inspect"],
  trace: [t("Đối chiếu"), "check"],
  boundary: [t("Tính boundary value của"), "check"],
  combine: [t("Lập tổ hợp của"), "check"],
  screen: [t("Lập test cho màn hình"), "check"],
  api: [t("Đọc API trong"), "read"],
  apitests: [t("Lập test cho API trong"), "check"],
  follow: [t("Trình bày theo mẫu:"), "cover"],
  confirm: [t("Xác nhận nguồn của"), "check"],
  fits: [t("Xác nhận vẫn đúng:"), "check"],
  changes: [t("Xem thay đổi"), "compare"],
  retest: [t("Tìm test cần chạy lại"), "compare"],
  impact: [t("Xem ảnh hưởng của thay đổi"), "compare"],
  newrun: [t("Lập test run"), "runs"],
  terms: [t("Lưu thuật ngữ"), "book"],
  skill: [t("Dùng skill"), "skill"],
  learn: [t("Lưu skill"), "skill"],
  service: [t("Tra cứu"), "connect"],
  change: [t("Ghi ra"), "connect"],
};

/** What the agent did, in one line that opens, and the documents that came out of it. */
function Tools({ tools, onShow, onConflicts, onRun }: { tools: ToolEntry[] } & Omit<MessageProps, "block">) {
  const runs = tools.filter(({ action, ok }) => ok && action === "newrun");
  const conflicts = tools.filter(({ action, ok }) => ok && action === "conflict").reduce((sum, { target }) => sum + Number(target), 0);
  return (
    <div className="work">
      <details open={loadSettings().steps}>
        <summary>
          <span>{summary(tools)}</span>
          <Icon name="forward" />
        </summary>
        <ul className="tools">
          {tools.map(({ action, target, ok }, index) => {
            const [name, icon] = ACTIONS[action] ?? [action, "check" as const];
            const document = ["write", "edit", "reread", "comment"].includes(action);
            const opens = ok && target && (document || action === "read" || action === "feedback");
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
                  {!ok && t(" (không được)")}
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
            <span className="muted">{MADE[splitName(name)[1]] ?? t("Tài liệu Word")}</span>
          </span>
          <span className="look">{t("Xem")}</span>
        </button>
      ))}
      {conflicts > 0 && (
        <button className="made" onClick={onConflicts}>
          <span className="file">
            <Icon name="conflict" />
          </span>
          <span>
            <strong>{t("{0} chỗ mâu thuẫn", conflicts)}</strong>
            <span className="muted">{t("Xem các bên cạnh nhau và chốt")}</span>
          </span>
          <span className="look">{t("Xem")}</span>
        </button>
      )}
      {runs.map(({ target }) => (
        <button key={target} className="made" onClick={() => onRun(target)}>
          <span className="file">
            <Icon name="runs" />
          </span>
          <span>
            <strong>{target}</strong>
            <span className="muted">{t("Test run đã sẵn sàng")}</span>
          </span>
          <span className="look">{t("Bắt đầu")}</span>
        </button>
      ))}
    </div>
  );
}
