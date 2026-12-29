import { expect, test } from "vitest";
import type { Connection, ConversationView, Entry, Event, Extension, Point, Service, Skill, Step } from "./api";
import {
  givenModel,
  accountName,
  addEvent,
  ago,
  answerText,
  blocks,
  citationOf,
  citedPlace,
  commentsText,
  documentMarks,
  effortsOf,
  effortWithin,
  findExtensions,
  inOrder,
  kindOf,
  pageNumbers,
  rulesIn,
  rulesOf,
  rulesText,
  weight,
  withRules,
  fold,
  follow,
  fullness,
  isSameAccount,
  mention,
  modelName,
  orOld,
  outdatedText,
  resets,
  serviceOf,
  sheets,
  splitCitations,
  splitName,
  summary,
  costs,
  detailsOf,
  exportName,
  keysOf,
  lasted,
  recent,
  sharedBy,
  spans,
  spentIn,
  total,
  usageTable,
  tokens,
  UNKNOWN,
  warning,
  withModel,
  withPictures,
  withSkill,
  written,
  spanned,
  zoomed,
  answersInOrder,
  choicesOf,
  decidedText,
  placeIn,
  stageName,
  isNewer,
  lastWords,
  pageInSight,
  supportText,
} from "./logic";
import { isMac } from "./system";

const view: ConversationView = { conversation: { id: "a", title: "", changed: 0, entries: [], context: null }, number: 5, running: true };

/** The key for shortcuts on the computer that runs the tests. */
const HELD = isMac ? "metaKey" : "ctrlKey";

test("only new events of the open conversation are added", () => {
  const send = (view: ConversationView, number: number, event: Event | null, conversation = "a") => follow(view, { folder: "", conversation, number, event });
  const text = (text: string): Event => ({ kind: "text", text });
  expect(send(view, 5, text("cũ"))).toBe(view);
  expect(send(view, 6, text("khác"), "b")).toBe(view);
  const tool: Event = { kind: "entry", entry: { kind: "tool", action: "read", target: "a.txt", ok: true } };
  let now = send(send(send(view, 6, text("Xin ")), 7, text("chào")), 8, tool);
  now = send(send(now, 9, tool), 10, null);
  expect(now.running).toBe(false);
  expect(blocks(now.conversation.entries).map((block) => (block.kind === "tools" ? block.tools.length : block.kind))).toEqual(["agent", 2]);
  expect(now.conversation.entries[0]).toEqual({ kind: "agent", text: "Xin chào" });
});

test("citations become links", () => {
  expect(splitCitations("20 phút [[Biên bản.txt:2-3]].")).toEqual(["20 phút ", { path: "Biên bản.txt", first: 2, last: 3 }, "."]);
  const tree = {
    type: "root",
    children: [
      { type: "text", value: "x [[src/a.ts:4]]" },
      { type: "html", value: "<br>" },
    ] as { type: string; value?: string; url?: string }[],
  };
  documentMarks()(tree);
  expect(tree.children.map((node) => node.type)).toEqual(["text", "link", "break"]);
  expect(citationOf(tree.children[1]!.url)).toEqual({ path: "src/a.ts", first: 4, last: 4 });
});

test("sheets start at headings", () => {
  expect(sheets("# Trống\n\n# Đăng nhập\n\n| A |\n|---|\n").map((sheet) => sheet.name)).toEqual(["Đăng nhập"]);
});

test("conversations are grouped by day", () => {
  const now = new Date(2026, 11, 23, 9).getTime();
  const at = (day: number, hour: number) => ago(new Date(2026, 11, day, hour).getTime() / 1000, now);
  expect([at(23, 1), at(22, 23), at(18, 9), at(1, 9)]).toEqual(["Hôm nay", "Hôm qua", "7 ngày qua", "Trước đó"]);
});

