import { useState } from "react";
import type { Preferences } from "../api";
import { applySettings, loadSettings, type Settings } from "../settings";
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
const KEYS: [string, string][] = [
  ["Ctrl + K", "Tìm cuộc trò chuyện, tài liệu, file, kỹ năng"],
  ["Ctrl + N", "Cuộc trò chuyện mới"],
  ["Ctrl + B", "Ẩn hoặc hiện thanh bên"],
  ["Ctrl + ,", "Cài đặt"],
  ["/", "Chọn kỹ năng hoặc yêu cầu đã lưu, khi ô nhập đang trống"],
  ["@", "Nhắc tới một file hoặc tài liệu"],
  ["Shift + Enter", "Xuống dòng"],
  ["Ctrl + V", "Dán ảnh chụp màn hình vào tin nhắn"],
  ["Enter", "Gửi. Khi AI đang làm thì tin nhắn chờ tới lượt"],
];

type Props = { preferences: Preferences | null; onSave: (preferences: Preferences) => Promise<boolean> };

export function SettingsScreen({ preferences, onSave }: Props) {
  const [settings, setSettings] = useState(loadSettings);
  const change = (next: Partial<Settings>) => {
    const all = { ...settings, ...next };
    setSettings(all);
    applySettings(all);
  };
  const choice = <T,>(label: string, all: [T, string][], value: T, pick: (value: T) => void) => (
    <li>
      <strong>{label}</strong>
      <div className="roles" role="radiogroup" aria-label={label}>
        {all.map(([one, name]) => (
          <button key={name} role="radio" aria-checked={one === value} onClick={() => pick(one)}>
            {name}
          </button>
        ))}
      </div>
    </li>
  );
  return (
    <div className="page">
      <h1>Cài đặt</h1>
      <ul className="list options">
        {choice("Màu nền", THEMES, settings.theme, (theme) => change({ theme }))}
        {choice("Cỡ chữ", SIZES, settings.zoom, (zoom) => change({ zoom }))}
        <li>
          <label className="switch">
            <span>
              <strong>Báo khi AI làm xong</strong>
              <span className="muted">Biểu tượng Fuku trên thanh tác vụ nhấp nháy nếu bạn đang ở cửa sổ khác.</span>
            </span>
            <input type="checkbox" checked={settings.notify} onChange={(event) => change({ notify: event.target.checked })} />
          </label>
        </li>
      </ul>
      {preferences && <About preferences={preferences} onSave={onSave} />}
      <Usage />
      <section className="group">
        <h2>Phím tắt</h2>
        <ul className="list options">
          {KEYS.map(([keys, text]) => (
            <li key={keys}>
              <span>{text}</span>
              <kbd>{keys}</kbd>
            </li>
          ))}
        </ul>
      </section>
    </div>
  );
}
