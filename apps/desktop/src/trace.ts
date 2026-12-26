// What the page about traceability counts, and what it asks the AI for.
import { t } from "./i18n";
import type { Fault, Link, Loose, Quality, Subject, Traced } from "./api";

/** The letters of an id, such as UC for UC01 and TC_LOGIN for TC_LOGIN_001. */
export const kindOfId = (id: string) => id.replace(/[-_]?[\d.]+$/, "");

export const isTested = (item: Traced) => item.links.some(({ test }) => test);
export const isUntested = (item: Traced) => item.testable && !isTested(item);
/** What was written before the requirement said what it says now. */
export const staleLinks = (item: Traced): Link[] => item.links.filter(({ since }) => since !== null);

/** How something is called in a list. */
export const subjectName = ({ id, name }: Subject) => id || name || t("Phần đầu");

export function looseText({ missing }: Loose): string {
  return missing.length > 0 ? t("Nhắc tới {0}, mà không tài liệu nào có", missing.join(", ")) : t("Không nhắc tới yêu cầu nào");
}

/** More of them would only fill the message. The AI can get all of them by itself. */
const NAMED = 30;

function named(all: string[]): string {
  const rest = all.length - NAMED;
  return all.slice(0, NAMED).join(", ") + (rest > 0 ? t(" và {0} mã nữa", rest) : "");
}

/** Names of things by the document that they are in. */
function byDocument(subjects: Subject[]): string {
  const groups = Map.groupBy(subjects, ({ document }) => document);
  return [...groups].map(([document, all]) => t("{0} trong {1}", named([...new Set(all.map(subjectName))]), document)).join("; ");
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
  if (here.size > 0) return t("{0} chỗ trong tài liệu này viết theo yêu cầu cũ", here.size);
  const others = stale.filter(({ item }) => item.document === name).map(({ link }) => link);
  const places = new Set(others.map(({ document, id }) => `${document}\n${id}`));
  const documents = [...new Set(others.map(({ document }) => document))];
  return places.size > 0 ? t("Yêu cầu đã đổi, {0} chỗ ở {1} cần xem lại", places.size, documents.length > 1 ? t("{0} tài liệu", documents.length) : documents[0]!) : "";
}

/** Asks for the tests that are missing. */
export function testsText(untested: Traced[], all: Traced[]): string {
  const into = testDocument(all);
  return t(
    "Viết test case cho các yêu cầu chưa có test: {0}.{1}",
    byDocument(untested),
    into ? t(" Viết tiếp vào {0}, giữ cách chia sheet và đánh mã đang có.", into) : "",
  );
}

/** Asks to look again at what was written for requirements that have changed. */
export function updateText(items: Traced[]): string {
  const parts = items.map((item) => t("- {0} trong {1} đã đổi. Cần xem lại: {2}.", item.id, item.document, byDocument(staleLinks(item))));
  const rest = parts.length - NAMED;
  return [
    t("Các chỗ sau viết theo yêu cầu cũ:"),
    ...parts.slice(0, NAMED),
    ...(rest > 0 ? [t("- và {0} yêu cầu nữa.", rest)] : []),
    t("Đọc yêu cầu như bây giờ, đối chiếu từng chỗ rồi sửa chỗ không còn đúng. Chỗ nào vẫn đúng thì xác nhận. Cuối cùng kể cho tôi đã sửa gì."),
  ].join("\n");
}

const FAULTS: Record<Fault, (words: string) => string> = {
  vague: (words) => t("“{0}” không đo được", words),
  escape: (words) => t("“{0}” để ngỏ khi nào phải làm", words),
  several: (words) => (words ? t("“{0}” gộp nhiều yêu cầu", words) : t("gộp nhiều yêu cầu trong một mã")),
  unmeasured: () => t("chưa có con số để đo"),
  short: () => t("quá ngắn, chưa rõ phải làm gì"),
  long: (words) => t("câu quá dài: “{0}”", words),
  twice: (words) => t("trùng với {0}", words),
  unaccepted: () => t("chưa có acceptance criteria"),
};

/** What makes a requirement hard to build or to test, in words. */
export const remarksText = ({ remarks }: Quality) => remarks.map(({ fault, words }) => FAULTS[fault](words)).join(", ");

/** Asks to write requirements so that they can be tested. */
export function clearText(weak: Quality[]): string {
  const lines = weak.map((one) => t("- {0} trong {1}: {2}", one.id, one.document, remarksText(one)));
  const rest = lines.length - NAMED;
  return [
    t("Viết lại các yêu cầu sau cho rõ và test được:"),
    ...lines.slice(0, NAMED),
    ...(rest > 0 ? [t("- và {0} yêu cầu nữa.", rest)] : []),
    t(
      'Theo mẫu EARS khi hợp, ví dụ "Khi <sự kiện>, hệ thống phải <phản hồi>". Mỗi mã một yêu cầu, giữ nguyên mã đang có. Con số nào dự án chưa nói thì hỏi tôi, đừng tự đặt.',
    ),
  ].join("\n");
}

/** Asks to tie tests to the requirements that they are for. */
export function tieText(loose: Loose[]): string {
  const [lost, none] = [loose.filter(({ missing }) => missing.length > 0), loose.filter(({ missing }) => missing.length === 0)];
  return [
    none.length > 0 && t("Các test sau chưa gắn với yêu cầu nào: {0}.", byDocument(none)),
    lost.length > 0 &&
      t("Các chỗ sau nhắc tới mã không còn: {0}.", lost.map((one) => t("{0} trong {1} ({2})", subjectName(one), one.document, one.missing.join(", "))).join("; ")),
    t("Tìm đúng yêu cầu cho từng chỗ rồi sửa lại. Chỗ nào không thuộc yêu cầu nào thì đừng đoán, cho tôi biết."),
  ]
    .filter(Boolean)
    .join("\n");
}
