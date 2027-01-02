import { expect, test } from "vitest";
import type { Mark, Test } from "./api";
import { blank, countsOf, fitting, grouped, keyOf, nextOpen, picked, placesOf, prioritiesOf, told } from "./runs";

const one = (id: string, mark: Mark | null = null, more: Partial<Test> = {}): Test => ({
  id,
  group: ["Đặt lịch"],
  title: `Test ${id}`,
  about: "FR-01",
  before: "",
  steps: [],
  priority: "Cao",
  document: "Test case.xlsx",
  outcome: mark && blank(mark),
  why: [],
  earlier: null,
  ...more,
});

test("the next test is one without a result, first below and then above", () => {
  const tests = [one("1"), one("2", "passed"), one("3"), one("4", "failed")];
  expect([nextOpen(tests, 0), nextOpen(tests, 1), nextOpen(tests, 2), nextOpen(tests, 3)]).toEqual([2, 2, 0, 0]);
  expect(nextOpen([one("1"), one("2", "passed")], 0)).toBe(null);
});

test("a run tells everything that is not passed as well", () => {
  const tests = [one("1", "passed"), one("2", "failed"), one("3"), one("4", "skipped")];
  expect(told(countsOf(tests))).toBe("1 Pass · 1 Fail · 1 Skip · 1 chưa chạy");
  expect(placesOf(tests, ["failed", "open"])).toEqual([1, 2]);
});

test("tests are found by their result and their words", () => {
  const tests = [one("TC_01", "passed"), one("TC_02", null, { group: ["Hủy lịch"] }), one("TC_03")];
  const names = (groups: ReturnType<typeof grouped>) => groups.map(({ name, items }) => [name, ...items.map(({ at }) => at)]);
  expect(names(grouped(tests))).toEqual([
    ["Đặt lịch", 0, 2],
    ["Hủy lịch", 1],
  ]);
  expect(names(grouped(tests, fitting("open", "")))).toEqual([
    ["Hủy lịch", 1],
    ["Đặt lịch", 2],
  ]);
  expect(names(grouped(tests, fitting("all", "huy tc_02")))).toEqual([["Hủy lịch", 1]]);
});

test("a new run has the chosen tests of the chosen priority", () => {
  const testable = [{ document: "A.xlsx", version: 3, tests: [one("1"), one("2", null, { priority: "Thấp" }), one("3")] }];
  expect(prioritiesOf(testable)).toEqual(["Cao", "Thấp"]);
  const chosen = new Set([0, 1].map((at) => keyOf("A.xlsx", at)));
  expect(picked(testable, chosen, "")).toEqual({ choice: { documents: [{ document: "A.xlsx", version: 3, at: [0, 1] }] }, count: 2 });
  expect(picked(testable, chosen, "Cao").count).toBe(1);
  expect(picked(testable, new Set(), "")).toEqual({ choice: { documents: [] }, count: 0 });
});
