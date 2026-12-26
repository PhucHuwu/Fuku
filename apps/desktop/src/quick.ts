// Changes that people ask for all the time, one click each. They are about the text that is marked in a document.
import { t } from "./i18n";
import type { IconName } from "./ui";

export type Quick = { group: string; text: string; icon: IconName; ask: string };

export const QUICK: Quick[] = [
  { group: t("Viết lại"), text: t("Ngắn gọn hơn"), icon: "shorter", ask: t("Viết lại đoạn này ngắn gọn hơn. Giữ đủ ý, mã và con số.") },
  {
    group: t("Viết lại"),
    text: t("Chi tiết hơn"),
    icon: "longer",
    ask: t("Viết đoạn này chi tiết hơn theo những gì các file của dự án đã nói. Điều gì không có nguồn thì ghi rõ là giả định."),
  },
  { group: t("Viết lại"), text: t("Dễ hiểu hơn"), icon: "simple", ask: t("Viết lại đoạn này để người không rành kỹ thuật đọc hiểu ngay. Giữ nguyên ý, mã và con số.") },
  {
    group: t("Viết lại"),
    text: t("Trang trọng hơn"),
    icon: "formal",
    ask: t("Viết lại đoạn này bằng giọng trang trọng, dùng được trong văn bản gửi khách hàng. Giữ nguyên ý."),
  },
  { group: t("Viết lại"), text: t("Sửa chính tả, câu chữ"), icon: "spelling", ask: t("Chỉ sửa lỗi chính tả, dấu câu và câu lủng củng trong đoạn này. Không đổi ý.") },
  {
    group: t("Viết lại"),
    text: t("Viết cho test được"),
    icon: "testable",
    ask: t("Viết lại đoạn này để test được: có điều kiện, con số và kết quả mong đợi. Con số nào chưa có nguồn thì đề xuất và ghi là giả định."),
  },
  {
    group: t("Viết lại"),
    text: t("Dịch sang tiếng Anh"),
    icon: "translate",
    ask: t("Dịch đoạn này sang tiếng Anh và thay vào đúng chỗ đó. Giữ nguyên mã và cách trình bày."),
  },
  { group: t("Trình bày"), text: t("Thành bảng"), icon: "table", ask: t("Trình bày đoạn này thành bảng, không bỏ ý nào.") },
  { group: t("Trình bày"), text: t("Thành danh sách"), icon: "list", ask: t("Trình bày đoạn này thành danh sách, không bỏ ý nào.") },
  { group: t("Trình bày"), text: t("Thêm sơ đồ"), icon: "diagram", ask: t("Vẽ loại sơ đồ hợp nhất cho nội dung đoạn này và chèn ngay dưới nó. Giữ nguyên đoạn chữ.") },
  { group: t("Hỏi AI"), text: t("Giải thích"), icon: "question", ask: t("Giải thích đoạn này cho tôi bằng lời dễ hiểu, kèm một ví dụ. Không sửa tài liệu.") },
  {
    group: t("Hỏi AI"),
    text: t("Kiểm tra với nguồn"),
    icon: "source",
    ask: t("Đối chiếu từng ý của đoạn này với các file của dự án. Ý nào có nguồn thì ghi nguồn vào tài liệu, ý nào không có nguồn hoặc nguồn nói khác thì cho tôi biết."),
  },
];
