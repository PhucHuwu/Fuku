import { expect, test } from "vitest";
import type { Checked, Matter } from "./api";
import { fixable, fixText, sorted, verdict } from "./ready";

const checked = (matter: Matter, serious: boolean, texts: string[], more: Partial<Checked> = {}): Checked => ({
  matter,
  serious,
  possible: true,
  findings: texts.map((text) => ({ text, said: text, place: "", id: "", quote: "", accepted: false })),
  ...more,
});

test("a document is ready when nothing is left that a reader would stumble over", () => {
  const lost = checked("lost", true, ["UC09"]);
  const unclear = checked("unclear", false, ["UC01: nhanh"]);
  const tests = checked("untested", false, [], { possible: false });
  expect(verdict(sorted([lost, unclear])).tone).toBe("bad");
  expect(verdict(sorted([unclear])).tone).toBe("fair");
  const all = sorted([checked("lost", true, []), tests]);
  expect(verdict(all).tone).toBe("good");
  // What could not be checked is not called fine.
  expect([all.fine.length, all.skipped]).toEqual([1, [tests]]);
});

test("what the user has accepted does not count, but is not forgotten", () => {
  const lost = checked("lost", true, ["UC09"]);
  lost.findings[0]!.accepted = true;
  const all = sorted([lost]);
  expect([verdict(all).tone, all.accepted]).toEqual(["good", 1]);
});

test("the AI is asked for what it can correct, and only for what is open", () => {
  const empty = checked("empty", true, ["UC02 | ", "UC03 | "]);
  empty.findings[0]!.accepted = true;
  empty.findings[1]!.place = "2. Yêu cầu";
  const many = checked(
    "lost",
    true,
    Array.from({ length: 23 }, (_, at) => `UC${at}`),
  );
  const text = fixText("SRS.docx", [empty, many]);
  expect(text).toContain("Dòng bảng có ô trống:\n- UC03 |  (mục 2. Yêu cầu)\n");
  expect(text).not.toContain("UC02 |");
  expect(text).toContain("- UC19\n- và 3 chỗ nữa");
  expect([empty, checked("question", true, [""]), checked("conflict", true, [""])].map(fixable)).toEqual([true, false, false]);
});
