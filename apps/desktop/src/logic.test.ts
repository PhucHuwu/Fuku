import { expect, test } from "vitest";
import type { ConversationView, Event } from "./api";
import { ago, blocks, citationOf, citedPlace, documentMarks, follow, sheets, compare, fold, mention, splitCitations, splitName, summary, written } from "./logic";

const view: ConversationView = { conversation: { id: "a", title: "", changed: 0, entries: [] }, number: 5, running: true };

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
  expect(summary(tools)).toBe("Dùng kỹ năng Viết SRS, đọc 2 file, viết SRS.docx, kiểm tra lại");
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

test("versions are compared word by word", () => {
  const before = "# SRS\n\nMột\n\nHai\n\nBa\n\n| UC01 | Đặt lịch |\n|---|---|\n| UC02 | Hủy trước 24 giờ [[a.txt:1]] |";
  const after = before.replace("24 giờ", "12 giờ") + "\n\nThêm mới";
  const found = compare(before, after);
  const text = found.map(({ mark, parts }) => `${mark ?? ""}:${parts.map((part) => (part.mark ? `<${part.mark} ${part.text}>` : part.text)).join("")}`);
  expect(text).toEqual([":", ":Ba", ":UC01 | Đặt lịch", "changed:UC02 | Hủy trước <removed 24><added 12> giờ (a.txt:1)", "added:Thêm mới"]);
  expect(compare(before, before)).toEqual([]);
  expect(compare("Bệnh nhân chọn ca", "Kết quả").map((change) => change.mark)).toEqual(["removed", "added"]);
});

test("links of a PDF lead to the cited file", () => {
  expect(citedPlace("cite-2-12-15", ["a.txt", "b.txt"])).toEqual({ path: "b.txt", first: 12, last: 15 });
  for (const other of ["cite-3-1-1", "section.1", null, [1]]) expect(citedPlace(other, ["a.txt", "b.txt"])).toBeNull();
  expect(splitName("SRS v1.2.pdf")).toEqual(["SRS v1.2", ".pdf"]);
});

test("changes in LaTeX are shown without most of its commands", () => {
  const text = (word: string) => String.raw`\subsection{UC01}
Một \textbf{${word}} & 5\% \\\hline`;
  const changes = compare(text("hai"), text("ba"), true);
  expect(changes.map((change) => change.parts.map((part) => part.text).join(""))).toEqual(["UC01", "Một haiba | 5%"]);
});
