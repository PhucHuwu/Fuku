import { expect, test } from "vitest";
import { quotedDrawing, quoteOf } from "./diagrams";

test("a message about a drawing is told from one about some words", () => {
  const text = "Hệ thống: Đặt lịch\n\nBệnh nhân: UC01";
  expect(quotedDrawing(quoteOf("usecase", text))).toEqual({ kind: "usecase", text });
  for (const words of ["usecase", "```js\nlet a;\n```", "```toString\na\n```", `Xem:\n${quoteOf("usecase", text)}`]) expect(quotedDrawing(words)).toBeNull();
});
