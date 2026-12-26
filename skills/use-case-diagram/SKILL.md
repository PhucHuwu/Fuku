---
name: use-case-diagram
title: Vẽ use case diagram
description: Find actors, use cases and their relations and draw a use case diagram, as a document of its own or as part of an existing SRS.
summary: Tìm actor, use case và quan hệ giữa chúng rồi vẽ use case diagram, thành tài liệu riêng hoặc thêm vào SRS có sẵn.
role: ba
example: Vẽ use case diagram cho dự án này
output: Use case diagram.docx
---

# Draw a use case diagram

If there is an SRS, add the diagram at the start of its chapter Yêu cầu chức năng and keep the IDs and names of its use cases. Otherwise write `Use case diagram.docx`.

## Steps
1. Read the documents and source code that matter: who can sign in, menus and permissions, scheduled jobs, outside services.
2. List actors and use cases. If a role or the scope is unclear, ask the user before drawing.
3. Write the block `usecase`, a caption and the tables below.
4. Run `check_document`, fix every remark about diagrams, then report what has to be confirmed.

## Actors
- An actor is a role, not the name of a person or a department: "Thủ thư", not "Chị Lan".
- Actors are outside of the system. "Hệ thống" and the "Cơ sở dữ liệu" of the software itself are no actors.
- Scheduled jobs have the actor "Bộ hẹn giờ". Payment gateways, email and other software are actors behind the arrow.
- If a role can do everything that another role can, use `kế thừa` and do not connect each use case again.

## Use cases
- A use case is a complete goal of an actor, named with a verb and an object: "Gia hạn sách". Clicking a button, opening a page or validating a field is a step inside, not a use case.
- Adding, editing, deleting and viewing the same list is one use case "Quản lý …", unless different people do them or different rules apply.
- `include`: a part that **always** happens and that two or more use cases share. If only one use case has it, keep it in its flow.
- `extend`: a part that happens **only sometimes**. The arrow goes from the extension to the base use case.
- Signing in is a precondition. Do not connect every use case to it with `include`.
- Fewer relations are easier to read. When in doubt, leave it out.

## Tables
A document of its own has two tables below the diagram, with a source in each row:
- Actors: Tên, Vai trò, Loại (người dùng, hệ thống ngoài).
- Use cases: Mã, Tên, Actor, Mô tả in one sentence.

After them come the points to confirm, if there are any.
