# Giai đoạn 1 – Trò chuyện để tạo tài liệu

Cập nhật: 23/12/2026

## Đã làm

| Phần | Kết quả |
|---|---|
| Bộ cài Windows | Cài cho riêng người dùng, không cần quyền admin. OpenCode đi kèm sẵn |
| Kết nối tài khoản | Claude (qua Claude Code đã cài trên máy), ChatGPT, khóa API hoặc máy chủ riêng |
| Dự án | Mở một thư mục. AI xem được Word, Excel, PDF, file chữ và mã nguồn trong đó, không đọc file mật khẩu và không sửa file gốc |
| Trò chuyện | Chữ hiện dần, thấy AI đang đọc và viết gì, dừng được, thử lại, sửa và gửi lại tin nhắn cũ, đính kèm, kéo thả hoặc nhắc file bằng `@`. Lịch sử được lưu, nhắn tiếp được, ghim, đổi tên và tìm theo nội dung được |
| Quy ước dự án | Viết một lần, AI làm theo trong mọi cuộc trò chuyện của dự án |
| Tài liệu | Xem trước Word và Excel, bấm nguồn để xem đoạn gốc, bôi đen để yêu cầu sửa, tự sửa, mục lục, xem, so sánh và dùng lại bản cũ, đổi tên, nhân bản, xuất file |
| Kỹ năng | 15 kỹ năng có sẵn cho BA và Tester; thêm từ thư mục, file .zip hoặc từ tài liệu mẫu |
| Công cụ kiểm tra | Nguồn trích dẫn, mã trùng hoặc thiếu, từ mơ hồ, ô trống; đối chiếu yêu cầu với test case. AI tự dùng, và người dùng cũng bấm được mà không tốn lượt AI |
| Cài đặt | Nền sáng hoặc tối, cỡ chữ, báo khi AI làm xong, model của Claude, phím tắt |

## Đã thử

Trong ứng dụng thật, với **model giả lập**: kết nối, viết SRS bằng kỹ năng, xem nguồn, sửa một đoạn, xem bản cũ, viết test case, dừng rồi nhắn tiếp, lưu kỹ năng, tự sửa và so sánh, quy ước dự án, gửi lại tin nhắn cũ, tìm và ghim cuộc trò chuyện, xuất Word và Excel. CI lặp lại việc này với bản đã cài trên Windows và đã đạt. Nhờ đó tìm ra và sửa một lỗi chỉ có trên Windows: cửa sổ trắng trơn sau khi một thông báo lỗi biến mất.

## Thử với Claude thật

Dữ liệu tự tạo trong `evals/library`: biên bản họp, email và mã nguồn, có cài sẵn ba chỗ nói khác nhau. Mới thử một lượt cho mỗi kỹ năng.

| Yêu cầu | Kết quả |
|---|---|
| "Viết SRS cho dự án này" | Tự chọn đúng kỹ năng, nhận ra cả ba chỗ mâu thuẫn và hỏi trước khi viết. Sau đó viết SRS có 10 chức năng, 20 quy tắc và 15 điểm cần xác nhận, mất khoảng 2 phút |
| "Viết test case cho SRS.docx" | 111 test case trong 11 sheet, yêu cầu nào trong SRS cũng có test. Mất khoảng 2 phút rưỡi |

Đọc lại không thấy số liệu nào bị bịa: phần lớn chỗ AI tự đề xuất đều ghi "(Giả định, cần xác nhận)". Còn một số luồng lỗi AI tự thêm mà không ghi, ví dụ thẻ không hợp lệ. Lần thử này làm lộ ra vài lỗi trình bày khi xuất Word và Excel, đã sửa.

Thử lại: `fuku chat evals/library "Viết SRS cho dự án này"`.

## Chưa thử

- **Chất lượng của 13 kỹ năng còn lại**, và chất lượng với engine khác Claude Code.
- Đăng nhập ChatGPT và Claude thật trong ứng dụng trên Windows.
- Tài liệu thật của công ty và dự án có rất nhiều file.
- Mở file kết quả bằng Microsoft Word và Excel. Mới xem bằng LibreOffice.

## Cách dùng thử

1. Trên GitHub, mở tab Actions, chọn lần chạy mới nhất của nhánh `main`, tải `fuku-installer` rồi giải nén.
2. Chạy file cài. Bộ cài chưa có chữ ký số nên nếu SmartScreen cảnh báo, chọn **More info** rồi **Run anyway**.
3. Mở Fuku, chọn tài khoản AI, bấm kiểm tra kết nối.
4. Mở thư mục dự án và nhắn điều bạn cần. Nội dung file mà AI đọc sẽ được gửi tới dịch vụ AI đã chọn, nên hãy bỏ thông tin nhạy cảm ra trước.
