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
2. Người dùng chưa nói viết chi tiết tới đâu, dự án cũng không có mẫu hay quy ước về việc này: hỏi bằng `ask_user` một câu, "Theo chức năng" (mỗi yêu cầu vài test) hay "Tới từng thành phần của màn hình" (mỗi ô nhập, nút, danh sách đều có test riêng).
3. Chọn kỹ thuật:
   - Màn hình, khi viết tới từng thành phần: mỗi màn hình gọi `screen_tests` một lần, ghi thẳng vào sheet của màn hình đó. Khai báo đủ mọi thành phần theo SRS, wireframe hoặc mã nguồn, chỉ điền giới hạn, câu báo lỗi và hành vi có trong nguồn. Rồi viết tiếp nhóm `# Chức năng` vào cuối bảng đó bằng `edit_document`: luồng đúng, luồng sai, quyền, dữ liệu được lưu, lịch sử thao tác. Không chép lại các test đã được lập.
   - Trường nhập, khi viết theo chức năng: gọi `boundary_values` để có boundary value, rồi thêm equivalence partitioning, ký tự đặc biệt, tiếng Việt có dấu.
   - Nhiều điều kiện kết hợp: gọi `combine_conditions` để có decision table. Mỗi dòng của bảng là một test.
   - Có trạng thái: mỗi mũi tên của state diagram hoặc mỗi dòng của bảng chuyển trạng thái là một test, thêm các bước chuyển không được phép.
   - Phân quyền: mỗi vai trò, và khi chưa đăng nhập.
   - Thao tác thật: bấm hai lần, quay lại, mất mạng, hai người cùng sửa.
4. Viết mỗi chức năng một lần `add_to_document`.
5. Chạy `trace_coverage` giữa tài liệu yêu cầu và file test case, hoặc `trace_project` khi yêu cầu nằm ở nhiều tài liệu. Yêu cầu nào chưa có test thì viết thêm.
6. Chạy `check_document` và sửa lỗi.

## Cột
Mã | Yêu cầu | Tiêu đề | Tiền điều kiện | Các bước | Dữ liệu | Kết quả mong đợi | Ưu tiên | Loại

Người dùng có mẫu thì dùng đúng các cột của mẫu.

Sheet dài thì chia nhóm bằng dòng chỉ có một ô, bắt đầu bằng dấu `#`. Thêm một dấu `#` là vào sâu một cấp. Trong Excel các nhóm gập lại được:

| Mã | Yêu cầu | Tiêu đề | Tiền điều kiện | Các bước | Dữ liệu | Kết quả mong đợi | Ưu tiên | Loại |
|---|---|---|---|---|---|---|---|---|
| # Giao diện |
| ## Textbox Email |
| TC_DK_001 | UC01 | Để trống | Chưa đăng nhập | 1. Mở trang Đăng ký<br>2. Bấm Đăng ký | (để trống) | Hiện "Hãy nhập email" | Cao | Validate |
| # Chức năng |
| TC_DK_002 | UC01 | Đăng ký đúng | Email chưa dùng | 1. Nhập đủ các trường<br>2. Bấm Đăng ký | an@example.com | Hiện trang chủ | Cao | Chức năng |

## Quy tắc
- Mã duy nhất trong cả file, ví dụ TC_DATLICH_001. Cột Yêu cầu ghi đúng mã trong tài liệu, ví dụ UC01.
- Mỗi test kiểm tra một điều. Các bước đánh số, ngăn bằng `<br>`.
- Dữ liệu là giá trị cụ thể, không viết "nhập dữ liệu hợp lệ".
- Kết quả mong đợi quan sát được: chữ hiện ra, trạng thái, dữ liệu được lưu. Yêu cầu không nói rõ thì ghi "(Giả định, cần xác nhận)".