test("what the agent did fits on one line", () => {
  const did = (action: string, target: string, ok = true) => ({ kind: "tool" as const, action, target, ok });
  const tools = [
    did("skill", "Viết SRS"),
    did("list", ""),
    did("read", "a.txt"),
    did("read", "src/b.ts"),
    did("read", "a.txt"),
    did("write", "SRS.docx"),
    did("write", "SRS.docx"),
    did("edit", "x.docx", false),
    did("check", "SRS.docx"),
  ];
  expect(summary(tools)).toBe("Dùng skill Viết SRS, đọc 2 file, viết SRS.docx, kiểm tra lại");
  expect(summary([did("search", "24")])).toBe("Xem qua dự án");
  expect(summary([did("edit", "x.docx", false)])).toBe("Có việc chưa làm được");
  expect(written(tools)).toEqual(["SRS.docx"]);
});

test("words are found without accents", () => {
  expect(fold("ĐẶT Lịch")).toBe("dat lich");
});

test("a file is offered after an @", () => {
  expect(mention("Xem @bien ban", 13)).toEqual({ start: 4, words: "bien ban" });
  expect(mention("Xem @bien ban", 7)).toEqual({ start: 4, words: "bi" });
  expect(mention("an@example.com", 14)).toBeNull();
});

test("links of a PDF lead to the cited file", () => {
  expect(citedPlace("cite-2-12-15", ["a.txt", "b.txt"])).toEqual({ path: "b.txt", first: 12, last: 15 });
  for (const other of ["cite-3-1-1", "section.1", null, [1]]) expect(citedPlace(other, ["a.txt", "b.txt"])).toBeNull();
  expect(splitName("SRS v1.2.pdf")).toEqual(["SRS v1.2", ".pdf"]);
});

test("the steps of an answer are brought up to date in their place", () => {
  const plan = (state: Step["state"]): Entry => ({ kind: "plan", steps: [{ text: "Đọc", state }] });
  const said: Entry = { kind: "agent", text: "Đang đọc" };
  const user: Entry = { kind: "user", text: "Viết SRS", files: [], skill: null, quote: null };
  const add = (entries: Entry[], entry: Entry) => addEvent(entries, { kind: "entry", entry });
  const first = add([user, plan("todo"), said], plan("done"));
  expect(first).toEqual([user, plan("done"), said]);
  // The next answer has its own steps.
  expect(add([...first, user], plan("todo"))).toEqual([...first, user, plan("todo")]);
  expect(blocks(first).map((block) => block.at)).toEqual([0, 1, 2]);
});

test("choices become a message", () => {
  const ask = (question: string) => ({ question, options: ["A", "B"], multiple: true });
  expect(answerText([ask("Ai đọc?")], [["A", "B", " "]])).toBe("A, B");
  expect(answerText([ask("Ai đọc?"), ask("Khi nào?")], [["A", ""], [""]])).toBe("Ai đọc?\n→ A\nKhi nào?\n→ Bạn tự chọn");
});

test("comments and changed sources become requests", () => {
  expect(commentsText("SRS.docx", [{ quote: "Hủy  trước\n24 giờ", text: "Phải là 12 giờ " }])).toBe(
    "Sửa SRS.docx theo các nhận xét sau:\n1. Đoạn “Hủy trước 24 giờ”: Phải là 12 giờ",
  );
  const source = (path: string) => ({ path, first: 1, last: 1, text: "a", now: { kind: "missing" as const } });
  expect(outdatedText("SRS.docx", [source("src/a.ts"), source("src/a.ts"), source("b.txt")])).toContain("từ khi viết: a.ts, b.txt.");
});

test("pictures may have spaces and brackets in their names", () => {
  expect(withPictures("![Màn hình](Ảnh 1 (2).png) và ![x](<đã đúng.png>)")).toBe("![Màn hình](<Ảnh 1 (2).png>) và ![x](<đã đúng.png>)");
});

