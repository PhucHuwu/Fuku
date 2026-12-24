import { expect, test } from "vitest";
import { blanksOf, DOCUMENT, filled, outlined, READY, readPrompts, readyPrompts, titleOf, withPrompt } from "./prompts";

test("a prompt has blanks to fill in or to choose from", () => {
  const text = "Tóm tắt {{Tài liệu}} dài {{độ dài: nửa trang | một trang|}}, giữ {{ độ dài }} cho {{người đọc}}. {{}} {{: a|b}} {x}";
  expect(blanksOf(text)).toEqual([
    { name: DOCUMENT, choices: [] },
    { name: "độ dài", choices: ["nửa trang", "một trang"] },
    { name: "người đọc", choices: [] },
  ]);
  const given = { [DOCUMENT]: "SRS.docx", "độ dài": "một trang" };
  expect(filled(text, given)).toBe("Tóm tắt SRS.docx dài một trang, giữ một trang cho {{người đọc}}. {{}} {{: a|b}} {x}");
  // What the user types is never read as something to fill in.
  expect(filled("{{a}} {{b}}", { a: "{{b}} $1", b: "x" })).toBe("{{b}} $1 x");
  // There are two ways to write accents.
  expect(filled("{{t\u00e0i li\u1ec7u}}".normalize("NFD"), given)).toBe("SRS.docx");
});

test("prompts have names, also those of earlier versions", () => {
  expect(titleOf("  Viết SRS\ncho dự án")).toBe("Viết SRS");
  expect(titleOf("Chia {{chức năng: a|b}} thành việc nhỏ")).toBe("Chia [chức năng] thành việc nhỏ");
  const long = titleOf("Tìm những chỗ các file và tài liệu của dự án nói khác nhau về ngày họp");
  expect(long).toBe("Tìm những chỗ các file và tài liệu của dự án nói…");
  expect(titleOf("a".repeat(80))).toBe(`${"a".repeat(50)}…`);
  const kept = ["Viết SRS", " ", { title: "Email", text: "Soạn email" }, { text: "Không tên" }, { title: "Thiếu" }, null, 5];
  expect(readPrompts(kept)).toEqual([
    { title: "Viết SRS", text: "Viết SRS" },
    { title: "Email", text: "Soạn email" },
    { title: "Không tên", text: "Không tên" },
  ]);
  expect(readPrompts({})).toEqual([]);
});

test("a changed prompt stays where it is, and none is there twice", () => {
  const [a, b, c] = ["a", "b", "c"].map((text) => ({ title: text.toUpperCase(), text })) as [never, never, never];
  expect(withPrompt([a, b], c)).toEqual([c, a, b]);
  expect(withPrompt([a, b], { title: " ", text: " d " }, b)).toEqual([a, { title: "d", text: "d" }]);
  expect(withPrompt([a, b, c], { title: "Mới", text: "c" }, a)).toEqual([{ title: "Mới", text: "c" }, b]);
  expect(withPrompt([a, b], b)).toEqual([b, a]);
  // One of the ready ones becomes a prompt of the user.
  expect(withPrompt([a], c, b)).toEqual([c, a]);
});

test("a ready prompt that the user has taken over is not there twice", () => {
  const [first, ...others] = READY as [(typeof READY)[0], ...typeof READY];
  const own = withPrompt([], { title: "Tên khác", text: `${first.text}\n` });
  expect(readyPrompts(own)).toEqual(others);
  expect(readyPrompts([])).toEqual(READY);
});

test("the ready prompts can be filled in", () => {
  expect(new Set(READY.map(({ title }) => title)).size).toBe(READY.length);
  for (const { title, text } of READY) {
    const blanks = blanksOf(text);
    expect(blanks.length, title).toBeGreaterThan(0);
    expect(
      blanks.filter(({ choices }) => choices.length === 1),
      title,
    ).toEqual([]);
    expect(filled(text, Object.fromEntries(blanks.map(({ name }) => [name, "x"]))), title).not.toMatch(/[{}]/);
    expect(outlined(text), title).not.toMatch(/[{}]/);
  }
});
