# Fuku – Kế hoạch phát triển

Ứng dụng desktop giúp BA và Tester tạo tài liệu (SRS, test case) bằng AI, không cần biết code. Phần AI do các CLI có sẵn đảm nhiệm: OpenCode, Claude Code, Codex, Antigravity.

Cập nhật: 23/12/2026

## 1. Các quyết định đã chốt

| Vấn đề | Quyết định | Hệ quả |
|---|---|---|
| Người dùng đầu tiên | BA và Tester | Bản đầu chỉ làm SRS và test case. PM để sau |
| Phân phối | Nội bộ hoặc mã nguồn mở | Chỉ dùng thư viện có giấy phép mở, không dùng AGPL |
| Tài khoản AI | Người dùng tự có | Đăng nhập phải làm được trong giao diện, không cần terminal |
| Mạng | Không bắt buộc nội bộ | Được dùng model trên cloud |
| Nền tảng | Windows trước, macOS sau | Mọi mốc đều nghiệm thu trên Windows |
| Ngôn ngữ | Tiếng Việt | Giao diện và tài liệu đều bằng tiếng Việt |
| Công nghệ | Tauri 2, lõi Rust, giao diện React + TypeScript | Bộ cài nhẹ, không cần Node trên máy người dùng |
| Template | Người dùng đưa file mẫu, agent trích xuất | Là tính năng lõi của bản đầu, không phải phần mở rộng |
| Thời hạn | Không giới hạn | Đi theo điều kiện nghiệm thu, không theo ngày |

## 2. Những gì đã thử

Thử với file mẫu tự tạo. Chi tiết và những gì chưa thử nằm trong [phase-0.md](phase-0.md).

| Câu hỏi | Kết quả |
|---|---|
| Một chương trình có điều khiển được nhiều engine không? | **Được**, trên cả Windows và Linux. Claude Code và Codex được gọi thẳng qua chế độ dòng lệnh, OpenCode qua giao thức ACP |
| Custom provider có dùng được không? | **Được** với cả ba, nhưng mỗi engine cần một chuẩn API khác nhau (mục 6) |
| Có chặn được agent chạy lệnh trên máy không? | **Được.** Cả ba đều không ghi được file khi model cố chạy lệnh. Codex phải tắt thêm vài công cụ trong cấu hình |
| App có từ chối được nội dung thiếu nguồn không? | **Được.** Agent chỉ lưu được qua công cụ của app, và công cụ này trả lỗi khi thiếu nguồn |
| Model thật có gán nhãn đúng không? | **Được với 4 file mẫu tự tạo.** Chưa biết với tài liệu thật |
| Đăng nhập không cần terminal được không? | **Có đường làm.** OpenCode có API cho đăng nhập ChatGPT, GitHub Copilot và nhập API key. Chưa thử với tài khoản thật |
| File Word mẫu có thành template được không? | **Được.** Giữ nguyên logo, đầu trang, chân trang, kiểu chữ, bảng; nhân được số use case và số dòng |
| File Excel mẫu thì sao? | **Được, nếu sửa trực tiếp bên trong file.** Thư viện phổ biến ExcelJS làm mất biểu đồ, thậm chí lỗi khi mở |
| Antigravity | Mới thử bắt tay kết nối: có hỗ trợ ACP, đăng nhập bằng Google hoặc Gemini API key. Không thấy khai báo custom provider |

**Còn lại của giai đoạn 0:** đăng nhập tài khoản thật trên máy Windows và gán nhãn tài liệu thật của công ty.

## 3. Người dùng sẽ thao tác thế nào

1. **Kết nối tài khoản (một lần).** App hỏi "Bạn đang có tài khoản nào?": ChatGPT, Claude, GitHub Copilot, API key, hoặc máy chủ riêng. Có nút **Kiểm tra kết nối**, lỗi được giải thích bằng tiếng Việt.
2. **Tạo template (một lần cho mỗi loại tài liệu).** Kéo vào 1–3 file SRS hoặc test case cũ. App hiện file gốc đã tô màu: phần giữ nguyên, phần cần điền, phần lặp lại. Người dùng bấm để sửa chỗ nhận sai rồi lưu.
3. **Tạo SRS.** Thả tài liệu nguồn (biên bản họp, email, tài liệu cũ), trả lời câu hỏi làm rõ, duyệt dàn ý, đọc và sửa từng mục, xuất Word.
4. **Tạo test case.** Chọn các yêu cầu đã duyệt, app sinh test case theo mẫu Excel.
5. **Cập nhật.** Khi một yêu cầu thay đổi, app chỉ ra những test case cần xem lại.

