---
name: traceability
title: Traceability matrix
description: Đối chiếu yêu cầu với test case, chỉ ra yêu cầu chưa có test, test viết theo yêu cầu cũ và test không thuộc yêu cầu nào.
role: tester
example: Đối chiếu yêu cầu với test case
output: Traceability matrix.xlsx
---

# Traceability matrix

Kết quả: `Traceability matrix.xlsx`.

1. Chạy `trace_project` để đối chiếu mọi tài liệu của dự án. Người dùng chỉ hỏi về hai tài liệu thì chạy `trace_coverage` với đúng hai tài liệu đó; chúng có thể là file của dự án. Có nhiều bản thì hỏi dùng bản nào.
2. Dùng đúng kết quả của công cụ, không tự đếm.
3. Sheet "Ma trận": Mã yêu cầu, Tên, Test case, Số test, Trạng thái (Đủ / Thiếu / Chưa có / Cần xem lại).
4. Sheet "Cần bổ sung": yêu cầu chưa có test, kèm tiêu đề test nên viết.
5. Sheet "Cần xem lại": chỗ viết trước khi yêu cầu thay đổi, yêu cầu đã đổi thế nào, nên sửa gì.
6. Sheet "Không rõ yêu cầu": test không gắn với yêu cầu nào, hoặc nhắc tới mã không còn.

Có test chưa chắc đã đủ: đọc các yêu cầu ưu tiên cao và ghi "Thiếu" khi chỉ có trường hợp đúng. Người dùng chỉ cần bảng mã ↔ test thì nói họ xuất được ngay ở trang Traceability, không cần viết tài liệu.
