// A Word file for people who review a document: they see the comments and what has changed, and answer in Word itself.
import { t } from "../i18n";
import { useEffect, useState } from "react";
import { api, type Document, type Version } from "../api";
import { clock, when } from "../logic";
import { Dialog, Icon, Problem } from "../ui";

export type Review = {
  /** The version that the readers know. Changes are marked from there on. */
  since: number | null;
  comments: boolean;
};

/** What the readers have probably seen: the version that was approved, or the one before. */
const known = ({ standing, latest }: Document) => (standing?.stage === "approved" && standing.version < latest ? standing.version : Math.max(1, latest - 1));

type Props = {
  folder: string;
  document: Document;
  /** How many comments are beside the document. */
  comments: number;
  onExport: (review: Review) => void;
  onClose: () => void;
};

export function ForReview({ folder, document, comments, onExport, onClose }: Props) {
  const { name, latest, standing } = document;
  const [withComments, setWithComments] = useState(comments > 0);
  const [marked, setMarked] = useState(latest > 1);
  const [since, setSince] = useState(() => known(document));
  const [versions, setVersions] = useState<Version[]>([]);
  const [signature, setSignature] = useState<string | null>(null);
  const [problem, setProblem] = useState("");
  useEffect(() => {
    api.facts(folder, name).then(
      ({ versions }) => setVersions(versions),
      (error) => setProblem(String(error)),
    );
    api.preferences().then(
      ({ about }) => setSignature(about.name.trim()),
      () => undefined,
    );
  }, [folder, name]);
  const told = (version: number) => {
    const changed = versions.find((one) => one.version === version)?.changed ?? 0;
    const approved = standing?.stage === "approved" && standing.version === version;
    return [t("Bản {0}", version), changed > 0 && `${clock(changed)} ${when(changed)}`, approved && t("đã duyệt")].filter(Boolean).join(" · ");
  };
  return (
    <Dialog title={t("Xuất {0} để review", name)} onClose={onClose}>
      <p>{t("Người nhận trả lời comment, nhận hay bỏ từng chỗ sửa ngay trong Word. Chỗ họ sửa thêm cũng được đánh dấu.")}</p>
      <ul className="parts">
        <li>
          <label className="part">
            <input type="checkbox" checked={withComments} disabled={comments === 0} onChange={(event) => setWithComments(event.target.checked)} />
            <span>
              <strong>Comment</strong>
              <small className="muted">{comments > 0 ? t("{0} nhận xét đang nằm cạnh tài liệu", comments) : t("Tài liệu chưa có nhận xét nào")}</small>
            </span>
          </label>
        </li>
        <li>
          <label className="part">
            <input type="checkbox" checked={marked} disabled={latest < 2} onChange={(event) => setMarked(event.target.checked)} />
            <span>
              <strong>Tracked changes</strong>
              <small className="muted">{latest > 1 ? t("Chữ thêm, bỏ và sửa so với bản người nhận đã xem") : t("Tài liệu mới có một bản")}</small>
            </span>
          </label>
          {marked && (
            <select aria-label={t("Bản người nhận đã xem")} value={since} onChange={(event) => setSince(Number(event.target.value))}>
              {Array.from({ length: latest - 1 }, (_, index) => latest - 1 - index).map((version) => (
                <option key={version} value={version}>
                  {told(version)}
                </option>
              ))}
            </select>
          )}
        </li>
      </ul>
      {signature !== null && (
        <small className="muted">
          {signature
            ? t("Trong Word, nhận xét và chỗ sửa của bạn đứng tên {0}.", signature)
            : t("Word sẽ ghi tên Fuku. Muốn đứng tên bạn, hãy điền tên trong Cài đặt, mục Về bạn.")}
        </small>
      )}
      {problem && <Problem>{problem}</Problem>}
      <div className="actions">
        <button className="primary" disabled={!withComments && !marked} onClick={() => onExport({ since: marked ? since : null, comments: withComments })}>
          <Icon name="export" /> {t("Xuất Word")}
        </button>
        <button className="quiet" onClick={onClose}>
          {t("Hủy")}
        </button>
      </div>
    </Dialog>
  );
}
