// Messages that the user sends again, with places to fill in each time.
import { t } from "./i18n";
import type { Role } from "./api";
import { load, save } from "./kept";

export type Prompt = { title: string; text: string };

/** Something to fill in: {{name}}, or {{name: one|other}} to choose from. */
export type Blank = { name: string; choices: string[] };

/** The blank with this name is chosen from the documents of the project. Prompts may be from the time before the user changed the language. */
export const DOCUMENT = t("tài liệu§blank");
export const isDocument = (name: string) => name === "tài liệu" || name === "document";

const BLANK = /\{\{([^{}:|]+)(?::([^{}]*))?\}\}/g;
const nameIn = (written: string) => written.trim().toLowerCase();

/** The words of a text and its blanks, one after the other. */
export function partsOf(text: string): (string | Blank)[] {
  const parts: (string | Blank)[] = [];
  let from = 0;
  for (const { 0: whole, 1: name, 2: all = "", index } of text.matchAll(BLANK)) {
    if (!name!.trim()) continue;
    if (index > from) parts.push(text.slice(from, index));
    parts.push({ name: name!.trim(), choices: choicesIn(all, "|") });
    from = index + whole.length;
  }
  if (from < text.length) parts.push(text.slice(from));
  return parts;
}

/** Each of the choices once. */
export const choicesIn = (written: string, between: string) => [...new Set(written.split(between).map((one) => one.trim()))].filter(Boolean);

/** A blank as it stands in the text of a prompt. */
export const written = ({ name, choices }: Blank) => `{{${name}${choices.length > 0 ? `: ${choices.join("|")}` : ""}}}`;

/** Each blank once, in the order of the text. */
export function blanksOf(text: string): Blank[] {
  const blanks = new Map<string, Blank>();
  for (const part of partsOf(text.normalize("NFC"))) {
    if (typeof part === "string") continue;
    const name = nameIn(part.name);
    // It may be named again without its choices.
    if (!blanks.get(name)?.choices.length) blanks.set(name, { ...part, name });
  }
  return [...blanks.values()];
}

/** The text with what the user has given for each name. */
export const filled = (text: string, given: Record<string, string>) => text.normalize("NFC").replace(BLANK, (blank, name: string) => given[nameIn(name)] ?? blank);

/** The text in short, with only the names of its blanks. */
export const outlined = (text: string) => text.replace(BLANK, (_, name: string) => `[${name.trim()}]`);

const LONGEST_TITLE = 50;

/** What a prompt is called when the user has not named it. */
export function titleOf(text: string): string {
  const line = outlined(text).trim().split("\n")[0]!.trim();
  if (line.length <= LONGEST_TITLE) return line;
  const start = line.slice(0, LONGEST_TITLE);
  const word = start.lastIndexOf(" ");
  return `${start.slice(0, word > LONGEST_TITLE / 2 ? word : LONGEST_TITLE).trim()}…`;
}

/** Prompts of this or another computer. Earlier versions only kept the texts. */
export function readPrompts(kept: unknown): Prompt[] {
  if (!Array.isArray(kept)) return [];
  return kept.flatMap((one: unknown) => {
    const { title, text } = typeof one === "string" ? { title: "", text: one } : ((one ?? {}) as Partial<Prompt>);
    if (typeof text !== "string" || !text.trim()) return [];
    return [{ title: (typeof title === "string" && title.trim()) || titleOf(text), text }];
  });
}

/** With a new prompt at the front, or in the place of the one that it was before. */
export function withPrompt(prompts: Prompt[], next: Prompt, before?: Prompt): Prompt[] {
  const text = next.text.trim();
  const prompt = { title: next.title.trim() || titleOf(text), text };
  const at = before ? prompts.findIndex((one) => one.text === before.text) : -1;
  const placed = at < 0 ? [prompt, ...prompts] : prompts.with(at, prompt);
  return placed.filter((one) => one === prompt || one.text !== text);
}

// The name is from the time when they had no titles.
const PROMPTS = "requests";

/** What the user has kept, newest first. */
export const loadPrompts = () => readPrompts(load<unknown>(PROMPTS, []));
export const savePrompts = (prompts: Prompt[]) => save(PROMPTS, prompts);
export const keepPrompt = (next: Prompt, before?: Prompt) => savePrompts(withPrompt(loadPrompts(), next, before));
export const forgetPrompt = ({ text }: Prompt) => savePrompts(loadPrompts().filter((one) => one.text !== text));

/** The ready prompts, without those that the user has taken over under another name. */
export const readyPrompts = (own = loadPrompts()) => READY.filter(({ text }) => own.every((one) => one.text !== text));

