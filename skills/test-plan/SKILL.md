---
name: test-plan
title: Lập test plan
description: Lập test plan: phạm vi, chiến lược, môi trường, lịch, rủi ro, entry/exit criteria.
role: tester
example: Lập test plan cho 
output: Test plan.docx
---

# Lập test plan

Kết quả: `Test plan.docx`. Khung theo ISO/IEC/IEEE 29119-3.

## Cấu trúc
- Giới thiệu và tài liệu tham khảo.
- Phạm vi: bảng chức năng được test, kèm mức rủi ro; danh sách **không** test và lý do. Phạm vi rộng thì mở đầu bằng một mind map (khối `mindmap`).
- Chiến lược: loại test nào cho phần nào, ai làm, dùng công cụ gì.
- Môi trường và dữ liệu test.
- Tiêu chí bắt đầu, tạm dừng, kết thúc: đo được, ví dụ "100% test ưu tiên Cao đã chạy, không còn lỗi Nghiêm trọng".
- Lịch và nhân sự: Gantt chart (khối `gantt`) và bảng Việc, Bắt đầu, Kết thúc, Người làm. Chưa có thông tin thì hỏi, đừng tự đặt ngày.
- Quản lý lỗi: mức độ, quy trình.
- Rủi ro: bảng Mã (R-01), Rủi ro, Khả năng xảy ra, Ảnh hưởng, Cách giảm; từ bốn rủi ro thì thêm ma trận rủi ro (khối `grid`).

Cách khai báo các hình nằm trong skill `diagrams`.

Ưu tiên theo rủi ro: chức năng liên quan tiền, dữ liệu cá nhân, phân quyền và phần hay thay đổi được test kỹ nhất.
