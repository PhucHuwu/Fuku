# Giai đoạn 1 – Trò chuyện để tạo tài liệu

Cập nhật: 24/12/2026

## Đã làm

| Phần | Kết quả |
|---|---|
| Bộ cài Windows | Cài cho riêng người dùng, không cần quyền admin. OpenCode đi kèm sẵn |
| Kết nối AI | Claude: Fuku tự cài Claude Code nếu máy chưa có, rồi mở cửa sổ của Claude Code để đăng nhập. ChatGPT: đăng nhập trên trang của OpenAI, cần gói Plus hoặc Pro. Khóa API: dán khóa, Fuku tự nhận ra dịch vụ và tự chọn model. Ollama, LM Studio trên máy: tự tìm thấy, bấm là dùng. Máy chủ riêng: chỉ cần địa chỉ. Giữ được nhiều tài khoản, đổi ngay ở ô nhập |
| Model, mức suy nghĩ | Danh sách model tải từ chính dịch vụ, bỏ các model không trò chuyện được. Chỉ hiện những mức suy nghĩ mà model có |
| Ngữ cảnh | Vòng tròn ở ô nhập cho biết model đang nhớ bao nhiêu token. Bấm vào thấy gồm những gì (file, tài liệu, kỹ năng, mô tả công cụ…), từng file tốn bao nhiêu, cả cuộc trò chuyện đã tốn bao nhiêu. Phần chia này do Fuku ước tính. Đầy 80% (đổi được) thì AI tự tóm tắt phần cũ, hoặc bấm để thu gọn ngay. Tin nhắn cũ vẫn xem được |
| Mức sử dụng | Token đọc mới, đọc lại và viết ra dưới từng câu trả lời; biểu đồ theo ngày, tuần, tháng; chia theo model và dự án; 5 câu trả lời tốn nhất; chi phí theo giá người dùng nhập; cảnh báo khi vượt mức trong ngày; xuất CSV |
| Bật, tắt model | Mỗi AI đang dùng có danh sách model với nút bật tắt. Model đã tắt không hiện khi đổi AI |
| Model miễn phí | Dùng model miễn phí của OpenCode mà không cần tài khoản. Fuku nhắc rằng nhà cung cấp có thể lưu nội dung gửi đi |
| Chuột phải | Trên tin nhắn: sao chép, sửa và gửi lại, gửi lại, quay lại trước tin nhắn, rẽ nhánh, lưu để dùng lại. Trên câu trả lời: sao chép (giữ định dạng khi dán vào Word), trích dẫn, trả lời lại, rẽ nhánh, lưu thành tài liệu. Có menu riêng cho cuộc trò chuyện và tài liệu |
| Quay lại | Đưa cuộc trò chuyện, và nếu muốn thì cả tài liệu, về lúc trước một tin nhắn. Hiện trước tài liệu nào sẽ đổi. Hoàn tác được tới khi gửi tin nhắn mới |
| Dự án | Mở một thư mục. AI xem được Word, Excel, PDF, ảnh, file chữ và mã nguồn trong đó, không đọc file mật khẩu và không sửa file gốc |
| Thư mục tham khảo | Cho AI đọc thêm thư mục ngoài dự án, ví dụ quy định chung hoặc mã nguồn, riêng cho một dự án hoặc cho mọi dự án. Tìm, nhắc bằng `@`, xem trước, trích nguồn và báo nguồn đã đổi như file của dự án. AI chỉ đọc; file ẩn, file mật khẩu và file riêng tư vẫn bị chặn |
| Trò chuyện | Chữ hiện dần, thấy AI đang đọc và viết gì, dừng được, thử lại, sửa và gửi lại tin nhắn cũ, đính kèm, kéo thả hoặc nhắc file bằng `@`. Lịch sử được lưu, nhắn tiếp được, ghim, đổi tên và tìm theo nội dung được |
| Hỏi lại và báo tiến độ | AI hỏi bằng câu có sẵn phương án để bấm chọn, có ô cho ý khác. Việc dài có danh sách bước, tích dần khi làm xong |
| Hàng đợi, rẽ nhánh | Nhắn tiếp khi AI đang làm, tin nhắn chờ tới lượt. Rẽ nhánh từ một câu trả lời để thử hướng khác. Xuất cuộc trò chuyện ra Word, lưu một câu trả lời thành tài liệu |
| Ảnh | Dán ảnh chụp màn hình hoặc dùng ảnh trong dự án. AI nhìn được ảnh và chèn vào tài liệu Word, Excel, PDF |
| Quy ước dự án | Đặt một lần, AI làm theo trong mọi cuộc trò chuyện của dự án. Chia nhóm cách gọi tên, đánh mã, văn phong, bắt buộc có, không được làm; có gợi ý bấm để thêm, nhờ AI đề xuất, chép từ dự án khác, thêm từ phần bôi đen trong cuộc trò chuyện |
| Các trang danh sách | Tài liệu, Kỹ năng và Kho tiện ích tự xếp vừa cửa sổ và chia trang nên không phải cuộn. Có tìm kiếm, lọc theo nhóm, và sắp xếp ở trang Tài liệu |
| Tài liệu | Xem trước Word và Excel, bấm nguồn để xem đoạn gốc, bôi đen để yêu cầu sửa, tự sửa, mục lục, xem, so sánh và dùng lại bản cũ, đổi tên, nhân bản, xuất file. Có thể xuất không kèm nguồn để gửi khách hoặc để ký |
| Nhận xét | Ghi nhận xét ở nhiều chỗ trong tài liệu, rồi gửi AI sửa một lần |
| Khoanh vùng | Kéo chuột khoanh một chỗ trong tài liệu, sơ đồ, PDF hoặc ảnh; Fuku chụp đúng vùng đó và gửi AI kèm yêu cầu |
| Nguồn đã đổi | Khi file nguồn đổi sau lúc viết, Fuku chỉ ra đoạn cũ và đoạn mới. Người dùng nhờ AI cập nhật, bấm "Vẫn đúng", hoặc cập nhật vị trí nếu đoạn đó chỉ dời chỗ |
| Thùng rác | Tài liệu và cuộc trò chuyện đã xóa giữ 30 ngày, có nút hoàn tác ngay lúc xóa. Xuất mọi tài liệu thành một file .zip |
| Chế độ chuyên nghiệp | Nút bật trong khung soạn tin. AI viết bằng LaTeX, Fuku dựng PDF có bìa, mục lục, công thức, sơ đồ và biểu đồ. Xem trước từng trang, bấm nguồn, phóng to, bôi đen để yêu cầu sửa; xuất PDF hoặc mã LaTeX; đổi qua lại với Word. Không cần cài LaTeX, không cần mạng để dựng |
| Sơ đồ use case | Vẽ từ tài liệu và mã nguồn, thành file riêng hoặc trong SRS. Phóng to, lưu ảnh, bấm để yêu cầu sửa. Dùng Times New Roman của máy; máy không có thì dùng Tinos, phông mở có chữ rộng bằng nhau |
| Lưu đồ quy trình | Có làn cho từng vai trò, bước, quyết định và nhánh quay lại. Dùng được trong Word, Excel, PDF và xem trước. AI chỉ khai báo bước và mũi tên; Fuku tự xếp chỗ, đi dây để các đường không đè lên nhau. Mã bước trong hình và trong bảng được đối chiếu tự động |
| Sơ đồ trạng thái | Vòng đời của đơn hàng, lịch hẹn, phiếu mượn…: AI khai báo trạng thái và việc làm đổi trạng thái, Fuku xếp chỗ và vẽ. Fuku báo khi có trạng thái không tới được, không có lối ra, một việc dẫn tới hai nơi mà không ghi điều kiện, hoặc sơ đồ lệch với bảng chuyển trạng thái |
| Biểu đồ khác của SRS | Ngữ cảnh, phân rã chức năng, luồng dữ liệu (DFD), tuần tự, thực thể quan hệ (ERD), lớp, luồng màn hình, triển khai và khung màn hình có đánh số. Cùng cách làm: AI khai báo, Fuku xếp chỗ và vẽ, dùng được trong Word, Excel, PDF và xem trước |
| SRS đầy đủ | Kỹ năng "Viết SRS" có 14 chương theo ISO/IEC/IEEE 29148 và 12 loại biểu đồ. Fuku tự đối chiếu và báo chương hoặc biểu đồ nào còn thiếu; không cần thì tài liệu phải ghi lý do |
| Dữ liệu test | Giá trị quanh giới hạn của từng trường (số, chữ, dãy số, ngày, giờ) và tổ hợp điều kiện: mọi tổ hợp cho bảng quyết định, hoặc phủ mọi cặp với ít dòng. Fuku tính bằng code rồi ghi thẳng vào Excel, AI chỉ khai báo giới hạn và điều kiện |
| Kỹ năng | 19 kỹ năng có sẵn cho BA và Tester; thêm từ Kho tiện ích hoặc từ tài liệu mẫu; gửi kỹ năng của mình cho người khác bằng file .zip. Lưu câu hay nhắn để dùng lại bằng `/` |
| Kho tiện ích | 40 kỹ năng, 12 kết nối dịch vụ (MCP) và 10 bộ tiện ích để cài bằng một nút, **riêng cho dự án đang mở hoặc cho mọi dự án**. Thêm được từ GitHub, thư mục, file .zip và plugin theo dạng của Claude Code; kết nối máy chủ MCP bằng địa chỉ, hoặc nhờ AI đề xuất rồi tự bấm đồng ý |
| Kết nối dịch vụ | Jira, Confluence, Trello, Linear, ClickUp, monday.com, Notion, Canva (đăng nhập bằng trình duyệt); Microsoft Learn, Context7, DeepWiki (không cần tài khoản). AI chỉ được dùng việc "chỉ đọc", việc thay đổi dữ liệu phải do người dùng bật từng cái |
| Công cụ kiểm tra | Nguồn trích dẫn, mã trùng hoặc thiếu, sơ đồ lệch với tài liệu hoặc lệch nhau, SRS còn thiếu mục nào, từ mơ hồ, ô trống; đối chiếu yêu cầu với test case. AI tự dùng, và người dùng cũng bấm được mà không tốn lượt AI |
| Cài đặt | Trang riêng có 12 mục và ô tìm. Ứng dụng: màu nền, màu nhấn, cỡ chữ, giảm chuyển động, báo khi AI làm xong, giữ máy thức, đổi phím tắt. Trò chuyện: phím gửi, xếp hàng hoặc dừng để gửi ngay, kiểm tra chính tả. AI: mức suy nghĩ, độ dài câu trả lời, khi chưa rõ thì hỏi hay giả định, tự kiểm tra sau khi viết, ngưỡng thu gọn. Tài liệu: phông, cỡ chữ, giãn dòng, lề, số trang của file Word, tên file xuất. Riêng tư: file AI không được xem. Xuất, nhập và đặt lại cài đặt |

