import { expect, test } from "vitest";
import { readSettings, USUAL } from "./settings";

test("settings of another computer are taken over as far as they make sense", () => {
  expect(readSettings({ theme: "dark", zoom: "big", other: 1, sound: true })).toEqual({ ...USUAL, theme: "dark", sound: true });
  expect(readSettings(null)).toEqual(USUAL);
});
