import { t } from "../i18n";
import { useEffect, useState } from "react";
import type { Heading, Overview, Release } from "../api";
import { ago } from "../logic";
import { Brand } from "../brands";
import { PAGES, type MovablePage } from "../look";
import { NEW } from "../place";
import type { Renewal } from "../release";
import { loadSettings } from "../settings";
import { keyed } from "../system";
import { Icon, Logo, Menu, NameInput, Spinner, useContextMenu, type IconName, type Item } from "../ui";

export type Page = "chat" | "library" | "questions" | "conflicts" | "runs" | "trace" | "instructions" | "skills" | "market" | "projects" | "connection" | "settings";

const ICONS: Record<MovablePage, IconName> = {
  library: "document",
  questions: "question",
  conflicts: "conflict",
  runs: "runs",
  trace: "trace",
  instructions: "notes",
  skills: "skill",
  market: "market",
};
/** Pages about a project. */
const WITHIN: MovablePage[] = ["library", "questions", "conflicts", "runs", "trace", "instructions"];

type Props = {
  project: string | null;
  page: Page;
  chat: string | null;
  overview: Overview;
  /** The conversations with something that was typed and not sent. */
  drafted: Set<string>;
  /** The conversations with an answer that the user has not seen. */
  unread: Set<string>;
  /** The account and the model. Nothing before the user has chosen an AI. */
  connection: [string, string | null] | null;
  /** A version of Fuku that the user can get. */
  newer: Release | null;
  /** How far the update to it is. */
  renewal: Renewal;
  onNewer: () => void;
  onPage: (page: Page) => void;
  onSearch: () => void;
  onNew: () => void;
  onChat: (id: string) => void;
  onRename: (id: string, name: string) => void;
  onPin: (id: string, pinned: boolean) => void;
  onExport: (id: string, title: string) => void;
  onUnread: (id: string, unread: boolean) => void;
  onArchive: (ids: string[], archived: boolean) => void;
  onDelete: (ids: string[]) => void;
  onHide: () => void;
};

