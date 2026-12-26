import { t } from "../i18n";
import { useEffect, useState } from "react";
import type { Connection, Model, Service } from "../api";
import { accountName, fold } from "../logic";
import { loadModels, noteOf, place } from "../models";
import { Brand } from "../brands";
import { Icon, Spinner } from "../ui";

type Props = {
  connections: Connection[];
  services: Service[];
  /** The models that are turned off, by the place of their connection. */
  hidden: Record<string, string[]>;
  onHide: (hidden: Record<string, string[]>) => void;
  onConnect: () => void;
};

/** Turns models on and off, so that only those the user wants are offered in the chat. */
export function ModelsPage({ connections, services, hidden, onHide, onConnect }: Props) {
  const [found, setFound] = useState<Record<string, Model[]>>({});
  const [wanted, setWanted] = useState("");
  useEffect(() => {
    let current = true;
    for (const one of connections) void loadModels(one).then((models) => current && setFound((found) => ({ ...found, [place(one)]: models })));
    return () => void (current = false);
  }, [connections]);

  return (
    <>
      <p className="muted">{t("Model đang bật hiện trong danh sách Đổi AI ở ô nhập tin nhắn. Model đang dùng luôn hiện.")}</p>
      <input type="search" aria-label={t("Tìm model")} placeholder={t("Tìm model")} value={wanted} onChange={(event) => setWanted(event.target.value)} />
      {connections.map((connection) => {
        const at = place(connection);
        const all = found[at];
        const off = hidden[at] ?? [];
        const shown = all?.filter((model) => fold(`${model.name} ${model.id}`).includes(fold(wanted.trim())));
        const change = (off: string[]) => onHide({ ...hidden, [at]: off });
        const name = accountName(connection, services);
        const on = all?.filter((model) => model.id === connection.model || !off.includes(model.id)).length;
        if (wanted && shown?.length === 0) return null;
        return (
          <section key={at} className="group" aria-label={name}>
            <div className="title">
              <h2>
                <Brand name={name} /> {name}
              </h2>
              {all && all.length > 0 && (
                <span className="muted">
                  {on}
                  {t("/{0} đang bật", all.length)}
                </span>
              )}
              {shown && shown.length > 1 && (
                <div className="actions">
                  <button className="quiet" onClick={() => change(off.filter((id) => !shown.some((model) => model.id === id)))}>
                    {t("Bật hết")}
                  </button>
                  <button className="quiet" onClick={() => change([...new Set([...off, ...shown.map((model) => model.id)])].filter((id) => id !== connection.model))}>
                    {t("Tắt hết")}
                  </button>
                </div>
              )}
            </div>
            {!shown ? (
              <p className="loading" role="status">
                <Spinner /> {t("Đang tải danh sách model…")}
              </p>
            ) : shown.length === 0 ? (
              <p className="muted">{t("Chưa lấy được danh sách model. Hãy kiểm tra mạng, hoặc provider này không cho biết có model nào.")}</p>
            ) : (
              <ul className="list options models">
                {shown.map((model) => {
                  const used = model.id === connection.model;
                  return (
                    <li key={model.id}>
                      <label className="switch">
                        <span className="said">
                          <strong>{model.name}</strong>
                          <span className="muted">{[noteOf(connection, model), used && t("đang dùng")].filter(Boolean).join(", ")}</span>
                        </span>
                        <input
                          type="checkbox"
                          role="switch"
                          disabled={used}
                          checked={used || !off.includes(model.id)}
                          onChange={(event) => change(event.target.checked ? off.filter((id) => id !== model.id) : [...off, model.id])}
                        />
                      </label>
                    </li>
                  );
                })}
              </ul>
            )}
          </section>
        );
      })}
      <div className="actions">
        <button onClick={onConnect}>
          <Icon name="attach" /> {t("Thêm AI khác")}
        </button>
      </div>
    </>
  );
}
