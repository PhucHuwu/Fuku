import { useEffect, useState } from "react";
import { api, type Found } from "../api";
import { splitName } from "../logic";
import { FileIcon, Icon, Menu, NameInput, Problem } from "../ui";
import type { Shown } from "./Preview";
import { moveUnsaved } from "./Review";

const MOST_SHOWN = 300;

type Props = { folder: string; documents: string[]; shown: Shown | null; onShow: (shown: Shown | null) => void; onChange: () => Promise<unknown> };

export function Library({ folder, documents, shown, onShow, onChange }: Props) {
  const [files, setFiles] = useState<Found[] | null>(null);
  const [filter, setFilter] = useState("");
  const [problem, setProblem] = useState("");
  const [naming, setNaming] = useState<string | null>(null);
  useEffect(() => {
    api.files(folder).then(setFiles, (error) => setProblem(String(error)));
  }, [folder]);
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

  return (
    <div className="page">
      <h1>Tài liệu</h1>
      {problem && <Problem onClose={() => setProblem("")}>{problem}</Problem>}
      <section className="group">
        <h2>Đã viết trong Fuku</h2>
        {documents.length === 0 && <p className="muted">Chưa có tài liệu nào. Hãy nhờ AI viết trong cuộc trò chuyện.</p>}
        <ul className="list">
          {documents.map((name) => (
            <li key={name}>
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
                </button>
              )}
              <Menu
                label={`Tùy chọn cho ${name}`}
                items={[
                  { text: "Đổi tên", icon: "edit", act: () => setNaming(name) },
                  { text: "Nhân bản", icon: "duplicate", act: () => void change(name, () => api.duplicateDocument(folder, name).then(() => name)) },
                  { text: "Xóa", icon: "trash", danger: true, act: () => void change(name, () => api.deleteDocument(folder, name).then(() => null)) },
                ]}
              >
                <Icon name="more" />
              </Menu>
            </li>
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
    </div>
  );
}
