// The cover of a finished file, or the Word, Excel or PowerPoint file of a company that it is to look like, and what stands there.
import { t } from "../i18n";
import { open } from "@tauri-apps/plugin-dialog";
import { useCallback, useEffect, useRef, useState } from "react";
import {
  api,
  type Behind,
  type ChangeLine,
  type FactRole,
  type Front,
  type NewFront,
  type Scene,
  type ShownFront,
  type WordChoice,
  type WordChoices,
  type WordSpot,
} from "../api";
import { Tabs } from "../shelf";
import { Bubble, Delete, Dialog, FileIcon, Growing, Icon, Picture, Problem, Spinner, useDropped } from "../ui";
import { Cells } from "./Cells";
import { Pages, type Pointed } from "./Pages";
import { Pdf } from "./Pdf";
import { wayBack } from "./Returned";
import { Colours, SLIDE_COLOURS } from "./Settings";
import { Faces } from "./Slides";

type Props = {
  folder: string;
  name: string;
  /** With the way back if the document has a new version. */
  onSaved: (back: (() => Promise<unknown>) | null, exporting: boolean) => void;
  onClose: () => void;
};

const FACTS: Record<FactRole, string> = {
  title: t("Tên tài liệu"),
  code: t("Mã tài liệu"),
  version: t("Phiên bản"),
  date: t("Ngày"),
  status: t("Trạng thái"),
  author: t("Người viết"),
  reviewer: t("Người review"),
  approver: t("Người duyệt"),
  project: t("Tên dự án"),
  projectCode: t("Mã dự án"),
  customer: t("Khách hàng"),
  company: t("Công ty"),
};
const ALL = Object.keys(FACTS) as FactRole[];
/** A project has these only once. */
const SHARED: FactRole[] = ["project", "projectCode", "customer", "company"];

const DESIGNS = [
  { id: "", name: t("Không có bìa"), about: t("Tài liệu bắt đầu ngay bằng tên và nội dung.") },
  { id: "plain", name: t("Cơ bản"), about: t("Logo, tên và thông tin ở giữa trang.") },
  { id: "modern", name: t("Hiện đại"), about: t("Mảng màu lớn chạy hết chiều ngang trang.") },
  { id: "official", name: t("Hành chính"), about: t("Khung viền, quốc hiệu và tiêu ngữ.") },
];
const [, ...COVERS] = DESIGNS;
const isOwn = (design: string) => DESIGNS.some(({ id }) => id === design);

type Tab = "facts" | "changes" | "look";
const NOTHING: WordChoices = { texts: {}, start: null, contents: null };
const DRAWN = ["png", "jpg", "jpeg"];
const WORD = { name: "Word", ends: ["docx", "dotx", "docm", "dotm"] };
const EXCEL = { name: "Excel", ends: ["xlsx", "xltx", "xlsm"] };
const POWERPOINT = { name: "PowerPoint", ends: ["pptx", "potx", "pptm", "potm"] };
const ending = (file: string) => file.split(".").at(-1)!.toLowerCase();

type Kind = {
  name: string;
  title: string;
  /** What a file has to be that shows how such a document is to look. */
  sample: typeof WORD;
  designs: typeof DESIGNS;
  everywhere: string;
};
const FILES: Record<string, Kind> = {
  docx: { name: "Word", title: t("Bìa và mẫu Word"), sample: WORD, designs: DESIGNS, everywhere: t("Dùng cho mọi tài liệu Word của dự án") },
  xlsx: {
    name: "Excel",
    title: t("Mẫu Excel của công ty"),
    sample: EXCEL,
    // Workbooks have no cover of their own.
    designs: [{ id: "", name: t("Kiểu của Fuku"), about: t("Mỗi mục là một sheet, có bộ lọc và nhóm dòng.") }],
    everywhere: t("Dùng cho mọi file test case của dự án"),
  },
  pptx: {
    name: "PowerPoint",
    title: t("Mẫu PowerPoint của công ty"),
    sample: POWERPOINT,
    designs: [{ id: "", name: t("Kiểu của Fuku"), about: t("Màu, font và chân slide lấy từ Cài đặt.") }],
    everywhere: t("Dùng cho mọi bài trình chiếu của dự án"),
  },
  pdf: {
    name: "PDF",
    title: t("Bìa và mẫu trình bày"),
    sample: WORD,
    designs: [{ id: "", name: t("Kiểu của Fuku"), about: t("Trang bìa, header, footer và bảng theo kiểu chuyên nghiệp của Fuku.") }, ...COVERS],
    everywhere: t("Dùng cho mọi tài liệu PDF của dự án"),
  },
};

