// One test run: the tests on the left, and the one at hand with its steps and its result.
import { t } from "../i18n";
import { useEffect, useRef, useState, type ReactNode } from "react";
import { api, type Mark, type Outcome, type Run as OpenRun, type RunCounts, type Severity, type Test } from "../api";
import { fileName, when } from "../logic";
import { choosePictures, keepPicture, KINDS } from "../pictures";
import { reasonsText } from "../retest";
import { ALL_MARKS, blank, countsOf, fitting, grouped, MARKS, nextOpen, openIn, SEVERITIES, told, type Filter } from "../runs";
import { Dialog, Icon, Menu, Picture, Problem, Spinner, useDropped, type Item } from "../ui";

/** How much of a run has come to what. The words next to it say the same. */
export function Share({ counts }: { counts: RunCounts }) {
  return (
    <span className="share" role="img" aria-label={told(counts)} title={told(counts)}>
      {ALL_MARKS.map((mark) => counts[mark] > 0 && <i key={mark} className={`is-${mark}`} style={{ flexGrow: counts[mark] }} />)}
      {openIn(counts) > 0 && <i style={{ flexGrow: openIn(counts) }} />}
    </span>
  );
}

type Props = {
  folder: string;
  id: string;
  /** Changes when something was said about the run elsewhere. */
  change: string;
  problem: string;
  /** What was done, above the tests. */
  notice: ReactNode;
  onProblem: (problem: string) => void;
  actions: (run: OpenRun) => Item[];
  onBack: () => void;
  onShow: (name: string, text?: string) => void;
  onReport: (bugs: boolean) => void;
  onUndo: (text: string, act: () => unknown) => void;
};

/** Where the user was in each run. */
const places = new Map<string, number>();

