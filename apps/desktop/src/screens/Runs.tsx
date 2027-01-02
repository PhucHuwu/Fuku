// Test runs of a project: which there are, and how a new one begins.
import { LOCALE, t } from "../i18n";
import { useEffect, useMemo, useState } from "react";
import { api, type AboutRun, type Mark, type Run as OpenRun, type RunChoice, type RunListing, type Since, type Testable } from "../api";
import { fileName, when } from "../logic";
import { ALL_MARKS, countsOf, grouped, keyOf, MARKS, openIn, picked, placesOf, prioritiesOf, told } from "../runs";
import { askWhere, loadSettings } from "../settings";
import { Shelf } from "../shelf";
import { Dialog, FileIcon, Icon, Menu, Problem, Spinner } from "../ui";
import { Retest, startedRetest } from "./Retest";
import { Run, Share } from "./Run";

type Props = {
  folder: string;
  /** Changes with the documents. */
  change: unknown;
  /** The run that is open. */
  opened: string | null;
  onOpen: (id: string | null) => void;
  /** Shows a document, at some words in it. */
  onShow: (name: string, text?: string) => void;
  /** Puts a request in the message box, with a skill. */
  onAsk: (text: string, skill: string) => void;
  onUndo: (text: string, act: () => unknown) => void;
};

/** A new run, or one that changes: what is said about it. `again` is the run whose tests are run once more, `changes` are tests that were chosen because of a change. */
export type Form = { change: RunListing | OpenRun } | { again: OpenRun } | { changes: RunChoice; count: number; since: string } | "new";

const ROW = { width: 5000, height: 76, dense: 62 };