/** What slides are for. Each has a layout in the file of a company. */
const SCENES: [Scene, string][] = [
  ["cover", t("Slide bìa")],
  ["chapter", t("Slide mở chương")],
  ["content", t("Slide chữ")],
  ["open", t("Slide có bảng, hình, cột")],
];

/** A cover in small. `print` is that of documents in LaTeX. */
function Mini({ design, color }: { design: string; color: string }) {
  return (
    <svg className="mini" viewBox="0 0 26 36" aria-hidden="true">
      <rect x="0.5" y="0.5" width="25" height="35" rx="1.5" fill="#fff" stroke="#0003" />
      {design === "" && <path d="M5 7h12M5 12h16M5 16h16M5 20h13M5 25h16M5 29h10" stroke="#9aa1ab" strokeWidth="1.3" />}
      {design === "print" && (
        <>
          <path d="M9 5.5h8" stroke="#9aa1ab" strokeWidth="1.4" />
          <path d="M6 14h14" stroke={color} strokeWidth="2.4" />
          <path d="M10 18h6" stroke="#9aa1ab" strokeWidth="0.8" />
          <path d="M7 22.5h4M7 25.5h4M7 28.5h4" stroke="#555" strokeWidth="1.2" />
          <path d="M12.5 22.5h7M12.5 25.5h5M12.5 28.5h6" stroke="#9aa1ab" strokeWidth="1.2" />
        </>
      )}
      {design === "plain" && (
        <>
          <circle cx="13" cy="7" r="2" fill="#9aa1ab" />
          <path d="M6 15.5h14" stroke={color} strokeWidth="2.4" />
          <path d="M9 19h8M7 26h12M7 29h12" stroke="#9aa1ab" strokeWidth="1.2" />
        </>
      )}
      {design === "modern" && (
        <>
          <path d="M0.6 9h24.8v12H0.6z" fill={color} />
          <path d="M0.6 21h24.8v5.5H0.6z" fill={color} opacity="0.16" />
          <path d="M4 15.5h13" stroke="#fff" strokeWidth="2.2" />
          <path d="M4 18.5h8M4 23.8h5M12 23.8h5" stroke="#fff" strokeWidth="1.1" />
          <path d="M4 5h6" stroke="#9aa1ab" strokeWidth="1.6" />
        </>
      )}
      {design === "official" && (
        <>
          <rect x="3" y="3" width="20" height="30" fill="none" stroke="#333" strokeWidth="1.1" />
          <path d="M8 7.5h10M10 10h6" stroke="#9aa1ab" strokeWidth="1.1" />
          <path d="M7 17.5h12M9 20.5h8" stroke="#333" strokeWidth="1.9" />
          <path d="M10 29.5h6" stroke="#9aa1ab" strokeWidth="1.1" />
        </>
      )}
    </svg>
  );
}

