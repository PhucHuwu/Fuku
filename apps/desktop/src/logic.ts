import { EN } from "./en";
import { LOCALE, t } from "./i18n";
import { isHeld, keyed } from "./system";
import type {
  AboutApp,
  Comment,
  Connection,
  Context,
  ConversationView,
  Effort,
  Entry,
  Event,
  Extension,
  Limits,
  Model,
  Outdated,
  Part,
  Point,
  Progress,
  Question,
  Reading,
  Service,
  Skill,
  Spent,
  Stage,
  Standing,
  Taken,
  ToolEntry,
  Usage,
} from "./api";
import { withSteps, type Node } from "./grid";

export function addEvent(entries: Entry[], event: Event): Entry[] {
  if (event.kind === "entry") {
    // The steps of an answer are brought up to date where they are.
    const { entry } = event;
    // There is one card for each document that waits, and one for each call.
    if (entry.kind === "proposal") {
      return [...entries.filter((one) => !(one.kind === "proposal" && one.state === "waiting" && one.document === entry.document)), entry];
    }
    if (entry.kind === "approval") {
      const answer = entries.slice(entries.findLastIndex(({ kind }) => kind === "user") + 1);
      return answer.some((one) => JSON.stringify(one) === JSON.stringify(entry)) ? entries : [...entries, entry];
    }
    const plan = event.entry.kind === "plan" ? entries.findLastIndex((entry) => entry.kind === "plan" || entry.kind === "user") : -1;
    return entries[plan]?.kind === "plan" ? entries.with(plan, event.entry) : [...entries, event.entry];
  }
  if (event.kind !== "text") return entries;
  const last = entries.at(-1);
  if (last?.kind === "agent") return [...entries.slice(0, -1), { ...last, text: last.text + event.text }];
  return [...entries, { kind: "agent", text: event.text }];
}

/** Events that the loaded conversation already contains are left out. */
export function follow(view: ConversationView, progress: Progress): ConversationView {
  const { conversation, number, event } = progress;
  if (conversation !== view.conversation.id || number <= view.number) return view;
  if (!event) return { ...view, number, running: false, compacting: false };
  const entries = addEvent(view.conversation.entries, event);
  const summed = event.kind === "entry" && event.entry.kind === "summary";
  const context = event.kind === "context" ? event.context : summed ? null : view.conversation.context;
  const compacting = event.kind === "compacting" || (Boolean(view.compacting) && !summed);
  return { conversation: { ...view.conversation, entries, context }, number, running: true, compacting };
}

/** A number of tokens in a few letters. */
export function tokens(count: number): string {
  const short = (value: number) => value.toLocaleString(LOCALE, { maximumFractionDigits: value < 10 ? 1 : 0 });
  if (count >= 999_500_000) return `${short(count / 1e9)}B`;
  if (count >= 999_500) return `${short(count / 1e6)}M`;
  return count >= 1000 ? `${short(count / 1000)}K` : String(Math.round(count));
}

/** How full the model's memory is, from 0 to 1. */
export const fullness = ({ used, size }: Context) => (size ? Math.min(1, used / size) : null);

export const UNKNOWN: Limits = { context: null, output: null, efforts: null };

const EFFORTS: Effort[] = ["low", "medium", "high", "xhigh", "max"];

/** How hard the model of a connection can be told to think. */
export function effortsOf(connection: Connection): Effort[] {
  return connection.kind === "claude" ? EFFORTS : (connection.limits.efforts ?? EFFORTS.slice(0, 3));
}

/** What a wish comes down to when the model does not offer every level. */
export function effortWithin(wish: Effort | null, offered: Effort[]): Effort | null {
  return wish && (offered.findLast((one) => EFFORTS.indexOf(one) <= EFFORTS.indexOf(wish)) ?? null);
}

export function withModel(connection: Connection, model: Model | null): Connection {
  if (connection.kind === "claude") return { ...connection, model: model?.id ?? null };
  const { context, output, efforts } = model ?? UNKNOWN;
  const limits = { context, output, efforts };
  return connection.kind === "server" ? { ...connection, model: model?.id ?? "", limits } : { ...connection, model: model?.id ?? null, limits };
}

/** Programs that run models on the user's computer, by their port. */
const LOCAL: Record<string, string> = { "11434": "Ollama", "1234": "LM Studio" };

/** Services that give away a key and some use of it, and what users should know about that. */
export const GIFTS = ["Google Gemini", "OpenRouter"] as const;
export type Gift = (typeof GIFTS)[number];

/** The model that a free key works with. OpenRouter names those that cost nothing, and asks for money for all others. */
export function givenModel(gift: Gift, models: Model[]): Model | undefined {
  if (gift !== "OpenRouter") return models.find((one) => one.suggested);
  const given = models.filter(({ id }) => id.endsWith(":free"));
  return given.find(({ context }) => (context ?? 0) >= 100_000) ?? given[0];
}

/** Whose AI it is, unless it is a server that Fuku does not know. */
function knownName(connection: Connection, services: Service[]): string | undefined {
  if (connection.kind === "claude") return "Claude";
  if (connection.kind === "chatgpt") return "ChatGPT";
  const url = URL.parse(connection.url);
  const own = url && ["localhost", "127.0.0.1"].includes(url.hostname) ? LOCAL[url.port] : undefined;
  return services.find((service) => service.url === connection.url)?.name ?? own;
}

