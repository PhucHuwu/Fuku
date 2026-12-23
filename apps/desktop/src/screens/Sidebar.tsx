import type { Overview } from "../api";
import { ago } from "../logic";
import { Delete, Icon, Spinner } from "../ui";

export type Page = "chat" | "library" | "skills" | "projects" | "connection";

type Props = {
  project: string | null;
  page: Page;
  chat: string | null;
  overview: Overview;
  connection: string;
  onPage: (page: Page) => void;
  onNew: () => void;
  onChat: (id: string) => void;
  onDelete: (id: string) => void;
};

export function Sidebar({ project, page, chat, overview, connection, onPage, onNew, onChat, onDelete }: Props) {
  const link = (to: Page, icon: "document" | "skill" | "folder" | "plug", text: string, note?: string) => (
    <button className="link" aria-current={page === to ? "page" : undefined} onClick={() => onPage(to)}>
      <Icon name={icon} />
      <span>{text}</span>
      {note && <small>{note}</small>}
    </button>
  );
  const days = Map.groupBy(overview.conversations, (one) => ago(one.changed));
  return (
    <nav className="sidebar" aria-label="Điều hướng">
      <div className="project" title={project ?? undefined}>
        {project ?? "Fuku"}
      </div>
      {project && (
        <button className="link new" onClick={onNew}>
          <Icon name="plus" />
          <span>Cuộc trò chuyện mới</span>
        </button>
      )}
      {project && link("library", "document", "Tài liệu", String(overview.documents.length || ""))}
      {link("skills", "skill", "Kỹ năng")}
      {link("projects", "folder", "Dự án")}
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
      {link("connection", "plug", "Kết nối AI", connection)}
    </nav>
  );
}
