import { useEffect, useState } from "react";
import { api } from "../api";
import { fileName } from "../logic";
import { forgetPlace } from "../place";
import { Icon } from "../ui";

export function Projects({ current, onOpen, onChoose }: { current: string | null; onOpen: (folder: string) => void; onChoose: () => void }) {
  const [recent, setRecent] = useState<string[]>([]);
  const load = async () => setRecent(await api.recentProjects().catch(() => []));
  useEffect(() => void load(), []);
  return (
    <div className="page">
      <header>
        <h1>Dự án</h1>
        <p className="lead">Mở thư mục có sẵn tài liệu liên quan và mã nguồn của dự án, rồi trò chuyện với AI để viết SRS, test case và các tài liệu khác.</p>
      </header>
      <div className="actions">
        <button className="primary" onClick={onChoose}>
          <Icon name="open" /> Mở thư mục dự án
        </button>
      </div>
      {recent.length > 0 && (
        <section className="group">
          <h2>Đã mở gần đây</h2>
          <ul className="list">
            {recent.map((folder) => (
              <li key={folder}>
                <button className="open" onClick={() => onOpen(folder)}>
                  <span className="tile">
                    <Icon name="folder" />
                  </span>
                  <span>
                    <strong>{fileName(folder)}</strong>
                    <span className="muted">{folder}</span>
                  </span>
                  {folder === current && <span className="tag">Đang mở</span>}
                </button>
                {folder !== current && (
                  <button
                    className="icon"
                    aria-label={`Bỏ ${fileName(folder)} khỏi danh sách`}
                    title="Bỏ khỏi danh sách. Thư mục vẫn còn nguyên."
                    onClick={() => {
                      forgetPlace(folder);
                      void api.forgetProject(folder).then(load);
                    }}
                  >
                    <Icon name="close" />
                  </button>
                )}
              </li>
            ))}
          </ul>
        </section>
      )}
      <p className="muted">
        Fuku chỉ đọc các file trong thư mục bạn mở và không sửa chúng. Tài liệu viết ra và các cuộc trò chuyện nằm trong thư mục con <code>.fuku</code>.
      </p>
    </div>
  );
}
