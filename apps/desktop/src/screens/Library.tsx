import { useEffect, useState } from "react";
import { api, type Deleted, type Found } from "../api";
import { day, fileName, splitName } from "../logic";
import { askWhere } from "../settings";
import { Delete, FileIcon, Icon, Menu, NameInput, Problem, useContextMenu, type Item } from "../ui";
import type { Shown } from "./Preview";
import { moveUnsaved } from "./Review";

const MOST_SHOWN = 300;

type Props = {
  folder: string;
  documents: string[];
  shown: Shown | null;
  onShow: (shown: Shown | null) => void;
  onChange: () => Promise<unknown>;
  onDelete: (name: string) => Promise<void>;
  /** Something can no longer be brought back. */
  onForget: () => void;
  onChat: (id: string) => void;
};

export function Library({ folder, documents, shown, onShow, onChange, onDelete, onForget, onChat }: Props) {
  const [files, setFiles] = useState<Found[] | null>(null);
  const [filter, setFilter] = useState("");
  const [problem, setProblem] = useState("");
  const [naming, setNaming] = useState<string | null>(null);
  const [outdated, setOutdated] = useState<Record<string, number>>({});
  const [trash, setTrash] = useState<Deleted[]>([]);
  const [exported, setExported] = useState<{ file: string; problems: string[] } | null>(null);
  useEffect(() => {
    api.files(folder).then(setFiles, (error) => setProblem(String(error)));
  }, [folder]);
  // Both follow the documents.
  useEffect(() => {
    api.outdated(folder).then(
      (found) => setOutdated(Object.fromEntries(found)),
      () => undefined,
    );
    api.trash(folder).then(setTrash, () => undefined);
  }, [folder, documents]);
  const wanted = filter.trim().toLowerCase().normalize();
  const found = files?.filter((file) => file.path.toLowerCase().normalize().includes(wanted)) ?? [];

  /** `work` returns the name that the document has afterwards. */
  async function change(name: string, work: () => Promise<string | null>) {
    try {
      setProblem("");
      const next = await work();
      if (next !== name) moveUnsaved(folder, name, next);
      if (shown?.kind === "document" && shown.name === name) onShow(next === null ? null : { kind: "document", name: next, version: null });
      await onChange();
    } catch (error) {
      setProblem(String(error));
    }
  }

  const attempt = async (work: () => Promise<unknown>) => {
    try {
      setProblem("");
      await work();
    } catch (error) {
      setProblem(String(error));
    }
  };
  const exportAll = () =>
    attempt(async () => {
      const file = await askWhere(`Tài liệu ${fileName(folder)}.zip`, "File nén");
      if (file) setExported({ file, problems: await api.exportAll(folder, file) });
    });
  const bringBack = (one: Deleted) =>
    attempt(async () => {
      const [kind, name] = await api.bringBack(folder, one.id);
      await onChange();
      setTrash(await api.trash(folder));
      if (kind === "document") onShow({ kind, name, version: null });
      else onChat(name);
    });
  const forget = (work: Promise<void>) =>
    attempt(async () => {
      await work;
      onForget();
      setTrash(await api.trash(folder));
    });

  return (
    <div className="page">
      <h1>Tài liệu</h1>
      {problem && <Problem onClose={() => setProblem("")}>{problem}</Problem>}
      <section className="group">
        <div className="title">
          <h2>Đã viết trong Fuku</h2>
          {documents.length > 1 && (
            <button className="quiet" onClick={() => void exportAll()}>
              <Icon name="export" /> Xuất tất cả
            </button>
          )}
        </div>
        {exported && (
          <div className={exported.problems.length > 0 ? "notice" : "notice good"}>
            <div>
              Đã lưu {fileName(exported.file)}.{exported.problems.length > 0 && ` Chưa xuất được: ${exported.problems.join(" ")}`}
            </div>
            <button className="quiet" onClick={() => setExported(null)}>
              Đóng
            </button>
          </div>
        )}
        {documents.length === 0 && <p className="muted">Chưa có tài liệu nào. Hãy nhờ AI viết trong cuộc trò chuyện.</p>}
        <ul className="list">
          {documents.map((name) => (
            <Row
              key={name}
              label={`Tùy chọn cho ${name}`}
              items={[
                { text: "Đổi tên", icon: "edit", act: () => setNaming(name) },
                { text: "Nhân bản", icon: "duplicate", act: () => void change(name, () => api.duplicateDocument(folder, name).then(() => name)) },
                { text: "Xóa", icon: "trash", act: () => void change(name, () => onDelete(name).then(() => null)) },
              ]}
            >
              {naming === name ? (
                <NameInput
                  value={splitName(name)[0]}
                  onDone={(next) => {
                    setNaming(null);
                    if (next) void change(name, () => api.renameDocument(folder, name, next + splitName(name)[1]).then(() => next + splitName(name)[1]));
                  }}
                />
              ) : (
                <button className="open" onClick={() => onShow({ kind: "document", name, version: null })}>
                  <FileIcon path={name} /> <strong>{name}</strong>
                  {outdated[name] && (
                    <span className="tag late" title={`${outdated[name]} nguồn đã đổi từ khi viết`}>
                      Nguồn đã đổi
                    </span>
                  )}
                </button>
              )}
            </Row>
          ))}
        </ul>
      </section>
      <section className="group">
        <h2>File của dự án</h2>
        <input type="search" aria-label="Tìm file" placeholder="Tìm theo tên file" value={filter} onChange={(event) => setFilter(event.target.value)} />
        {files && found.length === 0 && <p className="muted">Không có file nào.</p>}
        <ul className="files">
          {found.slice(0, MOST_SHOWN).map(({ path }) => (
            <li key={path}>
              <button className="quiet" onClick={() => onShow({ kind: "file", path })}>
                <FileIcon path={path} /> <span>{path}</span>
              </button>
            </li>
          ))}
        </ul>
        {found.length > MOST_SHOWN && <p className="muted">Còn {found.length - MOST_SHOWN} file nữa. Gõ tên để tìm.</p>}
      </section>
      {trash.length > 0 && (
        <section className="group" aria-label="Thùng rác">
          <div className="title">
            <h2>Thùng rác</h2>
            <span className="muted">Giữ 30 ngày</span>
            <Delete text="Dọn sạch" label="Dọn sạch thùng rác" onDelete={() => void forget(api.emptyTrash(folder))} />
          </div>
          <ul className="list">
            {trash.map((one) => (
              <li key={one.id}>
                <span className="gone">
                  {one.kind === "document" ? <FileIcon path={one.name} /> : <Icon name="talk" />}
                  <span>
                    {one.name}
                    <small className="muted">Xóa {day(one.deleted)}</small>
                  </span>
                </span>
                <button onClick={() => void bringBack(one)}>Khôi phục</button>
                <Delete label={`Xóa hẳn ${one.name}`} onDelete={() => void forget(api.deleteForGood(folder, one.id))} />
              </li>
            ))}
          </ul>
        </section>
      )}
    </div>
  );
}

/** Something in a list whose options open with a button or the right button of the mouse. */
function Row({ label, items, children }: { label: string; items: Item[]; children: React.ReactNode }) {
  const [openMenu, menu] = useContextMenu(label, () => items);
  return (
    <li onContextMenu={openMenu}>
      {menu}
      {children}
      <Menu label={label} items={items}>
        <Icon name="more" />
      </Menu>
    </li>
  );
}
