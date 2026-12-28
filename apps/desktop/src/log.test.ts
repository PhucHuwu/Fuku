import { describe, expect, it } from "vitest";
import { asText, chosen, wordsOf, type Line } from "./log";

const at = new Date(2026, 11, 28, 9, 5, 3, 7).getTime() / 1000;
const lines: Line[] = [
  { time: at, level: "ERROR", from: "fuku_latex › compile", text: "The compiler said" },
  { time: at, level: "INFO", from: "fuku_desktop", text: "Fuku starts" },
  { time: at, level: "DEBUG", from: "fuku_ui", text: "document: 12 ms" },
];

describe("the log", () => {
  it("shows what is at least as important, with the words", () => {
    expect(chosen(lines, "INFO", "")).toHaveLength(2);
    expect(chosen(lines, "DEBUG", " LATEX ")).toEqual([lines[0]]);
  });
  it("has the message of an error, also when the stack does not", () => {
    const error = new Error("Wrong");
    error.stack = "open@app.js:1";
    expect(wordsOf(error)).toBe("Error: Wrong\nopen@app.js:1");
  });
  it("can be sent as text", () => {
    expect(asText(lines.slice(0, 1))).toBe("2026-12-28 09:05:03.007 ERROR [fuku_latex › compile] The compiler said\n");
  });
});
