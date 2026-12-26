---
name: solution-design
title: Viết tài liệu giải pháp
description: Write a solution design for a requirement or a change: business flow, database changes, and every API or function with its input, output and processing steps. Use it for a technical solution, a detailed design or "tài liệu giải pháp".
summary: Viết tài liệu giải pháp cho một yêu cầu hoặc thay đổi: luồng nghiệp vụ, thay đổi cơ sở dữ liệu, từng API hoặc hàm với dữ liệu vào, dữ liệu ra và các bước xử lý.
role: ba
example: Viết tài liệu giải pháp cho 
output: Tài liệu giải pháp.docx
---

# Write a solution design

Result: `Tài liệu giải pháp.docx`. A developer who has read it can write the code, and a tester knows what to check, without asking anyone.

## Steps
1. Read the requirement, then find the source code that matters: routes, controllers, services, SQL, scheduled jobs, configuration files. Take the names of APIs, tables, columns and constants exactly from the source. If the solution needs something that does not exist yet, propose a name and mark it "(đề xuất)".
2. Before writing, list the modules that are touched; the APIs and functions that are **new**, **changed** or **removed**; the tables and columns that change; the other systems that are called.
3. If there are very different ways to do it, or the requirement lacks something that would change the whole solution, ask with `ask_user` and include the way you propose.
4. With many APIs, call `show_plan` by module and write one `add_to_document` for each module.
5. Run `check_document` and fix every error before you say that it is done.

If the user has a template, follow it: same section names, same order, same columns. For a small change, leave out sections that have nothing to say.

## Structure
Start of the document: name of the solution, table of facts (Dự án, Mã yêu cầu, Phiên bản, Ngày, Người viết, Người duyệt), the table "Lịch sử thay đổi", then [TOC].

1. **Căn cứ**: which requirement, who raised it, related documents. The goal in a few lines, and what this solution does **not** do.
2. **Nội dung thay đổi**
   - Table Hiện tại, Sau thay đổi, Lý do. One row for each change that users or other systems can notice.
   - Business flow after the change: a flowchart (`flowchart`), or a sequence diagram (`sequence`) when two or more systems take part. See the skill `diagrams`.
   - Database changes: one section for each table, saying Thêm, Sửa or Bỏ for each column: Tên cột, Kiểu, Null, Mặc định, Ý nghĩa, Thay đổi. Indexes, initial data and migration of old data belong here.
3. **One chapter for each module**, in it one section for each group of functions, and one subsection for each API or function as described below.
4. **Ảnh hưởng và triển khai**: functions, reports and other systems that are affected; new configuration; order of deployment; how to go back to the old version; what to watch after release.
5. **Điểm cần xác nhận**: STT, Nội dung, Đề xuất, Ảnh hưởng tới, Người trả lời.

## Each API or function
The heading is what it does, for example "API hủy lịch khám", followed by "(thêm mới)" or "(sửa)".

**Thông tin chung**: one sentence of description, method and path, headers, who may call it, where it is called from. For a function that is not an API, give its name and module.

**Dữ liệu vào** and **Dữ liệu ra**, one table each. The name of the table is in the first cell of the first row, the other cells of that row are empty, and the row right below has the column names in bold:

| Dữ liệu vào | | | | | |
|---|---|---|---|---|---|
| **STT** | **Tên trường** | **Kiểu** | **Độ dài** | **Bắt buộc** | **Mô tả** |
| 1 | appointmentId | String | 36 | Có | Mã lịch khám cần hủy |
| 2 | reason | String | 500 | Không | Lý do hủy |

Fields inside an object are numbered after their parent: 3, 3.1, 3.2. For a field with fixed values, list every value and its meaning.

**Các bước xử lý** is a table, too. Write only the row of column names, one empty line, then a numbered list. Fuku turns each step into a row of the table, so a step can have several paragraphs, bullets, substeps and code blocks.

| STT | Xử lý |
|---|---|

1. Kiểm tra dữ liệu vào. `appointmentId` trống thì trả lỗi `INVALID_INPUT`, dừng.
2. Tìm lịch khám:

   ```sql
   SELECT id, status, start_at FROM appointment WHERE id = :appointmentId
   ```

   - Không có dòng nào: trả lỗi `NOT_FOUND`, dừng.
   - Còn dưới 24 giờ tới `start_at`: trả lỗi `TOO_LATE`, dừng.
3. Đổi `status` thành `CANCELLED`, ghi lịch sử, trả kết quả thành công.

**Lỗi trả về**: Mã lỗi, Khi nào, Thông báo cho người dùng.

## Rules
- One step does one thing: what it takes, from where, under which condition, what it returns when that fails, and which step comes next. Every branch has an end.
- Cover what can go wrong: wrong data, nothing found, another system fails or times out, the same call comes twice, two people edit at once.
- A step based on existing code cites its source. Where the present behaviour stays, say so and do not copy the code.
- SQL and JSON or XML examples use parameters or made-up data.
- Never put real passwords, tokens, keys or server addresses into the document. Name the configuration entry that holds them.
