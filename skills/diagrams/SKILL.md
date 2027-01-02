---
name: diagrams
title: Vẽ biểu đồ
description: Declare and draw context diagrams, functional decomposition diagrams, DFDs, sequence diagrams, ERDs, class diagrams, screen flows, deployment diagrams, wireframes, charts, Gantt charts, mind maps, and matrices for risks, priorities, stakeholders and SWOT. It has the syntax of each kind, so read it before writing any of them.
summary: Vẽ context diagram, functional decomposition diagram, DFD, sequence diagram, ERD, class diagram, screen flow, deployment diagram, wireframe, biểu đồ số liệu, Gantt chart, mind map, ma trận rủi ro, ưu tiên, stakeholder và SWOT. Có cách khai báo của từng loại, phải đọc trước khi viết.
role: common
example: Vẽ ERD cho dự án này
---

# Draw diagrams

You only declare a diagram in words. Fuku places everything, routes the lines and draws the picture, also in exported files. If a document on the subject exists, add the diagram to the right chapter of it. Otherwise write a new document.

The keywords of the syntax are Vietnamese and have to be written exactly as shown here, whatever the language of the document is.

## Which kind
| To show | Kind | Block |
|---|---|---|
| What the system exchanges with whom outside | Context diagram | `context` |
| Which functions the system has | Functional decomposition diagram | `functions` |
| Who can do what | Use case diagram | `usecase` |
| Steps, who does them, where they branch | Flowchart | `flowchart` |
| In which order parts of the system call each other | Sequence diagram | `sequence` |
| How an object changes its state | State diagram | `states` |
| Through which processes and stores data flow | Data flow diagram (DFD) | `dataflow` |
| Which data are stored and how they relate | ERD | `entities` |
| Which objects have which attributes, actions, inheritance | Class diagram | `classes` |
| How to get from one screen to another | Screen flow | `screens` |
| What is on a screen, and where | Wireframe | `wireframe` |
| On which machines the software runs and how they connect | Deployment diagram | `deployment` |
| Figures compared, rising and falling, shares | Chart | `chart` |
| Which task is done when, and how far it is | Gantt chart | `gantt` |
| Ideas around one subject | Mind map | `mindmap` |
| Risks, priorities, stakeholders, SWOT | Matrix | `grid` |

If the user asks for a drawing without naming the kind, choose from this table. For `usecase` follow the skill `use-case-diagram`, for `flowchart` `process-description`, for `states` `state-diagram`.

