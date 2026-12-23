import { open, save } from "@tauri-apps/plugin-dialog";
import { useCallback, useEffect, useRef, useState } from "react";
import { api, type ConnectionView, type Message, type Overview, type Preferences, type Skill } from "./api";
import { fileName } from "./logic";
import { Chat, EMPTY, type Draft, type Waiting } from "./screens/Chat";
import { ConnectionScreen, connectionName } from "./screens/Connection";
import { Instructions } from "./screens/Instructions";
import { Library } from "./screens/Library";
import { Palette } from "./screens/Palette";
import { Preview, type Shown } from "./screens/Preview";
import { Projects } from "./screens/Projects";
import { Sidebar, type Page } from "./screens/Sidebar";
import { SettingsScreen } from "./screens/Settings";
import { Skills } from "./screens/Skills";
import { applySettings, callUser, isProfessional, loadSettings, setProfessional } from "./settings";
import { Icon, Problem, ProjectFolder } from "./ui";

/** Stands for a conversation that has no id yet. */
const NEW = "new";
const NOTHING: Overview = { conversations: [], documents: [], answering: null };

export function App() {
  const [connection, setConnection] = useState<ConnectionView | null>(null);
  const [folder, setFolder] = useState<string | null>(null);
  const [wanted, setPage] = useState<Page>("projects");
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
  const setDraft = (change: (draft: Draft) => Draft) => {
    const key = chat ?? NEW;
    setDrafts((drafts) => ({ ...drafts, [key]: change(drafts[key] ?? EMPTY) }));
  };

  const attempt = useCallback(async (work: () => Promise<unknown>) => {
    try {
      setProblem("");
      await work();
    } catch (error) {
      setProblem(String(error));
    }
  }, []);
  const loadSkills = useCallback(() => attempt(async () => setSkills(await api.skills())), [attempt]);
  const loadConnection = useCallback(() => attempt(async () => setConnection(await api.connection())), [attempt]);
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
    void loadSkills();
    api.preferences().then(setPreferences, () => undefined);
    // Go on where the user was.
    void attempt(async () => {
      const found = await api.connection();
      setConnection(found);
      // The page stays when the first connection is saved, because checking it may fail.
      if (!found.connection) setPage("connection");
      const [last] = await api.recentProjects();
      if (last) await enter(last, Boolean(found.connection));
    });
  }, [attempt, enter, loadSkills]);

  useEffect(() => {
    if (!folder) return;
    const stop = api.onProgress(({ folder: where, conversation, number, event }) => {
      if (where !== folder) return;
      if (event?.kind === "document") {
        setChange((count) => count + 1);
        if (conversation === chat || chat === null) setShown({ kind: "document", name: event.name, version: null });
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
      const ready = queue.current.filter((one) => one.id !== conversation || !ended.current.badly);
      const next = ready.find((one) => one.id === conversation) ?? ready[0];
      if (next) void sendWaiting(next);
      else callUser();
    });
    return () => void stop.then((stop) => stop());
  }, [folder, chat, refresh, loadSkills, sendWaiting]);

  useEffect(() => {
    const press = (event: KeyboardEvent) => {
      if (!(event.ctrlKey || event.metaKey) || event.shiftKey || event.altKey) return;
      const act = { b: () => setWide((wide) => !wide), n: () => folder && start(), k: () => setSearching(true), ",": () => setPage("settings") }[event.key.toLowerCase()];
      if (!act) return;
      event.preventDefault();
      act();
    };
    addEventListener("keydown", press);
    return () => removeEventListener("keydown", press);
  }, [folder]);

  useEffect(() => {
    if (!deleted) return;
    const wait = setTimeout(() => setDeleted(null), 10_000);
    return () => clearTimeout(wait);
  }, [deleted]);

  if (!connection) return problem ? <Problem>{problem}</Problem> : null;
  // Nothing works without an account.
  const page = connection.connection ? wanted : "connection";
  const engine = connection.connection ? connectionName(connection.connection) : null;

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
    if (answering && chat && rewind === null) return setWaiting([...queue.current, { id: chat, message }]);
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

  return (
    <ProjectFolder.Provider value={folder ?? ""}>
      <div className="shell">
        {searching && (
          <Palette
            folder={folder}
            overview={overview}
            skills={skills}
            onClose={() => setSearching(false)}
            onNew={() => start()}
            onPage={setPage}
            onChat={enterChat}
            onShow={show}
            onUse={use}
          />
        )}
        {!wide && (
          <Sidebar
            onHide={() => setWide(true)}
            project={folder && fileName(folder)}
            page={page}
            chat={chat}
            overview={overview}
            connection={engine}
            onPage={setPage}
            onSearch={() => setSearching(true)}
            onNew={() => start()}
            onChat={enterChat}
            onRename={(id, name) => void attempt(() => api.renameConversation(folder!, id, name).then(refresh))}
            onPin={(id, pinned) => void attempt(() => api.pinConversation(folder!, id, pinned).then(refresh))}
            onExport={(id, title) =>
              void attempt(async () => {
                const file = await save({ defaultPath: `${title.replace(/[\\/:*?"<>|.…]+/g, " ").trim()}.docx`, filters: [{ name: "Word", extensions: ["docx"] }] });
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
            {problem && <Problem onClose={() => setProblem("")}>{problem}</Problem>}
            {page === "connection" ? (
              <ConnectionScreen view={connection} onChange={loadConnection} onDone={connection.connection ? () => setPage(folder ? "chat" : "projects") : undefined} />
            ) : page === "settings" ? (
              <SettingsScreen key={String(Boolean(preferences))} preferences={preferences} onSave={savePreferences} />
            ) : page === "skills" ? (
              <Skills skills={skills} canUse={Boolean(folder)} onUse={use} onStart={(text) => start({ text })} onChange={loadSkills} />
            ) : page === "projects" || !folder ? (
              <Projects current={folder} onOpen={(next) => void enter(next)} onChoose={choose} />
            ) : page === "instructions" ? (
              <Instructions key={folder} folder={folder} />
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
                folder={folder}
                id={chat}
                draft={drafts[chat ?? NEW] ?? EMPTY}
                documents={overview.documents}
                model={connection.connection?.kind === "claude" ? connection.connection : null}
                onModel={(model) =>
                  void attempt(async () => {
                    await api.saveConnection({ kind: "claude", model }, null);
                    await loadConnection();
                  })
                }
                professional={professional}
                onProfessional={changeProfessional}
                skills={skills}
                document={shown?.kind === "document" ? shown.name : null}
                answering={overview.answering}
                engine={engine ?? ""}
                onEngine={() => setPage("connection")}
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
                onFork={(entry) =>
                  void attempt(async () => {
                    enterChat(await api.forkConversation(folder, chat!, entry));
                    await refresh();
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
                onShow={setShown}
                onQuote={(quote) => {
                  setDraft((draft) => ({ ...draft, quote }));
                  setPage("chat");
                }}
              />
            </>
          )}
        </div>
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