## Đã thử

Trong ứng dụng thật, với **model giả lập**: kết nối bằng khóa API, đổi model, viết SRS có sơ đồ bằng kỹ năng, phóng to sơ đồ, xem nguồn, sửa một đoạn, xem bản cũ, viết test case, dừng rồi nhắn tiếp, lưu kỹ năng, tự sửa và so sánh, quy ước dự án, gửi lại tin nhắn cũ, tìm và ghim cuộc trò chuyện, viết tài liệu ở chế độ chuyên nghiệp, trả lời câu hỏi bằng nút, dán ảnh, xếp hàng tin nhắn, rẽ nhánh, nhận xét, quay lại rồi hoàn tác, thu gọn hội thoại, cập nhật nguồn đã đổi, xóa và khôi phục, đọc và trích nguồn từ thư mục tham khảo, xuất Word, Excel và PDF. CI lặp lại việc này với bản đã cài trên Windows. Nhờ đó tìm ra và sửa hai lỗi: cửa sổ trắng trơn sau khi một thông báo lỗi biến mất, và nút "Mục lục" biến mất khi cửa sổ nhỏ.

## Thử với Claude thật

Dữ liệu tự tạo, có cài sẵn lỗi để chấm: `evals/library` (thư viện trường: biên bản họp, email, mã nguồn) và `evals/meeting-rooms` (đặt phòng họp: thêm SRS, kết quả kiểm thử, biên bản nghiệm thu mẫu). Mới thử một, hai lượt cho mỗi kỹ năng.

