import { ask } from "@tauri-apps/plugin-dialog";
import { useEffect, useState } from "react";
import { api, type Outline, type Planned } from "../api";
import { readable, status } from "../logic";
import { useSaveOnLeave } from "../ui";
import type { StepProps } from "./Project";

export function OutlineStep({ view, busy, reload, start, go, attempt }: StepProps) {
  const { project } = view;
  const [outline, setOutline] = useState<Outline>(project.outline ?? { groups: [] });
  // Changes by the agent replace the list; the user cannot edit while it works.
  const saved = JSON.stringify(project.outline);
  useEffect(() => setOutline(JSON.parse(saved) ?? { groups: [] }), [saved]);
  const changed = JSON.stringify(outline) !== saved;
  const count = outline.groups.reduce((sum, group) => sum + group.items.length, 0);
  const missing = view.sections.some((section) => status(project, section.id) === "missing");

  const change = (edit: (next: Outline) => void) => {
    const next = structuredClone(outline);
    edit(next);
    setOutline(next);
  };
  const editItem = (group: number, item: number, part: Partial<Planned>) => change((next) => Object.assign(next.groups[group]!.items[item]!, part));

  async function remove(group: number, item: number) {
    const planned = outline.groups[group]!.items[item]!;
    if (project.sections[planned.id]) {
      const sure = await ask(`Bỏ "${planned.title}"? Nội dung đã viết của mục này sẽ mất khi bạn lưu.`, { title: "Bỏ chức năng", kind: "warning", okLabel: "Bỏ", cancelLabel: "Giữ lại" });
      if (!sure) return;
    }
    change((next) => next.groups[group]!.items.splice(item, 1));
  }

  /** Moves an item up or down, into the neighbouring group at the ends. */
  function move(group: number, item: number, by: -1 | 1) {
    change((next) => {
      const from = next.groups[group]!.items;
      const [moved] = from.splice(item, 1);
      const to = item + by;
      if (to >= 0 && to <= from.length) from.splice(to, 0, moved!);
      else if (by < 0) next.groups[group - 1]!.items.push(moved!);
      else next.groups[group + 1]!.items.unshift(moved!);
    });
  }

  const save = () =>
    attempt(async () => {
      if (changed) await api.saveOutline(project.id, outline);
      await reload();
    });

  useSaveOnLeave(async () => changed && !busy && (await save()));

  async function redo() {
    const sure = await ask("AI đọc lại tài liệu và câu trả lời rồi lập lại danh sách. Mục nào không còn trong danh sách mới thì nội dung đã viết cũng mất.", { title: "Lập lại danh sách", okLabel: "Lập lại", cancelLabel: "Hủy" });
    if (sure && (await save())) await start({ step: "outline" });
  }

  return (
    <>
      <h2>Danh sách chức năng</h2>
      <p className="muted">Mỗi dòng sẽ thành một use case trong tài liệu. Hãy sửa tên, thêm hoặc bỏ trước khi AI viết chi tiết.</p>
      <fieldset disabled={busy} className="outline">
        {outline.groups.map((group, g) => (
          <section key={g} className="card">
            <input className="title" aria-label="Tên nhóm" value={group.title} onChange={(event) => change((next) => (next.groups[g]!.title = event.target.value))} />
            {group.items.map((item, i) => (
              <div key={item.id || `new-${i}`} className="planned">
                <span className="tag">{item.id || "Mới"}</span>
                <div>
                  <input aria-label="Tên chức năng" placeholder="Tên chức năng, bắt đầu bằng động từ" value={item.title} onChange={(event) => editItem(g, i, { title: event.target.value })} />
                  <input aria-label="Tóm tắt" className="small" placeholder="Ai làm gì, để làm gì" value={item.summary} onChange={(event) => editItem(g, i, { summary: event.target.value })} />
                  <span className={item.sources.length > 0 ? "muted" : "unsure"}>{item.sources.length > 0 ? `Nguồn: ${item.sources.map(readable).join(", ")}` : "Chưa có trong tài liệu nguồn"}</span>
                </div>
                <div className="tools">
                  <button className="quiet" aria-label="Chuyển lên" disabled={g === 0 && i === 0} onClick={() => move(g, i, -1)}>
                    ↑
                  </button>
                  <button className="quiet" aria-label="Chuyển xuống" disabled={g === outline.groups.length - 1 && i === group.items.length - 1} onClick={() => move(g, i, 1)}>
                    ↓
                  </button>
                  <button className="quiet" onClick={() => void attempt(() => remove(g, i))}>
                    Bỏ
                  </button>
                </div>
              </div>
            ))}
            <button className="quiet" onClick={() => change((next) => next.groups[g]!.items.push({ id: "", title: "", summary: "", sources: [] }))}>
              + Thêm chức năng
            </button>
          </section>
        ))}
        <button className="quiet" onClick={() => change((next) => next.groups.push({ title: "", items: [{ id: "", title: "", summary: "", sources: [] }] }))}>
          + Thêm nhóm
        </button>
      </fieldset>
      <div className="actions">
        {missing || changed ? (
          <button
            className="primary"
            disabled={busy || count === 0}
            onClick={async () => {
              if (!(await save())) return;
              go("content");
              await start({ step: "write" });
            }}
          >
            Duyệt và viết nội dung
          </button>
        ) : (
          <button className="primary" onClick={() => go("content")}>
            Xem nội dung
          </button>
        )}
        {changed && (
          <button disabled={busy} onClick={() => void save()}>
            Chỉ lưu
          </button>
        )}
        <button disabled={busy} onClick={() => void attempt(redo)}>
          Lập lại bằng AI
        </button>
        <span className="muted">{count} chức năng</span>
      </div>
    </>
  );
}
