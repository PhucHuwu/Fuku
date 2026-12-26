// Makes a picture from a table of a document, and changes how a chart looks. The AI has no part in it.
import { t } from "../i18n";
import { useEffect, useMemo, useState, type ReactNode } from "react";
import { api, type Drawing } from "../api";
import {
  chartOf,
  chartText,
  chartTitle,
  columnsOf,
  FORMS,
  gridText,
  laidOut,
  lookOf,
  planOf,
  planText,
  sortingOf,
  standingOut,
  tableIn,
  titleFor,
  withBlock,
  withLook,
  withPicture,
  type Choice,
  type Column,
  type Form,
  type Look,
  type Plan,
  type Sorting,
} from "../charts";
import { fold } from "../logic";
import { Dialog, Icon, Problem, Spinner, type IconName } from "../ui";

type Kind = Form | "gantt" | "grid";

/** Those that not every table can become come first: they suit it best. */
const KINDS: [Kind, string, IconName][] = [
  ["gantt", "Gantt chart", "chartPlan"],
  ["grid", t("Ma trận"), "chartGrid"],
  ["cột", t("Cột"), "chart"],
  ["cột chồng", t("Cột chồng"), "chartPiled"],
  ["thanh", t("Thanh"), "chartBars"],
  ["thanh chồng", t("Thanh chồng"), "chartBarsPiled"],
  ["đường", t("Đường"), "chartLine"],
  ["tỷ lệ", t("Tỷ lệ"), "chartShare"],
  ["tròn", t("Tròn"), "chartRing"],
];

const isPiled = (kind: Kind) => kind === "cột chồng" || kind === "thanh chồng";
const isWhole = (kind: Kind) => kind === "tỷ lệ" || kind === "tròn";

/** Why a kind cannot show that many series. Empty when it can. */
function barred(kind: Kind, series: number): string {
  if (isPiled(kind) && series < 2) return t("Cần từ hai cột số liệu");
  return isWhole(kind) && series > 1 ? t("Chỉ chia được một cột số liệu") : "";
}

/** The kind that shows this many series and is most like the one that was asked for. */
function closest(form: Form, series: number): Form {
  if (!barred(form, series)) return form;
  return isWhole(form) ? "thanh chồng" : form === "cột chồng" ? "cột" : "thanh";
}

/** The picture of a text. The last one stays while the next one is drawn. */
function useDrawing(kind: string, text: string): { drawing: Drawing | null; problem: string; ready: boolean } {
  const [drawn, setDrawn] = useState<{ of: string; drawing: Drawing | null; problem: string }>({ of: "", drawing: null, problem: "" });
  const of = `${kind}\n${text}`;
  useEffect(() => {
    let current = true;
    // Not for every letter that is typed.
    const wait = setTimeout(() => {
      api.drawDiagram(kind, text).then(
        (drawing) => current && setDrawn({ of, drawing, problem: "" }),
        // Nobody sees the lines of the text here.
        (error) => current && setDrawn(({ drawing }) => ({ of, drawing, problem: String(error).replace(/^(Dòng|Line) \d+: /, "") })),
      );
    }, 120);
    return () => {
      current = false;
      clearTimeout(wait);
    };
  }, [kind, text, of]);
  return { ...drawn, ready: drawn.of === of && !drawn.problem };
}

type FrameProps = {
  title: string;
  kinds: Kind[];
  /** Nothing when Fuku has chosen one that suits the figures. */
  kind: Kind | null;
  onKind: (kind: Kind) => void;
  series: number;
  text: string;
  act: string;
  onSave: () => Promise<void>;
  onClose: () => void;
  children: ReactNode;
};

