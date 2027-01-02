import { expect, test } from "vitest";
import type { Candidate, Proposal, RunListing } from "./api";
import { choiceOf, firstSince, isChosen, pick, reasonsText, uncovered } from "./retest";

const candidate = (at: number, chosen: boolean, document = "Test.xlsx"): Candidate => ({
  document,
  version: 3,
  at,
  id: `TC_${at}`,
  title: "",
  group: [],
  priority: "",
  chosen,
  why: chosen ? [{ cause: "changed", id: "UC01", other: "" }] : [],
  late: [],
  last: null,
});
const proposal = (tests: Candidate[]): Proposal => ({ since: "Đợt 1", tests, touched: [], chapters: [], files: [], requirements: [] });

test("only what differs from the proposal is kept", () => {
  const tests = [candidate(0, true), candidate(1, false)];
  const picked = pick({}, tests, true);
  expect(Object.values(picked)).toEqual([true]);
  expect(tests.every((one) => isChosen(one, picked))).toBe(true);
  expect(pick(picked, [tests[1]!], false)).toEqual({});
  const without = pick({}, [tests[0]!], false);
  expect(isChosen(tests[0]!, without)).toBe(false);
  // The next version may have another test in this place.
  expect(isChosen({ ...tests[0]!, version: 4 }, without)).toBe(true);
});

test("a run gets the chosen tests of each document with their reasons", () => {
  const tests = [candidate(0, true), candidate(1, false), candidate(0, true, "API.xlsx")];
  const { choice, count } = choiceOf(proposal(tests), pick({}, [tests[1]!], true));
  expect(count).toBe(3);
  const why = [{ cause: "changed", id: "UC01", other: "" }];
  expect(choice).toEqual({
    changes: [
      "Đợt 1",
      [
        { document: "Test.xlsx", version: 3, at: [0, 1], why: [why, []] },
        { document: "API.xlsx", version: 3, at: [0], why: [why] },
      ],
    ],
  });
});

test("a run without results is nothing to compare with", () => {
  const run = (id: string, passed: number) => ({ id, counts: { all: 2, passed, failed: 0, blocked: 0, skipped: 0 } }) as RunListing;
  const baseline = { id: "b", name: "", note: "", made: 0, documents: [] };
  expect(firstSince([run("a", 0), run("c", 1)], [baseline])).toEqual({ run: "c" });
  expect(firstSince([run("a", 0)], [baseline])).toEqual({ baseline: "b" });
  expect(firstSince([], [])).toBeNull();
});

test("reasons are told in words", () => {
  expect(
    reasonsText([
      { cause: "failed", id: "Đợt 1", other: "BUG-01" },
      { cause: "related", id: "UC02", other: "BR01" },
    ]),
  ).toBe("Fail ở Đợt 1 (BUG-01) · UC02 dựa vào BR01");
  const touched = { id: "UC09", name: "", document: "", place: null, fate: "new" as const, before: null, now: null, named: false, through: [], tests: 0, testable: true };
  expect(uncovered([touched, { ...touched, tests: 1 }, { ...touched, testable: false }])).toEqual([touched]);
});
