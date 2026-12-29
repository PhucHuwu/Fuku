// The interface in English and Vietnamese. The Vietnamese words in the code are the keys of the English ones.
import { EN } from "./en";
import { load, save } from "./kept";
import { keyed } from "./system";

export type Language = "vi" | "en";

const NAME = "language";
export const LANGUAGES: [Language, string][] = [
  ["vi", "Tiếng Việt"],
  ["en", "English"],
];

/** Known before anything is shown, so that constants can hold words too. */
export const language: Language = load<unknown>(NAME, "vi") === "en" ? "en" : "vi";

/** For numbers and dates. English has the day before the month here as well, as in the documents. */
export const LOCALE = language === "en" ? "en-GB" : "vi-VN";

/** Everything is shown anew in the other language. What was typed and not sent is kept. */
export function speak(next: Language) {
  save(NAME, next);
  location.reload();
}

type Value = string | number;

/** Puts values into a text: `{0}`, or a word that depends on a number: `{0|is|are}`, and `{0|s}` for nothing or an s. */
export function fill(text: string, values: Value[]): string {
  return text.replace(/\{(\d)(?:\|([^{}|]*))?(?:\|([^{}|]*))?\}/g, (_, at: string, one?: string, more?: string) => {
    const value = values[Number(at)] ?? "";
    if (one === undefined) return String(value);
    const [single, several] = more === undefined ? ["", one] : [one, more];
    return String(value) === "1" ? single : several;
  });
}

/** The words in the language of the user. */
export function t(text: keyof typeof EN, ...values: Value[]): string {
  const words = keyed(language === "en" ? EN[text] : text.split("§")[0]!);
  return values.length > 0 ? fill(words, values) : words;
}
