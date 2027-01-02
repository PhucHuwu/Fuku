import { accessOf, setAccess } from "./access";
import { language, t } from "./i18n";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { ask, open } from "@tauri-apps/plugin-dialog";
import { useCallback, useEffect, useRef, useState } from "react";
import {
  api,
  type AboutApp,
  type Connection,
  type Access,
  type Message,
  type Verdict,
  type Offered,
  type Overview,
  type Place,
  type Preferences,
  type Progress,
  type Release,
  type Service,
  type Skill,
  type Subject,
} from "./api";
import { accountName, answersInOrder, fileName, isLetter, isSameAccount, keysOf, modelName, withSkill, zoomed } from "./logic";
import type { Next } from "./next";
import { HALF, isDraft, keepUnread, loadLayout, loadPlace, NEW, saveLayout, savePlace, withinStage } from "./place";
import { blanksOf, type Prompt } from "./prompts";
import { findNewer, type Renewal, skip, tell, wasTold, wasUpdated } from "./release";
import { Asks, Chat, EMPTY, type Draft, type Waiting } from "./screens/Chat";
import { ConnectionScreen } from "./screens/Connection";
import { Find, Finding, type Wanted, type Where } from "./screens/Find";
import { Instructions } from "./screens/Instructions";
import { Library } from "./screens/Library";
import { Market } from "./screens/Market";
import { NewDocument, type Basis } from "./screens/NewDocument";
import { Palette } from "./screens/Palette";
import { Preview, type Shown } from "./screens/Preview";
import { Projects } from "./screens/Projects";
import { FillIn } from "./screens/Prompts";
import { News } from "./screens/Release";
import { Sidebar, type Page } from "./screens/Sidebar";
import { SettingsScreen, type Tab } from "./screens/Settings";
import { Skills, type Part } from "./screens/Skills";
import { Conflicts } from "./screens/Conflicts";
import { Runs } from "./screens/Runs";
import { Questions } from "./screens/Questions";
import { Trace, type TracePart } from "./screens/Trace";
import { applySettings, askWhere, callUser, changeSettings, isProfessional, loadSettings, setProfessional, type Act } from "./settings";
import { copy, Icon, Problem, ProjectFolder, useContextMenu } from "./ui";
import { placeOf, unseen } from "./unfinished";

/** More than this is no longer something to look for. */
const LONGEST_SEARCH = 100;
/** How long something short stays there to be read, in milliseconds. */
const MOMENT = 2000;
/** Something newer than this version of Fuku is looked for when the start is over, and then from time to time. */
const [SOON, LATER] = [3000, 60 * 60 * 1000];
/** Pages that have room for a document next to them. */
const BESIDE: Page[] = ["chat", "library", "questions", "conflicts", "runs", "trace"];
const NOTHING: Overview = { conversations: [], documents: [], answering: null };

