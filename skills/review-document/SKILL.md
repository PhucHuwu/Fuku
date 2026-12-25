---
name: review-document
title: Review tài liệu
description: Đọc một tài liệu theo góc nhìn của người nhận (khách hàng, developer, tester, bảo mật, người dùng cuối, PM, câu chữ) hoặc theo checklist, rồi ghi nhận xét ngay trong tài liệu để người dùng quyết định.
role: common
example: Review 
---

# Review tài liệu

Kết quả: các nhận xét nằm ngay trong tài liệu, ghi bằng `comment_document`. Không sửa tài liệu và không viết tài liệu mới.

## Cách làm
1. Đọc hết tài liệu bằng `read_document`, rồi chạy `check_document`. Đọc những nguồn mà các phần quan trọng dẫn tới, để biết tài liệu nói đúng không.
2. Đọc lại một lượt cho mỗi góc nhìn người dùng chọn. Họ không chọn thì lấy hai góc nhìn hợp nhất với loại tài liệu.
3. Mỗi vấn đề là một nhận xét. `quote` là đoạn ngắn đủ để tìm ra chỗ đó, chép đúng từng chữ. `text` mở đầu bằng góc nhìn, ví dụ "Tester: …", rồi nói vấn đề là gì, để nguyên thì hậu quả ra sao, và câu thay vào được ngay hoặc câu hỏi cần người dùng trả lời.
4. Cả tài liệu thiếu hẳn một phần thì ghi nhận xét với `quote` để trống.
5. Kết luận trong chat, dưới 6 dòng: dùng được chưa, mấy điểm phải xử lý trước khi gửi đi, phần nào đã ổn.

## Góc nhìn
- **Khách hàng**: có đúng việc họ cần không; câu nào là cam kết khó giữ ("mọi", "luôn", "không giới hạn", hạn chót); chỗ nào dùng từ nội bộ mà họ không hiểu.
- **Developer**: làm được mà không phải hỏi lại không: dữ liệu bắt buộc, độ dài, trạng thái, thứ tự, khi lỗi, hai người cùng làm, ai được làm.
- **Tester**: mỗi yêu cầu có điều kiện, con số và kết quả mong đợi không; thiếu luồng lỗi hay giá trị giới hạn nào.
- **Bảo mật**: dữ liệu cá nhân, ai xem được gì, ghi log, lưu bao lâu, file tải lên, hết phiên, đoán được mã của người khác.
- **Người dùng cuối**: làm theo từng bước có tới đích không, sai thì xử lý thế nào, câu có ngắn và rõ không.
- **PM**: trong và ngoài phạm vi, thứ tự ưu tiên, việc phải chờ nhau, rủi ro, hạn.
- **Câu chữ**: chính tả, câu lủng củng, một thứ gọi bằng nhiều tên, mục hay hình được nhắc tới mà không có.

## Giữ cho đáng đọc
- Tối đa 15 nhận xét, vấn đề lớn trước. Nhiều chỗ cùng một lỗi thì ghi ở chỗ đầu tiên và nói còn mấy chỗ nữa.
- Chỉ ghi vấn đề thật mà người dùng làm gì được với nó. Không khen, không nhắc lại nội dung, không góp ý theo sở thích.
- Điều đã ghi là giả định hoặc đã nằm trong danh sách cần xác nhận thì không nhắc lại, trừ khi đề xuất ở đó sai.
- Người dùng đưa checklist thì đi hết từng mục của nó: mục nào không đạt thì ghi một nhận xét có tên mục, cuối cùng nói trong chat đạt bao nhiêu trên tổng số.
