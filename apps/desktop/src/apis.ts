// What the description of an API says about a field, in words, and where its lines are shown.
import type { ApiFile, ApiCall, ApiContent, ApiField, ApiRules } from "./api";
import { t } from "./i18n";

type Limits = { both: (least: string, most: string) => string; least: (least: string) => string; most: (most: string) => string };

const between = ({ both, least, most }: Limits, from = "", to = "") => (from && to ? both(from, to) : from ? least(from) : to ? most(to) : "");

/** The limits of a field, as a list of short phrases. */
export function limitsOf(rules: ApiRules): string[] {
  const { min, max, above, below, shortest, longest, fewest, most, step, pattern, values = [] } = rules;
  const phrases = [
    between({ both: (a, b) => t("từ {0} đến {1}", a, b), least: (a) => t("từ {0} trở lên", a), most: (b) => t("không quá {0}", b) }, min, max),
    above && t("lớn hơn {0}", above),
    below && t("nhỏ hơn {0}", below),
    between(
      { both: (a, b) => t("{0} đến {1} ký tự", a, b), least: (a) => t("ít nhất {0} ký tự", a), most: (b) => t("tối đa {0} ký tự", b) },
      // Any text has as many.
      shortest === "0" ? "" : shortest,
      longest,
    ),
    between(
      { both: (a, b) => t("{0} đến {1} phần tử", a, b), least: (a) => t("ít nhất {0} phần tử", a), most: (b) => t("tối đa {0} phần tử", b) },
      fewest === "0" ? "" : fewest,
      most,
    ),
    step && t("bội số của {0}", step),
    values.length > 0 && t("một trong các giá trị: {0}", values.join(", ")),
    pattern && t("đúng mẫu {0}", pattern),
    rules.unique && t("không trùng nhau"),
    rules.nullable && t("có thể là null"),
    rules.default && t("mặc định {0}", rules.default),
  ];
  return phrases.filter((phrase): phrase is string => Boolean(phrase));
}

/** The name of a field without the way to it, and how deep it lies. */
export function stepOf(name: string): { name: string; depth: number } {
  const parts = name.replace(/^(\[\])+\.?/, "").split(".");
  return { name: parts.at(-1)!.replace(/(\[\])+$/, ""), depth: parts.length - 1 };
}

// Lines of other files are not those of this one.
const linesOf = (fields: ApiField[]) => fields.filter((field) => !field.file).map((field) => field.line);
const inside = (contents: ApiContent[]) => contents.flatMap(({ fields }) => linesOf(fields));

/** The call that some lines of the file are about: the one that stands there, or one that uses what stands there. */
export function callAt({ calls }: ApiFile, [first, last]: [number, number]): number {
  const there = calls.findIndex((call) => !call.file && call.first <= last && call.last >= first);
  if (there >= 0) return there;
  const uses = ({ inputs, body, answers }: ApiCall) => [
    ...linesOf(inputs),
    ...inside(body),
    ...answers.flatMap(({ headers, content }) => [...linesOf(headers), ...inside(content)]),
  ];
  return calls.findIndex((call) => uses(call).some((line) => line >= first && line <= last));
}

/** The calls that have all words in their path, name or group. */
export function found(calls: ApiCall[], words: string): ApiCall[] {
  const plain = (text: string) => text.normalize("NFD").replace(/\p{M}/gu, "").replace(/đ/gi, "d").toLowerCase();
  const wanted = plain(words).split(/\s+/).filter(Boolean);
  return calls.filter(({ method, path, name, group }) => {
    const text = plain(`${method} ${path} ${name} ${group}`);
    return wanted.every((word) => text.includes(word));
  });
}