## Rules for all kinds
- In Markdown it is a block ```name of the block, in LaTeX \begin{name of the block} … \end{name of the block}. One idea on each line, few words: names under 5 words, text on arrows under 6.
- No sources inside the block. Right below the block comes a caption in italics, *Hình n. …*, numbered through the whole document. Put sources into the explanation or into the table that goes with it.
- One sentence before the picture says what it shows. After it comes a table or an explanation. A picture never stands alone.
- The same thing has the same name in all pictures and tables: actors, entities, screens, states.
- If there is too much, split it into several pictures by group of functions. Do not squeeze everything into one.
- Draw only what a source says. Mark your own proposals "(Giả định, cần xác nhận)" in the explanation.
- When done, run `check_document` and fix every remark about pictures. Fuku compares figures, dates and levels in pictures with the tables of the same document.

## Context diagram
```context
Hệ thống: Phần mềm thư viện
Bạn đọc -> Hệ thống: Yêu cầu tìm, đặt sách
Hệ thống -> Bạn đọc: Kết quả tìm, email nhắc hạn
Hệ thống -> Dịch vụ email: Nội dung thư
```
Exactly one end of each arrow is "Hệ thống". The text is the **data** that is exchanged, not an action. Include every actor and every other system that is connected to the software. At most 14 of them.

## Functional decomposition diagram
```functions
Phần mềm thư viện
1. Quản lý bạn đọc
1.1 Đăng ký thẻ
1.2 Gia hạn thẻ
2. Mượn trả
2.1 Cho mượn
2.2 Nhận trả
```
The first line is the name of the system, then come numbered functions in at most 3 levels. Every group has two or more functions. Every function of the last level must match a use case.

## Data flow diagram (DFD)
```dataflow
P1: Cho mượn sách
P2: Nhắc hạn
D1: Phiếu mượn
Thủ thư -> P1: Mã thẻ, mã sách
P1 -> D1: Phiếu mượn mới
D1 -> P2: Phiếu sắp hết hạn
P2 -> Bạn đọc: Thư nhắc
```
P is a process, D a data store, and names without an ID are external entities. One end of every flow is a process: people do not read a store directly, and a store does not feed another store. Every process has data going in and out. External entities are the same as in the context diagram, unless only a part is drawn. For more detail, draw another picture of the next level for one process, with the IDs P1.1, P1.2.

## Sequence diagram
```sequence
Actor: Khách
Khách -> Trang web: Chọn phòng, giờ
Trang web -> Máy chủ: Gửi yêu cầu đặt
Máy chủ -> Máy chủ: Kiểm tra trùng lịch
Nếu còn phòng
Máy chủ --> Trang web: Mã đặt phòng
Ngược lại
Máy chủ --> Trang web: Các giờ còn trống
Hết
Trang web --> Khách: Hiện kết quả
```
`->` is a call, `-->` a reply. People are declared in the line "Actor:". Frames: "Nếu … / Ngược lại … / Hết" (alternative), "Tùy chọn … / Hết" (optional), "Lặp … / Hết" (loop). Every frame ends with Hết. One use case for each diagram, at most 6 participants and about 20 messages. The steps match the main flow and the error flows of the use case.

## ERD
```entities
[Bạn đọc]
PK mã_thẻ: varchar(10)
họ_tên: varchar(100)
UK email: varchar(100)
[Phiếu mượn]
PK mã_phiếu: int
FK mã_thẻ: varchar(10)
hạn_trả: date
Bạn đọc 1 - 0..n Phiếu mượn: lập
```
PK is the primary key, FK a foreign key, UK a unique key. The number at each end is 1, 0..1, n, 0..n or 1..n. For an n–n relation, add a table in between. If there is source code, take the names of tables and columns and the types from it. Each entity has a table that describes its fields, with the same field names. At most 12 entities in a picture. Minor fields such as the creation date go only into the table.

## Class diagram
```classes
[Người dùng]
email: chuỗi
đăng nhập(): đúng/sai
[Thủ thư]
ca trực: chuỗi
[Phiếu mượn]
hạn trả: ngày
gia hạn(): ngày
Thủ thư kế thừa Người dùng
Thủ thư 1 - 0..* Phiếu mượn: lập
```
Lines with round brackets are actions. Relations: "A kế thừa B" (inherits), "A chứa 1 - n B" (composition, B goes away with A), "A gộp 1 - n B" (aggregation, B exists by itself), "A dùng B" (uses), or "A 1 - n B: name of the relation". Use business classes. Do not copy every technical class of the source code. Unlike an ERD it shows what an object can do: if a use case changes an object, the object has a matching action.

## Screen flow
```screens
Bắt đầu -> MH01
MH01: Đăng nhập
MH02: Trang chủ
MH03: Tìm sách
MH01 -> MH02: Đăng nhập đúng
MH02 -> MH03: Bấm Tìm sách
```
The text on an arrow is what the user does. Every screen can be reached. Back and home buttons that are on every screen are mentioned in words, not drawn. If roles have different sets of screens, draw one picture for each role.

## Wireframe
```wireframe
Màn hình: Cho mượn sách
Menu: Trang chủ | Mượn trả | Báo cáo
1 Ô nhập: Mã thẻ * = HS000123 || 2 Ô nhập: Mã vạch *
3 Bảng: STT | Tên sách | Hạn trả
4 Ô chọn: Tình trạng = Bình thường || 5 Ô ngày: Hạn trả
6 Nút: Hủy | Cho mượn
```
Each line is "number kind: content". `||` puts things side by side, `=` is the present value, `|` separates columns, buttons and items. Kinds: Menu, Tab, Tiêu đề (heading), Chữ (text), Ô nhập (textbox), Ô dài (text area), Ô chọn (dropdown), Ô ngày (date), Ô tích (checkbox), Ô tròn (radio button), Tìm kiếm (search), Bảng (table), Danh sách (list), Ảnh (image), Nút (buttons, the main one last), Liên kết (link), Thông báo (message). For a phone screen, add the line "Thiết bị: điện thoại". Below the picture comes a table: Số, Thành phần, Kiểu, Bắt buộc, Quy tắc và thông báo lỗi, Khi bấm hoặc nhập; its numbers match the picture. If the project has real screenshots, look at them and insert those instead of a wireframe.

Fuku can turn wireframes and the screen flow into a prototype that customers click through ("Đưa sang công cụ khác" > "Prototype"). For that, screens have the same names in both, and the text on an arrow names the button, link or menu item: "Bấm Quên mật khẩu". An arrow that tells a result, such as "Đăng nhập đúng", belongs to the last button of the screen. If an arrow starts at a table or list, write "Chọn một …".

## Deployment diagram
```deployment
[Máy người dùng]
Trình duyệt Chrome, Edge
[Máy chủ ứng dụng]
API Node.js 20
[Máy chủ dữ liệu]
PostgreSQL 16
Máy người dùng -> Máy chủ ứng dụng: HTTPS 443
Máy chủ ứng dụng -> Máy chủ dữ liệu: TCP 5432
```
[Name] is a machine, a device or an outside service, the lines below are the software that runs on it, and arrows say how they connect. Take it from configuration files, docker files and package files. Never copy passwords, keys or internal addresses into a document.

## Chart
```chart
Kiểu: thanh chồng
Đơn vị: test case
Nhóm: Pass | Fail | Blocked
Mượn trả: 118 | 6 | 2
Bạn đọc: 77 | 3 | 0
Báo cáo: 40 | 0 | 4
```
Each line is "name: number". For several series, declare "Nhóm:" and separate the numbers with `|`; write `-` where there is no number. Decimals have a comma (95,5), thousands have no separator (1250). Choose `Kiểu` by what you want to show:
- Compare items: `cột` (vertical bars) for few items with short names, `thanh` (horizontal bars) for long names or many items. Sort from large to small unless there is a natural order such as months or severity. Without `Kiểu`, Fuku chooses one of the two.
- What each item consists of: `thanh chồng`, `cột chồng` (stacked).
- Change over time: `đường` (line).
- One total divided into parts: `tỷ lệ` (one bar of shares). `tròn` (pie) only if the user wants it.

`Mốc: 95 | Mục tiêu` draws a line to compare with. `Nổi bật: Mượn trả` highlights a row or a series and turns the rest grey. Take each number exactly from a table of the document, and put that table right below the picture. The sentence before the picture says what the figures mean. For fewer than 3 numbers, write a sentence instead. Two quantities with different units are two charts.

## Gantt chart
```gantt
Khảo sát
Phỏng vấn thủ thư: 05/01/2026 - 09/01 | 100% | BA
Viết BRD: 12/01 - 23/01 | 60% | BA
Duyệt BRD: 23/01
Phát triển
Module mượn trả: 26/01 - 06/03 | Developer
Ngày báo cáo: 19/01/2026
```
A line without a date is the name of a phase, and a task with a single date is a milestone. After `|` come the part that is done and who does it; both are optional. "Ngày báo cáo" draws a vertical line, and unfinished tasks that are past their date are shown as late. If real dates are not known, count: "Khảo sát: tuần 1 - tuần 3" (ngày, tuần, tháng, quý, sprint), one way for the whole picture. Never make up dates. At most 30 tasks. Names and dates are exactly those of the plan table that goes with it.

## Mind map
```mindmap
Phạm vi kiểm thử
- Chức năng
  - Mượn trả
  - Bạn đọc
