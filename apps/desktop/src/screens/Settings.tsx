import { open } from "@tauri-apps/plugin-dialog";
import { useEffect, useState } from "react";
import { api, type Preferences } from "../api";
import { fileName } from "../logic";
import { EFFORT_NAMES } from "../models";
import { applySettings, askWhere, loadRequests, loadSettings, readSettings, ring, saveRequests, USUAL, type Settings } from "../settings";
import { Delete, Icon, Problem } from "../ui";
import { About, Usage } from "./Personal";

const THEMES: [Settings["theme"], string][] = [
  ["system", "Theo máy tính"],
  ["light", "Sáng"],
  ["dark", "Tối"],
];
const SIZES: [number, string][] = [
  [0.9, "Nhỏ"],
  [1, "Vừa"],
  [1.15, "Lớn"],
  [1.3, "Rất lớn"],
];
const SENDING: [boolean, string][] = [
  [true, "Enter"],
  [false, "Ctrl + Enter"],
];
const EFFORTS: [Preferences["effort"], string][] = [
  [null, "Tự động"],
  ["low", EFFORT_NAMES.low[0]],
  ["medium", EFFORT_NAMES.medium[0]],
  ["high", EFFORT_NAMES.high[0]],
  ["xhigh", EFFORT_NAMES.xhigh[0]],
  ["max", EFFORT_NAMES.max[0]],
];
const KEYS: [string, string][] = [
  ["Ctrl + K", "Tìm cuộc trò chuyện, tài liệu, file, kỹ năng"],
  ["Ctrl + N", "Cuộc trò chuyện mới"],
  ["Ctrl + B", "Ẩn hoặc hiện thanh bên"],
  ["Ctrl + ,", "Cài đặt"],
  ["/", "Chọn kỹ năng hoặc yêu cầu đã lưu, khi ô nhập đang trống"],
  ["@", "Nhắc tới một file hoặc tài liệu"],
  ["Shift + Enter", "Xuống dòng"],
  ["Ctrl + V", "Dán ảnh chụp màn hình vào tin nhắn"],
  ["Chuột phải", "Việc với tin nhắn, cuộc trò chuyện, tài liệu"],
];
const TABS = ["Chung", "Trò chuyện", "AI", "Tài liệu", "Về bạn", "Dữ liệu", "Phím tắt"] as const;

type Props = {
  folder: string | null;
  preferences: Preferences | null;
  onSave: (preferences: Preferences) => Promise<boolean>;
  onConnections: () => void;
};

