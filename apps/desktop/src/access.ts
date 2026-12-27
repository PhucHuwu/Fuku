// What the AI may do without asking. The core holds it to that, see crates/workspace/src/access.rs.
import type { Access } from "./api";
import { t } from "./i18n";
import { load, save } from "./kept";
import { loadSettings } from "./settings";
import type { IconName } from "./ui";

/** From the least to the most. */
export const LEVELS: { level: Access; name: string; note: string; icon: IconName }[] = [
  { level: "propose", name: t("Chỉ đề xuất"), note: t("AI đọc và trả lời, không ghi gì"), icon: "watch" },
  { level: "ask", name: t("Hỏi trước khi sửa"), note: t("AI soạn xong thì chờ bạn đồng ý hoặc từ chối"), icon: "ask" },
  { level: "auto", name: t("Tự động"), note: t("AI tự viết tài liệu, chỉ hỏi khi ghi ra dịch vụ ngoài"), icon: "swift" },
  { level: "full", name: t("Toàn quyền"), note: t("Không hỏi gì, kể cả khi ghi ra dịch vụ được phép"), icon: "unlocked" },
];

const NAME = "access";
const choices = () => load<Record<string, Access>>(NAME, {});

/** What the user has chosen for a project. */
export function accessOf(folder: string): Access {
  const chosen = choices()[folder];
  return LEVELS.some(({ level }) => level === chosen) ? chosen! : loadSettings().access;
}

export const setAccess = (folder: string, access: Access) => save(NAME, { ...choices(), [folder]: access });
