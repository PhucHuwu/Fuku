import { expect, test } from "vitest";
import type { ConversationView, Event } from "./api";
import { ago, blocks, citationOf, documentMarks, follow, sheets, splitCitations, summary, written } from "./logic";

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