export function Cover({ folder, name, onSaved, onClose }: Props) {
  const excel = name.endsWith(".xlsx");
  const pdf = name.endsWith(".pdf");
  const slides = name.endsWith(".pptx");
  /** Neither has a cover that Fuku makes, or a place for a logo. */
  const bare = excel || slides;
  const { title, sample, designs, ...kind } = FILES[ending(name)]!;
  const [front, setFront] = useState<Front | null>(null);
  const [own, setOwn] = useState<NewFront | null>(null);
  const [shown, setShown] = useState<ShownFront | null>(null);
  const [tab, setTab] = useState<Tab>("facts");
  const [pointed, setPointed] = useState<Pointed | null>(null);
  const [problem, setProblem] = useState("");
  const [saving, setSaving] = useState(false);
  const before = useRef("");
  const attempt = async (work: () => Promise<unknown>) => {
    try {
      setProblem("");
      await work();
    } catch (error) {
      setProblem(String(error));
    }
  };
  useEffect(
    () =>
      void attempt(async () => {
        const front = await api.front(folder, name);
        const { chosen, everywhere, values, changes, templates } = front;
        const choices = templates.find(({ name }) => name === chosen.design)?.choices ?? NOTHING;
        const own = { chosen, everywhere, values, changes, choices };
        before.current = JSON.stringify(own);
        setFront(front);
        setOwn(own);
      }),
    [folder, name],
  );
  useEffect(() => {
    if (!own) return;
    let late = false;
    const look = async () => {
      try {
        const found = await api.showFront(folder, name, own);
        if (late) return;
        setShown(found);
        setProblem("");
      } catch (error) {
        if (!late) setProblem(String(error));
      }
    };
    const wait = setTimeout(() => void look(), shown ? 220 : 0);
    return () => {
      late = true;
      clearTimeout(wait);
    };
  }, [own]);

  const add = (file: string) =>
    attempt(async () => {
      const added = await api.addTemplate(folder, file);
      setFront((front) => front && { ...front, templates: [...front.templates.filter(({ name }) => name !== added.name), added] });
      setOwn((own) => own && { ...own, chosen: { ...own.chosen, design: added.name }, choices: added.choices });
    });
  const draw = (file: string) =>
    attempt(async () => {
      const logo = await api.attach(folder, file);
      setOwn((own) => own && { ...own, chosen: { ...own.chosen, logo } });
    });
  const dropping = useDropped((files) => {
    const [template, picture] = [sample.ends, bare ? [] : DRAWN].map((ends) => files.find((file) => ends.includes(ending(file))));
    if (template) void add(template);
    else if (picture) void draw(picture);
    else if (slides) setProblem(t("Chỉ thả được file PowerPoint (.pptx, .potx) làm mẫu."));
    else setProblem(excel ? t("Chỉ thả được file Excel (.xlsx, .xltx) làm mẫu.") : t("Chỉ thả được file Word (.docx, .dotx) làm mẫu hoặc ảnh (.png, .jpg) làm logo."));
  });

  const made = shown?.pdf ?? null;
  const pages = useCallback(async () => ({ pdf: made }), [made]);

  if (!front || !own) {
    return (
      <Dialog title={title} onClose={onClose}>
        {problem ? (
          <Problem>{problem}</Problem>
        ) : (
          <p className="loading">
            <Spinner /> {t("Đang mở…")}
          </p>
        )}
      </Dialog>
    );
  }

  const { chosen, values, choices } = own;
  const company = !isOwn(chosen.design);
  const change = (more: Partial<NewFront>) => setOwn({ ...own, ...more });
  const dress = (more: Partial<Front["chosen"]>) => change({ chosen: { ...chosen, ...more } });
  const say = (role: FactRole, text: string) => change({ values: { ...values, [role]: text } });
  const pick = (design: string) => {
    if (design === chosen.design) return;
    // What the user has said about a file stays while they look at another one.
    const templates = front.templates.map((one) => (one.name === chosen.design ? { ...one, choices } : one));
    setFront({ ...front, templates });
    setPointed(null);
    change({ chosen: { ...chosen, design }, choices: templates.find(({ name }) => name === design)?.choices ?? NOTHING });
  };
  const forget = (design: string) =>
    attempt(async () => {
      await api.deleteTemplate(folder, design);
      setFront({ ...front, templates: front.templates.filter(({ name }) => name !== design) });
      if (design === chosen.design) change({ chosen: { ...chosen, design: "" }, choices: NOTHING });
    });
  const choose = (role: "template" | "logo") =>
    attempt(async () => {
      const template = role === "template";
      const file = await open(
        template
          ? { title: t("Chọn file {0} của công ty", sample.name), filters: [{ name: sample.name, extensions: sample.ends }] }
          : { title: t("Chọn logo"), filters: [{ name: t("Ảnh"), extensions: DRAWN }] },
      );
      if (file) await (template ? add(file) : draw(file));
    });
  /** It has the cover that stands in the text. */
  const printed = pdf && chosen.design === "";
  /** Whether there is anything to say about it. */
  const covered = !slides && (printed || chosen.design !== "");
  const roles = company || printed ? ALL.filter((role) => shown?.roles.includes(role)) : ALL;
  const lines = own.changes ?? shown?.history ?? [];
  const changed = JSON.stringify(own) !== before.current;
  /** What stands in the text is changed there, too. */
  const rewrites =
    front.written.some((role) => (values[role] ?? "").trim() !== (front.values[role] ?? "").trim()) ||
    (front.history && JSON.stringify(own.changes) !== JSON.stringify(front.changes));
  const save = (exporting: boolean) =>
    attempt(async () => {
      setSaving(true);
      try {
        const back = rewrites ? await wayBack(folder, name) : null;
        const rewritten = changed && (await api.saveFront(folder, name, own));
        onSaved(rewritten ? back : null, exporting);
      } finally {
        setSaving(false);
      }
    });
  const label = (spot: WordSpot) => (spot.role ? FACTS[spot.role] : t("Chữ của file mẫu"));
  const fact = (role: FactRole) => (
    <label key={role}>
      <span>{FACTS[role]}</span>
      <input value={values[role] ?? ""} placeholder={role === "status" ? t("Bản nháp") : ""} spellCheck={false} onChange={(event) => say(role, event.target.value)} />
    </label>
  );
  const alone = roles.filter((role) => !SHARED.includes(role));
  const shared = roles.filter((role) => SHARED.includes(role));

  return (
    <Dialog title={title} steady={changed} onClose={onClose}>
      <div className={dropping ? "dressing dropping" : "dressing"}>
        <div className="covers">
          <div className="groups" role="radiogroup" aria-label={t("Bìa")}>
            {designs.map(({ id, name, about }) => (
              <button key={id} className="quiet" role="radio" aria-checked={id === chosen.design} title={about} onClick={() => pick(id)}>
                {bare ? <FileIcon path={slides ? ".pptx" : ".xlsx"} /> : <Mini design={id || (pdf ? "print" : "")} color={(id && chosen.color) || front.color} />}
                <span>{name}</span>
              </button>
            ))}
            <h3>{pdf ? t("Theo file Word mẫu") : t("File của công ty")}</h3>
            {front.templates.map(({ name }) => (
              <div key={name}>
                <button className="quiet" role="radio" aria-checked={name === chosen.design} title={name} onClick={() => pick(name)}>
                  <FileIcon path={name} />
                  <span>{name}</span>
                </button>
                <Delete label={t("Bỏ file mẫu {0}", name)} sure={t("Bỏ mẫu?")} onDelete={() => void forget(name)} />
              </div>
            ))}
            {front.templates.length === 0 && (
              <p className="muted">
                {slides
                  ? t("Thêm một bài trình chiếu cũ hoặc file mẫu của công ty. Fuku giữ Slide Master, logo, màu và font, bỏ các slide cũ rồi điền slide của bạn vào.")
                  : excel
                    ? t("Thêm một bộ kịch bản kiểm thử cũ hoặc biểu mẫu của công ty. Fuku giữ bìa, sheet tổng hợp, công thức và màu, bỏ test cũ rồi điền test case vào.")
                    : pdf
                      ? t("Thêm một file Word cũ hoặc biểu mẫu của công ty. PDF sẽ có bìa, header, footer, kiểu chữ, cách đánh số và kiểu bảng của file đó.")
                      : t("Thêm một tài liệu cũ hoặc biểu mẫu của công ty. Fuku giữ bìa, header, kiểu chữ và kiểu bảng rồi điền tài liệu vào.")}
              </p>
            )}
          </div>
          <button className="quiet" onClick={() => void choose("template")}>
            <Icon name="attach" /> {t("Thêm file mẫu")}
          </button>
        </div>
        <div className="told">
          {covered && (
            <Tabs<Tab>
              label={t("Phần cần sửa")}
              tabs={[
                { id: "facts", name: t("Thông tin") },
                { id: "changes", name: t("Lịch sử"), count: lines.length },
                ...(excel ? [] : [{ id: "look" as const, name: t("Trình bày") }]),
              ]}
              chosen={tab}
              onChoose={setTab}
            />
          )}
          {covered && tab === "facts" && (
            <div className="filled">
              {alone.map(fact)}
              {shared.length > 0 && <h3>{t("Dùng chung cho cả dự án")}</h3>}
              {shared.map(fact)}
              {roles.length === 0 && shown && (
                <p className="muted">
                  {printed
                    ? t("Tài liệu này không có trang bìa. Hãy nhờ AI thêm trang bìa, hoặc chọn một bìa ở bên trái.")
                    : t("File này không có chỗ nào ghi thông tin tài liệu.")}{" "}
                  {!excel && !printed && t("Bấm vào chữ trên trang để cho Fuku biết đó là gì.")}
                </p>
              )}
            </div>
          )}
          {covered && tab === "changes" && (
            <Changes
              lines={lines}
              fields={shown?.fields ?? []}
              without={
                !shown || shown.history !== null
                  ? ""
                  : company
                    ? t("File mẫu này không có bảng lịch sử thay đổi.")
                    : printed
                      ? t("Tài liệu này không có trang bìa nên chưa có chỗ cho bảng lịch sử thay đổi.")
                      : ""
              }
              author={values.author ?? ""}
              front={front}
              onChange={(changes, last) => change({ changes, ...(last && { values: { ...values, version: last.version, date: last.date } }) })}
            />
          )}
          {(!covered || tab === "look") && (
            <div className="looks">
              {excel && (
                <p className="muted">
                  {t("Mỗi mục của tài liệu là một sheet. Chọn file của công ty ở bên trái để có bìa, sheet tổng hợp và cách trình bày của công ty.")}
                </p>
              )}
              {slides && !company && (
                <p className="muted">
                  {t("Slide dùng màu, font và chân slide trong Cài đặt > Tài liệu. Chọn file của công ty ở bên trái để có Slide Master, logo và màu của công ty.")}
                </p>
              )}
              {slides && company && shown?.deck && (
                <>
                  <p className="muted">{t("Fuku tự chọn layout hợp với từng loại slide. Đổi ở đây nếu file của công ty có layout hợp hơn.")}</p>
                  {SCENES.map(([scene, name]) => (
                    <label key={scene} className="field">
                      <span>{name}</span>
                      <select
                        value={shown.deck!.chosen[scene] ?? ""}
                        onChange={(event) => change({ choices: { ...choices, layouts: { ...choices.layouts, [scene]: event.target.value } } })}
                      >
                        {shown.deck!.layouts.map(({ id, name }) => (
                          <option key={id} value={id}>
                            {name}
                          </option>
                        ))}
                      </select>
                    </label>
                  ))}
                </>
              )}
              {!covered && !bare && (
                <p className="muted">{t("Tài liệu bắt đầu ngay bằng tên và nội dung. Chọn một bìa ở bên trái để có trang bìa, bảng lịch sử thay đổi và logo.")}</p>
              )}
              {printed && <p className="muted">{t("Muốn PDF trông giống một tài liệu có sẵn, hãy thêm file Word của tài liệu đó ở bên trái.")}</p>}
              {chosen.design !== "" && !company && (
                <div className="field">
                  <span>Logo</span>
                  <div className="emblem">
                    {chosen.logo && <Picture path={chosen.logo} text="Logo" />}
                    <button className="quiet" onClick={() => void choose("logo")}>
                      {chosen.logo ? t("Đổi ảnh") : t("Chọn ảnh")}
                    </button>
                    {chosen.logo && (
                      <button className="quiet" onClick={() => dress({ logo: "" })}>
                        {t("Bỏ")}
                      </button>
                    )}
                  </div>
                </div>
              )}
              {(chosen.design === "plain" || chosen.design === "modern") && (
                <div className="field">
                  <span>{t("Màu")}</span>
                  <Colours label={t("Màu của bìa")} all={SLIDE_COLOURS} value={chosen.color || front.color} free="#7c5cff" onPick={(color) => dress({ color })} />
                </div>
              )}
              {company && !slides && shown && (
                <>
                  <label className="field">
                    <span>{t("Nội dung bắt đầu từ")}</span>
                    <select value={shown.start} onChange={(event) => change({ choices: { ...choices, start: event.target.value } })}>
                      {shown.starts.map(({ id, text }) => (
                        <option key={id} value={id}>
                          {text || t("Cuối file")}
                        </option>
                      ))}
                    </select>
                    <p className="muted">{t("Trước dòng này là bìa và các trang đầu. Từ dòng này trở đi được thay bằng tài liệu của bạn.")}</p>
                  </label>
                  <label className="option">
                    <input type="checkbox" checked={shown.contents} onChange={(event) => change({ choices: { ...choices, contents: event.target.checked } })} />
                    <span>{t("Có mục lục")}</span>
                  </label>
                </>
              )}
              {!bare && <Watermark behind={chosen.behind} onChange={(behind) => dress({ behind })} />}
            </div>
          )}
          {rewrites && <p className="muted">{t("Thông tin này cũng ghi trong tài liệu. Khi lưu, Fuku sửa cả chỗ đó và tạo phiên bản mới.")}</p>}
        </div>
        <section className="sight" aria-label={t("Xem trước")}>
          {shown?.deck ? (
            <Faces deck={shown.deck.deck} behind={{ pages: shown.deck.pages, pictures: shown.pictures }} />
          ) : shown && excel ? (
            <Cells sheets={shown.sheets} />
          ) : made ? (
            <Pdf source={pages} />
          ) : shown ? (
            <Pages
              pages={shown.pages}
              behind={shown.behind}
              pictures={shown.pictures}
              name={label}
              chosen={pointed?.spot.id ?? null}
              onPoint={(pointed) => (company || pointed.spot.role) && setPointed(pointed)}
            />
          ) : (
            !problem && (
              <p className="loading">
                <Spinner /> {t("Đang dựng trang…")}
              </p>
            )
          )}
        </section>
      </div>
      {pointed && (
        <Spot
          pointed={pointed}
          choice={company ? (choices.texts[pointed.spot.id] ?? null) : undefined}
          values={values}
          begins={company && shown?.start !== pointed.line && !!shown?.starts.some(({ id }) => id === pointed.line)}
          onSay={say}
          onChoose={(choice) => change({ choices: { ...choices, texts: { ...choices.texts, [pointed.spot.id]: choice } } })}
          onBegin={() => {
            setPointed(null);
            change({ choices: { ...choices, start: pointed.line } });
          }}
          onClose={() => setPointed(null)}
        />
      )}
      {problem && <Problem onClose={() => setProblem("")}>{problem}</Problem>}
      {pdf && shown && !made && <p className="muted">{t("Đây là bản xem nhanh vài trang đầu. PDF được dựng đầy đủ sau khi bạn lưu.")}</p>}
      {shown?.warnings.map((warning) => (
        <p key={warning} className="muted">
          {warning}
        </p>
      ))}
      <div className="actions">
        <button className="primary" disabled={saving || !changed} onClick={() => void save(false)}>
          {t("Lưu")}
        </button>
        <button disabled={saving} onClick={() => void save(true)}>
          {changed ? t("Lưu và xuất {0}", kind.name) : t("Xuất {0}", kind.name)}
        </button>
        <button className="quiet" onClick={onClose}>
          {changed ? t("Hủy") : t("Đóng")}
        </button>
        {front.paper ? (
          <span className="muted end">{t("Văn bản này có quốc hiệu riêng nên không theo bìa chung của dự án.")}</span>
        ) : (
          <label className="option end">
            <input type="checkbox" checked={own.everywhere} onChange={(event) => change({ everywhere: event.target.checked })} />
            <span>{kind.everywhere}</span>
          </label>
        )}
      </div>
    </Dialog>
  );
}

