import { t } from "./i18n";
import { api } from "./api";
import { rulesIn, rulesText, withRules, type Rule } from "./logic";

type Group = { name: string; title: string; note: string; examples: string[] };

/** What people usually agree on in a project. `name` is the heading in the text the agent reads. */
export const GROUPS: Group[] = [
  {
    name: t("Cách gọi tên"),
    title: t("Cách gọi tên"),
    note: t("Thuật ngữ, tên hệ thống, tên vai trò. Mọi tài liệu gọi giống nhau."),
    examples: [
      t("Gọi người dùng là “khách hàng”, không dùng “user”."),
      t("Viết đủ tên hệ thống ở lần nhắc đầu tiên, các lần sau dùng tên viết tắt."),
      t("Giữ nguyên tên màn hình và tên nút như trên giao diện, đặt trong ngoặc kép."),
      t("Thuật ngữ tiếng Anh lần đầu xuất hiện phải kèm nghĩa tiếng Việt."),
    ],
  },
  {
    name: t("Đánh mã"),
    title: t("Đánh mã"),
    note: t("Mã của yêu cầu, use case, test case, lỗi và cách đặt tên tài liệu."),
    examples: [
      t("Yêu cầu chức năng đánh mã FR-001, phi chức năng NFR-001."),
      t("Use case đánh mã UC-001, quy tắc nghiệp vụ BR-001."),
      t("Test case đánh mã TC-<chức năng>-001."),
      t("Không dùng lại mã đã xóa."),
    ],
  },
  {
    name: t("Văn phong"),
    title: t("Văn phong"),
    note: t("Viết cho ai đọc, giọng điệu và cách trình bày."),
    examples: [
      t("Người đọc là khách hàng, không rành kỹ thuật. Câu ngắn, tránh từ tiếng Anh."),
      t("Mỗi yêu cầu một câu, bắt đầu bằng “Hệ thống phải”."),
      t("Ngày viết dạng 31/12/2026, số tiền viết dạng 1.500.000 đồng."),
      t("Danh sách từ 4 ý trở lên thì trình bày thành bảng."),
    ],
  },
  {
    name: t("Bắt buộc có"),
    title: t("Bắt buộc có"),
    note: t("Những phần tài liệu nào cũng phải có."),
    examples: [
      t("Mọi màn hình nhập liệu đều phải có bảng mô tả trường."),
      t("Mỗi use case có ít nhất một luồng ngoại lệ."),
      t("Mỗi yêu cầu có acceptance criteria đo được."),
      t("Cuối tài liệu có danh sách câu hỏi còn mở."),
    ],
  },
  {
    name: t("Không được làm"),
    title: t("Không được làm"),
    note: t("Giới hạn mà AI phải giữ."),
    examples: [
      t("Không tự suy ra con số. Thiếu thì ghi “cần xác nhận”."),
      t("Không nêu giá hợp đồng và tên nhân sự của khách hàng."),
      t("Không đưa giải pháp kỹ thuật vào tài liệu yêu cầu."),
      t("Không dùng dữ liệu thật của khách hàng làm dữ liệu test."),
    ],
  },
  {
    name: "",
    title: t("Khác"),
    note: t("Những điều không thuộc nhóm nào."),
    examples: [t("Khi hai nguồn mâu thuẫn, ưu tiên biên bản họp mới nhất và nêu rõ chỗ khác nhau.")],
  },
];

/** Adds what the user has marked in a conversation, one rule for each line. */
export async function keepRules(folder: string, text: string) {
  const more: Rule[] = rulesIn(text).map((rule) => ({ ...rule, group: "" }));
  await api.saveInstructions(folder, rulesText(withRules(rulesIn(await api.instructions(folder)), more)));
}