test("the use of the AI is added up by day", () => {
  const now = new Date(2026, 11, 23, 9).getTime();
  const at = (day: number, hour: number, model = "a") => ({ ...spent, model, project: "P", time: new Date(2026, 11, day, hour).getTime() / 1000 });
  const answers = [at(23, 0), at(22, 23, "b"), at(17, 1), at(16, 23)];
  expect(recent(answers, 1, now)).toHaveLength(1);
  expect(total(recent(answers, 7, now))).toMatchObject({ input: 300, cached: 180, output: 30 });
  const days = spans(answers, 7, now);
  expect(days.map(({ name, answers }) => [name, answers])).toEqual([
    ["17/12", 1],
    ["18/12", 0],
    ["19/12", 0],
    ["20/12", 0],
    ["21/12", 0],
    ["22/12", 1],
    ["23/12", 1],
  ]);
  // Longer times are put together, and nothing gets lost on the way.
  for (const long of [90, 365]) {
    const all = spans(answers, long, now);
    expect(all.length).toBeLessThan(15);
    expect(all.reduce((sum, span) => sum + span.answers, 0)).toBe(4);
  }
  expect(sharedBy(answers, (one) => one.model).map(({ name, answers }) => [name, answers])).toEqual([
    ["a", 3],
    ["b", 1],
  ]);
  // 40 new, 60 known and 10 written tokens for each answer.
  expect(costs(answers, { a: { input: 1, cached: 0.1, output: 5 } })).toEqual({ sum: expect.closeTo((3 * (40 + 6 + 50)) / 1e6, 12), missing: ["b"] });
  // Without a price for them, known tokens cost as much as new ones.
  expect(costs(answers.slice(0, 1), { a: { input: 1, cached: 0, output: 5 } }).sum).toBeCloseTo(150 / 1e6, 12);
  expect(usageTable([{ ...at(23, 9), project: '=A "x"' }]).split("\r\n")[1]).toBe(`"23/12/2026 09:00";"'=A ""x""";"a";100;60;10;2;5`);
});

const spent = { model: "a", input: 100, cached: 60, output: 10, calls: 2, seconds: 5 };

test("what an answer has taken stands under it", () => {
  const entries: Entry[] = [
    { kind: "user", text: "Hỏi", files: [], quote: null, skill: null },
    { kind: "agent", text: "Đáp" },
    { kind: "usage", ...spent },
    { kind: "usage", ...spent },
    { kind: "stopped" },
  ];
  expect(blocks(entries).map((block) => [block.kind, block.spent?.input])).toEqual([
    ["user", undefined],
    ["agent", 200],
    ["stopped", undefined],
  ]);
  expect(spentIn(entries)).toMatchObject({ input: 200, calls: 4 });
  expect([5, 60, 65].map(lasted)).toEqual(["5 giây", "1 phút", "1 phút 5 giây"]);
});

test("exported files are called what the user wants", () => {
  const now = new Date(2026, 11, 3, 9).getTime();
  expect(exportName("{name}", "SRS.docx", 3, "Khám", now)).toBe("SRS.docx");
  expect(exportName("{project} - {name} v{version}", "SRS.docx", 3, "Khám: bệnh", now)).toBe("Khám bệnh - SRS v3.docx");
  expect(exportName("{name} {date}", "SRS.docx", 3, "", now)).toBe("SRS 2026-12-03.docx");
});

test("a shortcut needs more than a letter", () => {
  const press = (key: string, more = {}) => keysOf({ key, ctrlKey: false, metaKey: false, shiftKey: false, altKey: false, ...more });
  expect(press("k", { [HELD]: true })).toBe("ctrl+k");
  expect(press("K", { metaKey: true, shiftKey: true })).toBe("ctrl+shift+k");
  expect([press("k"), press("Control", { ctrlKey: true }), press("K", { shiftKey: true })]).toEqual([null, null, null]);
});

test("the user is told when the plan is nearly used up", () => {
  const now = new Date(2026, 11, 23, 9).getTime();
  const limit = (period: "session" | "week", used: number, hours: number) => ({ period, used, resets: now / 1000 + hours * 3600 });
  expect(warning([limit("session", 0.5, 2)], now)).toBeNull();
  expect(warning([limit("session", 0.83, 2), limit("week", 0.9, 24)], now)).toBe("Đã dùng 90% hạn mức tuần, đặt lại lúc 09:00 ngày 24/12/2026.");
  // Nobody knows how much is left after that.
  expect(warning([limit("session", 0.9, -1)], now)).toBeNull();
  expect(resets(now / 1000 + 3600, now)).toBe("lúc 10:00");
});

