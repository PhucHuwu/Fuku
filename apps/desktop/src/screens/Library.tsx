import { t } from "../i18n";
import { open } from "@tauri-apps/plugin-dialog";
import { useEffect, useState } from "react";
import { api, type Baseline, type Deleted, type Found, type Listed, type Reference } from "../api";
import { FILE_KINDS, fileName, fold, kindOf, splitName, stageName, weight, when, type FileKind } from "../logic";
import { askWhere, loadSettings } from "../settings";
import { Delete, FileIcon, Icon, Menu, NameInput, Problem, useContextMenu, useDropped, type IconName, type Item } from "../ui";
import { Shelf, Tabs } from "../shelf";
import type { Shown } from "./Preview";
import { BaselineForm, BaselineView } from "./Baselines";
import { HandOver } from "./HandOver";
import type { Basis } from "./NewDocument";
import { Replace } from "./Replace";
import { Returned } from "./Returned";
import { isEdited, moveUnfinished, placeOf } from "../unfinished";

type Part = "documents" | "baselines" | "files" | "references" | "trash";
/** All of them are as high, so that the page fits the window. */
const ROW = { width: 330, height: 62 };

type Props = {
  folder: string;
  documents: string[];
  shown: Shown | null;
  onShow: (shown: Shown | null) => void;
  onChange: () => Promise<unknown>;
  onDelete: (name: string) => Promise<void>;
  /** Something can no longer be brought back. */
  onForget: () => void;
  /** Lets the user order a document. */
  onCreate: (basis: Basis) => void;
  onChat: (id: string) => void;
  onRun: (id: string) => void;
  /** Writes a message to the AI, which the user can still change. */
  onAsk: (text: string) => void;
  /** Words were replaced in documents, which had these versions before. */
  onReplaced: (count: number, changed: [string, number][]) => void;
  /** Tells what was done, and how to take it back. */
  onUndo: (text: string, act: () => Promise<unknown>) => void;
};

