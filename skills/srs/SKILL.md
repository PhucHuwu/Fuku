---
name: srs
title: Viết SRS
description: Viết hoặc bổ sung tài liệu đặc tả yêu cầu phần mềm (SRS) từ biên bản, tài liệu và mã nguồn của dự án.
role: ba
example: Viết SRS cho dự án này
---

# Viết SRS

Kết quả: một file Word, ví dụ `SRS.docx`. Khung theo ISO/IEC/IEEE 29148.

## Trình tự
1. Đọc hết tài liệu nghiệp vụ liên quan. Có mã nguồn thì tìm màn hình, API, bảng dữ liệu để đối chiếu.
2. Lập danh sách tác nhân và chức năng. Phạm vi hoặc vai trò chưa rõ thì hỏi người dùng trước khi viết.
3. Viết lần lượt từng chương. Mỗi nhóm chức năng là một lần `add_to_document`.
4. Chạy `check_document`, sửa hết lỗi, rồi báo các điểm cần xác nhận.

## Cấu trúc
- Bảng thông tin tài liệu: dự án, phiên bản, ngày, người lập, người duyệt. Chưa biết thì để "Cần bổ sung".
- [TOC]
- Giới thiệu: mục đích; phạm vi, gồm cả phần **không** làm; thuật ngữ; tài liệu tham khảo.
- Mô tả tổng quan: bối cảnh; bảng tác nhân (tên, vai trò, quyền); ràng buộc; giả định và phụ thuộc.
- Yêu cầu chức năng: mở đầu bằng sơ đồ use case (theo kỹ năng `use-case-diagram`) và bảng danh sách use case (Mã, Tên, Tác nhân, Ưu tiên), cùng mã và tên như nhau. Sau đó mỗi use case là một mục `### UC01 – Tên`.
- Quy tắc nghiệp vụ: bảng Mã (BR01), Quy tắc, Áp dụng cho.
- Đối tượng có vòng đời từ 3 trạng thái, như đơn hàng, phiếu mượn, lịch hẹn: sơ đồ trạng thái và bảng chuyển trạng thái (theo kỹ năng `state-diagram`).
- Yêu cầu dữ liệu: bảng trường của từng đối tượng chính (Trường, Kiểu, Bắt buộc, Ràng buộc).
- Yêu cầu phi chức năng: bảng Mã (NFR01), Loại, Yêu cầu, Cách đo.
- Điểm cần xác nhận: bảng STT, Nội dung, Ảnh hưởng tới, Người trả lời.

## Mỗi use case
Bảng hai cột với các dòng: Tác nhân, Mô tả, Kích hoạt, Tiền điều kiện, Hậu điều kiện, Quy tắc liên quan. Tiếp theo là:
- **Luồng chính**: các bước đánh số, mỗi bước một hành động, viết "Người dùng…" hoặc "Hệ thống…".
- **Luồng thay thế** và **Luồng lỗi**: ghi rẽ từ bước nào, hệ thống báo gì, quay về đâu.

## Chất lượng
- Mỗi yêu cầu chỉ nói một điều, kiểm thử được, không có từ mơ hồ như "nhanh", "thân thiện", "phù hợp", "v.v.".
- Yêu cầu phi chức năng có con số. Nguồn không nói con số thì đề xuất và ghi "(Giả định, cần xác nhận)".
- Tài liệu và mã nguồn nói khác nhau thì ghi vào Điểm cần xác nhận, dẫn cả hai nguồn.
