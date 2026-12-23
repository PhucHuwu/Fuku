# Giai đoạn 1 – Trò chuyện để tạo tài liệu

Cập nhật: 23/12/2026

## Đã làm

| Phần | Kết quả |
|---|---|
| Bộ cài Windows | Cài cho riêng người dùng, không cần quyền admin. OpenCode đi kèm sẵn |
| Kết nối tài khoản | Claude (qua Claude Code đã cài trên máy), ChatGPT, khóa API hoặc máy chủ riêng |
| Dự án | Mở một thư mục. AI xem được Word, Excel, PDF, file chữ và mã nguồn trong đó, không đọc file mật khẩu và không sửa file gốc |
| Trò chuyện | Chữ hiện dần, thấy AI đang đọc và viết gì, dừng được, đính kèm hoặc kéo thả file, lịch sử được lưu và nhắn tiếp được |
| Tài liệu | Xem trước Word và Excel, bấm nguồn để xem đoạn gốc, bôi đen để yêu cầu sửa, xem và dùng lại bản cũ, xuất file |
| Kỹ năng | 15 kỹ năng có sẵn cho BA và Tester; thêm từ thư mục, file .zip hoặc từ tài liệu mẫu |
| Công cụ kiểm tra | Nguồn trích dẫn, mã trùng hoặc thiếu, từ mơ hồ, ô trống; đối chiếu yêu cầu với test case |

## Đã thử

Trong ứng dụng thật, với **model giả lập**: kết nối, viết SRS bằng kỹ năng, xem nguồn, sửa một đoạn, xem bản cũ, viết test case, dừng rồi nhắn tiếp, lưu kỹ năng, xuất Word và Excel. CI được đặt để lặp lại việc này với bản đã cài trên Windows.

## Chưa thử

- **Chất lượng kỹ năng với AI thật.** Model giả lập chỉ chứng minh phần mềm chạy đúng, không nói gì về chất lượng tài liệu.
- Đăng nhập ChatGPT và Claude thật trong ứng dụng trên Windows.
- Tài liệu thật của công ty và dự án có rất nhiều file.
- Mở file kết quả bằng Microsoft Word và Excel. Mới xem bằng LibreOffice.

## Cách dùng thử

1. Trên GitHub, mở tab Actions, chọn lần chạy mới nhất của nhánh `main`, tải `fuku-installer` rồi giải nén.
2. Chạy file cài. Bộ cài chưa có chữ ký số nên nếu SmartScreen cảnh báo, chọn **More info** rồi **Run anyway**.
3. Mở Fuku, chọn tài khoản AI, bấm kiểm tra kết nối.
4. Mở thư mục dự án và nhắn điều bạn cần. Nội dung file mà AI đọc sẽ được gửi tới dịch vụ AI đã chọn, nên hãy bỏ thông tin nhạy cảm ra trước.
