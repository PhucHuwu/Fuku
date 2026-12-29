import { language, LANGUAGES, LOCALE, speak, t } from "../i18n";
import { open } from "@tauri-apps/plugin-dialog";
import { useEffect, useRef, useState } from "react";
import { api, type AboutApp, type Connection, type Look, type Preferences, type Release, type Service } from "../api";
import { clock, exportName, fileName, fold, isNewer, keysOf, keysText, supportText, when, ZOOMS } from "../logic";
import { LEVELS } from "../access";
import { ACCENTS, CHOICES, DARKS, FONTS, isColour, LETTERS, LIGHTS, PAGES, PAPER, USUAL_LOOK, type MovablePage, type Scheme } from "../look";
import { EFFORT_NAMES } from "../models";
import { loadPrompts, readPrompts, savePrompts, withPrompt } from "../prompts";
import { askGitHub, lastAsked } from "../release";
import { applySettings, askWhere, CHANGED, loadSettings, readSettings, ring, TUNES, USUAL, VOLUME, type Act, type Settings } from "../settings";
import { keyed } from "../system";
import { copy, Delete, Icon, Logo, Problem, type IconName } from "../ui";
import { ConnectionScreen } from "./Connection";
import { LogView } from "./Developer";
import { ModelsPage } from "./Models";
import { About } from "./Personal";
import { PrivatePage } from "./Private";
import { UsagePage } from "./Usage";

const THEMES: [Settings["theme"], string][] = [
  ["system", t("Theo máy tính")],
  ["light", t("Sáng")],
  ["dark", t("Tối")],
];
const SIZES = ZOOMS.map((zoom): [number, string] => [zoom, `${Math.round(zoom * 100)}%`]);
const named = <T extends string>(all: Record<T, string>) => Object.entries(all) as [T, string][];
/** Every computer with Word has them. */
const WORD_FONTS = ["Times New Roman", "Arial", "Calibri"].map((one): [string, string] => [one, one]);
export const SLIDE_COLOURS = [
  ["#1f3a5f", t("Xanh navy")],
  ["#0f766e", t("Xanh ngọc")],
  ["#2f6b3a", t("Xanh lá")],
  ["#8b1e3f", t("Đỏ đô")],
  ["#9a4a1f", t("Nâu đất")],
  ["#4c3a86", t("Tím")],
  ["#36454f", t("Xám than")],
].map(([colour, name]): [string, string, string] => [colour!, name!, colour!]);
const FONT_NAMES = Object.entries(FONTS).map(([font, [name]]): [string, string] => [font, name]);
/** The look has more than fits on one page. */
const PARTS = { colours: t("Màu sắc"), letters: t("Chữ"), talk: t("Trò chuyện"), layout: t("Bố cục") };
type Part = keyof typeof PARTS;
const EFFORTS: [Preferences["effort"], string][] = [
  [null, t("Tự động")],
  ["low", EFFORT_NAMES.low[0]],
  ["medium", EFFORT_NAMES.medium[0]],
  ["high", EFFORT_NAMES.high[0]],
  ["xhigh", EFFORT_NAMES.xhigh[0]],
  ["max", EFFORT_NAMES.max[0]],
];
const NAMES: [string, string][] = [
  ["{name}", t("Tên tài liệu")],
  ["{name} v{version}", t("Tên và số bản")],
  ["{name} {date}", t("Tên và ngày xuất")],
  ["{project} - {name} v{version}", t("Dự án, tên và số bản")],
];
const ACTS: [Act, string][] = [
  ["search", t("Tìm trong cả dự án")],
  ["find", t("Tìm trong phần đang xem")],
  ["new", t("Cuộc trò chuyện mới")],
  ["create", t("Tạo tài liệu")],
  ["sidebar", t("Ẩn hoặc hiện thanh bên")],
  ["preview", t("Ẩn hoặc hiện tài liệu bên phải")],
  ["expand", t("Mở rộng khung xem tài liệu")],
  ["settings", t("Cài đặt")],
];
const KEYS: [string, string][] = [
  ["/", t("Chọn skill hoặc prompt, khi ô nhập đang trống")],
  [t("↑ và ↓"), t("Gọi lại tin nhắn đã gửi, khi ô nhập đang trống")],
  [t("Esc hai lần"), t("Dừng AI đang trả lời")],
  ["@", t("Nhắc tới một file hoặc tài liệu")],
  ["Shift + Enter", t("Xuống dòng")],
  [t("Ctrl + và Ctrl −"), t("Phóng to, thu nhỏ chữ. Ctrl + 0 để về cỡ vừa")],
  [t("F3 và Shift + F3"), t("Tới chỗ tìm thấy sau hoặc trước")],
  ["Ctrl + V", t("Dán ảnh chụp màn hình vào tin nhắn")],
  [t("Chuột phải"), t("Việc với tin nhắn, cuộc trò chuyện, tài liệu")],
];

export const TABS = {
  general: [t("Chung"), "settings"],
  look: [t("Giao diện"), "look"],
  chat: [t("Trò chuyện"), "talk"],
  keys: [t("Phím tắt"), "keyboard"],
  app: [t("Về Fuku"), "info"],
  connection: [t("Kết nối AI"), "connect"],
  models: [t("Model"), "model"],
  work: [t("Cách AI làm việc"), "effort"],
  about: [t("Về bạn"), "person"],
  usage: [t("Mức sử dụng"), "usage"],
  documents: [t("Tài liệu"), "document"],
  private: [t("Riêng tư"), "private"],
  data: [t("Dữ liệu"), "data"],
  developer: ["Developer", "code"],
} satisfies Record<string, [string, IconName]>;
export type Tab = keyof typeof TABS;