export function Run({ folder, id, change, problem, notice, onProblem, actions, onBack, onShow, onReport, onUndo }: Props) {
  const [run, setRun] = useState<OpenRun | null>(null);
  const [at, setAt] = useState(places.get(id) ?? 0);
  const [filter, setFilter] = useState<Filter>("all");
  const [words, setWords] = useState("");
  /** Where there is no room for both, the list takes the place of the test. */
  const [listing, setListing] = useState(false);
  /** What the user is writing about tests, by their places. It waits while they look at another one. */
  const [drafts, setDrafts] = useState<Record<number, Outcome>>({});
  const [busy, setBusy] = useState(false);
  const list = useRef<HTMLDivElement>(null);
  const body = useRef<HTMLDivElement>(null);
  const attempt = async (work: () => Promise<unknown>) => {
    setBusy(true);
    try {
      onProblem("");
      await work();
    } catch (error) {
      onProblem(String(error));
    }
    setBusy(false);
  };
  useEffect(() => {
    let current = true;
    api.run(folder, id).then(
      (run) => {
        if (!current) return;
        setRun(run);
        // Somebody who comes back goes on where they stopped.
        if (!places.has(id)) setAt(run.finished ? 0 : (nextOpen(run.tests, -1) ?? 0));
      },
      (error) => current && onProblem(String(error)),
    );
    return () => void (current = false);
  }, [folder, id, change]);
  useEffect(() => {
    if (!run) return;
    places.set(id, at);
    body.current?.scrollTo(0, 0);
    list.current?.querySelector('[aria-current="true"]')?.scrollIntoView({ block: "nearest" });
  }, [at, run === null, listing]);

  const draft = drafts[at];
  const setDraft = (outcome: Outcome | null) => setDrafts(({ [at]: _, ...others }) => (outcome ? { ...others, [at]: outcome } : others));
  const mark = (places: number[], outcome: Outcome | null) => attempt(async () => setRun(await api.markTests(folder, id, places, outcome)));
  const test = run?.tests[at];
  const save = (outcome: Outcome) =>
    attempt(async () => {
      const next = await api.markTests(folder, id, [at], outcome);
      setRun(next);
      setDraft(null);
      // Whoever corrects a result stays where they are.
      if (!test?.outcome) setAt(nextOpen(next.tests, at) ?? at);
    });
  const press = (mark: Mark) => {
    if (!run || run.finished || busy || !test) return;
    // Nothing has to be said about a test that passes.
    if (mark === "passed") return void save(blank("passed"));
    const before = draft ?? test.outcome;
    setDraft(before && before.mark !== "passed" ? { ...before, mark, severity: mark === "failed" ? (before.severity ?? "medium") : null } : blank(mark));
  };
  const go = (to: number) => {
    if (run?.tests[to]) setAt(to);
  };
  const act = useRef({ press, go, at });
  act.current = { press, go, at };
  useEffect(() => {
    const key = (event: KeyboardEvent) => {
      if (event.defaultPrevented || event.ctrlKey || event.metaKey || event.altKey || event.isComposing) return;
      const target = event.target as Element;
      if (target.closest("input, textarea, select, .preview, [contenteditable]") || document.querySelector(".veil")) return;
      const mark = ALL_MARKS.find((mark) => MARKS[mark].key === event.key.toUpperCase());
      const step = { ArrowLeft: -1, ArrowRight: 1 }[event.key];
      if (!mark && !step) return;
      event.preventDefault();
      if (mark) act.current.press(mark);
      else act.current.go(act.current.at + step!);
    };
    addEventListener("keydown", key);
    return () => removeEventListener("keydown", key);
  }, []);

  if (!run || !test)
    return (
      <div className="page fit">
        {problem ? (
          <>
            <Problem>{problem}</Problem>
            <button onClick={onBack}>{t("Các test run")}</button>
          </>
        ) : (
          <p className="loading">
            <Spinner /> {t("Đang mở…")}
          </p>
        )}
      </div>
    );
  const counts = countsOf(run.tests);
  const groups = grouped(run.tests, fitting(filter, words));
  const markAll = (name: string, open: number[], mark: Mark) =>
    attempt(async () => {
      setRun(await api.markTests(folder, id, open, blank(mark)));
      onUndo(t("Đã đánh dấu {0} test của “{1}” là {2}", open.length, name, MARKS[mark].name), async () => {
        setRun(await api.markTests(folder, id, open, null));
      });
    });
  const finish = (finished: boolean) =>
    attempt(async () => {
      await api.changeRun(folder, id, run, finished);
      setRun(await api.run(folder, id));
    });
  const done = openIn(counts) === 0;
  return (
    <div className={listing ? "page fit run-page listing" : "page fit run-page"}>
      <header className="top">
        <button className="icon" aria-label={t("Các test run")} title={t("Các test run")} onClick={onBack}>
          <Icon name="back" />
        </button>
        <div>
          <h1 title={run.name}>{run.name}</h1>
          <p className="muted">{[run.build, run.place, run.tester].filter(Boolean).join(" · ")}</p>
        </div>
        <div className="actions">
          {run.finished ? (
            <button disabled={busy} onClick={() => void finish(false)}>
              <Icon name="undo" /> <span>{t("Mở lại")}</span>
            </button>
          ) : (
            <button
              className={done ? "primary" : undefined}
              disabled={busy}
              aria-label={t("Kết thúc")}
              title={t("Kết thúc: giữ nguyên kết quả từ lúc này")}
              onClick={() => void finish(true)}
            >
              <Icon name="flag" /> <span>{t("Kết thúc")}</span>
            </button>
          )}
          <button
            className={run.finished ? "primary" : undefined}
            aria-label={t("Viết report")}
            title={t("Viết report")}
            disabled={busy || openIn(counts) === counts.all}
            onClick={() => onReport(false)}
          >
            <Icon name="document" /> <span>{t("Viết report")}</span>
          </button>
          <Menu label={t("Tùy chọn cho {0}", run.name)} title={t("Tùy chọn")} items={actions(run)}>
            <Icon name="more" />
          </Menu>
        </div>
      </header>
      <div className="progress">
        <Share counts={counts} />
        <span role="status">{told(counts)}</span>
        <button className="quiet to-list" aria-pressed={listing} onClick={() => setListing(!listing)}>
          <Icon name="list" /> {listing ? t("Xem test case") : t("Danh sách")}
        </button>
      </div>
      {problem && <Problem onClose={() => onProblem("")}>{problem}</Problem>}
      {notice}
      {run.stale.length > 0 && (
        <p className="notice">
          <Icon name="info" />
          <span>{t("{0} test case chưa chạy đã đổi nội dung trong tài liệu.", run.stale.length)}</span>
          <button className="quiet" disabled={busy} onClick={() => void attempt(async () => setRun(await api.refreshRun(folder, id)))}>
            {t("Lấy nội dung mới")}
          </button>
        </p>
      )}
      <div className="running">
        <section className="tests" aria-label={t("Test case")}>
          <div className="filters">
            <input type="search" aria-label={t("Tìm test case")} placeholder={t("Tìm test case")} value={words} onChange={(event) => setWords(event.target.value)} />
            <select aria-label={t("Lọc theo kết quả")} value={filter} onChange={(event) => setFilter(event.target.value as Filter)}>
              <option value="all">{t("Tất cả ({0})", counts.all)}</option>
              <option value="open">{t("Chưa chạy ({0})", openIn(counts))}</option>
              {ALL_MARKS.map((mark) => (
                <option key={mark} value={mark}>
                  {MARKS[mark].name} ({counts[mark]})
                </option>
              ))}
            </select>
          </div>
          <div className="scrolling" ref={list}>
            {groups.length === 0 && <p className="muted">{t("Không có test case nào như vậy.")}</p>}
            {groups.map(({ name, items }) => {
              const open = items.filter(({ test }) => !test.outcome).map(({ at }) => at);
              return (
                <div key={name} role="group" aria-label={name || undefined}>
                  <header>
                    <strong title={name}>{name || t("Không có nhóm")}</strong>
                    {open.length > 0 && !run.finished && (
                      <Menu
                        label={t("Đánh dấu cả nhóm {0}", name)}
                        title={t("Đánh dấu cả nhóm")}
                        items={(["passed", "blocked", "skipped"] as const).map((mark) => ({
                          text: t("{0} cho {1} test chưa chạy", MARKS[mark].name, open.length),
                          icon: MARKS[mark].icon,
                          act: () => void markAll(name, open, mark),
                        }))}
                      >
                        <Icon name="more" />
                      </Menu>
                    )}
                  </header>
                  {items.map(({ at: place, test }) => (
                    <button
                      key={place}
                      className="quiet"
                      aria-current={place === at}
                      title={`${test.id} ${test.title}`.trim()}
                      onClick={() => {
                        go(place);
                        setListing(false);
                      }}
                    >
                      <Result outcome={test.outcome} bare />
                      <span>
                        {test.id && <small>{test.id}</small>}
                        {test.title}
                      </span>
                    </button>
                  ))}
                </div>
              );
            })}
          </div>
        </section>
        <section className="test" aria-label={t("Test case đang xem")}>
          <div className="scrolling" ref={body}>
            <Case test={test} failed={(draft ?? test.outcome)?.step ?? null} onShow={onShow} />
          </div>
          <footer>
            {draft ? (
              <Telling
                key={at}
                folder={folder}
                test={test}
                draft={draft}
                busy={busy}
                last={!test.outcome && nextOpen(run.tests, at) === null}
                onDraft={setDraft}
                onProblem={onProblem}
                onSave={() => void save(draft)}
              />
            ) : (
              test.outcome && <Told outcome={test.outcome} fixed={run.finished !== null} onEdit={() => setDraft(test.outcome)} onClear={() => void mark([at], null)} />
            )}
            <div className="marking">
              <button className="icon" aria-label={t("Test trước")} title={t("Test trước (←)")} disabled={at === 0} onClick={() => go(at - 1)}>
                <Icon name="back" />
              </button>
              <span className="muted">
                {at + 1}/{counts.all}
              </span>
              <button className="icon" aria-label={t("Test sau")} title={t("Test sau (→)")} disabled={at === counts.all - 1} onClick={() => go(at + 1)}>
                <Icon name="forward" />
              </button>
              {!run.finished && (
                <div className="marks" role="group" aria-label={t("Kết quả")}>
                  {ALL_MARKS.map((mark) => (
                    <button
                      key={mark}
                      className={`is-${mark}`}
                      aria-pressed={(draft ?? test.outcome)?.mark === mark}
                      title={`${MARKS[mark].about} (${MARKS[mark].key})`}
                      disabled={busy}
                      onClick={() => press(mark)}
                    >
                      <Icon name={MARKS[mark].icon} /> <span>{MARKS[mark].name}</span>
                    </button>
                  ))}
                </div>
              )}
            </div>
          </footer>
        </section>
      </div>
    </div>
  );
}

