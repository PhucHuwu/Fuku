import { open } from "@tauri-apps/plugin-dialog";
import { useEffect, useState } from "react";
import { api, type AboutApp, type Connection, type Look, type Preferences, type Release, type Service } from "../api";
import { clock, exportName, fileName, fold, isNewer, keysOf, keysText, supportText, when, ZOOMS } from "../logic";
import { EFFORT_NAMES } from "../models";
import { loadPrompts, readPrompts, savePrompts, withPrompt } from "../prompts";
import { askGitHub, lastAsked } from "../release";
import { applySettings, askWhere, CHANGED, loadSettings, readSettings, ring, USUAL, type Act, type Settings } from "../settings";
import { copy, Delete, Icon, Problem, type IconName } from "../ui";
import { ConnectionScreen } from "./Connection";
import { ModelsPage } from "./Models";
import { About } from "./Personal";
import { UsagePage } from "./Usage";

const THEMES: [Settings["theme"], string][] = [
  ["system", "Theo máy tính"],
  ["light", "Sáng"],
  ["dark", "Tối"],
];
const ACCENTS: [Settings["accent"], string][] = [
  ["blue", "Xanh dương"],
  ["violet", "Tím"],
  ["green", "Xanh lá"],
  ["orange", "Cam"],
  ["pink", "Hồng"],
];
const SIZES = ["Nhỏ", "Vừa", "Lớn", "Rất lớn"].map((name, index): [number, string] => [ZOOMS[index]!, name]);
const EFFORTS: [Preferences["effort"], string][] = [
  [null, "Tự động"],
  ["low", EFFORT_NAMES.low[0]],
  ["medium", EFFORT_NAMES.medium[0]],
  ["high", EFFORT_NAMES.high[0]],
  ["xhigh", EFFORT_NAMES.xhigh[0]],
  ["max", EFFORT_NAMES.max[0]],
];
const NAMES: [string, string][] = [
  ["{name}", "Tên tài liệu"],
  ["{name} v{version}", "Tên và số bản"],
  ["{name} {date}", "Tên và ngày xuất"],
  ["{project} - {name} v{version}", "Dự án, tên và số bản"],
];
const ACTS: [Act, string][] = [
  ["search", "Tìm trong cả dự án"],
  ["find", "Tìm trong phần đang xem"],
  ["new", "Cuộc trò chuyện mới"],
  ["sidebar", "Ẩn hoặc hiện thanh bên"],
  ["preview", "Ẩn hoặc hiện tài liệu bên phải"],
  ["expand", "Mở rộng khung xem tài liệu"],
  ["settings", "Cài đặt"],
];
const KEYS: [string, string][] = [
  ["/", "Chọn skill hoặc prompt, khi ô nhập đang trống"],
  ["↑ và ↓", "Gọi lại tin nhắn đã gửi, khi ô nhập đang trống"],
  ["Esc hai lần", "Dừng AI đang trả lời"],
  ["@", "Nhắc tới một file hoặc tài liệu"],
  ["Shift + Enter", "Xuống dòng"],
  ["Ctrl + và Ctrl −", "Phóng to, thu nhỏ chữ. Ctrl + 0 để về cỡ vừa"],
  ["F3 và Shift + F3", "Tới chỗ tìm thấy sau hoặc trước"],
  ["Ctrl + V", "Dán ảnh chụp màn hình vào tin nhắn"],
  ["Chuột phải", "Việc với tin nhắn, cuộc trò chuyện, tài liệu"],
];

export const TABS = {
  general: ["Chung", "settings"],
  look: ["Giao diện", "look"],
  chat: ["Trò chuyện", "talk"],
  keys: ["Phím tắt", "keyboard"],
  app: ["Về Fuku", "info"],
  connection: ["Kết nối AI", "connect"],
  models: ["Model", "model"],
  work: ["Cách AI làm việc", "effort"],
  about: ["Về bạn", "person"],
  usage: ["Mức sử dụng", "usage"],
  documents: ["Tài liệu", "document"],
  private: ["Riêng tư", "private"],
  data: ["Dữ liệu", "data"],
} satisfies Record<string, [string, IconName]>;
export type Tab = keyof typeof TABS;

