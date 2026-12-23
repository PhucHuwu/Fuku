import { z } from "zod";

const name = z.string().regex(/^[a-z][a-z0-9_]*$/, "Tên chỉ gồm chữ thường không dấu, số và dấu gạch dưới, ví dụ ten_du_an");

/**
 * What the agent returns. Edits made by the user in the app change this same structure.
 * Anything not mentioned stays as it is in every new document.
 */
export const labelsSchema = z.object({
  fields: z
    .array(
      z.object({
        name,
        label: z.string().min(1).describe("Tên hiển thị cho người dùng, tiếng Việt có dấu"),
        guide: z.string().describe("Tài liệu mới cần viết gì vào đây, văn phong và cách đánh mã ra sao"),
        everywhere: z
          .string()
          .min(2)
          .optional()
          .describe("Chỉ dùng cho chuỗi riêng của dự án cũ xuất hiện nhiều nơi, ví dụ tên dự án hay mã tài liệu. Mọi chỗ có chuỗi này, kể cả đầu trang và chân trang, đều thành trường"),
      }),
    )
    .describe("Danh sách mọi trường"),
  blocks: z
    .array(z.object({ id: z.string(), text: z.string() }))
    .default([])
    .describe("Đoạn hoặc ô cần điền. text là nguyên văn nội dung gốc, trong đó phần cần điền được thay bằng {{ten_truong}}"),
  contents: z
    .array(z.object({ field: name, from: z.string(), to: z.string() }))
    .default([])
    .describe("Vùng gồm một hoặc nhiều đoạn liền nhau, tài liệu mới viết dài ngắn tùy ý"),
  repeats: z
    .array(
      z.object({
        name,
        label: z.string().min(1).describe("Tên hiển thị của một lần lặp, ví dụ Use case"),
        region_from: z.string().describe("Mã đầu tiên của toàn bộ vùng lặp"),
        region_to: z.string().describe("Mã cuối cùng của toàn bộ vùng lặp"),
        example_from: z.string().describe("Mã đầu của một lần lặp được chọn làm mẫu"),
        example_to: z.string().describe("Mã cuối của lần lặp đó"),
      }),
    )
    .default([])
    .describe("Phần lặp lại nhiều lần với cùng cấu trúc, ví dụ từng use case hoặc từng dòng của bảng"),
  remove: z
    .array(z.object({ from: z.string(), to: z.string(), why: z.string() }))
    .default([])
    .describe("Nội dung chỉ có ở dự án cũ và không cần chỗ điền trong tài liệu mới"),
});

export type Labels = z.infer<typeof labelsSchema>;
export type LabelsInput = z.input<typeof labelsSchema>;

export interface Issue {
  /** "error" must be fixed before use; "warning" needs a human look. */
  level: "error" | "warning";
  id?: string;
  message: string;
}