| Yêu cầu | Kết quả |
|---|---|
| "Viết SRS cho dự án này" | Tự chọn đúng kỹ năng, nhận ra cả ba chỗ mâu thuẫn và hỏi trước khi viết. Sau đó viết SRS có 10 chức năng, 20 quy tắc và 15 điểm cần xác nhận, mất khoảng 2 phút |
| "Viết test case cho SRS.docx" | 111 test case trong 11 sheet, yêu cầu nào trong SRS cũng có test. Mất khoảng 2 phút rưỡi |
| "Vẽ sơ đồ use case cho dự án này" | Vẽ được ngay lần đầu: 10 use case, 6 tác nhân, có cả "Bộ hẹn giờ" và dịch vụ gửi tin. Hỏi lại 3 điểm có thể làm đổi sơ đồ. Mất chưa tới 1 phút |
| "Thêm sơ đồ use case vào SRS.docx" | Đủ 10 use case của SRS, giữ nguyên mã và tên. Tự nhận ra tác nhân "Hệ thống" trong SRS là không đúng và đề nghị sửa. Mất chưa tới 1 phút |
| "Viết SRS cho dự án này", chế độ chuyên nghiệp | PDF 16 trang có bìa, mục lục, sơ đồ use case, 9 use case, 15 quy tắc và danh sách nguồn. Mất khoảng 2 phút rưỡi, trả lời câu hỏi rồi sửa lại thêm hơn 1 phút |
| "Mô tả quy trình mượn, trả và gia hạn sách, có sơ đồ quy trình và biểu đồ", chế độ chuyên nghiệp | PDF 10 trang, ba lưu đồ và một biểu đồ, chữ và mũi tên không đè nhau. Lần viết đầu có lỗi LaTeX, AI tự sửa theo báo lỗi. Biểu đồ chỉ có hai cột vì nguồn chỉ ghi "60–80 lượt", AI nói rõ là không tự thêm số. Mất khoảng 1 phút rưỡi |
| "Viết lại SRS.docx thành bản chuyên nghiệp" (nút có sẵn trong app) | PDF 20 trang sau 2 phút. So bằng code: đủ 37 mã và 73 nguồn, không mất chữ nào của nội dung |
| "Viết hướng dẫn sử dụng cho lễ tân từ các ảnh màn hình", dự án chỉ có 3 ảnh | Đọc đúng chữ, nút và trạng thái trong ảnh, chèn cả 3 ảnh đúng chỗ. Chỗ ảnh không cho biết thì ghi "cần xác nhận" thay vì đoán. Khoảng nửa phút |
| "Viết báo cáo lỗi có kèm ảnh màn hình", chế độ chuyên nghiệp | PDF 3 trang có ảnh. Tự chỉ ra điều tester cần thử lại: lần sai trước đó có thể đã được tính. Khoảng 20 giây |
| "Viết tài liệu cho dự án này", cố ý mơ hồ | Hỏi 3 câu có phương án để chọn, trong đó có chỗ biên bản và mã nguồn nói khác nhau, rồi dừng chờ |
| Đổi mã nguồn từ 24 thành 12 giờ, rồi "cập nhật SRS.docx" (nút có sẵn trong app) | Sửa đúng các chỗ ghi 24 giờ và số dòng của nguồn, giữ nguyên phần khác. Nhắc rằng con số này chưa có trong biên bản họp. 10 giây |
| "Sinh dữ liệu test cho việc mượn và gia hạn sách" | Hơn 1 phút: 58 dòng giá trị biên và 2 bảng quyết định có 14 và 12 tổ hợp. Ngày hạn trả tính đúng, bỏ đúng tổ hợp không thể xảy ra, ghi lại cả hai chỗ nguồn nói khác nhau và hỏi độ dài mã thẻ thay vì tự đặt |
| "Viết SRS đầy đủ cho dự án này" (thư viện), sau khi có đủ 12 loại biểu đồ | 5 phút: Word 45 trang, đủ 14 chương, 20 hình của 11 loại, 13 use case, 18 quy tắc, 21 điểm cần xác nhận. Fuku báo chỗ thiếu, AI tự bổ sung |
| "Viết SRS đầy đủ cho dự án này" (đặt phòng họp), chế độ chuyên nghiệp | Lần đầu gần 10 phút: PDF 40 trang, 14 chương, 17 hình, tự chỉ ra ba lỗi của bản thử. Sau khi AI sửa được nhiều chỗ trong một lần: còn gần 6 phút |
| "Thêm sơ đồ lớp vào SRS" | Lần đầu AI chỉ đọc được phần đầu của tài liệu dài và phải dò mò. Nay tài liệu dài được đọc theo mục lục từng phần: thêm đúng mục, kèm bảng hành động, 49 giây |
| "Vẽ sơ đồ trạng thái của một cuốn sách" | 37 giây: 6 trạng thái, đủ bảng trạng thái và bảng chuyển. Ghi lại hai chỗ nguồn mâu thuẫn, hỏi 4 điều nguồn chưa nói thay vì tự vẽ thêm |
| "Vẽ sơ đồ trạng thái của một lượt đặt phòng", chế độ chuyên nghiệp | 48 giây: 7 trạng thái, sơ đồ khớp với bảng chuyển. Chỉ ra SRS, biên bản và mã nguồn ghi ba hạn hủy khác nhau |
| Hỏi một câu, bấm "Thu gọn hội thoại", rồi hỏi "Tôi vừa hỏi gì?" | Bản tóm tắt giữ đúng yêu cầu, con số, nguồn và chỗ hai nguồn nói khác nhau. AI trả lời đúng mà không đọc lại file. Vài giây |

