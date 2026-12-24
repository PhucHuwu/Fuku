# Biên bản họp khởi động dự án Đặt lịch khám trực tuyến

| Mục | Nội dung |
|---|---|
| Thời gian | 14:00–15:30, thứ Năm 05/03/2026 |
| Địa điểm | Phòng họp tầng 2, phòng khám An Tâm |
| Chủ trì | Chị Lan, quản lý phòng khám |
| Tham dự | Bác sĩ Minh, chị Hoa (lễ tân), anh Tuấn (đội phát triển), chị Mai (BA) |

*Phòng khám, người và số liệu trong dự án mẫu này đều là hư cấu.*

## Bối cảnh

Phòng khám có 3 chuyên khoa, 8 bác sĩ, khoảng 120 lượt khám mỗi ngày. Bệnh nhân đang đặt lịch qua điện thoại. Từ 8:00 đến 9:00 lễ tân nghe không kịp, cứ 5 cuộc gọi thì nhỡ 1.

Lịch khám ghi trong một file Excel dùng chung. Tháng trước có 6 lần hai bệnh nhân bị xếp trùng một ca.

## Nội dung đã thống nhất

1. Bệnh nhân đặt lịch trên trang web bằng số điện thoại, không cần tạo tài khoản. Hệ thống gửi mã OTP qua SMS để xác nhận.
2. Mỗi ca khám dài 20 phút. Giờ khám 8:00–11:30 và 13:30–17:00, từ thứ Hai đến thứ Bảy.
3. Mỗi ca của một bác sĩ chỉ nhận một bệnh nhân.
4. Bệnh nhân tự hủy hoặc đổi lịch trước giờ khám ít nhất 24 giờ. Sau thời điểm đó phải gọi lễ tân.
5. Hệ thống nhắc lịch qua SMS trước giờ khám 1 ngày.
6. Lễ tân xem được lịch của mọi bác sĩ, đặt hộ và hủy hộ bệnh nhân gọi điện. Bác sĩ chỉ xem được lịch của mình.
7. Quản lý xem báo cáo từng tháng: số lượt đặt, số lượt hủy, số lượt không đến.

## Chưa chốt

- Có thu tiền đặt cọc khi đặt lịch không? Chị Lan hỏi lại ban giám đốc.
- Bệnh nhân đặt mà không đến nhiều lần thì xử lý thế nào?
- Có làm bản tiếng Anh cho người nước ngoài không?

## Việc cần làm

| Việc | Người làm | Hạn |
|---|---|---|
| Gửi danh sách bác sĩ và chuyên khoa | Chị Lan | 10/03/2026 |
| Viết SRS | Chị Mai | 20/03/2026 |
| Làm bản chạy thử trang đặt lịch | Anh Tuấn | 27/03/2026 |
