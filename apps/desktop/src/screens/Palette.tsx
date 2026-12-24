import { useEffect, useRef, useState, type ReactNode } from "react";
import { api, sourceFiles, type Found, type Hit, type Overview, type Skill } from "../api";
import { fold } from "../logic";
import { FileIcon, Icon, SkillIcon, type IconName } from "../ui";
import type { Shown } from "./Preview";
import type { Page } from "./Sidebar";

type Props = {
  folder: string | null;
  overview: Overview;
  skills: Skill[];
  onClose: () => void;
  onNew: () => void;
  onPage: (page: Page) => void;
  onChat: (id: string) => void;
  onShow: (shown: Shown) => void;
  onUse: (skill: Skill) => void;
};

type Row = { group: string; key: string; icon: ReactNode; text: string; note?: string | null; act: () => void };

const PAGES: [Page, IconName, string, boolean][] = [
  ["library", "document", "Tài liệu", true],
  ["instructions", "notes", "Quy ước dự án", true],
  ["skills", "skill", "Kỹ năng", false],
  ["market", "market", "Kho tiện ích", false],
  ["projects", "folder", "Đổi dự án", false],
  ["connection", "settings", "Kết nối AI", false],
  ["settings", "settings", "Cài đặt", false],
];
/** Rows of each group. */
const MOST = 6;

/** Finds anything by its name, and conversations also by what was said. */
export function Palette({ folder, overview, skills, onClose, onNew, onPage, onChat, onShow, onUse }: Props) {
  const [text, setText] = useState("");
  const [files, setFiles] = useState<Found[]>([]);
  const [hits, setHits] = useState<Hit[]>([]);
  const [marked, setMarked] = useState(0);
  const dialog = useRef<HTMLDialogElement>(null);
  const input = useRef<HTMLInputElement>(null);
  const wanted = fold(text.trim());

  useEffect(() => {
    const before = document.activeElement;
    dialog.current!.showModal();
    input.current!.focus();
    return () => {
      if (before instanceof HTMLElement) before.focus();
    };
  }, []);
  useEffect(() => {
    if (folder) sourceFiles(folder).then(setFiles, () => undefined);
  }, [folder]);
  useEffect(() => {
    setMarked(0);
    if (!folder || !wanted) return setHits([]);
    let current = true;
    const wait = setTimeout(() => {
      api.searchConversations(folder, wanted).then(
        (hits) => current && setHits(hits),
        () => undefined,
      );
    }, 120);
    return () => {
      current = false;
      clearTimeout(wait);
    };
  }, [folder, wanted]);

  const fits = (name: string) => fold(name).includes(wanted);
  const chats: Hit[] = wanted ? hits : overview.conversations.map(({ id, title }) => ({ id, title, excerpt: null }));
  const groups: Row[][] = [
    folder && fits("Cuộc trò chuyện mới") ? [{ group: "Đi tới", key: "new", icon: <Icon name="chat" />, text: "Cuộc trò chuyện mới", act: onNew }] : [],
    chats.map(({ id, title, excerpt }) => ({ group: "Cuộc trò chuyện", key: id, icon: <Icon name="talk" />, text: title, note: excerpt, act: () => onChat(id) })),
    overview.documents.filter(fits).map((name) => ({
      group: "Tài liệu",
      key: name,
      icon: <FileIcon path={name} />,
      text: name,
      act: () => onShow({ kind: "document", name, version: null }),
    })),
    ...[false, true].map((outside) =>
      (wanted ? files : [])
        .filter(({ path }) => path.startsWith("@") === outside && fits(path))
        .map(({ path }) => ({
          group: outside ? "File tham khảo" : "File của dự án",
          key: path,
          icon: <FileIcon path={path} />,
          text: path,
          act: () => onShow({ kind: "file", path }),
        })),
    ),
    wanted && folder
      ? skills
          .filter((skill) => fits(`${skill.title} ${skill.id}`))
          .map((skill) => ({
            group: "Kỹ năng",
            key: skill.id,
            icon: <SkillIcon id={skill.id} title={skill.title} />,
            text: skill.title,
            note: skill.description,
            act: () => onUse(skill),
          }))
      : [],
    PAGES.filter(([, , name, inside]) => (folder || !inside) && fits(name)).map(([page, icon, text]) => ({
      group: "Trang",
      key: page,
      icon: <Icon name={icon} />,
      text,
      act: () => onPage(page),
    })),
  ];
  const rows = groups.flatMap((group) => group.slice(0, MOST));
  const go = (row: Row | undefined) => {
    if (!row) return;
    onClose();
    row.act();
  };

  return (
    <dialog ref={dialog} className="palette" aria-label="Tìm kiếm" onClose={onClose} onMouseDown={(event) => event.target === event.currentTarget && onClose()}>
      <div>
        <label>
          <Icon name="search" />
          <input
            aria-label="Tìm mọi thứ"
            ref={input}
            placeholder="Tìm cuộc trò chuyện, tài liệu, file, kỹ năng"
            value={text}
            onChange={(event) => setText(event.target.value)}
            onKeyDown={(event) => {
              if (event.nativeEvent.isComposing) return;
              const step = { ArrowDown: 1, ArrowUp: -1 }[event.key];
              if (step && rows.length) {
                event.preventDefault();
                setMarked((marked) => (marked + step + rows.length) % rows.length);
              } else if (event.key === "Enter") {
                event.preventDefault();
                go(rows[marked]);
              }
            }}
          />
        </label>
        <ul role="listbox" aria-label="Kết quả">
          {rows.map((row, index) => (
            <li key={row.group + row.key} role="presentation">
              {row.group !== rows[index - 1]?.group && <h2>{row.group}</h2>}
              <div
                role="option"
                aria-selected={index === marked}
                ref={index === marked ? (item) => void item?.scrollIntoView({ block: "nearest" }) : undefined}
                onMouseMove={() => setMarked(index)}
                onClick={() => go(row)}
              >
                {row.icon}
                <span>
                  <strong>{row.text}</strong>
                  {row.note && <span className="muted">{row.note}</span>}
                </span>
              </div>
            </li>
          ))}
          {rows.length === 0 && <li className="muted">Không tìm thấy.</li>}
        </ul>
      </div>
    </dialog>
  );
}