/** Whose AI it is. */
export function accountName(connection: Connection, services: Service[]): string {
  const name = knownName(connection, services);
  if (name || connection.kind !== "server") return name ?? "";
  return URL.parse(connection.url)?.host ?? connection.url;
}

/** The part of a model's name that tells it from others. */
export function modelName(connection: Connection): string | null {
  const { kind, model } = connection;
  if (!model) return null;
  return kind === "claude" ? model[0]!.toUpperCase() + model.slice(1) : model.split("/").at(-1)!;
}

export const isSameAccount = (one: Connection, other: Connection) => one.kind === other.kind && (one.kind !== "server" || one.url === (other as typeof one).url);

/** The service that a key belongs to, as far as its look tells. */
export const serviceOf = (key: string, services: Service[]) => services.find((service) => service.key && new RegExp(service.key).test(key.trim()));

/** `at` is the place of its last entry, and `spent` what the whole answer has taken. */
export type Block = (Exclude<Entry, ToolEntry | { kind: "usage" }> | { kind: "tools"; tools: ToolEntry[] }) & { at: number; spent?: Spent };

export const add = (one: Spent, other: Spent): Spent => ({
  model: other.model || one.model,
  input: one.input + other.input,
  cached: one.cached + other.cached,
  output: one.output + other.output,
  calls: one.calls + other.calls,
  seconds: one.seconds + other.seconds,
});
const NONE: Spent = { model: "", input: 0, cached: 0, output: 0, calls: 0, seconds: 0 };

export const total = (all: Spent[]) => all.reduce(add, NONE);

/** What all answers of a conversation have taken. */
export const spentIn = (entries: Entry[]) => total(entries.filter((entry) => entry.kind === "usage"));

/** Puts what the agent did in a row together. */
export function blocks(entries: Entry[]): Block[] {
  const found: Block[] = [];
  for (const [at, entry] of entries.entries()) {
    const last = found.at(-1);
    if (entry.kind === "usage") {
      if (last && last.kind !== "user") last.spent = last.spent ? add(last.spent, entry) : entry;
    } else if (entry.kind !== "tool") found.push({ ...entry, at });
    else if (last?.kind === "tools") {
      last.tools.push(entry);
      last.at = at;
    } else found.push({ kind: "tools", tools: [entry], at });
  }
  return found;
}

/** What the user has chosen, as a message. Questions without an answer are left to the agent. */
export function answerText(questions: Question[], answers: string[][]): string {
  const said = answers.map((answer) => answer.map((one) => one.trim()).filter(Boolean));
  if (questions.length === 1) return said[0]!.join(", ");
  return questions.map(({ question }, index) => `${question}\n→ ${said[index]!.join(", ") || t("Bạn tự chọn")}`).join("\n");
}

/** A number as people write it. */
export const amount = (number: number) => number.toLocaleString(LOCALE);

export const oneLine = (text: string) => text.replace(/\s+/g, " ").trim();

/** How the comments of the agent are signed. */
const AI = "AI";

/** Asks the agent to work through the comments on a document. */
export function commentsText(name: string, comments: Comment[]): string {
  const one = ({ quote, text, by }: Comment, index: number) => {
    const from = by && by !== AI ? t(" ({0} nhận xét)", by) : "";
    return `${index + 1}. ${quote ? t("Đoạn “{0}”", oneLine(quote)) : t("Cả tài liệu")}${from}: ${text.trim()}`;
  };
  return t("Sửa {0} theo các nhận xét sau:\n{1}", name, comments.map(one).join("\n"));
}

/** How many comments wait beside a document, and whose they are. */
export function commentCount(comments: Comment[]): string {
  const own = comments.filter(({ by }) => !by).length;
  if (own === comments.length) return t("{0} nhận xét chưa gửi", own);
  const others = [...new Set(comments.flatMap(({ by }) => by ?? []))];
  const from = others.length > 2 ? t("người khác") : others.join(t(" và "));
  return t("{0} nhận xét của {1}{2}", comments.length - own, from, own > 0 ? t(", {0} của bạn", own) : "");
}

/** Asks the agent for comments, seen with the eyes of those who will read the document. */
export function reviewText(name: string, readers: string[], more: string): string {
  const eyes = readers.length > 0 ? t(" theo góc nhìn: {0}", readers.join(", ")) : "";
  return [`Review ${name}${eyes}.`, more.trim()].filter(Boolean).join("\n");
}

const ENGLISH = /^(is|are|does|do|did|can|could|should|must|will|would|may|has|have)\b[^?]*\?$/i;
export const AGREED = t("Đồng ý");

/** What the user can answer with a click, and which of it the agent proposes. */
export function choicesOf({ text, options, proposal }: Point): { choices: string[]; proposed: string | null } {
  if (options.length > 0) {
    const letter = proposal?.match(/^([A-H])(?!\p{L})/u)?.[1];
    return { choices: options, proposed: options.find((option) => letter && option.startsWith(letter)) ?? null };
  }
  const questions = text.match(/[^.?!]*\?/g) ?? [];
  // One answer cannot be for two questions.
  const [asked = "", ...others] = questions.map((one) => one.normalize().trim());
  const closed = others.length > 0 ? null : (/\s(đúng |phải )?không\?$/.exec(asked) ?? ENGLISH.exec(asked));
  // The answer is in the language of the question, as it goes into the document.
  const [yes, no] = !closed ? [] : ENGLISH.test(asked) ? ["Yes", "No"] : closed[1] ? ["Đúng", "Không đúng"] : ["Có", "Không"];
  if (proposal) {
    const other = /^(không|chưa|no|not)(?!\p{L})/iu.test(proposal.normalize()) ? yes : no;
    return { choices: other ? [proposal, other] : [proposal], proposed: proposal };
  }
  if (questions.length === 0) return { choices: [AGREED], proposed: null };
  return { choices: yes && no ? [yes, no] : [], proposed: null };
}

