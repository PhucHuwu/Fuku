import { expect, test } from "vitest";
import type { Link, Quality, Traced } from "./api";
import { fitting } from "./screens/Terms";
import { clearText, isUntested, kindOfId, looseText, remarksText, staleText, testsText, tieText, updateText } from "./trace";

const subject = (id: string, name: string, document: string) => ({ id, name, document, place: null });
const link = (id: string, document: string, since: number | null = null, test = true): Link => ({ ...subject(id, `Tên ${id}`, document), test, since });
const item = (id: string, links: Link[], testable = true): Traced => ({ ...subject(id, `Tên ${id}`, "SRS.docx"), version: 3, testable, links });

const ITEMS = [item("UC01", [link("TC_01", "Test case.xlsx", 1), link("TC_02", "Test case.xlsx")]), item("UC02", []), item("BR01", [], false)];

test("the letters of an id tell its kind", () => {
  expect(["UC01", "BR-02", "TC_LOGIN_001", "NFR 1.2", "R3.1"].map(kindOfId)).toEqual(["UC", "BR", "TC_LOGIN", "NFR ", "R"]);
});

test("only what tests are written for needs one", () => {
  expect(ITEMS.filter(isUntested).map(({ id }) => id)).toEqual(["UC02"]);
});

test("a document tells what was written for old requirements, there or somewhere else", () => {
  expect(staleText("Test case.xlsx", ITEMS)).toBe("1 chỗ trong tài liệu này viết theo yêu cầu cũ");
  expect(staleText("SRS.docx", ITEMS)).toBe("Yêu cầu đã đổi, 1 chỗ ở Test case.xlsx cần xem lại");
  expect(staleText("Báo cáo.docx", ITEMS)).toBe("");
  const more = [...ITEMS, item("UC03", [link("BR09", "Quy tắc.docx", 2, false)])];
  expect(staleText("SRS.docx", more)).toBe("Yêu cầu đã đổi, 2 chỗ ở 2 tài liệu cần xem lại");
});

test("the AI is asked for exactly what is missing", () => {
  expect(testsText(ITEMS.filter(isUntested), ITEMS)).toBe(
    "Viết test case cho các yêu cầu chưa có test: UC02 trong SRS.docx. Viết tiếp vào Test case.xlsx, giữ cách chia sheet và đánh mã đang có.",
  );
  expect(updateText([ITEMS[0]!])).toContain("- UC01 trong SRS.docx đã đổi. Cần xem lại: TC_01 trong Test case.xlsx.");
  const many = Array.from({ length: 40 }, (_, at) => item(`UC${at + 1}`, []));
  expect(testsText(many, many)).toContain("UC30 và 10 mã nữa trong SRS.docx.");
  const loose = [
    { ...subject("TC_03", "Mở trang", "Test case.xlsx"), test: true, missing: [] },
    { ...subject("TC_04", "Đổi lịch", "Test case.xlsx"), test: true, missing: ["UC09"] },
  ];
  expect(loose.map(looseText)).toEqual(["Không nhắc tới yêu cầu nào", "Nhắc tới UC09, mà không tài liệu nào có"]);
  expect(tieText(loose)).toContain("chưa gắn với yêu cầu nào: TC_03 trong Test case.xlsx.\nCác chỗ sau nhắc tới mã không còn: TC_04 trong Test case.xlsx (UC09).");
});

test("the AI hears what is wrong with each requirement", () => {
  const weak: Quality = {
    ...subject("NFR01", "Tốc độ", "SRS.docx"),
    remarks: [
      { fault: "vague", words: "nhanh" },
      { fault: "unmeasured", words: "" },
    ],
  };
  expect(remarksText(weak)).toBe("“nhanh” không đo được, chưa có con số để đo");
  expect(clearText([weak])).toContain("- NFR01 trong SRS.docx: “nhanh” không đo được, chưa có con số để đo\nTheo mẫu EARS");
});

test("a term is written small within a sentence, unless it is a name", () => {
  expect(fitting("Lịch hẹn", "cuộc hẹn")).toBe("lịch hẹn");
  expect(fitting("OTP", "mã xác thực")).toBe("OTP");
  expect(fitting("Lịch hẹn", "Cuộc hẹn")).toBe("Lịch hẹn");
});