test("the user sees how full the model's memory is", () => {
  const send = (view: ConversationView, number: number, event: Event | null) => follow(view, { folder: "", conversation: "a", number, event });
  let now = send(view, 6, { kind: "context", context: { used: 90, size: 100, parts: [] } });
  expect(fullness(now.conversation.context!)).toBe(0.9);
  now = send(now, 7, { kind: "compacting" });
  expect(now).toMatchObject({ running: true, compacting: true });
  now = send(now, 8, { kind: "entry", entry: { kind: "summary", text: "Đã chốt" } });
  expect(now).toMatchObject({ compacting: false, conversation: { context: null, entries: [{ kind: "summary" }] } });
  expect(fullness({ used: 5, size: null })).toBe(null);
  expect([850, 1284, 200_000, 999_600, 1_050_000].map(tokens)).toEqual(["850", "1,3K", "200K", "1M", "1,1M"]);
});

const server = (url: string, model: string): Connection => ({ kind: "server", api: "openai-chat", url, model, limits: UNKNOWN });
const services = [
  { name: "OpenRouter", api: "openai-chat" as const, url: "https://openrouter.ai/api/v1", key: "^sk-or-" },
  { name: "OpenAI", api: "openai-responses" as const, url: "https://api.openai.com/v1", key: "^sk-" },
  { name: "Mistral", api: "openai-chat" as const, url: "https://api.mistral.ai/v1", key: "" },
];

test("a key tells whose it is", () => {
  expect(serviceOf(" sk-or-v1-abc ", services)?.name).toBe("OpenRouter");
  expect(serviceOf("sk-proj-abc", services)?.name).toBe("OpenAI");
  expect(serviceOf("abc", services)).toBeUndefined();
});

test("connections have short names", () => {
  expect(accountName(server("https://openrouter.ai/api/v1", "x"), services)).toBe("OpenRouter");
  expect(accountName(server("http://127.0.0.1:11434/v1", "x"), services)).toBe("Ollama");
  expect(accountName(server("https://ai.congty.vn/v1", "x"), services)).toBe("ai.congty.vn");
  expect(modelName(server("https://openrouter.ai/api/v1", "openai/gpt-5.5"))).toBe("gpt-5.5");
  expect(modelName({ kind: "claude", model: "opus" })).toBe("Opus");
  expect(isSameAccount(server("https://a.vn", "x"), server("https://a.vn", "y"))).toBe(true);
  expect(isSameAccount(server("https://a.vn", "x"), { kind: "claude", model: null })).toBe(false);
});

test("only what a model can do is offered", () => {
  const one = server("https://a.vn", "x");
  expect(effortsOf(one)).toEqual(["low", "medium", "high"]);
  const plain = withModel(one, { id: "m", name: "M", context: 8000, output: null, efforts: [], suggested: false });
  expect(plain).toEqual({ ...one, model: "m", limits: { context: 8000, output: null, efforts: [] } });
  expect(effortsOf(plain)).toEqual([]);
  expect(effortWithin("max", effortsOf(one))).toBe("high");
  expect(effortWithin(null, effortsOf(one))).toBe(null);
  expect(effortWithin("low", ["medium"])).toBe(null);
});

test("the shop is searched without accents, and only shows what is new to Fuku", () => {
  const one = (key: string, title: string, origin: Extension["origin"], installed: boolean): Extension => ({
    key,
    kind: key.split("/")[0] as Extension["kind"],
    origin,
    title,
    description: "",
    category: "",
    author: "Fuku",
    licence: "",
    page: null,
    installed,
    everywhere: true,
    on: true,
    members: [],
    service: null,
  });
  const all = [one("skill/srs", "Viết SRS", "built-in", true), one("skill/brd", "Viết BRD", "fuku", false), one("service/kho", "Đơn vị đo", "own", true)];
  const found = (wanted: string, mine = false, kind: Extension["kind"] | null = null) => findExtensions(all, { mine, kind, wanted }).map(({ key }) => key);
  expect(found("")).toEqual(["skill/brd"]);
  expect(found("brd viet")).toEqual(["skill/brd"]);
  expect(found("", true)).toEqual(["skill/srs", "service/kho"]);
  expect(found("don vi", true, "service")).toEqual(["service/kho"]);
  expect(found("don vi", true, "skill")).toEqual([]);
});