const STAGES: Record<Stage, string> = { review: t("Chờ duyệt"), approved: t("Đã duyệt") };

/** What the standing of a document means for its newest version. */
export const stageName = ({ stage, version }: Standing, latest: number) => (stage === "approved" && version !== latest ? t("Đã sửa sau khi duyệt") : STAGES[stage]);

/** Tells which answers about a project still count. They can come in another order than they were asked for, or when
 * the user has gone to another project. */
export function answersInOrder() {
  let [open, asked, shown] = ["", 0, 0];
  return {
    /** The project that the user is in. */
    open: () => open,
    /** The number of the next question. */
    ask: () => ++asked,
    /** Whether an answer is to be shown. With `enter` the user goes to the project of the answer. */
    take: (project: string, number: number, enter = false): boolean => {
      if (project === open ? number < shown : !enter) return false;
      [open, shown] = [project, number];
      return true;
    },
  };
}

/** What was decided about something open, and by whom when that was not the user. */
export type Decided = { point: Point; documents: string[]; answer: string; by?: string };

/** Tells the agent what was decided, so that it changes the documents. */
export function decidedText(decided: Decided[]): string {
  // The chapter of open points is known, but not where the others stand.
  const where = ({ place, remark }: Point) => (remark || place.includes(" · ") ? `${place}: ` : "");
  let count = 0;
  const line = ({ point, answer, by }: Decided) => `${++count}. ${where(point)}“${oneLine(point.text)}” → ${oneLine(answer)}${by ? t(" ({0} trả lời)", by) : ""}`;
  const groups = Map.groupBy(decided, ({ documents }) => documents.join(", "));
  const lists = [...groups].map(([names, group]) => [...(groups.size > 1 ? [`${names}:`] : []), ...group.map(line)].join("\n"));
  const names = [...new Set(decided.flatMap(({ documents }) => documents))];
  const [all, them] = names.length > 1 ? [t("{0} tài liệu", names.length), t("các tài liệu")] : [names[0] ?? "", t("tài liệu")];
  return t(
    "Tôi trả lời các điểm cần xác nhận trong {0}:\n{1}\nHãy cập nhật {2} theo các câu trả lời này. Chỗ đã chốt thì bỏ ghi chú “(Giả định, cần xác nhận)” và bỏ khỏi danh sách điểm cần xác nhận. Bảng có cột Trả lời thì điền vào đó.",
    all,
    lists.join("\n"),
    them,
  );
}

/** The places of all letters and digits. */
const lettersIn = (text: string) => Array.from({ length: text.length }, (_, at) => at).filter((at) => /[\p{L}\p{N}]/u.test(text[at]!));

/** Where words of the preview stand in the text of a document, which has signs in between. When they stand there more
 * than once, the place counts that is about as far down, with 0 for the start and 1 for the end. */
export function placeIn(source: string, words: string, share: number): number | null {
  const plain = (text: string, places: number[]) => places.map((at) => text[at]).join("");
  const places = lettersIn(source);
  const [text, all] = [plain(source, places), plain(words, lettersIn(words))];
  // LaTeX has more than signs in between, so fewer letters have to do.
  for (const length of [60, 25, 12]) {
    const wanted = all.slice(0, length);
    const found: number[] = [];
    for (let at = wanted ? text.indexOf(wanted) : -1; at >= 0; at = text.indexOf(wanted, at + 1)) found.push(at);
    const far = (at: number) => Math.abs(at / text.length - share);
    if (found.length > 0) return places[found.reduce((best, at) => (far(at) < far(best) ? at : best))]!;
  }
  return null;
}

/** Asks the agent to look at the sources of a document again. */
export function outdatedText(name: string, outdated: Outdated[]): string {
  const files = [...new Set(outdated.map((one) => fileName(one.path)))];
  return t(
    "Nguồn của {0} đã đổi từ khi viết: {1}. Hãy đọc lại các nguồn đó và cập nhật những chỗ không còn đúng trong tài liệu, rồi cho tôi biết đã đổi gì.",
    name,
    files.join(", "),
  );
}

