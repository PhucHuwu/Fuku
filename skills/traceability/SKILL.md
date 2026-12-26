---
name: traceability
title: Traceability matrix
description: Compare requirements with test cases: which requirements have no test, which tests follow an old version of a requirement, and which belong to none. Use it for a traceability matrix or a question about coverage.
summary: Đối chiếu yêu cầu với test case, chỉ ra yêu cầu chưa có test, test viết theo yêu cầu cũ và test không thuộc yêu cầu nào.
role: tester
example: Đối chiếu yêu cầu với test case
output: Traceability matrix.xlsx
---

# Traceability matrix

Result: `Traceability matrix.xlsx`.

1. Run `trace_project` to compare all documents of the project. If the user asks only about two documents, run `trace_coverage` with exactly those; they can be files of the project. If there are several versions, ask which one to use.
2. Use the result of the tool as it is. Do not count yourself.
3. Sheet "Ma trận": Mã yêu cầu, Tên, Test case, Số test, Trạng thái (Đủ / Thiếu / Chưa có / Cần xem lại).
4. Sheet "Cần bổ sung": requirements without tests, with titles of tests to write.
5. Sheet "Cần xem lại": places written before the requirement changed, how it changed, what to fix.
6. Sheet "Không rõ yêu cầu": tests that belong to no requirement or mention an ID that no longer exists.

Having a test does not mean being covered: read the requirements of high priority and write "Thiếu" when only the valid case is tested. If the user needs only the table of IDs and tests, tell them that they can export it on the page Traceability, without a document.