const GROUPS: [string, Tab[]][] = [
  ["Ứng dụng", ["general", "look", "chat", "keys", "app"]],
  ["AI", ["connection", "models", "work", "about", "usage"]],
  ["Tài liệu và dữ liệu", ["documents", "private", "data"]],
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
  const [wanted, setWanted] = useState("");
  const [asked, setAsked] = useState(lastAsked);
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

  const exportAll = () =>
    attempt(async () => {
      const file = await askWhere("Cài đặt Fuku.json", "Cài đặt Fuku");
      if (!file) return;
      await api.exportSettings(file, { settings, requests: loadPrompts(), preferences });
      setDone(`Đã lưu ${fileName(file)}.`);
    });
  const importAll = () =>
    attempt(async () => {
      const file = await open({ title: "Chọn file cài đặt", filters: [{ name: "Cài đặt Fuku", extensions: ["json"] }] });
      if (!file) return;
      const kept = (await api.importSettings(file)) as { settings?: unknown; requests?: unknown; preferences?: Preferences } | null;
      if (!kept?.settings) throw "File này không phải cài đặt của Fuku.";
      // A file of an earlier version does not have everything.
      if (kept.preferences && !(await onSave({ ...preferences, ...kept.preferences }))) return;
      savePrompts(readPrompts(kept.requests).reduceRight((all, one) => withPrompt(all, one), loadPrompts()));
      replace(readSettings(kept.settings));
      setDone("Đã nhập cài đặt.");
    });
  const reset = () =>
    attempt(async () => {
      replace(USUAL);
      if (preferences) await onSave({ ...USUAL_PREFERENCES, about: preferences.about, private: preferences.private });
      setDone("Đã đặt lại cài đặt.");
    });

  const newer = about && asked.found && isNewer(asked.found.version, about.version) ? asked.found : null;
  const look = () =>
    attempt(async () => {
      onNewer(await askGitHub());
      setAsked(lastAsked());
    });
  const support = () => supportText(about!, connections[0], services, { width: innerWidth, height: innerHeight, zoom: settings.zoom });

  const word = preferences?.word;
  const style = (next: Partial<Look>) => word && prefer({ word: { ...word, ...next } });
  const example = exportName(settings.exportName, "SRS.docx", 3, folder ? fileName(folder) : "Dự án");

  const rows: Record<Tab, Row[]> = {
    general: [
      toggle("Mở lại dự án gần nhất", "Khi bật Fuku, bạn vào thẳng dự án đang làm dở.", settings.reopen, (reopen) => change({ reopen })),
      toggle("Mở lại đúng chỗ đang làm", "Cuộc trò chuyện và tài liệu xem lần cuối của dự án hiện lại. Tắt thì bắt đầu cuộc trò chuyện mới.", settings.resume, (resume) =>
        change({ resume }),
      ),
      toggle("Giữ bản nháp", "Tin nhắn chưa gửi và chỗ sửa tài liệu chưa lưu vẫn còn khi mở lại Fuku. Chỉ nằm trên máy này.", settings.drafts, (drafts) =>
        change({ drafts }),
      ),
      toggle("Hiện thông báo khi AI làm xong", "Khi bạn đang ở cửa sổ khác. Bấm vào thông báo để mở cuộc trò chuyện.", settings.toast, (toast) => change({ toast })),
      toggle("Nhấp nháy khi AI làm xong", "Biểu tượng Fuku trên thanh tác vụ nhấp nháy nếu bạn đang ở cửa sổ khác.", settings.notify, (notify) => change({ notify })),
      toggle("Phát tiếng khi AI làm xong", "Hai nốt ngắn, kể cả khi bạn đang ở Fuku.", settings.sound, (sound) => {
        change({ sound });
        if (sound) ring();
      }),
      ...(preferences
        ? [toggle("Giữ máy thức khi AI đang làm", "Máy không tự ngủ giữa chừng. Màn hình vẫn tắt như bình thường.", preferences.awake, (awake) => prefer({ awake }))]
        : []),
    ],
    look: [
      choice("Màu nền", THEMES, settings.theme, (theme) => change({ theme })),
      row(
        "Màu nhấn",
        "Màu của liên kết, nút đang bật và chỗ đang chọn.",
        <div className="accents" role="radiogroup" aria-label="Màu nhấn">
          {ACCENTS.map(([one, name]) => (
            <button
              key={one}
              role="radio"
              aria-checked={one === settings.accent}
              aria-label={name}
              title={name}
              data-accent={one}
              onClick={() => change({ accent: one })}
            />
          ))}
        </div>,
      ),
      choice("Cỡ chữ", SIZES, settings.zoom, (zoom) => change({ zoom })),
      toggle("Khung trò chuyện rộng", "Hợp với màn hình lớn và câu trả lời có nhiều bảng.", settings.broad, (broad) => change({ broad })),
      toggle("Giảm chuyển động", "Tắt các hiệu ứng trượt, xoay, nhấp nháy.", settings.still, (still) => change({ still })),
    ],
    chat: [
      choice(
        "Phím gửi tin nhắn",
        [
          [true, "Enter"],
          [false, "Ctrl + Enter"],
        ],
        settings.enter,
        (enter) => change({ enter }),
        settings.enter ? "Shift + Enter để xuống dòng." : "Enter để xuống dòng.",
      ),
      choice(
        "Gửi khi AI đang làm",
        [
          [false, "Xếp hàng"],
          [true, "Dừng và gửi ngay"],
        ],
        settings.interrupt,
        (interrupt) => change({ interrupt }),
        settings.interrupt ? "AI dừng việc đang làm để làm theo tin mới." : "Tin mới chờ tới khi AI làm xong việc đang làm.",
      ),
      toggle("Tự mở tài liệu AI đang viết", "Tài liệu hiện ở bên phải ngay khi AI bắt đầu viết.", settings.follow, (follow) => change({ follow })),
      toggle("Hiện sẵn từng bước AI làm", "Thấy ngay AI đọc file nào, tìm gì, không cần bấm mở.", settings.steps, (steps) => change({ steps })),
      toggle("Gợi ý bước tiếp theo", "Sau khi viết xong tài liệu, Fuku gợi ý việc hay làm tiếp. Bấm vào thì câu yêu cầu nằm sẵn trong ô nhập.", settings.next, (next) =>
        change({ next }),
      ),
      toggle("Hiện số token dưới câu trả lời", "Input, output của mỗi câu trả lời và mất bao lâu.", settings.spent, (spent) => change({ spent })),
      toggle(
        "Đoạn dán dài thành file",
        "Dán hơn 2.500 ký tự thì Fuku đính kèm thành file, để tin nhắn gọn và AI dẫn nguồn được tới từng đoạn.",
        settings.longAsFile,
        (longAsFile) => change({ longAsFile }),
      ),
      toggle("Kiểm tra chính tả khi gõ", "Gạch chân từ lạ. Chỉ có ích khi máy đã cài từ điển tiếng Việt.", settings.spelling, (spelling) => change({ spelling })),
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
                aria-label={`Trả lại phím gốc: ${text}`}
                title="Trả lại phím gốc"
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
                setProblem(taken ? `${keysText(keys)} đang dùng cho “${taken[1]}”. Hãy chọn phím khác.` : "");
                if (!taken) change({ keys: { ...settings.keys, [act]: keys } });
              }}
            />
          </>,
        ),
      ),
      ...[...KEYS, [settings.enter ? "Enter" : "Ctrl + Enter", "Gửi tin nhắn"] as const].map(([keys, text]) => row(text, "", <kbd>{keys}</kbd>)),
    ],
    connection: [],
    models: [],
    work: preferences
      ? [
          choice("Effort", EFFORTS, preferences.effort, (effort) => prefer({ effort }), "Model không có mức này thì dùng mức thấp hơn gần nhất."),
          choice<Preferences["length"]>(
            "Độ dài câu trả lời",
            [
              ["short", "Ngắn"],
              ["usual", "Vừa"],
              ["long", "Chi tiết"],
            ],
            preferences.length,
            (length) => prefer({ length }),
            "Chỉ áp dụng cho khung chat, không đổi độ dài tài liệu.",
          ),
          choice<Preferences["doubt"]>(
            "Khi chưa rõ yêu cầu",
            [
              ["ask", "Luôn hỏi"],
              ["usual", "Hỏi điều quan trọng"],
              ["assume", "Tự giả định"],
            ],
            preferences.doubt,
            (doubt) => prefer({ doubt }),
            preferences.doubt === "assume" ? "AI ghi rõ chỗ nào là giả định để bạn xem lại." : "",
          ),
          toggle("Tự kiểm tra tài liệu sau khi viết", "AI soát lỗi và sửa trước khi báo xong. Lâu và tốn hơn một chút.", preferences.check, (check) => prefer({ check })),
          toggle("Tự thu gọn hội thoại dài", "AI tóm tắt phần cũ để còn chỗ làm tiếp.", preferences.compact, (compact) => prefer({ compact })),
          ...(preferences.compact
            ? [
                choice(
                  "Thu gọn khi context đầy",
                  [60, 70, 80, 90].map((one): [number, string] => [one, `${one}%`]),
                  preferences.compact_at,
                  (compact_at) => prefer({ compact_at }),
                  "Sớm thì đỡ tốn, muộn thì AI nhớ được nhiều chi tiết hơn.",
                ),
              ]
            : []),
        ]
      : [],
    about: [],
    usage: [],
    documents: [
      toggle(
        "Dự án mới dùng chế độ Chuyên nghiệp",
        "Tài liệu viết bằng LaTeX và xuất ra PDF. Từng dự án vẫn đổi được ở ô nhập tin nhắn.",
        settings.professional,
        (professional) => change({ professional }),
      ),
      toggle("Xuất kèm nguồn", "File Word, Excel, PDF có ghi chú cho biết mỗi ý lấy từ đâu.", settings.sources, (sources) => change({ sources })),
      toggle("Mở file sau khi xuất", "Mở luôn bằng Word, Excel hoặc trình đọc PDF của máy.", settings.openAfter, (openAfter) => change({ openAfter })),
      select("Tên file khi xuất", `Ví dụ: ${example}`, NAMES, settings.exportName, (exportName) => change({ exportName })),
      row(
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
      ),
    ],
    private: [],
    app: about
      ? [
          row(
            `Phiên bản ${about.version}`,
            newer
              ? `Đã có bản ${newer.version}.`
              : asked.time
                ? `Đang là bản mới nhất, kiểm tra lúc ${clock(asked.time / 1000)} ${when(asked.time / 1000)}.`
                : "Chưa kiểm tra bản mới.",
            <>
              <button onClick={() => onNews(about)}>Có gì mới</button>
              {newer ? (
                <button className="primary" onClick={() => onNews(newer)}>
                  Xem bản {newer.version}
                </button>
              ) : (
                <button onClick={() => void look()}>Kiểm tra bản mới</button>
              )}
            </>,
          ),
          toggle("Báo khi có bản mới", "Mỗi ngày một lần, Fuku hỏi GitHub về bản mới nhất. Không gửi gì ngoài số phiên bản đang dùng.", settings.updates, (updates) =>
            change({ updates }),
          ),
          row(
            "Thông tin hỗ trợ",
            "Phiên bản Fuku, Windows và loại AI đang dùng, để gửi cho người giúp bạn. Không có tên, đường dẫn, base URL hay API key.",
            <button
              onClick={() =>
                void attempt(async () => {
                  await copy(support());
                  setDone("Đã chép thông tin hỗ trợ.");
                })
              }
            >
              <Icon name="copy" /> Chép
            </button>,
          ),
          row(
            "Báo lỗi hoặc góp ý",
            "Mở GitHub với thông tin hỗ trợ điền sẵn. Cần tài khoản GitHub.",
            <button onClick={() => void attempt(() => api.openOwnPage("issues", `\n\n---\n${support()}`))}>
              <Icon name="share" /> Mở GitHub
            </button>,
          ),
          row(
            "Mã nguồn mở",
            "Giấy phép Apache-2.0. Fuku không có máy chủ riêng và không thu thập thông tin về bạn.",
            <>
              <button onClick={() => void attempt(() => api.openOwnPage("privacy"))}>Quyền riêng tư</button>
              <button onClick={() => void attempt(() => api.openOwnPage("home"))}>Mã nguồn</button>
            </>,
          ),
        ]
      : [],
    data: [
      ...(folder ? [row("Thư mục dự án", folder, <button onClick={() => void attempt(() => api.openFolder(folder))}>Mở</button>)] : []),
      ...(about ? [row("Dữ liệu của Fuku", about.data, <button onClick={() => void attempt(() => api.openFolder(null))}>Mở</button>)] : []),
      row(
        "Chuyển cài đặt sang máy khác",
        "Gồm cài đặt, prompt đã lưu và phần Về bạn. Không có API key.",
        <>
          <button onClick={() => void importAll()}>Nhập</button>
          <button onClick={() => void exportAll()}>Xuất</button>
        </>,
      ),
      row(
        "Cài đặt gốc",
        "Đưa mọi lựa chọn về như lúc mới cài. Tài khoản, tài liệu, cuộc trò chuyện, phần Về bạn và danh sách riêng tư giữ nguyên.",
        <Delete text="Đặt lại" label="Đặt lại cài đặt" sure="Đặt lại?" onDelete={() => void reset()} />,
      ),
    ],
  };
  const words: Row[] = word
    ? [
        select(
          "Font chữ",
          "Có sẵn trong mọi máy cài Word và đủ dấu tiếng Việt.",
          ["Times New Roman", "Arial", "Calibri"].map((one): [string, string] => [one, one]),
          word.font,
          (font) => style({ font }),
        ),
        choice(
          "Cỡ chữ trong file",
          [11, 12, 13, 14].map((one): [number, string] => [one, String(one)]),
          word.size,
          (size) => style({ size }),
          "Đề mục và bảng tự đổi theo.",
        ),
        choice(
          "Giãn dòng",
          [
            [100, "1"],
            [120, "1,2"],
            [150, "1,5"],
          ],
          word.spacing,
          (spacing) => style({ spacing }),
        ),
        select(
          "Lề trang",
          "Khổ A4.",
          [
            ["usual", "Thông thường: trái 2,5 cm, phải 2 cm"],
            ["official", "Văn bản hành chính: trái 3 cm, còn lại 2 cm"],
            ["narrow", "Hẹp: 1,8 cm"],
          ],
          word.margins,
          (margins) => style({ margins }),
        ),
        toggle("Đánh số trang", "Số trang ở giữa, cuối mỗi trang.", word.numbers, (numbers) => style({ numbers })),
        row(
          "Header",
          "Lặp lại trên mọi trang, ví dụ tên công ty.",
          <Typed label="Header" value={word.header} placeholder="Để trống nếu không cần" onDone={(header) => style({ header })} />,
        ),
      ]
    : [];

  const found = wanted.trim()
    ? (Object.keys(TABS) as Tab[])
        .map((one) => {
          const fits = ({ words }: Row) => fold(words).includes(fold(wanted.trim()));
          const own = [...rows[one], ...(one === "documents" ? words : [])];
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
      <nav className="sidebar" aria-label="Nhóm cài đặt">
        <button className="link" onClick={onBack}>
          <Icon name="back" />
          <span>Quay lại</span>
        </button>
        <input type="search" aria-label="Tìm trong cài đặt" placeholder="Tìm trong cài đặt" value={wanted} onChange={(event) => setWanted(event.target.value)} />
        <div className="history" role="tablist" aria-orientation="vertical">
          {GROUPS.map(([group, tabs]) => (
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
              <h1>{found ? "Kết quả tìm" : TABS[tab][0]}</h1>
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
                          Mở trang
                        </button>
                      </div>
                      {list(one.rows)}
                    </section>
                  ))}
                  {found.length === 0 && <p className="muted">Không có cài đặt nào như vậy.</p>}
                </>
              ) : (
                <>
                  {list(rows[tab])}
                  {tab === "documents" && words.length > 0 && (
                    <section className="group">
                      <h2>Cách trình bày file Word</h2>
                      {list(words)}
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
                  {tab === "about" && preferences && <About preferences={preferences} onSave={onSave} />}
                  {tab === "usage" && <UsagePage settings={settings} onChange={change} onProblem={setProblem} onDone={setDone} />}
                  {tab === "private" && preferences && <Private value={preferences.private} onSave={(all) => onSave({ ...preferences, private: all })} />}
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
  connection: "tài khoản provider API key đăng nhập Claude ChatGPT miễn phí",
  models: "bật tắt ẩn hiện model danh sách",
  about: "tên vai trò tổ chức mong muốn",
  usage: "token chi phí giá hạn mức thống kê ngân sách cảnh báo",
  private: "file riêng tư ẩn bí mật",
};

const USUAL_PREFERENCES: Omit<Preferences, "about" | "private"> = {
  effort: null,
  compact: true,
  compact_at: 80,
  length: "usual",
  doubt: "usual",
  check: false,
  awake: true,
  word: { font: "Times New Roman", size: 13, spacing: 120, margins: "usual", header: "", numbers: true },
};

/** A shortcut, which is changed by pressing the new one. */
function Keys({ label, keys, onChange }: { label: string; keys: string; onChange: (keys: string) => void }) {
  const [waiting, setWaiting] = useState(false);
  return (
    <button
      className="keys"
      aria-label={`Đổi phím: ${label}`}
      title="Bấm rồi nhấn phím mới"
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
      {waiting ? "Nhấn phím mới…" : keysText(keys)}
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
function Private({ value, onSave }: { value: string[]; onSave: (all: string[]) => Promise<boolean> }) {
  const [text, setText] = useState(value.join("\n"));
  const [saved, setSaved] = useState(false);
  const all = text
    .split("\n")
    .map((line) => line.trim())
    .filter(Boolean);
  const same = all.join("\n") === value.join("\n");
  return (
    <form
      className="card form"
      onSubmit={(event) => {
        event.preventDefault();
        void onSave(all).then(setSaved);
      }}
    >
      <label>
        File và thư mục AI không được xem
        <textarea
          rows={6}
          placeholder={"Hợp đồng\nBảng lương*.xlsx\n*.key"}
          value={text}
          onChange={(event) => {
            setSaved(false);
            setText(event.target.value);
          }}
        />
        <span className="muted">
          Mỗi dòng một tên file hoặc thư mục, áp dụng cho mọi dự án. Dấu * thay cho chữ bất kỳ, không phân biệt hoa thường và dấu. AI không thấy, không tìm và không mở
          được những file này.
        </span>
      </label>
      <div className="actions">
        <button className="primary" disabled={same}>
          Lưu danh sách
        </button>
        {saved && same && <span className="muted">Đã lưu. AI áp dụng từ tin nhắn tiếp theo.</span>}
      </div>
    </form>
  );
}
