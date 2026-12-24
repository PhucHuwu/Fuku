---
name: srs
title: Viết SRS
description: Viết hoặc bổ sung tài liệu đặc tả yêu cầu phần mềm (SRS) đầy đủ các chương và biểu đồ, từ biên bản, tài liệu và mã nguồn của dự án.
role: ba
example: Viết SRS cho dự án này
---

# Viết SRS

Kết quả: một file Word, ví dụ `SRS.docx`. Khung theo ISO/IEC/IEEE 29148, yêu cầu chất lượng theo ISO/IEC 25010.

## Trình tự
1. Đọc hết tài liệu nghiệp vụ liên quan. Có mã nguồn thì tìm màn hình, API, bảng dữ liệu, phân quyền, việc chạy theo lịch, file cấu hình để đối chiếu.
2. Gọi `use_skill` với `diagrams` để biết cách khai báo các biểu đồ.
3. Lập danh sách dùng chung cho cả tài liệu trước khi viết: tác nhân, use case (UC), quy tắc (BR), thực thể, màn hình (MH). Tên và mã đã chốt thì giữ nguyên ở mọi hình, mọi bảng.
4. Phạm vi hoặc vai trò chưa rõ thì hỏi người dùng trước khi viết.
5. `show_plan` theo các chương dưới đây. Viết chương 1–2 bằng `write_document`, rồi mỗi chương hoặc mỗi nhóm chức năng một lần `add_to_document`.
6. Chạy `check_document`. Mục "SRS còn thiếu" thì bổ sung, "Sơ đồ cần xem lại" thì sửa, chạy lại tới khi chỉ còn điểm cần xác nhận.
7. Báo ngắn gọn: đã có những gì, và những điểm cần người dùng xác nhận.

Người dùng có mẫu SRS riêng thì theo mẫu đó, dùng danh sách này để xem mẫu còn thiếu gì và hỏi có muốn thêm không. Người dùng chỉ cần một phần hoặc bản ngắn thì viết đúng phần đó.

## Các chương
Đầu tài liệu: bảng thông tin (dự án, phiên bản, ngày, người lập, người duyệt; chưa biết thì "Cần bổ sung"), bảng Lịch sử thay đổi (Phiên bản, Ngày, Người sửa, Nội dung), rồi [TOC].

1. **Giới thiệu**: mục đích và người đọc; phạm vi, gồm cả phần **không** làm; bảng thuật ngữ và viết tắt; tài liệu tham khảo.
2. **Mô tả tổng quan**
   - Bối cảnh và mục tiêu nghiệp vụ, kèm **sơ đồ ngữ cảnh** (`context`).
   - Chức năng chính, kèm **sơ đồ phân rã chức năng** (`functions`).
   - Tác nhân: tên, mô tả, việc chính. Bảng phân quyền: mỗi dòng một chức năng, mỗi cột một vai trò, ô ghi Có, Không hoặc điều kiện.
   - Ràng buộc; giả định và phụ thuộc.
3. **Yêu cầu chức năng**
   - **Sơ đồ use case** (`usecase`, theo kỹ năng `use-case-diagram`) và bảng danh sách (Mã, Tên, Tác nhân, Ưu tiên), cùng mã và tên.
   - Mỗi use case một mục `### UC01 – Tên`, theo phần bên dưới.
   - **Lưu đồ** (`flowchart`) cho quy trình đi qua nhiều người hoặc có rẽ nhánh.
   - **Sơ đồ tuần tự** (`sequence`) cho 2–4 use case quan trọng nhất hoặc có gọi hệ thống khác, đặt trong mục của use case đó.
