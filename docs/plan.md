# Fuku – Kế hoạch phát triển

Ứng dụng desktop để BA và Tester **trò chuyện với AI và tạo ra tài liệu**: SRS, user story, test plan, test case… Người dùng mở thư mục dự án (tài liệu liên quan, mã nguồn), nói mình cần gì, và xem tài liệu hiện ra bên cạnh cuộc trò chuyện. Phần AI do các CLI có sẵn đảm nhiệm: OpenCode, Claude Code, Codex, Antigravity.

**Giá trị riêng của Fuku là bộ skill và công cụ chuyên cho việc viết tài liệu của người không lập trình.** Khung chat, xem trước, quản lý phiên làm việc thì học theo cách làm tốt đã có ở các dự án mở.

Cập nhật: 23/12/2026

## 1. Các quyết định đã chốt

| Vấn đề | Quyết định | Hệ quả |
|---|---|---|
| Người dùng đầu tiên | BA và Tester | Skill có sẵn tập trung vào BA và Tester. PM để sau |
| Phân phối | Mã nguồn mở, giấy phép Apache-2.0 | Chỉ dùng thư viện có giấy phép mở, không dùng AGPL |
| Tài khoản AI | Người dùng tự có | Đăng nhập phải làm được trong giao diện, không cần terminal |
| Mạng | Không bắt buộc nội bộ | Được dùng model trên cloud |
| Nền tảng | Windows trước, macOS sau | Mọi mốc đều nghiệm thu trên Windows |
| Ngôn ngữ | Tiếng Việt | Giao diện và tài liệu đều bằng tiếng Việt |
| Công nghệ | Tauri 2, lõi Rust, giao diện React + TypeScript | Bộ cài nhẹ, không cần Node trên máy người dùng |
| Cách dùng | Mở thư mục dự án rồi trò chuyện | Không có quy trình từng bước cố định. Agent tự đọc file, hỏi lại khi cần, viết và sửa tài liệu |
| Template | Người dùng đưa file mẫu, agent trích xuất | Là tính năng lõi của bản đầu, không phải phần mở rộng |
| Thời hạn | Không giới hạn | Đi theo điều kiện nghiệm thu, không theo ngày |

## 2. Những gì đã thử

Thử với file mẫu tự tạo. Chi tiết và những gì chưa thử nằm trong [phase-0.md](phase-0.md).

| Câu hỏi | Kết quả |
|---|---|
| Một chương trình có điều khiển được nhiều engine không? | **Được**, trên cả Windows và Linux. Claude Code và Codex được gọi thẳng qua chế độ dòng lệnh, OpenCode qua giao thức ACP |
| Custom provider có dùng được không? | **Được** với cả ba, nhưng mỗi engine cần một chuẩn API khác nhau (mục 7) |
| Có chặn được agent chạy lệnh trên máy không? | **Được.** Cả ba đều không ghi được file khi model cố chạy lệnh. Codex phải tắt thêm vài công cụ trong cấu hình |
| App có từ chối được nội dung thiếu nguồn không? | **Được.** Agent chỉ lưu được qua công cụ của app, và công cụ này trả lỗi khi thiếu nguồn |
| Model thật có gán nhãn đúng không? | **Được với 4 file mẫu tự tạo.** Chưa biết với tài liệu thật |
| Đăng nhập không cần terminal được không? | **Có đường làm.** OpenCode có API cho đăng nhập ChatGPT, GitHub Copilot và nhập API key. Chưa thử với tài khoản thật |
| File Word mẫu có thành template được không? | **Được.** Giữ nguyên logo, đầu trang, chân trang, kiểu chữ, bảng; nhân được số use case và số dòng |
| File Excel mẫu thì sao? | **Được, nếu sửa trực tiếp bên trong file.** Thư viện phổ biến ExcelJS làm mất biểu đồ, thậm chí lỗi khi mở |
| Antigravity | Mới thử bắt tay kết nối: có hỗ trợ ACP, đăng nhập bằng Google hoặc Gemini API key. Không thấy khai báo custom provider |

