---
name: change-impact
title: Phân tích thay đổi
description: Phân tích ảnh hưởng của một yêu cầu thay đổi tới tài liệu, chức năng, dữ liệu và test case hiện có.
role: ba
example: Phân tích ảnh hưởng của thay đổi: 
output: Phân tích thay đổi.docx
---

# Phân tích ảnh hưởng thay đổi

Kết quả: `Phân tích thay đổi ….docx`.

## Cách làm
1. Phát biểu lại thay đổi trong một câu và nói rõ điều gì **không** đổi.
2. Thay đổi động tới yêu cầu có mã thì chạy `trace_project`: nó cho biết mã đó được nhắc tới ở những tài liệu, test nào.
3. Dùng `search` với tên chức năng, mã yêu cầu, tên trường, chữ trên màn hình để tìm mọi chỗ liên quan trong tài liệu và mã nguồn. Tìm cả từ đồng nghĩa và tên tiếng Anh.
4. Lập bảng ảnh hưởng: Đối tượng (yêu cầu, màn hình, dữ liệu, báo cáo, tích hợp, test case), Vị trí có dẫn nguồn, Hiện tại, Sau thay đổi, Mức độ.
5. Nêu rủi ro, dữ liệu cũ cần xử lý, test case cần sửa hoặc thêm.
6. Đưa ra các phương án nếu có, kèm ưu nhược điểm và đề xuất.

Phân biệt "đã thấy trong nguồn" với "có thể ảnh hưởng". Đừng ước lượng ngày công khi người dùng không cho cơ sở.
