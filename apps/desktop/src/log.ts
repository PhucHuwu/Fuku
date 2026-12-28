// Writes down what goes wrong in the user interface, next to what the Rust side writes. See src-tauri/src/journal.rs.
import { invoke } from "@tauri-apps/api/core";

export type Level = "ERROR" | "WARN" | "INFO" | "DEBUG";
export const LEVELS: Level[] = ["ERROR", "WARN", "INFO", "DEBUG"];

export type Line = { time: number; level: Level; from: string; text: string };

export function write(level: Level, from: string, text: string) {
  // There is nobody left to tell when this fails.
  invoke("write_log", { level, from, text }).catch(() => undefined);
}

/** WebKit leaves the message out of the stack. */
export function wordsOf(one: unknown): string {
  if (typeof one === "string") return one;
  if (!(one instanceof Error)) return JSON.stringify(one) ?? String(one);
  const stack = one.stack ?? "";
  return stack.includes(one.message) ? stack : `${one}\n${stack}`;
}

/** What goes wrong anywhere in the page is also written down. */
export function watch() {
  addEventListener("error", ({ message, error }) => write("ERROR", "page", error ? wordsOf(error) : message));
  addEventListener("unhandledrejection", ({ reason }) => write("ERROR", "page", wordsOf(reason)));
  for (const [name, level] of [
    ["warn", "WARN"],
    ["error", "ERROR"],
  ] as const) {
    const usual = console[name].bind(console);
    console[name] = (...given: unknown[]) => {
      usual(...given);
      write(level, "console", given.map(wordsOf).join(" "));
    };
  }
}

const two = (value: number, length = 2) => String(value).padStart(length, "0");

/** The time of day, with what matters when things follow each other quickly. */
export function moment(time: number): string {
  const date = new Date(time * 1000);
  return `${two(date.getHours())}:${two(date.getMinutes())}:${two(date.getSeconds())}.${two(date.getMilliseconds(), 3)}`;
}

/** The day as well, in a form that sorts. */
export function dayOf(time: number): string {
  const date = new Date(time * 1000);
  return `${date.getFullYear()}-${two(date.getMonth() + 1)}-${two(date.getDate())}`;
}

/** `least` is the least important level that is shown. */
export function chosen(lines: Line[], least: Level, words: string): Line[] {
  const wanted = words.trim().toLowerCase();
  const fits = ({ level, from, text }: Line) => LEVELS.indexOf(level) <= LEVELS.indexOf(least) && `${from} ${text}`.toLowerCase().includes(wanted);
  return lines.filter(fits);
}

export const asText = (lines: Line[]): string => lines.map(({ time, level, from, text }) => `${dayOf(time)} ${moment(time)} ${level} [${from}] ${text}\n`).join("");