**Còn lại của giai đoạn 0** (vẫn cần làm, song song với giai đoạn 1)**:** đăng nhập tài khoản thật trên máy Windows và gán nhãn tài liệu thật của công ty.

## 3. Người dùng sẽ thao tác thế nào

**Màn hình có ba phần**

| Trái: thanh bên | Giữa: trò chuyện | Phải: xem trước |
|---|---|---|
| Lịch sử trò chuyện (ghim, đổi tên, tìm theo nội dung); liên kết tới Tài liệu, Quy ước dự án, Skill, Marketplace, Dự án, Kết nối AI, Cài đặt | Nhắn tin, dán ảnh, đính kèm hoặc nhắc file bằng `@`, chọn skill, model và effort, trả lời câu hỏi của AI bằng nút, xem các bước AI đang làm, nhắn tiếp trong lúc chờ, dừng, thử lại, sửa tin nhắn cũ, rẽ nhánh, quay lại cùng với tài liệu. Theo dõi ngữ cảnh đã dùng, tự thu gọn khi gần đầy | Tài liệu Word, Excel hoặc PDF đang viết, mục lục, tự sửa, nhận xét nhiều chỗ, so sánh các bản, kiểm tra không cần AI, cảnh báo nguồn đã đổi, file nguồn được trích dẫn, nút xuất |

**Một buổi làm việc**

1. Kết nối AI một lần: bấm vào gói Claude hoặc ChatGPT đang có, hay dán API key. Rồi mở thư mục dự án.
2. Nhắn "Viết SRS cho phần đặt lịch", hoặc bấm vào một skill, hoặc gõ `/` để chọn.
3. AI đọc tài liệu và mã nguồn, hỏi lại điều chưa rõ, rồi viết. Tài liệu hiện dần ở khung bên phải.
4. Bấm vào nguồn trích dẫn để xem đúng đoạn gốc. Bôi đen một đoạn để yêu cầu sửa riêng đoạn đó.
5. Xem lại bản cũ khi cần, rồi xuất Word, Excel, PowerPoint hoặc PDF.

**Chế độ chuyên nghiệp**

Bật nút **Chuyên nghiệp** trong khung soạn tin thì AI viết tài liệu bằng LaTeX và xuất ra PDF: có bìa, mục lục, công thức, sơ đồ quy trình, biểu đồ, đánh số hình và bảng. Fuku nhớ lựa chọn này cho từng dự án. Người dùng không cần biết LaTeX hay cài thêm gì. Người biết LaTeX có thể sửa thẳng mã hoặc xuất mã ra để dùng tiếp trong Overleaf. Test case vẫn là Excel. Tài liệu Word đã có chuyển sang được, và ngược lại.

## 4. Skill và công cụ

Đây là phần được đầu tư nhiều nhất.

**Skill** dạy AI cách làm một loại tài liệu: đọc gì, hỏi gì, cấu trúc ra sao, tự kiểm tra thế nào. Mỗi skill là một thư mục có file `SKILL.md`, định dạng phổ biến nên dùng lại được skill viết cho công cụ khác. Skill chỉ là hướng dẫn: Fuku không chạy script đi kèm.

| Vai trò | Có sẵn |
|---|---|
| BA | SRS, 12 loại biểu đồ, user story, làm rõ yêu cầu, mô tả quy trình, phân tích thay đổi, mô tả chức năng từ mã nguồn |
| Tester | Rà soát yêu cầu, test plan, test case, traceability matrix, bug report, test report |
| Dùng chung | Biên bản họp, hướng dẫn sử dụng, học mẫu tài liệu |

Người dùng thêm skill từ thư mục, từ file .zip, hoặc nhờ AI **học từ tài liệu mẫu** rồi lưu lại thành skill riêng.

**Công cụ** làm những việc cần chính xác, không giao cho AI đoán:

