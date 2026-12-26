import SHOP from "../../../marketplace/catalogue.json";
import { expect, test } from "vitest";
import { english } from "./core";
import { CORE } from "./core.en";
import { EN } from "./en";
import { fill } from "./i18n";

const places = (text: string) => [...new Set([...text.matchAll(/\{(\d)/g)].map(([, at]) => at))].toSorted().join();

test("texts of the interface and of the core have the same values in both languages", () => {
  // The number of a passage or a month may stand alone in English, but no value may come from nowhere.
  for (const [from, to] of Object.entries(EN)) {
    expect(places(to), from).toBe(places(from));
    expect(to.trim(), from).not.toBe("");
  }
  for (const [from, to] of Object.entries(CORE)) {
    const known = places(from).split(",");
    for (const at of places(to).split(",")) expect(known, from).toContain(at);
  }
});

test("no Vietnamese is left in the English texts but for what belongs to documents", () => {
  const own = /"[^"]*"|“[^”]*”|\{\{[^}]*\}\}|`[^`]*`|Tiếng Việt/g;
  const left = Object.values(EN).filter((text) => /[ăâđêôơưạ-ỹ]/i.test(text.replace(own, "")));
  expect(left).toEqual([]);
});

test("numbers choose the form of a word", () => {
  expect(fill("{0} file{0|s} {0|is|are} new", [1])).toBe("1 file is new");
  expect(fill("{0} file{0|s} {0|is|are} new", ["2"])).toBe("2 files are new");
});

test("messages of the core are put into English, with what is in them", () => {
  expect(english("Không tìm thấy file.")).toBe("File not found.");
  expect(english("Flowchart chưa vẽ được. Dòng 3: B1 không thể đi tới chính nó.")).toBe("Flowchart cannot be drawn yet. Line 3: B1 cannot lead to itself.");
  expect(english('Đã có tài liệu tên "SRS.docx".')).toBe('There is already a document called "SRS.docx".');
  expect(english("Mã bị trùng (1):\n- UC01\nYêu cầu nên viết lại cho rõ (1):\n- FR-01: chưa có con số để đo; quá ngắn, chưa rõ phải làm gì\n")).toBe(
    "IDs used more than once (1):\n- UC01\nRequirements to write more clearly (1):\n- FR-01: no figure to measure; too short to tell what has to be done\n",
  );
  expect(english('Trạng thái "Đã đặt" trong sơ đồ không được nhắc tới trong tài liệu')).toBe('The state "Đã đặt" is in the diagram but not mentioned in the document');
  expect(english("2 test chưa có bước nào: TC_01, TC_02")).toBe("2 tests without steps: TC_01, TC_02");
  expect(english("12 test case, 30 bước")).toBe("12 test cases, 30 steps");
  expect(english("Đặt lịch khám")).toBe("Đặt lịch khám");
});

test("skills and what the shop offers have English names", () => {
  const missing: string[] = [];
  const check = (text: string) => /[ăâđêôơưạ-ỹáàãéèíìóòõúùý]/i.test(text) && !(text.trim() in CORE) && missing.push(text);
  const skills = import.meta.glob<string>("../../../skills/*/SKILL.md", { query: "?raw", import: "default", eager: true });
  expect(Object.keys(skills).length).toBeGreaterThan(20);
  for (const skill of Object.values(skills)) {
    const head = skill.split("---")[1]!;
    for (const [, text] of head.matchAll(/^(?:title|summary|example): (.*)$/gm)) check(text!);
  }
  JSON.stringify(SHOP, (name, value: unknown) => {
    if (["title", "summary", "description", "example", "category"].includes(name)) check(value as string);
    return value;
  });
  expect(missing).toEqual([]);
});
