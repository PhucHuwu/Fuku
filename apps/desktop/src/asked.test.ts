import { expect, test } from "vitest";
import type { Asked } from "./api";
import { decidedOf, give, giveAll, givenTo, matched, people, posed, unaskedText } from "./asked";
import { answers, moveUnfinished, placeOf } from "./unfinished";

const asked = (text: string, more: Partial<Asked> = {}): Asked => ({
  place: "Điểm cần xác nhận",
  text,
  options: [],
  proposal: null,
  remark: false,
  documents: ["SRS.docx"],
  before: null,
  ...more,
});

test("answers wait at the first document that asks", () => {
  const both = asked("Có SMS không?", { documents: ["SRS.docx", "Test case.xlsx"] });
  give("p", both, "Có", "Lan");
  expect(givenTo("p", both)).toEqual({ answer: "Có", by: "Lan" });
  expect(answers.of(placeOf("p", "Test case.xlsx"))).toBe(undefined);
  expect(decidedOf("p", [both, asked("Ai duyệt?")])).toEqual([{ point: both, documents: both.documents, answer: "Có", by: "Lan" }]);
  // The words are now those of the user.
  give("p", both, "Có, từ tháng 3");
  expect(givenTo("p", both)).toEqual({ answer: "Có, từ tháng 3", by: null });
  moveUnfinished("p", "SRS.docx", "Đặc tả.docx");
  expect(givenTo("p", both).answer).toBe("");
  expect(givenTo("p", { ...both, documents: ["Đặc tả.docx"] }).answer).toBe("Có, từ tháng 3");
});

test("answers from a file can be taken back", () => {
  const [first, second] = [asked("Ai duyệt?"), asked("Hủy trước mấy giờ?")];
  give("q", first, "Lễ tân");
  const replies = [
    { question: "Ai duyệt?", answer: "Bác sĩ", by: "Minh" },
    { question: "Hủy trước mấy giờ?", answer: "24", by: null },
    { question: "Câu đã bỏ?", answer: "Có", by: null },
  ];
  const back = giveAll("q", matched([first, second], replies));
  expect(givenTo("q", first)).toEqual({ answer: "Bác sĩ", by: "Minh" });
  expect(givenTo("q", second).answer).toBe("24");
  back();
  expect(givenTo("q", first)).toEqual({ answer: "Lễ tân", by: null });
  expect(givenTo("q", second).answer).toBe("");
});

test("the customer gets questions that can be answered without the document", () => {
  const nothing = { answer: "", by: null };
  expect(posed(asked("Đổi lịch có mất phí không?", { proposal: "Không" }), nothing)).toMatchObject({ choices: ["Không", "Có"], proposal: "Không", date: null });
  const guess = posed(asked("Khóa sau 5 lần sai", { remark: true, place: "Quy tắc · BR01" }), nothing);
  expect(guess).toMatchObject({ question: "Nhờ xác nhận: Khóa sau 5 lần sai", choices: ["Đúng", "Không đúng"] });
});

test("people are named when they are few", () => {
  expect(people(["Lan", null, "Lan", "Minh"])).toBe("Lan và Minh");
  expect(people(["Lan", "Minh", "Hà"])).toBe("3 người");
  expect(people([null, undefined])).toBe("");
  expect(unaskedText([{ question: "Có app\nkhông?", answer: "Chưa", by: "Lan" }])).toContain("1. “Có app không?” → Chưa (Lan trả lời)");
});