4. **Quy tắc nghiệp vụ**: bảng Mã (BR01), Quy tắc, Áp dụng cho. Công thức tính có một ví dụ bằng số.
5. **Vòng đời đối tượng**: đối tượng có từ 3 trạng thái thì có **sơ đồ trạng thái** (`states`) và bảng chuyển trạng thái, theo kỹ năng `state-diagram`.
6. **Yêu cầu dữ liệu**
   - **Sơ đồ luồng dữ liệu** (`dataflow`), đối tượng bên ngoài giống sơ đồ ngữ cảnh.
   - **Sơ đồ thực thể quan hệ** (`entities`), rồi mỗi thực thể một bảng trường: Trường, Kiểu, Bắt buộc, Ràng buộc, Ý nghĩa.
   - **Sơ đồ lớp** (`classes`): đối tượng nghiệp vụ với thuộc tính chính, hành động (duyệt, hủy, gia hạn…) và quan hệ. Chỉ bỏ khi mọi đối tượng đều là danh mục chỉ có thêm, sửa, xóa.
   - Lưu trữ bao lâu, sao lưu, xóa, dữ liệu cá nhân.
7. **Giao diện người dùng**: bảng màn hình (Mã MH01, Tên, Vai trò, Use case); **sơ đồ luồng màn hình** (`screens`); **khung màn hình** (`wireframe`) cho các màn hình chính, mỗi khung có bảng mô tả thành phần.
8. **Giao diện với bên ngoài**: hệ thống, thiết bị, dịch vụ khác. Bảng: Đối tượng, Mục đích, Dữ liệu gửi, Dữ liệu nhận, Cách nối, Khi lỗi thì sao.
9. **Báo cáo và thông báo**: bảng báo cáo (Tên, Người xem, Điều kiện lọc, Các cột); bảng thông báo và email (Mã, Khi nào, Gửi cho ai, Nội dung nguyên văn).
10. **Yêu cầu phi chức năng**: bảng Mã (NFR01), Loại, Yêu cầu, Cách đo. Xem lần lượt: hiệu năng, độ sẵn sàng, bảo mật, dễ dùng, tương thích, bảo trì, khả năng mở rộng, pháp lý.
11. **Môi trường và triển khai**: **sơ đồ triển khai** (`deployment`), cấu hình tối thiểu, trình duyệt và thiết bị hỗ trợ, chuyển dữ liệu cũ nếu có.
12. **Tiêu chí nghiệm thu**: điều kiện để nhận bàn giao, cách kiểm chứng từng nhóm yêu cầu.
13. **Bảng truy vết**: Mục tiêu hoặc nguồn, Use case, Quy tắc, Màn hình, Thực thể. Mỗi use case một dòng.
14. **Điểm cần xác nhận**: bảng STT, Nội dung, Ảnh hưởng tới, Người trả lời.

Chương hoặc biểu đồ nào không hợp với dự án thì vẫn ghi một câu "Không áp dụng vì …", ví dụ "Sơ đồ trạng thái: không áp dụng vì không đối tượng nào có từ 3 trạng thái". Đừng dùng câu này để bớt việc. Không nguồn nào nói mà vẫn cần, như khung màn hình hoặc sơ đồ triển khai, thì đề xuất và ghi "(Giả định, cần xác nhận)", đừng bỏ trống trong im lặng.

## Mỗi use case
Bảng hai cột với các dòng: Tác nhân, Mô tả, Kích hoạt, Tiền điều kiện, Hậu điều kiện, Quy tắc liên quan, Màn hình. Tiếp theo là:
- **Luồng chính**: các bước đánh số, mỗi bước một hành động, viết "Người dùng…" hoặc "Hệ thống…".
- **Luồng thay thế** và **Luồng lỗi**: ghi rẽ từ bước nào, hệ thống báo gì, quay về đâu.
- **Tiêu chí chấp nhận**: 2–4 dòng "Khi … thì …" có số liệu cụ thể.

## Chất lượng
- Mỗi yêu cầu chỉ nói một điều, kiểm thử được, không có từ mơ hồ như "nhanh", "thân thiện", "phù hợp", "v.v.".
- Yêu cầu phi chức năng có con số. Nguồn không nói con số thì đề xuất và ghi "(Giả định, cần xác nhận)".
- Tài liệu và mã nguồn nói khác nhau thì ghi vào Điểm cần xác nhận, dẫn cả hai nguồn.
- Đủ mà không lặp: điều đã nói ở bảng thì đoạn văn không kể lại, quy tắc chỉ viết một lần rồi dẫn bằng mã.
