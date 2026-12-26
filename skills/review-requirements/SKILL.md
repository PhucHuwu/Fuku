---
name: review-requirements
title: Rà soát tài liệu yêu cầu
description: Check an SRS, user stories or a specification for faults before tests are written: missing, vague, contradictory or untestable requirements, as a list in Excel. Use it for a review by a tester that ends in a list of findings.
summary: Rà soát SRS, user story hoặc đặc tả để tìm lỗi trước khi viết test: thiếu, mơ hồ, mâu thuẫn, không test được.
role: tester
example: Rà soát tài liệu yêu cầu 
output: Rà soát yêu cầu.xlsx
---

# Review requirements

Result: `Rà soát ….xlsx`. Do not change the original document.

## Steps
1. Run `check_document` on the document to find duplicate IDs, IDs that do not exist, vague words and empty cells.
2. Read each requirement and ask: can a test be written for it? Is there an expected result? Is there an error flow? Does it contradict another section or the source code?
3. One row for each finding: Mã (RV01), Vị trí, Trích dẫn nguyên văn, Loại (Thiếu / Mơ hồ / Mâu thuẫn / Không test được / Sai chính tả), Mức độ, Vấn đề, Đề xuất sửa.
4. Conclude in the chat: whether tests can be written now, and which findings have to be fixed first.

Report only real faults. A proposed fix is a sentence that can be put in as it is.
