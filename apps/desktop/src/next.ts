// What people usually do after a kind of document. Fixed rules: they cost nothing and are there at once.
import { t } from "./i18n";
import type { Entry, Skill } from "./api";
import { written } from "./logic";

export type Next = { title: string; skill: string | null; text: string };

/** Stands for the document that was just written. */
const IT = "{}";

const NEXT: Record<string, Next[]> = {
  "meeting-minutes": [
    { title: t("Làm rõ yêu cầu"), skill: "clarify-requirements", text: t("Tìm những điểm chưa rõ trong {}") },
    { title: t("Xem ảnh hưởng tới tài liệu đã có"), skill: "change-impact", text: t("Phân tích ảnh hưởng của những điều đã chốt trong {} tới các tài liệu hiện có") },
    { title: t("Soạn email gửi biên bản"), skill: null, text: t("Soạn email ngắn gửi {} cho người dự họp, nhắc lại việc cần làm và hạn của từng người.") },
  ],
  "clarify-requirements": [
    {
      title: t("Soạn email hỏi khách hàng"),
      skill: null,
      text: t("Soạn email hỏi khách hàng những điểm chưa rõ vừa tìm được. Điểm nào chặn việc thì để lên đầu, mỗi câu hỏi trả lời được trong một dòng."),
    },
    { title: t("Viết SRS"), skill: "srs", text: t("Viết SRS cho dự án này, điểm nào chưa rõ thì ghi giả định") },
  ],
  srs: [
    { title: t("Rà soát tài liệu"), skill: "review-requirements", text: t("Rà soát {}") },
    { title: t("Viết user story"), skill: "user-stories", text: t("Viết user story và acceptance criteria từ {}") },
    { title: t("Viết test case"), skill: "test-cases", text: t("Viết test case cho {}") },
  ],
  "code-to-spec": [
    { title: t("Viết SRS"), skill: "srs", text: t("Viết SRS từ {}") },
    { title: t("Rà soát tài liệu"), skill: "review-requirements", text: t("Rà soát {}") },
    { title: t("Viết test case"), skill: "test-cases", text: t("Viết test case cho {}") },
  ],
  "user-stories": [
    { title: t("Rà soát user story"), skill: "review-requirements", text: t("Rà soát {}") },
    { title: t("Viết test case"), skill: "test-cases", text: t("Viết test case cho {}") },
    { title: t("Chia đầu việc"), skill: null, text: t("Chia các user story trong {} thành đầu việc cho đội phát triển và tester. Việc nào phải xong trước thì nói rõ.") },
  ],
  "process-description": [
    { title: t("Đưa vào SRS"), skill: "srs", text: t("Viết SRS có quy trình trong {}") },
    { title: t("Viết user story"), skill: "user-stories", text: t("Viết user story và acceptance criteria từ {}") },
    { title: t("Viết test case"), skill: "test-cases", text: t("Viết test case cho các bước và ngoại lệ trong {}") },
  ],
  "use-case-diagram": [
    { title: t("Viết SRS"), skill: "srs", text: t("Viết SRS đủ các use case trong {}") },
    { title: t("Viết user story"), skill: "user-stories", text: t("Viết user story và acceptance criteria cho các use case trong {}") },
  ],
  "state-diagram": [
    { title: t("Viết test case"), skill: "test-cases", text: t("Viết test case cho các lần đổi trạng thái trong {}, cả những lần không được phép") },
    { title: t("Rà soát tài liệu"), skill: "review-requirements", text: t("Rà soát {}") },
  ],
  "review-requirements": [
    { title: t("Sửa theo kết quả rà soát"), skill: null, text: t("Sửa tài liệu yêu cầu theo kết quả vừa rà. Điểm nào cần người quyết định thì hỏi tôi trước.") },
    { title: t("Soạn câu hỏi cho khách hàng"), skill: "clarify-requirements", text: t("Soạn câu hỏi gửi khách hàng cho những điểm vừa rà mà chỉ họ quyết định được") },
  ],
  "review-document": [
    { title: t("Review bằng góc nhìn khác"), skill: "review-document", text: t("Review lại tài liệu vừa rồi bằng hai góc nhìn chưa dùng. Không nhắc lại điều đã ghi.") },
    {
      title: t("Soạn câu hỏi cho khách hàng"),
      skill: "clarify-requirements",
      text: t("Soạn câu hỏi gửi khách hàng cho những nhận xét vừa ghi mà chỉ họ quyết định được"),
    },
  ],
  "find-contradictions": [
    {
      title: t("Soạn câu hỏi cho khách hàng"),
      skill: "clarify-requirements",
      text: t("Soạn câu hỏi gửi khách hàng cho những chỗ mâu thuẫn vừa tìm được mà chỉ họ quyết định được"),
    },
  ],
  "answer-feedback": [
    { title: t("Soạn email gửi lại"), skill: null, text: t("Soạn email ngắn gửi lại người góp ý kèm {}: đã sửa gì, ý nào giữ nguyên và vì sao, ý nào cần họ làm rõ.") },
    {
      title: t("Xem ảnh hưởng của các ý đã sửa"),
      skill: "change-impact",
      text: t("Phân tích ảnh hưởng của những ý đã tiếp thu trong {} tới các tài liệu và test hiện có"),
    },
  ],
  "change-impact": [
    { title: t("Cập nhật tài liệu bị ảnh hưởng"), skill: null, text: t("Cập nhật các tài liệu bị ảnh hưởng theo kết quả phân tích vừa rồi. Kể lại những chỗ đã sửa.") },
    { title: t("Viết thêm test case"), skill: "test-cases", text: t("Viết thêm test case cho phần thay đổi vừa phân tích") },
    { title: t("Chọn test chạy lại"), skill: "regression-tests", text: t("Chọn test cần chạy lại sau thay đổi vừa phân tích") },
  ],
  "solution-design": [
    { title: t("Viết test case"), skill: "test-cases", text: t("Viết test case cho các API và màn hình trong {}") },
    { title: t("Phân tích ảnh hưởng"), skill: "change-impact", text: t("Phân tích ảnh hưởng của giải pháp trong {} tới các tài liệu và chức năng hiện có") },
  ],
  "api-spec": [
    { title: t("Viết API test"), skill: "api-tests", text: t("Viết API test cho các endpoint trong {}") },
    { title: t("Rà soát tài liệu"), skill: "review-requirements", text: t("Rà soát {}") },
    { title: t("Dịch sang tiếng Anh"), skill: null, text: t("Dịch {} sang tiếng Anh thành một tài liệu mới. Giữ nguyên bố cục, bảng và hình.") },
  ],
  "test-plan": [{ title: t("Viết test case"), skill: "test-cases", text: t("Viết test case cho phạm vi trong {}") }],
  "test-cases": [
    { title: t("Sinh dữ liệu test"), skill: "test-data", text: t("Sinh dữ liệu test cho {}") },
    { title: t("Đối chiếu với yêu cầu"), skill: "traceability", text: t("Đối chiếu yêu cầu với {}") },
    { title: t("Lập test plan"), skill: "test-plan", text: t("Lập test plan dựa trên {}") },
  ],
  "api-tests": [
    { title: t("Đối chiếu với yêu cầu"), skill: "traceability", text: t("Đối chiếu yêu cầu với {}") },
    { title: t("Viết đặc tả API"), skill: "api-spec", text: t("Viết đặc tả API cho các endpoint đã có test trong {}") },
    { title: t("Lập test plan"), skill: "test-plan", text: t("Lập test plan dựa trên {}") },
  ],
  "test-data": [
    { title: t("Viết test case"), skill: "test-cases", text: t("Viết test case dùng dữ liệu trong {}") },
    { title: t("Lập test plan"), skill: "test-plan", text: t("Lập test plan dựa trên các tài liệu test hiện có") },
  ],
  traceability: [
    { title: t("Viết test case còn thiếu"), skill: "test-cases", text: t("Viết test case cho những yêu cầu chưa có test vừa tìm được") },
    { title: t("Lập test plan"), skill: "test-plan", text: t("Lập test plan dựa trên các tài liệu test hiện có") },
  ],
  "test-report": [
    { title: t("Viết bug report"), skill: "bug-report", text: t("Viết bug report cho các lỗi trong {}") },
    { title: t("Tóm tắt cho ban giám đốc"), skill: null, text: t("Tóm tắt {} thành 5 gạch đầu dòng cho ban giám đốc: đã test gì, còn lỗi gì, có nên phát hành không.") },
    { title: t("Làm slide báo cáo"), skill: "slides", text: t("Làm slide báo cáo cho ban giám đốc từ {}, khoảng 10 phút trình bày") },
  ],
  slides: [
    {
      title: t("Viết lời nói cho từng slide"),
      skill: "slides",
      text: t("Viết lời nói đầy đủ cho từng slide trong {}, đặt vào ghi chú của người nói. Không đổi nội dung trên slide."),
    },
    { title: t("Đoán câu hỏi của người nghe"), skill: null, text: t("Người nghe có thể hỏi gì sau khi xem {}? Liệt kê tối đa 10 câu, kèm câu trả lời ngắn và nguồn.") },
    { title: t("Bản 5 phút"), skill: "slides", text: t("Rút {} còn tối đa 4 slide cho buổi họp 5 phút, lưu thành file mới") },
  ],
  "bug-report": [
    { title: t("Chọn test chạy lại"), skill: "regression-tests", text: t("Chọn test cần chạy lại sau khi sửa các lỗi vừa ghi") },
    { title: t("Viết test case cho lỗi này"), skill: "test-cases", text: t("Viết test case để lỗi vừa ghi không lặp lại") },
  ],
  "user-guide": [
    { title: t("Soát câu chữ"), skill: null, text: t("Soát câu chữ của {}: lỗi chính tả, câu lủng củng, một khái niệm gọi bằng nhiều tên. Không đổi nội dung.") },
    { title: t("Dịch sang tiếng Anh"), skill: null, text: t("Dịch {} sang tiếng Anh thành một tài liệu mới. Giữ nguyên bố cục, bảng và hình.") },
  ],
};

