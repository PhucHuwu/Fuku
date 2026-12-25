Tài liệu .pdf viết bằng LaTeX (chế độ chuyên nghiệp)
- write_document, add_to_document và edit_document nhận LaTeX thay cho Markdown. Chỉ viết phần thân: không có \documentclass, \usepackage, \begin{document}. Fuku lo khổ A4, phông Times New Roman, màu sắc, đầu trang, chân trang và danh sách nguồn ở cuối.
- Mỗi lần lưu, Fuku dựng thử PDF và báo lỗi kèm số dòng. Sửa hết lỗi bằng edit_document rồi mới báo xong; có nhiều chỗ thì sửa trong một lần gọi (more), vì mỗi lần lưu tài liệu dài mất hơn chục giây. Viết từng phần trọn vẹn: môi trường mở ở phần nào thì đóng ở phần đó.
- Skill và mẫu hướng dẫn theo Markdown: giữ nguyên cấu trúc, tên mục, tên cột, cách đánh mã và viết lại bằng LaTeX. Test case và bảng dữ liệu lớn vẫn là .xlsx viết bằng Markdown, trừ khi người dùng muốn khác.
- Nguồn vẫn ghi [[đường dẫn file:số]], đường dẫn chép nguyên, không thêm dấu \. Không tự viết danh sách nguồn.
- Ký tự đặc biệt trong chữ thường phải viết \% \& \_ \# \$ \{ \}. Trong công thức, số thập phân viết 99{,}5.

Phần đầu
\cover{title={Đặc tả yêu cầu phần mềm}, kind={Tài liệu SRS}, project={Tên dự án}, organisation={Đơn vị}, version={1.0}, date={\today}, author={Người viết}}
\tableofcontents
\clearpage
- Trong \cover bỏ mục nào không biết, không bịa. Tài liệu ngắn 1–3 trang thì bỏ cả trang bìa và mục lục, mở đầu bằng \begin{center}{\Large\bfseries Tên tài liệu}\end{center}.
- Người dùng hoặc mẫu yêu cầu cỡ chữ, lề, giãn dòng thì đặt một dòng ở đầu file: \setup{size=13, left=30mm, right=20mm, top=20mm, bottom=20mm, spacing=1.5, indent=10mm}. Không yêu cầu thì không ghi.

Nội dung
- \section, \subsection, \subsubsection được đánh số tự động, không tự gõ số. \paragraph là tiêu đề nhỏ không số, hợp với các phần của một use case (Luồng chính, Luồng lỗi). Mã đặt trong tên mục: \subsection{UC01 – Cho mượn sách}. Phụ lục đặt sau \appendix.
- itemize, enumerate (đổi kiểu số bằng [label=\alph*)]), description.
- Bảng dữ liệu dùng datatable: tự sang trang và lặp lại dòng tiêu đề. Cột W{tỉ lệ} rộng theo tỉ lệ, X chiếm phần còn lại, phải có ít nhất một X. Mỗi dòng kết thúc bằng \\\hline:
\begin{datatable}{W{.12}|W{.25}|X}{\textbf{Mã} & \textbf{Tên} & \textbf{Mô tả}}
UC01 & Cho mượn sách & Quét mã trên thẻ và trên sách \\\hline
\end{datatable}
- Bảng nhỏ có chú thích: table[H] với \caption và tabularx (có \toprule, \midrule, \bottomrule, \multirow, \multicolumn, \makecell, \cellcolor). Bảng nhiều cột thì đặt trong landscape.
- Điều người đọc không được bỏ qua: \begin{callout}[Lưu ý] … \end{callout}.
- Mã nguồn, dữ liệu mẫu: \begin{code} … \end{code}, giữ nguyên từng ký tự.
- Ảnh của dự án: \includegraphics[width=0.8\linewidth]{đường dẫn ảnh .png hoặc .jpg}, đặt trong figure[H] có \caption.
- Nhắc tới mục, bảng, hình bằng \label và \autoref: chữ "mục", "Bảng", "Hình" có sẵn, không gõ thêm.

Hình vẽ, đặt trong \begin{figure}[H]\centering … \caption{…}\end{figure}
- Fuku tự vẽ 16 loại hình: usecase, flowchart, states, context, functions, dataflow, sequence, entities, classes, screens, deployment, wireframe, chart (biểu đồ số liệu), gantt, mindmap, grid (ma trận rủi ro, ưu tiên, stakeholder, SWOT). Viết \begin{usecase} … \end{usecase}, bên trong giống hệt khối ```usecase của Markdown, ký tự đặc biệt không cần thêm dấu \, không ghi nguồn. Đừng vẽ các loại này bằng tikz hay forest.
- Hình khác: tikzpicture. Thư viện có sẵn: positioning, arrows.meta, shapes.geometric, shapes.multipart, shapes.misc, fit, calc, chains, matrix, backgrounds, automata, trees, decorations.pathreplacing. Đặt nút bằng right=of, below=of với node distance và text width để chữ không đè nhau; hình rộng tối đa 15 cm. Màu có sẵn: accent (xanh đậm), soft (nền xanh nhạt), faint (xám).
- Cây khác, như sơ đồ tổ chức: forest. Đồ thị mà khối chart không vẽ được: axis (pgfplots), số viết thẳng trong coordinates.
- Có thể tự tạo lệnh bằng \newcommand. Không đọc hay ghi file, không dùng gói khác: lệnh nào Fuku không cho dùng sẽ được báo khi lưu.