Chưa có file mẫu thì dùng mẫu dựng sẵn, dựa trên ISO/IEC/IEEE 29148 (SRS) và 29119-3 (test case).

## 4. Trích xuất template

Nguyên tắc: **agent chỉ gán nhãn, code dựng file.** Agent không bao giờ tự viết file Word hay Excel, nên định dạng không bị hỏng.

| Bước | Ai làm | Việc |
|---|---|---|
| 1. Tách | Code | Chia file mẫu thành các khối đánh số: đoạn, dòng bảng, ô, sheet |
| 2. So sánh | Code | Nếu có từ 2 file mẫu: phần giống nhau thường cố định, phần khác nhau thường cần điền |
| 3. Gán nhãn | Agent | Mỗi khối là *giữ nguyên*, *điền*, *lặp* hoặc *bỏ*. Kèm tên trường, cách viết, kiểu đánh mã (`UC01`, `TC-001`) |
| 4. Dựng | Code | Tạo template là file Word/Excel bình thường, mở và sửa được bằng Office |
| 5. Tự kiểm | Code | Lấy nội dung của file mẫu điền ngược vào template. Kết quả phải khớp bản gốc, và template không còn sót dữ liệu dự án cũ |
| 6. Duyệt | Người dùng | Xem song song bản gốc và bản điền thử |

Bước 5 giúp phát hiện nhãn sai bằng code, không phải tin vào lời agent.

**Giới hạn của bản đầu:**
- Nhận `.docx` và `.xlsx`. File `.doc`, `.xls` được hướng dẫn lưu lại sang định dạng mới.
- PDF chỉ dùng làm tài liệu nguồn, không dùng làm mẫu.
- Text box, SmartArt và macro được giữ nguyên, không điền vào.
- File dùng font cũ (TCVN3, VNI) được chuyển sang Unicode trước khi xử lý.

## 5. Kiến trúc

```
Giao diện (Tauri 2 + React + TypeScript)
   Kết nối │ Template │ Tài liệu nguồn │ Soạn SRS │ Test case │ Ma trận truy vết
        │
Lõi ứng dụng (Rust)
   ├─ Quy trình      đọc nguồn → hỏi rõ → dàn ý → viết từng mục → kiểm tra → duyệt
   ├─ Template       tách, gán nhãn, dựng, tự kiểm, điền
   ├─ Tài liệu       yêu cầu, use case, test case, liên kết, phiên bản (SQLite)
   ├─ Công cụ cho agent (MCP): đọc nguồn, hỏi người dùng, lưu nhãn, lưu nội dung
   └─ Khóa API       lưu bằng kho khóa của hệ điều hành
        │
Lớp engine → Claude Code │ Codex │ OpenCode (ACP) │ Antigravity (ACP)
```

**Cách tổ chức repo**

```
apps/cli              bản dòng lệnh để thử nghiệm (đã có)
apps/desktop          ứng dụng Tauri
crates/engine         chạy từng engine và công cụ MCP cho agent (đã có)
crates/template       tách, dựng, tự kiểm và điền Word/Excel (đã có)
crates/labelling      cho agent gán nhãn file mẫu (đã có)
crates/documents      cấu trúc SRS, test case, luật kiểm tra, truy vết
packs/                mẫu dựng sẵn
evals/                bộ chấm chất lượng (chỉ dữ liệu giả)
```

**Ba quy tắc thiết kế**

- **Trích dẫn kiểm tra được.** App chia tài liệu nguồn thành các đoạn có mã. Agent phải ghi mã đoạn cho từng yêu cầu, và app kiểm tra mã đó có thật. Ý không có nguồn được đánh dấu "Giả định, cần xác nhận".
- **Truy vết bằng mã cố định.** Mỗi yêu cầu có mã không đổi. Test case ghi nhớ phiên bản yêu cầu lúc được tạo, nên app biết khi nào nó lỗi thời.
- **Lưu từng mục.** Hết hạn mức hoặc mất mạng giữa chừng thì chạy tiếp từ mục dang dở.

