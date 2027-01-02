// A scripted model server (OpenAI Chat Completions) that plays the part of the AI in the end-to-end test.
import { createServer } from "node:http";

export const KEY = "e2e-key";

const PLAN = `# Test plan: Đặt lịch khám

## 1. Phạm vi

### 1.1 Trong phạm vi

Đặt lịch và hủy lịch [[Biên bản họp.txt:1]].

## 2. Rủi ro

Lịch làm việc của bác sĩ đổi sát ngày.

## 3. Môi trường

Chrome và Edge bản mới nhất.

## 4. Chiến lược test

Boundary value cho hạn hủy 24 giờ [[src/booking.ts:2]].

## 5. Lịch

Hai vòng, mỗi vòng một tuần.
`;

const SRS = `# Đặc tả yêu cầu: Đặt lịch khám An Tâm

| Dự án | Đặt lịch khám An Tâm |
|---|---|
| Phiên bản | 1.0 |

[TOC]

## Giới thiệu

Trang web giúp bệnh nhân đặt lịch khám không cần gọi điện [[Biên bản họp.txt:1]].

## Yêu cầu chức năng

\`\`\`usecase
Hệ thống: Đặt lịch khám An Tâm
Bệnh nhân -> UC01, UC02
UC01 -> Dịch vụ email
UC01: Đặt lịch khám
UC02: Hủy lịch khám
\`\`\`

*Hình 1. Use case diagram*

| Mã | Tên | Actor |
|---|---|---|
| UC01 | Đặt lịch khám | Bệnh nhân |
| UC02 | Hủy lịch khám | Bệnh nhân |
`;
const USE_CASES = `### UC01 – Đặt lịch khám

1. Bệnh nhân chọn bác sĩ.
2. Hệ thống hiện các ca còn trống, mỗi ca 20 phút [[Biên bản họp.txt:3]].
3. Bệnh nhân chọn ca và xác nhận.

### UC02 – Hủy lịch khám

Bệnh nhân chỉ được hủy trước giờ khám 24 giờ [[src/booking.ts:2]].

## Luồng đặt lịch

\`\`\`flowchart
[Bệnh nhân]
B1: Chọn bác sĩ và ca khám
[Hệ thống]
B2: Ca còn trống?
B3: Lưu lịch, gửi email
Bắt đầu -> B1 -> B2
B2 -> B1: Không
B2 -> B3: Có
B3 -> Kết thúc
\`\`\`

*Hình 2. Flowchart đặt lịch*

## Vòng đời lịch khám

\`\`\`states
Bắt đầu -> Đã đặt: Bệnh nhân đặt lịch
Đã đặt -> Đã khám: Bác sĩ khám xong
Đã đặt -> Đã hủy: Bệnh nhân hủy [trước 24 giờ]
Đã khám, Đã hủy -> Kết thúc
\`\`\`

*Hình 3. Trạng thái của lịch khám*

## Đặt lịch qua mạng

\`\`\`sequence
Actor: Bệnh nhân
Bệnh nhân -> Trang web: Chọn ca khám
Trang web -> Máy chủ: Gửi yêu cầu
Nếu ca còn trống
Máy chủ --> Trang web: Mã lịch khám
Ngược lại
Máy chủ --> Trang web: Các ca khác
Hết
\`\`\`

*Hình 4. Đặt lịch khám*

## Dữ liệu

\`\`\`entities
[Bệnh nhân]
PK mã: int
họ_tên: varchar(100)
[Lịch khám]
PK mã: int
FK mã_bệnh_nhân: int
Bệnh nhân 1 - 0..n Lịch khám: đặt
\`\`\`

*Hình 5. Dữ liệu*

## Màn hình đặt lịch

\`\`\`wireframe
Màn hình: Đặt lịch khám
1 Ô nhập: Họ tên * || 2 Ô ngày: Ngày khám
3 Nút: Hủy | Đặt lịch
\`\`\`

*Hình 6. Màn hình đặt lịch*`;
const TESTS = `# Đặt lịch

| Mã | Yêu cầu | Tiêu đề | Các bước | Kết quả mong đợi | Ưu tiên |
|---|---|---|---|---|---|
| TC_DL_001 | UC01 | Đặt ca còn trống | 1. Chọn bác sĩ<br>2. Chọn ca 08:00<br>3. Xác nhận | Hiện "Đặt lịch thành công" | Cao |
| TC_DL_002 | UC01 | Đặt ca đã có người | 1. Chọn ca 08:20 đã kín | Ca không chọn được | Cao |

# Hủy lịch

| Mã | Yêu cầu | Tiêu đề | Các bước | Kết quả mong đợi | Ưu tiên |
|---|---|---|---|---|---|
| TC_HL_001 | UC02 | Hủy trước đúng 24 giờ | 1. Mở lịch<br>2. Bấm **Hủy** | Lịch chuyển sang "Đã hủy" [[src/booking.ts:2]] | Cao |
`;

