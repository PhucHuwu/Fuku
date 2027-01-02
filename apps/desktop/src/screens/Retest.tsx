// Chooses the tests to run again after a change. Fuku finds them by ids, versions and earlier results, without the AI.
import { t } from "../i18n";
import { useEffect, useMemo, useState } from "react";
import { api, type Baseline, type Candidate, type Proposal, type RunListing, type Since, type Subject, type Touched } from "../api";
import { when } from "../logic";
import { choiceOf, correctText, firstSince, fitsWords, isChosen, judgeText, key, pick, reasonsText, uncovered, writeText, type Picked } from "../retest";
import { MARKS } from "../runs";
import { Shelf, Tabs } from "../shelf";
import { Dialog, Icon, Problem, Spinner } from "../ui";
import { Difference } from "./Compare";
import type { Form } from "./Runs";

type Props = {
  folder: string;
  /** Changes with the documents and the runs. */
  change: unknown;
  runs: RunListing[];
  /** What the user wants to compare with, if they have said so. */
  from: Since | null;
  onBack: () => void;
  onStart: (form: Form) => void;
  onShow: (name: string, text?: string) => void;
  onAsk: (text: string, skill: string) => void;
};

type Part = "chosen" | "others" | "touched";

const ROW = { width: 5000, height: 66 };
const NOTHING: Picked = {};
/** What the user has chosen in each project, while the app is open. */
const kept = new Map<string, { since: Since | null; named: string[]; picked: Picked }>();
/** The choice has become a run. */
export const startedRetest = (folder: string) => void kept.delete(folder);

const valueOf = (since: Since | null) => (since === null ? "" : "run" in since ? `run:${since.run}` : `baseline:${since.baseline}`);
const sinceOf = (value: string): Since | null => {
  const [kind, id] = value.split(":") as [string, string];
  return value === "" ? null : kind === "run" ? { run: id } : { baseline: id };
};