/** Words behind the text of every page. */
function Watermark({ behind, onChange }: { behind: Behind; onChange: (behind: Behind) => void }) {
  const free = typeof behind === "object";
  const kinds: [Behind, string][] = [
    ["none", t("Không§none")],
    ["draft", "BẢN NHÁP"],
  ];
  return (
    <div className="field">
      <span id="watermark">Watermark</span>
      <div className="roles" role="radiogroup" aria-labelledby="watermark">
        {kinds.map(([kind, name]) => (
          <button key={name} role="radio" aria-checked={kind === behind} onClick={() => onChange(kind)}>
            {name}
          </button>
        ))}
        <button role="radio" aria-checked={free} onClick={() => !free && onChange({ text: "" })}>
          {t("Chữ khác")}
        </button>
      </div>
      {free && (
        <input
          aria-label={t("Chữ watermark")}
          autoFocus
          maxLength={40}
          value={behind.text}
          placeholder={t("Ví dụ: MẬT, LƯU HÀNH NỘI BỘ")}
          onChange={(event) => onChange({ text: event.target.value })}
        />
      )}
      {behind === "draft" && <p className="muted">{t("Tự mất khi bạn đánh dấu tài liệu là đã duyệt.")}</p>}
    </div>
  );
}

const KINDS: [NonNullable<ChangeLine["kind"]>, string][] = [
  ["added", t("Thêm mới")],
  ["modified", t("Sửa đổi")],
  ["deleted", t("Xóa bỏ")],
];