Các kỹ năng còn lại, chấm theo lỗi cài sẵn và số đếm bằng code. Mỗi lần mất từ 20 giây tới gần 2 phút:

| Kỹ năng | Kết quả |
|---|---|
| Biên bản họp | Tách đúng điều đã chốt với điều mới đề xuất. Việc không ai nhận thì ghi "Cần xác nhận", ý kiến không rõ của ai thì không gán tên |
| Rà soát yêu cầu | 26 góp ý, trong đó có đủ 13/13 lỗi cài sẵn trong SRS |
| Báo cáo kiểm thử | 164 test, mọi số theo chức năng và mức ưu tiên đều đúng. Chỉ ra bảng tổng hợp gõ tay bị sai và một lỗi ghi "đã sửa" nhưng test vẫn không đạt |
| Mô tả chức năng từ mã nguồn | Tìm đủ 8/8 chỗ bất thường đã cài, và một lỗi thật ngoài dự kiến: đặt được lịch qua đêm |
| Câu hỏi làm rõ yêu cầu | 27 câu có phương án trả lời, đủ mọi chỗ các nguồn nói khác nhau |
| Đối chiếu yêu cầu với test | Đúng 4 yêu cầu chưa có test và 2 test không thuộc yêu cầu nào |
| Phân tích thay đổi | "Giáo viên chỉ được mượn 5 cuốn trong 30 ngày": đúng 5 test phải sửa trong 111 test, 2 quy tắc và 1 dòng mã nguồn. Tự nêu câu hỏi về sách giáo viên đang giữ theo hạn mức cũ |
| Kế hoạch kiểm thử | Hỏi về người, ngày giao và phạm vi thay vì tự đặt ra. Chia hai đợt 62 và 49 test, mọi số đều khớp với bộ test |
| User story | 14 story, 61 tiêu chí chấp nhận, phủ cả 10 chức năng của SRS |
| Mô tả quy trình | Hỏi trước khi viết. Phần hiện tại mà nguồn không nói thì ghi "Chưa có thông tin" hoặc "Giả định". Lúc thử, bản Word chưa có lưu đồ; nay đã có |
| Học mẫu | Học từ 2 biên bản nghiệm thu, không giữ lại tên hay số liệu cũ. Dùng lại ở dự án khác thì đúng thứ tự mục, đúng cột và câu chữ |

