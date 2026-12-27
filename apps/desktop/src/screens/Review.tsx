// What the user checks in a document without the AI.
import { t } from "../i18n";
import { useEffect, useState } from "react";
import { api } from "../api";
import { Icon, Problem, Rich } from "../ui";

function Close({ onClose }: { onClose: () => void }) {
  return <button onClick={onClose}>{t("Xong")}</button>;
}

type CheckProps = { folder: string; name: string; documents: string[]; change: number; onAsk: (text: string) => void; onClose: () => void };

/** The checks need no AI, so they cost nothing and always count right. */
export function Check({ folder, name, documents, change, onAsk, onClose }: CheckProps) {
  const others = documents.filter((other) => other !== name);
  const tests = name.endsWith(".xlsx");
  const [against, setAgainst] = useState(
    (tests && (others.find((other) => /srs|yêu cầu|requirement/i.test(other.normalize())) ?? others.find((other) => !other.endsWith(".xlsx")))) || "",
  );
  const [report, setReport] = useState<string | null>(null);
  const [coverage, setCoverage] = useState<string | null>(null);
  const [problem, setProblem] = useState("");
  useEffect(() => {
    let current = true;
    api.checkDocument(folder, name).then(
      (report) => current && setReport(report),
      (error) => current && setProblem(String(error)),
    );
    return () => void (current = false);
  }, [folder, name, change]);
  useEffect(() => {
    setCoverage(null);
    if (!against) return;
    let current = true;
    const [requirements, cases] = tests ? [against, name] : [name, against];
    api.traceCoverage(folder, requirements, cases).then(
      (report) => current && setCoverage(report),
      // Such as a document without any ids, which is nothing wrong.
      (error) => current && setCoverage(String(error)),
    );
    return () => void (current = false);
  }, [folder, name, against, tests, change]);
  // Every line of the reports is a paragraph of its own.
  const spaced = (text: string) => text.replace(/^(?=[^-|\n])/gm, "\n");
  return (
    <>
      <div className="band">
        <button
          className="primary"
          disabled={report === null}
          onClick={() =>
            onAsk(t("Kiểm tra lại {0}{1}, rồi sửa các lỗi tìm thấy. Điểm nào cần tôi quyết định thì hỏi.", name, against ? t(", đối chiếu với {0}", against) : ""))
          }
        >
          <Icon name="skill" /> {t("Nhờ AI sửa")}
        </button>
        <span />
        <Close onClose={onClose} />
      </div>
      {problem && <Problem>{problem}</Problem>}
      <div className="body report rich">
        <h2>{t("Kiểm tra tài liệu")}</h2>
        {report !== null && <Rich text={spaced(report)} onCite={() => undefined} />}
        {others.length > 0 && (
          <>
            <h2>{t("Đối chiếu yêu cầu với test case")}</h2>
            <select aria-label={tests ? t("Tài liệu yêu cầu") : t("Tài liệu test case")} value={against} onChange={(event) => setAgainst(event.target.value)}>
              <option value="">{tests ? t("Chọn tài liệu yêu cầu") : t("Chọn tài liệu test case")}</option>
              {others.map((other) => (
                <option key={other}>{other}</option>
              ))}
            </select>
            {coverage !== null && <Rich text={spaced(coverage)} onCite={() => undefined} />}
          </>
        )}
      </div>
    </>
  );
}
