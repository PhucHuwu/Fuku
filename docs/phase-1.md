# Giai đoạn 1 – Trò chuyện để tạo tài liệu

Cập nhật: 23/12/2026

## Đã làm

| Phần | Kết quả |
|---|---|
| Bộ cài Windows | Cài cho riêng người dùng, không cần quyền admin. OpenCode đi kèm sẵn |
| Kết nối tài khoản | Claude (qua Claude Code đã cài trên máy), ChatGPT, khóa API hoặc máy chủ riêng |
| Dự án | Mở một thư mục. AI xem được Word, Excel, PDF, ảnh, file chữ và mã nguồn trong đó, không đọc file mật khẩu và không sửa file gốc |
| Trò chuyện | Chữ hiện dần, thấy AI đang đọc và viết gì, dừng được, thử lại, sửa và gửi lại tin nhắn cũ, đính kèm, kéo thả hoặc nhắc file bằng `@`. Lịch sử được lưu, nhắn tiếp được, ghim, đổi tên và tìm theo nội dung được |
| Hỏi lại và báo tiến độ | AI hỏi bằng câu có sẵn phương án để bấm chọn, có ô cho ý khác. Việc dài có danh sách bước, tích dần khi làm xong |
| Hàng đợi, rẽ nhánh | Nhắn tiếp khi AI đang làm, tin nhắn chờ tới lượt. Rẽ nhánh từ một câu trả lời để thử hướng khác. Xuất cuộc trò chuyện ra Word, lưu một câu trả lời thành tài liệu |
| Ảnh | Dán ảnh chụp màn hình hoặc dùng ảnh trong dự án. AI nhìn được ảnh và chèn vào tài liệu Word, Excel, PDF |
| Quy ước dự án | Viết một lần, AI làm theo trong mọi cuộc trò chuyện của dự án |
| Tài liệu | Xem trước Word và Excel, bấm nguồn để xem đoạn gốc, bôi đen để yêu cầu sửa, tự sửa, mục lục, xem, so sánh và dùng lại bản cũ, đổi tên, nhân bản, xuất file. Có thể xuất không kèm nguồn để gửi khách hoặc để ký |
| Nhận xét | Ghi nhận xét ở nhiều chỗ trong tài liệu, rồi gửi AI sửa một lần |
| Nguồn đã đổi | Khi file nguồn đổi sau lúc viết, Fuku chỉ ra đoạn cũ và đoạn mới. Người dùng nhờ AI cập nhật, bấm "Vẫn đúng", hoặc cập nhật vị trí nếu đoạn đó chỉ dời chỗ |
| Thùng rác | Tài liệu và cuộc trò chuyện đã xóa giữ 30 ngày, có nút hoàn tác ngay lúc xóa. Xuất mọi tài liệu thành một file .zip |
| Chế độ chuyên nghiệp | Nút bật trong khung soạn tin. AI viết bằng LaTeX, Fuku dựng PDF có bìa, mục lục, công thức, sơ đồ và biểu đồ. Xem trước từng trang, bấm nguồn, phóng to, bôi đen để yêu cầu sửa; xuất PDF hoặc mã LaTeX; đổi qua lại với Word. Không cần cài LaTeX, không cần mạng để dựng |
| Sơ đồ use case | Vẽ từ tài liệu và mã nguồn, thành file riêng hoặc trong SRS. Phóng to, lưu ảnh, bấm để yêu cầu sửa. Dùng Times New Roman của máy; máy không có thì dùng Tinos, phông mở có chữ rộng bằng nhau |
| Lưu đồ quy trình | Có làn cho từng vai trò, bước, quyết định và nhánh quay lại. Dùng được trong Word, Excel, PDF và xem trước. AI chỉ khai báo bước và mũi tên; Fuku tự xếp chỗ, đi dây để các đường không đè lên nhau. Mã bước trong hình và trong bảng được đối chiếu tự động |
| Kỹ năng | 16 kỹ năng có sẵn cho BA và Tester; thêm từ thư mục, file .zip hoặc từ tài liệu mẫu; gửi kỹ năng của mình cho người khác bằng file .zip. Lưu câu hay nhắn để dùng lại bằng `/` |
| Công cụ kiểm tra | Nguồn trích dẫn, mã trùng hoặc thiếu, sơ đồ use case lệch với tài liệu, từ mơ hồ, ô trống; đối chiếu yêu cầu với test case. AI tự dùng, và người dùng cũng bấm được mà không tốn lượt AI |
| Cài đặt | Nền sáng hoặc tối, cỡ chữ, báo khi AI làm xong, model của Claude, mức suy nghĩ, thông tin về bạn, mức sử dụng AI, phím tắt |

## Đã thử

Trong ứng dụng thật, với **model giả lập**: kết nối, viết SRS có sơ đồ bằng kỹ năng, phóng to sơ đồ, xem nguồn, sửa một đoạn, xem bản cũ, viết test case, dừng rồi nhắn tiếp, lưu kỹ năng, tự sửa và so sánh, quy ước dự án, gửi lại tin nhắn cũ, tìm và ghim cuộc trò chuyện, viết tài liệu ở chế độ chuyên nghiệp, trả lời câu hỏi bằng nút, dán ảnh, xếp hàng tin nhắn, rẽ nhánh, nhận xét, cập nhật nguồn đã đổi, xóa và khôi phục, xuất Word, Excel và PDF. CI lặp lại việc này với bản đã cài trên Windows. Nhờ đó tìm ra và sửa hai lỗi: cửa sổ trắng trơn sau khi một thông báo lỗi biến mất, và nút "Mục lục" biến mất khi cửa sổ nhỏ.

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

## Chưa thử

- **Chất lượng với engine khác Claude Code**, và khi chạy lặp lại nhiều lần.
- Đăng nhập ChatGPT và Claude thật trong ứng dụng trên Windows.
- Tài liệu thật của công ty và dự án có rất nhiều file.
- Mở file kết quả bằng Microsoft Word và Excel. Mới xem bằng LibreOffice.

## Cách dùng thử

1. Trên GitHub, mở tab Actions, chọn lần chạy mới nhất của nhánh `main`, tải `fuku-installer` rồi giải nén.
2. Chạy file cài. Bộ cài chưa có chữ ký số nên nếu SmartScreen cảnh báo, chọn **More info** rồi **Run anyway**.
3. Mở Fuku, chọn tài khoản AI, bấm kiểm tra kết nối.
4. Mở thư mục dự án và nhắn điều bạn cần. Nội dung file mà AI đọc sẽ được gửi tới dịch vụ AI đã chọn, nên hãy bỏ thông tin nhạy cảm ra trước.