const GROUPS: [string, Tab[]][] = [
  [t("Ứng dụng"), ["general", "look", "chat", "keys", "app"]],
  ["AI", ["connection", "models", "work", "about", "usage"]],
  [t("Tài liệu và dữ liệu"), ["documents", "private", "data"]],
  [t("Phát triển"), ["developer"]],
];

/** A line of the settings, with the words by which it is found. */
type Row = { words: string; show: React.ReactNode };

type Props = {
  tab: Tab;
  folder: string | null;
  preferences: Preferences | null;
  connections: Connection[];
  services: Service[];
  about: AboutApp | null;
  /** GitHub has told whether there is a newer version. */
  onNewer: (newer: Release | null) => void;
  /** The user wants to know what a version has brought. */
  onNews: (release: Release) => void;
  onTab: (tab: Tab) => void;
  onSave: (preferences: Preferences) => Promise<boolean>;
  onConnections: () => Promise<void>;
  onBack: () => void;
  children: React.ReactNode;
};

export function SettingsScreen({ tab, folder, preferences, connections, services, about, onNewer, onNews, onTab, onSave, onConnections, onBack, children }: Props) {
  const [settings, setSettings] = useState(loadSettings);
  const [problem, setProblem] = useState("");
  const [done, setDone] = useState("");
  const [renewing, setRenewing] = useState(false);
  const [wanted, setWanted] = useState("");
  const [asked, setAsked] = useState(lastAsked);
  const [part, setPart] = useState<Part>("colours");
  // The keys for the size of the letters work here too.
  useEffect(() => {
    const again = () => setSettings(loadSettings());
    addEventListener(CHANGED, again);
    return () => removeEventListener(CHANGED, again);
  }, []);

  const replace = (all: Settings) => {
    setSettings(all);
    applySettings(all);
  };
  const change = (next: Partial<Settings>) => replace({ ...settings, ...next });
  const prefer = (next: Partial<Preferences>) => void (preferences && onSave({ ...preferences, ...next }));
  const attempt = async (work: () => Promise<unknown>) => {
    setProblem("");
    setDone("");
    try {
      await work();
    } catch (error) {
      setProblem(String(error));
    }
  };

  const said = (label: string, note?: string) => (
    <span className="said">
      <strong>{label}</strong>
      {note && <span className="muted">{note}</span>}
    </span>
  );
  const row = (label: string, note: string, buttons: React.ReactNode): Row => ({
    words: `${label} ${note}`,
    show: (
      <li key={label}>
        {said(label, note)}
        {buttons}
      </li>
    ),
  });
  const choice = <T,>(label: string, all: [T, string][], value: T, pick: (value: T) => void, note = ""): Row =>
    row(
      label,
      note,
      <div className="roles" role="radiogroup" aria-label={label}>
        {all.map(([one, name]) => (
          <button key={name} role="radio" aria-checked={one === value} onClick={() => pick(one)}>
            {name}
          </button>
        ))}
      </div>,
    );
  const select = <T extends string | number>(label: string, note: string, all: [T, string][], value: T, pick: (value: T) => void): Row =>
    row(
      label,
      note,
      <select aria-label={label} value={value} onChange={(event) => pick(all[event.target.selectedIndex]![0])}>
        {all.map(([one, name]) => (
          <option key={name} value={one}>
            {name}
          </option>
        ))}
      </select>,
    );
  const toggle = (label: string, note: string, on: boolean, turn: (on: boolean) => void): Row => ({
    words: `${label} ${note}`,
    show: (
      <li key={label}>
        <label className="switch">
          {said(label, note)}
          <input type="checkbox" role="switch" checked={on} onChange={(event) => turn(event.target.checked)} />
        </label>
      </li>
    ),
  });

  /** `onDone` is called when the user lets go. */
  const slide = (
    label: string,
    note: string,
    [from, to, by]: [number, number, number],
    value: number,
    shown: string,
    pick: (value: number) => void,
    onDone?: () => void,
    more?: React.ReactNode,
  ): Row =>
    row(
      label,
      note,
      <div className="slide">
        {more}
        <input
          type="range"
          aria-label={label}
          aria-valuetext={shown}
          min={from}
          max={to}
          step={by}
          value={value}
          onChange={(event) => pick(Number(event.target.value))}
          onPointerUp={onDone}
          onKeyUp={onDone}
        />
        <output>{shown}</output>
      </div>,
    );

  const exportAll = () =>
    attempt(async () => {
      const file = await askWhere(t("Cài đặt Fuku.json"), t("Cài đặt Fuku"));
      if (!file) return;
      await api.exportSettings(file, { settings, requests: loadPrompts(), preferences });
      setDone(t("Đã lưu {0}.", fileName(file)));
    });
  const importAll = () =>
    attempt(async () => {
      const file = await open({ title: t("Chọn file cài đặt"), filters: [{ name: t("Cài đặt Fuku"), extensions: ["json"] }] });
      if (!file) return;
      const kept = (await api.importSettings(file)) as { settings?: unknown; requests?: unknown; preferences?: Preferences } | null;
      if (!kept?.settings) throw t("File này không phải cài đặt của Fuku.");
      // A file of an earlier version does not have everything.
      if (kept.preferences && !(await onSave({ ...preferences, ...kept.preferences, language }))) return;
      savePrompts(readPrompts(kept.requests).reduceRight((all, one) => withPrompt(all, one), loadPrompts()));
      replace(readSettings(kept.settings));
      setDone(t("Đã nhập cài đặt."));
    });
  const reset = () =>
    attempt(async () => {
      replace(USUAL);
      if (preferences) await onSave({ ...USUAL_PREFERENCES, about: preferences.about, private: preferences.private });
      setDone(t("Đã đặt lại cài đặt."));
    });

  const newer = about && asked.found && isNewer(asked.found.version, about.version) ? asked.found : null;
  const lookForNewer = () =>
    attempt(async () => {
      onNewer(await askGitHub());
      setAsked(lastAsked());
    });
  const support = () => supportText(about!, connections[0], services, { width: innerWidth, height: innerHeight, zoom: settings.zoom });

  const word = preferences?.word;
  const style = (next: Partial<Look>) => word && prefer({ word: { ...word, ...next } });
  const example = exportName(settings.exportName, "SRS.docx", 3, folder ? fileName(folder) : t("Dự án"));

  const schemes = (label: string, all: Record<string, Scheme>, value: string, pick: (name: string) => void): Row =>
    row(
      label,
      "",
      <div className="schemes" role="radiogroup" aria-label={label}>
        {Object.entries(all).map(([one, { name, frame, paper, line, ink, soft }]) => (
          <button key={one} role="radio" aria-checked={one === value} onClick={() => pick(one)}>
            <span className="window" style={{ background: frame, borderColor: line }}>
              <span>
                <i style={{ background: soft }} />
                <i style={{ background: line }} />
              </span>
              <span style={{ background: paper }}>
                <i style={{ background: ink, width: "70%" }} />
                <i style={{ background: soft, width: "90%" }} />
                <i style={{ background: soft, width: "45%" }} />
              </span>
            </span>
            {name}
          </button>
        ))}
      </div>,
    );
  const look: Record<Part, Row[]> = {
    colours: [
      choice(t("Màu nền"), THEMES, settings.theme, (theme) => change({ theme })),
      ...(settings.theme === "dark" ? [] : [schemes(t("Bộ màu khi nền sáng"), LIGHTS, settings.light, (light) => change({ light }))]),
      ...(settings.theme === "light" ? [] : [schemes(t("Bộ màu khi nền tối"), DARKS, settings.dark, (dark) => change({ dark }))]),
      row(
        t("Màu nhấn"),
        t("Ô cuối để chọn màu riêng."),
        <Colours
          label={t("Màu nhấn")}
          all={Object.entries(ACCENTS).map(([one, [name, light, dark]]) => [one, name, light, dark])}
          value={settings.accent}
          free="#7c5cff"
          onPick={(accent) => change({ accent })}
        />,
      ),
      toggle(t("Nút chính theo màu nhấn"), t("Thay cho màu đen hoặc trắng."), settings.coloured, (coloured) => change({ coloured })),
      toggle(t("Tương phản cao"), t("Chữ và đường kẻ đậm hơn, dễ nhìn hơn."), settings.contrast, (contrast) => change({ contrast })),
      ...(settings.theme === "light"
        ? []
        : [toggle(t("Tài liệu cũng nền tối"), t("Chỉ đổi khi xem trong Fuku. File xuất ra và PDF vẫn nền trắng."), settings.night, (night) => change({ night }))]),
    ],
    letters: [
      choice(t("Cỡ toàn bộ giao diện"), SIZES, settings.zoom, (zoom) => change({ zoom }), t("Phím tắt: Ctrl + và Ctrl −.")),
      select(t("Font giao diện"), "", FONT_NAMES, settings.font, (font) => change({ font })),
      select(t("Font tin nhắn"), t("Font của tài liệu nằm ở mục Tài liệu."), [["", t("Giống giao diện")], ...FONT_NAMES], settings.reading, (reading) =>
        change({ reading }),
      ),
      slide(t("Cỡ chữ tin nhắn"), "", LETTERS, settings.letters, settings.letters.toLocaleString(LOCALE), (letters) => change({ letters })),
      choice(t("Giãn dòng tin nhắn"), named(CHOICES.leading), settings.leading, (leading) => change({ leading })),
      slide(t("Cỡ chữ khi xem tài liệu"), t("Không đổi file xuất ra."), PAPER, settings.paper, `${settings.paper}%`, (paper) => change({ paper })),
    ],
    talk: [
      choice(t("Chiều rộng khung trò chuyện"), named(CHOICES.room), settings.room, (room) => change({ room })),
      choice(t("Kiểu tin nhắn của bạn"), named(CHOICES.bubble), settings.bubble, (bubble) => change({ bubble })),
      toggle(t("Gợi ý khi bắt đầu trò chuyện"), t("Danh sách skill và prompt dưới ô nhập của cuộc trò chuyện mới."), settings.starts, (starts) => change({ starts })),
    ],
    layout: [
      choice(t("Độ thoáng"), named(CHOICES.density), settings.density, (density) => change({ density }), t("Khoảng cách giữa các dòng, nút và tin nhắn.")),
      choice(t("Góc bo"), named(CHOICES.corners), settings.corners, (corners) => change({ corners })),
      choice(t("Thanh bên nằm ở"), named(CHOICES.side), settings.side, (side) => change({ side })),
      choice(t("Chiều rộng thanh bên"), named(CHOICES.sidebar), settings.sidebar, (sidebar) => change({ sidebar })),
      row(
        t("Mục hiện trên thanh bên"),
        t("Mục bỏ chọn nằm trong nút Khác."),
        <div className="pick">
          {named<MovablePage>(PAGES).map(([page, name]) => (
            <label key={page}>
              <input
                type="checkbox"
                checked={!settings.tucked.includes(page)}
                onChange={(event) => change({ tucked: [...settings.tucked.filter((one) => one !== page), ...(event.target.checked ? [] : [page])] })}
              />
              {name}
            </label>
          ))}
        </div>,
      ),
      toggle(t("Giảm chuyển động"), t("Tắt các hiệu ứng trượt, xoay, nhấp nháy."), settings.still, (still) => change({ still })),
    ],
  };

  const rows: Record<Tab, Row[]> = {
    general: [
      choice(
        // Whoever cannot read the one finds the other.
        language === "en" ? "Language" : "Ngôn ngữ (Language)",
        LANGUAGES,
        language,
        (next) => next !== language && speak(next),
        t("Của giao diện và của AI khi trả lời. Tài liệu vẫn viết bằng tiếng Việt, trừ khi bạn yêu cầu khác."),
      ),
      toggle(t("Mở lại dự án gần nhất"), t("Khi bật Fuku, bạn vào thẳng dự án đang làm dở."), settings.reopen, (reopen) => change({ reopen })),
      toggle(
        t("Mở lại đúng chỗ đang làm"),
        t("Cuộc trò chuyện và tài liệu xem lần cuối của dự án hiện lại. Tắt thì bắt đầu cuộc trò chuyện mới."),
        settings.resume,
        (resume) => change({ resume }),
      ),
      toggle(t("Giữ bản nháp"), t("Tin nhắn chưa gửi và chỗ sửa tài liệu chưa lưu vẫn còn khi mở lại Fuku. Chỉ nằm trên máy này."), settings.drafts, (drafts) =>
        change({ drafts }),
      ),
      toggle(t("Hiện thông báo khi AI làm xong"), t("Khi bạn đang ở cửa sổ khác. Bấm vào thông báo để mở cuộc trò chuyện."), settings.toast, (toast) =>
        change({ toast }),
      ),
      toggle(t("Nhấp nháy khi AI làm xong"), t("Biểu tượng Fuku trên thanh tác vụ nhấp nháy nếu bạn đang ở cửa sổ khác."), settings.notify, (notify) =>
        change({ notify }),
      ),
      toggle(t("Phát tiếng khi AI làm xong"), t("Kể cả khi bạn đang ở Fuku."), settings.sound, (sound) => {
        change({ sound });
        if (sound) ring();
      }),
      ...(settings.sound
        ? [
            select(t("Kiểu tiếng"), "", named(TUNES), settings.tune, (tune) => {
              change({ tune });
              ring({ ...settings, tune });
            }),
            slide(
              t("Âm lượng"),
              t("Thả tay ra là nghe thử. Tiếng còn tùy âm lượng của máy."),
              VOLUME,
              settings.volume,
              `${settings.volume}%`,
              (volume) => change({ volume }),
              () => ring(),
              <button className="icon" aria-label={t("Nghe thử")} title={t("Nghe thử")} onClick={() => ring()}>
                <Icon name="sound" />
              </button>,
            ),
          ]
        : []),
      ...(preferences
        ? [
            toggle(t("Giữ máy thức khi AI đang làm"), t("Máy không tự ngủ giữa chừng. Màn hình vẫn tắt như bình thường."), preferences.awake, (awake) =>
              prefer({ awake }),
            ),
          ]
        : []),
    ],
    look: Object.values(look).flat(),
    chat: [
      choice(
        t("Phím gửi tin nhắn"),
        [
          [true, "Enter"],
          [false, keyed("Ctrl + Enter")],
        ],
        settings.enter,
        (enter) => change({ enter }),
        settings.enter ? t("Shift + Enter để xuống dòng.") : t("Enter để xuống dòng."),
      ),
      choice(
        t("Gửi khi AI đang làm"),
        [
          [false, t("Xếp hàng")],
          [true, t("Dừng và gửi ngay")],
        ],
        settings.interrupt,
        (interrupt) => change({ interrupt }),
        settings.interrupt ? t("AI dừng việc đang làm để làm theo tin mới.") : t("Tin mới chờ tới khi AI làm xong việc đang làm."),
      ),
      toggle(t("Tự mở tài liệu AI đang viết"), t("Tài liệu hiện ở bên phải ngay khi AI bắt đầu viết."), settings.follow, (follow) => change({ follow })),
      toggle(t("Hiện sẵn từng bước AI làm"), t("Thấy ngay AI đọc file nào, tìm gì, không cần bấm mở."), settings.steps, (steps) => change({ steps })),
      toggle(
        t("Gợi ý bước tiếp theo"),
        t("Sau khi viết xong tài liệu, Fuku gợi ý việc hay làm tiếp. Bấm vào thì câu yêu cầu nằm sẵn trong ô nhập."),
        settings.next,
        (next) => change({ next }),
      ),
      toggle(t("Hiện số token dưới câu trả lời"), t("Input, output của mỗi câu trả lời và mất bao lâu."), settings.spent, (spent) => change({ spent })),
      toggle(
        t("Đoạn dán dài thành file"),
        t("Dán hơn 2.500 ký tự thì Fuku đính kèm thành file, để tin nhắn gọn và AI dẫn nguồn được tới từng đoạn."),
        settings.longAsFile,
        (longAsFile) => change({ longAsFile }),
      ),
      toggle(t("Kiểm tra chính tả khi gõ"), t("Gạch chân từ lạ. Chỉ có ích khi máy đã cài từ điển tiếng Việt."), settings.spelling, (spelling) => change({ spelling })),
    ],
    keys: [
      ...ACTS.map(([act, text]) =>
        row(
          text,
          "",
          <>
            {settings.keys[act] !== USUAL.keys[act] && (
              <button
                className="icon"
                aria-label={t("Trả lại phím gốc: {0}", text)}
                title={t("Trả lại phím gốc")}
                onClick={() => change({ keys: { ...settings.keys, [act]: USUAL.keys[act] } })}
              >
                <Icon name="undo" />
              </button>
            )}
            <Keys
              label={text}
              keys={settings.keys[act]}
              onChange={(keys) => {
                const taken = ACTS.find(([other]) => other !== act && settings.keys[other] === keys);
                setProblem(taken ? t("{0} đang dùng cho “{1}”. Hãy chọn phím khác.", keysText(keys), taken[1]) : "");
                if (!taken) change({ keys: { ...settings.keys, [act]: keys } });
              }}
            />
          </>,
        ),
      ),
      ...[...KEYS, [settings.enter ? "Enter" : "Ctrl + Enter", t("Gửi tin nhắn")] as const].map(([keys, text]) => row(text, "", <kbd>{keyed(keys)}</kbd>)),
    ],
    connection: [],
    models: [],
    work: preferences
      ? [
          choice("Effort", EFFORTS, preferences.effort, (effort) => prefer({ effort }), t("Model không có mức này thì dùng mức thấp hơn gần nhất.")),
          choice<Preferences["length"]>(
            t("Độ dài câu trả lời"),
            [
              ["short", t("Ngắn")],
              ["usual", t("Vừa")],
              ["long", t("Chi tiết")],
            ],
            preferences.length,
            (length) => prefer({ length }),
            t("Chỉ áp dụng cho khung chat, không đổi độ dài tài liệu."),
          ),
          choice<Preferences["doubt"]>(
            t("Khi chưa rõ yêu cầu"),
            [
              ["ask", t("Luôn hỏi")],
              ["usual", t("Hỏi điều quan trọng")],
              ["assume", t("Tự giả định")],
            ],
            preferences.doubt,
            (doubt) => prefer({ doubt }),
            preferences.doubt === "assume" ? t("AI ghi rõ chỗ nào là giả định để bạn xem lại.") : "",
          ),
          toggle(t("Duyệt dàn ý trước khi viết"), t("AI đưa dàn ý của tài liệu dài để bạn sửa, xếp lại rồi mới viết."), preferences.outline, (outline) =>
            prefer({ outline }),
          ),
          toggle(t("Tự kiểm tra tài liệu sau khi viết"), t("AI soát lỗi và sửa trước khi báo xong. Lâu và tốn hơn một chút."), preferences.check, (check) =>
            prefer({ check }),
          ),
          toggle(t("Tự thu gọn hội thoại dài"), t("AI tóm tắt phần cũ để còn chỗ làm tiếp."), preferences.compact, (compact) => prefer({ compact })),
          ...(preferences.compact
            ? [
                choice(
                  t("Thu gọn khi context đầy"),
                  [60, 70, 80, 90].map((one): [number, string] => [one, `${one}%`]),
                  preferences.compact_at,
                  (compact_at) => prefer({ compact_at }),
                  t("Sớm thì đỡ tốn, muộn thì AI nhớ được nhiều chi tiết hơn."),
                ),
              ]
            : []),
        ]
      : [],
    about: [],
    usage: [],
    documents: [
      select(
        t("Quyền của AI ở dự án mới"),
        t("{0}. Từng dự án vẫn đổi được ở ô nhập tin nhắn.", LEVELS.find(({ level }) => level === settings.access)!.note),
        LEVELS.map(({ level, name }): [Settings["access"], string] => [level, name]),
        settings.access,
        (access) => change({ access }),
      ),
      toggle(
        t("Dự án mới dùng chế độ Chuyên nghiệp"),
        t("Tài liệu là file PDF trình bày như sách, dựng bằng LaTeX. Từng dự án vẫn đổi được ở ô nhập tin nhắn."),
        settings.professional,
        (professional) => change({ professional }),
      ),
      toggle(t("Đánh dấu chỗ AI vừa sửa"), t("Chỗ mới trong tài liệu có nền xanh cho tới khi bạn bấm đã xem."), settings.showEdits, (showEdits) => change({ showEdits })),
      toggle(
        t("Hiện nguồn khi xem"),
        t("Nhãn nhỏ sau mỗi ý cho biết ý đó lấy từ file nào, bấm vào để mở. Chỉ là cách xem trong Fuku, không đổi file xuất ra."),
        settings.showSources,
        (showSources) => change({ showSources }),
      ),
      toggle(t("Xuất kèm nguồn"), t("File xuất ra cho biết mỗi ý lấy từ đâu, với slide thì ghi trong ghi chú của người nói."), settings.withSources, (withSources) =>
        change({ withSources }),
      ),
      toggle(t("Mở file sau khi xuất"), t("Mở luôn bằng Word, Excel, PowerPoint hoặc trình đọc PDF của máy."), settings.openAfter, (openAfter) => change({ openAfter })),
      select(t("Tên file khi xuất"), t("Ví dụ: {0}", example), NAMES, settings.exportName, (exportName) => change({ exportName })),
      row(
        t("Thư mục xuất"),
        settings.exports || t("Thư mục dùng lần trước"),
        <>
          {settings.exports && (
            <button className="quiet" onClick={() => change({ exports: "" })}>
              {t("Bỏ chọn")}
            </button>
          )}
          <button
            onClick={() =>
              void attempt(async () => {
                const exports = await open({ directory: true, title: t("Chọn thư mục xuất") });
                if (exports) change({ exports });
              })
            }
          >
            {t("Chọn")}
          </button>
        </>,
      ),
    ],
    private: [],
    developer: settings.developer
      ? [
          toggle(
            t("Log chi tiết"),
            t("Ghi cả từng bước nhỏ, để lần lại chuyện gì xảy ra trước khi lỗi. Tắt thì chỉ ghi lỗi, cảnh báo và việc chính."),
            settings.logDetail,
            (logDetail) => change({ logDetail }),
          ),
          toggle(
            t("Giữ file LaTeX khi dựng lỗi"),
            t("Chép toàn bộ file của lần dựng PDF lỗi gần nhất vào thư mục log. Trong đó có nội dung tài liệu."),
            settings.keepLatex,
            (keepLatex) => change({ keepLatex }),
          ),
          toggle(t("Xem mã nguồn tài liệu"), t("Thêm “Xem mã nguồn” vào menu ⋯ của tài liệu, để thấy Markdown hoặc LaTeX."), settings.showCode, (showCode) =>
            change({ showCode }),
          ),
          toggle(t("Hiện khung bố cục"), t("Kẻ viền quanh mọi phần của giao diện, để tìm chỗ tràn hoặc lệch."), settings.outlines, (outlines) => change({ outlines })),
          row(
            t("Bộ đệm LaTeX"),
            t("Chuẩn bị lại LaTeX từ đầu, mất vài giây. Fuku tự làm việc này khi thấy bộ đệm hỏng."),
            <button
              disabled={renewing}
              onClick={() =>
                void attempt(async () => {
                  setRenewing(true);
                  await api.renewLatex().finally(() => setRenewing(false));
                  setDone(t("Đã chuẩn bị lại LaTeX."));
                })
              }
            >
              {renewing ? t("Đang làm…") : t("Chuẩn bị lại")}
            </button>,
          ),
          row(
            t("Thử giao diện"),
            t("Tạo một lỗi giả để xem log có ghi không, hoặc tải lại giao diện mà không đóng Fuku."),
            <>
              <button onClick={() => void Promise.reject(new Error("A test from the page for developers"))}>{t("Tạo lỗi thử")}</button>
              <button onClick={() => location.reload()}>{t("Tải lại")}</button>
            </>,
          ),
        ]
      : [],
    app: about
      ? [
          row(
            t("Phiên bản {0}", about.version),
            newer
              ? t("Đã có bản {0}.", newer.version)
              : asked.time
                ? t("Đang là bản mới nhất, kiểm tra lúc {0} {1}.", clock(asked.time / 1000), when(asked.time / 1000))
                : t("Chưa kiểm tra bản mới."),
            <>
              <button onClick={() => onNews(about)}>{t("Có gì mới")}</button>
              {newer ? (
                <button className="primary" onClick={() => onNews(newer)}>
                  {t("Xem bản {0}", newer.version)}
                </button>
              ) : (
                <button onClick={() => void lookForNewer()}>{t("Kiểm tra bản mới")}</button>
              )}
            </>,
          ),
          toggle(
            t("Báo khi có bản mới"),
            t("Mỗi lần mở và vài giờ một lần, Fuku hỏi GitHub về bản mới nhất. Không gửi gì ngoài số phiên bản đang dùng."),
            settings.updates,
            (updates) => change({ updates }),
          ),
          row(
            t("Thông tin hỗ trợ"),
            t("Phiên bản Fuku, hệ điều hành và loại AI đang dùng, để gửi cho người giúp bạn. Không có tên, đường dẫn, base URL hay API key."),
            <button
              onClick={() =>
                void attempt(async () => {
                  await copy(support());
                  setDone(t("Đã chép thông tin hỗ trợ."));
                })
              }
            >
              <Icon name="copy" /> {t("Chép")}
            </button>,
          ),
          row(
            t("Báo lỗi hoặc góp ý"),
            t("Mở GitHub với thông tin hỗ trợ điền sẵn. Cần tài khoản GitHub."),
            <button onClick={() => void attempt(() => api.openOwnPage("issues", `\n\n---\n${support()}`))}>
              <Icon name="share" /> {t("Mở GitHub")}
            </button>,
          ),
          toggle(t("Chế độ Developer"), t("Thêm trang Developer với log chi tiết và công cụ thử app, dành cho người tìm lỗi."), settings.developer, (developer) =>
            change({ developer }),
          ),
          row(
            t("Mã nguồn mở"),
            t("Giấy phép Apache-2.0. Fuku không có máy chủ riêng và không thu thập thông tin về bạn."),
            <>
              <button onClick={() => void attempt(() => api.openOwnPage("privacy"))}>{t("Quyền riêng tư")}</button>
              <button onClick={() => void attempt(() => api.openOwnPage("home"))}>{t("Mã nguồn")}</button>
            </>,
          ),
        ]
      : [],
    data: [
      ...(folder ? [row(t("Thư mục dự án"), folder, <button onClick={() => void attempt(() => api.openFolder(folder))}>{t("Mở")}</button>)] : []),
      ...(about ? [row(t("Dữ liệu của Fuku"), about.data, <button onClick={() => void attempt(() => api.openFolder(null))}>{t("Mở")}</button>)] : []),
      row(
        t("Chuyển cài đặt sang máy khác"),
        t("Gồm cài đặt, prompt đã lưu và phần Về bạn. Không có API key."),
        <>
          <button onClick={() => void importAll()}>{t("Nhập")}</button>
          <button onClick={() => void exportAll()}>{t("Xuất")}</button>
        </>,
      ),
      row(
        t("Cài đặt gốc"),
        t("Đưa mọi lựa chọn về như lúc mới cài. Tài khoản, tài liệu, cuộc trò chuyện, phần Về bạn và danh sách riêng tư giữ nguyên."),
        <Delete text={t("Đặt lại")} label={t("Đặt lại cài đặt")} sure={t("Đặt lại?")} onDelete={() => void reset()} />,
      ),
    ],
  };
  const words: Row[] = word
    ? [
        select(t("Font chữ"), t("Có sẵn trong mọi máy cài Word và đủ dấu tiếng Việt."), WORD_FONTS, word.font, (font) => style({ font })),
        choice(
          t("Cỡ chữ trong file"),
          [11, 12, 13, 14].map((one): [number, string] => [one, String(one)]),
          word.size,
          (size) => style({ size }),
          t("Đề mục và bảng tự đổi theo."),
        ),
        choice(
          t("Giãn dòng"),
          [
            [100, "1"],
            [120, "1,2"],
            [150, "1,5"],
          ],
          word.spacing,
          (spacing) => style({ spacing }),
        ),
        select(
          t("Lề trang"),
          t("Khổ A4."),
          [
            ["usual", t("Thông thường: trái 2,5 cm, phải 2 cm")],
            ["official", t("Văn bản hành chính: trái 3 cm, còn lại 2 cm")],
            ["narrow", t("Hẹp: 1,8 cm")],
          ],
          word.margins,
          (margins) => style({ margins }),
        ),
        toggle(t("Đánh số trang"), t("Ở giữa, cuối mỗi trang. Slide có số ở góc dưới bên phải."), word.numbers, (numbers) => style({ numbers })),
        row(
          "Header",
          t("Lặp lại trên mọi trang, ví dụ tên công ty. Trên slide thì nằm ở góc dưới bên trái."),
          <Typed label="Header" value={word.header} placeholder={t("Để trống nếu không cần")} onDone={(header) => style({ header })} />,
        ),
      ]
    : [];

  const slides: Row[] = word
    ? [
        select(t("Font của slide"), "", [["", t("Giống file Word ({0})", word.font)], ...WORD_FONTS], word.slide_font, (slide_font) => style({ slide_font })),
        row(
          t("Màu của slide"),
          t("Cho bìa, tiêu đề và đầu bảng. Màu quá nhạt được làm đậm hơn để chữ trắng vẫn rõ."),
          <Colours label={t("Màu của slide")} all={SLIDE_COLOURS} value={word.slide_color} free="#7c5cff" onPick={(slide_color) => style({ slide_color })} />,
        ),
      ]
    : [];

  const found = wanted.trim()
    ? (Object.keys(TABS) as Tab[])
        .map((one) => {
          const fits = ({ words }: Row) => fold(words).includes(fold(wanted.trim()));
          const own = [...rows[one], ...(one === "documents" ? [...words, ...slides] : [])];
          // Pages without rows are found by their name.
          return { tab: one, rows: own.filter(fits), named: own.length === 0 && fits({ words: `${TABS[one][0]} ${HINTS[one] ?? ""}`, show: null }) };
        })
        .filter((one) => one.rows.length > 0 || one.named)
    : null;
  const list = (all: Row[]) => all.length > 0 && <ul className="list options">{all.map((one) => one.show)}</ul>;
  const go = (next: Tab) => {
    setWanted("");
    setProblem("");
    setDone("");
    onTab(next);
  };

  return (
    <>
      <nav className="sidebar" aria-label={t("Nhóm cài đặt")}>
        <button className="link" onClick={onBack}>
          <Icon name="back" />
          <span>{t("Quay lại")}</span>
        </button>
        <input
          type="search"
          aria-label={t("Tìm trong cài đặt")}
          placeholder={t("Tìm trong cài đặt")}
          value={wanted}
          onChange={(event) => setWanted(event.target.value)}
        />
        <div className="history" role="tablist" aria-orientation="vertical">
          {GROUPS.filter(([, tabs]) => settings.developer || !tabs.includes("developer")).map(([group, tabs]) => (
            <section key={group}>
              <h2>{group}</h2>
              {tabs.map((one) => (
                <button key={one} className="link" role="tab" aria-selected={!found && one === tab} onClick={() => go(one)}>
                  <Icon name={TABS[one][1]} />
                  <span>{TABS[one][0]}</span>
                </button>
              ))}
            </section>
          ))}
        </div>
      </nav>
      <div className="stage">
        <main key={found ? "" : tab}>
          {children}
          {!found && tab === "connection" ? (
            <ConnectionScreen connections={connections} services={services} onChange={onConnections} />
          ) : (
            <div className="page settings">
              <header>
                {!found && tab === "app" && <Logo />}
                <h1>{found ? t("Kết quả tìm") : TABS[tab][0]}</h1>
              </header>
              {problem && <Problem onClose={() => setProblem("")}>{problem}</Problem>}
              {done && (
                <div className="notice good" role="status">
                  <div>{done}</div>
                </div>
              )}
              {found ? (
                <>
                  {found.map((one) => (
                    <section key={one.tab} className="group">
                      <div className="title">
                        <h2>{TABS[one.tab][0]}</h2>
                        <button className="quiet" onClick={() => go(one.tab)}>
                          {t("Mở trang")}
                        </button>
                      </div>
                      {list(one.rows)}
                    </section>
                  ))}
                  {found.length === 0 && <p className="muted">{t("Không có cài đặt nào như vậy.")}</p>}
                </>
              ) : (
                <>
                  {tab === "look" ? (
                    <>
                      <Sample />
                      <div className="title">
                        <div className="roles" role="tablist" aria-label={t("Phần của giao diện")}>
                          {named(PARTS).map(([one, name]) => (
                            <button key={one} role="tab" aria-selected={one === part} onClick={() => setPart(one)}>
                              {name}
                            </button>
                          ))}
                        </div>
                        <button className="quiet" onClick={() => change({ ...USUAL_LOOK, theme: USUAL.theme, zoom: USUAL.zoom })}>
                          {t("Đặt lại giao diện")}
                        </button>
                      </div>
                      {list(look[part])}
                    </>
                  ) : (
                    list(rows[tab])
                  )}
                  {tab === "documents" && words.length > 0 && (
                    <section className="group">
                      <h2>{t("Cách trình bày file Word")}</h2>
                      {list(words)}
                    </section>
                  )}
                  {tab === "documents" && slides.length > 0 && (
                    <section className="group">
                      <h2>{t("Cách trình bày slide PowerPoint")}</h2>
                      {list(slides)}
                    </section>
                  )}
                  {tab === "models" && (
                    <ModelsPage
                      connections={connections}
                      services={services}
                      hidden={settings.hidden}
                      onHide={(hidden) => change({ hidden })}
                      onConnect={() => go("connection")}
                    />
                  )}
                  {tab === "developer" && <LogView attempt={attempt} onDone={setDone} />}
                  {tab === "about" && preferences && <About preferences={preferences} onSave={onSave} />}
                  {tab === "usage" && <UsagePage settings={settings} onChange={change} onProblem={setProblem} onDone={setDone} />}
                  {tab === "private" && preferences && (
                    <PrivatePage folder={folder} value={preferences.private} onSave={(all) => onSave({ ...preferences, private: all })} />
                  )}
                </>
              )}
            </div>
          )}
        </main>
      </div>
    </>
  );
}

