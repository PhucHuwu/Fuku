// Every version of a document: when it was written, by whom, and because of which message.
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

const author = (origin: Origin) => (origin.by === "agent" ? "AI viết" : origin.by === "user" ? "Bạn sửa" : `Bạn đưa về bản ${origin.from}`);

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
    <Dialog title={`Lịch sử phiên bản của ${name}`} onClose={onClose}>
      {problem && <Problem>{problem}</Problem>}
      <ol className="history" aria-label="Các bản">
        {versions.map(({ version, changed, origin }) => (
          <li key={version} aria-current={version === shown || undefined}>
            <div>
              <strong>Bản {version}</strong>
              {version === latest && <span className="tag">mới nhất</span>}
              {standing?.stage === "approved" && standing.version === version && <span className="tag approved">đã duyệt</span>}
              <span className="muted">{[origin && author(origin), changed > 0 && `${clock(changed)} ${when(changed)}`].filter(Boolean).join(" · ")}</span>
            </div>
            {origin?.by === "agent" &&
              origin.message &&
              (talks.some(({ id }) => id === origin.conversation) ? (
                <button className="quiet cause" title="Mở tin nhắn này" onClick={() => onTalk(origin.conversation, origin.message)}>
                  <Icon name="talk" /> <span>{origin.message}</span>
                </button>
              ) : (
                <span className="muted cause" title="Cuộc trò chuyện không còn trong danh sách">
                  <Icon name="talk" /> <span>{origin.message}</span>
                </span>
              ))}
            <div className="actions">
              <button onClick={() => onOpen(version)}>Xem</button>
              {version !== latest && (
                <>
                  <button title="So với bản mới nhất" onClick={() => onCompare(version)}>
                    So sánh
                  </button>
                  <button onClick={() => onRestore(version)}>Dùng lại</button>
                </>
              )}
            </div>
          </li>
        ))}
      </ol>
      <p className="muted">Dùng lại một bản sẽ tạo bản mới giống hệt nó. Các bản khác và cuộc trò chuyện giữ nguyên.</p>
      <div className="actions">
        <button className="primary" onClick={onClose}>
          Đóng
        </button>
      </div>
    </Dialog>
  );
}