export function Library({ folder, documents, shown, onShow, onChange, onDelete, onForget, onCreate, onChat, onRun, onAsk, onReplaced, onUndo }: Props) {
  const [files, setFiles] = useState<Found[] | null>(null);
  const [references, setReferences] = useState<Reference[]>([]);
  /** The folder for reference whose files are shown. */
  const [within, setWithin] = useState<string | null>(null);
  const [listed, setListed] = useState<Listed[] | null>(null);
  const [chosen, setPart] = useState<Part | null>(null);
  const [filter, setFilter] = useState("");
  const [kind, setKind] = useState<FileKind | "">("");
  const [byName, setByName] = useState(false);
  const [problem, setProblem] = useState("");
  const [naming, setNaming] = useState<string | null>(null);
  /** The document for which the user has a file with notes. */
  const [bringing, setBringing] = useState<string | null>(null);
  const [handing, setHanding] = useState<string | null>(null);
  const [outdated, setOutdated] = useState<Record<string, number>>({});
  const [trash, setTrash] = useState<Deleted[]>([]);
  const [baselines, setBaselines] = useState<Baseline[]>([]);
  /** The baseline that is open, and the one that gets a name. */
  const [opened, setOpened] = useState<string | null>(null);
  const [called, setCalled] = useState<Baseline | "new" | null>(null);
  const [replacing, setReplacing] = useState(false);
  const [exported, setExported] = useState<{ file: string; problems: string[] } | null>(null);
  const loadBaselines = () => api.baselines(folder).then(setBaselines, (error) => setProblem(String(error)));
  const loadFiles = () => api.files(folder).then(setFiles, (error) => setProblem(String(error)));
  const loadReferences = () => api.references(folder).then(setReferences, (error) => setProblem(String(error)));
  const loadOutdated = () =>
    api.outdated(folder).then(
      (found) => setOutdated(Object.fromEntries(found)),
      () => undefined,
    );
  useEffect(() => {
    void loadFiles();
    void loadReferences();
    setWithin(null);
    // The user comes back from another program, where files may have changed.
    const again = () => void Promise.all([loadFiles(), loadReferences(), loadOutdated()]);
    addEventListener("focus", again);
    return () => removeEventListener("focus", again);
  }, [folder]);
  // These follow the documents.
  useEffect(() => {
    let current = true;
    api.documents(folder).then(
      (found) => current && setListed(found),
      (error) => current && setProblem(String(error)),
    );
    void loadOutdated();
    void loadBaselines();
    api.trash(folder).then(
      (found) => current && setTrash(found),
      () => undefined,
    );
    return () => void (current = false);
  }, [folder, documents]);
  // Someone who has written nothing yet sees what there is to start from. An emptied trash goes away.
  const part = chosen === "trash" && trash.length === 0 ? "documents" : (chosen ?? (documents.length > 0 ? "documents" : "files"));
  const words = fold(filter).split(/\s+/).filter(Boolean);
  const fits = (name: string) => (!kind || kindOf(name) === kind) && words.every((word) => fold(name).includes(word));
  const sorted = <T extends { changed: number }>(all: T[], nameOf: (one: T) => string) =>
    all.filter((one) => fits(nameOf(one))).sort((a, b) => (byName ? 0 : b.changed - a.changed) || nameOf(a).localeCompare(nameOf(b), "vi", { numeric: true }));
  // Those whose sources have changed come first, as they need the user.
  const written = sorted(listed ?? [], (one) => one.name).sort((a, b) => (byName ? 0 : Number(b.name in outdated) - Number(a.name in outdated)));
  const found = sorted(files ?? [], (one) => one.path);
  const referred = references.filter(({ key }) => within === null || !references.some((one) => one.key === within) || key === within).flatMap(({ files }) => files ?? []);
  const outside = sorted(referred, (one) => one.path);
  const gone = trash.filter((one) => fits(one.name));
  const marked = baselines.filter(({ name }) => words.every((word) => fold(name).includes(word)));
  /** How many documents are no longer as they were. */
  const moved = ({ documents }: Baseline) => documents.filter(({ now, version }) => !(listed ?? []).some((one) => one.name === now && one.version === version)).length;
  const names =
    part === "documents"
      ? (listed ?? []).map(({ name }) => name)
      : part === "files"
        ? (files ?? []).map(({ path }) => path)
        : part === "references"
          ? referred.map(({ path }) => path)
          : part === "baselines"
            ? []
            : trash.map(({ name }) => name);
  const kinds = (Object.keys(FILE_KINDS) as FileKind[]).filter((kind) => names.some((name) => kindOf(name) === kind));
  const current = [part, filter, kind, byName, within].join("|");

  /** `work` returns the name that the document has afterwards. */
  async function change(name: string, work: () => Promise<string | null>) {
    try {
      setProblem("");
      const next = await work();
      if (next !== name) moveUnfinished(folder, name, next);
      if (shown?.kind === "document" && shown.name === name) onShow(next === null ? null : { kind: "document", name: next, version: null });
      await onChange();
    } catch (error) {
      setProblem(String(error));
    }
  }

  const attempt = async (work: () => Promise<unknown>) => {
    try {
      setProblem("");
      await work();
    } catch (error) {
      setProblem(String(error));
    }
  };
  const exportAll = () =>
    attempt(async () => {
      const file = await askWhere(t("Tài liệu {0}.zip", fileName(folder)), t("File nén"));
      if (file) setExported({ file, problems: await api.exportAll(folder, loadSettings().withSources, file) });
    });
  const bring = () =>
    attempt(async () => {
      const from = await open({ multiple: true, title: t("Thêm file vào dự án") });
      if (from) await attach(from);
    });
  const attach = async (from: string[]) => {
    const problems: string[] = [];
    for (const file of from) await api.attach(folder, file).catch((error) => problems.push(String(error)));
    await loadFiles();
    if (problems.length > 0) throw problems.join(" ");
  };
  const refer = () =>
    attempt(async () => {
      const from = await open({ directory: true, title: t("Chọn thư mục AI được đọc") });
      if (from) await take([from]);
    });
  const referFiles = () =>
    attempt(async () => {
      const from = await open({ multiple: true, title: t("Chọn file AI được đọc") });
      if (from) await take(from);
    });
  const take = async (from: string[]) => {
    const problems = await api.refer(folder, from);
    await loadReferences();
    if (problems.length > 0) throw problems.join(" ");
  };
  const hovering = useDropped((from) => {
    if (part !== "references") setPart("files");
    void attempt(() => (part === "references" ? take(from) : attach(from)));
  });
  const changeReference = (work: () => Promise<unknown>) =>
    attempt(async () => {
      await work();
      await loadReferences();
    });
  const bringBack = (one: Deleted) =>
    attempt(async () => {
      const [kind, name] = await api.bringBack(folder, one.id);
      await onChange();
      setTrash(await api.trash(folder));
      if (kind === "document") onShow({ kind, name, version: null });
      else if (kind === "run") onRun(name);
      else onChat(name);
    });
  const forget = (work: Promise<void>) =>
    attempt(async () => {
      await work;
      onForget();
      setTrash(await api.trash(folder));
    });

  return (
    <div className={hovering ? "page fit dropping" : "page fit"}>
      <header className="top">
        <div>
          <h1>{t("Tài liệu")}</h1>
          <p className="muted">
            {part === "documents"
              ? t("Tài liệu AI đã viết. Bấm để xem, sửa hoặc xuất ra Word, Excel, PowerPoint, PDF.")
              : part === "files"
                ? t("File có sẵn trong thư mục dự án mà AI dùng làm nguồn. Fuku không sửa chúng.")
                : part === "references"
                  ? t("File và thư mục ngoài dự án mà bạn cho AI đọc, ví dụ quy định chung hoặc mã nguồn. AI chỉ đọc, không sửa được.")
                  : part === "baselines"
                    ? t("Mỗi baseline giữ nguyên mọi tài liệu ở một thời điểm, ví dụ lúc khách hàng chốt. Bấm để xem đã đổi gì từ đó.")
                    : t("Tài liệu và cuộc trò chuyện đã xóa. Giữ 30 ngày.")}
          </p>
        </div>
        <div className="actions">
          {part === "documents" && documents.length > 0 && (
            <button className="icon" aria-label={t("Thay chữ trong mọi tài liệu")} title={t("Thay chữ trong mọi tài liệu")} onClick={() => setReplacing(true)}>
              <Icon name="replace" />
            </button>
          )}
          {part === "documents" && documents.length > 1 && (
            <button onClick={() => void exportAll()}>
              <Icon name="export" /> {t("Xuất tất cả")}
            </button>
          )}
          {part === "files" && (
            <button title={t("Chép file vào thư mục dự án để AI đọc được")} onClick={() => void bring()}>
              <Icon name="attach" /> {t("Thêm file")}
            </button>
          )}
          {part === "references" && (
            <button onClick={() => void refer()}>
              <Icon name="folder" /> {t("Thêm thư mục")}
            </button>
          )}
          {part === "baselines" ? (
            <button className="primary" disabled={documents.length === 0} onClick={() => setCalled("new")}>
              <Icon name="flag" /> {t("Chốt baseline")}
            </button>
          ) : part === "trash" ? (
            <Delete text={t("Dọn sạch")} label={t("Dọn sạch thùng rác")} onDelete={() => void forget(api.emptyTrash(folder))} />
          ) : part === "references" ? (
            <button className="primary" title={t("Fuku chép file vào một chỗ riêng, ngoài thư mục dự án")} onClick={() => void referFiles()}>
              <Icon name="attach" /> {t("Thêm file")}
            </button>
          ) : (
            <button className="primary" onClick={() => onCreate({})}>
              <Icon name="keep" /> {t("Tạo tài liệu")}
            </button>
          )}
        </div>
      </header>
      <div className="filters">
        <Tabs
          label={t("Phần tài liệu")}
          chosen={part}
          onChoose={(part) => {
            setPart(part);
            setKind("");
          }}
          tabs={[
            { id: "documents", name: t("Đã viết"), count: documents.length },
            { id: "baselines", name: t("Baseline"), count: baselines.length },
            { id: "files", name: t("File của dự án"), count: files?.length },
            { id: "references", name: t("Tham khảo"), count: references.length },
            ...(trash.length > 0 ? [{ id: "trash" as const, name: t("Thùng rác"), count: trash.length }] : []),
          ]}
        />
        <input type="search" aria-label={t("Tìm file")} placeholder={t("Tìm theo tên")} value={filter} onChange={(event) => setFilter(event.target.value)} />
        {(kinds.length > 1 || kind) && (
          <select aria-label={t("Loại file")} value={kind} onChange={(event) => setKind(event.target.value as FileKind | "")}>
            <option value="">{t("Mọi loại")}</option>
            {kinds.map((kind) => (
              <option key={kind} value={kind}>
                {FILE_KINDS[kind]}
              </option>
            ))}
          </select>
        )}
        {part !== "trash" && part !== "baselines" && (
          <select aria-label={t("Sắp xếp")} value={byName ? "name" : "time"} onChange={(event) => setByName(event.target.value === "name")}>
            <option value="time">{t("Mới sửa trước")}</option>
            <option value="name">{t("Theo tên")}</option>
          </select>
        )}
      </div>
      {problem && <Problem onClose={() => setProblem("")}>{problem}</Problem>}
      {exported && (
        <div className={exported.problems.length > 0 ? "notice" : "notice good"}>
          <div>
            {t("Đã lưu {0}.", fileName(exported.file))}
            {exported.problems.length > 0 && t(" Chưa xuất được: {0}", exported.problems.join(" "))}
          </div>
          <button onClick={() => void attempt(() => api.showFile(exported.file))}>{t("Mở thư mục")}</button>
          <button className="icon" aria-label={t("Đóng thông báo")} onClick={() => setExported(null)}>
            <Icon name="close" />
          </button>
        </div>
      )}
      {part === "documents" ? (
        !listed ? null : written.length === 0 ? (
          <Nothing icon="document" text={listed.length > 0 ? t("Không có tài liệu nào như vậy.") : t("Chưa có tài liệu nào. Hãy nhờ AI viết trong cuộc trò chuyện.")} />
        ) : (
          <Shelf key={current} label={t("Đã viết trong Fuku")} items={written} keyOf={(one) => one.name} width={330} height={106} dense={ROW.height}>
            {({ name, version, changed, chapters, standing }) => (
              <Row
                about={chapters.join(" · ") || t("Chưa chia mục.")}
                label={t("Tùy chọn cho {0}", name)}
                items={[
                  { text: t("Đổi tên"), icon: "edit", act: () => setNaming(name) },
                  { text: t("Tạo tài liệu khác từ đây"), icon: "keep", act: () => onCreate({ documents: [name] }) },
                  { text: t("Nhân bản"), icon: "duplicate", act: () => void change(name, () => api.duplicateDocument(folder, name).then(() => name)) },
                  { text: t("Nhập góp ý từ file"), icon: "receive", act: () => setBringing(name) },
                  ...(/\.(pdf|pptx)$/.test(name) ? [] : [{ text: t("Đưa sang công cụ khác"), icon: "share" as const, act: () => setHanding(name) }]),
                  { text: t("Xóa"), icon: "trash", act: () => void change(name, () => onDelete(name).then(() => null)) },
                ]}
              >
                {naming === name ? (
                  <NameInput
                    value={splitName(name)[0]}
                    onDone={(next) => {
                      setNaming(null);
                      if (next) void change(name, () => api.renameDocument(folder, name, next + splitName(name)[1]).then(() => next + splitName(name)[1]));
                    }}
                  />
                ) : (
                  <button className="open" title={name} onClick={() => onShow({ kind: "document", name, version: null })}>
                    <FileIcon path={name} />
                    <span>
                      <strong>{name}</strong>
                      <span className="muted">
                        {[
                          t("Bản {0}", version),
                          standing && stageName(standing, version).toLowerCase(),
                          isEdited(placeOf(folder, name)) ? t("đang sửa dở") : changed > 0 && t("sửa {0}", when(changed)),
                        ]
                          .filter(Boolean)
                          .join(" · ")}
                      </span>
                    </span>
                    {outdated[name] && (
                      <span className="tag late" title={t("{0} nguồn đã đổi từ khi viết", outdated[name])}>
                        {t("Nguồn đã đổi")}
                      </span>
                    )}
                  </button>
                )}
              </Row>
            )}
          </Shelf>
        )
      ) : part === "baselines" ? (
        marked.length === 0 ? (
          <Nothing
            icon="flag"
            text={
              baselines.length > 0
                ? t("Không có baseline nào như vậy.")
                : t("Chưa có baseline nào. Chốt một cái trước khi gửi khách hàng hoặc bắt đầu một giai đoạn, để về sau biết đã đổi gì.")
            }
          />
        ) : (
          <Shelf key={current} label={t("Baseline")} items={marked} keyOf={(one) => one.id} {...ROW}>
            {(one) => (
              <div className="row">
                <button className="open" title={one.note || one.name} onClick={() => setOpened(one.id)}>
                  <Icon name="flag" />
                  <span>
                    <strong>{one.name}</strong>
                    <span className="muted">
                      {[
                        t("{0} tài liệu", one.documents.length),
                        t("chốt {0}", when(one.made)),
                        listed && (moved(one) > 0 ? t("{0} đã đổi", moved(one)) : t("chưa đổi gì")),
                      ]
                        .filter(Boolean)
                        .join(" · ")}
                    </span>
                  </span>
                </button>
                <button className="icon" title={t("Đổi tên, ghi chú")} aria-label={t("Đổi tên {0}", one.name)} onClick={() => setCalled(one)}>
                  <Icon name="edit" />
                </button>
                <Delete label={t("Xóa baseline {0}", one.name)} onDelete={() => void attempt(() => api.deleteBaseline(folder, one.id).then(loadBaselines))} />
              </div>
            )}
          </Shelf>
        )
      ) : part === "files" ? (
        !files ? null : found.length === 0 ? (
          <Nothing icon="folder" text={files.length > 0 ? t("Không có file nào như vậy.") : t("Thư mục dự án chưa có file nào. Bấm Thêm file để đưa tài liệu vào.")} />
        ) : (
          <Shelf key={current} label={t("File của dự án")} items={found} keyOf={(one) => one.path} {...ROW}>
            {(file) => <FileRow file={file} onShow={onShow} onCreate={onCreate} />}
          </Shelf>
        )
      ) : part === "references" ? (
        references.length === 0 ? (
          <Nothing icon="folder" text={t("AI chỉ đọc được thư mục dự án và những gì bạn thêm ở đây. Kéo file hoặc thư mục vào, hoặc bấm nút ở trên.")} />
        ) : (
          <>
            <ul className="references" aria-label={t("Thư mục tham khảo")}>
              {references.map(({ key, place, everywhere, own, files }) => (
                <li key={key} className={within === key ? "chosen" : undefined}>
                  <button
                    className="open"
                    aria-pressed={within === key}
                    title={own ? t("Bản sao của các file bạn thêm") : place}
                    onClick={() => setWithin(within === key ? null : key)}
                  >
                    <Icon name="folder" />
                    <span>
                      <strong>{fileName(place)}</strong>
                      <span className={files ? "muted" : "late"}>
                        {files ? `${t("{0} file", files.length)}${everywhere ? t(" · mọi dự án") : ""}` : t("Không mở được lúc này")}
                      </span>
                    </span>
                  </button>
                  <Menu
                    label={t("Tùy chọn cho {0}", fileName(place))}
                    items={[
                      everywhere
                        ? {
                            text: t("Chỉ dùng ở dự án này"),
                            icon: "folder",
                            act: () => void changeReference(() => api.switchExtension(key, null, false).then(() => api.switchExtension(key, folder, true))),
                          }
                        : { text: t("Dùng ở mọi dự án"), icon: "library", act: () => void changeReference(() => api.switchExtension(key, null, true)) },
                      own
                        ? {
                            text: t("Xóa các file này"),
                            note: t("File gốc trên máy vẫn còn"),
                            icon: "trash",
                            act: () => void changeReference(() => api.deleteReferences(folder, null)),
                          }
                        : {
                            text: t("Bỏ khỏi dự án này"),
                            note: t("Thư mục vẫn còn nguyên"),
                            icon: "close",
                            act: () => void changeReference(() => api.dropReference(key, folder)),
                          },
                    ]}
                  >
                    <Icon name="more" />
                  </Menu>
                </li>
              ))}
            </ul>
            {outside.length === 0 ? (
              <Nothing icon="folder" text={referred.length > 0 ? t("Không có file nào như vậy.") : t("Chưa thấy file nào đọc được ở đây.")} />
            ) : (
              <Shelf key={current} label={t("File tham khảo")} items={outside} keyOf={(one) => one.path} {...ROW}>
                {(file) => (
                  <FileRow
                    file={file}
                    onShow={onShow}
                    onCreate={onCreate}
                    onDelete={
                      references.some(({ own, files }) => own && files?.includes(file))
                        ? () => void changeReference(() => api.deleteReferences(folder, fileName(file.path)))
                        : undefined
                    }
                  />
                )}
              </Shelf>
            )}
          </>
        )
      ) : (
        <section className="fill" aria-label={t("Thùng rác")}>
          <Shelf key={current} label={t("Đã xóa")} items={gone} keyOf={(one) => one.id} {...ROW}>
            {(one) => (
              <div className="row">
                <span className="gone" title={one.name}>
                  {one.kind === "document" ? <FileIcon path={one.name} /> : <Icon name={one.kind === "run" ? "runs" : "talk"} />}
                  <span>
                    {one.name}
                    <small className="muted">{t("Xóa {0}", when(one.deleted))}</small>
                  </span>
                </span>
                <button onClick={() => void bringBack(one)}>{t("Khôi phục")}</button>
                <Delete label={t("Xóa hẳn {0}", one.name)} onDelete={() => void forget(api.deleteForGood(folder, one.id))} />
              </div>
            )}
          </Shelf>
        </section>
      )}
      {replacing && (
        <Replace
          folder={folder}
          onDone={(count, changed) => {
            setReplacing(false);
            onReplaced(count, changed);
          }}
          onClose={() => setReplacing(false)}
        />
      )}
      {called && (
        <BaselineForm
          folder={folder}
          baseline={called === "new" ? null : called}
          documents={documents.length}
          onDone={() => {
            setCalled(null);
            void loadBaselines();
          }}
          onClose={() => setCalled(null)}
        />
      )}
      {opened && baselines.some(({ id }) => id === opened) && (
        <BaselineView
          folder={folder}
          id={opened}
          baselines={baselines}
          onOpen={(name, version) => {
            setOpened(null);
            onShow({ kind: "document", name, version });
          }}
          onAsk={(text) => {
            setOpened(null);
            onAsk(text);
          }}
          onSaved={(file, problems) => {
            setOpened(null);
            setExported({ file, problems });
          }}
          onClose={() => setOpened(null)}
        />
      )}
      {handing && (
        <HandOver
          folder={folder}
          name={handing}
          version={null}
          onSaved={(file) => {
            setHanding(null);
            setExported({ file, problems: [] });
          }}
          onClose={() => setHanding(null)}
        />
      )}
      {bringing && (
        <Returned
          folder={folder}
          name={bringing}
          onTaken={(text, back) => {
            setBringing(null);
            onUndo(text, back);
            onShow({ kind: "document", name: bringing, version: null });
            void onChange();
          }}
          onClose={() => setBringing(null)}
        />
      )}
    </div>
  );
}

