---
name: api-tests
title: Viết API test
description: Write test cases for an API from an OpenAPI, Swagger or Postman file, an API specification or source code: valid calls, missing fields, limits, formats, sign-in, permissions, errors, and flows over several calls. Use it when the user wants to test endpoints rather than screens.
summary: Viết test case cho API từ file OpenAPI, Postman, đặc tả API hoặc mã nguồn: gọi đúng, thiếu trường, giá trị biên, phân quyền, mã lỗi và luồng nhiều lời gọi.
role: tester
example: Viết API test cho 
output: API test.xlsx
---

# Write API tests

Result: `API test.xlsx`, one sheet for each group of operations, and a sheet for flows over several calls.

## Steps
1. Find the description of the API with `list_files`: OpenAPI or Swagger (.yaml, .yml, .json), Postman collections (.postman_collection.json), an API specification among the documents. Look at it with `read_api`: first the list, then the details of the operations to test.
2. Read the requirements and the source code of these operations as well. The description says what the data look like, not what the business wants.
3. If there are more than 20 operations and the user did not say which ones, ask with `ask_user` which groups come first.
4. Call `api_tests` once for each group, with the document `API test.xlsx` and the name of the group as the sheet. Give the ID of the requirement when the group belongs to one. The tool makes the tests for valid data, missing fields, limits, types, formats, sign-in, things that do not exist, and every error that the file states. Do not write those again.
5. Append the group `# Nghiệp vụ` to each sheet with `edit_document`, with what the description cannot know:
   - Rules between fields, and rules that depend on data that is already there.
   - What is stored or changed afterwards, checked with another call.
   - The same call sent twice, and two people who change the same thing.
   - Each role that may or may not call it, and the data of another customer.
   - Paging, sorting and filters: first page, last page, a page too far, no results.
6. Write the sheet `Luồng nhiều bước`: real work that takes several calls, for example create, read, change, delete. Each step says which value of an earlier answer it uses.
7. Go through "(Giả định, cần xác nhận)". Replace it where the requirements or the source code give the answer. Ask the user about the rest in one list, not one by one.
8. Run `trace_coverage` if there are requirements with IDs, then `check_document`, and fix the errors.

For a Postman collection, the tool only makes tests from the examples, because a collection does not say which fields are required or what their limits are. Take both from the source code or the requirements, or ask, and use `boundary_values` for the values.

If there is no such file, read the routes, controllers and validation in the source code, and write the tests yourself with the columns below and the groups `## Luồng đúng`, `## Validate dữ liệu gửi lên`, `## Đăng nhập và phân quyền`, `## Lỗi khác`.

## Columns
Mã | Yêu cầu | Tiêu đề | Tiền điều kiện | Các bước | Dữ liệu | Kết quả mong đợi | Ưu tiên | Loại

Leave out Yêu cầu when no requirement has an ID. If the user has a template, use exactly its columns.

## Rules
- Expected results have the HTTP status and what can be seen in the answer, for example the error code or a field with its value. "Gọi thành công" is not enough.
- Data are made up. Never write tokens, keys, passwords or data of real customers into a test. `•••` stands for a value that Fuku has hidden.
- Say in the precondition which environment and which data have to be there. Tests must not run against production.
- Fuku does not call the API itself. Never claim that a test has passed.
