---
name: test-data
title: Sinh dữ liệu test
description: Sinh dữ liệu test từ yêu cầu hoặc mã nguồn: boundary value của từng trường, decision table, tổ hợp điều kiện pairwise.
role: tester
example: Sinh dữ liệu test cho 
output: Dữ liệu test.xlsx
---

# Sinh dữ liệu test

Kết quả: `Dữ liệu test.xlsx`. Các giá trị và tổ hợp do công cụ tính, không tự liệt kê.

## Trình tự
1. Đọc yêu cầu và mã nguồn liên quan. Ghi lại từng trường nhập với kiểu, giới hạn, có bắt buộc không, và từng quy tắc phụ thuộc nhiều điều kiện.
2. Các nguồn nói khác nhau về một giới hạn, hoặc thiếu giới hạn mà không đoán được: hỏi bằng `ask_user`. Đừng tự đặt con số.
3. Viết sheet `Trường nhập` bằng `write_document`: Trường | Kiểu | Nhỏ nhất | Lớn nhất | Bắt buộc | Nguồn. Giới hạn nào không có nguồn thì ghi "(Giả định, cần xác nhận)".
4. Gọi `boundary_values` một lần cho mọi trường, document là `Dữ liệu test.xlsx`, sheet là `Boundary value`.
5. Mỗi quy tắc nhiều điều kiện là một lần gọi `combine_conditions`, ghi vào một sheet riêng mang tên quy tắc:
   - Kết quả phụ thuộc vào mọi điều kiện, ít tổ hợp: cover = all.
   - Nhiều điều kiện gần như độc lập, như trình duyệt, vai trò, loại thanh toán: cover = pairs.
   - Tổ hợp không thể xảy ra thì khai báo trong impossible. Tổ hợp bị cấm nhưng người dùng vẫn làm được thì giữ lại, vì đó là test cần có.
6. Với decision table, thêm cột `Kết quả mong đợi` theo yêu cầu bằng `edit_document`. Yêu cầu không nói rõ thì ghi "(Giả định, cần xác nhận)".
7. Báo ngắn: có bao nhiêu trường, bao nhiêu dòng, giới hạn nào còn thiếu.

## Quy tắc
- Điều kiện là số thì dùng giá trị cụ thể quanh giới hạn, ví dụ Số sách đang mượn: 0, 2, 3, không ghi "nhiều".
- Dữ liệu là giả. Không dùng tên, số điện thoại, CCCD của người thật có trong tài liệu.
- Người dùng cần test case đầy đủ thì dùng skill Viết test case.