/** What came out, as a sign with its name. `bare` leaves the name to those who cannot see the sign. */
function Result({ outcome, bare }: { outcome: Outcome | null; bare?: boolean }) {
  const name = outcome ? MARKS[outcome.mark].name : t("Chưa chạy");
  return (
    <span className={`outcome is-${outcome?.mark ?? "open"}`} title={name}>
      {outcome ? <Icon name={MARKS[outcome.mark].icon} /> : <i />}
      <span className={bare ? "hidden" : undefined}>{name}</span>
    </span>
  );
}

function Case({ test, failed, onShow }: { test: Test; failed: number | null; onShow: Props["onShow"] }) {
  const { id, title, group, priority, about, before, steps, earlier, document, why } = test;
  const data = steps.some((step) => step.data);
  return (
    <>
      <header>
        <p className="muted">{[id, ...group].filter(Boolean).join(" · ")}</p>
        <h2>{title || id}</h2>
        <p className="muted">
          {priority && <span>{t("Ưu tiên: {0}", priority)}</span>}
          {about && <span>{t("Yêu cầu: {0}", about)}</span>}
          <button className="quiet" title={t("Mở {0}", document)} onClick={() => onShow(document, id || title)}>
            {fileName(document)}
          </button>
        </p>
      </header>
      {earlier && (
        <p className="earlier">
          {t("Lần trước:")} <Result outcome={earlier} /> {earlier.bug && <span className="tag">{earlier.bug}</span>} <span>{earlier.actual}</span>
        </p>
      )}
      {why.length > 0 && (
        <p className="earlier">
          <strong>{t("Chạy lại vì:")}</strong> <span>{reasonsText(why)}</span>
        </p>
      )}
      {before && (
        <div className="before">
          <strong>{t("Tiền điều kiện")}</strong>
          <p>{before}</p>
        </div>
      )}
      {steps.length > 0 && (
        <table>
          <thead>
            <tr>
              <th>#</th>
              <th>{t("Bước")}</th>
              {data && <th className="data">{t("Dữ liệu")}</th>}
              <th>{t("Kết quả mong đợi")}</th>
            </tr>
          </thead>
          <tbody>
            {steps.map((step, at) => (
              <tr key={at} className={failed === at ? "failed" : undefined}>
                <td>{at + 1}</td>
                <td>{step.action}</td>
                {data && <td data-name={step.data && t("Dữ liệu")}>{step.data}</td>}
                <td data-name={step.expected && t("Kết quả mong đợi")}>{step.expected}</td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
    </>
  );
}

/** A result that is there already. */
function Told({ outcome, fixed, onEdit, onClear }: { outcome: Outcome; fixed: boolean; onEdit: () => void; onClear: () => void }) {
  const { mark, actual, severity, pictures, bug, time } = outcome;
  return (
    <div className="said">
      <p>
        <Result outcome={outcome} />
        {bug && <span className="tag">{bug}</span>}
        {severity && <span>{SEVERITIES[severity]}</span>}
        <span className="muted">{when(time)}</span>
        {!fixed && (
          <span className="actions">
            {mark !== "passed" && (
              <button className="quiet" onClick={onEdit}>
                {t("Sửa")}
              </button>
            )}
            <button className="quiet" onClick={onClear}>
              {t("Bỏ kết quả")}
            </button>
          </span>
        )}
      </p>
      {actual && <p className="actual">{actual}</p>}
      <Evidence pictures={pictures} />
    </div>
  );
}

/** Small pictures that open when they are pressed. */
function Evidence({ pictures, onRemove }: { pictures: string[]; onRemove?: (path: string) => void }) {
  const [large, setLarge] = useState<string | null>(null);
  if (pictures.length === 0) return null;
  return (
    <div className="evidence">
      {pictures.map((path) => (
        <span key={path}>
          <button className="quiet" title={t("Xem ảnh {0}", fileName(path))} onClick={() => setLarge(path)}>
            <Picture path={path} text={fileName(path)} />
          </button>
          {onRemove && (
            <button className="icon" aria-label={t("Bỏ ảnh {0}", fileName(path))} title={t("Bỏ ảnh")} onClick={() => onRemove(path)}>
              <Icon name="close" />
            </button>
          )}
        </span>
      ))}
      {large && (
        <Dialog title={fileName(large)} onClose={() => setLarge(null)}>
          <div className="evidence-large">
            <Picture path={large} text={fileName(large)} />
          </div>
        </Dialog>
      )}
    </div>
  );
}

type TellingProps = {
  folder: string;
  test: Test;
  draft: Outcome;
  busy: boolean;
  /** Whether no other test waits after this one. */
  last: boolean;
  onDraft: (outcome: Outcome | null) => void;
  onProblem: (problem: string) => void;
  onSave: () => void;
};

/** What went wrong, or why a test was not run. */
function Telling({ folder, test, draft, busy, last, onDraft, onProblem, onSave }: TellingProps) {
  const latest = useRef(draft);
  latest.current = draft;
  const change = (more: Partial<Outcome>) => onDraft({ ...latest.current, ...more });
  const take = async (bring: () => Promise<string[]>) => {
    try {
      const paths = await bring();
      change({ pictures: [...new Set([...latest.current.pictures, ...paths])] });
    } catch (error) {
      onProblem(String(error));
    }
  };
  const failed = draft.mark === "failed";
  useDropped((files) => {
    const pictures = files.filter((file) => KINDS.includes(file.split(".").at(-1)!.toLowerCase()));
    if (failed && pictures.length > 0) void take(() => Promise.all(pictures.map((file) => api.takeEvidence(folder, file))));
  });
  const box = useRef<HTMLTextAreaElement>(null);
  useEffect(() => box.current?.focus(), [draft.mark]);
  return (
    <form
      className="telling"
      onSubmit={(event) => {
        event.preventDefault();
        if (!busy) onSave();
      }}
      onKeyDown={(event) => {
        if (event.key !== "Enter" || !(event.ctrlKey || event.metaKey) || event.nativeEvent.isComposing) return;
        event.preventDefault();
        if (!busy) onSave();
      }}
      onPaste={(event) => {
        const pictures = [...event.clipboardData.files].filter((file) => file.type.startsWith("image/"));
        // Word and Excel offer a picture of the text as well.
        if (!failed || pictures.length === 0 || event.clipboardData.getData("text/plain").trim()) return;
        event.preventDefault();
        void take(() => Promise.all(pictures.map((file) => keepPicture(folder, file))));
      }}
    >
      <textarea
        ref={box}
        rows={2}
        maxLength={4000}
        aria-label={failed ? t("Kết quả thực tế") : t("Lý do")}
        placeholder={failed ? t("Thực tế xảy ra gì? Dán ảnh chụp màn hình vào đây cũng được.") : t("Vì sao chưa chạy được? (không bắt buộc)")}
        value={draft.actual}
        onChange={(event) => change({ actual: event.target.value })}
      />
      {failed && <Evidence pictures={draft.pictures} onRemove={(path) => change({ pictures: draft.pictures.filter((one) => one !== path) })} />}
      <div className="more-facts">
        {failed && (
          <>
            <select aria-label={t("Mức nghiêm trọng")} value={draft.severity ?? "medium"} onChange={(event) => change({ severity: event.target.value as Severity })}>
              {Object.entries(SEVERITIES).map(([severity, name]) => (
                <option key={severity} value={severity}>
                  {t("Mức: {0}", name)}
                </option>
              ))}
            </select>
            {test.steps.length > 1 && (
              <select
                aria-label={t("Sai ở bước")}
                value={draft.step ?? ""}
                onChange={(event) => change({ step: event.target.value === "" ? null : Number(event.target.value) })}
              >
                <option value="">{t("Sai ở bước…")}</option>
                {test.steps.map((_, at) => (
                  <option key={at} value={at}>
                    {t("Sai ở bước {0}", at + 1)}
                  </option>
                ))}
              </select>
            )}
            <button type="button" title={t("Thêm ảnh chụp màn hình")} onClick={() => void take(() => choosePictures(folder, api.takeEvidence))}>
              <Icon name="picture" /> {t("Thêm ảnh")}
            </button>
          </>
        )}
        <span className="actions">
          <button type="button" className="quiet" onClick={() => onDraft(null)}>
            {t("Hủy")}
          </button>
          <button className="primary" disabled={busy} title="Ctrl + Enter">
            {test.outcome || last ? t("Lưu kết quả") : t("Lưu, sang test sau")}
          </button>
        </span>
      </div>
    </form>
  );
}