test("the use of a service is told by its name", () => {
  const used = (target: string) => ({ kind: "tool" as const, action: "service", target, ok: true });
  expect(summary([used("Jira: Tìm việc"), used("Jira: đọc a/b"), used("Notion: Tìm")])).toBe("Tra cứu Jira, Notion");
});

test("pages are chosen by number, without the ones in between", () => {
  expect(pageNumbers(0, 1)).toEqual([0]);
  expect(pageNumbers(0, 4)).toEqual([0, 1, 2, 3]);
  expect(pageNumbers(0, 9)).toEqual([0, 1, null, 8]);
  expect(pageNumbers(4, 9)).toEqual([0, null, 3, 4, 5, null, 8]);
  expect(pageNumbers(8, 9)).toEqual([0, null, 7, 8]);
});

test("rules of a project are kept as text", () => {
  const text = "Câu ngắn.\n* Ghi nguồn\n\n## Đánh mã\n- UC-001\n  - UC con: UC-001a\n- TC-001\n";
  const rules = rulesIn(text);
  expect(rules).toEqual([
    { group: "", text: "Câu ngắn." },
    { group: "", text: "Ghi nguồn" },
    { group: "Đánh mã", text: "UC-001\n  - UC con: UC-001a" },
    { group: "Đánh mã", text: "TC-001" },
  ]);
  expect(rulesIn(rulesText(rules))).toEqual(rules);
  expect(rulesText([])).toBe("");
  const long = [{ group: "", text: "Mỗi màn hình có:\nbảng trường" }];
  expect(rulesIn(rulesText(long))).toEqual([{ group: "", text: "Mỗi màn hình có:\n  bảng trường" }]);
  const pasted = rulesOf("• Câu ngắn.\r\n\n2) Ghi nguồn\na) UC-001 là đặt lịch\n- 14 ngày là hạn", "Khác");
  expect(pasted.map(({ text }) => text)).toEqual(["Câu ngắn.", "Ghi nguồn", "UC-001 là đặt lịch", "14 ngày là hạn"]);
  expect(
    withRules(rules, [
      { group: "", text: "câu ngắn." },
      { group: "", text: "Mới" },
    ]),
  ).toHaveLength(5);
});

test("files are told apart", () => {
  const files = ["a/SRS.docx", "b.csv", "c.PDF", "d.png", "e.ts", "f.txt", "g.pptx"];
  expect(files.map(kindOf)).toEqual(["word", "sheet", "pdf", "picture", "code", "other", "slides"]);
  expect([0, 999, 12_400, 2_340_000].map(weight)).toEqual(["0 B", "999 B", "12 KB", "2,3 MB"]);
});

test("a region is the same from whichever corner it is drawn", () => {
  const box = { left: 10, top: 20, width: 30, height: 40 };
  expect(spanned({ x: 10, y: 20 }, { x: 40, y: 60 })).toEqual(box);
  expect(spanned({ x: 40, y: 20 }, { x: 10, y: 60 })).toEqual(box);
});

test("choosing a skill leaves what the user has typed", () => {
  const [srs, plan] = [
    { id: "srs", example: "Viết SRS cho dự án." },
    { id: "plan", example: "Viết test plan." },
  ] as Skill[];
  const draft = (text: string, skill: string | null = null) => ({ text, files: ["a.docx"], quote: null, skill });
  for (const text of ["", " ", "/vi", srs!.example]) expect(withSkill(draft(text), plan!, [srs!, plan!])).toEqual(draft(plan!.example, "plan"));
  expect(withSkill(draft("Cho phần thanh toán"), plan!, [srs!, plan!])).toEqual(draft("Cho phần thanh toán", "plan"));
});

test("letters become larger and smaller by keys", () => {
  const press = (key: string, more = {}) => ({ key, ctrlKey: false, metaKey: false, altKey: false, [HELD]: true, ...more });
  expect(zoomed(1, press("="))).toBe(1.15);
  expect(zoomed(1.3, press("+"))).toBe(1.3);
  expect(zoomed(1.15, press("-"))).toBe(1);
  expect(zoomed(0.8, press("-"))).toBe(0.8);
  expect(zoomed(1.3, press("0"))).toBe(1);
  expect(zoomed(1, press("0", { [HELD]: false }))).toBe(null);
  expect(zoomed(1, press("a"))).toBe(null);
});