**Thư viện chính:** quick-xml, zip, rmcp, axum, tokio ở phần lõi; docx-preview (Apache-2.0) và TipTap (MIT) ở giao diện. Phần dựng và điền template là code của Fuku, sửa trực tiếp XML bên trong file nên không làm mất định dạng. Không dùng SuperDoc vì là AGPL.

**Vì sao không fork ứng dụng có sẵn:** [AionUi](https://github.com/iOfficeAI/AionUi) (Apache-2.0) và [OpenWork](https://github.com/different-ai/openwork) (MIT, trừ thư mục `ee/`) đã làm tốt phần chat với agent. Cả hai xoay quanh khung chat và có codebase lớn, trong khi giá trị của Fuku là quy trình, template và truy vết. Nên xây mới và tham khảo cách họ đóng gói, cập nhật, kết nối engine.

## 6. Engine và tài khoản

| Engine | Tài khoản dùng được | Custom provider | Cách cài | Thứ tự |
|---|---|---|---|---|
| **OpenCode** | ChatGPT, GitHub Copilot, API key | Chuẩn OpenAI hoặc Anthropic | Đóng gói sẵn | Bản đầu |
| **Claude Code** | Claude (gói cá nhân hoặc công ty), API key | Chuẩn Anthropic | Người dùng tự cài, app hướng dẫn | Bản đầu |
| **Codex** | ChatGPT, API key | Chuẩn OpenAI Responses | Tải khi cần | Giai đoạn 4 |
| **Antigravity** | Google, Gemini API key | Không thấy | Người dùng tự cài | Giai đoạn 4 |

Bản đầu có hai engine vì như vậy đã phủ được tài khoản ChatGPT, Claude, API key và máy chủ riêng.

**Quy định của từng hãng**

- **Claude:** app không được tự cung cấp đăng nhập Claude hay giữ token. Người dùng được đăng nhập gói của mình trong Claude Code nguyên bản. Chạy Claude Code bên trong sản phẩm phải theo Commercial Terms ([nguồn](https://code.claude.com/docs/en/legal-and-compliance)). Vì vậy app chỉ gọi bản đã cài trên máy. **Nên hỏi Anthropic xác nhận trước khi phát hành công khai.**
- **ChatGPT:** đăng nhập qua Codex app-server không dành cho dịch vụ thương mại hoặc chạy trên máy chủ. Ứng dụng mã nguồn mở được khuyến nghị dùng "Sign in with ChatGPT" ([nguồn](https://developers.openai.com/siwc/token-sharing-open-source/codex-app-server)). Nếu sau này bán Fuku thì phải xem lại điểm này.
- **Antigravity:** FAQ của Google cho phép giao diện bên thứ ba bọc bản nguyên gốc qua ACP, nhưng cấm dùng token bên ngoài ([nguồn](https://antigravity.google/docs/faq/)). Diễn đàn của hãng còn câu trả lời trái chiều, nên để sau.
- **Google AI Ultra trong OpenCode:** Google ghi lại nội dung để cải thiện model, có người đọc. App ẩn lựa chọn này theo mặc định.

## 7. Lộ trình

Mỗi giai đoạn chỉ bắt đầu khi giai đoạn trước đạt điều kiện nghiệm thu. Các con số là đề xuất, có thể chỉnh.

### Giai đoạn 0 – Loại bỏ rủi ro

- ~~Chạy lại các phép thử ở mục 2 trên Windows bằng GitHub Actions.~~ Đã xong.
- Đăng nhập tài khoản ChatGPT và Claude thật trên một máy Windows không có quyền admin.
- Cho model thật gán nhãn 5 file SRS và 5 file test case thật.
- Cho 1–2 BA dùng thử OpenWork để ghi lại chỗ một app chat thông thường chưa đáp ứng.

**Đạt khi:** hai engine chạy trên Windows; ít nhất 4/5 file mỗi loại vượt bước tự kiểm sau tối đa 10 phút chỉnh tay.

### Giai đoạn 1 – Tạo được một SRS từ đầu đến cuối

- Bộ cài Windows, màn hình kết nối tài khoản, lớp engine cho OpenCode và Claude Code.
- Đọc tài liệu nguồn `.docx`, `.xlsx`, `.pdf`, `.txt`; chia đoạn có mã.
- Quy trình SRS với mẫu dựng sẵn; sửa từng mục; xuất Word.

**Đạt khi:** một BA chưa từng dùng cài được app và xuất được SRS mà không cần trợ giúp.

### Giai đoạn 2 – Trích xuất template

- Word trước, Excel sau.
- Màn hình duyệt nhãn và xem song song.
- Quản lý template: đổi tên, tạo phiên bản, xuất và nhập để chia sẻ.

**Đạt khi:** BA tự tạo được template từ file của mình, và file xuất ra được đội chấp nhận mà không phải chỉnh định dạng.

### Giai đoạn 3 – Test case và truy vết

- Sinh test case theo phân vùng tương đương, giá trị biên, bảng quyết định và chuyển trạng thái.
- Ma trận truy vết, cảnh báo yêu cầu chưa có test, cảnh báo test case lỗi thời.
- Xuất Excel theo mẫu của người dùng.

**Đạt khi:** 3–5 BA/Tester dùng cho một dự án thật và muốn dùng tiếp. **Đây là bản đầu tiên hoàn chỉnh.**

### Giai đoạn 4 – Phát hành mã nguồn mở

- Thêm Codex và Antigravity.
- Tự cập nhật qua GitHub Releases, tài liệu người dùng, hướng dẫn đóng góp.
- Ký số bộ cài: đăng ký [SignPath Foundation](https://signpath.org/terms.html), miễn phí cho dự án mở. Họ yêu cầu dự án đã phát hành trước đó, nên các bản đầu sẽ bị Windows SmartScreen cảnh báo.

### Giai đoạn 5 – Mở rộng

macOS, tài liệu cho PM, user story, BRD, test plan, kết nối Jira và Confluence.

## 8. Đo chất lượng

Chạy lại mỗi khi đổi prompt, model hoặc phiên bản engine:

| Chỉ số | Cách đo |
|---|---|
| Template dựng đúng | Bước tự kiểm ở mục 4 |
| Trích dẫn đúng | Mã đoạn có thật; lấy mẫu để người chấm xem nội dung có khớp |
| Không bỏ sót | So với danh sách yêu cầu do BA lập sẵn |
| Độ phủ test | Tỷ lệ yêu cầu có đủ test đúng và test lỗi |
| Công sức sửa | Tỷ lệ nội dung người dùng phải sửa trước khi duyệt |

## 9. Rủi ro

| Rủi ro | Cách xử lý |
|---|---|
| **Lộ tài liệu công ty:** repo Fuku đang công khai | Không đưa tài liệu thật vào repo. `evals/` chỉ chứa dữ liệu giả, dữ liệu thật để ngoài và chặn bằng `.gitignore` |
| Agent gán nhãn template sai | So nhiều file mẫu, tự kiểm bằng code, người dùng duyệt |
| CLI cập nhật làm hỏng kết nối | Cố định phiên bản đã thử; chạy bộ kiểm tra trước khi nâng |
| Engine tự chuyển sang model miễn phí của bên thứ ba khi chưa đăng nhập (gặp ở OpenCode), làm lộ tài liệu | Tắt model miễn phí, từ chối chạy nếu thấy model ngoài máy chủ đã chọn |
| Codex và OpenCode giữ lại nội dung hội thoại trong thư mục của Fuku | Xoá sau mỗi phiên trước khi phát hành |
| Hãng đổi quy định tài khoản | Luôn có đường API key và custom provider |
| Hết hạn mức gói cá nhân | Lưu từng mục, chạy tiếp hoặc đổi engine |
| Model yếu qua custom provider | Bài kiểm tra ngắn khi kết nối, cảnh báo nếu không đạt |
| Tài liệu nguồn chứa chỉ dẫn độc hại | Agent không có lệnh hệ thống hay truy cập web, chỉ dùng công cụ của app |
| Word đang mở file nên không ghi được | Xuất sang tên mới và báo cho người dùng |
| Bộ cài nặng (riêng OpenCode cho Windows là 131 MB nén) | Chỉ đóng gói OpenCode, engine khác tải khi cần |

## 10. Cần bổ sung

1. **File mẫu:** ít nhất 2 SRS và 2 file test case đã ẩn thông tin. Gửi riêng, không đưa lên repo.
2. **Máy Windows** để thử đăng nhập tài khoản thật.
3. **Giấy phép mã nguồn:** đề xuất Apache-2.0. Repo hiện chưa có giấy phép nên người khác chưa được phép dùng lại.
