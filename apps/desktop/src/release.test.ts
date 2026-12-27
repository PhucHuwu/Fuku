import { beforeEach, expect, test, vi } from "vitest";
import { api } from "./api";
import { findNewer, lastAsked, skip, tell, wasTold } from "./release";

vi.mock("./api", () => ({ api: { newerVersion: vi.fn() } }));
const github = vi.mocked(api.newerVersion);
const newest = { version: "0.2.0", news: "- A" };

beforeEach(() => {
  const kept = new Map<string, string>();
  vi.stubGlobal("localStorage", { getItem: (name: string) => kept.get(name) ?? null, setItem: (name: string, value: string) => kept.set(name, value) });
  github.mockReset();
});

test("GitHub is asked at every start, and then only every few hours", async () => {
  github.mockResolvedValue(null);
  expect(await findNewer("0.1.0", true)).toBeNull();
  github.mockResolvedValue(newest);
  expect(await findNewer("0.1.0", false)).toBeNull();
  expect(await findNewer("0.1.0", true)).toEqual(newest);
  expect(github).toHaveBeenCalledTimes(2);
  vi.spyOn(Date, "now").mockReturnValue(lastAsked().time + 4 * 60 * 60 * 1000);
  await findNewer("0.1.0", false);
  expect(github).toHaveBeenCalledTimes(3);
  vi.restoreAllMocks();
});

test("without an answer, the last one still counts", async () => {
  github.mockResolvedValue(newest);
  await findNewer("0.1.0", true);
  github.mockRejectedValue("offline");
  expect(await findNewer("0.1.0", true)).toEqual(newest);
  expect(await findNewer("0.2.0", true)).toBeNull();
});

test("the user is told about a version once, and not at all when they skip it", async () => {
  github.mockResolvedValue(newest);
  expect(wasTold(newest)).toBe(false);
  tell(newest);
  await findNewer("0.1.0", true);
  expect(wasTold(newest)).toBe(true);
  expect(wasTold({ ...newest, version: "0.3.0" })).toBe(false);
  skip(newest);
  expect(await findNewer("0.1.0", true)).toBeNull();
});
