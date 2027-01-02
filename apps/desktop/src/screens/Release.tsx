import { t } from "../i18n";
import type { Release } from "../api";
import { isNewer } from "../logic";
import type { Renewal } from "../release";
import { Dialog, Icon, Rich } from "../ui";

type Props = {
  release: Release;
  /** The version that the user has. */
  own: string;
  /** How far the update is, if the user has asked for it. */
  renewal: Renewal;
  /** Fuku fetches the version by itself. */
  onFetch: () => void;
  onInstall: () => void;
  /** Opens the page with the installers. */
  onGet: () => void;
  onSkip: () => void;
  onClose: () => void;
};

/** Tells what a version of Fuku has brought. A newer one can be installed from here. */
export function News({ release, own, renewal, onFetch, onInstall, onGet, onSkip, onClose }: Props) {
  const newer = isNewer(release.version, own);
  const loading = typeof renewal === "number";
  return (
    <Dialog title={newer ? t("Đã có Fuku {0}", release.version) : t("Có gì mới trong Fuku {0}", own)} onClose={onClose}>
      <div className="rich news">
        <Rich text={release.news || t("Xem chi tiết trên trang tải.")} onCite={() => undefined} />
      </div>
      {newer && !release.direct && (
        <p className="muted">{t("Bạn đang dùng bản {0}. Tải file cài đặt rồi mở lên, không cần gỡ bản cũ. Dự án, tài liệu và cài đặt vẫn còn nguyên.", own)}</p>
      )}
      {newer && release.direct && !loading && (
        <p className="muted">
          {renewal === "ready"
            ? t("Đã tải xong. Fuku sẽ đóng lại, cài bản mới rồi tự mở lên.")
            : renewal === "failed"
              ? t("Chưa cập nhật được. Hãy thử lại, hoặc tải file cài đặt từ trang tải.")
              : t("Bạn đang dùng bản {0}. Fuku tự tải và cài bản mới. Dự án, tài liệu và cài đặt vẫn còn nguyên.", own)}
        </p>
      )}
      {newer && loading && (
        <div className="renewal">
          <progress value={renewal} max={1} aria-label={t("Đang tải Fuku {0}", release.version)} />
          <p className="muted">{t("Đang tải, {0}%. Bạn cứ làm việc tiếp, tải xong Fuku sẽ báo.", Math.round(renewal * 100))}</p>
        </div>
      )}
      <div className="actions">
        {!newer || loading ? (
          <button className="primary" onClick={onClose}>
            {t("Đóng")}
          </button>
        ) : renewal === "ready" ? (
          <>
            <button onClick={onClose}>{t("Để sau")}</button>
            <button className="primary" onClick={onInstall}>
              <Icon name="retry" /> {t("Mở lại để cập nhật")}
            </button>
          </>
        ) : (
          <>
            <button onClick={onSkip}>{t("Bỏ qua bản này")}</button>
            {release.direct && renewal === "failed" && <button onClick={onGet}>{t("Mở trang tải")}</button>}
            <button className="primary" onClick={release.direct ? onFetch : onGet}>
              <Icon name="download" /> {release.direct ? (renewal === "failed" ? t("Thử lại") : t("Cập nhật")) : t("Tải bản mới")}
            </button>
          </>
        )}
      </div>
    </Dialog>
  );
}
