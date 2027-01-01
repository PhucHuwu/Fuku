// Places that disagree: what the user has decided about them, and how the agent hears of it.
import { t } from "./i18n";
import { api, type Conflict, type Side } from "./api";
import { fileName, fold, oneLine } from "./logic";
import { answers, giveAnswer, placeOf } from "./unfinished";

/** No document has such a name. */
const placeIn = (folder: string) => placeOf(folder, "\nconflicts");

/** What the user has decided and not sent yet. */
export const decisionOn = (folder: string, { id }: Conflict) => answers.of(placeIn(folder))?.[id] ?? "";
export const decide = (folder: string, { id }: Conflict, decision: string) => giveAnswer(placeIn(folder), String(id), decision);

/** The decision that one source is right. */
export const followed = ({ source, says }: Side) => t("{0}, theo {1}", says, fileName(source));

/** The numbers of two sides that differ, for where there is no room for all. "30 minutes" and "30 minutes (BR04)" are the same. */
export function pairOf(sides: Side[]): number[] {
  const says = sides.map(({ says }) => fold(says));
  const other = says.findIndex((one) => !one.startsWith(says[0]!) && !says[0]!.startsWith(one));
  return [0, Math.max(other, 1)];
}

export type Settled = { conflict: Conflict; decision: string };
export const settledOf = (folder: string, open: Conflict[]): Settled[] =>
  open.flatMap((conflict) => {
    const decision = decisionOn(folder, conflict).trim();
    return decision ? [{ conflict, decision }] : [];
  });

/** Tells the agent what is right, so that it corrects the documents. */
export function settledText(settled: Settled[]): string {
  const lists = settled.map(({ conflict: { about, sides }, decision }, index) =>
    [`${index + 1}. ${about} → ${oneLine(decision)}`, ...sides.map(({ source, quote }) => `   - ${source}: “${oneLine(quote)}”`)].join("\n"),
  );
  return t(
    "Tôi đã chốt các chỗ nguồn nói khác nhau:\n{0}\nHãy sửa các tài liệu viết trong Fuku cho khớp, kể cả những chỗ khác nhắc tới cùng điều đó. File gốc của dự án thì đừng sửa, chỉ kể cho tôi file nào còn nói khác và cần sửa thành gì.",
    lists.join("\n"),
  );
}

/** Keeps the decisions, also among the answers of the project, which the agent reads before it writes. */
export async function keepSettled(folder: string, settled: Settled[]) {
  await api.settleConflicts(
    folder,
    settled.map(({ conflict: { id }, decision }) => ({ id, stand: "settled", decision })),
  );
  const documents = ({ sides, spots }: Conflict) => [...new Set(sides.filter((_, at) => spots[at]?.document).map(({ source }) => source))];
  await api.keepAnswers(
    folder,
    settled.map(({ conflict, decision }) => ({
      question: `${conflict.about}: ${conflict.sides.map(({ source, says }) => `${says} (${fileName(source)})`).join(" / ")}`,
      answer: decision,
      by: null,
      documents: documents(conflict),
      place: "",
      time: 0,
    })),
  );
  for (const { conflict } of settled) decide(folder, conflict, "");
}

/** For an email to whoever has to decide. */
export const toldText = ({ about, effect, sides, proposal }: Conflict) =>
  [
    about,
    ...(effect ? [effect] : []),
    ...sides.map(({ source, says, quote }) => `- ${fileName(source)}: ${says} (“${oneLine(quote)}”)`),
    ...(proposal ? [t("Đề xuất: {0}", proposal)] : []),
  ].join("\n");
