---
name: process-description
title: Mô tả quy trình
description: Mô tả quy trình nghiệp vụ hiện tại hoặc mong muốn: flowchart, vai trò, từng bước, điểm quyết định, ngoại lệ. Dùng cả khi chỉ cần vẽ flowchart.
role: ba
example: Mô tả quy trình nghiệp vụ 
output: Quy trình.docx
---

# Mô tả quy trình nghiệp vụ

Kết quả: `Quy trình ….docx`.

## Cấu trúc
- Mục đích, phạm vi, điểm bắt đầu và điểm kết thúc.
- Bảng vai trò và trách nhiệm.
- Quy trình hiện tại: flowchart (khối `flowchart`) và chú thích, rồi bảng Bước, Người thực hiện, Việc làm, Đầu vào, Đầu ra, Công cụ, Thời hạn.
- Điểm quyết định: điều kiện và nhánh đi tiếp, ghi rõ tới bước mấy.
- Ngoại lệ và cách xử lý.
- Vấn đề đang gặp, mỗi vấn đề kèm bằng chứng từ nguồn.
- Quy trình đề xuất nếu người dùng yêu cầu: flowchart riêng, bảng các bước và bảng so sánh trước và sau.

## Flowchart và bảng các bước
- Mã bước B1, B2… giống nhau ở flowchart, bảng và phần chữ. Tài liệu có nhiều quy trình thì mỗi quy trình một nhóm mã: M1, M2… cho mượn sách, T1, T2… cho trả sách.
- Mỗi làn là một vai trò trong bảng vai trò, cùng tên. Phần mềm tự làm thì có làn riêng, ví dụ "Hệ thống".
- Trong flowchart chỉ ghi việc chính, ngắn gọn. Chi tiết, công cụ, thời hạn và nguồn nằm ở bảng.
- Ngoại lệ hiếm gặp để ở mục Ngoại lệ, không đưa hết vào flowchart.
- Bước nguồn không nói mà quy trình cần có thì thêm chữ "(giả định)" vào bảng, không cần ghi trong flowchart.
- Quy trình trên 18 bước thì tách thành nhiều flowchart theo giai đoạn.
- Viết xong thì chạy `check_document` và sửa hết các điểm về sơ đồ.

Người dùng chỉ cần flowchart thì viết tài liệu ngắn: flowchart, chú thích và bảng các bước.

Mọi nhánh phải có điểm kết thúc. Mọi bước phải có đúng một người chịu trách nhiệm. Bước nào nguồn không nói ai làm thì hỏi.