Thử lại riêng phần lưu đồ: quy trình mượn trả sách ra 2 lưu đồ có làn trong 34 giây, quy trình đặt phòng họp ra 1 lưu đồ 17 bước vừa một trang trong 70 giây. Hình khớp với bảng bước, tự chỉ ra chỗ hai nguồn nói khác nhau (14 và 10 ngày).

Những lần thử này làm lộ ra lỗi của Fuku khi xuất file, đã sửa:

- Nguồn trong Excel ghi "đoạn 167", không ai tìm lại được. Giờ ghi tên sheet và số dòng, với PDF thì ghi số trang.
- Mã test bị ngắt đôi trong bảng Word, cột chữ dài thì hẹp mà cột ngắn lại rộng.
- Biên bản theo mẫu bị đánh số hai lần ("2. II."), quốc hiệu nằm dưới tiêu đề, phần ký có khung và rơi sang trang riêng.

Đọc lại không thấy số liệu nào bị bịa: phần lớn chỗ AI tự đề xuất đều ghi "(Giả định, cần xác nhận)". Còn một số luồng lỗi AI tự thêm mà không ghi, ví dụ thẻ không hợp lệ.

Thử lại: `fuku chat evals/library "Viết SRS cho dự án này"`.

## An toàn của Kho tiện ích