type ChangesProps = {
  lines: ChangeLine[];
  fields: ShownFront["fields"];
  /** Why there is no place for it, if there is none. */
  without: string;
  author: string;
  front: Front;
  /** `last` is a line that says what the version is now. */
  onChange: (lines: ChangeLine[], last?: ChangeLine) => void;
};

/** The history of the document, with one line for every version or for every kind of change. */
function Changes({ lines, fields, without, author, front, onChange }: ChangesProps) {
  const list = useRef<HTMLUListElement>(null);
  const count = useRef(lines.length);
  useEffect(() => {
    if (lines.length > count.current) list.current?.lastElementChild?.scrollIntoView({ block: "nearest" });
    count.current = lines.length;
  }, [lines.length]);
  const change = (at: number, more: Partial<ChangeLine>) => onChange(lines.map((line, index) => (index === at ? { ...line, ...more } : line)));
  const add = () => {
    const { first, next } = front;
    const more = lines.length === 0 ? [first] : fields.includes("kind") && next.lines.length > 0 ? next.lines : [next.line];
    onChange([...lines, ...more], more.at(-1));
  };
  if (without) return <p className="muted">{without}</p>;
  const text = (at: number, field: "version" | "date" | "author" | "part" | "source", name: string, usual = "") => (
    <input
      aria-label={name}
      title={name}
      placeholder={usual || name}
      value={lines[at]![field]}
      spellCheck={false}
      onChange={(event) => change(at, { [field]: event.target.value })}
    />
  );
  return (
    <div className="logbook">
      {lines.length === 0 && <p className="muted">{t("Chưa có dòng nào. Bảng này chỉ hiện trong file khi có ít nhất một dòng.")}</p>}
      <ul ref={list}>
        {lines.map((line, at) => (
          <li key={at}>
            {text(at, "version", t("Phiên bản"))}
            {text(at, "date", t("Ngày"))}
            {text(at, "author", t("Người sửa"), author)}
            <button className="icon" aria-label={t("Bỏ dòng {0}", at + 1)} title={t("Bỏ dòng này")} onClick={() => onChange(lines.filter((_, index) => index !== at))}>
              <Icon name="close" />
            </button>
            <Growing
              className=""
              label={t("Nội dung thay đổi")}
              value={line.content}
              placeholder={t("Nội dung thay đổi")}
              disabled={false}
              onText={(content) => change(at, { content })}
            />
            {fields.some((field) => ["kind", "part", "source"].includes(field)) && (
              <div>
                {fields.includes("kind") && (
                  <select
                    aria-label={t("Loại thay đổi")}
                    value={line.kind ?? (line.version === lines[0]!.version ? "added" : "modified")}
                    onChange={(event) => change(at, { kind: event.target.value as ChangeLine["kind"] })}
                  >
                    {KINDS.map(([kind, name]) => (
                      <option key={kind} value={kind}>
                        {name}
                      </option>
                    ))}
                  </select>
                )}
                {fields.includes("part") && text(at, "part", t("Vị trí thay đổi"))}
                {fields.includes("source") && text(at, "source", t("Nguồn gốc, ví dụ mã yêu cầu"))}
              </div>
            )}
          </li>
        ))}
      </ul>
      <button className="quiet" onClick={add}>
        <Icon name="attach" /> {lines.length === 0 ? t("Thêm dòng đầu tiên") : t("Thêm dòng cho phiên bản này")}
      </button>
    </div>
  );
}

