import { useState } from "react";
import type { Heading, Overview } from "../api";
import { ago } from "../logic";
import { Brand } from "../brands";
import { NEW } from "../place";
import { Icon, Menu, NameInput, Spinner, useContextMenu, type IconName, type Item } from "../ui";

export type Page = "chat" | "library" | "instructions" | "skills" | "market" | "projects" | "connection" | "settings";

type Props = {
  project: string | null;
  page: Page;
  chat: string | null;
  overview: Overview;
  /** The conversations with something that was typed and not sent. */
  drafted: Set<string>;
  /** The account and the model. Nothing before the user has chosen an AI. */
  connection: [string, string | null] | null;
  onPage: (page: Page) => void;
  onSearch: () => void;
  onNew: () => void;
  onChat: (id: string) => void;
  onRename: (id: string, name: string) => void;
  onPin: (id: string, pinned: boolean) => void;
  onExport: (id: string, title: string) => void;
  onDelete: (id: string) => void;
  onHide: () => void;
};

export function Sidebar(props: Props) {
  const { project, page, chat, overview, drafted, connection, onPage, onSearch, onNew, onHide } = props;
  const link = (to: Page, icon: IconName, text: string, note?: string) => (
    <button className="link" aria-current={page === to ? "page" : undefined} onClick={() => onPage(to)}>
      <Icon name={icon} />
      <span>{text}</span>
      {note && <small>{note}</small>}
    </button>
  );
  const groups = Map.groupBy(overview.conversations, (one) => (one.pinned ? "Đã ghim" : ago(one.changed)));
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
          {drafted.has(NEW) && !(page === "chat" && chat === null) && <Unsent />}
        </button>
      )}
      <button className="link" onClick={onSearch}>
        <Icon name="search" />
        <span>Tìm kiếm</span>
        <small>Ctrl K</small>
      </button>
      {project && link("library", "document", "Tài liệu", String(overview.documents.length || ""))}
      {project && link("instructions", "notes", "Quy ước dự án")}
      {link("skills", "skill", "Skill")}
      {link("market", "market", "Marketplace")}
      <div className="history">
        {[...groups].map(([group, conversations]) => (
          <section key={group}>
            <h2>{group}</h2>
            {conversations.map((one) => (
              <Past key={one.id} {...props} one={one} />
            ))}
          </section>
        ))}
      </div>
      <div className="foot">
        <button className="link account" aria-current={page === "connection" ? "page" : undefined} onClick={() => onPage("connection")}>
          {connection ? <Brand name={connection[0]} /> : <span className="dot" />}
          <span>
            {connection?.[0] ?? "Chưa kết nối"}
            <small>{connection ? (connection[1] ?? "Tự chọn model") : "Kết nối AI"}</small>
          </span>
        </button>
        <button
          className="icon"
          aria-label="Cài đặt"
          title="Cài đặt (Ctrl + ,)"
          aria-current={page === "settings" ? "page" : undefined}
          onClick={() => onPage("settings")}
        >
          <Icon name="settings" />
        </button>
      </div>
    </nav>
  );
}

/** Something was typed and not sent. */
const Unsent = () => <small className="unsent">Nháp</small>;

function Past({ one: { id, title, pinned }, page, chat, overview, drafted, onChat, onRename, onPin, onExport, onDelete }: Props & { one: Heading }) {
  const [naming, setNaming] = useState(false);
  const busy = id === overview.answering;
  const current = page === "chat" && id === chat;
  const items: Item[] = [
    { text: pinned ? "Bỏ ghim" : "Ghim lên đầu", icon: pinned ? "unpin" : "pin", act: () => onPin(id, !pinned) },
    { text: "Đổi tên", icon: "edit", act: () => setNaming(true) },
    { text: "Xuất ra Word", icon: "export", act: () => onExport(id, title) },
  ];
  // It can be brought back, so nobody has to be asked.
  if (!busy) items.push({ text: "Xóa", icon: "trash", act: () => onDelete(id) });
  const label = `Tùy chọn cho ${title}`;
  const [openMenu, menu] = useContextMenu(label, () => items);
  if (naming) {
    return (
      <NameInput
        value={title}
        onDone={(name) => {
          setNaming(false);
          if (name) onRename(id, name);
        }}
      />
    );
  }
  return (
    <div className="past" onContextMenu={openMenu}>
      {menu}
      <button className="link" aria-current={current ? "page" : undefined} title={title} onClick={() => onChat(id)} onDoubleClick={() => setNaming(true)}>
        <span>{title}</span>
        {drafted.has(id) && !current && <Unsent />}
        {busy && <Spinner />}
      </button>
      <Menu label={label} items={items}>
        <Icon name="more" />
      </Menu>
    </div>
  );
}
