import { expect, test } from "vitest";
import type { Entry, Skill } from "./api";
import { nextSteps } from "./next";

const skills = [
  { id: "srs", title: "Viết SRS" },
  { id: "review-requirements", title: "Rà soát tài liệu yêu cầu" },
  { id: "learn-sample", title: "Học mẫu tài liệu" },
] as Skill[];
const user = (text: string, skill: string | null = null): Entry => ({ kind: "user", text, files: [], quote: null, skill });
const tool = (action: string, target: string, ok = true): Entry => ({ kind: "tool", action, target, ok });
const agent: Entry = { kind: "agent", text: "Xong." };
const titles = (entries: Entry[]) => nextSteps(entries, skills).map(({ title }) => title);

test("what comes next depends on the skill and names the document", () => {
  const written = [user("Viết SRS", "Viết SRS"), tool("write", "SRS.docx"), agent];
  expect(nextSteps(written, skills)[2]).toEqual({ title: "Viết test case", skill: "test-cases", text: "Viết test case cho SRS.docx" });
  // Some names could be read as a pattern.
  expect(nextSteps([user("Viết SRS", "Viết SRS"), tool("write", "Giá $& $$.docx")], skills)[2]!.text).toBe("Viết test case cho Giá $& $$.docx");
  // The AI has chosen the skill.
  expect(titles([user("Viết đặc tả"), tool("skill", "Viết SRS"), tool("write", "SRS.docx"), agent])).toContain("Rà soát tài liệu");
  // A change later on is about the same document.
  expect(titles([...written, user("Sửa mục 2"), tool("edit", "SRS.docx"), agent])).toHaveLength(3);
});

test("nothing is offered after a question or a problem", () => {
  const written = [user("Viết SRS", "Viết SRS"), tool("write", "SRS.docx"), agent];
  expect(titles([...written, user("Actor là gì?"), agent])).toEqual([]);
  expect(titles([...written, { kind: "stopped" }])).toEqual([]);
  expect(titles([user("Viết SRS", "Viết SRS"), tool("write", "SRS.docx", false), agent])).toEqual([]);
  expect(titles([user("Học mẫu", "Học mẫu tài liệu"), tool("write", "Mẫu.docx"), agent])).toEqual([]);
  expect(titles([])).toEqual([]);
});

test("a review in the conversation goes on without a document", () => {
  expect(titles([user("Rà soát SRS.docx", "Rà soát tài liệu yêu cầu"), agent])).toHaveLength(2);
});
