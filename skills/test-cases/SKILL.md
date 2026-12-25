---
name: test-cases
title: Viết test case
description: Viết bộ test case từ SRS, user story, mô tả hoặc mã nguồn, có đủ trường hợp đúng, sai, biên, phân quyền.
role: tester
example: Viết test case cho 
output: Test case.xlsx
---

# Viết test case

Kết quả: `Test case.xlsx`, mỗi chức năng một sheet.

## Trình tự
1. Đọc yêu cầu. Lập danh sách điều kiện cần kiểm tra cho từng yêu cầu trước khi viết bước.
2. Chọn kỹ thuật:
   - Trường nhập: gọi `boundary_values` để có boundary value, rồi thêm equivalence partitioning, ký tự đặc biệt, tiếng Việt có dấu.
   - Nhiều điều kiện kết hợp: gọi `combine_conditions` để có decision table. Mỗi dòng của bảng là một test.
   - Có trạng thái: mỗi mũi tên của state diagram hoặc mỗi dòng của bảng chuyển trạng thái là một test, thêm các bước chuyển không được phép.
   - Phân quyền: mỗi vai trò, và khi chưa đăng nhập.
   - Thao tác thật: bấm hai lần, quay lại, mất mạng, hai người cùng sửa.
3. Viết mỗi chức năng một lần `add_to_document`.
4. Chạy `trace_coverage` giữa tài liệu yêu cầu và file test case, hoặc `trace_project` khi yêu cầu nằm ở nhiều tài liệu. Yêu cầu nào chưa có test thì viết thêm.
5. Chạy `check_document` và sửa lỗi.

## Cột
Mã | Yêu cầu | Tiêu đề | Tiền điều kiện | Các bước | Dữ liệu | Kết quả mong đợi | Ưu tiên | Loại

## Quy tắc
- Mã duy nhất trong cả file, ví dụ TC_DATLICH_001. Cột Yêu cầu ghi đúng mã trong tài liệu, ví dụ UC01.
- Mỗi test kiểm tra một điều. Các bước đánh số, ngăn bằng `<br>`.
- Dữ liệu là giá trị cụ thể, không viết "nhập dữ liệu hợp lệ".
- Kết quả mong đợi quan sát được: chữ hiện ra, trạng thái, dữ liệu được lưu. Yêu cầu không nói rõ thì ghi "(Giả định, cần xác nhận)".