/** Says in one line what the agent did, such as "Đọc 3 file, viết SRS.docx". */
export function summary(tools: ToolEntry[]): string {
  const done = tools.filter((tool) => tool.ok);
  if (done.length === 0) return t("Có việc chưa làm được");
  const named = (...actions: string[]) => [...new Set(done.filter((tool) => actions.includes(tool.action)).map((tool) => fileName(tool.target)))];
  const some = (verb: string, names: string[]) => names.length > 0 && `${verb} ${names.length > 1 ? t("{0} file", names.length) : names[0]}`;
  /** The names of the services that were used. */
  const places = (action: string) => [...new Set(done.filter((tool) => tool.action === action).map((tool) => tool.target.split(": ")[0]))].join(", ");
  const has = (...actions: string[]) => done.some((tool) => actions.includes(tool.action));
  const parts = [
    has("skill") && t("dùng skill {0}", named("skill").join(", ")),
    some(t("đọc"), named("read", "reread", "api")),
    !has("read", "reread", "api") && has("search", "list") && t("xem qua dự án"),
    some(t("đề xuất cho"), named("propose")),
    has("follow") && t("lấy cách trình bày của file mẫu"),
    some(t("viết"), named("write")),
    some(t("sửa"), named("edit")),
    some(t("ghi nhận xét vào"), named("comment")),
    has("service") && t("tra cứu {0}", places("service")),
    has("change") && t("ghi ra {0}", places("change")),
    has("boundary", "combine") && t("tính dữ liệu test"),
    has("screen") && t("lập test cho màn hình"),
    has("apitests") && t("lập test cho API"),
    some(t("đọc góp ý trong"), named("feedback")),
    has("questions") && t("xem các câu hỏi của dự án"),
    has("runs") && t("xem kết quả test run"),
    has("conflict") && t("ghi các chỗ mâu thuẫn"),
    has("conflicts") && !has("conflict") && t("xem các chỗ mâu thuẫn"),
    has("check", "ready", "trace", "confirm", "fits") && t("kiểm tra lại"),
    has("terms") && t("lưu thuật ngữ"),
    has("changes") && t("xem thay đổi từ baseline"),
    has("impact") && t("xem ảnh hưởng của thay đổi"),
    has("retest") && t("tìm test cần chạy lại"),
    has("newrun") && t("lập test run"),
    has("learn") && t("lưu skill {0}", named("learn").join(", ")),
  ].filter((part) => part !== false);
  const text = parts.join(", ") || t("làm xong");
  return text[0]!.toUpperCase() + text.slice(1);
}

/** Everything in a call of the agent, with the way to each value. */
export function detailsOf(input: unknown, name = ""): [string, string][] {
  if (input === null || input === undefined || input === "") return [];
  if (typeof input !== "object") return [[name, String(input)]];
  const plain = Array.isArray(input) && input.every((one) => typeof one !== "object");
  if (plain) return input.length > 0 ? [[name, input.join(", ")]] : [];
  const under = (key: string) => (Array.isArray(input) ? `${name} ${Number(key) + 1}`.trim() : name ? `${name} · ${key}` : key);
  return Object.entries(input).flatMap(([key, value]) => detailsOf(value, under(key)));
}

/** The documents that the agent wrote or changed. */
export function written(tools: ToolEntry[]): string[] {
  return [...new Set(tools.filter(({ action, ok }) => ok && (action === "write" || action === "edit")).map((tool) => tool.target))];
}

export type Citation = { path: string; first: number; last: number };

export const CITATION = /\[\[([^[\]\n]+?):(\d+)(?:\s*[-–]\s*(\d+))?\]\]/g;

/** What is drawn on its own, with the lines of the text that it comes from. */
const LINED = new Set(["paragraph", "heading", "listItem", "tableRow", "code"]);

/** Splits text at its citations. */
export function splitCitations(text: string): (string | Citation)[] {
  const parts: (string | Citation)[] = [];
  let end = 0;
  for (const match of text.matchAll(CITATION)) {
    if (match.index > end) parts.push(text.slice(end, match.index));
    const first = Number(match[2]);
    parts.push({ path: match[1]!.trim(), first, last: Number(match[3] ?? first) });
    end = match.index + match[0].length;
  }
  if (end < text.length) parts.push(text.slice(end));
  return parts;
}

/** What a citation stands for in a file that is shown as it looks. */
export type Cited = {
  /** Of paragraphs and rows in a Word file. */
  names: ReadonlySet<string>;
  sheet: string | null;
  rows: [first: number, last: number] | null;
  /** Of a PDF, or the slide. */
  page: number | null;
  texts: string[];
  /** Of a file that is nothing but text. */
  lines: [first: number, last: number] | null;
};
const NOTHING: Cited = { names: new Set(), sheet: null, rows: null, page: null, texts: [], lines: null };

export function citedIn(reading: Reading | null, first: number | undefined, last = first): Cited {
  if (!reading || first === undefined || last === undefined) return NOTHING;
  const passages = reading.passages.slice(first - 1, last);
  const place = passages[0]?.place ?? null;
  const own = passages.filter((passage) => passage.place === place);
  const rows = reading.lines ? [first, last] : own.flatMap(({ row }) => row ?? []);
  const lines: Cited["lines"] = reading.lines ? [first, last] : null;
  return {
    names: new Set(passages.flatMap(({ at }) => at ?? [])),
    // The core says about hidden sheets that they are.
    sheet: place?.replace(/ \(ẩn\)$/, "") ?? null,
    rows: rows.length > 0 ? [Math.min(...rows), Math.max(...rows)] : null,
    page: Number(/^(?:trang|slide) (\d+)$/.exec(place ?? "")?.[1] ?? 0) || null,
    texts: own.map(({ text }) => text),
    lines,
  };
}

/** Which page the user looks at, from 1: the first one of those that show the most. The last one where nothing comes after it. */
export function pageInSight(pages: { top: number; bottom: number }[], from: number, to: number, end: number): number {
  if (from > 0 && to >= end - 1) return Math.max(1, pages.length);
  const shown = pages.map(({ top, bottom }) => Math.min(bottom, to) - Math.max(top, from));
  // Heights are not whole numbers.
  return (
    Math.max(
      0,
      shown.findIndex((height) => height > Math.max(...shown) - 1),
    ) + 1
  );
}

