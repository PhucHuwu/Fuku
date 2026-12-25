---
name: slides
title: Làm slide trình bày
description: Làm bài trình chiếu PowerPoint từ tài liệu của dự án, như kickoff, trình duyệt SRS, báo cáo tiến độ, kết quả test, demo. Có cách khai báo slide, phải đọc trước khi viết file .pptx.
role: common
example: Làm slide trình bày cho khách hàng từ 
output: Slide trình bày.pptx
---

# Làm slide trình bày

Kết quả: một file `.pptx`, ví dụ `Trình duyệt SRS.pptx`. Bạn viết Markdown, Fuku tự dàn trang, chọn cỡ chữ, vẽ hình; chữ và bảng trong file xuất ra vẫn sửa được bằng PowerPoint. Màu và font do người dùng chọn trong Cài đặt, đừng nói tới trong slide.

## Trước khi viết
1. Đọc tài liệu nguồn. Số liệu, mã, tên gọi trên slide phải khớp với SRS, test report, biên bản… mà slide rút ra từ đó.
2. Chưa rõ ba điều sau thì hỏi bằng ask_user: trình bày cho ai, sau buổi họp cần họ làm gì (duyệt, chọn phương án, nắm tình hình), có bao nhiêu phút.
3. Mỗi slide nói khoảng 2 phút. Không biết thời lượng thì làm 8–12 slide.

## Cách khai báo
| Viết | Thành |
|---|---|
| `# ` đầu tiên | Slide bìa. Bên dưới là một, hai dòng ngắn: cho ai, nhóm nào, tháng mấy |
| `# ` các lần sau | Slide mở chương, bên dưới nhiều nhất một câu. Dưới 10 slide thì không cần chia chương |
| `## ` | Một slide, chữ sau dấu là tiêu đề |
| `### ` | Một thẻ trong slide. Các thẻ tự đứng cạnh nhau, 2 đến 6 thẻ |
| `### 85%` | Thẻ số: con số dưới 12 chữ được viết rất lớn, dòng dưới nói đó là gì |
| `> ` | Ghi chú của người nói, không hiện trên slide |
| `[TOC]` | Danh sách chương hoặc slide, dùng cho slide Nội dung |

Danh sách, bảng, ảnh và mọi loại sơ đồ viết như trong tài liệu Word. Một sơ đồ đi cùng vài gạch đầu dòng thì Fuku để chữ bên trái, hình bên phải. Không dùng HTML, không tự ghi số slide, không kẻ ---.

```
# Phần mềm mượn sách

Trình duyệt SRS cho Ban giám đốc

Nhóm BA, tháng 12/2026

> Chào mọi người. Hôm nay cần chốt phạm vi giai đoạn 1.

## Bạn đọc chờ 11 phút vì mọi lượt mượn đều qua quầy

### 180
lượt mượn mỗi ngày [[Biên bản.docx:12]]

### 11 phút
chờ trung bình ở quầy [[Biên bản.docx:13]]

### 4
thủ thư làm luân phiên [[Biên bản.docx:15]]

> Số liệu tháng 11, thủ thư đếm tay trong hai tuần.

## Bạn đọc tự mượn, thủ thư chỉ xử lý ngoại lệ

- Quét thẻ và sách tại máy
- Máy kiểm tra hạn thẻ
- Thủ thư chỉ gia hạn thẻ
```

## Viết cho dễ theo dõi
- Mỗi slide một ý. Tiêu đề là kết luận của slide: "Bạn đọc chờ 11 phút vì mọi lượt mượn đều qua quầy", không phải "Hiện trạng". Một câu dưới 14 chữ, không có dấu chấm cuối.
- Ưu tiên thẻ, thẻ số, bảng và sơ đồ. Không để ba slide liền nhau chỉ có gạch đầu dòng.
- Tối đa 5 gạch đầu dòng, mỗi ý dưới 15 chữ. Cả slide dưới 80 từ, lời giải thích đưa xuống ghi chú.
- So sánh, xu hướng, tỷ lệ thì dùng biểu đồ (khối `chart`) thay cho bảng; mốc thời gian dùng `gantt`; rủi ro, stakeholder dùng `grid`. Cách khai báo nằm trong skill `diagrams`.
- Bảng tối đa 6 dòng và 5 cột. Dài hơn thì chỉ lấy dòng đáng nói, phần còn lại ghi "Chi tiết ở SRS".
- Sơ đồ trên slide gọn hơn trong tài liệu: flowchart dưới 8 bước, use case diagram dưới 8 use case. Chú thích hình là tùy chọn.
- Slide nội dung nào cũng có ghi chú: 2–4 câu người trình bày sẽ nói, số liệu lấy từ đâu, câu hỏi dễ gặp.
- Nguồn [[…]] ghi ngay sau con số như mọi tài liệu. Fuku không in nguồn lên slide, chỉ đưa vào ghi chú khi người dùng xuất kèm nguồn.

## Dàn ý thường dùng
- Kickoff: vì sao làm, phạm vi có và không có, stakeholder và vai trò, mốc thời gian, rủi ro, cách phối hợp.
- Trình duyệt SRS: mục tiêu, actor và việc của họ, quy trình mới, màn hình chính, yêu cầu phi chức năng đáng nói, điểm cần quyết định.
- Báo cáo tiến độ: kết luận trước (đúng hạn hay trễ), đã xong, đang làm, vướng gì, cần ai giúp.
- Kết quả test: có nên release không, số liệu pass/fail, lỗi còn mở theo mức độ, vùng rủi ro, đề xuất.
- Demo, UAT: việc người dùng làm được, từng bước kèm ảnh màn hình, cách góp ý.

Slide cuối nói rõ cần người nghe làm gì, trước ngày nào. Không làm slide "Cảm ơn".

## Viết xong
Fuku báo slide nào quá nhiều chữ, chữ trong hình quá nhỏ hay còn trống. Sửa hết bằng edit_document rồi mới báo xong. Trả lời ngắn: bao nhiêu slide, nói khoảng mấy phút, slide nào cần người dùng xem lại.