export function App() {
  /** The AIs of the user. The first one is in use. */
  const [connections, setConnections] = useState<Connection[] | null>(null);
  const [services, setServices] = useState<Service[]>([]);
  const [folder, setFolder] = useState<string | null>(null);
  const [wanted, setPage] = useState<Page>("projects");
  const [tab, setTab] = useState<Tab>("general");
  /** Where the settings were opened from. */
  const [before, setBefore] = useState<Page>("projects");
  /** What is chosen among the skills and prompts. */
  const [part, setPart] = useState<Part>("all");
  /** The test run that is open, in its project. */
  const [run, setRun] = useState<{ folder: string; id: string } | null>(null);
  const [tracePart, setTracePart] = useState<TracePart>("all");
  /** What the shop is to open with. */
  const [offered, setOffered] = useState<Offered | null>(null);
  const clearOffered = useCallback(() => setOffered(null), []);
  const [chat, setChat] = useState<string | null>(null);
  /** What the user is typing, for each conversation. */
  const [drafts, setDrafts] = useState<Record<string, Draft>>({});
  const [shown, setShown] = useState<Shown | null>(null);
  const [overview, setOverview] = useState(NOTHING);
  const [skills, setSkills] = useState<Skill[]>([]);
  /** Counts the changes of documents, so that the preview loads them again. */
  const [change, setChange] = useState(0);
  const [problem, setProblem] = useState("");
  const [{ width, wide }, setLayout] = useState(loadLayout);
  const setWide = (wide: boolean) => setLayout((layout) => ({ ...layout, wide }));
  /** The palette is open, with something to begin with. */
  const [searching, setSearching] = useState<string | null>(null);
  const [finding, setFinding] = useState<Wanted | null>(null);
  /** The preview has taken the place of the conversation. */
  const [expanded, setExpanded] = useState(false);
  /** Counts the messages that were sent from the preview. */
  const [sent, setSent] = useState(0);
  /** The user is ordering a document, perhaps with something that it is based on. */
  const [creating, setCreating] = useState<Basis | null>(null);
  /** The prompt that the user is filling in. */
  const [filling, setFilling] = useState<Prompt | null>(null);
  /** The side that the user has last clicked on. */
  const looked = useRef<Where>("document");
  const [professional, showProfessional] = useState(false);
  const [access, showAccess] = useState<Access>("auto");
  /** Counts what the user has said about proposals. */
  const [decided, setDecided] = useState(0);
  const [preferences, setPreferences] = useState<Preferences | null>(null);
  /** Conversations with an answer that the user has not seen. */
  const [unread, setUnread] = useState<string[]>([]);
  /** What was just done, and how to take it back, or what else there is to do about it. */
  const [undo, setUndo] = useState<{ text: string; label?: string; act: () => Promise<unknown> } | null>(null);
  /** Something to know for a moment. */
  const [brief, setBrief] = useState("");
  const [about, setAbout] = useState<AboutApp | null>(null);
  /** A newer version of Fuku. */
  const [newer, setNewer] = useState<Release | null>(null);
  /** The same, while a message tells the user about it. */
  const [announced, setAnnounced] = useState<Release | null>(null);
  /** The version whose news the user is reading. */
  const [reading, setReading] = useState<Release | null>(null);
  const isReading = useRef(false);
  isReading.current = reading !== null;
  const [renewal, setRenewal] = useState<Renewal>(null);
  const [waiting, showWaiting] = useState<Waiting[]>([]);
  /** The same, for what happens before the next drawing. */
  const queue = useRef<Waiting[]>([]);
  const setWaiting = useCallback((next: Waiting[]) => {
    queue.current = next;
    showWaiting(next);
  }, []);
  /** What the last answer ended with, and the number of the event that said so. */
  const ended = useRef({ badly: false, number: 0 });
  /** Whether the answer was stopped for the sake of the next message. */
  const interrupted = useRef(false);
  /** What was last put into a field. Something else may take its place, unless the user has changed it. */
  const put = useRef("");
  const setDraft = (change: (draft: Draft) => Draft) => {
    const key = chat ?? NEW;
    setDrafts((drafts) => ({ ...drafts, [key]: change(drafts[key] ?? EMPTY) }));
  };

  const acts = useRef<Partial<Record<Act, () => unknown>>>({});
  const attempt = useCallback(async (work: () => Promise<unknown>) => {
    try {
      setProblem("");
      await work();
    } catch (error) {
      setProblem(String(error));
    }
  }, []);
  const [order] = useState(answersInOrder);
  const loadSkills = useCallback(
    () =>
      attempt(async () => {
        const found = await api.skills(folder);
        if (order.open() === (folder ?? "")) setSkills(found);
      }),
    [attempt, folder, order],
  );
  const loadConnections = useCallback(() => attempt(async () => setConnections(await api.connections())), [attempt]);
  /** Loads the lists of the project again. A problem that the user is reading stays, as this happens all the time. */
  const refresh = useCallback(async (): Promise<Overview | null> => {
    const [open, number] = [order.open(), order.ask()];
    if (!open) return null;
    try {
      const found = await api.overview(open);
      if (order.take(open, number)) setOverview(found);
      return found;
    } catch (error) {
      setProblem(String(error));
      return null;
    }
  }, [order]);

  const enter = useCallback(
    (next: string, go = true, conversation?: string) =>
      attempt(async () => {
        await api.openProject(next);
        const number = order.ask();
        const found = await api.overview(next);
        const place = loadPlace(next, found);
        // All at once, as what is shown is kept as the place in this project.
        setFolder(next);
        showProfessional(isProfessional(next));
        showAccess(accessOf(next));
        if (order.take(next, number, true)) setOverview(found);
        setChat(conversation ?? place.chat);
        setShown(place.document === null ? null : { kind: "document", name: place.document, version: null });
        setDrafts(place.drafts);
        setUnread(place.unread);
        setWaiting([]);
        setUndo(null);
        if (go) setPage("chat");
      }),
    [attempt, order, setWaiting],
  );

  /** Sends a message that has waited. When that fails, it waits again. */
  const sendWaiting = useCallback(
    (one: Waiting) =>
      attempt(async () => {
        setWaiting(queue.current.filter((other) => other !== one));
        try {
          await api.send(folder!, one.id, { ...one.message, access: accessOf(folder!) });
        } catch (error) {
          setWaiting([one, ...queue.current]);
          throw error;
        }
      }),
    [attempt, folder, setWaiting],
  );

  const paper = shown?.kind === "document" ? shown.name : null;
  useEffect(() => {
    if (folder) savePlace(folder, { chat, document: paper, drafts, unread }, waiting);
  }, [folder, chat, paper, drafts, unread, waiting]);
  useEffect(() => saveLayout({ width, wide }), [width, wide]);

  /** What was typed before stays, unless there is something else to begin with. */
  const start = (change?: (draft: Draft) => Draft) => {
    setChat(null);
    if (change) setDrafts((drafts) => ({ ...drafts, [NEW]: change(drafts[NEW] ?? EMPTY) }));
    setExpanded(false);
    setPage("chat");
  };

  useEffect(() => {
    applySettings(loadSettings());
    api.preferences().then(
      (preferences) => {
        setPreferences({ ...preferences, language });
        // The AI answers in the language that was chosen here.
        if (preferences.language !== language) api.savePreferences({ ...preferences, language }).catch(console.warn);
      },
      () => undefined,
    );
    // Go on where the user was.
    void attempt(async () => {
      setServices(await api.services());
      const found = await api.connections();
      setConnections(found);
      // The page stays when the first one is there, so that the user sees that it works.
      if (found.length === 0) setPage("connection");
      const [last] = loadSettings().reopen ? await api.recentProjects() : [];
      if (last) await enter(last, found.length > 0);
    });
  }, [attempt, enter]);

  useEffect(() => {
    let current = true;
    let timer: ReturnType<typeof setTimeout> | undefined;
    const look = async (own: string, starting: boolean) => {
      const found = loadSettings().updates ? await findNewer(own, starting) : null;
      if (!current) return;
      if (found) setNewer(found);
      if (found && !wasTold(found)) setAnnounced(found);
      timer = setTimeout(look, LATER, own, false);
    };
    const greet = (app: AboutApp) => {
      if (wasUpdated(app.version)) setUndo({ text: t("Fuku đã lên bản {0}", app.version), label: t("Có gì mới"), act: async () => setReading(app) });
      return look(app.version, true);
    };
    const begin = (app: AboutApp) => {
      if (!current) return;
      setAbout(app);
      timer = setTimeout(greet, SOON, app);
    };
    api.aboutApp().then(begin, console.warn);
    return () => {
      current = false;
      clearTimeout(timer);
    };
  }, []);

  // Each project has its own.
  useEffect(() => void loadSkills(), [loadSkills]);

  /** The conversation on the screen. */
  const seen = useRef<string | null>(null);
  seen.current = wanted === "chat" ? chat : null;
  useEffect(() => setUnread((unread) => (seen.current && unread.includes(seen.current) ? unread.filter((id) => id !== seen.current) : unread)), [wanted, chat]);

  /** Follows what the agent does, in every conversation. */
  const hear = useRef<(progress: Progress) => void>(() => undefined);
  hear.current = ({ folder: where, conversation, number, event }) => {
    const call = () => void callUser({ folder: where, conversation }).catch(console.warn);
    if (event?.kind === "document") unseen.add(placeOf(where, event.name));
    if (where !== folder) {
      if (event) return;
      keepUnread(where, conversation);
      return call();
    }
    if (event?.kind === "document" || event?.kind === "comments") {
      setChange((count) => count + 1);
      if ((conversation === chat || chat === null) && loadSettings().follow) setShown({ kind: "document", name: event.name, version: null });
    }
    if (event?.kind === "entry" && event.entry.kind === "proposal") {
      const { document: name, version } = event.entry;
      setChange((count) => count + 1);
      if ((conversation === chat || chat === null) && loadSettings().follow) setShown({ kind: "document", name, version });
    }
    if (event?.kind === "entry" && event.entry.kind === "tool" && event.entry.action === "learn") void loadSkills();
    if (event?.kind !== "text") void refresh();
    if (event?.kind === "entry") {
      const { kind } = event.entry;
      if (kind === "user" || kind === "error" || kind === "stopped") ended.current.badly = kind !== "user";
    }
    if (event || number <= ended.current.number) return;
    ended.current.number = number;
    if (conversation !== seen.current) setUnread((unread) => [...new Set([...unread, conversation])]);
    // After a problem the user decides what happens with the messages of this conversation.
    const ready = queue.current.filter((one) => one.id !== conversation || !ended.current.badly || interrupted.current);
    interrupted.current = false;
    const next = ready.find((one) => one.id === conversation) ?? ready[0];
    if (next) void sendWaiting(next);
    else call();
  };
  // Once and for all. While Fuku begins to listen again, it would miss something, such as the end of an answer.
  useEffect(() => {
    const stop = api.onProgress((progress) => hear.current(progress));
    return () => void stop.then((stop) => stop());
  }, []);

  /** Leads to the conversation of a notification. */
  const goThere = useRef<(place: Place) => void>(() => undefined);
  useEffect(() => {
    const stop = api.onGo((place) => goThere.current(place));
    return () => void stop.then((stop) => stop());
  }, []);

  /** Stops the agent when Esc is pressed twice. */
  const escape = useRef<() => void>(() => undefined);
  const escaped = useRef(0);

  useEffect(() => {
    const press = (event: KeyboardEvent) => {
      // Whoever changes a document needs some keys for that, such as Ctrl with B.
      const writing = event.target instanceof Element && event.target.closest(".editor");
      if (writing && event.defaultPrevented) return;
      const { keys, zoom } = loadSettings();
      const pressed = keysOf(event);
      const act = (Object.keys(keys) as Act[]).find((act) => keys[act] === pressed);
      const size = act ? null : zoomed(zoom, event);
      if (!act && size === null) {
        // Fields and what lies above the page have their own use for keys. A field may be gone by now, as Esc closes some.
        const field = writing || (event.target instanceof Element ? event.target.closest("input, textarea, select") : null);
        if (event.defaultPrevented || (field && !field.closest(".composer")) || document.querySelector(".veil, dialog[open]")) return;
        if (event.key === "Escape") escape.current();
        // Whatever the user begins to type is meant for the AI.
        else if (!field && isLetter(event)) document.querySelector<HTMLElement>(".composer textarea")?.focus();
        return;
      }
      event.preventDefault();
      if (act) return acts.current[act]?.();
      changeSettings({ zoom: size! });
      setBrief(t("Cỡ chữ {0}%", Math.round(size! * 100)));
    };
    addEventListener("keydown", press);
    return () => removeEventListener("keydown", press);
  }, []);

  // Not before the first percent, as an update may have ended by then.
  useEffect(() => {
    const stop = api.onUpdate(({ done, total }) => setRenewal((now) => (typeof now === "number" && total ? done / total : now)));
    return () => void stop.then((stop) => stop());
  }, []);

  // What the AI has not finished would be lost.
  const answering = useRef(false);
  answering.current = Boolean(overview.answering);
  useEffect(() => {
    const stop = getCurrentWindow().onCloseRequested(async (event) => {
      if (!answering.current) return;
      const sure = await ask(t("AI đang làm dở. Đóng Fuku thì phần đang viết sẽ dừng lại, phần đã lưu vẫn còn."), {
        title: t("Đóng Fuku?"),
        kind: "warning",
        okLabel: t("Đóng"),
        cancelLabel: t("Để AI làm tiếp"),
      });
      if (!sure) event.preventDefault();
    });
    return () => void stop.then((stop) => stop());
  }, []);

  useEffect(() => {
    if (!undo) return;
    const wait = setTimeout(() => setUndo(null), 10_000);
    return () => clearTimeout(wait);
  }, [undo]);

  useEffect(() => {
    if (!brief) return;
    const wait = setTimeout(() => setBrief(""), MOMENT);
    return () => clearTimeout(wait);
  }, [brief]);

  const [openMenu, menu] = useContextMenu(t("Việc với phần đã chọn"), () => {
    const text = getSelection()!.toString();
    const words = text.trim();
    const some = folder && !words.includes("\n") && words.length <= LONGEST_SEARCH;
    return [
      { text: t("Sao chép"), icon: "copy", act: () => void copy(text) },
      ...(some ? [{ text: t("Tìm trong cả dự án"), icon: "search" as const, act: () => setSearching(words) }] : []),
    ];
  });

  if (!connections) return problem ? <Problem>{problem}</Problem> : null;
  // Nothing works without an account.
  const active = connections[0];
  const page = active ? wanted : "connection";

  const choose = () =>
    attempt(async () => {
      const next = await open({ directory: true, title: t("Chọn thư mục dự án") });
      if (next) await enter(next);
    });
  const changeProfessional = (on: boolean) => {
    if (folder) setProfessional(folder, on);
    showProfessional(on);
  };
  const changeAccess = (access: Access) => {
    if (folder) setAccess(folder, access);
    showAccess(access);
  };
  /** The user decides about what the AI proposes for a document, or takes that back. */
  const decide = async (name: string, version: number, verdict: Verdict, text: string | null = null) => {
    try {
      await api.decide(folder!, name, version, verdict, text, chat);
      const again = () => decide(name, version, "waiting");
      if (verdict === "accepted") setUndo({ text: t("Đã đồng ý đề xuất cho {0}", name), act: again });
      else if (verdict === "rejected") setUndo({ text: t("Đã từ chối đề xuất cho {0}", name), act: again });
      else setUndo(null);
    } finally {
      setDecided((count) => count + 1);
      const next = await refresh();
      const there = next?.documents.includes(name);
      if (verdict === "waiting") setShown({ kind: "document", name, version });
      else setShown((shown) => (shown?.kind === "document" && shown.name === name ? (there ? { kind: "document", name, version: null } : null) : shown));
      // Not earlier. What was shown until now may be gone.
      setChange((count) => count + 1);
    }
  };
  /** Leads to the conversation from everywhere. */
  const showChat = () => {
    setExpanded(false);
    setPage("chat");
  };
  const enterChat = (id: string | null) => {
    setChat(id);
    // What was looked for in the last one is not in this one.
    if (id !== chat) setFinding((finding) => (finding?.where === "chat" ? null : finding));
    showChat();
  };
  /** While the AI is busy the message waits. */
  const send = async (message: Message, rewind: number | null = null, approved: number[] = []) => {
    // The agent goes on from here.
    setUndo(null);
    const { answering } = await api.overview(folder!);
    if (answering && chat && rewind === null) {
      const instead = answering === chat && loadSettings().interrupt;
      setWaiting(instead ? [{ id: chat, message }, ...queue.current] : [...queue.current, { id: chat, message }]);
      interrupted.current = instead;
      if (instead) await api.cancel();
      return;
    }
    setChat(await api.send(folder!, chat, { ...message, access, approved }, rewind));
  };
  /** Sends a message about what is shown on the right, and leads to it. */
  const sendAbout = async (message: Partial<Message>) => {
    await send({ ...EMPTY, ...message, document: paper, professional });
    setSent((sent) => sent + 1);
    showChat();
  };
  /** Sends a message in a conversation of its own, and leads to it. */
  const sendAlone = async (text: string, more: Partial<Message> = {}) => {
    enterChat(await api.send(folder!, null, { ...EMPTY, document: null, professional, ...more, text, access }));
    setUndo(null);
  };
  const savePreferences = async (next: Preferences) => {
    let done = false;
    await attempt(async () => {
      await api.savePreferences(next);
      setPreferences(next);
      done = true;
    });
    return done;
  };
  const use = (skill: Skill) => start((draft) => withSkill(draft, skill, skills));
  /** Puts a text into the field of a conversation. It goes below what the user has typed there. */
  const write = (id: string | null, text: string, skill?: string | null) => {
    const key = id ?? NEW;
    const draft = drafts[key] ?? EMPTY;
    const own = draft.text.trim() && !draft.text.startsWith("/") && draft.text !== put.current;
    put.current = own ? `${draft.text.trimEnd()}\n\n${text}` : text;
    setDrafts({ ...drafts, [key]: { ...draft, text: put.current, skill: skill === undefined ? draft.skill : skill } });
    enterChat(id);
  };
  /** Another page begins a new conversation. */
  const writePrompt = (text: string) => write(page === "chat" ? chat : null, text);
  const usePrompt = (prompt: Prompt) => (blanksOf(prompt.text).length > 0 ? setFilling(prompt) : writePrompt(prompt.text));
  const title = page === "chat" ? overview.conversations.find((one) => one.id === chat)?.title : undefined;
  const latest = shown ?? (overview.documents[0] ? { kind: "document" as const, name: overview.documents[0], version: null } : null);
  const show = (shown: Shown) => {
    setShown(shown);
    looked.current = "document";
    if (!BESIDE.includes(page)) setPage("chat");
  };
  const showSubject = ({ id, name, document, place }: Subject) =>
    show(place === null ? { kind: "document", name: document, version: null, about: { id, name } } : { kind: "file", path: document, first: place, last: place });
  /** Loads the documents again, and what is shown of them. */
  const reload = () => {
    setChange((count) => count + 1);
    return refresh();
  };
  /** Offers to take back something that was done with documents. */
  const replaced = (count: number, changed: [string, number][]) => {
    offerUndo(t("Đã thay {0} chỗ trong {1} tài liệu", count, changed.length), async () => {
      for (const [name, version] of changed) await api.restoreDocument(folder!, name, version);
    });
    void reload();
  };
  const fetchUpdate = async (release: Release) => {
    // The sidebar tells how far it is, also when the user had skipped this version.
    setNewer(release);
    setRenewal(0);
    await attempt(async () => {
      await api.fetchUpdate().catch((error) => {
        setRenewal("failed");
        // The news say so themselves.
        if (!isReading.current) throw error;
      });
      setRenewal((now) => (now === "failed" ? now : "ready"));
      if (!isReading.current) setUndo({ text: t("Đã tải xong bản mới của Fuku"), label: t("Mở lại để cập nhật"), act: installUpdate });
    });
  };
  const installUpdate = async () => {
    const question = t("AI đang làm dở. Cập nhật thì phần đang viết sẽ dừng lại, phần đã lưu vẫn còn.");
    const words = { title: t("Cập nhật Fuku?"), kind: "warning", okLabel: t("Cập nhật"), cancelLabel: t("Để AI làm tiếp") } as const;
    if (answering.current && !(await ask(question, words))) return;
    await attempt(async () => {
      await api.installUpdate().catch((error) => {
        setRenewal("failed");
        throw error;
      });
    });
  };
  const showNews = (release: Release) => {
    // Whoever reads about the announced version needs no message any more.
    if (release.version === announced?.version) {
      tell(release);
      setAnnounced(null);
    }
    setReading(release);
  };
  const offerUndo = (text: string, act: () => unknown) => setUndo({ text, act: async () => (await act(), reload()) });
  const preview = folder && shown && BESIDE.includes(page);
  const large = preview && expanded;
  const places: Where[] = [...(preview ? ["document" as const] : []), ...(page === "chat" && chat && !large ? ["chat" as const] : [])];
  const find = (words: string, where: Where = looked.current) => setFinding({ words, where });
  const openSettings = (tab: Tab = "general") => {
    if (page !== "settings") setBefore(page);
    setTab(tab);
    setPage("settings");
  };
  const named = (ids: string[]) => (ids.length > 1 ? t("{0} cuộc trò chuyện", ids.length) : `“${overview.conversations.find((one) => one.id === ids[0])?.title ?? ""}”`);
  const archive = (ids: string[], archived: boolean) =>
    attempt(async () => {
      const text = `${archived ? t("Đã lưu trữ") : t("Đã đưa trở lại")} ${named(ids)}`;
      const change = async (archived: boolean) => {
        for (const id of ids) await api.archiveConversation(folder!, id, archived);
        await refresh();
      };
      await change(archived);
      if (archived && chat && ids.includes(chat)) setChat(null);
      setUndo({ text, act: () => change(!archived) });
    });
  const remove = (ids: string[]) =>
    attempt(async () => {
      const text = t("Đã xóa {0}", named(ids));
      const gone: string[] = [];
      try {
        for (const id of ids) gone.push(await api.deleteConversation(folder!, id));
      } finally {
        setWaiting(queue.current.filter((one) => !ids.includes(one.id)));
        if (chat && ids.includes(chat)) setChat(null);
        await refresh();
      }
      setUndo({ text, act: () => bringBack(gone) });
    });
  /** Shows what was brought back when it is only one thing. */
  const bringBack = async (ids: string[]) => {
    const back = [];
    for (const id of ids) back.push(await api.bringBack(folder!, id));
    await refresh();
    const [kind, name] = back[0]!;
    if (kind === "document") show({ kind, name, version: null });
    else if (kind === "conversation" && ids.length === 1) enterChat(name);
  };
  goThere.current = (place) => (place.folder === folder ? enterChat(place.conversation) : void enter(place.folder, true, place.conversation));
  escape.current = () => {
    if (page !== "chat" || !chat || overview.answering !== chat) return;
    if (Date.now() - escaped.current < MOMENT) return void api.cancel();
    escaped.current = Date.now();
    setBrief(t("Bấm Esc lần nữa để dừng AI"));
  };
  const goTo = (next: Page) => {
    if (next === "settings") return openSettings();
    if (next === "skills") setPart("all");
    if (next === "trace") setTracePart("all");
    setExpanded(false);
    setPage(next);
  };
  acts.current = {
    search: () => setSearching(""),
    find: () => {
      const search = page !== "chat" && !(preview && looked.current === "document") && document.querySelector<HTMLInputElement>('input[type="search"]');
      if (search) return search.select();
      const words = getSelection()?.toString().trim() ?? "";
      if (places.length > 0) find(words.includes("\n") || words.length > LONGEST_SEARCH ? "" : words);
    },
    new: () => folder && start(),
    create: () => folder && setCreating({}),
    sidebar: () => setWide(!wide),
    settings: () => openSettings(),
    preview: () => {
      setExpanded(false);
      if (page === "chat") setShown(shown ? null : latest);
    },
    expand: () => preview && setExpanded(!expanded),
  };
  const notice = problem && <Problem onClose={() => setProblem("")}>{problem}</Problem>;

  return (
    <Finding.Provider value={finding !== null}>
      <ProjectFolder.Provider value={folder ?? ""}>
        <div
          className="shell"
          onContextMenu={(event) => {
            // What was clicked has its own list. The one of the web view would only offer to load the page again.
            if (event.defaultPrevented || (event.target as Element).closest('input, textarea, [contenteditable="true"]')) return;
            if (getSelection()?.toString().trim()) openMenu(event);
            else event.preventDefault();
          }}
        >
          {menu}
          {searching !== null && (
            <Palette
              folder={folder}
              overview={overview}
              skills={skills}
              words={searching}
              onClose={() => setSearching(null)}
              onNew={() => start()}
              onCreate={() => setCreating({})}
              onPage={goTo}
              onChat={(id, words) => {
                enterChat(id);
                if (words) find(words, "chat");
              }}
              onShow={(shown, words) => {
                show(shown);
                if (words) find(words, "document");
              }}
              onUse={use}
              onPrompt={usePrompt}
            />
          )}
          {folder && active && creating && (
            <NewDocument
              folder={folder}
              skills={skills}
              documents={overview.documents}
              professional={professional}
              basis={creating}
              onStart={async (message) => {
                await sendAlone(message.text, message);
                changeProfessional(message.professional);
                setCreating(null);
              }}
              onMarket={() => {
                setCreating(null);
                setPage("market");
              }}
              onClose={() => setCreating(null)}
            />
          )}
          {folder && filling && (
            <FillIn
              prompt={filling}
              folder={folder}
              documents={[...new Set([...(paper ? [paper] : []), ...overview.documents])]}
              onClose={() => setFilling(null)}
              onDone={(text) => {
                setFilling(null);
                writePrompt(text);
              }}
            />
          )}
          {!wide && page !== "settings" && (
            <Sidebar
              onHide={() => setWide(true)}
              project={folder && fileName(folder)}
              page={page}
              chat={chat}
              overview={overview}
              drafted={new Set(Object.keys(drafts).filter((id) => isDraft(drafts[id])))}
              unread={new Set(unread)}
              connection={active ? [accountName(active, services), modelName(active)] : null}
              newer={loadSettings().updates || renewal !== null ? newer : null}
              renewal={renewal}
              onNewer={() => showNews(newer!)}
              onPage={goTo}
              onSearch={() => setSearching("")}
              onNew={() => start()}
              onChat={enterChat}
              onRename={(id, name) => void attempt(() => api.renameConversation(folder!, id, name).then(refresh))}
              onPin={(id, pinned) => void attempt(() => api.pinConversation(folder!, id, pinned).then(refresh))}
              onExport={(id, title) =>
                void attempt(async () => {
                  const file = await askWhere(`${title.replace(/[\\/:*?"<>|.…]+/g, " ").trim()}.docx`, "Word");
                  if (!file) return;
                  await api.exportConversation(folder!, id, file);
                  await api.openFile(file);
                })
              }
              onUnread={(id, on) => setUnread((unread) => [...unread.filter((one) => one !== id), ...(on ? [id] : [])])}
              onArchive={(ids, archived) => void archive(ids, archived)}
              onDelete={(ids) => void remove(ids)}
            />
          )}
          {page === "settings" && (
            <SettingsScreen
              key={String(Boolean(preferences))}
              tab={tab}
              folder={folder}
              preferences={preferences}
              connections={connections}
              services={services}
              about={about}
              onNewer={setNewer}
              onNews={showNews}
              onTab={setTab}
              onSave={savePreferences}
              onConnections={loadConnections}
              onBack={() => setPage(before)}
            >
              {notice}
            </SettingsScreen>
          )}
          {page !== "settings" && (
            <div
              className={large ? "stage covered" : "stage"}
              style={preview ? { gridTemplateColumns: `minmax(360px, ${100 - width}fr) 8px minmax(340px, ${width}fr)` } : undefined}
              onPointerDown={({ target }) => {
                if (!(target instanceof Element)) return;
                if (target.closest(".preview")) looked.current = "document";
                else if (target.closest(".messages, .page")) looked.current = "chat";
              }}
            >
              <main>
                {(wide || page === "chat") && (
                  <div className="bar">
                    {wide && (
                      <button className="icon" aria-label={t("Hiện thanh bên")} title={t("Hiện thanh bên (Ctrl + B)")} onClick={() => setWide(false)}>
                        <Icon name="panel" />
                      </button>
                    )}
                    <strong title={title}>{title}</strong>
                    {page === "chat" && chat && (
                      <>
                        <Asks folder={folder!} id={chat} />
                        <button
                          className="icon"
                          aria-label={t("Tìm trong cuộc trò chuyện")}
                          title={t("Tìm trong cuộc trò chuyện (Ctrl + F)")}
                          onClick={() => find("", "chat")}
                        >
                          <Icon name="search" />
                        </button>
                      </>
                    )}
                    {page === "chat" && !preview && latest && (
                      <button className="quiet" onClick={() => setShown(latest)}>
                        <Icon name="preview" /> {t("Xem tài liệu")}
                      </button>
                    )}
                  </div>
                )}
                {notice}
                {page === "connection" ? (
                  <ConnectionScreen
                    first
                    connections={connections}
                    services={services}
                    onChange={loadConnections}
                    onDone={active ? () => setPage(folder ? "chat" : "projects") : undefined}
                  />
                ) : page === "skills" ? (
                  <Skills
                    part={part}
                    onPart={setPart}
                    skills={skills}
                    canUse={Boolean(folder)}
                    onUse={use}
                    onPrompt={usePrompt}
                    onMarket={() => setPage("market")}
                    onChange={loadSkills}
                  />
                ) : page === "market" ? (
                  <Market key={folder} folder={folder} offered={offered} onOffered={clearOffered} onChange={loadSkills} />
                ) : page === "projects" || !folder ? (
                  <Projects
                    current={folder}
                    onOpen={(next) => void enter(next)}
                    onChoose={choose}
                    onSample={() => attempt(async () => enter(await api.sampleProject()))}
                  />
                ) : page === "instructions" ? (
                  <Instructions key={folder} folder={folder} change={overview.documents} onStart={(text) => write(null, text)} onReplaced={replaced} />
                ) : page === "questions" ? (
                  <Questions
                    key={folder}
                    folder={folder}
                    change={overview.documents}
                    onShow={({ documents, place, text }) => show({ kind: "document", name: documents[0]!, version: null, point: { place, text } })}
                    onSend={sendAlone}
                    onAsk={(text) => write(null, text, null)}
                    onUndo={offerUndo}
                  />
                ) : page === "conflicts" ? (
                  <Conflicts
                    key={folder}
                    folder={folder}
                    change={overview.documents}
                    onShow={show}
                    onSend={sendAlone}
                    onAsk={(text, skill) => write(null, text, skill)}
                    onUndo={offerUndo}
                  />
                ) : page === "runs" ? (
                  <Runs
                    key={folder}
                    folder={folder}
                    change={overview.documents}
                    opened={run?.folder === folder ? run.id : null}
                    onOpen={(id) => setRun(id ? { folder, id } : null)}
                    onShow={(name, text) => {
                      show({ kind: "document", name, version: null, ...(text && { point: { place: "", text } }) });
                      void reload();
                    }}
                    onAsk={(text, skill) => write(null, text, skill)}
                    onUndo={offerUndo}
                  />
                ) : page === "trace" ? (
                  <Trace
                    key={folder}
                    folder={folder}
                    part={tracePart}
                    onPart={setTracePart}
                    change={overview.documents}
                    onShow={showSubject}
                    onAsk={(text, skill) => write(null, text, skill ?? null)}
                  />
                ) : page === "library" ? (
                  <Library
                    folder={folder}
                    documents={overview.documents}
                    shown={shown}
                    onShow={setShown}
                    onChange={reload}
                    onDelete={async (name) => {
                      const id = await api.deleteDocument(folder, name);
                      setUndo({ text: t("Đã xóa “{0}”", name), act: () => bringBack([id]) });
                    }}
                    onForget={() => setUndo(null)}
                    onCreate={setCreating}
                    onChat={enterChat}
                    onRun={(id) => {
                      setRun({ folder, id });
                      setPage("runs");
                    }}
                    onAsk={(text) => write(null, text, null)}
                    onReplaced={replaced}
                    onUndo={offerUndo}
                  />
                ) : (
                  <Chat
                    onConnect={({ title, address }) => {
                      setOffered({ title, address });
                      setPage("market");
                    }}
                    folder={folder}
                    id={chat}
                    draft={drafts[chat ?? NEW] ?? EMPTY}
                    documents={overview.documents}
                    connections={connections}
                    services={services}
                    onConnection={(next) =>
                      void attempt(async () => {
                        // At once, because the next message may be sent before the app has answered.
                        setConnections([next, ...connections.filter((one) => !isSameAccount(one, next))]);
                        await api.switchConnection(next).finally(loadConnections);
                      })
                    }
                    professional={professional}
                    onProfessional={changeProfessional}
                    access={access}
                    onAccess={changeAccess}
                    onDecide={decide}
                    decided={decided}
                    skills={skills}
                    document={paper}
                    answering={overview.answering}
                    onEngine={() => setPage("connection")}
                    onConflicts={() => goTo("conflicts")}
                    onRun={(name) =>
                      void attempt(async () => {
                        const found = (await api.runs(folder)).find((run) => run.name === name);
                        setRun(found ? { folder, id: found.id } : null);
                        goTo("runs");
                      })
                    }
                    onModels={() => openSettings("models")}
                    onUsage={() => openSettings("usage")}
                    onDraft={setDraft}
                    onPrompt={usePrompt}
                    onNext={({ text, skill }: Next) => write(chat, text, skill)}
                    onCreate={() => setCreating({})}
                    onPrompts={() => {
                      setPart("prompts");
                      setPage("skills");
                    }}
                    effort={preferences?.effort ?? null}
                    onEffort={(effort) => void (preferences && savePreferences({ ...preferences, effort }))}
                    waiting={waiting.filter((one) => one.id === chat)}
                    sent={sent}
                    onWaiting={(one, act) => {
                      if (act === "send") return void sendWaiting(one);
                      setWaiting(queue.current.filter((other) => other !== one));
                      const { text, files, quote, skill } = one.message;
                      if (act === "edit") setDraft(() => ({ text, files, quote, skill }));
                    }}
                    onSend={send}
                    onFork={(entry, draft) =>
                      void attempt(async () => {
                        if (entry < 0) return start(draft && (() => draft));
                        const id = await api.forkConversation(folder, chat!, entry);
                        if (draft) setDrafts((drafts) => ({ ...drafts, [id]: draft }));
                        enterChat(id);
                        await refresh();
                      })
                    }
                    onReverted={async () => {
                      const next = await refresh();
                      if (!next) return;
                      // The document on the right may be another one now, or gone.
                      setChange((count) => count + 1);
                      if (shown?.kind === "document") setShown(next.documents.includes(shown.name) ? { ...shown, version: null } : null);
                    }}
                    onKeep={(text) =>
                      void attempt(async () => {
                        const heading = /^#{1,3} +(.+)$/m.exec(text)?.[1];
                        const name = await api.keepAnswer(folder, heading ?? title ?? "", text);
                        setShown({ kind: "document", name, version: null });
                        await refresh();
                      })
                    }
                    onShow={setShown}
                  />
                )}
              </main>
              {preview && (
                <>
                  <Divider width={width} onMove={(width) => setLayout((layout) => ({ ...layout, width }))} />
                  <Preview
                    key={folder}
                    folder={folder}
                    shown={shown}
                    talks={overview.conversations}
                    onTalk={(id, words) => {
                      enterChat(id);
                      find(words.slice(0, LONGEST_SEARCH), "chat");
                    }}
                    change={change}
                    onChange={refresh}
                    onFind={() => find("", "document")}
                    onAsk={(text, professional) => {
                      if (professional !== undefined) changeProfessional(professional);
                      write(chat, text);
                    }}
                    onSend={(text, more) => sendAbout({ text, ...more })}
                    onDecide={decide}
                    onSearch={(words) => setSearching(words.slice(0, LONGEST_SEARCH))}
                    onStale={() => {
                      setExpanded(false);
                      setTracePart("stale");
                      setPage("trace");
                    }}
                    onPage={(page) => {
                      setExpanded(false);
                      if (page === "trace") setTracePart("untested");
                      setPage(page);
                    }}
                    onContradictions={() => write(null, t("Tìm chỗ mâu thuẫn giữa các file và tài liệu của dự án"), "find-contradictions")}
                    onUndo={offerUndo}
                    onPicture={async (picture, quote, text) => {
                      if (text) return sendAbout({ text, quote, files: [picture] });
                      setDraft((draft) => ({ ...draft, quote, files: [...draft.files, picture] }));
                      showChat();
                    }}
                    onShow={(shown) => {
                      setShown(shown);
                      if (!shown) setExpanded(false);
                    }}
                    onQuote={(quote) => {
                      setDraft((draft) => ({ ...draft, quote }));
                      showChat();
                    }}
                    expanded={expanded}
                    onExpand={setExpanded}
                  />
                </>
              )}
            </div>
          )}
          {finding && places.length > 0 && (
            <Find wanted={finding} places={places} onWhere={(where) => setFinding({ words: "", where })} onClose={() => setFinding(null)} />
          )}
          {reading && about && (
            <News
              release={reading}
              own={about.version}
              renewal={renewal}
              onFetch={() => void fetchUpdate(reading)}
              onInstall={() => {
                setReading(null);
                void installUpdate();
              }}
              onGet={() => {
                setReading(null);
                void attempt(() => api.openOwnPage("releases"));
              }}
              onSkip={() => {
                skip(reading);
                setNewer(null);
                setReading(null);
              }}
              onClose={() => setReading(null)}
            />
          )}
          {brief && (
            <div className="toast brief" role="status">
              {brief}
            </div>
          )}
          {announced && loadSettings().updates && !undo && !brief && !reading && active && (
            <div className="toast" role="status">
              <span>{t("Đã có Fuku {0}", announced.version)}</span>
              <button onClick={() => showNews(announced)}>{t("Xem bản {0}", announced.version)}</button>
              <button
                className="icon"
                aria-label={t("Đóng thông báo")}
                onClick={() => {
                  tell(announced);
                  setAnnounced(null);
                }}
              >
                <Icon name="close" />
              </button>
            </div>
          )}
          {undo && (
            <div className="toast" role="status">
              <span>{undo.text}</span>
              <button
                onClick={() => {
                  setUndo(null);
                  void attempt(undo.act);
                }}
              >
                {undo.label ?? t("Hoàn tác")}
              </button>
              <button className="icon" aria-label={t("Đóng thông báo")} onClick={() => setUndo(null)}>
                <Icon name="close" />
              </button>
            </div>
          )}
        </div>
      </ProjectFolder.Provider>
    </Finding.Provider>
  );
}

/** Changes how much room the preview gets, in percent. */
function Divider({ width, onMove }: { width: number; onMove: (width: number) => void }) {
  return (
    <div
      className="divider"
      role="separator"
      aria-orientation="vertical"
      aria-label={t("Chiều rộng khung xem tài liệu")}
      aria-valuenow={Math.round(width)}
      title={t("Kéo để đổi chiều rộng, bấm đúp để chia đôi")}
      tabIndex={0}
      onDoubleClick={() => onMove(HALF)}
      onKeyDown={(event) => {
        const step = { ArrowLeft: 2, ArrowRight: -2 }[event.key];
        if (step) onMove(withinStage(width + step));
      }}
      onPointerDown={(event) => event.currentTarget.setPointerCapture(event.pointerId)}
      onPointerMove={(event) => {
        if (!event.currentTarget.hasPointerCapture(event.pointerId)) return;
        const stage = event.currentTarget.parentElement!.getBoundingClientRect();
        onMove(withinStage(((stage.right - event.clientX) / stage.width) * 100));
      }}
    />
  );
}