export function Retest({ folder, change, runs, from, onBack, onStart, onShow, onAsk }: Props) {
  const [baselines, setBaselines] = useState<Baseline[] | null>(null);
  const [since, setSince] = useState<Since | null>(from);
  const [named, setNamed] = useState<string[]>(kept.get(folder)?.named ?? []);
  const [picked, setPicked] = useState<Picked>(kept.get(folder)?.picked ?? NOTHING);
  const [found, setFound] = useState<Proposal | null>(null);
  const [part, setPart] = useState<Part>("chosen");
  const [words, setWords] = useState("");
  const [naming, setNaming] = useState(false);
  const [opened, setOpened] = useState<Touched | null>(null);
  const [problem, setProblem] = useState("");
  useEffect(() => {
    let current = true;
    api.baselines(folder).then(
      (all) => {
        if (!current) return;
        const before = kept.get(folder)?.since ?? null;
        const there = before && ("run" in before ? runs.some(({ id }) => id === before.run) : all.some(({ id }) => id === before.baseline));
        setSince(from ?? (there ? before : firstSince(runs, all)));
        setBaselines(all);
      },
      (error) => current && setProblem(String(error)),
    );
    return () => void (current = false);
  }, [folder]);
  useEffect(() => {
    if (!baselines) return;
    kept.set(folder, { since, named, picked });
  }, [folder, baselines, since, named, picked]);
  useEffect(() => {
    if (!baselines) return;
    let current = true;
    api.retest(folder, since, named).then(
      (found) => {
        if (!current) return;
        setProblem("");
        setFound(found);
      },
      (error) => current && setProblem(String(error)),
    );
    return () => void (current = false);
  }, [folder, baselines, since, named, change]);

  const top = (note: string, actions?: React.ReactNode) => (
    <header className="top">
      <button className="icon" aria-label={t("Các test run")} title={t("Các test run")} onClick={onBack}>
        <Icon name="back" />
      </button>
      <div>
        <h1>{t("Chọn test chạy lại")}</h1>
        <p className="muted" role="status">
          {note}
        </p>
      </div>
      {actions && <div className="actions">{actions}</div>}
    </header>
  );
  if (!baselines || !found)
    return (
      <div className="page fit retest">
        {top(t("Fuku so yêu cầu và test với lần trước, không cần AI."))}
        {problem ? (
          <Problem>{problem}</Problem>
        ) : (
          <p className="loading">
            <Spinner /> {t("Đang so…")}
          </p>
        )}
      </div>
    );

  const { tests, touched, chapters, files, requirements } = found;
  const fits = fitsWords(words);
  const shown = (chosen: boolean) =>
    tests.filter((test) => isChosen(test, picked) === chosen && fits(test.id, test.title, test.document, ...test.group, reasonsText(test.why)));
  const { choice, count } = choiceOf(found, picked);
  const late = tests.filter((test) => test.late.length > 0 && isChosen(test, picked));
  const missing = uncovered(touched);
  const shifted = touched.filter(({ fate }) => fate !== "same").length;
  const list = part === "touched" ? [] : shown(part === "chosen");
  const changed = touched.filter(({ id, name, document }) => fits(id, name, document));
  const note = [
    t("{0} trên {1} test", count, tests.length),
    shifted > 0 && t("{0} yêu cầu đã đổi", shifted),
    missing.length > 0 && t("{0} chưa có test", missing.length),
  ];
  const actions = (
    <>
      <button
        title={t("AI đọc nội dung thay đổi để bỏ bớt test thừa và thêm test có liên quan")}
        onClick={() => onAsk(judgeText(found.since, named), "regression-tests")}
      >
        <Icon name="skill" /> <span>{t("Nhờ AI xem lại")}</span>
      </button>
      <button className="primary" disabled={count === 0} onClick={() => onStart({ changes: choice, count, since: found.since })}>
        {t("Tạo test run")}
      </button>
    </>
  );
  return (
    <div className="page fit retest">
      {top(note.filter(Boolean).join(" · "), actions)}
      {problem && <Problem onClose={() => setProblem("")}>{problem}</Problem>}
      <div className="filters compare-with">
        <label>
          {t("Thay đổi từ")}
          <select value={valueOf(since)} onChange={(event) => setSince(sinceOf(event.target.value))}>
            {runs.length > 0 && (
              <optgroup label="Test run">
                {runs.map(({ id, name, started }) => (
                  <option key={id} value={`run:${id}`}>
                    {name} ({when(started)})
                  </option>
                ))}
              </optgroup>
            )}
            {baselines.length > 0 && (
              <optgroup label="Baseline">
                {baselines.map(({ id, name, made }) => (
                  <option key={id} value={`baseline:${id}`}>
                    {name} ({when(made)})
                  </option>
                ))}
              </optgroup>
            )}
            <option value="">{t("Chỉ yêu cầu tôi chọn")}</option>
          </select>
        </label>
        {requirements.length > 0 && (
          <button title={t("Chẳng hạn khi dev đã sửa code mà tài liệu không đổi")} onClick={() => setNaming(true)}>
            <Icon name="attach" /> {t("Yêu cầu bị ảnh hưởng")}
          </button>
        )}
        {named.map((id) => (
          <span key={id} className="chip">
            <span>{id}</span>
            <button className="icon" aria-label={t("Bỏ {0}", id)} title={t("Bỏ {0}", id)} onClick={() => setNamed(named.filter((one) => one !== id))}>
              <Icon name="close" />
            </button>
          </span>
        ))}
      </div>
      <div className="filters">
        <Tabs
          label={t("Phần cần xem")}
          chosen={part}
          onChoose={setPart}
          tabs={[
            { id: "chosen", name: t("Cần chạy"), count },
            { id: "others", name: t("Test khác"), count: tests.length - count },
            { id: "touched", name: t("Vì sao"), count: touched.length },
          ]}
        />
        <input
          type="search"
          aria-label={t("Tìm test case")}
          placeholder={t("Tìm theo mã, tên hoặc lý do")}
          value={words}
          onChange={(event) => setWords(event.target.value)}
        />
      </div>
      {part === "chosen" && late.length > 0 && (
        <p className="notice">
          <Icon name="info" />
          <span>{t("{0} test viết theo yêu cầu cũ. Nên sửa trước khi chạy.", late.length)}</span>
          <button className="quiet" onClick={() => onAsk(correctText(late), "test-cases")}>
            {t("Nhờ AI sửa")}
          </button>
        </p>
      )}
      {part === "touched" && missing.length > 0 && (
        <p className="notice">
          <Icon name="info" />
          <span>{t("{0} yêu cầu đã đổi mà chưa có test.", missing.length)}</span>
          <button className="quiet" onClick={() => onAsk(writeText(missing), "test-cases")}>
            {t("Nhờ AI viết test")}
          </button>
        </p>
      )}
      {part !== "others" && (chapters.length > 0 || files.length > 0) && (
        <p className="unseen muted">
          {chapters.length > 0 && (
            <span title={chapters.map(({ name, document }) => `${name} (${document})`).join("\n")}>
              {t("{0} phần không có mã cũng đã đổi ({1}), Fuku không biết test nào thuộc về chúng.", chapters.length, chapters[0]!.name)}
            </span>
          )}{" "}
          {files.length > 0 && (
            <span title={files.join("\n")}>{t("Fuku không so được yêu cầu nằm trong file của dự án. Nếu chúng đổi, hãy chọn ở “Yêu cầu bị ảnh hưởng”.")}</span>
          )}
        </p>
      )}
      {part === "touched" ? (
        changed.length === 0 ? (
          <Nothing text={words ? t("Không có gì như vậy.") : t("Không có yêu cầu nào đã đổi.")} />
        ) : (
          <Shelf key={words} label={t("Yêu cầu đã đổi")} items={changed} keyOf={({ id }) => id} {...ROW}>
            {(one) => <TouchedRow one={one} onOpen={() => (one.before || one.now ? setOpened(one) : onShow(one.document, one.id))} />}
          </Shelf>
        )
      ) : list.length === 0 ? (
        words ? (
          <Nothing text={t("Không có gì như vậy.")} />
        ) : part === "others" ? (
          <Nothing text={t("Mọi test đều nằm trong phần cần chạy.")} />
        ) : (
          <Nothing
            text={
              found.since
                ? t("Không có gì thay đổi từ “{0}”. Nếu code đã đổi mà tài liệu thì không, hãy chọn yêu cầu bị ảnh hưởng.", found.since)
                : t("Hãy chọn những yêu cầu bị ảnh hưởng, Fuku tìm các test cần chạy.")
            }
            onName={requirements.length > 0 ? () => setNaming(true) : undefined}
          />
        )
      ) : (
        <Shelf key={`${part}|${words}`} label={part === "chosen" ? t("Test cần chạy") : t("Test khác")} items={list} keyOf={key} {...ROW}>
          {(test) => (
            <TestRow
              test={test}
              chosen={part === "chosen"}
              onPick={(on) => setPicked(pick(picked, [test], on))}
              onShow={() => onShow(test.document, test.id || test.title)}
            />
          )}
        </Shelf>
      )}
      {naming && (
        <Naming
          title={t("Yêu cầu bị ảnh hưởng")}
          note={t("Chọn những yêu cầu mà code vừa sửa có đụng tới. Fuku lấy mọi test của chúng, và vài test đại diện cho phần dựa vào chúng.")}
          requirements={requirements}
          named={named}
          onDone={(named) => {
            setNamed(named);
            setNaming(false);
            setPart("chosen");
          }}
          onClose={() => setNaming(false)}
        />
      )}
      {opened && (
        <Dialog title={`${opened.id} ${opened.name}`} onClose={() => setOpened(null)}>
          <p className="muted">{[opened.document, fateOf(opened)].join(" · ")}</p>
          <div className="body">
            <Difference before={opened.before} now={opened.now} />
          </div>
          <div className="actions">
            {opened.now && (
              <button
                onClick={() => {
                  setOpened(null);
                  onShow(opened.document, opened.id);
                }}
              >
                {t("Mở tài liệu")}
              </button>
            )}
            <button onClick={() => setOpened(null)}>{t("Đóng")}</button>
          </div>
        </Dialog>
      )}
    </div>
  );
}