export const isPicture = (path: string) => /\.(png|jpe?g|gif|webp|bmp)$/i.test(path);

/** File names may have spaces and brackets, which Markdown only allows between < and >. */
export const withPictures = (text: string) => text.replace(/!\[([^\]\n]*)\]\(([^<>\n]+?\.(?:png|jpe?g|gif|webp|bmp))\)/gi, "![$1](<$2>)");

const CITE = "#cite:";

export function citationOf(link: string | undefined): Citation | null {
  return link?.startsWith(CITE) ? (JSON.parse(decodeURIComponent(link.slice(CITE.length))) as Citation) : null;
}

/** For react-markdown: citations become links, and <br> a line break. All other HTML stays out. Every line of the text can
 * be found again by the attribute `data-lines`. */
export function documentMarks() {
  const walk = (node: Node) => {
    const { type, position } = node;
    if (position && LINED.has(type)) node.data = { ...node.data, hProperties: { dataLines: `${position.start.line}-${position.end.line}` } };
    const children = node.children?.flatMap((child): Node[] => {
      walk(child);
      if (child.type === "html" && /^<br\s*\/?>$/i.test(child.value ?? "")) return [{ type: "break" }];
      if (child.type !== "text") return [child];
      return splitCitations(child.value ?? "").map((part) =>
        typeof part === "string"
          ? { type: "text", value: part }
          : { type: "link", url: CITE + encodeURIComponent(JSON.stringify(part)), children: [{ type: "text", value: fileName(part.path) }] },
      );
    });
    node.children = children && withSteps(children);
  };
  return walk;
}

/** `start` is the line of the document below which its text begins, from 1. */
export type Sheet = { name: string; text: string; start: number };

/** Every heading of an Excel document starts a sheet. */
export function sheets(text: string): Sheet[] {
  const found: Sheet[] = [];
  for (const [at, line] of text.split("\n").entries()) {
    const heading = /^#{1,6}\s+(.*)$/.exec(line);
    if (heading) found.push({ name: heading[1]!.trim(), text: "", start: at + 1 });
    else if (found.length > 0) found.at(-1)!.text += `${line}\n`;
    else if (line.trim()) found.push({ name: "Sheet1", text: `${line}\n`, start: at });
  }
  return found.filter((sheet) => sheet.text.trim());
}

export function fileName(path: string): string {
  return path.split(/[\\/]/).filter(Boolean).at(-1) ?? path;
}

/** The name without its end, and the end with the dot. */
export function splitName(name: string): [string, string] {
  const dot = name.lastIndexOf(".");
  return [name.slice(0, dot), name.slice(dot)];
}

/** The source behind a link of a PDF. Such links go to a place called `cite-<number of the file>-<first>-<last>`. */
export function citedPlace(target: unknown, sources: string[]): Citation | null {
  const found = typeof target === "string" ? /^cite-(\d+)-(\d+)-(\d+)$/.exec(target) : null;
  const path = found && sources[Number(found[1]) - 1];
  return path ? { path, first: Number(found[2]), last: Number(found[3]) } : null;
}

export function ago(seconds: number, now = Date.now()): string {
  const days = Math.floor((new Date(now).setHours(0, 0, 0, 0) - new Date(seconds * 1000).setHours(0, 0, 0, 0)) / 86_400_000 + 0.5);
  if (days <= 0) return t("Hôm nay");
  if (days === 1) return t("Hôm qua");
  return days < 7 ? t("7 ngày qua") : t("Trước đó");
}

const pad = (number: number) => String(number).padStart(2, "0");

export const clock = (seconds: number) => {
  const time = new Date(seconds * 1000);
  return `${pad(time.getHours())}:${pad(time.getMinutes())}`;
};

export const day = (seconds: number) => {
  const time = new Date(seconds * 1000);
  return `${pad(time.getDate())}/${pad(time.getMonth() + 1)}/${time.getFullYear()}`;
};

export const LIMITS = { session: t("hạn mức 5 giờ"), week: t("hạn mức tuần") };

/** When a limit of the plan is over, such as "lúc 20:30" or "lúc 08:00 ngày 26/12/2026". */
export function resets(seconds: number, now = Date.now()): string {
  const today = day(now / 1000) === day(seconds);
  return t("lúc {0}{1}", clock(seconds), today ? "" : t(" ngày {0}", day(seconds)));
}

const NEARLY = 0.8;

/** Tells in time that the plan is nearly used up. */
export function warning(limits: Usage["limits"], now = Date.now()): string | null {
  const near = limits.filter((limit) => limit.used >= NEARLY && limit.resets * 1000 > now).sort((a, b) => b.used - a.used)[0];
  return near ? t("Đã dùng {0}% {1}, đặt lại {2}.", Math.round(near.used * 100), LIMITS[near.period], resets(near.resets, now)) : null;
}

/** The answers of the last days. Today is one day. */
export function recent(answers: Taken[], days: number, now = Date.now()): Taken[] {
  const since = new Date(now);
  since.setHours(0, 0, 0, 0);
  since.setDate(since.getDate() - days + 1);
  return answers.filter((answer) => answer.time * 1000 >= since.getTime());
}

/** Some days in a row, with what they have taken. A longer time is put together by weeks or months. */
export type Span = { name: string; full: string; spent: Spent; answers: number };

