---
name: srs
title: Viết SRS
description: Write or extend a complete software requirements specification (SRS), with all chapters and diagrams, from the project's minutes, documents and source code. Use it when the user asks for an SRS, a software specification or a part of one.
summary: Viết hoặc bổ sung tài liệu đặc tả yêu cầu phần mềm (SRS) đầy đủ các chương và biểu đồ, từ biên bản, tài liệu và mã nguồn của dự án.
role: ba
example: Viết SRS cho dự án này
output: SRS.docx
---

# Write an SRS

Result: one Word file, for example `SRS.docx`. The frame follows ISO/IEC/IEEE 29148, quality requirements follow ISO/IEC 25010.

## Steps
1. Read all business documents that matter. If there is source code, find screens, APIs, tables, permissions, scheduled jobs and configuration files to compare with.
2. Call `use_skill` with `diagrams` to learn how the diagrams are declared.
3. Before writing, make the lists that the whole document shares: actors, use cases (UC), business rules (BR), entities, screens (MH). Once a name or an ID is settled, use it unchanged in every diagram and table.
4. If the scope or a role is unclear, ask the user before you write.
5. Call `show_plan` with the chapters below. Write chapters 1–2 with `write_document`, then one `add_to_document` for each chapter or group of functions.
6. Run `check_document`. Add what it lists as missing from the SRS and fix the diagrams that it names. Run it again until only points to confirm are left.
7. Report briefly what is there and which points the user has to confirm.

If the user has an SRS template, follow it. Use this list to see what the template lacks and ask whether to add it. If the user wants only one part or a short version, write exactly that.

## Chapters
Start of the document: a table of facts (Dự án, Phiên bản, Ngày, Người lập, Người duyệt; write "Cần bổ sung" for what is unknown), the table "Lịch sử thay đổi" (Phiên bản, Ngày, Người sửa, Nội dung), then [TOC].

1. **Giới thiệu**: purpose and readers; scope, including what is **not** done; table of terms and abbreviations; references.
2. **Mô tả tổng quan**
   - Business context and goals, with a **context diagram** (`context`).
   - Main functions, with a **functional decomposition diagram** (`functions`).
   - Actors: name, description, main tasks. Permission table: one row for each function, one column for each role, cells say Có, Không or the condition.
   - Constraints; assumptions and dependencies.
3. **Yêu cầu chức năng**
   - **Use case diagram** (`usecase`, see the skill `use-case-diagram`) and the list of use cases (Mã, Tên, Actor, Ưu tiên) with the same IDs and names.
   - One section `### UC01 – Tên` for each use case, as described below.
   - A **flowchart** (`flowchart`) for each process that involves several people or has branches.
   - A **sequence diagram** (`sequence`) for the 2–4 use cases that matter most or that call other systems, inside the section of that use case.
4. **Quy tắc nghiệp vụ**: table Mã (BR01), Quy tắc, Áp dụng cho. A formula comes with one example in numbers.
5. **Vòng đời đối tượng**: an object with 3 or more states gets a **state diagram** (`states`) and a table of transitions, see the skill `state-diagram`.
6. **Yêu cầu dữ liệu**
   - **Data flow diagram (DFD)** (`dataflow`), with the same external entities as the context diagram.
   - **ERD** (`entities`), then one table of fields for each entity: Trường, Kiểu, Bắt buộc, Ràng buộc, Ý nghĩa.
   - **Class diagram** (`classes`): business objects with their main attributes, actions (approve, cancel, extend…) and relations. Leave it out only when every object is a plain list that is just added to, edited and deleted from.
   - How long data is kept, backup, deletion, personal data.
7. **Giao diện người dùng**: table of screens (Mã MH01, Tên, Vai trò, Use case); **screen flow** (`screens`); a **wireframe** (`wireframe`) for each main screen, with a table that describes its elements.
8. **Giao diện với bên ngoài**: other systems, devices and services. Table: Đối tượng, Mục đích, Dữ liệu gửi, Dữ liệu nhận, Cách nối, Khi lỗi thì sao.
9. **Báo cáo và thông báo**: table of reports (Tên, Người xem, Điều kiện lọc, Các cột); table of notifications and emails (Mã, Khi nào, Gửi cho ai, Nội dung nguyên văn).
10. **Yêu cầu phi chức năng**: table Mã (NFR01), Loại, Yêu cầu, Cách đo. Go through performance, availability, security, usability, compatibility, maintainability, scalability, legal.
11. **Môi trường và triển khai**: **deployment diagram** (`deployment`), minimum configuration, supported browsers and devices, migration of old data if any.
12. **Tiêu chí nghiệm thu**: conditions for acceptance, and how each group of requirements is verified.
13. **Traceability matrix**: Mục tiêu hoặc nguồn, Use case, Quy tắc, Màn hình, Thực thể. One row for each use case.
14. **Điểm cần xác nhận**: table STT, Nội dung, Đề xuất, Ảnh hưởng tới, Người trả lời.

A chapter or diagram that does not fit the project still gets one sentence "Không áp dụng vì …", for example "State diagram: không áp dụng vì không đối tượng nào có từ 3 trạng thái". Do not use that sentence to save work. When something is needed but no source says it, such as a wireframe or deployment diagram, propose it and mark it "(Giả định, cần xác nhận)". Never leave it out silently.

## Each use case
A table with two columns and the rows Actor, Mô tả, Kích hoạt, Tiền điều kiện, Hậu điều kiện, Quy tắc liên quan, Màn hình. Then:
- **Luồng chính**: numbered steps with one action each, written as "Người dùng…" or "Hệ thống…".
- **Luồng thay thế** and **Luồng lỗi**: say at which step the flow leaves, what the system shows, and where it returns to.
- **Acceptance criteria**: 2–4 lines "Khi … thì …" with concrete figures.

## Quality
- A requirement says one thing, can be tested, and has no vague words such as "nhanh", "thân thiện", "phù hợp", "v.v.".
- Non-functional requirements have numbers. If no source gives the number, propose one and mark it "(Giả định, cần xác nhận)".
- Where documents and source code disagree, add it to Điểm cần xác nhận and cite both sources.
- Complete without repeating: text does not retell a table, and a rule is written once and then referred to by its ID.
