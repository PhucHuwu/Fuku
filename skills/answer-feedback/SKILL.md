---
name: answer-feedback
title: Tiếp thu, giải trình góp ý
description: Collect the feedback of customers or approvers in a table, say for each point whether it is accepted or why not, then change the document accordingly. Use it when feedback on a document has come back ("tiếp thu, giải trình").
summary: Lập bảng tổng hợp góp ý của khách hàng hoặc người duyệt, nêu tiếp thu hay giải trình từng ý, rồi sửa tài liệu theo những ý được tiếp thu.
role: ba
example: Lập bảng tiếp thu, giải trình góp ý trong file 
output: Tổng hợp góp ý.xlsx, Tổng hợp góp ý.docx
---

# Respond to feedback

Result: `Tổng hợp góp ý ….xlsx` (or `.docx` when the user needs a version to sign), and the document changed according to the accepted points.

## Steps
1. Collect all feedback and leave nothing out:
   - A Word, Excel or PDF file that was sent back: `read_feedback` with that file and the name of the original document. It returns comments, tracked changes, direct edits and filled-in cells, with their author and place.
   - Comments beside the document in Fuku: `read_feedback` with an empty `path`.
   - Answers of the customer: `read_questions`.
   - Minutes and emails in the project: `search`.
2. One row for each point, in the words of the person who made it. If several people say the same, merge the rows and give all names. A comment with two points becomes two rows.
3. For each point, read that place in the document and the sources that matter, then put it into one class:
   - **Tiếp thu**: the point is right and can be applied.
   - **Tiếp thu một phần**: say which part is changed, which is not, and why.
   - **Giải trình**: no change, because the document is right or the point goes against something settled. Give the reason with its source.
   - **Cần làm rõ**: the point cannot be understood, contradicts other feedback, or changes scope, cost, deadline or commitments. Do not decide it yourself. Prepare one short question.
4. Make the table: STT, Người góp ý, Vị trí (section and ID), Nội dung góp ý, Loại, Tiếp thu hoặc giải trình, Đã sửa ở. An Excel file also has a sheet Tổng hợp: number of points by person and by class, and the list of points to clarify.
5. If a point only changes wording or adds something that is already in a source, apply it with `edit_document`. If it changes the business, ask the user first, with all questions in one `ask_user`.
6. Change exactly the places in the table. Then run `check_document`, and `trace_project` if requirements have changed. Fill in the column Đã sửa ở with what was really changed.
7. Conclude in the chat in under 6 lines: how many points, how many of each class, what has to be clarified with whom.

## Wording
- For accepted points, say what was done: "Đã thêm hạn hủy 24 giờ vào UC05". Never "sẽ xem xét" or "ghi nhận".
- For points that are not accepted, give the reason first and the conclusion after it, in one or two sentences. Do not blame or criticise anyone.
- Praise and remarks for information still get a row, with the class Tiếp thu and "Không cần sửa".