export function spans(answers: Taken[], days: number, now = Date.now()): Span[] {
  const step = days > 90 ? "month" : days > 31 ? "week" : "day";
  const found = new Map<string, Span>();
  /** The first moment of the day, week or month. */
  const start = (time: number) => {
    const date = new Date(time);
    date.setHours(0, 0, 0, 0);
    if (step === "month") date.setDate(1);
    if (step === "week") date.setDate(date.getDate() - ((date.getDay() + 6) % 7));
    return date;
  };
  const from = new Date(now);
  from.setDate(from.getDate() - days + 1);
  for (const date = start(from.getTime()); date.getTime() <= now; ) {
    const [short, seconds] = [`${date.getDate()}/${date.getMonth() + 1}`, date.getTime() / 1000];
    const month = `${date.getMonth() + 1}/${date.getFullYear()}`;
    const full = step === "month" ? t("Tháng {0}", month) : step === "week" ? t("Tuần từ {0}", day(seconds)) : day(seconds);
    found.set(String(date.getTime()), {
      name: step === "month" ? date.toLocaleDateString(LOCALE, { month: "short" }).replace(/^thg /, "T") : short,
      full,
      spent: NONE,
      answers: 0,
    });
    if (step === "month") date.setMonth(date.getMonth() + 1);
    else date.setDate(date.getDate() + (step === "week" ? 7 : 1));
  }
  for (const answer of recent(answers, days, now)) {
    const span = found.get(String(start(answer.time * 1000).getTime()));
    if (!span) continue;
    span.spent = add(span.spent, answer);
    span.answers += 1;
  }
  return [...found.values()];
}

/** What each model or project has taken, the most first. */
export function sharedBy(answers: Taken[], name: (answer: Taken) => string): { name: string; spent: Spent; answers: number }[] {
  const groups = [...Map.groupBy(answers, name)].map(([name, all]) => ({ name, spent: total(all), answers: all.length }));
  return groups.sort((a, b) => b.spent.input + b.spent.output - a.spent.input - a.spent.output);
}

/** In dollars for a million tokens. */
export type Price = { input: number; cached: number; output: number };

export const cost = ({ input, cached, output }: Spent, price: Price) =>
  ((input - cached) * price.input + cached * (price.cached || price.input) + output * price.output) / 1e6;

/** What the answers have cost, and which of their models have no price. */
export function costs(answers: Taken[], prices: Record<string, Price>) {
  const missing = new Set<string>();
  let sum = 0;
  for (const answer of answers) {
    const price = prices[answer.model];
    if (price) sum += cost(answer, price);
    else missing.add(answer.model);
  }
  return { sum, missing: [...missing] };
}

/** For Excel, which expects semicolons where a comma stands in numbers. */
export function usageTable(answers: Taken[]): string {
  const cell = (value: string | number) => (typeof value === "number" ? String(value) : `"${value.replaceAll('"', '""').replace(/^[=+@-]/, "'$&")}"`);
  const rows = answers.map((one) => [`${day(one.time)} ${clock(one.time)}`, one.project, one.model, one.input, one.cached, one.output, one.calls, one.seconds]);
  const head = [t("Thời điểm"), t("Dự án"), "Model", "Token input", t("Trong đó cache"), "Token output", t("Lượt gọi model"), t("Giây")];
  return [head, ...rows].map((row) => row.map(cell).join(";")).join("\r\n");
}

/** How long something took, such as "1 phút 5 giây". */
export function lasted(seconds: number): string {
  const minutes = Math.floor(seconds / 60);
  return [minutes && t("{0} phút", minutes), (seconds % 60 || !minutes) && t("{0} giây", Math.round(seconds % 60))].filter(Boolean).join(" ");
}

export const PARTS: Record<Part, string> = {
  guide: t("System prompt của Fuku"),
  tools: t("Mô tả tool"),
  skills: t("Skill"),
  rules: t("Quy ước và cài đặt của bạn"),
  project: t("Danh sách file, tài liệu"),
  files: t("File đã đọc"),
  documents: t("Tài liệu viết và đọc lại"),
  messages: t("Tin nhắn của bạn"),
  answers: t("Câu trả lời của AI"),
  other: t("Thinking và phần riêng của engine"),
};

const INVALID = '\\/:*?"<>|';

/** The name for a file to export. `{name}`, `{version}`, `{date}` and `{project}` stand for what they say. */
export function exportName(pattern: string, name: string, version: number, project: string, now = Date.now()): string {
  const [stem, end] = splitName(name);
  const words: Record<string, string> = {
    name: stem,
    version: String(version),
    date: day(now / 1000)
      .split("/")
      .reverse()
      .join("-"),
    project,
  };
  const filled = pattern.replace(/\{(\w+)\}/g, (all, word: string) => words[word] ?? all);
  const safe = [...filled].filter((one) => !INVALID.includes(one)).join("");
  return (safe.trim() || stem) + end;
}

/** The keys that were pressed, such as "ctrl+shift+k". Nothing without Ctrl or Alt, which would get in the way of typing. */
export function keysOf(event: Pick<KeyboardEvent, "key" | "ctrlKey" | "metaKey" | "shiftKey" | "altKey">): string | null {
  const ctrl = isHeld(event);
  if (event.key.length !== 1 || event.key === " " || !(ctrl || event.altKey)) return null;
  return [ctrl && "ctrl", event.altKey && "alt", event.shiftKey && "shift", event.key.toLowerCase()].filter(Boolean).join("+");
}

