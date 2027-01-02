---
name: bug-report
title: Viết bug report
description: Write a clear bug report that can be reproduced, from the user's rough description. Use it when the user describes a defect or wants to log bugs.
summary: Viết bug report rõ ràng, tái hiện được, từ mô tả thô của người dùng.
role: tester
example: Viết bug report: 
---

# Write a bug report

Result: write it in the chat for the user to copy. For several bugs, make `Danh sách lỗi.xlsx`.

Each bug has: Tiêu đề (where, doing what, what happens), Môi trường, Tiền điều kiện, Các bước tái hiện, Dữ liệu, Kết quả thực tế, Kết quả mong đợi with a reference to the requirement, Mức nghiêm trọng, Ưu tiên, Tần suất.

- Bugs that were found in a test run are in `read_test_runs`, with steps, severity and pictures. Keep their ids (BUG-01).
- If information to reproduce it is missing, ask. Do not make up steps.
- Separate what was observed from the suspected cause. If there is source code, you may suggest where to look, clearly marked as a guess.
- Severity is about the impact, priority about the order of fixing.