/** The kinds, what can be chosen for one, and how it looks. */
function Frame({ title, kinds, kind, onKind, series, text, act, onSave, onClose, children }: FrameProps) {
  const { drawing, problem, ready } = useDrawing(kind === "gantt" || kind === "grid" ? kind : "chart", text);
  const [touched, setTouched] = useState(false);
  const [saving, setSaving] = useState(false);
  const [failed, setFailed] = useState("");
  const own = /^Biểu đồ (cột chồng|cột|thanh chồng|thanh|đường|tỷ lệ|tròn)/.exec(drawing?.description ?? "")?.[1];
  const saveIt = async () => {
    setSaving(true);
    setFailed("");
    try {
      await onSave();
    } catch (error) {
      setFailed(String(error));
      setSaving(false);
    }
  };
  return (
    <Dialog title={title} steady={touched} onClose={onClose}>
      <div className="charting" onChange={() => setTouched(true)}>
        <div className="forms" role="radiogroup" aria-label={t("Kiểu")}>
          {KINDS.filter(([one]) => kinds.includes(one)).map(([one, name, icon]) => (
            <button
              key={one}
              role="radio"
              aria-checked={one === (kind ?? own)}
              disabled={Boolean(barred(one, series))}
              title={barred(one, series) || undefined}
              onClick={() => onKind(one)}
            >
              <Icon name={icon} /> {name}
            </button>
          ))}
        </div>
        <div className="choosing">{children}</div>
        <div className="drawing">
          {problem ? <Problem>{problem}</Problem> : !drawing && <Spinner />}
          {drawing && !problem && <img src={`data:image/svg+xml,${encodeURIComponent(drawing.svg)}`} alt={drawing.description} />}
          {drawing && !problem && drawing.remarks.length > 0 && (
            <ul>
              {drawing.remarks.map((remark) => (
                <li key={remark}>{remark}.</li>
              ))}
            </ul>
          )}
        </div>
      </div>
      {failed && <Problem>{failed}</Problem>}
      <div className="actions">
        <button className="primary" disabled={!ready || saving} onClick={() => void saveIt()}>
          <Icon name="check" /> {act}
        </button>
        <button className="quiet" onClick={onClose}>
          {t("Hủy")}
        </button>
      </div>
    </Dialog>
  );
}

type PickProps<T> = { label: string; value: T; among: [T, string][]; disabled?: boolean; onChange: (value: T) => void };

function Pick<T extends string | number>({ label, value, among, disabled, onChange }: PickProps<T>) {
  return (
    <label className="field">
      <span>{label}</span>
      <select value={value} disabled={disabled} onChange={(event) => onChange(among.find(([one]) => String(one) === event.target.value)![0])}>
        {among.map(([one, name]) => (
          <option key={one} value={one}>
            {name}
          </option>
        ))}
      </select>
    </label>
  );
}

/** What can be changed about every chart. */
function LookFields({ look, names, limited, onChange }: { look: Look; names: string[]; limited: boolean; onChange: (look: Look) => void }) {
  return (
    <>
      <label className="field">
        <span>{t("Đơn vị")}</span>
        <input value={look.unit} placeholder={t("Ví dụ: test case")} maxLength={30} onChange={(event) => onChange({ ...look, unit: event.target.value })} />
      </label>
      <Pick
        label={t("Làm nổi")}
        value={names.find((name) => fold(name) === fold(look.bright)) ?? ""}
        among={[["", t("Không§none")], ...[...new Set(names)].map((name): [string, string] => [name, name])]}
        disabled={names.length === 0}
        onChange={(bright) => onChange({ ...look, bright })}
      />
      {limited && (
        <>
          <label className="field">
            <span>{t("Mốc để so")}</span>
            <input value={look.limit} placeholder={t("Ví dụ: 95")} maxLength={20} onChange={(event) => onChange({ ...look, limit: event.target.value })} />
          </label>
          <label className="field">
            <span>{t("Tên của mốc")}</span>
            <input
              value={look.goal}
              placeholder={t("Ví dụ: Mục tiêu")}
              maxLength={30}
              disabled={!look.limit.trim()}
              onChange={(event) => onChange({ ...look, goal: event.target.value })}
            />
          </label>
        </>
      )}
    </>
  );
}

function Tick({ checked, disabled, onChange, children }: { checked: boolean; disabled?: boolean; onChange: (on: boolean) => void; children: ReactNode }) {
  return (
    <label className="option">
      <input type="checkbox" checked={checked} disabled={disabled} onChange={(event) => onChange(event.target.checked)} />
      <span>{children}</span>
    </label>
  );
}

type Props = {
  /** The text of the whole document. */
  text: string;
  /** The lines of the table, or of the chart. */
  lines: [number, number];
  /** Sheets need no captions. */
  sheet: boolean;
  /** Takes the new text, the line where the picture begins, and what was done, up to the name of the document. */
  onSave: (text: string, line: number, done: string) => Promise<void>;
  onClose: () => void;
};

/** Changes how a chart looks. Its figures stay. */
export function ChartLook({ text, lines: [first, last], onSave, onClose }: Props) {
  const before = useMemo(
    () =>
      text
        .split("\n")
        .slice(first, last - 1)
        .map((line) => line.trim())
        .join("\n"),
    [text, first, last],
  );
  const { look: own, groups, rows } = useMemo(() => lookOf(before), [before]);
  const [look, setLook] = useState(own);
  const drawn = withLook(before, look);
  return (
    <Frame
      title={t("Chỉnh biểu đồ")}
      kinds={[...FORMS]}
      kind={look.form}
      onKind={(kind) => setLook({ ...look, form: kind as Form })}
      series={Math.max(1, groups.length)}
      text={drawn}
      act={t("Lưu")}
      onSave={() => onSave(withBlock(text, first, last, drawn), first, t("Đã chỉnh biểu đồ trong"))}
      onClose={onClose}
    >
      <LookFields look={look} names={standingOut(look.form, groups, rows)} limited={look.form === null || !isWhole(look.form)} onChange={setLook} />
      <p className="muted">{t("Muốn đổi số liệu thì chọn Tự sửa, hoặc nhờ AI.")}</p>
    </Frame>
  );
}

