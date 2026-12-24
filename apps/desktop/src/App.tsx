import { getCurrentWindow } from "@tauri-apps/api/window";
import { ask, open } from "@tauri-apps/plugin-dialog";
import { useCallback, useEffect, useRef, useState } from "react";
import { api, type Connection, type Message, type Overview, type Preferences, type Service, type Skill, type Offered } from "./api";
import { accountName, fileName, isSameAccount, keysOf, modelName } from "./logic";
import { Chat, EMPTY, type Draft, type Waiting } from "./screens/Chat";
import { ConnectionScreen } from "./screens/Connection";
import { Instructions } from "./screens/Instructions";
import { Library } from "./screens/Library";
import { Market } from "./screens/Market";
import { Palette } from "./screens/Palette";
import { Preview, type Shown } from "./screens/Preview";
import { Projects } from "./screens/Projects";
import { Sidebar, type Page } from "./screens/Sidebar";
import { SettingsScreen, type Tab } from "./screens/Settings";
import { Skills } from "./screens/Skills";
import { applySettings, askWhere, callUser, isProfessional, loadSettings, setProfessional, type Act } from "./settings";
import { copy, Icon, Problem, ProjectFolder, useContextMenu } from "./ui";

/** Stands for a conversation that has no id yet. */
const NEW = "new";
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
  const [width, setWidth] = useState(50);
  const [wide, setWide] = useState(false);
  const [searching, setSearching] = useState(false);
  const [professional, showProfessional] = useState(false);
  const [preferences, setPreferences] = useState<Preferences | null>(null);
  const [deleted, setDeleted] = useState<{ id: string; name: string } | null>(null);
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
  const loadSkills = useCallback(() => attempt(async () => setSkills(await api.skills(folder))), [attempt, folder]);
  const loadConnections = useCallback(() => attempt(async () => setConnections(await api.connections())), [attempt]);
  const refresh = useCallback(() => attempt(async () => folder && setOverview(await api.overview(folder))), [attempt, folder]);

  const enter = useCallback(
    (next: string, go = true) =>
      attempt(async () => {
        await api.openProject(next);
        setFolder(next);
        showProfessional(isProfessional(next));
        setOverview(await api.overview(next));
        setChat(null);
        setShown(null);
        setDrafts({});
        setWaiting([]);
        setDeleted(null);
        if (go) setPage("chat");
      }),
    [attempt, setWaiting],
  );

  /** Sends a message that has waited. When that fails, it waits again. */
  const sendWaiting = useCallback(
    (one: Waiting) =>
      attempt(async () => {
        setWaiting(queue.current.filter((other) => other !== one));
        try {
          await api.send(folder!, one.id, one.message);
        } catch (error) {
          setWaiting([one, ...queue.current]);
          throw error;
        }
      }),
    [attempt, folder, setWaiting],
  );

  /** What was typed before stays, unless there is something else to begin with. */
  const start = (next?: Partial<Draft>) => {
    setChat(null);
    if (next) setDrafts((drafts) => ({ ...drafts, [NEW]: { ...EMPTY, ...next } }));
    setPage("chat");
  };

  useEffect(() => {
    applySettings(loadSettings());
    api.preferences().then(setPreferences, () => undefined);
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

  // Each project has its own.
  useEffect(() => void loadSkills(), [loadSkills]);

  useEffect(() => {
    if (!folder) return;
    const stop = api.onProgress(({ folder: where, conversation, number, event }) => {
      if (where !== folder) return;
      if (event?.kind === "document") {
        setChange((count) => count + 1);
        if ((conversation === chat || chat === null) && loadSettings().follow) setShown({ kind: "document", name: event.name, version: null });
      }
      if (event?.kind === "entry" && event.entry.kind === "tool" && event.entry.action === "learn") void loadSkills();
      if (event?.kind !== "text") void refresh();
      if (event?.kind === "entry") {
        const { kind } = event.entry;
        if (kind === "user" || kind === "error" || kind === "stopped") ended.current.badly = kind !== "user";
      }
      if (event || number <= ended.current.number) return;
      ended.current.number = number;
      // After a problem the user decides what happens with the messages of this conversation.
      const ready = queue.current.filter((one) => one.id !== conversation || !ended.current.badly || interrupted.current);
      interrupted.current = false;
      const next = ready.find((one) => one.id === conversation) ?? ready[0];
      if (next) void sendWaiting(next);
      else callUser();
    });
    return () => void stop.then((stop) => stop());
  }, [folder, chat, refresh, loadSkills, sendWaiting]);

  useEffect(() => {
    const press = (event: KeyboardEvent) => {
      const { keys } = loadSettings();
      const pressed = keysOf(event);
      const act = (Object.keys(keys) as Act[]).find((act) => keys[act] === pressed);
      if (!act) return;
      event.preventDefault();
      acts.current[act]?.();
    };
    addEventListener("keydown", press);
    return () => removeEventListener("keydown", press);
  }, []);

  // What the AI has not finished would be lost.
  const answering = useRef(false);
  answering.current = Boolean(overview.answering);
  useEffect(() => {
    const stop = getCurrentWindow().onCloseRequested(async (event) => {
      if (!answering.current) return;
      const sure = await ask("AI đang làm dở. Đóng Fuku thì phần đang viết sẽ dừng lại, phần đã lưu vẫn còn.", {
        title: "Đóng Fuku?",
        kind: "warning",
        okLabel: "Đóng",
        cancelLabel: "Để AI làm tiếp",
      });
      if (!sure) event.preventDefault();
    });
    return () => void stop.then((stop) => stop());
  }, []);

  useEffect(() => {
    if (!deleted) return;
    const wait = setTimeout(() => setDeleted(null), 10_000);
    return () => clearTimeout(wait);
  }, [deleted]);

  const [openMenu, menu] = useContextMenu("Việc với phần đã chọn", () => [{ text: "Sao chép", icon: "copy", act: () => void copy(getSelection()!.toString()) }]);

  if (!connections) return problem ? <Problem>{problem}</Problem> : null;
  // Nothing works without an account.
  const active = connections[0];
  const page = active ? wanted : "connection";

  const choose = () =>
    attempt(async () => {
      const next = await open({ directory: true, title: "Chọn thư mục dự án" });
      if (next) await enter(next);
    });
  const changeProfessional = (on: boolean) => {
    if (folder) setProfessional(folder, on);
    showProfessional(on);
  };
  const enterChat = (id: string) => {
    setChat(id);
    setPage("chat");
  };
  /** While the AI is busy the message waits. */
  const send = async (message: Message, rewind: number | null = null) => {
    const { answering } = await api.overview(folder!);
    if (answering && chat && rewind === null) {
      const instead = answering === chat && loadSettings().interrupt;
      setWaiting(instead ? [{ id: chat, message }, ...queue.current] : [...queue.current, { id: chat, message }]);
      interrupted.current = instead;
      if (instead) await api.cancel();
      return;
    }
    setChat(await api.send(folder!, chat, message, rewind));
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
  const use = (skill: Skill) => start({ skill: skill.id, text: skill.example });
  const title = page === "chat" ? overview.conversations.find((one) => one.id === chat)?.title : undefined;
  const latest = shown ?? (overview.documents[0] ? { kind: "document" as const, name: overview.documents[0], version: null } : null);
  const show = (shown: Shown) => {
    setShown(shown);
    if (page !== "library") setPage("chat");
  };
  const preview = folder && shown && (page === "chat" || page === "library");
  const openSettings = (tab: Tab = "general") => {
    if (page !== "settings") setBefore(page);
    setTab(tab);
    setPage("settings");
  };
  const goTo = (next: Page) => (next === "settings" ? openSettings() : setPage(next));
  acts.current = {
    search: () => setSearching(true),
    new: () => folder && start(),
    sidebar: () => setWide((wide) => !wide),
    settings: () => openSettings(),
    preview: () => page === "chat" && setShown(shown ? null : latest),
  };
  const notice = problem && <Problem onClose={() => setProblem("")}>{problem}</Problem>;

  return (
    <ProjectFolder.Provider value={folder ?? ""}>
      <div
        className="shell"
        onContextMenu={(event) => {
          // What was clicked has its own list. The one of the web view would only offer to load the page again.
          if (event.defaultPrevented || (event.target as Element).closest("input, textarea")) return;
          if (getSelection()?.toString().trim()) openMenu(event);
          else event.preventDefault();
        }}
      >
        {menu}
        {searching && (
          <Palette
            folder={folder}
            overview={overview}
            skills={skills}
            onClose={() => setSearching(false)}
            onNew={() => start()}
            onPage={goTo}
            onChat={enterChat}
            onShow={show}
            onUse={use}
          />
        )}
        {!wide && page !== "settings" && (
          <Sidebar
            onHide={() => setWide(true)}
            project={folder && fileName(folder)}
            page={page}
            chat={chat}
            overview={overview}
            connection={active ? [accountName(active, services), modelName(active)] : null}
            onPage={goTo}
            onSearch={() => setSearching(true)}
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
            onDelete={(id) =>
              void attempt(async () => {
                const name = overview.conversations.find((one) => one.id === id)?.title ?? "";
                setDeleted({ id: await api.deleteConversation(folder!, id), name });
                setWaiting(queue.current.filter((one) => one.id !== id));
                if (id === chat) setChat(null);
                await refresh();
              })
            }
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
            onTab={setTab}
            onSave={savePreferences}
            onConnections={loadConnections}
            onBack={() => setPage(before)}
          >
            {notice}
          </SettingsScreen>
        )}
        {page !== "settings" && (
          <div className="stage" style={preview ? { gridTemplateColumns: `minmax(360px, ${100 - width}fr) 8px minmax(340px, ${width}fr)` } : undefined}>
            <main>
              {(wide || page === "chat") && (
                <div className="bar">
                  {wide && (
                    <button className="icon" aria-label="Hiện thanh bên" title="Hiện thanh bên (Ctrl + B)" onClick={() => setWide(false)}>
                      <Icon name="panel" />
                    </button>
                  )}
                  <strong title={title}>{title}</strong>
                  {page === "chat" && !preview && latest && (
                    <button className="quiet" onClick={() => setShown(latest)}>
                      <Icon name="preview" /> Xem tài liệu
                    </button>
                  )}
                </div>
              )}
              {notice}
              {page === "connection" ? (
                <ConnectionScreen
                  connections={connections}
                  services={services}
                  onChange={loadConnections}
                  onDone={active ? () => setPage(folder ? "chat" : "projects") : undefined}
                />
              ) : page === "skills" ? (
                <Skills
                  skills={skills}
                  canUse={Boolean(folder)}
                  onUse={use}
                  onStart={(text) => start({ text })}
                  onMarket={() => setPage("market")}
                  onChange={loadSkills}
                />
              ) : page === "market" ? (
                <Market key={folder} folder={folder} offered={offered} onOffered={clearOffered} onChange={loadSkills} />
              ) : page === "projects" || !folder ? (
                <Projects current={folder} onOpen={(next) => void enter(next)} onChoose={choose} />
              ) : page === "instructions" ? (
                <Instructions key={folder} folder={folder} onStart={(text) => start({ text })} />
              ) : page === "library" ? (
                <Library
                  folder={folder}
                  documents={overview.documents}
                  shown={shown}
                  onShow={setShown}
                  onChange={refresh}
                  onDelete={async (name) => setDeleted({ id: await api.deleteDocument(folder, name), name })}
                  onForget={() => setDeleted(null)}
                  onChat={enterChat}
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
                  skills={skills}
                  document={shown?.kind === "document" ? shown.name : null}
                  answering={overview.answering}
                  onEngine={() => setPage("connection")}
                  onModels={() => openSettings("models")}
                  onUsage={() => openSettings("usage")}
                  onDraft={setDraft}
                  effort={preferences?.effort ?? null}
                  onEffort={(effort) => void (preferences && savePreferences({ ...preferences, effort }))}
                  waiting={waiting.filter((one) => one.id === chat)}
                  onWaiting={(one, act) => {
                    if (act === "send") return void sendWaiting(one);
                    setWaiting(queue.current.filter((other) => other !== one));
                    const { text, files, quote, skill } = one.message;
                    if (act === "edit") setDraft(() => ({ text, files, quote, skill }));
                  }}
                  onSend={send}
                  onFork={(entry, draft) =>
                    void attempt(async () => {
                      if (entry < 0) return start(draft);
                      const id = await api.forkConversation(folder, chat!, entry);
                      if (draft) setDrafts((drafts) => ({ ...drafts, [id]: draft }));
                      enterChat(id);
                      await refresh();
                    })
                  }
                  onReverted={() =>
                    void attempt(async () => {
                      const next = await api.overview(folder);
                      setOverview(next);
                      // The document on the right may be another one now, or gone.
                      setChange((count) => count + 1);
                      if (shown?.kind === "document") setShown(next.documents.includes(shown.name) ? { ...shown, version: null } : null);
                    })
                  }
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
                <Divider onMove={setWidth} />
                <Preview
                  key={folder}
                  folder={folder}
                  shown={shown}
                  documents={overview.documents}
                  change={change}
                  onChange={refresh}
                  onAsk={(text, professional) => {
                    if (professional !== undefined) changeProfessional(professional);
                    setDraft((draft) => ({ ...draft, text }));
                    setPage("chat");
                  }}
                  onSend={async (text) => {
                    await send({ ...EMPTY, text, document: shown.kind === "document" ? shown.name : null, professional });
                    setPage("chat");
                  }}
                  onPicture={async (picture, quote, text) => {
                    if (text) await send({ ...EMPTY, text, quote, files: [picture], document: shown.kind === "document" ? shown.name : null, professional });
                    else setDraft((draft) => ({ ...draft, quote, files: [...draft.files, picture] }));
                    setPage("chat");
                  }}
                  onShow={setShown}
                  onQuote={(quote) => {
                    setDraft((draft) => ({ ...draft, quote }));
                    setPage("chat");
                  }}
                />
              </>
            )}
          </div>
        )}
        {deleted && (
          <div className="toast" role="status">
            <span>Đã xóa “{deleted.name}”</span>
            <button
              onClick={() =>
                void attempt(async () => {
                  setDeleted(null);
                  const [kind, name] = await api.bringBack(folder!, deleted.id);
                  await refresh();
                  if (kind === "document") show({ kind, name, version: null });
                  else enterChat(name);
                })
              }
            >
              Hoàn tác
            </button>
            <button className="icon" aria-label="Đóng thông báo" onClick={() => setDeleted(null)}>
              <Icon name="close" />
            </button>
          </div>
        )}
      </div>
    </ProjectFolder.Provider>
  );
}

/** Changes how much room the preview gets, in percent. */
function Divider({ onMove }: { onMove: (width: number) => void }) {
  return (
    <div
      className="divider"
      onPointerDown={(event) => event.currentTarget.setPointerCapture(event.pointerId)}
      onPointerMove={(event) => {
        if (!event.currentTarget.hasPointerCapture(event.pointerId)) return;
        const stage = event.currentTarget.parentElement!.getBoundingClientRect();
        const share = ((stage.right - event.clientX) / stage.width) * 100;
        onMove(Math.min(75, Math.max(25, share)));
      }}
    />
  );
}
