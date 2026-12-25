import { expect, test } from "vitest";
import { readSettings, USUAL } from "./settings";

test("settings of another computer are taken over as far as they make sense", () => {
  expect(readSettings({ theme: "dark", zoom: "big", other: 1, sound: true })).toEqual({ ...USUAL, theme: "dark", sound: true });
  expect(readSettings(null)).toEqual(USUAL);
});

test("settings of earlier versions keep their meaning", () => {
  expect(readSettings({ broad: true, accent: "violet" })).toEqual({ ...USUAL, room: "broad", accent: "violet" });
  // Everyone had this one, whether they wanted it or not.
  expect(readSettings({ sources: true })).toEqual({ ...USUAL, withSources: false });
  expect(readSettings({ volume: 500, tune: "horn" })).toEqual({ ...USUAL, volume: 100 });
});
