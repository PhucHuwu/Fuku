---
name: diagrams
title: Vẽ biểu đồ
description: Vẽ context diagram, functional decomposition diagram, DFD, sequence diagram, ERD, class diagram, screen flow, deployment diagram, wireframe, biểu đồ số liệu, Gantt chart, mind map, ma trận rủi ro, ưu tiên, stakeholder và SWOT. Có cách khai báo của từng loại, phải đọc trước khi viết.
role: common
example: Vẽ ERD cho dự án này
---

# Vẽ biểu đồ

Bạn chỉ khai báo bằng chữ, Fuku tự xếp chỗ, đi dây và vẽ thành hình, cả trong file xuất ra. Đã có tài liệu hợp chủ đề thì thêm vào đúng chương của nó, chưa có thì viết tài liệu mới.

## Chọn loại nào
| Muốn cho thấy | Loại | Khối |
|---|---|---|
| Hệ thống trao đổi gì với ai bên ngoài | Context diagram | `context` |
| Hệ thống có những chức năng nào | Functional decomposition diagram | `functions` |
| Ai làm được việc gì | Use case diagram | `usecase` |
| Các bước, ai làm, rẽ nhánh thế nào | Flowchart | `flowchart` |
| Các phần của hệ thống gọi nhau theo thứ tự nào | Sequence diagram | `sequence` |
| Một đối tượng đổi trạng thái ra sao | State diagram | `states` |
| Dữ liệu đi qua những xử lý và kho nào | Data flow diagram (DFD) | `dataflow` |
| Lưu dữ liệu gì, liên hệ với nhau thế nào | ERD | `entities` |
| Đối tượng nào có thuộc tính, hành động, kế thừa | Class diagram | `classes` |
| Đi từ màn hình này sang màn hình kia bằng gì | Screen flow | `screens` |
| Trên một màn hình có gì, ở đâu | Wireframe | `wireframe` |
| Phần mềm chạy trên máy nào, nối bằng gì | Deployment diagram | `deployment` |
| Số liệu so với nhau, tăng giảm, chia phần | Biểu đồ số liệu | `chart` |
| Việc nào làm khi nào, tới đâu rồi | Gantt chart | `gantt` |
| Các ý xoay quanh một chủ đề | Mind map | `mindmap` |
| Rủi ro, mức ưu tiên, stakeholder, SWOT | Ma trận | `grid` |

Người dùng nhờ vẽ mà chưa nói loại thì chọn theo bảng này. `usecase` làm theo skill `use-case-diagram`, `flowchart` theo `process-description`, `states` theo `state-diagram`.

