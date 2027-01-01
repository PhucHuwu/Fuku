// What was found before a document leaves the team, in words, and what the AI is asked for.
import { t } from "./i18n";
import type { Checked, Finding, Matter } from "./api";

type Words = {
  title: string;
  /** What it means, for somebody who sees it for the first time. */
  about: string;
  /** What it is called when nothing is wrong. */
  fine: string;
  /** Why it could not be checked. */
  lacking?: string;
};

export const MATTERS: Record<Matter, Words> = {
  question: { title: t("Câu hỏi chưa có trả lời"), about: t("Người nhận sẽ thấy các câu này còn để ngỏ trong tài liệu."), fine: t("Câu hỏi") },
  comment: { title: t("Nhận xét chưa xử lý"), about: t("Nhận xét chỉ nằm trong Fuku, không đi theo file xuất ra."), fine: t("Nhận xét") },
  conflict: {
    title: t("Mâu thuẫn chưa chốt"),
    about: t("Tài liệu này hoặc nguồn của nó nói khác với chỗ khác."),
    fine: t("Mâu thuẫn"),
    lacking: t("chưa tìm mâu thuẫn lần nào"),
  },
  outdated: {
    title: t("Nguồn đã đổi từ khi viết"),
    about: t("Tài liệu có thể đang nói theo nội dung cũ của nguồn."),
    fine: t("Nguồn"),
    lacking: t("tài liệu chưa dẫn nguồn nào"),
  },
  stale: { title: t("Viết theo yêu cầu cũ"), about: t("Yêu cầu đã đổi sau khi các chỗ này được viết."), fine: t("Khớp yêu cầu mới") },
  leftover: { title: t("Chỗ còn để tạm"), about: t("Chữ giữ chỗ như TBD, TODO hoặc ??? chưa được thay."), fine: t("Chữ giữ chỗ") },
  lost: { title: t("Mã không có ở đâu"), about: t("Tài liệu nhắc tới các mã này, mà không tài liệu nào mô tả chúng."), fine: t("Mã được nhắc tới") },
  repeated: { title: t("Mã bị trùng"), about: t("Một mã đang dùng cho nhiều chỗ."), fine: t("Mã không trùng") },
  empty: { title: t("Dòng bảng có ô trống"), about: t("Điền thêm, hoặc ghi rõ là không có."), fine: t("Ô trong bảng") },
  diagram: { title: t("Sơ đồ cần xem lại"), about: t("Sơ đồ có lỗi hoặc không khớp với phần chữ."), fine: t("Sơ đồ") },
  assumed: { title: t("Giả định chưa ai xác nhận"), about: t("AI tự giả định các chỗ này vì dự án chưa nói tới."), fine: t("Giả định") },
  untested: {
    title: t("Yêu cầu chưa có test"),
    about: t("Chưa test case nào nhắc tới các yêu cầu này."),
    fine: t("Yêu cầu có test"),
    lacking: t("dự án chưa có test case nào"),
  },
  loose: { title: t("Test chưa gắn với yêu cầu nào"), about: t("Không rõ các test này kiểm tra yêu cầu nào."), fine: t("Test gắn với yêu cầu") },
  unclear: { title: t("Chỗ viết chưa rõ"), about: t("Khó làm đúng và khó test."), fine: t("Cách viết") },
  term: {
    title: t("Từ khác với thuật ngữ"),
    about: t("Dự án đã thống nhất dùng từ khác."),
    fine: t("Thuật ngữ"),
    lacking: t("dự án chưa quy định từ nào không được dùng"),
  },
  absent: { title: t("Phần SRS còn thiếu"), about: t("SRS thường có các phần này. Phần nào không cần thì chấp nhận."), fine: t("Các phần của SRS") },
  slide: { title: t("Slide khó theo dõi"), about: t("Người nghe khó đọc kịp các slide này."), fine: t("Slide") },
};

/** These are for the user to decide, on a page of their own. The AI can correct all others. */
const DECIDED: Matter[] = ["question", "assumed", "comment", "conflict"];
export const fixable = ({ matter }: Checked) => !DECIDED.includes(matter);

export const openOf = ({ findings }: Checked) => findings.filter(({ accepted }) => !accepted);

export type Sorted = { must: Checked[]; should: Checked[]; fine: Checked[]; skipped: Checked[]; accepted: number };

export function sorted(all: Checked[]): Sorted {
  const possible = all.filter(({ possible }) => possible);
  const left = possible.filter((one) => openOf(one).length > 0);
  return {
    must: left.filter(({ serious }) => serious),
    should: left.filter(({ serious }) => !serious),
    fine: possible.filter((one) => openOf(one).length === 0),
    skipped: all.filter(({ possible }) => !possible),
    accepted: possible.flatMap(({ findings }) => findings).filter(({ accepted }) => accepted).length,
  };
}

const count = (all: Checked[]) => all.reduce((sum, one) => sum + openOf(one).length, 0);

/** What the page says first. */
export function verdict({ must, should }: Sorted): { tone: "good" | "fair" | "bad"; title: string; about: string } {
  const [many, some] = [count(must), count(should)];
  if (many > 0)
    return {
      tone: "bad",
      title: t("Chưa nên bàn giao"),
      about: some > 0 ? t("Còn {0} chỗ cần xử lý và {1} chỗ nên xem.", many, some) : t("Còn {0} chỗ cần xử lý.", many),
    };
  if (some > 0) return { tone: "fair", title: t("Có thể bàn giao"), about: t("Không còn lỗi chặn lại, còn {0} chỗ nên xem.", some) };
  return { tone: "good", title: t("Sẵn sàng bàn giao"), about: t("Fuku không thấy chỗ nào cần xử lý. Nội dung đúng hay chưa vẫn cần bạn đọc lại.") };
}

/** More of them would only fill the message. The AI can check the document by itself. */
const NAMED = 20;

const line = ({ text, place }: Finding) => (place ? t("- {0} (mục {1})", text, place) : `- ${text}`);

/** Asks to correct what was found. */
export function fixText(name: string, all: Checked[]): string {
  const parts = all.flatMap((one) => {
    const open = openOf(one);
    const rest = open.length - NAMED;
    return [`${MATTERS[one.matter].title}:`, ...open.slice(0, NAMED).map(line), ...(rest > 0 ? [t("- và {0} chỗ nữa", rest)] : []), ""];
  });
  return [t("Sửa các chỗ sau trong {0} trước khi bàn giao.", name), "", ...parts, t("Chỗ nào dự án chưa nói rõ thì hỏi tôi, đừng tự đặt.")].join("\n");
}
