# Kế hoạch và WBS

Kết quả: `WBS.xlsx` gồm các sheet dưới đây. Người dùng cần bản để trình bày thì thêm `Kế hoạch dự án.docx`.

## Cách làm
1. Tìm phạm vi trong tài liệu yêu cầu. Hỏi ngày bắt đầu, số người theo vai trò và hạn chót nếu nguồn không có.
2. Chia theo **sản phẩm bàn giao**, không chia theo phòng ban. Mỗi gói việc từ nửa ngày đến 5 ngày công, có một người chịu trách nhiệm và cách biết là xong.
3. Đủ 100%: tổng việc con bằng việc cha. Đừng quên phân tích, thiết kế, dữ liệu, test, UAT, đào tạo, triển khai, bảo hành, quản lý dự án.
4. Ước lượng ba điểm: lạc quan, thường gặp, bi quan. Số do AI ước lượng thì ghi rõ là "Ước lượng, cần nhóm xác nhận".
5. Tìm đường găng từ phụ thuộc và nói rõ nó gồm những việc nào.

## Các sheet
- **WBS**: Mã (1.2.3), Gói việc, Sản phẩm bàn giao, Tiêu chí xong, Người phụ trách, Phụ thuộc, Lạc quan, Thường gặp, Bi quan, Ước lượng (công thức = (LQ + 4 × TG + BQ) / 6), Yêu cầu liên quan.
- **Tiến độ**: Gantt chart (khối `gantt`, cách khai báo nằm trong skill `diagrams`) theo giai đoạn và gói việc cấp 2, bên dưới là bảng Việc, Bắt đầu, Kết thúc, Người phụ trách. Chưa chốt ngày bắt đầu thì đếm theo tuần.
- **Mốc**: Mốc, Ngày, Điều kiện đạt.
- **Nhân sự**: Vai trò, Số người, Tổng ngày công, Tải.
- **RACI**: việc theo hàng, vai trò theo cột.
- **Giả định và rủi ro**.