## Quy tắc chung
- Trong Markdown là khối ```tên khối, trong LaTeX là \begin{tên khối} … \end{tên khối}. Mỗi dòng một ý, chữ ngắn: tên dưới 5 chữ, chữ trên mũi tên dưới 6 chữ.
- Không ghi nguồn trong khối. Ngay dưới khối là chú thích in nghiêng *Hình n. …*, đánh số liên tục cả tài liệu; nguồn ghi ở đoạn giải thích hoặc ở bảng đi kèm.
- Trước hình có một câu nói hình cho thấy điều gì. Sau hình là bảng hoặc đoạn giải thích, không để hình đứng một mình.
- Cùng một thứ thì cùng một tên ở mọi hình, mọi bảng: actor, thực thể, màn hình, trạng thái.
- Quá đông thì tách thành nhiều hình theo nhóm chức năng, đừng dồn cho đủ một hình.
- Chỉ vẽ cái nguồn có nói. Điều tự đề xuất thì ghi "(Giả định, cần xác nhận)" ở phần giải thích.
- Viết xong chạy `check_document` và sửa hết các điểm về hình. Fuku so số liệu, ngày và mức trong hình với bảng của cùng tài liệu.

## Context diagram
```context
Hệ thống: Phần mềm thư viện
Bạn đọc -> Hệ thống: Yêu cầu tìm, đặt sách
Hệ thống -> Bạn đọc: Kết quả tìm, email nhắc hạn
Hệ thống -> Dịch vụ email: Nội dung thư
```
Mỗi mũi tên có đúng một đầu là "Hệ thống". Chữ là **dữ liệu** được trao đổi, không phải thao tác. Đủ mọi actor và mọi hệ thống khác có nối với phần mềm. Tối đa 14 đối tượng.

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
Dòng đầu là tên hệ thống, sau đó là chức năng có số, tối đa 3 cấp. Nhóm nào cũng có từ hai chức năng con. Mỗi chức năng cấp cuối phải tìm được use case tương ứng.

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
P là xử lý, D là kho dữ liệu, ai không có mã là đối tượng bên ngoài. Luồng nào cũng có một đầu là xử lý: người dùng không đọc thẳng kho, kho không tự chuyển sang kho. Xử lý nào cũng có dữ liệu vào và ra. Đối tượng bên ngoài giống hệt context diagram, trừ khi chỉ vẽ một phần. Cần chi tiết hơn thì vẽ thêm hình mức sau cho một xử lý, đánh số P1.1, P1.2.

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
`->` là gọi, `-->` là trả lời. Người khai ở dòng "Actor:". Khung: "Nếu … / Ngược lại … / Hết", "Tùy chọn … / Hết", "Lặp … / Hết"; khung nào cũng phải có Hết. Mỗi sơ đồ một use case, tối đa 6 đối tượng và khoảng 20 thông điệp. Các bước khớp với luồng chính và luồng lỗi của use case.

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
PK là khóa chính, FK khóa ngoại, UK không trùng. Số lượng hai đầu là 1, 0..1, n, 0..n hoặc 1..n. Quan hệ n–n thì thêm bảng trung gian. Có mã nguồn thì lấy tên bảng, tên cột, kiểu từ đó. Mỗi thực thể có một bảng mô tả trường, cùng tên trường. Tối đa 12 thực thể một hình, trường phụ như ngày tạo thì chỉ để trong bảng.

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
Dòng có ngoặc tròn là hành động. Quan hệ: "A kế thừa B", "A chứa 1 - n B" (B mất theo A), "A gộp 1 - n B" (B tồn tại riêng), "A dùng B", hoặc "A 1 - n B: tên quan hệ". Dùng lớp nghiệp vụ, không chép mọi lớp kỹ thuật trong mã nguồn. Khác ERD ở chỗ cho thấy đối tượng làm được gì: use case nào làm đổi đối tượng thì có hành động tương ứng.

## Screen flow
```screens
Bắt đầu -> MH01
MH01: Đăng nhập
MH02: Trang chủ
MH03: Tìm sách
MH01 -> MH02: Đăng nhập đúng
MH02 -> MH03: Bấm Tìm sách
```
Chữ trên mũi tên là việc người dùng làm. Màn hình nào cũng tới được. Nút quay lại, trang chủ ở mọi màn hình thì nói bằng lời, đừng vẽ. Vai trò có bộ màn hình khác nhau thì mỗi vai trò một hình.

## Wireframe
```wireframe
Màn hình: Cho mượn sách
Menu: Trang chủ | Mượn trả | Báo cáo
1 Ô nhập: Mã thẻ * = HS000123 || 2 Ô nhập: Mã vạch *
3 Bảng: STT | Tên sách | Hạn trả
4 Ô chọn: Tình trạng = Bình thường || 5 Ô ngày: Hạn trả
6 Nút: Hủy | Cho mượn
```
Mỗi dòng là "số loại: nội dung", `||` đặt cạnh nhau, `=` là giá trị đang có, `|` ngăn các cột, nút, mục. Loại: Menu, Tab, Tiêu đề, Chữ, Ô nhập, Ô dài, Ô chọn, Ô ngày, Ô tích, Ô tròn, Tìm kiếm, Bảng, Danh sách, Ảnh, Nút (nút chính để cuối), Liên kết, Thông báo. Màn hình điện thoại thì thêm dòng "Thiết bị: điện thoại". Dưới hình là bảng: Số, Thành phần, Kiểu, Bắt buộc, Quy tắc và thông báo lỗi, Khi bấm hoặc nhập; số khớp với hình. Dự án có ảnh chụp màn hình thật thì xem ảnh rồi chèn ảnh đó thay cho khung.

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
[Tên] là một máy, thiết bị hoặc dịch vụ ngoài, các dòng dưới là phần mềm chạy trên đó, mũi tên ghi cách nối. Lấy từ file cấu hình, docker, package. Tuyệt đối không chép mật khẩu, khóa hay địa chỉ nội bộ vào tài liệu.

## Biểu đồ số liệu
```chart
Kiểu: thanh chồng
Đơn vị: test case
Nhóm: Pass | Fail | Blocked
Mượn trả: 118 | 6 | 2
Bạn đọc: 77 | 3 | 0
Báo cáo: 40 | 0 | 4
```
Mỗi dòng "Tên: số", có nhiều dãy số thì khai "Nhóm:" và ghi các số cách nhau bằng `|`, chỗ không có số ghi `-`. Số lẻ dùng dấu phẩy (95,5), số hàng nghìn viết liền (1250). Chọn kiểu theo điều muốn cho thấy:
- So các mục với nhau: `cột` khi ít mục và tên ngắn, `thanh` khi tên dài hoặc nhiều mục. Xếp từ lớn đến nhỏ, trừ khi có thứ tự tự nhiên như tháng, mức độ. Không ghi Kiểu thì Fuku tự chọn một trong hai.
- Mỗi mục gồm những phần nào: `thanh chồng`, `cột chồng`.
- Thay đổi theo thời gian: `đường`.
- Một tổng chia thành các phần: `tỷ lệ`. `tròn` chỉ khi người dùng muốn.

`Mốc: 95 | Mục tiêu` kẻ một đường để so. `Nổi bật: Mượn trả` làm nổi một dòng hoặc một nhóm, phần còn lại thành màu xám. Số liệu lấy đúng từng số từ bảng của tài liệu, đặt bảng ngay dưới hình. Câu trước hình nói kết luận đọc được từ số liệu. Dưới 3 con số thì viết thành câu. Hai đại lượng khác đơn vị thì vẽ hai biểu đồ.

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
Dòng không có ngày là tên giai đoạn, việc chỉ có một ngày là mốc. Sau `|` là phần đã xong và người làm, không bắt buộc. "Ngày báo cáo" kẻ một đường đứng, việc quá hạn mà chưa xong được tô là trễ. Chưa biết ngày thật thì đếm: "Khảo sát: tuần 1 - tuần 3" (ngày, tuần, tháng, quý, sprint), cả hình chỉ dùng một cách; đừng tự nghĩ ra ngày. Tối đa 30 việc. Tên việc và ngày giống hệt bảng kế hoạch đi kèm.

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
Dòng đầu là chủ đề ở giữa, ý con lùi vào hai dấu cách. Tối đa 8 nhánh chính, 4 cấp, mỗi ý vài chữ. Hợp với phạm vi kiểm thử, ý kiến trong buổi họp, nguyên nhân của một vấn đề. Phân rã chức năng của hệ thống thì dùng `functions`.

## Ma trận
```grid
Kiểu: rủi ro
R-01 Thủ thư chưa quen máy: Cao | Trung bình
R-02 Mất điện giờ cao điểm: Thấp | Cao
```
| Kiểu | Trục dọc, ghi trước | Trục ngang, ghi sau | Mức |
|---|---|---|---|
| `rủi ro` | Khả năng xảy ra | Ảnh hưởng | Thấp, Trung bình, Cao |
| `ưu tiên` | Giá trị | Công sức | Thấp, Cao |
| `stakeholder` | Quyền lực | Mức quan tâm | Thấp, Cao |

Dự án có thang riêng thì khai trục từ thấp đến cao, 2 đến 5 mức: "Dọc: Khả năng = 1. Hiếm | 2. Có thể | 3. Thường xuyên" và "Ngang: …". "Ô Cao | Thấp: Làm ngay" đặt tên cho một ô. Mức của từng mục giống hệt bảng rủi ro hoặc bảng stakeholder đi kèm.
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