| Công cụ | Việc |
|---|---|
| Đọc và tìm | Word, Excel, PowerPoint, PDF, mọi file chữ và mã nguồn; mỗi đoạn có số để trích dẫn. Ảnh thì AI nhìn trực tiếp và chèn được vào tài liệu |
| Hỏi người dùng | Câu hỏi có phương án để bấm chọn. AI dừng lại chờ trả lời |
| Đưa dàn ý | AI đưa danh sách mục rồi dừng lại. Người dùng sửa và xếp lại, AI viết theo bản đã duyệt |
| Báo các bước | Danh sách việc của lượt trả lời, tích dần khi xong |
| Viết và sửa | Tạo, viết tiếp, thay đúng một đoạn; mỗi lượt sửa là một phiên bản |
| Kiểm tra nguồn | Báo ngay khi trích dẫn tới file hoặc dòng không có thật. Fuku giữ nội dung của từng nguồn lúc viết, nên về sau biết nguồn nào đã đổi và đổi thành gì |
| Vẽ 12 loại biểu đồ của SRS | Use case, flowchart, state, context, functional decomposition, DFD, sequence, ERD, class, screen flow, deployment, wireframe. AI chỉ khai báo bằng vài dòng chữ. Code xếp chỗ, gỡ rối đường nối và vẽ, nên hình trong app và trong Word giống nhau và luôn khớp với nội dung khai báo |
| Vẽ biểu đồ số liệu, Gantt chart, mind map, ma trận | Cùng cách làm: AI khai báo con số, ngày hoặc ý, code chọn thang đo, màu và vẽ. Người dùng tự vẽ được từ một bảng có sẵn |
| Kiểm tra tài liệu | Mã trùng, mã được nhắc mà không tồn tại, sơ đồ lệch với tài liệu, chương và biểu đồ SRS còn thiếu, từ mơ hồ, ô trống, điểm cần xác nhận |
| Đối chiếu yêu cầu với test | Yêu cầu nào chưa có test, test nào không thuộc yêu cầu nào |
| Xuất file | Word có bìa hoặc theo file mẫu của công ty, mục lục, đánh số chương, danh sách nguồn (có thể bỏ nguồn khi gửi khách); Excel mỗi mục một sheet; PowerPoint mỗi đề mục một slide, Fuku tự xếp chỗ và chọn cỡ chữ; PDF dựng từ LaTeX |
| Dựng thử PDF | Ở chế độ chuyên nghiệp, mỗi lần lưu là một lần dựng thử. AI nhận lỗi kèm số dòng để tự sửa, kể cả chữ tràn lề và ký tự thiếu |

**Sẽ làm thêm:** bản mẫu giao diện đơn giản.

**Để sau, vì gửi hoặc lấy dữ liệu ngoài máy nên cần quyết định riêng:** đọc trang web, kết nối Jira và Confluence, chạy theo lịch.

## 5. Trích xuất template

Có hai phần, dùng cùng nhau được:

- **Cấu trúc và cách viết:** skill "Học mẫu tài liệu" ghi lại các mục, tên cột, cách đánh mã và cách viết của mẫu thành một skill riêng.
- **Định dạng của file Excel:** người dùng đưa bộ kịch bản kiểm thử của công ty vào "Mẫu Excel của công ty". Fuku giữ bìa, sheet tổng hợp, công thức và cách trình bày, rồi điền test case của dự án vào.
- **Định dạng của file Word:** người dùng đưa file của công ty vào "Bìa và mẫu Word". Fuku giữ bìa, header, footer, kiểu chữ, kiểu bảng và kiểu đánh số, bỏ nội dung cũ, rồi đưa tài liệu của dự án vào.

Phần định dạng làm hoàn toàn bằng code, không cần AI:

| Bước | Việc |
|---|---|
| 1. Tìm chỗ nội dung bắt đầu | Bìa, trang ký, lịch sử thay đổi và mục lục được giữ; chương đầu tiên trở đi được thay |
| 2. Nhận ra chữ thay đổi theo tài liệu | Theo nhãn đứng trước ("Mã tài liệu:", "Document Code"), chỗ trống trong ngoặc (`<Project Name>`), hoặc chữ lớn nhất trên bìa. Tên tìm được một chỗ thì tìm luôn trong header và footer |
| 3. Đọc kiểu của từng loại chữ | Từng cấp đề mục, chữ thường, danh sách, bảng, chú thích hình, kể cả khi file không dùng style của Word |
| 4. Ghép | Tài liệu mới mang đúng các kiểu đó; bảng lịch sử thay đổi được điền theo đúng cột của mẫu |
| 5. Duyệt | Người dùng xem từng trang, bấm vào chữ nhận sai để sửa. Fuku nhớ theo từng file mẫu |