/** What pages without rows are about. */
const HINTS: Partial<Record<Tab, string>> = {
  connection: t("tài khoản provider API key đăng nhập Claude ChatGPT miễn phí"),
  models: t("bật tắt ẩn hiện model danh sách"),
  about: t("tên vai trò tổ chức mong muốn"),
  usage: t("token chi phí giá hạn mức thống kê ngân sách cảnh báo"),
  private: t("file riêng tư ẩn bí mật"),
};

const USUAL_PREFERENCES: Omit<Preferences, "about" | "private"> = {
  language,
  effort: null,
  compact: true,
  compact_at: 80,
  length: "usual",
  doubt: "usual",
  check: false,
  outline: false,
  awake: true,
  word: { font: "Times New Roman", size: 13, spacing: 120, margins: "usual", header: "", numbers: true, slide_font: "", slide_color: "#1f3a5f" },
};

/** Shows at once what a choice changes. */
const Sample = () => (
  <div className="sample" aria-hidden>
    <div className="thread">
      <div className="asked">
        <div className="bubble">{t("Viết yêu cầu đổi lịch khám")}</div>
      </div>
      <div className="answer">
        <div className="rich">
          <p>
            {t("Đã viết xong. Bệnh nhân đổi lịch trước giờ khám")} <strong>{t("24 giờ")}</strong>
            {t(", xem")} <a>{t("Quy định đặt lịch")}</a>.
          </p>
        </div>
      </div>
    </div>
    <div className="paper">
      <strong>{t("Yêu cầu đổi lịch")}</strong>
      {t("1. Phạm vi")}
      <br />
      {t("Bệnh nhân đổi được lịch khám của mình.")}
    </div>
  </div>
);

