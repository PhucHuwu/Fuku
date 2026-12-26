// A document that the user orders with a few clicks, as a message for the AI.
import { t } from "./i18n";
import type { Skill } from "./api";
import { kindOf, oneLine, splitName } from "./logic";

/** What the files are called that a document can become. */
export const FORMATS: Record<string, string> = { ".docx": "Word", ".pdf": "PDF", ".xlsx": "Excel", ".pptx": "PowerPoint" };

export type Detail = "short" | "usual" | "long";
/** What the user chooses, what that means, and what the AI is told. */
export const DETAILS: Record<Detail, [name: string, about: string, told: string]> = {
  short: [t("Gọn"), t("Chỉ các mục cần nhất, mỗi ý một câu"), t("Viết gọn: chỉ các mục cần nhất, mỗi ý một câu")],
  usual: [t("Vừa"), t("Theo hướng dẫn của skill"), ""],
  long: [t("Chi tiết"), t("Đủ mọi mục, có ngoại lệ và ví dụ"), t("Viết chi tiết: đủ mọi mục của skill, nêu cả ngoại lệ và ví dụ")],
};

export type Order = {
  skill: Skill;
  /** What it is about. Nothing means the whole project. */
  about: string;
  name: string;
  /** Files of the project, by their paths. */
  files: string[];
  /** Documents that were written in Fuku. */
  documents: string[];
  /** The AI must not use anything else. */
  only: boolean;
  detail: Detail;
  wishes: string;
  /** The user wants to see the outline first. */
  outline: boolean;
};

export function orderText({ skill, about, name, files, documents, only, detail, wishes, outline }: Order): string {
  const sources = [...documents.map((one) => `"${one}"`), ...(files.length > 0 ? [files.length > 1 ? t("các file đính kèm") : t("file đính kèm")] : [])];
  const lines = [
    t("Tên tài liệu: {0}", name),
    sources.length > 0 && `${only ? t("Chỉ dựa trên") : t("Dựa trên")} ${sources.join(", ")}`,
    DETAILS[detail][2],
    wishes.trim() && t("Yêu cầu thêm: {0}", oneLine(wishes)),
    outline && t("Đưa dàn ý cho tôi duyệt trước khi viết"),
  ];
  const what = about.trim() ? `${skill.title}: ${oneLine(about)}` : t("{0} cho dự án này", skill.title);
  return [what, ...lines.filter(Boolean).map((line) => `- ${line}`)].join("\n");
}

/** The skills that make a document. Those of the user come first, as nobody knows what they make. */
export const makers = (skills: Skill[]) => [...skills.filter(({ own }) => own), ...skills.filter(({ own, output }) => !own && output.length > 0)];

/** Names of the files that a skill can make, the usual one first. What Word can hold can be a PDF, too. */
export function filesOf({ title, output }: Skill, professional: boolean): string[] {
  const names = output.length > 0 ? output : [".docx", ".xlsx", ".pptx"].map((end) => clean(title) + end);
  return names.flatMap((name) => {
    if (!name.endsWith(".docx")) return [name];
    const pdf = name.replace(/docx$/, "pdf");
    return professional ? [pdf, name] : [name, pdf];
  });
}

/** Without what Windows does not allow in the name of a file. */
export const clean = (name: string) => name.replace(/[\\/:*?"<>|]/g, "").trimStart();

/** The name, with a number when there is such a document already. */
export function freeName(name: string, taken: string[]): string {
  const known = new Set(taken.map((one) => one.toLowerCase()));
  const [stem, end] = splitName(name);
  let free = name;
  for (let count = 2; known.has(free.toLowerCase()); count++) free = `${stem} ${count}${end}`;
  return free;
}

/** Files that people write come before pictures, and those before the code. */
const RANKS = ["word", "sheet", "pdf", "slides", "other", "picture", "code"];
const rank = (path: string) => RANKS.indexOf(kindOf(path));

export const bySense = (paths: string[]) => paths.toSorted((a, b) => rank(a) - rank(b) || a.localeCompare(b, "vi", { numeric: true }));