Chỗ đã nhận ra mà chưa có thông tin mới thì hiện nền vàng, để tên của dự án cũ không lọt qua. Chỗ Fuku không nhận ra thì vẫn còn như trong file mẫu, nên bước 5 cho xem đủ các trang đầu trước khi xuất.

Phần dưới đây dành cho mẫu mà từng ô, từng đoạn phải điền đúng chỗ, như biểu mẫu nhiều ô trống. Lõi đã có, chưa nối vào ứng dụng. Nguyên tắc: **agent chỉ gán nhãn, code dựng file.** Agent không bao giờ tự viết file Word hay Excel, nên định dạng không bị hỏng.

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

## 6. Kiến trúc

```
Giao diện (Tauri 2 + React + TypeScript)
   Thanh bên │ Trò chuyện │ Xem trước
        │
Lõi ứng dụng (Rust)
   ├─ Dự án          file của dự án, tài liệu và phiên bản, cuộc trò chuyện
   ├─ Skill        có sẵn và của người dùng
   ├─ Marketplace  skill, MCP và plugin, theo từng dự án
   ├─ Công cụ (MCP)  đọc, tìm, viết, sửa, kiểm tra, đối chiếu
   ├─ Xuất file      Word, Excel, PowerPoint, PDF
   ├─ Template       tách, gán nhãn, dựng, tự kiểm, điền
   └─ API key       lưu bằng kho khóa của hệ điều hành
        │
Lớp engine → Claude Code │ Codex │ OpenCode (ACP) │ Antigravity (ACP)
```

**Cách tổ chức repo**

```
apps/desktop          ứng dụng Tauri
apps/cli              bản dòng lệnh để thử engine, skill và template
crates/engine         chạy từng engine và đưa công cụ của Fuku cho agent
crates/workspace      dự án, công cụ, skill, cuộc trò chuyện, xuất Word, Excel và PowerPoint
crates/latex          kiểm tra mã LaTeX và dựng PDF
crates/diagram        vẽ sơ đồ từ vài dòng chữ
crates/capture        chụp cửa sổ của Fuku cho chức năng khoanh vùng
crates/template       tách, dựng, tự kiểm và điền file mẫu
crates/labelling      cho agent gán nhãn file mẫu
crates/extensions     Marketplace: danh mục, bật tắt theo dự án, kết nối MCP
skills/               skill có sẵn
marketplace/          danh mục của kho và skill cài thêm
evals/                dữ liệu giả để chấm chất lượng
```

**Bốn quy tắc thiết kế**

- **Agent chỉ làm được những gì công cụ của Fuku cho phép.** Không có terminal, không sửa file gốc, không đọc ra ngoài thư mục dự án (trừ thư mục tham khảo và MCP mà người dùng đã bật), không đọc file mật khẩu như `.env`. Nhờ vậy mọi engine hoạt động như nhau.
- **Trích dẫn kiểm tra được.** Ý lấy từ dự án phải ghi file và số dòng, app kiểm tra số đó có thật. Ý không có nguồn được ghi "Giả định, cần xác nhận".
- **Không mất việc.** Cuộc trò chuyện và mọi phiên bản tài liệu được lưu ngay trong thư mục `.fuku` của dự án. Đổi engine giữa chừng vẫn tiếp tục được.
- **Việc cần đếm thì để code đếm.** AI viết, còn đối chiếu và kiểm tra mã là việc của công cụ.