test("open points can be answered with a click", () => {
  const point = (text: string, options: string[] = [], proposal: string | null = null): Point => ({ place: "", text, options, proposal, remark: false });
  const choices = (...[text, options, proposal]: Parameters<typeof point>) => {
    const { choices, proposed } = choicesOf(point(text, options, proposal));
    return [...choices, proposed];
  };
  expect(choices("Có được đổi lịch không?", ["A. Có", "B. Không"], "B, vì khó theo dõi")).toEqual(["A. Có", "B. Không", "B. Không"]);
  expect(choices("Có được đổi lịch không?", ["A. Có", "B. Không"], "Bỏ qua")).toEqual(["A. Có", "B. Không", null]);
  expect(choices("Ai duyệt?", [], "Lễ tân")).toEqual(["Lễ tân", "Lễ tân"]);
  expect(choices("Có được đổi lịch không?", [], "Có, trước 24 giờ")).toEqual(["Có, trước 24 giờ", "Không", "Có, trước 24 giờ"]);
  expect(choices("Có thu tiền đặt cọc không?", [], "Không thu")).toEqual(["Không thu", "Có", "Không thu"]);
  expect(choices("Biên bản không nhắc tới. Có cấm không? Mã nguồn đang cấm.")).toEqual(["Có", "Không", null]);
  expect(choices("Giờ làm việc 08:00–17:00 có đúng không?")).toEqual(["Đúng", "Không đúng", null]);
  expect(choices("Khóa sau 5 lần sai")).toEqual(["Đồng ý", null]);
  // One answer is not enough for these.
  for (const text of ["Nhắc qua Zalo hay email?", "Có nhắc không? Ai gửi?"]) expect(choices(text)).toEqual([null]);

  const answered = { point: { ...point("Khóa sau\n5 lần sai"), place: "Quy tắc · BR01", remark: true }, answer: "Đồng ý " };
  const own = { ...answered, documents: ["SRS.docx"] };
  const asked = { point: { ...point("Ai duyệt?"), place: "Điểm cần xác nhận" }, documents: ["SRS.docx"], answer: "Lễ tân" };
  const [title, first, second, rest] = decidedText([asked, own]).split("\n");
  expect(title).toBe("Tôi trả lời các điểm cần xác nhận trong SRS.docx:");
  expect(first).toBe("1. “Ai duyệt?” → Lễ tân");
  expect(second).toBe("2. Quy tắc · BR01: “Khóa sau 5 lần sai” → Đồng ý");
  expect(rest).toContain("cập nhật tài liệu theo");
});

test("answers for several documents are told by document, with who gave them", () => {
  const point = (text: string): Point => ({ place: "", text, options: [], proposal: null, remark: false });
  const one = (text: string, documents: string[], by?: string) => ({ point: { ...point(text), place: "Câu hỏi mở" }, documents, answer: "Có", by });
  const text = decidedText([
    one("Có SMS không?", ["SRS.docx"], "Lan Nguyễn"),
    one("Có in phiếu không?", ["SRS.docx", "Test case.xlsx"]),
    one("Có hủy không?", ["SRS.docx"]),
  ]);
  expect(text.split("\n").slice(0, -1)).toEqual([
    "Tôi trả lời các điểm cần xác nhận trong 2 tài liệu:",
    "SRS.docx:",
    "1. “Có SMS không?” → Có (Lan Nguyễn trả lời)",
    "2. “Có hủy không?” → Có",
    "SRS.docx, Test case.xlsx:",
    "3. “Có in phiếu không?” → Có",
  ]);
  expect(text).toContain("cập nhật các tài liệu theo");
});

