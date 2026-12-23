import { open } from "@tauri-apps/plugin-dialog";
import { useCallback, useEffect, useState } from "react";
import { api, type ConnectionView, type Overview, type Skill } from "./api";
import { fileName } from "./logic";
import { Chat, EMPTY, type Draft } from "./screens/Chat";
import { ConnectionScreen, connectionName } from "./screens/Connection";
import { Library } from "./screens/Library";
import { Preview, type Shown } from "./screens/Preview";
import { Projects } from "./screens/Projects";
import { Sidebar, type Page } from "./screens/Sidebar";
import { Skills } from "./screens/Skills";
import { Icon, Problem } from "./ui";

const NOTHING: Overview = { conversations: [], documents: [], answering: null };

export function App() {
  const [connection, setConnection] = useState<ConnectionView | null>(null);
  const [folder, setFolder] = useState<string | null>(null);
  const [wanted, setPage] = useState<Page>("projects");
  const [chat, setChat] = useState<string | null>(null);
  const [draft, setDraft] = useState<Draft>(EMPTY);
  const [shown, setShown] = useState<Shown | null>(null);
  const [overview, setOverview] = useState(NOTHING);
  const [skills, setSkills] = useState<Skill[]>([]);
  /** Counts the changes of documents, so that the preview loads them again. */
  const [change, setChange] = useState(0);
  const [problem, setProblem] = useState("");
  const [width, setWidth] = useState(50);
  const [wide, setWide] = useState(false);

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
        setOverview(await api.overview(next));
        setChat(null);
        setShown(null);
        setDraft(EMPTY);
        if (go) setPage("chat");
      }),
    [attempt],
  );

  const start = (next: Partial<Draft>) => {
    setChat(null);
    setDraft({ ...EMPTY, ...next });
    setPage("chat");
  };

  useEffect(() => {
    void loadSkills();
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
    const stop = api.onProgress(({ folder: where, conversation, event }) => {
      if (where !== folder) return;
      if (event?.kind === "document") {
        setChange((count) => count + 1);
        if (conversation === chat || chat === null) setShown({ kind: "document", name: event.name, version: null });
      }
      if (event?.kind === "entry" && event.entry.kind === "tool" && event.entry.action === "learn") void loadSkills();
      if (event?.kind !== "text") void refresh();
    });
    return () => void stop.then((stop) => stop());
  }, [folder, chat, refresh, loadSkills]);

  useEffect(() => {
    const press = (event: KeyboardEvent) => {
      if (!(event.ctrlKey || event.metaKey) || event.shiftKey || event.altKey) return;
      const act = { b: () => setWide((wide) => !wide), n: () => folder && start({}) }[event.key.toLowerCase()];
      if (!act) return;
      event.preventDefault();
      act();
    };
    addEventListener("keydown", press);
    return () => removeEventListener("keydown", press);
  }, [folder]);

  if (!connection) return problem ? <Problem>{problem}</Problem> : null;
  // Nothing works without an account.
  const page = connection.connection ? wanted : "connection";
  const engine = connection.connection ? connectionName(connection.connection) : null;

  const choose = () =>
    attempt(async () => {
      const next = await open({ directory: true, title: "Chọn thư mục dự án" });
      if (next) await enter(next);
    });
  const use = (skill: Skill) => start({ skill: skill.id, text: skill.example });
  const title = page === "chat" ? overview.conversations.find((one) => one.id === chat)?.title : undefined;
  const latest = shown ?? (overview.documents[0] ? { kind: "document" as const, name: overview.documents[0], version: null } : null);
  const preview = folder && shown && (page === "chat" || page === "library");

  return (
    <div className="shell">
      {!wide && (
        <Sidebar
          onHide={() => setWide(true)}
          project={folder && fileName(folder)}
          page={page}
          chat={chat}
          overview={overview}
          connection={engine}
          onPage={setPage}
          onNew={() => start({})}
          onChat={(id) => {
            if (id !== chat) setDraft(EMPTY);
            setChat(id);
            setPage("chat");
          }}
          onDelete={(id) =>
            void attempt(async () => {
              await api.deleteConversation(folder!, id);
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
          ) : page === "skills" ? (
            <Skills skills={skills} canUse={Boolean(folder)} onUse={use} onChange={loadSkills} />
          ) : page === "projects" || !folder ? (
            <Projects current={folder} onOpen={(next) => void enter(next)} onChoose={choose} />
          ) : page === "library" ? (
            <Library folder={folder} documents={overview.documents} shown={shown} onShow={setShown} onChange={refresh} />
          ) : (
            <Chat
              folder={folder}
              id={chat}
              draft={draft}
              skills={skills}
              document={shown?.kind === "document" ? shown.name : null}
              answering={overview.answering}
              engine={engine ?? ""}
              onEngine={() => setPage("connection")}
              onDraft={setDraft}
              onStarted={setChat}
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
              change={change}
              onShow={setShown}
              onQuote={(quote) => {
                setDraft((draft) => ({ ...draft, quote }));
                setPage("chat");
              }}
            />
          </>
        )}
      </div>
    </div>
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