**LaTeX:** app đi kèm [Tectonic](https://github.com/tectonic-typesetting/tectonic) (MIT), trình dựng LaTeX gọn trong một file, cùng các gói cần thiết lấy từ TeX Live (khoảng 7 MB), nên chạy được khi không có mạng. LaTeX vốn đọc và ghi được file, vì vậy Fuku chỉ cho qua các lệnh có trong danh sách cho phép, và chính bộ kiểu của Fuku chặn thêm việc đọc file. Xem trước dùng pdf.js.

**Thư viện chính:** quick-xml, zip, calamine, pdf-extract, rmcp, axum, tokio, pulldown-cmark, rust_xlsxwriter ở phần lõi; react-markdown ở giao diện. Phần dựng và điền template là code của Fuku, sửa trực tiếp XML bên trong file nên không làm mất định dạng. Không dùng SuperDoc vì là AGPL.

**Vì sao không fork ứng dụng có sẵn:** [AionUi](https://github.com/iOfficeAI/AionUi) (Apache-2.0) và [OpenWork](https://github.com/different-ai/openwork) (MIT, trừ thư mục `ee/`) đã làm tốt phần chat với agent, nhưng codebase lớn và phục vụ người dùng rộng hơn. Fuku cần lõi nhỏ xoay quanh skill và công cụ tài liệu, nên xây mới và tham khảo tính năng của họ.

## 7. Engine và tài khoản

| Engine | Tài khoản dùng được | Custom provider | Cách cài | Thứ tự |
|---|---|---|---|---|
| **OpenCode** | ChatGPT, GitHub Copilot, API key | Chuẩn OpenAI hoặc Anthropic | Đóng gói sẵn | Bản đầu |
| **Claude Code** | Claude (gói cá nhân hoặc công ty), API key | Chuẩn Anthropic | Người dùng tự cài, app hướng dẫn | Bản đầu |
| **Codex** | ChatGPT, API key | Chuẩn OpenAI Responses | Tải khi cần | Giai đoạn 4 |
| **Antigravity** | Google, Gemini API key | Không thấy | Người dùng tự cài | Giai đoạn 4 |

Bản đầu có hai engine vì như vậy đã phủ được tài khoản ChatGPT, Claude, API key và custom provider.

**Quy định của từng hãng**

- **Claude:** app không được tự cung cấp đăng nhập Claude hay giữ token. Người dùng được đăng nhập gói của mình trong Claude Code nguyên bản. Chạy Claude Code bên trong sản phẩm phải theo Commercial Terms ([nguồn](https://code.claude.com/docs/en/legal-and-compliance)). Vì vậy app chỉ gọi bản đã cài trên máy. **Nên hỏi Anthropic xác nhận trước khi phát hành công khai.**
- **ChatGPT:** đăng nhập qua Codex app-server không dành cho dịch vụ thương mại hoặc chạy trên máy chủ. Ứng dụng mã nguồn mở được khuyến nghị dùng "Sign in with ChatGPT" ([nguồn](https://developers.openai.com/siwc/token-sharing-open-source/codex-app-server)). Nếu sau này bán Fuku thì phải xem lại điểm này.
- **Antigravity:** FAQ của Google cho phép giao diện bên thứ ba bọc bản nguyên gốc qua ACP, nhưng cấm dùng token bên ngoài ([nguồn](https://antigravity.google/docs/faq/)). Diễn đàn của hãng còn câu trả lời trái chiều, nên để sau.
- **Google AI Ultra trong OpenCode:** Google ghi lại nội dung để cải thiện model, có người đọc. App ẩn lựa chọn này theo mặc định.

## 8. Lộ trình

Mỗi giai đoạn có điều kiện nghiệm thu, không có thời hạn.

| Giai đoạn | Nội dung | Đạt khi |
|---|---|---|
| 0. Loại bỏ rủi ro | Thử engine, template, bộ cài. Còn thiếu: đăng nhập tài khoản thật trên Windows, gán nhãn tài liệu thật | Hai engine chạy trên Windows; 4/5 file mẫu mỗi loại vượt bước tự kiểm |
| **1. Trò chuyện để tạo tài liệu** (phần mềm đã xong, xem [phase-1.md](phase-1.md)) | Mở dự án, trò chuyện, xem trước, skill và công cụ cho BA/Tester, xuất Word/Excel | Một BA chưa từng dùng tự cài được và làm ra tài liệu mà không cần trợ giúp |
| 2. Theo đúng mẫu công ty (Word đã xong, Excel đang làm) | Xuất theo file Word/Excel mẫu, giữ nguyên định dạng; màn hình duyệt mẫu | File xuất ra được đội chấp nhận mà không phải chỉnh định dạng |
| 3. Skill sâu hơn | Các mục "Sẽ làm thêm" ở mục 4, bộ chấm chất lượng cho từng skill | 3–5 BA/Tester dùng cho một dự án thật và muốn dùng tiếp |
| 4. Phát hành mã nguồn mở | Codex, Antigravity; tự cập nhật; ký số qua [SignPath Foundation](https://signpath.org/terms.html); hướng dẫn viết skill | Người ngoài cài được và đóng góp được skill |
| 5. Mở rộng | macOS, skill cho PM, kết nối Jira và Confluence | |

## 9. Đo chất lượng

Chạy lại mỗi khi đổi skill, model hoặc phiên bản engine:

| Chỉ số | Cách đo |
|---|---|
| Template dựng đúng | Bước tự kiểm ở mục 5 |
| Trích dẫn đúng | Mã đoạn có thật; lấy mẫu để người chấm xem nội dung có khớp |
| Không bỏ sót | So với danh sách yêu cầu do BA lập sẵn |
| Độ phủ test | Tỷ lệ yêu cầu có đủ test đúng và test lỗi |
| Công sức sửa | Tỷ lệ nội dung người dùng phải sửa trước khi duyệt |

## 10. Rủi ro

| Rủi ro | Cách xử lý |
|---|---|
| **Lộ tài liệu công ty:** repo Fuku đang công khai | Không đưa tài liệu thật vào repo. `evals/` chỉ chứa dữ liệu giả, dữ liệu thật để ngoài và chặn bằng `.gitignore` |
| Agent gán nhãn template sai | So nhiều file mẫu, tự kiểm bằng code, người dùng duyệt |
| CLI cập nhật làm hỏng kết nối | Cố định phiên bản đã thử; chạy bộ kiểm tra trước khi nâng |
| Engine tự chuyển sang model miễn phí của bên thứ ba khi chưa đăng nhập (gặp ở OpenCode), làm lộ tài liệu | Tắt model miễn phí, từ chối chạy nếu thấy model ngoài provider đã chọn |
| Engine giữ lại nội dung hội thoại trong thư mục riêng của nó | OpenCode đã được dọn sau mỗi phiên. Codex cần làm trước khi đưa vào ứng dụng |
| Hãng đổi quy định tài khoản | Luôn có đường API key và custom provider |
| Hết hạn mức gói cá nhân | Phần đã viết được lưu ngay, nhắn tiếp hoặc đổi engine |
| Skill tải từ nơi khác chứa chỉ dẫn xấu | Skill không chạy được script và chỉ dùng được công cụ của Fuku |
| Model yếu qua custom provider | Bài kiểm tra ngắn khi kết nối, cảnh báo nếu không đạt |
| Tài liệu nguồn chứa chỉ dẫn độc hại | Agent không có lệnh hệ thống hay truy cập web, chỉ dùng công cụ của app |
| Word đang mở file nên không ghi được | Xuất sang tên mới và báo cho người dùng |
| Mã LaTeX đọc trộm file trên máy, vì AI viết hoặc vì tài liệu nguồn có chỉ dẫn xấu | Danh sách lệnh cho phép, dựng trong thư mục tạm, không mạng, không lệnh hệ thống, dừng sau 2 phút. Có bài kiểm tra cho từng cách đã biết |
| Bộ cài nặng (riêng OpenCode cho Windows là 131 MB nén) | Chỉ đóng gói OpenCode, engine khác tải khi cần |

## 11. Cần bổ sung

1. **File mẫu:** ít nhất 2 SRS và 2 file test case đã ẩn thông tin. Gửi riêng, không đưa lên repo.
2. **Máy Windows** để thử đăng nhập tài khoản thật.
3. **Chữ ký số:** nộp đơn xin chữ ký số miễn phí cho dự án mã nguồn mở, xem [release.md](release.md). Mã nguồn đã theo giấy phép Apache-2.0.