/** Short requests that are answered in the conversation. For whole documents there are skills. */
export const READY: (Prompt & { role: Role })[] = [
  {
    role: "ba",
    title: t("Viết acceptance criteria"),
    text: t("Viết acceptance criteria dạng Given / When / Then cho yêu cầu dưới đây, có cả trường hợp lỗi và boundary value.\n\n{{yêu cầu}}"),
  },
  {
    role: "ba",
    title: t("Tìm chỗ các nguồn nói khác nhau"),
    text: t("Tìm những chỗ các file và tài liệu của dự án nói khác nhau về {{chủ đề}}. Ghi lại từng chỗ với trích dẫn của cả hai nguồn và nói nên hỏi ai để chốt."),
  },
  {
    role: "ba",
    title: t("Soạn email xin xác nhận"),
    text: t(
      "Soạn email gửi {{người nhận}}, giọng {{giọng văn: lịch sự, ngắn gọn|trang trọng|thân mật}}, để xin xác nhận: {{điều cần chốt}}. Nói rõ họ cần trả lời gì và trước ngày nào.",
    ),
  },
  {
    role: "ba",
    title: t("So sánh các phương án"),
    text: t(
      "Đưa ra 2–3 phương án cho vấn đề dưới đây và so sánh trong một bảng: ưu điểm, nhược điểm, công sức, rủi ro. Cuối cùng nêu phương án nên chọn và vì sao.\n\n{{vấn đề}}",
    ),
  },
  {
    role: "ba",
    title: t("Chia nhỏ công việc"),
    text: t("Chia {{chức năng}} thành các đầu việc nhỏ cho đội phát triển và tester. Mỗi việc nêu kết quả cần có, việc phải xong trước nó và rủi ro."),
  },
  {
    role: "ba",
    title: t("Viết kịch bản UAT"),
    text: t("Viết kịch bản UAT cho {{chức năng}} để {{người thử}} tự làm theo: từng bước bằng lời thường, dữ liệu cần nhập, điều họ phải thấy và chỗ ghi nhận xét."),
  },
  {
    role: "tester",
    title: t("Tìm trường hợp dễ bỏ sót"),
    text: t(
      "Kể các trường hợp dễ bị bỏ sót khi test {{chức năng}}: dữ liệu lạ, boundary value, bấm hai lần, mất mạng, nhiều người cùng làm, sai quyền. Mỗi trường hợp nói vì sao đáng test và đã có test case nào chưa.",
    ),
  },
  {
    role: "tester",
    title: t("Chọn test case chạy lại sau khi sửa"),
    text: t("Vừa sửa: {{nội dung sửa}}. Chọn trong các tài liệu test của dự án những test case cần chạy lại, xếp theo mức ưu tiên và nêu lý do ngắn."),
  },
  {
    role: "tester",
    title: t("Lập checklist smoke test"),
    text: t("Lập checklist smoke test khoảng {{số mục: 10|15|20}} mục cho {{phạm vi}}, xếp theo đường đi của người dùng, mỗi mục kiểm tra được trong một phút."),
  },
  {
    role: "tester",
    title: t("Đoán nguyên nhân lỗi"),
    text: t(
      "Đọc mã nguồn và tài liệu của dự án, nêu những nguyên nhân có thể của lỗi dưới đây, chỗ liên quan và cách thử để khẳng định từng nguyên nhân. Nói rõ đâu là phỏng đoán.\n\n{{mô tả lỗi}}",
    ),
  },
  {
    role: "tester",
    title: t("Soát thông báo lỗi"),
    text: t(
      "Liệt kê các thông báo lỗi của {{màn hình}} có trong mã nguồn và tài liệu. Chỉ ra thông báo nào thiếu, khó hiểu hoặc không nói người dùng phải làm gì, rồi đề xuất câu thay thế.",
    ),
  },
  {
    role: "common",
    title: t("Tóm tắt dự án cho người mới"),
    text: t(
      "Đọc các file trong dự án rồi tóm tắt cho người mới vào, khoảng {{độ dài: nửa trang|một trang|hai trang}}: dự án làm gì, cho ai dùng, các chức năng chính, điều gì đã chốt và điều gì còn bỏ ngỏ.",
    ),
  },
  {
    role: "common",
    title: t("Tóm tắt một tài liệu"),
    text: t(
      "Tóm tắt {{tài liệu}} cho {{người đọc: ban giám đốc|khách hàng|đội phát triển}}, dài {{độ dài: 5 gạch đầu dòng|nửa trang|một trang}}, chỉ giữ điều họ cần để ra quyết định.",
    ),
  },
  {
    role: "common",
    title: t("Giải thích một thuật ngữ"),
    text: t("Giải thích {{thuật ngữ}} theo cách dùng trong dự án này, kèm một ví dụ và những chỗ có nhắc tới."),
  },
  {
    role: "common",
    title: t("Viết lại cho dễ hiểu"),
    text: t("Viết lại đoạn dưới đây cho {{người đọc: khách hàng|người dùng cuối|đội phát triển}}, câu ngắn, dễ hiểu, giữ nguyên ý và con số.\n\n{{đoạn văn}}"),
  },
  {
    role: "common",
    title: t("Soát câu chữ của tài liệu"),
    text: t(
      "Soát câu chữ của {{tài liệu}}: sửa lỗi chính tả, câu lủng củng, một khái niệm gọi bằng nhiều tên. Không đổi nội dung và các mã. Sửa xong thì kể những chỗ đã đổi.",
    ),
  },
  {
    role: "common",
    title: t("Dịch tài liệu"),
    text: t(
      "Dịch {{tài liệu}} sang {{ngôn ngữ: tiếng Anh|tiếng Nhật|tiếng Việt}} thành một tài liệu mới. Giữ nguyên bố cục, bảng, sơ đồ, các mã và thuật ngữ chuyên ngành.",
    ),
  },
  {
    role: "common",
    title: t("Soạn báo cáo tiến độ"),
    text: t("Soạn báo cáo tiến độ {{kỳ: hôm nay|tuần này|tháng này}} gửi {{người nhận}} từ ghi chú dưới đây: đã làm, đang làm, vướng mắc, cần hỗ trợ gì.\n\n{{ghi chú}}"),
  },
];