type ColoursProps = {
  label: string;
  /** What is stored, the name, and the colour as the page shows it, perhaps with another one for a dark window. */
  all: [string, string, string, string?][];
  value: string;
  /** Where the user starts with a colour of their own. */
  free: string;
  onPick: (colour: string) => void;
};

export function Colours({ label, all, value, free, onPick }: ColoursProps) {
  const known = all.some(([one]) => one === value);
  /** The user is still looking for a colour. */
  const [own, setOwn] = useState("");
  const pick = useRef(onPick);
  pick.current = onPick;
  useEffect(() => {
    if (!own) return;
    const wait = setTimeout(() => {
      setOwn("");
      pick.current(own);
    }, 200);
    return () => clearTimeout(wait);
  }, [own]);
  return (
    <div className="accents" role="radiogroup" aria-label={label}>
      {all.map(([one, name, light, dark = light]) => (
        <button
          key={one}
          role="radio"
          aria-checked={one === value}
          aria-label={name}
          title={name}
          style={{ "--own-light": light, "--own-dark": dark } as React.CSSProperties}
          onClick={() => onPick(one)}
        />
      ))}
      <input
        type="color"
        role="radio"
        aria-checked={!known && isColour(value)}
        aria-label={t("Màu riêng")}
        title={t("Màu riêng")}
        value={own || (!known && isColour(value) ? value : free)}
        onChange={(event) => setOwn(event.target.value)}
      />
    </div>
  );
}