type FileRowProps = { file: Found; onDelete?: () => void } & Pick<Props, "onShow" | "onCreate">;

function FileRow({ file: { path, size, changed }, onDelete, onShow, onCreate }: FileRowProps) {
  return (
    <div className="row">
      <button className="open" title={path} onClick={() => onShow({ kind: "file", path })}>
        <FileIcon path={path} />
        <span>
          <strong>{fileName(path)}</strong>
          <span className="muted">
            {[path.slice(0, -fileName(path).length - 1), weight(size), changed > 0 && t("sửa {0}", when(changed))].filter(Boolean).join(" · ")}
          </span>
        </span>
      </button>
      <button className="icon" title={t("Tạo tài liệu từ file này")} aria-label={t("Tạo tài liệu từ {0}", fileName(path))} onClick={() => onCreate({ files: [path] })}>
        <Icon name="keep" />
      </button>
      {onDelete && <Delete label={t("Xóa {0}", fileName(path))} onDelete={onDelete} />}
    </div>
  );
}

function Nothing({ icon, text }: { icon: IconName; text: string }) {
  return (
    <div className="nothing">
      <Icon name={icon} />
      <p>{text}</p>
    </div>
  );
}

/** A document, whose options open with a button or the right button of the mouse. */
function Row({ label, about, items, children }: { label: string; about: string; items: Item[]; children: React.ReactNode }) {
  const [openMenu, menu] = useContextMenu(label, () => items);
  return (
    <div className="ware" onContextMenu={openMenu}>
      {menu}
      <header>
        {children}
        <Menu label={label} items={items}>
          <Icon name="more" />
        </Menu>
      </header>
      <p className="muted" title={about}>
        {about}
      </p>
    </div>
  );
}
