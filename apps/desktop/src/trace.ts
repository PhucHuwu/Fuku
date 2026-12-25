// What the page about traceability counts, and what it asks the AI for.
import type { Link, Loose, Subject, Traced } from "./api";

/** The letters of an id, such as UC for UC01 and TC_LOGIN for TC_LOGIN_001. */
export const kindOfId = (id: string) => id.replace(/[-_]?[\d.]+$/, "");

export const isTested = (item: Traced) => item.links.some(({ test }) => test);
export const isUntested = (item: Traced) => item.testable && !isTested(item);
/** What was written before the requirement said what it says now. */
export const staleLinks = (item: Traced): Link[] => item.links.filter(({ since }) => since !== null);

/** How something is called in a list. */
export const subjectName = ({ id, name }: Subject) => id || name || "Phần đầu";

export function looseText({ missing }: Loose): string {
  return missing.length > 0 ? `Nhắc tới ${missing.join(", ")}, mà không tài liệu nào có` : "Không nhắc tới yêu cầu nào";
}

/** More of them would only fill the message. The AI can get all of them by itself. */
const NAMED = 30;

function named(all: string[]): string {
  const rest = all.length - NAMED;
  return all.slice(0, NAMED).join(", ") + (rest > 0 ? ` và ${rest} mã nữa` : "");
}

/** Names of things by the document that they are in. */
function byDocument(subjects: Subject[]): string {
  const groups = Map.groupBy(subjects, ({ document }) => document);
  return [...groups].map(([document, all]) => `${named([...new Set(all.map(subjectName))])} trong ${document}`).join("; ");
}

/** The only document with tests, if there is one. */
function testDocument(items: Traced[]): string | null {
  const documents = new Set(items.flatMap(({ links }) => links.filter(({ test }) => test).map(({ document }) => document)));
  return documents.size === 1 ? [...documents][0]! : null;
}

/** What the reader of a document has to know about old requirements. */
export function staleText(name: string, items: Traced[]): string {
  const stale = items.flatMap((item) => staleLinks(item).map((link) => ({ item, link })));
  const here = new Set(stale.filter(({ link }) => link.document === name).map(({ link }) => link.id));
  if (here.size > 0) return `${here.size} chỗ trong tài liệu này viết theo yêu cầu cũ`;
  const others = stale.filter(({ item }) => item.document === name).map(({ link }) => link);
  const places = new Set(others.map(({ document, id }) => `${document}\n${id}`));
  const documents = [...new Set(others.map(({ document }) => document))];
  return places.size > 0 ? `Yêu cầu đã đổi, ${places.size} chỗ ở ${documents.length > 1 ? `${documents.length} tài liệu` : documents[0]} cần xem lại` : "";
}

/** Asks for the tests that are missing. */
export function testsText(untested: Traced[], all: Traced[]): string {
  const into = testDocument(all);
  return `Viết test case cho các yêu cầu chưa có test: ${byDocument(untested)}.${into ? ` Viết tiếp vào ${into}, giữ cách chia sheet và đánh mã đang có.` : ""}`;
}

/** Asks to look again at what was written for requirements that have changed. */
export function updateText(items: Traced[]): string {
  const parts = items.map((item) => `- ${item.id} trong ${item.document} đã đổi. Cần xem lại: ${byDocument(staleLinks(item))}.`);
  const rest = parts.length - NAMED;
  return [
    "Các chỗ sau viết theo yêu cầu cũ:",
    ...parts.slice(0, NAMED),
    ...(rest > 0 ? [`- và ${rest} yêu cầu nữa.`] : []),
    "Đọc yêu cầu như bây giờ, đối chiếu từng chỗ rồi sửa chỗ không còn đúng. Chỗ nào vẫn đúng thì xác nhận. Cuối cùng kể cho tôi đã sửa gì.",
  ].join("\n");
}

/** Asks to tie tests to the requirements that they are for. */
export function tieText(loose: Loose[]): string {
  const [lost, none] = [loose.filter(({ missing }) => missing.length > 0), loose.filter(({ missing }) => missing.length === 0)];
  return [
    none.length > 0 && `Các test sau chưa gắn với yêu cầu nào: ${byDocument(none)}.`,
    lost.length > 0 && `Các chỗ sau nhắc tới mã không còn: ${lost.map((one) => `${subjectName(one)} trong ${one.document} (${one.missing.join(", ")})`).join("; ")}.`,
    "Tìm đúng yêu cầu cho từng chỗ rồi sửa lại. Chỗ nào không thuộc yêu cầu nào thì đừng đoán, cho tôi biết.",
  ]
    .filter(Boolean)
    .join("\n");
}
