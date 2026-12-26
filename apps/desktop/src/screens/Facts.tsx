// What a document consists of, and how far it has come.
import { t } from "../i18n";
import { useEffect, useState } from "react";
import { api, type Document, type Facts as Known, type Stage, type Standing } from "../api";
import { amount, clock, day, splitName } from "../logic";
import { Dialog, FileIcon, Problem, type Item } from "../ui";

/** The user decides how far the newest version has come. `open` is the number of points that are still open. */
export function stages({ standing, latest }: Document, open: number, change: (stage: Stage | null) => void): Item[] {
  const now = standing?.stage === "approved" && standing.version !== latest ? undefined : (standing?.stage ?? null);
  const one = (stage: Stage | null, text: string, icon: Item["icon"], note?: string): Item => ({
    group: t("Trạng thái"),
    text,
    icon,
    note,
    chosen: now === stage,
    act: () => change(stage),
  });
  return [
    one(null, t("Bản nháp"), "draft"),
    one("review", t("Chờ duyệt"), "wait"),
    one("approved", t("Đã duyệt"), "approved", now !== "approved" && open > 0 ? t("Còn {0} điểm cần xác nhận", open) : undefined),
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
  const time = (seconds: number) => t("{0} ngày {1}", clock(seconds), day(seconds));
  const stage = ({ stage, version, since }: Standing) =>
    stage === "review" ? t("Chờ duyệt từ {0}", time(since)) : t("Đã duyệt bản {0} lúc {1}{2}", version, time(since), version === latest ? "" : t(", sau đó có sửa"));
  const count = (number: number, what: string) => number > 0 && `${amount(number)} ${what}`;
  const [first, last] = [facts?.versions[0], facts?.versions.at(-1)];
  return (
    <Dialog title={name} onClose={onClose}>
      {problem && <Problem>{problem}</Problem>}
      {facts && (
        <dl className="facts">
          <dt>{t("Nội dung")}</dt>
          <dd>
            {[
              t("{0} từ", amount(facts.words)),
              count(facts.chapters, PARTS[splitName(name)[1]] ?? t("mục")),
              facts.tables > 0 && t("{0} bảng ({1} dòng)", amount(facts.tables), amount(facts.rows)),
              count(facts.diagrams, t("sơ đồ")),
            ]
              .filter(Boolean)
              .join(" · ")}
          </dd>
          <dt>{t("Trạng thái")}</dt>
          <dd>{standing ? stage(standing) : t("Bản nháp")}</dd>
          <dt>{t("Các bản")}</dt>
          <dd>
            {t("{0} bản", facts.versions.length)}
            {first && first.changed > 0 && t(" · viết lúc {0}", time(first.changed))}
            {last && last !== first && last.changed > 0 && t(" · sửa lúc {0}", time(last.changed))}
          </dd>
          <dt>{t("Nguồn")}</dt>
          <dd>
            {facts.sources.length === 0 && t("Chưa dẫn nguồn nào")}
            <ul>
              {facts.sources.map(([path, times]) => (
                <li key={path}>
                  <button className="quiet" title={t("Xem file này")} onClick={() => onShow(path)}>
                    <FileIcon path={path} /> <span>{path}</span> <small>{t("{0} chỗ", times)}</small>
                  </button>
                </li>
              ))}
            </ul>
          </dd>
        </dl>
      )}
      <div className="actions">
        <button className="primary" onClick={onClose}>
          {t("Đóng")}
        </button>
      </div>
    </Dialog>
  );
}
