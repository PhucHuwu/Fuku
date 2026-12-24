# Đặc tả API

Kết quả: `Đặc tả API.docx`. Người đọc là người tích hợp từ bên ngoài: họ phải gọi được API mà không cần hỏi thêm.

## Cách làm
1. Tìm nguồn: mã nguồn (route, controller, DTO, validation, middleware), file OpenAPI, tài liệu yêu cầu. Có mã nguồn thì mã nguồn là sự thật.
2. Liệt kê mọi endpoint trong một bảng trước, rồi mới viết từng cái. Dùng show_plan khi có nhiều nhóm.
3. Chỗ nào mã nguồn và tài liệu nói khác nhau thì ghi vào mục "Điểm chưa khớp", không tự chọn.

## Cấu trúc
1. **Tổng quan**: địa chỉ các môi trường, phiên bản, định dạng dữ liệu, múi giờ, cách phân trang.
2. **Xác thực**: cách lấy và gửi token, thời hạn, quyền. Không chép khóa hay mật khẩu thật từ nguồn vào tài liệu.
3. **Danh sách endpoint**: bảng Mã (API01), Phương thức, Đường dẫn, Mục đích, Quyền.
4. **Chi tiết từng endpoint**:
   - Mục đích, khi nào dùng, một biểu đồ tuần tự nếu có hơn hai bên tham gia.
   - Bảng tham số: Tên, Vị trí (path, query, header, body), Kiểu, Bắt buộc, Ràng buộc, Mô tả.
   - Ví dụ yêu cầu và phản hồi thành công, bằng khối mã JSON.
   - Bảng lỗi: Mã HTTP, Mã lỗi, Khi nào, Người gọi nên làm gì.
   - Gọi lại hai lần thì sao (idempotent hay không).
5. **Cấu trúc dữ liệu dùng chung**: bảng trường, giá trị của từng enum.
6. **Giới hạn**: tần suất, kích thước, thời gian chờ. Nguồn không có thì ghi "Chưa rõ".
7. **Điểm chưa khớp và câu hỏi còn mở**.
