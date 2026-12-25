---
name: test-report
title: Viết test report
description: Tổng hợp kết quả chạy test và danh sách lỗi thành báo cáo có kết luận.
role: tester
example: Viết test report từ 
output: Test report.docx
---

# Test report

Kết quả: `Test report.docx`.

- Tóm tắt nửa trang cho quản lý: kết luận, con số chính, rủi ro còn lại, đề xuất.
- Phạm vi và môi trường đã test.
- Kết quả: bảng theo chức năng gồm Tổng, Pass, Fail, Blocked, Not run, Tỷ lệ pass. Từ ba chức năng trở lên thì thêm biểu đồ `thanh chồng` theo chức năng ngay trên bảng.
- Lỗi: theo mức độ và trạng thái; danh sách lỗi nghiêm trọng còn mở. Có số liệu nhiều ngày hoặc nhiều vòng test thì thêm biểu đồ `đường` cho số lỗi mở và lỗi đã đóng.
- Phần chưa test và lý do.
- So với tiêu chí kết thúc trong kế hoạch, nếu có.

Cách khai báo biểu đồ (khối `chart`) nằm trong skill `diagrams`. Số trong hình lấy đúng từ bảng, và chỉ vẽ khi hình cho thấy điều mà bảng khó thấy.

Đếm từ dữ liệu thật và đọc hết mọi dòng của file kết quả. Tổng của các cột phải khớp nhau; không khớp thì nói cho người dùng. Không làm nhẹ kết quả xấu.
