// Test runs: what was marked, what is left, and which tests a new run has.
import { t } from "./i18n";
import type { Mark, Outcome, RunChoice, RunCounts, Severity, Test, Testable, Wording } from "./api";
import { fold } from "./logic";
import type { IconName } from "./ui";

/** Testers know these words in English. The keys are for somebody who marks many tests in a row. */
export const MARKS: Record<Mark, { name: string; icon: IconName; key: string; about: string }> = {
  passed: { name: "Pass", icon: "check", key: "P", about: t("Đúng kết quả mong đợi") },
  failed: { name: "Fail", icon: "close", key: "F", about: t("Sai kết quả mong đợi") },
  blocked: { name: "Blocked", icon: "blocked", key: "B", about: t("Bị vướng, chưa chạy được") },
  skipped: { name: "Skip", icon: "skip", key: "S", about: t("Không chạy trong lần này") },
};
export const ALL_MARKS = Object.keys(MARKS) as Mark[];

export const SEVERITIES: Record<Severity, string> = {
  critical: t("Nghiêm trọng"),
  high: t("Cao"),
  medium: t("Trung bình"),
  low: t("Thấp"),
};

export const blank = (mark: Mark): Outcome => ({ mark, actual: "", step: null, severity: mark === "failed" ? "medium" : null, pictures: [], bug: "", time: 0 });

export const openIn = ({ all, passed, failed, blocked, skipped }: RunCounts) => all - passed - failed - blocked - skipped;

export function countsOf(tests: { outcome: Outcome | null }[]): RunCounts {
  const counts = { all: tests.length, passed: 0, failed: 0, blocked: 0, skipped: 0 };
  for (const { outcome } of tests) if (outcome) counts[outcome.mark]++;
  return counts;
}

/** What a run has come to, in a few words. Nothing is left out that would make it look better than it is. */
export function told(counts: RunCounts): string {
  const open = openIn(counts);
  const parts = ALL_MARKS.filter((mark) => counts[mark] > 0).map((mark) => `${counts[mark]} ${MARKS[mark].name}`);
  if (open > 0) parts.push(t("{0} chưa chạy", open));
  return parts.join(" · ");
}

/** The next test without a result, after the one at hand and then from the beginning. */
export function nextOpen(tests: { outcome: Outcome | null }[], at: number): number | null {
  const open = tests.flatMap(({ outcome }, place) => (outcome ? [] : [place]));
  return open.find((place) => place > at) ?? open.find((place) => place !== at) ?? null;
}

export type Filter = "all" | "open" | Mark;
export type Group<T> = { name: string; items: { at: number; test: T }[] };

/** Tests under the names of their chapters, in their order. */
export function grouped<T extends Wording>(tests: T[], fits: (test: T) => boolean = () => true): Group<T>[] {
  const groups: Group<T>[] = [];
  tests.forEach((test, at) => {
    if (!fits(test)) return;
    const name = test.group[0] ?? "";
    const known = groups.find((group) => group.name === name);
    if (known) known.items.push({ at, test });
    else groups.push({ name, items: [{ at, test }] });
  });
  return groups;
}

export function fitting(filter: Filter, words: string): (test: Test) => boolean {
  const wanted = fold(words).split(/\s+/).filter(Boolean);
  return ({ id, title, group, about, outcome }) => {
    if (filter === "open" ? outcome : filter !== "all" && outcome?.mark !== filter) return false;
    const text = fold([id, title, about, outcome?.bug ?? "", ...group].join(" "));
    return wanted.every((word) => text.includes(word));
  };
}

/** A test of a document in the form for a new run. */
export const keyOf = (document: string, at: number) => `${document}\n${at}`;

/** The chosen tests, unless the priority leaves them out. */
export function picked(testable: Testable[], chosen: ReadonlySet<string>, priority: string): { choice: RunChoice; count: number } {
  const documents = testable
    .map(({ document, version, tests }) => ({
      document,
      version,
      at: tests.flatMap((test, at) => (chosen.has(keyOf(document, at)) && (!priority || test.priority === priority) ? [at] : [])),
    }))
    .filter(({ at }) => at.length > 0);
  return { choice: { documents }, count: documents.reduce((sum, { at }) => sum + at.length, 0) };
}

export const prioritiesOf = (testable: Testable[]) => [...new Set(testable.flatMap(({ tests }) => tests.map(({ priority }) => priority)).filter(Boolean))];

/** The places of tests to run once more. */
export const placesOf = (tests: { outcome: Outcome | null }[], marks: (Mark | "open")[]) =>
  tests.flatMap(({ outcome }, at) => (marks.includes(outcome?.mark ?? "open") ? [at] : []));
