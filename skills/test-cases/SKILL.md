---
name: test-cases
title: Viết test case
description: Write a set of test cases from an SRS, user stories, a description or source code, covering valid, invalid, boundary and permission cases. Use it when the user asks for test cases or a test script for screens and functions.
summary: Viết bộ test case từ SRS, user story, mô tả hoặc mã nguồn, có đủ trường hợp đúng, sai, biên, phân quyền.
role: tester
example: Viết test case cho 
output: Test case.xlsx
---

# Write test cases

Result: `Test case.xlsx`, one sheet for each function.

## Steps
1. Read the requirements. For each one, list the conditions to check before you write any steps.
2. If the user has not said how detailed the tests should be, and the project has no template or convention for it, ask one question with `ask_user`: "Theo chức năng" (a few tests for each requirement) or "Tới từng thành phần của màn hình" (every field, button and list has its own tests).
3. Choose the technique:
   - Screens, when tests go down to each element: call `screen_tests` once for each screen and let it write straight into the sheet of that screen. Declare every element that the SRS, the wireframe or the source code has. Fill in only limits, error messages and behaviour that a source states. Then append the group `# Chức năng` to that table with `edit_document`: valid flows, invalid flows, permissions, stored data, history of actions. Do not repeat tests that were already made.
   - Input fields, when tests go by function: call `boundary_values` for the boundary values, then add equivalence partitioning, special characters and Vietnamese with accents.
   - Several conditions together: call `combine_conditions` for the decision table. Each row of it is one test.
   - States: one test for each arrow of the state diagram or each row of the table of transitions, plus the transitions that are not allowed.
   - Permissions: each role, and somebody who is not signed in.
   - What people really do: click twice, go back, lose the connection, two people editing the same thing.
4. Write one `add_to_document` for each function.
5. Run `trace_coverage` with the requirements and the test case file, or `trace_project` when the requirements are in several documents. Write tests for the requirements that have none.
6. Run `check_document` and fix the errors.

## Columns
Mã | Yêu cầu | Tiêu đề | Tiền điều kiện | Các bước | Dữ liệu | Kết quả mong đợi | Ưu tiên | Loại

If the user has a template, use exactly its columns.

Divide a long sheet into groups with rows that have a single cell starting with `#`. One more `#` goes one level deeper. The groups fold in Excel:

| Mã | Yêu cầu | Tiêu đề | Tiền điều kiện | Các bước | Dữ liệu | Kết quả mong đợi | Ưu tiên | Loại |
|---|---|---|---|---|---|---|---|---|
| # Giao diện |
| ## Textbox Email |
| TC_DK_001 | UC01 | Để trống | Chưa đăng nhập | 1. Mở trang Đăng ký<br>2. Bấm Đăng ký | (để trống) | Hiện "Hãy nhập email" | Cao | Validate |
| # Chức năng |
| TC_DK_002 | UC01 | Đăng ký đúng | Email chưa dùng | 1. Nhập đủ các trường<br>2. Bấm Đăng ký | an@example.com | Hiện trang chủ | Cao | Chức năng |

## Rules
- IDs are unique in the whole file, for example TC_DATLICH_001. The column Yêu cầu has the exact ID from the document, for example UC01.
- One test checks one thing. Number the steps and separate them with `<br>`.
- Data are concrete values, never "nhập dữ liệu hợp lệ".
- Expected results can be observed: the text that appears, a state, stored data. If the requirement does not say it, mark it "(Giả định, cần xác nhận)".