const PROFESSIONAL = String.raw`\cover{title={Quy trình đặt lịch khám}, kind={Tài liệu quy trình}, project={Đặt lịch khám An Tâm}, version={1.0}}
\tableofcontents
\clearpage

\section{Giới thiệu}
Trang web giúp bệnh nhân đặt lịch khám [[Biên bản họp.txt:1]]. Mỗi ca khám dài \textbf{20 phút} [[Biên bản họp.txt:3]].

\section{Quy tắc}
\begin{datatable}{W{.15}|X}{\textbf{Mã} & \textbf{Quy tắc}}
BR01 & Chỉ được hủy trước giờ khám 24 giờ [[src/booking.ts:2]] \\\hline
BR02 & Hệ thống chạy $\ge 99{,}5\%$ thời gian (Giả định, cần xác nhận) \\\hline
\end{datatable}

\begin{figure}[H]\centering
\begin{usecase}
Bệnh nhân -> UC01
UC01: Đặt lịch khám
\end{usecase}
\caption{Use case diagram}
\end{figure}

\begin{figure}[H]\centering
\begin{flowchart}
B1: Chọn ca khám
B2: Nhận email xác nhận
Bắt đầu -> B1 -> B2 -> Kết thúc
\end{flowchart}
\caption{Flowchart đặt lịch}
\end{figure}

\begin{figure}[H]\centering
\begin{deployment}
[Máy bệnh nhân]
[Máy chủ web]
Node.js 20
Máy bệnh nhân -> Máy chủ web: HTTPS
\end{deployment}
\caption{Triển khai}
\end{figure}`;

const OPEN = `# Yêu cầu đổi lịch

## Phạm vi

Bệnh nhân đổi được lịch của mình. Lễ tân đổi hộ khi bệnh nhân gọi điện (Giả định, cần xác nhận).

## Quy tắc

| Mã | Quy tắc |
|---|---|
| BR01 | Đổi trước giờ khám 24 giờ [[src/booking.ts:2]] |
| BR02 | Mỗi lịch đổi được 2 lần (Giả định, cần xác nhận) |

## Điểm cần xác nhận

| STT | Nội dung | Đề xuất |
|---|---|---|
| 1 | Đổi lịch có mất phí không? | Không, nếu đổi trước 24 giờ |
| 2 | Đổi sang bác sĩ khác thì ai duyệt? | Lễ tân duyệt |
| 3 | Báo cho bệnh nhân bằng cách nào? | |
`;

const REMIND = `# Yêu cầu nhắc lịch

## Phạm vi

Hệ thống nhắc bệnh nhân trước giờ khám 2 giờ.

Lễ tân xem được danh sách tin đã gửi (Giả định, cần xác nhận).

## Quy tắc

| Mã | Quy tắc | Ghi chú |
|---|---|---|
| NL01 | Nhắc tối đa 2 lần cho một lịch | |
| NL02 | Không nhắc sau 21 giờ | |

## Điểm cần xác nhận

| STT | Câu hỏi | Đề xuất |
|---|---|---|
| 1 | Nhắc qua kênh nào? | SMS |
| 2 | Bệnh nhân có tắt được nhắc lịch không? | Có, trong hồ sơ |
`;

/** The same document after the customer has changed it in Word. */
const REMARKED = REMIND.replace("trước giờ khám 2 giờ", "trước giờ khám 3 giờ").replace("lịch | |", "lịch | Trừ ca cấp cứu |").replace("sau 21 giờ", "sau 20 giờ");

