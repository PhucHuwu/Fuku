import { expect, test } from "vitest";
import { meaningOf, patternOf } from "./private";

test("what the user types becomes a pattern, and is said in words again", () => {
  expect(patternOf("part", " Hợp đồng ")).toBe("*Hợp đồng*");
  expect(patternOf("whole", "Nhân sự/2026")).toBe("Nhân sự/2026");
  expect([patternOf("end", "key"), patternOf("end", ".key")]).toEqual(["*.key", "*.key"]);
  expect(patternOf("part", "Bảng*.xlsx")).toBe("Bảng*.xlsx");
  expect(patternOf("end", "  ")).toBe("");

  expect(meaningOf("*Hợp đồng*")).toBe("Mọi tên có “Hợp đồng”");
  expect(meaningOf("*.key")).toBe("Mọi file đuôi .key");
  expect(meaningOf("Bảng lương*")).toBe("Mọi tên bắt đầu bằng “Bảng lương”");
  expect(meaningOf("Nhân sự")).toBe("Đúng tên “Nhân sự”");
  expect(meaningOf("Bảng*.xlsx")).toBe("Mọi tên có dạng “Bảng*.xlsx”, trong đó * là chữ bất kỳ");
});
