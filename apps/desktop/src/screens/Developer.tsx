// The log of Fuku, for whoever looks for the cause of a problem.
import { t } from "../i18n";
import { useCallback, useEffect, useRef, useState } from "react";
import { api } from "../api";
import { asText, chosen, dayOf, LEVELS, moment, type Level, type Line } from "../log";
import { fileName } from "../logic";
import { askWhere } from "../settings";
import { copy, Delete, Icon } from "../ui";

/** How often new lines are looked for, in milliseconds. */
const OFTEN = 1500;
/** How far from the end somebody still reads the newest lines, in pixels. */
const NEAR = 40;

const NAMES: Record<Level, string> = { ERROR: t("Chỉ lỗi"), WARN: t("Lỗi và cảnh báo"), INFO: t("Thông thường"), DEBUG: t("Tất cả§log") };

type Props = {
  /** Does something and tells the user when it goes wrong. */
  attempt: (work: () => Promise<unknown>) => Promise<unknown>;
  onDone: (text: string) => void;
};

export function LogView({ attempt, onDone }: Props) {
  const [lines, setLines] = useState<Line[]>([]);
  const [least, setLeast] = useState<Level>("DEBUG");
  const [words, setWords] = useState("");
  const box = useRef<HTMLDivElement>(null);
  const atEnd = useRef(true);
  const look = useCallback(
    () =>
      api.logLines().then(
        (next) => setLines((lines) => (next.length === lines.length && next.at(-1)?.time === lines.at(-1)?.time ? lines : next)),
        () => undefined,
      ),
    [],
  );
  useEffect(() => {
    void look();
    const timer = setInterval(() => void look(), OFTEN);
    return () => clearInterval(timer);
  }, [look]);
  const shown = chosen(lines, least, words);
  useEffect(() => {
    if (atEnd.current) box.current!.scrollTop = box.current!.scrollHeight;
  }, [shown.length, least, words]);
  return (
    <section className="group log">
      <h2>Log</h2>
      <p className="muted">
        {t("Log chỉ nằm trên máy này. Fuku đã che API key, nhưng log có thể có tên file và vài dòng trong tài liệu, nên đọc lại trước khi gửi cho người khác.")}
      </p>
      <div className="log-tools">
        <select aria-label={t("Mức log")} value={least} onChange={(event) => setLeast(event.target.value as Level)}>
          {[...LEVELS].reverse().map((level) => (
            <option key={level} value={level}>
              {NAMES[level]}
            </option>
          ))}
        </select>
        <input type="search" aria-label={t("Tìm trong log")} placeholder={t("Tìm trong log")} value={words} onChange={(event) => setWords(event.target.value)} />
        <button
          disabled={shown.length === 0}
          onClick={() =>
            void attempt(async () => {
              await copy(asText(shown));
              onDone(t("Đã chép {0} dòng log.", shown.length));
            })
          }
        >
          <Icon name="copy" /> {t("Chép")}
        </button>
        <button
          disabled={shown.length === 0}
          onClick={() =>
            void attempt(async () => {
              const file = await askWhere("Fuku log.txt", "Log");
              if (!file) return;
              await api.exportLog(file, asText(shown));
              onDone(t("Đã lưu {0}.", fileName(file)));
            })
          }
        >
          {t("Xuất")}
        </button>
        <button onClick={() => void attempt(api.openLog)}>{t("Mở thư mục")}</button>
        <Delete text={t("Xóa log")} label={t("Xóa log")} sure={t("Xóa?")} onDelete={() => void attempt(() => api.clearLog().then(look))} />
      </div>
      <div
        className="log-lines"
        role="log"
        aria-label="Log"
        tabIndex={0}
        ref={box}
        onScroll={({ currentTarget: { scrollTop, clientHeight, scrollHeight } }) => (atEnd.current = scrollHeight - scrollTop - clientHeight < NEAR)}
      >
        {shown.map(({ time, level, from, text }, at) => (
          <div key={at} className={level.toLowerCase()}>
            <time title={dayOf(time)}>{moment(time)}</time> <b>{level}</b> <i>{from}</i> <span>{text}</span>
          </div>
        ))}
        {shown.length === 0 && <p className="muted">{t("Chưa có dòng log nào như vậy.")}</p>}
      </div>
    </section>
  );
}
