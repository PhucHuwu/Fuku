---
name: traceability
title: Traceability matrix
description: Đối chiếu yêu cầu với test case, chỉ ra yêu cầu chưa có test và test không thuộc yêu cầu nào.
role: tester
example: Đối chiếu yêu cầu với test case
---

# Traceability matrix

Kết quả: `Traceability matrix.xlsx`.

1. Xác định tài liệu yêu cầu và tài liệu test case, là tài liệu trong Fuku hoặc file của dự án. Có nhiều bản thì hỏi dùng bản nào.
2. Chạy `trace_coverage`. Dùng đúng kết quả của công cụ, không tự đếm.
3. Sheet "Ma trận": Mã yêu cầu, Tên, Test case, Số test, Trạng thái (Đủ / Thiếu / Chưa có).
4. Sheet "Cần bổ sung": yêu cầu chưa có test, kèm tiêu đề test nên viết.
5. Sheet "Không rõ yêu cầu": test không gắn với yêu cầu nào.

Có test chưa chắc đã đủ: đọc các yêu cầu ưu tiên cao và ghi "Thiếu" khi chỉ có trường hợp đúng.
