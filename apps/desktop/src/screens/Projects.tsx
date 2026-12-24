import { getCurrentWebview } from "@tauri-apps/api/webview";
import { useEffect, useRef, useState } from "react";
import { api } from "../api";
import { fileName } from "../logic";
import { forgetPlace } from "../place";
import { Icon } from "../ui";

type Props = {
  current: string | null;
  onOpen: (folder: string) => void;
  onChoose: () => void;
  /** The user has nothing at hand to try Fuku with. */
  onSample: () => void;
};

export function Projects({ current, onOpen, onChoose, onSample }: Props) {
  const [recent, setRecent] = useState<string[] | null>(null);
  /** Whether something is being dragged over the window. */
  const [hovering, setHovering] = useState(false);
  const latest = useRef(onOpen);
  latest.current = onOpen;
  useEffect(() => {
    const stop = getCurrentWebview().onDragDropEvent(({ payload }) => {
      setHovering(payload.type === "enter" || payload.type === "over");
      if (payload.type === "drop" && payload.paths[0]) latest.current(payload.paths[0]);
    });
    return () => void stop.then((stop) => stop());
  }, []);
  const load = async () => setRecent(await api.recentProjects().catch(() => []));
  useEffect(() => void load(), []);
  return (
    <div className="page">
      {hovering && <div className="drop">Thả thư mục để mở dự án</div>}
      <header>
        <h1>Dự án</h1>
        <p className="lead">Mở thư mục có sẵn tài liệu liên quan và mã nguồn của dự án, rồi trò chuyện với AI để viết SRS, test case và các tài liệu khác.</p>
      </header>
      <div className="actions">
        <button className="primary" onClick={onChoose}>
          <Icon name="open" /> Mở thư mục dự án
        </button>
        <button onClick={onSample}>
          <Icon name="skill" /> Thử với dự án mẫu
        </button>
      </div>
      <p className="muted">
        Kéo thả thư mục vào cửa sổ cũng được.
        {recent?.length === 0 && " Dự án mẫu là một phòng khám hư cấu, có biên bản họp, danh sách yêu cầu, ghi chép trao đổi và mã nguồn."}
      </p>
      {recent && recent.length > 0 && (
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
