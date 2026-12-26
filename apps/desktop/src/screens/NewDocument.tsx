import { t } from "../i18n";
import { open } from "@tauri-apps/plugin-dialog";
import { Fragment, useEffect, useState } from "react";
import { api, sourceFiles, type Message, type Role, type Skill } from "../api";
import { load, save } from "../kept";
import { amount, fileName, fold, splitName } from "../logic";
import { bySense, clean, DETAILS, filesOf, FORMATS, freeName, makers, orderText, type Detail } from "../order";
import { Dialog, FileIcon, Icon, Problem, SkillIcon, Spinner, useDropped } from "../ui";
import { ROLES } from "./Skills";

/** What the new document is to be based on. */
export type Basis = { documents?: string[]; files?: string[] };

type Props = {
  folder: string;
  skills: Skill[];
  /** Documents that exist already. */
  documents: string[];
  professional: boolean;
  basis: Basis;
  onStart: (message: Message) => Promise<void>;
  onMarket: () => void;
  onClose: () => void;
};

const KEPT = "order";
const USUAL: { detail: Detail; outline: boolean } = { detail: "usual", outline: true };
/** More files than this are found by their names. */
const MOST = 100;
/** Fewer files are seen at once. */
const FEW = 8;

/** Orders a document: what kind, about what, and what it is based on. The AI writes it in a new conversation. */
export function NewDocument({ folder, skills, documents, professional, basis, onStart, onMarket, onClose }: Props) {
  const [usual] = useState(() => ({ ...USUAL, ...load(KEPT, USUAL) }));
  const kinds = makers(skills);
  const [id, setId] = useState(() => (kinds.find(({ own }) => !own) ?? kinds[0])?.id);
  const skill = kinds.find((one) => one.id === id) ?? kinds[0];
  const [words, setWords] = useState("");
  const [about, setAbout] = useState("");
  /** What the user has typed as the name, without its end. */
  const [stem, setStem] = useState<string | null>(null);
  const [end, setEnd] = useState("");
  const [detail, setDetail] = useState(usual.detail);
  const [wishes, setWishes] = useState("");
  const [outline, setOutline] = useState(usual.outline);
  const [written, setWritten] = useState(basis.documents ?? []);
  const [files, setFiles] = useState(basis.files ?? []);
  const [only, setOnly] = useState(false);
  const [found, setFound] = useState<string[] | null>(null);
  const [problem, setProblem] = useState("");
  const [starting, setStarting] = useState(false);
  const attempt = async (work: () => Promise<unknown>) => {
    try {
      setProblem("");
      await work();
    } catch (error) {
      setProblem(String(error));
    }
  };
  const look = async () => setFound(bySense((await sourceFiles(folder)).map(({ path }) => path)));
  useEffect(() => void attempt(look), [folder]);
  const bring = (from: string[]) =>
    attempt(async () => {
      for (const file of from) {
        const path = await api.attach(folder, file);
        setFiles((files) => [...new Set([...files, path])]);
      }
      await look();
    });
  const dropping = useDropped((from) => void bring(from));

  if (!skill) {
    return (
      <Dialog title={t("Tạo tài liệu")} onClose={onClose}>
        <p>{t("Dự án này chưa bật skill nào viết tài liệu.")}</p>
        <div className="actions">
          <button className="primary" onClick={onMarket}>
            {t("Mở Marketplace")}
          </button>
          <button className="quiet" onClick={onClose}>
            {t("Hủy")}
          </button>
        </div>
      </Dialog>
    );
  }

  const names = filesOf(skill, professional);
  const usualName = names.find((name) => name.endsWith(end)) ?? names[0]!;
  const suffix = splitName(usualName)[1];
  const free = splitName(freeName(usualName, documents))[0];
  const typed = clean(stem ?? free).trim();
  const name = typed + suffix;
  const exists = documents.some((one) => one.toLowerCase() === name.toLowerCase());
  const chosen = written.length + files.length;
  const group = ({ own, role }: Skill) => (own ? t("Của bạn") : ROLES.find((one) => one.role === role)!.name);
  const order: (Role | "own")[] = ["own", ...ROLES.map(({ role }) => role)];
  const place = ({ own, role }: Skill) => order.indexOf(own ? "own" : role);
  const listed = kinds
    .filter(({ title, output }) => fold(`${title} ${output.join(" ")}`).includes(fold(words).trim()))
    .toSorted((one, other) => place(one) - place(other));

  const start = () =>
    attempt(async () => {
      setStarting(true);
      try {
        save(KEPT, { detail, outline });
        const text = orderText({ skill, about, name, files, documents: written, only: only && chosen > 0, detail, wishes, outline });
        // Slides and sheets are the same in both modes.
        const latex = suffix === ".pdf" || (professional && suffix !== ".docx");
        await onStart({ text, files, document: null, quote: null, skill: skill.id, professional: latex });
      } finally {
        setStarting(false);
      }
    });

  return (
    <Dialog title={t("Tạo tài liệu")} onClose={onClose}>
      <div className="ordering">
        <div className="makers">
          <input
            type="search"
            aria-label={t("Tìm loại tài liệu")}
            placeholder={t("Tìm loại tài liệu")}
            value={words}
            onChange={(event) => setWords(event.target.value)}
          />
          <div className="groups" role="radiogroup" aria-label={t("Loại tài liệu")}>
            {listed.map((one, index) => (
              <Fragment key={one.id}>
                {(index === 0 || group(one) !== group(listed[index - 1]!)) && <h3>{group(one)}</h3>}
                <button
                  className="quiet"
                  role="radio"
                  aria-checked={one === skill}
                  title={one.description}
                  onClick={() => {
                    setId(one.id);
                    setStem(null);
                    setEnd("");
                  }}
                >
                  <SkillIcon id={one.id} title={one.title} />
                  <span>{one.title}</span>
                </button>
              </Fragment>
            ))}
            {listed.length === 0 && <p className="muted">{t("Chưa có loại này.")}</p>}
          </div>
          <button className="quiet" onClick={onMarket}>
            <Icon name="market" /> {t("Thêm từ Marketplace")}
          </button>
        </div>
        <div className="choosing">
          <p className="muted">{skill.description}</p>
          <label className="field">
            <span>{t("Viết về phần nào")}</span>
            <input value={about} placeholder={t("Cả dự án")} onChange={(event) => setAbout(event.target.value)} />
          </label>
          <div className="field">
            <span>{t("Tên tài liệu")}</span>
            <div className="called">
              <input aria-label={t("Tên tài liệu")} value={stem ?? free} spellCheck={false} onChange={(event) => setStem(clean(event.target.value))} />
              {names.length > 1 ? (
                <select aria-label={t("Loại file")} value={suffix} onChange={(event) => setEnd(event.target.value)}>
                  {names.map((name) => (
                    <option key={name} value={splitName(name)[1]}>
                      {FORMATS[splitName(name)[1]]}
                    </option>
                  ))}
                </select>
              ) : (
                <span className="muted">{FORMATS[suffix]}</span>
              )}
            </div>
            {exists && <p className="muted">{t("Đã có tài liệu này. AI sẽ viết thành bản mới, bản cũ vẫn xem lại được.")}</p>}
          </div>
          <div className="field">
            <span id="detail">{t("Độ chi tiết")}</span>
            <div className="roles" role="radiogroup" aria-labelledby="detail">
              {(Object.keys(DETAILS) as Detail[]).map((one) => (
                <button key={one} role="radio" aria-checked={one === detail} onClick={() => setDetail(one)}>
                  {DETAILS[one][0]}
                </button>
              ))}
            </div>
            <p className="muted">{DETAILS[detail][1]}.</p>
          </div>
          <label className="field">
            <span>{t("Yêu cầu thêm")}</span>
            <textarea
              rows={2}
              value={wishes}
              placeholder={t("Ví dụ: có bảng phân quyền, viết cho người đọc không rành kỹ thuật")}
              onChange={(event) => setWishes(event.target.value)}
            />
          </label>
          <label className="option">
            <input type="checkbox" checked={outline} onChange={(event) => setOutline(event.target.checked)} />
            <span>
              {t("Cho tôi duyệt dàn ý trước khi viết")}
              <small className="muted">{t("AI đưa danh sách mục, bạn sửa và xếp lại rồi AI mới viết.")}</small>
            </span>
          </label>
        </div>
        <section className={dropping ? "basis dropping" : "basis"} aria-label={t("Dựa trên")}>
          <header>
            <h3>{t("Dựa trên")}</h3>
            <span className="muted">{chosen > 0 ? t("{0} file", chosen) : t("AI tự tìm trong dự án")}</span>
            <button
              className="quiet"
              title={t("Chép file từ máy vào dự án")}
              onClick={() => void attempt(async () => bring((await open({ multiple: true, title: t("Thêm file vào dự án") })) ?? []))}
            >
              <Icon name="attach" /> {t("Thêm file")}
            </button>
          </header>
          {!found ? (
            <p className="loading">
              <Spinner /> {t("Đang xem dự án…")}
            </p>
          ) : (
            <Sources
              documents={documents}
              files={found}
              written={written}
              chosen={files}
              onWritten={(name, on) => setWritten(on ? [...written, name] : written.filter((one) => one !== name))}
              onFile={(path, on) => setFiles(on ? [...files, path] : files.filter((one) => one !== path))}
            />
          )}
          {chosen > 0 && (
            <label className="option">
              <input type="checkbox" checked={only} onChange={(event) => setOnly(event.target.checked)} />
              <span>{t("Không dùng file nào khác")}</span>
            </label>
          )}
        </section>
      </div>
      {problem && <Problem onClose={() => setProblem("")}>{problem}</Problem>}
      <div className="actions">
        <button className="primary" disabled={starting || !typed} onClick={() => void start()}>
          {t("Bắt đầu")}
        </button>
        <button className="quiet" onClick={onClose}>
          {t("Hủy")}
        </button>
        <span className="muted end">{t("AI làm việc này trong một cuộc trò chuyện mới.")}</span>
      </div>
    </Dialog>
  );
}

