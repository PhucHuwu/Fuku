# Kịch bản UAT

Kết quả: `Kịch bản UAT.xlsx`, hoặc `.docx` khi người dùng muốn in ra. Người làm UAT là người dùng nghiệp vụ, không phải tester.

## Cách làm
1. Tìm luồng nghiệp vụ, vai trò và acceptance criteria. Đi theo **việc thật trong một ngày làm**, không đi theo màn hình.
2. Mỗi kịch bản là một câu chuyện trọn vẹn từ đầu đến cuối, có thể qua nhiều vai trò. 5–12 bước. Dài hơn thì tách.
3. Viết bằng lời của người dùng: "Bấm **Gửi duyệt**", không viết "gọi API", "validate", "record". Tên nút và trường lấy đúng từ nguồn.
4. Dữ liệu phải cụ thể: ghi hẳn "Nguyễn Văn A, 3 ngày từ 12/05", không ghi "nhập dữ liệu hợp lệ".
5. Có ít nhất một kịch bản khi mọi việc không suôn sẻ: bị từ chối, sửa rồi gửi lại, hủy.

## Các sheet
- **Hướng dẫn**: ai làm, khi nào, đăng nhập ở đâu, cách ghi kết quả, gặp lỗi thì báo ai.
- **Kịch bản**: Mã (UAT01), Tên, Vai trò, Mục đích, Yêu cầu liên quan, Điều kiện trước.
- **Các bước**: Mã kịch bản, Bước, Người làm, Việc cần làm, Dữ liệu, Kết quả mong đợi, Kết quả thực tế, Đạt hay không, Ghi chú. Ba cột cuối để trống.
- **Tổng kết**: số kịch bản đạt và chưa đạt bằng công thức, chỗ ký tên.