export function Sidebar(props: Props) {
  const { project, page, chat, overview, drafted, connection, newer, renewal, onNewer, onPage, onSearch, onNew, onArchive, onDelete, onHide } = props;
  /** The conversations with which the user wants to do something at once. */
  const [ticked, setTicked] = useState<string[] | null>(null);
  useEffect(() => setTicked(null), [project]);
  const link = (to: Page, icon: IconName, text: string, note?: string) => (
    <button key={to} className="link" aria-current={page === to ? "page" : undefined} onClick={() => onPage(to)}>
      <Icon name={icon} />
      <span>{text}</span>
      {note && <small>{note}</small>}
    </button>
  );
  const pages = (Object.keys(PAGES) as MovablePage[]).filter((to) => project || !WITHIN.includes(to));
  const { tucked } = loadSettings();
  // The page the user is on is always shown.
  const isInRow = (to: MovablePage) => page === to || !tucked.includes(to);
  const { archived = [], here = [] } = Object.groupBy(overview.conversations, (one) => (one.archived ? "archived" : "here"));
  const groups = Map.groupBy(here, (one) => (one.pinned ? t("Đã ghim") : ago(one.changed)));
  /** Whether the archive is open, which it has to be to show the conversation the user is in. */
  const [unfolded, setUnfolded] = useState(false);
  const within = page === "chat" && archived.some((one) => one.id === chat);
  useEffect(() => {
    if (within) setUnfolded(true);
  }, [within]);
  const tick = (ids: string[], on: boolean) => setTicked((ticked) => [...(ticked ?? []).filter((id) => !ids.includes(id)), ...(on ? ids : [])]);
  const list = (conversations: Heading[]) => conversations.map((one) => <Past key={one.id} {...props} one={one} ticked={ticked} onTick={tick} />);
  const head = (name: string, conversations: Heading[]) => {
    const ids = conversations.map((one) => one.id).filter((id) => id !== overview.answering);
    if (!ticked) return name;
    return (
      <label>
        <input type="checkbox" checked={ids.length > 0 && ids.every((id) => ticked.includes(id))} onChange={(event) => tick(ids, event.target.checked)} /> {name}
      </label>
    );
  };
  const away = ticked !== null && ticked.length > 0 && ticked.every((id) => archived.some((one) => one.id === id));
  const all = (act: (ids: string[]) => void) => {
    setTicked(null);
    act(ticked!);
  };
  return (
    <nav
      className="sidebar"
      aria-label={t("Điều hướng")}
      onKeyDown={(event) => {
        if (event.key !== "Escape" || !ticked) return;
        event.preventDefault();
        setTicked(null);
      }}
    >
      <div className="top">
        <button
          className="project"
          aria-label={t("Dự án")}
          title={t("Đổi dự án")}
          aria-current={page === "projects" ? "page" : undefined}
          onClick={() => onPage("projects")}
        >
          {project ? <span className="badge">{project[0]!.toUpperCase()}</span> : <Logo />}
          <strong>{project ?? t("Chọn dự án")}</strong>
          <Icon name="down" />
        </button>
        <button className="icon" aria-label={t("Ẩn thanh bên")} title={t("Ẩn thanh bên (Ctrl + B)")} onClick={onHide}>
          <Icon name="panel" />
        </button>
      </div>
      {project && (
        <button className="link" title={keyed("Ctrl + N")} onClick={onNew}>
          <Icon name="chat" />
          <span>{t("Cuộc trò chuyện mới")}</span>
          {drafted.has(NEW) && !(page === "chat" && chat === null) && <Unsent />}
        </button>
      )}
      <button className="link" onClick={onSearch}>
        <Icon name="search" />
        <span>{t("Tìm kiếm")}</span>
        <small>{keyed("Ctrl K")}</small>
      </button>
      {pages.filter(isInRow).map((to) => link(to, ICONS[to], PAGES[to], to === "library" ? String(overview.documents.length || "") : undefined))}
      {!pages.every(isInRow) && (
        <Menu
          label={t("Mục khác")}
          className="link"
          items={pages.filter((to) => !isInRow(to)).map((to) => ({ text: PAGES[to], icon: ICONS[to], act: () => onPage(to) }))}
        >
          <Icon name="more" />
          <span>{t("Khác")}</span>
        </Menu>
      )}
      {ticked && (
        <div className="ticked" role="toolbar" aria-label={t("Việc với các cuộc trò chuyện đã chọn")}>
          <span role="status">{ticked.length > 0 ? t("Đã chọn {0}", ticked.length) : t("Chưa chọn")}</span>
          <button
            className="icon"
            aria-label={away ? t("Đưa trở lại") : t("Lưu trữ")}
            title={away ? t("Đưa trở lại") : t("Lưu trữ")}
            disabled={ticked.length === 0}
            onClick={() => all((ids) => onArchive(ids, !away))}
          >
            <Icon name={away ? "unarchive" : "archive"} />
          </button>
          <button className="icon" aria-label={t("Xóa các cuộc đã chọn")} title={t("Xóa")} disabled={ticked.length === 0} onClick={() => all(onDelete)}>
            <Icon name="trash" />
          </button>
          <button className="icon" aria-label={t("Thôi chọn")} title={t("Thôi chọn (Esc)")} onClick={() => setTicked(null)}>
            <Icon name="close" />
          </button>
        </div>
      )}
      <div className="history">
        {[...groups].map(([group, conversations]) => (
          <section key={group}>
            <h2>{head(group, conversations)}</h2>
            {list(conversations)}
          </section>
        ))}
        {archived.length > 0 && (
          <details open={unfolded} onToggle={(event) => setUnfolded(event.currentTarget.open)}>
            <summary>
              {t("Đã lưu trữ")} <small>{archived.length}</small>
              <Icon name="forward" />
            </summary>
            {list(archived)}
          </details>
        )}
      </div>
      {newer && (
        <button className="link newer" onClick={onNewer}>
          <Icon name="download" />
          <span>
            {typeof renewal === "number" ? t("Đang tải Fuku {0}", newer.version) : renewal === "ready" ? t("Mở lại để cập nhật") : t("Có Fuku {0}", newer.version)}
          </span>
          {typeof renewal === "number" && <small>{Math.round(renewal * 100)}%</small>}
        </button>
      )}
      <div className="foot">
        <button className="link account" aria-current={page === "connection" ? "page" : undefined} onClick={() => onPage("connection")}>
          {connection ? <Brand name={connection[0]} /> : <span className="dot" />}
          <span>
            {connection?.[0] ?? t("Chưa kết nối")}
            <small>{connection ? (connection[1] ?? t("Tự chọn model")) : t("Kết nối AI")}</small>
          </span>
        </button>
        <button
          className="icon"
          aria-label={t("Cài đặt")}
          title={t("Cài đặt (Ctrl + ,)")}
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
const Unsent = () => <small className="unsent">{t("Nháp")}</small>;

type PastProps = Props & { one: Heading; ticked: string[] | null; onTick: (ids: string[], on: boolean) => void };

function Past({ one: { id, title, pinned, archived }, ticked, onTick, ...props }: PastProps) {
  const { page, chat, overview, drafted, onChat, onRename, onPin, onExport, onUnread, onArchive, onDelete } = props;
  const [naming, setNaming] = useState(false);
  const busy = id === overview.answering;
  const current = page === "chat" && id === chat;
  const unread = props.unread.has(id);
  const items: Item[] = [
    ...(archived ? [] : [{ text: pinned ? t("Bỏ ghim") : t("Ghim lên đầu"), icon: pinned ? ("unpin" as const) : ("pin" as const), act: () => onPin(id, !pinned) }]),
    { text: t("Đổi tên"), icon: "edit", act: () => setNaming(true) },
    { text: unread ? t("Đánh dấu đã đọc") : t("Đánh dấu chưa đọc"), icon: unread ? "check" : "unread", act: () => onUnread(id, !unread) },
    { text: t("Xuất ra Word"), icon: "export", act: () => onExport(id, title) },
  ];
  if (!busy) {
    items.push(
      { text: t("Chọn nhiều"), icon: "select", act: () => onTick([id], true) },
      { text: archived ? t("Đưa trở lại") : t("Lưu trữ"), icon: archived ? "unarchive" : "archive", act: () => onArchive([id], !archived) },
      // It can be brought back, so nobody has to be asked.
      { text: t("Xóa"), icon: "trash", act: () => onDelete([id]) },
    );
  }
  const label = t("Tùy chọn cho {0}", title);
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
  if (ticked) {
    return (
      <label className="link tick" title={title}>
        <input type="checkbox" checked={ticked.includes(id)} disabled={busy} onChange={(event) => onTick([id], event.target.checked)} />
        <span>{title}</span>
        {busy && <Spinner />}
      </label>
    );
  }
  return (
    <div className="past" onContextMenu={openMenu}>
      {menu}
      <button className="link" aria-current={current ? "page" : undefined} title={title} onClick={() => onChat(id)} onDoubleClick={() => setNaming(true)}>
        <span>{title}</span>
        {drafted.has(id) && !current && <Unsent />}
        {unread && !busy && <span className="dot new" role="img" aria-label={t("Chưa đọc")} title={t("Có câu trả lời bạn chưa đọc")} />}
        {busy && <Spinner />}
      </button>
      <Menu label={label} items={items}>
        <Icon name="more" />
      </Menu>
    </div>
  );
}
