# Write a BRD

Result: `BRD.docx`. A BRD says **why** and **what is needed** on the business level. No screens, tables of data or technology: those belong into the SRS.

## Steps
1. Look in the sources for the present problem, who is affected, figures that show it, goals, constraints. If figures or goals are missing, ask the user, at most 4 questions at a time.
2. Write the sections below. Every statement from a source has a citation.
3. Check it yourself: each business requirement belongs to at least one goal; each goal can be measured; no requirement describes how it is done.

## Structure
1. **Tóm tắt**: problem, proposal, main benefits. At most half a page.
2. **Bối cảnh và vấn đề**: situation, consequences, figures. From three figures of the same kind on, add a chart (block `chart`). If the user wants a SWOT analysis, use the block `grid`.
3. **Mục tiêu nghiệp vụ**: table Mã (MT01), Mục tiêu, Chỉ số đo, Hiện tại, Cần đạt, Thời hạn.
4. **Phạm vi**: in scope, out of scope, left for later.
5. **Stakeholder**: table Bên, Vai trò, Mong muốn, Quyền lực, Mức quan tâm; from four parties on, add a stakeholder matrix (block `grid`).
6. **Quy trình**: present and future, one flowchart each, then the differences.
7. **Yêu cầu nghiệp vụ**: table Mã (YC01), Yêu cầu, Mục tiêu liên quan, Ưu tiên (MoSCoW), Nguồn.
8. **Quy tắc nghiệp vụ**: IDs QT01.
9. **Giả định, ràng buộc, phụ thuộc**.
10. **Rủi ro**: table Mã (R-01), Rủi ro, Khả năng xảy ra, Ảnh hưởng, Cách giảm; from four risks on, add a risk matrix (block `grid`).
11. **Chi phí và lợi ích**: only figures from the sources or the user. Never make them up.
12. **Câu hỏi còn mở** and **Phê duyệt** (table for signatures).

The syntax of the pictures is in the skill `diagrams`.