test("only the newest answer about the open project counts", () => {
  const order = answersInOrder();
  const [first, second] = [order.ask(), order.ask()];
  expect(order.take("a", first)).toBe(false);
  expect(order.take("a", second, true)).toBe(true);
  expect(order.open()).toBe("a");
  const [third, fourth, fifth] = [order.ask(), order.ask(), order.ask()];
  expect(order.take("a", fourth)).toBe(true);
  expect(order.take("a", third)).toBe(false);
  // The user has asked for another project before, and what is still said about this one comes too late.
  expect(order.take("b", third, true)).toBe(true);
  expect(order.take("a", fifth)).toBe(false);
  expect(order.open()).toBe("b");
  // Nothing older when the same project is opened again.
  const [sixth, seventh] = [order.ask(), order.ask()];
  expect(order.take("b", seventh)).toBe(true);
  expect(order.take("b", sixth, true)).toBe(false);
});

test("the text of a document is found again without its signs", () => {
  const text = "# SRS\n\n**Mỗi ca** 20 phút [[a.txt:3]].\n\n| UC01 | Đặt lịch |\n\nMỗi ca 20 phút.\n";
  expect(placeIn(text, "Mỗi ca 20 phút", 0)).toBe(text.indexOf("Mỗi"));
  expect(placeIn(text, "Mỗi ca 20 phút", 1)).toBe(text.lastIndexOf("Mỗi"));
  expect(placeIn(text, "UC01Đặt lịch", 0)).toBe(text.indexOf("UC01"));
  const latex = "\\section{Quy tắc}\nHủy trước 24 giờ, theo \\textbf{quy định}.";
  expect(placeIn(latex, "Hủy trước 24 giờ, theo quy định.", 0)).toBe(latex.indexOf("Hủy"));
  expect(placeIn(text, "Không có", 0)).toBe(null);
  expect(placeIn(text, "–", 0)).toBe(null);
});

test("a document is approved in one version", () => {
  const approved = { stage: "approved" as const, version: 3, since: 0 };
  expect([stageName(approved, 3), stageName(approved, 4)]).toEqual(["Đã duyệt", "Đã sửa sau khi duyệt"]);
  expect(stageName({ ...approved, stage: "review" }, 4)).toBe("Chờ duyệt");
});

test("versions are compared by their numbers", () => {
  expect(isNewer("0.10.0", "0.9.1")).toBe(true);
  expect(isNewer("0.1.1", "0.1.1")).toBe(false);
  expect(isNewer("0.1.9", "0.2.0")).toBe(false);
});

test("a notification tells what the AI has said last", () => {
  const said = (...entries: Entry[]) => lastWords([{ kind: "user", text: "Viết SRS", files: [], quote: null, skill: null }, ...entries]);
  const tool: Entry = { kind: "tool", action: "check_document", target: "SRS.docx", ok: true };
  expect(said({ kind: "agent", text: "## Xong\n\nĐã viết **SRS.docx** [[a.txt:2]].\n" }, tool)).toBe("Xong Đã viết SRS.docx.");
  expect(said({ kind: "question", questions: [{ question: "Ai dùng?", options: ["Bệnh nhân"], multiple: false }] })).toBe("AI hỏi: Ai dùng?");
  expect(said({ kind: "agent", text: "Đang viết" }, { kind: "error", text: "Hết hạn mức." })).toBe("Hết hạn mức.");
  // Who has stopped it knows that it has stopped.
  expect(said({ kind: "agent", text: "Đang viết" }, { kind: "stopped" })).toBe("");
  expect(said(tool)).toBe("AI đã làm xong.");
});

test("what helps to find a mistake tells nothing about the user", () => {
  const app = { version: "0.1.2", news: "", system: "Windows 11 Pro x86_64", web_view: "143.0", data: "C:\\Users\\Lan" };
  const services: Service[] = [{ name: "DeepSeek", api: "openai-chat", url: "https://api.deepseek.com", key: "" }];
  const text = (connection?: Connection) => supportText(app, connection, services, { width: 1240, height: 800, zoom: 1.1 });
  expect(text()).toBe("Fuku 0.1.2\nWindows 11 Pro x86_64, web view 143.0\nCửa sổ 1240 × 800, cỡ chữ 110%\nAI: chưa kết nối");
  expect(text(server("https://api.deepseek.com", "model-a"))).toContain("AI: DeepSeek, model-a");
  const own = text(server("https://ai.cong-ty.vn/v1", "mo-hinh-cua-lan"));
  expect(own.split("\n").at(-1)).toBe("AI: custom provider");
  expect(own).not.toContain("Lan");
});