export function SettingsScreen({ folder, preferences, onSave, onConnections }: Props) {
  const [tab, setTab] = useState<(typeof TABS)[number]>("Chung");
  const [settings, setSettings] = useState(loadSettings);
  const [problem, setProblem] = useState("");
  const [done, setDone] = useState("");
  const [app, setApp] = useState<{ version: string; data: string } | null>(null);
  useEffect(() => {
    api.aboutApp().then(setApp, () => undefined);
  }, []);

  const replace = (all: Settings) => {
    setSettings(all);
    applySettings(all);
  };
  const change = (next: Partial<Settings>) => replace({ ...settings, ...next });
  const attempt = async (work: () => Promise<unknown>) => {
    setProblem("");
    setDone("");
    try {
      await work();
    } catch (error) {
      setProblem(String(error));
    }
  };

  const choice = <T,>(label: string, all: [T, string][], value: T, pick: (value: T) => void, note?: string) => (
    <li>
      <span className="said">
        <strong>{label}</strong>
        {note && <span className="muted">{note}</span>}
      </span>
      <div className="roles" role="radiogroup" aria-label={label}>
        {all.map(([one, name]) => (
          <button key={name} role="radio" aria-checked={one === value} onClick={() => pick(one)}>
            {name}
          </button>
        ))}
      </div>
    </li>
  );
  const toggle = (label: string, note: string, on: boolean, turn: (on: boolean) => void) => (
    <li>
      <label className="switch">
        <span>
          <strong>{label}</strong>
          <span className="muted">{note}</span>
        </span>
        <input type="checkbox" checked={on} onChange={(event) => turn(event.target.checked)} />
      </label>
    </li>
  );
  const row = (label: string, note: string, buttons: React.ReactNode) => (
    <li>
      <span className="said">
        <strong>{label}</strong>
        <span className="muted">{note}</span>
      </span>
      {buttons}
    </li>
  );

  const exportAll = () =>
    attempt(async () => {
      const file = await askWhere("Cài đặt Fuku.json", "Cài đặt Fuku");
      if (!file) return;
      await api.exportSettings(file, { settings, requests: loadRequests(), preferences });
      setDone(`Đã lưu ${fileName(file)}.`);
    });
  const importAll = () =>
    attempt(async () => {
      const file = await open({ title: "Chọn file cài đặt", filters: [{ name: "Cài đặt Fuku", extensions: ["json"] }] });
      if (!file) return;
      const kept = (await api.importSettings(file)) as { settings?: unknown; requests?: unknown; preferences?: Preferences } | null;
      if (!kept?.settings) throw "File này không phải cài đặt của Fuku.";
      if (kept.preferences && !(await onSave(kept.preferences))) return;
      if (Array.isArray(kept.requests)) saveRequests([...new Set([...kept.requests.map(String), ...loadRequests()])]);
      replace(readSettings(kept.settings));
      setDone("Đã nhập cài đặt.");
    });

  return (
    <div className="page">
      <h1>Cài đặt</h1>
      <div className="roles tabs" role="tablist" aria-label="Nhóm cài đặt">
        {TABS.map((name) => (
          <button key={name} role="tab" aria-selected={tab === name} onClick={() => setTab(name)}>
            {name}
          </button>
        ))}
      </div>
      {problem && <Problem onClose={() => setProblem("")}>{problem}</Problem>}
      {done && (
        <div className="notice good" role="status">
          <div>{done}</div>
        </div>
      )}

      {tab === "Chung" && (
        <ul className="list options">
          {choice("Màu nền", THEMES, settings.theme, (theme) => change({ theme }))}
          {choice("Cỡ chữ", SIZES, settings.zoom, (zoom) => change({ zoom }))}
          {toggle("Mở lại dự án gần nhất", "Khi bật Fuku, bạn vào thẳng dự án đang làm dở.", settings.reopen, (reopen) => change({ reopen }))}
          {toggle("Nhấp nháy khi AI làm xong", "Biểu tượng Fuku trên thanh tác vụ nhấp nháy nếu bạn đang ở cửa sổ khác.", settings.notify, (notify) =>
            change({ notify }),
          )}
          {toggle("Phát tiếng khi AI làm xong", "Hai nốt ngắn, kể cả khi bạn đang ở Fuku.", settings.sound, (sound) => {
            change({ sound });
            if (sound) ring();
          })}
        </ul>
      )}

      {tab === "Trò chuyện" && (
        <ul className="list options">
          {choice("Phím gửi tin nhắn", SENDING, settings.enter, (enter) => change({ enter }), settings.enter ? "Shift + Enter để xuống dòng." : "Enter để xuống dòng.")}
          {toggle("Tự mở tài liệu AI đang viết", "Tài liệu hiện ở bên phải ngay khi AI bắt đầu viết.", settings.follow, (follow) => change({ follow }))}
          {toggle("Hiện sẵn từng bước AI làm", "Thấy ngay AI đọc file nào, tìm gì, không cần bấm mở.", settings.steps, (steps) => change({ steps }))}
        </ul>
      )}

      {tab === "AI" && (
        <>
          <ul className="list options">
            {row("Tài khoản và model", "Thêm, đổi hoặc bỏ tài khoản AI.", <button onClick={onConnections}>Kết nối AI</button>)}
            {preferences &&
              choice(
                "Mức suy nghĩ",
                EFFORTS,
                preferences.effort,
                (effort) => void onSave({ ...preferences, effort }),
                "Model không có mức này thì dùng mức thấp hơn gần nhất.",
              )}
            {preferences &&
              toggle(
                "Tự thu gọn hội thoại dài",
                "Khi ngữ cảnh đầy 80%, AI tóm tắt phần cũ để còn chỗ làm tiếp.",
                preferences.compact,
                (compact) => void onSave({ ...preferences, compact }),
              )}
          </ul>
          <Usage />
        </>
      )}

      {tab === "Tài liệu" && (
        <ul className="list options">
          {toggle(
            "Dự án mới dùng chế độ Chuyên nghiệp",
            "Tài liệu viết bằng LaTeX và xuất ra PDF. Từng dự án vẫn đổi được ở ô nhập tin nhắn.",
            settings.professional,
            (professional) => change({ professional }),
          )}
          {toggle("Xuất kèm nguồn", "File Word, Excel, PDF có ghi chú cho biết mỗi ý lấy từ đâu.", settings.sources, (sources) => change({ sources }))}
          {toggle("Mở file sau khi xuất", "Mở luôn bằng Word, Excel hoặc trình đọc PDF của máy.", settings.openAfter, (openAfter) => change({ openAfter }))}
          {row(
            "Thư mục xuất",
            settings.exports || "Thư mục dùng lần trước",
            <>
              {settings.exports && (
                <button className="quiet" onClick={() => change({ exports: "" })}>
                  Bỏ chọn
                </button>
              )}
              <button
                onClick={() =>
                  void attempt(async () => {
                    const exports = await open({ directory: true, title: "Chọn thư mục xuất" });
                    if (exports) change({ exports });
                  })
                }
              >
                Chọn
              </button>
            </>,
          )}
        </ul>
      )}

      {tab === "Về bạn" && preferences && <About preferences={preferences} onSave={onSave} />}

      {tab === "Dữ liệu" && (
        <>
          <ul className="list options">
            {folder && row("Thư mục dự án", folder, <button onClick={() => void attempt(() => api.openFolder(folder))}>Mở</button>)}
            {app && row("Dữ liệu của Fuku", app.data, <button onClick={() => void attempt(() => api.openFolder(null))}>Mở</button>)}
            {row(
              "Chuyển cài đặt sang máy khác",
              "Gồm cài đặt, yêu cầu đã lưu và phần Về bạn. Không có khóa API.",
              <>
                <button onClick={() => void importAll()}>Nhập</button>
                <button onClick={() => void exportAll()}>Xuất</button>
              </>,
            )}
            {row(
              "Lịch sử mức sử dụng",
              "Số token Fuku đã đếm trên máy này.",
              <Delete
                text="Xóa"
                label="Xóa lịch sử mức sử dụng"
                onDelete={() => void attempt(() => api.forgetUsage().then(() => setDone("Đã xóa lịch sử mức sử dụng.")))}
              />,
            )}
            {row(
              "Cài đặt gốc",
              "Đưa mọi lựa chọn ở trang này về như lúc mới cài. Tài khoản, tài liệu và cuộc trò chuyện giữ nguyên.",
              <Delete
                text="Đặt lại"
                label="Đặt lại cài đặt"
                sure="Đặt lại?"
                onDelete={() =>
                  void attempt(async () => {
                    replace(USUAL);
                    if (preferences) await onSave({ ...preferences, effort: null, compact: true });
                    setDone("Đã đặt lại cài đặt.");
                  })
                }
              />,
            )}
          </ul>
          <section className="group">
            <h2>Về Fuku</h2>
            <ul className="list options">
              {row(
                `Phiên bản ${app?.version ?? ""}`,
                "Mã nguồn mở. Bản mới có trên GitHub.",
                <button onClick={() => void attempt(() => api.openPage(null))}>
                  <Icon name="share" /> Xem bản mới
                </button>,
              )}
            </ul>
          </section>
        </>
      )}

      {tab === "Phím tắt" && (
        <ul className="list options">
          {[...KEYS, [settings.enter ? "Enter" : "Ctrl + Enter", "Gửi. Khi AI đang làm thì tin nhắn chờ tới lượt"] as const].map(([keys, text]) => (
            <li key={keys}>
              <span>{text}</span>
              <kbd>{keys}</kbd>
            </li>
          ))}
        </ul>
      )}
    </div>
  );
}
