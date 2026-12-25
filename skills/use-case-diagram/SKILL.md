---
name: use-case-diagram
title: Vẽ use case diagram
description: Tìm actor, use case và quan hệ giữa chúng rồi vẽ use case diagram, thành tài liệu riêng hoặc thêm vào SRS có sẵn.
role: ba
example: Vẽ use case diagram cho dự án này
output: Use case diagram.docx
---

# Vẽ use case diagram

Đã có SRS thì thêm sơ đồ vào đầu chương Yêu cầu chức năng của nó và giữ nguyên mã, tên use case. Chưa có thì viết `Use case diagram.docx`.

## Trình tự
1. Đọc tài liệu và mã nguồn liên quan: ai đăng nhập được, menu và quyền, việc chạy theo lịch, dịch vụ bên ngoài.
2. Lập danh sách actor và use case. Vai trò hoặc phạm vi chưa rõ thì hỏi người dùng trước khi vẽ.
3. Viết khối `usecase`, chú thích và các bảng bên dưới.
4. Chạy `check_document`, sửa hết các điểm về sơ đồ, rồi báo điều cần xác nhận.

## Actor
- Là vai trò, không phải tên người hay phòng ban: "Thủ thư", không phải "Chị Lan".
- Ở ngoài hệ thống. "Hệ thống" và "Cơ sở dữ liệu" của chính phần mềm không phải actor.
- Việc chạy theo giờ có actor "Bộ hẹn giờ". Cổng thanh toán, email, phần mềm khác là actor đứng sau mũi tên.
- Vai trò làm được mọi việc của vai trò khác thì dùng `kế thừa`, không nối lại từng use case.

## Use case
- Là một mục tiêu trọn vẹn của actor, đặt tên bằng động từ và đối tượng: "Gia hạn sách". Bấm nút, mở trang, kiểm tra ô nhập là bước bên trong, không phải use case.
- Thêm, sửa, xóa, xem cùng một danh mục thì gộp thành "Quản lý …", trừ khi khác người làm hoặc khác quy tắc.
- `include`: phần **luôn** xảy ra và được từ hai use case trở lên dùng chung. Chỉ một use case dùng thì để trong luồng của nó.
- `extend`: phần **chỉ đôi khi** xảy ra. Mũi tên đi từ phần mở rộng tới use case gốc.
- Đăng nhập là tiền điều kiện. Không nối `include` từ mọi use case tới đăng nhập.
- Ít quan hệ thì dễ đọc hơn. Phân vân giữa có và không thì bỏ.

## Bảng kèm theo
Với tài liệu riêng, dưới sơ đồ có hai bảng, mỗi dòng ghi nguồn:
- Actor: Tên, Vai trò, Loại (người dùng, hệ thống ngoài).
- Use case: Mã, Tên, Actor, Mô tả một câu.

Sau đó là các điểm cần xác nhận, nếu có.