- Agent vẫn chỉ dùng công cụ của Fuku. Dịch vụ do Fuku kết nối rồi đưa cho agent từng việc mà người dùng cho phép.
- Fuku không chạy chương trình nào từ kho: kết nối kiểu lệnh (`command`), hook, lệnh và agent phụ trong plugin bị bỏ qua và có báo cho người dùng.
- Kỹ năng của cộng đồng được tải từ đúng phiên bản đã đọc qua, có mã kiểm tra SHA-256. Nội dung khác đi thì không cài.
- Điều đang bật được lưu trong dữ liệu của app, không lưu trong thư mục dự án. Một dự án lấy từ nơi khác về không tự bật được gì.
- Khóa, mã ứng dụng và phiên đăng nhập nằm trong kho khóa của hệ điều hành.
- AI chỉ đề xuất kết nối bằng một thẻ trong cuộc trò chuyện. Người dùng thấy địa chỉ và tự bấm thì mới kết nối.
- Google Docs và Google Drive chỉ được xin quyền đọc, trừ khi người dùng bật quyền sửa trước khi đăng nhập.

Đã kiểm tra với máy chủ thật: ba dịch vụ mở trả về danh sách việc làm được; bảy dịch vụ còn lại mở được trang đăng nhập. Claude thật đã tra Microsoft Learn qua Fuku và trả lời đúng, có dẫn nguồn (`fuku chat --with service/microsoft-learn <thư mục> "…"`). Google không cho ứng dụng tự đăng ký nên người dùng tự tạo mã ứng dụng rồi dán vào Fuku; đã kiểm tra tới trang đăng nhập của Google. Figma và Asana chưa cho ứng dụng tự đăng ký nên chưa có trong kho.

## Chưa thử

- Đăng nhập bằng tài khoản thật vào Google Docs, Jira, Notion và các dịch vụ khác. Mới thử trọn vòng với dịch vụ giả lập.
- Chất lượng tài liệu khi AI dùng kỹ năng trong kho.

- **Chất lượng với engine khác Claude Code**, và khi chạy lặp lại nhiều lần.
- Model miễn phí của OpenCode trả lời thật. Đã tới được máy chủ của họ và nhận đúng thông báo hết lượt miễn phí của mạng máy thử; OpenCode gốc cũng bị từ chối như vậy.
- Đăng nhập ChatGPT và Claude thật trong ứng dụng trên Windows, gồm cả lúc Fuku tự cài Claude Code rồi mở cửa sổ đăng nhập.
- Khóa API thật của từng dịch vụ, Ollama và LM Studio thật. Mới thử với máy chủ giả lập theo đúng tài liệu của họ.
- Tài liệu thật của công ty và dự án có rất nhiều file.
- Mở file kết quả bằng Microsoft Word và Excel. Mới xem bằng LibreOffice.

## Cách dùng thử

1. Tải bộ cài ở [trang Releases](https://github.com/PhucHuwu/Fuku/releases). Muốn thử bản mới hơn thì mở tab Actions, chọn lần chạy mới nhất của nhánh `main`, tải `fuku-installer` rồi giải nén.
2. Chạy file cài. Bộ cài chưa có chữ ký số nên nếu SmartScreen cảnh báo, chọn **More info** rồi **Run anyway**.
3. Mở Fuku, chọn tài khoản AI. Có gói Claude thì bấm nút cạnh **Gói Claude**; có khóa API thì dán vào rồi bấm **Kết nối**.
4. Mở thư mục dự án và nhắn điều bạn cần. Nội dung file mà AI đọc sẽ được gửi tới dịch vụ AI đã chọn, nên hãy bỏ thông tin nhạy cảm ra trước.
