// Asks what goes back to the moment before a message: the messages, some of the documents, or both.
import { t } from "../i18n";
import { useState } from "react";
import type { Change } from "../api";
import { Dialog, FileIcon, Icon } from "../ui";

type Props = {
  /** How many messages of the user would be gone. */
  messages: number;
  changes: Change[];
  onGo: (messages: boolean, documents: string[]) => void;
  onClose: () => void;
};

export function GoBack({ messages, changes, onGo, onClose }: Props) {
  const [talk, setTalk] = useState(true);
  const [chosen, setChosen] = useState(() => changes.map(({ name }) => name));
  const turn = (name: string, on: boolean) => setChosen(on ? [...chosen, name] : chosen.filter((one) => one !== name));
  const all = talk && chosen.length === changes.length;
  return (
    <Dialog title={t("Quay lại những gì?")} onClose={onClose}>
      <p>{t("AI đã đổi tài liệu sau thời điểm này. Bỏ chọn những gì bạn muốn giữ nguyên như hiện tại.")}</p>
      <ul className="list">
        <li>
          <label className="part">
            <input type="checkbox" checked={talk} onChange={(event) => setTalk(event.target.checked)} />
            <Icon name="talk" />
            <strong>{t("Tin nhắn")}</strong>
            <span className="muted">{talk ? t("bỏ {0} tin nhắn", messages) : t("giữ nguyên")}</span>
          </label>
        </li>
        {changes.map(({ name, version }) => (
          <li key={name}>
            <label className="part">
              <input type="checkbox" checked={chosen.includes(name)} onChange={(event) => turn(name, event.target.checked)} />
              <FileIcon path={name} />
              <strong>{name}</strong>
              <span className="muted">{!chosen.includes(name) ? t("giữ nguyên") : version ? t("về bản {0}", version) : t("vào thùng rác")}</span>
            </label>
          </li>
        ))}
      </ul>
      <p className="muted">{t("Bạn hoàn tác được cho tới khi gửi tin nhắn tiếp theo. Không bản nào bị mất.")}</p>
      <div className="actions">
        <button className="primary" disabled={!talk && chosen.length === 0} onClick={() => onGo(talk, chosen)}>
          {all ? t("Quay lại tất cả") : t("Quay lại phần đã chọn")}
        </button>
        <button className="quiet" onClick={onClose}>
          {t("Hủy")}
        </button>
      </div>
    </Dialog>
  );
}