type SpotProps = {
  pointed: Pointed;
  /** Missing for Fuku's own covers, where everybody knows what a text is. Nothing when the user has not said it. */
  choice?: WordChoice | null;
  values: Front["values"];
  /** Whether the content can begin with this line. */
  begins: boolean;
  onSay: (role: FactRole, text: string) => void;
  onChoose: (choice: WordChoice) => void;
  onBegin: () => void;
  onClose: () => void;
};

/** What a text on a page is, and what is to stand there. */
function Spot({ pointed: { spot, text, at }, choice, values, begins, onSay, onChoose, onBegin, onClose }: SpotProps) {
  const free = choice && typeof choice === "object" && "text" in choice ? choice : null;
  const role = choice === "keep" || free ? null : choice && "role" in choice ? choice.role : spot.role;
  return (
    <Bubble label={t("Chữ này là gì")} at={at} onClose={onClose}>
      {choice !== undefined && (
        <label className="field">
          <span>{t("Chỗ này là")}</span>
          <select
            value={role ?? (free ? "text" : "keep")}
            onChange={({ target: { value } }) => onChoose(value === "keep" ? "keep" : value === "text" ? { text } : { role: value as FactRole })}
          >
            <option value="keep">{t("Chữ của file mẫu, giữ nguyên")}</option>
            <option value="text">{t("Chữ khác do bạn nhập")}</option>
            {ALL.map((role) => (
              <option key={role} value={role}>
                {FACTS[role]}
              </option>
            ))}
          </select>
        </label>
      )}
      {role && (
        <label className="field">
          <span>{FACTS[role]}</span>
          <input
            autoFocus
            value={values[role] ?? ""}
            spellCheck={false}
            onChange={(event) => onSay(role, event.target.value)}
            onKeyDown={(event) => event.key === "Enter" && onClose()}
          />
        </label>
      )}
      {free && (
        <label className="field">
          <span>{t("Chữ hiện ở đây")}</span>
          <input autoFocus value={free.text} onChange={(event) => onChoose({ text: event.target.value })} onKeyDown={(event) => event.key === "Enter" && onClose()} />
        </label>
      )}
      {begins && (
        <button className="quiet" onClick={onBegin}>
          <Icon name="down" /> {t("Nội dung tài liệu bắt đầu từ dòng này")}
        </button>
      )}
    </Bubble>
  );
}
