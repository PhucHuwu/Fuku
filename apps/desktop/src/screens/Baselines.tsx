// Baselines: all documents of a project as they were on one day, and what has changed since. Fuku finds the changes without the AI.
import { useEffect, useMemo, useState } from "react";
import { api, type Baseline, type Shift } from "../api";
import { compare } from "../changes";
import { when } from "../logic";
import { askWhere, loadSettings } from "../settings";
import { Dialog, FileIcon, Icon, Problem } from "../ui";
import { Changes } from "./Review";

type FormProps = {
  folder: string;
  /** Nothing for a new one. */
  baseline: Baseline | null;
  documents: number;
  onDone: () => void;
  onClose: () => void;
};

export function BaselineForm({ folder, baseline, documents, onDone, onClose }: FormProps) {
  const [name, setName] = useState(baseline?.name ?? `Chốt ${new Date().toLocaleDateString("vi-VN")}`);
  const [note, setNote] = useState(baseline?.note ?? "");
  const [problem, setProblem] = useState("");
  const [busy, setBusy] = useState(false);
  const save = async () => {
    setBusy(true);
    try {
      await (baseline ? api.changeBaseline(folder, baseline.id, name, note) : api.makeBaseline(folder, name, note));
      onDone();
    } catch (error) {
      setProblem(String(error));
      setBusy(false);
    }
  };
  return (
    <Dialog title={baseline ? "Sửa baseline" : "Chốt baseline"} onClose={onClose}>
      {!baseline && <p className="muted">Fuku giữ lại {documents} tài liệu đúng như lúc này, kèm bìa và lịch sử của chúng. Bạn vẫn sửa tài liệu bình thường.</p>}
      {problem && <Problem>{problem}</Problem>}
      <form
        className="fields"
        onSubmit={(event) => {
          event.preventDefault();
          void save();
        }}
      >
        <label>
          Tên
          <input value={name} maxLength={80} onChange={(event) => setName(event.target.value)} />
        </label>
        <label>
          Ghi chú
          <textarea
            rows={3}
            maxLength={1000}
            placeholder="Ví dụ: khách hàng xác nhận trong buổi họp ngày…"
            value={note}
            onChange={(event) => setNote(event.target.value)}
          />
        </label>
        <div className="actions">
          <button className="primary" disabled={busy || !name.trim()}>
            {baseline ? "Lưu" : "Chốt"}
          </button>
          <button type="button" onClick={onClose}>
            Hủy
          </button>
        </div>
      </form>
    </Dialog>
  );
}

type ViewProps = {
  folder: string;
  id: string;
  baselines: Baseline[];
  /** Opens a version of a document. */
  onOpen: (name: string, version: number) => void;
  onAsk: (text: string) => void;
  /** A file was written, with what is missing in it. */
  onSaved: (file: string, problems: string[]) => void;
  onClose: () => void;
};

const FATES = { same: "Không đổi", changed: "Đã đổi", new: "Mới", gone: "Không còn" };

