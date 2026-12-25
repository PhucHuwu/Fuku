import { expect, test } from "vitest";
import type { Section } from "./api";
import { added, approval, canShift, endOf, isChanged, moved, nextPlace, numbersOf, partName, placesFor, rowsOf, shifted, toggled } from "./outline";

const section = (title: string, level: number, note = ""): Section => ({ title, level, note });
const SECTIONS = [
  section("Giới thiệu", 1, "vì sao"),
  section("Mục đích", 2),
  section("Phạm vi", 2),
  section("Yêu cầu", 1),
  section("Đặt lịch", 2),
  section("Màn hình", 3),
  section("Phụ lục", 1),
];
const rows = rowsOf(SECTIONS);
const names = (all: { title: string }[]) => all.map(({ title }) => title).join(" ");

test("sections are numbered like headings, without those that are left out", () => {
  expect(numbersOf(rows)).toEqual(["1", "1.1", "1.2", "2", "2.1", "2.1.1", "3"]);
  expect(numbersOf(toggled(rows, 1))).toEqual(["1", "", "1.1", "2", "2.1", "2.1.1", "3"]);
  expect(numbersOf(toggled(rows, 0))).toEqual(["", "", "", "1", "1.1", "1.1.1", "2"]);
});

test("a section is left out with what is below it, and taken back with what is above it", () => {
  const without = toggled(rows, 3);
  expect(without.filter(({ out }) => out).map(({ title }) => title)).toEqual(["Yêu cầu", "Đặt lịch", "Màn hình"]);
  expect(toggled(without, 3).some(({ out }) => out)).toBe(false);
  expect(toggled(without, 5).some(({ out }) => out)).toBe(false);
  const back = toggled(without, 4);
  expect(back.some(({ out }) => out)).toBe(false);
  // What was not there before stays out.
  const more = toggled(toggled(rowsOf([section("A", 1), section("B", 2), section("C", 2)]), 0), 1);
  expect(more.map(({ out }) => out)).toEqual([false, false, true]);
});

test("a section only goes where it belongs to something, and takes along what is below it", () => {
  expect(endOf(rows, 3)).toBe(6);
  expect(placesFor(rows, 3)).toEqual([0, 3, 6, 7]);
  expect(names(moved(rows, 3, 0))).toBe("Yêu cầu Đặt lịch Màn hình Giới thiệu Mục đích Phạm vi Phụ lục");
  expect(names(moved(rows, 0, 7))).toBe("Yêu cầu Đặt lịch Màn hình Phụ lục Giới thiệu Mục đích Phạm vi");
  expect(moved(rows, 3, 3)).toBe(rows);
  expect(moved(rows, 3, 6)).toBe(rows);
  // Not before the first chapter, and not between "Đặt lịch" and its own part.
  expect(placesFor(rows, 1)).toEqual([1, 2, 3, 4, 6, 7]);
  expect(placesFor(rows, 5)).toEqual([2, 3, 5, 6]);
  for (let from = 0; from < rows.length; from++) {
    for (const to of placesFor(rows, from)) {
      const levels = moved(rows, from, to).map(({ level }) => level);
      expect(levels.every((level, at) => level <= (levels[at - 1] ?? 0) + 1)).toBe(true);
    }
  }
});

test("the keys move a section by one place", () => {
  expect(nextPlace(rows, 3, false)).toBe(0);
  expect(nextPlace(rows, 3, true)).toBe(7);
  expect(nextPlace(rows, 0, false)).toBeNull();
  expect(nextPlace(rows, 6, true)).toBeNull();
  expect(nextPlace(rows, 1, false)).toBeNull();
  expect(names(moved(rows, 2, nextPlace(rows, 2, true)!))).toBe("Giới thiệu Mục đích Yêu cầu Phạm vi Đặt lịch Màn hình Phụ lục");
});

test("a section becomes a part of the one above it, and the other way round", () => {
  expect([0, 1, 2, 3, 4, 5, 6].filter((at) => canShift(rows, at, 1))).toEqual([2, 6]);
  expect([0, 1, 2, 3, 4, 5, 6].filter((at) => canShift(rows, at, -1))).toEqual([1, 2, 4, 5]);
  expect(numbersOf(shifted(rows, 6, 1))).toEqual(["1", "1.1", "1.2", "2", "2.1", "2.1.1", "2.2"]);
  // What followed it now belongs to it.
  expect(numbersOf(shifted(rows, 1, -1))).toEqual(["1", "2", "2.1", "3", "3.1", "3.1.1", "4"]);
  expect(shifted(rows, 4, -1).map(({ level }) => level)).toEqual([1, 2, 2, 1, 1, 2, 1]);
});

test("a new section stands below the one that it was added to", () => {
  const more = added(rows, 0);
  expect(more[3]).toEqual({ id: 7, title: "", level: 1, note: "", out: false });
  expect(added(rows, 4, true)[6]).toMatchObject({ level: 3, title: "" });
  expect(added([], -1)).toEqual([{ id: 0, title: "", level: 1, note: "", out: false }]);
});

test("the outline is only sent back when it has changed", () => {
  expect(approval("SRS.docx", SECTIONS, rows)).toBe("Viết SRS.docx theo dàn ý này.");
  expect(isChanged(SECTIONS, added(rows, 0))).toBe(false);
  const changed = toggled(rows, 5).map((row) => (row.id === 2 ? { ...row, title: " Phạm vi dự án ", note: "chỉ web" } : row));
  expect(approval("SRS.docx", SECTIONS, moved(changed, 6, 0))).toBe(
    "Viết SRS.docx theo dàn ý tôi đã sửa:\n1. Phụ lục\n2. Giới thiệu: vì sao\n  2.1 Mục đích\n  2.2 Phạm vi dự án: chỉ web\n3. Yêu cầu\n  3.1 Đặt lịch",
  );
  expect(["a.xlsx", "a.PPTX", "a.docx", "a.pdf"].map(partName)).toEqual(["sheet", "slide", "mục", "mục"]);
});