export function Runs({ folder, change, opened, onOpen, onShow, onAsk, onUndo }: Props) {
  const [all, setAll] = useState<RunListing[] | null>(null);
  const [testable, setTestable] = useState<Testable[]>([]);
  const [form, setForm] = useState<Form | null>(null);
  /** The user chooses tests because of a change, maybe since something that they have named. */
  const [choosing, setChoosing] = useState<{ from: Since | null } | null>(null);
  const [problem, setProblem] = useState("");
  const [exported, setExported] = useState("");
  const [again, setAgain] = useState(0);
  useEffect(() => {
    let current = true;
    void Promise.all([api.runs(folder), api.testable(folder)]).then(
      ([all, testable]) => {
        if (!current) return;
        setAll(all);
        setTestable(testable);
      },
      (error) => current && setProblem(String(error)),
    );
    return () => void (current = false);
  }, [folder, change, again, opened]);
  const reload = () => setAgain((count) => count + 1);
  const attempt = async (work: () => Promise<unknown>) => {
    try {
      setProblem("");
      await work();
    } catch (error) {
      setProblem(String(error));
    }
  };
  const report = (id: string, bugs: boolean) => attempt(async () => onShow(await api.reportRun(folder, id, bugs)));
  const save = ({ id, name }: { id: string; name: string }) =>
    attempt(async () => {
      const file = await askWhere(`${name.replace(/[\\/:*?"<>|]/g, " ")}.xlsx`, "Excel");
      if (!file) return;
      await api.exportRun(folder, id, file);
      setExported(file);
      if (loadSettings().openAfter) await api.openFile(file);
    });
  const remove = ({ id, name }: { id: string; name: string }) =>
    attempt(async () => {
      const deleted = await api.deleteRun(folder, id);
      onOpen(null);
      reload();
      onUndo(t("Đã xóa test run “{0}”", name), () => api.bringBack(folder, deleted).then(reload));
    });
  /** What can be done with a run, in the list and when it is open. */
  const actions = (one: RunListing | OpenRun, counts = "tests" in one ? countsOf(one.tests) : one.counts) => [
    { text: t("Viết test report"), icon: "document" as const, note: t("Fuku đếm và viết, không cần AI"), act: () => void report(one.id, false) },
    ...(counts.failed > 0 ? [{ text: t("Viết bug report"), icon: "warning" as const, act: () => void report(one.id, true) }] : []),
    { text: t("Xuất kết quả ra Excel"), icon: "export" as const, act: () => void save(one) },
    { text: t("Chạy lại một phần"), icon: "retry" as const, act: () => void attempt(async () => setForm({ again: await api.run(folder, one.id) })) },
    ...(testable.length > 0
      ? [
          {
            text: t("Chọn test theo thay đổi từ lần này"),
            icon: "compare" as const,
            act: () => {
              onOpen(null);
              setChoosing({ from: { run: one.id } });
            },
          },
        ]
      : []),
    { text: t("Sửa thông tin"), icon: "edit" as const, act: () => setForm({ change: one }) },
    { text: t("Xóa"), icon: "trash" as const, act: () => void remove(one) },
  ];
  const dialog = form && (
    <RunForm
      folder={folder}
      form={form}
      testable={testable}
      earlier={all ?? []}
      onDone={(id) => {
        setForm(null);
        reload();
        if (!id) return;
        if (choosing) startedRetest(folder);
        setChoosing(null);
        onOpen(id);
      }}
      onClose={() => setForm(null)}
    />
  );

  const saved = exported && (
    <div className="notice good" role="status">
      <div>{t("Đã lưu {0}.", fileName(exported))}</div>
      <button onClick={() => void attempt(() => api.openFile(exported))}>{t("Mở file")}</button>
      <button className="icon" aria-label={t("Đóng thông báo")} onClick={() => setExported("")}>
        <Icon name="close" />
      </button>
    </div>
  );

  if (opened) {
    return (
      <>
        <Run
          key={opened}
          folder={folder}
          id={opened}
          change={`${again}`}
          problem={problem}
          notice={saved}
          onProblem={setProblem}
          actions={actions}
          onBack={() => onOpen(null)}
          onShow={onShow}
          onReport={(bugs) => void report(opened, bugs)}
          onUndo={onUndo}
        />
        {dialog}
      </>
    );
  }
  if (all && choosing) {
    return (
      <>
        <Retest folder={folder} change={change} runs={all} from={choosing.from} onBack={() => setChoosing(null)} onStart={setForm} onShow={onShow} onAsk={onAsk} />
        {dialog}
      </>
    );
  }
  if (!all) return <div className="page fit">{problem && <Problem>{problem}</Problem>}</div>;
  return (
    <div className="page fit">
      <header className="top">
        <div>
          <h1>Test run</h1>
          <p className="muted">{t("Đi qua từng test case và ghi lại kết quả. Fuku giữ số liệu, rồi viết test report và bug report từ đó.")}</p>
        </div>
        {testable.length > 0 && (
          <div className="actions">
            <button title={t("Khi yêu cầu, code hoặc lỗi đã đổi: Fuku đề xuất bộ test nhỏ nhất, kèm lý do")} onClick={() => setChoosing({ from: null })}>
              <Icon name="compare" /> {t("Chọn test chạy lại")}
            </button>
            <button className="primary" onClick={() => setForm("new")}>
              <Icon name="attach" /> {t("Tạo test run")}
            </button>
          </div>
        )}
      </header>
      {problem && <Problem onClose={() => setProblem("")}>{problem}</Problem>}
      {saved}
      {all.length === 0 ? (
        <div className="nothing">
          <Icon name="runs" />
          {testable.length > 0 ? (
            <p>{t("Chưa có test run nào. Chọn test case cần chạy để bắt đầu.")}</p>
          ) : (
            <>
              <p>{t("Dự án chưa có test case nào để chạy.")}</p>
              <button className="primary" onClick={() => onAsk(t("Viết test case cho dự án này"), "test-cases")}>
                <Icon name="skill" /> {t("Nhờ AI viết test case")}
              </button>
            </>
          )}
        </div>
      ) : (
        <Shelf label={t("Các test run")} items={all} keyOf={({ id }) => id} {...ROW}>
          {(one) => (
            <div className="row run">
              <button className="open" title={one.name} onClick={() => onOpen(one.id)}>
                <span>
                  <strong>{one.name}</strong>
                  <small className="muted">{[one.build, one.place, one.tester, when(one.changed)].filter(Boolean).join(" · ")}</small>
                </span>
                <span className="result">
                  <Share counts={one.counts} />
                  <small className="muted">{told(one.counts)}</small>
                </span>
              </button>
              {one.finished ? <span className="tag approved">{t("Đã kết thúc")}</span> : <span className="tag">{t("Đang chạy")}</span>}
              <Menu label={t("Tùy chọn cho {0}", one.name)} title={t("Tùy chọn")} items={actions(one)}>
                <Icon name="more" />
              </Menu>
            </div>
          )}
        </Shelf>
      )}
      {dialog}
    </div>
  );
}

type FormProps = {
  folder: string;
  form: Form;
  testable: Testable[];
  /** Newest first. */
  earlier: RunListing[];
  /** With the id of a new run. */
  onDone: (id: string | null) => void;
  onClose: () => void;
};