/** Whether a key writes something. */
export const isLetter = ({ key, ctrlKey, metaKey, altKey }: Pick<KeyboardEvent, "key" | "ctrlKey" | "metaKey" | "altKey">) =>
  key.length === 1 && key !== " " && !(ctrlKey || metaKey || altKey);

export const keysText = (keys: string) =>
  keyed(
    keys
      .split("+")
      .map((key) => key[0]!.toUpperCase() + key.slice(1))
      .join(" + "),
  );

/** Without case and accents, so that "dat lich" finds "Đặt lịch". */
export function fold(text: string): string {
  return text.toLowerCase().normalize("NFD").replace(/\p{M}/gu, "").replace(/đ/g, "d");
}

/** The words after an @ that the user is typing. */
export function mention(text: string, caret: number): { start: number; words: string } | null {
  const found = /(?:^|\s)@([^@\n]{0,40})$/.exec(text.slice(0, caret));
  return found && { start: caret - found[1]!.length - 1, words: found[1]! };
}

/** Chooses a skill. Its example takes the place of nothing, a search or another example, but not of what the user wrote. */
export function withSkill<T extends { text: string; skill: string | null }>(draft: T, skill: Skill, skills: Skill[]): T {
  const own = draft.text.trim() && !draft.text.startsWith("/") && !skills.some(({ example }) => example === draft.text);
  return { ...draft, skill: skill.id, text: own ? draft.text : skill.example };
}

/** The sizes of letters to choose from. */
export const ZOOMS = [0.8, 0.9, 1, 1.15, 1.3];

/** What Ctrl with +, - and 0 makes of the size of the letters. Nothing for other keys. */
export function zoomed(zoom: number, event: Pick<KeyboardEvent, "key" | "ctrlKey" | "metaKey" | "altKey">): number | null {
  if (!isHeld(event) || event.altKey) return null;
  if (event.key === "0") return 1;
  if (event.key === "+" || event.key === "=") return ZOOMS.find((one) => one > zoom) ?? zoom;
  return event.key === "-" ? (ZOOMS.findLast((one) => one < zoom) ?? zoom) : null;
}

/** Whether a version such as 0.10.0 is newer than another. */
export const isNewer = (one: string, other: string) => one.localeCompare(other, "en", { numeric: true }) > 0;

/** A line of Markdown as people read it. */
const readable = (line: string) =>
  line
    .replace(/^#+\s+/, "")
    .replace(/^\s*\|\s*|\s*\|\s*$/g, "")
    .replace(/<br\s*\/?>/gi, " / ")
    .replace(/\*\*/g, "")
    .trim();

/** What a notification says when the AI has stopped: its question, what went wrong, or what it has answered.
 * Nothing when the user has stopped it. */
export function lastWords(entries: Entry[]): string {
  const last = entries.findLast(({ kind }) => !["tool", "plan", "summary", "usage"].includes(kind));
  if (last?.kind === "question") return t("AI hỏi: {0}", last.questions[0]?.question ?? "");
  if (last?.kind === "outline") return t("AI đưa dàn ý của {0} để bạn duyệt.", last.document);
  if (last?.kind === "offer") return t("AI đề xuất kết nối {0}.", last.title);
  if (last?.kind === "proposal") return t("AI đề xuất cho {0}, chờ bạn đồng ý.", last.document);
  if (last?.kind === "approval") return t("AI xin phép: {0}", last.target || last.tool);
  if (last?.kind === "error") return last.text;
  if (last?.kind === "stopped") return "";
  if (last?.kind !== "agent") return t("AI đã làm xong.");
  const lines = last.text.replace(/\s*\[\[[^\]]+\]\]/g, "").split("\n");
  return lines.map(readable).filter(Boolean).join(" ");
}

type Look = { width: number; height: number; zoom: number };

/** What helps to find a mistake in Fuku. It tells nothing about the user, their projects or their own servers. */
export function supportText({ version, system, web_view }: AboutApp, connection: Connection | undefined, services: Service[], { width, height, zoom }: Look): string {
  const name = connection && knownName(connection, services);
  const account = name ? [name, connection?.model].filter(Boolean).join(", ") : connection ? "custom provider" : t("chưa kết nối");
  return [`Fuku ${version}`, `${system}, web view ${web_view}`, t("Cửa sổ {0} × {1}, cỡ chữ {2}%", width, height, Math.round(zoom * 100)), `AI: ${account}`].join("\n");
}

/** What a plugin consists of. */
export const membersOf = (one: Extension, all: Extension[]): Extension[] => one.members.flatMap((key) => all.find((other) => other.key === key) ?? []);

/** The things of the shop that fit all words the user typed. What comes with Fuku is not for sale. */
export function findExtensions(all: Extension[], { mine, kind, wanted }: { mine: boolean; kind: Extension["kind"] | null; wanted: string }): Extension[] {
  const words = fold(wanted).split(/\s+/).filter(Boolean);
  return all.filter((one) => {
    const listed = mine ? one.installed : one.origin === "fuku" || one.origin === "community";
    if (!listed || (kind && one.kind !== kind)) return false;
    const text = fold([one.title, one.description, one.category, one.author, one.key].join(" "));
    return words.every((word) => text.includes(word));
  });
}

