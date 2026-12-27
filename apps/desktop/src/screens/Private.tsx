// What the AI must not see, in all projects.
import { t } from "../i18n";
import { open } from "@tauri-apps/plugin-dialog";
import { useState } from "react";
import { HOWS, meaningOf, patternOf, USUAL, type How } from "../private";
import { Icon } from "../ui";

type Props = {
  /** The project that is open. */
  folder: string | null;
  value: string[];
  /** Tells whether it went well. */
  onSave: (all: string[]) => Promise<boolean>;
};

export function PrivatePage({ folder, value, onSave }: Props) {
  const [how, setHow] = useState<How>("part");
  const [typed, setTyped] = useState("");
  const [saved, setSaved] = useState(false);
  const save = async (all: string[]) => {
    setSaved(false);
    const done = await onSave(all);
    setSaved(done);
    return done;
  };
  const add = (patterns: string[]) => {
    const more = patterns.filter((one) => one && !value.includes(one));
    return more.length > 0 ? save([...value, ...more]) : Promise.resolve(true);
  };
  /** In the project, a place is more exact than a name. */
  const nameOf = (path: string) =>
    folder && /^[\\/]/.test(path.slice(folder.length)) && path.startsWith(folder) ? path.slice(folder.length + 1) : path.split(/[\\/]/).pop()!;
  const choose = async (directory: boolean) => {
    const chosen = await open({ multiple: true, directory, defaultPath: folder ?? undefined });
    if (chosen) await add([chosen].flat().map(nameOf));
  };
  const usual = USUAL.filter(({ patterns }) => !patterns.every((one) => value.includes(one)));
  return (
    <>
      <p className="muted">{t("AI không thấy, không tìm và không mở được những file và thư mục dưới đây. Áp dụng cho mọi dự án, không phân biệt hoa thường và dấu.")}</p>
      <form
        className="hiding"
        onSubmit={async (event) => {
          event.preventDefault();
          if (typed.trim() && (await add([patternOf(how, typed)]))) setTyped("");
        }}
      >
        <select aria-label={t("Tìm theo")} value={how} onChange={(event) => setHow(event.target.value as How)}>
          {HOWS.map(([how, name]) => (
            <option key={how} value={how}>
              {name}
            </option>
          ))}
        </select>
        <input
          aria-label={t("Tên file hoặc thư mục")}
          placeholder={how === "end" ? t("Ví dụ: {0}", "key") : t("Ví dụ: {0}", t("Bảng lương"))}
          value={typed}
          onChange={(event) => setTyped(event.target.value)}
        />
        <button className="primary" disabled={!typed.trim()}>
          {t("Thêm")}
        </button>
        <button type="button" onClick={() => void choose(false)}>
          {t("Chọn file")}
        </button>
        <button type="button" onClick={() => void choose(true)}>
          {t("Chọn thư mục")}
        </button>
      </form>
      <ul className="list" aria-label={t("File và thư mục AI không được xem")}>
        {value.map((pattern) => (
          <li key={pattern}>
            <Icon name="private" />
            <span>{meaningOf(pattern)}</span>
            <button
              className="icon"
              aria-label={t("Bỏ “{0}”, AI được xem lại", pattern)}
              title={t("Cho AI xem lại")}
              onClick={() => void save(value.filter((one) => one !== pattern))}
            >
              <Icon name="close" />
            </button>
          </li>
        ))}
      </ul>
      {usual.length > 0 && (
        <div className="suggested">
          <h3>{t("Gợi ý, bấm để thêm")}</h3>
          {usual.map(({ name, patterns }) => (
            <button key={name} onClick={() => void add(patterns)}>
              <Icon name="attach" /> {name}
            </button>
          ))}
        </div>
      )}
      <p className="muted" role="status">
        {saved && t("Đã lưu. AI áp dụng từ tin nhắn tiếp theo.")}
      </p>
    </>
  );
}
