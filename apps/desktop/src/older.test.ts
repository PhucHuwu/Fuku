import { expect, test } from "vitest";
import { older } from "./older";

test("older web views group things as newer ones do", () => {
  const all = ["a1", "b1", "a2"];
  const first = (one: string) => one[0]!;
  expect(older.groupInMap(all, first)).toEqual(Map.groupBy(all, first));
  expect(older.groupInObject(new Set(all), first)).toEqual({ ...Object.groupBy(all, first) });
});

test("older web views take addresses apart as newer ones do", () => {
  expect(older.parse("https://example.com/a")?.href).toBe("https://example.com/a");
  expect(older.parse("no address")).toBe(null);
});

test("older web views read streams piece by piece", async () => {
  const stream = () => new Blob(["one"]).stream().pipeThrough(new TextDecoderStream());
  const all: unknown[] = [];
  for await (const piece of older.piecesOf.call(stream())) all.push(piece);
  expect(all.join("")).toBe("one");
  const stopped = stream();
  for await (const _ of older.piecesOf.call(stopped)) break;
  expect(stopped.locked).toBe(false);
});

test("older web views settle promises from outside and cut buffers", async () => {
  const [good, bad] = [older.resolvers<number>(), older.resolvers<number>()];
  good.resolve(1);
  bad.reject(new Error("no"));
  await expect(good.promise).resolves.toBe(1);
  await expect(bad.promise).rejects.toThrow("no");
  const buffer = Uint8Array.of(1, 2, 3).buffer;
  expect([...new Uint8Array(older.atLength.call(buffer, 2))]).toEqual([1, 2]);
  expect([...new Uint8Array(older.atLength.call(buffer, 4))]).toEqual([1, 2, 3, 0]);
});
