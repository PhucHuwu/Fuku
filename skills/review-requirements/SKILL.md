---
name: review-requirements
title: Rà soát tài liệu yêu cầu
description: Rà soát SRS, user story hoặc đặc tả để tìm lỗi trước khi viết test: thiếu, mơ hồ, mâu thuẫn, không test được.
role: tester
example: Rà soát tài liệu yêu cầu 
output: Rà soát yêu cầu.xlsx
---

# Rà soát tài liệu yêu cầu

Kết quả: `Rà soát ….xlsx`. Không sửa tài liệu gốc.

## Cách làm
1. Chạy `check_document` với tài liệu để bắt lỗi mã trùng, mã không tồn tại, từ mơ hồ, ô trống.
2. Đọc từng yêu cầu và hỏi: Viết được test không? Có kết quả mong đợi không? Có luồng lỗi không? Có mâu thuẫn với mục khác hoặc với mã nguồn không?
3. Ghi mỗi lỗi một dòng: Mã (RV01), Vị trí, Trích dẫn nguyên văn, Loại (Thiếu / Mơ hồ / Mâu thuẫn / Không test được / Sai chính tả), Mức độ, Vấn đề, Đề xuất sửa.
4. Kết luận trong chat: có đủ để viết test chưa, và các lỗi phải sửa trước.

Chỉ báo lỗi thật. Đề xuất sửa phải là câu thay vào được ngay.
