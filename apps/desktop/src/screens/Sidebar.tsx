import type { Overview } from "../api";
import { ago } from "../logic";
import { Delete, Icon, Spinner, type IconName } from "../ui";

export type Page = "chat" | "library" | "skills" | "projects" | "connection";

type Props = {
  project: string | null;
  page: Page;
  chat: string | null;
  overview: Overview;
  /** Nothing before the user has chosen an AI. */
  connection: string | null;
  onPage: (page: Page) => void;
  onNew: () => void;
  onChat: (id: string) => void;
  onDelete: (id: string) => void;
  onHide: () => void;
};

export function Sidebar({ project, page, chat, overview, connection, onPage, onNew, onChat, onDelete, onHide }: Props) {
  const link = (to: Page, icon: IconName, text: string, note?: string) => (
    <button className="link" aria-current={page === to ? "page" : undefined} onClick={() => onPage(to)}>
      <Icon name={icon} />
      <span>{text}</span>
      {note && <small>{note}</small>}
    </button>
  );
  const days = Map.groupBy(overview.conversations, (one) => ago(one.changed));
  return (
    <nav className="sidebar" aria-label="Điều hướng">
      <div className="top">
        <button className="project" aria-label="Dự án" title="Đổi dự án" aria-current={page === "projects" ? "page" : undefined} onClick={() => onPage("projects")}>
          <span className="badge">{(project ?? "Fuku")[0]!.toUpperCase()}</span>
          <strong>{project ?? "Chọn dự án"}</strong>
          <Icon name="down" />
        </button>
        <button className="icon" aria-label="Ẩn thanh bên" title="Ẩn thanh bên (Ctrl + B)" onClick={onHide}>
          <Icon name="panel" />
        </button>
      </div>
      {project && (
        <button className="link" title="Ctrl + N" onClick={onNew}>
          <Icon name="chat" />
          <span>Cuộc trò chuyện mới</span>
        </button>
      )}
      {project && link("library", "document", "Tài liệu", String(overview.documents.length || ""))}
      {link("skills", "skill", "Kỹ năng")}
      <div className="history">
        {[...days].map(([day, conversations]) => (
          <section key={day}>
            <h2>{day}</h2>
            {conversations.map(({ id, title }) => (
              <div key={id} className="past">
                <button className="link" aria-current={page === "chat" && id === chat ? "page" : undefined} title={title} onClick={() => onChat(id)}>
                  <span>{title}</span>
                  {id === overview.answering && <Spinner />}
                </button>
                {id !== overview.answering && <Delete label={`Xóa cuộc trò chuyện ${title}`} onDelete={() => onDelete(id)} />}
              </div>
            ))}
          </section>
        ))}
      </div>
      <button className="link account" aria-current={page === "connection" ? "page" : undefined} onClick={() => onPage("connection")}>
        <span className={connection ? "dot on" : "dot"} />
        <span>
          {connection ?? "Chưa kết nối"}
          <small>Kết nối AI</small>
        </span>
      </button>
    </nav>
  );
}