type SourcesProps = {
  documents: string[];
  files: string[];
  written: string[];
  chosen: string[];
  onWritten: (name: string, on: boolean) => void;
  onFile: (path: string, on: boolean) => void;
};

/** What a document can be based on: those written in Fuku, and the files of the project. */
function Sources({ documents, files, written, chosen, onWritten, onFile }: SourcesProps) {
  const [words, setWords] = useState("");
  const all = [
    ...documents.map((name) => ({ key: `d ${name}`, name, note: t("Viết trong Fuku"), on: written.includes(name), turn: (on: boolean) => onWritten(name, on) })),
    ...files.map((path) => ({
      key: path,
      name: fileName(path),
      note: path.slice(0, -fileName(path).length - 1),
      on: chosen.includes(path),
      turn: (on: boolean) => onFile(path, on),
    })),
  ];
  const wanted = fold(words).split(/\s+/).filter(Boolean);
  const fitting = all.filter(({ name, note }) => wanted.every((word) => fold(`${note}/${name}`).includes(word)));
  if (all.length === 0) return <p className="muted">{t("Dự án chưa có file nào. Thêm biên bản họp, yêu cầu của khách hàng hoặc mã nguồn để AI có cái dựa vào.")}</p>;
  return (
    <>
      {all.length > FEW && (
        <input type="search" aria-label={t("Tìm file để dựa trên")} placeholder={t("Tìm theo tên")} value={words} onChange={(event) => setWords(event.target.value)} />
      )}
      <ul>
        {fitting.slice(0, MOST).map(({ key, name, note, on, turn }) => (
          <li key={key}>
            <label className="option" title={note ? `${note}/${name}` : name}>
              <input type="checkbox" checked={on} onChange={(event) => turn(event.target.checked)} />
              <FileIcon path={name} />
              <span>
                {name}
                {note && <small className="muted">{note}</small>}
              </span>
            </label>
          </li>
        ))}
        {fitting.length === 0 && <li className="muted">{t("Không có file nào như vậy.")}</li>}
        {fitting.length > MOST && <li className="muted">{t("Còn {0} file nữa. Gõ tên để tìm.", amount(fitting.length - MOST))}</li>}
      </ul>
    </>
  );
}