test("answers that come too late are left out", async () => {
  const shown: string[] = [];
  const follow = inOrder<string>((answer) => shown.push(answer));
  const answers = Array.from({ length: 4 }, () => Promise.withResolvers<string>());
  const done = answers.map(({ promise }) => follow(promise));
  answers[1]!.resolve("second");
  await done[1];
  answers[0]!.resolve("first");
  await done[0];
  // A question without an answer does not hide those before it.
  answers[3]!.reject(new Error("fourth"));
  await expect(done[3]).rejects.toThrow("fourth");
  answers[2]!.resolve("third");
  await done[2];
  expect(shown).toEqual(["second", "third"]);
});

test("what is read again only counts when it says something else", () => {
  const old = { version: 2, text: "a" };
  expect(orOld({ version: 2, text: "a" })(old)).toBe(old);
  const read = { version: 3, text: "a" };
  expect(orOld(read)(old)).toBe(read);
  expect(orOld(read)(null)).toBe(read);
});

test("the page that shows the most is the one that the user looks at", () => {
  const pages = [0, 300, 600, 900].map((top) => ({ top: top + 20, bottom: top + 300 }));
  const at = (from: number, height = 700) => pageInSight(pages, from, from + height, 1220);
  // Two pages are there completely.
  expect(at(0)).toBe(1);
  expect(at(100)).toBe(2);
  expect(at(310, 200)).toBe(2);
  expect(at(520, 200)).toBe(3);
  // The end is reached, although the last one is not alone.
  expect(at(520)).toBe(4);
  expect(pageInSight(pages.slice(0, 1), 0, 700, 700)).toBe(1);
  expect(pageInSight([], 0, 700, 700)).toBe(1);
});

test("what waits for the user has one card, as in the core", () => {
  const asked: Entry = { kind: "user", text: "Sửa", files: [], quote: null, skill: null };
  const proposal = (version: number, state: "waiting" | "rejected" = "waiting"): Entry => ({ kind: "proposal", document: "a.docx", version, state, told: false });
  const call = (text: string): Entry => ({ kind: "approval", tool: "service_x", action: "change", target: "Jira: Tạo việc", input: { text }, state: "waiting" });
  const after = (...entries: Entry[]) => entries.reduce<Entry[]>((all, entry) => addEvent(all, { kind: "entry", entry }), []);
  expect(after(asked, proposal(2), call("a"), call("b"), call("a"), proposal(2))).toEqual([asked, call("a"), call("b"), proposal(2)]);
  expect(after(proposal(2, "rejected"), asked, proposal(2))).toHaveLength(3);
  expect(lastWords([asked, proposal(2)])).toBe("AI đề xuất cho a.docx, chờ bạn đồng ý.");
  expect(lastWords([asked, call("a")])).toBe("AI xin phép: Jira: Tạo việc");
});

test("everything in a call can be read", () => {
  expect(detailsOf({ project: "AT", fields: { summary: "Đổi lịch", labels: ["a", "b"], note: "" }, steps: [{ text: "Mở" }] })).toEqual([
    ["project", "AT"],
    ["fields · summary", "Đổi lịch"],
    ["fields · labels", "a, b"],
    ["steps 1 · text", "Mở"],
  ]);
  expect(detailsOf(null)).toEqual([]);
});

test("a free key gets a model that costs nothing", () => {
  const model = (id: string, context: number | null, suggested = false) => ({ id, name: id, context, output: null, efforts: null, suggested });
  const offered = [model("anthropic/claude-sonnet-5.6", 1_000_000, true), model("x/small:free", 32_000), model("x/large:free", 200_000)];
  expect(givenModel("OpenRouter", offered)?.id).toBe("x/large:free");
  expect(givenModel("OpenRouter", offered.slice(0, 2))?.id).toBe("x/small:free");
  expect(givenModel("OpenRouter", offered.slice(0, 1))).toBeUndefined();
  expect(givenModel("Google Gemini", [model("gemini-3-pro", null), model("gemini-3-flash", null, true)])?.id).toBe("gemini-3-flash");
});
