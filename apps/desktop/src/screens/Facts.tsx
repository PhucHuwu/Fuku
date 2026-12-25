// What a document consists of, and how far it has come.
import { useEffect, useState } from "react";
import { api, type Document, type Facts as Known, type Stage, type Standing } from "../api";
import { amount, clock, day, splitName } from "../logic";
import { Dialog, FileIcon, Problem, type Item } from "../ui";

/** The user decides how far the newest version has come. `open` is the number of points that are still open. */
export function stages({ standing, latest }: Document, open: number, change: (stage: Stage | null) => void): Item[] {
  const now = standing?.stage === "approved" && standing.version !== latest ? undefined : (standing?.stage ?? null);
  const one = (stage: Stage | null, text: string, icon: Item["icon"], note?: string): Item => ({
    group: "Trạng thái",
    text,
    icon,
    note,
    chosen: now === stage,
    act: () => change(stage),
  });
  return [
    one(null, "Bản nháp", "draft"),
    one("review", "Chờ duyệt", "wait"),
    one("approved", "Đã duyệt", "approved", now !== "approved" && open > 0 ? `Còn ${open} điểm cần xác nhận` : undefined),
  ];
}

/** What the headings of a document start. */
const PARTS: Record<string, string> = { ".xlsx": "sheet", ".pptx": "slide" };

type Props = { folder: string; document: Document; onShow: (path: string) => void; onClose: () => void };

export function Facts({ folder, document: { name, standing, latest }, onShow, onClose }: Props) {
  const [facts, setFacts] = useState<Known | null>(null);
  const [problem, setProblem] = useState("");
  useEffect(() => {
    api.facts(folder, name).then(setFacts, (error) => setProblem(String(error)));
  }, [folder, name]);
  const time = (seconds: number) => `${clock(seconds)} ngày ${day(seconds)}`;
  const stage = ({ stage, version, since }: Standing) =>
    stage === "review" ? `Chờ duyệt từ ${time(since)}` : `Đã duyệt bản ${version} lúc ${time(since)}${version === latest ? "" : ", sau đó có sửa"}`;
  const count = (number: number, what: string) => number > 0 && `${amount(number)} ${what}`;
  const [first, last] = [facts?.versions[0], facts?.versions.at(-1)];
  return (
    <Dialog title={name} onClose={onClose}>
      {problem && <Problem>{problem}</Problem>}
      {facts && (
        <dl className="facts">
          <dt>Nội dung</dt>
          <dd>
            {[
              `${amount(facts.words)} từ`,
              count(facts.chapters, PARTS[splitName(name)[1]] ?? "mục"),
              facts.tables > 0 && `${amount(facts.tables)} bảng (${amount(facts.rows)} dòng)`,
              count(facts.diagrams, "sơ đồ"),
            ]
              .filter(Boolean)
              .join(" · ")}
          </dd>
          <dt>Trạng thái</dt>
          <dd>{standing ? stage(standing) : "Bản nháp"}</dd>
          <dt>Các bản</dt>
          <dd>
            {facts.versions.length} bản
            {first && first.changed > 0 && ` · viết lúc ${time(first.changed)}`}
            {last && last !== first && last.changed > 0 && ` · sửa lúc ${time(last.changed)}`}
          </dd>
          <dt>Nguồn</dt>
          <dd>
            {facts.sources.length === 0 && "Chưa dẫn nguồn nào"}
            <ul>
              {facts.sources.map(([path, times]) => (
                <li key={path}>
                  <button className="quiet" title="Xem file này" onClick={() => onShow(path)}>
                    <FileIcon path={path} /> <span>{path}</span> <small>{times} chỗ</small>
                  </button>
                </li>
              ))}
            </ul>
          </dd>
        </dl>
      )}
      <div className="actions">
        <button className="primary" onClick={onClose}>
          Đóng
        </button>
      </div>
    </Dialog>
  );
}
