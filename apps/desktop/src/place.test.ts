import { beforeEach, expect, test, vi } from "vitest";
import type { Message } from "./api";
import { keepUnread, loadLayout, loadPlace, NEW, saveLayout, savePlace } from "./place";
import type { Draft } from "./screens/Chat";
import { USUAL } from "./settings";

const store = new Map<string, string>();
vi.stubGlobal("localStorage", {
  getItem: (name: string) => store.get(name) ?? null,
  setItem: (name: string, value: string) => void store.set(name, value),
  removeItem: (name: string) => void store.delete(name),
});
beforeEach(() => store.clear());

const heading = (id: string) => ({ id, title: id, changed: 0, pinned: false, archived: false });
const overview = { conversations: [heading("a"), heading("b")], documents: ["SRS.docx"], answering: null };
const draft = (text: string, more: Partial<Draft> = {}): Draft => ({ text, files: [], quote: null, skill: null, ...more });

test("the user goes on where they were, as far as it is still there", () => {
  const typed = { a: draft("Thêm mục"), b: draft(" "), [NEW]: draft("", { files: ["Biên bản.docx"] }), gone: draft("Cũ") };
  savePlace("/one", { chat: "a", document: "SRS.docx", drafts: typed, unread: ["b", "gone"] }, []);
  const drafts = { a: draft("Thêm mục"), [NEW]: draft("", { files: ["Biên bản.docx"] }) };
  expect(loadPlace("/one", overview)).toEqual({ chat: "a", document: "SRS.docx", drafts, unread: ["b"] });
  expect(loadPlace("/other", overview)).toEqual({ chat: null, document: null, drafts: {}, unread: [] });
  const empty = { ...overview, conversations: [], documents: [] };
  expect(loadPlace("/one", empty)).toEqual({ chat: null, document: null, drafts: { [NEW]: drafts[NEW] }, unread: [] });
});

test("an answer in another project is unread there", () => {
  savePlace("/one", { chat: "a", document: null, drafts: { a: draft("Thêm mục") }, unread: [] }, []);
  keepUnread("/one", "b");
  keepUnread("/one", "b");
  expect(loadPlace("/one", overview)).toEqual({ chat: "a", document: null, drafts: { a: draft("Thêm mục") }, unread: ["b"] });
});

test("messages that were waiting are drafts after a new start", () => {
  const message = (text: string, files: string[] = []): Message => ({ text, files, document: null, quote: null, skill: "srs", professional: false });
  const waiting = [
    { id: "a", message: message("Một", ["1.png"]) },
    { id: "a", message: message("Hai") },
  ];
  savePlace("/one", { chat: "a", document: null, drafts: { a: draft("Ba", { files: ["1.png", "2.png"] }) }, unread: [] }, waiting);
  expect(loadPlace("/one", overview).drafts).toEqual({ a: draft("Một\n\nHai\n\nBa", { files: ["1.png", "2.png"], skill: "srs" }) });
});

test("the user can turn that off", () => {
  store.set("settings", JSON.stringify({ ...USUAL, resume: false }));
  const place = { chat: "a", document: "SRS.docx", drafts: { a: draft("Thêm mục") }, unread: [] };
  savePlace("/one", place, []);
  expect(loadPlace("/one", overview)).toEqual({ ...place, chat: null, document: null });
  store.set("settings", JSON.stringify({ ...USUAL, drafts: false }));
  savePlace("/one", place, []);
  expect(store.get("project /one")).not.toContain("Thêm mục");
  expect(loadPlace("/one", overview)).toEqual({ ...place, drafts: {} });
});

test("the window is divided as the user left it", () => {
  expect(loadLayout()).toEqual({ width: 50, wide: false });
  saveLayout({ width: 62, wide: true });
  expect(loadLayout()).toEqual({ width: 62, wide: true });
  store.set("layout", '{"width":"half","wide":1}');
  expect(loadLayout()).toEqual({ width: 50, wide: false });
});