/** Makes a chart, a plan or a grid from a table. */
export function TableChart({ text, lines: [first, last], sheet, onSave, onClose }: Props) {
  const table = useMemo(() => tableIn(text, first, last)!, [text, first, last]);
  const columns = useMemo(() => columnsOf(table), [table]);
  const found = useMemo(() => ({ chart: chartOf(columns), plan: planOf(columns), sorting: sortingOf(columns) }), [columns]);
  const [kind, setKind] = useState<Kind>(found.plan ? "gantt" : found.sorting ? "grid" : (found.chart?.look.form ?? "cột"));
  const [choice, setChoice] = useState(found.chart?.choice ?? null);
  const [look, setLook] = useState(found.chart?.look ?? null);
  const [plan, setPlan] = useState(found.plan);
  const [sorting, setSorting] = useState(found.sorting);
  /** What the user has typed instead of the words that Fuku proposes. */
  const [typed, setTyped] = useState<string | null>(null);
  const [above, setAbove] = useState(false);

  const kinds: Kind[] = [...(plan ? (["gantt"] as const) : []), ...(sorting ? (["grid"] as const) : []), ...(choice ? FORMS : [])];
  let [drawn, called, series, shown]: [string, string, number, Kind] = ["", "", 1, kind];
  let bright: string[] = [];
  if (kind === "gantt" && plan) [drawn, called] = [planText(columns, plan), "Kế hoạch thực hiện"];
  else if (kind === "grid" && sorting) [drawn, called] = [gridText(columns, sorting), `Ma trận ${sorting.kind}`];
  else if (choice && look) {
    const { groups, rows } = laidOut(columns, choice);
    series = groups.length;
    const form = closest(kind as Form, series);
    shown = form;
    const names = rows.map(([name]) => name);
    bright = standingOut(form, series > 1 ? groups : [], names);
    drawn = chartText(columns, choice, { ...look, form, bright: bright.includes(look.bright) ? look.bright : "" });
    called = chartTitle(columns, choice);
  }
  const caption = typed ?? (sheet ? "" : titleFor(text, table, called));
  const saveIt = () => {
    const block = kind === "gantt" || kind === "grid" ? kind : "chart";
    const next = withPicture(text, table, { kind: block, text: drawn, caption, above });
    return onSave(next.text, next.line, t("Đã thêm biểu đồ vào"));
  };
  return (
    <Frame
      title={t("Vẽ biểu đồ từ bảng")}
      kinds={kinds}
      kind={shown}
      onKind={setKind}
      series={series}
      text={drawn}
      act={t("Thêm vào tài liệu")}
      onSave={saveIt}
      onClose={onClose}
    >
      {kind === "gantt" && plan ? (
        <PlanFields columns={columns} plan={plan} onChange={setPlan} />
      ) : kind === "grid" && sorting ? (
        <SortingFields columns={columns} sorting={sorting} onChange={setSorting} />
      ) : (
        choice &&
        look && (
          <>
            <Figures columns={columns} choice={choice} onChange={setChoice} onUnit={(unit) => setLook({ ...look, unit })} />
            <details>
              <summary>{t("Thêm tùy chọn")}</summary>
              <div>
                <LookFields look={look} names={bright} limited={!isWhole(shown)} onChange={setLook} />
                <Tick checked={choice.sorted} onChange={(sorted) => setChoice({ ...choice, sorted })}>
                  {t("Xếp từ lớn đến nhỏ")}
                </Tick>
                <Tick checked={choice.swapped} disabled={choice.figures.length < 2 && !choice.swapped} onChange={(swapped) => setChoice({ ...choice, swapped })}>
                  {t("Đổi hàng và cột")}
                </Tick>
              </div>
            </details>
          </>
        )
      )}
      <label className="field">
        <span>{t("Chú thích dưới hình")}</span>
        <textarea rows={1} value={caption} placeholder={t("Để trống thì không ghi")} onChange={(event) => setTyped(event.target.value.replace(/\n/g, " "))} />
      </label>
      <Pick
        label={t("Đặt ở")}
        value={above ? "above" : "below"}
        among={[
          ["below", t("Dưới bảng")],
          ["above", t("Trên bảng")],
        ]}
        onChange={(place) => setAbove(place === "above")}
      />
    </Frame>
  );
}