/** A shortcut, which is changed by pressing the new one. */
function Keys({ label, keys, onChange }: { label: string; keys: string; onChange: (keys: string) => void }) {
  const [waiting, setWaiting] = useState(false);
  return (
    <button
      className="keys"
      aria-label={t("Đổi phím: {0}", label)}
      title={t("Bấm rồi nhấn phím mới")}
      onClick={() => setWaiting(true)}
      onBlur={() => setWaiting(false)}
      onKeyDown={(event) => {
        if (!waiting) return;
        event.preventDefault();
        event.stopPropagation();
        const next = keysOf(event);
        if (next) onChange(next);
        if (next || event.key === "Escape") setWaiting(false);
      }}
    >
      {waiting ? t("Nhấn phím mới…") : keysText(keys)}
    </button>
  );
}

/** A field that is saved when the user leaves it. */
function Typed({ label, value, placeholder, onDone }: { label: string; value: string; placeholder: string; onDone: (value: string) => void }) {
  const [text, setText] = useState(value);
  return (
    <input
      aria-label={label}
      placeholder={placeholder}
      maxLength={120}
      value={text}
      onChange={(event) => setText(event.target.value)}
      onBlur={() => text.trim() !== value && onDone(text.trim())}
      onKeyDown={(event) => event.key === "Enter" && !event.nativeEvent.isComposing && event.currentTarget.blur()}
    />
  );
}

/** Which files the AI may not see. */