const RULES = `# Quy tắc hủy lịch

Khách hàng nên hủy lịch sớm nhất có thể để phòng khám kịp xếp người khác vào ca đó.

| Mã | Quy tắc |
|---|---|
| BR01 | Hủy trước giờ khám 24 giờ [[src/booking.ts:2]] |
| BR02 | Hủy muộn mất cọc |

## Thông báo

Lễ tân gọi điện cho khách.
`;

const SLIDES = `# Đặt lịch khám An Tâm

Trình duyệt SRS cho Ban giám đốc

> Chào mọi người. Hôm nay cần chốt phạm vi giai đoạn 1.

## Bệnh nhân đặt lịch mà không cần gọi điện

### 2
use case trong giai đoạn 1

### 20 phút
mỗi ca khám [[Biên bản họp.txt:3]]

### 24 giờ
là hạn hủy lịch trước giờ khám [[src/booking.ts:2]]

> Số liệu lấy từ biên bản họp ngày đầu.

## Hệ thống chỉ giữ ca khi ca còn trống

- Chọn bác sĩ và ca khám
- Ca đã có người thì chọn lại
- Email xác nhận gửi ngay

\`\`\`flowchart
[Bệnh nhân]
B1: Chọn bác sĩ và ca
[Hệ thống]
B2: Ca còn trống?
B3: Lưu lịch, gửi email
Bắt đầu -> B1 -> B2
B2 -> B1: Không
B2 -> B3: Có
B3 -> Kết thúc
\`\`\`

## Cần Ban giám đốc quyết định trước ngày 15

| Việc | Phương án | Đề xuất |
|---|---|---|
| Đổi lịch thay vì hủy | Có, không | Có |
| Cọc khi hủy muộn | Mất cọc, hoàn một nửa | Mất cọc |

> Dừng ở đây để hỏi từng ý.
`;

const step = (text, state) => ({ text, state });

const REPORT = `# Báo cáo test vòng 3

## 1. Kết quả

Kết quả theo module như Bảng 1.

**Bảng 1. Kết quả theo module**

| Module | Tổng | Pass | Fail | Blocked |
|---|---:|---:|---:|---:|
| Đặt lịch [[Biên bản họp.txt:3]] | 60 | 54 | 4 | 2 |
| Hủy lịch | 40 | 39 | 1 | 0 |
| **Tổng cộng** | **100** | **93** | **5** | **2** |

## 2. Kế hoạch vòng 4

\`\`\`gantt
Sửa lỗi: 05/01/2026 - 09/01/2026 | 60% | Dev
Chạy lại: 12/01/2026 - 16/01/2026 | Tester
Nghiệm thu: 19/01/2026
\`\`\`

*Hình 1. Kế hoạch vòng 4*
`;

/** What the AI does for each request of the test: calls of tools, then an answer. */
const SOLUTION = `# API tra cứu lịch

| Dữ liệu vào | |
|---|---|
| **Tên trường** | **Mô tả** |
| phone | Số điện thoại |

| STT | Xử lý |
|---|---|

1. Kiểm tra số điện thoại:
   - Sai độ dài: trả lỗi.
2. Tìm lịch:

   \`\`\`sql
   SELECT id FROM appointment WHERE phone = :phone
   \`\`\`
`;