/** What the user may want after the last answer. Nothing when it only answered a question. */
export function nextSteps(entries: Entry[], skills: Skill[]): Next[] {
  const known = (entry: Entry): string[] => {
    const title = entry.kind === "user" ? entry.skill : entry.kind === "tool" && entry.action === "skill" && entry.ok ? entry.target : null;
    const id = skills.find((skill) => skill.title === title)?.id;
    return id && id in NEXT ? [id] : [];
  };
  const turn = entries.slice(entries.findLastIndex(({ kind }) => kind === "user"));
  if (turn.at(0)?.kind !== "user" || turn.some(({ kind }) => ["question", "outline", "offer", "error", "stopped"].includes(kind))) return [];
  // Something waits for the user first.
  if (turn.some((entry) => (entry.kind === "proposal" || entry.kind === "approval") && entry.state === "waiting")) return [];
  const accepted = turn.flatMap((entry) => (entry.kind === "proposal" && entry.state === "accepted" ? [entry.document] : []));
  const made = [...written(turn.filter((entry) => entry.kind === "tool")), ...accepted].at(-1);
  // A document that is changed later is still of the same kind.
  const skill = (made ? entries : turn).flatMap(known).at(-1);
  const steps = skill ? NEXT[skill]! : [];
  return steps.filter(({ text }) => made || !text.includes(IT)).map((step) => ({ ...step, text: step.text.replace(IT, () => made ?? "") }));
}