function Nothing({ text, onName }: { text: string; onName?: () => void }) {
  return (
    <div className="nothing">
      <Icon name="runs" />
      <p>{text}</p>
      {onName && (
        <button className="primary" onClick={onName}>
          {t("Chọn yêu cầu bị ảnh hưởng")}
        </button>
      )}
    </div>
  );
}

function TestRow({ test, chosen, onPick, onShow }: { test: Candidate; chosen: boolean; onPick: (on: boolean) => void; onShow: () => void }) {
  const { id, title, document, why, late, last, priority } = test;
  const reasons = reasonsText(why) || (chosen ? t("Bạn chọn thêm") : t("Không liên quan tới thay đổi nào"));
  return (
    <div className="row">
      <input type="checkbox" aria-label={t("Chạy {0}", id || title)} checked={chosen} onChange={(event) => onPick(event.target.checked)} />
      <button className="open" title={`${t("Mở {0}", document)}\n${reasons}`} onClick={onShow}>
        {id && <span className="tag code">{id}</span>}
        <span>
          <strong>{title || id}</strong>
          <span className="muted">{reasons}</span>
        </span>
      </button>
      {late.length > 0 && (
        <span className="tag warn" title={t("Viết trước khi {0} đổi", late.join(", "))}>
          {t("Nên sửa trước")}
        </span>
      )}
      {priority && <span className="muted priority">{priority}</span>}
      {last && (
        <span className={`outcome is-${last.mark}`} title={`${last.run} · ${when(last.time)}`}>
          <Icon name={MARKS[last.mark].icon} /> <span>{MARKS[last.mark].name}</span>
        </span>
      )}
    </div>
  );
}