const SCRIPTS = [
  [
    "Viết SRS",
    ["use_skill", { name: "srs" }],
    ["list_files", {}],
    ["read_file", { path: "Biên bản họp.txt" }],
    ["search", { text: "24" }],
    ["write_document", { name: "SRS.docx", content: SRS }],
    ["add_to_document", { name: "SRS.docx", content: USE_CASES }],
    ["check_document", { name: "SRS.docx" }],
    "Tôi đã viết **SRS.docx** với 2 use case.\n\nCần bạn xác nhận:\n- Bệnh nhân có được đổi lịch thay vì hủy không?",
  ],
  [
    "Thêm email",
    ["edit_document", { name: "SRS.docx", old: "3. Bệnh nhân chọn ca và xác nhận.", new: "3. Bệnh nhân chọn ca và xác nhận.\n4. Hệ thống gửi email xác nhận." }],
    "Đã thêm bước gửi email xác nhận vào UC01.",
  ],
  [
    "Viết test case",
    ["write_document", { name: "Test case.xlsx", content: TESTS }],
    [
      "boundary_values",
      { fields: [{ name: "Số điện thoại", kind: "digits", min: "10", max: "10", required: true }], document: "Test case.xlsx", sheet: "Boundary value" },
    ],
    ["trace_coverage", { requirements: "SRS.docx", tests: "Test case.xlsx" }],
    "Đã viết 3 test case. Mọi yêu cầu đều có test.",
  ],
  [
    "Lập kịch bản cho màn hình",
    ["use_skill", { name: "solution-design" }],
    [
      "screen_tests",
      {
        screen: "Tra cứu lịch",
        code: "TC_TC",
        submit: "Tra cứu",
        controls: [
          { name: "Số điện thoại", kind: "digits", required: true, min: "10", max: "10", message: "Số điện thoại gồm 10 chữ số" },
          { name: "Trạng thái", kind: "select", options: ["Đã đặt", "Đã hủy"] },
          { name: "Tra cứu", kind: "button", effect: "Hiện các lịch của số điện thoại" },
        ],
        document: "Kịch bản tra cứu.xlsx",
        sheet: "Tra cứu lịch",
      },
    ],
    ["write_document", { name: "Giải pháp.docx", content: SOLUTION }],
    "Đã lập kịch bản cho màn hình Tra cứu lịch.",
  ],
  [
    "Phân tích ảnh hưởng của thay đổi: Cho hủy lịch",
    ["use_skill", { name: "change-impact" }],
    ["impact_of_change", { change: "Cho hủy lịch trước 12 giờ", requirements: ["UC02"], words: ["24 giờ"] }],
    (found) => (found.includes("wireframe") && found.includes("TC_02") ? "Có 7 chỗ bị đụng tới." : `Thiếu chỗ: ${found}`),
  ],
  [
    "Chọn test chạy lại sau khi sửa phần gia hạn",
    ["use_skill", { name: "regression-tests" }],
    ["tests_to_repeat", { since: "Vòng 1", requirements: ["UC03"] }],
    [
      "create_test_run",
      {
        run: "Kiểm tra gia hạn",
        since: "Vòng 1",
        tests: [
          { document: "Test thư viện.xlsx", id: "TC_GH_01", reason: "Code gia hạn vừa sửa" },
          { document: "Test thư viện.xlsx", id: "TC_MS_02", reason: "Dùng chung giới hạn số sách" },
        ],
      },
    ],
    (found) => (found.includes("is ready") ? "Đã lập test run có 2 test cho phần gia hạn." : `Không lập được: ${found}`),
  ],
  [
    "Lập API test cho thư viện",
    ["use_skill", { name: "api-tests" }],
    ["read_api", { path: "API/library-openapi.yaml" }],
    ["read_api", { path: "API/library-openapi.yaml", operations: ["POST /books"] }],
    ["api_tests", { path: "API/library-openapi.yaml", operations: ["Sách"], code: "TC_SACH", document: "API test.xlsx", sheet: "Sách" }],
    (found) => {
      const lines = found.match(/POST \/books \(lines (\d+)-(\d+)\)/);
      return `Đã lập test cho 3 endpoint. Mỗi ISBN chỉ có một đầu sách ${lines ? `[[API/library-openapi.yaml:${lines[1]}-${lines[2]}]]` : "(không thấy)"}.`;
    },
  ],
  [
    "Viết quy trình",
    // The first try has a mistake, as with a real AI.
    ["write_document", { name: "Quy trình.pdf", content: PROFESSIONAL.replace("{Giới thiệu}", "{Giới thiệu") }],
    ["edit_document", { name: "Quy trình.pdf", old: "\\section{Giới thiệu\n", new: "\\section{Giới thiệu}\n" }],
    ["check_document", { name: "Quy trình.pdf" }],
    "Đã viết **Quy trình.pdf**.",
  ],
  ["theo mẫu của Mẫu SRS.docx", ["follow_sample", { document: "Quy trình.pdf", sample: "Mẫu SRS.docx" }], "Quy trình.pdf giờ trông giống **Mẫu SRS.docx**."],
  [
    "Viết hướng dẫn",
    ["show_plan", { steps: [step("Hỏi người đọc", "doing"), step("Xem ảnh", "todo"), step("Viết", "todo")] }],
    [
      "ask_user",
      {
        questions: [
          { question: "Hướng dẫn này viết cho ai?", options: ["Bệnh nhân", "Lễ tân"], multiple: false },
          { question: "Cần những phần nào?", options: ["Đặt lịch", "Hủy lịch"], multiple: true },
        ],
      },
    ],
    "Bạn chọn giúp tôi ở trên nhé.",
  ],
  [
    "Hướng dẫn này viết cho ai?",
    ["show_plan", { steps: [step("Hỏi người đọc", "done"), step("Xem ảnh", "doing"), step("Viết", "todo")] }],
    ["read_file", { path: "Màn hình (1).png" }],
    ["write_document", { name: "Hướng dẫn.docx", content: "# Hướng dẫn đặt lịch\n\n1. Chọn ca khám.\n\n![Chọn ca](Màn hình (1).png)\n\n*Hình 1. Chọn ca khám*" }],
    ["show_plan", { steps: [step("Hỏi người đọc", "done"), step("Xem ảnh", "done"), step("Viết", "done")] }],
    "## Tóm tắt hướng dẫn\n\nBa bước để đặt lịch.",
  ],
  [
    "Sửa Hướng dẫn.docx theo các nhận xét",
    ["edit_document", { name: "Hướng dẫn.docx", old: "1. Chọn ca khám.", new: "1. Chọn ca khám còn trống." }],
    "Đã sửa theo nhận xét.",
  ],
  [
    "Kết nối Notion",
    ["suggest_service", {}],
    ["suggest_service", { address: "https://mcp.notion.com/mcp", title: "Ghi chú", reason: "Để đọc ghi chú họp của đội." }],
    "Bạn bấm Kết nối ở trên nhé.",
  ],
  ["Tạo việc cho đội", ["service_viec_cua_doi_create_issue", { text: "Gửi email nhắc lịch" }], "Bạn bấm Đồng ý để tôi tạo việc nhé."],
  ["Đồng ý: Việc của đội", "Đã tạo AT-12."],
  ["Không, đừng làm việc này", "Tôi không tạo nữa."],
  ["Soạn ghi chú", ["write_document", { name: "Ghi chú.docx", content: "# Ghi chú\n\nHọp thứ Hai.\n\nPhòng 201.\n" }], "Bạn xem ghi chú tôi đề xuất nhé."],
  [
    "Dời buổi họp",
    ["edit_document", { name: "Ghi chú.docx", old: "Họp thứ Hai.", new: "Họp thứ Tư." }],
    ["edit_document", { name: "Ghi chú.docx", old: "Phòng 201.", new: "Phòng 305." }],
    "Tôi đề xuất dời sang thứ Tư, phòng 305.",
  ],
  ["Thêm người dự", ["edit_document", { name: "Ghi chú.docx", old: "Phòng 201.", new: "Phòng 201.\n\nCó bác sĩ Lan." }], "Tôi đã thử thêm bác sĩ Lan."],
  ["Tra việc của đội", ["service_viec_cua_doi_search_issues", { text: "đặt lịch" }], "Theo Việc của đội, AT-12 đang mở."],
  [
    "Tra quy định chung",
    ["search", { text: "hồ sơ" }],
    ["read_file", { path: "@Quy định chung/luu-tru.txt" }],
    "Hồ sơ phải giữ 10 năm [[@Quy định chung/luu-tru.txt:3]].",
  ],
  [
    "Đối chiếu file khách gửi",
    ...["Khóa tài khoản sau 5 lần", "Giờ đã có người đặt", "Phiếu nhập đã duyệt", "Chỉ giữ ca còn trống"].map((text) => ["search", { text }]),
    (found) => {
      const source = (name) => {
        const place = found.match(new RegExp(`^Khách gửi/${name}:\\d+`, "m"));
        return place ? `[[${place[0]}]]` : `(không thấy trong ${name})`;
      };
      return [
        `- Khóa tài khoản sau 5 lần nhập sai ${source("Yêu cầu.docx")}`,
        `- Giờ đã có người đặt thì gợi ý giờ khác ${source("Kết quả test.xlsx")}`,
        `- Phiếu nhập đã duyệt không được sửa ${source("Kho.pdf")}`,
        `- Chỉ giữ ca còn trống ${source("Trình duyệt.pptx")}`,
      ].join("\n");
    },
  ],
  ["Viết yêu cầu đổi lịch", ["write_document", { name: "Đổi lịch.docx", content: OPEN }], "Đã viết **Đổi lịch.docx**."],
  [
    "Tôi trả lời các điểm cần xác nhận trong Đổi lịch.docx",
    ["edit_document", { name: "Đổi lịch.docx", old: "đổi được 2 lần (Giả định, cần xác nhận)", new: "đổi được 2 lần, không mất phí" }],
    [
      "edit_document",
      {
        name: "Đổi lịch.docx",
        old: "| 1 | Đổi lịch có mất phí không? | Không, nếu đổi trước 24 giờ |\n| 2 | Đổi sang bác sĩ khác thì ai duyệt? | Lễ tân duyệt |\n| 3 |",
        new: "| 1 |",
      },
    ],
    "Đã cập nhật theo câu trả lời.",
  ],
  [
    "Tìm chỗ mâu thuẫn giữa các file",
    ["use_skill", { name: "find-contradictions" }],
    ["read_contradictions", {}],
    [
      "save_contradictions",
      {
        contradictions: [
          {
            about: "Thời lượng một ca khám",
            sides: [
              { source: "Email bổ sung.txt", quote: "Mỗi ca khám dài 30 phút", says: "30 phút" },
              { source: "Biên bản họp.txt", quote: "Mỗi ca khám dài 20 phút", says: "20 phút" },
            ],
            proposal: "Theo email vì mới hơn biên bản.",
          },
          {
            about: "Hạn hủy lịch khám",
            sides: [
              { source: "Email bổ sung.txt", quote: "hủy lịch trước giờ khám 6 giờ", says: "6 giờ" },
              { source: "SRS.docx", quote: "Bệnh nhân chỉ được hủy trước giờ khám 12 giờ", says: "12 giờ" },
              { source: "src/booking.ts", quote: "CANCEL_BEFORE_HOURS = 12", says: "12 giờ" },
            ],
            effect: "Hệ thống chặn nhầm người hủy trước giờ khám 6 đến 12 giờ.",
            proposal: "Hỏi lại phòng khám.",
            serious: true,
          },
          {
            about: "Chỗ không có thật",
            sides: [
              { source: "Email bổ sung.txt", quote: "Phí khám 500.000 đồng", says: "500.000 đồng" },
              { source: "SRS.docx", quote: "Phí khám 300.000 đồng", says: "300.000 đồng" },
            ],
          },
        ],
      },
    ],
    "Có 2 chỗ nói khác nhau. Cần chốt hạn hủy lịch trước.",
  ],
  [
    "Tôi đã chốt các chỗ nguồn nói khác nhau",
    ["edit_document", { name: "SRS.docx", old: "Bệnh nhân chỉ được hủy trước giờ khám 12 giờ", new: "Bệnh nhân chỉ được hủy trước giờ khám 6 giờ" }],
    "Đã sửa SRS.docx theo hạn 6 giờ. File src/booking.ts vẫn ghi 12 giờ.",
  ],
  ["Viết yêu cầu nhắc lịch", ["write_document", { name: "Nhắc lịch.docx", content: REMIND }], "Đã viết yêu cầu nhắc lịch."],
  ["Viết bản khách đã sửa", ["write_document", { name: "Khách sửa.docx", content: REMARKED }], "Đã viết bản khách sửa."],
  [
    "Tôi trả lời các điểm cần xác nhận trong Nhắc lịch.docx",
    ["read_questions", {}],
    [
      "edit_document",
      {
        name: "Nhắc lịch.docx",
        old: "## Điểm cần xác nhận\n\n| STT | Câu hỏi | Đề xuất |\n|---|---|---|\n| 1 | Nhắc qua kênh nào? | SMS |\n| 2 | Bệnh nhân có tắt được nhắc lịch không? | Có, trong hồ sơ |",
        new: "## Kênh nhắc\n\nNhắc qua SMS. Bệnh nhân gọi lễ tân để tắt.",
      },
    ],
    "Đã cập nhật yêu cầu nhắc lịch.",
  ],
  ["Viết quy tắc hủy lịch", ["write_document", { name: "Quy tắc.docx", content: RULES }], "Đã viết quy tắc."],
  [
    "Viết lại đoạn này ngắn gọn hơn",
    [
      "edit_document",
      {
        name: "Quy tắc.docx",
        old: "Khách hàng nên hủy lịch sớm nhất có thể để phòng khám kịp xếp người khác vào ca đó.",
        new: "Hủy càng sớm càng tốt.",
        more: [{ old: "Hủy muộn mất cọc", new: "Hủy muộn mất nửa tiền cọc" }],
      },
    ],
    "Đã rút gọn.",
  ],
  [
    "Review Quy tắc.docx",
    ["use_skill", { name: "review-document" }],
    ["read_document", { name: "Quy tắc.docx" }],
    [
      "comment_document",
      {
        name: "Quy tắc.docx",
        comments: [
          { quote: "| BR01 | Hủy trước giờ khám 24 giờ [[src/booking.ts:2]] |", text: "Tester: chưa rõ đúng 24 giờ thì có được hủy không." },
          { quote: "Lễ tân gọi điện cho khách.", text: "Developer: gọi khi nào, không nghe máy thì sao?" },
          { quote: "", text: "Khách hàng: Thiếu quy tắc hoàn cọc." },
        ],
      },
    ],
    "Có 3 chỗ cần xem lại.",
  ],
  [
    "Sửa Quy tắc.docx theo các nhận xét",
    ["edit_document", { name: "Quy tắc.docx", old: "Hủy trước giờ khám 24 giờ", new: "Hủy trước giờ khám ít nhất 24 giờ" }],
    "Đã sửa theo 2 nhận xét.",
  ],
  [
    "Các chỗ sau viết theo yêu cầu cũ",
    ["trace_project", {}],
    ["edit_document", { name: "Test case.xlsx", old: "Hủy trước đúng 24 giờ", new: "Hủy trước đúng 12 giờ" }],
    ["trace_project", {}],
    "Đã sửa TC_HL_001 theo hạn 12 giờ.",
  ],
  [
    "Làm slide trình bày SRS.pptx từ SRS.docx",
    ["use_skill", { name: "slides" }],
    ["read_document", { name: "SRS.docx" }],
    ["write_document", { name: "SRS.pptx", content: SLIDES }],
    "Đã làm 4 slide, trình bày khoảng 8 phút.",
  ],
  [
    "Rút gọn tiêu đề slide này",
    ["edit_document", { name: "SRS.pptx", old: "## Hệ thống chỉ giữ ca khi ca còn trống", new: "## Chỉ giữ ca còn trống" }],
    "Đã rút gọn tiêu đề của slide 3.",
  ],
  [
    "Tên tài liệu: Test plan.docx",
    ["use_skill", { name: "test-plan" }],
    [
      "propose_outline",
      {
        document: "Test plan.docx",
        sections: [
          { title: "1. Phạm vi", level: 1, note: "Đặt lịch và hủy lịch" },
          { title: "Trong phạm vi", level: 2 },
          { title: "Ngoài phạm vi", level: 2, note: "Thanh toán" },
          { title: "Môi trường", level: 1 },
          { title: "Chiến lược test", level: 1, note: "Phân vùng tương đương, boundary value" },
          { title: "Rủi ro", level: 1 },
        ],
      },
    ],
    "Bạn xem dàn ý ở trên nhé.",
  ],
  ["Viết Test plan.docx theo dàn ý tôi đã sửa", ["write_document", { name: "Test plan.docx", content: PLAN }], "Đã viết đủ 5 mục."],
  ["Viết báo cáo test", ["write_document", { name: "Báo cáo test.docx", content: REPORT }], "Đã viết báo cáo."],
  ["Ảnh ở vùng này", "Đã xem vùng bạn khoanh."],
  ["Lưu ý ảnh này", "Đã xem ảnh bạn dán."],
  ["Đọc rất nhiều", "Đã đọc rất nhiều."],
  ["Quy định về thanh toán", "Không có file nào nói về thanh toán."],
  // Long enough to do something else meanwhile.
  ["Kể chuyện ngắn", "Ngày xưa có một bản mẫu. ".repeat(250)],
  ["Việc kế tiếp", "Đã làm việc kế tiếp."],
  [
    "Lưu mẫu",
    [
      "save_skill",
      {
        title: "SRS mẫu An Tâm",
        description: "Write an SRS like the sample of An Tâm.",
        summary: "Viết SRS theo mẫu của An Tâm",
        instructions: "# SRS of An Tâm\n\n1. Read the minutes.",
      },
    ],
    "Đã lưu skill.",
  ],
];

