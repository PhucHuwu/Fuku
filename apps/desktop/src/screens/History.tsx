// Every version of a document: when it was written, by whom, and because of which message.
import { t } from "../i18n";
import { useEffect, useState } from "react";
import { api, type Document, type Heading, type Origin, type Version } from "../api";
import { clock, when } from "../logic";
import { Dialog, Icon, Problem } from "../ui";

type Props = {
  folder: string;
  document: Document;
  /** Conversations that can be opened. */
  talks: Heading[];
  onTalk: (id: string, words: string) => void;
  onOpen: (version: number) => void;
  /** Compares a version with the newest one. */
  onCompare: (version: number) => void;
  onRestore: (version: number) => void;
  onClose: () => void;
};

const author = (origin: Origin) => (origin.by === "agent" ? t("AI viết") : origin.by === "user" ? t("Bạn sửa") : t("Bạn đưa về bản {0}", origin.from));

export function History({ folder, document: { name, version: shown, latest, standing }, talks, onTalk, onOpen, onCompare, onRestore, onClose }: Props) {
  const [versions, setVersions] = useState<Version[]>([]);
  const [problem, setProblem] = useState("");
  useEffect(() => {
    api.facts(folder, name).then(
      ({ versions }) => setVersions(versions.toReversed()),
      (error) => setProblem(String(error)),
    );
  }, [folder, name, latest]);
  return (
    <Dialog title={t("Lịch sử phiên bản của {0}", name)} onClose={onClose}>
      {problem && <Problem>{problem}</Problem>}
      <ol className="history" aria-label={t("Các bản")}>
        {versions.map(({ version, changed, origin }) => (
          <li key={version} aria-current={version === shown || undefined}>
            <div>
              <strong>{t("Bản {0}", version)}</strong>
              {version === latest && <span className="tag">{t("mới nhất")}</span>}
              {standing?.stage === "approved" && standing.version === version && <span className="tag approved">{t("đã duyệt")}</span>}
              <span className="muted">{[origin && author(origin), changed > 0 && `${clock(changed)} ${when(changed)}`].filter(Boolean).join(" · ")}</span>
            </div>
            {origin?.by === "agent" &&
              origin.message &&
              (talks.some(({ id }) => id === origin.conversation) ? (
                <button className="quiet cause" title={t("Mở tin nhắn này")} onClick={() => onTalk(origin.conversation, origin.message)}>
                  <Icon name="talk" /> <span>{origin.message}</span>
                </button>
              ) : (
                <span className="muted cause" title={t("Cuộc trò chuyện không còn trong danh sách")}>
                  <Icon name="talk" /> <span>{origin.message}</span>
                </span>
              ))}
            <div className="actions">
              <button onClick={() => onOpen(version)}>{t("Xem")}</button>
              {version !== latest && (
                <>
                  <button title={t("So với bản mới nhất")} onClick={() => onCompare(version)}>
                    {t("So sánh")}
                  </button>
                  <button onClick={() => onRestore(version)}>{t("Dùng lại")}</button>
                </>
              )}
            </div>
          </li>
        ))}
      </ol>
      <p className="muted">{t("Dùng lại một bản sẽ tạo bản mới giống hệt nó. Các bản khác và cuộc trò chuyện giữ nguyên.")}</p>
      <div className="actions">
        <button className="primary" onClick={onClose}>
          {t("Đóng")}
        </button>
      </div>
    </Dialog>
  );
}
