// What a change would touch: why in words, which places the user wants to have corrected, and what the AI is asked for.
import type { Affected, Ground, Impact } from "./api";
import { t } from "./i18n";

const WORDS: Record<Ground["tie"], (ground: Ground) => string> = {
  itself: () => t("Chính yêu cầu này"),
  detail: ({ id }) => t("Viết chi tiết hơn về {0}", id),
  names: ({ id }) => t("Nhắc tới {0}", id),
  says: ({ id }) => t("Có “{0}”", id),
  through: ({ id, other }) => t("Nhắc tới {0}, mà {0} dựa vào {1}", id, other),
};

export const groundsText = (why: Ground[]) => why.map((ground) => WORDS[ground.tie](ground)).join(" · ");

/** Places that the user has put in or taken out, by their keys. */
export type Ticked = Readonly<Record<string, boolean>>;

export const keyOf = ({ document, id, name, sort, within }: Affected) => [document, sort, id, name, within].join("\n");

/** Fuku does not change files of the project. What only builds on the requirement mostly stays as it is. */
export const isTicked = (place: Affected, ticked: Ticked) => place.sort !== "file" && (ticked[keyOf(place)] ?? place.near);

export function tick(ticked: Ticked, place: Affected, on: boolean): Ticked {
  const { [keyOf(place)]: _, ...others } = ticked;
  return on === place.near ? others : { ...others, [keyOf(place)]: on };
}

export type Part = "all" | "requirement" | "chapter" | "picture" | "slide" | "test" | "file";

export const partOf = ({ sort }: Affected): Part => (sort === "diagram" || sort === "screen" ? "picture" : sort);

/** The parts that have something in them. */
export function partsOf(places: Affected[]): { id: Part; count: number }[] {
  const order: Part[] = ["requirement", "chapter", "picture", "slide", "test", "file"];
  const parts = order.map((id) => ({ id, count: places.filter((place) => partOf(place) === id).length }));
  return [{ id: "all", count: places.length }, ...parts.filter(({ count }) => count > 0)];
}

/** More of them would only fill the message. */
const MOST = 30;

function called({ sort, id, name, within }: Affected): string {
  if (id) return id;
  const quoted = `“${name || t("Phần đầu")}”`;
  if (sort !== "diagram" && sort !== "screen") return quoted;
  return within && within !== name ? t("hình {0} ở mục “{1}”", quoted, within) : t("hình {0}", quoted);
}

/** Asks to carry out the change where the user wants it. */
export function carryOutText(change: string, places: Affected[], { places: all }: Impact): string {
  const documents = Map.groupBy(places, ({ document }) => document);
  const lines = [...documents].map(([document, places]) => {
    const names = [...new Set(places.map(called))];
    const rest = names.length - MOST;
    return `- ${document}: ${names.slice(0, MOST).join(", ")}${rest > 0 ? t(" và {0} chỗ nữa", rest) : ""}`;
  });
  return [
    t("Thực hiện thay đổi này: {0}", change.trim()),
    t("Sửa các chỗ sau cho khớp:"),
    ...lines,
    t("Đọc từng chỗ trước khi sửa, chỗ nào vẫn đúng thì để nguyên."),
    ...(places.length < all.filter(({ sort }) => sort !== "file").length ? [t("Chỗ khác thì chưa sửa. Nếu thấy cũng phải đổi thì cho tôi biết.")] : []),
    t("Cuối cùng kể cho tôi đã sửa gì."),
  ].join("\n");
}

/** Asks for the analysis, for people who decide about the change. */
export function analyseText(change: string, named: string[], words: string[]): string {
  return [
    change.trim()
      ? t("Phân tích ảnh hưởng của thay đổi: {0}", change.trim())
      : t("Phân tích ảnh hưởng nếu đổi {0}.", [...named, ...words.map((one) => `“${one}”`)].join(", ")),
    ...(change.trim() && named.length > 0 ? [t("Yêu cầu sẽ đổi: {0}.", named.join(", "))] : []),
    ...(change.trim() && words.length > 0 ? [t("Những chữ sẽ không còn đúng: {0}.", words.map((one) => `“${one}”`).join(", "))] : []),
  ].join("\n");
}