export function BaselineView({ folder, id, baselines, onOpen, onAsk, onSaved, onClose }: ViewProps) {
  const baseline = baselines.find((one) => one.id === id)!;
  const others = baselines.filter((one) => one.id !== id);
  const [to, setTo] = useState<string | null>(null);
  const [shifts, setShifts] = useState<Shift[] | null>(null);
  const [chosen, setChosen] = useState<string | null>(null);
  const [problem, setProblem] = useState("");
  useEffect(() => {
    let current = true;
    setShifts(null);
    api.compareBaseline(folder, id, to).then(
      (found) => current && setShifts(found),
      (error) => current && setProblem(String(error)),
    );
    return () => void (current = false);
  }, [folder, id, to]);
  // What has changed comes first.
  const sorted = useMemo(() => [...(shifts ?? [])].sort((a, b) => Number(a.fate === "same") - Number(b.fate === "same")), [shifts]);
  const shown = sorted.find(({ name }) => name === chosen) ?? sorted[0];
  const changed = sorted.filter(({ fate }) => fate !== "same").length;

  const save = async (name: string, kind: string, write: (file: string) => Promise<string[]>) => {
    try {
      const file = await askWhere(name, kind);
      if (file) onSaved(file, await write(file));
    } catch (error) {
      setProblem(String(error));
    }
  };
  const saveChanges = () =>
    save(`Thay đổi từ ${plain(baseline.name)}.xlsx`, "Excel", async (file) => {
      await api.exportChanges(folder, id, to, file);
      return [];
    });
  const saveAll = () => save(`${plain(baseline.name)}.zip`, "File nén", (file) => api.exportBaseline(folder, id, loadSettings().withSources, file));

  return (
    <Dialog title={baseline.name} onClose={onClose}>
      <div className="baseline">
        <header>
          <p className="muted">{[`Chốt ${when(baseline.made)}`, baseline.note].filter(Boolean).join(" · ")}</p>
          <label>
            So với
            <select value={to ?? ""} onChange={(event) => setTo(event.target.value || null)}>
              <option value="">Hiện tại</option>
              {others.map((one) => (
                <option key={one.id} value={one.id}>
                  {one.name}
                </option>
              ))}
            </select>
          </label>
        </header>
        {problem && <Problem onClose={() => setProblem("")}>{problem}</Problem>}
        <div className="shifts">
          <ul aria-label="Tài liệu">
            {sorted.map((shift) => (
              <li key={shift.name}>
                <button aria-pressed={shift === shown} title={shift.name} onClick={() => setChosen(shift.name)}>
                  <FileIcon path={shift.name} />
                  <span>
                    <strong>{shift.name}</strong>
                    <span className="muted">
                      {FATES[shift.fate]}
                      {shift.altered.length > 0 && ` · ${shift.altered.length} chỗ`}
                    </span>
                  </span>
                </button>
              </li>
            ))}
          </ul>
          {shown && <Parts key={shown.name} shift={shown} onOpen={to === null ? onOpen : null} />}
        </div>
      </div>
      <div className="actions">
        <button className="primary" disabled={changed === 0} onClick={() => void saveChanges()}>
          <Icon name="export" /> Xuất bảng thay đổi
        </button>
        <button onClick={() => void saveAll()}>Xuất bộ tài liệu đã chốt</button>
        {to === null && (
          <button
            disabled={changed === 0}
            onClick={() =>
              onAsk(
                `Xem mọi thay đổi của tài liệu từ baseline "${baseline.name}" tới nay, rồi viết "Tóm tắt thay đổi.docx" để gửi khách hàng: đổi gì, ảnh hưởng tới phần nào. Lý do thì chỉ ghi khi dự án có nói.`,
              )
            }
          >
            <Icon name="skill" /> Nhờ AI viết tóm tắt
          </button>
        )}
      </div>
    </Dialog>
  );
}

/** Windows does not allow these signs in the name of a file. */
const plain = (name: string) => name.replace(/[\\/:*?"<>|]/g, "-");

function Parts({ shift, onOpen }: { shift: Shift; onOpen: ((name: string, version: number) => void) | null }) {
  const { name, was, fate, before, now, altered } = shift;
  return (
    <section aria-label={`Thay đổi của ${name}`}>
      <header>
        <p>
          <strong>{FATES[fate]}</strong>
          {was && <span className="muted"> · trước tên là {was}</span>}
          {fate === "changed" && (
            <span className="muted">
              {" "}
              · bản {before} → {now}
            </span>
          )}
        </p>
        {onOpen && fate === "changed" && (
          <button className="quiet" onClick={() => onOpen(name, before!)}>
            Xem bản đã chốt
          </button>
        )}
      </header>
      {altered.length === 0 && (
        <p className="muted">
          {fate === "same"
            ? "Tài liệu vẫn đúng như lúc chốt."
            : fate === "new"
              ? "Tài liệu này được viết sau khi chốt."
              : fate === "gone"
                ? "Tài liệu này đã bị xóa. Bản đã chốt vẫn có trong file nén khi bạn xuất bộ tài liệu."
                : "Chỉ khác ở cách trình bày hoặc phần đầu tài liệu."}
        </p>
      )}
      {altered.map(({ id, name, before, now }, index) => (
        <article key={index}>
          <h3>
            <span className={`tag ${before === null ? "added" : now === null ? "removed" : ""}`}>{before === null ? "Thêm" : now === null ? "Bỏ" : "Sửa"}</span> {id}{" "}
            {name}
          </h3>
          <Difference before={before ?? ""} now={now ?? ""} />
        </article>
      ))}
    </section>
  );
}

function Difference({ before, now }: { before: string; now: string }) {
  const { changes } = useMemo(() => compare(before, now, false), [before, now]);
  return (
    <div className="changes">
      <Changes changes={changes} />
    </div>
  );
}
