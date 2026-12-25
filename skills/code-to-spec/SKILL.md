---
name: code-to-spec
title: Mô tả chức năng từ mã nguồn
description: Đọc mã nguồn có sẵn và mô tả lại chức năng, màn hình, quy tắc bằng ngôn ngữ nghiệp vụ.
role: ba
example: Đọc mã nguồn và mô tả chức năng 
output: Mô tả chức năng.docx
---

# Mô tả chức năng từ mã nguồn

Kết quả: `Mô tả chức năng ….docx`, viết cho người không biết lập trình.

## Cách làm
1. `list_files` để biết cấu trúc, đọc README và file khai báo đường dẫn, menu, API.
2. Đi theo từng chức năng: màn hình → xử lý → dữ liệu. Tìm điều kiện kiểm tra, thông báo lỗi, phân quyền, hằng số.
3. Với mỗi chức năng: ai dùng, mở từ đâu, các trường nhập và ràng buộc, các bước, quy tắc, thông báo, dữ liệu thay đổi.
4. Lập danh sách chỗ đáng ngờ: chức năng dở dang, quy tắc mâu thuẫn, giá trị viết cứng.

Đây là mô tả **hệ thống đang làm gì**, không phải nên làm gì. Mỗi quy tắc dẫn tới dòng mã nguồn. Dịch tên biến sang từ nghiệp vụ, chỉ giữ tên gốc trong ngoặc khi cần đối chiếu. Không chép mã nguồn vào tài liệu.
