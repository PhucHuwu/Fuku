// Asks the AI to read a document like the people who will get it. It leaves comments and changes nothing.
import { t } from "../i18n";
import { useState } from "react";
import { reviewText, splitName } from "../logic";
import { Dialog, Icon } from "../ui";

/** Who reads the document, and what they look for. The skill tells the AI the same at length. */
const READERS: [string, string][] = [
  [t("Khách hàng"), t("Đúng nhu cầu chưa, có cam kết nào khó giữ")],
  ["Developer", t("Làm được luôn hay còn phải hỏi lại")],
  ["Tester", t("Yêu cầu nào chưa test được, thiếu luồng lỗi nào")],
  [t("Bảo mật"), t("Phân quyền, dữ liệu cá nhân, ghi log")],
  [t("Người dùng cuối"), t("Làm theo được không, chỗ nào khó hiểu")],
  ["PM", t("Phạm vi, ưu tiên, việc phải chờ nhau, rủi ro")],
  [t("Câu chữ"), t("Chính tả, câu lủng củng, một thứ gọi nhiều tên")],
];

/** Who usually gets what is no text document. */
const USUAL: Record<string, string[]> = { ".xlsx": ["Tester"], ".pptx": [t("Khách hàng")] };

export const REVIEW = "review-document";

/** What the user chose last, until Fuku is closed. */
let last: string[] | null = null;

type Props = { name: string; onSend: (text: string) => void; onClose: () => void };

export function AskReview({ name, onSend, onClose }: Props) {
  const [readers, setReaders] = useState(last ?? USUAL[splitName(name)[1]] ?? ["Developer", "Tester"]);
  const [more, setMore] = useState("");
  const turn = (reader: string, on: boolean) => setReaders(READERS.map(([one]) => one).filter((one) => (one === reader ? on : readers.includes(one))));
  return (
    <Dialog title={t("Nhờ AI review {0}", name)} steady={Boolean(more.trim())} onClose={onClose}>
      <p>{t("AI đọc tài liệu như người sẽ nhận nó và ghi nhận xét ngay trong tài liệu. Bạn chọn nhận xét nào được sửa.")}</p>
      <ul className="readers">
        {READERS.map(([reader, looks]) => (
          <li key={reader}>
            <label className="part">
              <input type="checkbox" checked={readers.includes(reader)} onChange={(event) => turn(reader, event.target.checked)} />
              <span>
                <strong>{reader}</strong>
                <small className="muted">{looks}</small>
              </span>
            </label>
          </li>
        ))}
      </ul>
      <textarea
        aria-label={t("Cần soi kỹ gì thêm")}
        rows={2}
        placeholder={t("Cần soi kỹ gì thêm? Ví dụ: theo checklist trong Checklist review.xlsx")}
        value={more}
        onChange={(event) => setMore(event.target.value)}
      />
      <div className="actions">
        <button
          className="primary"
          disabled={readers.length === 0 && !more.trim()}
          onClick={() => {
            last = readers;
            onSend(reviewText(name, readers, more));
          }}
        >
          <Icon name="skill" /> {t("Bắt đầu review")}
        </button>
        <button className="quiet" onClick={onClose}>
          {t("Hủy")}
        </button>
      </div>
    </Dialog>
  );
}