const namesOf = (columns: Column[]) => columns.map(({ name }, at): [number, string] => [at, name]);

/** Which columns and rows a chart shows. */
function Figures({ columns, choice, onChange, onUnit }: { columns: Column[]; choice: Choice; onChange: (choice: Choice) => void; onUnit: (unit: string) => void }) {
  const { names, figures, rows } = choice;
  const turn = (at: number, on: boolean) => {
    if (!on) return onChange({ ...choice, figures: figures.filter((one) => one !== at) });
    // One chart has one unit.
    const { unit } = columns[at]!;
    const alike = figures.filter((one) => columns[one]!.unit === unit);
    if (alike.length === 0) onUnit(unit);
    onChange({ ...choice, figures: [...alike, at].toSorted((one, other) => one - other) });
  };
  const all = columns[0]!.cells.map((_, row) => row).filter((row) => figures.some((at) => columns[at]!.figures![row] !== null));
  const units = new Set(columns.filter((column) => column.figures).map(({ unit }) => unit));
  return (
    <>
      <fieldset>
        <legend>{t("Cột số liệu")}</legend>
        <div>
          {columns.map((column, at) =>
            column.figures && at !== names ? (
              <Tick key={at} checked={figures.includes(at)} disabled={figures.length === 1 && figures[0] === at} onChange={(on) => turn(at, on)}>
                {column.name}
                {column.unit && !column.name.includes(column.unit) && <small className="muted"> ({column.unit})</small>}
              </Tick>
            ) : null,
          )}
          {units.size > 1 && <small className="muted">{t("Cột khác đơn vị thì vẽ thành biểu đồ khác.")}</small>}
        </div>
      </fieldset>
      <Pick
        label={t("Tên lấy từ cột")}
        value={names}
        among={namesOf(columns).filter(([at]) => !figures.includes(at))}
        onChange={(names) => onChange({ ...choice, names })}
      />
      <fieldset className="rows">
        <legend>{t("Dòng ({0}/{1})", rows.length, all.length)}</legend>
        <div>
          {all.map((row) => (
            <Tick
              key={row}
              checked={rows.includes(row)}
              disabled={rows.length === 1 && rows[0] === row}
              onChange={(on) => onChange({ ...choice, rows: all.filter((one) => (one === row ? on : rows.includes(one))) })}
            >
              {columns[names]!.cells[row] || columns.map(({ cells }) => cells[row]).find(Boolean) || t("(trống)")}
            </Tick>
          ))}
        </div>
      </fieldset>
    </>
  );
}

const NOTHING = -1;

/** Which columns of a table make a plan. */
function PlanFields({ columns, plan, onChange }: { columns: Column[]; plan: Plan; onChange: (plan: Plan) => void }) {
  const all = namesOf(columns);
  const some: [number, string][] = [[NOTHING, t("Không có")], ...all];
  const maybe = (label: string, key: "phase" | "to" | "done" | "who") => (
    <Pick label={label} value={plan[key] ?? NOTHING} among={some} onChange={(at) => onChange({ ...plan, [key]: at === NOTHING ? null : at })} />
  );
  return (
    <>
      <Pick label={t("Công việc")} value={plan.name} among={all} onChange={(name) => onChange({ ...plan, name })} />
      <Pick label={t("Bắt đầu")} value={plan.from} among={all} onChange={(from) => onChange({ ...plan, from })} />
      {maybe(t("Kết thúc"), "to")}
      {maybe(t("Giai đoạn"), "phase")}
      {maybe(t("Tiến độ"), "done")}
      {maybe(t("Người làm"), "who")}
      <Tick checked={plan.today} onChange={(today) => onChange({ ...plan, today })}>
        {t("Kẻ ngày hôm nay, tô việc đã trễ")}
      </Tick>
    </>
  );
}

/** Which columns of a table sort its things. */
function SortingFields({ columns, sorting, onChange }: { columns: Column[]; sorting: Sorting; onChange: (sorting: Sorting) => void }) {
  const { up, across } = sorting;
  return (
    <>
      <Pick
        label={t("Tên")}
        value={sorting.name}
        among={namesOf(columns).filter(([at]) => at !== up && at !== across)}
        onChange={(name) => onChange({ ...sorting, name })}
      />
      <p className="muted">{t("Trục dọc là {0}, trục ngang là {1}.", columns[up]!.name, columns[across]!.name)}</p>
    </>
  );
}