const MODELS = [
  { id: "fake-old", name: "Fake cũ", created: 1, context_length: 200_000, supported_parameters: ["tools"] },
  { id: "fake", name: "Fake mới", created: 2, context_length: 200_000, supported_parameters: ["tools", "reasoning"] },
  { id: "fake-embedding", created: 3 },
];

function text(content) {
  return typeof content === "string" ? content : (content ?? []).map((part) => part.text ?? "").join("\n");
}

/** What the AI does next: a tool call or its answer. */
function next(messages) {
  // The pictures that a tool shows can come in a message of their own.
  const last = messages.findLastIndex((message, index) => message.role === "user" && messages[index - 1]?.role !== "tool");
  const request = text(messages[last].content);
  const results = messages.slice(last).filter((message) => message.role === "tool");
  const done = results.length;
  const code = /check with the code "(\d+)"/.exec(request);
  if (code) return done ? "Xong." : ["check", { code: code[1] }];
  // The first message also holds the instructions.
  const said = request.split("Message of the user:").at(-1);
  if (said.includes("Summarise the conversation")) return "- **Đã chốt**: ca khám dài 20 phút";
  if (said.includes("Kể chuyện dài")) return "Ngày xưa có một dự án phần mềm. ".repeat(400);
  const script = SCRIPTS.find(([name]) => said.includes(name));
  if (!script) throw new Error(`unexpected request: ${said.slice(-300)}`);
  const step = script[done + 1];
  return typeof step === "function" ? step(results.map(({ content }) => text(content)).join("\n")) : step;
}

