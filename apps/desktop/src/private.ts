// Files and folders that the AI must not see. The core knows them as patterns with `*`, the user as words.
import { t } from "./i18n";

export type How = "part" | "whole" | "end";
export const HOWS: [How, string][] = [
  ["part", t("Tên có chữ")],
  ["whole", t("Đúng tên")],
  ["end", t("Đuôi file")],
];

/** Whoever knows what `*` stands for can still write it. */
export function patternOf(how: How, typed: string): string {
  const name = typed.trim();
  if (!name || name.includes("*")) return name;
  if (how === "end") return `*.${name.replace(/^\.+/, "")}`;
  return how === "part" ? `*${name}*` : name;
}

const FORMS: [RegExp, (name: string) => string][] = [
  [/^\*(\.[^*./]+)$/, (end) => t("Mọi file đuôi {0}", end)],
  [/^\*([^*]+)\*$/, (part) => t("Mọi tên có “{0}”", part)],
  [/^([^*]+)\*$/, (start) => t("Mọi tên bắt đầu bằng “{0}”", start)],
  [/^([^*]+)$/, (name) => t("Đúng tên “{0}”", name)],
];

export function meaningOf(pattern: string): string {
  for (const [form, say] of FORMS) {
    const name = form.exec(pattern)?.[1];
    if (name) return say(name);
  }
  return t("Mọi tên có dạng “{0}”, trong đó * là chữ bất kỳ", pattern);
}

/** Names that many projects have reason to keep to themselves. */
export const USUAL: { name: string; patterns: string[] }[] = [
  ...[t("*hợp đồng*"), t("*lương*"), t("*mật khẩu*")].map((pattern) => ({ name: meaningOf(pattern), patterns: [pattern] })),
  { name: t("Mọi file đuôi {0}", ".key, .pem"), patterns: ["*.key", "*.pem"] },
];
