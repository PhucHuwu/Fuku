---
name: api-spec
title: Đặc tả API
description: Write an API specification (interface document) for integrators: every endpoint with parameters, limits, error codes and examples, from an OpenAPI, Swagger or Postman file, source code or requirements. Use it when others have to call an API of the project.
summary: Viết đặc tả API cho người tích hợp: từng endpoint, parameter, error code, ví dụ, từ file OpenAPI, Postman, mã nguồn hoặc yêu cầu.
role: ba
example: Viết đặc tả API cho 
output: Đặc tả API.docx
---

# API specification

Result: `Đặc tả API.docx`. The readers are integrators from outside: they must be able to call the API without asking.

## Steps
1. Find the sources with `list_files`: OpenAPI or Swagger files (.yaml, .yml, .json), Postman collections (.postman_collection.json), source code (routes, controllers, DTOs, validation, middleware), requirements.
2. Read OpenAPI, Swagger and Postman files with `read_api`, not with `read_file`: first the list of all operations, then the details group by group. It follows references and gives the lines to cite.
   - An OpenAPI or Swagger file states types, limits, required fields and errors. Take them over exactly.
   - A Postman collection only has examples. Which fields are required, their limits and the other errors have to come from the source code or the requirements. What no source says is "Chưa rõ" in the table and a question in the last chapter.
   - It also reads the other files of the project that a description is divided into. If it says that a part could not be read, tell the user what is missing because of that.
3. If there are more than 20 operations and the user did not say which ones, ask with `ask_user` whether to write all of them or certain groups. Use `show_plan` when there are several groups, and write one `add_to_document` for each group.
4. List all endpoints in one table first, then write each of them. Every endpoint of the source is in the document, or the document says why it is left out.
5. If there is source code as well, compare it with the description. Where they disagree, write it into the section "Điểm chưa khớp". Do not choose silently.
6. Run `check_document` and fix the errors.

## Structure
1. **Tổng quan**: addresses of the environments, version, data format, time zone, paging.
2. **Xác thực**: how to get and send the token, how long it is valid, permissions. Never copy real keys or passwords from the sources. `•••` stands for a value that Fuku has hidden: write a made-up value such as `<token>` instead.
3. **Danh sách endpoint**: table Mã (API01), Phương thức, Đường dẫn, Mục đích, Quyền.
4. **Chi tiết từng endpoint**, a section for each group and a subsection for each endpoint:
   - Purpose, when to use it, a sequence diagram if more than two parties take part.
   - Table of parameters: Tên, Vị trí (path, query, header, body), Kiểu, Bắt buộc, Ràng buộc, Mô tả. Nested fields keep the way to them, for example `items[].price`.
   - Examples of a request and a successful response, as JSON code blocks. Take the example of the source if it has one.
   - Table of errors: Mã HTTP, Mã lỗi, Khi nào, Người gọi nên làm gì.
   - What happens if it is called twice (idempotent or not).
5. **Cấu trúc dữ liệu dùng chung**: tables of fields, values of each enum. An object that several endpoints use is described here once.
6. **Giới hạn**: rate, size, timeout. Write "Chưa rõ" if no source says it.
7. **Điểm chưa khớp và câu hỏi còn mở**.

Put the source of each endpoint behind its purpose, with the lines that `read_api` gives.
