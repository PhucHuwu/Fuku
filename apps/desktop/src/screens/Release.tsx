import type { Release } from "../api";
import { isNewer } from "../logic";
import { Dialog, Icon, Rich } from "../ui";

type Props = {
  release: Release;
  /** The version that the user has. */
  own: string;
  onGet: () => void;
  onSkip: () => void;
  onClose: () => void;
};

/** Tells what a version of Fuku has brought. A newer one can be downloaded. */
export function News({ release, own, onGet, onSkip, onClose }: Props) {
  const newer = isNewer(release.version, own);
  return (
    <Dialog title={newer ? `Đã có Fuku ${release.version}` : `Có gì mới trong Fuku ${own}`} onClose={onClose}>
      <div className="rich news">
        <Rich text={release.news || "Xem chi tiết trên trang tải."} onCite={() => undefined} />
      </div>
      {newer && <p className="muted">Bạn đang dùng bản {own}. Tải file cài đặt rồi mở lên, không cần gỡ bản cũ. Dự án, tài liệu và cài đặt vẫn còn nguyên.</p>}
      <div className="actions">
        {newer ? (
          <>
            <button onClick={onSkip}>Bỏ qua bản này</button>
            <button className="primary" onClick={onGet}>
              <Icon name="download" /> Tải bản mới
            </button>
          </>
        ) : (
          <button className="primary" onClick={onClose}>
            Đóng
          </button>
        )}
      </div>
    </Dialog>
  );
}
