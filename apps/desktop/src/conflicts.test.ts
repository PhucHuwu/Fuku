import { expect, test } from "vitest";
import type { Conflict } from "./api";
import { decide, decisionOn, followed, pairOf, settledOf, settledText, toldText } from "./conflicts";

const conflict = (id: number, more: Partial<Conflict> = {}): Conflict => ({
  id,
  about: "Thời gian giữ sách",
  sides: [
    { source: "nguon/email.txt", quote: "chỉ được giữ sách\n10 ngày", says: "10 ngày" },
    { source: "SRS.docx", quote: "giữ trong 14 ngày", says: "14 ngày" },
  ],
  effect: "",
  proposal: "",
  serious: false,
  stand: "open",
  decision: "",
  time: 0,
  spots: [null, null],
  ...more,
});

test("a decision waits until it is sent", () => {
  const [first, second] = [conflict(1), conflict(2)];
  decide("p", first, followed(first.sides[0]!));
  expect(decisionOn("p", first)).toBe("10 ngày, theo email.txt");
  expect(decisionOn("other", first)).toBe("");
  expect(settledOf("p", [first, second])).toEqual([{ conflict: first, decision: "10 ngày, theo email.txt" }]);
  decide("p", first, " ");
  expect(settledOf("p", [first, second])).toEqual([]);
});

test("two sides that differ are shown", () => {
  const pair = (...all: string[]) => pairOf(all.map((says) => ({ source: "a", quote: "", says })));
  expect(pair("30 phút", "30 phút (BR04)", "15 phút")).toEqual([0, 2]);
  expect(pair("10 ngày", "14 ngày", "14 ngày")).toEqual([0, 1]);
  expect(pair("Có", "Có, khi trả trước")).toEqual([0, 1]);
});

test("the agent learns what is right and where it is said otherwise", () => {
  const text = settledText([{ conflict: conflict(1), decision: "10 ngày,\nkể cả lớp 12" }]);
  expect(text).toContain("1. Thời gian giữ sách → 10 ngày, kể cả lớp 12\n   - nguon/email.txt: “chỉ được giữ sách 10 ngày”\n   - SRS.docx: “giữ trong 14 ngày”\n");
  expect(toldText(conflict(1, { effect: "Hệ thống khóa thẻ sai ngày.", proposal: "Theo email" }))).toBe(
    "Thời gian giữ sách\nHệ thống khóa thẻ sai ngày.\n- email.txt: 10 ngày (“chỉ được giữ sách 10 ngày”)\n- SRS.docx: 14 ngày (“giữ trong 14 ngày”)\nĐề xuất: Theo email",
  );
});
