// Questions about a project: what the user has answered, what the customer gets, and what has come back.
import { t } from "./i18n";
import { api, type Answered, type Asked, type Posed, type Reply } from "./api";
import { choicesOf, day, oneLine, type Decided } from "./logic";
import { answerers, answers, giveAnswer, placeOf } from "./unfinished";

/** An answer that waits to be sent. The same question can be in several documents, and is answered in the first one. */
export function givenTo(folder: string, { documents, text }: Asked): { answer: string; by: string | null } {
  const place = placeOf(folder, documents[0]!);
  return { answer: answers.of(place)?.[text] ?? "", by: answerers.of(place)?.[text] ?? null };
}

export const give = (folder: string, { documents, text }: Asked, answer: string, by: string | null = null) =>
  giveAnswer(placeOf(folder, documents[0]!), text, answer, by);

/** The questions that have an answer now. */
export function decidedOf(folder: string, open: Asked[]): Decided[] {
  return open.flatMap((asked) => {
    const { answer, by } = givenTo(folder, asked);
    return answer.trim() ? [{ point: asked, documents: asked.documents, answer, by: by ?? undefined }] : [];
  });
}

/** Writes down what was decided. The project keeps it when the question is gone from the document. */
export const keepDecided = (folder: string, decided: Decided[]) =>
  api.keepAnswers(
    folder,
    decided.map(({ point, documents, answer, by }) => ({ question: point.text, answer: answer.trim(), by: by ?? null, documents, place: point.place, time: 0 })),
  );

/** Answers several questions at once. Returns what takes it back. */
export function giveAll(folder: string, given: { asked: Asked; answer: string; by?: string | null }[]): () => void {
  const before = given.map(({ asked }) => ({ asked, ...givenTo(folder, asked) }));
  for (const { asked, answer, by } of given) give(folder, asked, answer, by);
  return () => {
    for (const { asked, answer, by } of before) give(folder, asked, answer, by);
  };
}

/** Answers from a file, with the questions that they are for. */
export const matched = (open: Asked[], replies: Reply[]) =>
  replies.flatMap(({ question, answer, by }) => {
    const asked = open.find(({ text }) => text === question);
    return asked ? [{ asked, answer, by }] : [];
  });

/** How the customer is asked. What the agent has assumed is no question yet. */
export function posed(asked: Asked, { answer, by }: { answer: string; by: string | null }): Posed {
  const { text, options, proposal, remark, documents, place } = asked;
  return {
    question: remark ? t("Nhờ xác nhận: {0}", text) : text,
    options,
    choices: remark ? ["Đúng", "Không đúng"] : choicesOf(asked).choices,
    proposal,
    answer,
    by,
    documents,
    place,
    date: null,
  };
}

/** An answer as the customer sees it in the record. */
export const recorded = ({ question, answer, by, documents, place, time }: Answered): Posed => ({
  question,
  options: [],
  choices: [],
  proposal: null,
  answer,
  by,
  documents,
  place,
  date: day(time),
});

/** Names of people for a sentence. Many are only counted. */
export const people = (names: (string | null | undefined)[]): string => {
  const all = [...new Set(names.flatMap((name) => name ?? []))];
  return all.length > 2 ? t("{0} người", all.length) : all.join(t(" và "));
};

/** Asks the agent about answers to something that no document has asked. */
export function unaskedText(replies: Reply[]): string {
  const list = replies.map(({ question, answer, by }, index) => `${index + 1}. “${oneLine(question)}” → ${oneLine(answer)}${by ? t(" ({0} trả lời)", by) : ""}`);
  return t("Khách trả lời thêm các câu sau, tài liệu chưa có câu nào hỏi như vậy:\n{0}\nHãy xem câu nào ảnh hưởng tới tài liệu nào rồi cập nhật.", list.join("\n"));
}