function RunForm({ folder, form, testable, earlier, onDone, onClose }: FormProps) {
  const changed = form !== "new" && "change" in form ? form.change : null;
  const repeated = form !== "new" && "again" in form ? form.again : null;
  const affected = form !== "new" && "changes" in form ? form : null;
  const last = changed ?? repeated ?? earlier[0];
  const [about, setAbout] = useState<AboutRun>(() => ({
    name: changed?.name ?? (repeated ? t("{0} – chạy lại", repeated.name) : t(affected ? "Chạy lại {0}" : "Test run {0}", new Date().toLocaleDateString(LOCALE))),
    // A test is mostly run once more because there is a new build.
    build: repeated || affected ? "" : (last?.build ?? ""),
    place: last?.place ?? "",
    tester: last?.tester ?? "",
  }));
  const [chosen, setChosen] = useState<ReadonlySet<string>>(
    () => new Set(testable.length === 1 ? testable[0]!.tests.map((_, at) => keyOf(testable[0]!.document, at)) : []),
  );
  const [priority, setPriority] = useState("");
  const [marks, setMarks] = useState<(Mark | "open")[]>(["failed", "blocked", "open"]);
  const [problem, setProblem] = useState("");
  const [busy, setBusy] = useState(false);
  const priorities = useMemo(() => prioritiesOf(testable), [testable]);
  const places = repeated ? placesOf(repeated.tests, marks) : [];
  const { choice, count }: { choice: RunChoice; count: number } = repeated
    ? { choice: { again: [repeated.id, places] }, count: places.length }
    : affected
      ? { choice: affected.changes, count: affected.count }
      : picked(testable, chosen, priority);
  const save = async () => {
    setBusy(true);
    try {
      if (changed) await api.changeRun(folder, changed.id, about, changed.finished !== null);
      onDone(changed ? null : await api.startRun(folder, about, choice));
    } catch (error) {
      setProblem(String(error));
      setBusy(false);
    }
  };
  const choose = (keys: string[], on: boolean) => setChosen((chosen) => new Set(on ? [...chosen, ...keys] : [...chosen].filter((key) => !keys.includes(key))));
  const box = (name: React.ReactNode, keys: string[]) => {
    const some = keys.filter((key) => chosen.has(key)).length;
    return (
      <label className="part">
        <input
          type="checkbox"
          checked={some === keys.length}
          ref={(input) => void (input && (input.indeterminate = some > 0 && some < keys.length))}
          onChange={(event) => choose(keys, event.target.checked)}
        />
        {name}
        <span className="muted">{keys.length}</span>
      </label>
    );
  };
  const field = (name: keyof AboutRun, text: string, example: string) => (
    <label>
      {text}
      <input value={about[name]} maxLength={80} placeholder={example} onChange={(event) => setAbout({ ...about, [name]: event.target.value })} />
    </label>
  );
  const counts = repeated && countsOf(repeated.tests);
  return (
    <Dialog title={changed ? t("Sửa thông tin test run") : repeated ? t("Chạy lại {0}", repeated.name) : t("Tạo test run")} onClose={onClose}>
      {problem && <Problem>{problem}</Problem>}
      <form
        className="fields run-form"
        onSubmit={(event) => {
          event.preventDefault();
          void save();
        }}
      >
        {field("name", t("Tên"), "")}
        <div className="beside">
          {field("build", t("Bản được test"), t("Ví dụ: 1.2.0"))}
          {field("place", t("Môi trường"), t("Ví dụ: Chrome, staging"))}
          {field("tester", t("Người test"), "")}
        </div>
        {affected?.since && <p className="muted">{t("Các test được chọn theo thay đổi từ “{0}”. Lý do đi kèm từng test.", affected.since)}</p>}
        {counts && (
          <fieldset>
            <legend>{t("Chạy lại các test case")}</legend>
            {([...ALL_MARKS.filter((mark) => mark !== "passed"), "open", "passed"] as const).map((mark) => {
              const many = mark === "open" ? openIn(counts) : counts[mark];
              return (
                many > 0 && (
                  <label key={mark} className="part">
                    <input
                      type="checkbox"
                      checked={marks.includes(mark)}
                      onChange={(event) => setMarks(event.target.checked ? [...marks, mark] : marks.filter((one) => one !== mark))}
                    />
                    {mark === "open" ? t("Chưa chạy") : MARKS[mark].name}
                    <span className="muted">{many}</span>
                  </label>
                )
              );
            })}
          </fieldset>
        )}
        {form === "new" && (
          <fieldset>
            <legend>{t("Test case cần chạy")}</legend>
            {priorities.length > 1 && (
              <select aria-label={t("Mức ưu tiên")} value={priority} onChange={(event) => setPriority(event.target.value)}>
                <option value="">{t("Mọi mức ưu tiên")}</option>
                {priorities.map((one) => (
                  <option key={one} value={one}>
                    {t("Ưu tiên: {0}", one)}
                  </option>
                ))}
              </select>
            )}
            <div className="tree">
              {testable.map(({ document, tests }) => {
                const groups = grouped(tests);
                return (
                  <div key={document}>
                    {box(
                      <>
                        <FileIcon path={document} /> <strong>{document}</strong>
                      </>,
                      tests.map((_, at) => keyOf(document, at)),
                    )}
                    {groups.length > 1 && (
                      <div className="inner">
                        {groups.map(({ name, items }) => (
                          <div key={name}>
                            {box(
                              name || t("Không có nhóm"),
                              items.map(({ at }) => keyOf(document, at)),
                            )}
                          </div>
                        ))}
                      </div>
                    )}
                  </div>
                );
              })}
            </div>
          </fieldset>
        )}
        <div className="actions">
          <button className="primary" disabled={busy || !about.name.trim() || (!changed && count === 0)}>
            {busy ? <Spinner /> : null} {changed ? t("Lưu") : t("Bắt đầu với {0} test case", count)}
          </button>
          <button type="button" onClick={onClose}>
            {t("Hủy")}
          </button>
        </div>
      </form>
    </Dialog>
  );
}