- Bảo mật
  - Phân quyền
  - Khóa sau 5 lần sai
```
The first line is the subject in the middle, and each level is indented by two spaces. At most 8 main branches and 4 levels, a few words each. Good for the scope of testing, ideas from a meeting, causes of a problem. For the functions of a system use `functions`.

## Matrix
```grid
Kiểu: rủi ro
R-01 Thủ thư chưa quen máy: Cao | Trung bình
R-02 Mất điện giờ cao điểm: Thấp | Cao
```
| Kiểu | Vertical axis, written first | Horizontal axis, written second | Levels |
|---|---|---|---|
| `rủi ro` (risks) | Khả năng xảy ra | Ảnh hưởng | Thấp, Trung bình, Cao |
| `ưu tiên` (priorities) | Giá trị | Công sức | Thấp, Cao |
| `stakeholder` | Quyền lực | Mức quan tâm | Thấp, Cao |

If the project has its own scale, declare the axes from low to high with 2 to 5 levels: "Dọc: Khả năng = 1. Hiếm | 2. Có thể | 3. Thường xuyên" and "Ngang: …". "Ô Cao | Thấp: Làm ngay" gives a cell a name. The levels of each item are exactly those of the risk or stakeholder table that goes with it.
```grid
Kiểu: SWOT
Điểm mạnh
- Thủ thư nắm rõ quy trình
Điểm yếu
- Ghi sổ tay, dễ sai
Cơ hội
- Có kinh phí chuyển đổi số
Thách thức
- Thiếu người trong ba tháng hè
```
