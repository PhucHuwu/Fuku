---
name: state-diagram
title: Vẽ state diagram
description: Mô tả vòng đời của một đối tượng như đơn hàng, lịch hẹn, phiếu mượn: các trạng thái, việc làm đổi trạng thái, điều kiện. Thành tài liệu riêng hoặc thêm vào SRS có sẵn.
role: ba
example: Vẽ state diagram của 
output: State diagram.docx
---

# Vẽ state diagram

Đã có SRS thì thêm vào sau chương Quy tắc nghiệp vụ của nó. Chưa có thì viết `State diagram ….docx`.

## Trình tự
1. Tìm đối tượng có vòng đời. Người dùng chưa nói đối tượng nào mà có nhiều thì hỏi bằng `ask_user`.
2. Tìm trạng thái trong tài liệu, cột trạng thái, hằng số và chỗ mã nguồn đổi trạng thái.
3. Với từng trạng thái, tự hỏi: ai hoặc việc gì làm nó đổi, với điều kiện nào, có quay lại được không, để quên thì sao.
4. Viết khối `states`, chú thích và hai bảng bên dưới.
5. Chạy `check_document`, sửa hết các điểm về sơ đồ, rồi báo điều cần xác nhận.

## Trạng thái và mũi tên
- Trạng thái là tình trạng kéo dài một lúc, đặt tên bằng tính chất: "Chờ duyệt", "Đã hủy". "Duyệt đơn" là việc, thuộc về mũi tên.
- Dùng đúng tên trong nguồn. Tên trong mã nguồn như CANCELLED thì ghi tiếng Việt, tên gốc để trong bảng trạng thái.
- Một việc dẫn tới hai trạng thái thì mỗi mũi tên có điều kiện trong ngoặc vuông.
- Hết giờ, quá hạn do hệ thống tự làm cũng là mũi tên.
- Đừng thêm bước chuyển mà không nguồn nào nói. Thấy thiếu, ví dụ không có cách hủy, thì hỏi hoặc ghi vào điểm cần xác nhận.
- Hai việc độc lập, như thanh toán và giao hàng, là hai sơ đồ.

## Bảng kèm theo
- Trạng thái: Trạng thái, Ý nghĩa, Được làm gì, Nguồn.
- Chuyển trạng thái: Từ, Sự kiện, Điều kiện, Tới, Người thực hiện, Nguồn. Mỗi mũi tên một dòng, tên trạng thái giống hệt sơ đồ, kể cả việc không làm đổi trạng thái.

Sau đó là các bước chuyển không được phép mà nguồn có nói, và các điểm cần xác nhận.