function fateOf({ fate, named, through }: Touched): string {
  if (through.length > 0) return t("Dựa vào {0}", through.join(", "));
  const words = { new: t("Yêu cầu mới"), changed: t("Đã đổi"), gone: t("Không còn"), same: t("Bạn chọn") };
  return named && fate !== "same" ? `${words[fate]} · ${words.same}` : words[fate];
}

function TouchedRow({ one, onOpen }: { one: Touched; onOpen: () => void }) {
  const { id, name, document, tests, testable, through } = one;
  return (
    <div className="row">
      <button className="open" title={document} onClick={onOpen}>
        <span className="tag code">{id}</span>
        <span>
          <strong>{name || id}</strong>
          <span className="muted">{[fateOf(one), document].join(" · ")}</span>
        </span>
      </button>
      {tests > 0 ? (
        <span className="tag">{t("{0} test", tests)}</span>
      ) : testable && through.length === 0 ? (
        <span className="tag warn">{t("Chưa có test")}</span>
      ) : (
        <span className="muted">{t("Không test riêng")}</span>
      )}
    </div>
  );
}

type NamingProps = { title: string; note: string; requirements: Subject[]; named: string[]; onDone: (named: string[]) => void; onClose: () => void };

/** The user says which requirements are affected, as Fuku does not see what was done to the software. */
export function Naming({ title, note, requirements, named, onDone, onClose }: NamingProps) {
  const [chosen, setChosen] = useState<ReadonlySet<string>>(() => new Set(named));
  const [words, setWords] = useState("");
  const found = useMemo(() => {
    const fits = fitsWords(words);
    return requirements.filter(({ id, name }) => fits(id, name));
  }, [requirements, words]);
  return (
    <Dialog title={title} onClose={onClose}>
      <form
        className="fields run-form"
        onSubmit={(event) => {
          event.preventDefault();
          onDone(requirements.map(({ id }) => id).filter((id) => chosen.has(id)));
        }}
      >
        <p className="muted">{note}</p>
        <input type="search" aria-label={t("Tìm mã")} placeholder={t("Tìm theo mã hoặc tên")} value={words} onChange={(event) => setWords(event.target.value)} />
        <div className="tree">
          {found.length === 0 && <p className="muted">{t("Không có mã nào như vậy.")}</p>}
          {found.map(({ id, name, document }) => (
            <label key={id} className="part" title={document}>
              <input
                type="checkbox"
                checked={chosen.has(id)}
                onChange={(event) => setChosen(new Set(event.target.checked ? [...chosen, id] : [...chosen].filter((one) => one !== id)))}
              />
              <span className="tag code">{id}</span>
              <span className="name">{name}</span>
            </label>
          ))}
        </div>
        <div className="actions">
          <button className="primary">{chosen.size > 0 ? t("Chọn {0} yêu cầu", chosen.size) : t("Không chọn gì")}</button>
          <button type="button" onClick={onClose}>
            {t("Hủy")}
          </button>
        </div>
      </form>
    </Dialog>
  );
}
