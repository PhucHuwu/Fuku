# Giai đoạn 0 – Kết quả

Cập nhật: 23/12/2026

**Chưa thể kết luận đạt.** Phần làm được bằng máy đã xong. Còn hai việc cần người dùng: đăng nhập tài khoản thật trên Windows, và thử tài liệu thật.

| Điều kiện | Tình trạng |
|---|---|
| Hai engine chạy trên Windows | Claude Code, Codex và OpenCode đều chạy trên Windows của GitHub Actions, với model giả lập. **Chưa thử với tài khoản thật** |
| 4/5 file mỗi loại vượt tự kiểm | 4/4 file **tự tạo** đạt với model thật, không cần sửa tay. **Chưa thử file thật nào** |
| 1–2 BA dùng thử OpenWork | Chưa làm |

## Engine

Mỗi lần đẩy code, CI chạy ba engine thật trên Windows và Ubuntu để kiểm tra:

- Agent không chạy được lệnh và không ghi được file. Cấu hình cá nhân của người dùng (hook, plugin, máy chủ công cụ) không được nạp.
- Thư mục có dấu tiếng Việt và khoảng trắng vẫn chạy.
- Sai khoá, hết lượt, mất mạng, chưa đăng nhập đều có thông báo tiếng Việt riêng.
- Đóng phiên thì tiến trình của engine dừng theo.

Khi chưa đăng nhập, OpenCode tự đề nghị model miễn phí của bên thứ ba. Fuku đã tắt đường này.

## Template

Tự kiểm gồm: lấy nội dung của file mẫu, điền lại vào template, so với bản gốc, rồi tìm dữ liệu dự án cũ còn sót.

| Phép thử | Kết quả |
|---|---|
| 2 file Word và 2 file Excel tự tạo | Điền lại giống bản gốc |
| Khoảng 1.000 file Excel từ bộ kiểm thử của hai thư viện mã nguồn mở | Không file nào làm chương trình dừng đột ngột. File tạo ra hợp lệ theo chuẩn định dạng |
| 24.000 bộ nhãn Excel bị làm sai ngẫu nhiên | Tìm ra 1 lỗi dừng đột ngột và 3 lỗi khác, đã sửa. Bộ nhãn nào đạt thì file điền lại đúng |
| File Excel 1.600 test case | Kiểm tra dưới 1 giây |

Kết quả được mở bằng LibreOffice và các thư viện đọc file, **chưa mở bằng Microsoft Word hay Excel.**

## Model thật gán nhãn

Chạy Claude Code với model mặc định của tài khoản dùng trong lúc phát triển. Mỗi file chạy từ 1 đến 3 lần.

| File | Số lần lưu nhãn tới khi đạt | Thời gian |
|---|---|---|
| SRS đơn giản | 1 | Không đo |
| SRS theo use case | 2 | 77–100 giây |
| Test case một trang tính | 3 | 69 giây |
| Test case mỗi chức năng một trang tính | 1 | 28–31 giây |

Vùng lặp do model chọn trùng với bản gán tay ở cả ba file được đem so. Hai lỗi model hay mắc đã được chuyển cho code phát hiện: giữ lại sơ đồ của dự án cũ, và tạo trường riêng cho tên viết hoa.

File tự tạo gọn gàng hơn tài liệu thật, nên kết quả này chỉ cho thấy cách làm chạy được, không phải tỷ lệ thành công thực tế.

## Cách thử trên máy Windows

1. Cài Claude Code và đăng nhập.
2. Trên GitHub, mở tab Actions, chọn lần chạy mới nhất của nhánh `main`, tải `fuku-windows` rồi giải nén.
3. Mở PowerShell tại thư mục đó và chạy lần lượt:

```powershell
.\fuku.exe test
```

```powershell
.\fuku.exe template "C:\đường dẫn\file mẫu.docx"
```

Kết quả nằm trong thư mục `output`: `template` là template, `refilled` là bản điền lại để so với `sample`, `report.md` liệt kê cảnh báo và chữ được giữ nguyên.

Nội dung file mẫu được gửi tới dịch vụ AI của tài khoản đang dùng. Hãy ẩn thông tin nhạy cảm trước, và đừng đưa file mẫu hay kết quả lên repo.
