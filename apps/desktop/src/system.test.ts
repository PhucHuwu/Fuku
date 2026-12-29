import { expect, test } from "vitest";
import { isHeld, keyed } from "./system";

test("keys have their signs on a Mac", () => {
  expect(keyed("Lưu bản mới (Ctrl + S)", true)).toBe("Lưu bản mới (⌘ + S)");
  expect(keyed("Ctrl + Shift + 8", true)).toBe("⌘ + ⇧ + 8");
  expect(keyed("Ctrl + và Ctrl −", true)).toBe("⌘ + và ⌘ −");
  expect(keyed("Ctrl + Alt + 1", false)).toBe("Ctrl + Alt + 1");
});

test("Control is no key for shortcuts on a Mac", () => {
  expect(isHeld({ ctrlKey: true, metaKey: false }, true)).toBe(false);
  expect(isHeld({ ctrlKey: false, metaKey: true }, true)).toBe(true);
  expect(isHeld({ ctrlKey: true, metaKey: false }, false)).toBe(true);
});
