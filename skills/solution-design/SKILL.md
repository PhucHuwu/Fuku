---
name: solution-design
title: Viết tài liệu giải pháp
description: Viết tài liệu giải pháp cho một yêu cầu hoặc thay đổi: luồng nghiệp vụ, thay đổi cơ sở dữ liệu, từng API hoặc hàm với dữ liệu vào, dữ liệu ra và các bước xử lý.
role: ba
example: Viết tài liệu giải pháp cho 
output: Tài liệu giải pháp.docx
---

# Viết tài liệu giải pháp

Kết quả: `Tài liệu giải pháp.docx`. Developer đọc xong là code được, tester đọc xong là biết phải kiểm tra gì, không ai phải hỏi lại.

## Trình tự
1. Đọc yêu cầu, rồi tìm mã nguồn liên quan: route, controller, service, câu SQL, việc chạy theo lịch, file cấu hình. Tên API, bảng, cột, hằng số lấy đúng từ nguồn. Thứ chưa có mà giải pháp cần thì đề xuất tên và ghi "(đề xuất)".
2. Trước khi viết, lập danh sách: module bị đụng tới; API và hàm **thêm mới**, **sửa**, **bỏ**; bảng và cột thay đổi; hệ thống khác được gọi tới.
3. Có nhiều cách làm khác hẳn nhau, hoặc yêu cầu thiếu điều làm đổi cả giải pháp: hỏi bằng `ask_user`, kèm cách bạn đề xuất.
4. Nhiều API thì `show_plan` theo module, viết mỗi module một lần `add_to_document`.
5. Chạy `check_document` và sửa hết lỗi trước khi báo xong.

Người dùng có mẫu riêng thì theo mẫu đó: đúng tên mục, đúng thứ tự, đúng cột. Thay đổi nhỏ thì bỏ các mục không có gì để nói.

## Cấu trúc
Đầu tài liệu: tên giải pháp, bảng thông tin (dự án, mã yêu cầu, phiên bản, ngày, người viết, người duyệt), bảng Lịch sử thay đổi, rồi [TOC].

1. **Căn cứ**: yêu cầu nào, ai đưa ra, tài liệu liên quan. Mục tiêu trong vài dòng, và điều giải pháp này **không** làm.
2. **Nội dung thay đổi**
   - Bảng Hiện tại, Sau thay đổi, Lý do. Mỗi dòng một thay đổi mà người dùng hoặc hệ thống khác nhận thấy được.
   - Luồng nghiệp vụ sau thay đổi: flowchart (`flowchart`), hoặc sequence diagram (`sequence`) khi có từ hai hệ thống trở lên. Xem skill `diagrams`.
   - Thay đổi cơ sở dữ liệu: mỗi bảng một mục, ghi Thêm, Sửa hay Bỏ cho từng cột: Tên cột, Kiểu, Null, Mặc định, Ý nghĩa, Thay đổi. Cần index, dữ liệu khởi tạo, chuyển dữ liệu cũ thì viết ở đây.
3. **Mỗi module một chương**, trong đó mỗi nhóm chức năng một mục, mỗi API hoặc hàm một mục con theo phần bên dưới.
4. **Ảnh hưởng và triển khai**: chức năng, báo cáo, hệ thống khác bị ảnh hưởng; cấu hình mới; thứ tự triển khai; cách quay lại bản cũ; điều cần theo dõi sau khi lên.
5. **Điểm cần xác nhận**: STT, Nội dung, Đề xuất, Ảnh hưởng tới, Người trả lời.

## Mỗi API hoặc hàm
Tên mục là việc nó làm, ví dụ "API hủy lịch khám", kèm "(thêm mới)" hoặc "(sửa)".

**Thông tin chung**: mô tả một câu, phương thức và đường dẫn, header, quyền được gọi, nơi gọi nó. Hàm không phải API thì ghi tên hàm và module.

**Dữ liệu vào** và **Dữ liệu ra**, mỗi thứ một bảng. Tên bảng nằm ở ô đầu của dòng đầu, các ô khác để trống, dòng ngay dưới là tên cột in đậm:

| Dữ liệu vào | | | | | |
|---|---|---|---|---|---|
| **STT** | **Tên trường** | **Kiểu** | **Độ dài** | **Bắt buộc** | **Mô tả** |
| 1 | appointmentId | String | 36 | Có | Mã lịch khám cần hủy |
| 2 | reason | String | 500 | Không | Lý do hủy |

Trường nằm trong một đối tượng thì đánh số theo cha: 3, 3.1, 3.2. Trường có tập giá trị cố định thì ghi đủ các giá trị và ý nghĩa.

**Các bước xử lý** cũng là một bảng. Viết riêng dòng tên cột, cách một dòng trống, rồi tới danh sách đánh số: Fuku cho mỗi bước thành một dòng của bảng, nên trong một bước dùng được nhiều đoạn, gạch đầu dòng, bước con và khối code.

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

## Quy tắc
- Mỗi bước là một việc: lấy gì, ở đâu, điều kiện gì, sai thì trả gì, xong thì đi bước nào. Nhánh nào cũng phải có điểm dừng.
- Nói đủ các trường hợp hỏng: dữ liệu sai, không tìm thấy, gọi hệ thống khác bị lỗi hoặc quá thời gian, gọi lại hai lần, hai người cùng sửa.
- Bước dựa vào mã nguồn có sẵn thì dẫn nguồn. Phần hiện tại giữ nguyên thì nói là giữ nguyên, không chép lại cả đoạn mã.
- Câu SQL và ví dụ JSON, XML dùng tham số hoặc dữ liệu giả.
- Không đưa mật khẩu, token, khóa hay địa chỉ máy chủ thật vào tài liệu. Ghi tên mục cấu hình chứa nó.
