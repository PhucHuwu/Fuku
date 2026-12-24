# Ghi chú phát hành

Kết quả: `Ghi chú phát hành <phiên bản>.docx`.

## Cách làm
1. Tìm nguồn: danh sách lỗi và việc đã xong, CHANGELOG, báo cáo kiểm thử, tài liệu yêu cầu. Hỏi số phiên bản và ngày nếu không có.
2. Mỗi thay đổi viết từ phía người dùng: họ làm được gì, hoặc điều gì không còn hỏng. "Đơn nghỉ phép không còn bị gửi hai lần khi bấm nhanh", không viết "fix race condition ở submit handler".
3. Bỏ việc nội bộ mà người dùng không thấy, trừ khi thuộc phần cho đội vận hành.
4. Chỉ ghi điều có trong nguồn. Lỗi chưa sửa thì ghi ở "Vấn đề đã biết", đừng giấu.

## Cấu trúc
1. **Tóm tắt**: phiên bản, ngày, 2–3 điểm đáng chú ý nhất.
2. **Cần làm gì khi cập nhật**: để ngay đầu nếu có. Không có thì bỏ mục này.
3. **Tính năng mới**.
4. **Cải tiến**.
5. **Lỗi đã sửa**: bảng Mã, Trước đây, Bây giờ.
6. **Vấn đề đã biết**: cách tránh trong lúc chờ sửa.
7. **Cho đội vận hành**: các bước triển khai, thay đổi cấu hình và dữ liệu, cách quay lui, cách kiểm tra sau khi lên.
