---
name: learn-sample
title: Học mẫu tài liệu
description: Học cấu trúc và cách viết từ tài liệu mẫu của người dùng rồi lưu thành skill riêng để dùng lại.
role: common
example: Học mẫu từ file 
---

# Học mẫu tài liệu

Kết quả: một skill mới, lưu bằng `save_skill`.

1. Đọc hết tài liệu mẫu, có nhiều mẫu cùng loại thì đọc cả và tìm phần giống nhau.
2. Tách **khung cố định** khỏi **nội dung của dự án cũ**. Ghi lại:
   - Các mục theo đúng thứ tự và đúng tên; mục nào luôn có, mục nào tùy chọn.
   - Từng bảng: tên cột đúng từng chữ, thứ tự, giá trị được dùng trong cột phân loại.
   - Dòng chia nhóm trong bảng tính: có mấy cấp, tên từng cấp, và mỗi nhóm nhỏ nhất thường gồm những dòng gì. Với kịch bản kiểm thử, ghi lại bộ kiểm tra lặp lại cho từng loại thành phần như textbox, combobox, button.
   - Cách đánh mã, cách viết câu, mức chi tiết, câu chữ lặp lại ở mọi mẫu.
3. Tóm tắt cho người dùng và hỏi điểm chưa chắc.
4. Người dùng đồng ý thì lưu. Hướng dẫn trong skill viết cho người chưa từng thấy mẫu: trình tự, cấu trúc, cột, quy tắc, và một ví dụ ngắn với dữ liệu bịa. Ghi `output` là tên file mà skill làm ra, ví dụ `SRS.docx`, để người dùng chọn được skill này trong hộp "Tạo tài liệu".

Khi mẫu có các kiểu bảng sau, ghi vào skill cả cách viết chúng trong Fuku, kèm ví dụ:
- Dòng chia nhóm: một dòng chỉ có một ô, bắt đầu bằng `#`, như `| ## Textbox Email |`. Thêm một dấu `#` là sâu thêm một cấp.
- Bảng có dòng tên nằm trên dòng cột: tên ở ô đầu của dòng đầu, các ô khác để trống, dòng ngay dưới là tên cột in đậm.
- Bảng các bước, mỗi bước có nhiều đoạn, gạch đầu dòng hoặc khối code: viết bảng hai cột chỉ có dòng tên cột, một dòng trống, rồi danh sách đánh số. Mỗi mục của danh sách thành một dòng của bảng.

Skill giữ cấu trúc và cách viết. Mẫu là file Word và người dùng muốn file xuất ra giống mẫu cả bìa, header, kiểu chữ và kiểu bảng thì chỉ họ mở tài liệu, bấm mũi tên cạnh nút Xuất, chọn "Bìa và mẫu Word" rồi thêm chính file đó.

Không đưa tên khách hàng, tên người, số liệu hoặc nội dung thật của mẫu vào skill.
