import { api } from "./api";
import { rulesIn, rulesText, withRules, type Rule } from "./logic";

type Group = { name: string; title: string; note: string; examples: string[] };

/** What people usually agree on in a project. `name` is the heading in the text the agent reads. */
export const GROUPS: Group[] = [
  {
    name: "Cách gọi tên",
    title: "Cách gọi tên",
    note: "Thuật ngữ, tên hệ thống, tên vai trò. Mọi tài liệu gọi giống nhau.",
    examples: [
      "Gọi người dùng là “khách hàng”, không dùng “user”.",
      "Viết đủ tên hệ thống ở lần nhắc đầu tiên, các lần sau dùng tên viết tắt.",
      "Giữ nguyên tên màn hình và tên nút như trên giao diện, đặt trong ngoặc kép.",
      "Thuật ngữ tiếng Anh lần đầu xuất hiện phải kèm nghĩa tiếng Việt.",
    ],
  },
  {
    name: "Đánh mã",
    title: "Đánh mã",
    note: "Mã của yêu cầu, use case, test case, lỗi và cách đặt tên tài liệu.",
    examples: [
      "Yêu cầu chức năng đánh mã FR-001, phi chức năng NFR-001.",
      "Use case đánh mã UC-001, quy tắc nghiệp vụ BR-001.",
      "Test case đánh mã TC-<chức năng>-001.",
      "Không dùng lại mã đã xóa.",
    ],
  },
  {
    name: "Văn phong",
    title: "Văn phong",
    note: "Viết cho ai đọc, giọng điệu và cách trình bày.",
    examples: [
      "Người đọc là khách hàng, không rành kỹ thuật. Câu ngắn, tránh từ tiếng Anh.",
      "Mỗi yêu cầu một câu, bắt đầu bằng “Hệ thống phải”.",
      "Ngày viết dạng 31/12/2026, số tiền viết dạng 1.500.000 đồng.",
      "Danh sách từ 4 ý trở lên thì trình bày thành bảng.",
    ],
  },
  {
    name: "Bắt buộc có",
    title: "Bắt buộc có",
    note: "Những phần tài liệu nào cũng phải có.",
    examples: [
      "Mọi màn hình nhập liệu đều phải có bảng mô tả trường.",
      "Mỗi use case có ít nhất một luồng ngoại lệ.",
      "Mỗi yêu cầu có acceptance criteria đo được.",
      "Cuối tài liệu có danh sách câu hỏi còn mở.",
    ],
  },
  {
    name: "Không được làm",
    title: "Không được làm",
    note: "Giới hạn mà AI phải giữ.",
    examples: [
      "Không tự suy ra con số. Thiếu thì ghi “cần xác nhận”.",
      "Không nêu giá hợp đồng và tên nhân sự của khách hàng.",
      "Không đưa giải pháp kỹ thuật vào tài liệu yêu cầu.",
      "Không dùng dữ liệu thật của khách hàng làm dữ liệu test.",
    ],
  },
  { name: "", title: "Khác", note: "Những điều không thuộc nhóm nào.", examples: ["Khi hai nguồn mâu thuẫn, ưu tiên biên bản họp mới nhất và nêu rõ chỗ khác nhau."] },
];

/** Adds what the user has marked in a conversation, one rule for each line. */
export async function keepRules(folder: string, text: string) {
  const more: Rule[] = rulesIn(text).map((rule) => ({ ...rule, group: "" }));
  await api.saveInstructions(folder, rulesText(withRules(rulesIn(await api.instructions(folder)), more)));
}