/** The kinds of files people tell apart. */
export const FILE_KINDS = { word: "Word", sheet: "Excel", slides: "PowerPoint", pdf: "PDF", picture: t("Ảnh"), code: t("Mã nguồn"), other: t("Loại khác") };
export type FileKind = keyof typeof FILE_KINDS;

const CODE = /\.(c|cpp|cs|css|go|html?|java|jsx?|json|kt|php|py|rb|rs|scss|sh|sql|swift|tsx?|vue|xml|ya?ml)$/i;

export function kindOf(path: string): FileKind {
  if (/\.(xlsx?|csv)$/i.test(path)) return "sheet";
  if (/\.docx?$/i.test(path)) return "word";
  if (/\.(ppt|pps|pot)[xm]?$/i.test(path)) return "slides";
  if (/\.pdf$/i.test(path)) return "pdf";
  if (isPicture(path)) return "picture";
  return CODE.test(path) ? "code" : "other";
}

/** The size of a file, such as "12 KB". */
export function weight(bytes: number): string {
  const [size, unit] = bytes < 1e3 ? [bytes, "B"] : bytes < 1e6 ? [bytes / 1e3, "KB"] : [bytes / 1e6, "MB"];
  return `${size.toLocaleString(LOCALE, { maximumFractionDigits: unit === "MB" ? 1 : 0 })} ${unit}`;
}

/** "hôm nay", "hôm qua" or the day. */
export function when(seconds: number, now = Date.now()): string {
  const of = (time: number) => day(time / 1000);
  const that = day(seconds);
  return that === of(now) ? t("hôm nay") : that === of(now - 86_400_000) ? t("hôm qua") : that;
}

/** The numbers to choose a page from, the first being 0. Nothing stands for those left out. */
export function pageNumbers(page: number, count: number): (number | null)[] {
  const near = Array.from({ length: count }, (_, at) => at).filter((at) => at === 0 || at === count - 1 || Math.abs(at - page) <= 1);
  return near.flatMap((at, index) => {
    const left = at - (near[index - 1] ?? -1) - 1;
    return left === 0 ? [at] : left === 1 ? [at - 1, at] : [null, at];
  });
}

/** Something the agent keeps to in a project. Rules that belong to no group have an empty one. */
export type Rule = { group: string; text: string };

/** The rules are kept as Markdown, which the agent reads as it is: a heading for each group, a line for each rule. */
const HEADINGS = ["Cách gọi tên", "Đánh mã", "Văn phong", "Bắt buộc có", "Không được làm"] as const;
/** The headings that Fuku knows may have been written in the other language. */
function headingOf(text: string): string {
  const known = HEADINGS.find((one) => [one, EN[one]].includes(text));
  return known ? t(known) : text;
}

export function rulesIn(text: string): Rule[] {
  const rules: Rule[] = [];
  let group = "";
  for (const line of text.split(/\r?\n/)) {
    const heading = /^#+\s+(.+)$/.exec(line);
    const last = rules.at(-1);
    if (heading) group = headingOf(heading[1]!.trim());
    // What is indented belongs to the rule above.
    else if (/^\s+\S/.test(line) && last?.group === group) last.text += `\n${line.trimEnd()}`;
    else if (line.trim()) rules.push({ group, text: line.trim().replace(/^[-*]\s+/, "") });
  }
  return rules;
}

/** A rule for each line of a text from somewhere else, without the signs and numbers of a list. */
export function rulesOf(text: string, group: string): Rule[] {
  const lines = text.split(/\r?\n/).map((line) => line.trim().replace(/^(?:[-–—*+•◦▪·]|\d{1,3}[.)]|\p{L}\))\s+/u, ""));
  return lines.filter(Boolean).map((text) => ({ group, text }));
}

export function rulesText(rules: Rule[]): string {
  const groups = [...new Set(["", ...rules.map(({ group }) => group)])];
  const lines = (group: string) => rules.filter((rule) => rule.group === group).map(({ text }) => `- ${text.replace(/\n(?=\S)/g, "\n  ")}`);
  return groups
    .map((group) => [...(group ? [`## ${group}`] : []), ...lines(group)].join("\n"))
    .filter(Boolean)
    .join("\n\n");
}

/** Adds rules, leaving out those that are there. */
export function withRules(rules: Rule[], more: Rule[]): Rule[] {
  const known = new Set(rules.map(({ text }) => fold(text)));
  return [...rules, ...more.filter(({ text }) => !known.has(fold(text)))];
}

/** A place on the screen. */
export type Box = { left: number; top: number; width: number; height: number };

/** The box between two corners, whichever was first. */
export const spanned = (a: { x: number; y: number }, b: { x: number; y: number }): Box => ({
  left: Math.min(a.x, b.x),
  top: Math.min(a.y, b.y),
  width: Math.abs(a.x - b.x),
  height: Math.abs(a.y - b.y),
});

/** Shows the answers to questions that overlap. One that comes after the answer to a later question says nothing new. */
export function inOrder<T>(show: (answer: T) => void): (answer: Promise<T>) => Promise<void> {
  let asked = 0;
  let shown = 0;
  return async (answer) => {
    const turn = ++asked;
    const value = await answer;
    if (turn < shown) return;
    shown = turn;
    show(value);
  };
}

/** Puts something newly read in the place of what is shown, unless it says the same. Then nothing has to be drawn again. */
export const orOld =
  <T>(read: T) =>
  (old: T | null): T | null =>
    JSON.stringify(old) === JSON.stringify(read) ? old : read;
