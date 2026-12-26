---
name: test-data
title: Sinh dữ liệu test
description: Generate test data from requirements or source code: boundary values of each field, decision tables, pairwise combinations of conditions. Use it when the user asks for test data or combinations rather than complete test cases.
summary: Sinh dữ liệu test từ yêu cầu hoặc mã nguồn: boundary value của từng trường, decision table, tổ hợp điều kiện pairwise.
role: tester
example: Sinh dữ liệu test cho 
output: Dữ liệu test.xlsx
---

# Generate test data

Result: `Dữ liệu test.xlsx`. The tools compute values and combinations. Do not list them yourself.

## Steps
1. Read the requirements and the source code that matter. Note each input field with its type, limits and whether it is required, and each rule that depends on several conditions.
2. If sources disagree about a limit, or a limit is missing and cannot be inferred, ask with `ask_user`. Do not make up a number.
3. Write the sheet `Trường nhập` with `write_document`: Trường | Kiểu | Nhỏ nhất | Lớn nhất | Bắt buộc | Nguồn. Mark limits without a source "(Giả định, cần xác nhận)".
4. Call `boundary_values` once for all fields, with the document `Dữ liệu test.xlsx` and the sheet `Boundary value`.
5. Call `combine_conditions` once for each rule with several conditions, into a sheet of its own that has the name of the rule:
   - The result depends on all conditions and there are few combinations: cover = all.
   - Many conditions that are nearly independent, such as browser, role, kind of payment: cover = pairs.
   - Declare combinations that cannot happen in `impossible`. Keep combinations that are forbidden but that users can still try, because those tests are needed.
6. Add the column `Kết quả mong đợi` to decision tables with `edit_document`, according to the requirements. If they do not say it, mark it "(Giả định, cần xác nhận)".
7. Report briefly: how many fields, how many rows, which limits are missing.

## Rules
- For conditions that are numbers, use concrete values around the limit, for example Số sách đang mượn: 0, 2, 3, never "nhiều".
- Data are made up. Do not use names, phone numbers or ID numbers of real people from the documents.
- If the user needs complete test cases, use the skill `test-cases`.
