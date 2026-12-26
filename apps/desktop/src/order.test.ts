import { expect, test } from "vitest";
import type { Skill } from "./api";
import { bySense, clean, filesOf, freeName, makers, orderText, type Order } from "./order";

const skill = (title: string, output: string[], own = false): Skill => ({
  id: title,
  title,
  summary: "",
  description: "",
  role: "ba",
  example: "",
  output,
  instructions: "",
  own,
  source: null,
});
const srs = skill("Viết SRS", ["SRS.docx"]);
const order: Order = { skill: srs, about: "", name: "SRS.docx", files: [], documents: [], only: false, detail: "usual", wishes: "", outline: false };

test("an order becomes a message that people can read", () => {
  expect(orderText(order)).toBe("Viết SRS cho dự án này\n- Tên tài liệu: SRS.docx");
  const more: Order = {
    ...order,
    about: " chức năng\nđặt lịch ",
    files: ["a.docx", "b.pdf"],
    documents: ["User story.docx"],
    only: true,
    detail: "short",
    wishes: "Có bảng phân quyền.\nKhông cần wireframe.",
    outline: true,
  };
  expect(orderText(more)).toBe(
    [
      "Viết SRS: chức năng đặt lịch",
      "- Tên tài liệu: SRS.docx",
      '- Chỉ dựa trên "User story.docx", các file đính kèm',
      "- Viết gọn: chỉ các mục cần nhất, mỗi ý một câu",
      "- Yêu cầu thêm: Có bảng phân quyền. Không cần wireframe.",
      "- Đưa dàn ý cho tôi duyệt trước khi viết",
    ].join("\n"),
  );
  expect(orderText({ ...order, files: ["a.docx"] })).toContain("\n- Dựa trên file đính kèm");
});

test("skills that make no document are not offered, unless they are the user's", () => {
  const own = skill("SRS theo mẫu: A/B", [], true);
  expect(makers([skill("Vẽ biểu đồ", []), srs, own])).toEqual([own, srs]);
  expect(filesOf(own, false)).toEqual(["SRS theo mẫu AB.docx", "SRS theo mẫu AB.pdf", "SRS theo mẫu AB.xlsx", "SRS theo mẫu AB.pptx"]);
  expect(filesOf(srs, true)).toEqual(["SRS.pdf", "SRS.docx"]);
  expect(filesOf(skill("Viết user story", ["User story.docx", "User story.xlsx"]), false)).toEqual(["User story.docx", "User story.pdf", "User story.xlsx"]);
});

test("a new document does not take the place of another one", () => {
  expect(freeName("SRS.docx", ["Test case.xlsx"])).toBe("SRS.docx");
  expect(freeName("SRS.docx", ["srs.docx", "SRS 2.docx"])).toBe("SRS 3.docx");
  expect(clean(' Báo cáo: "vòng 1/2"?')).toBe("Báo cáo vòng 12");
});

test("documents are offered before pictures and code", () => {
  expect(bySense(["src/a.ts", "Màn hình.png", "Ghi chú.txt", "Quy định 10.pdf", "Quy định 2.pdf", "Biên bản.docx"])).toEqual([
    "Biên bản.docx",
    "Quy định 2.pdf",
    "Quy định 10.pdf",
    "Ghi chú.txt",
    "Màn hình.png",
    "src/a.ts",
  ]);
});
