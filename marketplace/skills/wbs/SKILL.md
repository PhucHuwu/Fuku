# Project plan and WBS

Result: `WBS.xlsx` with the sheets below. If the user needs something to present, add `Kế hoạch dự án.docx`.

## Steps
1. Find the scope in the requirements. Ask for the start date, the number of people in each role and the deadline if no source has them.
2. Divide by **deliverables**, not by departments. A work package takes half a day to 5 person-days, has one person responsible and a way to know that it is done.
3. Cover 100%: the parts add up to the whole. Do not forget analysis, design, data, testing, UAT, training, deployment, warranty, project management.
4. Estimate with three points: optimistic, most likely, pessimistic. Mark estimates that you made "Ước lượng, cần nhóm xác nhận".
5. Find the critical path from the dependencies and say which tasks are on it.

## Sheets
- **WBS**: Mã (1.2.3), Gói việc, Sản phẩm bàn giao, Tiêu chí xong, Người phụ trách, Phụ thuộc, Lạc quan, Thường gặp, Bi quan, Ước lượng (formula = (LQ + 4 × TG + BQ) / 6), Yêu cầu liên quan.
- **Tiến độ**: Gantt chart (block `gantt`, syntax in the skill `diagrams`) by phase and work packages of level 2, and below it the table Việc, Bắt đầu, Kết thúc, Người phụ trách. If the start date is not settled, count in weeks.
- **Mốc**: Mốc, Ngày, Điều kiện đạt.
- **Nhân sự**: Vai trò, Số người, Tổng ngày công, Tải.
- **RACI**: tasks in rows, roles in columns.
- **Giả định và rủi ro**.
