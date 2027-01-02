import { t } from "../i18n";
import { useEffect, useRef, useState, type ReactNode } from "react";
import { api, sourceFiles, type Found, type Hit, type Mention, type Overview, type Skill } from "../api";
import { fold } from "../logic";
import { loadPrompts, outlined, readyPrompts, type Prompt } from "../prompts";
import { FileIcon, Icon, SkillIcon, type IconName } from "../ui";
import type { Shown } from "./Preview";
import type { Page } from "./Sidebar";

type Props = {
  folder: string | null;
  overview: Overview;
  skills: Skill[];
  /** What to look for first. */
  words: string;
  onClose: () => void;
  onNew: () => void;
  onCreate: () => void;
  onPage: (page: Page) => void;
  /** The words are missing when they are only in the name. */
  onChat: (id: string, words?: string) => void;
  onShow: (shown: Shown, words?: string) => void;
  onUse: (skill: Skill) => void;
  onPrompt: (prompt: Prompt) => void;
};

type Row = {
  group: string;
  key: string;
  icon: ReactNode;
  text: string;
  note?: string | null;
  /** How many places have the words. */
  count?: number;
  act: () => void;
};

const PAGES: [Page, IconName, string, boolean][] = [
  ["library", "document", t("Tài liệu"), true],
  ["questions", "question", "Q&A", true],
  ["conflicts", "conflict", t("Mâu thuẫn"), true],
  ["runs", "runs", "Test run", true],
  ["trace", "trace", "Traceability", true],
  ["instructions", "notes", t("Quy ước dự án"), true],
  ["skills", "skill", t("Skill"), false],
  ["market", "market", "Marketplace", false],
  ["projects", "folder", t("Đổi dự án"), false],
  ["connection", "settings", t("Kết nối AI"), false],
  ["settings", "settings", t("Cài đặt"), false],
];
/** Rows of each group. */
const MOST = 6;

/** What was found with the words. A search begins when the user stops typing and the one before is done, as each may read many files. */
function useFound<T>(words: string, folder: string | null, search: (folder: string, words: string) => Promise<T[]>): T[] {
  const [found, setFound] = useState<T[]>([]);
  const last = useRef(Promise.resolve());
  useEffect(() => {
    if (!folder || !words) return setFound([]);
    let current = true;
    const look = async () => {
      if (!current) return;
      const found = await search(folder, words).catch(() => []);
      if (current) setFound(found);
    };
    const wait = setTimeout(() => (last.current = last.current.then(look)), 120);
    return () => {
      current = false;
      clearTimeout(wait);
    };
  }, [folder, words, search]);
  return found;
}

/** Finds anything by its name, and what is in conversations, documents and files. */
export function Palette({ folder, overview, skills, words: first, onClose, onNew, onCreate, onPage, onChat, onShow, onUse, onPrompt }: Props) {
  const [text, setText] = useState(first);
  const [files, setFiles] = useState<Found[]>([]);
  const [marked, setMarked] = useState(0);
  const dialog = useRef<HTMLDialogElement>(null);
  const input = useRef<HTMLInputElement>(null);
  const words = text.trim();
  const wanted = fold(words);
  const hits = useFound<Hit>(words, folder, api.searchConversations);
  const documents = useFound<Mention>(words, folder, api.searchDocuments);
  const inside = useFound<Mention>(words, folder, api.searchFiles);

  useEffect(() => {
    const before = document.activeElement;
    dialog.current!.showModal();
    input.current!.select();
    return () => {
      if (before instanceof HTMLElement) before.focus();
    };
  }, []);
  useEffect(() => {
    if (folder) sourceFiles(folder).then(setFiles, () => undefined);
  }, [folder]);
  useEffect(() => setMarked(0), [wanted]);

  const fits = (name: string) => fold(name).includes(wanted);
  const chats: Hit[] = wanted ? hits : overview.conversations.filter((one) => !one.archived).map(({ id, title }) => ({ id, title, excerpt: null }));
  const groups: Row[][] = [
    folder && fits(t("Cuộc trò chuyện mới")) ? [{ group: t("Đi tới"), key: "new", icon: <Icon name="chat" />, text: t("Cuộc trò chuyện mới"), act: onNew }] : [],
    folder && fits(t("Tạo tài liệu")) ? [{ group: t("Đi tới"), key: "create", icon: <Icon name="keep" />, text: t("Tạo tài liệu"), act: onCreate }] : [],
    chats.map(({ id, title, excerpt }) => ({
      group: t("Cuộc trò chuyện"),
      key: id,
      icon: <Icon name="talk" />,
      text: title,
      note: excerpt,
      act: () => onChat(id, excerpt ? words : undefined),
    })),
    [...new Set([...overview.documents.filter(fits), ...documents.map(({ name }) => name)])].map((name) => {
      const mention = documents.find((one) => one.name === name);
      return {
        group: t("Tài liệu"),
        key: name,
        icon: <FileIcon path={name} />,
        text: name,
        note: mention?.excerpt,
        count: mention?.count,
        act: () => onShow({ kind: "document", name, version: null }, mention && words),
      };
    }),
    ...[false, true].map((outside) =>
      (wanted ? files : [])
        .filter(({ path }) => path.startsWith("@") === outside && fits(path))
        .map(({ path }) => ({
          group: outside ? t("File tham khảo") : t("File của dự án"),
          key: path,
          icon: <FileIcon path={path} />,
          text: path,
          act: () => onShow({ kind: "file", path }),
        })),
    ),
    inside.map(({ name, first, count, excerpt }) => ({
      group: t("Trong nội dung file"),
      key: name,
      icon: <FileIcon path={name} />,
      text: name,
      note: excerpt,
      count,
      act: () => onShow({ kind: "file", path: name, first }, words),
    })),
    wanted && folder
      ? skills
          .filter((skill) => fits(`${skill.title} ${skill.id}`))
          .map((skill) => ({
            group: t("Skill"),
            key: skill.id,
            icon: <SkillIcon id={skill.id} title={skill.title} />,
            text: skill.title,
            note: skill.summary,
            act: () => onUse(skill),
          }))
      : [],
    wanted && folder
      ? [...loadPrompts(), ...readyPrompts()]
          .filter(({ title }) => fits(title))
          .map((prompt) => ({
            group: t("Prompt"),
            key: prompt.text,
            icon: <Icon name="remember" />,
            text: prompt.title,
            note: outlined(prompt.text),
            act: () => onPrompt(prompt),
          }))
      : [],
    PAGES.filter(([, , name, inside]) => (folder || !inside) && fits(name)).map(([page, icon, text]) => ({
      group: t("Trang"),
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
    <dialog ref={dialog} className="palette" aria-label={t("Tìm kiếm")} onClose={onClose} onMouseDown={(event) => event.target === event.currentTarget && onClose()}>
      <div>
        <label>
          <Icon name="search" />
          <input
            aria-label={t("Tìm mọi thứ")}
            ref={input}
            placeholder={t("Tìm trong cuộc trò chuyện, tài liệu, file, skill, prompt")}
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
        <ul role="listbox" aria-label={t("Kết quả")}>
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
                {row.count !== undefined && <small>{t("{0} chỗ", row.count)}</small>}
              </div>
            </li>
          ))}
          {rows.length === 0 && <li className="muted">{t("Không tìm thấy.")}</li>}
        </ul>
      </div>
    </dialog>
  );
}
