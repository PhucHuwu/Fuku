// Changes that people ask for all the time, one click each. They are about the text that is marked in a document.
import type { IconName } from "./ui";

export type Quick = { group: string; text: string; icon: IconName; ask: string };

export const QUICK: Quick[] = [
  { group: "Viết lại", text: "Ngắn gọn hơn", icon: "shorter", ask: "Viết lại đoạn này ngắn gọn hơn. Giữ đủ ý, mã và con số." },
  {
    group: "Viết lại",
    text: "Chi tiết hơn",
    icon: "longer",
    ask: "Viết đoạn này chi tiết hơn theo những gì các file của dự án đã nói. Điều gì không có nguồn thì ghi rõ là giả định.",
  },
  { group: "Viết lại", text: "Dễ hiểu hơn", icon: "simple", ask: "Viết lại đoạn này để người không rành kỹ thuật đọc hiểu ngay. Giữ nguyên ý, mã và con số." },
  { group: "Viết lại", text: "Trang trọng hơn", icon: "formal", ask: "Viết lại đoạn này bằng giọng trang trọng, dùng được trong văn bản gửi khách hàng. Giữ nguyên ý." },
  { group: "Viết lại", text: "Sửa chính tả, câu chữ", icon: "spelling", ask: "Chỉ sửa lỗi chính tả, dấu câu và câu lủng củng trong đoạn này. Không đổi ý." },
  {
    group: "Viết lại",
    text: "Viết cho test được",
    icon: "testable",
    ask: "Viết lại đoạn này để test được: có điều kiện, con số và kết quả mong đợi. Con số nào chưa có nguồn thì đề xuất và ghi là giả định.",
  },
  { group: "Viết lại", text: "Dịch sang tiếng Anh", icon: "translate", ask: "Dịch đoạn này sang tiếng Anh và thay vào đúng chỗ đó. Giữ nguyên mã và cách trình bày." },
  { group: "Trình bày", text: "Thành bảng", icon: "table", ask: "Trình bày đoạn này thành bảng, không bỏ ý nào." },
  { group: "Trình bày", text: "Thành danh sách", icon: "list", ask: "Trình bày đoạn này thành danh sách, không bỏ ý nào." },
  { group: "Trình bày", text: "Thêm sơ đồ", icon: "diagram", ask: "Vẽ loại sơ đồ hợp nhất cho nội dung đoạn này và chèn ngay dưới nó. Giữ nguyên đoạn chữ." },
  { group: "Hỏi AI", text: "Giải thích", icon: "question", ask: "Giải thích đoạn này cho tôi bằng lời dễ hiểu, kèm một ví dụ. Không sửa tài liệu." },
  {
    group: "Hỏi AI",
    text: "Kiểm tra với nguồn",
    icon: "source",
    ask: "Đối chiếu từng ý của đoạn này với các file của dự án. Ý nào có nguồn thì ghi nguồn vào tài liệu, ý nào không có nguồn hoặc nguồn nói khác thì cho tôi biết.",
  },
];
