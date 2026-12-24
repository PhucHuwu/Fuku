# Phát hành và chữ ký số

## Phát hành một bản mới

1. Viết lại `apps/desktop/src-tauri/news.md`: bản này có gì mới, cho người dùng đọc. Giữ nguyên dòng đầu và không thêm tiêu đề khác. App hiện phần này ở **Có gì mới**, và bản phát hành mở đầu bằng nó.
2. Tăng số phiên bản: `npm --prefix apps/desktop version 0.2.0 --no-git-tag-version`, rồi commit và đẩy lên `main`.
3. Trên GitHub, mở **Actions**, chọn **Release**, bấm **Run workflow**.
4. Sau khoảng 25–30 phút, mở **Releases**. Bản nháp đã có bộ cài, mã SHA-256 và hướng dẫn cài.
5. Đọc lại rồi bấm **Publish release**. Trước lúc đó, người ngoài chưa thấy gì.

Trong vòng một ngày sau khi phát hành, app của người dùng hiện "Có Fuku 0.2.0" ở thanh bên, bấm vào thì đọc được có gì mới và tới trang tải. App chỉ thấy bản đã phát hành, không thấy bản nháp hay bản đánh dấu **pre-release**.

## Chữ ký số làm được gì

| | Chưa ký | Ký qua SignPath Foundation | Microsoft Store (gói MSIX) |
|---|---|---|---|
| Chi phí | 0 | 0 nếu được duyệt | 0 |
| Windows hiện tên nhà phát hành | Không | Có, tên là SignPath Foundation | Có |
| Cảnh báo SmartScreen | Có, mỗi bản tính lại từ đầu | Vẫn có lúc đầu, giảm dần khi nhiều người tải | Không |

Microsoft nói rõ: từ 2024, không loại chứng thư nào, kể cả EV, làm mất cảnh báo ngay. Uy tín tích lũy theo lượt tải, và chỉ được cộng dồn qua các bản nếu ký cùng một danh tính. Chỉ app cài từ Microsoft Store là không bao giờ bị hỏi. Nguồn: [SmartScreen reputation](https://learn.microsoft.com/windows/apps/package-and-deploy/smartscreen-reputation), [Code signing options](https://learn.microsoft.com/windows/apps/package-and-deploy/code-signing-options).

macOS không có đường miễn phí tương tự: cần tài khoản Apple Developer trả phí hằng năm. Xem lại khi làm bản macOS.

## Đăng ký SignPath Foundation

Phần này phải do chủ dự án làm, vì đơn cần danh tính, email và việc chấp nhận điều khoản.

**Trước khi nộp**

- [x] Giấy phép mã nguồn mở, không có thành phần độc quyền
- [x] Trang chính có chính sách ký số và quyền riêng tư, bộ cài hiện thông tin quyền riêng tư
- [x] Bộ cài được dựng tự động từ mã nguồn công khai, có gỡ cài đặt
- [ ] Bật xác thực hai lớp cho tài khoản GitHub
- [x] Có ít nhất một bản đã phát hành ở **Releases**
- [ ] Đọc điều khoản hiện hành tại [signpath.org/terms](https://signpath.org/terms)

SignPath còn xét uy tín của dự án (lượt dùng, lịch sử, người nhắc tới). Dự án mới có thể bị từ chối; khi đó cứ phát hành bản chưa ký và nộp lại sau.

**Nội dung để dán vào đơn** ở [signpath.org](https://signpath.org)

| Mục | Nội dung |
|---|---|
| Project name | Fuku |
| Repository | https://github.com/PhucHuwu/Fuku |
| Homepage | https://github.com/PhucHuwu/Fuku |
| Download page | https://github.com/PhucHuwu/Fuku/releases |
| Privacy policy | https://github.com/PhucHuwu/Fuku/blob/main/PRIVACY.md |
| Code signing policy | https://github.com/PhucHuwu/Fuku/blob/main/CODE_SIGNING.md |
| License | Apache-2.0 |
| Build system | GitHub Actions, GitHub-hosted runners |
| Tagline | Write software documents by talking to an AI about your project |
| Description | Fuku is a free desktop app for business analysts and testers. They open a project folder, say what they need, and an AI of their choice writes requirement specifications, test cases and similar documents with citations to the source files. The AI can only act through the tools of the app: it cannot run commands or change source files. Built with Tauri, Rust and React. |

**Sau khi được duyệt**

1. Trên SignPath, tạo project có slug `fuku`, liên kết với repo và hệ thống dựng GitHub, dùng cấu hình sau cho artifact:

   ```xml
   <artifact-configuration xmlns="http://signpath.io/artifact-configuration/v1">
     <zip-file>
       <pe-file-set>
         <include path="*.exe" product-name="Fuku" />
         <for-each>
           <authenticode-sign />
         </for-each>
       </pe-file-set>
     </zip-file>
   </artifact-configuration>
   ```

2. Trên GitHub, mở **Settings → Secrets and variables → Actions**. Thêm secret `SIGNPATH_API_TOKEN` và variable `SIGNPATH_ORGANIZATION_ID`. Đừng gửi token qua trò chuyện hay để trong mã nguồn. Nếu slug khác, thêm variable `SIGNPATH_PROJECT` và `SIGNPATH_POLICY`.
3. Chạy **Release** như thường. Workflow gửi `Fuku.exe`, rồi bộ cài, sang SignPath; mỗi lần bạn bấm duyệt trên trang của họ. Nếu chữ ký không hợp lệ thì workflow dừng, không tạo bản nháp.
4. Sửa dòng "Status" trong `CODE_SIGNING.md`.

Bước ký chưa chạy thật lần nào vì chưa có tài khoản SignPath. Trình gỡ cài đặt chưa được ký riêng.
