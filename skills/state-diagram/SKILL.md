---
name: state-diagram
title: Vẽ state diagram
description: Describe the life cycle of an object such as an order, an appointment or a loan: its states, what changes them, under which conditions. As a document of its own or as part of an existing SRS.
summary: Mô tả vòng đời của một đối tượng như đơn hàng, lịch hẹn, phiếu mượn: các trạng thái, việc làm đổi trạng thái, điều kiện. Thành tài liệu riêng hoặc thêm vào SRS có sẵn.
role: ba
example: Vẽ state diagram của 
output: State diagram.docx
---

# Draw a state diagram

If there is an SRS, add it after the chapter Quy tắc nghiệp vụ. Otherwise write `State diagram ….docx`.

## Steps
1. Find the object that has a life cycle. If there are several and the user has not said which, ask with `ask_user`.
2. Look for states in the documents, status columns, constants, and places where the source code changes the status.
3. For each state ask yourself: who or what changes it, under which condition, is there a way back, what if everyone forgets about it.
4. Write the block `states`, a caption and the two tables below.
5. Run `check_document`, fix every remark about diagrams, then report what has to be confirmed.

## States and arrows
- A state lasts for a while and is named by what the object is like: "Chờ duyệt", "Đã hủy". "Duyệt đơn" is an action and belongs on an arrow.
- Use the names of the sources. For names from source code such as CANCELLED, write Vietnamese and keep the original in the table of states.
- If an action leads to two states, each arrow has its condition in square brackets.
- Timeouts and deadlines that the system handles by itself are arrows, too.
- Do not add transitions that no source mentions. If one seems missing, for example a way to cancel, ask or add it to the points to confirm.
- Two independent matters, such as payment and delivery, are two diagrams.

## Tables
- States: Trạng thái, Ý nghĩa, Được làm gì, Nguồn.
- Transitions: Từ, Sự kiện, Điều kiện, Tới, Người thực hiện, Nguồn. One row for each arrow, with exactly the names of the diagram, including actions that do not change the state.

After them come transitions that a source forbids, and the points to confirm.
