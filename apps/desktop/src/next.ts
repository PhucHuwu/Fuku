// What people usually do after a kind of document. Fixed rules: they cost nothing and are there at once.
import type { Entry, Skill } from "./api";
import { written } from "./logic";

export type Next = { title: string; skill: string | null; text: string };

/** Stands for the document that was just written. */
const IT = "{}";

const NEXT: Record<string, Next[]> = {
  "meeting-minutes": [
    { title: "Làm rõ yêu cầu", skill: "clarify-requirements", text: "Tìm những điểm chưa rõ trong {}" },
    { title: "Xem ảnh hưởng tới tài liệu đã có", skill: "change-impact", text: "Phân tích ảnh hưởng của những điều đã chốt trong {} tới các tài liệu hiện có" },
    { title: "Soạn email gửi biên bản", skill: null, text: "Soạn email ngắn gửi {} cho người dự họp, nhắc lại việc cần làm và hạn của từng người." },
  ],
  "clarify-requirements": [
    {
      title: "Soạn email hỏi khách hàng",
      skill: null,
      text: "Soạn email hỏi khách hàng những điểm chưa rõ vừa tìm được. Điểm nào chặn việc thì để lên đầu, mỗi câu hỏi trả lời được trong một dòng.",
    },
    { title: "Viết SRS", skill: "srs", text: "Viết SRS cho dự án này, điểm nào chưa rõ thì ghi giả định" },
  ],
  srs: [
    { title: "Rà soát tài liệu", skill: "review-requirements", text: "Rà soát {}" },
    { title: "Viết user story", skill: "user-stories", text: "Viết user story và acceptance criteria từ {}" },
    { title: "Viết test case", skill: "test-cases", text: "Viết test case cho {}" },
  ],
  "code-to-spec": [
    { title: "Viết SRS", skill: "srs", text: "Viết SRS từ {}" },
    { title: "Rà soát tài liệu", skill: "review-requirements", text: "Rà soát {}" },
    { title: "Viết test case", skill: "test-cases", text: "Viết test case cho {}" },
  ],
  "user-stories": [
    { title: "Rà soát user story", skill: "review-requirements", text: "Rà soát {}" },
    { title: "Viết test case", skill: "test-cases", text: "Viết test case cho {}" },
    { title: "Chia đầu việc", skill: null, text: "Chia các user story trong {} thành đầu việc cho đội phát triển và tester. Việc nào phải xong trước thì nói rõ." },
  ],
  "process-description": [
    { title: "Đưa vào SRS", skill: "srs", text: "Viết SRS có quy trình trong {}" },
    { title: "Viết user story", skill: "user-stories", text: "Viết user story và acceptance criteria từ {}" },
    { title: "Viết test case", skill: "test-cases", text: "Viết test case cho các bước và ngoại lệ trong {}" },
  ],
  "use-case-diagram": [
    { title: "Viết SRS", skill: "srs", text: "Viết SRS đủ các use case trong {}" },
    { title: "Viết user story", skill: "user-stories", text: "Viết user story và acceptance criteria cho các use case trong {}" },
  ],
  "state-diagram": [
    { title: "Viết test case", skill: "test-cases", text: "Viết test case cho các lần đổi trạng thái trong {}, cả những lần không được phép" },
    { title: "Rà soát tài liệu", skill: "review-requirements", text: "Rà soát {}" },
  ],
  "review-requirements": [
    { title: "Sửa theo kết quả rà soát", skill: null, text: "Sửa tài liệu yêu cầu theo kết quả vừa rà. Điểm nào cần người quyết định thì hỏi tôi trước." },
    { title: "Soạn câu hỏi cho khách hàng", skill: "clarify-requirements", text: "Soạn câu hỏi gửi khách hàng cho những điểm vừa rà mà chỉ họ quyết định được" },
  ],
  "review-document": [
    { title: "Review bằng góc nhìn khác", skill: "review-document", text: "Review lại tài liệu vừa rồi bằng hai góc nhìn chưa dùng. Không nhắc lại điều đã ghi." },
    { title: "Soạn câu hỏi cho khách hàng", skill: "clarify-requirements", text: "Soạn câu hỏi gửi khách hàng cho những nhận xét vừa ghi mà chỉ họ quyết định được" },
  ],
  "answer-feedback": [
    { title: "Soạn email gửi lại", skill: null, text: "Soạn email ngắn gửi lại người góp ý kèm {}: đã sửa gì, ý nào giữ nguyên và vì sao, ý nào cần họ làm rõ." },
    { title: "Xem ảnh hưởng của các ý đã sửa", skill: "change-impact", text: "Phân tích ảnh hưởng của những ý đã tiếp thu trong {} tới các tài liệu và test hiện có" },
  ],
  "change-impact": [
    { title: "Cập nhật tài liệu bị ảnh hưởng", skill: null, text: "Cập nhật các tài liệu bị ảnh hưởng theo kết quả phân tích vừa rồi. Kể lại những chỗ đã sửa." },
    { title: "Viết thêm test case", skill: "test-cases", text: "Viết thêm test case cho phần thay đổi vừa phân tích" },
  ],
  "solution-design": [
    { title: "Viết test case", skill: "test-cases", text: "Viết test case cho các API và màn hình trong {}" },
    { title: "Phân tích ảnh hưởng", skill: "change-impact", text: "Phân tích ảnh hưởng của giải pháp trong {} tới các tài liệu và chức năng hiện có" },
  ],
  "test-plan": [{ title: "Viết test case", skill: "test-cases", text: "Viết test case cho phạm vi trong {}" }],
  "test-cases": [
    { title: "Sinh dữ liệu test", skill: "test-data", text: "Sinh dữ liệu test cho {}" },
    { title: "Đối chiếu với yêu cầu", skill: "traceability", text: "Đối chiếu yêu cầu với {}" },
    { title: "Lập test plan", skill: "test-plan", text: "Lập test plan dựa trên {}" },
  ],
  "test-data": [
    { title: "Viết test case", skill: "test-cases", text: "Viết test case dùng dữ liệu trong {}" },
    { title: "Lập test plan", skill: "test-plan", text: "Lập test plan dựa trên các tài liệu test hiện có" },
  ],
  traceability: [
    { title: "Viết test case còn thiếu", skill: "test-cases", text: "Viết test case cho những yêu cầu chưa có test vừa tìm được" },
    { title: "Lập test plan", skill: "test-plan", text: "Lập test plan dựa trên các tài liệu test hiện có" },
  ],
  "test-report": [
    { title: "Viết bug report", skill: "bug-report", text: "Viết bug report cho các lỗi trong {}" },
    { title: "Tóm tắt cho ban giám đốc", skill: null, text: "Tóm tắt {} thành 5 gạch đầu dòng cho ban giám đốc: đã test gì, còn lỗi gì, có nên phát hành không." },
    { title: "Làm slide báo cáo", skill: "slides", text: "Làm slide báo cáo cho ban giám đốc từ {}, khoảng 10 phút trình bày" },
  ],
  slides: [
    {
      title: "Viết lời nói cho từng slide",
      skill: "slides",
      text: "Viết lời nói đầy đủ cho từng slide trong {}, đặt vào ghi chú của người nói. Không đổi nội dung trên slide.",
    },
    { title: "Đoán câu hỏi của người nghe", skill: null, text: "Người nghe có thể hỏi gì sau khi xem {}? Liệt kê tối đa 10 câu, kèm câu trả lời ngắn và nguồn." },
    { title: "Bản 5 phút", skill: "slides", text: "Rút {} còn tối đa 4 slide cho buổi họp 5 phút, lưu thành file mới" },
  ],
  "bug-report": [
    { title: "Chọn test case chạy lại", skill: null, text: "Chọn những test case cần chạy lại sau khi sửa lỗi vừa ghi, xếp theo mức ưu tiên và nêu lý do ngắn." },
    { title: "Viết test case cho lỗi này", skill: "test-cases", text: "Viết test case để lỗi vừa ghi không lặp lại" },
  ],
  "user-guide": [
    { title: "Soát câu chữ", skill: null, text: "Soát câu chữ của {}: lỗi chính tả, câu lủng củng, một khái niệm gọi bằng nhiều tên. Không đổi nội dung." },
    { title: "Dịch sang tiếng Anh", skill: null, text: "Dịch {} sang tiếng Anh thành một tài liệu mới. Giữ nguyên bố cục, bảng và hình." },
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
  const made = written(turn.filter((entry) => entry.kind === "tool")).at(-1);
  // A document that is changed later is still of the same kind.
  const skill = (made ? entries : turn).flatMap(known).at(-1);
  const steps = skill ? NEXT[skill]! : [];
  return steps.filter(({ text }) => made || !text.includes(IT)).map((step) => ({ ...step, text: step.text.replace(IT, () => made ?? "") }));
}
