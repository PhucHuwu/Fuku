// Makes pictures from the tables of a document without the AI: charts of figures, plans, and grids of levels.
import { fold, splitCitations } from "./logic";

/** A table of a document. Its lines count from 1. */
export type Table = { first: number; last: number; head: string[]; rows: string[][] };

/** A cell as people read it. */
function plain(cell: string): string {
  const text = splitCitations(cell).filter((part) => typeof part === "string");
  return text
    .join("")
    .replace(/<br\s*\/?>/gi, " ")
    .replace(/\*\*|__|~~|`/g, "")
    .replace(/(^|[\s(])([*_])(\S(?:.*?\S)?)\2(?=$|[\s.,;:)])/g, "$1$3")
    .replace(/\s+/g, " ")
    .trim();
}

function cellsOf(line: string): string[] {
  // A sign with a backslash belongs to the words.
  const parts = line.trim().replaceAll("\\|", "\0").replace(/^\|/, "").replace(/\|$/, "").split("|");
  return parts.map((part) => part.replaceAll("\0", "|").trim());
}

/** Whether a row of a table with several columns is the start of a group. */
const isGroup = (cells: string[]) => cells.filter(Boolean).length === 1 && /^#{1,6}\s+\S/.test(cells.find(Boolean)!);
/** Whether a first row only holds the name of the table, and the names of the columns come below it. */
const isAbove = (first: string[], second: string[] = []) =>
  first.length > 1 && first.findLastIndex(Boolean) === 0 && second.filter(Boolean).length > 1 && second.every((cell) => /^(?:\*\*.+\*\*)?$/.test(cell));

/** The table in some lines of a text. */
export function tableIn(text: string, first: number, last: number): Table | null {
  const lines = text.split("\n").slice(first - 1, last);
  if (!lines[1] || !/^[\s|:-]+$/.test(lines[1])) return null;
  const [top, , ...rest] = lines.map(cellsOf);
  const names = isAbove(top!, rest[0]) ? rest.shift()! : top!;
  const head = top!.map((_, at) => plain(names[at] ?? ""));
  const rows = rest.filter((row) => head.length < 2 || !isGroup(row));
  return { first, last, head, rows: rows.map((row) => head.map((_, at) => plain(row[at] ?? ""))) };
}

/** What stands behind the name of a column when it tells what is counted. Other words there belong to the name. */
const UNIT =
  /^(?:%|đồng|đ|₫|vn[dđ]|usd|\$|(?:nghìn|ngàn|triệu|tr|tỷ|tỉ)(?: (?:đồng|đ|vn[dđ]|usd))?|ms|s|giây|phút|giờ|ngày|tuần|tháng|năm|(?:ngày|giờ)[ -]công|công|man-?(?:day|hour|month)s?|md|mm|[kmgt]b|người|lượt|lần|điểm|trang|test cases?|tc|lỗi|bugs?|yêu cầu|use cases?|story points?|sp|points?)$/i;

export type Column = {
  name: string;
  unit: string;
  cells: string[];
  /** Null when some cells hold something else. An empty cell has none. */
  figures: (number | null)[] | null;
};

const NONE = /^(?:[-–—]|n\/a|chưa có|không có)?$/i;
const FIGURE = /^([+−–-]?) ?(\d[\d., ]*?) ?(%|[\p{L}₫$€][\p{L} ./₫$€]*)?$/u;

/** Whether a sign parts the thousands of these figures. In 12,5 and 0,125 it cannot. */
function parts(sign: string, all: string[]): boolean {
  const right = new RegExp(`^[1-9]\\d{0,2}(?:[${sign}]\\d{3})+(?!\\d)`);
  return all.every((digits) => !digits.includes(sign) || right.test(digits));
}

/** The figures in some cells, and what they all count. */
function figuresIn(cells: string[]): Pick<Column, "figures" | "unit"> {
  const none = { figures: null, unit: "" };
  // 118 (94%) is 118.
  const found = cells.map((cell) => (NONE.test(cell) ? null : FIGURE.exec(cell.replace(/ ?\([^()]*\)$/, ""))));
  if (found.some((one, at) => !one && !NONE.test(cells[at]!))) return none;
  const known = found.filter((one) => one !== null);
  const units = new Set(known.map((one) => (one[3] ?? "").trim().toLowerCase()).filter(Boolean));
  if (known.length === 0 || units.size > 1) return none;
  const digits = known.map((one) => one[2]!.replace(/[., ]+$/, ""));
  const thousands = [".", ",", " "].filter((sign) => parts(sign, digits));
  const read = (one: RegExpExecArray) => {
    const text = thousands.reduce((text, sign) => text.replaceAll(sign, ""), one[2]!.replace(/[., ]+$/, ""));
    const value = /^\d+(?:[.,]\d+)?$/.test(text) ? Number(text.replace(",", ".")) : NaN;
    return one[1] && one[1] !== "+" ? -value : value;
  };
  const figures = found.map((one) => one && read(one));
  if (figures.some((one) => Number.isNaN(one))) return none;
  return { figures, unit: known.find((one) => one[3])?.[3]!.trim() ?? "" };
}

export function columnsOf({ head, rows }: Table): Column[] {
  return head.map((title, at) => {
    const cells = rows.map((row) => row[at]!);
    const { figures, unit } = figuresIn(cells);
    const [, name, behind] = /^(.*\S) ?\(([^()]+)\)$/.exec(title) ?? [];
    if (name && UNIT.test(behind!.trim())) return { name, unit: behind!.trim(), cells, figures };
    return { name: title || `Cột ${at + 1}`, unit: unit || (title.includes("%") ? "%" : ""), cells, figures };
  });
}

/** Columns that put rows in order or name them, even when they hold figures. */
const NAMING = /^(?:stt|tt|no\.?|#|so thu tu|thu tu|ma\b.*|id\b.*|phien ban|version|nam|thang|quy|tuan|ngay|sprint|buoc|lan|trang|muc|dieu|chuong|port|do dai|length)$/;
const IDS = /^(?:stt|tt|no\.?|#|so thu tu|thu tu|ma\b.*|id\b.*)$/;
const TOTAL = /^(?:tong|tong cong.*|tong so.*|cong|total.*|grand total|trung binh.*|sum)$/;
/** Parts that make up a whole. */
const STATES =
  /^(?:so (?:luong )?)?(?:(?:pass|fail|block|skip)(?:ed|ped)?|not run|untested|dat|khong dat|chua chay|bi chan|open|closed|dang mo|da dong|moi|dang xu ly|da xu ly|xong|chua xong|critical|major|minor|trivial|high|medium|low|cao|trung binh|thap|nghiem trong|nhe)$/;

const counts = ({ figures }: Column) => figures !== null && figures.length > 2 && figures.every((one, at) => one === at + 1);
const isNaming = (column: Column) => !column.figures || NAMING.test(fold(column.name)) || counts(column);

/** Whether these are weeks, months or the like. Ids are counted too. */
function areTimes(names: string[]): boolean {
  const rest = (name: string) => fold(name).replace(/\d+/g, "");
  return names.length > 1 && names.every((name) => /\d/.test(name) && !/^\p{Lu}{2,}[-_.]?\d/u.test(name) && rest(name) === rest(names[0]!));
}

export const FORMS = ["cột", "cột chồng", "thanh", "thanh chồng", "đường", "tỷ lệ", "tròn"] as const;
export type Form = (typeof FORMS)[number];

/** What can be changed about any chart. */
export type Look = { form: Form | null; unit: string; bright: string; limit: string; goal: string };

/** What a chart is made from. Columns and rows are told by their place. */
export type Choice = { names: number; figures: number[]; rows: number[]; swapped: boolean; sorted: boolean };

const MOST_SERIES = 8;
const MOST_ROWS = 40;

/** The column that tells the rows apart in the words that say most. */
function namesIn(columns: Column[], among: number[], rows: number[]): number | undefined {
  const cells = (at: number) => rows.map((row) => columns[at]!.cells[row]!);
  const apart = among.filter((at) => new Set(cells(at)).size === rows.length && cells(at).every(Boolean));
  return apart.find((at) => !IDS.test(fold(columns[at]!.name)) && !counts(columns[at]!)) ?? apart[0] ?? among[0];
}

/** What a chart of this table would show, if it has figures. */
export function chartOf(columns: Column[]): { choice: Choice; look: Look } | null {
  const all = columns.map((_, at) => at);
  const figures = all.filter((at) => !isNaming(columns[at]!));
  if (figures.length === 0) return null;
  const naming = all.filter((at) => !figures.includes(at));
  const lines = columns[0]!.cells.map((_, row) => row);
  const isTotal = (row: number) => TOTAL.test(fold(naming.map((at) => columns[at]!.cells[row]!).find(Boolean) ?? "").replace(/[:.]$/, ""));
  const filled = lines.filter((row) => figures.some((at) => columns[at]!.figures![row] !== null));
  const rows = filled.filter((row) => !isTotal(row));
  const names = namesIn(columns, naming.length > 0 ? naming : figures.slice(0, 1), rows);
  const left = figures.filter((at) => at !== names);
  if (names === undefined || rows.length < 2 || left.length === 0) return null;

  // One chart has one unit.
  const units = new Map<string, number[]>();
  for (const at of left) units.set(columns[at]!.unit, [...(units.get(columns[at]!.unit) ?? []), at]);
  const [unit, alike] = [...units].reduce((most, one) => (one[1].length > most[1].length ? one : most));
  const value = (at: number, row: number) => columns[at]!.figures![row] ?? 0;
  const sum = (some: number[], row: number) => some.reduce((sum, at) => sum + value(at, row), 0);
  const isSum = (at: number) => {
    const rest = alike.filter((one) => one !== at);
    return rest.length > 1 && rows.every((row) => Math.abs(sum(rest, row) - value(at, row)) < 0.01);
  };
  const states = alike.filter((at) => STATES.test(fold(columns[at]!.name)));
  const whole = alike.find(isSum);
  const chosen = (states.length > 1 ? states : alike.filter((at) => at !== whole)).slice(0, MOST_SERIES);

  const called = rows.map((row) => columns[names]!.cells[row]!);
  const titles = chosen.map((at) => columns[at]!.name);
  const swapped = chosen.length > 2 && areTimes(titles) && !areTimes(called) && rows.length <= MOST_SERIES;
  const [shown, series] = swapped ? [titles, rows.length] : [called, chosen.length];
  const stacked = !swapped && series > 1 && (states.length > 1 || whole !== undefined);
  const short = shown.length <= 8 && shown.every((name) => name.length <= 14);
  const totals = filled.filter(isTotal);
  const share =
    chosen.length === 1 &&
    rows.length <= 6 &&
    rows.every((row) => value(chosen[0]!, row) >= 0) &&
    called.every((name) => STATES.test(fold(name))) &&
    (totals.length > 0 || rows.length > 2);
  const form: Form =
    areTimes(shown) && shown.length > 2 && !stacked
      ? "đường"
      : share
        ? "tỷ lệ"
        : stacked
          ? short || areTimes(shown)
            ? "cột chồng"
            : "thanh chồng"
          : short || areTimes(shown)
            ? "cột"
            : "thanh";
  return {
    choice: { names, figures: chosen, rows: rows.slice(0, MOST_ROWS), swapped, sorted: false },
    look: { form, unit, bright: "", limit: "", goal: "" },
  };
}

/** Without what means something in a chart. */
const named = (name: string) => name.replace(/ ?\| ?/g, "/").replace(/^[-*•] /, "") || "(trống)";

/** A figure as a chart takes it. With three places behind the comma it could be taken for thousands. */
export function written(value: number | null): string {
  if (value === null) return "-";
  const [whole, part = ""] = String(value).split(".");
  return part ? `${whole},${part.length === 3 ? `${part}0` : part}` : whole!;
}

/** The names of the rows and of the series, with the figures of each row. */
export function laidOut(columns: Column[], { names, figures, rows, swapped, sorted }: Choice): { groups: string[]; rows: [string, (number | null)[]][] } {
  let groups = figures.map((at) => named(columns[at]!.name));
  let lines = rows.map((row): [string, (number | null)[]] => [named(columns[names]!.cells[row]!), figures.map((at) => columns[at]!.figures![row]!)]);
  if (swapped) {
    [groups, lines] = [lines.map(([name]) => name), groups.map((name, at): [string, (number | null)[]] => [name, lines.map(([, values]) => values[at]!)])];
  }
  const sum = ([, values]: [string, (number | null)[]]) => values.reduce<number>((sum, value) => sum + (value ?? 0), 0);
  if (sorted) lines = lines.toSorted((one, other) => sum(other) - sum(one));
  return { groups, rows: lines };
}

export function chartText(columns: Column[], choice: Choice, look: Look): string {
  const { groups, rows } = laidOut(columns, choice);
  const lines = rows.map(([name, values]) => `${name}: ${values.map(written).join(" | ")}`);
  if (groups.length > 1) lines.unshift(`Nhóm: ${groups.join(" | ")}`);
  return withLook(lines.join("\n"), look);
}

const SETTINGS = ["kieu", "don vi", "noi bat", "moc"];

/** What a line of a chart is about, and what it says. */
function parted(line: string): [string, string] {
  const [key = "", ...rest] = line.replace(/^\s*[-*•] /, "").split(":");
  return [fold(key.trim()), rest.join(":").trim()];
}

/** How a chart looks, and the names of what it shows. */
export function lookOf(text: string): { look: Look; groups: string[]; rows: string[] } {
  const look: Look = { form: null, unit: "", bright: "", limit: "", goal: "" };
  const [groups, rows]: [string[], string[]] = [[], []];
  for (const line of text.split("\n").filter((line) => line.includes(":"))) {
    const [key, value] = parted(line);
    if (key === "kieu") look.form = FORMS.find((form) => fold(form) === fold(value).replace("ti le", "ty le")) ?? null;
    else if (key === "don vi") look.unit = value;
    else if (key === "noi bat") look.bright = value;
    else if (key === "nhom") groups.push(...value.split("|").map((name) => name.trim()));
    else if (key !== "moc") rows.push(line.slice(0, line.lastIndexOf(":")).trim());
    else if (!look.limit) [look.limit = "", look.goal = ""] = value.split("|").map((part) => part.trim());
  }
  return { look, groups, rows };
}

/** What can stand out in a chart: a whole group, or one row where there are no groups. A single line has nothing. */
export const standingOut = (form: Form | null, groups: string[], rows: string[]): string[] => (groups.length > 0 ? groups : form === "đường" ? [] : rows);

/** The same figures with another look. */
export function withLook(text: string, { form, unit, bright, limit, goal }: Look): string {
  const known = new Set<string>();
  const rest = text.split("\n").filter((line) => {
    const [key] = parted(line);
    // A second limit stays as it is.
    const old = SETTINGS.includes(key) && !known.has(key);
    if (old) known.add(key);
    return !old && line.trim();
  });
  return [
    ...(form ? [`Kiểu: ${form}`] : []),
    ...(unit.trim() ? [`Đơn vị: ${unit.trim()}`] : []),
    ...(bright ? [`Nổi bật: ${bright}`] : []),
    ...(limit.trim() ? [`Mốc: ${limit.trim()}${goal.trim() ? ` | ${goal.trim().replaceAll("|", "/")}` : ""}`] : []),
    ...rest,
  ].join("\n");
}

const COUNTED = "(?:ngày|tuần|tháng|quý|sprint)";
const DAY = String.raw`(?:\d{4}-\d{1,2}-\d{1,2}|\d{1,2}\/\d{1,2}(?:\/\d{4})?|\d{1,2}\.\d{1,2}\.\d{4}|(?:tháng )?\d{1,2}\/\d{4})`;
const TO = String.raw` ?(?:->|[-–—→]|đến|tới) ?`;
const TIME = new RegExp(String.raw`^(?:từ )?(?:${DAY}(?:${TO}${DAY})?|${COUNTED} ?\d{1,3}(?:${TO}(?:${COUNTED} ?)?\d{1,3})?)$`, "i");
/** A day without its year. */
const BARE = /^(?:từ )?\d{1,2}\/\d{1,2}(?!\/?\d)/i;

/** Which columns tell the work of a plan, its phase, when it begins and ends, how far it is, and who does it. */
export type Plan = { name: number; phase: number | null; from: number; to: number | null; done: number | null; who: number | null; today: boolean };

function isTimed({ cells }: Column): boolean {
  const times = cells.filter((cell) => !NONE.test(cell));
  return times.length > 1 && times.every((cell) => TIME.test(cell));
}

export function planOf(columns: Column[]): Plan | null {
  const all = columns.map((_, at) => at);
  const about = (at: number, words: RegExp) => words.test(fold(columns[at]!.name));
  const timed = all.filter((at) => isTimed(columns[at]!) && !IDS.test(fold(columns[at]!.name)));
  const from = timed.find((at) => about(at, /bat dau|start|^tu\b/)) ?? timed[0];
  if (from === undefined) return null;
  const later = timed.filter((at) => at !== from);
  const to = later.find((at) => about(at, /ket thuc|end|finish|^den\b|han|due/)) ?? later[0] ?? null;
  const others = all.filter((at) => !timed.includes(at));
  const done = others.find((at) => about(at, /tien do|hoan thanh|progress|done|%|trang thai|status/)) ?? null;
  const who = others.find((at) => !columns[at]!.figures && about(at, /nguoi|phu trach|owner|assignee|thuc hien|\bpic\b|vai tro/)) ?? null;
  const texts = others.filter((at) => at !== done && at !== who && !columns[at]!.figures && !IDS.test(fold(columns[at]!.name)));
  const work = texts.find((at) => about(at, /cong viec|task|hang muc|hoat dong|noi dung|viec|moc|milestone/));
  const phase = texts.find((at) => at !== work && about(at, /giai doan|phase|nhom/)) ?? null;
  const name = work ?? texts.find((at) => at !== phase) ?? phase;
  if (name === null || name === undefined) return null;
  return { name, phase: phase === name ? null : phase, from, to, done, who, today: false };
}

const dayOf = (date: Date) => `${[date.getDate(), date.getMonth() + 1].map((part) => String(part).padStart(2, "0")).join("/")}/${date.getFullYear()}`;

/** How far some work is, in percent, if that can be told. */
function shareOf(cell: string, percent: boolean): string {
  const share = /^(\d{1,3})(?:[.,]\d+)? ?%?$/.exec(cell);
  if (share && (percent || cell.includes("%")) && Number(share[1]) <= 100) return `${Number(share[1])}%`;
  if (/^(?:da )?(?:xong|hoan thanh|done|completed?|closed)$/.test(fold(cell))) return "100%";
  return /^(?:chua (?:lam|bat dau)|to ?do|not started|open|moi)$/.test(fold(cell)) ? "0%" : "";
}

export function planText(columns: Column[], plan: Plan, now = new Date()): string {
  const phases: { name: string; tasks: string[] }[] = [{ name: "", tasks: [] }];
  const cell = (at: number | null, row: number) => (at === null || NONE.test(columns[at]!.cells[row]!) ? "" : columns[at]!.cells[row]!);
  const times: string[] = [];
  columns[0]!.cells.forEach((_, row) => {
    const [name, phase, from, to] = [plan.name, plan.phase, plan.from, plan.to].map((at) => cell(at, row));
    const heading = phase || (!from && !to ? name! : "");
    if (heading && heading !== phases.at(-1)!.name) phases.push({ name: heading, tasks: [] });
    if (!name || (!from && !to)) return;
    const time = from && to && to !== from ? `${from} - ${to}` : from || to!;
    times.push(time);
    const share = plan.done === null ? "" : shareOf(cell(plan.done, row), columns[plan.done]!.unit === "%");
    const who = cell(plan.who, row).replace(/ ?[|:] ?/g, "/");
    phases.at(-1)!.tasks.push([`${name}: ${time}`, share, who].filter(Boolean).join(" | "));
  });
  return [
    ...(BARE.test(times[0] ?? "") ? [`Năm: ${now.getFullYear()}`] : []),
    ...(plan.today ? [`Ngày báo cáo: ${dayOf(now)}`] : []),
    // A name with a colon would be taken for a task.
    ...phases.filter(({ tasks }) => tasks.length > 0).flatMap(({ name, tasks }) => [...(name ? [name.includes(":") ? `${name}:` : name] : []), ...tasks]),
  ].join("\n");
}

/** Pairs of things that people sort by. */
const GRIDS = [
  { kind: "rủi ro", up: /kha nang|xac suat|likelihood|probability/, across: /anh huong|tac dong|impact|hau qua/ },
  { kind: "ưu tiên", up: /gia tri|value|loi ich/, across: /cong suc|no luc|effort/ },
  { kind: "stakeholder", up: /quyen luc|power|influence|anh huong/, across: /quan tam|interest/ },
];
const SCALES = [
  ["Rất thấp", "Thấp", "Trung bình", "Cao", "Rất cao"],
  ["Very low", "Low", "Medium", "High", "Very high"],
];

/** Which columns name the things of a grid, and which sort them. */
export type Sorting = { kind: string; id: number | null; name: number; up: number; across: number };

/** The levels that a column uses, from low to high, and that of each cell. Something may stand between low and high even
 * when no cell says so. */
function levelsIn({ cells }: Column, between: boolean): { levels: string[]; each: (string | null)[] } | null {
  const texts = cells.map((cell) => cell.replace(/ ?\([^()]*\)$/, ""));
  const known = texts.filter((text) => !NONE.test(text));
  if (known.length < 2) return null;
  for (const scale of SCALES) {
    const at = (text: string) => scale.findIndex((level) => fold(level) === fold(text));
    const used = known.map(at);
    if (used.includes(-1)) continue;
    const [low, high] = [Math.min(1, ...used), Math.max(3, ...used)];
    const levels = scale.slice(low, high + 1).filter((level) => level !== scale[2] || between || used.includes(2) || high - low > 2);
    return { levels, each: texts.map((text) => scale[at(text)] ?? null) };
  }
  const numbers = known.map((text) => /^([1-5])(?: ?[.):–-]? ?(\D.*))?$/.exec(text));
  if (numbers.some((found) => !found)) return null;
  const words = new Map(numbers.map((found) => [found![1]!, found![2] ? `${found![1]}. ${found![2]}` : found![1]!]));
  const levels = ["1", "2", "3", "4", "5"].slice(0, Math.max(...numbers.map((found) => Number(found![1]))) > 3 ? 5 : 3).map((number) => words.get(number) ?? number);
  return { levels, each: texts.map((text) => (/^[1-5]/.test(text) ? levels[Number(text[0]) - 1]! : null)) };
}

export function sortingOf(columns: Column[]): Sorting | null {
  const all = columns.map((_, at) => at);
  const leveled = all.filter((at) => levelsIn(columns[at]!, false) !== null);
  for (const { kind, up, across } of GRIDS) {
    const find = (words: RegExp) => leveled.find((at) => words.test(fold(columns[at]!.name)));
    const [one, other] = [find(up), find(across)];
    if (one === undefined || other === undefined || one === other) continue;
    const texts = all.filter((at) => !leveled.includes(at) && !columns[at]!.figures);
    const id = texts.find((at) => IDS.test(fold(columns[at]!.name)) && columns[at]!.cells.some(Boolean)) ?? null;
    const name = texts.find((at) => at !== id) ?? id;
    if (name !== null) return { kind, id: id === name ? null : id, name, up: one, across: other };
  }
  return null;
}

export function gridText(columns: Column[], { kind, id, name, up, across }: Sorting): string {
  const risk = kind === "rủi ro";
  const [one, other] = [levelsIn(columns[up]!, risk)!, levelsIn(columns[across]!, risk)!];
  const axis = (at: number, { levels }: { levels: string[] }) => `${columns[at]!.name.replace(/[|=]/g, " ")} = ${levels.join(" | ")}`;
  const rows = columns[name]!.cells.flatMap((cell, row) => {
    if (!cell || !one.each[row] || !other.each[row]) return [];
    const called = [id === null ? "" : columns[id]!.cells[row]!, cell].filter(Boolean).join(" ");
    return [`${named(called)}: ${one.each[row]} | ${other.each[row]}`];
  });
  return [`Kiểu: ${kind}`, `Dọc: ${axis(up, one)}`, `Ngang: ${axis(across, other)}`, ...rows].join("\n");
}

/** Whether a table holds something that Fuku can draw. */
export function isDrawable(table: Table | null): boolean {
  if (!table || table.rows.length < 2) return false;
  const columns = columnsOf(table);
  return chartOf(columns) !== null || planOf(columns) !== null || sortingOf(columns) !== null;
}

/** The words of a table's caption, and the line with it. It stands right above or right below. */
function captionOf(lines: string[], { first, last }: Table): { title: string; line: number } | null {
  const near = [first - 2, last].flatMap((line) => (lines[line]?.trim() ? [line] : [line + (line < first ? -1 : 1)]));
  for (const line of near) {
    const found = /^[*_]{0,2}Bảng(?: [\d.]*\d)?[.:]? *(.*?)[*_]{0,2}$/i.exec(lines[line]?.trim() ?? "");
    if (found && !lines[line]!.includes("|")) return { title: plain(found[1]!).replace(/\.$/, ""), line };
  }
  return null;
}

const small = (text: string) => (/^\p{Lu}{2}/u.test(text) ? text : text.charAt(0).toLowerCase() + text.slice(1));

/** What to call the picture of a table: like the table, or else by what it shows. */
export function titleFor(text: string, table: Table, shown: string): string {
  return captionOf(text.split("\n"), table)?.title || shown;
}

export function chartTitle(columns: Column[], { names, figures }: Choice): string {
  const all = figures.map((at) => columns[at]!.name);
  const told = all.map((name, index) => (index > 0 ? small(name) : name)).join(", ");
  return `${told} theo ${small(columns[names]!.name)}`;
}

/** Text in which figures are not told one by one, such as "Hình 3 và 4". */
const TOGETHER = /hình (\d+) ?(?:,|và|-|–|đến) ?\d/gi;

/** The number of a figure that comes before a line, and the lines in which all later ones have moved on. Null when the
 * figures of the text are not numbered one after the other. */
function numbered(lines: string[], at: number): { number: number; lines: string[] } | null {
  let fenced = false;
  const texts = lines.map((line) => {
    const fence = /^\s*```/.test(line);
    if (fence) fenced = !fenced;
    return !fence && !fenced;
  });
  const captions = lines.flatMap((line, index) => {
    const found = texts[index] && /^\s*[*_]{1,2}Hình (\d+)([.\d]*)/i.exec(line);
    return found ? [{ index, number: /\d/.test(found[2]!) ? 0 : Number(found[1]) }] : [];
  });
  if (captions.some(({ number }, index) => number !== index + 1)) return null;
  const number = captions.filter(({ index }) => index < at).length + 1;
  if (number > captions.length) return { number, lines };
  const together = lines.some((line, index) => texts[index] && [...line.matchAll(TOGETHER)].length > 0);
  if (together) return null;
  // Names of files stay as they are.
  const moved = (line: string) =>
    line.replace(/\[\[[^\]]*\]\]|\]\([^)]*\)|`[^`]*`|(hình )(\d+)(?![\d.]*\d)/gi, (all, word?: string, count?: string) =>
      word && Number(count) >= number ? `${word}${Number(count) + 1}` : all,
    );
  return { number, lines: lines.map((line, index) => (texts[index] ? moved(line) : line)) };
}

export type Picture = { kind: string; text: string; caption: string; above: boolean };

/** Puts a picture below or above a table. Returns the text, and the line in which the picture begins. */
export function withPicture(text: string, table: Table, { kind, text: drawn, caption, above }: Picture): { text: string; line: number } {
  let lines = text.split("\n");
  const own = captionOf(lines, table)?.line ?? table.first - 1;
  const at = above ? Math.min(own, table.first - 1) : Math.max(own + 1, table.last);
  const counted = caption.trim() ? numbered(lines, at) : null;
  if (counted) lines = counted.lines;
  const called = caption.trim().replace(/[*_]/g, "");
  const picture = [`\`\`\`${kind}`, ...drawn.split("\n"), "```", ...(called ? ["", `*${counted ? `Hình ${counted.number}. ` : ""}${called}*`] : [])];
  // Tables may stand in a list.
  const indent = /^\s*/.exec(lines[table.first - 1]!)![0];
  const gap = (line: string | undefined) => (line?.trim() ? [""] : []);
  const [before, after] = [lines.slice(0, at), lines.slice(at)];
  const start = [...before, ...gap(before.at(-1))];
  return { text: [...start, ...picture.map((line) => line && indent + line), ...gap(after[0]), ...after].join("\n"), line: start.length + 1 };
}

/** Writes something else into a block of the text. Its first and last line are the signs around it. */
export function withBlock(text: string, first: number, last: number, drawn: string): string {
  const lines = text.split("\n");
  const indent = /^\s*/.exec(lines[first - 1]!)![0];
  return [...lines.slice(0, first), ...drawn.split("\n").map((line) => indent + line), ...lines.slice(last - 1)].join("\n");
}
