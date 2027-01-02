import { expect, test } from "vitest";
import type { Affected, Impact } from "./api";
import { analyseText, carryOutText, groundsText, isTicked, partsOf, tick } from "./impact";

const place = (id: string, more: Partial<Affected> = {}): Affected => ({
  id,
  name: `Name ${id}`,
  document: "SRS.docx",
  place: null,
  sort: "requirement",
  within: "",
  near: true,
  why: [],
  quote: "",
  ...more,
});
const impact = (places: Affected[]): Impact => ({ places, suggested: [], phrases: [], requirements: [] });

test("what is touched directly is ticked, and files never are", () => {
  const [near, far, file] = [place("UC02"), place("TC_01", { near: false }), place("", { sort: "file" })];
  expect([near, far, file].map((one) => isTicked(one, {}))).toEqual([true, false, false]);
  const ticked = tick(tick({}, near, false), far, true);
  expect([near, far].map((one) => isTicked(one, ticked))).toEqual([false, true]);
  // Only what the user wants differently is kept.
  expect(tick(tick(ticked, near, true), far, false)).toEqual({});
});

test("only parts with something in them are shown", () => {
  const places = [place("UC02"), place("", { sort: "diagram" }), place("", { sort: "screen" }), place("TC_01", { sort: "test" })];
  expect(partsOf(places).map(({ id, count }) => [id, count])).toEqual([
    ["all", 4],
    ["requirement", 1],
    ["picture", 2],
    ["test", 1],
  ]);
});

test("the AI is told the places by document, and to leave the others", () => {
  const screen = place("", { name: "Lịch của tôi", sort: "screen", within: "Màn hình" });
  const test = place("TC_01", { document: "Test.xlsx", sort: "test" });
  const all = impact([place("UC02"), screen, test]);
  expect(carryOutText(" Hủy trước 12 giờ ", [place("UC02"), screen], all)).toBe(
    "Thực hiện thay đổi này: Hủy trước 12 giờ\nSửa các chỗ sau cho khớp:\n- SRS.docx: UC02, hình “Lịch của tôi” ở mục “Màn hình”\nĐọc từng chỗ trước khi sửa, chỗ nào vẫn đúng thì để nguyên.\nChỗ khác thì chưa sửa. Nếu thấy cũng phải đổi thì cho tôi biết.\nCuối cùng kể cho tôi đã sửa gì.",
  );
  expect(carryOutText("A", all.places, all)).not.toContain("Chỗ khác");
});

test("an analysis needs no description", () => {
  expect(analyseText("", ["UC02"], ["24 giờ"])).toBe("Phân tích ảnh hưởng nếu đổi UC02, “24 giờ”.");
  expect(analyseText("Hủy trước 12 giờ", ["UC02"], [])).toBe("Phân tích ảnh hưởng của thay đổi: Hủy trước 12 giờ\nYêu cầu sẽ đổi: UC02.");
});

test("reasons are told in words", () => {
  expect(
    groundsText([
      { tie: "names", id: "UC02", other: "" },
      { tie: "through", id: "UC03", other: "UC02" },
    ]),
  ).toBe("Nhắc tới UC02 · Nhắc tới UC03, mà UC03 dựa vào UC02");
});
