import { expect, test } from "vitest";
import type { ApiFile, ApiCall, ApiField } from "./api";
import { callAt, found, limitsOf, stepOf } from "./apis";

const field = (line: number): ApiField => ({
  place: "body",
  name: "a",
  kind: "string",
  about: "",
  required: null,
  rules: {},
  example: "",
  only: "",
  readOnly: false,
  writeOnly: false,
  deprecated: false,
  file: "",
  line,
});
const call = (method: string, path: string, name: string, first: number, last: number, lines: number[] = []): ApiCall => ({
  method,
  path,
  name,
  id: "",
  about: "",
  group: "Sách",
  deprecated: false,
  auth: [],
  inputs: [],
  body: [{ form: "application/json", about: "", required: true, kind: "Book", fields: lines.map(field), cut: false, example: "" }],
  answers: [],
  checks: [],
  partial: false,
  file: "",
  first,
  last,
});
const calls = [call("GET", "/books", "Tìm sách", 10, 20), call("POST", "/books", "Thêm sách", 21, 40, [90, 91])];

test("limits are said in words", () => {
  expect(limitsOf({})).toEqual([]);
  expect(limitsOf({ min: "1", max: "10" })).toEqual(["từ 1 đến 10"]);
  expect(limitsOf({ min: "0", nullable: true })).toEqual(["từ 0 trở lên", "có thể là null"]);
  expect(limitsOf({ shortest: "0", longest: "200", default: "a" })).toEqual(["tối đa 200 ký tự", "mặc định a"]);
  expect(limitsOf({ values: ["a", "b"] })).toEqual(["một trong các giá trị: a, b"]);
});

test("a field lies as deep as the way to it", () => {
  expect(stepOf("title")).toEqual({ name: "title", depth: 0 });
  expect(stepOf("items[].author.name")).toEqual({ name: "name", depth: 2 });
  expect(stepOf("[].id")).toEqual({ name: "id", depth: 0 });
  expect(stepOf("labels.*")).toEqual({ name: "*", depth: 1 });
});

test("lines lead to the call that they are about", () => {
  const api = { calls } as unknown as ApiFile;
  expect(callAt(api, [22, 22])).toBe(1);
  expect(callAt(api, [91, 92])).toBe(1);
  expect(callAt(api, [1, 3])).toBe(-1);
});

test("calls are found by their words, with or without accents", () => {
  const names = (words: string) => found(calls, words).map(({ name }) => name);
  expect(names("them")).toEqual(["Thêm sách"]);
  expect(names("get BOOKS")).toEqual(["Tìm sách"]);
  expect(names("")).toHaveLength(2);
});