export async function startFakeModel(delay) {
  const requests = [];
  const server = createServer(async (request, response) => {
    const chunks = [];
    for await (const chunk of request) chunks.push(chunk);
    if (request.headers.authorization !== `Bearer ${KEY}`) return response.writeHead(401).end("{}");
    if (request.url.endsWith("/models")) return response.end(JSON.stringify({ object: "list", data: MODELS }));
    const body = JSON.parse(Buffer.concat(chunks).toString());
    requests.push(body);
    const wait = (time) => new Promise((resolve) => setTimeout(resolve, time));
    await wait(delay);
    const heavy = JSON.stringify(body.messages.at(-1)).includes("Đọc rất nhiều");
    const tools = (body.tools ?? []).map((tool) => tool.function.name);
    // Without tools it is about something else, such as a title for the conversation.
    const now = tools.length > 0 ? next(body.messages) : "Xong.";
    const chunk = (choice) => ({ id: "c", object: "chat.completion.chunk", created: 1, model: "fake", choices: [{ index: 0, finish_reason: null, ...choice }] });
    const send = (event) => response.write(`data: ${JSON.stringify(event)}\n\n`);
    response.writeHead(200, { "content-type": "text/event-stream" });
    if (typeof now === "string") {
      for (const part of now.match(/[^]{1,12}/g)) {
        if (response.destroyed) return;
        send(chunk({ delta: { role: "assistant", content: part } }));
        await wait(10);
      }
    } else {
      const name = tools.find((tool) => tool.endsWith(now[0]));
      const call = { index: 0, id: `call_${body.messages.length}`, type: "function", function: { name, arguments: JSON.stringify(now[1]) } };
      send(chunk({ delta: { role: "assistant", tool_calls: [call] } }));
    }
    send({
      ...chunk({ delta: {}, finish_reason: typeof now === "string" ? "stop" : "tool_calls" }),
      usage: heavy
        ? { prompt_tokens: 162_000, completion_tokens: 5, total_tokens: 162_005, prompt_tokens_details: { cached_tokens: 100_000 } }
        : { prompt_tokens: 20_000, completion_tokens: 5, total_tokens: 20_005, prompt_tokens_details: { cached_tokens: 12_000 } },
    });
    response.end("data: [DONE]\n\n");
  });
  await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
  return { url: `http://127.0.0.1:${server.address().port}/v1`, requests, stop: () => server.close() };
}
