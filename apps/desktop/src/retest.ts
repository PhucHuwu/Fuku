// Which tests to run again after a change: the reasons in words, and what the user has chosen differently.
import { t } from "./i18n";
import type { Candidate, Proposal, Reason, RunChoice, RunListing, Since, Baseline, Touched } from "./api";
import { fold } from "./logic";
import { keyOf, openIn } from "./runs";

const WORDS: Record<Reason["cause"], (reason: Reason) => string> = {
  failed: ({ id, other }) => (other ? t("Fail ở {0} ({1})", id, other) : t("Fail ở {0}", id)),
  blocked: ({ id }) => t("Blocked ở {0}", id),
  open: ({ id }) => t("Chưa chạy ở {0}", id),
  new: () => t("Test mới"),
  reworded: () => t("Nội dung test đã đổi"),
  named: ({ id }) => t("{0} bị ảnh hưởng", id),
  changed: ({ id }) => t("{0} đã đổi", id),
  added: ({ id }) => t("{0} là yêu cầu mới", id),
  related: ({ id, other }) => t("{0} dựa vào {1}", id, other),
  covered: ({ id, other }) => t("{0} đã có {1} đại diện", id, other),
  gone: ({ id }) => t("{0} không còn, nên sửa hoặc bỏ test này", id),
  judged: ({ id }) => id,
};

export const reasonsText = (why: Reason[]) => why.map((reason) => WORDS[reason.cause](reason)).join(" · ");

/** Tests that the user has put in or taken out, by their keys. */
export type Picked = Readonly<Record<string, boolean>>;

/** Places of tests move with the next version of a document, so a choice is only good for the version that it was made in. */
export const key = ({ document, version, at }: Candidate) => `${version} ${keyOf(document, at)}`;

export const isChosen = (test: Candidate, picked: Picked) => picked[key(test)] ?? test.chosen;

/** Changes some tests. What is as Fuku proposes it is not kept, so that it follows a later proposal. */
export function pick(picked: Picked, tests: Candidate[], on: boolean): Picked {
  const next: Record<string, boolean> = { ...picked };
  for (const test of tests) {
    if (test.chosen === on) delete next[key(test)];
    else next[key(test)] = on;
  }
  return next;
}

/** The chosen tests for a new run, with the reasons of Fuku. */
export function choiceOf({ since, tests }: Proposal, picked: Picked): { choice: RunChoice; count: number } {
  const chosen = tests.filter((test) => isChosen(test, picked));
  const documents = [...new Set(chosen.map(({ document }) => document))].map((document) => {
    const own = chosen.filter((test) => test.document === document);
    return { document, version: own[0]!.version, at: own.map(({ at }) => at), why: own.map(({ why }) => why) };
  });
  return { choice: { changes: [since, documents] }, count: chosen.length };
}

/** What a proposal is compared with at first: the last run with a result, or else the newest baseline. */
export function firstSince(runs: RunListing[], baselines: Baseline[]): Since | null {
  const run = runs.find(({ counts }) => openIn(counts) < counts.all);
  if (run) return { run: run.id };
  return baselines[0] ? { baseline: baselines[0].id } : null;
}

export const fitsWords = (words: string) => {
  const wanted = fold(words).split(/\s+/).filter(Boolean);
  return (...texts: string[]) => wanted.every((word) => fold(texts.join(" ")).includes(word));
};

/** Changed requirements that should have a test and have none. */
export const uncovered = (touched: Touched[]) => touched.filter(({ testable, tests, through }) => testable && tests === 0 && through.length === 0);

const MOST = 20;

const listed = (names: string[]) => (names.length > MOST ? t("{0} và {1} mã nữa", names.slice(0, MOST).join(", "), names.length - MOST) : names.join(", "));

/** Asks to correct tests before they are run. */
export function correctText(tests: Candidate[]): string {
  const ids = [...new Set(tests.flatMap(({ late }) => late))];
  const names = tests.map(({ id, title }) => id || title);
  const documents = [...new Set(tests.map(({ document }) => document))];
  return t(
    "{0} đã đổi sau khi các test này được viết: {1} (trong {2}). Đọc yêu cầu như bây giờ rồi sửa những test không còn đúng. Test nào vẫn đúng thì xác nhận. Cuối cùng kể cho tôi đã sửa gì.",
    listed(ids),
    listed(names),
    documents.join(", "),
  );
}

export const writeText = (touched: Touched[]) => t("Viết test case cho các yêu cầu vừa đổi mà chưa có test: {0}", listed(touched.map(({ id }) => id)));

/** Hands the choice to the AI, which can read what the change means. */
export function judgeText(since: string, named: string[]): string {
  const parts = [since ? t("Chọn test cần chạy lại vì những thay đổi từ “{0}”.", since) : t("Chọn test cần chạy lại.")];
  if (named.length > 0) parts.push(t("Các yêu cầu bị ảnh hưởng: {0}.", listed(named)));
  return parts.join(" ");
}
