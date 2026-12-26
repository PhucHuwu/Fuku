import { t } from "../i18n";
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
    <Dialog title={newer ? t("Đã có Fuku {0}", release.version) : t("Có gì mới trong Fuku {0}", own)} onClose={onClose}>
      <div className="rich news">
        <Rich text={release.news || t("Xem chi tiết trên trang tải.")} onCite={() => undefined} />
      </div>
      {newer && <p className="muted">{t("Bạn đang dùng bản {0}. Tải file cài đặt rồi mở lên, không cần gỡ bản cũ. Dự án, tài liệu và cài đặt vẫn còn nguyên.", own)}</p>}
      <div className="actions">
        {newer ? (
          <>
            <button onClick={onSkip}>{t("Bỏ qua bản này")}</button>
            <button className="primary" onClick={onGet}>
              <Icon name="download" /> {t("Tải bản mới")}
            </button>
          </>
        ) : (
          <button className="primary" onClick={onClose}>
            {t("Đóng")}
          </button>
        )}
      </div>
    </Dialog>
  );
}
